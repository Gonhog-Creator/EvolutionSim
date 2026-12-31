//! Shared game modules for the desktop executable, previews, tests and benchmarks.

pub mod analytics;
pub mod biomes;
pub mod bubbles;
pub mod budget;
pub mod camera;
pub mod carcass;
pub mod carry;
mod cell_skin;
pub mod chain;
pub mod charts;
pub mod components;
pub mod config;
pub mod creature_ai;
pub mod creature_inspect;
#[cfg(test)]
mod crowd_trial;
pub mod currents;
pub mod discoveries;
pub mod falls;
pub mod first_sea;
#[cfg(test)]
mod forage_trial;
pub mod genome;
pub(crate) mod heat;
pub mod hunting;
pub mod jointed;
pub mod journal;
pub mod lab;
pub mod ledger;
#[cfg(test)]
mod life_trial;
pub mod lighting;
pub mod lineage;
pub mod mats;
pub mod microbes;
pub mod neat;
pub mod neural;
pub mod passages;
mod pelt;
pub mod plankton;
pub mod plant_growth;
pub mod plants;
pub mod preview;
pub mod rooting;
pub mod save;
pub mod sim;
pub mod skin;
pub mod spatial;
pub mod squeeze;
pub mod state;
#[cfg(test)]
mod steer_trial;
pub mod stroke;
pub mod terrain;
pub mod test_scenarios;
#[cfg(test)]
pub mod testing;
pub mod ui;
pub mod world;
pub mod world_gen;
pub mod world_mesh;
pub mod young_ocean;
