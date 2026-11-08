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
    for reserved in ["con", "CON", "Prn", "aux", "NUL", "com1", "COM9", "lpt1", "LPT9", "con.txt", "nul.tar.gz", "Aux.x", "con ."] {
        assert!(reserved_on_windows(reserved), "{reserved}");
    }
    for fine in ["console", "conx", "com", "com0", "com10", "lpt", "lpt0", "nulls", "aux-1", "my-con", "fix-login", "c0n", "コン"] {
        assert!(!reserved_on_windows(fine), "{fine}");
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
