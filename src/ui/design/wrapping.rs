pub fn wrap(words: &str, columns: usize) -> Vec<String> {
    const SPACE: f32 = 1.0;
    let words = words.split_whitespace().map(|word| (word, word.chars().count() as f32));
    wrap_within(words, SPACE, columns as f32)
}

pub fn wrap_within<'a>(words: impl IntoIterator<Item = (&'a str, f32)>, space: f32, room: f32) -> Vec<String> {
    let (mut rows, mut used): (Vec<String>, f32) = (Vec::new(), 0.0);
    for (word, long) in words {
        match rows.last_mut() {
            Some(row) if used + space + long <= room => {
                row.push(' ');
                row.push_str(word);
                used += space + long;
            }
            _ => {
                rows.push(word.to_owned());
                used = long;
            }
        }
    }
    rows
}

pub fn wrap_evenly(words: &str, columns: usize) -> Vec<String> {
    let rows = wrap(words, columns).len();
    let narrowest = (1..=columns).find(|&columns| wrap(words, columns).len() <= rows).unwrap_or(columns);
    let longest_word = words.split_whitespace().map(|word| word.chars().count()).max().unwrap_or(0);
    wrap(words, narrowest.max(longest_word).min(columns))
}

pub fn after_a_comma(note: &str) -> String {
    match note.split_at_checked(1) {
        Some((first, rest)) if rest.chars().all(|c| c.is_lowercase() || c == ' ') => first.to_lowercase() + rest,
        _ => note.to_owned(),
    }
}

pub fn starting_with_a_capital(name: &str) -> String {
    let is_a_unit_with_letters_of_its_own = name.chars().any(char::is_uppercase);
    if is_a_unit_with_letters_of_its_own { name.to_owned() } else { name[..1].to_uppercase() + &name[1..] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_longer_than_a_row_gets_one_to_itself() {
        assert_eq!(wrap("a thunderstorm by  tea", 8), ["a", "thunderstorm", "by tea"]);
    }

    #[test]
    fn a_note_begins_small_after_a_comma_and_a_unit_keeps_its_letters() {
        assert_eq!(["Very high", "km/h", "GMT"].map(after_a_comma), ["very high", "km/h", "GMT"]);
    }

    #[test]
    fn no_word_is_left_alone_on_the_last_row() {
        assert_eq!(
            wrap_evenly("It's not stopping. Buy a boat, dammit.", 34),
            ["It's not stopping.", "Buy a boat, dammit."]
        );
        assert_eq!(wrap_evenly("thunderstorms", 5), ["thunderstorms"]);
    }
}
