//! A plan that is saved under a name that Windows keeps from a name (a colon, a name of a device) is refused with the reason, and nothing is made: a colon would make a stream of
//! a file that is not the one that was named, a device takes what is written and keeps none of it, and a dot at the end is dropped. A Mac or a Linux keeps all of these as names.

use super::*;

const NAMES: [(&str, &str); 5] = [
    ("plans/notes: v2", "a name cannot hold a colon here"),
    ("nul", "NUL is a name that Windows keeps for a device"),
    ("plans/aux.md", "AUX is a name that Windows keeps for a device"),
    ("what?.md", "a name cannot hold a question mark here"),
    ("report.", "a name cannot end with a dot or a blank here"),
];

#[test]
fn a_name_that_windows_keeps_from_a_name_is_refused_with_the_reason_and_nothing_is_made() {
    let scratch = crate::testkit::scratch::Scratch::new("plan-windows-names");
    let folder = scratch.create().to_path_buf();
    for (typed, why) in NAMES {
        let got = target_in(&folder, typed);
        if cfg!(windows) {
            assert_eq!(got, Err(Refused::Unfit(why.to_string())), "{typed:?}");
        } else {
            assert!(got.is_ok(), "{typed:?} is a name here: {got:?}");
        }
    }
    for (typed, why) in NAMES {
        let saved = save(&folder, typed, "# Plan\n");
        if cfg!(windows) {
            let refused = saved.expect_err(typed);
            assert_eq!(refused.words(), format!("The plan was not saved: {why}"), "{typed:?}");
        } else {
            assert!(saved.is_ok(), "{typed:?}: {saved:?}");
        }
    }
    if cfg!(windows) {
        assert_eq!(std::fs::read_dir(&folder).expect("the folder").count(), 0, "nothing was made in the folder, not the file that a colon makes a stream of either");
    }
}

#[test]
fn a_name_that_is_a_name_on_windows_too_is_saved_as_it_was() {
    let scratch = crate::testkit::scratch::Scratch::new("plan-windows-names-fine");
    let folder = scratch.create().to_path_buf();
    for (typed, shown) in [("plans/a plan", "plans/a plan.md"), ("notes.txt", "notes.txt"), ("console", "console.md"), ("com10.md", "com10.md")] {
        assert_eq!(save(&folder, typed, "# Plan\n"), Ok(shown.to_string()), "{typed:?}");
    }
}
