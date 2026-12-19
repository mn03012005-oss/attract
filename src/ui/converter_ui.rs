use crate::app::AppState;
use crate::math::sens::{
    ads_multiplier, cm_per_360, convert_sens, edpi, hfov_to_vfov, turns_per_pad,
};
use crate::ui::{accent, card_frame, kpi_card, section_title};
use egui::{Color32, Ui};

pub fn render(ui: &mut Ui, app: &mut AppState) {
    let acc = accent(&app.settings.palette);
    section_title(
        ui,
        "Sensitivity Converter",
        "Exact yaw-based cm/360 conversion, FOV matching, X/Y multipliers & ADS monitor-distance scaling",
    );

    let games = app.games.clone();
    let src_game = app.find_game(&app.converter.source_game_id).cloned().unwrap_or_else(|| games[0].clone());
    let dst_game = app.find_game(&app.converter.target_game_id).cloned().unwrap_or_else(|| games[1].clone());

    let src_yaw = if src_game.id == "custom" {
        app.converter.custom_source_yaw
    } else {
        src_game.yaw_deg_per_count
    };
    let dst_yaw = if dst_game.id == "custom" {
        app.converter.custom_target_yaw
    } else {
        dst_game.yaw_deg_per_count
    };

    ui.columns(2, |cols| {
        card_frame().show(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Source Game").strong().size(15.0));
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("conv_src_game")
                .selected_text(&src_game.name)
                .show_ui(ui, |ui| {
                    for g in &games {
                        ui.selectable_value(&mut app.converter.source_game_id, g.id.clone(), &g.name);
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Sensitivity");
                ui.add(egui::DragValue::new(&mut app.converter.source_sens).speed(0.005).range(0.001..=100.0));
            });
            ui.horizontal(|ui| {
                ui.label("Mouse DPI");
                ui.add(egui::DragValue::new(&mut app.converter.source_dpi).speed(50.0).range(100.0..=32000.0));
            });
            if src_game.id == "custom" {
                ui.horizontal(|ui| {
                    ui.label("Custom Yaw (°/count)");
                    ui.add(egui::DragValue::new(&mut app.converter.custom_source_yaw).speed(0.0005).range(0.0001..=2.0));
                });
            }
            ui.horizontal(|ui| {
                ui.label("Hipfire hFOV (°)");
                ui.add(egui::DragValue::new(&mut app.converter.hip_hfov_deg).speed(0.5).range(50.0..=150.0));
                ui.label(format!("(vFOV {:.1}°)", hfov_to_vfov(app.converter.hip_hfov_deg, 16.0 / 9.0)));
            });
        });

        card_frame().show(&mut cols[1], |ui| {
            ui.label(egui::RichText::new("Target Game").strong().size(15.0));
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("conv_dst_game")
                .selected_text(&dst_game.name)
                .show_ui(ui, |ui| {
                    for g in &games {
                        ui.selectable_value(&mut app.converter.target_game_id, g.id.clone(), &g.name);
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Target DPI");
                ui.add(egui::DragValue::new(&mut app.converter.target_dpi).speed(50.0).range(100.0..=32000.0));
            });
            if dst_game.id == "custom" {
                ui.horizontal(|ui| {
                    ui.label("Custom Yaw (°/count)");
                    ui.add(egui::DragValue::new(&mut app.converter.custom_target_yaw).speed(0.0005).range(0.0001..=2.0));
                });
            }
            ui.horizontal(|ui| {
                ui.label("ADS Monitor Dist. Coeff");
                ui.add(egui::Slider::new(&mut app.converter.md_coeff, 0.0..=1.78).text(""));
            });
            ui.label(
                egui::RichText::new("0.00 = Focal-length (0% MDH) · 1.00 = 100% MDH · 1.33 = CoD Relative")
                    .size(11.0)
                    .color(Color32::from_rgb(138, 152, 172)),
            );
        });
    });

    let converted = convert_sens(
        app.converter.source_sens,
        src_yaw,
        app.converter.source_dpi,
        dst_yaw,
        app.converter.target_dpi,
    );
    let cm = cm_per_360(app.converter.source_dpi, app.converter.source_sens, src_yaw);
    let dst_edpi = edpi(app.converter.target_dpi, converted);
    let pad_turns = turns_per_pad(cm, app.active_profile().mousepad_width_cm);

    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        kpi_card(ui, &format!("{} Sensitivity", dst_game.name), &format!("{converted:.3}"), &format!("Yaw {dst_yaw}°/cnt"), acc);
        kpi_card(ui, "Physical cm/360", &format!("{cm:.2} cm"), &format!("{:.2} in/360", cm / 2.54), Color32::WHITE);
        kpi_card(ui, "Target eDPI", &format!("{dst_edpi:.0}"), &format!("at {} DPI", app.converter.target_dpi as u32), Color32::WHITE);
        kpi_card(ui, "360° per Mousepad", &format!("{pad_turns:.2}×"), &format!("on {:.0} cm pad", app.active_profile().mousepad_width_cm), Color32::WHITE);
    });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("Copy Converted Sens").clicked() {
            ui.ctx().copy_text(format!("{converted:.3}"));
            app.notify(format!("Copied {converted:.3} to clipboard"));
        }
        if ui.button("Apply cm/360 to Active Profile").clicked() {
            let tdpi = app.converter.target_dpi;
            let gid = dst_game.id.clone();
            let p = app.active_profile_mut();
            p.active_cm_per_360 = cm;
            p.dpi = tdpi;
            p.preferred_game_id = gid;
            app.save_profiles();
            app.notify(format!("Applied {cm:.2} cm/360 ({}) to profile", dst_game.name));
        }
        if ui.button("Swap Games").clicked() {
            std::mem::swap(&mut app.converter.source_game_id, &mut app.converter.target_game_id);
            std::mem::swap(&mut app.converter.source_dpi, &mut app.converter.target_dpi);
            app.converter.source_sens = converted;
        }
    });

    ui.add_space(12.0);
    card_frame().show(ui, |ui| {
        ui.label(egui::RichText::new(format!("{} ADS / Scope Scaling", dst_game.name)).strong().size(15.0));
        ui.add_space(6.0);
        egui::Grid::new("conv_ads_table").striped(true).spacing([22.0, 6.0]).show(ui, |ui| {
            for h in ["Optic / Scope", "hFOV (°)", "Multiplier", "Effective Sens", "ADS cm/360"] {
                ui.label(egui::RichText::new(h).strong().color(Color32::from_rgb(150, 165, 185)));
            }
            ui.end_row();
            for p in &dst_game.ads_presets {
                let m = ads_multiplier(app.converter.hip_hfov_deg, p.fov_deg, app.converter.md_coeff);
                let eff = converted * m;
                let ads_cm = cm_per_360(app.converter.target_dpi, eff, dst_yaw);
                ui.label(&p.name);
                ui.label(format!("{:.1}", p.fov_deg));
                ui.label(format!("{m:.4}"));
                ui.label(format!("{eff:.3}"));
                ui.label(format!("{ads_cm:.2} cm"));
                ui.end_row();
            }
        });
    });
}
