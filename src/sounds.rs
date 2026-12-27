use crate::config::Style;
use lewton::inside_ogg::OggStreamReader;
use std::io::Cursor;
use std::sync::Arc;

pub type Clip = Arc<[i16]>;

pub const KEY_SAMPLES: usize = 14;
pub const MOUSE_SAMPLES: usize = 3;

macro_rules! style_bytes {
    ($dir:literal) => {
        (
            [
                include_bytes!(concat!("../assets/", $dir, "/press_01.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_02.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_03.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_04.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_05.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_06.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_07.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_08.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_09.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_10.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_11.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_12.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_13.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/press_14.ogg")).as_slice(),
            ],
            [
                include_bytes!(concat!("../assets/", $dir, "/release_01.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_02.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_03.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_04.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_05.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_06.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_07.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_08.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_09.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_10.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_11.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_12.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_13.ogg")).as_slice(),
                include_bytes!(concat!("../assets/", $dir, "/release_14.ogg")).as_slice(),
            ],
        )
    };
}

const CREAMY_RAW: ([&[u8]; KEY_SAMPLES], [&[u8]; KEY_SAMPLES]) = style_bytes!("creamy");
const CLACKY_RAW: ([&[u8]; KEY_SAMPLES], [&[u8]; KEY_SAMPLES]) = style_bytes!("clacky");
const THOCKY_RAW: ([&[u8]; KEY_SAMPLES], [&[u8]; KEY_SAMPLES]) = style_bytes!("thocky");
const HONEY_RAW: ([&[u8]; KEY_SAMPLES], [&[u8]; KEY_SAMPLES]) = style_bytes!("honey_creamy");

const MOUSE_LEFT_PRESS_RAW: [&[u8]; MOUSE_SAMPLES] = [
    include_bytes!("../assets/mouse_left_1.ogg"),
    include_bytes!("../assets/mouse_left_2.ogg"),
    include_bytes!("../assets/mouse_left_3.ogg"),
];
const MOUSE_LEFT_RELEASE_RAW: [&[u8]; MOUSE_SAMPLES] = [
    include_bytes!("../assets/mouse_left_release.ogg"),
    include_bytes!("../assets/mouse_left_release_2.ogg"),
    include_bytes!("../assets/mouse_left_release_3.ogg"),
];
const MOUSE_RIGHT_PRESS_RAW: [&[u8]; MOUSE_SAMPLES] = [
    include_bytes!("../assets/mouse_right_1.ogg"),
    include_bytes!("../assets/mouse_right_2.ogg"),
    include_bytes!("../assets/mouse_right_3.ogg"),
];
const MOUSE_RIGHT_RELEASE_RAW: [&[u8]; MOUSE_SAMPLES] = [
    include_bytes!("../assets/mouse_right_release.ogg"),
    include_bytes!("../assets/mouse_right_release_2.ogg"),
    include_bytes!("../assets/mouse_right_release_3.ogg"),
];
const MOUSE_MIDDLE_PRESS_RAW: &[u8] = include_bytes!("../assets/mouse_middle.ogg");
const MOUSE_MIDDLE_RELEASE_RAW: &[u8] = include_bytes!("../assets/mouse_middle_release.ogg");
const SCROLL_UP_RAW: &[u8] = include_bytes!("../assets/scroll_up.ogg");
const SCROLL_DOWN_RAW: &[u8] = include_bytes!("../assets/scroll_down.ogg");

fn decode_ogg(data: &[u8]) -> Clip {
    let mut reader = match OggStreamReader::new(Cursor::new(data)) {
        Ok(r) => r,
        Err(_) => return Arc::from([] as [i16; 0]),
    };
    let channels = reader.ident_hdr.audio_channels.max(1) as usize;
    let mut mono = Vec::with_capacity(4096);
    while let Ok(Some(pkt)) = reader.read_dec_packet_itl() {
        if channels == 1 {
            mono.extend_from_slice(&pkt);
        } else {
            for frame in pkt.chunks_exact(channels) {
                let sum: i32 = frame.iter().map(|&s| s as i32).sum();
                mono.push((sum / channels as i32) as i16);
            }
        }
    }
    // Trim trailing exact-zero Ogg granule padding while keeping a clean 32-sample zero tail
    if let Some(last_nz) = mono.iter().rposition(|&s| s != 0) {
        let keep = (last_nz + 33).min(mono.len());
        mono.truncate(keep);
    }
    mono.shrink_to_fit();
    Arc::from(mono)
}

pub struct StyleBank {
    pub style: Style,
    pub press: [Clip; KEY_SAMPLES],
    pub release: [Clip; KEY_SAMPLES],
}

impl StyleBank {
    pub fn load(style: Style) -> Self {
        let (p_raw, r_raw) = match style {
            Style::Creamy => &CREAMY_RAW,
            Style::Clacky => &CLACKY_RAW,
            Style::Thocky => &THOCKY_RAW,
            Style::HoneyCreamy => &HONEY_RAW,
        };
        Self {
            style,
            press: std::array::from_fn(|i| decode_ogg(p_raw[i])),
            release: std::array::from_fn(|i| decode_ogg(r_raw[i])),
        }
    }
}

pub struct SoundBank {
    pub keys: StyleBank,
    pub mouse_left_press: [Clip; MOUSE_SAMPLES],
    pub mouse_left_release: [Clip; MOUSE_SAMPLES],
    pub mouse_right_press: [Clip; MOUSE_SAMPLES],
    pub mouse_right_release: [Clip; MOUSE_SAMPLES],
    pub mouse_middle_press: Clip,
    pub mouse_middle_release: Clip,
    pub scroll_up: Clip,
    pub scroll_down: Clip,
}

impl SoundBank {
    pub fn load(style: Style) -> Self {
        Self {
            keys: StyleBank::load(style),
            mouse_left_press: std::array::from_fn(|i| decode_ogg(MOUSE_LEFT_PRESS_RAW[i])),
            mouse_left_release: std::array::from_fn(|i| decode_ogg(MOUSE_LEFT_RELEASE_RAW[i])),
            mouse_right_press: std::array::from_fn(|i| decode_ogg(MOUSE_RIGHT_PRESS_RAW[i])),
            mouse_right_release: std::array::from_fn(|i| decode_ogg(MOUSE_RIGHT_RELEASE_RAW[i])),
            mouse_middle_press: decode_ogg(MOUSE_MIDDLE_PRESS_RAW),
            mouse_middle_release: decode_ogg(MOUSE_MIDDLE_RELEASE_RAW),
            scroll_up: decode_ogg(SCROLL_UP_RAW),
            scroll_down: decode_ogg(SCROLL_DOWN_RAW),
        }
    }

    pub fn set_style(&mut self, style: Style) {
        if self.keys.style != style {
            // Drop old style PCM first so peak RAM stays minimal
            self.keys = StyleBank::load(style);
        }
    }

    pub fn mouse_press(&self, button: u8, sample: usize) -> Clip {
        match button {
            0 => self.mouse_left_press[sample % MOUSE_SAMPLES].clone(),
            1 => self.mouse_right_press[sample % MOUSE_SAMPLES].clone(),
            _ => self.mouse_middle_press.clone(),
        }
    }

    pub fn mouse_release(&self, button: u8, sample: usize) -> Clip {
        match button {
            0 => self.mouse_left_release[sample % MOUSE_SAMPLES].clone(),
            1 => self.mouse_right_release[sample % MOUSE_SAMPLES].clone(),
            _ => self.mouse_middle_release.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait};

    #[test]
    fn verify_audio_and_assets() {
        let host = cpal::default_host();
        if let Some(dev) = host.default_output_device() {
            println!(
                "WASAPI device: {:?}, default_config: {:?}",
                dev.name(),
                dev.default_output_config()
            );
        }
        for style in [Style::Creamy, Style::Clacky, Style::Thocky, Style::HoneyCreamy] {
            let bank = StyleBank::load(style);
            for c in bank.press.iter().chain(bank.release.iter()) {
                assert!(c.len() >= 1000, "clip too short");
            }
        }
        let sb = SoundBank::load(Style::Creamy);
        assert!(sb.scroll_up.len() >= 500);
        assert!(sb.scroll_down.len() >= 500);
        assert!(sb.mouse_middle_press.len() >= 500);
    }
}
