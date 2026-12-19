use crate::app::AppState;
use crate::engine::arena::world_to_angles;
use crate::ui::{accent, card_frame, kpi_card, section_title};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use egui_plot::{Bar, BarChart, Plot};
use glam::Vec3;

pub fn render(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Replay & Path Analysis",
        "Scrub any saved run, compare actual vs. ideal mouse path, and inspect per-shot overshoot/TTK",
    );

    let runs_with_replay: Vec<_> = app.runs.iter().rev().filter(|r| r.has_replay).cloned().collect();
    if runs_with_replay.is_empty() {
        card_frame().show(ui, |ui| {
            ui.label("No recorded replays yet. Play any scenario or Finder round to record full telemetry replays.");
        });
        return;
    }

    let cur_label = app
        .active_replay
        .as_ref()
        .map(|r| format!("{} · {:.2} cm/360", r.scenario_name, r.cm_per_360))
        .unwrap_or_else(|| "Select a run...".into());

    let mut pick_id: Option<String> = None;
    ui.horizontal(|ui| {
        ui.label("Run:");
        egui::ComboBox::from_id_salt("replay_picker")
            .selected_text(cur_label)
            .width(340.0)
            .show_ui(ui, |ui| {
                for r in &runs_with_replay {
                    let lbl = format!(
                        "{} · {:.2} cm · Score {:.0} · Acc {:.0}%",
                        r.scenario_name,
                        r.cm_per_360,
                        r.metrics.score,
                        r.metrics.accuracy * 100.0
                    );
                    if ui.selectable_label(app.active_replay.as_ref().map(|x| x.run_id.as_str()) == Some(&r.id), lbl).clicked() {
                        pick_id = Some(r.id.clone());
                    }
                }
            });
    });
    if let Some(id) = pick_id {
        app.open_replay(&id);
    }

    if app.active_replay.is_none() {
        app.open_replay(&runs_with_replay[0].id);
    }

    let Some(replay) = app.active_replay.clone() else {
        return;
    };

    if let Some(rec) = app.runs.iter().find(|r| r.id == replay.run_id) {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            kpi_card(ui, "Score", &format!("{:.0}", rec.metrics.score), "", acc);
            kpi_card(ui, "Accuracy", &format!("{:.1}%", rec.metrics.accuracy * 100.0), &format!("{}/{} hits", rec.metrics.hits, rec.metrics.shots), Color32::WHITE);
            kpi_card(ui, "Median TTK", &format!("{:.0} ms", rec.metrics.ttk_ms), "", Color32::WHITE);
            kpi_card(ui, "Overshoot", &format!("{:.2}°", rec.metrics.overshoot_deg), &format!("{:.0}% rate", rec.metrics.overshoot_rate * 100.0), Color32::from_rgb(255, 168, 110));
            kpi_card(ui, "Smoothness", &format!("{:.0}/100", rec.metrics.smoothness), &format!("Dev {:.2}°", rec.metrics.path_deviation_deg), Color32::WHITE);
        });
    }

    // Playback controls
    ui.add_space(8.0);
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button(if app.replay_playing { "Pause" } else { "Play" }).clicked() {
                app.replay_playing = !app.replay_playing;
            }
            if ui.button("Restart").clicked() {
                app.replay_time = 0.0;
            }
            ui.label("Speed:");
            for sp in [0.25f32, 0.5, 1.0, 1.5, 2.0] {
                if ui.selectable_label((app.replay_speed - sp).abs() < 0.01, format!("{sp}×")).clicked() {
                    app.replay_speed = sp;
                }
            }
            ui.separator();
            ui.checkbox(&mut app.replay_show_ideal, "Ideal Path");
            ui.checkbox(&mut app.replay_show_events, "Hit/Miss Markers");
        });
        ui.add(egui::Slider::new(&mut app.replay_time, 0.0..=replay.duration_sec.max(0.1)).suffix(" s"));

        // 2D angular mouse-path viewport
        let desired = Vec2::new(ui.available_width(), 320.0);
        let (rect, _resp) = ui.allocate_exact_size(desired, Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 8.0, Color32::from_rgb(10, 13, 18));
        p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(42, 52, 70)), egui::StrokeKind::Inside);

        let yaw_span = 46.0f32;
        let pitch_span = 26.0f32;
        let map_pt = |yaw: f32, pitch: f32| -> Pos2 {
            let nx = (0.5 - yaw / yaw_span).clamp(0.0, 1.0);
            let ny = (0.5 - pitch / pitch_span).clamp(0.0, 1.0);
            Pos2::new(rect.left() + nx * rect.width(), rect.top() + ny * rect.height())
        };

        // Subtle angle grid
        for deg in [-40, -20, 0, 20, 40] {
            let x = map_pt(deg as f32, 0.0).x;
            p.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                Stroke::new(1.0_f32, Color32::from_rgb(24, 31, 44)),
            );
        }
        for deg in [-15, 0, 15] {
            let y = map_pt(0.0, deg as f32).y;
            p.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                Stroke::new(1.0_f32, Color32::from_rgb(24, 31, 44)),
            );
        }

        // Find sample index at current replay_time
        let sample_idx = replay
            .samples
            .iter()
            .position(|s| s.t >= app.replay_time)
            .unwrap_or_else(|| replay.samples.len().saturating_sub(1));

        // Draw trailing mouse path (~1.8s window)
        let trail_start_t = (app.replay_time - 1.8).max(0.0);
        let trail: Vec<_> = replay.samples[..=sample_idx]
            .iter()
            .filter(|s| s.t >= trail_start_t)
            .collect();

        if app.replay_show_ideal {
            for w in trail.windows(2) {
                if let (Some(y0), Some(p0), Some(y1), Some(p1)) = (
                    w[0].primary_target_yaw_deg,
                    w[0].primary_target_pitch_deg,
                    w[1].primary_target_yaw_deg,
                    w[1].primary_target_pitch_deg,
                ) {
                    p.line_segment(
                        [map_pt(y0, p0), map_pt(y1, p1)],
                        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 210, 95, 110)),
                    );
                }
            }
        }

        for w in trail.windows(2) {
            let col = if w[1].on_target {
                Color32::from_rgb(90, 240, 165)
            } else {
                acc
            };
            p.line_segment(
                [map_pt(w[0].yaw_deg, w[0].pitch_deg), map_pt(w[1].yaw_deg, w[1].pitch_deg)],
                Stroke::new(2.0_f32, col),
            );
        }

        // Current snapshot targets & crosshair
        if let Some(cur) = replay.samples.get(sample_idx) {
            for t in &cur.targets {
                let (ty, tp, r_deg) = world_to_angles(Vec3::from_array(t.pos), t.radius);
                let center = map_pt(ty, tp);
                let px_r = (r_deg / pitch_span * rect.height()).max(4.0);
                p.circle_filled(center, px_r, Color32::from_rgba_unmultiplied(45, 226, 204, 150));
                p.circle_stroke(center, px_r, Stroke::new(1.5_f32, Color32::WHITE));
            }
            let ch = map_pt(cur.yaw_deg, cur.pitch_deg);
            p.circle_stroke(ch, 6.0, Stroke::new(2.0_f32, Color32::from_rgb(255, 235, 120)));
            p.circle_filled(ch, 2.0, Color32::WHITE);
        }

        if app.replay_show_events {
            for ev in replay.events.iter().filter(|e| e.t <= app.replay_time && e.t >= trail_start_t) {
                let pt = map_pt(ev.yaw_deg, ev.pitch_deg);
                let col = if ev.kill {
                    Color32::from_rgb(95, 255, 160)
                } else if ev.hit {
                    Color32::from_rgb(255, 225, 95)
                } else {
                    Color32::from_rgb(255, 95, 105)
                };
                p.circle_filled(pt, 3.8, col);
            }
        }

        // Legend overlay
        let _ = Rect::from_min_size(rect.min, Vec2::ZERO);
        p.text(
            Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
            egui::Align2::LEFT_TOP,
            "Cyan/Green = Actual Path   ·   Gold = Target Path   ·   Red Dot = Miss",
            egui::FontId::proportional(11.5),
            Color32::from_rgb(175, 190, 212),
        );
    });

    // Shot breakdown chart
    let kill_events: Vec<_> = replay.events.iter().filter(|e| e.kill).collect();
    if !kill_events.is_empty() {
        ui.add_space(10.0);
        card_frame().show(ui, |ui| {
            ui.label(egui::RichText::new("Per-Kill Time-to-Target (ms) & Overshoot").strong().size(14.5));
            Plot::new("replay_ttk_bars")
                .height(175.0)
                .x_axis_label("Kill #")
                .y_axis_label("TTK (ms)")
                .show(ui, |plot_ui| {
                    let bars: Vec<Bar> = kill_events
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let col = if e.overshoot_deg > 1.2 {
                                Color32::from_rgb(255, 128, 95)
                            } else {
                                acc
                            };
                            Bar::new((i + 1) as f64, e.ttk_ms as f64).fill(col).width(0.65)
                        })
                        .collect();
                    plot_ui.bar_chart(BarChart::new(bars).name("TTK (ms)"));
                });
        });
    }
}
