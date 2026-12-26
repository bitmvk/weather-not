#[derive(Debug, PartialEq)]
pub struct Pace {
    pub seconds_of_a_turn: f32,
    pub shows_signs_in_between: bool,
    pub every_line_later: f32,
    pub latest_line: f32,
    pub from_left_to_right: f32,
    pub uneven: f32,
}

pub const CHANGING: Pace = Pace {
    seconds_of_a_turn: 0.10,
    shows_signs_in_between: true,
    every_line_later: 0.016,
    latest_line: 0.30,
    from_left_to_right: 0.09,
    uneven: 0.06,
};

const ALL_AT_ONCE: Pace = Pace {
    seconds_of_a_turn: 0.0,
    shows_signs_in_between: false,
    every_line_later: 0.0,
    latest_line: 0.0,
    from_left_to_right: 0.0,
    uneven: 0.0,
};

pub const SLIDING: Pace = Pace { seconds_of_a_turn: 0.12, ..ALL_AT_ONCE };

pub const BEATING: Pace = Pace { seconds_of_a_turn: 0.16, uneven: 0.05, ..ALL_AT_ONCE };
