//! weather not: a forecast from Barry, a television weatherman fired over his ratings.
//!
//! `weather` holds the data and `barry` the jokes; neither knows about the screen. `ui` draws
//! them with Rune.

pub mod barry;
mod location;
pub mod net;
pub mod place;
mod store;
mod ui;
pub mod units;
pub mod weather;

pub use ui::start;

rune::android_main!(start);
