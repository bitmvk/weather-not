#[derive(Default)]
pub struct Typist {
    words: String,
    typed: usize,
}

impl Typist {
    pub fn is_typing(&self) -> bool {
        self.typed < self.words.chars().count()
    }

    pub fn types_on(&mut self) -> bool {
        const LETTERS_IN_A_BEAT: usize = 2;
        let is_typing = self.is_typing();
        self.typed = self.typed.saturating_add(LETTERS_IN_A_BEAT);
        is_typing
    }

    pub fn letters_typed_of(&mut self, words: String, is_typing: bool) -> usize {
        if words != self.words {
            (self.words, self.typed) = (words, 0);
        }
        if !is_typing {
            self.typed = usize::MAX;
        }
        self.typed
    }
}

pub fn typed_in_rows(rows: &[String], letters: usize) -> impl Iterator<Item = String> {
    let mut left = letters;
    rows.iter().map(move |row| {
        let typed = row.chars().take(left).collect();
        left = left.saturating_sub(row.chars().count());
        typed
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_stand_still_are_all_there() {
        let mut typist = Typist::default();
        assert_eq!(typist.letters_typed_of("Rain".into(), true), 0);
        assert!(typist.types_on() && typist.types_on() && !typist.types_on());
        assert_eq!(typist.letters_typed_of("Rain".into(), false), usize::MAX);
        assert!(!typist.types_on());
    }

    #[test]
    fn letters_are_typed_row_after_row() {
        let rows = ["Rain".to_owned(), "by tea".to_owned()];
        assert_eq!(typed_in_rows(&rows, 6).collect::<Vec<_>>(), ["Rain", "by"]);
        assert_eq!(typed_in_rows(&rows, usize::MAX).collect::<Vec<_>>(), rows);
    }
}
