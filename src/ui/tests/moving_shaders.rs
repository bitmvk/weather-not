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
