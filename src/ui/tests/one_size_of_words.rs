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
