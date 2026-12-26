//! UI gallery renderer (P4-1).
//!
//! Renders every widget kind from the theme system into a contact sheet
//! screenshot for visual verification.
//!
//! Run with: `cargo run --release --bin render_ui`

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use evolution_sim::preview::{capture_after, preview_app};
use evolution_sim::ui::{icons, theme};

fn main() {
    let mut app = preview_app("UI Gallery", 1000, 700, Color::srgb(0.09, 0.14, 0.18));
    app.add_plugins(EguiPlugin::default())
        .insert_resource(capture_after(60, "test_output/ui_gallery.png"))
        .add_systems(EguiPrimaryContextPass, ui_gallery_system);
    app.run();
}

fn ui_gallery_system(mut ctx: EguiContexts) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    theme::apply_theme(ctx);

    egui::CentralPanel::default().show(ctx, |ui| {
        ui.heading("EvolutionSim UI Gallery");
        ui.add_space(8.0);

        theme::section_header(ui, "Icons");
        let ink = theme::ThemeColors::load().text;
        for side in [15.0_f32, 44.0] {
            ui.horizontal_wrapped(|ui| {
                for icon in icons::Icon::ALL {
                    let room = egui::Vec2::splat(side.max(24.0));
                    let (rect, _) = ui.allocate_exact_size(room, egui::Sense::hover());
                    let rect = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
                    ui.painter().extend(icon.shapes(rect, ink));
                }
            });
        }
        ui.add_space(8.0);
        theme::section_header(ui, "Section Header");
        theme::stat_row(ui, "Population", "1,234");
        theme::stat_row(ui, "UPS", "60");
        theme::stat_row(ui, "Sim Time", "5m 30s");
        ui.add_space(8.0);

        theme::section_header(ui, "Progress Bars");
        theme::progress_bar_labeled(ui, "Energy", 0.75, egui::Color32::GREEN);
        theme::progress_bar_labeled(ui, "Health", 0.45, egui::Color32::YELLOW);
        theme::progress_bar_labeled(ui, "Maturity", 0.90, egui::Color32::from_rgb(77, 181, 179));
        ui.add_space(8.0);

        theme::section_header(ui, "Icon Buttons");
        ui.horizontal(|ui| {
            theme::icon_button(ui, "Play", "Play");
            theme::icon_button(ui, "Pause", "Pause");
            theme::icon_button(ui, "Fwd", "Speed Up");
            theme::icon_button(ui, "Skip", "Skip");
            theme::icon_button(ui, "Save", "Save");
            theme::icon_button(ui, "Cfg", "Settings");
        });
        ui.add_space(8.0);

        theme::section_header(ui, "Panel Frame");
        theme::panel_frame().show(ui, |ui| {
            theme::stat_row(ui, "Inside Frame", "Yes");
            ui.label("This text is inside a panel frame.");
        });
    });
}
