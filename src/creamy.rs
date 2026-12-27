use crate::audio::AudioEngine;
use crate::config::{Config, Style};
use crate::sounds::{Clip, SoundBank};
use std::time::Instant;

const VK_RETURN: usize = 0x0D;
const VK_SPACE: usize = 0x20;

#[derive(Clone)]
struct HeldSound {
    release: Clip,
    pitch: f32,
    gain: f32,
}

/// Tiny deterministic xorshift64* PRNG (zero external crate dependency)
struct Rng(u64);

impl Rng {
    fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) != 0
    }

    /// Uniform float in [-1.0, 1.0]
    fn next_signed(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32; // 24 bits
        (bits as f32 / 8_388_608.0) - 1.0
    }
}

pub struct CreamyEngine {
    pub config: Config,
    sounds: SoundBank,
    audio: AudioEngine,
    rng: Rng,
    held_keys: [Option<HeldSound>; 256],
    last_key_sample: [u8; 256],
    held_buttons: [Option<HeldSound>; 3],
    last_mouse_sample: [u8; 3],
    scroll_remainder: f32,
    last_scroll: Option<Instant>,
}

impl CreamyEngine {
    pub fn new(config: Config) -> Self {
        let sounds = SoundBank::load(config.style);
        let audio = AudioEngine::start();
        Self {
            config,
            sounds,
            audio,
            rng: Rng::new(),
            held_keys: std::array::from_fn(|_| None),
            last_key_sample: [255; 256],
            held_buttons: [None, None, None],
            last_mouse_sample: [255; 3],
            scroll_remainder: 0.0,
            last_scroll: None,
        }
    }

    pub fn set_style(&mut self, style: Style) {
        self.config.style = style;
        self.sounds.set_style(style);
        self.config.save();
        // Play a crisp preview click of the newly selected style
        let clip = self.sounds.keys.press[0].clone();
        self.audio.play(clip, self.config.pitch, self.config.volume);
    }

    pub fn clear_held(&mut self) {
        for slot in &mut self.held_keys {
            *slot = None;
        }
        for slot in &mut self.held_buttons {
            *slot = None;
        }
    }

    pub fn on_key(&mut self, vk: u16, is_up: bool, paused: bool) {
        let key = (vk as usize) & 0xFF;
        if paused || !self.config.enabled || !self.config.keyboard {
            if is_up {
                self.held_keys[key] = None;
            }
            return;
        }

        if is_up {
            if let Some(held) = self.held_keys[key].take() {
                let vol = held.gain * self.config.volume * self.config.release_ratio;
                self.audio.play(held.release, held.pitch, vol);
            }
        } else if self.held_keys[key].is_none() {
            let sample = self.key_sample(key);
            let pitch = self.tuned_pitch(deterministic_pitch(key), true);
            let gain = self.touch_gain();
            let press = self.sounds.keys.press[sample].clone();
            let release = self.sounds.keys.release[sample].clone();
            self.held_keys[key] = Some(HeldSound {
                release,
                pitch,
                gain,
            });
            self.audio.play(press, pitch, gain * self.config.volume);
        }
    }

    pub fn on_mouse_button(&mut self, button: u8, is_up: bool, paused: bool) {
        let idx = button as usize;
        if idx >= 3 {
            return;
        }
        if paused || !self.config.enabled || !self.config.mouse {
            if is_up {
                self.held_buttons[idx] = None;
            }
            return;
        }

        let mouse_vol = self.config.volume * self.config.mouse_ratio;
        if is_up {
            if let Some(held) = self.held_buttons[idx].take() {
                self.audio.play(held.release, held.pitch, held.gain * mouse_vol);
            }
        } else if self.held_buttons[idx].is_none() {
            let sample = self.mouse_sample(idx);
            let pitch = self.tuned_pitch(1.0, true);
            let gain = self.touch_gain();
            let press = self.sounds.mouse_press(button, sample);
            let release = self.sounds.mouse_release(button, sample);
            self.held_buttons[idx] = Some(HeldSound {
                release,
                pitch,
                gain,
            });
            self.audio.play(press, pitch, gain * mouse_vol);
        }
    }

    pub fn on_scroll(&mut self, wheel_delta: i16, paused: bool) {
        if paused || !self.config.enabled || !self.config.scroll || wheel_delta == 0 {
            self.scroll_remainder = 0.0;
            return;
        }
        self.scroll_remainder += wheel_delta as f32 / 120.0;
        if self.scroll_remainder.abs() < 1.0 {
            return;
        }
        let up = self.scroll_remainder > 0.0;
        self.scroll_remainder %= 1.0;

        let now = Instant::now();
        if let Some(prev) = self.last_scroll {
            if now.duration_since(prev).as_nanos() < 9_000_000 {
                return;
            }
        }
        self.last_scroll = Some(now);
        let clip = if up {
            self.sounds.scroll_up.clone()
        } else {
            self.sounds.scroll_down.clone()
        };
        let pitch = self.tuned_pitch(1.0, false);
        let vol = self.config.volume * self.config.scroll_ratio;
        self.audio.play(clip, pitch, vol);
    }

    fn tuned_pitch(&mut self, base: f32, vary: bool) -> f32 {
        let spread = if vary { self.config.variation * 0.15 } else { 0.0 };
        let offset = if spread > 0.0 {
            self.rng.next_signed() * spread
        } else {
            0.0
        };
        (self.config.pitch * base * (1.0 + offset)).clamp(0.5, 2.0)
    }

    fn touch_gain(&mut self) -> f32 {
        let spread = self.config.variation * 1.5;
        if spread <= 0.0 {
            1.0
        } else {
            1.0 + self.rng.next_signed() * spread
        }
    }

    fn key_sample(&mut self, key: usize) -> usize {
        let base = sample_index(key);
        if self.config.variation > 0.001 && base < 12 {
            let prev = self.last_key_sample[key];
            let sample = if prev == 255 {
                base
            } else {
                (prev as usize + if self.rng.next_bool() { 4 } else { 8 }) % 12
            };
            self.last_key_sample[key] = sample as u8;
            sample
        } else {
            base
        }
    }

    fn mouse_sample(&mut self, button: usize) -> usize {
        if self.config.variation > 0.001 && button != 2 {
            let prev = self.last_mouse_sample[button];
            let sample = if prev == 255 {
                0
            } else {
                (prev as usize + if self.rng.next_bool() { 1 } else { 2 }) % 3
            };
            self.last_mouse_sample[button] = sample as u8;
            sample
        } else {
            0
        }
    }
}

fn sample_index(vk: usize) -> usize {
    if vk == VK_SPACE {
        12
    } else if vk == VK_RETURN {
        13
    } else if (0x41..=0x5A).contains(&vk) {
        (vk - 0x41) % 12
    } else if (0x30..=0x39).contains(&vk) {
        (26 + vk - 0x30) % 12
    } else {
        (vk * 17) % 12
    }
}

fn deterministic_pitch(vk: usize) -> f32 {
    0.997 + ((vk * 13) % 7) as f32 * 0.001
}
