use crate::app::AppState;
use crate::data::models::{MovementPattern, ScenarioCategory, TargetShape};
use crate::data::Storage;
use crate::ui::{accent, card_frame, section_title};
use egui::Ui;

pub fn render(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Scenario Creator",
        "Design custom diagnostic or warmup scenarios, playtest immediately, and export/import .scenario.json packs",
    );

    ui.columns(2, |cols| {
        card_frame().show(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Identity & Mode").strong().size(15.0));
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut app.creator_draft.name);
            });
            ui.horizontal(|ui| {
                ui.label("Description");
                ui.text_edit_singleline(&mut app.creator_draft.description);
            });
            ui.horizontal(|ui| {
                ui.label("Category");
                egui::ComboBox::from_id_salt("creator_cat")
                    .selected_text(app.creator_draft.category.label())
                    .show_ui(ui, |ui| {
                        for c in ScenarioCategory::all() {
                            ui.selectable_value(&mut app.creator_draft.category, *c, c.label());
                        }
                    });
            });
            ui.add(egui::Slider::new(&mut app.creator_draft.duration_sec, 10.0..=180.0).text("Duration (s)"));
            ui.separator();
            ui.label(egui::RichText::new("Scoring & Rhythm").strong());
            ui.add(egui::Slider::new(&mut app.creator_draft.score_per_hit, 10.0..=300.0).text("Score / Hit"));
            ui.add(egui::Slider::new(&mut app.creator_draft.miss_penalty, 0.0..=100.0).text("Miss Penalty"));
            ui.add(egui::Slider::new(&mut app.creator_draft.metronome_bpm, 0.0..=200.0).text("Metronome BPM (0 = off)"));
            ui.checkbox(&mut app.creator_draft.require_fire_on_track, "Require holding fire during Tracking");
        });

        card_frame().show(&mut cols[1], |ui| {
            ui.label(egui::RichText::new("Arena, Targets & Movement").strong().size(15.0));
            ui.horizontal(|ui| {
                ui.label("Target Shape");
                for sh in [TargetShape::Sphere, TargetShape::Capsule, TargetShape::Box] {
                    ui.selectable_value(&mut app.creator_draft.target_shape, sh, sh.label());
                }
            });
            ui.add(egui::Slider::new(&mut app.creator_draft.target_radius, 0.12..=1.2).text("Radius (m)"));
            ui.add(egui::Slider::new(&mut app.creator_draft.target_hp, 1.0..=10.0).text("Target HP"));
            ui.add(egui::Slider::new(&mut app.creator_draft.max_targets, 1..=12).text("Target Count"));
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Movement");
                egui::ComboBox::from_id_salt("creator_move")
                    .selected_text(app.creator_draft.movement.label())
                    .show_ui(ui, |ui| {
                        for m in MovementPattern::all() {
                            ui.selectable_value(&mut app.creator_draft.movement, *m, m.label());
                        }
                    });
            });
            ui.add(egui::Slider::new(&mut app.creator_draft.speed, 0.0..=14.0).text("Speed (m/s)"));
            ui.add(egui::Slider::new(&mut app.creator_draft.direction_change_sec, 0.25..=5.0).text("Strafe Switch (s)"));
            ui.separator();
            ui.label(egui::RichText::new("Spawn Bounds (Half-Width / Half-Height / Depth)").strong());
            ui.add(egui::Slider::new(&mut app.creator_draft.spawn_bounds[0], 1.5..=11.0).text("Width (m)"));
            ui.add(egui::Slider::new(&mut app.creator_draft.spawn_bounds[1], 0.5..=5.0).text("Height (m)"));
            ui.add(egui::Slider::new(&mut app.creator_draft.arena_size[2], 8.0..=26.0).text("Wall Distance (m)"));
        });
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if ui.button(egui::RichText::new("Playtest Scenario").strong().color(acc)).clicked() {
            let sc = app.creator_draft.clone();
            app.launch_custom_scenario_direct(sc);
        }
        if ui.button("Save to Library").clicked() {
            let mut sc = app.creator_draft.clone();
            sc.builtin = false;
            if sc.id.is_empty() || app.find_builtin_scenario(&sc.id).is_some() {
                sc.id = format!("custom_{}", chrono::Utc::now().timestamp_millis());
            }
            if app.storage.save_custom_scenario(&sc).is_ok() {
                app.custom_scenarios.retain(|s| s.id != sc.id);
                app.custom_scenarios.push(sc.clone());
                app.creator_draft = sc;
                app.notify("Saved custom scenario to ./data/scenarios/");
            }
        }
        if ui.button("Export JSON to Clipboard").clicked() {
            if let Ok(j) = Storage::export_scenario_json(&app.creator_draft) {
                ui.ctx().copy_text(j);
                app.notify("Copied scenario JSON to clipboard");
            }
        }
        if !app.creator_draft.builtin && ui.button("Delete Custom Scenario").clicked() {
            let del_id = app.creator_draft.id.clone();
            app.storage.delete_custom_scenario(&del_id);
            app.custom_scenarios.retain(|s| s.id != del_id);
            app.creator_draft = app.builtin_scenarios[0].clone();
            app.notify("Deleted custom scenario");
        }
    });

    ui.add_space(12.0);
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Import Portable .scenario.json").strong().size(14.5));
        ui.add(egui::TextEdit::multiline(&mut app.creator_import_buf).desired_rows(4).desired_width(f32::INFINITY).hint_text("Paste exported .scenario.json here..."));
        if ui.button("Import & Load into Editor").clicked() {
            match Storage::import_scenario_json(&app.creator_import_buf) {
                Ok(sc) => {
                    if app.storage.save_custom_scenario(&sc).is_ok() {
                        app.custom_scenarios.retain(|s| s.id != sc.id);
                        app.custom_scenarios.push(sc.clone());
                        app.creator_draft = sc;
                        app.creator_import_buf.clear();
                        app.notify("Imported scenario successfully!");
                    }
                }
                Err(e) => app.notify(e),
            }
        }
    });
}
