#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod discord_rpc;
mod dsp;
mod media;
mod params;
mod presets;
mod spotify_queue;
mod theme;
mod tray;
mod updater;
mod win_audio_switch;

use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use audio::{list_devices, suggest_input, suggest_output, AudioEngine, DeviceList, LatencyMode};
use config::{load_settings, save_settings, SavedSettings};
use discord_rpc::{DiscordConfig, DiscordRpc};
use media::{MediaCommand, MediaController};
use params::{AtomicParams, AudioTelemetry};
use presets::{built_in_presets, load_custom_presets, save_custom_presets, DspPreset};
use spotify_queue::SpotifyQueueController;
use theme::ThemeId;
use tray::{TrayController, TrayEvent};
use updater::{UpdateChecker, UpdateState, APP_VERSION};

const ICON_RGBA: &[u8] = include_bytes!("../assets/orbit8d_64.rgba");

struct Orbit8dApp {
    devices: DeviceList,
    selected_input: String,
    selected_output: String,
    latency_mode: LatencyMode,
    engine: Option<AudioEngine>,
    status_msg: String,
    status_is_error: bool,

    // FxSound-style virtual speaker auto-switching
    virtual_cable_installed: bool,
    auto_switch_windows_output: bool,
    saved_default_output_id: Option<String>,
    saved_cable_id: Option<String>,
    last_synced_vol: Option<f32>,
    last_synced_mute: Option<bool>,
    last_vol_poll: std::time::Instant,

    // Themes, hideable panes & window settings
    theme: ThemeId,
    show_settings: bool,
    show_now_playing: bool,
    show_queue: bool,
    show_devices: bool,
    show_visualizer: bool,
    show_presets: bool,
    show_dsp_controls: bool,
    show_meters: bool,
    show_status_bar: bool,
    compact_mode: bool,
    applied_compact_mode: bool,
    always_on_top: bool,
    applied_always_on_top: bool,
    auto_check_updates: bool,
    window_pos_x: Option<f32>,
    window_pos_y: Option<f32>,
    window_w: f32,
    window_h: f32,
    full_window_w: f32,
    full_window_h: f32,
    hidden_to_tray: bool,

    // Optional integrations
    discord_rpc_enabled: bool,
    discord_client_id: String,
    discord_rpc: DiscordRpc,
    spotify_token: String,
    spotify_queue: SpotifyQueueController,
    updater: UpdateChecker,
    tray: TrayController,
    media: MediaController,

    // Presets
    presets: Vec<DspPreset>,
    active_preset: String,
    new_preset_name: String,
    import_preset_code: String,

    params: Arc<AtomicParams>,
    telemetry: Arc<AudioTelemetry>,

    // GUI mirrors of lock-free params
    orbit_seconds: f32,
    reverb_mix: f32,
    reverb_size: f32,
    depth_3d: f32,
    dynamic_enabled: bool,
    dynamic_speed_enabled: bool,
    dynamic_speed_depth: f32,
    dynamic_flip_enabled: bool,
    dynamic_intensity: f32,
    output_gain: f32,
    reverse_direction: bool,
    bypass: bool,
}

impl Orbit8dApp {
    fn new(_cc: &eframe::CreationContext<'_>, saved: SavedSettings) -> Self {
        let devices = list_devices();

        let selected_input = if !saved.selected_input.is_empty()
            && devices.inputs.contains(&saved.selected_input)
        {
            saved.selected_input.clone()
        } else {
            suggest_input(&devices).unwrap_or_default()
        };

        let selected_output = if !saved.selected_output.is_empty()
            && devices.outputs.contains(&saved.selected_output)
        {
            saved.selected_output.clone()
        } else {
            suggest_output(&devices).unwrap_or_default()
        };

        let virtual_cable_installed = selected_input.to_lowercase().contains("cable output")
            || devices
                .inputs
                .iter()
                .any(|n| n.to_lowercase().contains("cable output"));

        let mut presets = built_in_presets();
        presets.extend(load_custom_presets());

        let params = Arc::new(AtomicParams::default());
        let telemetry = Arc::new(AudioTelemetry::default());
        let media = MediaController::start();
        let tray = TrayController::start();
        let spotify_queue =
            SpotifyQueueController::start(saved.show_queue, saved.spotify_token.clone());
        let discord_rpc = DiscordRpc::start(DiscordConfig {
            enabled: saved.discord_rpc_enabled,
            client_id: saved.discord_client_id.clone(),
            details: "Orbit8D — Real-Time 8D".to_string(),
            state_text: String::new(),
        });
        let updater = UpdateChecker::new();
        if saved.auto_check_updates {
            updater.check_async();
        }

        let status_msg = if virtual_cable_installed {
            "Virtual speaker ready. Press Start 8D — Windows output auto-switches & restores on Stop."
                .to_string()
        } else {
            "One-time setup needed: click 'Install Virtual Speaker' above for FxSound-style routing."
                .to_string()
        };

        let full_w = if !saved.compact_mode {
            saved.window_w.clamp(380.0, 2560.0)
        } else {
            480.0
        };
        let full_h = if !saved.compact_mode {
            saved.window_h.clamp(420.0, 1600.0)
        } else {
            820.0
        };

        let app = Self {
            devices,
            selected_input,
            selected_output,
            latency_mode: saved.latency_mode,
            engine: None,
            status_msg,
            status_is_error: false,
            virtual_cable_installed,
            auto_switch_windows_output: saved.auto_switch_windows_output,
            saved_default_output_id: None,
            saved_cable_id: None,
            last_synced_vol: None,
            last_synced_mute: None,
            last_vol_poll: std::time::Instant::now(),
            theme: saved.theme,
            show_settings: false,
            show_now_playing: saved.show_now_playing,
            show_queue: saved.show_queue,
            show_devices: saved.show_devices,
            show_visualizer: saved.show_visualizer,
            show_presets: saved.show_presets,
            show_dsp_controls: saved.show_dsp_controls,
            show_meters: saved.show_meters,
            show_status_bar: saved.show_status_bar,
            compact_mode: saved.compact_mode,
            applied_compact_mode: saved.compact_mode,
            always_on_top: saved.always_on_top,
            applied_always_on_top: saved.always_on_top,
            auto_check_updates: saved.auto_check_updates,
            window_pos_x: saved.window_pos_x,
            window_pos_y: saved.window_pos_y,
            window_w: saved.window_w,
            window_h: saved.window_h,
            full_window_w: full_w,
            full_window_h: full_h,
            hidden_to_tray: false,
            discord_rpc_enabled: saved.discord_rpc_enabled,
            discord_client_id: saved.discord_client_id,
            discord_rpc,
            spotify_token: saved.spotify_token,
            spotify_queue,
            updater,
            tray,
            media,
            presets,
            active_preset: saved.active_preset,
            new_preset_name: String::new(),
            import_preset_code: String::new(),
            params,
            telemetry,
            orbit_seconds: saved.orbit_seconds,
            reverb_mix: saved.reverb_mix,
            reverb_size: saved.reverb_size,
            depth_3d: saved.depth_3d,
            dynamic_enabled: saved.dynamic_enabled,
            dynamic_speed_enabled: saved.dynamic_speed_enabled,
            dynamic_speed_depth: saved.dynamic_speed_depth,
            dynamic_flip_enabled: saved.dynamic_flip_enabled,
            dynamic_intensity: saved.dynamic_intensity,
            output_gain: saved.output_gain,
            reverse_direction: saved.reverse_direction,
            bypass: false,
        };
        app.sync_params();
        app
    }

    fn persist_settings(&self) {
        save_settings(&SavedSettings {
            theme: self.theme,
            show_now_playing: self.show_now_playing,
            show_queue: self.show_queue,
            show_devices: self.show_devices,
            show_visualizer: self.show_visualizer,
            show_presets: self.show_presets,
            show_dsp_controls: self.show_dsp_controls,
            show_meters: self.show_meters,
            show_status_bar: self.show_status_bar,
            compact_mode: self.compact_mode,
            always_on_top: self.always_on_top,
            auto_check_updates: self.auto_check_updates,
            window_pos_x: self.window_pos_x,
            window_pos_y: self.window_pos_y,
            window_w: self.window_w,
            window_h: self.window_h,
            discord_rpc_enabled: self.discord_rpc_enabled,
            discord_client_id: self.discord_client_id.clone(),
            spotify_token: self.spotify_token.clone(),
            selected_input: self.selected_input.clone(),
            selected_output: self.selected_output.clone(),
            latency_mode: self.latency_mode,
            auto_switch_windows_output: self.auto_switch_windows_output,
            active_preset: self.active_preset.clone(),
            orbit_seconds: self.orbit_seconds,
            reverse_direction: self.reverse_direction,
            reverb_mix: self.reverb_mix,
            reverb_size: self.reverb_size,
            depth_3d: self.depth_3d,
            output_gain: self.output_gain,
            dynamic_enabled: self.dynamic_enabled,
            dynamic_speed_enabled: self.dynamic_speed_enabled,
            dynamic_speed_depth: self.dynamic_speed_depth,
            dynamic_flip_enabled: self.dynamic_flip_enabled,
            dynamic_intensity: self.dynamic_intensity,
        });
    }

    fn set_compact_mode(&mut self, enabled: bool) {
        self.compact_mode = enabled;
        self.always_on_top = enabled;
    }

    fn current_preset_snapshot(&self, name: String) -> DspPreset {
        DspPreset {
            name,
            built_in: false,
            orbit_seconds: self.orbit_seconds,
            reverse_direction: self.reverse_direction,
            reverb_mix: self.reverb_mix,
            reverb_size: self.reverb_size,
            depth_3d: self.depth_3d,
            output_gain: self.output_gain,
            dynamic_enabled: self.dynamic_enabled,
            dynamic_speed_enabled: self.dynamic_speed_enabled,
            dynamic_speed_depth: self.dynamic_speed_depth,
            dynamic_flip_enabled: self.dynamic_flip_enabled,
            dynamic_intensity: self.dynamic_intensity,
        }
    }

    fn apply_preset(&mut self, p: &DspPreset) {
        self.orbit_seconds = p.orbit_seconds;
        self.reverse_direction = p.reverse_direction;
        self.reverb_mix = p.reverb_mix;
        self.reverb_size = p.reverb_size;
        self.depth_3d = p.depth_3d;
        self.output_gain = p.output_gain;
        self.dynamic_enabled = p.dynamic_enabled;
        self.dynamic_speed_enabled = p.dynamic_speed_enabled;
        self.dynamic_speed_depth = p.dynamic_speed_depth;
        self.dynamic_flip_enabled = p.dynamic_flip_enabled;
        self.dynamic_intensity = p.dynamic_intensity;
        self.active_preset = p.name.clone();
        self.sync_params();
        self.status_msg = format!("Applied preset: {}", p.name);
        self.status_is_error = false;
    }

    fn save_current_as_preset(&mut self) {
        let name = self.new_preset_name.trim().to_string();
        if name.is_empty() {
            self.status_msg = "Type a preset name first.".to_string();
            self.status_is_error = true;
            return;
        }
        if self
            .presets
            .iter()
            .any(|p| p.built_in && p.name.eq_ignore_ascii_case(&name))
        {
            self.status_msg = "Choose a different name (built-in preset exists).".to_string();
            self.status_is_error = true;
            return;
        }

        let new_p = self.current_preset_snapshot(name.clone());

        if let Some(existing) = self
            .presets
            .iter_mut()
            .find(|p| !p.built_in && p.name.eq_ignore_ascii_case(&name))
        {
            *existing = new_p;
        } else {
            self.presets.push(new_p);
        }

        save_custom_presets(&self.presets);
        self.active_preset = name.clone();
        self.new_preset_name.clear();
        self.status_msg = format!("Saved custom preset: {name}");
        self.status_is_error = false;
    }

    fn import_preset_from_code(&mut self) {
        let code = self.import_preset_code.trim().to_string();
        if code.is_empty() {
            self.status_msg = "Paste an ORBIT8D:1:... preset code first.".to_string();
            self.status_is_error = true;
            return;
        }
        match DspPreset::decode_share_code(&code) {
            Ok(mut imported) => {
                if self
                    .presets
                    .iter()
                    .any(|p| p.built_in && p.name.eq_ignore_ascii_case(&imported.name))
                {
                    imported.name = format!("{} (Imported)", imported.name);
                }
                let saved_name = imported.name.clone();
                if let Some(existing) = self
                    .presets
                    .iter_mut()
                    .find(|p| !p.built_in && p.name.eq_ignore_ascii_case(&saved_name))
                {
                    *existing = imported.clone();
                } else {
                    self.presets.push(imported.clone());
                }
                save_custom_presets(&self.presets);
                self.apply_preset(&imported);
                self.import_preset_code.clear();
                self.status_msg = format!("Imported & applied preset: {saved_name}");
                self.status_is_error = false;
            }
            Err(err) => {
                self.status_msg = err;
                self.status_is_error = true;
            }
        }
    }

    fn delete_active_custom_preset(&mut self) {
        let target = self.active_preset.clone();
        if let Some(idx) = self
            .presets
            .iter()
            .position(|p| !p.built_in && p.name == target)
        {
            self.presets.remove(idx);
            save_custom_presets(&self.presets);
            self.active_preset = "Custom".to_string();
            self.status_msg = format!("Deleted preset: {target}");
            self.status_is_error = false;
        }
    }

    fn sync_params(&self) {
        self.params
            .set_shift_speed_hz(1.0 / self.orbit_seconds.max(1.5));
        self.params.set_reverb_mix(self.reverb_mix);
        self.params.set_reverb_size(self.reverb_size);
        self.params.set_depth_3d(self.depth_3d);
        self.params.set_dynamic_enabled(self.dynamic_enabled);
        self.params
            .set_dynamic_speed_enabled(self.dynamic_speed_enabled);
        self.params
            .set_dynamic_speed_depth(self.dynamic_speed_depth);
        self.params
            .set_dynamic_flip_enabled(self.dynamic_flip_enabled);
        self.params.set_dynamic_intensity(self.dynamic_intensity);
        self.params.set_output_gain(self.output_gain);
        self.params.set_reverse_direction(self.reverse_direction);
        self.params.set_bypass(self.bypass);
    }

    fn restore_windows_output(&mut self) {
        self.saved_cable_id = None;
        self.last_synced_vol = None;
        self.last_synced_mute = None;
        if let Some(prev_id) = self.saved_default_output_id.take() {
            if let Err(e) = win_audio_switch::set_default_output_id(&prev_id) {
                self.status_msg = format!("Stopped (could not restore output: {e})");
                self.status_is_error = true;
            }
        }
    }

    fn toggle_engine(&mut self) {
        if self.engine.is_some() {
            self.engine = None;
            self.restore_windows_output();
            self.persist_settings();
            if !self.status_is_error {
                self.status_msg = "Stopped. Windows default output restored.".to_string();
            }
            return;
        }

        let mut switch_note = String::new();
        if self.auto_switch_windows_output && self.virtual_cable_installed {
            match (
                win_audio_switch::get_default_output_id(),
                win_audio_switch::find_virtual_cable_input_id(),
            ) {
                (Ok(prev_id), Ok(Some((cable_id, cable_name)))) => {
                    if prev_id != cable_id {
                        match win_audio_switch::set_default_output_id(&cable_id) {
                            Ok(()) => {
                                if let Ok((vol, muted)) =
                                    win_audio_switch::get_endpoint_volume_and_mute(&prev_id)
                                {
                                    let _ = win_audio_switch::set_endpoint_volume_and_mute(
                                        &cable_id, vol, muted,
                                    );
                                    self.last_synced_vol = Some(vol);
                                    self.last_synced_mute = Some(muted);
                                }
                                self.saved_default_output_id = Some(prev_id);
                                self.saved_cable_id = Some(cable_id);
                                self.last_vol_poll = std::time::Instant::now();
                                switch_note = format!(" (Windows → {cable_name})");
                            }
                            Err(e) => {
                                switch_note = format!(" (auto-switch skipped: {e})");
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        self.sync_params();
        match AudioEngine::start(
            &self.selected_input,
            &self.selected_output,
            self.latency_mode,
            Arc::clone(&self.params),
            Arc::clone(&self.telemetry),
        ) {
            Ok(eng) => {
                self.engine = Some(eng);
                self.status_msg = format!("Live 8D processing active{switch_note}.");
                self.status_is_error = false;
            }
            Err(e) => {
                self.restore_windows_output();
                self.status_msg = e;
                self.status_is_error = true;
            }
        }
    }

    fn refresh_devices(&mut self) {
        self.devices = list_devices();
        self.virtual_cable_installed = self
            .devices
            .inputs
            .iter()
            .any(|n| n.to_lowercase().contains("cable output"));
        if !self.devices.inputs.contains(&self.selected_input)
            || (self.virtual_cable_installed
                && !self.selected_input.to_lowercase().contains("cable output"))
        {
            self.selected_input = suggest_input(&self.devices).unwrap_or_default();
        }
        if !self.devices.outputs.contains(&self.selected_output) {
            self.selected_output = suggest_output(&self.devices).unwrap_or_default();
        }
        self.status_msg = if self.virtual_cable_installed {
            "Virtual speaker detected and ready.".to_string()
        } else {
            "Devices refreshed. Virtual speaker still not detected.".to_string()
        };
        self.status_is_error = false;
    }

    fn launch_virtual_cable_installer(&mut self) {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));

        let candidates = [
            std::path::PathBuf::from("setup_virtual_cable.ps1"),
            exe_dir
                .as_ref()
                .map(|d| d.join("setup_virtual_cable.ps1"))
                .unwrap_or_default(),
            exe_dir
                .as_ref()
                .and_then(|d| d.parent())
                .and_then(|d| d.parent())
                .map(|d| d.join("setup_virtual_cable.ps1"))
                .unwrap_or_default(),
        ];

        let script = candidates.into_iter().find(|p| p.is_file());
        let launched = if let Some(path) = script {
            std::process::Command::new("powershell")
                .args([
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &path.to_string_lossy(),
                ])
                .spawn()
                .is_ok()
        } else {
            open_url("https://vb-audio.com/Cable/")
        };

        if launched {
            self.status_msg =
                "Installer launched. Finish setup, then click Refresh (or reboot if asked)."
                    .to_string();
            self.status_is_error = false;
        } else {
            self.status_msg =
                "Could not launch installer. Open https://vb-audio.com/Cable/ manually."
                    .to_string();
            self.status_is_error = true;
        }
    }

    /// Custom frameless title bar with Minimize-to-Tray right beside Minimize (`_ □ ×`).
    fn draw_custom_title_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, pal: theme::ThemePalette) {
        let bar_h = 26.0;
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        let (rect, _resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_h), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, pal.card);
        ui.painter().line_segment(
            [Pos2::new(rect.min.x, rect.max.y), Pos2::new(rect.max.x, rect.max.y)],
            Stroke::new(1.0, pal.card_border),
        );

        let buttons_w = 128.0;
        let drag_rect = Rect::from_min_max(rect.min, Pos2::new((rect.max.x - buttons_w).max(rect.min.x), rect.max.y));
        let drag_resp = ui.interact(drag_rect, egui::Id::unique("title_bar_drag"), Sense::click_and_drag());
        if drag_resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag_resp.double_clicked() && !self.compact_mode {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
        }

        // Left: subtle app title
        let title_pos = Pos2::new(rect.min.x + 10.0, rect.center().y);
        ui.painter().text(
            title_pos,
            egui::Align2::LEFT_CENTER,
            if self.compact_mode {
                "Orbit8D Mini"
            } else {
                "Orbit8D — Real-Time 8D Audio"
            },
            egui::FontId::proportional(11.0),
            pal.text_muted,
        );

        // Right: Tray | Minimize | Maximize | Close
        let btn_w = 30.0;
        let defs: [(usize, &str, &str, bool); 4] = [
            (0, "▾", "Minimize to System Tray", false),
            (1, "—", "Minimize", false),
            (2, if is_max { "❐" } else { "□" }, "Maximize / Restore", false),
            (3, "×", "Close", true),
        ];

        for (i, label, tip, is_close) in defs {
            let x0 = rect.max.x - (4 - i) as f32 * btn_w;
            let b_rect = Rect::from_min_size(Pos2::new(x0, rect.min.y), Vec2::new(btn_w, bar_h));
            let b_resp = ui
                .interact(b_rect, egui::Id::unique(("tb_btn", i)), Sense::click())
                .on_hover_text(tip);

            if b_resp.hovered() {
                let hover_col = if is_close {
                    Color32::from_rgb(200, 52, 62)
                } else {
                    pal.widget_hover
                };
                ui.painter().rect_filled(b_rect, 0.0, hover_col);
            }
            let text_col = if b_resp.hovered() && is_close {
                Color32::WHITE
            } else if i == 0 {
                pal.accent
            } else {
                pal.text_primary
            };
            ui.painter().text(
                b_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(12.0),
                text_col,
            );

            if b_resp.clicked() {
                match i {
                    0 => {
                        self.hidden_to_tray = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    }
                    1 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    2 => {
                        if !self.compact_mode {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }
                    }
                    3 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    _ => {}
                }
            }
        }
    }

    fn draw_marquee_text(
        &self,
        ui: &mut egui::Ui,
        text: &str,
        font_id: egui::FontId,
        color: Color32,
        max_width: f32,
        speed_px: f32,
    ) -> bool {
        let avail_w = max_width.max(40.0);
        let galley = ui
            .painter()
            .layout_no_wrap(text.to_string(), font_id, color);
        let text_w = galley.size().x;
        let height = galley.size().y.max(14.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, height), Sense::hover());

        let painter = ui.painter().with_clip_rect(rect);
        if text_w <= avail_w + 1.0 {
            painter.galley(rect.min, galley, color);
            false
        } else {
            let gap = 36.0;
            let cycle = text_w + gap;
            let t = ui.input(|i| i.time) as f32;
            let pause = 1.6;
            let scroll_dur = cycle / speed_px.max(10.0);
            let total_dur = pause + scroll_dur;
            let phase = t % total_dur;
            let offset = if phase < pause {
                0.0
            } else {
                (phase - pause) * speed_px
            };
            let pos1 = Pos2::new(rect.min.x - offset, rect.min.y);
            let pos2 = Pos2::new(pos1.x + cycle, rect.min.y);
            painter.galley(pos1, galley.clone(), color);
            painter.galley(pos2, galley, color);
            true
        }
    }

    /// Tiny circular 8D orbit ring for the left side of the Spotify-style Mini Player.
    fn draw_mini_orbit_icon(&self, ui: &mut egui::Ui, pal: theme::ThemePalette, size: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let p = ui.painter();
        let accent = if self.bypass {
            Color32::from_rgb(245, 180, 65)
        } else if self.engine.is_some() {
            pal.accent
        } else {
            Color32::from_rgb(100, 114, 136)
        };
        p.rect_filled(rect, 10.0, pal.radar_bg);
        p.rect_stroke(
            rect,
            10.0,
            Stroke::new(1.0, pal.card_border),
            StrokeKind::Inside,
        );

        let center = rect.center();
        let radius = size * 0.34;
        p.circle_stroke(center, radius, Stroke::new(1.1, pal.radar_ring));
        p.circle_filled(center, 5.5, pal.widget_bg);
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(-6.0, 0.0), Vec2::new(2.5, 6.0)),
            1.0,
            accent,
        );
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(6.0, 0.0), Vec2::new(2.5, 6.0)),
            1.0,
            accent,
        );

        let angle = self.telemetry.angle_rad();
        let energy = self.telemetry.energy();
        let dir = if self.reverse_direction { 1.0 } else { -1.0 };
        for i in (1..=6).rev() {
            let a = angle + dir * (i as f32 * 0.17);
            let pt = Pos2::new(center.x + a.sin() * radius, center.y - a.cos() * radius);
            let alpha = ((7 - i) as f32 / 7.0 * 130.0) as u8;
            p.circle_filled(
                pt,
                1.6 + (7 - i) as f32 * 0.25,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha),
            );
        }
        let orb_pos = Pos2::new(
            center.x + angle.sin() * radius,
            center.y - angle.cos() * radius,
        );
        let orb_r = 3.5 + energy * 1.8;
        p.circle_filled(orb_pos, orb_r + 2.5, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 60));
        p.circle_filled(orb_pos, orb_r, accent);
        p.circle_filled(orb_pos, 1.5, Color32::WHITE);
    }

    /// Adaptive Spotify-style Mini Player:
    /// - Width >= 340px: [Orbit ring (left)] | [Track + Spotify controls (center)] | [8D toggle + expand (right)]
    /// - Width < 340px:  [Spotify controls only] | [8D toggle + expand]
    fn draw_mini_player(&mut self, ui: &mut egui::Ui, pal: theme::ThemePalette) -> bool {
        let info = self.media.snapshot();
        let avail_w = ui.available_width();
        let ultra_compact = avail_w < 340.0;
        let mut needs_repaint = self.engine.is_some();

        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

            if !ultra_compact {
                // LEFT: Orbit rotation animation
                self.draw_mini_orbit_icon(ui, pal, 52.0);

                // CENTER: Track title/artist + Spotify controls
                let right_reserve = 104.0;
                let center_w = (ui.available_width() - right_reserve).max(110.0);
                ui.vertical(|ui| {
                    ui.set_max_width(center_w);
                    if info.has_session {
                        let title = if info.title.is_empty() {
                            "Unknown track"
                        } else {
                            &info.title
                        };
                        needs_repaint |= self.draw_marquee_text(
                            ui,
                            title,
                            egui::FontId::proportional(12.5),
                            pal.text_primary,
                            center_w,
                            34.0,
                        );
                        if !info.artist.is_empty() {
                            needs_repaint |= self.draw_marquee_text(
                                ui,
                                &info.artist,
                                egui::FontId::proportional(10.5),
                                pal.text_muted,
                                center_w,
                                28.0,
                            );
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Orbit8D Mini Player")
                                .size(12.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                    }

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("⏮").size(12.0))
                                    .min_size(Vec2::new(26.0, 24.0)),
                            )
                            .clicked()
                        {
                            self.media.send(MediaCommand::Previous);
                        }
                        let play_icon = if info.is_playing { "⏸" } else { "▶" };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(play_icon)
                                        .strong()
                                        .size(12.5)
                                        .color(Color32::WHITE),
                                )
                                .fill(pal.accent_btn)
                                .min_size(Vec2::new(32.0, 24.0)),
                            )
                            .clicked()
                        {
                            self.media.send(MediaCommand::PlayPause);
                        }
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("⏭").size(12.0))
                                    .min_size(Vec2::new(26.0, 24.0)),
                            )
                            .clicked()
                        {
                            self.media.send(MediaCommand::Next);
                        }
                    });
                });
            } else {
                // ULTRA-COMPACT (< 340px): Spotify controls only
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("⏮").size(12.5))
                            .min_size(Vec2::new(28.0, 30.0)),
                    )
                    .clicked()
                {
                    self.media.send(MediaCommand::Previous);
                }
                let play_icon = if info.is_playing { "⏸" } else { "▶" };
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(play_icon)
                                .strong()
                                .size(13.0)
                                .color(Color32::WHITE),
                        )
                        .fill(pal.accent_btn)
                        .min_size(Vec2::new(34.0, 30.0)),
                    )
                    .clicked()
                {
                    self.media.send(MediaCommand::PlayPause);
                }
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("⏭").size(12.5))
                            .min_size(Vec2::new(28.0, 30.0)),
                    )
                    .clicked()
                {
                    self.media.send(MediaCommand::Next);
                }
            }

            // RIGHT: 8D Start/Stop toggle + expand back to full mode
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("⤢").size(12.0))
                            .min_size(Vec2::new(24.0, 30.0)),
                    )
                    .on_hover_text("Back to full view")
                    .clicked()
                {
                    self.set_compact_mode(false);
                }

                let running = self.engine.is_some();
                let btn_label = if running { "8D ON" } else { "8D OFF" };
                let btn_color = if running {
                    Color32::from_rgb(200, 68, 76)
                } else {
                    pal.accent_btn
                };
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(btn_label)
                                .strong()
                                .size(11.0)
                                .color(Color32::WHITE),
                        )
                        .fill(btn_color)
                        .min_size(Vec2::new(64.0, 30.0)),
                    )
                    .clicked()
                {
                    self.toggle_engine();
                }
            });
        });

        needs_repaint
    }

    fn draw_settings_panel(&mut self, ui: &mut egui::Ui, pal: theme::ThemePalette) {
        egui::Frame::group(ui.style())
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.accent))
            .corner_radius(10.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Settings")
                            .strong()
                            .size(13.0)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Close").clicked() {
                            self.show_settings = false;
                        }
                    });
                });

                ui.separator();

                // Theme picker (inside Settings)
                ui.horizontal(|ui| {
                    ui.label("Theme:");
                    egui::ComboBox::from_id_salt("settings_theme_picker")
                        .width(150.0)
                        .selected_text(self.theme.name())
                        .show_ui(ui, |ui| {
                            for t in ThemeId::ALL {
                                ui.selectable_value(&mut self.theme, t, t.name());
                            }
                        });
                });

                ui.separator();

                // Hideable panes (Devices toggle stays in header)
                ui.label(
                    egui::RichText::new("Visible panes & window")
                        .size(11.5)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.columns(2, |cols| {
                    cols[0].checkbox(&mut self.show_now_playing, "Now Playing");
                    let prev_show_queue = self.show_queue;
                    cols[0].checkbox(&mut self.show_queue, "Spotify Queue");
                    if prev_show_queue != self.show_queue {
                        self.spotify_queue
                            .update_config(self.show_queue, self.spotify_token.clone());
                    }
                    cols[0].checkbox(&mut self.show_visualizer, "Orbit Visualizer");
                    cols[0].checkbox(&mut self.show_presets, "Presets Card");

                    cols[1].checkbox(&mut self.show_dsp_controls, "DSP Controls");
                    cols[1].checkbox(&mut self.show_meters, "Level Meters");
                    cols[1].checkbox(&mut self.show_status_bar, "Status Bar");
                    cols[1].checkbox(&mut self.always_on_top, "Always on top");
                });
                let mut next_compact = self.compact_mode;
                if ui
                    .checkbox(&mut next_compact, "Compact / Mini Player mode (auto Always on top)")
                    .changed()
                {
                    self.set_compact_mode(next_compact);
                }

                ui.separator();

                // Optional Spotify Queue token
                ui.label(
                    egui::RichText::new("Spotify Queue (optional Web API token)")
                        .size(11.5)
                        .strong()
                        .color(pal.text_primary),
                );
                let mut token_changed = false;
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.spotify_token)
                            .password(true)
                            .hint_text("Bearer token (user-read-playback-state)")
                            .desired_width(ui.available_width() - 64.0),
                    );
                    if resp.changed() {
                        token_changed = true;
                    }
                    if ui.button("Apply").clicked() {
                        token_changed = true;
                        self.spotify_queue.refresh_now();
                    }
                });
                if token_changed {
                    self.spotify_queue
                        .update_config(self.show_queue, self.spotify_token.clone());
                }
                ui.label(
                    egui::RichText::new(
                        "Windows SMTC only shares the current song — a token lets Orbit8D fetch your upcoming queue.",
                    )
                    .size(10.5)
                    .color(pal.text_muted),
                );

                ui.separator();

                // Optional Discord Rich Presence
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.discord_rpc_enabled, "Discord Rich Presence");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(self.discord_rpc.status())
                                .size(10.5)
                                .color(pal.text_muted),
                        );
                    });
                });
                if self.discord_rpc_enabled {
                    ui.horizontal(|ui| {
                        ui.label("Client ID:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.discord_client_id)
                                .hint_text("Discord Developer App Client ID")
                                .desired_width(ui.available_width() - 4.0),
                        );
                    });
                }

                ui.separator();

                // Auto-update controls
                ui.checkbox(
                    &mut self.auto_check_updates,
                    "Auto-check GitHub Releases on launch",
                );
                let ustate = self.updater.state();
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Version v{APP_VERSION}"))
                            .monospace()
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                    if ui
                        .add_enabled(
                            !matches!(
                                ustate,
                                UpdateState::Checking | UpdateState::Downloading { .. }
                            ),
                            egui::Button::new("Check for Updates"),
                        )
                        .clicked()
                    {
                        self.updater.check_async();
                    }
                });

                match ustate {
                    UpdateState::Idle => {}
                    UpdateState::Checking => {
                        ui.label(
                            egui::RichText::new("Checking GitHub Releases...")
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                    }
                    UpdateState::UpToDate => {
                        ui.label(
                            egui::RichText::new("You're on the latest version.")
                                .size(11.0)
                                .color(pal.accent),
                        );
                    }
                    UpdateState::Available {
                        version,
                        html_url,
                        exe_url,
                        exe_name,
                    } => {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("Update v{version} available!"))
                                    .strong()
                                    .size(11.5)
                                    .color(pal.accent),
                            );
                            if let Some(url) = exe_url {
                                let label = if let Some(n) = exe_name {
                                    format!("Update ({n})")
                                } else {
                                    "Update & Restart".to_string()
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(label)
                                                .strong()
                                                .color(Color32::WHITE),
                                        )
                                        .fill(pal.accent_btn),
                                    )
                                    .clicked()
                                {
                                    self.updater.download_and_install_async(version, url);
                                }
                            } else if ui.button("Open Release").clicked() {
                                open_url(&html_url);
                            }
                        });
                    }
                    UpdateState::Downloading { version } => {
                        ui.label(
                            egui::RichText::new(format!("Downloading v{version}..."))
                                .size(11.0)
                                .color(pal.accent),
                        );
                    }
                    UpdateState::ReadyToRestart { version } => {
                        ui.label(
                            egui::RichText::new(format!(
                                "Installing v{version} and restarting..."
                            ))
                            .size(11.0)
                            .color(pal.accent),
                        );
                    }
                    UpdateState::Error(msg) => {
                        ui.label(
                            egui::RichText::new(msg)
                                .size(11.0)
                                .color(Color32::from_rgb(245, 108, 108)),
                        );
                    }
                }
            });
    }

    fn draw_now_playing(&self, ui: &mut egui::Ui, pal: theme::ThemePalette) -> bool {
        let info = self.media.snapshot();
        let mut needs_scroll_repaint = false;

        egui::Frame::group(ui.style())
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.card_border))
            .corner_radius(10.0)
            .inner_margin(9.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let controls_reserve = 108.0;
                    let text_max_w = (ui.available_width() - controls_reserve).max(90.0);

                    ui.vertical(|ui| {
                        ui.set_max_width(text_max_w);
                        if info.has_session {
                            let badge = if info.app_name.is_empty() {
                                "Media".to_string()
                            } else {
                                info.app_name.clone()
                            };
                            ui.label(
                                egui::RichText::new(format!("♫ {badge}"))
                                    .size(10.5)
                                    .color(pal.accent),
                            );
                            let title = if info.title.is_empty() {
                                "Unknown track"
                            } else {
                                &info.title
                            };
                            needs_scroll_repaint |= self.draw_marquee_text(
                                ui,
                                title,
                                egui::FontId::proportional(13.0),
                                pal.text_primary,
                                text_max_w,
                                36.0,
                            );
                            if !info.artist.is_empty() {
                                needs_scroll_repaint |= self.draw_marquee_text(
                                    ui,
                                    &info.artist,
                                    egui::FontId::proportional(11.5),
                                    pal.text_muted,
                                    text_max_w,
                                    28.0,
                                );
                            }
                        } else {
                            ui.label(
                                egui::RichText::new("♫ Now Playing")
                                    .size(11.0)
                                    .color(pal.accent),
                            );
                            ui.label(
                                egui::RichText::new("Play music in Spotify or any Windows app")
                                    .size(11.5)
                                    .color(pal.text_muted),
                            );
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let next_btn = egui::Button::new(egui::RichText::new("⏭").size(13.0))
                            .min_size(Vec2::new(28.0, 28.0));
                        if ui.add(next_btn).clicked() {
                            self.media.send(MediaCommand::Next);
                        }

                        let play_icon = if info.is_playing { "⏸" } else { "▶" };
                        let play_btn = egui::Button::new(
                            egui::RichText::new(play_icon)
                                .strong()
                                .size(13.5)
                                .color(Color32::WHITE),
                        )
                        .fill(pal.accent_btn)
                        .min_size(Vec2::new(34.0, 28.0));
                        if ui.add(play_btn).clicked() {
                            self.media.send(MediaCommand::PlayPause);
                        }

                        let prev_btn = egui::Button::new(egui::RichText::new("⏮").size(13.0))
                            .min_size(Vec2::new(28.0, 28.0));
                        if ui.add(prev_btn).clicked() {
                            self.media.send(MediaCommand::Previous);
                        }
                    });
                });
            });

        needs_scroll_repaint
    }

    fn draw_spotify_queue(&mut self, ui: &mut egui::Ui, pal: theme::ThemePalette) {
        let snap = self.spotify_queue.snapshot();
        egui::Frame::group(ui.style())
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.card_border))
            .corner_radius(10.0)
            .inner_margin(9.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Up Next (Spotify Queue)")
                            .strong()
                            .size(11.5)
                            .color(pal.accent),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Hide").clicked() {
                            self.show_queue = false;
                            self.spotify_queue
                                .update_config(false, self.spotify_token.clone());
                        }
                        if !self.spotify_token.trim().is_empty()
                            && ui.small_button("Refresh").clicked()
                        {
                            self.spotify_queue.refresh_now();
                        }
                    });
                });

                if self.spotify_token.trim().is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "Paste a Spotify Web API token (user-read-playback-state) in Settings (⚙) to load your upcoming queue.",
                        )
                        .size(11.0)
                        .color(pal.text_muted),
                    );
                } else if snap.loading && snap.items.is_empty() {
                    ui.label(
                        egui::RichText::new("Loading queue...")
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                } else if !snap.items.is_empty() {
                    egui::ScrollArea::vertical()
                        .id_salt("spotify_queue_scroll")
                        .max_height(110.0)
                        .show(ui, |ui| {
                            for (idx, item) in snap.items.iter().enumerate() {
                                let line = if item.artist.is_empty() {
                                    format!("{}. {}", idx + 1, item.title)
                                } else {
                                    format!("{}. {} — {}", idx + 1, item.title, item.artist)
                                };
                                ui.label(
                                    egui::RichText::new(line)
                                        .size(11.0)
                                        .color(pal.text_primary),
                                );
                            }
                        });
                } else if !snap.status.is_empty() {
                    let col = if snap.is_error {
                        Color32::from_rgb(245, 108, 108)
                    } else {
                        pal.text_muted
                    };
                    ui.label(egui::RichText::new(snap.status).size(11.0).color(col));
                }
            });
    }

    fn draw_start_bypass_row(&mut self, ui: &mut egui::Ui, pal: theme::ThemePalette) {
        let running = self.engine.is_some();
        ui.horizontal(|ui| {
            let btn_label = if running { "Stop" } else { "Start 8D" };
            let btn_color = if running {
                Color32::from_rgb(200, 68, 76)
            } else {
                pal.accent_btn
            };
            let start_btn = egui::Button::new(
                egui::RichText::new(btn_label).strong().color(Color32::WHITE),
            )
            .fill(btn_color)
            .min_size(Vec2::new(110.0, 28.0));

            if ui.add(start_btn).clicked() {
                self.toggle_engine();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.toggle_value(&mut self.bypass, "Bypass (A/B)").changed() {
                    self.sync_params();
                }
            });
        });
    }

    fn draw_orbit_visualizer(&self, ui: &mut egui::Ui, pal: theme::ThemePalette) {
        let desired = Vec2::new(ui.available_width(), 184.0);
        let (rect, _resp) = ui.allocate_exact_size(desired, Sense::hover());
        let p = ui.painter();

        let accent = if self.bypass {
            Color32::from_rgb(245, 180, 65)
        } else if self.engine.is_some() {
            pal.accent
        } else {
            Color32::from_rgb(100, 114, 136)
        };

        p.rect_filled(rect, 12.0, pal.radar_bg);
        p.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0, pal.card_border),
            StrokeKind::Inside,
        );

        let center = rect.center();
        let radius = 64.0_f32;

        p.circle_stroke(center, radius, Stroke::new(1.2, pal.radar_ring));
        p.circle_stroke(
            center,
            radius * 0.55,
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(
                    pal.radar_ring.r(),
                    pal.radar_ring.g(),
                    pal.radar_ring.b(),
                    150,
                ),
            ),
        );

        let label_color = pal.text_muted;
        let font = egui::FontId::proportional(10.5);
        p.text(
            center + Vec2::new(0.0, -radius - 13.0),
            egui::Align2::CENTER_CENTER,
            "FRONT",
            font.clone(),
            label_color,
        );
        p.text(
            center + Vec2::new(0.0, radius + 13.0),
            egui::Align2::CENTER_CENTER,
            "BACK",
            font.clone(),
            label_color,
        );
        p.text(
            center + Vec2::new(-radius - 15.0, 0.0),
            egui::Align2::CENTER_CENTER,
            "L",
            font.clone(),
            label_color,
        );
        p.text(
            center + Vec2::new(radius + 15.0, 0.0),
            egui::Align2::CENTER_CENTER,
            "R",
            font,
            label_color,
        );

        // Stylized listener head + headphone cups
        p.circle_filled(center, 14.0, pal.widget_bg);
        p.circle_stroke(center, 14.0, Stroke::new(1.5, pal.radar_ring));
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(-15.0, 0.0), Vec2::new(5.0, 12.0)),
            2.0,
            accent,
        );
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(15.0, 0.0), Vec2::new(5.0, 12.0)),
            2.0,
            accent,
        );

        let angle = self.telemetry.angle_rad();
        let energy = self.telemetry.energy();
        let pulse = self.telemetry.bass_pulse();
        let dir = if self.reverse_direction { 1.0 } else { -1.0 };

        for i in (1..=10).rev() {
            let a = angle + dir * (i as f32 * 0.11);
            let pt = Pos2::new(center.x + a.sin() * radius, center.y - a.cos() * radius);
            let alpha = ((11 - i) as f32 / 11.0 * 110.0) as u8;
            let trail_col =
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha);
            p.circle_filled(pt, 2.5 + (11 - i) as f32 * 0.30, trail_col);
        }

        let orb_pos = Pos2::new(
            center.x + angle.sin() * radius,
            center.y - angle.cos() * radius,
        );
        let orb_r = 7.0 + pulse * 5.8 + energy * 3.8;
        let glow = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 55);
        p.line_segment([center, orb_pos], Stroke::new(1.2, glow));
        p.circle_filled(orb_pos, orb_r + 6.0, glow);
        p.circle_filled(orb_pos, orb_r, accent);
        p.circle_filled(orb_pos, (orb_r * 0.42).max(2.0), Color32::WHITE);

        let speed_mult = self.telemetry.dynamic_speed_mult();
        let deg = angle.to_degrees().rem_euclid(360.0);
        p.text(
            rect.left_top() + Vec2::new(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            format!("{deg:>3.0}°"),
            egui::FontId::monospace(11.0),
            pal.text_muted,
        );
        p.text(
            rect.right_top() + Vec2::new(-12.0, 10.0),
            egui::Align2::RIGHT_TOP,
            format!("{speed_mult:.2}×"),
            egui::FontId::monospace(11.0),
            if self.dynamic_enabled && self.dynamic_speed_enabled && self.engine.is_some() {
                accent
            } else {
                pal.text_muted
            },
        );
    }

    fn draw_meters(&self, ui: &mut egui::Ui, pal: theme::ThemePalette) {
        let (pl, pr) = self.telemetry.peaks();
        let draw_bar = |ui: &mut egui::Ui, label: &str, level: f32| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(label).monospace().size(11.0));
                let desired = Vec2::new(ui.available_width(), 7.5);
                let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 3.0, pal.widget_bg);
                let fill_w = rect.width() * level.clamp(0.0, 1.0);
                let col = if level > 0.92 {
                    Color32::from_rgb(245, 86, 86)
                } else if level > 0.72 {
                    Color32::from_rgb(245, 198, 72)
                } else {
                    pal.accent
                };
                if fill_w > 1.0 {
                    let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
                    p.rect_filled(fill_rect, 3.0, col);
                }
            });
        };
        draw_bar(ui, "L", pl);
        draw_bar(ui, "R", pr);
    }
}

fn open_url(url: &str) -> bool {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        false
    }
}

impl Drop for Orbit8dApp {
    fn drop(&mut self) {
        self.engine = None;
        self.restore_windows_output();
        self.persist_settings();
    }
}

impl eframe::App for Orbit8dApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let pal = self.theme.palette();
        let ctx = ui.ctx().clone();

        // Poll system tray events (restore, toggle 8D, quit)
        for ev in self.tray.poll() {
            match ev {
                TrayEvent::Restore => {
                    self.hidden_to_tray = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayEvent::ToggleEngine => self.toggle_engine(),
                TrayEvent::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }

        // Mirror Windows taskbar volume/mute changes from CABLE Input to real headphones
        if self.engine.is_some() && self.last_vol_poll.elapsed() >= std::time::Duration::from_millis(120) {
            self.last_vol_poll = std::time::Instant::now();
            if let (Some(prev_id), Some(cable_id)) = (
                self.saved_default_output_id.as_deref(),
                self.saved_cable_id.as_deref(),
            ) {
                if let Ok((vol, muted)) = win_audio_switch::get_endpoint_volume_and_mute(cable_id) {
                    let vol_changed = self
                        .last_synced_vol
                        .map(|v| (v - vol).abs() > 0.005)
                        .unwrap_or(true);
                    let mute_changed = self.last_synced_mute != Some(muted);
                    if vol_changed || mute_changed {
                        let _ =
                            win_audio_switch::set_endpoint_volume_and_mute(prev_id, vol, muted);
                        self.last_synced_vol = Some(vol);
                        self.last_synced_mute = Some(muted);
                    }
                }
            }
        }

        // Sync always-on-top window flag when changed
        if self.always_on_top != self.applied_always_on_top {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }));
            self.applied_always_on_top = self.always_on_top;
        }

        // Automatically resize between Spotify-style Mini Player and full window
        if self.compact_mode != self.applied_compact_mode {
            if self.compact_mode {
                self.full_window_w = self.window_w.clamp(380.0, 2560.0);
                self.full_window_h = self.window_h.clamp(420.0, 1600.0);
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(250.0, 72.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(460.0, 108.0)));
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(380.0, 420.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                    self.full_window_w,
                    self.full_window_h,
                )));
            }
            self.applied_compact_mode = self.compact_mode;
        }

        // Track window size & position for persistence on exit (when visible)
        if !self.hidden_to_tray {
            let (outer_rect, inner_rect) =
                ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
            if let Some(outer) = outer_rect {
                self.window_pos_x = Some(outer.min.x);
                self.window_pos_y = Some(outer.min.y);
            }
            if let Some(inner) = inner_rect {
                if inner.width() >= 220.0 && inner.height() >= 60.0 {
                    self.window_w = inner.width();
                    self.window_h = inner.height();
                }
            }
        }

        // Push current track info to Discord Rich Presence (non-blocking)
        let np = self.media.snapshot();
        let discord_state = if np.has_session && !np.title.is_empty() {
            if np.artist.is_empty() {
                format!("♫ {}", np.title)
            } else {
                format!("♫ {} — {}", np.title, np.artist)
            }
        } else if self.engine.is_some() {
            "Spatial audio active".to_string()
        } else {
            "Idle".to_string()
        };
        self.discord_rpc.update(DiscordConfig {
            enabled: self.discord_rpc_enabled,
            client_id: self.discord_client_id.clone(),
            details: if self.engine.is_some() && !self.bypass {
                "Listening in 8D on Orbit8D".to_string()
            } else {
                "Orbit8D — Real-Time 8D".to_string()
            },
            state_text: discord_state,
        });

        let mut needs_fast_repaint = self.engine.is_some();
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = pal.bg;
        visuals.widgets.inactive.bg_fill = pal.widget_bg;
        visuals.widgets.hovered.bg_fill = pal.widget_hover;
        visuals.selection.bg_fill = pal.accent_btn;
        ctx.set_visuals(visuals);

        let ustate_header = self.updater.state();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.bg))
            .show(ui, |ui| {
                // Custom frameless title bar with Tray button right beside Minimize
                self.draw_custom_title_bar(ui, &ctx, pal);

                if self.compact_mode {
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            needs_repaint_or(&mut needs_fast_repaint, self.draw_mini_player(ui, pal));
                        });
                    return;
                }

                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                            // Header (Devices toggle stays here; Theme & pane toggles inside Settings ⚙)
                            ui.horizontal(|ui| {
                                ui.heading(
                                    egui::RichText::new("Orbit8D")
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.label(
                                    egui::RichText::new(format!("v{APP_VERSION}"))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (badge, color) =
                                            if self.engine.is_some() && self.bypass {
                                                ("BYPASS", Color32::from_rgb(245, 180, 65))
                                            } else if self.engine.is_some() {
                                                ("LIVE", pal.accent)
                                            } else {
                                                ("IDLE", pal.text_muted)
                                            };
                                        ui.label(
                                            egui::RichText::new(format!("● {badge}"))
                                                .strong()
                                                .size(11.5)
                                                .color(color),
                                        );

                                        ui.toggle_value(&mut self.show_settings, "⚙");
                                        ui.toggle_value(&mut self.show_devices, "Devices");
                                        let mut mini_on = self.compact_mode;
                                        if ui
                                            .toggle_value(&mut mini_on, "Mini")
                                            .on_hover_text("Compact Mini Player (also toggles Always on top)")
                                            .changed()
                                        {
                                            self.set_compact_mode(mini_on);
                                        }

                                        if let UpdateState::Available { version, .. } =
                                            &ustate_header
                                        {
                                            let upd_btn = egui::Button::new(
                                                egui::RichText::new(format!("↑ v{version}"))
                                                    .size(10.5)
                                                    .strong()
                                                    .color(pal.accent),
                                            );
                                            if ui.add(upd_btn).clicked() {
                                                self.show_settings = true;
                                            }
                                        }
                                    },
                                );
                            });

                            if self.show_settings {
                                self.draw_settings_panel(ui, pal);
                            }

                            if self.show_now_playing {
                                needs_fast_repaint |= self.draw_now_playing(ui, pal);
                            }

                            if self.show_queue {
                                self.draw_spotify_queue(ui, pal);
                            }

                            // One-time Virtual Speaker banner
                            if !self.virtual_cable_installed {
                                egui::Frame::group(ui.style())
                                    .fill(Color32::from_rgb(46, 33, 18))
                                    .stroke(Stroke::new(1.0, Color32::from_rgb(196, 132, 52)))
                                    .corner_radius(10.0)
                                    .inner_margin(9.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(
                                                    "Virtual speaker driver missing.",
                                                )
                                                .color(Color32::from_rgb(252, 210, 138))
                                                .size(12.0),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new(
                                                                    "Install Virtual Speaker",
                                                                )
                                                                .strong()
                                                                .color(Color32::WHITE),
                                                            )
                                                            .fill(Color32::from_rgb(196, 118, 32)),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.launch_virtual_cable_installer();
                                                    }
                                                },
                                            );
                                        });
                                    });
                            }

                            // Audio Routing Card (Devices toggle stays in header)
                            if self.show_devices {
                                egui::Frame::group(ui.style())
                                    .fill(pal.card)
                                    .stroke(Stroke::new(1.0, pal.card_border))
                                    .corner_radius(10.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        let running = self.engine.is_some();

                                        ui.add_enabled_ui(!running, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label("Capture:");
                                                egui::ComboBox::from_id_salt("input_dev")
                                                    .width(ui.available_width() - 4.0)
                                                    .selected_text(&self.selected_input)
                                                    .show_ui(ui, |ui| {
                                                        for name in &self.devices.inputs {
                                                            ui.selectable_value(
                                                                &mut self.selected_input,
                                                                name.clone(),
                                                                name,
                                                            );
                                                        }
                                                    });
                                            });
                                            ui.horizontal(|ui| {
                                                ui.label("Output: ");
                                                egui::ComboBox::from_id_salt("output_dev")
                                                    .width(ui.available_width() - 4.0)
                                                    .selected_text(&self.selected_output)
                                                    .show_ui(ui, |ui| {
                                                        for name in &self.devices.outputs {
                                                            ui.selectable_value(
                                                                &mut self.selected_output,
                                                                name.clone(),
                                                                name,
                                                            );
                                                        }
                                                    });
                                            });
                                            ui.horizontal(|ui| {
                                                ui.label("Latency:");
                                                egui::ComboBox::from_id_salt("latency_mode")
                                                    .width(ui.available_width() - 4.0)
                                                    .selected_text(self.latency_mode.label())
                                                    .show_ui(ui, |ui| {
                                                        for mode in [
                                                            LatencyMode::UltraLow,
                                                            LatencyMode::Balanced,
                                                            LatencyMode::Safe,
                                                        ] {
                                                            ui.selectable_value(
                                                                &mut self.latency_mode,
                                                                mode,
                                                                mode.label(),
                                                            );
                                                        }
                                                    });
                                            });
                                            ui.checkbox(
                                                &mut self.auto_switch_windows_output,
                                                "Auto-switch Windows output (FxSound mode)",
                                            );
                                        });

                                        ui.horizontal(|ui| {
                                            let btn_label =
                                                if running { "Stop" } else { "Start 8D" };
                                            let btn_color = if running {
                                                Color32::from_rgb(200, 68, 76)
                                            } else {
                                                pal.accent_btn
                                            };
                                            let start_btn = egui::Button::new(
                                                egui::RichText::new(btn_label)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(btn_color)
                                            .min_size(Vec2::new(110.0, 28.0));

                                            if ui.add(start_btn).clicked() {
                                                self.toggle_engine();
                                            }

                                            if ui
                                                .add_enabled(!running, egui::Button::new("Refresh"))
                                                .clicked()
                                            {
                                                self.refresh_devices();
                                            }

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .toggle_value(
                                                            &mut self.bypass,
                                                            "Bypass (A/B)",
                                                        )
                                                        .changed()
                                                    {
                                                        self.sync_params();
                                                    }
                                                },
                                            );
                                        });
                                    });
                            } else {
                                self.draw_start_bypass_row(ui, pal);
                            }

                            if self.show_visualizer {
                                self.draw_orbit_visualizer(ui, pal);
                            }

                            if self.show_presets {
                                egui::Frame::group(ui.style())
                                    .fill(pal.card)
                                    .stroke(Stroke::new(1.0, pal.card_border))
                                    .corner_radius(10.0)
                                    .inner_margin(9.0)
                                    .show(ui, |ui| {
                                        let mut chosen: Option<DspPreset> = None;
                                        let active_is_custom = self
                                            .presets
                                            .iter()
                                            .any(|p| !p.built_in && p.name == self.active_preset);

                                        ui.horizontal(|ui| {
                                            ui.label("Preset:");
                                            egui::ComboBox::from_id_salt("preset_picker")
                                                .width(175.0)
                                                .selected_text(&self.active_preset)
                                                .show_ui(ui, |ui| {
                                                    for p in &self.presets {
                                                        let label = if p.built_in {
                                                            p.name.clone()
                                                        } else {
                                                            format!("★ {}", p.name)
                                                        };
                                                        if ui
                                                            .selectable_label(
                                                                self.active_preset == p.name,
                                                                label,
                                                            )
                                                            .clicked()
                                                        {
                                                            chosen = Some(p.clone());
                                                        }
                                                    }
                                                });

                                            if ui.button("Copy Code").clicked() {
                                                let code = self
                                                    .current_preset_snapshot(
                                                        self.active_preset.clone(),
                                                    )
                                                    .encode_share_code();
                                                ctx.copy_text(code);
                                                self.status_msg =
                                                    "Preset share code copied to clipboard."
                                                        .to_string();
                                                self.status_is_error = false;
                                            }

                                            if active_is_custom && ui.button("Delete").clicked() {
                                                self.delete_active_custom_preset();
                                            }
                                        });

                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.new_preset_name,
                                                )
                                                .hint_text("New custom preset name...")
                                                .desired_width(ui.available_width() - 62.0),
                                            );
                                            if ui.button("Save").clicked() {
                                                self.save_current_as_preset();
                                            }
                                        });

                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.import_preset_code,
                                                )
                                                .hint_text("Paste ORBIT8D:1:... code to import")
                                                .desired_width(ui.available_width() - 62.0),
                                            );
                                            if ui.button("Import").clicked() {
                                                self.import_preset_from_code();
                                            }
                                        });

                                        if let Some(p) = chosen {
                                            self.apply_preset(&p);
                                        }
                                    });
                            }

                            if self.show_dsp_controls {
                                egui::Frame::group(ui.style())
                                    .fill(pal.card)
                                    .stroke(Stroke::new(1.0, pal.card_border))
                                    .corner_radius(10.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        let mut changed = false;

                                        ui.horizontal(|ui| {
                                            ui.label("Shift Speed (Orbit):");
                                            changed |= ui
                                                .add(
                                                    egui::Slider::new(
                                                        &mut self.orbit_seconds,
                                                        2.0..=20.0,
                                                    )
                                                    .suffix(" s/loop")
                                                    .fixed_decimals(1),
                                                )
                                                .changed();
                                        });
                                        changed |= ui
                                            .checkbox(
                                                &mut self.reverse_direction,
                                                "Reverse direction",
                                            )
                                            .changed();

                                        ui.separator();

                                        ui.horizontal(|ui| {
                                            ui.label("Reverbance:        ");
                                            changed |= ui
                                                .add(
                                                    egui::Slider::new(
                                                        &mut self.reverb_mix,
                                                        0.0..=1.0,
                                                    )
                                                    .custom_formatter(|n, _| {
                                                        format!("{:.0}%", n * 100.0)
                                                    }),
                                                )
                                                .changed();
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Room Size:         ");
                                            changed |= ui
                                                .add(
                                                    egui::Slider::new(
                                                        &mut self.reverb_size,
                                                        0.20..=0.95,
                                                    )
                                                    .custom_formatter(|n, _| {
                                                        format!("{:.0}%", n * 100.0)
                                                    }),
                                                )
                                                .changed();
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("3D Depth (ITD/EQ): ");
                                            changed |= ui
                                                .add(
                                                    egui::Slider::new(&mut self.depth_3d, 0.0..=1.0)
                                                        .custom_formatter(|n, _| {
                                                            format!("{:.0}%", n * 100.0)
                                                        }),
                                                )
                                                .changed();
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Output Gain:       ");
                                            changed |= ui
                                                .add(
                                                    egui::Slider::new(
                                                        &mut self.output_gain,
                                                        0.0..=2.5,
                                                    )
                                                    .custom_formatter(|n, _| {
                                                        format!("{:.0}%", n * 100.0)
                                                    }),
                                                )
                                                .changed();
                                        });

                                        ui.separator();

                                        ui.horizontal(|ui| {
                                            changed |= ui
                                                .checkbox(
                                                    &mut self.dynamic_enabled,
                                                    "Dynamic 8D (reacts to bass & energy)",
                                                )
                                                .changed();
                                            if self.dynamic_enabled && self.dynamic_speed_enabled {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        ui.label(
                                                            egui::RichText::new(format!(
                                                                "{:.2}× speed",
                                                                self.telemetry.dynamic_speed_mult()
                                                            ))
                                                            .monospace()
                                                            .size(11.0)
                                                            .color(pal.accent),
                                                        );
                                                    },
                                                );
                                            }
                                        });
                                        ui.add_enabled_ui(self.dynamic_enabled, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label("Dynamic Intensity: ");
                                                changed |= ui
                                                    .add(
                                                        egui::Slider::new(
                                                            &mut self.dynamic_intensity,
                                                            0.0..=1.0,
                                                        )
                                                        .custom_formatter(|n, _| {
                                                            format!("{:.0}%", n * 100.0)
                                                        }),
                                                    )
                                                    .changed();
                                            });
                                            changed |= ui
                                                .checkbox(
                                                    &mut self.dynamic_speed_enabled,
                                                    "Dynamic shift speed (modulate orbit speed with music)",
                                                )
                                                .changed();
                                            ui.add_enabled_ui(self.dynamic_speed_enabled, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label("Speed Reactivity:  ");
                                                    changed |= ui
                                                        .add(
                                                            egui::Slider::new(
                                                                &mut self.dynamic_speed_depth,
                                                                0.0..=1.5,
                                                            )
                                                            .custom_formatter(|n, _| {
                                                                format!("{:.0}%", n * 100.0)
                                                            }),
                                                        )
                                                        .changed();
                                                });
                                            });
                                            changed |= ui
                                                .checkbox(
                                                    &mut self.dynamic_flip_enabled,
                                                    "Auto-flip direction on heavy bass drops",
                                                )
                                                .changed();
                                        });

                                        if changed {
                                            self.active_preset = "Custom".to_string();
                                            self.sync_params();
                                        }
                                    });
                            }

                            if self.show_meters {
                                self.draw_meters(ui, pal);
                            }

                            if self.show_status_bar {
                                let msg_color = if self.status_is_error {
                                    Color32::from_rgb(245, 108, 108)
                                } else {
                                    pal.text_muted
                                };
                                ui.label(
                                    egui::RichText::new(&self.status_msg)
                                        .size(11.5)
                                        .color(msg_color),
                                );

                                if self.engine.is_some() {
                                    let (in_sr, out_sr) = self.telemetry.sample_rates();
                                    let underruns = self.telemetry.underruns();
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "In {in_sr} Hz → Out {out_sr} Hz  |  Underruns: {underruns}"
                                        ))
                                        .monospace()
                                        .size(10.5)
                                        .color(pal.text_muted),
                                    );
                                }
                            }
                        });
                    });
            });

        if needs_fast_repaint {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else {
            // Keep polling tray events & media metadata gently even while idle
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
    }
}

fn needs_repaint_or(flag: &mut bool, v: bool) {
    *flag |= v;
}

fn main() -> eframe::Result<()> {
    let saved = load_settings();
    let icon = egui::IconData {
        rgba: ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    };

    let (init_w, init_h, min_w, min_h) = if saved.compact_mode {
        (460.0_f32, 108.0_f32, 250.0_f32, 72.0_f32)
    } else {
        (
            saved.window_w.clamp(380.0, 2560.0),
            saved.window_h.clamp(420.0, 1600.0),
            380.0_f32,
            420.0_f32,
        )
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Orbit8D — Real-Time 8D Audio")
        .with_decorations(false)
        .with_icon(icon)
        .with_inner_size([init_w, init_h])
        .with_min_inner_size([min_w, min_h]);

    if let (Some(x), Some(y)) = (saved.window_pos_x, saved.window_pos_y) {
        viewport = viewport.with_position([x, y]);
    }
    if saved.always_on_top {
        viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnTop);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Orbit8D",
        options,
        Box::new(move |cc| Ok(Box::new(Orbit8dApp::new(cc, saved)))),
    )
}
