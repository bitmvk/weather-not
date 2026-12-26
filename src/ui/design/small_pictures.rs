use super::Design;
use crate::map::webp;
use rune::Pixels;
use std::cell::RefCell;
use std::collections::HashMap;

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

type NameAndDarkness = (&'static str, bool);

#[derive(Default)]
pub struct SmallPictures(RefCell<HashMap<NameAndDarkness, Pixels>>);

impl SmallPictures {
    pub fn of(&self, design: &Design, is_dark: bool) -> Pixels {
        let unpack = || unpacked_in_the_background(design.small_picture.file(is_dark));
        self.0.borrow_mut().entry((design.id, is_dark)).or_insert_with(unpack).clone()
    }

    pub fn forget_all_but(&mut self, design: Option<&Design>) {
        self.0.get_mut().retain(|(id, _), _| design.is_some_and(|design| design.id == *id));
    }
}

fn unpacked_in_the_background(file: &'static [u8]) -> Pixels {
    let pixels = Pixels::new();
    let shown = pixels.clone();
    let unpack = move || {
        let picture = webp::unpack(file).expect("a picture that ships with the app");
        shown.set(picture.width as u32, picture.height as u32, picture.into_rgba());
    };
    if let Err(error) = rune::task::spawn("small picture", unpack) {
        eprintln!("small picture: {error}");
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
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
        pictures.forget_all_but(Some(&DESIGNS[2]));
        assert_eq!(pictures.0.borrow().len(), 1);
        pictures.forget_all_but(None);
        assert!(pictures.0.borrow().is_empty());
    }
}
