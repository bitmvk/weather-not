use super::Design;
use crate::map::Style;
use crate::map::webp::{self, Picture};
use crate::ui::map::small;
use rune::Pixels;
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const WIDTH_BY_HEIGHT: f32 = 360.0 / 450.0;

#[derive(Clone, Copy)]
pub enum SmallPicture {
    TheSameDayAndNight(&'static [u8]),
    LightAndDark([&'static [u8]; 2]),
}

impl SmallPicture {
    fn file(self, is_dark: bool) -> &'static [u8] {
        match self {
            SmallPicture::TheSameDayAndNight(file) => file,
            SmallPicture::LightAndDark([light, dark]) => {
                if is_dark {
                    dark
                } else {
                    light
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Subject {
    Design { id: &'static str, is_dark: bool },
    Map(Style),
}

#[derive(Default)]
pub struct SmallPictures(RefCell<Vec<(Subject, Pixels)>>);

impl SmallPictures {
    pub fn of(&self, design: &Design, is_dark: bool) -> Pixels {
        let file = design.small_picture.file(is_dark);
        self.find_or_draw(Subject::Design { id: design.id, is_dark }, || unpack(file))
    }

    pub fn of_a_map(&self, style: Style) -> Pixels {
        self.find_or_draw(Subject::Map(style), move || small::picture_of(style))
    }

    fn find_or_draw(&self, subject: Subject, draw: impl FnOnce() -> Picture + Send + 'static) -> Pixels {
        let mut pictures = self.0.borrow_mut();
        if let Some((_, pixels)) = pictures.iter().find(|(drawn, _)| *drawn == subject) {
            return pixels.clone();
        }
        let pixels = drawn_in_the_background(draw);
        pictures.push((subject, pixels.clone()));
        pixels
    }

    pub fn forget_all_but(&mut self, is_kept: impl Fn(&Subject) -> bool) {
        self.0.get_mut().retain(|(subject, _)| is_kept(subject));
    }
}

pub fn unpack(file: &'static [u8]) -> Picture {
    webp::unpack(file).expect("a picture that ships with the app")
}

static PICTURES_STILL_DRAWN_IN_THE_BACKGROUND: AtomicUsize = AtomicUsize::new(0);

pub fn nothing_is_still_drawn_in_the_background() -> bool {
    PICTURES_STILL_DRAWN_IN_THE_BACKGROUND.load(Ordering::Acquire) == 0
}

pub fn drawn_in_the_background(draw: impl FnOnce() -> Picture + Send + 'static) -> Pixels {
    let pixels = Pixels::new();
    let shown = pixels.clone();
    let draw = move || {
        let picture = draw();
        shown.set(picture.width as u32, picture.height as u32, picture.into_rgba());
        PICTURES_STILL_DRAWN_IN_THE_BACKGROUND.fetch_sub(1, Ordering::AcqRel);
    };
    PICTURES_STILL_DRAWN_IN_THE_BACKGROUND.fetch_add(1, Ordering::AcqRel);
    if let Err(error) = rune::task::spawn("picture", draw) {
        PICTURES_STILL_DRAWN_IN_THE_BACKGROUND.fetch_sub(1, Ordering::AcqRel);
        eprintln!("picture: {error}");
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::look::Look;
    use crate::ui::design::DESIGNS;
    use std::collections::HashSet;

    #[test]
    fn every_design_has_small_pictures_of_the_same_shape() {
        for (design, is_dark) in DESIGNS.iter().flat_map(|design| [(design, false), (design, true)]) {
            let picture = webp::unpack(design.small_picture.file(is_dark)).unwrap();
            assert_eq!(picture.width as f32 / picture.height as f32, WIDTH_BY_HEIGHT, "{} {is_dark}", design.id);
        }
    }

    #[test]
    fn every_design_has_a_small_map_of_its_own_and_of_the_same_shape() {
        let looks = DESIGNS.iter().flat_map(|design| design.map_by_day_and_by_night);
        let mut design_of_a_file = std::collections::HashMap::new();
        for look in looks {
            let picture = webp::unpack(look.small_picture).unwrap();
            assert_eq!(picture.width as f32 / picture.height as f32, WIDTH_BY_HEIGHT);
            let first: &Look = design_of_a_file.entry(look.small_picture).or_insert(look);
            assert!(first == look, "two maps have the same small picture: {:?}", look.lettering);
        }
    }

    #[test]
    fn no_design_shows_the_picture_of_another() {
        let files: HashSet<&[u8]> = DESIGNS.iter().map(|design| design.small_picture.file(false)).collect();
        assert_eq!(files.len(), DESIGNS.len());
    }

    #[test]
    fn only_pictures_in_sight_are_kept() {
        let mut pictures = SmallPictures::default();
        for design in DESIGNS {
            pictures.of(design, false);
        }
        assert_eq!(pictures.0.borrow().len(), DESIGNS.len());
        pictures.forget_all_but(|subject| matches!(subject, Subject::Design { id, .. } if *id == DESIGNS[2].id));
        assert_eq!(pictures.0.borrow().len(), 1);
        pictures.forget_all_but(|_| false);
        assert!(pictures.0.borrow().is_empty());
    }
}
