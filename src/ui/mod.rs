pub mod converter_ui;
pub mod creator_ui;
pub mod finder_ui;
pub mod home;
pub mod hud;
pub mod practice_hub;
pub mod replay_ui;
pub mod settings_ui;
pub mod stats_ui;
pub mod training_ui;

use crate::data::models::{CrosshairSettings, ThemePalette};
use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Ui, Vec2};

pub fn accent(palette: &ThemePalette) -> Color32 {
    Color32::from_rgb(palette.accent_color[0], palette.accent_color[1], palette.accent_color[2])
}

pub fn apply_theme(ctx: &egui::Context, palette: &ThemePalette) {
    let mut visuals = egui::Visuals::dark();
    let acc = accent(palette);
    visuals.window_fill = Color32::from_rgb(16, 20, 27);
    visuals.panel_fill = Color32::from_rgb(14, 17, 23);
    visuals.faint_bg_color = Color32::from_rgb(20, 25, 34);
    visuals.extreme_bg_color = Color32::from_rgb(10, 12, 17);
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(22, 27, 36);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(38, 46, 62));
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 35, 48);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 48, 66);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, acc);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
    visuals.widgets.active.bg_fill = acc.linear_multiply(0.32);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, acc);
    visuals.selection.bg_fill = acc.linear_multiply(0.28);
    visuals.selection.stroke = Stroke::new(1.0_f32, acc);
    visuals.window_corner_radius = CornerRadius::same(10);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgb(20, 25, 34))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(36, 44, 60)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
}

pub fn kpi_card(ui: &mut Ui, label: &str, value: &str, sub: &str, color: Color32) {
    card_frame().show(ui, |ui| {
        ui.set_min_width(145.0);
        ui.label(egui::RichText::new(label).size(11.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);
        ui.label(egui::RichText::new(value).size(22.0).strong().color(color));
        if !sub.is_empty() {
            ui.label(egui::RichText::new(sub).size(11.0).color(Color32::from_rgb(120, 134, 155)));
        }
    });
}

pub fn section_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(egui::RichText::new(title).size(22.0).strong().color(Color32::from_rgb(238, 244, 252)));
    if !subtitle.is_empty() {
        ui.label(egui::RichText::new(subtitle).size(13.0).color(Color32::from_rgb(140, 156, 178)));
    }
    ui.add_space(8.0);
}

pub fn draw_crosshair(painter: &egui::Painter, center: Pos2, ch: &CrosshairSettings) {
    let col = Color32::from_rgba_unmultiplied(ch.color[0], ch.color[1], ch.color[2], ch.color[3]);
    let outline_col = Color32::from_rgba_unmultiplied(0, 0, 0, ch.color[3].min(210));
    let t = ch.thickness.max(1.0);
    let len = ch.length.max(1.0);
    let gap = ch.gap.max(0.0);

    if ch.show_lines {
        let rects = [
            Rect::from_min_max(Pos2::new(center.x - gap - len, center.y - t * 0.5), Pos2::new(center.x - gap, center.y + t * 0.5)),
            Rect::from_min_max(Pos2::new(center.x + gap, center.y - t * 0.5), Pos2::new(center.x + gap + len, center.y + t * 0.5)),
            Rect::from_min_max(Pos2::new(center.x - t * 0.5, center.y - gap - len), Pos2::new(center.x + t * 0.5, center.y - gap)),
            Rect::from_min_max(Pos2::new(center.x - t * 0.5, center.y + gap), Pos2::new(center.x + t * 0.5, center.y + gap + len)),
        ];
        if ch.outline {
            for r in rects {
                painter.rect_filled(r.expand(1.0), 0.0, outline_col);
            }
        }
        for r in rects {
            painter.rect_filled(r, 0.0, col);
        }
    }

    if ch.show_dot {
        let d = ch.dot_size.max(1.0) * 0.5;
        if ch.outline {
            painter.circle_filled(center, d + 1.0, outline_col);
        }
        painter.circle_filled(center, d, col);
    }
}
