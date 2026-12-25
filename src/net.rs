use crate::units::UnixSeconds;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::sync::OnceLock;
use std::time::Duration;
use ureq::Body;
use ureq::http::Response;

const TIMEOUT: Duration = Duration::from_secs(25);
const PAUSE_BEFORE_ASKING_A_FAILING_SERVER_AGAIN: Duration = Duration::from_secs(1);
const USER_AGENT_THAT_MET_NORWAY_AND_NWS_REQUIRE: &str =
    concat!("weather-not/", env!("CARGO_PKG_VERSION"), " (open source Android app)");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Error {
    Offline(String),
    NotCovered,
    Bad(String),
}

impl Error {
    pub fn empty_forecast() -> Error {
        Error::Bad("The forecast was empty".into())
    }
}

pub struct Answer<T> {
    pub body: T,
    pub expires: Option<UnixSeconds>,
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .user_agent(USER_AGENT_THAT_MET_NORWAY_AND_NWS_REQUIRE)
            .build()
            .into()
    })
}

fn call(url: &str) -> Result<Response<Body>, Error> {
    let ask = || agent().get(url).call();
    let mut answer = ask();
    if matches!(answer, Err(ureq::Error::StatusCode(500..=599))) {
        std::thread::sleep(PAUSE_BEFORE_ASKING_A_FAILING_SERVER_AGAIN);
        answer = ask();
    }
    answer.map_err(|error| match error {
        ureq::Error::StatusCode(404) => Error::NotCovered,
        ureq::Error::StatusCode(code) => Error::Bad(format!("The server answered {code}")),
        error => Error::Offline(error.to_string()),
    })
}

pub fn get<T: DeserializeOwned>(url: &str) -> Result<Answer<T>, Error> {
    let mut answer = call(url)?;
    let expires = answer
        .headers()
        .get("expires")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| jiff::fmt::rfc2822::parse(value).ok())
        .map(|time| time.timestamp().as_second());
    let body = answer.body_mut().read_json().map_err(|error| Error::Bad(error.to_string()))?;
    Ok(Answer { body, expires })
}

pub fn file(url: &str) -> Result<Vec<u8>, Error> {
    let broken_half_way = |error: ureq::Error| Error::Offline(error.to_string());
    call(url)?.body_mut().read_to_vec().map_err(broken_half_way)
}

pub fn escape_for_query(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_agent_names_the_app_and_nobody_who_uses_it() {
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            USER_AGENT_THAT_MET_NORWAY_AND_NWS_REQUIRE,
            format!("weather-not/{version} (open source Android app)")
        );
    }

    #[test]
    fn a_query_is_escaped_byte_by_byte() {
        assert_eq!(escape_for_query("São Tomé & Co"), "S%C3%A3o%20Tom%C3%A9%20%26%20Co");
    }
}
