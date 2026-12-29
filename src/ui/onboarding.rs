use super::app::{State, Step};
use super::bar;
use super::hand::INTRODUCTION;
use super::parts::Icon;
use super::sky::Look;
use super::theme::Theme;
use crate::barry::{Level, Scene};
use crate::place::Place;
use crate::units::SetOfUnits;
use crate::weather::Source;
use rune::{Cx, El, ScrollSpec, col, el, row};

pub fn view(s: &State, cx: &Cx<State>, step: Step) -> El {
    let t = &s.theme(cx);
    let [top, _, bottom, _] = cx.safe_area();
    let width = cx.window_size().0;
    let room = width - 48.0;
    let look = Look::sample(Scene::Night);
    let (number, content, next) = match step {
        Step::Level => (0, level(s, t, room), Some(t.button("Next", |s, _| s.step = Some(Step::Place)))),
        Step::Place => {
            let keep = |place: &Place| t.button(&format!("Keep {}", place.name), |s, _| s.step = Some(Step::Source));
            let next_if_picked_before = s.place().map(keep);
            (1, place(s, t, room), next_if_picked_before)
        }
        Step::Source => (2, source(s, t), Some(t.button("Show me the weather", |s, _| s.finish_onboarding()))),
    };
    let dots = row().gap(8.0).items_center().children((0..3).map(|i| {
        el().size(if i == number { 22.0 } else { 8.0 }, 8.0).radius(4.0).fill(if i == number {
            t.ink.into()
        } else {
            t.soft_ink(0.35)
        })
    }));
    let back = if number > 0 {
        t.icon_button(Icon::Back, "Back", |s, _| {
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

fn level(s: &State, t: &Theme, room: f32) -> El {
    let hello =
        INTRODUCTION.remark("I'm Barry. I used to do the weather on television.", [room, 130.0], 1.55, t.ink.into());
    let choices = Level::ALL.map(|level| {
        t.choice(level.name(), level.about(), s.level() == level, move |s, _| {
            s.settings.level = level;
        })
    });
    col()
        .gap(9.0)
        .child(hello)
        .child(el().h(4.0))
        .child(t.heading("How rude should he be?"))
        .children(t.options(choices))
        .child(t.note(&format!(
            "Rain, {}: \u{201c}{}\u{201d}",
            s.level().name().to_lowercase(),
            s.level().line_about_ordinary_rain()
        )))
}

fn place(s: &State, t: &Theme, room: f32) -> El {
    let ask = match s.level() {
        Level::OnAir => "Now, where in the world are you?",
        Level::OffAir => "Right. Where the hell are you?",
        Level::Drunk => "Where the fuck are you? Where the fuck am I?",
        Level::Fired => "Where do you live? I'm not allowed to write it down.",
    };
    let below = if s.search.is_typing() {
        bar::found(s, t, State::add_place)
    } else {
        col().w_full().gap(6.0).child(bar::locate_button(s, t)).child(t.note(
            "Your rough location stays on this phone. Only the forecast source you pick next is asked about it, \
             to the nearest kilometre.",
        ))
    };
    col()
        .gap(14.0)
        .child(INTRODUCTION.remark(ask, [room, 130.0], 1.55, t.ink.into()))
        .child(bar::search_field(s, t))
        .child(below)
}

fn source(s: &State, t: &Theme) -> El {
    let country = s.place().map_or("", |p| p.country_code.as_str());
    let works_there = |source: &Source| *source != Source::Nws || country == "US";
    let sources = Source::ALL.into_iter().filter(works_there).map(|source| {
        t.choice(source.name(), source.about(), s.settings.source == source, move |s, _| s.set_source(source))
    });
    col()
        .gap(9.0)
        .child(t.heading("Whose forecast?"))
        .child(t.note("They are all free and need no account. One is used at a time."))
        .children(t.options(sources))
        .child(el().h(6.0))
        .child(t.heading("Units"))
        .child(units(s, t))
        .child(el().h(6.0))
        .child(t.print("All of this can be changed in settings.", 14.5, 400.0, t.soft_ink(0.78)).wrap().w_full())
}

pub fn units(s: &State, t: &Theme) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(
            row().w_full().flex_wrap().gaps(8.0, 8.0).children(
                SetOfUnits::ALL
                    .map(|set| t.chip(set.name(), s.units() == set.units(), move |s, _| s.use_the_set_of_units(set))),
            ),
        )
        .child(t.note(&s.units().about_with_the_name_of_their_set()))
}
