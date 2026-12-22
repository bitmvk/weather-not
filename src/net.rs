//! Plain HTTPS requests. Every call blocks, so call these from a background task only.

use serde::de::DeserializeOwned;
use std::sync::OnceLock;
use std::time::Duration;
use ureq::Body;
use ureq::http::Response;

/// Names the app and nothing about the person using it. MET Norway and the US weather service
/// refuse requests without a name.
const USER_AGENT: &str = concat!("weather-not/", env!("CARGO_PKG_VERSION"), " (open source Android app)");

/// Why a forecast or search could not be fetched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No connection, or the server took too long.
    Offline,
    /// The source has no forecast for this place.
    NotCovered,
    /// The source answered with something unusable.
    Bad(String),
}

/// A parsed answer, and when the server says a newer one may exist (Unix seconds).
pub struct Answer<T> {
    pub body: T,
    pub expires: Option<i64>,
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(25)))
            .user_agent(USER_AGENT)
            .build()
            .into()
    })
}

/// Asks for `url`, or for a range of its bytes with the last one included.
fn call(url: &str, range: Option<(u64, u64)>) -> Result<Response<Body>, Error> {
    let ask = || {
        let request = agent().get(url);
        match range {
            Some((from, to)) => request.header("range", format!("bytes={from}-{to}")).call(),
            None => request.call(),
        }
    };
    let mut answer = ask();
    // The US weather service in particular fails now and then and works a moment later.
    if matches!(answer, Err(ureq::Error::StatusCode(500..=599))) {
        std::thread::sleep(Duration::from_secs(1));
        answer = ask();
    }
    answer.map_err(|error| match error {
        ureq::Error::StatusCode(404) => Error::NotCovered,
        ureq::Error::StatusCode(code) => Error::Bad(format!("The server answered {code}")),
        _ => Error::Offline,
    })
}

/// Fetches `url` and reads it as JSON.
pub fn get<T: DeserializeOwned>(url: &str) -> Result<Answer<T>, Error> {
    let mut answer = call(url, None)?;
    let expires = answer
        .headers()
        .get("expires")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| jiff::fmt::rfc2822::parse(value).ok())
        .map(|time| time.timestamp().as_second());
    let body = answer.body_mut().read_json().map_err(|error| Error::Bad(error.to_string()))?;
    Ok(Answer { body, expires })
}

/// Fetches a file, or part of one: from the first byte to the last, which is included.
pub fn file(url: &str, range: Option<(u64, u64)>) -> Result<Vec<u8>, Error> {
    // The connection can also break half-way.
    call(url, range)?.body_mut().read_to_vec().map_err(|_| Error::Offline)
}

/// Escapes text for use in a query string.
pub fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
