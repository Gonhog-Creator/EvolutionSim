//! Library facade exposing internal modules for benchmarks and integration tests.
//!
//! The game itself runs from `main.rs`; this file re-declares the same modules
//! as a library target so `cargo bench` / `cargo test --test ...` can link
//! against simulation internals without duplicating code.

pub mod analytics;
pub mod biomes;
pub mod camera;
pub mod charts;
pub mod components;
pub mod config;
pub mod creature_ai;
pub mod creature_inspect;
pub mod genome;
pub mod neat;
pub mod neural;
pub mod plant_growth;
pub mod plants;
pub mod preview;
pub mod save;
pub mod sim;
pub mod spatial;
pub mod state;
pub mod test_scenarios;
#[cfg(test)]
pub mod testing;
pub mod ui;
pub mod world;
pub mod world_gen;
pub mod world_mesh;
