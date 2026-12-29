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
        let text = text.into();
        if self.items.len() >= self.max {
            self.items.pop_front();
        }
        self.items.push_back(Toast {
            // Long enough to read.
            ttl: 4.0 + text.len() as f32 / 20.0,
            text,
            kind,
            created: elapsed,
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
pub(crate) fn toast_system(
    mut ctx: EguiContexts,
    mut toasts: ResMut<Toasts>,
    time: Res<Time>,
    clear: Option<Res<crate::camera::ClearView>>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    let clear = clear.map_or(1.0, |c| c.0.max.x);
    show(ctx, &mut toasts, time.elapsed_secs(), clear);
}

/// How far from the right edge messages stand: beside an open panel, unless that
/// leaves them too little room. `clear` is where the panel begins, from 0 to 1.
fn inset(width: f32, clear: f32) -> f32 {
    let beside = 16.0 + width * (1.0 - clear);
    if width - beside >= 400.0 {
        beside
    } else {
        16.0
    }
}

fn show(ctx: &egui::Context, toasts: &mut Toasts, now: f32, clear: f32) {
    // Expire old toasts.
    toasts.items.retain(|t| now - t.created < t.ttl);
    if toasts.items.is_empty() {
        return;
    }
    let colors = theme::ThemeColors::load();
    egui::Area::new(egui::Id::new("toasts"))
        .anchor(
            egui::Align2::RIGHT_BOTTOM,
            egui::vec2(-inset(ctx.content_rect().width(), clear), -106.0),
        )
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
                    .stroke(egui::Stroke::new(1.0f32, accent))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        // Wrap at a fixed width. The area hugs the screen edge
                        // and would otherwise offer almost no room.
                        let text = ui.painter().layout(
                            toast.text.clone(),
                            egui::FontId::proportional(12.0),
                            text_color,
                            320.0,
                        );
                        ui.add(egui::Label::new(text).extend());
                    });
                ui.add_space(6.0);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_stand_beside_an_open_panel_if_there_is_room() {
        assert_eq!(inset(1600.0, 1.0), 16.0);
        assert_eq!(inset(1600.0, 0.6875), 516.0);
        // A small window keeps them at its edge.
        assert_eq!(inset(800.0, 0.375), 16.0);
    }

    #[test]
    fn toasts_stay_wide_when_new_ones_arrive() {
        let ctx = egui::Context::default();
        let mut toasts = Toasts::default();
        for frame in 0..40 {
            let now = frame as f32 * 0.5;
            if frame % 4 == 0 {
                toasts.success(now, "Autosaved to saves/autosave-1.ron");
            }
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1600.0, 900.0),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| show(ctx, &mut toasts, now, 1.0));
            if frame > 1 {
                let area = ctx
                    .memory(|m| m.area_rect(egui::Id::new("toasts")))
                    .unwrap();
                assert!(area.width() > 150.0, "frame {frame}: {area:?}");
                let each = area.height() / toasts.items.len() as f32;
                assert!(each < 60.0, "frame {frame}: {area:?}");
                assert!(area.right() <= 1600.0);
            }
        }
    }
}
