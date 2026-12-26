//! Interface icons drawn as vector shapes.
//!
//! Strokes stay sharp at any interface scale and take the theme's colours, so
//! there are no image files to load. Shapes are laid out on a unit square with
//! the origin in the upper left corner.

use bevy_egui::egui::{self, Color32, Pos2, Rect, Response, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    /// One, two or three arrows.
    Speed(u8),
    Menu,
    Inspect,
    Journal,
    Family,
    Chart,
    Layers,
    Tools,
    Watch,
    Help,
    Fish,
    Microbe,
    Sun,
    Moon,
    Home,
    Save,
    Archive,
    Settings,
    NewOcean,
    Lab,
    Leave,
    Heart,
    Genome,
    Traits,
    Brain,
    Follow,
}

impl Icon {
    pub const ALL: [Self; 30] = [
        Self::Play,
        Self::Pause,
        Self::Speed(1),
        Self::Speed(2),
        Self::Speed(3),
        Self::Menu,
        Self::Inspect,
        Self::Journal,
        Self::Family,
        Self::Chart,
        Self::Layers,
        Self::Tools,
        Self::Watch,
        Self::Help,
        Self::Fish,
        Self::Microbe,
        Self::Sun,
        Self::Moon,
        Self::Home,
        Self::Save,
        Self::Archive,
        Self::Settings,
        Self::NewOcean,
        Self::Lab,
        Self::Leave,
        Self::Heart,
        Self::Genome,
        Self::Traits,
        Self::Brain,
        Self::Follow,
    ];

    /// The icon's shapes inside `rect`.
    pub fn shapes(self, rect: Rect, color: Color32) -> Vec<Shape> {
        let unit = rect.width().min(rect.height());
        let origin = rect.center() - Vec2::splat(unit * 0.5);
        let at = |x: f32, y: f32| origin + vec2(x, y) * unit;
        let pen = Stroke::new((unit * 0.095).max(1.2), color);
        let faint = color.gamma_multiply(0.35);
        let line = |points: &[(f32, f32)]| {
            Shape::line(points.iter().map(|&(x, y)| at(x, y)).collect(), pen)
        };
        let solid = |points: &[(f32, f32)], fill: Color32| {
            let points = points.iter().map(|&(x, y)| at(x, y)).collect();
            Shape::convex_polygon(points, fill, Stroke::NONE)
        };
        let ring = |x: f32, y: f32, r: f32| Shape::circle_stroke(at(x, y), r * unit, pen);
        let dot = |x: f32, y: f32, r: f32| Shape::circle_filled(at(x, y), r * unit, color);
        let bar = |x: f32, y: f32, w: f32, h: f32| {
            let size = vec2(w, h) * unit;
            Shape::rect_filled(Rect::from_min_size(at(x, y), size), unit * 0.05, color)
        };
        // An ellipse arc in turns, clockwise from the right.
        let arc = |x: f32, y: f32, rx: f32, ry: f32, from: f32, to: f32| -> Vec<Pos2> {
            (0..=24)
                .map(|i| (from + (to - from) * i as f32 / 24.0) * TAU)
                .map(|a| at(x + rx * a.cos(), y + ry * a.sin()))
                .collect()
        };
        match self {
            Self::Play => vec![solid(&[(0.24, 0.12), (0.86, 0.50), (0.24, 0.88)], color)],
            Self::Pause => vec![bar(0.20, 0.14, 0.21, 0.72), bar(0.59, 0.14, 0.21, 0.72)],
            Self::Speed(arrows) => {
                let start = 0.5 - 0.145 * f32::from(arrows);
                (0..arrows)
                    .map(|i| start + 0.27 * f32::from(i))
                    .map(|x| line(&[(x, 0.24), (x + 0.24, 0.50), (x, 0.76)]))
                    .collect()
            }
            Self::Menu => [0.24, 0.50, 0.76]
                .map(|y| line(&[(0.14, y), (0.86, y)]))
                .to_vec(),
            Self::Inspect => vec![
                Shape::circle_filled(at(0.42, 0.42), 0.28 * unit, faint),
                ring(0.42, 0.42, 0.28),
                line(&[(0.63, 0.63), (0.90, 0.90)]),
            ],
            Self::Journal => vec![
                solid(
                    &[(0.50, 0.24), (0.90, 0.16), (0.90, 0.78), (0.50, 0.86)],
                    faint,
                ),
                line(&[
                    (0.50, 0.24),
                    (0.10, 0.16),
                    (0.10, 0.78),
                    (0.50, 0.86),
                    (0.90, 0.78),
                    (0.90, 0.16),
                    (0.50, 0.24),
                    (0.50, 0.86),
                ]),
            ],
            Self::Family => vec![
                line(&[(0.50, 0.22), (0.50, 0.50)]),
                line(&[(0.20, 0.76), (0.20, 0.50), (0.80, 0.50), (0.80, 0.76)]),
                line(&[(0.50, 0.50), (0.50, 0.76)]),
                dot(0.50, 0.18, 0.14),
                dot(0.20, 0.80, 0.11),
                dot(0.50, 0.80, 0.11),
                dot(0.80, 0.80, 0.11),
            ],
            Self::Chart => vec![
                bar(0.16, 0.54, 0.17, 0.26),
                bar(0.42, 0.34, 0.17, 0.46),
                bar(0.68, 0.12, 0.17, 0.68),
                line(&[(0.08, 0.90), (0.92, 0.90)]),
            ],
            Self::Layers => vec![
                solid(
                    &[(0.50, 0.08), (0.92, 0.32), (0.50, 0.56), (0.08, 0.32)],
                    color,
                ),
                line(&[(0.08, 0.52), (0.50, 0.76), (0.92, 0.52)]),
                line(&[(0.08, 0.70), (0.50, 0.94), (0.92, 0.70)]),
            ],
            // Three sliders.
            Self::Tools => [(0.22, 0.66), (0.50, 0.32), (0.78, 0.58)]
                .into_iter()
                .flat_map(|(y, knob)| [line(&[(0.08, y), (0.92, y)]), dot(knob, y, 0.12)])
                .collect(),
            Self::Watch => {
                // Separate lids, because a joined sharp corner draws a spike.
                let upper = arc(0.50, 0.80, 0.50, 0.58, 0.59, 0.91);
                let lower = arc(0.50, 0.20, 0.50, 0.58, 0.09, 0.41);
                vec![
                    Shape::line(upper, pen),
                    Shape::line(lower, pen),
                    dot(0.50, 0.50, 0.15),
                ]
            }
            Self::Help => {
                let mut hook = arc(0.50, 0.38, 0.14, 0.13, 0.50, 1.12);
                hook.push(at(0.50, 0.58));
                vec![
                    ring(0.50, 0.50, 0.42),
                    Shape::line(hook, pen),
                    dot(0.50, 0.73, 0.06),
                ]
            }
            Self::Fish => {
                let body: Vec<_> = arc(0.58, 0.50, 0.36, 0.23, 0.0, 1.0);
                vec![
                    Shape::convex_polygon(body, color, Stroke::NONE),
                    solid(
                        &[(0.32, 0.50), (0.05, 0.24), (0.13, 0.50), (0.05, 0.76)],
                        color,
                    ),
                    Shape::circle_filled(
                        at(0.77, 0.44),
                        0.05 * unit,
                        Color32::from_black_alpha(190),
                    ),
                ]
            }
            Self::Microbe => {
                let mut parts = vec![
                    Shape::circle_filled(at(0.50, 0.50), 0.27 * unit, faint),
                    ring(0.50, 0.50, 0.27),
                    dot(0.55, 0.47, 0.09),
                ];
                parts.extend((0..8).map(|i| {
                    let (y, x) = (i as f32 / 8.0 * TAU).sin_cos();
                    line(&[
                        (0.50 + 0.31 * x, 0.50 + 0.31 * y),
                        (0.50 + 0.45 * x, 0.50 + 0.45 * y),
                    ])
                }));
                parts
            }
            Self::Home => vec![
                line(&[(0.08, 0.50), (0.50, 0.12), (0.92, 0.50)]),
                line(&[(0.22, 0.50), (0.22, 0.88), (0.78, 0.88), (0.78, 0.50)]),
                bar(0.42, 0.60, 0.16, 0.28),
            ],
            // An arrow into a tray.
            Self::Save => vec![
                line(&[(0.50, 0.10), (0.50, 0.60)]),
                line(&[(0.29, 0.41), (0.50, 0.62), (0.71, 0.41)]),
                line(&[(0.12, 0.62), (0.12, 0.88), (0.88, 0.88), (0.88, 0.62)]),
            ],
            Self::Archive => vec![
                solid(
                    &[(0.10, 0.36), (0.90, 0.36), (0.90, 0.82), (0.10, 0.82)],
                    faint,
                ),
                line(&[
                    (0.10, 0.50),
                    (0.10, 0.18),
                    (0.40, 0.18),
                    (0.50, 0.34),
                    (0.90, 0.34),
                    (0.90, 0.84),
                    (0.10, 0.84),
                    (0.10, 0.50),
                ]),
            ],
            Self::Settings => {
                let mut parts = vec![ring(0.50, 0.50, 0.24)];
                parts.extend((0..8).map(|i| {
                    let (y, x) = ((i as f32 + 0.5) / 8.0 * TAU).sin_cos();
                    let (a, b) = (0.29, 0.43);
                    let wide = Stroke::new(pen.width * 1.7, color);
                    let ends = [
                        at(0.50 + a * x, 0.50 + a * y),
                        at(0.50 + b * x, 0.50 + b * y),
                    ];
                    Shape::line_segment(ends, wide)
                }));
                parts
            }
            // Waves under a plus.
            Self::NewOcean => {
                let wave = |y: f32| {
                    let points = (0..=20).map(|i| i as f32 / 20.0);
                    let points =
                        points.map(|t| at(0.08 + 0.84 * t, y + 0.06 * (t * 2.0 * TAU).sin()));
                    Shape::line(points.collect(), pen)
                };
                vec![
                    line(&[(0.50, 0.06), (0.50, 0.46)]),
                    line(&[(0.30, 0.26), (0.70, 0.26)]),
                    wave(0.66),
                    wave(0.87),
                ]
            }
            Self::Lab => vec![
                solid(
                    &[(0.30, 0.60), (0.70, 0.60), (0.84, 0.88), (0.16, 0.88)],
                    faint,
                ),
                line(&[(0.30, 0.12), (0.70, 0.12)]),
                line(&[
                    (0.40, 0.12),
                    (0.40, 0.42),
                    (0.15, 0.89),
                    (0.85, 0.89),
                    (0.60, 0.42),
                    (0.60, 0.12),
                ]),
            ],
            // A doorway with an arrow out.
            Self::Leave => vec![
                line(&[(0.52, 0.14), (0.14, 0.14), (0.14, 0.86), (0.52, 0.86)]),
                line(&[(0.38, 0.50), (0.90, 0.50)]),
                line(&[(0.70, 0.30), (0.90, 0.50), (0.70, 0.70)]),
            ],
            // One closed curve, since overlapping filled parts show seams.
            Self::Heart => {
                let steps = (0..=32).map(|i| i as f32 / 32.0 * TAU);
                let curve = steps.map(|t| {
                    let y = 13.0 * t.cos()
                        - 5.0 * (2.0 * t).cos()
                        - 2.0 * (3.0 * t).cos()
                        - (4.0 * t).cos();
                    at(0.50 + 0.025 * 16.0 * t.sin().powi(3), 0.46 - 0.025 * y)
                });
                vec![Shape::line(curve.collect(), pen)]
            }
            // Two strands and the rungs between them.
            Self::Genome => {
                let side = |t: f32| 0.26 * (t * 0.75 * TAU).cos();
                let strand = |sign: f32| {
                    let steps = (0..=24).map(|i| i as f32 / 24.0);
                    let steps = steps.map(|t| at(0.50 + sign * side(t), 0.08 + 0.84 * t));
                    Shape::line(steps.collect(), pen)
                };
                let mut parts = vec![strand(1.0), strand(-1.0)];
                parts.extend([0.08, 0.60, 0.72].map(|t| {
                    let y = 0.08 + 0.84 * t;
                    line(&[(0.50 - side(t), y), (0.50 + side(t), y)])
                }));
                parts
            }
            // A chart with three axes.
            Self::Traits => vec![
                solid(&[(0.50, 0.24), (0.72, 0.64), (0.24, 0.66)], faint),
                line(&[(0.50, 0.08), (0.92, 0.82), (0.08, 0.82), (0.50, 0.08)]),
                dot(0.50, 0.30, 0.08),
                dot(0.70, 0.66, 0.08),
                dot(0.28, 0.66, 0.08),
            ],
            // A small network.
            Self::Brain => {
                let (left, right) = ([0.20, 0.80], [0.20, 0.50, 0.80]);
                let mut parts = Vec::new();
                for a in left {
                    for b in right {
                        let ends = [at(0.20, a), at(0.80, b)];
                        parts.push(Shape::line_segment(ends, Stroke::new(1.0_f32, faint)));
                    }
                }
                parts.extend(left.map(|y| dot(0.20, y, 0.12)));
                parts.extend(right.map(|y| dot(0.80, y, 0.12)));
                parts
            }
            Self::Follow => {
                let mut parts = vec![ring(0.50, 0.50, 0.28), dot(0.50, 0.50, 0.09)];
                parts.extend(
                    [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].map(|(x, y)| {
                        line(&[
                            (0.50 + 0.28 * x, 0.50 + 0.28 * y),
                            (0.50 + 0.46 * x, 0.50 + 0.46 * y),
                        ])
                    }),
                );
                parts
            }
            Self::Sun => {
                let mut parts = vec![dot(0.50, 0.50, 0.20)];
                parts.extend((0..8).map(|i| {
                    let (y, x) = (i as f32 / 8.0 * TAU).sin_cos();
                    line(&[
                        (0.50 + 0.32 * x, 0.50 + 0.32 * y),
                        (0.50 + 0.45 * x, 0.50 + 0.45 * y),
                    ])
                }));
                parts
            }
            Self::Moon => {
                // A crescent is not convex, so fill a strip between its two
                // edges. The thin lines smooth them.
                let outer = arc(0.46, 0.50, 0.38, 0.38, 0.12, 0.88);
                let inner = arc(0.64, 0.50, 0.30, 0.28, 0.21, 0.79);
                let mut strip = egui::Mesh::default();
                for (i, (a, b)) in outer.iter().zip(&inner).enumerate() {
                    strip.colored_vertex(*a, color);
                    strip.colored_vertex(*b, color);
                    if i > 0 {
                        let n = i as u32 * 2;
                        strip.add_triangle(n - 2, n - 1, n);
                        strip.add_triangle(n - 1, n + 1, n);
                    }
                }
                let thin = Stroke::new(0.8_f32, color);
                vec![
                    Shape::mesh(strip),
                    Shape::line(outer, thin),
                    Shape::line(inner, thin),
                ]
            }
        }
    }
}

const SIDE: f32 = 15.0;

/// An icon on its own, as wide as a line of text is tall.
pub fn show(ui: &mut Ui, icon: Icon, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIDE), egui::Sense::hover());
    ui.painter().extend(icon.shapes(rect, color));
    response
}

/// Draw an icon inside the left end of a wide button.
pub fn on_button(ui: &Ui, button: Response, icon: Icon) -> Response {
    let side = (button.rect.height() * 0.46).clamp(13.0, 20.0);
    let middle = button.rect.left_center() + vec2(12.0 + side * 0.5, 0.0);
    let ink = super::theme::ThemeColors::load().accent;
    let ink = if ui.is_enabled() {
        ink
    } else {
        ink.gamma_multiply(0.4)
    };
    let place = Rect::from_center_size(middle, Vec2::splat(side));
    ui.painter().extend(icon.shapes(place, ink));
    button
}

/// A toolbar button with an icon and a label. An empty label leaves the icon,
/// and `name` is what screen readers say.
pub fn button(ui: &mut Ui, icon: Icon, label: &str, name: &str, selected: bool) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = (!label.is_empty()).then(|| {
        ui.painter()
            .layout_no_wrap(label.into(), font, Color32::PLACEHOLDER)
    });
    let words = text.as_ref().map_or(0.0, |t| t.size().x + 7.0);
    let size = vec2(SIDE + words + 18.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, name)
    });
    if ui.is_rect_visible(rect) {
        let look = ui.style().interact_selectable(&response, selected);
        // Quiet until it is hovered or on, so a full bar stays readable.
        if selected || response.hovered() || response.has_focus() {
            ui.painter().rect(
                rect,
                look.corner_radius,
                look.bg_fill,
                look.bg_stroke,
                egui::StrokeKind::Inside,
            );
        }
        let ink = look.text_color();
        let accent = super::theme::ThemeColors::load().accent;
        let left = Rect::from_center_size(
            pos2(rect.left() + 9.0 + SIDE * 0.5, rect.center().y),
            Vec2::splat(SIDE),
        );
        let tint = if selected { ink } else { accent };
        ui.painter().extend(icon.shapes(left, tint));
        if let Some(text) = text {
            let at = pos2(left.right() + 7.0, rect.center().y - text.size().y * 0.5);
            ui.painter().galley(at, text, ink);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_distinct_and_stay_inside_their_square() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(64.0));
        let mut seen = Vec::new();
        for icon in Icon::ALL {
            let shapes = icon.shapes(rect, Color32::WHITE);
            assert!(!shapes.is_empty());
            for shape in &shapes {
                let bounds = shape.visual_bounding_rect();
                assert!(bounds.is_finite(), "{icon:?}");
                assert!(
                    rect.expand(1.0).contains_rect(bounds),
                    "{icon:?} {bounds:?}"
                );
            }
            assert!(!seen.contains(&shapes), "{icon:?}");
            seen.push(shapes);
        }
    }

    /// Run with `cargo test --release --lib icon_costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn icon_costs() {
        let place = Rect::from_min_size(Pos2::ZERO, Vec2::splat(16.0));
        let begun = std::time::Instant::now();
        for _ in 0..2_000 {
            for icon in Icon::ALL {
                std::hint::black_box(icon.shapes(place, Color32::WHITE));
            }
        }
        let each = begun.elapsed().as_secs_f64() * 1e6 / (2_000 * Icon::ALL.len()) as f64;
        println!("cost,icon,{each:.2} us");
    }
}
