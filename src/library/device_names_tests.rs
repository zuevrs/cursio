//! A name that Windows keeps for a device (`nul`, `con`, `com1`) is no name for a prompt, a skill or a server there: a prompt is the file `prompts/NAME.md` and a skill the
//! folder `skills/NAME`, and the system reads the name as the device (`nul.md` is the device too, on the builds that still do) or makes no folder of it (`library add skill nul`
//! said that it "is there already", with nothing there). The rule is asked with a flag for the system so that it is held on every system, and a Mac and Linux keep every name
//! that they had.

use super::*;

#[test]
fn a_name_that_windows_keeps_for_a_device_is_refused_there_in_the_words_of_the_other_names_of_places() {
    for device in ["nul", "con", "prn", "aux", "com1", "com9", "lpt1", "lpt9"] {
        let said = check_name_on(device, true).expect_err(device);
        assert_eq!(said, format!("{device} is a name that Windows keeps for a device"));
    }
}

#[test]
fn the_same_names_are_names_like_any_other_on_a_mac_and_linux_and_what_only_looks_like_one_is_kept_there_too() {
    for device in ["nul", "con", "prn", "aux", "com1", "lpt9"] {
        assert_eq!(check_name_on(device, false), Ok(()), "{device}");
    }
    for like in ["com10", "lpt10", "com", "lpt", "console", "auxiliary", "nulled", "my-con", "com-1", "a1", "x-nul", "nul-x", "cons", "prns"] {
        assert_eq!(check_name_on(like, true), Ok(()), "{like} is no device");
    }
}

#[test]
fn the_name_that_the_commands_ask_about_follows_the_system_it_runs_on() {
    assert_eq!(check_name("nul").is_err(), cfg!(windows));
    assert_eq!(check_name("review"), Ok(()));
}
