//! A session id becomes the stem of a file of Cursio's own (`<id>.json` of the kept notes and of a Thread's quiet log, `<id>.log`, a kept review): where the system is Windows an id that names a device
//! is the console, the null device or a port there, and is no id. The places that make the file ask `valid_session_id` and need nothing else.

use super::*;

#[test]
fn an_id_that_names_a_device_is_none_on_windows_in_any_case_and_is_an_id_anywhere_else() {
    for device in ["con", "CON", "Nul", "aux", "prn", "com0", "COM1", "lpt0", "LPT9"] {
        assert!(!valid_session_id_on(device, true), "{device} is a device on Windows");
        assert!(valid_session_id_on(device, false), "{device} is an id on a system that has no such device");
    }
}

#[test]
fn what_agents_make_ids_of_stays_an_id_on_windows_and_a_word_that_only_begins_like_a_device_is_one() {
    for id in [
        "0f8fad5b-d9cb-469f-a9ba-1c3e8f1d5a77",
        "01J9ZQ6V3K8M2N4P5R7S9T1W3Y",
        "ses_2a1b3c4d5e",
        "con-1",
        "console",
        "com",
        "com10",
        "nulls",
        "aux_2",
        "lpt",
    ] {
        assert!(valid_session_id_on(id, true), "{id}");
        assert!(valid_session_id_on(id, false), "{id}");
    }
}

#[test]
fn the_rest_of_the_rule_holds_on_both_systems() {
    for windows in [false, true] {
        assert!(!valid_session_id_on("", windows), "an empty id");
        assert!(!valid_session_id_on("-flag", windows), "an id that is a flag");
        assert!(!valid_session_id_on("a/b", windows), "an id with a path in it");
        assert!(!valid_session_id_on("a.b", windows), "an id with a dot, which is no stem");
        assert!(!valid_session_id_on("two words", windows), "an id with a blank");
    }
}

#[test]
fn the_function_the_places_ask_is_the_one_of_this_system() {
    assert_eq!(valid_session_id("nul"), !cfg!(windows));
    assert_eq!(valid_session_id("con"), !cfg!(windows));
    assert!(valid_session_id("0f8fad5b-d9cb-469f-a9ba-1c3e8f1d5a77"));
}
