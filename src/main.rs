#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod dsp;
mod media;
mod params;
mod presets;
mod theme;
mod win_audio_switch;

use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use audio::{list_devices, suggest_input, suggest_output, AudioEngine, DeviceList, LatencyMode};
use config::{load_settings, save_settings, SavedSettings};
use media::{MediaCommand, MediaController};
use params::{AtomicParams, AudioTelemetry};
use presets::{built_in_presets, load_custom_presets, save_custom_presets, DspPreset};
use theme::ThemeId;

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

    // Themes & Now Playing (Spotify / Windows SMTC)
    theme: ThemeId,
    show_now_playing: bool,
    show_devices: bool,
    media: MediaController,

    // Presets
    presets: Vec<DspPreset>,
    active_preset: String,
    new_preset_name: String,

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
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let saved = load_settings();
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

        let status_msg = if virtual_cable_installed {
            "Virtual speaker ready. Press Start 8D — Windows output auto-switches & restores on Stop."
                .to_string()
        } else {
            "One-time setup needed: click 'Install Virtual Speaker' above for FxSound-style routing."
                .to_string()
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
            theme: saved.theme,
            show_now_playing: saved.show_now_playing,
            show_devices: saved.show_devices,
            media,
            presets,
            active_preset: saved.active_preset,
            new_preset_name: String::new(),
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
            show_devices: self.show_devices,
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
        if self.presets.iter().any(|p| p.built_in && p.name.eq_ignore_ascii_case(&name)) {
            self.status_msg = "Choose a different name (built-in preset exists).".to_string();
            self.status_is_error = true;
            return;
        }

        let new_p = DspPreset {
            name: name.clone(),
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
        };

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
                                self.saved_default_output_id = Some(prev_id);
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
            std::process::Command::new("cmd")
                .args(["/C", "start", "", "https://vb-audio.com/Cable/"])
                .spawn()
                .is_ok()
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

    fn draw_now_playing(&self, ui: &mut egui::Ui, pal: theme::ThemePalette) {
        let info = self.media.snapshot();
        egui::Frame::group(ui.style())
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.card_border))
            .corner_radius(10.0)
            .inner_margin(9.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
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
                            ui.label(
                                egui::RichText::new(title)
                                    .strong()
                                    .size(13.0)
                                    .color(pal.text_primary),
                            );
                            if !info.artist.is_empty() {
                                ui.label(
                                    egui::RichText::new(&info.artist)
                                        .size(11.5)
                                        .color(pal.text_muted),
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
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(pal.radar_ring.r(), pal.radar_ring.g(), pal.radar_ring.b(), 150)),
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
            center + Vec2::new(-radius - 16.0, 0.0),
            egui::Align2::CENTER_CENTER,
            "L",
            font.clone(),
            label_color,
        );
        p.text(
            center + Vec2::new(radius + 16.0, 0.0),
            egui::Align2::CENTER_CENTER,
            "R",
            font,
            label_color,
        );

        // Stylized listener head + headphone cups
        p.circle_filled(center, 14.0, pal.widget_bg);
        p.circle_stroke(center, 14.0, Stroke::new(1.5, pal.radar_ring));
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(-15.0, 0.0), Vec2::new(5.0, 13.0)),
            2.0,
            accent,
        );
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(15.0, 0.0), Vec2::new(5.0, 13.0)),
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
            p.circle_filled(pt, 2.8 + (11 - i) as f32 * 0.34, trail_col);
        }

        let orb_pos = Pos2::new(
            center.x + angle.sin() * radius,
            center.y - angle.cos() * radius,
        );
        let orb_r = 7.0 + pulse * 5.8 + energy * 3.8;
        let glow = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 55);
        p.line_segment([center, orb_pos], Stroke::new(1.2, glow));
        p.circle_filled(orb_pos, orb_r + 6.5, glow);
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
        let ctx = ui.ctx();

        if self.engine.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else if self.show_now_playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(450));
        }

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = pal.bg;
        visuals.widgets.inactive.bg_fill = pal.widget_bg;
        visuals.widgets.hovered.bg_fill = pal.widget_hover;
        visuals.selection.bg_fill = pal.accent_btn;
        ctx.set_visuals(visuals);

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                // Header
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("Orbit8D")
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (badge, color) = if self.engine.is_some() && self.bypass {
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

                        ui.toggle_value(&mut self.show_devices, "Devices");
                        ui.toggle_value(&mut self.show_now_playing, "♫");

                        egui::ComboBox::from_id_salt("theme_picker")
                            .width(116.0)
                            .selected_text(self.theme.name())
                            .show_ui(ui, |ui| {
                                for t in ThemeId::ALL {
                                    ui.selectable_value(&mut self.theme, t, t.name());
                                }
                            });
                    });
                });

                // Optional Spotify / Now Playing bar (hideable via ♫ button)
                if self.show_now_playing {
                    self.draw_now_playing(ui, pal);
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
                                    egui::RichText::new("Virtual speaker driver missing.")
                                        .color(Color32::from_rgb(252, 210, 138))
                                        .size(12.0),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Install Virtual Speaker")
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

                // Audio Routing Card (hideable via 'Devices' toggle in header)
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

                            if ui.add_enabled(!running, egui::Button::new("Refresh")).clicked() {
                                self.refresh_devices();
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.toggle_value(&mut self.bypass, "Bypass (A/B)").changed() {
                                        self.sync_params();
                                    }
                                },
                            );
                        });
                    });

                } else {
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

                // Live 2D Orbit Visualizer
                self.draw_orbit_visualizer(ui, pal);

                // Presets Card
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
                                .width(190.0)
                                .selected_text(&self.active_preset)
                                .show_ui(ui, |ui| {
                                    for p in &self.presets {
                                        let label = if p.built_in {
                                            p.name.clone()
                                        } else {
                                            format!("★ {}", p.name)
                                        };
                                        if ui
                                            .selectable_label(self.active_preset == p.name, label)
                                            .clicked()
                                        {
                                            chosen = Some(p.clone());
                                        }
                                    }
                                });

                            if active_is_custom && ui.button("Delete").clicked() {
                                self.delete_active_custom_preset();
                            }
                        });

                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_preset_name)
                                    .hint_text("New custom preset name...")
                                    .desired_width(ui.available_width() - 62.0),
                            );
                            if ui.button("Save").clicked() {
                                self.save_current_as_preset();
                            }
                        });

                        if let Some(p) = chosen {
                            self.apply_preset(&p);
                        }
                    });

                // DSP Controls Card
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
                                    egui::Slider::new(&mut self.orbit_seconds, 2.0..=20.0)
                                        .suffix(" s/loop")
                                        .fixed_decimals(1),
                                )
                                .changed();
                        });
                        changed |= ui
                            .checkbox(&mut self.reverse_direction, "Reverse direction")
                            .changed();

                        ui.separator();

                        ui.horizontal(|ui| {
                            ui.label("Reverbance:        ");
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut self.reverb_mix, 0.0..=1.0)
                                        .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
                                )
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Room Size:         ");
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut self.reverb_size, 0.20..=0.95)
                                        .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
                                )
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label("3D Depth (ITD/EQ): ");
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut self.depth_3d, 0.0..=1.0)
                                        .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
                                )
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Output Gain:       ");
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut self.output_gain, 0.0..=1.5)
                                        .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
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
                                    egui::Layout::right_to_left(egui::Align::Center),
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
                                        egui::Slider::new(&mut self.dynamic_intensity, 0.0..=1.0)
                                            .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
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
                                            .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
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

                // Level Meters
                self.draw_meters(ui, pal);

                // Footer status & sample rates
                let msg_color = if self.status_is_error {
                    Color32::from_rgb(245, 108, 108)
                } else {
                    pal.text_muted
                };
                ui.label(egui::RichText::new(&self.status_msg).size(11.5).color(msg_color));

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
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let icon = egui::IconData {
        rgba: ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Orbit8D — Real-Time 8D Audio")
            .with_icon(icon)
            .with_inner_size([480.0, 820.0])
            .with_min_inner_size([420.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Orbit8D",
        options,
        Box::new(|cc| Ok(Box::new(Orbit8dApp::new(cc)))),
    )
}
