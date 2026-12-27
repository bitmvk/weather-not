mod angle;
pub mod appearance;
pub mod barry;
mod home_screen;
mod interpolation;
mod location;
pub mod map;
mod map_choice;
pub mod net;
mod packed;
pub mod place;
mod report;
mod saved;
mod shown;
mod store;
mod ui;
pub mod units;
pub mod weather;
mod widget_choice;

pub use ui::{small_map, start, widget};

rune::android_main!(start);
