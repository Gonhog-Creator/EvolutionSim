//! egui theme and design system for EvolutionSim (P4-1).
//!
//! Loads colors from `assets/style/palette.yaml` and provides helper
//! constructors for consistent UI elements: section headers, stat rows,
//! icon buttons, and labeled progress bars.

#![allow(dead_code)]

use bevy_egui::egui;

/// Parsed theme colors from `palette.yaml`, converted to egui Color32.
#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    pub panel: egui::Color32,
    pub panel_light: egui::Color32,
    pub text: egui::Color32,
    pub muted: egui::Color32,
    pub accent: egui::Color32,
    pub warning: egui::Color32,
    pub danger: egui::Color32,
}

impl ThemeColors {
    /// Parse a hex color string like "#17232d" into an egui Color32.
    fn from_hex(hex: &str) -> egui::Color32 {
        let hex = hex.trim_start_matches('#');
        let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
        egui::Color32::from_rgb(r, g, b)
    }

    /// Load theme colors from the palette YAML file at compile time.
    pub fn load() -> Self {
        let yaml = include_str!("../../assets/style/palette.yaml");
        // Simple line-based parser for the `ui:` section.
        let mut panel = "#17232d";
        let mut panel_light = "#263743";
        let mut text = "#e4e8e7";
        let mut muted = "#8d9ba1";
        let mut accent = "#4db5b3";
        let mut warning = "#e7ad45";
        let mut danger = "#d9534f";
        let mut in_ui = false;
        for line in yaml.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("ui:") {
                in_ui = true;
                continue;
            }
            if in_ui && !line.starts_with(' ') && !trimmed.is_empty() {
                in_ui = false;
            }
            if !in_ui {
                continue;
            }
            if let Some((key, val)) = trimmed.split_once(':') {
                let val = val.trim().trim_matches('"');
                match key.trim() {
                    "panel" => panel = val,
                    "panel_light" => panel_light = val,
                    "text" => text = val,
                    "muted" => muted = val,
                    "accent" => accent = val,
                    "warning" => warning = val,
                    "danger" => danger = val,
                    _ => {}
                }
            }
        }
        Self {
            panel: Self::from_hex(panel),
            panel_light: Self::from_hex(panel_light),
            text: Self::from_hex(text),
            muted: Self::from_hex(muted),
            accent: Self::from_hex(accent),
            warning: Self::from_hex(warning),
            danger: Self::from_hex(danger),
        }
    }
}

/// Spacing scale: 4, 8, 12, 16.
pub const SPACING: [f32; 4] = [4.0, 8.0, 12.0, 16.0];

/// Spacing scale as i8 for egui Margin.
pub const SPACING_I8: [i8; 4] = [4, 8, 12, 16];

// Retro/90s bevel edge colors.
const BEVEL_HI: egui::Color32 = egui::Color32::from_rgb(0x5a, 0x60, 0x68);
const BEVEL_LO: egui::Color32 = egui::Color32::from_rgb(0x10, 0x12, 0x14);

/// Apply the EvolutionSim theme to an egui context.
///
/// Retro/90s Factorio-style: hard square corners, visible borders, dark
/// gunmetal panels, amber accents, no shadows or rounded corners.
pub fn apply_theme(ctx: &egui::Context) {
    let colors = ThemeColors::load();
    let mut style = egui::Style::default();

    // Panel backgrounds.
    style.visuals.panel_fill = colors.panel;
    style.visuals.window_fill = colors.panel;
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(0x14, 0x16, 0x19);
    style.visuals.faint_bg_color = colors.panel_light;

    // Square corners everywhere — the retro look.
    let square = egui::CornerRadius::ZERO;
    style.visuals.widgets.noninteractive.corner_radius = square;
    style.visuals.widgets.inactive.corner_radius = square;
    style.visuals.widgets.hovered.corner_radius = square;
    style.visuals.widgets.active.corner_radius = square;
    style.visuals.widgets.open.corner_radius = square;
    style.visuals.window_corner_radius = square;
    style.visuals.menu_corner_radius = square;

    // No shadows — hard-edged retro panels.
    style.visuals.window_shadow = egui::Shadow::NONE;
    style.visuals.popup_shadow = egui::Shadow::NONE;

    // Widgets: dark fill with a visible border — chunky retro chrome.
    style.visuals.widgets.noninteractive.bg_fill = colors.panel;
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0f32, colors.muted);
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0f32, BEVEL_LO);
    style.visuals.widgets.inactive.bg_fill = colors.panel_light;
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0f32, colors.text);
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0f32, BEVEL_HI);
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(0x45, 0x4b, 0x52);
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0f32, colors.accent);
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0f32, colors.accent);
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(0x4e, 0x54, 0x5c);
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0f32, colors.text);
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0f32, BEVEL_LO);
    style.visuals.widgets.open.bg_fill = colors.panel_light;

    // Selection.
    style.visuals.selection.bg_fill = colors.accent;
    style.visuals.selection.stroke = egui::Stroke::new(1.0f32, colors.text);

    // Hyperlinks.
    style.visuals.hyperlink_color = colors.accent;

    // Window border: a visible 2px highlight edge.
    style.visuals.window_stroke = egui::Stroke::new(2.0f32, BEVEL_HI);

    // Spacing — a little chunkier than default.
    style.spacing.item_spacing = egui::vec2(SPACING[1], SPACING[1]);
    style.spacing.window_margin = egui::Margin::same(SPACING_I8[2]);
    style.spacing.button_padding = egui::vec2(SPACING[2], SPACING[1]);

    ctx.set_style(style);
}

/// Paint a Win95-style bevel inside `rect`: light top/left + dark bottom/right
/// when `raised`, inverted when `pressed`.
pub fn paint_bevel(painter: &egui::Painter, rect: egui::Rect, raised: bool) {
    let (hi, lo) = if raised {
        (BEVEL_HI, BEVEL_LO)
    } else {
        (BEVEL_LO, BEVEL_HI)
    };
    let inner = rect.shrink(1.0);
    // Top + left highlight, bottom + right shadow.
    painter.hline(
        inner.left()..=inner.right(),
        inner.top(),
        egui::Stroke::new(1.0f32, hi),
    );
    painter.vline(
        inner.left(),
        inner.top()..=inner.bottom(),
        egui::Stroke::new(1.0f32, hi),
    );
    painter.hline(
        inner.left()..=inner.right(),
        inner.bottom(),
        egui::Stroke::new(1.0f32, lo),
    );
    painter.vline(
        inner.right(),
        inner.top()..=inner.bottom(),
        egui::Stroke::new(1.0f32, lo),
    );
}

/// Bevy system that applies the theme to the egui context each frame.
pub fn apply_theme_system(mut ctx: bevy_egui::EguiContexts) {
    if let Ok(ctx) = ctx.ctx_mut() {
        apply_theme(ctx);
    }
}

/// A panel frame with square corners and a visible border.
pub fn panel_frame() -> egui::Frame {
    let colors = ThemeColors::load();
    egui::Frame {
        fill: colors.panel,
        stroke: egui::Stroke::new(1.0f32, BEVEL_HI),
        inner_margin: egui::Margin::same(SPACING_I8[2]),
        corner_radius: egui::CornerRadius::ZERO,
        ..egui::Frame::default()
    }
}

/// A chunky retro button: square, beveled edges, monospace label.
/// Returns the egui Response so callers can check `.clicked()`.
pub fn retro_button(ui: &mut egui::Ui, label: &str, min_size: egui::Vec2) -> egui::Response {
    retro_button_fill(ui, label, min_size, None)
}

/// Like `retro_button` but with an explicit fill color (e.g. green "Generate").
pub fn retro_button_fill(
    ui: &mut egui::Ui,
    label: &str,
    min_size: egui::Vec2,
    fill: Option<egui::Color32>,
) -> egui::Response {
    let colors = ThemeColors::load();
    let (rect, response) = ui.allocate_exact_size(min_size, egui::Sense::click());

    let base = fill.unwrap_or(colors.panel_light);
    let bg = if response.is_pointer_button_down_on() {
        // Pressed: darker + sunken bevel.
        egui::Color32::from_rgb(
            base.r().saturating_sub(20),
            base.g().saturating_sub(20),
            base.b().saturating_sub(20),
        )
    } else if response.hovered() {
        egui::Color32::from_rgb(
            base.r().saturating_add(16),
            base.g().saturating_add(16),
            base.b().saturating_add(16),
        )
    } else {
        base
    };

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, bg);
        paint_bevel(painter, rect, !response.is_pointer_button_down_on());
        if response.hovered() {
            // Amber edge on hover.
            painter.rect_stroke(
                rect.shrink(0.5),
                0.0,
                egui::Stroke::new(1.0f32, colors.accent),
                egui::StrokeKind::Inside,
            );
        }
        let text_pos = egui::pos2(rect.center().x, rect.center().y);
        painter.text(
            text_pos,
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::monospace(14.0),
            colors.text,
        );
    }
    response
}

/// A sunken (inset) input-field frame — dark fill + inverted bevel.
pub fn sunken_frame() -> egui::Frame {
    egui::Frame {
        fill: egui::Color32::from_rgb(0x10, 0x12, 0x15),
        stroke: egui::Stroke::new(1.0f32, BEVEL_HI),
        inner_margin: egui::Margin::symmetric(SPACING_I8[1], SPACING_I8[0]),
        corner_radius: egui::CornerRadius::ZERO,
        ..egui::Frame::default()
    }
}

/// A section header label — monospace, amber, retro.
pub fn section_header(ui: &mut egui::Ui, label: &str) {
    let colors = ThemeColors::load();
    ui.add_space(SPACING[0]);
    ui.label(
        egui::RichText::new(label)
            .strong()
            .monospace()
            .color(colors.accent)
            .size(14.0),
    );
    ui.separator();
}

/// A stat row: "Label: value".
pub fn stat_row(ui: &mut egui::Ui, label: &str, value: &str) {
    let colors = ThemeColors::load();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(colors.muted).size(12.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).color(colors.text).size(12.0));
        });
    });
}

/// An icon button with a tooltip — square, beveled.
pub fn icon_button(ui: &mut egui::Ui, icon: &str, tooltip: &str) -> bool {
    let response = retro_button(ui, icon, egui::vec2(64.0, 24.0));
    let clicked = response.clicked();
    if !clicked {
        response.on_hover_text(tooltip);
    }
    clicked
}

/// A labeled progress bar.
pub fn progress_bar_labeled(ui: &mut egui::Ui, label: &str, fraction: f32, color: egui::Color32) {
    let colors = ThemeColors::load();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(colors.muted).size(11.0));
        let bar = egui::ProgressBar::new(fraction.clamp(0.0, 1.0))
            .fill(color)
            .desired_width(ui.available_width());
        ui.add(bar);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_colors_load_from_yaml() {
        let colors = ThemeColors::load();
        assert_eq!(colors.panel, egui::Color32::from_rgb(0x1e, 0x21, 0x26));
        assert_eq!(colors.accent, egui::Color32::from_rgb(0xe8, 0xa3, 0x3d));
    }
}
