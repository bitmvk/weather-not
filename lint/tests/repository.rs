use std::path::Path;
use std::process::Command;
use weather_not_lint::LINTED_PATHS;

const WRITTEN_BY_TOOLS: [&str; 1] = ["Cargo.lock"];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the lint lives in the repository")
}

#[test]
fn every_tracked_file_is_linted() {
    let listed = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(root())
        .output()
        .expect("git runs");
    let files = String::from_utf8(listed.stdout).expect("file names are text");
    assert!(files.lines().any(|file| file == "build.rs"), "git listed {files:?}");
    for file in files.lines().filter(|file| !WRITTEN_BY_TOOLS.contains(file)) {
        assert!(LINTED_PATHS.iter().any(|path| Path::new(file).starts_with(path)), "nobody lints {file}");
    }
}

#[test]
fn the_build_script_runs_the_lint() {
    let script = std::fs::read_to_string(root().join("build.rs")).expect("the app has a build script");
    assert!(script.contains("weather_not_lint::deny_comments_in_build_script()"));
}
