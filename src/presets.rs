use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct DspPreset {
    pub name: String,
    pub built_in: bool,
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

pub fn built_in_presets() -> Vec<DspPreset> {
    vec![
        DspPreset {
            name: "Classic 8D".to_string(),
            built_in: true,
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
        },
        DspPreset {
            name: "Concert Hall".to_string(),
            built_in: true,
            orbit_seconds: 12.5,
            reverse_direction: false,
            reverb_mix: 0.56,
            reverb_size: 0.90,
            depth_3d: 0.85,
            output_gain: 0.95,
            dynamic_enabled: true,
            dynamic_speed_enabled: true,
            dynamic_speed_depth: 0.55,
            dynamic_flip_enabled: false,
            dynamic_intensity: 0.55,
        },
        DspPreset {
            name: "Bass Drop (Dynamic)".to_string(),
            built_in: true,
            orbit_seconds: 5.5,
            reverse_direction: false,
            reverb_mix: 0.28,
            reverb_size: 0.72,
            depth_3d: 0.90,
            output_gain: 1.0,
            dynamic_enabled: true,
            dynamic_speed_enabled: true,
            dynamic_speed_depth: 1.40,
            dynamic_flip_enabled: true,
            dynamic_intensity: 0.95,
        },
        DspPreset {
            name: "Slow Drift (Chill)".to_string(),
            built_in: true,
            orbit_seconds: 16.0,
            reverse_direction: false,
            reverb_mix: 0.44,
            reverb_size: 0.86,
            depth_3d: 0.65,
            output_gain: 1.0,
            dynamic_enabled: true,
            dynamic_speed_enabled: true,
            dynamic_speed_depth: 0.40,
            dynamic_flip_enabled: false,
            dynamic_intensity: 0.45,
        },
        DspPreset {
            name: "Intense Spin".to_string(),
            built_in: true,
            orbit_seconds: 3.2,
            reverse_direction: true,
            reverb_mix: 0.22,
            reverb_size: 0.60,
            depth_3d: 0.98,
            output_gain: 1.0,
            dynamic_enabled: true,
            dynamic_speed_enabled: true,
            dynamic_speed_depth: 1.25,
            dynamic_flip_enabled: true,
            dynamic_intensity: 0.85,
        },
    ]
}

fn presets_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("Orbit8D");
        let _ = fs::create_dir_all(&dir);
        dir.join("presets.ini")
    } else {
        PathBuf::from("orbit8d_presets.ini")
    }
}

pub fn load_custom_presets() -> Vec<DspPreset> {
    let Ok(content) = fs::read_to_string(presets_path()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut current: Option<DspPreset> = None;

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(p) = current.take() {
                out.push(p);
            }
            let name = line[1..line.len() - 1].trim().to_string();
            if !name.is_empty() {
                current = Some(DspPreset {
                    name,
                    built_in: false,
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
                });
            }
            continue;
        }
        if let (Some(p), Some((k, v))) = (current.as_mut(), line.split_once('=')) {
            let k = k.trim();
            let v = v.trim();
            match k {
                "orbit_seconds" => {
                    if let Ok(n) = v.parse::<f32>() {
                        p.orbit_seconds = n.clamp(2.0, 20.0);
                    }
                }
                "reverse_direction" => p.reverse_direction = v == "true",
                "reverb_mix" => {
                    if let Ok(n) = v.parse::<f32>() {
                        p.reverb_mix = n.clamp(0.0, 1.0);
                    }
                }
                "reverb_size" => {
                    if let Ok(n) = v.parse::<f32>() {
                        p.reverb_size = n.clamp(0.20, 0.95);
                    }
                }
                "depth_3d" => {
                    if let Ok(n) = v.parse::<f32>() {
                        p.depth_3d = n.clamp(0.0, 1.0);
                    }
                }
                "output_gain" => {
                    if let Ok(n) = v.parse::<f32>() {
                        p.output_gain = n.clamp(0.0, 1.5);
                    }
                }
                "dynamic_enabled" => p.dynamic_enabled = v == "true",
                "dynamic_speed_enabled" => p.dynamic_speed_enabled = v == "true",
                "dynamic_speed_depth" => {
                    if let Ok(n) = v.parse::<f32>() {
                        p.dynamic_speed_depth = n.clamp(0.0, 1.5);
                    }
                }
                "dynamic_flip_enabled" => p.dynamic_flip_enabled = v == "true",
                "dynamic_intensity" => {
                    if let Ok(n) = v.parse::<f32>() {
                        p.dynamic_intensity = n.clamp(0.0, 1.0);
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(p) = current {
        out.push(p);
    }
    out
}

pub fn save_custom_presets(presets: &[DspPreset]) {
    let mut buf = String::from("# Orbit8D Custom Presets\n\n");
    for p in presets {
        if p.built_in {
            continue;
        }
        buf.push_str(&format!("[{}]\n", p.name.replace(['[', ']'], "")));
        buf.push_str(&format!("orbit_seconds={:.3}\n", p.orbit_seconds));
        buf.push_str(&format!("reverse_direction={}\n", p.reverse_direction));
        buf.push_str(&format!("reverb_mix={:.3}\n", p.reverb_mix));
        buf.push_str(&format!("reverb_size={:.3}\n", p.reverb_size));
        buf.push_str(&format!("depth_3d={:.3}\n", p.depth_3d));
        buf.push_str(&format!("output_gain={:.3}\n", p.output_gain));
        buf.push_str(&format!("dynamic_enabled={}\n", p.dynamic_enabled));
        buf.push_str(&format!("dynamic_speed_enabled={}\n", p.dynamic_speed_enabled));
        buf.push_str(&format!("dynamic_speed_depth={:.3}\n", p.dynamic_speed_depth));
        buf.push_str(&format!("dynamic_flip_enabled={}\n", p.dynamic_flip_enabled));
        buf.push_str(&format!("dynamic_intensity={:.3}\n\n", p.dynamic_intensity));
    }
    let _ = fs::write(presets_path(), buf);
}
