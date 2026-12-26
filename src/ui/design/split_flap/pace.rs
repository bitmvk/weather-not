#[derive(Debug, PartialEq)]
pub struct Pace {
    pub seconds_of_a_turn: f32,
    pub shows_signs_in_between: bool,
    pub every_line_later: f32,
    pub latest_line: f32,
    pub from_left_to_right: f32,
    pub uneven: f32,
}

pub const TURNING: Pace = Pace {
    seconds_of_a_turn: 0.11,
    shows_signs_in_between: false,
    every_line_later: 0.045,
    latest_line: 0.30,
    from_left_to_right: 0.05,
    uneven: 0.07,
};

pub const CHANGING: Pace = Pace { shows_signs_in_between: true, ..TURNING };

pub const BEATING: Pace = Pace {
    seconds_of_a_turn: 0.16,
    shows_signs_in_between: false,
    every_line_later: 0.0,
    latest_line: 0.0,
    from_left_to_right: 0.0,
    uneven: 0.05,
};
