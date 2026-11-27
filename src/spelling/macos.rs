//! The Mac's own checker, `NSSpellChecker`: the one that every text field of the system asks, with the languages that the person chose in System Settings and the words they taught it.
//! A text is asked about whole, so that the checker finds the language of the sentence by itself, as it does for any other app (a word of code in a Russian sentence is not wrong in
//! Russian). A text of up to three words is too short for that, and the checker then says nothing, so those few words are asked one by one in the first two of the person's languages that
//! are written as the word is.

use std::ops::Range;
use std::sync::{Mutex, MutexGuard, Once, OnceLock};

use objc2::rc::Retained;
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{NSOrthography, NSRange, NSString, NSTextCheckingType};
use unicode_segmentation::UnicodeSegmentation;

use super::Dictionary;
use super::system::{Script, Units, languages_for, script_of, titled};

/// The Mac's checker. It holds nothing: the checker is the system's one object, asked for at every question.
pub(super) struct System;

/// What `NSSpellChecker` answers where no word is wrong: `NSNotFound`, which is the largest number of its signed kind.
const NOT_FOUND: usize = isize::MAX as usize;

/// The longest text, in words, that is asked about word by word when the whole of it is asked about and nothing is said.
const SHORT: usize = 3;

/// One question at a time, from whichever thread: the checker is the system's and is not told how many threads ask it (the first question may come from the thread that wakes it).
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The writings whose language is kept, each with the name that the system knows it by: four letters, written in small letters here and with a capital by `titled`.
const WRITINGS: [(Script, &str); 3] = [(Script::Latin, "latn"), (Script::Cyrillic, "cyrl"), (Script::Greek, "grek")];

/// The language that the checker found for each of the `WRITINGS` in the last text that had one, so that the words it offers for a word are the ones of that language.
static FOUND: Mutex<[Option<String>; 3]> = Mutex::new([None, None, None]);

fn only_one() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The tag of this program's one document, for the checker's lists of what was ignored and what was mended.
fn document_tag() -> isize {
    static TAG: OnceLock<isize> = OnceLock::new();
    *TAG.get_or_init(NSSpellChecker::uniqueSpellDocumentTag)
}

/// The person's languages, in the order they chose, as the system names them.
fn preferred(checker: &NSSpellChecker) -> Vec<String> {
    checker.userPreferredLanguages().to_vec().iter().map(|tag| tag.to_string()).collect()
}

/// Keeps the language that the checker found for each writing in the text that it has just been asked about.
fn remember(orthography: &Option<Retained<NSOrthography>>) {
    let Some(orthography) = orthography else { return };
    let mut found = FOUND.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    for (slot, (_, name)) in found.iter_mut().zip(WRITINGS) {
        let language = orthography.dominantLanguageForScript(&NSString::from_str(&titled(name))).map(|tag| tag.to_string()).filter(|tag| tag != "und");
        if language.is_some() {
            *slot = language;
        }
    }
}

fn found_for(script: Script) -> Option<String> {
    let found = FOUND.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    WRITINGS.iter().position(|(writing, _)| *writing == script).and_then(|at| found[at].clone())
}

/// Whether the checker calls the word wrong in that language.
fn wrong_in(checker: &NSSpellChecker, word: &str, language: &str) -> bool {
    let word = NSString::from_str(word);
    let language = NSString::from_str(language);
    // SAFETY: both strings live through the call, which keeps nothing of them, and the pointer for the count of words is null, which it takes to mean that none is wanted.
    let at = unsafe { checker.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(&word, 0, Some(&language), false, document_tag(), std::ptr::null_mut()) };
    at.location != NOT_FOUND
}

/// The words of a text of up to `SHORT` words that every one of the first two languages of the person for their writing calls wrong.
fn short_text(checker: &NSSpellChecker, text: &str) -> Vec<Range<usize>> {
    let words: Vec<(usize, &str)> = text.unicode_word_indices().collect();
    if words.is_empty() || words.len() > SHORT {
        return Vec::new();
    }
    let preferred = preferred(checker);
    words
        .into_iter()
        .filter(|(_, word)| {
            let languages = languages_for(word, &preferred, 2);
            !languages.is_empty() && languages.iter().all(|language| wrong_in(checker, word, language))
        })
        .map(|(at, word)| at..at + word.len())
        .collect()
}

impl Dictionary for System {
    fn wrong(&self, text: &str) -> Vec<Range<usize>> {
        let _only = only_one();
        let checker = NSSpellChecker::sharedSpellChecker();
        let units = Units::of(text);
        let string = NSString::from_str(text);
        let mut orthography: Option<Retained<NSOrthography>> = None;
        // SAFETY: the string lives through the call and the options are none; `orthography` is the place the call puts the writing and language that it found in, and the pointer for the
        // count of words is null, which it takes to mean that none is wanted.
        let results = unsafe {
            checker.checkString_range_types_options_inSpellDocumentWithTag_orthography_wordCount(
                &string,
                NSRange::new(0, units.len()),
                NSTextCheckingType::Spelling.0,
                None,
                document_tag(),
                Some(&mut orthography),
                std::ptr::null_mut(),
            )
        };
        remember(&orthography);
        let mut wrong: Vec<Range<usize>> = results
            .to_vec()
            .iter()
            .filter_map(|result| {
                let place = result.range();
                units.bytes(place.location, place.length)
            })
            .collect();
        if wrong.is_empty() {
            wrong = short_text(&checker, text);
        }
        wrong.sort_by_key(|place| place.start);
        wrong
    }

    fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String> {
        let Some(spelled) = text.get(word.clone()) else { return Vec::new() };
        let _only = only_one();
        let checker = NSSpellChecker::sharedSpellChecker();
        // The language that the checker found for this writing in the last text first (a right click asks about the text that it has just been asked about), then the first two of the person's.
        let mut languages: Vec<String> = found_for(script_of(spelled)).into_iter().collect();
        for tag in languages_for(spelled, &preferred(&checker), 2) {
            if !languages.iter().any(|known| known == tag) {
                languages.push(tag.to_string());
            }
        }
        // The text goes with the word and the place of the word in it, as for any other app: what stands around a word is part of what the checker can tell of it.
        let string = NSString::from_str(text);
        let units = |part: &str| part.encode_utf16().count();
        let range = NSRange::new(units(&text[..word.start]), units(spelled));
        for language in languages {
            let tag = NSString::from_str(&language);
            let offered = checker.guessesForWordRange_inString_language_inSpellDocumentWithTag(range, &string, Some(&tag), document_tag());
            let offered: Vec<String> = offered.map(|array| array.to_vec().iter().map(|guess| guess.to_string()).collect()).unwrap_or_default();
            if !offered.is_empty() {
                return offered;
            }
        }
        Vec::new()
    }
}

/// Wakes the checker, once, on a thread of its own: the first question that it is asked after it was last used can take half a second while the system starts it, and the field of a
/// Thread must not stand still for that.
pub(super) fn warm() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = std::thread::Builder::new().name("spelling-warm".into()).spawn(|| {
            let _ = System.wrong("warm up the checker");
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list of one place. `[a..b]` written out is what clippy takes for a mistake (a list of every number from `a` to `b`).
    fn one(place: Range<usize>) -> Vec<Range<usize>> {
        vec![place]
    }

    /// The system's own checker, where it answers at all (a sandbox may not let a test reach it, and a Mac may have no dictionary for the sentence): it calls the misspelled word wrong, and
    /// no other, and has the right word among what it offers.
    #[test]
    fn the_checker_of_the_mac_calls_a_misspelled_english_word_wrong_and_offers_the_right_one_where_it_answers_at_all() {
        let text = "I wnat to go home now";
        let wrong = System.wrong(text);
        if wrong.is_empty() {
            eprintln!("the checker of this Mac gave no answer for an English sentence: nothing here to check");
            return;
        }
        assert_eq!(wrong, one(2..6), "{text}");
        let guesses = System.guesses(text, 2..6);
        assert!(guesses.iter().any(|guess| guess == "want"), "{guesses:?}");
    }
}
