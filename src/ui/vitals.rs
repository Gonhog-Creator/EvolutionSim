//! A strip that is always on screen and says how the ocean is doing: numbers,
//! where they are heading, and the last ten minutes of each.
use super::{
    layout::{RightTab, UiLayout},
    theme::{self, ThemeColors},
};
use crate::{
    analytics::{AnalyticsData, DataPoint, TimeSeries},
    charts::{ChartTab, ChartsOpen},
    state::SimStats,
};
use bevy_egui::egui;

/// Seconds of the ocean that a small graph shows.
const SPAN: f32 = 600.0;
/// Seconds between now and what a trend is measured against.
const AGO: f32 = 120.0;
/// Seconds that each end of a trend is averaged over.
const OVER: f32 = 20.0;
/// Change that counts as one.
const NOTABLE: f32 = 0.12;
/// Most points in a small graph.
const POINTS: usize = 90;

/// The samples since this time. They are in order.
fn since(series: &TimeSeries, start: f32) -> &[DataPoint] {
    let from = series.points.partition_point(|p| p.time < start);
    &series.points[from..]
}

fn mean(points: &[DataPoint]) -> Option<f32> {
    (!points.is_empty()).then(|| points.iter().map(|p| p.value).sum::<f32>() / points.len() as f32)
}

/// Change over the last two minutes, as a share of what there was. None while
/// the ocean is too young to tell.
fn trend(series: &TimeSeries, now: f32) -> Option<f32> {
    let then = since(series, now - AGO - OVER);
    let end = then.partition_point(|p| p.time < now - AGO);
    if then.first()?.time > now - AGO - OVER * 0.5 {
        return None;
    }
    let (was, is) = (mean(&then[..end])?, mean(since(series, now - OVER))?);
    Some((is - was) / was.max(1.0))
}

/// How much a running count grew in the last minute.
fn a_minute(series: &TimeSeries, now: f32) -> f32 {
    let points = since(series, now - 60.0);
    match (points.first(), points.last()) {
        (Some(a), Some(b)) if b.time > a.time => (b.value - a.value) * 60.0 / (b.time - a.time),
        _ => 0.0,
    }
}

/// The state of animal life in a word, and how good that is, from -1 to 1.
fn verdict(animals: u32, trend: Option<f32>) -> (&'static str, i8) {
    match (animals, trend) {
        (0, _) => ("No animals", -1),
        (1..=9, _) => ("Hanging on", -1),
        (_, None) => ("Settling in", 0),
        (_, Some(t)) if t > NOTABLE => ("Growing", 1),
        (_, Some(t)) if t < -NOTABLE => ("Shrinking", -1),
        _ => ("Steady", 1),
    }
}

/// A line through these samples, in a box as wide as this many seconds.
fn line(points: &[DataPoint], rect: egui::Rect, now: f32, span: f32) -> Vec<egui::Pos2> {
    let top = points.iter().map(|p| p.value).fold(1.0, f32::max);
    let step = points.len().div_ceil(POINTS).max(1);
    points
        .chunks(step)
        .map(|c| {
            let value = c.iter().map(|p| p.value).sum::<f32>() / c.len() as f32;
            let back = (now - c[c.len() - 1].time) / span;
            egui::pos2(
                rect.right() - rect.width() * back.clamp(0.0, 1.0),
                rect.bottom() - rect.height() * (value / top).clamp(0.0, 1.0),
            )
        })
        .collect()
}

struct Card<'a> {
    label: &'a str,
    value: String,
    series: Option<&'a TimeSeries>,
    ink: egui::Color32,
    about: &'a str,
    tab: Option<ChartTab>,
}

fn card(ui: &mut egui::Ui, card: &Card, width: f32, now: f32) -> egui::Response {
    let colors = ThemeColors::load();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 46.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("{} {}", card.label, card.value),
        )
    });
    let painter = ui.painter_at(rect);
    if response.hovered() {
        painter.rect_filled(rect, 6.0, colors.panel_light);
    }
    let inner = rect.shrink2(egui::vec2(10.0, 5.0));
    if let Some(series) = card.series {
        // A young ocean fills the graph with what there is.
        let span = now.clamp(60.0, SPAN);
        let points = since(series, now - span);
        let graph = egui::Rect::from_min_max(
            egui::pos2(
                inner.left() + (inner.width() * 0.46).min(92.0),
                inner.top() + 2.0,
            ),
            inner.max,
        );
        let curve = line(points, graph, now, span);
        if curve.len() > 1 {
            let mut fill = egui::Mesh::default();
            for (i, p) in curve.iter().enumerate() {
                fill.colored_vertex(*p, card.ink.gamma_multiply(0.30));
                fill.colored_vertex(
                    egui::pos2(p.x, graph.bottom()),
                    card.ink.gamma_multiply(0.02),
                );
                if i > 0 {
                    let n = 2 * i as u32;
                    fill.add_triangle(n - 2, n - 1, n);
                    fill.add_triangle(n - 1, n, n + 1);
                }
            }
            painter.add(egui::Shape::mesh(fill));
            painter.add(egui::Shape::line(
                curve,
                egui::Stroke::new(1.6_f32, card.ink),
            ));
        }
    }
    painter.text(
        inner.left_top(),
        egui::Align2::LEFT_TOP,
        card.label,
        egui::FontId::proportional(11.0),
        colors.muted,
    );
    let number = painter.text(
        inner.left_bottom() + egui::vec2(0.0, 2.0),
        egui::Align2::LEFT_BOTTOM,
        &card.value,
        egui::FontId::proportional(20.0),
        colors.text,
    );
    if let Some(change) = card
        .series
        .filter(|_| card.tab == Some(ChartTab::Population))
        .and_then(|s| trend(s, now))
        .filter(|t| t.abs() > NOTABLE)
    {
        let (dy, ink) = if change > 0.0 {
            (-4.0, colors.accent)
        } else {
            (4.0, colors.danger)
        };
        let at = number.right_center() + egui::vec2(9.0, 0.0);
        painter.add(egui::Shape::convex_polygon(
            vec![
                at + egui::vec2(-4.0, -dy * 0.6),
                at + egui::vec2(4.0, -dy * 0.6),
                at + egui::vec2(0.0, dy),
            ],
            ink,
            egui::Stroke::NONE,
        ));
    }
    response.on_hover_text(card.about)
}

/// The strip above the tools. A card opens the chart it is a small copy of.
pub(super) fn show(
    ctx: &egui::Context,
    stats: &SimStats,
    analytics: &AnalyticsData,
    layout: &mut UiLayout,
    charts: &mut ChartsOpen,
    tab: &mut ChartTab,
) {
    let colors = ThemeColors::load();
    let now = analytics.last_sample_time;
    let animals = stats.herbivores + stats.omnivores + stats.carnivores;
    let depth = analytics
        .families
        .active
        .values()
        .map(|f| f.depth)
        .max()
        .unwrap_or(0);
    let families = analytics.families.active.len();
    // Microbes are counted in the population, so this leaves the animals.
    let (word, good) = verdict(animals as u32, trend(&analytics.animals(), now));
    let mood = match good {
        1 => colors.accent,
        0 => colors.muted,
        _ => colors.danger,
    };
    let herd = analytics.animals();
    let (born, died) = (
        a_minute(&analytics.births, now),
        a_minute(&analytics.deaths, now),
    );
    let diets = format!(
        "Animals alive, over the last ten minutes.\n{} herbivores · {} omnivores · {} carnivores\nClick for the full chart.",
        stats.herbivores, stats.omnivores, stats.carnivores
    );
    let cards = [
        Card {
            label: "Animals",
            value: animals.to_string(),
            series: Some(&herd),
            ink: colors.accent,
            about: &diets,
            tab: Some(ChartTab::Population),
        },
        Card {
            label: "Born · died a minute",
            value: format!("{born:.0} · {died:.0}"),
            series: None,
            ink: colors.warning,
            about: "In the last minute of the ocean. More born than died means life is gaining.",
            tab: Some(ChartTab::BirthsDeaths),
        },
        Card {
            label: "Plants",
            value: analytics
                .plant_population
                .points
                .last()
                .map_or(0.0, |p| p.value)
                .to_string(),
            series: Some(&analytics.plant_population),
            ink: egui::Color32::from_rgb(126, 200, 96),
            about: "Rooted plants alive.",
            tab: Some(ChartTab::Population),
        },
        Card {
            label: "Cells",
            value: stats.microbes.to_string(),
            series: Some(&analytics.microbe_pop),
            ink: egui::Color32::from_rgb(178, 148, 232),
            about: "Single cells and colonies large enough to draw.",
            tab: Some(ChartTab::Population),
        },
        Card {
            label: "Families",
            value: families.to_string(),
            series: None,
            ink: colors.warning,
            about: "Lines of descent still alive. Click to see them.",
            tab: None,
        },
        Card {
            label: "Longest line",
            value: format!("gen {depth}"),
            series: None,
            ink: colors.warning,
            about: "Generations from the first of its family to the youngest animal alive.",
            tab: Some(ChartTab::Genealogy),
        },
    ];
    egui::TopBottomPanel::bottom("vitals")
        .frame(theme::strip())
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let room = ui.available_width();
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(124.0, 46.0), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                let middle = rect.left_center() + egui::vec2(12.0, 0.0);
                painter.circle_filled(middle, 9.0, mood.gamma_multiply(0.22));
                painter.circle_filled(middle, 4.5, mood);
                painter.text(
                    middle + egui::vec2(18.0, -8.0),
                    egui::Align2::LEFT_CENTER,
                    "Animal life",
                    egui::FontId::proportional(11.0),
                    colors.muted,
                );
                painter.text(
                    middle + egui::vec2(18.0, 8.0),
                    egui::Align2::LEFT_CENTER,
                    word,
                    egui::FontId::proportional(15.0),
                    mood,
                );
                // Graphs get twice the room of plain numbers.
                let graphs = cards.iter().filter(|c| c.series.is_some()).count();
                let shares = (cards.len() + graphs) as f32;
                let share = ((room - 124.0 - 4.0 * cards.len() as f32) / shares).max(60.0);
                for c in &cards {
                    let width = if c.series.is_some() {
                        2.0 * share
                    } else {
                        share
                    };
                    if card(ui, c, width, now).clicked() {
                        layout.right_panel_open = true;
                        charts.0 = false;
                        layout.right_tab = match c.tab {
                            Some(wanted) => {
                                *tab = wanted;
                                RightTab::Analytics
                            }
                            None => RightTab::Families,
                        };
                    }
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(of: impl Fn(u32) -> f32, seconds: u32) -> TimeSeries {
        let mut all = TimeSeries::default();
        (0..=seconds).for_each(|t| all.push(t as f32, of(t)));
        all
    }

    #[test]
    fn trends_need_two_minutes_and_a_real_change() {
        assert_eq!(trend(&series(|_| 40.0, 60), 60.0), None);
        let still = trend(&series(|_| 40.0, 300), 300.0).unwrap();
        assert_eq!(verdict(40, Some(still)).0, "Steady");
        let up = trend(&series(|t| 20.0 + t as f32 * 0.1, 300), 300.0).unwrap();
        assert!(up > 0.2 && up < 0.5, "{up}");
        assert_eq!(verdict(50, Some(up)).0, "Growing");
        let down = trend(&series(|t| 90.0 - t as f32 * 0.2, 300), 300.0).unwrap();
        assert_eq!(verdict(30, Some(down)).0, "Shrinking");
        assert_eq!(verdict(4, Some(up)).0, "Hanging on");
        assert_eq!(verdict(0, None).0, "No animals");
    }

    #[test]
    fn running_counts_become_rates_and_lines_stay_in_their_box() {
        let births = series(|t| t as f32 * 0.5, 300);
        assert!((a_minute(&births, 300.0) - 30.0).abs() < 0.1);
        assert_eq!(a_minute(&TimeSeries::default(), 0.0), 0.0);
        let rect = egui::Rect::from_min_size(egui::pos2(5.0, 5.0), egui::vec2(100.0, 30.0));
        let curve = line(since(&births, 0.0), rect, 300.0, SPAN);
        assert!(curve.len() <= POINTS + 1);
        assert!(curve.iter().all(|p| rect.expand(0.01).contains(*p)));
    }
}
