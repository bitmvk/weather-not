use super::*;

struct MovingPicture {
    design: &'static str,
    drawn: fn(&State) -> u32,
    in_a_second_of_rain: std::ops::RangeInclusive<u32>,
}

const MOVING_PICTURES: [MovingPicture; 2] = [
    MovingPicture { design: "pixel", drawn: |s| s.pixel.beats(), in_a_second_of_rain: 9..=13 },
    MovingPicture { design: "ascii", drawn: |s| s.ascii.beats(), in_a_second_of_rain: 7..=9 },
];

#[test]
fn barrys_line_is_typed_a_few_letters_at_a_time() {
    for MovingPicture { design, .. } in MOVING_PICTURES {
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
            s.frozen = false;
            s.pixel = design::pixel::Own::default();
            s.ascii = design::ascii::Own::default();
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
        rt.update(|s, _| s.open(Page::Settings));
        assert_eq!(pictures_in_a_second(&mut rt), 0, "{design}: under the settings");
        rt.update(|s, _| assert!(s.back()));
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
