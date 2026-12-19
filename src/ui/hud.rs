use crate::app::{AppState, PlayQueue};
use crate::ui::{accent, draw_crosshair};
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

pub fn render(ctx: &egui::Context, app: &mut AppState) {
    let Some(sim) = app.arena.as_ref() else {
        return;
    };
    let screen = ctx.screen_rect();
    let center = screen.center();
    let acc = accent(&app.settings.palette);
    let painter = ctx.layer_painter(egui::LayerId::background());

    // Crosshair (always centered during active play)
    if !app.play_paused {
        draw_crosshair(&painter, center, &app.settings.crosshair);
    }

    // Countdown overlay
    if sim.countdown > 0.0 && !app.play_paused {
        painter.text(
            Pos2::new(center.x, center.y - 68.0),
            Align2::CENTER_CENTER,
            format!("{:.1}", sim.countdown),
            egui::FontId::proportional(44.0),
            acc,
        );
        painter.text(
            Pos2::new(center.x, center.y - 30.0),
            Align2::CENTER_CENTER,
            format!("{}  —  Click when ready", sim.scenario.name),
            egui::FontId::proportional(16.0),
            Color32::from_rgb(225, 232, 244),
        );
    }

    // Top HUD pill bar
    let rem = (sim.scenario.duration_sec - sim.elapsed).max(0.0);
    let metrics_live = sim.finalize_metrics();
    egui::Area::new(egui::Id::new("hud_top"))
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 14.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(12, 16, 22, 195))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(60, 74, 98, 170)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(16, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&sim.scenario.name).strong().color(Color32::WHITE));
                        if let Some(queue) = &app.play_queue {
                            let label = match queue {
                                PlayQueue::Finder { current_idx, total, is_refinement, .. } => {
                                    let phase = if *is_refinement { "Refine" } else { "Explore" };
                                    format!("Finder {phase} {}/{}", current_idx + 1, total)
                                }
                                PlayQueue::Playlist { name, current_idx, scenario_ids } => {
                                    format!("{name} {}/{}", current_idx + 1, scenario_ids.len())
                                }
                                PlayQueue::Single => "Practice".into(),
                            };
                            ui.separator();
                            ui.label(egui::RichText::new(label).color(acc));
                        }
                        if app.settings.hud.show_timer {
                            ui.separator();
                            ui.label(egui::RichText::new(format!("{rem:.1}s")).strong().color(Color32::WHITE));
                        }
                        if app.settings.hud.show_score {
                            ui.separator();
                            ui.label(format!("Score {:.0}", metrics_live.score));
                        }
                        if app.settings.hud.show_accuracy {
                            ui.separator();
                            ui.label(format!("Acc {:.1}%", metrics_live.accuracy * 100.0));
                        }
                        if sim.scenario.show_head_line {
                            ui.separator();
                            let h_col = if sim.pitch_deg.abs() <= 1.5 {
                                Color32::from_rgb(90, 240, 165)
                            } else {
                                Color32::from_rgb(255, 198, 92)
                            };
                            ui.label(egui::RichText::new(format!("H-Line {:+.1}°", sim.pitch_deg)).color(h_col));
                        }
                        let is_finder = matches!(app.play_queue, Some(PlayQueue::Finder { .. }));
                        if !(is_finder && app.settings.hud.hide_sens_in_finder) {
                            ui.separator();
                            ui.label(format!("{:.1} cm/360", sim.cm_per_360));
                        } else {
                            ui.separator();
                            ui.label(egui::RichText::new("Blind Sens").color(Color32::from_rgb(160, 175, 198)));
                        }
                    });
                });
        });

    // Bottom-right FPS / polling Hz telemetry
    if app.settings.hud.show_fps || app.settings.hud.show_polling_hz {
        egui::Area::new(egui::Id::new("hud_perf"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-14.0, -12.0))
            .show(ctx, |ui| {
                let mut parts = Vec::new();
                if app.settings.hud.show_fps {
                    parts.push(format!("{:.0} FPS", app.fps_smoothed));
                }
                if app.settings.hud.show_polling_hz {
                    parts.push(format!("{:.0} Hz", app.polling_hz_smoothed));
                }
                ui.label(
                    egui::RichText::new(parts.join("  ·  "))
                        .size(12.0)
                        .color(Color32::from_rgba_unmultiplied(180, 196, 218, 200)),
                );
            });
    }

    // Hint bottom-left
    if !app.play_paused {
        painter.text(
            Pos2::new(16.0, screen.height() - 18.0),
            Align2::LEFT_CENTER,
            "ESC Pause   ·   R Restart",
            egui::FontId::proportional(12.0),
            Color32::from_rgba_unmultiplied(170, 184, 205, 170),
        );
    }

    // Pause overlay
    if app.play_paused {
        let mut action = None;
        painter.rect_filled(Rect::from_min_max(screen.min, screen.max), 0.0, Color32::from_rgba_unmultiplied(8, 10, 14, 155));
        egui::Window::new("Paused")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(240.0);
                if ui.button("Resume (Esc)").clicked() {
                    action = Some("resume");
                }
                if ui.button("Restart Round (R)").clicked() {
                    action = Some("restart");
                }
                if matches!(app.play_queue, Some(PlayQueue::Finder { .. } | PlayQueue::Playlist { .. }))
                    && ui.button("Skip Round").clicked()
                {
                    action = Some("skip");
                }
                ui.separator();
                if ui.button("Quit to Menu").clicked() {
                    action = Some("quit");
                }
            });

        match action {
            Some("resume") => app.set_paused(false),
            Some("restart") => app.restart_current_round(),
            Some("skip") => app.skip_current_round(),
            Some("quit") => app.abort_play_to_menu(),
            _ => {}
        }
    }
}
