use super::*;
use crate::ui::parts::family;

#[test]
fn a_severe_warning_is_in_plain_print_on_every_page() {
    let mut rt = open_in("pixel", "warning");
    let family_of_the_title = |rt: &Runtime<State>| {
        let is_title = |e: &rune::ElementInfo| e.text.as_deref() == Some("Winter Storm Warning");
        let mut titles = rt.elements().into_iter().filter(is_title);
        titles.next_back().and_then(|title| title.text_style).and_then(|style| style.family)
    };
    wait(&mut rt, 2);
    assert_eq!(family_of_the_title(&rt).as_deref(), Some(family::PRINT), "on the forecast");
    rt.update(|s, _| s.open(Page::Alerts));
    wait(&mut rt, 60);
    assert_eq!(family_of_the_title(&rt).as_deref(), Some(family::PRINT), "on the page of the warnings");
}
