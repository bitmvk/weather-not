use rune::Pixels;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct Shown {
    size: [usize; 2],
    rgba: Vec<u8>,
    pixels: Pixels,
}

#[derive(Default)]
pub struct Album(RefCell<HashMap<String, Shown>>);

impl Album {
    pub fn upload_if_changed(&self, name: &str, size: [usize; 2], rgba: Vec<u8>) -> Pixels {
        let mut album = self.0.borrow_mut();
        let shown = album.entry(name.to_owned()).or_default();
        if (shown.size, &shown.rgba) != (size, &rgba) {
            shown.pixels.set(size[0] as u32, size[1] as u32, rgba.clone());
            (shown.size, shown.rgba) = (size, rgba);
        }
        shown.pixels.clone()
    }

    pub fn upload_once(&self, name: &str, size: [usize; 2], paint: impl FnOnce() -> Vec<u8>) -> Pixels {
        let mut album = self.0.borrow_mut();
        let shown = album.entry(name.to_owned()).or_default();
        if shown.size != size {
            shown.pixels.set(size[0] as u32, size[1] as u32, paint());
            shown.size = size;
        }
        shown.pixels.clone()
    }
}
