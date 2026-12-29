//! What an animal senses, what its brain makes of it and what it does, as it
//! happens. It draws a copy of the brain and never changes the animal.
use super::theme::ThemeColors;
use crate::{
    creature_inspect::NeuralNetData,
    neat::{NeatGenome, NodeKind},
    neural::{Activation, Brain, BrainActivations, MAX_H1, MAX_H2, N_INPUTS, N_OUTPUTS},
};
use bevy_egui::egui;

/// Senses in the small picture.
const FEW: usize = 9;
/// Links drawn into each neuron.
const LINKS: usize = 5;

const SENSES: [&str; N_INPUTS] = [
    "Energy",
    "Health",
    "Age",
    "Hunger",
    "Warmth",
    "Own speed",
    "Turning",
    "Inner rhythm",
    "Touch ahead",
    "Touch left",
    "Touch right",
    "Touch behind",
    "Food ahead",
    "Food to a side",
    "Trail ahead",
    "Trail to a side",
    "Nutrients",
    "Eye 1 light",
    "Eye 1 colour",
    "Smell ahead",
    "Eye 1 animal",
    "Eye 1 food",
    "Eye 2 light",
    "Eye 2 colour",
    "Smell to a side",
    "Eye 2 animal",
    "Eye 2 food",
    "Sound side",
    "Sound",
    "Kin ahead",
    "Kin to a side",
    "Likeness",
    "Depth",
    "Light",
];
const ACTS: [&str; N_OUTPUTS] = ["Left muscle", "Right muscle", "Eat", "Attack", "Scent"];

struct Node {
    column: usize,
    label: Option<&'static str>,
    value: f32,
    activation: Option<Activation>,
}

struct Link {
    from: usize,
    to: usize,
    weight: f32,
    /// Reads what the neuron said a moment ago.
    late: bool,
}

/// Either kind of brain, laid out in columns from senses to acts.
struct Net {
    nodes: Vec<Node>,
    links: Vec<Link>,
    columns: usize,
}

impl Net {
    fn of(data: &NeuralNetData) -> Option<Self> {
        if !data.valid {
            return None;
        }
        match (&data.neat_genome, &data.brain) {
            (Some(genome), _) => Self::free(genome, data.neat_values.as_deref()?),
            (None, Some(brain)) => Some(Self::layered(brain, &data.activations)),
            _ => None,
        }
    }

    fn layered(brain: &Brain, now: &BrainActivations) -> Self {
        let (h1, h2) = (brain.size.h1_count(), brain.size.h2_count());
        let layers: [&[f32]; 4] = [
            &now.inputs,
            &now.hidden1[..h1],
            &now.hidden2[..h2],
            &now.outputs,
        ];
        let mut nodes = Vec::new();
        let mut first = [0; 4];
        for (column, layer) in layers.iter().enumerate() {
            first[column] = nodes.len();
            nodes.extend(layer.iter().enumerate().map(|(i, value)| Node {
                column,
                label: match column {
                    0 => SENSES.get(i).copied(),
                    3 => ACTS.get(i).copied(),
                    _ => None,
                },
                value: *value,
                activation: match column {
                    1 => Some(brain.act_h1[i]),
                    2 => Some(brain.act_h2[i]),
                    _ => None,
                },
            }));
        }
        let mut links = Vec::new();
        // Rows are as long as the largest brain, whatever the size of this one.
        for (k, (weights, stride)) in [
            (brain.w1(), N_INPUTS),
            (brain.w2(), MAX_H1),
            (brain.w3(), MAX_H2),
        ]
        .into_iter()
        .enumerate()
        {
            for to in 0..layers[k + 1].len() {
                links.extend((0..layers[k].len()).map(|from| Link {
                    from: first[k] + from,
                    to: first[k + 1] + to,
                    weight: weights[to * stride + from],
                    late: false,
                }));
            }
        }
        Self {
            nodes,
            links,
            columns: 4,
        }
    }

    fn free(genome: &NeatGenome, values: &[f32]) -> Option<Self> {
        let genes = genome.nodes();
        if values.len() != genes.len() {
            return None;
        }
        let links: Vec<Link> = genome
            .connections()
            .iter()
            .filter(|c| c.enabled)
            .filter_map(|c| {
                Some(Link {
                    from: genome.index_of(c.in_node)?,
                    to: genome.index_of(c.out_node)?,
                    weight: c.weight,
                    late: c.recurrent,
                })
            })
            .collect();
        // Each neuron stands one column after the last one it listens to.
        let mut depth = vec![0; genes.len()];
        for _ in 0..genes.len() {
            let mut moved = false;
            for link in links.iter().filter(|l| !l.late) {
                if genes[link.to].kind == NodeKind::Hidden && depth[link.to] <= depth[link.from] {
                    depth[link.to] = depth[link.from] + 1;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let last = depth.iter().max().copied().unwrap_or(0) + 1;
        let (mut senses, mut acts) = (SENSES.iter(), ACTS.iter());
        let nodes = genes
            .iter()
            .zip(values)
            .zip(&depth)
            .map(|((gene, value), depth)| Node {
                column: match gene.kind {
                    NodeKind::Output => last,
                    NodeKind::Hidden => (*depth).max(1),
                    _ => 0,
                },
                label: match gene.kind {
                    NodeKind::Input => senses.next().copied(),
                    NodeKind::Bias => Some("Always on"),
                    NodeKind::Output => acts.next().copied(),
                    NodeKind::Hidden => None,
                },
                value: *value,
                activation: (gene.kind == NodeKind::Hidden).then_some(gene.activation),
            })
            .collect();
        Some(Self {
            nodes,
            links,
            columns: last + 1,
        })
    }

    /// Senses by the weight the brain gives them, so the choice does not flicker.
    fn heeded(&self) -> Vec<usize> {
        let mut weight = vec![0.0; self.nodes.len()];
        for link in &self.links {
            weight[link.from] += link.weight.abs();
        }
        let mut senses: Vec<usize> = (0..self.nodes.len())
            .filter(|i| self.nodes[*i].column == 0 && weight[*i] > 0.0)
            .collect();
        senses.sort_by(|a, b| weight[*b].total_cmp(&weight[*a]));
        senses
    }

    /// The strongest links into every neuron, among those in view.
    fn strongest(&self, seen: &[bool]) -> Vec<&Link> {
        let mut into: Vec<Vec<&Link>> = vec![Vec::new(); self.nodes.len()];
        for link in &self.links {
            if seen[link.from] && seen[link.to] && link.weight != 0.0 {
                into[link.to].push(link);
            }
        }
        for links in &mut into {
            links.sort_by(|a, b| b.weight.abs().total_cmp(&a.weight.abs()));
            links.truncate(LINKS);
        }
        into.into_iter().flatten().collect()
    }
}

/// Excited, calm and held back.
fn glow(value: f32) -> egui::Color32 {
    let colors = ThemeColors::load();
    let end = if value >= 0.0 {
        colors.accent
    } else {
        colors.warning
    };
    colors
        .panel_light
        .lerp_to_gamma(end, value.abs().clamp(0.0, 1.0).sqrt())
}

fn role(activation: Activation) -> &'static str {
    match activation {
        Activation::Latch => "remembers",
        Activation::Differential => "notices change",
        Activation::Multiply => "needs its inputs together",
        Activation::Inhibitory => "holds others back",
        Activation::Sine | Activation::Gaussian => "answers to a certain strength",
        _ => "adds up",
    }
}

/// The brain at work. The small picture keeps the senses that weigh most.
fn picture(ui: &mut egui::Ui, net: &Net, whole: bool) {
    let colors = ThemeColors::load();
    let mut senses = net.heeded();
    if !whole {
        senses.truncate(FEW);
    }
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); net.columns];
    for (i, node) in net.nodes.iter().enumerate().filter(|(_, n)| n.column > 0) {
        rows[node.column].push(i);
    }
    // Senses keep their natural order.
    senses.sort_unstable();
    rows[0] = senses;
    let most = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let pitch = if whole { 15.0 } else { 19.0 };
    let height = (rows[0].len().max(N_OUTPUTS) as f32 * pitch).max(if whole { 420.0 } else { 0.0 });
    let size = egui::vec2(ui.available_width(), height + 16.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, egui::Color32::from_rgb(4, 10, 15));
    let (left, right) = if whole { (118.0, 150.0) } else { (92.0, 84.0) };
    let inner = egui::Rect::from_min_max(
        rect.min + egui::vec2(left, 8.0),
        rect.max - egui::vec2(right, 8.0),
    );
    let mut place = vec![None; net.nodes.len()];
    for (column, row) in rows.iter().enumerate() {
        let x = inner.left() + inner.width() * column as f32 / (net.columns - 1).max(1) as f32;
        let gap = inner.height() / row.len().max(1) as f32;
        for (k, i) in row.iter().enumerate() {
            place[*i] = Some(egui::pos2(x, inner.top() + gap * (k as f32 + 0.5)));
        }
    }
    let radius = (inner.height() / most as f32 * 0.36).clamp(2.5, 5.0);
    let seen: Vec<bool> = place.iter().map(Option::is_some).collect();
    // The neuron under the pointer, by its dot or its name.
    let pointed = response.hover_pos().and_then(|at| {
        let far = |i: usize| {
            let p = place[i]?;
            let last = net.nodes[i].column == net.columns - 1;
            let on_name = (net.nodes[i].column == 0 && at.x < p.x || last && at.x > p.x)
                && (at.y - p.y).abs() < pitch * 0.5;
            let away = if on_name { 0.0 } else { at.distance(p) };
            (away < radius + 5.0).then_some((away, i))
        };
        (0..place.len())
            .filter_map(far)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|n| n.1)
    });
    for link in net.strongest(&seen) {
        let (Some(a), Some(b)) = (place[link.from], place[link.to]) else {
            continue;
        };
        let signal = net.nodes[link.from].value * link.weight;
        let mut ink = if signal >= 0.0 {
            colors.accent
        } else {
            colors.warning
        };
        let near = pointed.is_none_or(|p| p == link.from || p == link.to);
        ink = ink.gamma_multiply(match (near, pointed.is_some()) {
            (false, _) => 0.03,
            (true, true) => 0.35 + 0.65 * signal.abs().min(1.0),
            (true, false) => 0.07 + 0.6 * signal.abs().min(1.0),
        });
        let width = 0.6 + link.weight.abs().min(3.0) * 0.6;
        let stroke = egui::Stroke::new(width, ink);
        // A late link bows out, since it can lead back or to itself.
        let bend = if link.late { 26.0 } else { 0.0 };
        let reach = ((b.x - a.x) * 0.45).max(bend);
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [
                a,
                a + egui::vec2(reach, -bend),
                b - egui::vec2(reach, bend),
                b,
            ],
            false,
            egui::Color32::TRANSPARENT,
            stroke,
        ));
    }
    let font = egui::FontId::proportional(11.0);
    for (i, node) in net.nodes.iter().enumerate() {
        let Some(at) = place[i] else { continue };
        let ink = glow(node.value);
        let lively = node.value.abs().min(1.0);
        if lively > 0.3 {
            painter.circle_filled(at, radius * 2.0, ink.gamma_multiply(0.16 * lively));
        }
        painter.circle_filled(at, radius, ink);
        if matches!(node.activation, Some(Activation::Latch)) {
            painter.circle_stroke(at, radius + 2.0, egui::Stroke::new(1.0_f32, colors.warning));
        }
        let Some(label) = node.label else { continue };
        let lit = pointed == Some(i);
        let words = if lit {
            colors.text
        } else {
            colors
                .muted
                .lerp_to_gamma(colors.text, if lively > 0.3 { 0.8 } else { 0.0 })
        };
        if node.column == 0 {
            let at = at - egui::vec2(radius + 6.0, 0.0);
            painter.text(at, egui::Align2::RIGHT_CENTER, label, font.clone(), words);
        } else {
            let at = at + egui::vec2(radius + 6.0, 0.0);
            painter.text(at, egui::Align2::LEFT_CENTER, label, font.clone(), words);
        }
    }
    let Some(i) = pointed else { return };
    let node = &net.nodes[i];
    let mut from: Vec<&Link> = net.links.iter().filter(|l| l.to == i).collect();
    from.sort_by(|a, b| b.weight.abs().total_cmp(&a.weight.abs()));
    response.on_hover_ui_at_pointer(|ui| {
        ui.strong(format!(
            "{}   {:+.2}",
            node.label.unwrap_or("Neuron"),
            node.value
        ));
        if let Some(activation) = node.activation {
            ui.weak(role(activation));
        }
        let named = from
            .iter()
            .filter_map(|l| Some((net.nodes[l.from].label?, l.weight)))
            .take(3);
        for (label, weight) in named {
            ui.weak(format!(
                "{} {label}",
                if weight > 0.0 {
                    "raised by"
                } else {
                    "lowered by"
                }
            ));
        }
    });
}

fn open_id() -> egui::Id {
    egui::Id::new("whole_brain_open")
}

/// Open the large view, for pictures without a hand on the mouse.
pub fn open(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(open_id(), true));
}

/// The brain in the Inspector, with a button for the large view.
pub fn show(ui: &mut egui::Ui, data: &NeuralNetData) {
    let Some(net) = Net::of(data) else {
        ui.weak("Waiting for the brain to think.");
        return;
    };
    ui.horizontal(|ui| {
        ui.weak("What it heeds");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak("What it does");
        });
    });
    picture(ui, &net, false);
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id()).unwrap_or(false));
    let label = if open {
        "Close the whole brain"
    } else {
        "See the whole brain"
    };
    if ui.button(label).clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(open_id(), open));
    }
    if !open {
        return;
    }
    egui::Window::new("Brain at work")
        .open(&mut open)
        .default_size([760.0, 560.0])
        .default_pos(ui.ctx().content_rect().center() - egui::vec2(300.0, 300.0))
        .show(ui.ctx(), |ui| {
            let colors = ThemeColors::load();
            ui.horizontal(|ui| {
                ui.colored_label(colors.accent, "Blue excites.");
                ui.colored_label(colors.warning, "Orange holds back.");
                ui.weak("Ringed neurons remember. Point at one to see what drives it.");
            });
            egui::ScrollArea::vertical().show(ui, |ui| picture(ui, &net, true));
        });
    ui.data_mut(|d| d.insert_temp(open_id(), open));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> NeuralNetData {
        NeuralNetData {
            brain: Some(Brain::from_seed(7)),
            valid: true,
            ..Default::default()
        }
    }

    #[test]
    fn a_layered_brain_keeps_its_strongest_links() {
        let data = sample();
        let net = Net::of(&data).unwrap();
        let brain = data.brain.as_ref().unwrap();
        let (h1, h2) = (brain.size.h1_count(), brain.size.h2_count());
        assert_eq!(net.nodes.len(), N_INPUTS + h1 + h2 + N_OUTPUTS);
        assert_eq!(net.links.len(), N_INPUTS * h1 + h1 * h2 + h2 * N_OUTPUTS);
        let seen = vec![true; net.nodes.len()];
        let drawn = net.strongest(&seen);
        assert!(drawn.len() <= LINKS * (h1 + h2 + N_OUTPUTS));
        let first = N_INPUTS;
        let best = (0..N_INPUTS)
            .map(|i| brain.w1()[i].abs())
            .fold(0.0, f32::max);
        assert!(
            drawn
                .iter()
                .any(|l| l.to == first && l.weight.abs() == best)
        );
        assert!(net.heeded().len() <= N_INPUTS);
    }

    #[test]
    fn both_pictures_draw() {
        let data = sample();
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, &data);
                picture(ui, &Net::of(&data).unwrap(), true);
                show(ui, &NeuralNetData::default());
            });
        });
    }
}
