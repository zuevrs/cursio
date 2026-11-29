//! The pages that name the floor of the release say how the window is tested on it (fix153 t5, his word: "на macOS 15 проверено только без окна"): the floor is
//! macOS 15 on Apple silicon, and on macOS 15 the tests of a release run with the window drawn offscreen. The README and the install page say it in ONE sentence each,
//! next to the floor, so a page that goes on naming the floor but loses the sentence does not tell a stranger more than was checked.
//!
//! MENDED to the new fact (b4370, reworded by the facts): the sentence used to say too that the window "has been looked at on macOS 26", which nothing in the repository
//! can show. What the repository does show is the job that runs the tests (`macos-15` and `--features offscreen` in `ci.yml`), so the sentence says that, and the last
//! test below holds it to the workflow.


fn read(relative: &str) -> String {
    let path = crate::testkit::tree::root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("cannot read {relative}: {why}"))
}

/// What the pages say, word for word: where the tests run and that the window is drawn offscreen there.
const SAID: &str = "On macOS 15 the tests of a release run with the window drawn offscreen.";

#[test]
fn the_readme_and_the_install_page_say_what_was_looked_at_on_each_system_next_to_the_floor() {
    for page in ["README.md", "docs/INSTALL.md"] {
        let text = read(page);
        let floor = text.find("macOS 15 or newer").unwrap_or_else(|| panic!("{page} no longer names the floor of the release, macOS 15 or newer"));
        let said = text.find(SAID).unwrap_or_else(|| panic!("{page} names the floor and does not say how the window is tested on it: add `{SAID}` next to it"));
        assert!(said > floor && said - floor < 200, "{page}: the sentence about how the window is tested is not next to the floor (it is {} characters after it)", said as i64 - floor as i64);
        assert_eq!(text.matches(SAID).count(), 1, "{page} says it more than once: ONE sentence");
    }
}

#[test]
fn no_page_says_that_the_window_was_looked_at_on_macos_15() {
    for page in ["README.md", "docs/INSTALL.md", "docs/RELEASE.md"] {
        let text = read(page);
        assert!(!text.contains("looked at on macOS 15"), "{page} says that the window was looked at on macOS 15: there only the tests with the window drawn offscreen run");
    }
}

#[test]
fn the_sentence_is_what_the_macos_job_of_the_workflow_does() {
    let ci = read(".github/workflows/ci.yml");
    let after = ci.split("\n  macos:\n").nth(1).expect("ci.yml has a job named macos");
    let job = after.split("\n  dependencies:\n").next().unwrap_or(after);
    assert!(job.contains("macos-15"), "the macOS job no longer runs on macOS 15: change the sentence of the README and of the install page");
    assert!(
        job.contains("cargo test --locked --release --features offscreen"),
        "the macOS job no longer runs the tests with the window drawn offscreen: change the sentence of the README and of the install page"
    );
}
