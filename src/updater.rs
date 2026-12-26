//! Non-intrusive GitHub Releases update checker & Windows self-updater.
//!
//! Uses Windows' built-in `curl.exe` in a background thread (zero extra crates).
//! When a standalone `.exe` asset is attached to the latest GitHub Release,
//! Orbit8D can download it to `%TEMP%`, swap the running binary via a detached
//! PowerShell script, and relaunch automatically.

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/vishnuvarshan12/Orbit8D/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/vishnuvarshan12/Orbit8D/releases/latest";

#[derive(Clone, Debug, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        html_url: String,
        exe_url: Option<String>,
        exe_name: Option<String>,
    },
    Downloading {
        version: String,
    },
    ReadyToRestart {
        version: String,
    },
    Error(String),
}

pub struct UpdateChecker {
    state: Arc<Mutex<UpdateState>>,
}

impl UpdateChecker {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateState::Idle)),
        }
    }

    pub fn state(&self) -> UpdateState {
        self.state.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn check_async(&self) {
        {
            let Ok(mut g) = self.state.lock() else {
                return;
            };
            if matches!(*g, UpdateState::Checking | UpdateState::Downloading { .. }) {
                return;
            }
            *g = UpdateState::Checking;
        }

        let state = Arc::clone(&self.state);
        thread::spawn(move || {
            let result = fetch_latest_release();
            if let Ok(mut g) = state.lock() {
                *g = result;
            }
        });
    }

    pub fn download_and_install_async(&self, version: String, exe_url: String) {
        {
            let Ok(mut g) = self.state.lock() else {
                return;
            };
            if matches!(*g, UpdateState::Downloading { .. }) {
                return;
            }
            *g = UpdateState::Downloading {
                version: version.clone(),
            };
        }

        let state = Arc::clone(&self.state);
        thread::spawn(move || {
            match download_and_schedule_swap(&exe_url) {
                Ok(()) => {
                    if let Ok(mut g) = state.lock() {
                        *g = UpdateState::ReadyToRestart { version };
                    }
                    // Give the UI a moment to show the status, then exit so the swap script runs.
                    thread::sleep(std::time::Duration::from_millis(350));
                    std::process::exit(0);
                }
                Err(msg) => {
                    if let Ok(mut g) = state.lock() {
                        *g = UpdateState::Error(msg);
                    }
                }
            }
        });
    }
}

fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn fetch_latest_release() -> UpdateState {
    let output = hidden_command("curl.exe")
        .args([
            "-sS",
            "-L",
            "--max-time",
            "10",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: Orbit8D-Updater",
            RELEASES_API_URL,
        ])
        .output();

    let output = match output {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            return UpdateState::Error(if err.is_empty() {
                "Could not reach GitHub Releases.".to_string()
            } else {
                format!("Update check failed: {err}")
            });
        }
        Err(_) => {
            return UpdateState::Error("curl.exe not found (Windows 10/11 required).".to_string());
        }
    };

    let body = String::from_utf8_lossy(&output.stdout);
    let Some(tag) = extract_json_string(&body, "tag_name") else {
        return UpdateState::Error("No published GitHub release found yet.".to_string());
    };
    let html_url =
        extract_json_string(&body, "html_url").unwrap_or_else(|| RELEASES_PAGE_URL.to_string());

    let latest_clean = tag.trim().trim_start_matches(['v', 'V']);
    if !is_newer_version(latest_clean, APP_VERSION) {
        return UpdateState::UpToDate;
    }

    let (exe_url, exe_name) = find_exe_asset(&body);
    UpdateState::Available {
        version: latest_clean.to_string(),
        html_url,
        exe_url,
        exe_name,
    }
}

fn download_and_schedule_swap(exe_url: &str) -> Result<(), String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Could not locate current executable: {e}"))?;
    let temp_dir = std::env::temp_dir();
    let new_exe: PathBuf = temp_dir.join("orbit8d_update_new.exe");
    let script_path: PathBuf = temp_dir.join("orbit8d_apply_update.ps1");

    let status = hidden_command("curl.exe")
        .args([
            "-sS",
            "-L",
            "--fail",
            "--max-time",
            "120",
            "-H",
            "User-Agent: Orbit8D-Updater",
            "-o",
            &new_exe.to_string_lossy(),
            exe_url,
        ])
        .status()
        .map_err(|e| format!("Download failed to start: {e}"))?;

    if !status.success() {
        return Err("Failed to download the new orbit8d.exe from GitHub.".to_string());
    }

    let meta = std::fs::metadata(&new_exe)
        .map_err(|e| format!("Downloaded file missing: {e}"))?;
    if meta.len() < 100_000 {
        let _ = std::fs::remove_file(&new_exe);
        return Err("Downloaded file looks too small; update cancelled.".to_string());
    }

    let pid = std::process::id();
    let cur_escaped = current_exe.to_string_lossy().replace('\'', "''");
    let new_escaped = new_exe.to_string_lossy().replace('\'', "''");

    let ps_script = format!(
        r#"$targetPid = {pid}
$src = '{new_escaped}'
$dst = '{cur_escaped}'
for ($i = 0; $i -lt 40; $i++) {{
    if (-not (Get-Process -Id $targetPid -ErrorAction SilentlyContinue)) {{ break }}
    Start-Sleep -Milliseconds 250
}}
Copy-Item -Path $src -Destination $dst -Force
Remove-Item -Path $src -Force -ErrorAction SilentlyContinue
Start-Process -FilePath $dst
Remove-Item -Path $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue
"#
    );

    std::fs::write(&script_path, ps_script)
        .map_err(|e| format!("Could not write updater script: {e}"))?;

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
        &script_path.to_string_lossy(),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.spawn()
        .map_err(|e| format!("Could not launch updater script: {e}"))?;

    Ok(())
}

/// Compare dotted numeric semver strings (returns true if `latest` > `current`).
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .take(4)
            .map(|part| {
                part.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };
    let a = parse(latest);
    let b = parse(current);
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

/// Extracts the first top-level string value for `"key": "value"` in a JSON snippet.
fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut pos = 0;
    while let Some(idx) = json[pos..].find(&needle) {
        let after_key = pos + idx + needle.len();
        let rest = json[after_key..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val_part = after_colon.trim_start();
            if let Some(quoted) = val_part.strip_prefix('"') {
                return Some(read_json_string_body(quoted));
            }
        }
        pos = after_key;
    }
    None
}

fn read_json_string_body(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let mut hex = String::with_capacity(4);
                    for _ in 0..4 {
                        if let Some(h) = chars.next() {
                            hex.push(h);
                        }
                    }
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                }
                Some(other) => out.push(other),
                None => break,
            },
            '"' => break,
            other => out.push(other),
        }
    }
    out
}

/// Finds a standalone `.exe` release asset URL in GitHub's `/releases/latest` JSON.
fn find_exe_asset(json: &str) -> (Option<String>, Option<String>) {
    let mut pos = 0;
    while let Some(idx) = json[pos..].find("\"browser_download_url\"") {
        let after = pos + idx + "\"browser_download_url\"".len();
        let rest = json[after..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let val_part = after_colon.trim_start();
            if let Some(quoted) = val_part.strip_prefix('"') {
                let url = read_json_string_body(quoted);
                if url.to_lowercase().ends_with(".exe") {
                    let name = url.rsplit('/').next().map(|s| s.to_string());
                    return (Some(url), name);
                }
            }
        }
        pos = after;
    }
    (None, None)
}
