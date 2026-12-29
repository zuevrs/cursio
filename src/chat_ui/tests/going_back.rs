//! The words of going back (T3-10 of the third audit, the owner's call): the arrow under a message cuts the Thread back ("Go back to here"),
//! and taking FILES back is "Undo", the word the card at the end of a turn already used ("Undo all"). Revert is left where it is git's own word
//! (the Changes panel's "Discard hunk", the diff card's "Undone"); probe names, config keys and CLI words keep it too.

use super::*;
use crate::chat_checkpoint::preview_words;
use crate::chat_msgs::Action;

#[test]
fn the_arrow_says_go_back_and_the_question_under_it_says_undo() {
    assert_eq!(Action::Revert.label(), "Go back to here", "the tip of the arrow and its line in the menu");
    let files = [("a.rs".to_string(), 0, 2), ("b.rs".to_string(), 0, 0)];
    assert_eq!(preview_words(&files), "Undo 2 files (+0 -2)", "the question names what the files would do, in the word of the card at the end of a turn");
    assert_eq!(cards::undo_words(Then::Revert), "Undo", "the way on under a message that is only taken back");
    assert_eq!(cards::undo_words(Then::Send), "Undo files and send", "and under the edit box, which says its words after the files");
    assert_eq!(cards::overwrite_words(Then::Revert), "Overwrite & undo");
    assert_eq!(cards::overwrite_words(Then::Send), "Overwrite & send");
}

#[test]
fn the_arrow_keeps_its_name_for_scripts() {
    assert_eq!(Action::Revert.name(), "revert", "scripts click `msg-revert-N`: a probe name is not a word of the window");
}

/// The text inside the quotes of every string literal in `source` that is code: a comment is left out (a whole line of it or the end of a
/// line), and so is everything from the tests' module on (a lone `#[cfg(test)]` item before it is code like any other).
fn literals_of(source: &str) -> Vec<String> {
    let code = source.split("#[cfg(test)]\nmod ").next().unwrap_or(source);
    let mut found = Vec::new();
    for line in code.lines() {
        let chars: Vec<char> = line.chars().collect();
        let (mut at, mut current, mut inside) = (0, String::new(), false);
        while at < chars.len() {
            let ch = chars[at];
            if inside {
                match ch {
                    '\\' => {
                        // An escape: the next character belongs to the string, whatever it is.
                        at += 1;
                        if let Some(next) = chars.get(at) {
                            current.push(*next);
                        }
                    }
                    '"' => {
                        inside = false;
                        found.push(std::mem::take(&mut current));
                    }
                    _ => current.push(ch),
                }
            } else if ch == '/' && chars.get(at + 1) == Some(&'/') {
                break;
            } else if ch == '\'' && chars.get(at + 2) == Some(&'\'') {
                // A character such as '"' is not the start of a string.
                at += 2;
            } else if ch == '"' {
                inside = true;
            }
            at += 1;
        }
    }
    found
}

#[test]
fn no_word_of_the_thread_that_means_going_back_is_still_called_revert() {
    // The four files that wrote the words of the arrow and of the question under it. A string with a capital `Revert` in one of them is a
    // word of the window that the owner took out; the lower-case `revert` of a probe name is not a word and may stay.
    let files = [
        ("src/chat_ui/cards.rs", crate::testkit::tree::read("src/chat_ui/cards.rs")),
        ("src/chat_ui/view_edit.rs", crate::testkit::tree::read("src/chat_ui/view_edit.rs")),
        ("src/chat_msgs.rs", crate::testkit::tree::read("src/chat_msgs.rs")),
        ("src/chat_checkpoint.rs", crate::testkit::tree::read("src/chat_checkpoint.rs")),
    ];
    for (name, source) in files {
        let literals = literals_of(source);
        assert!(literals.iter().any(|text| text.len() > 3), "{name}: the scan read the strings of the file");
        for text in literals {
            let said_revert = text.contains("Revert") || text.contains("onfirm revert");
            assert!(!said_revert, "{name}: the string {text:?} says Revert; going back in a Thread is `Go back to here`, putting files back is `Undo`");
        }
    }
}

#[test]
fn the_scan_of_strings_reads_what_it_says() {
    let sample = "let a = \"Revert 3 files\"; // \"Revert in a comment\"\n// \"Revert on a line of comment\"\nlet b = \"say \\\"Revert\\\" here\";\nlet c = '\"';";
    assert_eq!(
        literals_of(sample),
        ["Revert 3 files", "say \"Revert\" here"].map(String::from),
        "a comment is not a string, an escaped quote does not end one, and a quote in a character does not begin one"
    );
    let cut = "let a = \"kept\";\n#[cfg(test)]\nmod tests { let b = \"Revert\"; }";
    assert_eq!(literals_of(cut), ["kept".to_string()], "the tests' module is not read");
}
