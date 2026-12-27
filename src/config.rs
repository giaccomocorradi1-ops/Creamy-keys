use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Style {
    Creamy = 0,
    Clacky = 1,
    Thocky = 2,
    HoneyCreamy = 3,
}

impl Style {
    pub fn from_name(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "clacky" => Style::Clacky,
            "thocky" => Style::Thocky,
            "honey" | "honey_creamy" | "honey creamy" => Style::HoneyCreamy,
            _ => Style::Creamy,
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Style::Creamy => "creamy",
            Style::Clacky => "clacky",
            Style::Thocky => "thocky",
            Style::HoneyCreamy => "honey_creamy",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Style::Creamy => "Creamy (Soft & smooth)",
            Style::Clacky => "Clacky (Crisp & bright)",
            Style::Thocky => "Thocky (Deep & rounded)",
            Style::HoneyCreamy => "Honey Creamy (Warm & mellow)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub enabled: bool,
    pub style: Style,
    pub keyboard: bool,
    pub mouse: bool,
    pub scroll: bool,
    pub volume: f32,
    pub release_ratio: f32,
    pub mouse_ratio: f32,
    pub scroll_ratio: f32,
    pub pitch: f32,
    pub variation: f32,
    pub pause_in_minecraft: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            style: Style::Creamy,
            keyboard: true,
            mouse: true,
            scroll: true,
            volume: 0.70,
            release_ratio: 0.85,
            mouse_ratio: 0.93,
            scroll_ratio: 0.71,
            pitch: 1.0,
            variation: 0.02,
            pause_in_minecraft: true,
        }
    }
}

impl Config {
    fn path() -> Option<PathBuf> {
        let appdata = std::env::var_os("APPDATA")?;
        let mut dir = PathBuf::from(appdata);
        dir.push("LuditechCreamyKeys");
        Some(dir.join("config.ini"))
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Some(path) = Self::path() else {
            return cfg;
        };
        let Ok(content) = fs::read_to_string(path) else {
            return cfg;
        };
        for line in content.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "enabled" => cfg.enabled = v != "0" && v != "false",
                "style" => cfg.style = Style::from_name(v),
                "keyboard" => cfg.keyboard = v != "0" && v != "false",
                "mouse" => cfg.mouse = v != "0" && v != "false",
                "scroll" => cfg.scroll = v != "0" && v != "false",
                "volume" => {
                    if let Ok(x) = v.parse::<f32>() {
                        cfg.volume = x.clamp(0.0, 1.0);
                    }
                }
                "pitch" => {
                    if let Ok(x) = v.parse::<f32>() {
                        cfg.pitch = x.clamp(0.88, 1.12);
                    }
                }
                "variation" => {
                    if let Ok(x) = v.parse::<f32>() {
                        cfg.variation = x.clamp(0.0, 0.08);
                    }
                }
                "pause_in_minecraft" => cfg.pause_in_minecraft = v != "0" && v != "false",
                _ => {}
            }
        }
        cfg
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let body = format!(
            "enabled={}\nstyle={}\nkeyboard={}\nmouse={}\nscroll={}\nvolume={:.2}\npitch={:.2}\nvariation={:.2}\npause_in_minecraft={}\n",
            if self.enabled { 1 } else { 0 },
            self.style.as_key(),
            if self.keyboard { 1 } else { 0 },
            if self.mouse { 1 } else { 0 },
            if self.scroll { 1 } else { 0 },
            self.volume,
            self.pitch,
            self.variation,
            if self.pause_in_minecraft { 1 } else { 0 },
        );
        let _ = fs::write(path, body);
    }
}
