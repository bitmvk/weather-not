use crate::Syntax;

pub fn comment_lines(source: &str, syntax: Syntax) -> Vec<usize> {
    let mut lines = match syntax {
        Syntax::Rust => slash_comment_lines(source, DocAttributes::AreComments),
        Syntax::Slash => slash_comment_lines(source, DocAttributes::DoNotExist),
        Syntax::Hash => hash_comment_lines(source, Docstrings::DoNotExist),
        Syntax::Python => hash_comment_lines(source, Docstrings::AreComments),
        Syntax::Xml => xml_comment_lines(source),
    };
    lines.dedup();
    lines
}

struct Cursor {
    chars: Vec<char>,
    at: usize,
    line: usize,
}

impl Cursor {
    fn new(source: &str) -> Cursor {
        Cursor { chars: source.chars().collect(), at: 0, line: 1 }
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.at + offset).copied()
    }

    fn previous(&self) -> Option<char> {
        self.at.checked_sub(1).map(|at| self.chars[at])
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars().enumerate().all(|(i, c)| self.peek(i) == Some(c))
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.at += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn advance_by(&mut self, count: usize) {
        for _ in 0..count {
            self.advance();
        }
    }

    fn skip_line(&mut self) {
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.advance();
        }
    }
}

fn is_identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DocAttributes {
    AreComments,
    DoNotExist,
}

fn slash_comment_lines(source: &str, doc_attributes: DocAttributes) -> Vec<usize> {
    let mut cursor = Cursor::new(source);
    let mut lines = Vec::new();
    while let Some(c) = cursor.peek(0) {
        if cursor.starts_with("//") {
            lines.push(cursor.line);
            cursor.skip_line();
        } else if cursor.starts_with("/*") {
            skip_block_comment(&mut cursor, &mut lines);
        } else if doc_attributes == DocAttributes::AreComments
            && ["#[doc", "#![doc"].iter().any(|start| cursor.starts_with(start))
        {
            lines.push(cursor.line);
            cursor.advance();
        } else if let Some(opening) = raw_string_opening(&cursor) {
            cursor.advance_by(opening.prefix_len + opening.hashes);
            let closing = format!("\"{}", "#".repeat(opening.hashes));
            skip_string(&mut cursor, &closing, Escapes::Ignored, &mut lines);
        } else if c == '"' {
            skip_string(&mut cursor, "\"", Escapes::Honoured, &mut lines);
        } else if c == '\'' {
            skip_char_literal_or_lifetime(&mut cursor);
        } else {
            cursor.advance();
        }
    }
    lines
}

fn skip_block_comment(cursor: &mut Cursor, lines: &mut Vec<usize>) {
    let mut depth = 0;
    while cursor.peek(0).is_some() {
        lines.push(cursor.line);
        if cursor.starts_with("/*") {
            depth += 1;
            cursor.advance_by(2);
        } else if cursor.starts_with("*/") {
            depth -= 1;
            cursor.advance_by(2);
            if depth == 0 {
                return;
            }
        } else {
            cursor.advance();
        }
    }
}

struct RawStringOpening {
    prefix_len: usize,
    hashes: usize,
}

fn raw_string_opening(cursor: &Cursor) -> Option<RawStringOpening> {
    if cursor.previous().is_some_and(is_identifier_char) {
        return None;
    }
    let prefix_len = ["br", "cr", "r"].iter().find(|p| cursor.starts_with(p))?.len();
    let hashes = (prefix_len..).take_while(|&i| cursor.peek(i) == Some('#')).count();
    (cursor.peek(prefix_len + hashes) == Some('"')).then_some(RawStringOpening { prefix_len, hashes })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Escapes {
    Honoured,
    Ignored,
}

fn skip_string(cursor: &mut Cursor, closing: &str, escapes: Escapes, shader_comments: &mut Vec<usize>) {
    cursor.advance();
    let mut at_line_start = false;
    while cursor.peek(0).is_some() && !cursor.starts_with(closing) {
        let c = cursor.advance().unwrap_or_default();
        if c == '\\' && escapes == Escapes::Honoured {
            cursor.advance();
        } else if c == '\n' {
            at_line_start = true;
        } else if at_line_start && !c.is_whitespace() {
            at_line_start = false;
            if c == '/' && cursor.peek(0) == Some('/') {
                shader_comments.push(cursor.line);
            }
        }
    }
    cursor.advance_by(closing.chars().count());
}

fn skip_char_literal_or_lifetime(cursor: &mut Cursor) {
    const QUOTE_BACKSLASH_AND_ESCAPED: usize = 3;
    if cursor.peek(1) == Some('\\') {
        cursor.advance_by(QUOTE_BACKSLASH_AND_ESCAPED);
        while cursor.advance().is_some_and(|c| c != '\'') {}
    } else if cursor.peek(2) == Some('\'') {
        cursor.advance_by(3);
    } else {
        cursor.advance();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Docstrings {
    AreComments,
    DoNotExist,
}

fn hash_comment_lines(source: &str, docstrings: Docstrings) -> Vec<usize> {
    let mut cursor = Cursor::new(source);
    let mut lines = Vec::new();
    let mut open_brackets = 0_usize;
    let mut statement_begins = true;
    if cursor.starts_with("#!") {
        cursor.skip_line();
    }
    while let Some(c) = cursor.peek(0) {
        let starts_word = cursor.previous().is_none_or(|c| !is_identifier_char(c));
        let is_comment = match docstrings {
            Docstrings::AreComments => c == '#',
            Docstrings::DoNotExist => c == '#' && cursor.previous().is_none_or(char::is_whitespace),
        };
        if is_comment {
            lines.push(cursor.line);
            cursor.skip_line();
        } else if (c == '"' || c == '\'') && (starts_word || docstrings == Docstrings::AreComments) {
            let from = cursor.line;
            skip_quoted(&mut cursor, c);
            if docstrings == Docstrings::AreComments && statement_begins {
                lines.extend(from..=cursor.line);
            }
            statement_begins = false;
        } else {
            match c {
                '\n' => statement_begins = open_brackets == 0 && cursor.previous() != Some('\\'),
                '(' | '[' | '{' => open_brackets += 1,
                ')' | ']' | '}' => open_brackets = open_brackets.saturating_sub(1),
                _ => {}
            }
            let is_string_prefix = matches!(c, 'r' | 'R' | 'u' | 'U') && matches!(cursor.peek(1), Some('"' | '\''));
            if !c.is_whitespace() && !is_string_prefix {
                statement_begins = false;
            }
            cursor.advance();
        }
    }
    lines
}

fn skip_quoted(cursor: &mut Cursor, quote: char) {
    let tripled = quote.to_string().repeat(3);
    if cursor.starts_with(&tripled) {
        cursor.advance_by(3);
        while cursor.peek(0).is_some() && !cursor.starts_with(&tripled) {
            cursor.advance();
        }
        cursor.advance_by(3);
        return;
    }
    cursor.advance();
    while let Some(c) = cursor.peek(0).filter(|&c| c != '\n') {
        cursor.advance();
        match c {
            '\\' => _ = cursor.advance(),
            c if c == quote => return,
            _ => {}
        }
    }
}

fn xml_comment_lines(source: &str) -> Vec<usize> {
    let line_of = |offset: usize| source[..offset].matches('\n').count() + 1;
    let mut lines = Vec::new();
    let mut from = 0;
    while let Some(start) = source[from..].find("<!--").map(|i| i + from) {
        let end = source[start..].find("-->").map_or(source.len(), |i| start + i + "-->".len());
        lines.extend(line_of(start)..=line_of(end));
        from = end;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [usize; 0] = [];

    fn rust(source: &str) -> Vec<usize> {
        comment_lines(source, Syntax::Rust)
    }

    #[test]
    fn finds_line_doc_and_block_comments() {
        assert_eq!(rust("a\n// x\n/// y\n//! z\nb /* c\nd */ e\n"), [2, 3, 4, 5, 6]);
    }

    #[test]
    fn a_doc_attribute_is_a_doc_comment() {
        assert_eq!(rust("#[doc = \"x\"]\nfn f() {}\n#![doc(hidden)]\n#[derive(Debug)]\n"), [1, 3]);
    }

    #[test]
    fn nested_block_comments_end_at_the_outer_close() {
        assert_eq!(rust("/* /* */ still */\ncode\n"), [1]);
    }

    #[test]
    fn slashes_inside_strings_and_chars_are_code() {
        let source = "let u = \"https://x\";\nlet c = '/';\nlet b = '\\\\'; let q = '\\'';\nlet e = \"\\\"//\";\n";
        assert_eq!(rust(source), NONE);
    }

    #[test]
    fn lifetimes_do_not_open_char_literals() {
        assert_eq!(rust("fn f<'a>(x: &'a str) {}\n// c\n"), [2]);
    }

    #[test]
    fn strings_hide_slashes_except_shader_line_comments() {
        let source = "let s = r#\"a // \"b\" \"#;\nlet w = r\"\n  // shader note\n  x\";\nlet r#type = 1;\nconst S: &str = \"\n// wgsl\nx\";\n";
        assert_eq!(rust(source), [3, 7]);
    }

    #[test]
    fn kotlin_and_wgsl_comments_are_found() {
        assert_eq!(comment_lines("val a = \"\"\"x // y\"\"\" // c\n/** d */\nval b = 1\n", Syntax::Slash), [1, 2]);
    }

    #[test]
    fn toml_hash_outside_strings_is_a_comment() {
        let source = "a = \"#x\" # c\n# d\nb = '''\n# kept\n'''\n";
        assert_eq!(comment_lines(source, Syntax::Hash), [1, 2]);
    }

    #[test]
    fn shell_and_yaml_hash_counts_only_at_word_start_and_skips_the_shebang() {
        let source = "#!/bin/bash\necho ${#x} $#\n  # c\nx: 1 # d\nname: don't # e\n";
        assert_eq!(comment_lines(source, Syntax::Hash), [3, 4, 5]);
    }

    #[test]
    fn xml_comments_cover_every_line_they_span() {
        assert_eq!(comment_lines("<a>\n<!-- one\ntwo -->\n<b/>\n", Syntax::Xml), [2, 3]);
    }

    #[test]
    fn python_hash_outside_strings_is_a_comment_anywhere_on_its_line() {
        let source = "x = 1# c\n# d\ny = \"#not\" + '#not'\nz = f\"{d['#']}\"  # e\n";
        assert_eq!(comment_lines(source, Syntax::Python), [1, 2, 4]);
    }

    #[test]
    fn a_python_shebang_is_allowed_on_the_first_line_only() {
        let source = "#!/usr/bin/env python3\nx = 1\n#!/not/a/shebang\n";
        assert_eq!(comment_lines(source, Syntax::Python), [3]);
    }

    #[test]
    fn a_python_docstring_is_a_comment_and_a_string_with_a_use_is_not() {
        let source = "\"\"\"Usage:\n  run it\n\"\"\"\ndef f():\n    r'''one'''\n    \"two\"\n    return '''# x\ny'''\nf(\n    \"kept\"\n)\nx = \\\n    \"kept\"\n";
        assert_eq!(comment_lines(source, Syntax::Python), [1, 2, 3, 5, 6]);
    }
}
