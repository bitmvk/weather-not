//! The first-run questions: how rude, where, and whose forecast.

use super::app::{State, Step};
use super::bar;
use super::forecast::taste;
use super::hand::HANDS;
use super::palette::WHITE;
use super::parts::{Icon, button, chip, choice, heading, icon_button, note, print};
use super::sky::Look;
use crate::barry::{Level, Scene};
use crate::units::Units;
use crate::weather::Source;
use rune::{Cx, El, ScrollSpec, col, el, row};

pub fn view(s: &State, cx: &Cx<State>, step: Step) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let width = cx.window_size().0;
    let room = width - 48.0;
    let look = Look::sample(Scene::Night);
    let (number, content, next) = match step {
        Step::Level => (0, level(s, room), Some(button("Next", true, |s, _| s.step = Some(Step::Place)))),
        Step::Place => {
            // Coming back to this step with a place already picked needs a way forward.
            let next = s.place().map(|p| button(&format!("Keep {}", p.name), true, |s, _| s.step = Some(Step::Source)));
            (1, place(s, room), next)
        }
        Step::Source => (2, source(s), Some(button("Show me the weather", true, |s, _| s.finish_onboarding()))),
    };
    let dots = row().gap(8.0).items_center().children((0..3).map(|i| {
        el().size(if i == number { 22.0 } else { 8.0 }, 8.0).radius(4.0).fill(WHITE.alpha(if i == number {
            1.0
        } else {
            0.35
        }))
    }));
    let back = if number > 0 {
        icon_button(Icon::Back, "Back", |s, _| {
            s.back();
        })
    } else {
        el().size(12.0, 52.0)
    };
    let foot = col().w_full().px(24.0).pt(12.0).pb(bottom.max(cx.keyboard_inset()) + 16.0).children(next);
    el().w_full().h_full().child(look.draw(!cx.is_reduced_motion())).child(
        col()
            .w_full()
            .h_full()
            .absolute(0.0, 0.0)
            .child(
                row()
                    .w_full()
                    .pt(top + 6.0)
                    .pl(8.0)
                    .pr(24.0)
                    .items_center()
                    .child(back)
                    .child(el().grow(1.0))
                    .child(dots),
            )
            .child(
                col()
                    .key(format!("step{number}"))
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(content.w_full().px(24.0).pt(6.0).pb(12.0)),
            )
            .child(foot),
    )
}

fn level(s: &State, room: f32) -> El {
    // One steady hand here: first impressions, and it has to be read.
    let hand = &HANDS[4];
    let hello = hand.remark("I'm Barry. I used to do the weather on television.", [room, 130.0], 1.55, WHITE.into());
    let choices = Level::ALL.map(|level| {
        choice(level.name(), level.about(), s.level() == level, move |s, _| {
            s.settings.level = level;
            s.lines_level = level;
        })
    });
    col()
        .gap(9.0)
        .child(hello)
        .child(el().h(4.0))
        .child(heading("How rude should he be?"))
        .children(choices)
        .child(note(&format!("Rain, {}: \u{201c}{}\u{201d}", s.level().name().to_lowercase(), taste(s.level()))))
}

fn place(s: &State, room: f32) -> El {
    let ask = match s.level() {
        Level::OnAir => "Now, where in the world are you?",
        Level::OffAir => "Right. Where the hell are you?",
        Level::Drunk => "Where the fuck are you? Where the fuck am I?",
        Level::Fired => "Where do you live? I'm not allowed to write it down.",
    };
    let typing = !s.search.text.text.trim().is_empty();
    let below = if typing {
        bar::found(s)
    } else {
        col().w_full().gap(6.0).child(bar::locate_button(s)).child(note(
            "Your rough location stays on this phone. Only the forecast source you pick next is asked about it, \
             to the nearest kilometre.",
        ))
    };
    col()
        .gap(14.0)
        .child(HANDS[4].remark(ask, [room, 130.0], 1.55, WHITE.into()))
        .child(
            bar::field(&s.search.text, "Find a city", |s| &mut s.search.text)
                .on_submit(|s: &mut State, _: &mut rune::Tx| s.search_now()),
        )
        .child(below)
}

fn source(s: &State) -> El {
    let country = s.place().map_or("", |p| p.country.as_str());
    // Offering a source that cannot work here would only end in an error.
    let sources = Source::ALL.into_iter().filter(|&source| source != Source::Nws || country == "US").map(|source| {
        choice(source.name(), source.about(), s.settings.source == source, move |s, _| s.set_source(source))
    });
    col()
        .gap(9.0)
        .child(heading("Whose forecast?"))
        .child(note("They are all free and need no account. One is used at a time."))
        .children(sources)
        .child(el().h(6.0))
        .child(heading("Units"))
        .child(units(s))
        .child(el().h(6.0))
        .child(print("All of this can be changed in settings.", 14.5, 400.0, WHITE.alpha(0.78)))
}

/// The three sets of units.
pub fn units(s: &State) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(
            row().gap(8.0).children(
                Units::ALL.map(|units| chip(units.name(), s.units() == units, move |s, _| s.set_units(units))),
            ),
        )
        .child(note(s.units().about()))
}
