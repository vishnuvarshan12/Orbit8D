//! Now Playing monitor & Play/Pause/Skip controls using Windows SMTC.
//!
//! Prioritizes Spotify sessions automatically, falls back to the active media
//! session (YouTube, Apple Music, etc.), and requires zero Spotify API keys or OAuth.

#[cfg(not(windows))]
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default)]
pub struct NowPlayingInfo {
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    pub app_name: String,
    pub is_playing: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
}

#[cfg(windows)]
mod imp {
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };

    use super::{MediaCommand, NowPlayingInfo};

    pub struct MediaController {
        state: Arc<Mutex<NowPlayingInfo>>,
        tx: Sender<MediaCommand>,
    }

    impl MediaController {
        pub fn start() -> Self {
            let state = Arc::new(Mutex::new(NowPlayingInfo::default()));
            let state_bg = Arc::clone(&state);
            let (tx, rx) = mpsc::channel();

            thread::spawn(move || run_loop(state_bg, rx));

            Self { state, tx }
        }

        pub fn snapshot(&self) -> NowPlayingInfo {
            self.state
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default()
        }

        pub fn send(&self, cmd: MediaCommand) {
            let _ = self.tx.send(cmd);
        }
    }

    fn friendly_app_name(aumid: &str) -> String {
        let lower = aumid.to_lowercase();
        if lower.contains("spotify") {
            "Spotify".to_string()
        } else if lower.contains("chrome") {
            "Chrome".to_string()
        } else if lower.contains("edge") || lower.contains("msedge") {
            "Edge".to_string()
        } else if lower.contains("firefox") {
            "Firefox".to_string()
        } else if lower.contains("brave") {
            "Brave".to_string()
        } else if lower.contains("apple") || lower.contains("itunes") {
            "Apple Music".to_string()
        } else if lower.contains("vlc") {
            "VLC".to_string()
        } else {
            aumid
                .split('!')
                .next()
                .unwrap_or(aumid)
                .trim_end_matches(".exe")
                .to_string()
        }
    }

    fn pick_session(
        mgr: &GlobalSystemMediaTransportControlsSessionManager,
    ) -> Option<GlobalSystemMediaTransportControlsSession> {
        // Prefer Spotify if it has an active session.
        if let Ok(sessions) = mgr.GetSessions() {
            if let Ok(count) = sessions.Size() {
                for i in 0..count {
                    if let Ok(s) = sessions.GetAt(i) {
                        if let Ok(id) = s.SourceAppUserModelId() {
                            if id.to_string().to_lowercase().contains("spotify") {
                                return Some(s);
                            }
                        }
                    }
                }
            }
        }
        mgr.GetCurrentSession().ok()
    }

    fn run_loop(state: Arc<Mutex<NowPlayingInfo>>, rx: Receiver<MediaCommand>) {
        let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
            return;
        };
        let Ok(mgr) = op.join() else {
            return;
        };

        loop {
            // Handle queued play/pause/skip commands quickly.
            while let Ok(cmd) = rx.try_recv() {
                if let Some(session) = pick_session(&mgr) {
                    match cmd {
                        MediaCommand::PlayPause => {
                            if let Ok(op) = session.TryTogglePlayPauseAsync() {
                                let _ = op.join();
                            }
                        }
                        MediaCommand::Next => {
                            if let Ok(op) = session.TrySkipNextAsync() {
                                let _ = op.join();
                            }
                        }
                        MediaCommand::Previous => {
                            if let Ok(op) = session.TrySkipPreviousAsync() {
                                let _ = op.join();
                            }
                        }
                    }
                }
            }

            // Refresh Now Playing metadata.
            let info = if let Some(session) = pick_session(&mgr) {
                let app_name = session
                    .SourceAppUserModelId()
                    .map(|s| friendly_app_name(&s.to_string()))
                    .unwrap_or_else(|_| "Media".to_string());

                let is_playing = session
                    .GetPlaybackInfo()
                    .and_then(|pi| pi.PlaybackStatus())
                    .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                    .unwrap_or(false);

                let (title, artist) = session
                    .TryGetMediaPropertiesAsync()
                    .and_then(|op| op.join())
                    .map(|props| {
                        let t = props.Title().map(|s| s.to_string()).unwrap_or_default();
                        let a = props.Artist().map(|s| s.to_string()).unwrap_or_default();
                        (t, a)
                    })
                    .unwrap_or_default();

                NowPlayingInfo {
                    has_session: !title.is_empty() || !artist.is_empty(),
                    title,
                    artist,
                    app_name,
                    is_playing,
                }
            } else {
                NowPlayingInfo::default()
            };

            if let Ok(mut g) = state.lock() {
                *g = info;
            }

            thread::sleep(Duration::from_millis(450));
        }
    }
}

#[cfg(windows)]
pub use imp::MediaController;

#[cfg(not(windows))]
pub struct MediaController {
    state: Arc<Mutex<NowPlayingInfo>>,
}

#[cfg(not(windows))]
impl MediaController {
    pub fn start() -> Self {
        Self {
            state: Arc::new(Mutex::new(NowPlayingInfo::default())),
        }
    }
    pub fn snapshot(&self) -> NowPlayingInfo {
        self.state.lock().map(|g| g.clone()).unwrap_or_default()
    }
    pub fn send(&self, _cmd: MediaCommand) {}
}
