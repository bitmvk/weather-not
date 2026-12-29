use super::*;
use crate::map::Lines;
use crate::map_choice::{DrawnLike, Surface};
use crate::ui::design::DESIGNS;
use crate::ui::map::camera::Camera;
use crate::ui::palette::Rgb;
use crate::ui::tests::open_in_a_window;
use rune::Runtime;
use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use std::sync::Arc;

const SCREEN: [u32; 2] = [360, 800];
const SECONDS_OF_A_FRAME: f64 = 1.0 / 60.0;
const MIDDLE_OF_THE_ATLANTIC: [f64; 2] = [0.38, 0.38];

struct Window {
    gpu: Gpu,
    ui: Renderer,
    target: Offscreen,
    map: MapRenderer,
}

impl Window {
    fn new() -> Window {
        Window::of_a_phone_with(1)
    }

    fn of_a_phone_with(pixels_to_a_point: u32) -> Window {
        let features = MapRenderer::default().features();
        let gpu = Gpu::try_with_features(Gpu::instance(), None, features).expect("something that draws");
        let ui = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
        let [width, height] = SCREEN.map(|side| side * pixels_to_a_point);
        let target = Offscreen::new(&gpu.device, width, height);
        Window { gpu, ui, target, map: MapRenderer::default() }
    }

    fn show(&mut self, rt: &mut Runtime<State>) -> Vec<[u8; 4]> {
        rt.frame(SECONDS_OF_A_FRAME);
        self.ui.attach_text(&mut rt.text.atlas);
        self.draw(rt, |map, frame| map.render(frame))
    }

    fn show_the_ground_alone(&mut self, rt: &mut Runtime<State>) -> Vec<[u8; 4]> {
        rt.frame(SECONDS_OF_A_FRAME);
        let pixels = [self.target.width, self.target.height].map(|side| side as f32);
        let pixels_to_a_point = pixels[0] / rt.state.map.camera.size[0];
        self.draw(rt, |map, frame| {
            let sight = Sight::of(&frame.rt.state.map, frame.rt.state.now, pixels_to_a_point).expect("a map");
            let engine = map.engine.get_or_insert_with(|| Engine::new(frame.device_key(), frame.device));
            let ready = engine.get_ready(frame, &sight, pixels_to_a_point);
            let ops = Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store };
            let target = RenderPassColorAttachment { view: frame.target, depth_slice: None, resolve_target: None, ops };
            let mut pass = frame
                .encoder
                .begin_render_pass(&RenderPassDescriptor { color_attachments: &[Some(target)], ..Default::default() });
            ready.draw_the_ground(&mut pass, Slot { corner: [0.0; 2], size_of_the_target: pixels, pixels_to_a_point });
        })
    }

    fn draw(
        &mut self,
        rt: &mut Runtime<State>,
        draw: impl FnOnce(&mut MapRenderer, &mut Frame<'_, State>),
    ) -> Vec<[u8; 4]> {
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let mut frame = Frame {
            device: &self.gpu.device,
            queue: &self.gpu.queue,
            encoder: &mut encoder,
            target: &self.target.view,
            format: OFFSCREEN_FORMAT,
            size: (self.target.width, self.target.height),
            dt: SECONDS_OF_A_FRAME,
            update_ms: 0.0,
            rt,
            ui: &mut self.ui,
        };
        draw(&mut self.map, &mut frame);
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

struct Cells {
    of: &'static str,
    size: [f64; 2],
}

const DESIGNS_THAT_DRAW_BORDERS_IN_CELLS: [Cells; 3] = [
    Cells { of: "pixel", size: [2.197_265_625; 2] },
    Cells { of: "split-flap", size: [7.0, 4.0] },
    Cells { of: "teletext", size: [4.5, 5.0] },
];

impl Cells {
    fn middles_on(&self, camera: &Camera) -> Vec<[f64; 2]> {
        const POINTS_FROM_THE_EDGES: f64 = 60.0;
        let around_the_world = Camera::HOME_ZOOM * (camera.view.zoom / Camera::HOME_ZOOM).log2().floor().exp2();
        let part_of_the_world = self.size.map(|side| side / around_the_world);
        let reach = camera.size.map(|side| (f64::from(side) / 2.0 - POINTS_FROM_THE_EDGES) / camera.view.zoom);
        let along = |axis: usize| {
            let [from, to] = [-1.0, 1.0].map(|way| camera.view.center[axis] + way * reach[axis]);
            let middle = move |i: i64| (i as f64 + 0.5) * part_of_the_world[axis];
            ((from / part_of_the_world[axis]) as i64..(to / part_of_the_world[axis]) as i64).map(middle)
        };
        along(1).flat_map(|y| along(0).map(move |x| [x, y])).collect()
    }
}

type Step = fn(&mut Camera);

fn ground_at(picture: &[[u8; 4]], [x, y]: [f32; 2], pixels_to_a_point: u32) -> [u8; 4] {
    let [x, y] = [x, y].map(|v| (v * pixels_to_a_point as f32) as usize);
    picture[y * (SCREEN[0] * pixels_to_a_point) as usize + x]
}

fn are_far_apart(a: [u8; 4], b: [u8; 4]) -> bool {
    (0..3).any(|i| a[i].abs_diff(b[i]) > 40)
}

#[test]
fn borders_and_coasts_do_not_flicker_while_the_map_is_panned_and_zoomed() {
    const NEPAL_AND_ITS_NEIGHBOURS: [f64; 2] = [85.0, 27.0];
    const STEPS: usize = 24;
    const PIXELS_TO_A_POINT: u32 = 3;
    const CELLS_FOR_EACH_THAT_MAY_BLINK: usize = 1000;
    const STEPS_OF_A_FINGER: [Step; 2] =
        [|camera| camera.pan([0.23, -0.17]), |camera| camera.zoom(0.993, [180.0, 400.0])];
    let [lon, lat] = NEPAL_AND_ITS_NEIGHBOURS;
    let view = crate::map::world::View { center: crate::map::world::world(lon, lat), zoom: Camera::HOME_ZOOM * 1.25 };
    let mut window = Window::of_a_phone_with(PIXELS_TO_A_POINT);
    for cells in DESIGNS_THAT_DRAW_BORDERS_IN_CELLS {
        let mut rt = open_a_map();
        rt.update(|s, _| s.show_the_map_of_a_small_picture());
        draw_like(&mut rt, Surface::Drawing, DrawnLike::Always(cells.of.into()));
        for step in STEPS_OF_A_FINGER {
            rt.update(|s, _| {
                s.map.camera.jump(view);
                s.tend_map();
            });
            let middles = cells.middles_on(&rt.state.map.camera);
            let mut colors_after_a_step = || -> Vec<[u8; 4]> {
                rt.update(|s, tx| {
                    step(&mut s.map.camera);
                    s.tend_map();
                    tx.live_only();
                });
                let picture = window.show_the_ground_alone(&mut rt);
                let camera = &rt.state.map.camera;
                let color = |&middle: &[f64; 2]| ground_at(&picture, camera.place_on_screen(middle), PIXELS_TO_A_POINT);
                middles.iter().map(color).collect()
            };
            let frames: Vec<_> = (0..STEPS).map(|_| colors_after_a_step()).collect();
            let blinks = |cell: usize| {
                frames.windows(3).any(|three| {
                    let [before, now, after] = [0, 1, 2].map(|i| three[i][cell]);
                    are_far_apart(before, now) && !are_far_apart(before, after)
                })
            };
            let blinking = (0..middles.len()).filter(|&cell| blinks(cell)).count();
            let all = middles.len();
            assert!(blinking * CELLS_FOR_EACH_THAT_MAY_BLINK <= all, "{}: {blinking} of {all} blink", cells.of);
        }
    }
}

#[test]
fn squares_of_the_next_zoom_change_nothing_until_they_appear_and_then_dots_hardly_flip_back() {
    const PIXELS_TO_A_POINT: u32 = 3;
    const MOST_THAT_DIFFER_BY_ROUNDING: usize = 300;
    const MOST_FLIPS_FOR_EACH_PIXEL_THAT_ENDS_UP_DIFFERENT: usize = 4;
    const QUARTER_DOUBLINGS_FROM_HOME_BETWEEN_TWO_ZOOMS_THAT_ARE_DRAWN: f64 = 1.5;
    let mut window = Window::of_a_phone_with(PIXELS_TO_A_POINT);
    let between = Camera::HOME_ZOOM * (QUARTER_DOUBLINGS_FROM_HOME_BETWEEN_TWO_ZOOMS_THAT_ARE_DRAWN / 4.0).exp2();
    let over_the_himalaya = |zoom: f64| crate::map::world::View { center: crate::map::world::world(85.0, 27.0), zoom };
    let count = |a: &[[u8; 4]], b: &[[u8; 4]]| a.iter().zip(b).filter(|(a, b)| are_far_apart(**a, **b)).count();
    for design in ["pixel", "classic", "ink"] {
        let mut rt = open_a_map();
        rt.update(|s, _| s.show_the_map_of_a_small_picture());
        draw_like(&mut rt, Surface::Drawing, DrawnLike::Always(design.into()));
        rt.update(|s, _| {
            s.map.camera.jump(over_the_himalaya(between * 0.99999));
            s.tend_map();
            s.map.picture.board.appear(1.0);
            s.map.camera.jump(over_the_himalaya(between * 1.00001));
        });
        let before = window.show_the_ground_alone(&mut rt);
        rt.update(|s, tx| {
            s.tend_map();
            assert!(s.map.picture.board.is_appearing());
            tx.live_only();
        });
        let put_up = window.show_the_ground_alone(&mut rt);
        let changed = count(&before, &put_up);
        assert!(changed <= MOST_THAT_DIFFER_BY_ROUNDING, "{design}: {changed} change before anything appears");
        let (mut last, mut flips) = (put_up, 0);
        while rt.state.map.picture.board.is_appearing() {
            rt.update(|s, tx| {
                s.map.picture.board.appear(0.034);
                tx.live_only();
            });
            let now = window.show_the_ground_alone(&mut rt);
            flips += count(&last, &now);
            last = now;
        }
        let in_all = count(&before, &last);
        assert!(in_all > 0, "{design}: the next zoom looks the same");
        assert!(flips <= MOST_FLIPS_FOR_EACH_PIXEL_THAT_ENDS_UP_DIFFERENT * in_all, "{design}: {flips} for {in_all}");
    }
}
