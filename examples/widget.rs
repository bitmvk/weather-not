use std::rc::Rc;
use std::time::Instant;
use weather_not::barry::Level;
use weather_not::widget::{Choice, Fact, Kind, Painter, Picture, PictureSize, Spot, Widget, sample};

const USAGE: &str = "cargo run --example widget -- <folder> [kind] [scene] [width] [height] [sky|clear|light] \
    [name of a chosen place|here] [design] [dark] [fact], each of which can be all, or: -- previews <folder>";
const ALL: &str = "all";
const PIXELS_PER_POINT: f32 = 2.0;
const SCENES: [&str; 10] =
    ["rain", "rain-fired", "hot", "mild", "snow", "week", "print", "warning", "loading", "material-bare"];

struct Wish {
    folder: String,
    kind: Option<String>,
    scene: Option<String>,
    width: Option<f32>,
    height: f32,
    is_see_through: bool,
    is_on_a_light_wallpaper: bool,
    chosen_place: Option<String>,
    design: Option<String>,
    is_dark: bool,
    fact: Option<String>,
}

impl Wish {
    fn read(words: &[String]) -> Wish {
        let word = |i: usize| words.get(i).filter(|&word| word != ALL).cloned();
        let number = |i: usize| word(i).and_then(|word| word.parse().ok());
        let background = word(5).unwrap_or_default();
        Wish {
            folder: word(0).expect(USAGE),
            kind: word(1),
            scene: word(2),
            width: number(3),
            height: number(4).unwrap_or(180.0),
            is_see_through: matches!(background.as_str(), "clear" | "light"),
            is_on_a_light_wallpaper: background == "light",
            chosen_place: word(6),
            design: word(7),
            is_dark: word(8).is_some_and(|word| word == "dark"),
            fact: word(9),
        }
    }

    fn size(&self, kind: Kind) -> PictureSize {
        let [usual_width, _] = kind.usual_size_in_points();
        size([self.width.unwrap_or(usual_width), self.height])
    }

    fn widget(&self, kind: Kind, scene: &str) -> Widget {
        let is_wanted = |fact: &&Fact| self.fact.as_ref().is_some_and(|name| *name == format!("{fact:?}"));
        let fact = kind.facts_to_choose_from().iter().find(is_wanted).copied();
        let choice = Choice { kind: Some(kind), see_through: self.is_see_through, fact, ..Choice::default() };
        let design = self.design.as_deref().unwrap_or_default();
        let mut widget = sample(scene, design, choice).expect("a scene that exists");
        widget.phone.has_a_light_wallpaper = self.is_on_a_light_wallpaper;
        widget.phone.appearance.is_dark = self.is_dark;
        if let (Some(name), Some(place)) = (&self.chosen_place, &mut widget.place) {
            match name.as_str() {
                "here" => place.follows_the_phone = true,
                name => place.name = name.into(),
            }
            widget.choice.spot = Spot::of(place);
        }
        widget
    }

    fn draw(&self, painter: &mut Painter) {
        let is_wanted = |wish: &Option<String>, name: &str| wish.as_ref().is_none_or(|wish| wish == name);
        for kind in Kind::ALL.into_iter().filter(|kind| is_wanted(&self.kind, &format!("{kind:?}"))) {
            for scene in SCENES.into_iter().filter(|scene| is_wanted(&self.scene, scene)) {
                let (started, size) = (Instant::now(), self.size(kind));
                let picture = Rc::new(self.widget(kind, scene)).draw(painter, &size);
                println!("{kind:?} {scene}: {:?}, {} zones", started.elapsed(), picture.zones_from_the_lowest_up.len());
                save(&format!("{}/{kind:?}-{scene}.png", self.folder), &size, &picture);
            }
        }
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let mut painter = Painter::new().expect("a GPU");
    match &words[..] {
        [previews, folder] if previews == "previews" => draw_previews_for_the_list_of_widgets(&mut painter, folder),
        _ => Wish::read(&words).draw(&mut painter),
    }
}

fn scene_that_shows_it_best(kind: Kind) -> &'static str {
    match kind {
        Kind::Forecast => "hot",
        Kind::Barry => "rain",
        Kind::Week | Kind::Hours | Kind::Graph => "week",
        Kind::Small => "mild",
    }
}

fn draw_previews_for_the_list_of_widgets(painter: &mut Painter, folder: &str) {
    for kind in Kind::ALL {
        let size = size(kind.usual_size_in_points());
        let clean_words = Some(Level::OnAir);
        let choice = Choice { kind: Some(kind), level: clean_words, ..Choice::default() };
        let widget = Rc::new(sample(scene_that_shows_it_best(kind), "", choice).expect("a scene that exists"));
        let picture = widget.draw(painter, &size);
        let name = format!("{kind:?}").to_lowercase();
        save(&format!("{folder}/widget_{name}.png"), &size, &picture);
    }
}

fn size(points: [f32; 2]) -> PictureSize {
    PictureSize { pixels: points.map(|v| (v * PIXELS_PER_POINT) as u32), pixels_per_point: PIXELS_PER_POINT }
}

fn save(path: &str, size: &PictureSize, picture: &Picture) {
    let [width, height] = size.pixels;
    rune::render::write_png(path.as_ref(), width, height, &picture.premultiplied_rgba).expect("a folder to write to");
}
