use crate::app::{AppState, Screen};
use crate::math::sens::sens_from_cm360;
use crate::ui::{accent, card_frame, kpi_card, section_title};
use egui::{Color32, Ui};

pub fn render(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Attract",
        "Native Rust 3D aim trainer & mouse sensitivity optimizer",
    );

    let profile = app.active_profile().clone();
    let game = app.find_game(&profile.preferred_game_id).cloned();
    let game_name = game.as_ref().map(|g| g.name.as_str()).unwrap_or("VALORANT");
    let game_sens = game
        .as_ref()
        .map(|g| sens_from_cm360(profile.dpi, profile.active_cm_per_360, g.yaw_deg_per_count))
        .unwrap_or(0.4);
    let total_runs = app.runs.iter().filter(|r| r.profile_id == profile.id).count();
    let finder_count = app.finder_sessions.len();
    let avg_acc = if total_runs > 0 {
        let sum: f32 = app
            .runs
            .iter()
            .filter(|r| r.profile_id == profile.id)
            .map(|r| r.metrics.accuracy)
            .sum();
        (sum / total_runs as f32) * 100.0
    } else {
        0.0
    };

    ui.horizontal_wrapped(|ui| {
        kpi_card(
            ui,
            "Active cm/360",
            &format!("{:.2} cm", profile.active_cm_per_360),
            &format!("{} DPI · {}", profile.dpi as u32, profile.aim_style.label()),
            acc,
        );
        kpi_card(
            ui,
            &format!("{game_name} Sens"),
            &format!("{game_sens:.3}"),
            &format!("eDPI {:.0}", profile.dpi * game_sens),
            Color32::from_rgb(235, 242, 250),
        );
        kpi_card(
            ui,
            "Saved Runs",
            &format!("{total_runs}"),
            &format!("{finder_count} Finder sessions"),
            Color32::from_rgb(235, 242, 250),
        );
        kpi_card(
            ui,
            "Avg Accuracy",
            &format!("{avg_acc:.1}%"),
            "All saved runs",
            if avg_acc >= 60.0 {
                Color32::from_rgb(90, 232, 165)
            } else {
                Color32::from_rgb(235, 242, 250)
            },
        );
    });

    ui.add_space(14.0);

    ui.columns(2, |cols| {
        card_frame().show(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Sensitivity Finder").size(16.0).strong());
            ui.label(
                egui::RichText::new(
                    "Run stratified exploration + adaptive refinement rounds across flicking, precision, tracking, and switching to plot your true sweet-spot curve.",
                )
                .color(Color32::from_rgb(156, 170, 190)),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .button(egui::RichText::new("Start Sensitivity Finder").strong().color(Color32::BLACK))
                    .clicked()
                {
                    app.screen = Screen::FinderSetup;
                }
                if !app.finder_sessions.is_empty() && ui.button("View Latest Results").clicked() {
                    app.selected_finder_idx = app.finder_sessions.len() - 1;
                    app.screen = Screen::FinderResults;
                }
            });
        });

        card_frame().show(&mut cols[1], |ui| {
            ui.label(egui::RichText::new("Quick Training").size(16.0).strong());
            ui.label(
                egui::RichText::new(
                    "Launch the Daily Warmup playlist, practice any scenario, or test custom maps built in the Scenario Creator.",
                )
                .color(Color32::from_rgb(156, 170, 190)),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Run Daily Warmup").clicked() {
                    app.launch_playlist("daily_warmup");
                }
                if ui.button(egui::RichText::new("Aim Lab & VALORANT").strong().color(acc)).clicked() {
                    app.screen = Screen::PracticeHub;
                }
                if ui.button("AimPro (aimpro.world)").clicked() {
                    app.practice_tab = crate::app::PracticeTab::AimPro;
                    app.screen = Screen::PracticeHub;
                }
                if ui.button("Browse Scenarios").clicked() {
                    app.screen = Screen::Training;
                }
                if ui.button("Converter").clicked() {
                    app.screen = Screen::Converter;
                }
            });
        });
    });

    ui.add_space(14.0);

    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Recent Runs").size(15.0).strong());
        ui.add_space(6.0);
        let recent: Vec<_> = app.runs.iter().rev().take(8).cloned().collect();
        if recent.is_empty() {
            ui.label(
                egui::RichText::new("No runs recorded yet. Start the Sensitivity Finder or any Training scenario to record telemetry and replays.")
                    .color(Color32::from_rgb(138, 152, 172)),
            );
        } else {
            egui::Grid::new("home_recent_runs").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                for h in ["Scenario", "Category", "cm/360", "Score", "Accuracy", "Smooth", ""] {
                    ui.label(egui::RichText::new(h).strong().color(Color32::from_rgb(150, 165, 185)));
                }
                ui.end_row();
                for r in recent {
                    ui.label(&r.scenario_name);
                    ui.label(r.category.label());
                    ui.label(format!("{:.2}", r.cm_per_360));
                    ui.label(format!("{:.0}", r.metrics.score));
                    ui.label(format!("{:.1}%", r.metrics.accuracy * 100.0));
                    ui.label(format!("{:.0}", r.metrics.smoothness));
                    if r.has_replay && ui.small_button("Replay").clicked() {
                        app.open_replay(&r.id);
                    } else if !r.has_replay {
                        ui.label("-");
                    }
                    ui.end_row();
                }
            });
        }
    });
}
