use super::*;
use crate::appearance::Appearance;
use crate::ui::tide::Side;
use crate::units::UnixSeconds;
use rune::ElementInfo;

const X_OF_THE_TIMES: f32 = 60.0;
const HOURS_ON_THE_BOARD: i64 = 24;
const FOOT_OF_THE_SCREEN: f32 = 730.0;

fn open_the_board(scene: &str) -> Runtime<State> {
    let mut rt = open_in("split-flap", scene);
    rt.poll = Some(State::before_every_frame);
    rt
}

fn place_of(rt: &Runtime<State>, key: &str) -> Option<[f32; 4]> {
    rt.elements().into_iter().rfind(|e: &ElementInfo| e.key.as_deref() == Some(key)).map(|e| e.rect)
}

fn times_on_the_board(rt: &Runtime<State>) -> Vec<UnixSeconds> {
    let first = rt.state.now / HOUR * HOUR;
    (0..HOURS_ON_THE_BOARD).map(|ahead| first + ahead * HOUR).collect()
}

fn put_the_hour_at(rt: &mut Runtime<State>, time: UnixSeconds, y: f32) {
    rt.update(|_, tx| tx.scroll_to("forecast", 0.0, 0.0));
    wait(rt, 60);
    let up = place_of(rt, &format!("hour{time}")).expect("an hour")[1] - y;
    rt.update(move |_, tx| tx.scroll_to("forecast", 0.0, up));
    wait(rt, 60);
}

fn tap_the_hour(rt: &mut Runtime<State>, time: UnixSeconds) {
    let [_, top, _, tall] = place_of(rt, &format!("hour{time}")).expect("an hour");
    tap(rt, X_OF_THE_TIMES, top + tall / 2.0);
}

#[test]
fn every_hour_opens_into_whole_rows_beside_it_and_the_same_tap_closes_it() {
    let mut rt = open_the_board("rain");
    for time in times_on_the_board(&rt) {
        put_the_hour_at(&mut rt, time, 300.0);
        tap_the_hour(&mut rt, time);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(time));
        let [left, top, wide, tall] = place_of(&rt, &format!("hour{time}")).expect("an hour");
        let [from, details, across, height] = place_of(&rt, "bubble").expect("its details");
        assert!(from >= left && from + across <= left + wide && across > 0.9 * wide, "as wide as the board");
        let rows = height / tall;
        assert!((rows - rows.round()).abs() < 0.01, "{rows} rows");
        let is_beside_the_hour = (details - (top + tall)).abs() < 0.1 || (details + height - top).abs() < 0.1;
        assert!(is_beside_the_hour, "{details} beside {top}");
        assert!(details >= 0.0 && details + height <= FOOT_OF_THE_SCREEN, "out of sight at {details}");
        tap_the_hour(&mut rt, time);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, None);
        assert!(!rt.state.designs.split_flap.is_turning());
    }
}

#[test]
fn the_details_never_cover_half_an_hour() {
    for text_scale in [1.3, 2.0] {
        let mut rt = open_the_board("rain");
        rt.set_system_text_scale(text_scale);
        wait(&mut rt, 2);
        let times = times_on_the_board(&rt);
        for &time in times.iter().step_by(3) {
            put_the_hour_at(&mut rt, time, 300.0);
            tap_the_hour(&mut rt, time);
            wait(&mut rt, 2);
            let [_, top, _, tall] = place_of(&rt, "bubble").expect("its details");
            for edge in [top, top + tall] {
                let is_cut = |time: &&UnixSeconds| {
                    let [_, from, _, tall] = place_of(&rt, &format!("hour{time}")).expect("an hour");
                    from + 1.0 < edge && edge < from + tall - 1.0
                };
                assert_eq!(times.iter().find(is_cut), None, "beside {time} at {text_scale}");
            }
        }
    }
}

#[test]
fn an_hour_under_the_details_is_back_after_one_tap() {
    let mut rt = open_the_board("rain");
    let [first, second] = [3, 4].map(|ahead| times_on_the_board(&rt)[ahead]);
    put_the_hour_at(&mut rt, first, 300.0);
    tap_the_hour(&mut rt, first);
    wait(&mut rt, 60);
    tap_the_hour(&mut rt, second);
    assert_eq!(rt.state.hour, None, "the details close");
    wait(&mut rt, 60);
    tap_the_hour(&mut rt, second);
    assert_eq!(rt.state.hour, Some(second));
}

fn open_an_hour_and_scroll_it_up(hours_ahead: usize, swipes: usize) -> (Runtime<State>, UnixSeconds, Vec<Side>) {
    let mut rt = open_the_board("rain");
    let time = times_on_the_board(&rt)[hours_ahead];
    put_the_hour_at(&mut rt, time, 400.0);
    tap_the_hour(&mut rt, time);
    wait(&mut rt, 60);
    let mut sides = Vec::new();
    for _ in 0..swipes {
        swipe(&mut rt, 20.0, 400.0, 340.0);
        wait(&mut rt, 40);
        if rt.state.hour.is_some() {
            sides.push(rt.state.bubble.side_of_the_row);
        }
    }
    sides.dedup();
    (rt, time, sides)
}

#[test]
fn the_details_stay_under_their_hour_until_it_leaves_the_screen() {
    let (rt, time, sides) = open_an_hour_and_scroll_it_up(8, 12);
    assert_eq!((rt.state.hour, sides), (None, vec![Side::Below]));
    assert!(place_of(&rt, &format!("hour{time}")).expect("an hour")[1] < 0.0, "closed while on screen");
}

#[test]
fn the_last_hour_has_its_details_above_it() {
    let (rt, time, sides) = open_an_hour_and_scroll_it_up(HOURS_ON_THE_BOARD as usize - 1, 4);
    assert_eq!((rt.state.hour, sides), (Some(time), vec![Side::Above]));
}

#[test]
fn quick_taps_leave_the_board_at_rest_on_the_last_hour() {
    let mut rt = open_the_board("rain");
    let times = times_on_the_board(&rt);
    put_the_hour_at(&mut rt, times[6], 300.0);
    for time in [times[6], times[2], times[4], times[1], times[5]] {
        tap_the_hour(&mut rt, time);
        wait(&mut rt, 2);
    }
    assert!(rt.state.designs.split_flap.is_turning());
    wait(&mut rt, 90);
    assert!(!rt.state.designs.split_flap.is_turning(), "it comes to rest");
}

#[test]
fn an_hour_opens_without_a_turn_when_motion_is_reduced() {
    for is_motion_reduced in [false, true] {
        let mut rt = open_the_board("rain");
        rt.set_system_reduced_motion(is_motion_reduced);
        let time = times_on_the_board(&rt)[3];
        put_the_hour_at(&mut rt, time, 300.0);
        tap_the_hour(&mut rt, time);
        wait(&mut rt, 2);
        assert_eq!(rt.state.hour, Some(time));
        assert_eq!(rt.state.designs.split_flap.is_turning(), !is_motion_reduced);
    }
}

#[test]
fn a_finger_that_slides_over_the_hours_builds_only_them_again() {
    let mut rt = open_the_board("rain");
    let builds_the_page_to_look_for_mistakes = false;
    rt.check_live_only(builds_the_page_to_look_for_mistakes);
    let times = times_on_the_board(&rt);
    put_the_hour_at(&mut rt, times[0], 200.0);
    let [_, top, _, tall] = place_of(&rt, &format!("hour{}", times[1])).expect("an hour");
    let [left, _, wide, _] = place_of(&rt, "thread").expect("the line of the temperature");
    let (x, y) = (left + wide / 2.0, top + tall / 2.0);
    rt.touch(1, TouchPhase::Started, x, y, 0.0);
    wait(&mut rt, 45);
    assert_eq!(rt.state.hour, Some(times[1]));
    for hours_later in 1..=3 {
        let moved = tall * hours_later as f32;
        rt.touch(1, TouchPhase::Moved, x, y + moved, (45 + hours_later) as f64 * FRAME);
        rt.frame(FRAME);
        assert_eq!(rt.state.hour, Some(times[1 + hours_later]));
        let hour = &rt.state.forecast().expect("a forecast").hours;
        let hour = hour.iter().find(|hour| Some(hour.time) == rt.state.hour).expect("the hour");
        let gust = rt.state.units().wind(hour.gust.expect("a gust"));
        let is_said = labels(&rt).iter().any(|label| label.contains(&gust));
        assert!(is_said, "the details do not say {gust}");
    }
    let regions = rt.retained_stats();
    assert_eq!((regions.fallbacks, regions.splices > 0), (0, true), "{regions:?}");
}

#[test]
fn every_page_has_flaps_of_one_size() {
    for scene in ["rain", "rain-day", "warning"] {
        for text_scale in [1.0, 1.3, 2.0] {
            let mut rt = open_the_board(scene);
            rt.set_system_text_scale(text_scale);
            wait(&mut rt, 2);
            let sizes = rt.state.designs.split_flap.sizes_of_the_flaps();
            assert!(sizes.len() >= 3, "{scene}: {} boards", sizes.len());
            assert!(sizes.windows(2).all(|pair| pair[0] == pair[1]), "{scene} at {text_scale}: {sizes:?}");
        }
    }
}

#[test]
fn a_screen_reader_says_when_the_sun_sets_and_rises() {
    let rt = open_the_board("rain");
    let labels = labels(&rt);
    for sun in ["Sunset 18:22", "Sunrise 07:46"] {
        assert_eq!(labels.iter().filter(|label| *label == sun).count(), 1, "{sun} in {labels:?}");
    }
}

fn turn_dark(rt: &mut Runtime<State>) {
    rt.update(|s, _| s.the_phone_changes_to(Appearance { is_dark: true, ..s.appearance_of_the_phone }));
}

#[test]
fn boards_kept_between_frames_turn_to_the_other_colours_with_the_phone() {
    const SCENES_WHOSE_PICTURES_STAND_STILL: [&str; 2] = ["split-flap-clear", "split-flap-day"];
    for (scene, has_an_open_hour) in SCENES_WHOSE_PICTURES_STAND_STILL.into_iter().flat_map(|s| [(s, false), (s, true)])
    {
        let open = |scene: &str| {
            let mut rt = open_the_board(scene);
            if has_an_open_hour {
                rt.update(|s, _| s.hour = s.report().map(|report| report.ahead[2].time));
            }
            wait(&mut rt, 90);
            rt
        };
        let boards = |rt: &Runtime<State>| rt.state.designs.split_flap.everything_on_the_boards();
        let opened_in_the_dark = open(&format!("{scene}-dark"));
        let mut changed_later = open(scene);
        turn_dark(&mut changed_later);
        wait(&mut changed_later, 5);
        assert!(changed_later.state.designs.split_flap.is_turning(), "{scene}: the flaps turn over");
        wait(&mut changed_later, 90);
        assert!(!changed_later.state.designs.split_flap.is_turning(), "{scene}: it comes to rest");
        assert!(boards(&opened_in_the_dark) == boards(&changed_later), "{scene}: a flap kept its old colour");
    }
}

#[test]
fn boards_under_the_settings_have_the_other_colours_once_they_are_seen() {
    let boards = |rt: &Runtime<State>| rt.state.designs.split_flap.everything_on_the_boards();
    let mut opened_in_the_dark = open_the_board("split-flap-clear-dark");
    let mut changed_later = open_the_board("split-flap-clear");
    for rt in [&mut opened_in_the_dark, &mut changed_later] {
        wait(rt, 10);
        rt.update(|s, _| s.open(Page::Settings));
        wait(rt, 60);
    }
    turn_dark(&mut changed_later);
    for rt in [&mut opened_in_the_dark, &mut changed_later] {
        wait(rt, 5);
        rt.update(|s, _| assert!(s.back()));
        wait(rt, 90);
    }
    assert!(boards(&opened_in_the_dark) == boards(&changed_later), "a flap kept its old colour");
}
