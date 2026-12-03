//! Full-screen terminal scenes. A bare `fluff` shuffles them; `fluff <scene>` holds one.

pub mod cli;
pub mod keys;
pub mod screens;
pub mod state;
pub mod theme;
pub mod ui;
pub mod update;

pub use screens::Screen;
