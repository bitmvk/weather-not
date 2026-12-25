mod scan;

use scan::comment_lines;
use std::fs;
use std::path::{Path, PathBuf};

pub const NO_COMMENTS_RULE: &str = "comments are not allowed in Weather Not: the code must explain itself \
through names, types and structure. Instead of commenting, rename, extract a function or a named \
constant, introduce a type, or write a test that pins the behaviour.";

pub const LINTED_PATHS: [&str; 18] = [
    ".cargo/config.toml",
    ".github",
    ".gitignore",
    "AGENTS.md",
    "Cargo.toml",
    "LICENSE",
    "README.md",
    "android",
    "assets",
    "build.rs",
    "examples",
    "lint",
    "rune.toml",
    "rust-toolchain.toml",
    "rustfmt.toml",
    "src",
    "tests",
    "tools",
];

pub const AWAITING_CLEANUP: [&str; 9] =
    [".cargo/config.toml", ".github", "Cargo.toml", "android", "examples", "rune.toml", "src", "tests", "tools"];

const FOLDERS_THAT_TOOLS_WRITE: [&str; 2] = ["__pycache__", "target"];
const MOST_COMMENTS_SHOWN: usize = 50;

pub fn deny_comments_in_build_script() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("run from build.rs"));
    for path in LINTED_PATHS {
        println!("cargo::rerun-if-changed={path}");
    }
    let findings = lint(&root);
    for path in &findings.unknown_kinds {
        println!(
            "cargo::error=weather-not-lint does not know what a comment looks like in {}: teach `Kind::of`",
            path.display()
        );
    }
    if findings.comments.is_empty() {
        return;
    }
    println!("cargo::error={NO_COMMENTS_RULE}");
    for comment in findings.comments.iter().take(MOST_COMMENTS_SHOWN) {
        println!("cargo::error=comment at {}:{}", comment.file.display(), comment.line);
    }
    if let Some(more) = findings.comments.len().checked_sub(MOST_COMMENTS_SHOWN).filter(|&more| more > 0) {
        println!("cargo::error=... and {more} more");
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Comment {
    pub file: PathBuf,
    pub line: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Findings {
    pub comments: Vec<Comment>,
    pub unknown_kinds: Vec<PathBuf>,
}

pub fn lint(root: &Path) -> Findings {
    let mut files = Vec::new();
    for path in LINTED_PATHS.into_iter().filter(|path| !AWAITING_CLEANUP.contains(path)) {
        collect_files(&root.join(path), &mut files);
    }
    files.sort();
    let mut findings = Findings::default();
    for file in files {
        match Kind::of(&file) {
            Some(Kind::Text(syntax)) => {
                let source = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
                let lines = comment_lines(&source, syntax);
                findings.comments.extend(lines.into_iter().map(|line| Comment { file: file.clone(), line }));
            }
            Some(Kind::HasNoComments) => {}
            None => findings.unknown_kinds.push(file),
        }
    }
    findings
}

fn collect_files(path: &Path, files: &mut Vec<PathBuf>) {
    if path.is_file() {
        files.push(path.to_path_buf());
        return;
    }
    let is_written_by_a_tool = path.file_name().is_some_and(|name| FOLDERS_THAT_TOOLS_WRITE.iter().any(|s| name == *s));
    if is_written_by_a_tool {
        return;
    }
    let entries = fs::read_dir(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for entry in entries {
        collect_files(&entry.expect("a readable folder").path(), files);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text(Syntax),
    HasNoComments,
}

impl Kind {
    pub fn of(path: &Path) -> Option<Kind> {
        match path.file_name()?.to_str()? {
            ".gitignore" => return Some(Kind::Text(Syntax::Hash)),
            "LICENSE" => return Some(Kind::HasNoComments),
            _ => {}
        }
        Some(match path.extension()?.to_str()? {
            "rs" => Kind::Text(Syntax::Rust),
            "kt" | "wgsl" => Kind::Text(Syntax::Slash),
            "pro" | "sh" | "toml" | "yaml" | "yml" => Kind::Text(Syntax::Hash),
            "py" => Kind::Text(Syntax::Python),
            "md" | "svg" | "xml" => Kind::Text(Syntax::Xml),
            "bin" | "json" | "otf" | "png" | "tsv" | "ttf" | "txt" | "webp" => Kind::HasNoComments,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    Rust,
    Slash,
    Hash,
    Python,
    Xml,
}
