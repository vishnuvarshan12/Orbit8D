//! Zero-dependency Discord Rich Presence client using Windows named pipes.
//!
//! Connects to `\\.\pipe\discord-ipc-0` .. `discord-ipc-9` when enabled with a
//! user-provided Discord Application Client ID in Settings.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default)]
pub struct DiscordConfig {
    pub enabled: bool,
    pub client_id: String,
    pub details: String,
    pub state_text: String,
}

pub struct DiscordRpc {
    status: Arc<Mutex<String>>,
    tx: Sender<DiscordConfig>,
}

impl DiscordRpc {
    pub fn start(initial: DiscordConfig) -> Self {
        let status = Arc::new(Mutex::new("Off".to_string()));
        let status_bg = Arc::clone(&status);
        let (tx, rx) = mpsc::channel();

        #[cfg(windows)]
        std::thread::spawn(move || imp::run_loop(status_bg, rx, initial));

        #[cfg(not(windows))]
        {
            let _ = (rx, initial, status_bg);
        }

        Self { status, tx }
    }

    pub fn update(&self, cfg: DiscordConfig) {
        let _ = self.tx.send(cfg);
    }

    pub fn status(&self) -> String {
        self.status.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

#[allow(dead_code)]
fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push(' '),
            '\r' => {}
            '\t' => out.push(' '),
            c if (c as u32) < 0x20 => {}
            other => out.push(other),
        }
    }
    out
}

#[cfg(windows)]
mod imp {
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::sync::mpsc::Receiver;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    use super::{escape_json, DiscordConfig};

    fn set_status(status: &Arc<Mutex<String>>, msg: &str) {
        if let Ok(mut g) = status.lock() {
            *g = msg.to_string();
        }
    }

    fn write_packet(pipe: &mut File, opcode: u32, payload: &str) -> std::io::Result<()> {
        let bytes = payload.as_bytes();
        let len = bytes.len() as u32;
        pipe.write_all(&opcode.to_le_bytes())?;
        pipe.write_all(&len.to_le_bytes())?;
        pipe.write_all(bytes)?;
        pipe.flush()
    }

    fn read_packet(pipe: &mut File) -> std::io::Result<()> {
        let mut header = [0u8; 8];
        pipe.read_exact(&mut header)?;
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 0 && len < 65_536 {
            let mut buf = vec![0u8; len];
            pipe.read_exact(&mut buf)?;
        }
        Ok(())
    }

    fn try_connect(client_id: &str) -> Option<File> {
        for idx in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{idx}");
            if let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(&path) {
                let handshake = format!(
                    r#"{{"v":1,"client_id":"{}"}}"#,
                    escape_json(client_id.trim())
                );
                if write_packet(&mut pipe, 0, &handshake).is_ok() {
                    let _ = read_packet(&mut pipe);
                    return Some(pipe);
                }
            }
        }
        None
    }

    pub fn run_loop(
        status: Arc<Mutex<String>>,
        rx: Receiver<DiscordConfig>,
        mut cfg: DiscordConfig,
    ) {
        let mut pipe: Option<File> = None;
        let mut connected_id = String::new();
        let mut last_sent = String::new();
        let mut nonce: u64 = 1;

        loop {
            while let Ok(next) = rx.try_recv() {
                cfg = next;
            }

            if !cfg.enabled {
                if let Some(mut p) = pipe.take() {
                    let clear = format!(
                        r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":null}},"nonce":"{}"}}"#,
                        std::process::id(),
                        nonce
                    );
                    nonce += 1;
                    let _ = write_packet(&mut p, 1, &clear);
                }
                connected_id.clear();
                last_sent.clear();
                set_status(&status, "Off");
                thread::sleep(Duration::from_millis(600));
                continue;
            }

            let id = cfg.client_id.trim().to_string();
            if id.is_empty() {
                pipe = None;
                connected_id.clear();
                set_status(&status, "Enter Discord App Client ID in Settings");
                thread::sleep(Duration::from_millis(800));
                continue;
            }

            if pipe.is_none() || connected_id != id {
                pipe = try_connect(&id);
                if pipe.is_some() {
                    connected_id = id.clone();
                    last_sent.clear();
                    set_status(&status, "Connected");
                } else {
                    set_status(&status, "Discord desktop not detected");
                    thread::sleep(Duration::from_secs(3));
                    continue;
                }
            }

            let sig = format!("{}|{}", cfg.details, cfg.state_text);
            if sig != last_sent {
                if let Some(ref mut p) = pipe {
                    let d = escape_json(&cfg.details);
                    let s = escape_json(&cfg.state_text);
                    let payload = if s.is_empty() {
                        format!(
                            r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{{"details":"{}"}}}},"nonce":"{}"}}"#,
                            std::process::id(),
                            d,
                            nonce
                        )
                    } else {
                        format!(
                            r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{{"details":"{}","state":"{}"}}}},"nonce":"{}"}}"#,
                            std::process::id(),
                            d,
                            s,
                            nonce
                        )
                    };
                    nonce += 1;
                    if write_packet(p, 1, &payload).is_ok() {
                        last_sent = sig;
                        set_status(&status, "Connected");
                    } else {
                        pipe = None;
                        connected_id.clear();
                        set_status(&status, "Reconnecting...");
                    }
                }
            }

            thread::sleep(Duration::from_millis(900));
        }
    }
}
