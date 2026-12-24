//! weather not: a forecast from Barry, a television weatherman fired over his ratings.
//!
//! `weather` holds the data, `map` the weather map and `barry` the jokes; none knows about the
//! screen. `ui` draws them with Rune.

pub mod barry;
mod home_screen;
mod location;
pub mod map;
pub mod net;
mod packed;
pub mod place;
mod report;
mod store;
mod ui;
pub mod units;
pub mod weather;

pub use ui::{start, widget};

rune::android_main!(start);
