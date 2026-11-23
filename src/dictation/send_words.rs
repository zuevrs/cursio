//! The words that send (`voice.send_words`, b3379): a word that is said last is not typed, and presses Return in its place.
//!
//! The recognizer gives the words as it heard them, with a capital and a full stop where it thinks they belong, so a word is matched by its
//! letters and digits alone: case, spaces and punctuation do not count. A word counts only as a whole word at the very end of what was said, so
//! `resend` is not `send` and `send the file to Ann` is not sent. This is the order of things only, as the rest of `dictation`: the words that
//! come back are typed by the window.

use super::tidy;

/// What typing one dictation comes to.
#[derive(Debug, PartialEq, Eq)]
pub struct Typing {
    /// The words to type: what was said, less the send word that ended it. It may be empty (only the send word was said).
    pub text: String,
    /// Whether Return follows the words.
    pub send: bool,
}

/// What to type for the words that were said, and whether Return follows: it does when `send` says so for every dictation, and when one of the
/// send words ends them.
pub fn typing(words: &str, send: bool, send_words: &[String]) -> Typing {
    let spoken = tidy(words);
    match without_send_word(&spoken, send_words) {
        Some(text) => Typing { text, send: true },
        None => Typing { text: spoken, send },
    }
}

/// The letters and digits of a word, in lower case: what it is matched by.
fn folded(word: &str) -> String {
    word.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The words that were said without the send word that ended them, or `None` when none of the send words does. When two of them end the words
/// (`send` and `send it`), the longer is the one that goes.
pub fn without_send_word(spoken: &str, send_words: &[String]) -> Option<String> {
    let tokens: Vec<&str> = spoken.split_whitespace().collect();
    // The tokens that have a letter or a digit, with their place: a lone dash or full stop is no word.
    let marks: Vec<(usize, String)> =
        tokens.iter().enumerate().map(|(at, token)| (at, folded(token))).filter(|(_, word)| !word.is_empty()).collect();
    let mut covers = 0;
    for entry in send_words {
        let entry = folded(entry);
        if entry.is_empty() {
            continue;
        }
        // The last tokens, put together, say the entry (`send it` and `sendit` are the same entry).
        let mut joined = String::new();
        for count in 1..=marks.len() {
            joined.insert_str(0, &marks[marks.len() - count].1);
            if joined.len() > entry.len() {
                break;
            }
            if joined == entry {
                covers = covers.max(count);
                break;
            }
        }
    }
    if covers == 0 {
        return None;
    }
    // What stands before the send word, down to the last real word there: a lone dash that the recognizer put before it goes with it, and so
    // does a comma or a colon that it put on the word before.
    let end = marks.len().checked_sub(covers + 1).map_or(0, |before| marks[before].0 + 1);
    let rest = tokens[..end].join(" ");
    Some(rest.trim_end_matches([',', ';', ':']).to_string())
}

/// The words as the field of Settings shows them: apart by a comma and a space.
pub fn words_line(words: &[String]) -> String {
    words.join(", ")
}

/// What was typed in the field of Settings as a list: the words are apart by commas (or semicolons, or lines), each with no blanks round it, none
/// empty and none twice.
pub fn parse_words(text: &str) -> Vec<String> {
    let mut words: Vec<String> =
        text.split([',', ';', '\n']).map(|word| word.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    crate::machine_order::tidy(&mut words);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(of: &[&str]) -> Vec<String> {
        of.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn a_send_word_that_ends_the_words_is_not_typed_and_presses_return() {
        let said = typing("run the tests send", false, &words(&["send", "submit"]));
        assert_eq!(said, Typing { text: "run the tests".to_string(), send: true });
        let said = typing("run the tests submit", false, &words(&["send", "submit"]));
        assert_eq!(said, Typing { text: "run the tests".to_string(), send: true });
    }

    #[test]
    fn with_no_send_word_the_words_are_typed_as_the_setting_says() {
        assert_eq!(typing("run the tests", false, &words(&["send"])), Typing { text: "run the tests".to_string(), send: false });
        assert_eq!(typing("run the tests", true, &words(&["send"])), Typing { text: "run the tests".to_string(), send: true });
        assert_eq!(typing("run the tests", false, &[]), Typing { text: "run the tests".to_string(), send: false });
    }

    #[test]
    fn case_spaces_and_punctuation_do_not_count() {
        let send = words(&["send"]);
        assert_eq!(without_send_word("Run the tests. Send.", &send).as_deref(), Some("Run the tests."));
        assert_eq!(without_send_word("run the tests, SEND", &send).as_deref(), Some("run the tests"));
        assert_eq!(without_send_word("run the tests  send !", &send).as_deref(), Some("run the tests"));
        assert_eq!(without_send_word("run the tests - send.", &send).as_deref(), Some("run the tests"));
        // The entry too: spaces, punctuation and case in what was typed in Settings.
        assert_eq!(without_send_word("go ahead and send it", &words(&[" Send, It! "])).as_deref(), Some("go ahead and"));
        assert_eq!(without_send_word("go ahead and sendit", &words(&["send it"])).as_deref(), Some("go ahead and"));
    }

    #[test]
    fn a_comma_before_the_send_word_goes_with_it() {
        assert_eq!(without_send_word("fix the build, send", &words(&["send"])).as_deref(), Some("fix the build"));
    }

    #[test]
    fn a_send_word_in_the_middle_or_inside_a_longer_word_does_nothing() {
        let send = words(&["send"]);
        assert_eq!(without_send_word("send the file to Ann", &send), None);
        assert_eq!(without_send_word("please resend", &send), None);
        assert_eq!(without_send_word("the sender", &send), None);
        assert_eq!(without_send_word("send it later", &send), None);
    }

    #[test]
    fn the_longest_send_word_that_ends_the_words_goes() {
        let both = words(&["it", "send it"]);
        assert_eq!(without_send_word("run the tests send it", &both).as_deref(), Some("run the tests"));
        assert_eq!(without_send_word("run the tests it", &both).as_deref(), Some("run the tests"));
    }

    #[test]
    fn saying_only_the_send_word_types_nothing_and_presses_return() {
        assert_eq!(typing("Send.", false, &words(&["send"])), Typing { text: String::new(), send: true });
    }

    #[test]
    fn an_empty_entry_or_one_of_punctuation_matches_nothing() {
        assert_eq!(without_send_word("run the tests", &words(&["", "...", " "])), None);
        assert_eq!(without_send_word("", &words(&["send"])), None);
    }

    #[test]
    fn it_works_in_other_alphabets() {
        assert_eq!(without_send_word("запусти тесты Отправить.", &words(&["отправить"])).as_deref(), Some("запусти тесты"));
        assert_eq!(without_send_word("запусти тесты отправь", &words(&["отправить"])), None);
    }

    #[test]
    fn what_is_typed_in_settings_becomes_a_list_and_back() {
        assert_eq!(parse_words("send, submit"), ["send", "submit"]);
        assert_eq!(parse_words("  send ,, submit ;  go   ahead \n send "), ["send", "submit", "go ahead"]);
        assert!(parse_words(" , ; ").is_empty());
        assert_eq!(words_line(&words(&["send", "submit"])), "send, submit");
        assert_eq!(parse_words(&words_line(&words(&["send", "go ahead"]))), ["send", "go ahead"]);
    }
}
