use super::*;

fn asks_for_frames(rt: &mut Runtime<State>) -> bool {
    wait(rt, 90);
    rt.animating()
}

#[test]
fn rain_falls_only_where_it_is_seen() {
    for design in ["shadow-box", "ink"] {
        let mut rt = open_in(design, "rain");
        rt.poll = Some(State::before_every_frame);
        assert!(asks_for_frames(&mut rt), "{design}: it rains");
        let tomorrow = rt.state.report().expect("a report").days[1].start;
        rt.update(|s, _| s.open(Page::Settings));
        assert!(!asks_for_frames(&mut rt), "{design}: under the settings");
        rt.update(|s, _| assert!(s.back()));
        assert!(asks_for_frames(&mut rt), "{design}: it rains again");
        rt.update(move |s, _| s.open(Page::Day(tomorrow)));
        wait(&mut rt, 90);
        rt.update(|s, _| assert!(s.back()));
        for _ in 0..3 {
            swipe(&mut rt, 180.0, 700.0, 100.0);
        }
        assert!(!asks_for_frames(&mut rt), "{design}: scrolled out of sight");
    }
}

fn scroll_far_down(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        swipe(rt, 180.0, 700.0, 100.0);
    }
}

#[test]
fn the_scene_of_a_day_moves_exactly_while_it_is_in_sight() {
    for design in DESIGNS {
        let mut rt = open_in(design.id, "rain");
        rt.poll = Some(State::before_every_frame);
        let days: Vec<_> = rt.state.report().expect("a report").days.iter().map(|day| day.start).collect();
        rt.update(|s, _| s.open_day(days[1]));
        let the_scene_moves = asks_for_frames(&mut rt);
        scroll_far_down(&mut rt);
        assert!(!asks_for_frames(&mut rt), "{}: scrolled out of sight", design.id);
        for day in [days[2], days[1]] {
            rt.update(|s, _| s.open_day(day));
            assert!(!asks_for_frames(&mut rt), "{}: another day keeps the scroll", design.id);
        }
        rt.update(|s, _| s.leave_the_day());
        wait(&mut rt, 90);
        rt.update(|s, _| s.open_day(days[1]));
        assert_eq!(asks_for_frames(&mut rt), the_scene_moves, "{}: the day opened afresh", design.id);
        scroll_far_down(&mut rt);
        for _ in 0..8 {
            swipe(&mut rt, 180.0, 100.0, 700.0);
        }
        assert_eq!(asks_for_frames(&mut rt), the_scene_moves, "{}: scrolled back up", design.id);
    }
}
