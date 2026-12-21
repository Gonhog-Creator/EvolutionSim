//! Fixed poses spanning the Swimmer Lab skin parameters.
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use evolution_sim::preview::{capture_after, preview_app};
fn main() {
    let mut app = preview_app("Fin and pigment studies", 1280, 720, Color::BLACK);
    app.add_plugins(EguiPlugin::default())
        .insert_resource(capture_after(45, "test_output/swimmers.png"))
        .add_systems(EguiPrimaryContextPass, show)
        .run();
}
fn show(mut ctx: EguiContexts) {
    let Ok(ctx) = ctx.ctx_mut() else { return };
    let frame = egui::Frame::NONE.fill(egui::Color32::from_rgb(6, 24, 36));
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        let r = ui.max_rect();
        let p = ui.painter();
        let scale = (r.width() / 12.).min(r.height() / 7.8);
        for (i, (rgb, widths, fins, pattern, eyes)) in [
            ([71, 213, 193], [0.7, 1.3, 1.1], [0.95, 0.35, 0.7], 0.24, 2),
            ([251, 147, 78], [1.1, 1.4, 0.9], [0.32, 0.97, 0.], 0.92, 1),
            (
                [160, 141, 255],
                [0.9, 0.72, 0.85],
                [0.95, 0., 0.21],
                0.49,
                3,
            ),
            (
                [241, 100, 133],
                [0.73, 1.35, 1.36],
                [0., 0.91, 0.83],
                0.74,
                4,
            ),
            ([128, 202, 252], [1.4, 1.2, 0.91], [0.61, 0.48, 0.], 0.18, 2),
            ([207, 220, 94], [0.68, 0.85, 1.4], [0.81, 0., 0.89], 0.98, 2),
        ]
        .into_iter()
        .enumerate()
        {
            let center = r.min
                + egui::vec2(
                    r.width() * (0.27 + 0.5 * (i % 2) as f32),
                    r.height() * (0.5 + (i / 2) as f32) / 3.,
                );
            let bend = [0.48, -0.6, 0.05, -0.42, 0.72, -0.33][i];
            let points = [
                (-1.5, bend),
                (-0.51, 0.),
                (0.52, -bend * 0.22),
                (1.5, bend * 0.24),
            ]
            .map(|(x, y)| center + egui::vec2(x, y) * scale);
            evolution_sim::skin::draw(
                p,
                points,
                scale,
                egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                widths,
                fins,
                pattern,
                eyes,
                false,
            );
        }
    });
}
