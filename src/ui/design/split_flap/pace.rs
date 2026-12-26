#[derive(Debug, PartialEq)]
pub struct Pace {
    pub seconds_of_a_turn: f32,
    pub shows_faces_in_between: bool,
    pub every_row_later: f32,
    pub latest_row: f32,
    pub from_left_to_right: f32,
    pub uneven: f32,
    pub wall_waits: f32,
    pub wall_swings: f32,
}

pub const OPENING: Pace = CHANGING;

pub const CHANGING: Pace = Pace {
    seconds_of_a_turn: 0.10,
    shows_faces_in_between: true,
    every_row_later: 0.016,
    latest_row: 0.30,
    from_left_to_right: 0.09,
    uneven: 0.06,
    wall_waits: 0.45,
    wall_swings: 0.42,
};

pub const SLIDING: Pace = Pace {
    seconds_of_a_turn: 0.12,
    shows_faces_in_between: false,
    every_row_later: 0.0,
    latest_row: 0.0,
    from_left_to_right: 0.0,
    uneven: 0.0,
    ..CHANGING
};
