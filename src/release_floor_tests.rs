//! The pages that name the floor of the release say what was looked at on which system (fix153 t5, his word: "на macOS 15 проверено только без окна"): the floor is
//! macOS 15 on Apple silicon, the window itself has been looked at on macOS 26, and on macOS 15 the checks ran without a window (offscreen). The README and the install
//! page say it in ONE sentence each, next to the floor, so a page that goes on naming the floor but loses the sentence does not tell a stranger more than was checked.

use std::path::PathBuf;

fn read(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("cannot read {relative}: {why}"))
}

/// What the pages say, word for word: both facts in one sentence.
const SAID: &str = "The window itself has been looked at on macOS 26; on macOS 15 the checks ran without a window (offscreen).";

#[test]
fn the_readme_and_the_install_page_say_what_was_looked_at_on_each_system_next_to_the_floor() {
    for page in ["README.md", "docs/INSTALL.md"] {
        let text = read(page);
        let floor = text.find("macOS 15 or newer").unwrap_or_else(|| panic!("{page} no longer names the floor of the release, macOS 15 or newer"));
        let said = text.find(SAID).unwrap_or_else(|| panic!("{page} names the floor and does not say what was looked at on which system: add `{SAID}` next to it"));
        assert!(said > floor && said - floor < 200, "{page}: the sentence about what was looked at is not next to the floor (it is {} characters after it)", said as i64 - floor as i64);
        assert_eq!(text.matches(SAID).count(), 1, "{page} says it more than once: ONE sentence");
    }
}

#[test]
fn no_page_says_that_the_window_was_looked_at_on_macos_15() {
    for page in ["README.md", "docs/INSTALL.md", "docs/RELEASE.md"] {
        let text = read(page);
        assert!(!text.contains("looked at on macOS 15"), "{page} says that the window was looked at on macOS 15: there only the checks without a window ran");
    }
}
