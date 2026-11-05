//! The name that a scene or a test gives this Mac (`CURSIO_THIS_MAC`, read by `this_mac` first and only when it says something). The golden
//! scenes draw the name of this Mac, and the name the system gives it is whatever the network says that day (an address on the Mac mini).

use super::*;

#[test]
fn a_name_that_a_scene_gave_is_the_name_of_this_mac() {
    assert_eq!(named_by_a_scene(Some("Studio")).as_deref(), Some("Studio"));
    assert_eq!(named_by_a_scene(Some("  Mac mini \n")).as_deref(), Some("Mac mini"), "the ends of a value that was typed in a shell are no part of a name");
}

#[test]
fn an_empty_value_is_no_name_and_neither_is_one_of_blanks_or_none_at_all() {
    for said in [None, Some(""), Some(" "), Some("\t \n")] {
        assert_eq!(named_by_a_scene(said), None, "{said:?}");
    }
}

#[test]
fn a_person_whose_run_says_nothing_is_called_what_the_system_calls_the_machine() {
    // Nothing in a person's run sets the variable, and the gate drops every `CURSIO_*` of its shell, so this is the ordinary case.
    if std::env::var_os("CURSIO_THIS_MAC").is_none() {
        assert_eq!(this_mac(), name_of_the_system());
    }
}
