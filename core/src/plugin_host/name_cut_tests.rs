//! The name and the description of a plugin are cut when its manifest is read (b4901): what the window shows of a plugin is no longer than the list, the chips and the messages have room for, and the cut falls
//! between whole letters.

use super::*;

fn plugin_toml(name: &str, description: &str) -> String {
    format!("id = \"demo\"\nname = \"{name}\"\nversion = \"0.1.0\"\ndescription = \"{description}\"\nrun = [\"sh\", \"run.sh\"]\n")
}

#[test]
fn a_name_of_three_hundred_letters_and_a_description_of_two_thousand_are_cut_to_what_the_window_shows() {
    let manifest = parse_manifest(&plugin_toml(&"n".repeat(300), &"d".repeat(2000)), "demo").expect("a plugin is not refused for the length of its name");
    assert_eq!(manifest.name.chars().count(), MAX_NAME_LETTERS);
    assert_eq!(manifest.description.chars().count(), MAX_DESCRIPTION_LETTERS);
    assert_eq!((MAX_NAME_LETTERS, MAX_DESCRIPTION_LETTERS), (80, 400), "the figures that the head of the host's file gives");
}

#[test]
fn a_name_and_a_description_that_are_as_long_as_may_be_are_kept_whole() {
    let manifest = parse_manifest(&plugin_toml(&"n".repeat(80), &"d".repeat(400)), "demo").unwrap();
    assert_eq!((manifest.name.len(), manifest.description.len()), (80, 400));
    let short = parse_manifest(&plugin_toml("Linear Tasks", "Shows the current branch's issue."), "demo").unwrap();
    assert_eq!((short.name.as_str(), short.description.as_str()), ("Linear Tasks", "Shows the current branch's issue."));
}

#[test]
fn the_cut_falls_between_whole_letters_and_never_inside_a_family_or_an_accent() {
    // Seventy-nine letters and a family of three (five chars joined): the family does not fit in what is left of the eighty, so none of it is kept, and no half of it either.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let manifest = parse_manifest(&plugin_toml(&format!("{}{family}", "a".repeat(79)), "x"), "demo").unwrap();
    assert_eq!(manifest.name, "a".repeat(79), "a family is kept whole or not at all");
    // A hundred letters, each an `e` and its accent: eighty chars are forty whole letters.
    let accented = "e\u{301}".repeat(100);
    let cut = parse_manifest(&plugin_toml(&accented, "x"), "demo").unwrap().name;
    assert_eq!(cut.chars().count(), 80);
    assert!(cut.ends_with('\u{301}') && !cut.starts_with('\u{301}'), "no `e` was left without its accent: {cut:?}");
}

#[test]
fn a_name_of_nothing_but_blanks_is_still_refused_as_empty() {
    let refused = parse_manifest(&plugin_toml("    ", "x"), "demo").expect_err("no name");
    assert!(refused.contains("name cannot be empty"), "{refused}");
}
