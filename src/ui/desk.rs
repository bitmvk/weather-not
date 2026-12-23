//! Barry's desk: what he was told about the weather, what he wrote about it, and in which hand. The
//! app has one, and the home screen has another that is kept from one drawing to the next.

use super::hand::{HANDS, Hand, PRINT};
use crate::barry::{self, Briefing, Facts, Level, Random, Script, lines};
use crate::net::Error;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    /// Nothing while there is no forecast.
    pub briefing: Option<Briefing>,
    pub script: Script,
    pub hand: usize,
    /// Counts how often Barry has written, so each time animates and wobbles anew.
    pub writing: u64,
    #[serde(skip)]
    pub random: Random,
}

impl Default for Desk {
    fn default() -> Desk {
        let mut random = Random::new();
        let hand = random.below(HANDS.len());
        Desk { briefing: None, script: Script::default(), hand, writing: 1, random }
    }
}

impl Desk {
    /// Has Barry write about what he was told, or about why he was told nothing.
    pub fn write(&mut self, level: Level, error: Option<&Error>) {
        self.script = match &self.briefing {
            Some(briefing) => briefing.write(level, &self.script, &mut self.random),
            None => {
                let table = match error {
                    None => &lines::LOADING,
                    Some(Error::NotCovered) => &lines::NOT_COVERED,
                    Some(_) => &lines::OFFLINE,
                };
                let (head, tail) = barry::fill_say(&table[level as usize][0], &Facts::default()).unwrap_or_default();
                Script { head, tail, ..Script::default() }
            }
        };
        self.change_hand();
    }

    pub fn change_hand(&mut self) {
        let step = 1 + self.random.below(HANDS.len() - 1);
        self.hand = (self.hand + step) % HANDS.len();
        self.writing += 1;
    }
}

/// The hand with this number, unless handwriting is turned off.
pub fn hand(index: usize, always_print: bool) -> &'static Hand {
    // A saved number may be from a version with more hands.
    if always_print { &PRINT } else { &HANDS[index % HANDS.len()] }
}
