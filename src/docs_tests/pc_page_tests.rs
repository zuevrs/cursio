//! What the page for the small Windows PC says about its script (`release/windows/setup_pc.ps1`) and about the compiler, read against the script, the workflows and `Cargo.toml`.
use std::path::Path;

/// A file of the repository, with one kind of line end.
fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// What stands between the first `open` and the first `close` after it.
fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = text.find(open)? + open.len();
    let end = text[start..].find(close)? + start;
    Some(&text[start..end])
}

#[test]
fn the_page_for_the_pc_does_not_say_that_the_script_stops_at_once_where_a_step_that_fails_does_not_stop_the_steps_after_it() {
    let script = read("release/windows/setup_pc.ps1");
    let step = between(&script, "function Step(", "\n}\n").expect("the script runs each of its steps through one function");
    assert!(
        step.contains("} catch {") && step.contains("$script:Failed += $Name"),
        "a step that fails is written down and the script goes on with the next one: {step}"
    );
    assert!(!step.contains("exit"), "no step ends the script from inside the function that runs them: {step}");
    let page = read("docs/WINDOWS_PC.md");
    let before = page.lines().find(|line| line.starts_with("| Before |")).expect("the table of the steps has a row for what is looked at before them");
    assert!(!before.contains("stops at once"), "the steps after the one that looks go on when it has failed, and the page says: {before}");
}

#[test]
fn the_page_for_the_pc_gives_the_length_of_the_script_as_about_what_it_is() {
    let page = read("docs/WINDOWS_PC.md");
    let said: usize = between(&page, "it is about ", " lines").and_then(|number| number.parse().ok()).expect("the page says how long the script is: `it is about N lines`");
    let lines = read("release/windows/setup_pc.ps1").lines().count();
    assert!(said.abs_diff(lines) * 10 <= said, "the script is {lines} lines, and the page says about {said}");
}

#[test]
fn the_compiler_that_the_pages_the_workflows_and_the_script_for_the_pc_name_is_the_one_cargo_toml_asks_for() {
    let asked = between(&read("Cargo.toml"), "rust-version = \"", "\"").expect("Cargo.toml names the compiler that it needs").to_string();
    let places = [
        (".github/workflows/ci.yml", "RUST_VERSION: \"", "\""),
        (".github/workflows/release.yml", "RUST_VERSION: \"", "\""),
        (".github/workflows/windows.yml", "RUST_VERSION: \"", "\""),
        ("release/windows/setup_pc.ps1", "$RustToolchain = '", "'"),
        ("docs/WINDOWS_PC.md", "| Rust | `rustup`, the ", " toolchain"),
        ("docs/REFERENCE.md", "it needs Rust ", " or newer"),
        ("CONTRIBUTING.md", "You need a Mac and Rust ", " or newer"),
    ];
    for (file, open, close) in places {
        let text = read(file);
        let said = between(&text, open, close).unwrap_or_else(|| panic!("{file} does not say `{open}...{close}`: mend this test with it"));
        assert_eq!(said, asked, "{file} names Rust {said}, and Cargo.toml asks for {asked}");
    }
}
