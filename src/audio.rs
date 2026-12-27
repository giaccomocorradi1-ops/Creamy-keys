use crate::sounds::Clip;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

const SOURCE_SAMPLE_RATE: f64 = 48_000.0;
const MAX_VOICES: usize = 32;
/// Matches OpenAL Soft stereo-centered UI gain with generous headroom.
const CENTER_PAN_GAIN: f32 = 0.85;

struct PendingVoice {
    clip: Clip,
    pitch: f32,
    gain: f32,
}

struct ActiveVoice {
    clip: Clip,
    pos: f64,
    step: f64,
    gain: f32,
}

struct SharedState {
    pending: Mutex<Vec<PendingVoice>>,
    restart_flag: AtomicBool,
    shutdown: AtomicBool,
    wake_lock: Mutex<()>,
    wake_cvar: Condvar,
}

pub struct AudioEngine {
    shared: Arc<SharedState>,
    handle: Option<thread::JoinHandle<()>>,
}

impl AudioEngine {
    pub fn start() -> Self {
        let shared = Arc::new(SharedState {
            pending: Mutex::new(Vec::with_capacity(MAX_VOICES)),
            restart_flag: AtomicBool::new(false),
            shutdown: AtomicBool::new(false),
            wake_lock: Mutex::new(()),
            wake_cvar: Condvar::new(),
        });
        let worker = shared.clone();
        let handle = thread::Builder::new()
            .name("creamy-wasapi".into())
            .stack_size(256 * 1024)
            .spawn(move || supervisor_thread(worker))
            .ok();
        Self { shared, handle }
    }

    pub fn play(&self, clip: Clip, pitch: f32, gain: f32) {
        if clip.len() < 4 || gain <= 0.001 {
            return;
        }
        if let Ok(mut q) = self.shared.pending.lock() {
            if q.len() >= MAX_VOICES {
                q.remove(0);
            }
            q.push(PendingVoice {
                clip,
                pitch: pitch.clamp(0.5, 2.0),
                gain: gain.clamp(0.0, 1.5),
            });
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::SeqCst);
        if let Ok(_g) = self.shared.wake_lock.lock() {
            self.shared.wake_cvar.notify_all();
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// 4-point Catmull-Rom cubic interpolation for crisp, alias-free pitch & sample-rate shifting.
#[inline(always)]
fn sample_cubic(clip: &[i16], pos: f64) -> f32 {
    let last = clip.len() - 1;
    let i = pos as usize;
    let t = (pos - i as f64) as f32;
    let y0 = clip[i.saturating_sub(1)] as f32;
    let y1 = clip[i] as f32;
    let y2 = clip[(i + 1).min(last)] as f32;
    let y3 = clip[(i + 2).min(last)] as f32;

    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);

    (((c3 * t + c2) * t + c1) * t + c0) * (1.0 / 32_768.0)
}

/// Transparent up to 0.90 full-scale; smooth soft knee only under extreme chord peaks.
#[inline(always)]
fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.90 {
        x
    } else {
        let excess = (a - 0.90) / 0.10;
        let limited = 0.90 + 0.10 * excess.tanh();
        limited.copysign(x)
    }
}

/// Renders one block of mono mixed audio into an interleaved output buffer (`f32`).
/// Writes to Front-Left and Front-Right (never LFE/rear on 5.1/7.1 headsets).
#[inline]
fn render_f32(
    out: &mut [f32],
    channels: usize,
    device_sr: f64,
    pending: &Mutex<Vec<PendingVoice>>,
    voices: &mut Vec<ActiveVoice>,
) {
    // Non-blocking drain from input thread so real-time WASAPI callback never stalls
    if let Ok(mut q) = pending.try_lock() {
        if !q.is_empty() {
            let sr_ratio = SOURCE_SAMPLE_RATE / device_sr;
            for pv in q.drain(..) {
                if voices.len() >= MAX_VOICES {
                    voices.remove(0);
                }
                voices.push(ActiveVoice {
                    clip: pv.clip,
                    pos: 0.0,
                    step: sr_ratio * (pv.pitch as f64),
                    gain: pv.gain * CENTER_PAN_GAIN,
                });
            }
        }
    }

    if voices.is_empty() {
        out.fill(0.0);
        return;
    }

    for frame in out.chunks_exact_mut(channels) {
        let mut mix = 0.0f32;
        let mut idx = 0;
        while idx < voices.len() {
            let v = &mut voices[idx];
            let max_pos = (v.clip.len() - 1) as f64;
            if v.pos >= max_pos {
                voices.swap_remove(idx);
                continue;
            }
            mix += sample_cubic(&v.clip, v.pos) * v.gain;
            v.pos += v.step;
            idx += 1;
        }
        let s = soft_limit(mix);
        if channels == 1 {
            frame[0] = s;
        } else {
            frame[0] = s;
            frame[1] = s;
            for ch in &mut frame[2..] {
                *ch = 0.0;
            }
        }
    }
}

fn build_stream(shared: &Arc<SharedState>) -> Option<Stream> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels.max(1) as usize;
    let device_sr = config.sample_rate.0 as f64;

    let err_shared = shared.clone();
    let err_fn = move |_err| {
        // Output device changed / invalidated (e.g. headphones plugged in): trigger clean reconnect
        err_shared.restart_flag.store(true, Ordering::SeqCst);
        if let Ok(_g) = err_shared.wake_lock.lock() {
            err_shared.wake_cvar.notify_all();
        }
    };

    let data_shared = shared.clone();
    let mut local_voices: Vec<ActiveVoice> = Vec::with_capacity(MAX_VOICES);

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                render_f32(data, channels, device_sr, &data_shared.pending, &mut local_voices);
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => {
            let mut scratch = Vec::<f32>::new();
            device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    if scratch.len() != data.len() {
                        scratch.resize(data.len(), 0.0);
                    }
                    render_f32(
                        &mut scratch,
                        channels,
                        device_sr,
                        &data_shared.pending,
                        &mut local_voices,
                    );
                    for (dst, &src) in data.iter_mut().zip(scratch.iter()) {
                        *dst = (src * 32_767.0).clamp(-32_768.0, 32_767.0) as i16;
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let mut scratch = Vec::<f32>::new();
            device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    if scratch.len() != data.len() {
                        scratch.resize(data.len(), 0.0);
                    }
                    render_f32(
                        &mut scratch,
                        channels,
                        device_sr,
                        &data_shared.pending,
                        &mut local_voices,
                    );
                    for (dst, &src) in data.iter_mut().zip(scratch.iter()) {
                        *dst = ((src * 0.5 + 0.5).clamp(0.0, 1.0) * 65_535.0) as u16;
                    }
                },
                err_fn,
                None,
            )
        }
        _ => return None,
    }
    .ok()?;

    stream.play().ok()?;
    Some(stream)
}

fn supervisor_thread(shared: Arc<SharedState>) {
    while !shared.shutdown.load(Ordering::SeqCst) {
        shared.restart_flag.store(false, Ordering::SeqCst);
        let stream = build_stream(&shared);

        if stream.is_none() {
            // No audio device currently available; retry quietly after 1.5s
            if let Ok(guard) = shared.wake_lock.lock() {
                let _ = shared
                    .wake_cvar
                    .wait_timeout_while(guard, Duration::from_millis(1500), |_| {
                        !shared.shutdown.load(Ordering::SeqCst)
                    });
            }
            continue;
        }

        // Park completely (0% CPU) until shutdown or device hot-swap error
        if let Ok(guard) = shared.wake_lock.lock() {
            drop(shared.wake_cvar.wait_while(guard, |_| {
                !shared.shutdown.load(Ordering::SeqCst)
                    && !shared.restart_flag.load(Ordering::SeqCst)
            }));
        }

        // Drop old stream before reconnecting
        drop(stream);
        if shared.restart_flag.load(Ordering::SeqCst) && !shared.shutdown.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(350));
        }
    }
}
