use crate::app::{AppState, PracticeTab, Screen};
use crate::data::models::{Difficulty, ScenarioCategory};
use crate::math::sens::sens_from_cm360;
use crate::ui::{accent, card_frame, kpi_card, section_title};
use egui::{Color32, Ui};
use egui_plot::{Bar, BarChart, Plot};

fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn rank_tier(score_0_100: f32) -> (&'static str, Color32) {
    if score_0_100 >= 90.0 {
        ("Grandmaster", Color32::from_rgb(255, 110, 145))
    } else if score_0_100 >= 80.0 {
        ("Master", Color32::from_rgb(198, 125, 255))
    } else if score_0_100 >= 70.0 {
        ("Diamond", Color32::from_rgb(95, 195, 255))
    } else if score_0_100 >= 58.0 {
        ("Emerald", Color32::from_rgb(70, 228, 165))
    } else if score_0_100 >= 46.0 {
        ("Platinum", Color32::from_rgb(110, 220, 232))
    } else if score_0_100 >= 32.0 {
        ("Gold", Color32::from_rgb(255, 208, 86))
    } else if score_0_100 >= 18.0 {
        ("Silver", Color32::from_rgb(192, 202, 218))
    } else {
        ("Bronze", Color32::from_rgb(198, 134, 88))
    }
}

fn skill_score(app: &AppState, pred: impl Fn(ScenarioCategory) -> bool) -> Option<f32> {
    let pid = &app.settings.active_profile_id;
    let matching: Vec<_> = app
        .runs
        .iter()
        .filter(|r| &r.profile_id == pid && pred(r.category))
        .collect();
    if matching.is_empty() {
        return None;
    }
    let avg_acc = matching.iter().map(|r| r.metrics.accuracy).sum::<f32>() / matching.len() as f32;
    let avg_smooth = matching.iter().map(|r| r.metrics.smoothness).sum::<f32>() / matching.len() as f32;
    let avg_ttk = matching
        .iter()
        .filter(|r| r.metrics.ttk_ms > 0.0)
        .map(|r| r.metrics.ttk_ms)
        .collect::<Vec<_>>();
    let speed_part = if avg_ttk.is_empty() {
        avg_smooth
    } else {
        let m = avg_ttk.iter().sum::<f32>() / avg_ttk.len() as f32;
        ((1050.0 - m) / 7.5).clamp(0.0, 100.0)
    };
    Some((avg_acc * 100.0 * 0.62 + speed_part * 0.38).clamp(0.0, 100.0))
}

pub fn render(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Aim Lab & VALORANT Practice Hub",
        "Aim Lab skill ranks, AimPro (aimpro.world) map drills, OKIAIMX tactical warmup & SpikeAtlas 3D crosshair placement",
    );

    // Top tab selector + shared Difficulty
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in [
            (PracticeTab::AimLab, "Aim Lab Setup"),
            (PracticeTab::AimPro, "AimPro (aimpro.world)"),
            (PracticeTab::Okiaimx, "OKIAIMX Drills"),
            (PracticeTab::PreAim, "3D Crosshair Placement (SpikeAtlas)"),
        ] {
            let sel = app.practice_tab == tab;
            let text = if sel {
                egui::RichText::new(label).strong().color(acc)
            } else {
                egui::RichText::new(label)
            };
            if ui.selectable_label(sel, text).clicked() {
                app.practice_tab = tab;
            }
        }
        ui.separator();
        ui.label("Difficulty:");
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            ui.selectable_value(&mut app.practice_difficulty, d, d.label());
        }
    });

    ui.add_space(10.0);

    match app.practice_tab {
        PracticeTab::AimLab => render_aimlab(ui, app, acc),
        PracticeTab::AimPro => render_aimpro(ui, app, acc),
        PracticeTab::Okiaimx => render_okiaimx(ui, app, acc),
        PracticeTab::PreAim => render_preaim(ui, app, acc),
    }
}

fn render_aimlab(ui: &mut Ui, app: &mut AppState, acc: Color32) {
    let profile = app.active_profile().clone();
    let aimlab_sens = sens_from_cm360(profile.dpi, profile.active_cm_per_360, 0.07);

    let skills = [
        ("Flicking", skill_score(app, |c| matches!(c, ScenarioCategory::Flick | ScenarioCategory::Metronome)).unwrap_or(0.0)),
        ("Tracking", skill_score(app, |c| c.is_tracking()).unwrap_or(0.0)),
        ("Switching", skill_score(app, |c| c == ScenarioCategory::Switching).unwrap_or(0.0)),
        ("Precision", skill_score(app, |c| matches!(c, ScenarioCategory::Precision | ScenarioCategory::Static)).unwrap_or(0.0)),
        ("Reaction", skill_score(app, |c| c == ScenarioCategory::Reaction).unwrap_or(0.0)),
        ("Pre-Aim", skill_score(app, |c| c == ScenarioCategory::CrosshairPlacement).unwrap_or(0.0)),
    ];
    let practiced: Vec<f32> = skills.iter().map(|s| s.1).filter(|&v| v > 0.0).collect();
    let overall = if practiced.is_empty() {
        0.0
    } else {
        practiced.iter().sum::<f32>() / practiced.len() as f32
    };
    let (tier_name, tier_col) = rank_tier(overall);

    ui.horizontal_wrapped(|ui| {
        kpi_card(
            ui,
            "Aim Lab Rank Tier",
            if practiced.is_empty() { "Unranked" } else { tier_name },
            &format!("Composite {:.0} / 100", overall),
            if practiced.is_empty() { Color32::WHITE } else { tier_col },
        );
        kpi_card(
            ui,
            "Aim Lab Sens (VAL profile)",
            &format!("{aimlab_sens:.3}"),
            &format!("{:.2} cm/360 @ {} DPI", profile.active_cm_per_360, profile.dpi as u32),
            acc,
        );
        kpi_card(
            ui,
            "Difficulty",
            app.practice_difficulty.label(),
            &format!("Target ×{:.2}", app.practice_difficulty.radius_scale()),
            Color32::WHITE,
        );
    });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui
            .button(egui::RichText::new("Run Aim Lab Daily Foundation").strong().color(acc))
            .clicked()
        {
            app.launch_playlist("aimlab_foundation");
        }
        if ui.button("Copy Aim Lab Sens").clicked() {
            ui.ctx().copy_text(format!("{aimlab_sens:.3}"));
            app.notify(format!("Copied Aim Lab sens {aimlab_sens:.3}"));
        }
        if ui.button("Open Game Converter").clicked() {
            app.converter.target_game_id = "aimlab".into();
            app.screen = Screen::Converter;
        }
    });

    ui.add_space(10.0);
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("6-Skill Profile Breakdown").strong().size(14.5));
        Plot::new("aimlab_skills_chart")
            .height(175.0)
            .y_axis_label("Score (0–100)")
            .include_y(0.0)
            .include_y(100.0)
            .show(ui, |plot_ui| {
                let bars: Vec<Bar> = skills
                    .iter()
                    .enumerate()
                    .map(|(i, (_name, val))| {
                        let (_, col) = rank_tier(*val);
                        Bar::new((i + 1) as f64, *val as f64).fill(col).width(0.6)
                    })
                    .collect();
                plot_ui.bar_chart(BarChart::new(bars).name("Skill Rating"));
            });
        ui.horizontal_wrapped(|ui| {
            for (name, val) in skills {
                let (tn, tc) = rank_tier(val);
                ui.label(
                    egui::RichText::new(format!("{name}: {:.0} ({})", val, if val > 0.0 { tn } else { "-" }))
                        .size(11.5)
                        .color(if val > 0.0 { tc } else { Color32::from_rgb(138, 152, 172) }),
                );
            }
        });
    });

    ui.add_space(10.0);
    render_pack_grid(ui, app, "aimlab", acc, false);
}

fn render_aimpro(ui: &mut Ui, app: &mut AppState, acc: Color32) {
    let profile = app.active_profile().clone();
    let val_sens = sens_from_cm360(profile.dpi, profile.active_cm_per_360, 0.07);
    let pid = &app.settings.active_profile_id;
    let preaim_runs: Vec<_> = app
        .runs
        .iter()
        .filter(|r| {
            &r.profile_id == pid
                && (r.scenario_id.starts_with("aimpro_")
                    || r.category == ScenarioCategory::CrosshairPlacement)
        })
        .collect();
    let run_count = preaim_runs.len();
    let best_acc = preaim_runs
        .iter()
        .map(|r| r.metrics.accuracy * 100.0)
        .fold(0.0_f32, f32::max);

    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("AimPro (aimpro.world) — Val Drills & Map Angles").size(16.0).strong());
                ui.label(
                    egui::RichText::new(
                        "VALORANT map-angle drills (Ascent A Main, Haven C Long, Split Mid & Smoke Edge Pop-Peek) with 1:1 sens scaling, 3D cover occlusion, H-Line head-height guide, and instant aimpro.world web launch.",
                    )
                    .color(Color32::from_rgb(156, 170, 190)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Open aimpro.world ↗").clicked() {
                    open_url("https://aimpro.world/");
                    app.notify("Opened aimpro.world in browser");
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            kpi_card(
                ui,
                "1:1 VALORANT Sens",
                &format!("{val_sens:.3}"),
                &format!("{:.2} cm/360 @ {} DPI", profile.active_cm_per_360, profile.dpi as u32),
                acc,
            );
            kpi_card(
                ui,
                "Best Pre-Aim Accuracy",
                if run_count > 0 { format!("{best_acc:.1}%") } else { "-".into() }.as_str(),
                &format!("{run_count} pre-aim runs"),
                Color32::WHITE,
            );
            kpi_card(
                ui,
                "Difficulty Tier",
                app.practice_difficulty.label(),
                &format!(
                    "Target ×{:.2} · Speed ×{:.2}",
                    app.practice_difficulty.radius_scale(),
                    app.practice_difficulty.speed_scale()
                ),
                Color32::WHITE,
            );
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut app.preaim_show_head_line, "Show Head-Level H-Line");
            ui.separator();
            ui.label("Duration:");
            ui.add(egui::Slider::new(&mut app.preaim_duration_sec, 20.0..=120.0).suffix(" s"));
            ui.separator();
            if ui
                .button(egui::RichText::new("Run AimPro Val Drills Playlist").strong().color(acc))
                .clicked()
            {
                app.launch_playlist("aimpro_val_drills");
            }
            if ui.button(format!("Copy {val_sens:.3}")).clicked() {
                ui.ctx().copy_text(format!("{val_sens:.3}"));
                app.notify(format!("Copied AimPro / VALORANT sens {val_sens:.3}"));
            }
        });
    });

    ui.add_space(10.0);
    render_pack_grid(ui, app, "aimpro", acc, true);
}

fn render_okiaimx(ui: &mut Ui, app: &mut AppState, acc: Color32) {
    let pid = &app.settings.active_profile_id;
    let react_runs: Vec<_> = app
        .runs
        .iter()
        .filter(|r| &r.profile_id == pid && r.category == ScenarioCategory::Reaction && r.metrics.ttk_ms > 0.0)
        .collect();
    let react_count = react_runs.len();
    let best_ttk = react_runs
        .iter()
        .map(|r| r.metrics.ttk_ms)
        .fold(f32::INFINITY, f32::min);
    let avg_ttk = if react_count == 0 {
        0.0
    } else {
        react_runs.iter().map(|r| r.metrics.ttk_ms).sum::<f32>() / react_count as f32
    };

    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("OKIAIMX-Style Tactical Warmup").size(16.0).strong());
                ui.label(
                    egui::RichText::new(
                        "Fast pre-queue drills built for VALORANT/CS2: close & long reaction duels, first-shot snap flicks, and multi-opponent switching with head-height discipline.",
                    )
                    .color(Color32::from_rgb(156, 170, 190)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Open okiaimx.app ↗").clicked() {
                    open_url("https://okiaimx.app/");
                    app.notify("Opened okiaimx.app in browser");
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            kpi_card(
                ui,
                "Best Reaction TTK",
                if best_ttk.is_finite() { format!("{best_ttk:.0} ms") } else { "-".into() }.as_str(),
                "Lowest median run",
                acc,
            );
            kpi_card(
                ui,
                "Avg Reaction TTK",
                if avg_ttk > 0.0 { format!("{avg_ttk:.0} ms") } else { "-".into() }.as_str(),
                &format!("{react_count} reaction runs"),
                Color32::WHITE,
            );
            kpi_card(
                ui,
                "Difficulty Tier",
                app.practice_difficulty.label(),
                &format!("Target ×{:.2} · Speed ×{:.2}", app.practice_difficulty.radius_scale(), app.practice_difficulty.speed_scale()),
                Color32::WHITE,
            );
        });
        ui.add_space(8.0);
        if ui
            .button(egui::RichText::new("Run 5-Min Pre-Queue Warmup").strong().color(acc))
            .clicked()
        {
            app.launch_playlist("okiaimx_prequeue");
        }
    });

    ui.add_space(10.0);
    render_pack_grid(ui, app, "okiaimx", acc, true);
}

fn render_preaim(ui: &mut Ui, app: &mut AppState, acc: Color32) {
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("3D Crosshair Placement & Pre-Aim (SpikeAtlas-Style)").size(16.0).strong());
                ui.label(
                    egui::RichText::new(
                        "Real 3D cover walls & pillars rendered in wgpu with shot occlusion and a glowing Head-Level Guide Line (H-Line at y = 1.70m). Keep your crosshair at head height as bots peek corners.",
                    )
                    .color(Color32::from_rgb(156, 170, 190)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Open SpikeAtlas ↗").clicked() {
                    open_url("https://spikeatlas.com/en-us/trainer/");
                    app.notify("Opened SpikeAtlas Trainer in browser");
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut app.preaim_show_head_line, "Show Head-Level H-Line");
            ui.separator();
            ui.label("Duration:");
            ui.add(egui::Slider::new(&mut app.preaim_duration_sec, 20.0..=120.0).suffix(" s"));
            ui.separator();
            if ui
                .button(egui::RichText::new("Run Full Pre-Aim Playlist").strong().color(acc))
                .clicked()
            {
                app.launch_playlist("spikeatlas_preaim");
            }
        });
    });

    ui.add_space(10.0);
    render_pack_grid(ui, app, "spikeatlas", acc, true);
}

fn render_pack_grid(ui: &mut Ui, app: &mut AppState, pack: &str, acc: Color32, apply_opts: bool) {
    let items: Vec<_> = app
        .all_scenarios()
        .into_iter()
        .filter(|s| s.pack == pack)
        .collect();
    let mut launch_sc = None;

    egui::Grid::new(format!("pack_grid_{pack}"))
        .num_columns(3)
        .spacing([12.0, 12.0])
        .show(ui, |ui| {
            for (i, sc) in items.iter().enumerate() {
                card_frame().show(ui, |ui| {
                    ui.set_width(285.0);
                    ui.label(egui::RichText::new(&sc.name).strong().size(14.5));
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {:.0}s · {}",
                            sc.category.label(),
                            if pack == "spikeatlas" || pack == "aimpro" { app.preaim_duration_sec } else { sc.duration_sec },
                            sc.movement.label()
                        ))
                        .size(11.5)
                        .color(Color32::from_rgb(138, 154, 178)),
                    );
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(&sc.description).size(12.0).color(Color32::from_rgb(190, 202, 220)));
                    ui.add_space(8.0);
                    if ui.button(egui::RichText::new("Launch Drill").strong().color(acc)).clicked() {
                        let mut tuned = sc.clone();
                        if apply_opts {
                            tuned.target_radius = (tuned.target_radius * app.practice_difficulty.radius_scale()).clamp(0.12, 1.2);
                            tuned.speed *= app.practice_difficulty.speed_scale();
                            if pack == "spikeatlas" || pack == "aimpro" {
                                tuned.duration_sec = app.preaim_duration_sec;
                                tuned.show_head_line = app.preaim_show_head_line;
                            }
                        } else {
                            tuned.target_radius = (tuned.target_radius * app.practice_difficulty.radius_scale()).clamp(0.12, 1.2);
                            tuned.speed *= app.practice_difficulty.speed_scale();
                        }
                        launch_sc = Some(tuned);
                    }
                });
                if (i + 1) % 3 == 0 {
                    ui.end_row();
                }
            }
        });

    if let Some(sc) = launch_sc {
        app.launch_custom_scenario_direct(sc);
    }
}
