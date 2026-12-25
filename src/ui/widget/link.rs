use crate::place::Place;
use crate::units::UnixSeconds;

const APP: &str = "weathernot://";
const BEFORE_THE_KEY_OF_THE_PLACE: &str = "?at=";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    Open,
    Hour(UnixSeconds),
    Day(UnixSeconds),
    Alerts,
    Setup(i32),
}

impl Tap {
    pub fn link(self) -> String {
        match self {
            Tap::Open => format!("{APP}open"),
            Tap::Hour(time) => format!("{APP}hour/{time}"),
            Tap::Day(start) => format!("{APP}day/{start}"),
            Tap::Alerts => format!("{APP}alerts"),
            Tap::Setup(id) => format!("{APP}widget/{id}"),
        }
    }

    pub fn link_in(self, place: Option<&Place>) -> String {
        let at = place.map_or(String::new(), |place| format!("{BEFORE_THE_KEY_OF_THE_PLACE}{}", place.key()));
        self.link() + &at
    }

    pub(super) fn read(link: &str) -> Option<Tap> {
        let link = link.strip_prefix(APP)?;
        match link.split_once('/') {
            None if link == "open" => Some(Tap::Open),
            None if link == "alerts" => Some(Tap::Alerts),
            Some(("hour", time)) => time.parse().ok().map(Tap::Hour),
            Some(("day", start)) => start.parse().ok().map(Tap::Day),
            Some(("widget", id)) => id.parse().ok().map(Tap::Setup),
            _ => None,
        }
    }
}

type KeyOfAPlace<'a> = &'a str;

pub fn read_link(link: &str) -> Option<(Tap, Option<KeyOfAPlace<'_>>)> {
    let (link, key) =
        link.split_once(BEFORE_THE_KEY_OF_THE_PLACE).map_or((link, None), |(link, key)| (link, Some(key)));
    Some((Tap::read(link)?, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_say_what_they_do() {
        for tap in [Tap::Open, Tap::Hour(1_790_000_000), Tap::Day(1_790_000_000), Tap::Alerts, Tap::Setup(12)] {
            assert_eq!(read_link(&tap.link()), Some((tap, None)));
            assert_eq!(read_link(&format!("{}?at=48.85_2.35", tap.link())), Some((tap, Some("48.85_2.35"))));
        }
        for link in ["", "weathernot://", "weathernot://hour/", "weathernot://hour/soon", "https://hour/1"] {
            assert_eq!(read_link(link), None, "{link}");
        }
    }
}
