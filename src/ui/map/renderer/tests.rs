use super::*;
use crate::map::Lines;
use crate::map_choice::{DrawnLike, Surface};
use crate::ui::design::DESIGNS;
use crate::ui::palette::Rgb;
use crate::ui::tests::open_in_a_window;
use rune::Runtime;
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use std::sync::Arc;

const SCREEN: [u32; 2] = [360, 800];
const MIDDLE_OF_THE_ATLANTIC: [f64; 2] = [0.38, 0.38];

struct Window {
    gpu: Gpu,
    ui: Renderer,
    target: Offscreen,
    map: MapRenderer,
}

impl Window {
    fn new() -> Window {
        let features = MapRenderer::default().features();
        let gpu = Gpu::try_with_features(Gpu::instance(), None, features).expect("something that draws");
        let ui = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
        let [width, height] = SCREEN;
        let target = Offscreen::new(&gpu.device, width, height);
        Window { gpu, ui, target, map: MapRenderer::default() }
    }

    fn show(&mut self, rt: &mut Runtime<State>) -> Vec<[u8; 4]> {
        let passed = 1.0 / 60.0;
        rt.frame(passed);
        self.ui.attach_text(&mut rt.text.atlas);
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let mut frame = Frame {
            device: &self.gpu.device,
            queue: &self.gpu.queue,
            encoder: &mut encoder,
            target: &self.target.view,
            format: OFFSCREEN_FORMAT,
            size: (self.target.width, self.target.height),
            dt: passed,
            update_ms: 0.0,
            rt,
            ui: &mut self.ui,
        };
        self.map.render(&mut frame);
        self.target.copy(&mut encoder);
        self.ui.submit(&self.gpu.queue, encoder);
        self.target.read(&self.gpu.device).as_chunks::<4>().0.to_vec()
    }
}

fn open_a_map() -> Runtime<State> {
    open_in_a_window("classic", "map", SCREEN.map(|v| v as f32).into())
}

fn draw_like(rt: &mut Runtime<State>, surface: Surface, drawn_like: DrawnLike) {
    rt.update(|s, _| {
        (s.settings.map_surface, s.settings.map_drawn_like) = (surface, drawn_like);
        s.tend_map();
    });
}

fn pixels_that_differ(a: &[[u8; 4]], b: &[[u8; 4]]) -> usize {
    a.iter().zip(b).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8)).count()
}

fn colors_in(picture: &[[u8; 4]]) -> usize {
    picture.iter().collect::<std::collections::HashSet<_>>().len()
}

#[test]
fn every_map_is_drawn_and_follows_the_camera() {
    let (mut window, mut rt) = (Window::new(), open_a_map());
    let of_every_design = DESIGNS.iter().map(|design| (Surface::Drawing, DrawnLike::Always(design.id.into())));
    let others = [(Surface::Drawing, DrawnLike::Dark), (Surface::Street, DrawnLike::Dark)];
    for (surface, drawn_like) in of_every_design.chain(others) {
        draw_like(&mut rt, surface, drawn_like.clone());
        let before = window.show(&mut rt);
        assert!(colors_in(&before) > 100, "{surface:?} {drawn_like:?} is empty");
        assert_eq!(pixels_that_differ(&before, &window.show(&mut rt)), 0, "{drawn_like:?} moves by itself");
        rt.update(|s, tx| {
            s.map.camera.pan([40.0, -25.0]);
            s.tend_map();
            tx.live_only();
        });
        let after = window.show(&mut rt);
        assert!(pixels_that_differ(&before, &after) > after.len() / 20, "{surface:?} {drawn_like:?} stands still");
    }
}

#[test]
fn the_ground_lies_under_the_point_the_camera_shows_it_at() {
    let (mut window, mut rt) = (Window::new(), open_a_map());
    rt.update(|s, _| s.show_the_map_of_a_small_picture());
    draw_like(&mut rt, Surface::Drawing, DrawnLike::Dark);
    let style = rt.state.map_style();
    let mut color_at = |rt: &mut Runtime<State>, place: [f64; 2]| {
        rt.update(|s, _| {
            s.map.camera.jump(crate::map::world::View { center: place, ..s.map.camera.view });
            s.tend_map();
        });
        let picture = window.show(rt);
        let [x, y] = rt.state.map.camera.place_on_screen(place).map(|v| v as usize);
        picture[(y - 60) * SCREEN[0] as usize + x]
    };
    let is = |[r, g, b, _]: [u8; 4], color: Rgb| color.bytes().iter().zip([r, g, b]).all(|(a, b)| a.abs_diff(b) < 4);
    let middle_of_england = crate::map::world::world(-1.4, 52.4);
    assert!(is(color_at(&mut rt, MIDDLE_OF_THE_ATLANTIC), style.water()));
    assert!(is(color_at(&mut rt, middle_of_england), style.land()));
    let once_around_the_world = [MIDDLE_OF_THE_ATLANTIC[0] + 1.0, MIDDLE_OF_THE_ATLANTIC[1]];
    assert!(is(color_at(&mut rt, once_around_the_world), style.water()));
}

#[test]
fn weather_between_two_stops_of_the_forecast_is_mixed_for_every_frame() {
    const FRAMES_BEFORE_THE_NEXT_STOP: usize = 20;
    const OPEN_SEA_OF_THE_ATLANTIC: usize = (300 * SCREEN[0] + 20) as usize;
    let mut window = Window::new();
    for drawn_like in [DrawnLike::Always("pixel".into()), DrawnLike::Dark] {
        let mut rt = open_a_map();
        draw_like(&mut rt, Surface::Drawing, drawn_like.clone());
        rt.update(|s, tx| {
            let next_stop = s.map.times().after(s.now).next();
            s.map.time_unless_latest = next_stop;
            s.toggle_play(tx);
            let print = s.map.picture.shown.as_mut().expect("a map");
            assert!(print.stills.len() > 1, "the next stop is not painted ahead");
            for (still, brightness) in print.stills.iter_mut().zip([0, u8::MAX]) {
                let still = Arc::get_mut(still).expect("nobody else has it");
                let size = still.picture.size();
                let pixel = [brightness, brightness, brightness, u8::MAX];
                still.picture = Texels::new(size, pixel.repeat((size[0] * size[1]) as usize));
            }
        });
        for _ in 0..FRAMES_BEFORE_THE_NEXT_STOP {
            rt.update(|s, tx| _ = s.move_map(tx.clock(), tx));
            let [seen, ..] = window.show(&mut rt)[OPEN_SEA_OF_THE_ATLANTIC];
            let map = &rt.state.map;
            let weather = map.picture.shown.as_ref().and_then(|shown| shown.weather_at(map.head(rt.state.now)));
            let part = weather.expect("weather").part_of_the_next;
            assert!((f32::from(seen) - part * 255.0).abs() < 2.0, "{drawn_like:?}: {seen} at {part}");
        }
    }
}

#[test]
fn the_wind_is_drawn_while_it_blows() {
    let (mut window, mut rt) = (Window::new(), open_a_map());
    let calm = window.show(&mut rt);
    rt.update(|s, _| {
        while s.settings.map_layers.over(s.map.kind.topic()).lines != Lines::Moving {
            s.switch_layer(crate::map::Layer::Wind);
        }
        s.tend_map();
    });
    let mut last = calm.clone();
    for _ in 0..40 {
        rt.update(|s, tx| _ = s.move_map(tx.clock(), tx));
        last = window.show(&mut rt);
    }
    assert!(pixels_that_differ(&calm, &last) > 5_000, "{}", pixels_that_differ(&calm, &last));
}

#[test]
fn prints_leave_the_memory_of_the_screen_with_the_map() {
    let (mut window, mut rt) = (Window::new(), open_a_map());
    window.show(&mut rt);
    let kept = |window: &Window| window.map.engine.as_ref().expect("a map was drawn").squares.len();
    let on_the_screen = kept(&window);
    assert!(on_the_screen > 10 && window.map.draws_own());
    rt.update(|s, _| {
        s.map.camera.jump(crate::map::world::View { center: [0.9, 0.6], zoom: 40_000.0 });
        s.tend_map();
    });
    (0..3).for_each(|_| _ = window.show(&mut rt));
    assert!(kept(&window) < 3 * on_the_screen, "{} of {on_the_screen}", kept(&window));
    rt.update(|s, _| s.pages.clear());
    window.show(&mut rt);
    assert!(kept(&window) == 0 && !window.map.draws_own());
}
