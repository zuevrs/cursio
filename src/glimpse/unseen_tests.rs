//! The names of a window are what the app wrote, and an app may write what is not for the eye: a mark that turns the line round (a title that reads backwards), one that takes no room, one that
//! hides a stretch. A name is one line of what a person reads (`graphemes::is_unseen` is what the rest of the program takes out of the words that others wrote); the two joiners that hold a
//! family of emoji and the letters of some scripts together stay, as they do where a verb of a notice is cleaned.

use super::*;
use crate::graphemes::is_unseen;

fn is_joiner(ch: char) -> bool {
    matches!(ch, '\u{200c}' | '\u{200d}')
}

#[test]
fn a_name_has_no_mark_that_turns_the_line_round_or_takes_no_room() {
    let unseen: Vec<char> = (0..=0x10ffff_u32).filter_map(char::from_u32).filter(|&ch| is_unseen(ch) && !is_joiner(ch)).collect();
    assert!(unseen.contains(&'\u{202e}') && unseen.contains(&'\u{200b}') && unseen.contains(&'\u{feff}'), "the set that is looked at is the program's own");
    for ch in unseen {
        let glimpse = Glimpse::new(&format!("No{ch}tes"), &format!("a{ch}b {ch} c{ch}"), None);
        assert_eq!((glimpse.app.as_str(), glimpse.title.as_str()), ("Notes", "ab c"), "{ch:?}");
        assert!(!glimpse.label().chars().any(is_unseen), "{ch:?} in the label");
        assert!(!glimpse.words().chars().any(is_unseen), "{ch:?} in the file under the chip");
        assert_eq!(Glimpse::read(&glimpse.words()), Some(glimpse), "{ch:?}: what is read back is what was made");
    }
}

#[test]
fn a_name_that_is_nothing_but_marks_is_no_name() {
    let glimpse = Glimpse::new("\u{200b}\u{202e}\u{feff}", "\u{2060}", None);
    assert_eq!((glimpse.app.as_str(), glimpse.title.as_str()), ("", ""));
    assert_eq!(glimpse.label(), "");
}

#[test]
fn the_joiners_of_a_family_of_emoji_and_of_a_script_stay_in_a_name() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let glimpse = Glimpse::new(&format!("Family {family}"), "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}", None);
    assert_eq!(glimpse.app, format!("Family {family}"));
    assert_eq!(glimpse.title, "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}");
}

#[test]
fn the_marks_do_not_count_towards_the_length_of_a_name() {
    // 60 letters with a mark between each pair are 60 letters, and a name that is cut is cut at what a person sees.
    let letters: String = std::iter::repeat_n("a\u{200b}", MOST_APP).collect();
    assert_eq!(Glimpse::new(&letters, "", None).app, "a".repeat(MOST_APP));
}
