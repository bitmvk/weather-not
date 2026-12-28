use super::camera::Camera;
use super::marks::{FROM_A_TOWN_TO_ITS_NAME, SHADOW_FALLS_BY, SIZE_OF_A_NAME, WEIGHT_OF_A_NAME, WIDTH_OF_AN_OUTLINE};
use super::names;
use crate::map::look::{Edge, Lettering, StandsOut};
use crate::map::webp::Picture;
use crate::map::world::{Canvas, View, world};
use crate::map::{Finish, Ground, Site, Style};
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
            let site = Site { canvas: canvas(), style, tiles: Vec::new(), finish: Finish::PictureWithOutlines };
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
    for town in names::spread(&camera, canvas, None).iter().flatten() {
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
    const HALF_THE_HEIGHT_OF_A_LETTER: f32 = 0.35;
    let size = SIZE_OF_A_NAME * letters.times_the_size * PIXELS_TO_A_POINT;
    let font = fonts::that_has_every_letter_of(name, letters.font);
    let typeface = Typeface::of(font, WEIGHT_OF_A_NAME.min(letters.heaviest));
    let (Some(words), width) = typeface.write(name, size, [0.0, y + size * HALF_THE_HEIGHT_OF_A_LETTER]) else {
        return;
    };
    let Some(left) = left_edge_of_a_name([x, y], [width, size], [picture.width(), picture.height()]) else { return };
    let words = words.transform(Transform::from_translate(left, 0.0)).expect("a name that fits the picture");
    match letters.stands_out {
        StandsOut::ByItsShadow => {
            let [right, down] = SHADOW_FALLS_BY.map(|v| v * PIXELS_TO_A_POINT);
            fill(picture, &words, letters.around, Transform::from_translate(right, down));
        }
        StandsOut::ByItsOutline => {
            let on_both_sides = 2.0 * WIDTH_OF_AN_OUTLINE * PIXELS_TO_A_POINT;
            outline(picture, &words, letters.around, on_both_sides);
        }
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

fn left_edge_of_a_name([x, y]: [f32; 2], [width, height]: [f32; 2], picture: [u32; 2]) -> Option<f32> {
    let away = FROM_A_TOWN_TO_ITS_NAME * PIXELS_TO_A_POINT;
    let [right_edge, bottom_edge] = picture.map(|v| v as f32);
    let left = x + away;
    let is_whole = left >= away && left + width + away <= right_edge && y >= height && y + height <= bottom_edge;
    is_whole.then_some(left)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_does_not_fit_beside_its_town_is_left_out() {
        let place = |x: f32, y: f32| left_edge_of_a_name([x, y], [100.0, 20.0], [400, 300]);
        assert_eq!(place(200.0, 150.0), Some(214.0));
        assert_eq!(place(350.0, 150.0), None);
        assert_eq!(place(200.0, 295.0), None);
        assert_eq!(place(-20.0, 150.0), None);
    }
}
