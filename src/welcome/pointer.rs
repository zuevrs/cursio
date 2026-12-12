//! A sentence that sends a person to a page of the window. The words that open the page are marked in the sentence's own text, between `[` and `]`, so that each language marks the words that
//! are the link in its own sentence (a Russian word takes the case of the words around it, so the link cannot be a name that the code puts in). A place that can press the words lays them
//! out as a press (`pieces`); every other place says the sentence plain, with the marks gone (`plain`), so that a sentence that a place does not press reads as it always did.

/// A sentence cut at its marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marked<'a> {
    /// The words before the press.
    pub before: &'a str,
    /// The words of the press, if the sentence has any.
    pub press: Option<&'a str>,
    /// The words after the press.
    pub after: &'a str,
}

/// Cuts `text` at its marks. The first `[` that has a `]` after it with words between them is the press; a mark with no partner, an empty pair and a second pair are words like any other, so a
/// sentence is never lost for a stray bracket.
pub fn split(text: &str) -> Marked<'_> {
    if let Some(open) = text.find('[') {
        if let Some(len) = text[open + 1..].find(']') {
            let press = text[open + 1..open + 1 + len].trim();
            if !press.is_empty() {
                return Marked { before: &text[..open], press: Some(press), after: &text[open + 2 + len..] };
            }
        }
    }
    Marked { before: text, press: None, after: "" }
}

/// The sentence as it is said where nothing is pressed: the marks gone, the words as they stand.
pub fn plain(text: &str) -> String {
    match split(text) {
        Marked { before, press: Some(press), after } => format!("{before}{press}{after}"),
        Marked { .. } => text.to_string(),
    }
}

/// One thing of a sentence that is laid out as running text that wraps: a word, or the press with what stands against it with no space between.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// What stands against the press before it (an opening quote or bracket); empty for a word.
    pub head: String,
    /// The word, or the words of the press, which stay together on one line.
    pub words: String,
    /// What stands against the press after it (a full stop, a comma); empty for a word.
    pub tail: String,
    /// Whether it is the press.
    pub press: bool,
}

impl Piece {
    fn word(words: &str) -> Piece {
        Piece { head: String::new(), words: words.to_string(), tail: String::new(), press: false }
    }
}

/// The sentence cut into the things that a row of words that wraps is made of, so that the press is part of the running text and not a block beside it. A word is one piece; the press is one
/// piece with the marks that touch it. The last two words of the sentence are one piece, so that a narrow window never leaves the last line one word long.
pub fn pieces(text: &str) -> Vec<Piece> {
    let Marked { before, press, after } = split(text);
    let mut words: Vec<&str> = before.split_whitespace().collect();
    let mut out: Vec<Piece> = Vec::new();
    match press {
        None => out.extend(words.into_iter().map(Piece::word)),
        Some(press) => {
            let head = if before.ends_with(char::is_whitespace) { None } else { words.pop() };
            let mut rest = after.split_whitespace();
            let tail = if after.starts_with(char::is_whitespace) { None } else { rest.next() };
            out.extend(words.into_iter().map(Piece::word));
            out.push(Piece { head: head.unwrap_or_default().to_string(), words: press.to_string(), tail: tail.unwrap_or_default().to_string(), press: true });
            out.extend(rest.map(Piece::word));
        }
    }
    if let [.., last_but_one, last] = out.as_slice() {
        if !last_but_one.press && !last.press {
            let joined = Piece::word(&format!("{}\u{a0}{}", last_but_one.words, last.words));
            out.truncate(out.len() - 2);
            out.push(joined);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces as plain tuples, `(head, words, tail, press)`.
    fn shown(text: &str) -> Vec<(String, String, String, bool)> {
        pieces(text).into_iter().map(|piece| (piece.head, piece.words, piece.tail, piece.press)).collect()
    }

    fn word(words: &str) -> (String, String, String, bool) {
        (String::new(), words.to_string(), String::new(), false)
    }

    #[test]
    fn a_sentence_is_cut_at_the_first_pair_of_marks_and_plain_gives_it_back_without_them() {
        let said = "You can sign in from [Settings, Agents].";
        assert_eq!(split(said), Marked { before: "You can sign in from ", press: Some("Settings, Agents"), after: "." });
        assert_eq!(plain(said), "You can sign in from Settings, Agents.");
        assert_eq!(plain("[Settings, Agents] shows how to install one"), "Settings, Agents shows how to install one");
    }

    #[test]
    fn a_mark_that_has_no_partner_and_a_pair_with_nothing_in_it_are_words_and_a_second_pair_is_too() {
        for text in ["no marks at all", "a stray [ bracket", "a stray ] bracket", "] before [", "an empty [] pair", "an empty [ ] pair"] {
            assert_eq!(split(text), Marked { before: text, press: None, after: "" }, "{text}");
            assert_eq!(plain(text), text);
            assert!(pieces(text).iter().all(|piece| !piece.press), "{text}");
        }
        let two = "[One] and [two]";
        assert_eq!(split(two).press, Some("One"));
        assert_eq!(plain(two), "One and [two]", "only the first pair is a press");
    }

    #[test]
    fn the_press_is_one_piece_with_the_marks_that_touch_it_and_every_other_word_is_a_piece() {
        assert_eq!(
            shown("Go to [Settings, Agents], then see it again please"),
            [
                word("Go"),
                word("to"),
                (String::new(), "Settings, Agents".to_string(), ",".to_string(), true),
                word("then"),
                word("see"),
                word("it"),
                word("again\u{a0}please"),
            ],
            "the comma stays against the press and the last two words are one piece"
        );
        assert_eq!(
            shown("Press ([this]) now"),
            [word("Press"), ("(".to_string(), "this".to_string(), ")".to_string(), true), word("now")],
            "what stands against the press on either side goes with it"
        );
    }

    #[test]
    fn a_sentence_that_begins_with_the_press_and_one_that_ends_with_it_and_one_without_any_are_laid_out() {
        assert_eq!(
            shown("[Settings, Agents] shows how to install one"),
            [(String::new(), "Settings, Agents".to_string(), String::new(), true), word("shows"), word("how"), word("to"), word("install\u{a0}one")]
        );
        assert_eq!(shown("Open [Settings, Agents]"), [word("Open"), (String::new(), "Settings, Agents".to_string(), String::new(), true)], "the press is never glued to a word by the rule of the last two");
        assert_eq!(shown("Hello"), [word("Hello")]);
        assert!(shown("").is_empty());
    }

    /// A sentence of the first screen that points to a page has the page's words marked in the language of the window, or the press is lost in that language and only the plain words are left.
    #[test]
    fn every_sentence_of_the_first_screen_that_points_to_a_page_marks_its_words_in_english_and_in_russian() {
        use crate::i18n::{self, Lang};
        use crate::welcome::{plan, Agent};
        for (language, lang) in [("English", Lang::En), ("Russian", Lang::Ru)] {
            let _speaking = i18n::forced::speak(lang);
            let sentences = [
                ("the line under the switch", plan::switch_note_marked().to_string()),
                ("the line that says that no agent was found", plan::none_found_marked()),
                ("the line of an agent that has to sign in", plan::sign_in_marked_of(&[Agent::Claude])),
                ("the line of several that have to sign in", plan::sign_in_marked_of(&[Agent::Claude, Agent::Codex])),
            ];
            for (what, marked) in sentences {
                assert_eq!(marked.matches('[').count(), 1, "{what} in {language} has one press and no other bracket: {marked}");
                assert!(split(&marked).press.is_some(), "{what} in {language} marks the words of the page: {marked}");
                let said = plain(&marked);
                assert!(!said.contains('[') && !said.contains(']'), "{what} in {language} has no mark left where nothing is pressed: {said}");
            }
        }
    }
}
