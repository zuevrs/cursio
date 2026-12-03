//! Text that is not ASCII, put through what tidies the name of a tab (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::graphemes::{is_joiner, is_unseen, without_unseen_keeping_joiners};
use crate::testkit::hostile;

/// What a name is before it is cut: one line, with what is not for the eye gone but the joiners that hold two letters or two emoji together (the rule of `clean_name`, said again for the test to read the cut
/// against). Mended to the new fact (b4904, rule 8): every mark that is not for the eye went, joiners too, and a family of emoji came out as four people.
fn uncut(typed: &str) -> String {
    let seen = without_unseen_keeping_joiners(typed);
    let line: Vec<&str> = seen.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect();
    line.join(" ")
}

#[test]
fn what_is_typed_as_the_name_of_a_tab_is_one_line_in_so_many_letters_or_nothing() {
    hostile::each_cut(0, |text, _| {
        // A long name is four cuts of typed letters: what is not for the eye goes out of it, and more than the cut is still left (the assertion says so).
        let long = hostile::long_of(text, MAX_NAME * 4);
        assert!(uncut(text).is_empty() || uncut(&long).chars().count() > MAX_NAME, "{text:?} made a name that is not longer than the cut");
        for typed in [text.to_string(), format!("{text}{text}{text}"), format!("  {text}\n{text}\t"), long] {
            match clean_name(&typed) {
                None => assert!(typed.chars().all(|ch| ch.is_whitespace() || ch.is_control() || is_unseen(ch)), "{typed:?} has something to read in it"),
                Some(name) => {
                    assert!(name.chars().count() <= MAX_NAME, "{} letters", name.chars().count());
                    hostile::assert_cut_whole(&uncut(&typed), MAX_NAME, &name);
                    assert!(name == name.trim() && !name.contains("  "), "{name:?}");
                    // A joiner is in a name where it holds two letters or two emoji together (b4904); no other mark that is not for the eye is.
                    assert!(name.chars().all(|ch| !(ch.is_control() || (is_unseen(ch) && !is_joiner(ch)) || ch.is_whitespace() && ch != ' ')), "{name:?}");
                }
            }
        }
    });
}

#[test]
fn the_label_of_a_project_is_cut_between_clusters_to_fourteen_and_its_width_follows_what_is_shown() {
    hostile::each_cut(0, |text, _| {
        for name in [text.to_string(), hostile::long_of(text, 14), format!("{text}-login-form")] {
            let (shown, width) = label_of(&name);
            hostile::assert_cut_whole(&name, 14, &shown);
            // The width follows the CELLS of what is shown (a han takes two, a mark that goes on its letter none), as it did the letters before the
            // audit `night_text_folding_and_unicode_search`; a label of Latin and Cyrillic letters is as wide as it was.
            assert_eq!(width, 36.0 + unicode_width::UnicodeWidthStr::width(shown.as_str()) as f32 * 6.6, "{shown:?}");
        }
    });
}

/// A person who names a tab or a project with a family of emoji or a flag sees it kept whole or left out, never as a mark that is its first member.
#[test]
fn a_name_with_a_family_or_a_flag_at_the_cut_keeps_it_whole_or_leaves_it_out() {
    let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    let (shown, _) = label_of(&format!("api-server-{family}-two"));
    assert_eq!(shown, "api-server-\u{2026}", "eleven letters are kept and the family needs seven of the two that are left");
    let (shown, _) = label_of(&format!("api-{family}-server-two"));
    assert_eq!(shown, format!("api-{family}-s\u{2026}"), "a family that fits is whole");
    let flags = "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}";
    assert_eq!(label_of(&format!("{}{flags}", "a".repeat(12))).0, format!("{}\u{2026}", "a".repeat(12)), "one letter of room is left and a flag is two");
    // The name that is typed is cut by the same rule at MAX_NAME (a flag stays, and so does a family, whose joiners hold it together: one that does not fit is left out whole).
    let (flags, a) = ("\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}", "a".repeat(MAX_NAME - 2));
    assert_eq!(clean_name(&format!("{a}{flags}")).unwrap(), format!("{}\u{2026}", "a".repeat(MAX_NAME - 2)));
    let a = "a".repeat(MAX_NAME - 3);
    assert_eq!(clean_name(&format!("{a}{flags}")).unwrap(), format!("{a}\u{1F1F7}\u{1F1FA}\u{2026}"));
}
