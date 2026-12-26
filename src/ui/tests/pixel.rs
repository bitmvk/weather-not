use super::*;
use crate::ui::parts::family;

fn open_and_moving(scene: &str) -> Runtime<State> {
    let mut rt = open_in("pixel", scene);
    rt.poll = Some(State::before_every_frame);
    wait(&mut rt, 10);
    rt
}

#[test]
fn barrys_line_is_typed_a_few_letters_at_a_time() {
    let mut rt = open_in("pixel", "rain");
    rt.poll = Some(|s, clock, tx| (s.design().step)(s, clock, tx));
    let line = rt.state.desk.script.head.join("");
    let letters_on_screen = |rt: &Runtime<State>| {
        let typed = |text: &String| !text.is_empty() && line.contains(text.as_str());
        rt.elements().into_iter().filter_map(|e| e.text).filter(typed).map(|text| text.len()).sum::<usize>()
    };
    assert_eq!(letters_on_screen(&rt), line.len(), "a picture of a scene has the whole line");
    rt.update(|s, _| {
        s.frozen = false;
        s.pixel = design::pixel::Own::default();
    });
    let mut typed = Vec::new();
    for _ in 0..3 {
        wait(&mut rt, 12);
        typed.push(letters_on_screen(&rt));
    }
    assert!(typed.is_sorted_by(|before, after| before < after) && typed[2] < line.len(), "{typed:?} of {line}");
    wait(&mut rt, 300);
    assert_eq!(letters_on_screen(&rt), line.len());
}

#[test]
fn a_severe_warning_is_in_plain_print_on_every_page() {
    let mut rt = open_in("pixel", "warning");
    let family_of_the_title = |rt: &Runtime<State>| {
        let is_title = |e: &rune::ElementInfo| e.text.as_deref() == Some("Winter Storm Warning");
        let mut titles = rt.elements().into_iter().filter(is_title);
        titles.next_back().and_then(|title| title.text_style).and_then(|style| style.family)
    };
    wait(&mut rt, 2);
    assert_eq!(family_of_the_title(&rt).as_deref(), Some(family::PRINT), "on the forecast");
    rt.update(|s, _| s.open(Page::Alerts));
    wait(&mut rt, 60);
    assert_eq!(family_of_the_title(&rt).as_deref(), Some(family::PRINT), "on the page of the warnings");
}

fn pictures_in_a_second(rt: &mut Runtime<State>) -> u32 {
    wait(rt, 40);
    let before = rt.state.pixel.beats();
    wait(rt, 60);
    rt.state.pixel.beats() - before
}

#[test]
fn dots_move_only_where_they_are_seen() {
    let mut rt = open_and_moving("rain");
    let pictures = pictures_in_a_second(&mut rt);
    assert!((9..=13).contains(&pictures), "{pictures} pictures in a second");
    rt.update(|s, _| s.open(Page::Settings));
    assert_eq!(pictures_in_a_second(&mut rt), 0, "under the settings");
    rt.update(|s, _| assert!(s.back()));
    assert!(pictures_in_a_second(&mut rt) > 0, "never starts again");
    for _ in 0..3 {
        swipe(&mut rt, 180.0, 700.0, 100.0);
    }
    wait(&mut rt, 120);
    assert_eq!(pictures_in_a_second(&mut rt), 0, "scrolled out of sight");
    for _ in 0..8 {
        swipe(&mut rt, 180.0, 100.0, 700.0);
    }
    wait(&mut rt, 120);
    assert!(pictures_in_a_second(&mut rt) > 0, "never starts again");
}
