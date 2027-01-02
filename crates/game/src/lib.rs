//! The game that players see, without a window: screens, drawing into a list of triangles, keys, sound and online play.
//! `crates/client` shows it with Bevy and `crates/light` with nothing but WebGL.
pub mod app;
mod bay;
pub mod canvas;
mod draw;
mod effects;
mod feedback;
#[cfg(feature = "measure")]
pub mod measure;
#[cfg(not(target_arch = "wasm32"))]
mod mixer;
mod modes;
#[allow(warnings)]
mod module_bindings;
mod net;
mod online;
pub mod platform;
#[cfg(all(feature = "measure", not(target_arch = "wasm32")))]
pub mod relay;
mod sound;
mod stall;
mod training;
mod wreck;
