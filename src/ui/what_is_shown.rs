use super::app::{Page, State};
use super::parts::FeltPress;
use super::theme::{Choice, Theme, Tick};
use crate::report::{Report, name_of_a_fact};
use crate::shown::{Fact, FactsToChooseFrom, FactsToShow, PlaceForFacts, Shown};
use crate::weather::Hour;
use rune::{Anim, Cx, Drag, El, Haptic, Phase, Tx, col, el};

const NOT_GIVEN: &str = "Not given";

pub struct HeldFact {
    place: PlaceForFacts,
    fact: Fact,
    began_at: usize,
    lands_at: usize,
    moved_by: f32,
    from_row_to_row: f32,
    shown_before: Shown,
}

impl HeldFact {
    fn follow(&mut self, finger_moved_by: f32, rows: usize) {
        const ROWS_BEYOND_ITS_PLACE_BEFORE_IT_LANDS_IN_THE_NEXT: f32 = 0.6;
        let began_at = self.began_at as f32;
        let last = rows as f32 - 1.0;
        let rows_moved = (finger_moved_by / self.from_row_to_row).clamp(-began_at, last - began_at);
        self.moved_by = rows_moved * self.from_row_to_row;
        let is_at = began_at + rows_moved;
        if (is_at - self.lands_at as f32).abs() > ROWS_BEYOND_ITS_PLACE_BEFORE_IT_LANDS_IN_THE_NEXT {
            self.lands_at = is_at.round() as usize;
        }
    }

    fn is_away(&self) -> bool {
        self.lands_at != self.began_at
    }

    fn row_is_moved_by(&self, row: usize) -> f32 {
        if row == self.began_at {
            self.moved_by
        } else if (self.began_at + 1..=self.lands_at).contains(&row) {
            -self.from_row_to_row
        } else if (self.lands_at..self.began_at).contains(&row) {
            self.from_row_to_row
        } else {
            0.0
        }
    }

    fn move_row(&self, row: usize, view: El) -> Choice {
        let view = view.offset(0.0, self.row_is_moved_by(row));
        if row == self.began_at { Choice::held(view.raise().offset_motion(Anim::INSTANT)) } else { view.into() }
    }
}

impl PlaceForFacts {
    fn title(self) -> &'static str {
        match self {
            PlaceForFacts::TheHours => "The hours",
            PlaceForFacts::AnOpenHour => "An open hour",
            PlaceForFacts::BelowTheWeek => "Below the week",
            PlaceForFacts::ADaysPage => "On a day\u{2019}s page",
        }
    }

    fn note(self) -> String {
        let most = self.most();
        match self {
            PlaceForFacts::TheHours => {
                format!("Up to {most}, in this order. The time, the temperature and its line are always there.")
            }
            PlaceForFacts::AnOpenHour => {
                format!("Up to {most}, in this order. The sky, the rain and the likely range are always there.")
            }
            PlaceForFacts::BelowTheWeek | PlaceForFacts::ADaysPage => "In this order. As many as you like.".to_owned(),
        }
    }

    fn words_for_no_facts(self) -> &'static str {
        match self {
            PlaceForFacts::TheHours | PlaceForFacts::AnOpenHour => "Nothing more",
            PlaceForFacts::BelowTheWeek | PlaceForFacts::ADaysPage => "Nothing",
        }
    }
}

pub fn places(s: &State, cx: &Cx<State>) -> El {
    let t = &s.theme(cx);
    let report = s.report();
    let row = |place: PlaceForFacts| {
        let shown = facts_to_choose_from(s, report.as_ref(), place).shown;
        t.link_and_about(place.title(), &in_a_sentence(place, &shown), move |s, _| s.open(Page::WhatIsShown(place)))
    };
    let rows = t.options(PlaceForFacts::ALL.map(row));
    t.page(cx, "What is shown", "places for facts", col().gap(t.between_options()).children(rows))
}

fn in_a_sentence(place: PlaceForFacts, facts: &[Fact]) -> String {
    let names = facts.iter().map(|&fact| name_of_a_fact(fact, place));
    let after_a_comma = |name: &str| if name.starts_with("UV") { name.to_owned() } else { with_a_small_letter(name) };
    let names = names.enumerate().map(|(i, name)| if i == 0 { name.to_owned() } else { after_a_comma(name) });
    let names: Vec<String> = names.collect();
    if names.is_empty() { place.words_for_no_facts().to_owned() } else { names.join(", ") }
}

fn with_a_small_letter(name: &str) -> String {
    let (first, rest) = name.split_at(1);
    first.to_lowercase() + rest
}

fn facts_to_choose_from(s: &State, report: Option<&Report>, place: PlaceForFacts) -> FactsToChooseFrom {
    let is_known = |fact| report.is_none_or(|report| report.value_right_now(place, fact).is_some());
    let shown = s.held_fact.as_ref().map_or(&s.settings.shown, |held| &held.shown_before);
    shown.facts_to_choose_from(place, is_known)
}

pub fn page(s: &State, cx: &Cx<State>, place: PlaceForFacts) -> El {
    let t = &s.theme(cx);
    let report = s.report();
    let facts = facts_to_choose_from(s, report.as_ref(), place);
    let value = |fact| match &report {
        Some(report) => report.value_right_now(place, fact).unwrap_or(NOT_GIVEN.to_owned()),
        None => String::new(),
    };
    let held = s.held_fact.as_ref().filter(|held| held.place == place);
    let tick = |fact: Fact, has_room: bool, handle: Option<El>, facts_after_a_tap: FactsToShow| {
        let is_on = facts.shown.contains(&fact);
        let is_held = held.is_some_and(|held| held.fact == fact);
        let tick = Tick { title: name_of_a_fact(fact, place), value: &value(fact), is_on, has_room, is_held };
        t.row_to_tick(tick, handle, move |s, _| {
            if has_room {
                s.show_facts(place, facts_after_a_tap.clone());
            }
        })
        .key(format!("{fact:?}"))
    };
    let shown = facts.shown.iter().enumerate().map(|(i, &fact)| {
        let handle = (facts.shown.len() > 1).then(|| handle(t, place, &facts, i));
        let row = tick(fact, true, handle, facts.without(fact));
        match held {
            Some(held) => held.move_row(i, row),
            None => row.into(),
        }
    });
    let not_shown = facts.not_shown.iter().map(|&fact| tick(fact, facts.has_room, None, facts.with(fact)));
    let example = report.as_ref().filter(|_| place == PlaceForFacts::TheHours).map(|report| {
        let hours = (s.design().example_of_the_hours)(s, cx, report, hours_for_an_example(&report.ahead));
        el().mx(-t.margin).key("example").inert().child(hours)
    });
    let is_chosen = matches!(s.settings.shown.at(place), FactsToShow::Chosen(_));
    let heading_of_the_rest = if facts.has_room { "Not shown" } else { "Not shown. Take one away first" };
    let content = col()
        .gap(26.0)
        .children(example)
        .child(
            t.section(if facts.shown.is_empty() { place.words_for_no_facts() } else { "Shown" })
                .children(t.options(shown))
                .child(t.note(&place.note())),
        )
        .children((!facts.not_shown.is_empty()).then(|| t.section(heading_of_the_rest).children(t.options(not_shown))))
        .children(
            is_chosen.then(|| t.button("Back to the usual", move |s, _| s.show_facts(place, FactsToShow::TheUsual))),
        );
    t.page(cx, place.title(), "what is shown", content)
}

fn hours_for_an_example(ahead: &[Hour]) -> &[Hour] {
    const AFTER_THE_HOUR_THAT_SAYS_NOW: usize = 6;
    const HOURS: usize = 3;
    ahead.get(AFTER_THE_HOUR_THAT_SAYS_NOW..AFTER_THE_HOUR_THAT_SAYS_NOW + HOURS).unwrap_or(ahead)
}

fn handle(t: &Theme, place: PlaceForFacts, facts: &FactsToChooseFrom, i: usize) -> El {
    const WIDTH: f32 = 54.0;
    let name = name_of_a_fact(facts.shown[i], place);
    let (after_a_tap, direction) = if i == 0 { (1, "down") } else { (i - 1, "up") };
    let moved_by_a_tap = facts.moved(i, after_a_tap);
    let (fact, facts, between_rows) = (facts.shown[i], facts.clone(), t.between_options());
    let line = || el().size(18.0, 2.0).radius(1.0).fill(t.soft_ink(0.6));
    el().w(WIDTH)
        .center()
        .role("button")
        .label(format!("Move {name} {direction}"))
        .pick(move |s, tx| {
            s.show_facts(place, moved_by_a_tap.clone());
            tx.animated();
        })
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            let is_held_by_another_finger = s.held_fact.as_ref().is_some_and(|held| held.fact != fact);
            if is_held_by_another_finger || drag.phase == Phase::Down {
                return tx.live_only();
            }
            if drag.phase == Phase::Move {
                let held = s.held_fact.get_or_insert_with(|| HeldFact {
                    place,
                    fact,
                    began_at: i,
                    lands_at: i,
                    moved_by: 0.0,
                    from_row_to_row: drag.h + between_rows,
                    shown_before: s.settings.shown.clone(),
                });
                let landed_at = held.lands_at;
                held.follow(drag.dy, facts.shown.len());
                if held.lands_at != landed_at {
                    s.settings.shown = held.shown_before.clone();
                    if held.is_away() {
                        s.settings.shown.show(place, facts.moved(held.began_at, held.lands_at));
                    }
                    tx.haptic(Haptic::Selection);
                }
            } else if let Some(held) = s.held_fact.take()
                && held.is_away()
            {
                if drag.cancelled() {
                    s.settings.shown = held.shown_before;
                }
                s.settings.save();
            }
            tx.animated();
        })
        .child(col().gap(4.0).child(line()).child(line()).child(line()))
}
