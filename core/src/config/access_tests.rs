//! The key `reduce_motion` (b269): `auto` unless the file says otherwise, three words and no other, a top-level key that the template
//! names beside `glass`, which is the other key of the file that the system's accessibility switches speak to.

use super::*;

#[test]
fn reduce_motion_is_auto_until_the_file_says_on_or_off() {
    assert_eq!(Config::default().reduce_motion, ReduceMotion::Auto);
    assert_eq!(Config::parse("").unwrap().reduce_motion, ReduceMotion::Auto);
    assert_eq!(Config::parse("glass = true").unwrap().reduce_motion, ReduceMotion::Auto);
    for (word, is) in [("auto", ReduceMotion::Auto), ("on", ReduceMotion::On), ("off", ReduceMotion::Off)] {
        assert_eq!(Config::parse(&format!("reduce_motion = \"{word}\"")).unwrap().reduce_motion, is, "{word}");
    }
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_a_mistake_and_not_a_guess() {
    for word in ["yes", "true", "On", "reduced", ""] {
        assert!(Config::parse(&format!("reduce_motion = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("reduce_motion = true").is_err(), "a switch is not one of the words");
}

#[test]
fn the_template_names_the_key_at_its_default_beside_glass() {
    assert_eq!(TEMPLATE.lines().filter(|line| *line == "# reduce_motion = \"auto\"").count(), 1);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# glass") < at("# reduce_motion") && at("# reduce_motion") < at("# ui_scale"), "it is a top-level key, by the glass");
    let line = TEMPLATE.lines().find(|line| line.starts_with("# reduce_motion")).map(|line| line[2..].to_string()).unwrap();
    assert_eq!(Config::parse(&line).unwrap().reduce_motion, ReduceMotion::Auto, "the line says what is already so");
}
