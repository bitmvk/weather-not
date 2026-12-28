use super::bubble::DESIGNS_WITH_A_BUBBLE;
use super::*;
use crate::place::Place;
use rune::Tx;

#[test]
fn an_hour_on_the_home_screen_opens_in_the_app() {
    let scenes = ["rain", "settings", "map", "rain-day", "cities"];
    let designs_and_scenes: Vec<_> =
        DESIGNS_WITH_A_BUBBLE.into_iter().flat_map(|design| scenes.map(|scene| (design, scene))).collect();
    for_each_at_the_same_time(&designs_and_scenes, |&(design, scene)| {
        let mut rt = open_in(design, scene);
        for ahead in [0, 3, 12, 21] {
            let state = &rt.state;
            let forecast = state.forecast().unwrap();
            let time = forecast.next_24_hours(state.now)[ahead].time;
            tap_on_the_home_screen(&mut rt, widget::Tap::Hour(time));
            assert!(rt.state.pages.is_empty() && !rt.state.cities_open, "{design} {scene}");
            assert_eq!(rt.state.hour, Some(time), "{design} {scene}, {ahead} hours ahead");
            let (row, bubble) = (tops(&rt, &format!("hour{time}"))[0], tops(&rt, "bubble")[0]);
            assert!((0.0..700.0).contains(&row), "{design} {scene}: the hour is out of sight, at {row}");
            assert!((0.0..700.0).contains(&bubble), "{design} {scene}: the bubble is out of sight, at {bubble}");
        }
    });
}

#[test]
fn an_hour_waits_for_the_ad_break_and_a_past_one_does_nothing() {
    let mut rt = open("rain");
    let time = rt.state.now / HOUR * HOUR + 6 * HOUR;
    tap_on_the_home_screen(&mut rt, widget::Tap::Hour(time - 12 * HOUR));
    assert!(rt.state.hour.is_none());

    let come_back_to_a_forecast_out_of_date = |s: &mut State, tx: &mut Tx| {
        s.now += 2 * HOUR;
        s.on_visible(true, tx);
    };
    rt.update(come_back_to_a_forecast_out_of_date);
    assert!(rt.state.ad.is_some());
    tap_on_the_home_screen(&mut rt, widget::Tap::Hour(time));
    assert!(rt.state.hour.is_none(), "opened under the ad break");
    wait(&mut rt, 120);
    assert_eq!(rt.state.hour, Some(time));
    assert!((0.0..700.0).contains(&tops(&rt, &format!("hour{time}"))[0]));
}

#[test]
fn a_warning_on_the_home_screen_opens_the_warnings() {
    let mut rt = open("warning");
    tap_on_the_home_screen(&mut rt, widget::Tap::Alerts);
    assert_eq!(rt.state.pages, [Page::Alerts]);
    let mut rt = open("rain");
    tap_on_the_home_screen(&mut rt, widget::Tap::Alerts);
    assert!(rt.state.pages.is_empty(), "there are none");
}

#[test]
fn a_day_and_a_widgets_settings_open_from_the_home_screen() {
    for scene in ["week", "settings", "map", "cities"] {
        let mut rt = open(scene);
        let (s, zone) = (&rt.state, rt.state.place().unwrap().zone());
        let start = s.forecast().unwrap().days(&zone, s.now)[2].start;
        tap_on_the_home_screen(&mut rt, widget::Tap::Day(start));
        assert_eq!(rt.state.pages, [Page::Day(start)], "{scene}");
        assert!(!rt.state.cities_open, "{scene}");
        tap_on_the_home_screen(&mut rt, widget::Tap::Setup(7));
        assert_eq!(rt.state.pages, [Page::Widget(7)], "{scene}");
    }
}

#[test]
fn a_widget_of_another_city_opens_that_city() {
    let mut rt = open("cities");
    let there = Place { lat: 51.51, lon: -0.13, ..rt.state.place().unwrap().clone() };
    let (link, other) = (format!("{}?at={}", widget::Tap::Open.link(), there.key()), rt.state.settings.places.len());
    rt.update(|s, _| s.settings.places.push(there));
    rt.update(move |s, tx| s.on_link(&link, tx));
    wait(&mut rt, 60);
    assert_eq!(rt.state.settings.current, other);
    assert!(!rt.state.cities_open);

    let far = Place { name: "Far".into(), lat: 10.0, ..rt.state.place().unwrap().clone() };
    let (link, spot) = (format!("weathernot://open?at={}", far.key()), widget::Spot::of(&far));
    rt.update(move |s, tx| {
        s.set_widget_spot(7, spot);
        s.on_link(&link, tx);
    });
    assert_eq!(rt.state.place().unwrap().name, "Far", "a city that only a widget had joins the others");
    let other = rt.state.settings.current;

    rt.update(|s, tx| s.on_link("weathernot://open?at=1.00_2.00", tx));
    assert_eq!(rt.state.settings.current, other, "went to a city that nothing is about");
}

#[test]
fn a_city_that_is_searched_for_stays_on_the_widget() {
    let mut rt = open("widget");
    let Some(&Page::Widget(id)) = rt.state.pages.last() else { panic!("not the widget's page") };
    let far = Place { name: "Far".into(), lat: 10.0, ..rt.state.place().unwrap().clone() };
    let (found, places) = (far.clone(), rt.state.settings.places.clone());
    rt.poll = Some(State::before_every_frame);
    rt.core_mut().set_keyboard_inset(300.0);
    rt.update(move |s, _| {
        s.search.text = rune::TextEdit::new("Far");
        s.search.show_results(vec![found]);
    });
    wait(&mut rt, 120);
    let field_on_the_top_page = *tops(&rt, "field").last().unwrap();
    let (field, y) = (field_on_the_top_page, tops(&rt, "found0")[0]);
    assert!(field > 60.0 && y + 56.0 < 500.0, "at {field}, with the result at {y} under the keyboard");
    tap(&mut rt, 180.0, y + 20.0);
    wait(&mut rt, 30);
    assert_eq!(rt.state.settings.chosen(id).spot, widget::Spot::City(far));
    assert!(rt.state.search.text.text.is_empty() && tops(&rt, "found0").is_empty());
    assert_eq!(rt.state.settings.places, places, "the app's own cities changed");
}
