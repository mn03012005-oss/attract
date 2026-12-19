use crate::app::{AppState, Screen};
use crate::data::models::{PlaylistDef, ScenarioCategory};
use crate::data::Storage;
use crate::ui::{accent, card_frame, section_title};
use egui::{Color32, Ui};

pub fn render(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Training & Playlists",
        "Play built-in or custom scenarios, assemble warmup playlists, or import portable JSON packs",
    );

    // Filter row
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(app.training_filter.is_none(), "All").clicked() {
            app.training_filter = None;
        }
        for cat in ScenarioCategory::all() {
            if ui.selectable_label(app.training_filter == Some(*cat), cat.label()).clicked() {
                app.training_filter = Some(*cat);
            }
        }
        ui.separator();
        ui.add(egui::TextEdit::singleline(&mut app.training_search).hint_text("Search scenarios...").desired_width(180.0));
        if ui.button("+ New Scenario").clicked() {
            app.screen = Screen::Creator;
        }
    });

    ui.add_space(10.0);

    let search = app.training_search.to_lowercase();
    let scenarios: Vec<_> = app
        .all_scenarios()
        .into_iter()
        .filter(|s| app.training_filter.map_or(true, |c| s.category == c))
        .filter(|s| search.is_empty() || s.name.to_lowercase().contains(&search))
        .collect();

    let mut launch_id: Option<String> = None;
    let mut edit_id: Option<String> = None;

    egui::Grid::new("scenario_cards_grid").num_columns(3).spacing([12.0, 12.0]).show(ui, |ui| {
        for (i, sc) in scenarios.iter().enumerate() {
            card_frame().show(ui, |ui| {
                ui.set_width(275.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&sc.name).strong().size(14.5));
                    if !sc.builtin {
                        ui.label(egui::RichText::new("Custom").size(10.5).color(acc));
                    }
                });
                ui.label(
                    egui::RichText::new(format!("{} · {:.0}s · {}", sc.category.label(), sc.duration_sec, sc.movement.label()))
                        .size(11.5)
                        .color(Color32::from_rgb(138, 154, 178)),
                );
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&sc.description).size(12.0).color(Color32::from_rgb(190, 202, 220)));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(egui::RichText::new("Play").strong().color(acc)).clicked() {
                        launch_id = Some(sc.id.clone());
                    }
                    if ui.button("Edit / Clone").clicked() {
                        edit_id = Some(sc.id.clone());
                    }
                });
            });
            if (i + 1) % 3 == 0 {
                ui.end_row();
            }
        }
    });

    if let Some(id) = launch_id {
        app.launch_single_scenario(&id);
    }
    if let Some(id) = edit_id {
        app.load_scenario_into_creator(&id);
        app.screen = Screen::Creator;
    }

    ui.add_space(18.0);
    ui.label(egui::RichText::new("Playlists").size(18.0).strong());
    ui.add_space(6.0);

    let playlists = app.all_playlists();
    let mut launch_pl: Option<String> = None;
    let mut delete_pl: Option<String> = None;
    let mut export_json: Option<String> = None;

    ui.horizontal_wrapped(|ui| {
        for pl in &playlists {
            card_frame().show(ui, |ui| {
                ui.set_width(275.0);
                ui.label(egui::RichText::new(&pl.name).strong().size(14.5));
                ui.label(egui::RichText::new(format!("{} scenarios", pl.scenario_ids.len())).size(11.5).color(acc));
                ui.label(egui::RichText::new(&pl.description).size(12.0).color(Color32::from_rgb(176, 190, 210)));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Run Playlist").clicked() {
                        launch_pl = Some(pl.id.clone());
                    }
                    if ui.small_button("Export JSON").clicked() {
                        if let Ok(j) = Storage::export_playlist_json(pl) {
                            export_json = Some(j);
                        }
                    }
                    if !pl.builtin && ui.small_button("Delete").clicked() {
                        delete_pl = Some(pl.id.clone());
                    }
                });
            });
        }
    });

    if let Some(id) = launch_pl {
        app.launch_playlist(&id);
    }
    if let Some(id) = delete_pl {
        app.storage.delete_custom_playlist(&id);
        app.custom_playlists.retain(|p| p.id != id);
        app.notify("Deleted playlist");
    }
    if let Some(j) = export_json {
        ui.ctx().copy_text(j);
        app.notify("Copied playlist JSON to clipboard");
    }

    ui.add_space(12.0);
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new("Create or Import Playlist").strong().size(14.5));
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut app.playlist_draft_name).desired_width(200.0));
            if ui.button("Save Custom Playlist").clicked() && !app.playlist_draft_name.trim().is_empty() && !app.playlist_draft_scenarios.is_empty() {
                let pl = PlaylistDef {
                    id: format!("pl_{}", chrono::Utc::now().timestamp_millis()),
                    name: app.playlist_draft_name.trim().to_string(),
                    description: "Custom user playlist".into(),
                    builtin: false,
                    scenario_ids: app.playlist_draft_scenarios.clone(),
                };
                if app.storage.save_custom_playlist(&pl).is_ok() {
                    app.custom_playlists.push(pl);
                    app.playlist_draft_name.clear();
                    app.playlist_draft_scenarios.clear();
                    app.notify("Saved custom playlist");
                }
            }
        });
        let all_sc = app.all_scenarios();
        ui.horizontal_wrapped(|ui| {
            for sc in &all_sc {
                let mut picked = app.playlist_draft_scenarios.contains(&sc.id);
                if ui.checkbox(&mut picked, &sc.name).changed() {
                    if picked {
                        app.playlist_draft_scenarios.push(sc.id.clone());
                    } else {
                        app.playlist_draft_scenarios.retain(|x| x != &sc.id);
                    }
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.import_json_buf).hint_text("Paste .playlist.json here to import").desired_width(360.0));
            if ui.button("Import Playlist").clicked() {
                match Storage::import_playlist_json(&app.import_json_buf) {
                    Ok(pl) => {
                        if app.storage.save_custom_playlist(&pl).is_ok() {
                            app.custom_playlists.push(pl);
                            app.import_json_buf.clear();
                            app.notify("Imported playlist!");
                        }
                    }
                    Err(e) => app.notify(e),
                }
            }
        });
    });
}
