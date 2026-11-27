//! The title that another computer tells of a session, where the words of it are hostile (the audit `night_text_folding_and_unicode_search`): it is believed as one line of words, and what turns a line
//! round is not among them, whichever build of Cursio it came from.

use super::*;

fn told(title: &str) -> Listed {
    Listed { session_id: "s1".to_string(), cwd: "/work/app".to_string(), title: Some(title.to_string()), updated_at: None, resume: "session/load".to_string() }
}

fn believed_title(title: &str) -> Option<String> {
    believed(told(title)).and_then(|listed| listed.title)
}

#[test]
fn the_title_another_computer_told_of_leaves_no_character_that_turns_a_line_round() {
    for text in ["Fix \u{202e}gpj.exe now", "Fix \u{2066}the\u{2069} bug", "\u{202b}Fix\u{202c} it"] {
        let title = believed_title(text).unwrap_or_default();
        assert!(!title.is_empty(), "{text:?}: the rest of the words is still a title");
        assert!(!title.chars().any(crate::wire::is_turning), "{text:?} became {title:?}");
    }
    assert_eq!(believed_title("Fix \u{202e}gpj").as_deref(), Some("Fix gpj"));
}

#[test]
fn the_title_another_computer_told_of_is_one_line_with_a_blank_for_every_break() {
    assert_eq!(believed_title("one\u{2028}two\n three\t four").as_deref(), Some("one two three four"));
    assert_eq!(believed_title("\u{202e}\u{2066}"), None, "words that are nothing but what turns a line round are no title");
}
