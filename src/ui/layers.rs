//! One way at a time of looking at the water: a colour for every tile, a key that
//! says what the colours mean, and the number under the pointer. It reads the
//! ocean and never changes it.
use super::{layout, theme, walls::WallTool};
use crate::{
    camera::ClearView,
    config::Settings,
    currents::{Currents, TILE_METRES},
    state::{AppState, DebugZones},
    world::{LightGrid, TileKind, WorldGrid},
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

/// Below the dark of shut waters, above everything that lives.
const DEPTH: f32 = 7.5;
/// How much of the ocean a layer covers.
const COVER: u8 = 205;
/// Where a layer has nothing to say, such as rock in a layer about water.
const NOTHING: [u8; 4] = [5, 9, 14, 215];
/// Seconds of real time between two looks at the water.
const EVERY: f32 = 0.25;

type Stop = (f32, [u8; 3]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Heat,
    Oxygen,
    Food,
    Plankton,
    VentGas,
    Light,
    Currents,
}

impl Layer {
    pub const ALL: [Self; 7] = [
        Self::Heat,
        Self::Oxygen,
        Self::Food,
        Self::Plankton,
        Self::VentGas,
        Self::Light,
        Self::Currents,
    ];
    const KEYS: [KeyCode; 7] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Heat => "Heat",
            Self::Oxygen => "Oxygen",
            Self::Food => "Food",
            Self::Plankton => "Plankton",
            Self::VentGas => "Vent gas",
            Self::Light => "Light",
            Self::Currents => "Currents",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Heat => {
                "Magma heats the rock, rock heats the water, and the surface cools to the air."
            }
            Self::Oxygen => {
                "What animals breathe. It comes from the air and from life that uses light."
            }
            Self::Food => {
                "Nutrients in the water. They feed plants, plankton and cells, and come from vents and from the dead."
            }
            Self::Plankton => "Life too small to draw. Animals graze on it.",
            Self::VentGas => {
                "Sulfide and methane from vents and seeps. Some cells live on them without light."
            }
            Self::Light => {
                "What is left of the sun at each depth, with glowing rock and life. Dark at night."
            }
            Self::Currents => "Speed of the water. Lines show where it goes.",
        }
    }

    /// Colours and the values they stand for. The key gives each the same room,
    /// so a layer can look closely at small values and still show large ones.
    fn stops(self) -> &'static [Stop] {
        match self {
            Self::Heat => &[
                (0.0, [38, 46, 140]),
                (8.0, [34, 104, 200]),
                (12.0, [40, 170, 190]),
                (16.0, [70, 180, 110]),
                (20.0, [214, 200, 70]),
                (30.0, [236, 124, 42]),
                (60.0, [206, 44, 40]),
                (300.0, [255, 150, 60]),
                (1100.0, [255, 244, 200]),
            ],
            Self::Oxygen => &[
                (0.0, [120, 22, 44]),
                (2.0, [204, 84, 50]),
                (4.0, [226, 184, 84]),
                (7.0, [84, 176, 170]),
                (10.0, [70, 190, 240]),
                (14.0, [206, 244, 255]),
            ],
            Self::Food => &[
                (0.0, [16, 22, 34]),
                (5.0, [74, 50, 40]),
                (15.0, [150, 88, 36]),
                (40.0, [226, 154, 48]),
                (100.0, [255, 238, 160]),
            ],
            Self::Plankton => &[
                (0.0, [12, 22, 34]),
                (2.0, [20, 66, 62]),
                (8.0, [40, 140, 86]),
                (25.0, [146, 214, 84]),
                (60.0, [246, 255, 180]),
            ],
            Self::VentGas => &[
                (0.0, [14, 20, 34]),
                (0.1, [60, 40, 100]),
                (0.5, [140, 56, 140]),
                (2.0, [230, 100, 110]),
                (5.0, [255, 210, 130]),
            ],
            Self::Light => &[
                (0.0, [6, 9, 20]),
                (5.0, [26, 46, 92]),
                (20.0, [54, 118, 150]),
                (50.0, [170, 196, 140]),
                (100.0, [255, 246, 196]),
            ],
            Self::Currents => &[
                (0.0, [12, 20, 36]),
                (0.2, [28, 62, 112]),
                (1.0, [44, 140, 170]),
                (2.5, [150, 220, 170]),
                (5.0, [255, 250, 200]),
            ],
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Self::Heat => "°C",
            Self::Oxygen | Self::VentGas => "mg/L",
            Self::Food | Self::Plankton | Self::Light => "%",
            Self::Currents => "cm/s",
        }
    }

    /// The value of a tile, or nothing where this layer does not apply.
    fn value(self, (grid, light, currents): Sea, i: usize) -> Option<f32> {
        let (w, _, tiles) = grid.export_tiles();
        let tile = &tiles[i];
        if tile.kind == TileKind::Air {
            return None;
        }
        if self == Self::Heat {
            return Some(tile.temperature);
        }
        if !tile.kind.is_water() {
            return None;
        }
        Some(match self {
            Self::Heat => tile.temperature,
            Self::Oxygen => tile.oxygen,
            Self::Food => tile.nutrients * 100.0,
            Self::Plankton => {
                100.0
                    * grid
                        .plankton
                        .as_ref()
                        .map_or(0.0, |p| p.living[i].iter().sum())
            }
            Self::VentGas => tile.h2s + tile.ch4,
            Self::Light => {
                let bands = light.light(i % w, i / w).spectrum.bands;
                100.0 * bands.iter().sum::<f32>() / bands.len() as f32
            }
            Self::Currents => {
                100.0 * TILE_METRES * currents.map_or(0.0, |c| c.middle_of(i % w, i / w).length())
            }
        })
    }

    fn color(self, value: f32) -> [u8; 3] {
        let stops = self.stops();
        let last = stops.len() - 1;
        let Some(next) = stops.iter().position(|s| s.0 > value) else {
            return stops[last].1;
        };
        if next == 0 {
            return stops[0].1;
        }
        let ((low, a), (high, b)) = (stops[next - 1], stops[next]);
        let part = (value - low) / (high - low);
        std::array::from_fn(|k| {
            (f32::from(a[k]) + (f32::from(b[k]) - f32::from(a[k])) * part).round() as u8
        })
    }
}

type Sea<'a> = (&'a WorldGrid, &'a LightGrid, Option<&'a Currents>);

/// The layer in view, if any.
#[derive(Resource, Default)]
pub struct Shown(pub Option<Layer>);

impl Shown {
    fn toggle(&mut self, layer: Layer) {
        self.0 = (self.0 != Some(layer)).then_some(layer);
    }
}

#[derive(Component)]
struct Picture;

pub(super) fn install(app: &mut App) {
    app.init_resource::<Shown>()
        .init_resource::<DebugZones>()
        .add_systems(OnEnter(AppState::InGame), |mut shown: ResMut<Shown>| {
            shown.0 = None;
        })
        .add_systems(
            Update,
            (
                keys.run_if(super::hotkeys::world_input_enabled),
                paint.run_if(in_state(AppState::InGame)),
            )
                .chain(),
        )
        .add_systems(
            EguiPrimaryContextPass,
            bar.run_if(in_state(AppState::InGame).and(layout::panels_visible)),
        );
}

fn keys(keys: Res<ButtonInput<KeyCode>>, mut shown: ResMut<Shown>) {
    if keys.just_pressed(KeyCode::Digit0) && shown.0.is_some() {
        shown.0 = None;
    }
    for (key, layer) in Layer::KEYS.into_iter().zip(Layer::ALL) {
        if keys.just_pressed(key) {
            shown.toggle(layer);
        }
    }
}

/// Four bytes for every tile, top row first.
fn pixels(layer: Layer, sea: Sea) -> Vec<u8> {
    let (w, h, _) = sea.0.export_tiles();
    (0..w * h)
        .flat_map(|i| match layer.value(sea, i) {
            Some(value) => {
                let [r, g, b] = layer.color(value);
                [r, g, b, COVER]
            }
            None => NOTHING,
        })
        .collect()
}

/// One picture over the ocean, a pixel for each tile.
#[allow(clippy::type_complexity)]
fn paint(
    shown: Res<Shown>,
    (grid, light, currents, settings): (
        Option<Res<WorldGrid>>,
        Option<Res<LightGrid>>,
        Option<Res<Currents>>,
        Res<Settings>,
    ),
    (time, mut waited): (Res<Time<Real>>, Local<f32>),
    mut zones: ResMut<DebugZones>,
    mut images: ResMut<Assets<Image>>,
    pictures: Query<(Entity, &Sprite), With<Picture>>,
    mut commands: Commands,
) {
    let lines = shown.0 == Some(Layer::Currents);
    if shown.is_changed() && zones.show_currents != lines {
        zones.show_currents = lines;
    }
    let Some(layer) = shown.0 else {
        pictures
            .iter()
            .for_each(|(old, _)| commands.entity(old).despawn());
        return;
    };
    let (Some(grid), Some(light)) = (grid, light) else {
        return;
    };
    *waited += time.delta_secs();
    if *waited < EVERY && !shown.is_changed() && !pictures.is_empty() {
        return;
    }
    *waited = 0.0;
    let data = pixels(layer, (&grid, &light, currents.as_deref()));
    if let Some((_, sprite)) = pictures.iter().next() {
        if let Some(image) = images.get_mut(&sprite.image) {
            image.data = Some(data);
        }
        return;
    }
    let mut image = Image::new(
        Extent3d {
            width: grid.width as u32,
            height: grid.height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    let sim = &settings.simulation;
    commands.spawn((
        Sprite {
            image: images.add(image),
            custom_size: Some(Vec2::new(sim.world_width, sim.world_height)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, DEPTH),
        Picture,
        DespawnOnExit(AppState::InGame),
    ));
}

/// A number as the key writes it.
fn short(value: f32) -> String {
    if value.fract().abs() < 0.05 || value.abs() >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// Buttons for all layers, and the key of the one in view.
#[allow(clippy::type_complexity)]
fn bar(
    mut contexts: EguiContexts,
    mut shown: ResMut<Shown>,
    (grid, light, currents, settings): (
        Res<WorldGrid>,
        Res<LightGrid>,
        Option<Res<Currents>>,
        Res<Settings>,
    ),
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    (clear, walls): (Res<ClearView>, Res<WallTool>),
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let whole = ctx.content_rect();
    let right = whole.left() + whole.width() * clear.0.max.x - 12.0;
    let top = whole.top() + whole.height() * clear.0.min.y + 10.0;
    let pointed = ctx
        .pointer_hover_pos()
        .filter(|_| !ctx.wants_pointer_input())
        .and_then(|at| {
            let (camera, place) = cameras.single().ok()?;
            let at = camera
                .viewport_to_world_2d(place, Vec2::new(at.x, at.y))
                .ok()?;
            let sim = &settings.simulation;
            let half = Vec2::new(sim.world_width, sim.world_height) * 0.5;
            if at.abs().cmpgt(half).any() {
                return None;
            }
            let (x, y) = grid.world_to_tile(at, sim.world_width, sim.world_height);
            Some(y * grid.width + x)
        });
    egui::Area::new(egui::Id::new("layers"))
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(egui::pos2(right, top))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            theme::glass().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.spacing_mut().button_padding = egui::vec2(7.0, 3.0);
                    for (i, layer) in Layer::ALL.into_iter().enumerate() {
                        let on = shown.0 == Some(layer);
                        let text = egui::RichText::new(layer.label()).size(12.5);
                        if ui
                            .selectable_label(on, text)
                            .on_hover_text(format!("{}\nKey {}", layer.about(), i + 1))
                            .clicked()
                        {
                            shown.toggle(layer);
                        }
                    }
                });
                let Some(layer) = shown.0 else { return };
                ui.add_space(2.0);
                key(ui, layer);
                let colors = theme::ThemeColors::load();
                let here = match pointed {
                    None => "Point at the water to read it".to_string(),
                    Some(i) if !walls.reveal && walls.shut(i) => "Waters still shut".to_string(),
                    Some(i) => match layer.value((&grid, &light, currents.as_deref()), i) {
                        Some(value) => format!(
                            "Here  {} {}   ·   {}",
                            short(value),
                            layer.unit(),
                            crate::ui::legacy::tile_kind_name(grid.export_tiles().2[i].kind)
                        ),
                        None => "Nothing to measure here".to_string(),
                    },
                };
                ui.colored_label(colors.text, here);
            });
        });
}

/// The colours of a layer with the values they stand for.
fn key(ui: &mut egui::Ui, layer: Layer) {
    let stops = layer.stops();
    let width = ui.available_width().clamp(260.0, 460.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 27.0), egui::Sense::hover());
    let strip = egui::Rect::from_min_size(rect.min, egui::vec2(width, 9.0));
    let mut mesh = egui::Mesh::default();
    let step = width / (stops.len() - 1) as f32;
    let muted = theme::ThemeColors::load().muted;
    for (i, (value, [r, g, b])) in stops.iter().enumerate() {
        let x = strip.left() + step * i as f32;
        let color = egui::Color32::from_rgb(*r, *g, *b);
        mesh.colored_vertex(egui::pos2(x, strip.top()), color);
        mesh.colored_vertex(egui::pos2(x, strip.bottom()), color);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
        let last = i == stops.len() - 1;
        let align = match i {
            0 => egui::Align2::LEFT_TOP,
            _ if last => egui::Align2::RIGHT_TOP,
            _ => egui::Align2::CENTER_TOP,
        };
        let text = if last {
            format!("{} {}", short(*value), layer.unit())
        } else {
            short(*value)
        };
        let at = egui::pos2(x, strip.bottom() + 2.0);
        ui.painter()
            .text(at, align, text, egui::FontId::proportional(11.0), muted);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_the_key() {
        for layer in Layer::ALL {
            let stops = layer.stops();
            assert!(stops.windows(2).all(|p| p[0].0 < p[1].0), "{layer:?}");
            for (value, color) in stops {
                assert_eq!(layer.color(*value), *color, "{layer:?} {value}");
            }
            assert_eq!(layer.color(-50.0), stops[0].1);
            assert_eq!(layer.color(1e6), stops[stops.len() - 1].1);
        }
    }

    #[test]
    fn rock_has_heat_and_nothing_else() {
        let mut grid = WorldGrid::new(3, 1);
        *grid.tile_mut(1, 0) = crate::world::Tile::default_water(0.0);
        *grid.tile_mut(2, 0) = crate::world::Tile::default_water(0.0);
        grid.tile_mut(2, 0).kind = TileKind::Basalt;
        grid.tile_mut(0, 0).kind = TileKind::Air;
        let light = LightGrid::new(3, 1);
        for layer in Layer::ALL {
            let sea = (&grid, &light, None);
            assert_eq!(layer.value(sea, 0), None);
            assert!(layer.value(sea, 1).is_some());
            assert_eq!(layer.value(sea, 2).is_some(), layer == Layer::Heat);
            assert_eq!(pixels(layer, sea).len(), 12);
        }
    }

    /// Run with `cargo test --release --lib layer_costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn layer_costs() {
        let mut grid = WorldGrid::new(160, 120);
        for i in 0..160 * 120 {
            *grid.tile_mut(i % 160, i / 160) = crate::world::Tile::default_water(0.3);
        }
        let light = LightGrid::new(160, 120);
        for layer in Layer::ALL {
            let begun = std::time::Instant::now();
            for _ in 0..200 {
                std::hint::black_box(pixels(layer, (&grid, &light, None)));
            }
            let each = begun.elapsed().as_secs_f64() * 1e3 / 200.0;
            println!("cost,{layer:?},{each:.3} ms");
        }
    }
}
