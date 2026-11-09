//! The versions of an agent that are known not to work (`fix164`, A3: `VendorSpec::known_bad`). A row is a window of versions (`from`, and `before`,
//! which is the first that is out) and the words that tell a person what is wrong and what to do; the first row is the one that was pi's `silent_start_note`
//! (found with a real pi on 2026-10-22: pi 0.73.1 under pi-acp 0.0.34 never answers, pi 1.3.0 starts at once). The words are shown only for a program
//! whose own `--version` says it is inside the window: the programs here are stand-ins that print a version and nothing else, and none is a real agent.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use crate::vendors::VendorId;

/// What the row says: it is the text that pi's quirk had, moved into the card word for word.
#[cfg(unix)]
const PI_WORDS: &str = "This pi may be too old to start. Replace it: npm uninstall -g @mariozechner/pi-coding-agent, then npm install -g @earendil-works/pi-coding-agent.";

/// How long a stand-in has to say its version: a program that was never run is looked at by the system first, one at a time over the whole Mac, and
/// a test asks what a program says and not how soon it starts (`agent_roster_in` is given a long time for the same reason).
#[cfg(unix)]
const LONG: Duration = Duration::from_secs(30);

/// A program called `name` in `dir` that says `line` for `--version` and fails for anything else.
#[cfg(unix)]
fn says(dir: &Path, name: &str, line: &str) -> PathBuf {
    stage::executable(&dir.join(name), format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo '{line}'; exit 0; fi\nexit 1\n"))
}

#[cfg(unix)]
#[test]
fn a_pi_whose_version_is_inside_the_window_has_the_words_of_its_card_and_one_outside_has_none() {
    let scratch = Scratch::new("known-bad-window");
    let dir = scratch.create().to_path_buf();
    let within = |dirs: &[PathBuf]| known_bad_with(VendorId::Pi.spec(), dirs, LONG, None);
    let dirs = [dir.clone()];

    // The old pi that was found not to start, in the two shapes that a program says its version in.
    for line in ["0.73.1", "pi 0.73.1", "pi v0.9.0 (build 4)"] {
        says(&dir, "pi", line);
        assert_eq!(within(&dirs), Some(PI_WORDS), "{line}");
    }
    // The pi that started at once, the first version that is out of the window, and one far above it.
    for line in ["1.3.0", "1.0.0", "pi 2.4.1"] {
        says(&dir, "pi", line);
        assert_eq!(within(&dirs), None, "{line}");
    }
    // What does not say a version is outside every window: not asked about, never guessed at.
    for line in ["", "pi", "latest", "build 9"] {
        says(&dir, "pi", line);
        assert_eq!(within(&dirs), None, "{line:?}");
    }
    // A program that fails for `--version`, and no program at all.
    stage::executable(&dir.join("pi"), "#!/bin/sh\nexit 1\n");
    assert_eq!(within(&dirs), None);
    let empty = Scratch::new("known-bad-empty");
    assert_eq!(within(&[empty.create().to_path_buf()]), None, "pi is not there");
    // An agent whose card has no row is not asked at all: a stand-in that would have said 0.1 is not started.
    says(&dir, "claude", "0.1.0");
    assert_eq!(known_bad_with(VendorId::Claude.spec(), &dirs, LONG, None), None);
}

#[cfg(unix)]
#[test]
fn what_a_program_said_is_kept_for_the_file_it_was_and_asked_again_when_the_file_changes() {
    let scratch = Scratch::new("known-bad-kept");
    let dir = scratch.create().to_path_buf();
    let kept = dir.join("versions.json");
    let counted = dir.join("asked");
    // A pi that counts how many times it was asked.
    stage::executable(
        &dir.join("pi"),
        format!("#!/bin/sh\necho x >> '{}'\nif [ \"$1\" = \"--version\" ]; then echo '0.73.1'; exit 0; fi\nexit 1\n", counted.display()),
    );
    let asks = || std::fs::read_to_string(&counted).unwrap_or_default().lines().count();
    assert_eq!(known_bad_with(VendorId::Pi.spec(), std::slice::from_ref(&dir), LONG, Some(&kept)), Some(PI_WORDS));
    assert_eq!(known_bad_with(VendorId::Pi.spec(), std::slice::from_ref(&dir), LONG, Some(&kept)), Some(PI_WORDS));
    assert_eq!(asks(), 1, "the second look at the same file did not start it again");
    // The person put a newer pi in its place: another file, so it is asked, and the words are gone.
    stage::executable(
        &dir.join("pi"),
        format!("#!/bin/sh\necho x >> '{}'\nif [ \"$1\" = \"--version\" ]; then echo 'a much newer pi 1.3.0'; exit 0; fi\nexit 1\n", counted.display()),
    );
    assert_eq!(known_bad_with(VendorId::Pi.spec(), std::slice::from_ref(&dir), LONG, Some(&kept)), None);
    assert_eq!(asks(), 2);
}
