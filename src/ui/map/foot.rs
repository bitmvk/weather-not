use super::page::{GAP, height_for_a_thumb, pill, round_button};
use super::theme;
use super::{Panel, storms, tape};
use crate::appearance::LightOrDark;
use crate::map::{Kind, Layer, Lines, Style, Topic};
use crate::map_choice::{DrawnLike, Surface as MapSurface};
use crate::net::Error;
use crate::ui::app::State;
use crate::ui::palette::{WHITE, rgb};
use crate::ui::parts::{FeltPress, Icon, Slides, print};
use crate::ui::theme::{AS_DESIGNED, ChoicesInARow, SizeAndWeight, Surface, Theme};
use rune::{Color, Edge, El, col, el, row};

const PADDING: f32 = 6.0;
const HEIGHT_OF_A_TILE: f32 = 44.0;
const HEIGHT_OF_A_WORD: f32 = 30.0;
const PADDING_OF_A_BAR: f32 = 3.0;
const BETWEEN_TILES: f32 = 4.0;
const STILL_WIND: &str = "Still wind";
const MOVING_WIND: &str = "Moving wind";
const NAME_OF_A_TOPIC: SizeAndWeight = (15.0, 750.0);
const NAME_OF_A_TYPE: SizeAndWeight = (13.5, 550.0);
const FROM_THE_SIDES_OF_THE_BUTTON: f32 = 14.0;
const GAP_IN_THE_BUTTON: f32 = 7.0;
const ICON_OF_THE_TOPIC: f32 = 18.0;
const ARROW: f32 = 14.0;

pub fn with_letters_that_fit(t: Theme, width: f32) -> Theme {
    let t = t.where_letters_cannot_wrap();
    if t.times_the_letters <= AS_DESIGNED {
        return t;
    }
    let as_designed = t.with_letters_up_to(AS_DESIGNED);
    let widest = |names: Vec<f32>| names.into_iter().fold(1.0, f32::max);
    let name_in_a_tile = |name| as_designed.width_of(name, size_of_a_name_in_a_tile(&t), 700.0);
    let widest_in_a_tile =
        widest(Layer::WEATHER.map(Layer::name).into_iter().chain([MOVING_WIND]).map(name_in_a_tile).collect());
    let width_of = |words, (size, weight): SizeAndWeight| as_designed.width_of(words, size, weight);
    let name_on_the_button = |topic: Topic| {
        let types = topic.types().iter().filter_map(|kind| kind.type_name());
        width_of(topic.name(), NAME_OF_A_TOPIC) + widest(types.map(|name| width_of(name, NAME_OF_A_TYPE)).collect())
    };
    let widest_on_the_button = widest(Topic::ALL.map(name_on_the_button).into());
    let icons = ARROW + 3.0 * GAP_IN_THE_BUTTON + if has_room_for_the_icon(width) { ICON_OF_THE_TOPIC } else { 0.0 };
    let beside_the_button = height_for_a_thumb(&t) + tape::WIDTH + 2.0 * GAP;
    let room_on_the_button = width - beside_the_button - 2.0 * FROM_THE_SIDES_OF_THE_BUTTON - icons;
    let times_that_fit = (width_of_a_tile(width - 2.0 * PADDING, Layer::WEATHER.len()) / widest_in_a_tile)
        .min(room_on_the_button / widest_on_the_button);
    t.with_letters_up_to(times_that_fit.max(AS_DESIGNED))
}

fn has_room_for_the_icon(width: f32) -> bool {
    width > 330.0
}

fn size_of_a_name_in_a_tile(t: &Theme) -> f32 {
    t.least_letters.max(10.5)
}

fn width_of_a_tile(width: f32, count: usize) -> f32 {
    (width - BETWEEN_TILES * (count as f32 - 1.0)) / count as f32
}

pub fn view(s: &State, t: &Theme, width: f32) -> El {
    let is_open = s.map.open == Some(Panel::Sheet);
    let beside_the_tape = width - tape::WIDTH - GAP;
    let card = match &s.map.open {
        Some(Panel::Storm { is_card_on_top: false, .. }) => {
            storms::card(s, t, beside_the_tape - tape::WIDTH_OF_STORM_WINDS)
        }
        Some(Panel::AllStorms) => Some(storms::list(s, t, None, beside_the_tape)),
        Some(Panel::StormsUnderAFinger(only)) => Some(storms::list(s, t, Some(only), beside_the_tape)),
        _ => None,
    };
    let sheet = || t.panel("sheet").w(width).slides(Edge::Bottom).child(sheet(s, t, width - 2.0 * PADDING));
    let room_for_the_storm_button = storms::has_button(s).then(|| el().h(height_for_a_thumb(t)));
    col()
        .key("foot")
        .items_start()
        .gap(GAP)
        .children(s.map.failed.as_ref().map(|error| failed(t, error)))
        .children(card.map(|card| card.slides(Edge::Bottom)))
        .children(credit(s.map_style(), s.map.camera.base.zoom))
        .children(is_open.then(sheet))
        .children(room_for_the_storm_button)
        .child(buttons(s, t, width, is_open))
}

fn failed(t: &Theme, error: &Error) -> El {
    let why = match error {
        Error::NotCovered => "It is not on the server.",
        Error::Offline(why) | Error::Bad(why) => why,
    };
    t.panel("failed")
        .max_w(230.0 * t.times_the_letters.max(1.0))
        .px(13.0)
        .py(10.0)
        .gap(2.0)
        .role("button")
        .press_scale(0.96)
        .tap(|s, _| s.retry_map())
        .child(t.print("No answer. Try again", 13.5, 700.0, t.ink))
        .child(t.print(why, 11.0, 400.0, t.soft_ink(0.8)).wrap().w_full())
}

fn credit(style: Style, zoom: f64) -> Option<El> {
    let words = style.source_of_tiles(zoom)?.credit_owed_on_the_map();
    let (ink, around) = if style.is_light() { (rgb(0x17263A), WHITE) } else { (WHITE, rgb(0x0B1420)) };
    let words = print(words, 9.5, 500.0, ink.alpha(0.9));
    Some(el().px(5.0).py(1.0).radius(5.0).fill(around.alpha(0.55)).child(words))
}

fn buttons(s: &State, t: &Theme, width: f32, is_open: bool) -> El {
    let kind = s.map.kind;
    let icon = has_room_for_the_icon(width).then(|| topic_icon(kind.topic()).draw(ICON_OF_THE_TOPIC, t.ink));
    let content = row().px(FROM_THE_SIDES_OF_THE_BUTTON).gap(GAP_IN_THE_BUTTON);
    let what_is_on = pill(t, "Maps and layers", content, height_for_a_thumb(t))
        .label("Maps and layers")
        .expanded(is_open)
        .press_scale(0.95)
        .tap(|s, _| s.toggle_panel(Panel::Sheet))
        .children(icon)
        .child(t.print(kind.topic().name(), NAME_OF_A_TOPIC.0, NAME_OF_A_TOPIC.1, t.ink))
        .children(kind.type_name().map(|name| t.print(name, NAME_OF_A_TYPE.0, NAME_OF_A_TYPE.1, t.soft_ink(0.8))))
        .child(if is_open { Icon::Down } else { Icon::Up }.draw(ARROW, t.soft_ink(0.8)));
    let back = t.navigation_bar_on_every_main_page.is_none().then(|| {
        round_button(t, Icon::Back, "Back", |s, _| {
            s.back();
        })
    });
    row().key("buttons").gap(GAP).children(back).child(what_is_on)
}

fn sheet(s: &State, t: &Theme, width: f32) -> El {
    let kind = s.map.kind;
    let tiles = |layers: &[Layer]| {
        let width = width_of_a_tile(width, layers.len());
        row().gap(BETWEEN_TILES).children(layers.iter().map(|&layer| switch(s, t, layer, width)))
    };
    let grounds = MapSurface::ALL.into_iter().enumerate().map(|(i, surface)| {
        let is_picked = surface == s.settings.map_surface;
        let (icon, name) = (icon_of_a_surface(surface, s), theme::name_of(surface, s));
        let word = Word { icon, name, is_picked, place: [i, MapSurface::ALL.len()] };
        word.beside_its_icon(t).pick(move |s, _| s.show_the_map_on(surface))
    });
    let types = kind.topic().types().iter().enumerate().map(|(i, &other)| {
        let name = other.type_name().expect("types have names");
        let word =
            Word { icon: type_icon(other), name, is_picked: other == kind, place: [i, kind.topic().types().len()] };
        word.beside_its_icon(t).pick(move |s, tx| s.pick_kind(other, tx))
    });
    let topics = Topic::ALL.into_iter().enumerate().map(|(i, topic)| {
        let is_picked = topic == kind.topic();
        let word = Word { icon: topic_icon(topic), name: topic.name(), is_picked, place: [i, Topic::ALL.len()] };
        word.under_its_icon(t).pick(move |s, tx| s.pick_topic(topic, tx))
    });
    let lights = LightOrDark::ALL.into_iter().enumerate().map(|(i, one)| {
        let is_picked = one == s.settings.light_or_dark;
        let word =
            Word { icon: icon_of_the_light(one), name: one.name(), is_picked, place: [i, LightOrDark::ALL.len()] };
        word.beside_its_icon(t).pick(move |s, _| s.set_light_or_dark(one))
    });
    let bar_of_words = |name: &str, words: Vec<El>| {
        let height = height_of_a_word(t);
        bar(t, name, height, t.half_of_its_height(height / 2.0 + PADDING_OF_A_BAR), words)
    };
    let bar_of_types = bar_of_words("Type", types.collect());
    col()
        .w_full()
        .px(PADDING)
        .py(PADDING)
        .gap(GAP)
        .child(col().gap(BETWEEN_TILES).child(tiles(&Layer::WEATHER)).child(tiles(&Layer::MARKS)))
        .child(bar_of_words("Light or dark", lights.collect()))
        .child(bar_of_words("Ground", grounds.collect()))
        .children((!kind.topic().types().is_empty()).then_some(bar_of_types))
        .child(bar(t, "Map", height_of_a_tile(t), t.corner(15.0), topics.collect()))
}

fn height_of_a_tile(t: &Theme) -> f32 {
    t.tall_enough(t.with_room_for(12.5, HEIGHT_OF_A_TILE))
}

fn height_of_a_word(t: &Theme) -> f32 {
    t.tall_enough(t.with_room_for(12.5, HEIGHT_OF_A_WORD))
}

fn bar(t: &Theme, name: &str, height_of_a_word: f32, radius: f32, words: Vec<El>) -> El {
    let bar = row().key(name.to_owned()).w_full().items_center();
    match t.choices_in_a_row {
        ChoicesInARow::InATrough { corner_of_a_choice } => {
            let radius = corner_of_a_choice.map_or(radius, |corner| t.corner(corner + PADDING_OF_A_BAR));
            let height = height_of_a_word + 2.0 * PADDING_OF_A_BAR;
            let bar = bar.h(height).px(PADDING_OF_A_BAR).radius(radius);
            t.painted(bar, name, Surface::filled(t.track())).children(words)
        }
        ChoicesInARow::Apart { gap, .. } => bar.gap(gap).children(words),
    }
}

struct Word<'a> {
    icon: Icon,
    name: &'a str,
    is_picked: bool,
    place: [usize; 2],
}

impl Word<'_> {
    fn beside_its_icon(self, t: &Theme) -> El {
        let height = height_of_a_word(t);
        self.fill(t, row().h(height).gap(5.0).radius(t.half_of_its_height(height / 2.0)), height, 15.0)
    }

    fn under_its_icon(self, t: &Theme) -> El {
        let height = height_of_a_tile(t);
        self.fill(t, col().h(height).gap(1.0).radius(t.corner(12.0)), height, 19.0)
    }

    fn fill(self, t: &Theme, word: El, height: f32, size_of_the_icon: f32) -> El {
        let Word { icon, name, is_picked, place: [i, count] } = self;
        let (fill, ink) =
            if is_picked { (t.picked.into(), t.ink_on_picked_over_the_map()) } else { (t.ink.alpha(0.0), t.ink) };
        let painted = |word: El, fill: Color| t.painted(word, name, Surface::filled(fill));
        let word = match t.choices_in_a_row {
            ChoicesInARow::InATrough { corner_of_a_choice: Some(corner) } => painted(word.radius(corner), fill),
            ChoicesInARow::InATrough { corner_of_a_choice: None } => painted(word, fill),
            ChoicesInARow::Apart { corner_inside, .. } => {
                let corner = |is_at_an_end: bool| if is_picked || is_at_an_end { height / 2.0 } else { corner_inside };
                let (left, right) = (corner(i == 0), corner(i + 1 == count));
                let fill = if is_picked { fill } else { t.tint(0.07) };
                painted(word.corners([left, right, right, left]), fill)
            }
        };
        word.key(name.to_owned())
            .grow(1.0)
            .items_center()
            .justify_center()
            .role("radio")
            .label(name.to_owned())
            .checked(is_picked)
            .press_scale(0.95)
            .child(icon.draw(size_of_the_icon, ink))
            .child(t.print(name, 12.5, 650.0, ink))
    }
}

fn switch(s: &State, t: &Theme, layer: Layer, width: f32) -> El {
    let (layers, topic) = (s.settings.map_layers, s.map.kind.topic());
    let lines = layers.over(topic).lines;
    let is_on = layers.has(layer, topic);
    let waits_for_a_closer_look = is_on && layer == Layer::CityTemps && !s.map.has_room_for_city_temps();
    let name = match (layer, lines) {
        (Layer::Wind, Lines::Still) => STILL_WIND,
        (Layer::Wind, Lines::Moving) => MOVING_WIND,
        _ if waits_for_a_closer_look => "Zoom in",
        _ => layer.name(),
    };
    let ink = if is_on && !waits_for_a_closer_look { t.ink_on_a_layer() } else { t.soft_ink(0.65) };
    let dot = |is_lit: bool| {
        let color = if is_lit { t.ink.into() } else { t.soft_ink(0.3) };
        el().size(5.0, 5.0).radius(2.5).fill(color)
    };
    let disc = || el().size(11.0, 11.0).radius(5.5).center().fill(t.ink.into());
    let mark = match layer {
        Layer::Wind => Some(row().gap(3.0).child(dot(lines != Lines::Off)).child(dot(lines == Lines::Moving))),
        _ => is_on.then(|| disc().child(Icon::Check.draw(8.0, t.panel_over_the_map))),
    };
    let tile = col()
        .key(format!("switch {}", layer.name()))
        .size(width, height_of_a_tile(t))
        .items_center()
        .justify_center()
        .gap(2.0)
        .radius(t.corner(10.0));
    let ground = if is_on { t.layer_that_is_on() } else { t.ink.alpha(0.05) };
    t.painted(tile, layer.name(), Surface::filled(ground))
        .role("switch")
        .label(name)
        .checked(is_on)
        .press_scale(0.94)
        .pick(move |s, _| s.switch_layer(layer))
        .child(layer_icon(layer).draw(18.0, ink))
        .child(t.print(name, size_of_a_name_in_a_tile(t), if is_on { 700.0 } else { 550.0 }, ink))
        .children(mark.map(|mark| mark.pin(None, Some(5.0), Some(6.0), None)))
}

fn layer_icon(layer: Layer) -> Icon {
    match layer {
        Layer::Clouds => Icon::Cloud,
        Layer::Wind => Icon::Wind,
        Layer::Tropical => Icon::Storm,
        Layer::CityTemps => Icon::Heat,
        Layer::Labels => Icon::Label,
        Layer::Night => Icon::Night,
        Layer::Grid => Icon::Grid,
    }
}

fn topic_icon(topic: Topic) -> Icon {
    match topic {
        Topic::Rain => Icon::Rain,
        Topic::Temperature => Icon::Heat,
        Topic::Wind => Icon::Wind,
        Topic::Humidity => Icon::Drop,
    }
}

fn type_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Rain | Kind::Temperature | Kind::Wind => topic_icon(kind.topic()),
        Kind::FeelsLike => Icon::Person,
        Kind::Gusts => Icon::Gusts,
        Kind::Humidity => Icon::Percent,
        Kind::DewPoint => Icon::Dew,
    }
}

fn icon_of_the_light(light: LightOrDark) -> Icon {
    match light {
        LightOrDark::LikeThePhone => Icon::Phone,
        LightOrDark::Light => Icon::Sunny,
        LightOrDark::Dark => Icon::Night,
    }
}

fn icon_of_a_surface(surface: MapSurface, s: &State) -> Icon {
    match surface {
        MapSurface::Drawing if s.settings.map_drawn_like == DrawnLike::Dark => Icon::Dark,
        MapSurface::Drawing => Icon::Globe,
        MapSurface::Street => Icon::Map,
        MapSurface::Satellite => Icon::Satellite,
    }
}
