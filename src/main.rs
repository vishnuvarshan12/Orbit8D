#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod dsp;
mod params;
mod win_audio_switch;

use std::sync::Arc;

use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use audio::{list_devices, suggest_input, suggest_output, AudioEngine, DeviceList, LatencyMode};
use params::{AtomicParams, AudioTelemetry};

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
        let devices = list_devices();
        let selected_input = suggest_input(&devices).unwrap_or_default();
        let selected_output = suggest_output(&devices).unwrap_or_default();
        let virtual_cable_installed = selected_input.to_lowercase().contains("cable output")
            || devices
                .inputs
                .iter()
                .any(|n| n.to_lowercase().contains("cable output"));

        let params = Arc::new(AtomicParams::default());
        let telemetry = Arc::new(AudioTelemetry::default());

        let status_msg = if virtual_cable_installed {
            "Virtual speaker ready. Press Start 8D — Windows output auto-switches & restores on Stop."
                .to_string()
        } else {
            "One-time setup needed: click 'Install Virtual Speaker' above for FxSound-style routing."
                .to_string()
        };

        Self {
            devices,
            selected_input,
            selected_output,
            latency_mode: LatencyMode::UltraLow,
            engine: None,
            status_msg,
            status_is_error: false,
            virtual_cable_installed,
            auto_switch_windows_output: true,
            saved_default_output_id: None,
            params,
            telemetry,
            orbit_seconds: 8.0,
            reverb_mix: 0.32,
            reverb_size: 0.78,
            depth_3d: 0.75,
            dynamic_enabled: true,
            dynamic_speed_enabled: true,
            dynamic_speed_depth: 1.0,
            dynamic_flip_enabled: true,
            dynamic_intensity: 0.70,
            output_gain: 1.0,
            reverse_direction: false,
            bypass: false,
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
            if !self.status_is_error {
                self.status_msg = "Stopped. Windows default output restored.".to_string();
            }
            return;
        }

        // FxSound-style auto-switch: remember real headphones, switch Windows default -> CABLE Input.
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
                // Always restore default output if stream start failed.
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

    fn draw_orbit_visualizer(&self, ui: &mut egui::Ui) {
        let desired = Vec2::new(ui.available_width(), 196.0);
        let (rect, _resp) = ui.allocate_exact_size(desired, Sense::hover());
        let p = ui.painter();

        let bg = Color32::from_rgb(16, 19, 26);
        let accent = if self.bypass {
            Color32::from_rgb(245, 180, 65)
        } else if self.engine.is_some() {
            Color32::from_rgb(56, 210, 255)
        } else {
            Color32::from_rgb(100, 114, 136)
        };

        p.rect_filled(rect, 12.0, bg);
        p.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0, Color32::from_rgb(38, 46, 62)),
            StrokeKind::Inside,
        );

        let center = rect.center();
        let radius = 68.0_f32;

        // Concentric radar rings
        p.circle_stroke(center, radius, Stroke::new(1.2, Color32::from_rgb(42, 54, 74)));
        p.circle_stroke(
            center,
            radius * 0.55,
            Stroke::new(1.0, Color32::from_rgb(30, 38, 52)),
        );

        // Crosshair labels
        let label_color = Color32::from_rgb(112, 126, 150);
        let font = egui::FontId::proportional(11.0);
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

        // Stylized listener head + headphone cups in center
        p.circle_filled(center, 15.0, Color32::from_rgb(32, 40, 54));
        p.circle_stroke(center, 15.0, Stroke::new(1.5, Color32::from_rgb(76, 94, 124)));
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(-16.0, 0.0), Vec2::new(5.0, 14.0)),
            2.0,
            accent,
        );
        p.rect_filled(
            Rect::from_center_size(center + Vec2::new(16.0, 0.0), Vec2::new(5.0, 14.0)),
            2.0,
            accent,
        );

        // Live orbiting sound orb + subtle trail
        let angle = self.telemetry.angle_rad();
        let energy = self.telemetry.energy();
        let pulse = self.telemetry.bass_pulse();
        let dir = if self.reverse_direction { 1.0 } else { -1.0 };

        for i in (1..=10).rev() {
            let a = angle + dir * (i as f32 * 0.11);
            let pt = Pos2::new(
                center.x + a.sin() * radius,
                center.y - a.cos() * radius,
            );
            let alpha = ((11 - i) as f32 / 11.0 * 110.0) as u8;
            let trail_col =
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha);
            p.circle_filled(pt, 3.0 + (11 - i) as f32 * 0.35, trail_col);
        }

        let orb_pos = Pos2::new(
            center.x + angle.sin() * radius,
            center.y - angle.cos() * radius,
        );
        let orb_r = 7.5 + pulse * 6.0 + energy * 4.0;
        let glow = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 55);
        p.line_segment([center, orb_pos], Stroke::new(1.2, glow));
        p.circle_filled(orb_pos, orb_r + 7.0, glow);
        p.circle_filled(orb_pos, orb_r, accent);
        p.circle_filled(orb_pos, (orb_r * 0.42).max(2.0), Color32::WHITE);

        // Corner indicator for Dynamic 8D angle / speed multiplier
        let speed_mult = self.telemetry.dynamic_speed_mult();
        let deg = angle.to_degrees().rem_euclid(360.0);
        p.text(
            rect.left_top() + Vec2::new(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            format!("{deg:>3.0}°"),
            egui::FontId::monospace(11.0),
            Color32::from_rgb(150, 165, 188),
        );
        p.text(
            rect.right_top() + Vec2::new(-12.0, 10.0),
            egui::Align2::RIGHT_TOP,
            format!("{speed_mult:.2}×"),
            egui::FontId::monospace(11.0),
            if self.dynamic_enabled && self.engine.is_some() {
                accent
            } else {
                Color32::from_rgb(120, 134, 156)
            },
        );
    }

    fn draw_meters(&self, ui: &mut egui::Ui) {
        let (pl, pr) = self.telemetry.peaks();
        let draw_bar = |ui: &mut egui::Ui, label: &str, level: f32| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(label).monospace().size(11.0));
                let desired = Vec2::new(ui.available_width(), 8.0);
                let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 3.0, Color32::from_rgb(28, 34, 46));
                let fill_w = rect.width() * level.clamp(0.0, 1.0);
                let col = if level > 0.92 {
                    Color32::from_rgb(245, 86, 86)
                } else if level > 0.72 {
                    Color32::from_rgb(245, 198, 72)
                } else {
                    Color32::from_rgb(56, 210, 255)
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
        // Guarantee we always restore the user's real headphones when closing the app.
        self.engine = None;
        self.restore_windows_output();
    }
}

impl eframe::App for Orbit8dApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx();
        if self.engine.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(12, 14, 20);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 33, 45);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 46, 62);
        ctx.set_visuals(visuals);

        egui::CentralPanel::default().show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

            // Header
            ui.horizontal(|ui| {
                ui.heading(
                    egui::RichText::new("Orbit8D")
                        .strong()
                        .color(Color32::from_rgb(232, 240, 252)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (badge, color) = if self.engine.is_some() && self.bypass {
                        ("BYPASS", Color32::from_rgb(245, 180, 65))
                    } else if self.engine.is_some() {
                        ("LIVE", Color32::from_rgb(56, 210, 255))
                    } else {
                        ("IDLE", Color32::from_rgb(120, 134, 156))
                    };
                    ui.label(
                        egui::RichText::new(format!("● {badge}"))
                            .strong()
                            .size(12.0)
                            .color(color),
                    );
                });
            });

            // One-time Virtual Speaker banner (only shown when VB-CABLE isn't installed yet)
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

            // Audio Routing Card
            egui::Frame::group(ui.style())
                .fill(Color32::from_rgb(19, 23, 32))
                .stroke(Stroke::new(1.0, Color32::from_rgb(38, 46, 62)))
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
                            Color32::from_rgb(24, 148, 194)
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

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.toggle_value(&mut self.bypass, "Bypass (A/B)").changed() {
                                self.sync_params();
                            }
                        });
                    });
                });

            // Live 2D Orbit Visualizer
            self.draw_orbit_visualizer(ui);

            // DSP Controls Card
            egui::Frame::group(ui.style())
                .fill(Color32::from_rgb(19, 23, 32))
                .stroke(Stroke::new(1.0, Color32::from_rgb(38, 46, 62)))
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
                            .checkbox(&mut self.dynamic_enabled, "Dynamic 8D (reacts to bass & energy)")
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
                                        .color(Color32::from_rgb(56, 210, 255)),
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
                                        egui::Slider::new(&mut self.dynamic_speed_depth, 0.0..=1.5)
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
                        self.sync_params();
                    }
                });

            // Level Meters
            self.draw_meters(ui);

            // Footer status & sample rates
            let msg_color = if self.status_is_error {
                Color32::from_rgb(245, 108, 108)
            } else {
                Color32::from_rgb(132, 146, 170)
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
                    .color(Color32::from_rgb(96, 110, 134)),
                );
            }
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Orbit8D — Real-Time 8D Audio")
            .with_inner_size([465.0, 810.0])
            .with_min_inner_size([420.0, 740.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Orbit8D",
        options,
        Box::new(|cc| Ok(Box::new(Orbit8dApp::new(cc)))),
    )
}
