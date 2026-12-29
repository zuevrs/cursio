//! The person's choice of a Thread background around a copy: what a copy that is no good gives back, and what is never taken from the person.

use super::choice::{after_failure, original, points_at};
use super::record::Session;
use crate::config::ThreadBackground;

fn session(background: &str) -> Session {
    Session { copy: "demo-copy".to_string(), from: "demo".to_string(), background: background.to_string(), made: 1 }
}

fn scene(key: &str) -> ThreadBackground {
    ThreadBackground::Scene(key.to_string())
}

#[test]
fn the_choice_from_before_is_read_from_the_note_and_a_word_that_is_none_gives_the_default() {
    assert_eq!(original(&session("demo/dawn")), scene("demo/dawn"));
    assert_eq!(original(&session("off")), ThreadBackground::Off);
    assert_eq!(original(&session("glyphs")), ThreadBackground::Glyphs);
    assert_eq!(original(&session("not a setting")), ThreadBackground::default(), "a note that holds nothing known gives the plain default");
}

#[test]
fn a_choice_points_at_a_copy_only_by_the_plugin_part_of_its_key() {
    assert!(points_at(&scene("demo-copy/dawn"), "demo-copy"));
    assert!(!points_at(&scene("demo/dawn"), "demo-copy"), "the original's scene is not the copy's");
    assert!(!points_at(&scene("demo-copy-2/dawn"), "demo-copy"), "nor is another copy's, whose id begins the same");
    assert!(!points_at(&ThreadBackground::Glyphs, "demo-copy") && !points_at(&ThreadBackground::Off, "demo-copy"));
}

#[test]
fn a_copy_that_is_no_good_gives_the_choice_back_only_where_the_choice_is_on_it() {
    let note = session("demo/dawn");
    assert_eq!(after_failure(&note, &scene("demo-copy/dusk"), false), Some(scene("demo/dawn")), "the Thread is not left on a scene that nothing draws");
    assert_eq!(after_failure(&note, &scene("demo-copy/dusk"), true), None, "a copy that is good keeps the choice");
    assert_eq!(after_failure(&note, &scene("other/dusk"), false), None, "a choice that is somewhere else is the person's");
    assert_eq!(after_failure(&note, &ThreadBackground::Off, false), None);
}
