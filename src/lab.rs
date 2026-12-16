//! Standalone observer for the same deterministic experiment as the ocean CLI.
use bevy_egui::egui::{self, Color32 as C, Painter, Pos2, RichText, Stroke, vec2};
#[allow(dead_code)]
#[path = "../experiments/ocean/model.rs"]
mod model;
use model::{DAY, Grazer, HZ, Ocean, WIDTH};

const SEA: C = C::from_rgb(8, 24, 34);
const MINT: C = C::from_rgb(117, 226, 204);
const GOLD: C = C::from_rgb(255, 210, 123);

pub struct Lab {
    tank: Ocean,
    seed: u64,
    selected: u64,
    family: u64,
    speed: usize,
    paused: bool,
    fraction: f64,
    food: bool,
    focus: bool,
    reset: bool,
    starting: usize,
    limited: bool,
    interval: usize,
    draft_interval: usize,
    draft_seed: u64,
}

impl Default for Lab {
    fn default() -> Self {
        Self::new(42, 36, 10)
    }
}
impl Lab {
    fn new(seed: u64, starting: usize, interval: usize) -> Self {
        Self {
            tank: Ocean::new(seed, starting, 8.),
            starting,
            interval,
            draft_seed: seed,
            draft_interval: interval,
            limited: false,
            seed,
            selected: 1,
            family: 1,
            speed: 1,
            paused: false,
            fraction: 0.,
            food: true,
            focus: false,
            reset: false,
        }
    }
}

pub fn draw(ctx: &egui::Context, lab: &mut Lab) -> bool {
    if !lab.paused && !lab.reset {
        if ctx.current_pass_index() == 0 {
            lab.fraction += ctx.input(|i| i.stable_dt.min(0.1)) as f64 * (lab.speed * HZ) as f64;
            // Drop catch-up time when overloaded. Never alter the physics step.
            let budget = std::time::Instant::now();
            lab.limited = false;
            for i in 0..lab.fraction as usize {
                if i > 0 && budget.elapsed().as_millis() >= 10 {
                    lab.limited = true;
                    break;
                }
                lab.tank.advance(lab.interval * HZ);
            }
            lab.fraction = lab.fraction.fract();
        }
        ctx.request_repaint();
    }
    let mut back = false;
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(SEA).inner_margin(14))
        .show(ctx, |ui| {
            ui.visuals_mut().selection.bg_fill = C::from_rgb(25, 105, 101);
            ui.spacing_mut().button_padding = vec2(10., 6.);
            ui.horizontal(|ui| {
                back = ui.button("‹  Home").clicked();
                ui.heading("Swimmer Lab");
                ui.colored_label(MINT, "Session only");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for speed in [20, 5, 1] {
                        if ui
                            .selectable_label(lab.speed == speed, format!("{speed}×"))
                            .clicked()
                        {
                            lab.speed = speed;
                        }
                    }
                    if ui
                        .button(if lab.paused { "Resume" } else { "Pause" })
                        .clicked()
                    {
                        lab.paused = !lab.paused;
                    }
                    if lab.paused && ui.button("Step").clicked() {
                        lab.tank.advance(lab.interval * HZ);
                    }
                });
            });
            ui.add_space(10.);
            let w = ui.available_width();
            let h = ui.available_height();
            let side = h.min(w - 274.).max(64.);
            let panel = (w - side - 14.).clamp(250., 340.);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                ui.add_space(((w - side - panel - 14.) * 0.5).max(0.));
                let (rect, response) =
                    ui.allocate_exact_size(vec2(side, side), egui::Sense::click());
                let pointer = response
                    .interact_pointer_pos()
                    .filter(|_| response.clicked());
                water(&ui.painter_at(rect), rect, lab, pointer);
                ui.add_space(14.);
                ui.spacing_mut().item_spacing.x = 8.;
                ui.allocate_ui_with_layout(
                    vec2(panel, h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            inspector(ui, lab);
                        });
                    },
                );
            });
        });
    if lab.reset {
        egui::Modal::new(egui::Id::new("lab_setup")).show(ctx, |ui| {
            ui.heading("New experiment");
            ui.label("Starting replaces the current lab session.");
            ui.horizontal(|ui| {
                ui.label("Seed");
                ui.add(egui::DragValue::new(&mut lab.draft_seed));
            });
            ui.label("Starting swimmers");
            ui.horizontal_wrapped(|ui| {
                for n in [36, 64, 576, 5000, 10000] {
                    ui.selectable_value(&mut lab.starting, n, n.to_string());
                }
            });
            ui.label("New founder attempts");
            ui.horizontal_wrapped(|ui| {
                for (seconds, label) in [(0, "Off"), (10, "Every 10 s"), (300, "Every 5 min")] {
                    ui.selectable_value(&mut lab.draft_interval, seconds, label);
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    lab.reset = false;
                }
                if ui.button("Start experiment").clicked() {
                    *lab = Lab::new(lab.draft_seed, lab.starting, lab.draft_interval);
                }
            });
        });
    }
    back
}

fn family(root: u64) -> C {
    [
        MINT,
        C::from_rgb(130, 193, 251),
        C::from_rgb(245, 151, 140),
        C::from_rgb(197, 171, 255),
        C::from_rgb(179, 230, 143),
        C::from_rgb(107, 215, 243),
    ][root as usize % 6]
}

pub(crate) fn swimmer(p: &Painter, points: [Pos2; 4], scale: f32, color: C) {
    let tail = points[0] - points[1];
    for sign in [-1., 1.] {
        p.line_segment(
            [
                points[0],
                points[0] + tail * 0.26 + tail.rot90() * sign * 0.21,
            ],
            Stroke::new(scale * 0.14, color),
        );
    }
    for (i, pair) in points.windows(2).enumerate() {
        let width = [0.16, 0.32, 0.43][i] * scale;
        let line = [pair[0], pair[1]];
        p.line_segment(line, Stroke::new(width + 2., SEA));
        p.line_segment(line, Stroke::new(width, color));
    }
    for joint in &points[1..3] {
        p.circle_filled(*joint, scale * 0.085, SEA);
    }
    let head = points[3];
    p.circle_filled(head, scale * 0.115, C::WHITE);
    p.circle_filled(head, scale * 0.068, SEA);
}

fn water(p: &Painter, r: egui::Rect, lab: &mut Lab, pointer: Option<Pos2>) {
    let t = &lab.tank;
    // Use the nearest periodic image. Follow remains smooth across the seam.
    let target = if lab.focus {
        t.animals.iter().find(|a| a.id == lab.selected)
    } else {
        None
    };
    let zoom = if target.is_some() {
        (t.side as f32 / 2.).max(2.)
    } else {
        1.
    };
    let span = r.width() * zoom;
    let scale = span / (t.side as f32 * WIDTH as f32);
    let project = |v: egui::Vec2| {
        if let Some(a) = target {
            let d = (v - vec2(a.body.x as f32, a.body.y as f32)) * scale;
            r.center()
                + vec2(
                    d.x - span * (d.x / span).round(),
                    d.y - span * (d.y / span).round(),
                )
        } else {
            r.min + v * scale
        }
    };
    let visible = r.expand(2.2 * scale);
    let day = t.tick % DAY < DAY / 2;
    p.rect_filled(
        r,
        0,
        if day {
            C::from_rgb(12, 50, 65)
        } else {
            C::from_rgb(9, 31, 51)
        },
    );
    for i in 0..240 {
        let x = ((i * 601) % 997) as f32 / 997.;
        let y = ((i * 349) % 991) as f32 / 991.;
        p.circle_filled(
            r.min + vec2(x, y) * r.width(),
            0.55 + (i % 5) as f32 * 0.18,
            C::from_white_alpha(30),
        );
    }
    if lab.food {
        for (i, patch) in t.patches.iter().enumerate() {
            let (row, col) = (i / t.side, i % t.side);
            let x = col as f64 * WIDTH + model::food_x(t.tick.saturating_sub(1), row, col);
            let center = project(vec2(x as f32, (row as f64 * WIDTH + 4.) as f32));
            if !visible.contains(center) {
                continue;
            }
            let food = (patch.photo + patch.chemo - t.refuge).max(0.);
            let radius = 2. * scale;
            let green = C::from_rgba_unmultiplied(113, 236, 148, 60);
            if scale < 5. {
                if food > 0. {
                    p.rect_filled(
                        egui::Rect::from_center_size(center, vec2(radius, radius) * 1.6),
                        1,
                        green,
                    );
                }
                continue;
            }
            p.circle_stroke(center, radius, Stroke::new(1_f32, green));
            if food > 0. {
                p.circle_filled(center, radius, C::from_rgba_unmultiplied(80, 217, 122, 20));
                for j in 0..(food * 3.).ceil().min(34.) as usize {
                    let theta = (j * 11 + i) as f32 * 2.4;
                    let offset =
                        vec2(theta.cos(), theta.sin()) * (((j * 17 % 37 + 1) as f32) / 42.).sqrt();
                    p.circle_filled(
                        center + offset * radius,
                        scale * 0.068,
                        C::from_rgba_unmultiplied(142, 240, 146, 140),
                    );
                }
            }
        }
    }
    let mut best = (scale * 0.85).max(10.);
    let mut highlight = None;
    for a in &t.animals {
        let body = vec2(a.body.x as f32, a.body.y as f32);
        let center = project(body);
        if !visible.contains(center) {
            continue;
        }
        // At colony scale the three links cover just a few pixels.
        if scale < 5. {
            if let Some(pos) = pointer {
                let d = pos.distance(center);
                if d < best {
                    best = d;
                    lab.selected = a.id;
                    lab.family = a.root;
                }
            }
            let dir = egui::Vec2::angled(a.body.angles[1] as f32) * scale.max(1.2);
            p.line_segment(
                [center - dir, center + dir],
                Stroke::new((scale * 0.6).max(1.5), family(a.root)),
            );
            if lab.selected == a.id {
                highlight = Some(center);
            }
            continue;
        }
        let points = a
            .body
            .joints()
            .map(|[x, y]| center + (vec2(x as f32, y as f32) - body) * scale);
        for dx in [-span, 0., span] {
            for dy in [-span, 0., span] {
                let offset = vec2(dx, dy);
                if !visible.contains(center + offset) {
                    continue;
                }
                let shifted = points.map(|point| point + offset);
                if let Some(pos) = pointer {
                    for line in shifted.windows(2) {
                        let v = line[1] - line[0];
                        let d = pos.distance(
                            line[0] + v * ((pos - line[0]).dot(v) / v.length_sq()).clamp(0., 1.),
                        );
                        if d < best {
                            best = d;
                            lab.selected = a.id;
                            lab.family = a.root;
                        }
                    }
                }
                swimmer(p, shifted, scale, family(a.root));
                if lab.selected == a.id && r.contains(center + offset) {
                    highlight = Some(center + offset);
                }
            }
        }
    }
    if let Some(pos) = highlight {
        p.circle_stroke(pos, (1.88 * scale).max(6.), Stroke::new(1.5_f32, GOLD));
    }
}

fn inspector(ui: &mut egui::Ui, lab: &mut Lab) {
    let t = &lab.tank;
    let phase = if t.tick % DAY < DAY / 2 {
        "Daylight"
    } else {
        "Night"
    };
    ui.label(
        RichText::new(format!(
            "DAY {}    /    {phase}    /    {} s",
            1 + t.tick / DAY,
            t.tick % DAY / HZ
        ))
        .color(MINT)
        .strong(),
    );
    ui.heading(format!("{} / {} swimmers", t.animals.len(), t.capacity));
    ui.label(format!(
        "{} births    ·    {} deaths    ·    {} founders",
        t.counts.births, t.counts.deaths, t.counts.founders
    ));
    if lab.limited {
        ui.colored_label(GOLD, "Speed limited by simulation time");
    }
    let initial = t.animals.iter().filter(|a| a.root <= t.seed_count).count();
    ui.label(format!("{initial} from initial families    ·    Peak gen {}", t.counts.peak_generation)).on_hover_text("Counts original founders and all their living descendants. Later founders can replace extinct families.");
    if lab.interval == 0 {
        ui.label("Closed to new founders");
    } else {
        ui.label(format!("Founder attempt every {} s", lab.interval));
    }
    ui.collapsing("Water chemistry",|ui|{
        let mut oxygen=0.;
        let mut carbon=0.;
        let mut phosphate=0.;
        let mut food=0.;
        for patch in &t.patches {
            oxygen+=patch.oxygen;
            carbon+=patch.dic;
            phosphate+=patch.phosphate;
            food+=(patch.photo+patch.chemo-t.refuge).max(0.);
        }
        ui.label("Tank totals in model units");
        ui.monospace(format!("Oxygen        {oxygen:.2}\nInorganic C   {carbon:.2}\nPhosphate     {phosphate:.3}\nEdible C      {food:.2}"));
        ui.label("Each patch keeps 8 carbon units in microbial refuge. The rest can feed swimmers.");
    });
    ui.separator();
    if let Some(a) = t.animals.iter().find(|a| a.id == lab.selected) {
        details(ui, a, t);
    } else {
        ui.colored_label(GOLD, format!("Swimmer #{} died", lab.selected));
        if let Some(kin) = t.animals.iter().find(|a| a.root == lab.family) {
            if ui
                .button(format!("Follow family {}  ·  #{}", lab.family, kin.id))
                .clicked()
            {
                lab.selected = kin.id;
            }
        } else {
            ui.label(format!("Family {} is extinct.", lab.family));
        }
    }
    ui.horizontal(|ui| {
        ui.label("Inspect");
        if ui
            .add_enabled(!t.animals.is_empty(), egui::Button::new("Next swimmer"))
            .clicked()
            && let Some(next) = t
                .animals
                .iter()
                .find(|a| a.id > lab.selected)
                .or_else(|| t.animals.first())
        {
            lab.selected = next.id;
            lab.family = next.root;
        }
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut lab.focus, "Zoom & follow");
        ui.checkbox(&mut lab.food, "Feeding zones");
    });
    if t.side >= 12 {
        ui.label("Select a mark to inspect a swimmer. Green marks show food. At this scale, bodies may appear as short lines.");
    } else {
        ui.label("Click a swimmer to inspect it. Its white tip must enter a green patch to eat. Food shifts every 30 seconds.");
    }
    ui.collapsing("How evolution works",|ui|{
        ui.label("Two powered joints bend three links. Drag turns bending into motion. Strong strokes cost energy. After 20 seconds, a swimmer with 1.30 reserve can split off a child with a slightly altered rhythm. When enabled, new founders draw from microbial reserves.");
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Seed {}", lab.seed));
        if ui.button("Size / restart…").clicked() {
            lab.draft_seed = lab.seed;
            lab.draft_interval = lab.interval;
            lab.starting = t.seed_count as usize;
            lab.reset = true;
        }
    });
}

fn details(ui: &mut egui::Ui, a: &Grazer, t: &Ocean) {
    ui.colored_label(
        GOLD,
        RichText::new(format!("Swimmer #{}", a.id))
            .size(18.)
            .strong(),
    );
    let kin = t
        .animals
        .iter()
        .filter(|other| other.root == a.root)
        .count();
    ui.colored_label(
        family(a.root),
        format!(
            "Family {}   ·   {} alive   ·   Gen {}",
            a.root, kin, a.generation
        ),
    );
    ui.add(
        egui::ProgressBar::new(a.reserve as f32 / 2.)
            .fill(C::from_rgb(22, 111, 97))
            .text(format!("Reserve   {:.2} / 2.00", a.reserve)),
    );
    egui::Grid::new("lab_vitals").num_columns(2).show(ui, |ui| {
        for (name, value) in [
            ("Age", format!("{} s", a.age / HZ)),
            (
                "Speed",
                format!("{:.2} links/s", a.body.vx.hypot(a.body.vy)),
            ),
            ("Rhythm", format!("{:.2} Hz", a.genes.frequency)),
            ("Phase lag", format!("{:.0}°", a.genes.lag.to_degrees())),
            (
                "Joint drive",
                format!("{:.2}  /  {:.2}", a.genes.strength[0], a.genes.strength[1]),
            ),
        ] {
            ui.label(name);
            ui.monospace(value);
            ui.end_row();
        }
    });
}
