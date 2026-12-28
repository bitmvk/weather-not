use super::*;

struct MovingPicture {
    design: &'static str,
    drawn: fn(&State) -> u32,
    in_a_second_of_rain: std::ops::RangeInclusive<u32>,
}

const MOVING_PICTURES: [MovingPicture; 3] = [
    MovingPicture { design: "pixel", drawn: |s| s.designs.pixel.beats(), in_a_second_of_rain: 9..=13 },
    MovingPicture { design: "ascii", drawn: |s| s.designs.ascii.beats(), in_a_second_of_rain: 7..=9 },
    MovingPicture { design: "split-flap", drawn: |s| s.designs.split_flap.beats(), in_a_second_of_rain: 4..=5 },
];

const TYPED: [&str; 2] = ["pixel", "ascii"];

#[test]
fn barrys_line_is_typed_a_few_letters_at_a_time() {
    for design in TYPED {
        let mut rt = open_in(design, "rain");
        rt.poll = Some(|s, clock, tx| (s.design().step)(s, clock, tx));
        let line = rt.state.desk.script.head.join(" ");
        let letters_on_screen = |rt: &Runtime<State>| {
            let typed = |text: &String| !text.is_empty() && line.contains(text.as_str());
            rt.elements().into_iter().filter_map(|e| e.text).filter(typed).map(|text| text.len()).sum::<usize>()
        };
        let whole = letters_on_screen(&rt);
        assert!(whole + 1 >= line.len(), "{design}: a picture of a scene has the whole line");
        rt.update(|s, _| {
            s.plays_the_opening = true;
            s.designs.pixel = design::pixel::Own::default();
            s.designs.ascii = design::ascii::Own::default();
        });
        let mut typed = Vec::new();
        for _ in 0..2 {
            wait(&mut rt, 7);
            typed.push(letters_on_screen(&rt));
        }
        let grows = typed.is_sorted_by(|before, after| before < after);
        assert!(grows && typed[1] < whole, "{design}: {typed:?} of {line}");
        wait(&mut rt, 300);
        assert_eq!(letters_on_screen(&rt), whole, "{design}");
    }
}

#[test]
fn pictures_move_only_where_they_are_seen() {
    for MovingPicture { design, drawn, in_a_second_of_rain } in MOVING_PICTURES {
        let pictures_in_a_second = |rt: &mut Runtime<State>| {
            wait(rt, 40);
            let before = drawn(&rt.state);
            wait(rt, 60);
            drawn(&rt.state) - before
        };
        let mut rt = open_in(design, "rain");
        rt.poll = Some(State::before_every_frame);
        wait(&mut rt, 10);
        let pictures = pictures_in_a_second(&mut rt);
        assert!(in_a_second_of_rain.contains(&pictures), "{design}: {pictures} pictures in a second");
        let tomorrow = rt.state.report().expect("a report").days[1].start;
        for page in [Page::Settings, Page::Day(tomorrow)] {
            let name = format!("{page:?}");
            rt.update(|s, _| s.open(page));
            wait(&mut rt, 90);
            assert_eq!(pictures_in_a_second(&mut rt), 0, "{design}: under {name}");
            rt.update(|s, _| assert!(s.back()));
        }
        assert!(pictures_in_a_second(&mut rt) > 0, "{design}: never starts again");
        for _ in 0..3 {
            swipe(&mut rt, 180.0, 700.0, 100.0);
        }
        wait(&mut rt, 120);
        assert_eq!(pictures_in_a_second(&mut rt), 0, "{design}: scrolled out of sight");
        for _ in 0..8 {
            swipe(&mut rt, 180.0, 100.0, 700.0);
        }
        wait(&mut rt, 120);
        assert!(pictures_in_a_second(&mut rt) > 0, "{design}: never starts again");
    }
}

#[test]
fn a_new_city_turns_the_flaps_unless_motion_is_reduced() {
    for is_motion_reduced in [false, true] {
        let mut rt = open_in("split-flap", "split-flap-opening");
        rt.poll = Some(State::before_every_frame);
        rt.set_system_reduced_motion(is_motion_reduced);
        wait(&mut rt, 90);
        assert!(!rt.state.designs.split_flap.is_turning(), "it stops by itself");
        rt.update(|s, _| s.show_place(1));
        wait(&mut rt, 5);
        assert_eq!(rt.state.designs.split_flap.is_turning(), !is_motion_reduced);
        let names_the_city = labels(&rt).iter().any(|label| label.contains("Glasgow"));
        assert!(names_the_city, "screen readers and tests find the new words at once");
        wait(&mut rt, 90);
        assert!(!rt.state.designs.split_flap.is_turning());
    }
}
