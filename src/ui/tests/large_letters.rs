use super::*;
use rune::ElementInfo;

const LEAST_MARGIN_OF_A_DESIGN_WITH_LARGE_LETTERS: [(&str, f32); 5] =
    [("material", 15.5), ("one-ui", 15.5), ("ascii", 15.5), ("shadow-box", 15.5), ("ink", 7.5)];
const NARROW_AND_USUAL_PHONES: [f32; 2] = [320.0, 360.0];
const LETTERS_TIMES_AS_LARGE: [f32; 3] = [1.0, 1.3, 2.0];

fn in_every_width_and_size_of_letters<T: Copy>(cases: impl IntoIterator<Item = T>) -> Vec<(T, f32, f32)> {
    let widths_and_sizes = NARROW_AND_USUAL_PHONES.into_iter().flat_map(|w| LETTERS_TIMES_AS_LARGE.map(|t| (w, t)));
    let widths_and_sizes: Vec<_> = widths_and_sizes.collect();
    cases.into_iter().flat_map(|case| widths_and_sizes.iter().map(move |&(w, t)| (case, w, t))).collect()
}

fn open_with_large_letters(design: &str, scene: &str, width: f32, times: f32) -> Runtime<State> {
    let mut rt = open_in_a_window(design, scene, (width, 800.0));
    rt.set_system_text_scale(times);
    settle(&mut rt, FRAMES_TO_OPEN);
    rt
}

fn words_of_the_page_on_top(rt: &Runtime<State>) -> Vec<(String, [f32; 4])> {
    let elements = rt.elements();
    let start = elements.iter().position(|e| e.key.as_deref() == Some(design::KEY_OF_THE_PAGE_OF_A_DAY)).unwrap_or(0);
    let is_on_the_page = |e: &&ElementInfo| !["tabs", "bar"].iter().any(|key| e.path.contains(key));
    let words = |e: &ElementInfo| Some((e.text.clone().filter(|text| !text.is_empty())?, e.rect));
    elements[start..].iter().filter(is_on_the_page).filter_map(words).collect()
}

fn assert_nothing_is_cut_or_covered(words: &[(String, [f32; 4])], [left_edge, right_edge]: [f32; 2], what: &str) {
    for (text, [left, _, wide, _]) in words {
        assert!(*left >= left_edge && left + wide <= right_edge, "{what}: {text} goes from {left} to {}", left + wide);
    }
    for (i, (text, rect)) in words.iter().enumerate() {
        let on_top = words[i + 1..].iter().find(|(_, other)| overlap(*rect, *other));
        assert!(on_top.is_none(), "{what}: {text} {rect:?} and {on_top:?}");
    }
}

#[test]
fn large_letters_are_neither_cut_nor_on_top_of_each_other() {
    let scenes = ["rain", "snow", "warning", "advisory", "rain-day"];
    let designs_and_scenes = LEAST_MARGIN_OF_A_DESIGN_WITH_LARGE_LETTERS
        .into_iter()
        .flat_map(|(design, least_margin)| scenes.map(|scene| (design, least_margin, scene)));
    let cases = in_every_width_and_size_of_letters(designs_and_scenes);
    for_each_at_the_same_time(&cases, |&((design, least_margin, scene), width, times)| {
        let rt = open_with_large_letters(design, scene, width, times);
        let words = words_of_the_page_on_top(&rt);
        let what = format!("{design} {scene} at {width} with letters {times} times as large");
        assert!(words.len() > 60, "{what}: {} words", words.len());
        assert_nothing_is_cut_or_covered(&words, [least_margin, width - least_margin], &what);
    });
}

fn assert_every_word_is_inside_its_button(rt: &Runtime<State>, what: &str) {
    let elements = rt.elements();
    let buttons = elements.iter().filter(|e| ["button", "radio", "switch"].contains(&e.role));
    for button in buttons {
        let [left, _, wide, _] = button.rect;
        let is_in_it = |e: &&ElementInfo| e.path.strip_prefix(&button.path).is_some_and(|rest| rest.starts_with('/'));
        for (text, [x, _, width, _]) in
            elements.iter().filter(is_in_it).filter_map(|e| Some((e.text.as_ref().filter(|t| !t.is_empty())?, e.rect)))
        {
            let is_inside = x >= left - 0.5 && x + width <= left + wide + 0.5;
            assert!(is_inside, "{what}: {text} from {x} to {} in {:?}", x + width, button.rect);
        }
    }
}

fn assert_the_buttons_of_the_map_are_beside_the_tape(rt: &Runtime<State>, what: &str) {
    let elements = rt.elements();
    let rect_of = |key: &str| elements.iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect);
    if let (Some([x, _, wide, _]), Some([tape, ..])) = (rect_of("Maps and layers"), rect_of("clock")) {
        assert!(x + wide <= tape, "{what}: the button ends at {} and the tape starts at {tape}", x + wide);
    }
}

#[test]
fn large_letters_are_neither_cut_nor_on_top_of_each_other_on_a_page_every_design_shares() {
    const KEY_OF_THE_PAGE_OF_A_SCENE: [(&str, &str); 15] = [
        ("designs", "designs"),
        ("settings", "settings"),
        ("settings-barry", "barry"),
        ("settings-source", "source"),
        ("settings-shown", "places for facts"),
        ("settings-units", "units"),
        ("about", "about"),
        ("alerts", "alerts"),
        ("cities", "cities"),
        ("widget", "widget"),
        ("welcome", "step0"),
        ("where", "step1"),
        ("source", "step2"),
        ("map-layers", "sheet"),
        ("map-storms", "foot"),
    ];
    const LEAST_MARGIN: f32 = 5.0;
    let designs_and_pages =
        DESIGNS.iter().flat_map(|design| KEY_OF_THE_PAGE_OF_A_SCENE.map(|(scene, key)| (design.id, scene, key)));
    let cases = in_every_width_and_size_of_letters(designs_and_pages);
    for_each_at_the_same_time(&cases, |&((design, scene, key), width, times)| {
        let rt = open_with_large_letters(design, scene, width, times);
        let what = format!("{design} {scene} at {width} with letters {times} times as large");
        assert_every_word_is_inside_its_button(&rt, &what);
        assert_the_buttons_of_the_map_are_beside_the_tape(&rt, &what);
        let words: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| e.path.contains(key))
            .filter_map(|e| Some((e.text.filter(|text| !text.is_empty())?, e.rect)))
            .collect();
        assert!(!words.is_empty(), "{what}: no words");
        assert_nothing_is_cut_or_covered(&words, [LEAST_MARGIN, width - LEAST_MARGIN], &what);
    });
}
