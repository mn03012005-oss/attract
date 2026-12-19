use crate::app::AppState;
use crate::data::presets::builtin_themes;
use crate::ui::{card_frame, draw_crosshair, section_title};
use egui::{Color32, Sense, Ui, Vec2};

pub fn render(ui: &mut Ui, app: &mut AppState) {
    section_title(
        ui,
        "Settings & Customizer",
        "Match your exact crosshair, FOV, arena contrast, procedural audio cues, and input preferences",
    );

    let mut dirty = false;

    ui.columns(2, |cols| {
        card_frame().show(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Crosshair Builder").strong().size(15.0));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.0), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0, Color32::from_rgb(18, 23, 32));
            draw_crosshair(&painter, rect.center(), &app.settings.crosshair);

            let ch = &mut app.settings.crosshair;
            dirty |= ui.checkbox(&mut ch.show_lines, "Show Lines").changed();
            dirty |= ui.add(egui::Slider::new(&mut ch.length, 1.0..=24.0).text("Length")).changed();
            dirty |= ui.add(egui::Slider::new(&mut ch.gap, 0.0..=18.0).text("Gap")).changed();
            dirty |= ui.add(egui::Slider::new(&mut ch.thickness, 1.0..=8.0).text("Thickness")).changed();
            dirty |= ui.checkbox(&mut ch.show_dot, "Center Dot").changed();
            dirty |= ui.add(egui::Slider::new(&mut ch.dot_size, 1.0..=10.0).text("Dot Size")).changed();
            dirty |= ui.checkbox(&mut ch.outline, "Outline").changed();
            ui.horizontal(|ui| {
                ui.label("Color:");
                dirty |= ui.color_edit_button_srgba_unmultiplied(&mut ch.color).changed();
            });
        });

        card_frame().show(&mut cols[1], |ui| {
            ui.label(egui::RichText::new("Arena Theme & Colors").strong().size(15.0));
            ui.horizontal_wrapped(|ui| {
                for th in builtin_themes() {
                    if ui.selectable_label(app.settings.palette.name == th.name, &th.name).clicked() {
                        app.settings.palette = th;
                        dirty = true;
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Target Color");
                dirty |= ui.color_edit_button_rgb(&mut app.settings.palette.target_color).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Hit Flash Color");
                dirty |= ui.color_edit_button_rgb(&mut app.settings.palette.target_hit_color).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Wall Color");
                dirty |= ui.color_edit_button_rgb(&mut app.settings.palette.wall_color).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Grid Color");
                dirty |= ui.color_edit_button_rgb(&mut app.settings.palette.grid_color).changed();
            });
            ui.horizontal(|ui| {
                ui.label("UI Accent");
                dirty |= ui.color_edit_button_srgb(&mut app.settings.palette.accent_color).changed();
            });
        });
    });

    ui.add_space(10.0);
    ui.columns(2, |cols| {
        card_frame().show(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Procedural Audio").strong().size(15.0));
            let a = &mut app.settings.audio;
            dirty |= ui.checkbox(&mut a.enabled, "Enable Sound Effects").changed();
            ui.label(
                egui::RichText::new(if app.audio.is_available() {
                    "WASAPI Audio Device Ready"
                } else {
                    "No audio output device detected (running muted)"
                })
                .size(11.5)
                .color(Color32::from_rgb(142, 158, 180)),
            );
            dirty |= ui.add(egui::Slider::new(&mut a.master_volume, 0.0..=1.0).text("Master")).changed();
            dirty |= ui.add(egui::Slider::new(&mut a.hit_volume, 0.0..=1.0).text("Hit Vol")).changed();
            dirty |= ui.add(egui::Slider::new(&mut a.hit_pitch_hz, 300.0..=1800.0).text("Hit Pitch (Hz)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut a.kill_volume, 0.0..=1.0).text("Kill Vol")).changed();
            dirty |= ui.add(egui::Slider::new(&mut a.kill_pitch_hz, 400.0..=2200.0).text("Kill Pitch (Hz)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut a.metronome_volume, 0.0..=1.0).text("Metronome Vol")).changed();
            ui.horizontal(|ui| {
                if ui.button("Test Hit").clicked() {
                    app.audio.play_hit(&app.settings.audio);
                }
                if ui.button("Test Kill").clicked() {
                    app.audio.play_kill(&app.settings.audio);
                }
                if ui.button("Test Tick").clicked() {
                    app.audio.play_metronome(&app.settings.audio);
                }
            });
        });

        card_frame().show(&mut cols[1], |ui| {
            ui.label(egui::RichText::new("Display, Input & HUD").strong().size(15.0));
            let h = &mut app.settings.hud;
            dirty |= ui.add(egui::Slider::new(&mut h.fov_deg, 70.0..=130.0).text("Horizontal FOV (°)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut h.fps_cap, 0..=1000).text("FPS Cap (0 = unlimited)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut app.settings.x_mult, 0.5..=2.0).text("X Sensitivity Mult")).changed();
            dirty |= ui.add(egui::Slider::new(&mut app.settings.y_mult, 0.5..=2.0).text("Y Sensitivity Mult")).changed();
            ui.separator();
            dirty |= ui.checkbox(&mut h.show_timer, "Show Timer").changed();
            dirty |= ui.checkbox(&mut h.show_score, "Show Score").changed();
            dirty |= ui.checkbox(&mut h.show_accuracy, "Show Accuracy").changed();
            dirty |= ui.checkbox(&mut h.show_fps, "Show FPS").changed();
            dirty |= ui.checkbox(&mut h.show_polling_hz, "Show Mouse Polling Hz").changed();
            dirty |= ui.checkbox(&mut h.hide_sens_in_finder, "Hide cm/360 during Finder rounds").changed();
            ui.separator();
            ui.label(format!("Measured Polling Rate: {:.0} Hz  ·  Controls: LMB Fire, ESC Pause, R Restart", app.polling_hz_smoothed));
        });
    });

    if dirty {
        let _ = app.storage.save_settings(&app.settings);
    }
}
