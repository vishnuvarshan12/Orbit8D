//! Optional Spotify Queue viewer via Spotify Web API (`GET /v1/me/player/queue`).
//!
//! Windows SMTC only exposes the currently playing track, not the upcoming queue.
//! When the user pastes a Spotify Web API access token (`user-read-playback-state`)
//! in Settings, this worker polls the queue in the background using Windows' built-in
//! `curl.exe` (zero extra crates).

use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default)]
pub struct QueueTrack {
    pub title: String,
    pub artist: String,
}

#[derive(Clone, Debug, Default)]
pub struct QueueSnapshot {
    pub items: Vec<QueueTrack>,
    pub status: String,
    pub is_error: bool,
    pub loading: bool,
}

enum QueueMsg {
    SetConfig { enabled: bool, token: String },
    RefreshNow,
}

pub struct SpotifyQueueController {
    state: Arc<Mutex<QueueSnapshot>>,
    tx: Sender<QueueMsg>,
}

impl SpotifyQueueController {
    pub fn start(enabled: bool, token: String) -> Self {
        let state = Arc::new(Mutex::new(QueueSnapshot::default()));
        let state_bg = Arc::clone(&state);
        let (tx, rx) = mpsc::channel();

        thread::spawn(move || run_loop(state_bg, rx, enabled, token));

        Self { state, tx }
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        self.state.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn update_config(&self, enabled: bool, token: String) {
        let _ = self.tx.send(QueueMsg::SetConfig { enabled, token });
    }

    pub fn refresh_now(&self) {
        let _ = self.tx.send(QueueMsg::RefreshNow);
    }
}

fn run_loop(
    state: Arc<Mutex<QueueSnapshot>>,
    rx: Receiver<QueueMsg>,
    mut enabled: bool,
    mut token: String,
) {
    let mut last_poll = Instant::now() - Duration::from_secs(60);

    loop {
        let mut force_refresh = false;
        while let Ok(msg) = rx.try_recv() {
            match msg {
                QueueMsg::SetConfig {
                    enabled: e,
                    token: t,
                } => {
                    let changed = e != enabled || t.trim() != token.trim();
                    enabled = e;
                    token = t.trim().to_string();
                    if changed && enabled && !token.is_empty() {
                        force_refresh = true;
                    }
                }
                QueueMsg::RefreshNow => {
                    force_refresh = true;
                }
            }
        }

        if enabled && !token.is_empty() && (force_refresh || last_poll.elapsed() >= Duration::from_secs(15)) {
            if let Ok(mut g) = state.lock() {
                g.loading = true;
            }
            let snap = fetch_queue(&token);
            if let Ok(mut g) = state.lock() {
                *g = snap;
            }
            last_poll = Instant::now();
        } else if !enabled || token.is_empty() {
            if let Ok(mut g) = state.lock() {
                g.loading = false;
            }
        }

        thread::sleep(Duration::from_millis(500));
    }
}

fn fetch_queue(token: &str) -> QueueSnapshot {
    let mut cmd = Command::new("curl.exe");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let auth = format!("Authorization: Bearer {}", token.trim());
    let output = cmd
        .args([
            "-sS",
            "--max-time",
            "8",
            "-w",
            "\n%{http_code}",
            "-H",
            &auth,
            "https://api.spotify.com/v1/me/player/queue",
        ])
        .output();

    let output = match output {
        Ok(o) => o,
        Err(_) => {
            return QueueSnapshot {
                items: Vec::new(),
                status: "curl.exe not found (Windows 10/11 required).".to_string(),
                is_error: true,
                loading: false,
            };
        }
    };

    let raw = String::from_utf8_lossy(&output.stdout);
    let (body, code) = match raw.rfind('\n') {
        Some(idx) => (&raw[..idx], raw[idx + 1..].trim()),
        None => (raw.as_ref(), ""),
    };

    if code == "401" {
        return QueueSnapshot {
            items: Vec::new(),
            status: "Spotify token expired (401). Paste a fresh token in Settings.".to_string(),
            is_error: true,
            loading: false,
        };
    }
    if code == "403" {
        return QueueSnapshot {
            items: Vec::new(),
            status: "Missing Spotify scope: user-read-playback-state (403).".to_string(),
            is_error: true,
            loading: false,
        };
    }
    if !code.starts_with('2') {
        return QueueSnapshot {
            items: Vec::new(),
            status: format!("Spotify queue unavailable (HTTP {code})."),
            is_error: true,
            loading: false,
        };
    }

    let items = parse_spotify_queue(body);
    let status = if items.is_empty() {
        "Queue is empty (or Spotify is idle).".to_string()
    } else {
        format!("Showing next {} track(s)", items.len())
    };
    QueueSnapshot {
        items,
        status,
        is_error: false,
        loading: false,
    }
}

/// Minimal structural JSON parser for Spotify's `queue` array (extracts up to 12 tracks).
pub fn parse_spotify_queue(json: &str) -> Vec<QueueTrack> {
    let mut out = Vec::new();
    let Some(q_idx) = json.find("\"queue\"") else {
        return out;
    };
    let rest = &json[q_idx + "\"queue\"".len()..];
    let Some(arr_start) = rest.find('[') else {
        return out;
    };
    let bytes = rest[arr_start + 1..].as_bytes();
    let mut i = 0;
    let mut depth = 0i32;
    let mut obj_start: Option<usize> = None;
    let mut in_str = false;
    let mut esc = false;

    while i < bytes.len() && out.len() < 12 {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    obj_start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = obj_start.take() {
                        let slice = &rest[arr_start + 1 + start..=arr_start + 1 + i];
                        if let Some(title) = extract_track_name(slice) {
                            let artist = extract_first_artist(slice).unwrap_or_default();
                            out.push(QueueTrack { title, artist });
                        }
                    }
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
        i += 1;
    }
    out
}

fn extract_track_name(obj: &str) -> Option<String> {
    // Prefer the track-level `"name"` after `"type":"track"` or `"uri"` (or fallback to `"name"` outside `"album"`/`"artists"`).
    let mut depth = 0i32;
    let bytes = obj.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' if depth == 1 => {
                if let Some((key, end)) = read_quoted(&obj[i..]) {
                    if key == "name" {
                        let after = obj[i + end..].trim_start();
                        if let Some(after_colon) = after.strip_prefix(':') {
                            let val = after_colon.trim_start();
                            if let Some((name, _)) = read_quoted(val) {
                                return Some(name);
                            }
                        }
                    }
                    i += end;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn extract_first_artist(obj: &str) -> Option<String> {
    // Look for top-level `"artists"` array inside the track object.
    let mut depth = 0i32;
    let bytes = obj.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' if depth == 1 => {
                if let Some((key, end)) = read_quoted(&obj[i..]) {
                    if key == "artists" {
                        let after = &obj[i + end..];
                        if let Some(n_idx) = after.find("\"name\"") {
                            let rest = after[n_idx + "\"name\"".len()..].trim_start();
                            if let Some(after_colon) = rest.strip_prefix(':') {
                                let val = after_colon.trim_start();
                                if let Some((artist, _)) = read_quoted(val) {
                                    return Some(artist);
                                }
                            }
                        }
                        break;
                    }
                    i += end;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn read_quoted(s: &str) -> Option<(String, usize)> {
    let mut chars = s.char_indices();
    let (_, first) = chars.next()?;
    if first != '"' {
        return None;
    }
    let mut out = String::new();
    while let Some((idx, c)) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some((_, '"')) => out.push('"'),
                Some((_, '\\')) => out.push('\\'),
                Some((_, '/')) => out.push('/'),
                Some((_, 'n')) => out.push('\n'),
                Some((_, 'r')) => out.push('\r'),
                Some((_, 't')) => out.push('\t'),
                Some((_, 'u')) => {
                    let mut hex = String::with_capacity(4);
                    for _ in 0..4 {
                        if let Some((_, h)) = chars.next() {
                            hex.push(h);
                        }
                    }
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                }
                Some((_, other)) => out.push(other),
                None => return None,
            },
            '"' => return Some((out, idx + 1)),
            other => out.push(other),
        }
    }
    None
}
