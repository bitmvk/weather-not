use crate::ui::fonts::{self, family};
use rune_font::{F2Dot14, FontRef, GlyphScratch, OutlineSink, Tag, normalize_coords};
use tiny_skia::{FillRule, Mask, Path, PathBuilder, Transform};

pub struct Typeface {
    font: FontRef<'static>,
    coordinates: Vec<F2Dot14>,
    units_per_size: f32,
    pub ascent_per_size: f32,
}

impl Typeface {
    pub fn cousine() -> Typeface {
        Typeface::of(family::LINE_PRINTER, 700.0)
    }

    pub fn heaviest_archivo() -> Typeface {
        Typeface::archivo(900.0)
    }

    pub fn archivo(weight: f32) -> Typeface {
        Typeface::of(family::PRINT, weight)
    }

    pub fn inter(weight: f32) -> Typeface {
        Typeface::of(family::ONE_UI, weight)
    }

    pub fn of(family: &str, weight_if_it_has_several: f32) -> Typeface {
        const FAULTLESS: &str = "a font that the app brings along";
        let font = FontRef::from_data(fonts::first_file_of(family)).expect(FAULTLESS);
        let units_per_size = f32::from(font.head().expect(FAULTLESS).units_per_em);
        let ascent_per_size = f32::from(font.hhea().expect(FAULTLESS).ascender) / units_per_size;
        let mut coordinates = Vec::new();
        if let Some(axes) = font.fvar().expect(FAULTLESS) {
            let avar = font.avar().expect(FAULTLESS);
            let weight = [(Tag::new(*b"wght"), weight_if_it_has_several)];
            normalize_coords(&axes, avar.as_ref(), &weight, &mut coordinates).expect(FAULTLESS);
        }
        Typeface { font, coordinates, units_per_size, ascent_per_size }
    }

    pub fn has(&self, letter: char) -> bool {
        self.font.cmap().expect("a font with letters").map(letter).is_some()
    }

    pub fn write(&self, words: &str, size: f32, [left, baseline]: [f32; 2]) -> (Option<Path>, f32) {
        let mut pen = Pen { builder: PathBuilder::new(), scale: size / self.units_per_size, at: [left, baseline] };
        let mut scratch = GlyphScratch::default();
        let letters = self.font.cmap().expect("a font with letters");
        for letter in words.chars() {
            let Some(glyph) = letters.map(letter) else { continue };
            let metrics = self.font.outline_glyph(glyph, &self.coordinates, &mut scratch, &mut pen);
            pen.at[0] += metrics.expect("an outline of every letter").advance_width * pen.scale;
        }
        (pen.builder.finish(), pen.at[0] - left)
    }
}

struct Pen {
    builder: PathBuilder,
    scale: f32,
    at: [f32; 2],
}

impl Pen {
    fn place(&self, x: f32, y: f32) -> [f32; 2] {
        [self.at[0] + x * self.scale, self.at[1] - y * self.scale]
    }
}

impl OutlineSink for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let [x, y] = self.place(x, y);
        self.builder.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let [x, y] = self.place(x, y);
        self.builder.line_to(x, y);
    }

    fn quad_to(&mut self, bend_x: f32, bend_y: f32, x: f32, y: f32) {
        let ([a, b], [x, y]) = (self.place(bend_x, bend_y), self.place(x, y));
        self.builder.quad_to(a, b, x, y);
    }

    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let ([a, b], [c, d], [x, y]) = (self.place(a, b), self.place(c, d), self.place(x, y));
        self.builder.cubic_to(a, b, c, d, x, y);
    }

    fn close(&mut self) {
        self.builder.close();
    }
}

pub fn ink_of(path: Option<&Path>, [wide, tall]: [usize; 2]) -> Vec<u8> {
    let mut mask = Mask::new(wide.max(1) as u32, tall.max(1) as u32).expect("a sheet of some size");
    if let Some(path) = path {
        let has_smooth_edges = true;
        mask.fill_path(path, FillRule::Winding, has_smooth_edges, Transform::identity());
    }
    mask.take()
}
