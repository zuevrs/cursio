//! The dictionary of a scripted run and of the tests (`CURSIO_SPELL_STANDIN`): a few words that are wrong, each with what it is mended to. It is what makes a picture of the
//! field draw the same lines on every computer, whatever languages that one has chosen.

use std::collections::HashMap;
use std::ops::Range;

use super::Dictionary;

/// Words that are wrong, in lower case, and what each is mended to.
pub(super) struct StandIn {
    words: HashMap<String, Vec<String>>,
}

impl StandIn {
    /// Reads `teh:the,tea;wnat:want`: entries between `;`, a word before the colon and its guesses after it, between commas. A word with no colon is wrong with nothing to offer.
    pub(super) fn parse(source: &str) -> StandIn {
        let words = source
            .split(';')
            .filter_map(|entry| {
                let (word, guesses) = entry.split_once(':').unwrap_or((entry, ""));
                let word = word.trim().to_lowercase();
                (!word.is_empty()).then(|| (word, guesses.split(',').map(str::trim).filter(|guess| !guess.is_empty()).map(str::to_string).collect()))
            })
            .collect();
        StandIn { words }
    }
}

impl Dictionary for StandIn {
    /// Every run of letters and apostrophes that is one of the words.
    fn wrong(&self, text: &str) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut start: Option<usize> = None;
        let end_of = |start: usize, end: usize, found: &mut Vec<Range<usize>>| {
            if self.words.contains_key(&text[start..end].to_lowercase()) {
                found.push(start..end);
            }
        };
        for (at, ch) in text.char_indices() {
            let in_word = ch.is_alphabetic() || ch == '\'';
            match (start, in_word) {
                (None, true) => start = Some(at),
                (Some(begun), false) => {
                    end_of(begun, at, &mut found);
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(begun) = start {
            end_of(begun, text.len(), &mut found);
        }
        found
    }

    fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String> {
        text.get(word).and_then(|word| self.words.get(&word.to_lowercase())).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_that_are_wrong_are_found_whole_in_any_case_and_none_inside_another_word() {
        let dictionary = StandIn::parse(" teh : the , tea ; wnat:want;bare ;; :x");
        assert_eq!(dictionary.wrong("teh, Teh and TEH; tehe the wnat bare"), [0..3, 5..8, 13..16, 27..31, 32..36]);
        assert_eq!(dictionary.guesses("TEH", 0..3), ["the", "tea"]);
        assert_eq!(dictionary.guesses("bare", 0..4), Vec::<String>::new(), "a word with no colon has nothing to offer");
        assert_eq!(dictionary.guesses("fine", 0..4), Vec::<String>::new());
        assert_eq!(dictionary.guesses("a teh b", 2..5), ["the", "tea"], "the word is the place in the text");
        assert_eq!(dictionary.guesses("a teh b", 2..99), Vec::<String>::new(), "a place that is not in the text");
        assert!(dictionary.wrong("").is_empty());
    }

    #[test]
    fn an_apostrophe_is_part_of_a_word_and_words_of_other_scripts_are_found() {
        let dictionary = StandIn::parse("dont:don't;превет:привет");
        assert_eq!(dictionary.wrong("I dont know, превет!"), [2..6, 13..25]);
        assert_eq!(dictionary.guesses("превет", 0..12), ["привет"]);
    }
}
