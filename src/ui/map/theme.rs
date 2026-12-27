use crate::map::Style;
use crate::map_choice::{DrawnLike, Surface};
use crate::ui::app::State;
use crate::ui::design::{self, Design};

pub const NAME_OF_THE_DARK_MAP: &str = "Dark";

pub fn name_of(surface: Surface, s: &State) -> &'static str {
    match surface {
        Surface::Drawing => {
            s.design_of_a_map_drawn_like(&s.settings.map_drawn_like).map_or(NAME_OF_THE_DARK_MAP, |design| design.name)
        }
        Surface::Street => "Map",
        Surface::Satellite => "Satellite",
    }
}

impl State {
    pub fn map_style(&self) -> Style {
        self.style_of_a_map_on(self.settings.map_surface)
    }

    pub fn style_of_a_map_on(&self, surface: Surface) -> Style {
        match surface {
            Surface::Drawing => self.style_of_a_map_drawn_like(&self.settings.map_drawn_like),
            Surface::Street => Style::Street,
            Surface::Satellite => Style::Satellite,
        }
    }

    pub fn style_of_a_map_drawn_like(&self, like: &DrawnLike) -> Style {
        let design = self.design_of_a_map_drawn_like(like);
        design.map_or(Style::Night, |design| Style::Designed(design.map(self.appearance.is_dark)))
    }

    fn design_of_a_map_drawn_like(&self, like: &DrawnLike) -> Option<&'static Design> {
        match like {
            DrawnLike::TheDesign => Some(self.design()),
            DrawnLike::Dark => None,
            DrawnLike::Always(id) => Some(design::find(id).unwrap_or(self.design())),
        }
    }

    pub fn is_map_drawn_like(&self, like: &DrawnLike) -> bool {
        self.settings.map_surface == Surface::Drawing && self.settings.map_drawn_like == *like
    }

    pub fn draw_the_map_like(&mut self, like: DrawnLike) {
        self.settings.map_drawn_like = like;
        self.show_the_map_on(Surface::Drawing);
    }

    pub fn show_the_map_on(&mut self, surface: Surface) {
        self.settings.map_surface = surface;
        self.settings.save();
        self.retry_map();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::look::Look;
    use crate::map::world::{Canvas, View};
    use crate::map::{Ground, Site};
    use crate::ui::design::DESIGNS;

    fn looks() -> impl Iterator<Item = &'static Look> {
        DESIGNS.iter().flat_map(|design| design.map_by_day_and_by_night)
    }

    #[test]
    fn a_map_drawn_like_a_design_asks_for_streets_only_up_close() {
        for look in looks() {
            let asks =
                [360.0, 9_000.0, 60_000.0, 900_000.0].map(|zoom| Style::Designed(look).source_of_tiles(zoom).is_some());
            assert_eq!(asks, [false, false, true, true]);
        }
    }

    #[test]
    fn names_can_be_read_on_the_map_of_every_design() {
        for look in looks() {
            assert!(look.lettering.is_legible(), "{:?}", look.lettering);
        }
    }

    #[test]
    fn the_map_of_every_design_ends_at_the_poles() {
        let north_pole_in_the_middle = View { center: [0.5, 0.0], zoom: 360.0 };
        let canvas = Canvas { view: north_pole_in_the_middle, size: [360.0, 400.0], scale: 1.0 };
        for look in looks() {
            let site = Site { canvas, style: Style::Designed(look), tiles: Vec::new(), has_outlines: true };
            let picture = Ground::new(site, &[]).paint(None, None);
            let rows: Vec<&[u8]> = picture.chunks_exact(360 * 4).collect();
            let (past_the_pole, world) = (&rows[..198], &rows[202..]);
            let space = past_the_pole[0];
            assert!(past_the_pole.iter().all(|row| *row == space), "something is drawn past the pole: {look:?}");
            assert!(world.iter().any(|row| *row != space), "there is no world: {look:?}");
        }
    }
}
