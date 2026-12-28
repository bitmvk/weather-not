use super::hand::{HANDS, Hand, PRINT};
use crate::barry::{Briefing, Facts, Level, SplitMix64, Spoken, lines};
use crate::net::Error;
use crate::place::Place;
use crate::units::{Units, UnixSeconds};
use crate::weather::Forecast;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Story {
    Weather(Box<Briefing>),
    Loading,
    NotCovered,
    Offline,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct News {
    pub story: Story,
    pub level: Level,
}

impl News {
    pub fn about(
        known: Option<(&Place, &Forecast)>,
        failure: Option<&Error>,
        units: Units,
        time: UnixSeconds,
        level: Level,
    ) -> News {
        let story = match (known, failure) {
            (Some((place, forecast)), _) => Story::Weather(Box::new(Briefing::new(forecast, place, units, time))),
            (None, None) => Story::Loading,
            (None, Some(Error::NotCovered)) => Story::NotCovered,
            (None, Some(_)) => Story::Offline,
        };
        News { story, level }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk {
    news: Option<News>,
    pub script: Spoken,
    pub hand: usize,
    pub writing: u64,
    #[serde(skip)]
    pub random: SplitMix64,
}

impl Default for Desk {
    fn default() -> Desk {
        let mut random = SplitMix64::seeded_by_the_clock();
        Desk::in_the_hand(random.below(HANDS.len()), random)
    }
}

impl Desk {
    pub fn in_the_hand(hand: usize, random: SplitMix64) -> Desk {
        Desk { news: None, script: Spoken::default(), hand, writing: 1, random }
    }

    pub fn forget_the_news_and_draw_from(&mut self, random: SplitMix64) {
        (self.news, self.random) = (None, random);
    }

    pub fn keep_up(&mut self, news: News) -> bool {
        if self.news.as_ref() == Some(&news) {
            return false;
        }
        self.script = self.words_about(&news);
        self.news = Some(news);
        self.change_hand();
        true
    }

    pub fn keep_up_in_the_same_hand(&mut self, news: News) -> bool {
        let hand = self.hand;
        let is_news = self.keep_up(news);
        self.hand = hand;
        is_news
    }

    fn words_about(&mut self, News { story, level }: &News) -> Spoken {
        let sayings = match story {
            Story::Weather(briefing) => return briefing.headline(*level, &self.script.head, &mut self.random),
            Story::Loading => lines::LOADING,
            Story::NotCovered => lines::NOT_COVERED,
            Story::Offline => lines::OFFLINE,
        };
        let first = sayings.at(*level).next().and_then(|saying| saying.fill(&Facts::default()));
        first.unwrap_or_default()
    }

    pub fn change_hand(&mut self) {
        let step = 1 + self.random.below(HANDS.len() - 1);
        self.hand = (self.hand + step) % HANDS.len();
        self.writing += 1;
    }
}

pub fn hand(index: usize, always_print: bool) -> &'static Hand {
    if always_print { &PRINT } else { &HANDS[index % HANDS.len()] }
}
