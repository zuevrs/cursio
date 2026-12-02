//! The names of looks that a person's files give are cut between whole clusters (b163: the name of a look file was cut by
//! `chars().filter(..).take(60)` and the name of a Terminal.app profile by `take(40)`, so a flag, a family of emoji or a letter with its
//! accent that fell on the cut was left in half in the list of looks; neither was a bare `chars().take(` that the sweeps of b132 and b133
//! searched for, the filter of the control characters sits between).

use super::*;
use crate::testkit::hostile;

/// A look's file with `name` for its name, said as a TOML string with its quotes and escapes.
fn look_file(name: &str) -> String {
    let ansi = vec!["\"#101010\""; 16].join(", ");
    format!("name = {name}\nfamily = \"dark\"\nbackground = \"#101010\"\nforeground = \"#e0e0e0\"\nansi = [{ansi}]\n")
}

/// `text` as a TOML string. A control character is said by its escape: a file with a raw one in it is not TOML at all.
fn toml_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// What the picker would be given of a look file whose name is `text`.
fn look_named(text: &str) -> Result<SchemeFile, String> {
    SchemeFile::parse("imported-x-y", &look_file(&toml_string(text)))
}

/// `text` as the text of an element of XML: what a parser has to say by an entity is said so, a control character by its number.
fn xml_text(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            ch if ch.is_control() => format!("&#{};", ch as u32),
            ch => ch.to_string(),
        })
        .collect()
}

/// What `parse_terminal` makes of the preferences of Terminal.app with one profile, named `text`, as the name of the colours.
fn profile_named(text: &str) -> Option<String> {
    let xml = format!(
        "<plist><dict><key>Window Settings</key><dict><key>{}</key><dict><key>ScrollbackLines</key><integer>1</integer></dict></dict></dict></plist>",
        xml_text(text)
    );
    plist::parse_terminal(&xml, &|_| None).expect("a profile").palette_name
}

#[test]
fn a_look_files_name_of_more_than_sixty_letters_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(60, "tail", |what, line, kept| {
        assert_eq!(look_named(line).unwrap().name, kept, "{what}");
    });
    // A name that fits is kept to its last letter, and one that does not is cut at sixty as it always was.
    let sixty = format!("{}\u{1F1F7}\u{1F1FA}", "x".repeat(58));
    assert_eq!(look_named(&sixty).unwrap().name, sixty);
    assert_eq!(look_named(&"y".repeat(61)).unwrap().name, "y".repeat(60));
    let russian = "\u{442}\u{435}\u{43c}\u{43d}\u{430}\u{44f} ".repeat(20);
    assert_eq!(look_named(&russian).unwrap().name.chars().count(), 60);
}

#[test]
fn a_profile_of_terminal_app_with_a_name_of_more_than_forty_letters_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(40, "tail", |what, line, kept| {
        assert_eq!(profile_named(line).as_deref(), Some(kept), "{what}");
    });
    let forty = format!("{}\u{1F1F7}\u{1F1FA}", "x".repeat(38));
    assert_eq!(profile_named(&forty).as_deref(), Some(forty.as_str()));
    assert_eq!(profile_named(&"y".repeat(41)).as_deref(), Some("y".repeat(40).as_str()));
    assert_eq!(profile_named("Pro").as_deref(), Some("Pro"));
}

/// The control characters go first and the letters are counted after: a name with a bell after each letter keeps its sixty (forty) letters.
#[test]
fn control_characters_are_left_out_before_the_letters_are_counted() {
    assert_eq!(look_named(&"x\u{7}".repeat(70)).unwrap().name, "x".repeat(60));
    assert_eq!(profile_named(&"x\u{7}".repeat(50)).as_deref(), Some("x".repeat(40).as_str()));
    // A cluster that was torn by a control character in it is whole again once the character is gone.
    let flag_and_bell = format!("{}\u{1F1F7}\u{7}\u{1F1FA}tail", "x".repeat(58));
    assert_eq!(look_named(&flag_and_bell).unwrap().name, format!("{}\u{1F1F7}\u{1F1FA}", "x".repeat(58)));
}

/// A look whose name is nothing but control characters or blanks has no name, as it never had, and a name that is one cluster longer than
/// the count is kept by none of its letters, which is no name either.
#[test]
fn a_name_of_nothing_is_still_refused() {
    for nothing in ["\u{7}\u{1b}\u{7f}\u{85}", "", "   ", "\u{a0}\u{3000}", "\t\n"] {
        assert_eq!(look_named(nothing).unwrap_err(), "has no name", "{nothing:?}");
    }
    let one_cluster = format!("e{}", "\u{301}".repeat(70));
    assert_eq!(look_named(&one_cluster).unwrap_err(), "has no name", "a cluster of 71 letters does not fit in 60");
}

/// The whole corpus of hostile texts as names, at their own lengths: what is kept is a start of the name (its control characters left out, and for a look the marks that turn a line round
/// as well: the picker says its name in a line) that ends where a cluster ends, no longer than the count.
#[test]
fn every_hostile_name_is_cut_whole_as_the_name_of_a_look_and_as_the_name_of_a_profile() {
    for (what, text) in hostile::texts() {
        let clean: String = text.chars().filter(|ch| !ch.is_control()).collect();
        let plain: String = clean.chars().filter(|ch| !crate::wire::is_turning(*ch)).collect();
        match look_named(&text) {
            Ok(look) => hostile::assert_cut_whole(&plain, 60, &look.name),
            Err(why) => assert!(why == "has no name" && plain.trim().is_empty(), "{what}: {why}"),
        }
        let name = profile_named(&text).unwrap_or_else(|| panic!("{what}: a profile has a name"));
        hostile::assert_cut_whole(&clean, 40, &name);
    }
}
