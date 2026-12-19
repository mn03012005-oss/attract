use crate::app::{AppState, Screen};
use crate::data::models::{AimStyle, FinderWeights};
use crate::math::finder::analyze_runs;
use crate::math::sens::sens_from_cm360;
use crate::ui::{accent, card_frame, section_title};
use egui::{Color32, Stroke, Ui};
use egui_plot::{Line, Plot, PlotPoints, Points, Polygon, VLine};

pub fn render_setup(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Sensitivity Finder — Setup",
        "Stratified log-space exploration + adaptive refinement with realistic game guardrails",
    );

    let games = app.games.clone();
    let cur_game = app
        .find_game(&app.finder_draft.game_id)
        .cloned()
        .unwrap_or_else(|| games[0].clone());

    ui.columns(2, |cols| {
        card_frame().show(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Game & Hardware").strong().size(15.0));
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("finder_game")
                .selected_text(&cur_game.name)
                .show_ui(ui, |ui| {
                    for g in &games {
                        if ui
                            .selectable_value(&mut app.finder_draft.game_id, g.id.clone(), &g.name)
                            .clicked()
                        {
                            app.finder_draft.min_cm_per_360 = g.recommended_min_cm;
                            app.finder_draft.max_cm_per_360 = g.recommended_max_cm;
                            app.finder_draft.weights = if g.is_tactical {
                                FinderWeights::tactical()
                            } else {
                                FinderWeights::tracking()
                            };
                        }
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Mouse DPI");
                ui.add(egui::DragValue::new(&mut app.finder_draft.dpi).speed(50.0).range(100.0..=32000.0));
            });
            ui.horizontal(|ui| {
                ui.label("Aim Style");
                for st in [AimStyle::Arm, AimStyle::Hybrid, AimStyle::Wrist] {
                    if ui.selectable_label(app.finder_draft.aim_style == st, st.label()).clicked() {
                        app.finder_draft.aim_style = st;
                        let (lo, hi) = st.default_range_cm();
                        app.finder_draft.min_cm_per_360 = lo;
                        app.finder_draft.max_cm_per_360 = hi;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Mousepad Width (cm)");
                ui.add(egui::Slider::new(&mut app.finder_draft.mousepad_width_cm, 20.0..=100.0).suffix(" cm"));
            });
            ui.separator();
            ui.label(egui::RichText::new("Playable cm/360 Guardrails").strong());
            ui.horizontal(|ui| {
                ui.label("Min (fastest)");
                ui.add(egui::Slider::new(&mut app.finder_draft.min_cm_per_360, 10.0..=80.0).suffix(" cm"));
            });
            ui.horizontal(|ui| {
                ui.label("Max (slowest)");
                ui.add(egui::Slider::new(&mut app.finder_draft.max_cm_per_360, 15.0..=120.0).suffix(" cm"));
            });
            if app.finder_draft.max_cm_per_360 <= app.finder_draft.min_cm_per_360 + 2.0 {
                app.finder_draft.max_cm_per_360 = app.finder_draft.min_cm_per_360 + 5.0;
            }
            if app.finder_draft.max_cm_per_360 > app.finder_draft.mousepad_width_cm * 1.45 {
                ui.label(
                    egui::RichText::new("⚠ Slowest end exceeds comfortable 180° turn on your mousepad width.")
                        .size(11.5)
                        .color(Color32::from_rgb(255, 196, 86)),
                );
            }
        });

        card_frame().show(&mut cols[1], |ui| {
            ui.label(egui::RichText::new("Rounds & Optimization Weight").strong().size(15.0));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Exploration Rounds");
                ui.add(egui::Slider::new(&mut app.finder_draft.exploration_rounds, 5..=15));
            });
            ui.horizontal(|ui| {
                ui.label("Refinement Rounds");
                ui.add(egui::Slider::new(&mut app.finder_draft.refinement_rounds, 0..=8));
            });
            ui.horizontal(|ui| {
                ui.label("Round Duration");
                ui.add(egui::Slider::new(&mut app.finder_draft.round_duration_sec, 10.0..=45.0).suffix(" s"));
            });
            let total_sec = (app.finder_draft.exploration_rounds + app.finder_draft.refinement_rounds) as f32
                * app.finder_draft.round_duration_sec;
            ui.label(
                egui::RichText::new(format!("Estimated calibration time: {:.1} min", total_sec / 60.0))
                    .size(12.0)
                    .color(Color32::from_rgb(150, 165, 185)),
            );
            ui.separator();
            ui.label(egui::RichText::new("Scoring Preset").strong());
            ui.horizontal(|ui| {
                if ui.button("Tactical Flick").clicked() {
                    app.finder_draft.weights = FinderWeights::tactical();
                }
                if ui.button("Balanced").clicked() {
                    app.finder_draft.weights = FinderWeights::default();
                }
                if ui.button("Tracking-Heavy").clicked() {
                    app.finder_draft.weights = FinderWeights::tracking();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Tracking");
                ui.add(egui::Slider::new(&mut app.finder_draft.weights.flick_vs_tracking, 0.0..=1.0).show_value(false));
                ui.label("Flick");
            });
            ui.checkbox(&mut app.settings.hud.hide_sens_in_finder, "Hide exact cm/360 during rounds (blind test)");
        });
    });

    ui.add_space(12.0);
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Diagnostic Scenario Mix").strong().size(15.0));
        ui.add_space(4.0);
        let all_sc = app.all_scenarios();
        ui.horizontal_wrapped(|ui| {
            for sc in &all_sc {
                let mut selected = app.finder_draft.scenario_ids.contains(&sc.id);
                if ui.checkbox(&mut selected, format!("{} ({})", sc.name, sc.category.label())).changed() {
                    if selected {
                        if !app.finder_draft.scenario_ids.contains(&sc.id) {
                            app.finder_draft.scenario_ids.push(sc.id.clone());
                        }
                    } else if app.finder_draft.scenario_ids.len() > 1 {
                        app.finder_draft.scenario_ids.retain(|x| x != &sc.id);
                    }
                }
            }
        });
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if ui
            .button(egui::RichText::new("Launch Calibration").size(15.0).strong().color(acc))
            .clicked()
        {
            app.start_finder_session();
        }
        if !app.finder_sessions.is_empty() && ui.button("Open Advanced Results").clicked() {
            app.selected_finder_idx = app.finder_sessions.len() - 1;
            app.screen = Screen::FinderResults;
        }
    });
}

pub fn render_results(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Advanced Sensitivity Finder Results",
        "Inspect performance curves, toggle outlier runs, scrub convergence timeline, and tune weights live",
    );

    if app.finder_sessions.is_empty() {
        card_frame().show(ui, |ui| {
            ui.label("No Sensitivity Finder sessions yet.");
            if ui.button("Start Your First Calibration").clicked() {
                app.screen = Screen::FinderSetup;
            }
        });
        return;
    }

    let idx = app.selected_finder_idx.min(app.finder_sessions.len() - 1);
    ui.horizontal(|ui| {
        ui.label("Session:");
        egui::ComboBox::from_id_salt("finder_session_pick")
            .selected_text(format!(
                "{} ({} runs)",
                app.finder_sessions[idx].name,
                app.finder_sessions[idx].run_ids.len()
            ))
            .show_ui(ui, |ui| {
                for (i, s) in app.finder_sessions.iter().enumerate() {
                    if ui
                        .selectable_value(&mut app.selected_finder_idx, i, format!("{} ({} runs)", s.name, s.run_ids.len()))
                        .clicked()
                    {
                        app.finder_timeline_limit = usize::MAX;
                    }
                }
            });
        if ui.button("New Session").clicked() {
            app.screen = Screen::FinderSetup;
        }
    });

    let session = app.finder_sessions[idx].clone();
    let session_runs: Vec<_> = session
        .run_ids
        .iter()
        .filter_map(|rid| app.runs.iter().find(|r| &r.id == rid).cloned())
        .collect();

    if session_runs.is_empty() {
        ui.label("This session has no recorded runs yet.");
        return;
    }

    let total_n = session_runs.len();
    let mut tl = app.finder_timeline_limit.min(total_n).max(1);
    let session_run_refs: Vec<_> = session_runs.iter().collect();
    let analysis = analyze_runs(
        &session_run_refs,
        &app.finder_sessions[idx].config.weights,
        session.config.min_cm_per_360,
        session.config.max_cm_per_360,
        tl,
    );

    let game = app
        .find_game(&session.config.game_id)
        .cloned()
        .unwrap_or_else(|| app.games[0].clone());

    if let Some(ref a) = analysis {
        let rec_sens = sens_from_cm360(session.config.dpi, a.recommended_cm_per_360, game.yaw_deg_per_count);
        let dpi_mismatch = session_runs
            .iter()
            .any(|r| (r.dpi - session.config.dpi).abs() > 1.0);

        // Big, unmistakable post-calibration Hero Result Card
        ui.add_space(10.0);
        egui::Frame::new()
            .fill(Color32::from_rgb(18, 28, 38))
            .stroke(Stroke::new(2.0_f32, acc))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(22, 18))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("YOUR {} SENSITIVITY", game.name.to_uppercase()))
                                .size(12.5)
                                .strong()
                                .color(acc),
                        );
                        ui.label(
                            egui::RichText::new(format!("{rec_sens:.3}"))
                                .size(50.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.2} cm/360  ·  Sweet Spot {:.1}–{:.1} cm  ·  eDPI {:.0} @ {} DPI  ·  Confidence {:.0}% ({}/{} runs)",
                                a.recommended_cm_per_360,
                                a.sweet_spot_min_cm,
                                a.sweet_spot_max_cm,
                                rec_sens * session.config.dpi,
                                session.config.dpi as u32,
                                a.confidence,
                                a.included_runs,
                                a.total_runs
                            ))
                            .size(13.0)
                            .color(Color32::from_rgb(176, 196, 220)),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!("Copy {rec_sens:.3}"))
                                        .size(16.0)
                                        .strong()
                                        .color(Color32::BLACK),
                                )
                                .fill(acc)
                                .min_size(egui::Vec2::new(138.0, 44.0)),
                            )
                            .clicked()
                        {
                            ui.ctx().copy_text(format!("{rec_sens:.3}"));
                            app.notify(format!("Copied {rec_sens:.3} for {}", game.name));
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Apply to Profile").size(14.5).strong(),
                                )
                                .min_size(egui::Vec2::new(138.0, 44.0)),
                            )
                            .clicked()
                        {
                            let p = app.active_profile_mut();
                            p.active_cm_per_360 = a.recommended_cm_per_360;
                            p.dpi = session.config.dpi;
                            p.preferred_game_id = game.id.clone();
                            app.save_profiles();
                            if let Some(s) = app.finder_sessions.get_mut(idx) {
                                s.estimated_cm_per_360 = Some(a.recommended_cm_per_360);
                                s.sweet_spot_min_cm = Some(a.sweet_spot_min_cm);
                                s.sweet_spot_max_cm = Some(a.sweet_spot_max_cm);
                            }
                            app.save_finder_sessions();
                            app.notify(format!(
                                "Applied {:.2} cm/360 ({rec_sens:.3} in {})",
                                a.recommended_cm_per_360, game.name
                            ));
                        }
                    });
                });

                if dpi_mismatch {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Note: This older session was recorded with a mismatched profile DPI — re-run a fresh calibration in v0.1.1+ for exact 1:1 physical feel.",
                        )
                        .size(11.5)
                        .color(Color32::from_rgb(255, 198, 92)),
                    );
                }
            });

        ui.add_space(10.0);
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.finder_show_perf, "Performance");
                ui.checkbox(&mut app.finder_show_score, "Score");
                ui.checkbox(&mut app.finder_show_acc, "Accuracy");
                ui.checkbox(&mut app.finder_show_dev, "Deviation");
                ui.checkbox(&mut app.finder_show_band, "Confidence Band");
                ui.separator();
                ui.label("Timeline Round:");
                ui.add(egui::Slider::new(&mut tl, 1..=total_n));
                app.finder_timeline_limit = tl;
            });

            Plot::new("finder_curve_plot")
                .height(310.0)
                .x_axis_label("Sensitivity (cm/360)")
                .y_axis_label("Normalized Metric (0..1)")
                .include_y(0.0)
                .include_y(1.0)
                .show(ui, |plot_ui| {
                    // Confidence band polygon
                    if app.finder_show_band && a.curve.len() >= 2 {
                        let mut poly: Vec<[f64; 2]> = a
                            .curve
                            .iter()
                            .map(|pt| [pt.cm_per_360 as f64, pt.band_high as f64])
                            .collect();
                        for pt in a.curve.iter().rev() {
                            poly.push([pt.cm_per_360 as f64, pt.band_low as f64]);
                        }
                        plot_ui.polygon(
                            Polygon::new(PlotPoints::from(poly))
                                .fill_color(acc.linear_multiply(0.14))
                                .stroke(Stroke::NONE)
                                .name("Confidence Band"),
                        );
                    }

                    if app.finder_show_perf {
                        let pts: PlotPoints = a.curve.iter().map(|c| [c.cm_per_360 as f64, c.performance as f64]).collect();
                        plot_ui.line(Line::new(pts).color(acc).width(3.0_f32).name("Performance"));
                    }
                    if app.finder_show_score {
                        let pts: PlotPoints = a.curve.iter().map(|c| [c.cm_per_360 as f64, c.score_norm as f64]).collect();
                        plot_ui.line(Line::new(pts).color(Color32::from_rgb(108, 178, 255)).width(2.0_f32).name("Score"));
                    }
                    if app.finder_show_acc {
                        let pts: PlotPoints = a.curve.iter().map(|c| [c.cm_per_360 as f64, c.accuracy_norm as f64]).collect();
                        plot_ui.line(Line::new(pts).color(Color32::from_rgb(112, 232, 146)).width(2.0_f32).name("Accuracy"));
                    }
                    if app.finder_show_dev {
                        let pts: PlotPoints = a.curve.iter().map(|c| [c.cm_per_360 as f64, c.deviation_norm as f64]).collect();
                        plot_ui.line(Line::new(pts).color(Color32::from_rgb(255, 142, 110)).width(1.8_f32).name("Deviation"));
                    }

                    let active_pts: PlotPoints = a
                        .points
                        .iter()
                        .filter(|p| p.5)
                        .map(|p| [p.0 as f64, p.1 as f64])
                        .collect();
                    plot_ui.points(Points::new(active_pts).radius(4.5_f32).color(acc).name("Included Runs"));

                    let excl_pts: PlotPoints = a
                        .points
                        .iter()
                        .filter(|p| !p.5)
                        .map(|p| [p.0 as f64, p.1 as f64])
                        .collect();
                    plot_ui.points(
                        Points::new(excl_pts)
                            .radius(4.5_f32)
                            .color(Color32::from_rgb(140, 140, 150))
                            .name("Excluded Runs"),
                    );

                    plot_ui.vline(
                        VLine::new(a.recommended_cm_per_360 as f64)
                            .color(Color32::from_rgb(255, 224, 110))
                            .width(2.0_f32)
                            .name("Optimal cm/360"),
                    );
                });
        });
    }

    ui.add_space(10.0);
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Live Weight Tuning").strong().size(14.5));
        let w = &mut app.finder_sessions[idx].config.weights;
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Slider::new(&mut w.flick_vs_tracking, 0.0..=1.0).text("Track↔Flick"));
            ui.add(egui::Slider::new(&mut w.score_w, 0.0..=1.5).text("Score"));
            ui.add(egui::Slider::new(&mut w.accuracy_w, 0.0..=1.5).text("Acc"));
            ui.add(egui::Slider::new(&mut w.speed_w, 0.0..=1.5).text("TTK"));
            ui.add(egui::Slider::new(&mut w.control_w, 0.0..=1.5).text("Over/Under"));
            ui.add(egui::Slider::new(&mut w.smoothness_w, 0.0..=1.5).text("Smooth"));
            ui.add(egui::Slider::new(&mut w.deviation_w, 0.0..=1.5).text("Dev"));
        });
    });

    ui.add_space(10.0);
    let mut toggle_run_id: Option<String> = None;
    let mut replay_run_id: Option<String> = None;
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Calibration Runs (Toggle Outliers)").strong().size(14.5));
        egui::Grid::new("finder_runs_grid").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for h in ["Use", "#", "Scenario", "Sens", "cm/360", "Score", "Acc", "TTK", "Overshoot", "Smooth", "Dev", ""] {
                ui.label(egui::RichText::new(h).strong().color(Color32::from_rgb(150, 165, 185)));
            }
            ui.end_row();
            for (i, r) in session_runs.iter().enumerate() {
                let mut inc = r.included;
                if ui.checkbox(&mut inc, "").changed() {
                    toggle_run_id = Some(r.id.clone());
                }
                let r_sens = sens_from_cm360(session.config.dpi, r.cm_per_360, game.yaw_deg_per_count);
                ui.label(format!("{}", i + 1));
                ui.label(&r.scenario_name);
                ui.label(egui::RichText::new(format!("{r_sens:.3}")).strong().color(acc));
                ui.label(format!("{:.2}", r.cm_per_360));
                ui.label(format!("{:.0}", r.metrics.score));
                ui.label(format!("{:.1}%", r.metrics.accuracy * 100.0));
                ui.label(format!("{:.0}ms", r.metrics.ttk_ms));
                ui.label(format!("{:.2}°", r.metrics.overshoot_deg));
                ui.label(format!("{:.0}", r.metrics.smoothness));
                ui.label(format!("{:.2}°", r.metrics.path_deviation_deg));
                if r.has_replay && ui.small_button("Replay").clicked() {
                    replay_run_id = Some(r.id.clone());
                } else if !r.has_replay {
                    ui.label("-");
                }
                ui.end_row();
            }
        });
    });

    if let Some(id) = toggle_run_id {
        if let Some(r) = app.runs.iter_mut().find(|r| r.id == id) {
            r.included = !r.included;
        }
        app.save_runs();
    }
    if let Some(id) = replay_run_id {
        app.open_replay(&id);
    }
}
