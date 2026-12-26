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

impl DspPreset {
    /// Encodes this preset as a compact shareable text string (`ORBIT8D:1:...`).
    pub fn encode_share_code(&self) -> String {
        let clean_name = self.name.replace(['|', '\n', '\r'], " ");
        let raw = format!(
            "{}|{:.3}|{}|{:.3}|{:.3}|{:.3}|{:.3}|{}|{}|{:.3}|{}|{:.3}",
            clean_name,
            self.orbit_seconds,
            u8::from(self.reverse_direction),
            self.reverb_mix,
            self.reverb_size,
            self.depth_3d,
            self.output_gain,
            u8::from(self.dynamic_enabled),
            u8::from(self.dynamic_speed_enabled),
            self.dynamic_speed_depth,
            u8::from(self.dynamic_flip_enabled),
            self.dynamic_intensity,
        );
        format!("ORBIT8D:1:{}", b64url_encode(raw.as_bytes()))
    }

    /// Decodes a shareable `ORBIT8D:1:...` code back into a custom `DspPreset`.
    pub fn decode_share_code(code: &str) -> Result<Self, String> {
        let trimmed = code.trim();
        let payload = trimmed
            .strip_prefix("ORBIT8D:1:")
            .ok_or_else(|| "Code must start with ORBIT8D:1:".to_string())?;
        let bytes = b64url_decode(payload)?;
        let raw = String::from_utf8(bytes)
            .map_err(|_| "Preset code contains invalid UTF-8.".to_string())?;
        let parts: Vec<&str> = raw.split('|').collect();
        if parts.len() != 12 {
            return Err("Invalid preset code format.".to_string());
        }
        let parse_f32 = |s: &str| {
            s.parse::<f32>()
                .map_err(|_| "Invalid number in preset code.".to_string())
        };
        let parse_bool = |s: &str| match s {
            "1" | "true" => Ok(true),
            "0" | "false" => Ok(false),
            _ => Err("Invalid toggle value in preset code.".to_string()),
        };

        let name = if parts[0].trim().is_empty() {
            "Imported".to_string()
        } else {
            parts[0].trim().to_string()
        };

        Ok(Self {
            name,
            built_in: false,
            orbit_seconds: parse_f32(parts[1])?.clamp(2.0, 20.0),
            reverse_direction: parse_bool(parts[2])?,
            reverb_mix: parse_f32(parts[3])?.clamp(0.0, 1.0),
            reverb_size: parse_f32(parts[4])?.clamp(0.20, 0.95),
            depth_3d: parse_f32(parts[5])?.clamp(0.0, 1.0),
            output_gain: parse_f32(parts[6])?.clamp(0.0, 2.5),
            dynamic_enabled: parse_bool(parts[7])?,
            dynamic_speed_enabled: parse_bool(parts[8])?,
            dynamic_speed_depth: parse_f32(parts[9])?.clamp(0.0, 1.5),
            dynamic_flip_enabled: parse_bool(parts[10])?,
            dynamic_intensity: parse_f32(parts[11])?.clamp(0.0, 1.0),
        })
    }
}

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() {
            input[i + 1] as u32
        } else {
            0
        };
        let b2 = if i + 2 < input.len() {
            input[i + 2] as u32
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 63) as usize] as char);
        if i + 1 < input.len() {
            out.push(B64_ALPHABET[((n >> 6) & 63) as usize] as char);
        }
        if i + 2 < input.len() {
            out.push(B64_ALPHABET[(n & 63) as usize] as char);
        }
        i += 3;
    }
    out
}

fn b64url_decode(input: &str) -> Result<Vec<u8>, String> {
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    };
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let mut i = 0;
    while i < bytes.len() {
        let rem = bytes.len() - i;
        if rem == 1 {
            return Err("Corrupted preset code length.".to_string());
        }
        let c0 = val(bytes[i]).ok_or_else(|| "Invalid character in preset code.".to_string())?;
        let c1 =
            val(bytes[i + 1]).ok_or_else(|| "Invalid character in preset code.".to_string())?;
        let c2 = if rem > 2 {
            val(bytes[i + 2]).ok_or_else(|| "Invalid character in preset code.".to_string())?
        } else {
            0
        };
        let c3 = if rem > 3 {
            val(bytes[i + 3]).ok_or_else(|| "Invalid character in preset code.".to_string())?
        } else {
            0
        };
        let n = (c0 << 18) | (c1 << 12) | (c2 << 6) | c3;
        out.push(((n >> 16) & 0xFF) as u8);
        if rem > 2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if rem > 3 {
            out.push((n & 0xFF) as u8);
        }
        i += 4;
    }
    Ok(out)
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
                        p.output_gain = n.clamp(0.0, 2.5);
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
