use crate::app::AppState;
use crate::data::models::Profile;
use crate::ui::{accent, card_frame, section_title};
use egui::{Color32, Ui};
use egui_plot::{Line, Plot, PlotPoints};
use std::collections::HashMap;

pub fn render(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Profiles & Local Leaderboards",
        "Manage multiple players, compare personal bests per scenario, and inspect score progression",
    );

    card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Active Profile:").strong());
            let mut switch_to = None;
            for p in &app.profiles {
                if ui.selectable_label(p.id == app.settings.active_profile_id, format!("{} ({:.1} cm)", p.name, p.active_cm_per_360)).clicked() {
                    switch_to = Some(p.id.clone());
                }
            }
            if let Some(id) = switch_to {
                app.settings.active_profile_id = id;
                let _ = app.storage.save_settings(&app.settings);
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut app.new_profile_name).hint_text("New profile name").desired_width(150.0));
            if ui.button("+ Add Profile").clicked() && !app.new_profile_name.trim().is_empty() {
                let mut p = Profile::default();
                p.id = format!("p_{}", chrono::Utc::now().timestamp_millis());
                p.name = app.new_profile_name.trim().to_string();
                app.settings.active_profile_id = p.id.clone();
                app.profiles.push(p);
                app.new_profile_name.clear();
                app.save_profiles();
                let _ = app.storage.save_settings(&app.settings);
                app.notify("Created new profile");
            }
        });
    });

    ui.add_space(10.0);

    // Personal best table across all scenarios
    let mut best_by_sc: HashMap<String, (String, f32, f32, f32, usize)> = HashMap::new();
    for r in &app.runs {
        if r.profile_id != app.settings.active_profile_id {
            continue;
        }
        let e = best_by_sc
            .entry(r.scenario_id.clone())
            .or_insert((r.scenario_name.clone(), 0.0, 0.0, 0.0, 0));
        e.4 += 1;
        if r.metrics.score > e.1 {
            e.1 = r.metrics.score;
            e.2 = r.metrics.accuracy;
            e.3 = r.cm_per_360;
        }
    }

    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Personal Best Leaderboard").strong().size(15.0));
        if best_by_sc.is_empty() {
            ui.label("No runs recorded for this profile yet.");
        } else {
            let mut rows: Vec<_> = best_by_sc.into_iter().collect();
            rows.sort_by(|a, b| a.1.0.cmp(&b.1.0));
            egui::Grid::new("stats_pb_grid").striped(true).spacing([22.0, 6.0]).show(ui, |ui| {
                for h in ["Scenario", "Best Score", "Accuracy", "cm/360", "Runs"] {
                    ui.label(egui::RichText::new(h).strong().color(Color32::from_rgb(150, 165, 185)));
                }
                ui.end_row();
                for (sc_id, (name, best, acc_v, cm, cnt)) in rows {
                    if ui.selectable_label(app.stats_selected_scenario == sc_id, &name).clicked() {
                        app.stats_selected_scenario = sc_id;
                    }
                    ui.label(egui::RichText::new(format!("{best:.0}")).strong().color(acc));
                    ui.label(format!("{:.1}%", acc_v * 100.0));
                    ui.label(format!("{cm:.2} cm"));
                    ui.label(format!("{cnt}"));
                    ui.end_row();
                }
            });
        }
    });

    // Progression plot for selected scenario
    let sc_runs: Vec<_> = app
        .runs
        .iter()
        .filter(|r| r.profile_id == app.settings.active_profile_id && r.scenario_id == app.stats_selected_scenario)
        .collect();
    if !sc_runs.is_empty() {
        ui.add_space(10.0);
        card_frame().show(ui, |ui| {
            ui.label(egui::RichText::new("Score Progression").strong().size(15.0));
            Plot::new("stats_progression")
                .height(220.0)
                .x_axis_label("Run #")
                .y_axis_label("Score")
                .show(ui, |plot_ui| {
                    let pts: PlotPoints = sc_runs
                        .iter()
                        .enumerate()
                        .map(|(i, r)| [(i + 1) as f64, r.metrics.score as f64])
                        .collect();
                    plot_ui.line(Line::new(pts).color(acc).width(2.5_f32).name("Score"));
                });
        });
    }

    // Run history with replay & delete
    ui.add_space(10.0);
    let mut del_id: Option<String> = None;
    let mut replay_id: Option<String> = None;
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Run History").strong().size(15.0));
        egui::Grid::new("stats_history_grid").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for h in ["Date", "Scenario", "cm/360", "Score", "Acc", "Smooth", "", ""] {
                ui.label(egui::RichText::new(h).strong().color(Color32::from_rgb(150, 165, 185)));
            }
            ui.end_row();
            for r in app.runs.iter().rev().take(30) {
                ui.label(r.timestamp.format("%m-%d %H:%M").to_string());
                ui.label(&r.scenario_name);
                ui.label(format!("{:.2}", r.cm_per_360));
                ui.label(format!("{:.0}", r.metrics.score));
                ui.label(format!("{:.1}%", r.metrics.accuracy * 100.0));
                ui.label(format!("{:.0}", r.metrics.smoothness));
                if r.has_replay && ui.small_button("Replay").clicked() {
                    replay_id = Some(r.id.clone());
                } else if !r.has_replay {
                    ui.label("-");
                }
                if ui.small_button("Delete").clicked() {
                    del_id = Some(r.id.clone());
                }
                ui.end_row();
            }
        });
    });

    if let Some(id) = replay_id {
        app.open_replay(&id);
    }
    if let Some(id) = del_id {
        app.storage.delete_replay(&id);
        app.runs.retain(|r| r.id != id);
        app.save_runs();
        app.notify("Deleted run");
    }
}
