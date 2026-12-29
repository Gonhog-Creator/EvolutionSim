//! Desktop anatomy and brain experiment sharing the CLI mechanics.
mod control;
#[allow(dead_code)]
#[path = "../experiments/vision/optics.rs"]
mod optics;
mod vision;
use bevy_egui::egui::{self, Color32 as C, Painter, Pos2, RichText, Stroke, vec2};
use control::{Mode, Pilot, Pool};
use vision::{Reef, View};
#[allow(dead_code)]
#[path = "../experiments/ocean/model.rs"]
mod model;
use model::{DAY, HZ, WIDTH};
// The main ocean runs the same mechanics, see `jointed`.
pub(crate) use model::swimmer::{DT as SWIMMER_DT, Swimmer};
type Ocean = model::Ocean<Pilot>;
type Grazer = model::Grazer<Pilot>;

const SEA: C = C::from_rgb(8, 24, 34);
const MINT: C = C::from_rgb(117, 226, 204);
const GOLD: C = C::from_rgb(255, 210, 123);

pub struct Lab {
    tank: Ocean,
    reef: Option<Reef>,
    draft_reef: bool,
    view: View,
    mode: Mode,
    draft_mode: Mode,
    skeleton: bool,
    kin_only: bool,
    magnification: f32,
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
        Self::new(42, 36, 10, Mode::Mixed)
    }
}
impl Lab {
    fn step(&mut self) {
        if self.tank.tick.is_multiple_of(6)
            && let Some(reef) = &mut self.reef
        {
            reef.observe(&mut self.tank);
        }
        self.tank.advance(self.interval * HZ);
    }

    fn new(seed: u64, starting: usize, interval: usize, mode: Mode) -> Self {
        Self {
            reef: None,
            draft_reef: false,
            view: View::Family,
            tank: Ocean::with_pool(seed, starting, 8., Pool::new(seed, mode)),
            mode,
            draft_mode: mode,
            skeleton: false,
            kin_only: false,
            magnification: 1.55,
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
                lab.step();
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
                        lab.step();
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
            ui.label("Neural control");
            ui.horizontal_wrapped(|ui|{for mode in Mode::ALL{ui.selectable_value(&mut lab.draft_mode,mode,mode.name());}});
            ui.label("Mixed alternates fixed and NEAT founders. Offspring inherit the parent’s brain type.");
            ui.checkbox(&mut lab.draft_reef,"Reef vision and contact bites");
            if lab.draft_reef{
                ui.label("Eyes can detect nearby swimmers. Wider jaws can take food from smaller swimmers on contact.");
            }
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
                    let reef=lab.draft_reef;
                    *lab = Lab::new(lab.draft_seed, lab.starting, lab.draft_interval,lab.draft_mode);
                    if reef{lab.reef=Some(Reef::default());}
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
    crate::skin::draw(
        p,
        points,
        scale,
        color,
        [0.75, 1.2, 1.1],
        [0.7, 0., 0.5],
        0.5,
        2,
        false,
    );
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
        (t.side as f32 / 2.).max(2.) * lab.magnification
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
    let visible = r.expand(3.1 * scale);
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
        if lab.kin_only && a.root != lab.family {
            continue;
        }
        let body = vec2(a.body.x as f32, a.body.y as f32);
        let center = project(body);
        if !visible.contains(center) {
            continue;
        }
        let pigment = a.controller.pigment.skin;
        let shade = |value: f32| C::from_gray((value.sqrt() * 210. + 25.) as u8);
        let color = match lab.view {
            View::Family => family(a.root),
            View::Back => shade(pigment.back),
            View::Belly => shade(pigment.belly),
        };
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
                Stroke::new((scale * 0.6).max(1.5), color),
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
                let form = a.controller.form;
                crate::skin::draw(
                    p,
                    shifted,
                    scale,
                    color,
                    form.widths,
                    form.fins,
                    form.pattern,
                    form.eyes,
                    lab.skeleton,
                );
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
    let fixed = t
        .animals
        .iter()
        .filter(|a| {
            matches!(
                a.controller.brain,
                Some(crate::components::CreatureBrain::Fixed(_))
            )
        })
        .count();
    if initial == 0 {
        ui.colored_label(GOLD, "No original family survives.");
        if t.animals.is_empty() {
            ui.label(if lab.interval == 0 {
                "No new founders. Restart to begin again."
            } else {
                "Waiting for microbes to fund a new founder."
            });
        }
    }
    if lab.mode != Mode::Rhythm {
        ui.label(format!(
            "{fixed} fixed   ·   {} NEAT",
            t.animals.len() - fixed
        ));
    } else {
        ui.label("Rhythm only");
    }
    if lab.interval == 0 {
        ui.label("Closed to new founders");
    } else {
        ui.label(format!("Founder attempt every {} s", lab.interval));
    }
    if let Some(reef) = &lab.reef {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut lab.view, View::Family, "Family");
            ui.selectable_value(&mut lab.view, View::Back, "Back");
            ui.selectable_value(&mut lab.view, View::Belly, "Belly");
        });
        ui.label(format!(
            "{} bites   ·   {:.2} reserve transferred",
            reef.bites, reef.transferred
        ));
        ui.weak("Back and belly show reflectance. The camera never affects detection.");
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
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!t.animals.is_empty(),egui::Button::new("Deepest lineage"))
          .on_hover_text("Follow a living swimmer with the most generations since its founder. Ties go to the newest birth.")
          .clicked() && let Some(next)=t.animals.iter().max_by_key(|a|(a.generation,a.id)) {
            lab.selected=next.id;
            lab.family=next.root;
            lab.focus=true;
        }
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
        ui.checkbox(&mut lab.food, "Food");
        ui.checkbox(&mut lab.skeleton, "Skeleton");
    });
    ui.checkbox(&mut lab.kin_only, "Show only this family")
        .on_hover_text("Other families keep living and competing for food.");
    if lab.focus {
        ui.add(egui::Slider::new(&mut lab.magnification, 1.0..=2.6).text("Detail"));
    }
    if t.side >= 12 {
        ui.label("Select a mark to inspect a swimmer. Green marks show food. At this scale, bodies may appear as short lines.");
    } else {
        ui.label("Click a swimmer to inspect it. Its white tip must enter a green patch to eat. Food shifts every 30 seconds.");
    }
    ui.collapsing("How evolution works",|ui|{
        ui.label("Two powered joints bend three links. Drag turns bending into motion. Offspring can inherit changes to body proportions, fins, eyes and joint stiffness. When present, brains adjust muscle force and rhythm ten times per second. New founders consume microbial reserves.");
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Seed {}", lab.seed));
        if ui.button("Size / restart…").clicked() {
            lab.draft_seed = lab.seed;
            lab.draft_interval = lab.interval;
            lab.draft_mode = lab.mode;
            lab.draft_reef = lab.reef.is_some();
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
    let pilot = &a.controller;
    let form = pilot.form;
    if let Some(strength) = pilot.neighbors {
        let pigment = pilot.pigment;
        ui.collapsing("Camouflage and sight",|ui|{
            ui.label(format!("Height   {:+.2}    ·    Founder and now",pigment.height));
            for (label,base,now) in [("Back",pigment.founder.back,pigment.skin.back),("Belly",pigment.founder.belly,pigment.skin.belly)]{
                ui.monospace(format!("{label:7} {:.0}% to {:.0}%",100.*base,100.*now));
            }
            ui.label("Strongest swimmer signal by eye");
            for (i,v) in strength[..form.eyes].iter().enumerate(){
                ui.add(egui::ProgressBar::new(*v).text(format!("Eye {}    {:.1}%",i+1,v*100.)));
            }
            ui.weak("Light, distance and viewing angle change contrast. Rhythmic swimmers have bite reflexes but no brain.");
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(MINT, pilot.name());
        ui.label(format!(
            "·   {} {}   ·   {:.2} length",
            form.eyes,
            if form.eyes == 1 { "eye" } else { "eyes" },
            form.lengths.iter().sum::<f64>()
        ));
    });
    ui.collapsing("Anatomy and ancestry", |ui| {
        let base = pilot.original;
        ui.label("Founder above, selected swimmer below. Both use the same scale.");
        let width = ui.available_width().min(300.);
        let scale = width / 5.4;
        for f in [base, form] {
            let (r, _) = ui.allocate_exact_size(vec2(width, scale * 2.18), egui::Sense::hover());
            let mut points = [r.center(); 4];
            points[0].x = r.left() + scale * 1.1;
            for i in 0..3 {
                points[i + 1] = points[i] + vec2(f.lengths[i] as f32 * scale, 0.);
            }
            crate::skin::draw(
                ui.painter(),
                points,
                scale,
                family(a.root),
                f.widths,
                f.fins,
                f.pattern,
                f.eyes,
                false,
            );
        }
        ui.label("Tail, trunk, head");
        for (label, values) in [
            ("Length", form.lengths),
            ("Founder", base.lengths),
            ("Width", form.widths),
            ("Founder", base.widths),
            ("Fin", form.fins),
            ("Founder", base.fins),
        ] {
            ui.monospace(format!(
                "{label:8} {:.2}   {:.2}   {:.2}",
                values[0], values[1], values[2]
            ));
        }
        ui.label(format!(
            "Eyes   {} to {}   ·   Fin pairs   {} to {}",
            base.eyes,
            form.eyes,
            base.fins.iter().filter(|v| **v > 0.).count(),
            form.fins.iter().filter(|v| **v > 0.).count()
        ));
        ui.label(format!(
            "Joint stiffness   {:.2} / {:.2}",
            form.stiffness[0], form.stiffness[1]
        ));
    });
    if let Some(b) = &pilot.brain {
        ui.collapsing("Senses and muscle commands", |ui| {
            let (hidden, links, latches) = b.metabolic_counts();
            ui.label(format!(
                "{hidden} hidden   ·   {links} links   ·   {latches} memory"
            ));
            ui.label("Food signal by eye");
            for (i, x) in pilot.light[..form.eyes].iter().enumerate() {
                ui.add(egui::ProgressBar::new(*x).text(format!(
                    "Eye {}    {:.0}%",
                    i + 1,
                    x * 100.
                )));
            }
            for (name, d) in ["Tail bias", "Neck bias", "Tail gain", "Neck gain", "Tempo"]
                .iter()
                .zip(pilot.drive)
            {
                ui.monospace(format!("{name:12} {d:+.2}"));
            }
        });
    }
    egui::Grid::new("lab_vitals").num_columns(2).show(ui, |ui| {
        for (name, value) in [
            ("Age", format!("{} s", a.age / HZ)),
            (
                "Speed",
                format!("{:.2} links/s", a.body.vx.hypot(a.body.vy)),
            ),
            ("Base rhythm", format!("{:.2} Hz", a.genes.frequency)),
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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_founders_receive_different_neural_commands() {
        let mut baseline = Lab::new(42, 36, 10, Mode::Rhythm);
        let mut mixed = Lab::new(42, 36, 10, Mode::Mixed);
        for (a, b) in baseline.tank.animals.iter().zip(&mixed.tank.animals) {
            assert_eq!(a.body, b.body);
            assert_eq!(a.controller.form.eyes, b.controller.form.eyes);
        }
        for _ in 0..HZ {
            baseline.tank.advance(0);
            mixed.tank.advance(0);
        }
        for i in 0..2 {
            let a = &mixed.tank.animals[i];
            assert_ne!(a.controller.drive, [0.; 5]);
            assert_ne!(a.body.angles, baseline.tank.animals[i].body.angles);
        }
    }

    #[test]
    #[ignore = "Timing and ancestry study. See docs/experiment.md."]
    fn compare_controllers() {
        for (n, ticks) in [(5000, 600), (10000, 600), (64, 72000)] {
            for mode in Mode::ALL {
                trial(n, ticks, 42, 10, mode);
            }
        }
        for seed in [7, 42, 91] {
            for interval in [0, 10, 300] {
                trial(64, 72000, seed, interval, Mode::Mixed);
            }
        }
    }
    fn trial(n: usize, ticks: usize, seed: u64, interval: usize, mode: Mode) {
        let mut lab = Lab::new(seed, n, interval, mode);
        let start = std::time::Instant::now();
        for _ in 0..ticks {
            lab.tank.advance(interval * HZ);
        }
        let ms = start.elapsed().as_secs_f64() * 1000. / ticks as f64;
        println!("{n},{seed},{interval},{mode:?},{ms:.3},{}", lab.tank.row());
    }
}
