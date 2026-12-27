use super::camera::Camera;
use super::names;
use crate::map::look::{Edge, Lettering, StandsOut};
use crate::map::webp::Picture;
use crate::map::world::{Canvas, View, world};
use crate::map::{Ground, Site, Style};
use crate::ui::design::letterpress::Typeface;
use crate::ui::design::small_pictures::{WIDTH_BY_HEIGHT, unpack};
use crate::ui::fonts;
use crate::ui::palette::Rgb;
use tiny_skia::{
    Color, FillRule, FilterQuality, LineJoin, Paint, Path, Pixmap, PixmapMut, PixmapPaint, Rect, Stroke, Transform,
};

const STREETS: &[u8] = include_bytes!("../../../assets/maps/streets.webp");
const SATELLITE: &[u8] = include_bytes!("../../../assets/maps/satellite.webp");
const SCOTLAND: [f64; 2] = [-5.85, 57.2];
const WIDTH_IN_POINTS: f32 = 280.0;
const PIXELS_TO_A_POINT: f32 = 2.0;
const SHOWN_SMALLER_BY: f32 = 0.5;

pub fn picture_of(style: Style) -> Picture {
    match style {
        Style::Street => unpack(STREETS),
        Style::Satellite => unpack(SATELLITE),
        Style::Night | Style::Designed(_) => {
            let site = Site { canvas: canvas(), style, tiles: Vec::new(), has_outlines: true };
            draw(&Ground::new(site, &[]))
        }
    }
}

pub fn canvas() -> Canvas {
    let view = View { center: world(SCOTLAND[0], SCOTLAND[1]), zoom: Camera::HOME_ZOOM };
    let size = [WIDTH_IN_POINTS, WIDTH_IN_POINTS / WIDTH_BY_HEIGHT];
    Canvas { view, size, scale: PIXELS_TO_A_POINT }
}

pub fn draw(ground: &Ground) -> Picture {
    let canvas = &ground.site.canvas;
    let [width, height] = canvas.pixels();
    let mut bytes = ground.paint(None, None);
    let mut large = PixmapMut::from_bytes(&mut bytes, width, height).expect("a small map has a size");
    let mut camera = Camera::new(canvas.view.center, canvas.view.zoom);
    camera.set_size(canvas.size);
    for town in names::spread(&camera, ground).iter().flatten() {
        write(&mut large, ground.site.style.lettering(), &town.name, canvas.pixel(town.at));
    }
    let [small_width, small_height] = [width, height].map(|v| (v as f32 * SHOWN_SMALLER_BY) as u32);
    let mut small = Pixmap::new(small_width, small_height).expect("a small map has a size");
    let evenly = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    let smaller = Transform::from_scale(SHOWN_SMALLER_BY, SHOWN_SMALLER_BY);
    small.draw_pixmap(0, 0, large.as_ref(), &evenly, smaller, None);
    Picture { width: small_width as usize, height: small_height as usize, channels: 4, bytes: small.take() }
}

fn write(picture: &mut PixmapMut, letters: &Lettering, name: &str, [x, y]: [f32; 2]) {
    const SIZE: f32 = 12.5;
    const RIGHT_OF_THE_TOWN: f32 = 7.0;
    const HALF_THE_HEIGHT_OF_A_LETTER: f32 = 0.35;
    const WEIGHT: f32 = 600.0;
    let size = SIZE * letters.times_the_size * PIXELS_TO_A_POINT;
    let typeface = Typeface::of(fonts::that_has_every_letter_of(name, letters.font), WEIGHT.min(letters.heaviest));
    let left = x + RIGHT_OF_THE_TOWN * PIXELS_TO_A_POINT;
    let baseline = y + size * HALF_THE_HEIGHT_OF_A_LETTER;
    let (Some(words), width) = typeface.write(name, size, [left, baseline]) else { return };
    match letters.stands_out {
        StandsOut::ByItsShadow => {
            let moved = Transform::from_translate(0.6 * PIXELS_TO_A_POINT, 0.9 * PIXELS_TO_A_POINT);
            fill(picture, &words, letters.around, moved);
        }
        StandsOut::ByItsOutline => outline(picture, &words, letters.around, 3.2 * PIXELS_TO_A_POINT),
        StandsOut::OnAPlate { edge, padding, .. } => {
            let padding = padding * PIXELS_TO_A_POINT;
            let half = size * 0.65;
            let plate = Rect::from_xywh(left - padding, y - half, width + 2.0 * padding, 2.0 * half);
            let plate = tiny_skia::PathBuilder::from_rect(plate.expect("a plate has a size"));
            if let Edge::Line(color) | Edge::DrawnWithABrush(color) = edge {
                outline(picture, &plate, color, 2.0 * PIXELS_TO_A_POINT);
            }
            fill(picture, &plate, letters.around, Transform::identity());
        }
    }
    fill(picture, &words, letters.ink, Transform::identity());
}

fn paint(Rgb([r, g, b]): Rgb) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba(r, g, b, 1.0).expect("a colour goes from 0 to 1"));
    paint
}

fn fill(picture: &mut PixmapMut, path: &Path, color: Rgb, moved: Transform) {
    picture.fill_path(path, &paint(color), FillRule::Winding, moved, None);
}

fn outline(picture: &mut PixmapMut, path: &Path, color: Rgb, width: f32) {
    let stroke = Stroke { width, line_join: LineJoin::Round, ..Stroke::default() };
    picture.stroke_path(path, &paint(color), &stroke, Transform::identity(), None);
}
