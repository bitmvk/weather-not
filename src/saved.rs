use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum Saved<T> {
    Known(T),
    OfALaterVersion(IgnoredAny),
}

impl<T> Saved<T> {
    fn known(self) -> Option<T> {
        match self {
            Saved::Known(value) => Some(value),
            Saved::OfALaterVersion(IgnoredAny) => None,
        }
    }
}

pub fn if_this_version_knows_it<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    from: D,
) -> Result<Option<T>, D::Error> {
    let saved: Option<Saved<T>> = Deserialize::deserialize(from)?;
    Ok(saved.and_then(Saved::known))
}

pub fn only_what_this_version_knows<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    from: D,
) -> Result<Option<Vec<T>>, D::Error> {
    let saved: Option<Vec<Saved<T>>> = Deserialize::deserialize(from)?;
    Ok(saved.map(|all| all.into_iter().filter_map(Saved::known).collect()))
}
