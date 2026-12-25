use super::*;

fn top_of_the_words(rt: &Runtime<State>, words: &str) -> Option<f32> {
    let is_it = |e: &rune::ElementInfo| e.text.as_deref() == Some(words);
    rt.elements().into_iter().find(is_it).map(|e| e.rect[1])
}

fn the_rain_goes_away(rt: &mut Runtime<State>) {
    rt.update(|s, _| {
        let place = s.place().expect("a place").clone();
        let mut forecast = (**s.forecast().expect("a forecast")).clone();
        forecast.soon = None;
        s.show_sample(place, forecast, s.now, 2);
    });
    wait(rt, 30);
}

#[test]
fn a_finger_on_the_rain_that_comes_soon_scrolls_and_one_below_it_opens_an_hour() {
    let mut rt = open_in("teletext", "rain");
    let rain = |rt: &Runtime<State>| top_of_the_words(rt, "Rain easing slowly");
    let y = rain(&rt).expect("rain soon") + 20.0;
    tap(&mut rt, 180.0, y);
    assert!(rt.state.hour.is_none() && rt.state.pages.is_empty(), "the rain opens nothing");
    swipe(&mut rt, 180.0, y, y - 300.0);
    wait(&mut rt, 120);
    assert!(rain(&rt).is_none_or(|top| top < y - 200.0), "it does not scroll");
    let hours = (0..24).map(|ahead| (rt.state.now / HOUR + ahead) * HOUR);
    let mut rows = hours.map(|time| (time, tops(&rt, &format!("hour{time}"))[0] + 10.0));
    let (time, row) = rows.find(|(_, row)| (100.0..700.0).contains(row)).expect("an hour on screen");
    tap(&mut rt, 180.0, row);
    assert_eq!(rt.state.hour, Some(time));
}

#[test]
fn a_drag_goes_on_as_the_rain_that_comes_soon_goes_away() {
    let mut rt = open_in("teletext", "rain");
    let top_of_the_page = |rt: &Runtime<State>| top_of_the_words(rt, "Next 24 hours").expect("the hours");
    rt.touch(1, TouchPhase::Started, 180.0, 600.0, 0.0);
    rt.frame(FRAME);
    let drag = |rt: &mut Runtime<State>, steps: std::ops::Range<i32>| {
        for k in steps {
            rt.touch(1, TouchPhase::Moved, 180.0, 600.0 - 10.0 * k as f32, f64::from(k) * FRAME);
            rt.frame(FRAME);
        }
    };
    drag(&mut rt, 1..11);
    the_rain_goes_away(&mut rt);
    let before = top_of_the_page(&rt);
    drag(&mut rt, 11..21);
    let moved = before - top_of_the_page(&rt);
    assert!((moved - 100.0).abs() < 1.0, "the page moved {moved}");
}
