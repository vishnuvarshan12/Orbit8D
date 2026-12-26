use std::fs;
use std::path::PathBuf;

use crate::audio::LatencyMode;
use crate::theme::ThemeId;

#[derive(Clone, Debug)]
pub struct SavedSettings {
    pub theme: ThemeId,
    pub show_now_playing: bool,
    pub show_devices: bool,
    pub selected_input: String,
    pub selected_output: String,
    pub latency_mode: LatencyMode,
    pub auto_switch_windows_output: bool,
    pub active_preset: String,

    pub orbit_seconds: f32,
    pub reverse_direction: bool,
    pub reverb_mix: f32,
    pub reverb_size: f32,
    pub depth_3d: f32,
    pub output_gain: f32,
    pub dynamic_enabled: bool,
    pub dynamic_speed_enabled: bool,
    pub dynamic_speed_depth: f32,
    pub dynamic_flip_enabled: bool,
    pub dynamic_intensity: f32,
}

impl Default for SavedSettings {
    fn default() -> Self {
        Self {
            theme: ThemeId::CyberCyan,
            show_now_playing: true,
            show_devices: true,
            selected_input: String::new(),
            selected_output: String::new(),
            latency_mode: LatencyMode::UltraLow,
            auto_switch_windows_output: true,
            active_preset: "Classic 8D".to_string(),
            orbit_seconds: 8.0,
            reverse_direction: false,
            reverb_mix: 0.32,
            reverb_size: 0.78,
            depth_3d: 0.75,
            output_gain: 1.0,
            dynamic_enabled: true,
            dynamic_speed_enabled: true,
            dynamic_speed_depth: 1.0,
            dynamic_flip_enabled: true,
            dynamic_intensity: 0.70,
        }
    }
}

fn settings_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("Orbit8D");
        let _ = fs::create_dir_all(&dir);
        dir.join("settings.ini")
    } else {
        PathBuf::from("orbit8d_settings.ini")
    }
}

pub fn load_settings() -> SavedSettings {
    let mut s = SavedSettings::default();
    let Ok(content) = fs::read_to_string(settings_path()) else {
        return s;
    };

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        match k {
            "theme" => s.theme = ThemeId::from_key(v),
            "show_now_playing" => s.show_now_playing = v == "true",
            "show_devices" => s.show_devices = v == "true",
            "selected_input" => s.selected_input = v.to_string(),
            "selected_output" => s.selected_output = v.to_string(),
            "latency_mode" => {
                s.latency_mode = match v {
                    "balanced" => LatencyMode::Balanced,
                    "safe" => LatencyMode::Safe,
                    _ => LatencyMode::UltraLow,
                };
            }
            "auto_switch_windows_output" => s.auto_switch_windows_output = v == "true",
            "active_preset" => s.active_preset = v.to_string(),
            "orbit_seconds" => {
                if let Ok(n) = v.parse::<f32>() {
                    s.orbit_seconds = n.clamp(2.0, 20.0);
                }
            }
            "reverse_direction" => s.reverse_direction = v == "true",
            "reverb_mix" => {
                if let Ok(n) = v.parse::<f32>() {
                    s.reverb_mix = n.clamp(0.0, 1.0);
                }
            }
            "reverb_size" => {
                if let Ok(n) = v.parse::<f32>() {
                    s.reverb_size = n.clamp(0.20, 0.95);
                }
            }
            "depth_3d" => {
                if let Ok(n) = v.parse::<f32>() {
                    s.depth_3d = n.clamp(0.0, 1.0);
                }
            }
            "output_gain" => {
                if let Ok(n) = v.parse::<f32>() {
                    s.output_gain = n.clamp(0.0, 2.5);
                }
            }
            "dynamic_enabled" => s.dynamic_enabled = v == "true",
            "dynamic_speed_enabled" => s.dynamic_speed_enabled = v == "true",
            "dynamic_speed_depth" => {
                if let Ok(n) = v.parse::<f32>() {
                    s.dynamic_speed_depth = n.clamp(0.0, 1.5);
                }
            }
            "dynamic_flip_enabled" => s.dynamic_flip_enabled = v == "true",
            "dynamic_intensity" => {
                if let Ok(n) = v.parse::<f32>() {
                    s.dynamic_intensity = n.clamp(0.0, 1.0);
                }
            }
            _ => {}
        }
    }
    s
}

pub fn save_settings(s: &SavedSettings) {
    let latency_key = match s.latency_mode {
        LatencyMode::UltraLow => "ultra_low",
        LatencyMode::Balanced => "balanced",
        LatencyMode::Safe => "safe",
    };

    let content = format!(
        "# Orbit8D Settings (saved automatically on exit)\n\
theme={}\n\
show_now_playing={}\n\
show_devices={}\n\
selected_input={}\n\
selected_output={}\n\
latency_mode={}\n\
auto_switch_windows_output={}\n\
active_preset={}\n\
orbit_seconds={:.3}\n\
reverse_direction={}\n\
reverb_mix={:.3}\n\
reverb_size={:.3}\n\
depth_3d={:.3}\n\
output_gain={:.3}\n\
dynamic_enabled={}\n\
dynamic_speed_enabled={}\n\
dynamic_speed_depth={:.3}\n\
dynamic_flip_enabled={}\n\
dynamic_intensity={:.3}\n",
        s.theme.key(),
        s.show_now_playing,
        s.show_devices,
        s.selected_input,
        s.selected_output,
        latency_key,
        s.auto_switch_windows_output,
        s.active_preset,
        s.orbit_seconds,
        s.reverse_direction,
        s.reverb_mix,
        s.reverb_size,
        s.depth_3d,
        s.output_gain,
        s.dynamic_enabled,
        s.dynamic_speed_enabled,
        s.dynamic_speed_depth,
        s.dynamic_flip_enabled,
        s.dynamic_intensity,
    );

    let _ = fs::write(settings_path(), content);
}
