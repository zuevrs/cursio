//! What a window's turn-on is held to (`listed`): the digests of the manifest and of the program as the host last listed them, or, for a yes that says what it was given for, the pin of the folder as it was shown.
//! Nothing here reads a folder or starts a program: two looks are compared.

use super::listed::{Look, refusal, refusal_of_pin, refused_for};

fn look<'a>(manifest: &'a str, run: &'a str) -> Look<'a> {
    Look { manifest: Some(manifest), run: Some(run) }
}

#[test]
fn a_folder_as_it_was_listed_is_turned_on_and_one_that_was_written_again_since_is_not() {
    let listed = look("m1", "r1");
    assert_eq!(refusal("demo", listed, look("m1", "r1")), None, "a folder that was left alone is the one that was listed");

    let words = refusal("demo", listed, look("m1", "r2")).expect("a program that was written again is not the one that was listed");
    assert!(words.contains("`demo` changed since you looked at it") && words.contains("was not turned on") && words.contains("look at it again"), "{words}");
    assert!(refusal("demo", listed, look("m2", "r1")).is_some(), "nor is a manifest that was written again");
    assert!(refusal("demo", listed, look("m2", "r2")).is_some(), "nor both");
}

#[test]
fn a_folder_that_has_no_program_to_hash_is_judged_by_its_manifest_alone_and_a_program_that_came_or_went_is_a_change() {
    let bare = Look { manifest: Some("m1"), run: None };
    assert_eq!(refusal("demo", bare, Look { manifest: Some("m1"), run: None }), None, "a plugin with nothing to hash is as listed while its manifest is");
    assert!(refusal("demo", bare, Look { manifest: Some("m2"), run: None }).is_some());
    assert!(refusal("demo", bare, look("m1", "r1")).is_some(), "a program that was put there since the list is not what was listed");
    assert!(refusal("demo", look("m1", "r1"), bare).is_some(), "nor is one that was taken away");
    let unreadable = Look { manifest: None, run: None };
    assert_eq!(refusal("demo", unreadable, Look { manifest: None, run: None }), None, "two looks that read nothing are the same look; the host refuses such a folder for its own reasons");
    assert!(refusal("demo", unreadable, look("m1", "r1")).is_some(), "and a manifest that came to be readable is a change");
}

#[test]
fn a_window_reads_back_which_plugin_a_refusal_was_for_and_takes_no_other_words_for_one() {
    let words = refusal("demo", look("m1", "r1"), look("m2", "r1")).expect("a manifest that was written again is refused");
    assert_eq!(refused_for(&words), Some("demo"), "the name is read back from the words that the host said: {words}");
    for other in [
        "",
        "no plugin is called `demo`",
        "plugin `demo` is not running (status: off)",
        "plugin `demo` changed since you looked at it",
        "plugin `` changed since you looked at it, so it was not turned on: look at it again",
        "plugin host timed out",
    ] {
        assert_eq!(refused_for(other), None, "{other}");
    }
}

#[test]
fn the_pin_of_a_look_is_its_manifest_and_its_program_in_one_word_and_none_where_no_manifest_was_read() {
    assert_eq!(look("m1", "r1").pin().as_deref(), Some("m1:r1"));
    assert_ne!(look("m1", "r1").pin(), look("m1", "r2").pin(), "another program is another word");
    assert_ne!(look("m1", "r1").pin(), look("m2", "r1").pin(), "and so is another manifest");
    let bare = Look { manifest: Some("m1"), run: None };
    assert_eq!(bare.pin().as_deref(), Some("m1:"), "a program that is not there is part of the word");
    assert_ne!(bare.pin(), look("m1", "r1").pin(), "so one that comes after the plugin was shown is a change");
    assert_eq!(Look { manifest: None, run: Some("r1") }.pin(), None, "nothing is turned on from a folder whose manifest was not read, so there is nothing to hold a yes to");
}

#[test]
fn a_yes_that_says_what_it_was_given_for_is_held_to_that_folder_and_not_to_what_the_host_listed() {
    let reviewed = look("m1", "r1").pin().unwrap();
    assert_eq!(refusal_of_pin("demo", &reviewed, look("m1", "r1")), None, "a folder that is as it was shown is turned on");

    let words = refusal_of_pin("demo", &reviewed, look("m1", "r2")).expect("code that was written again is not the code that was shown");
    assert_eq!(refused_for(&words), Some("demo"), "a window reads the plugin back and puts its card up again: {words}");
    assert_eq!(Some(words), refusal("demo", look("m1", "r1"), look("m1", "r2")), "the words are those that a window of the build before the pin reads");
    assert!(refusal_of_pin("demo", &reviewed, look("m2", "r1")).is_some(), "so is a manifest that was written again");
    assert!(refusal_of_pin("demo", &reviewed, Look { manifest: Some("m1"), run: None }).is_some(), "so is a program that was taken away");
    assert!(refusal_of_pin("demo", &reviewed, Look { manifest: None, run: None }).is_some(), "so is a folder whose manifest cannot be read");

    // The answer is the pin and the folder, and nothing the host remembers: the same yes for the same folder is refused again, however many times the host looked at it in between.
    for _ in 0..3 {
        assert!(refusal_of_pin("demo", &reviewed, look("m1", "r2")).is_some());
    }
    for made_up in ["", ":", "m1", "r1", "m1:r1 ", "M1:R1"] {
        assert!(refusal_of_pin("demo", made_up, look("m1", "r1")).is_some(), "{made_up:?} is no pin of this folder");
    }
}
