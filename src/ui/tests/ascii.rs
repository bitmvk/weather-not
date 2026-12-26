use super::*;

fn heights_of_the_words(rt: &Runtime<State>) -> Vec<(String, f32)> {
    let words = |e: rune::ElementInfo| Some((e.text.filter(|text| !text.is_empty())?, e.rect[3]));
    rt.elements().into_iter().filter_map(words).collect()
}

#[test]
fn ascii_says_everything_in_one_size_but_the_title_of_a_severe_warning() {
    const NO_WARNING: [&str; 9] =
        ["rain", "rain-day", "snow-day", "american", "week", "advisory", "break", "ascii-many-hour", "ascii-many-day"];
    let reading_size = |rt: &Runtime<State>| {
        let words = heights_of_the_words(rt);
        words.iter().find(|(text, _)| text == "Settings" || text == "The day").expect("words that are always there").1
    };
    for_each_at_the_same_time(&NO_WARNING, |scene| {
        let rt = open_in("ascii", scene);
        let size = reading_size(&rt);
        for (text, tall) in heights_of_the_words(&rt) {
            assert_eq!(tall, size, "{scene}: {text}");
        }
    });
    let rt = open_in("ascii", "warning");
    let size = reading_size(&rt);
    let title = rt.state.report().expect("a report").headline();
    let crate::report::Headline::Warning { title, .. } = title else { panic!("a severe warning") };
    let (larger, others): (Vec<_>, Vec<_>) =
        heights_of_the_words(&rt).into_iter().partition(|(text, _)| title.contains(text.as_str()));
    assert!(!larger.is_empty() && larger.iter().all(|(_, tall)| (tall - 2.0 * size).abs() < 1.0), "{larger:?}");
    assert!(others.iter().all(|(_, tall)| *tall == size), "{others:?}");
}

#[test]
fn a_card_prints_no_word_on_another_and_cuts_no_time_of_a_sunset() {
    const TALL_ENOUGH_TO_SHOW_THE_OPEN_HOUR: f32 = 3000.0;
    let scenes = ["ascii-widest-hour", "ascii-own-units-hour"];
    let windows = [320.0, 360.0].into_iter().flat_map(|width| [1.0, 1.3, 2.0].map(|times| (width, times)));
    let all: Vec<_> = windows.flat_map(|(width, times)| scenes.map(|scene| (scene, width, times))).collect();
    for_each_at_the_same_time(&all, |&(scene, width, times)| {
        let mut rt = open_in_a_window("ascii", scene, (width, TALL_ENOUGH_TO_SHOW_THE_OPEN_HOUR));
        rt.set_system_text_scale(times);
        wait(&mut rt, 90);
        let elements = rt.elements();
        let card = elements.iter().rfind(|e| e.key.as_deref() == Some("bubble")).expect("an open card");
        let (everything_on_the_card, _) = card.path.rsplit_once('/').expect("a card on a page");
        let words = elements.iter().filter_map(|e| Some((e.text.as_ref().filter(|text| !text.is_empty())?, e)));
        let (on_the_card, on_the_page): (Vec<_>, Vec<_>) =
            words.partition(|(_, e)| e.path.starts_with(everything_on_the_card));
        let what = format!("{scene} at {width} with letters {times} times as large");
        assert!(on_the_card.len() > 10, "{what}: {} words", on_the_card.len());
        for (i, (text, e)) in on_the_card.iter().enumerate() {
            let [left, top, wide, tall] = e.rect;
            let half_a_letter = wide / text.chars().count() as f32 / 2.0;
            let with_a_space = [left, top, wide + half_a_letter, tall];
            let too_near = on_the_card[i + 1..].iter().find(|(_, other)| overlap(with_a_space, other.rect));
            assert!(too_near.is_none(), "{what}: {text} and {:?}", too_near.map(|(text, _)| text));
        }
        for (text, e) in on_the_page.iter().filter(|(text, _)| text.starts_with("Sun")) {
            let ([left, _, wide, _], start_of_the_card) = (e.rect, card.rect[0]);
            assert!(left + wide <= start_of_the_card || left >= start_of_the_card, "{what}: {text}");
        }
    });
}
