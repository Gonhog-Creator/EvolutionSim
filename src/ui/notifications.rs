//! Toast notification system for EvolutionSim (P4-9).
//!
//! Renders transient toast messages in the bottom-right corner with fade-out.
//! Other systems push events via `ResMut<Toasts>`.

#![allow(dead_code)]

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::ui::theme;

/// A single toast notification.
#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub created: f32, // seconds since app start
    pub ttl: f32,     // seconds to live
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

/// Ring-buffer of active toasts.
#[derive(Resource)]
pub struct Toasts {
    pub items: VecDeque<Toast>,
    pub max: usize,
}

impl Default for Toasts {
    fn default() -> Self {
        Self {
            items: VecDeque::with_capacity(8),
            max: 6,
        }
    }
}

impl Toasts {
    /// Push a toast at `elapsed` seconds.
    pub fn push(&mut self, elapsed: f32, kind: ToastKind, text: impl Into<String>) {
        if self.items.len() >= self.max {
            self.items.pop_front();
        }
        self.items.push_back(Toast {
            text: text.into(),
            kind,
            created: elapsed,
            ttl: 5.0,
        });
    }

    pub fn info(&mut self, elapsed: f32, text: impl Into<String>) {
        self.push(elapsed, ToastKind::Info, text);
    }
    pub fn success(&mut self, elapsed: f32, text: impl Into<String>) {
        self.push(elapsed, ToastKind::Success, text);
    }
    pub fn warning(&mut self, elapsed: f32, text: impl Into<String>) {
        self.push(elapsed, ToastKind::Warning, text);
    }
    pub fn error(&mut self, elapsed: f32, text: impl Into<String>) {
        self.push(elapsed, ToastKind::Error, text);
    }
}

/// Render the toast stack bottom-right with fade-out.
pub fn toast_system(mut ctx: EguiContexts, mut toasts: ResMut<Toasts>, time: Res<Time>) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    let now = time.elapsed_secs();

    // Expire old toasts.
    toasts.items.retain(|t| now - t.created < t.ttl);
    if toasts.items.is_empty() {
        return;
    }
    let colors = theme::ThemeColors::load();
    egui::Area::new(egui::Id::new("toasts"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -44.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            for toast in toasts.items.iter().rev() {
                let age = now - toast.created;
                // Fade in over 0.15s, fade out over the last 1.0s.
                let alpha =
                    (age / 0.15).min(1.0) * (1.0 - (age - (toast.ttl - 1.0)) / 1.0).min(1.0);
                let alpha = alpha.clamp(0.0, 1.0);
                if alpha <= 0.0 {
                    continue;
                }

                let accent = match toast.kind {
                    ToastKind::Info => colors.text,
                    ToastKind::Success => colors.accent,
                    ToastKind::Warning => colors.warning,
                    ToastKind::Error => colors.danger,
                };
                let fill = egui::Color32::from_rgba_unmultiplied(20, 24, 28, (230.0 * alpha) as u8);
                let accent = egui::Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    (255.0 * alpha) as u8,
                );
                let text_color = egui::Color32::from_rgba_unmultiplied(
                    colors.text.r(),
                    colors.text.g(),
                    colors.text.b(),
                    (255.0 * alpha) as u8,
                );

                egui::Frame::default()
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, accent))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&toast.text)
                                .color(text_color)
                                .size(12.0),
                        );
                    });
                ui.add_space(6.0);
            }
        });
}

/// Watches the analytics genealogy/species population and pushes toasts on
/// species emergence and extinction (P4-9).
pub fn species_events_system(
    analytics: Res<crate::analytics::AnalyticsData>,
    mut toasts: ResMut<Toasts>,
    time: Res<Time>,
    mut prev: Local<SpeciesEventsState>,
) {
    let now = time.elapsed_secs();
    let elapsed = now;

    // New species: genealogy grew since last frame.
    if analytics.genealogy.nodes.len() > prev.known_species {
        for (id, node) in analytics.genealogy.nodes.iter() {
            if !prev.species_ids.contains(id) {
                toasts.info(elapsed, format!("New species emerged: {}", node.latin_name));
            }
        }
    }

    // Extinction: species present before now has zero population.
    for (id, node) in analytics.genealogy.nodes.iter() {
        let pop = analytics.species_population.get(id).copied().unwrap_or(0);
        let was_alive = prev.alive.insert(*id, pop > 0).unwrap_or(false);
        if was_alive && pop == 0 {
            toasts.warning(elapsed, format!("Species extinct: {}", node.latin_name));
        }
    }

    // Refresh tracking state.
    prev.known_species = analytics.genealogy.nodes.len();
    prev.species_ids = analytics.genealogy.nodes.keys().copied().collect();
}

#[derive(Default)]
pub struct SpeciesEventsState {
    known_species: usize,
    species_ids: std::collections::HashSet<crate::genome::SpeciesId>,
    alive: std::collections::HashMap<crate::genome::SpeciesId, bool>,
}
