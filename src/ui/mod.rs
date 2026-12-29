//! UI module for EvolutionSim.
//!
//! Currently re-exports the legacy Bevy UI code from `legacy.rs` and the
//! new egui theme system from `theme.rs`. As P4 progresses, egui-based
//! panels will replace the legacy Bevy UI code.

pub mod ancestry;
pub mod brain;
pub mod carry;
pub mod falls;
pub mod find_life;
#[cfg(test)]
mod hands;
pub mod hotkeys;
pub mod icons;
pub mod inspector;
pub mod layers;
pub mod layout;
pub mod legacy;
pub mod markers;
pub mod menu;
pub mod notifications;
pub mod onboarding;
pub mod pause_menu;
pub mod progress;
pub mod recap;
pub mod settings;
pub mod tank;
pub mod theme;
pub mod vitals;
pub mod walls;

pub use legacy::{AppStartTime, UiPlugin};
