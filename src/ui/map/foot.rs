use super::page::{GAP, height_for_a_thumb, pill, round_button};
use super::{Panel, storms, tape};
use crate::map::{Kind, Layer, Lines, Style, Topic};
use crate::net::Error;
use crate::ui::app::State;
use crate::ui::palette::{WHITE, rgb};
use crate::ui::parts::{FeltPress, Icon, Slides, print};
use crate::ui::theme::{ChoicesInARow, Theme};
use rune::{Edge, El, col, el, row};

const PADDING: f32 = 6.0;
const HEIGHT_OF_A_TILE: f32 = 44.0;
const HEIGHT_OF_A_WORD: f32 = 30.0;
const PADDING_OF_A_BAR: f32 = 3.0;

pub fn view(s: &State, width: f32) -> El {
    let t = &s.theme();
    let is_open = s.map.open == Some(Panel::Sheet);
    let beside_the_tape = width - tape::WIDTH - GAP;
    let card = match &s.map.open {
        Some(Panel::Storm { is_card_on_top: false, .. }) => {
            storms::card(s, beside_the_tape - tape::WIDTH_OF_STORM_WINDS)
        }
        Some(Panel::AllStorms) => Some(storms::list(s, None, beside_the_tape)),
        Some(Panel::StormsUnderAFinger(only)) => Some(storms::list(s, Some(only), beside_the_tape)),
        _ => None,
    };
    let sheet = || t.panel().key("sheet").w(width).slides(Edge::Bottom).child(sheet(s, t, width - 2.0 * PADDING));
    let room_for_the_storm_button = storms::has_button(s).then(|| el().h(height_for_a_thumb(t)));
    col()
        .key("foot")
        .items_start()
        .gap(GAP)
        .children(s.map.failed.as_ref().map(|error| failed(t, error)))
        .children(card.map(|card| card.slides(Edge::Bottom)))
        .children(s.settings.map_style.credit_owed_on_the_map().map(|words| credit(s.settings.map_style, words)))
        .children(is_open.then(sheet))
        .children(room_for_the_storm_button)
        .child(buttons(s, t, width, is_open))
}

fn failed(t: &Theme, error: &Error) -> El {
    let why = match error {
        Error::NotCovered => "It is not on the server.",
        Error::Offline(why) | Error::Bad(why) => why,
    };
    t.panel()
        .key("failed")
        .max_w(230.0)
        .px(13.0)
        .py(10.0)
        .gap(2.0)
        .role("button")
        .press_scale(0.96)
        .tap(|s, _| s.retry_map())
        .child(t.print("No answer. Try again", 13.5, 700.0, t.ink))
        .child(t.print(why, 11.0, 400.0, t.soft_ink(0.8)).wrap().w_full())
}

fn credit(style: Style, words: &str) -> El {
    let (ink, around) = if style.is_light() { (rgb(0x17263A), WHITE) } else { (WHITE, rgb(0x0B1420)) };
    let words = print(words, 9.5, 500.0, ink.alpha(0.9));
    el().px(5.0).py(1.0).radius(5.0).fill(around.alpha(0.55)).child(words)
}

fn buttons(s: &State, t: &Theme, width: f32, is_open: bool) -> El {
    let kind = s.map.kind;
    let icon = (width > 330.0).then(|| topic_icon(kind.topic()).draw(18.0, t.ink));
    let what_is_on = pill(t, row().px(14.0).gap(7.0), height_for_a_thumb(t))
        .key("Maps and layers")
        .label("Maps and layers")
        .expanded(is_open)
        .press_scale(0.95)
        .tap(|s, _| s.toggle_panel(Panel::Sheet))
        .children(icon)
        .child(t.print(kind.topic().name(), 15.0, 750.0, t.ink))
        .children(kind.type_name().map(|name| t.print(name, 13.5, 550.0, t.soft_ink(0.8))))
        .child(if is_open { Icon::Down } else { Icon::Up }.draw(14.0, t.soft_ink(0.8)));
    let back = t.navigation_bar_on_every_main_page.is_none().then(|| {
        round_button(t, Icon::Back, "Back", |s, _| {
            s.back();
        })
    });
    row().key("buttons").gap(GAP).children(back).child(what_is_on)
}

fn sheet(s: &State, t: &Theme, width: f32) -> El {
    const BETWEEN_TILES: f32 = 4.0;
    let kind = s.map.kind;
    let tiles = |layers: &[Layer]| {
        let count = layers.len() as f32;
        let width = (width - BETWEEN_TILES * (count - 1.0)) / count;
        row().gap(BETWEEN_TILES).children(layers.iter().map(|&layer| switch(s, t, layer, width)))
    };
    let grounds = Style::ALL.into_iter().enumerate().map(|(i, style)| {
        let is_picked = style == s.settings.map_style;
        let word = Word { icon: style_icon(style), name: style.name(), is_picked, place: [i, Style::ALL.len()] };
        word.beside_its_icon(t).pick(move |s, _| s.pick_style(style))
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
        .child(bar_of_words("Ground", grounds.collect()))
        .children((!kind.topic().types().is_empty()).then_some(bar_of_types))
        .child(bar(t, "Map", t.tall_enough(HEIGHT_OF_A_TILE), t.corner(15.0), topics.collect()))
}

fn height_of_a_word(t: &Theme) -> f32 {
    t.tall_enough(HEIGHT_OF_A_WORD)
}

fn bar(t: &Theme, name: &str, height_of_a_word: f32, radius: f32, words: Vec<El>) -> El {
    let bar = row().key(name.to_owned()).w_full().items_center();
    match t.choices_in_a_row {
        ChoicesInARow::InATrough { corner_of_a_choice } => {
            let radius = corner_of_a_choice.map_or(radius, |corner| t.corner(corner + PADDING_OF_A_BAR));
            let height = height_of_a_word + 2.0 * PADDING_OF_A_BAR;
            bar.h(height).px(PADDING_OF_A_BAR).radius(radius).fill(t.track()).children(words)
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
        let height = t.tall_enough(HEIGHT_OF_A_TILE);
        self.fill(t, col().h(height).gap(1.0).radius(t.corner(12.0)), height, 19.0)
    }

    fn fill(self, t: &Theme, word: El, height: f32, size_of_the_icon: f32) -> El {
        let Word { icon, name, is_picked, place: [i, count] } = self;
        let (fill, ink) =
            if is_picked { (t.picked.into(), t.ink_on_picked_over_the_map()) } else { (t.ink.alpha(0.0), t.ink) };
        let word = match t.choices_in_a_row {
            ChoicesInARow::InATrough { corner_of_a_choice: Some(corner) } => word.radius(corner).fill(fill),
            ChoicesInARow::InATrough { corner_of_a_choice: None } => word.fill(fill),
            ChoicesInARow::Apart { corner_inside, .. } => {
                let corner = |is_at_an_end: bool| if is_picked || is_at_an_end { height / 2.0 } else { corner_inside };
                let (left, right) = (corner(i == 0), corner(i + 1 == count));
                let fill = if is_picked { fill } else { t.tint(0.07) };
                word.corners([left, right, right, left]).fill(fill)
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
        (Layer::Wind, Lines::Still) => "Still wind",
        (Layer::Wind, Lines::Moving) => "Moving wind",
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
    col()
        .key(format!("switch {}", layer.name()))
        .size(width, t.tall_enough(HEIGHT_OF_A_TILE))
        .items_center()
        .justify_center()
        .gap(2.0)
        .radius(t.corner(10.0))
        .fill(if is_on { t.layer_that_is_on() } else { t.ink.alpha(0.05) })
        .role("switch")
        .label(name)
        .checked(is_on)
        .press_scale(0.94)
        .pick(move |s, _| s.switch_layer(layer))
        .child(layer_icon(layer).draw(18.0, ink))
        .child(t.print(name, t.least_letters.max(10.5), if is_on { 700.0 } else { 550.0 }, ink))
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

fn style_icon(style: Style) -> Icon {
    match style {
        Style::Night => Icon::Dark,
        Style::Street => Icon::Map,
        Style::Satellite => Icon::Satellite,
    }
}
