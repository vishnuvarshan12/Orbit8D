use std::fs;
use std::path::PathBuf;

use crate::audio::LatencyMode;
use crate::theme::ThemeId;

#[derive(Clone, Debug)]
pub struct SavedSettings {
    pub theme: ThemeId,
    pub show_now_playing: bool,
    pub show_queue: bool,
    pub show_devices: bool,
    pub show_visualizer: bool,
    pub show_presets: bool,
    pub show_dsp_controls: bool,
    pub show_meters: bool,
    pub show_status_bar: bool,
    pub compact_mode: bool,
    pub always_on_top: bool,
    pub auto_check_updates: bool,

    // Window geometry (remembered across restarts)
    pub window_pos_x: Option<f32>,
    pub window_pos_y: Option<f32>,
    pub window_w: f32,
    pub window_h: f32,

    // Optional integrations
    pub discord_rpc_enabled: bool,
    pub discord_client_id: String,
    pub spotify_token: String,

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
            show_queue: false,
            show_devices: true,
            show_visualizer: true,
            show_presets: true,
            show_dsp_controls: true,
            show_meters: true,
            show_status_bar: true,
            compact_mode: false,
            always_on_top: false,
            auto_check_updates: true,
            window_pos_x: None,
            window_pos_y: None,
            window_w: 480.0,
            window_h: 820.0,
            discord_rpc_enabled: false,
            discord_client_id: String::new(),
            spotify_token: String::new(),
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
            "show_queue" => s.show_queue = v == "true",
            "show_devices" => s.show_devices = v == "true",
            "show_visualizer" => s.show_visualizer = v == "true",
            "show_presets" => s.show_presets = v == "true",
            "show_dsp_controls" => s.show_dsp_controls = v == "true",
            "show_meters" => s.show_meters = v == "true",
            "show_status_bar" => s.show_status_bar = v == "true",
            "compact_mode" => s.compact_mode = v == "true",
            "always_on_top" => s.always_on_top = v == "true",
            "auto_check_updates" => s.auto_check_updates = v == "true",
            "window_pos_x" => {
                if let Ok(n) = v.parse::<f32>() {
                    if n.is_finite() {
                        s.window_pos_x = Some(n);
                    }
                }
            }
            "window_pos_y" => {
                if let Ok(n) = v.parse::<f32>() {
                    if n.is_finite() {
                        s.window_pos_y = Some(n);
                    }
                }
            }
            "window_w" => {
                if let Ok(n) = v.parse::<f32>() {
                    if n.is_finite() {
                        s.window_w = n.clamp(260.0, 2560.0);
                    }
                }
            }
            "window_h" => {
                if let Ok(n) = v.parse::<f32>() {
                    if n.is_finite() {
                        s.window_h = n.clamp(68.0, 1600.0);
                    }
                }
            }
            "discord_rpc_enabled" => s.discord_rpc_enabled = v == "true",
            "discord_client_id" => s.discord_client_id = v.to_string(),
            "spotify_token" => s.spotify_token = v.to_string(),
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

    let pos_x = s.window_pos_x.map(|v| format!("{v:.1}")).unwrap_or_default();
    let pos_y = s.window_pos_y.map(|v| format!("{v:.1}")).unwrap_or_default();

    let content = format!(
        "# Orbit8D Settings (saved automatically on exit)\n\
theme={}\n\
show_now_playing={}\n\
show_queue={}\n\
show_devices={}\n\
show_visualizer={}\n\
show_presets={}\n\
show_dsp_controls={}\n\
show_meters={}\n\
show_status_bar={}\n\
compact_mode={}\n\
always_on_top={}\n\
auto_check_updates={}\n\
window_pos_x={}\n\
window_pos_y={}\n\
window_w={:.1}\n\
window_h={:.1}\n\
discord_rpc_enabled={}\n\
discord_client_id={}\n\
spotify_token={}\n\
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
        s.show_queue,
        s.show_devices,
        s.show_visualizer,
        s.show_presets,
        s.show_dsp_controls,
        s.show_meters,
        s.show_status_bar,
        s.compact_mode,
        s.always_on_top,
        s.auto_check_updates,
        pos_x,
        pos_y,
        s.window_w,
        s.window_h,
        s.discord_rpc_enabled,
        s.discord_client_id,
        s.spotify_token,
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
