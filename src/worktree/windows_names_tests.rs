//! Tests only: what a task's folder may be called where the system is Windows. The characters that Windows refuses in any name
//! are refused by `tidy_name` on every machine (so a task made on a Mac can be opened on a Windows one), and the names that Windows
//! keeps for devices are refused there only.

use super::*;

#[test]
fn each_character_that_windows_refuses_in_a_name_is_refused_on_every_machine() {
    for bad in [':', '\\', '<', '>', '|', '?', '*', '"', '/'] {
        for name in [format!("a{bad}b"), format!("{bad}ab"), format!("ab{bad}")] {
            assert!(tidy_name(&name).is_err(), "{name:?} was taken");
        }
    }
}

#[test]
fn a_name_that_windows_keeps_for_a_device_is_known_by_its_letters_and_not_by_what_comes_after_a_dot() {
    // MENDED to the new fact: `com0` and `lpt0` stood among the names that are fine (below); the system keeps them for a port as it keeps `com1` and `lpt1`, and `files::names` and `os_fs` say so.
    for reserved in ["con", "CON", "Prn", "aux", "NUL", "com0", "com1", "COM9", "lpt0", "lpt1", "LPT9", "con.txt", "nul.tar.gz", "Aux.x", "con ."] {
        assert!(reserved_on_windows(reserved), "{reserved}");
    }
    for fine in ["console", "conx", "com", "com10", "lpt", "nulls", "aux-1", "my-con", "fix-login", "c0n", "コン"] {
        assert!(!reserved_on_windows(fine), "{fine}");
    }
}

/// `LPT0` is a device where it matters: on Windows 11 `git worktree add` says `could not create directory of '.git/worktrees/lpt0': Invalid argument` for it, in any case and with
/// any ending (`LPT0.txt`), and it names `COM0` beside it among the devices of its own list (the other checks of the crate that read a name for a folder, `os_fs::names_a_device`,
/// `win_install` and `files::names`, take both). A name that is refused here is told at once, in the words of `tidy_name`, and not as that line of git's after the task was begun.
#[test]
fn the_two_zeros_are_devices_beside_the_nine_numbers_of_each_port() {
    assert!(reserved_on_windows("lpt0 ."), "a stem with the blanks and the dot after it is the device too");
    for reserved in ["lpt0", "LPT0", "Lpt0.txt", "com0", "COM0", "com0.tar.gz"] {
        assert!(reserved_on_windows(reserved), "{reserved}");
        assert_eq!(tidy_name(reserved).is_err(), cfg!(windows), "{reserved}: refused on Windows only");
    }
    for fine in ["lpt00", "com00", "lpt-0", "com_0", "0lpt", "xlpt0"] {
        assert!(!reserved_on_windows(fine), "{fine}");
        assert!(tidy_name(fine).is_ok(), "{fine}");
    }
}

#[test]
fn a_device_name_is_refused_as_a_task_name_on_windows_only() {
    assert_eq!(tidy_name("con").is_err(), cfg!(windows));
    assert_eq!(tidy_name("nul.txt").is_err(), cfg!(windows));
    assert!(tidy_name("console").is_ok());
    let made = name::name_for("con", |_| false);
    assert_eq!(made, if cfg!(windows) { name::EMPTY_NAME } else { "con" }, "a prompt that is a device's name gives the name of no prompt there");
    assert!(tidy_name(&made).is_ok(), "whatever is made is a name");
}

#[test]
fn a_name_that_is_cut_is_cut_between_whole_letters_and_is_still_a_name() {
    let prompt = "é".repeat(200);
    let made = name::name_from_prompt(&prompt).expect("a name");
    assert_eq!(made.chars().count(), MOST_NAME);
    assert!(made.chars().all(|ch| ch == 'é'), "no letter of it is cut in two");
    assert!(tidy_name(&made).is_ok());
}
