//! The spell check of the field of a Thread: the lines under the words (`chat_ui/view_spell.rs`, the switch `spell_check` of the settings, off until it is switched on) and the words that the menu
//! of the right button offers for a word (`chat_ui/spelling.rs`, there with the switch on or off). Both ask the one dictionary here, and the system's own: a Mac asks `NSSpellChecker`
//! (`spelling/macos.rs`) and a PC asks `ISpellChecker` (`spelling/windows.rs`), so the languages are the ones the person chose in the system and a word they taught it is a word here too.
//! Nothing is sent anywhere and nothing is added to the system's dictionary. What this file and `spelling/policy.rs` keep is what is not the system's to say: which of the words that it calls
//! wrong count at all (a word of code, a name or a chip, and a word that is still being typed, do not), what a text is cut to before it is asked about, which word a right click means, and the
//! stand-in dictionary that a scripted run or a test asks in its place.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

mod policy;
mod stand_in;
#[cfg(any(target_os = "macos", windows, test))]
mod system;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

pub(crate) use policy::{being_typed, flagged};

/// What the system is asked.
pub(crate) trait Dictionary {
    /// The places in `text`, in bytes, of the words that are spelled wrong, as the system says it, first to last.
    fn wrong(&self, text: &str) -> Vec<Range<usize>>;
    /// What the system offers in the place of the word that stands at `word` of `text`, the best first; none where it has nothing to offer. The text goes with the word, and not the word alone,
    /// because the system finds the language of a text from what it is given: `teh` alone has no language, and in a text of English it is a word of English that is spelled wrong.
    fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String>;
}

/// The most of one text that is asked about, in bytes: a long paste is no prose to check, and the work of one frame must stay small.
pub(crate) const MOST_BYTES: usize = 8_000;

/// How many other words a right click offers for a word that is wrong.
pub(crate) const MOST_GUESSES: usize = 5;

thread_local! {
    /// The dictionary that this thread asks, made at the first need: the stand-in of a scripted run, or the system's. `Some(None)` is a computer that has none. The window is one thread, and
    /// what the system gives (a COM object on Windows) belongs to the thread that asked for it.
    static ASKED: RefCell<Option<Option<Rc<dyn Dictionary>>>> = const { RefCell::new(None) };
}

/// The dictionary to ask, or none where there is none (a system that has no checker, or a Windows with no language that has one).
pub(crate) fn dictionary() -> Option<Rc<dyn Dictionary>> {
    ASKED.with(|slot| slot.borrow_mut().get_or_insert_with(choose).clone())
}

/// Tells this thread which dictionary to ask, so that a test never depends on the languages of the computer it runs on (`None`: there is none).
#[cfg(test)]
pub(crate) fn ask_instead(dictionary: Option<Rc<dyn Dictionary>>) {
    ASKED.with(|slot| *slot.borrow_mut() = Some(dictionary));
}

/// Tells this thread to ask a stand-in with these words (`teh:the,tea;wnat:want`).
#[cfg(test)]
pub(crate) fn ask_stand_in(words: &str) {
    ask_instead(Some(Rc::new(stand_in::StandIn::parse(words))));
}

fn choose() -> Option<Rc<dyn Dictionary>> {
    use std::env::var;
    // `CURSIO_SPELL_STANDIN` names a dictionary of a scripted run's own in the place of the system's: the words that are wrong, each with what it is mended to (`teh:the,tea;wnat:want`), so that
    // what the run draws does not depend on the languages of the computer it is on. Only the build that the scripts use reads it; the one that ships asks the system.
    let words = if cfg!(feature = "offscreen") { var("CURSIO_SPELL_STANDIN").ok().filter(|words| !words.trim().is_empty()) } else { None };
    match words {
        Some(words) => Some(Rc::new(stand_in::StandIn::parse(&words))),
        None => of_the_system(),
    }
}

#[cfg(all(not(test), target_os = "macos"))]
fn of_the_system() -> Option<Rc<dyn Dictionary>> {
    Some(Rc::new(macos::System))
}

#[cfg(all(not(test), windows))]
fn of_the_system() -> Option<Rc<dyn Dictionary>> {
    windows::System::open().map(|system| Rc::new(system) as Rc<dyn Dictionary>)
}

#[cfg(any(test, not(any(target_os = "macos", windows))))]
fn of_the_system() -> Option<Rc<dyn Dictionary>> {
    None
}

/// Wakes the system's checker, once, off the window's thread: the first question that a Mac's checker is asked after it was last used can take half a second while it starts, and the
/// field of a Thread must not stand still for it. A system that needs nothing of the kind does nothing.
pub(crate) fn warm() {
    #[cfg(target_os = "macos")]
    {
        if !cfg!(test) {
            macos::warm();
        }
    }
}

/// The part of a text that is asked about: all of it, or its first `MOST_BYTES` cut at a whole character.
fn head(text: &str) -> &str {
    if text.len() <= MOST_BYTES {
        return text;
    }
    let mut cut = MOST_BYTES;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    &text[..cut]
}

/// How much of the text on either side of a word goes to the dictionary at most when a right click asks about it: a field is usually shorter, and a pasted log is not handed over whole.
const MOST_AROUND: usize = 400;

/// What of `text` goes to the dictionary with the word at `word`, as a range of it: the text on either side of the word, `MOST_AROUND` bytes at most, cut at a whole letter.
fn context_around(text: &str, word: &Range<usize>) -> Range<usize> {
    let mut from = word.start.saturating_sub(MOST_AROUND).min(text.len());
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let mut to = word.end.saturating_add(MOST_AROUND).min(text.len());
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    from..to
}

/// The word that a right click means, and what the dictionary offers in its place (at most `MOST_GUESSES`, none that is blank, the word itself or twice). The word is one that has a line under
/// it (`flagged`: the dictionary calls it wrong and nothing leaves it alone) and that either touches the caret, at any place of it or at either end, or is exactly what is selected: a part of a
/// word, or more than one word, selected is no word. `skips` are the places of the chips of the field. The place of the word is in `text`; only the text around it goes to the dictionary
/// (`context_around`). None where there is no such word.
pub(crate) fn under_the_caret(dictionary: &dyn Dictionary, text: &str, selected: &Range<usize>, caret: usize, skips: &[Range<usize>]) -> Option<(Range<usize>, Vec<String>)> {
    let place = if selected.is_empty() { caret..caret } else { selected.clone() };
    let around = context_around(text, &place);
    let context = text.get(around.clone()).filter(|context| !context.trim().is_empty())?;
    let (from, to) = (place.start.checked_sub(around.start)?, place.end.checked_sub(around.start)?);
    let skips: Vec<Range<usize>> = skips
        .iter()
        .filter(|chip| chip.start < around.end && around.start < chip.end)
        .map(|chip| chip.start.max(around.start) - around.start..chip.end.min(around.end) - around.start)
        .collect();
    let wrong = dictionary.wrong(context);
    let word = flagged(context, &wrong, &skips).into_iter().find(|word| if selected.is_empty() { word.start <= from && from <= word.end } else { *word == (from..to) })?;
    let was = &context[word.clone()];
    let mut offers: Vec<String> = Vec::new();
    for guess in dictionary.guesses(context, word.clone()) {
        if offers.len() < MOST_GUESSES && !guess.trim().is_empty() && guess != was && !offers.contains(&guess) {
            offers.push(guess);
        }
    }
    Some((word.start + around.start..word.end + around.start, offers))
}

/// What the system said of the text it was asked about last: a frame that draws the same words again (the caret moved, the window was drawn for another reason) does not ask again.
#[derive(Default)]
pub(crate) struct Said {
    text: String,
    wrong: Vec<Range<usize>>,
}

impl Said {
    /// The words of `text` that are spelled wrong, as the system says; asked for again only where the text is not the one that was asked about last. A text of nothing but blanks
    /// is not asked about.
    pub(crate) fn wrong(&mut self, dictionary: &dyn Dictionary, text: &str) -> &[Range<usize>] {
        let text = head(text);
        if self.text != text {
            self.wrong = if text.trim().is_empty() { Vec::new() } else { dictionary.wrong(text) };
            self.text = text.to_string();
        }
        &self.wrong
    }

    /// What is said of nothing: the next text is asked about whatever it is.
    pub(crate) fn forget(&mut self) {
        *self = Said::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A dictionary that counts how often it is asked, and calls "teh" wrong.
    struct Counting(Cell<usize>);

    impl Dictionary for Counting {
        fn wrong(&self, text: &str) -> Vec<Range<usize>> {
            self.0.set(self.0.get() + 1);
            text.match_indices("teh").map(|(at, word)| at..at + word.len()).collect()
        }
        fn guesses(&self, _: &str, _: Range<usize>) -> Vec<String> {
            vec!["the".into()]
        }
    }

    /// A list of one place. `[a..b]` written out is what clippy takes for a mistake (a list of every number from `a` to `b`).
    fn one(place: Range<usize>) -> Vec<Range<usize>> {
        vec![place]
    }

    #[test]
    fn the_same_text_is_asked_about_once_and_another_text_is_asked_about_again() {
        let dictionary = Counting(Cell::new(0));
        let mut said = Said::default();
        assert_eq!(said.wrong(&dictionary, "fix teh bug"), one(4..7));
        assert_eq!(said.wrong(&dictionary, "fix teh bug"), one(4..7));
        assert_eq!(dictionary.0.get(), 1, "a frame that draws the same words again asks nothing");
        assert_eq!(said.wrong(&dictionary, "fix teh bug teh"), [4..7, 12..15]);
        assert_eq!(dictionary.0.get(), 2);
        said.forget();
        assert_eq!(said.wrong(&dictionary, "fix teh bug teh"), [4..7, 12..15]);
        assert_eq!(dictionary.0.get(), 3, "what is forgotten is asked again");
    }

    #[test]
    fn a_text_of_blanks_is_not_asked_about() {
        let dictionary = Counting(Cell::new(0));
        let mut said = Said::default();
        assert!(said.wrong(&dictionary, "").is_empty());
        assert!(said.wrong(&dictionary, " \n\t ").is_empty());
        assert_eq!(dictionary.0.get(), 0);
    }

    #[test]
    fn a_long_text_is_cut_at_a_whole_character_before_it_is_asked_about() {
        // Two-byte letters, so that the cut falls inside one.
        let text = "é".repeat(MOST_BYTES);
        let cut = head(&text);
        assert!(cut.len() <= MOST_BYTES && cut.len() >= MOST_BYTES - 1, "{} bytes", cut.len());
        assert!(text.is_char_boundary(cut.len()));
        assert_eq!(head("short"), "short");
    }

    #[test]
    fn a_stand_in_named_by_the_variable_is_what_a_run_asks() {
        let dictionary = stand_in::StandIn::parse("teh:the,tea;wnat:want");
        assert_eq!(dictionary.wrong("teh and wnat and the"), [0..3, 8..12]);
        assert_eq!(dictionary.guesses("teh and wnat and the", 0..3), ["the", "tea"]);
    }

    /// What the dictionary is handed, each time it is asked.
    #[derive(Default)]
    struct Records {
        wrong: RefCell<Vec<String>>,
        guesses: RefCell<Vec<(String, Range<usize>)>>,
    }

    impl Dictionary for Records {
        fn wrong(&self, text: &str) -> Vec<Range<usize>> {
            self.wrong.borrow_mut().push(text.to_string());
            text.match_indices("teh").map(|(at, word)| at..at + word.len()).collect()
        }
        fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String> {
            self.guesses.borrow_mut().push((text.to_string(), word));
            Vec::new()
        }
    }

    fn around(text: &str, word: &str) -> String {
        let at = text.find(word).unwrap();
        let range = context_around(text, &(at..at + word.len()));
        assert!(range.start <= at && at + word.len() <= range.end, "the word is inside what is handed over: {range:?}");
        text[range].to_string()
    }

    #[test]
    fn a_text_that_is_not_long_goes_to_the_dictionary_whole() {
        let text = "Fix the build. I recieve teh files.\nThen stop.";
        assert_eq!(around(text, "teh"), text);
        assert_eq!(around("teh", "teh"), "teh", "a field of one word");
        assert_eq!(context_around("", &(0..0)), 0..0);
        assert_eq!(context_around("teh", &(9..9)), 0..3, "a place past the end hands over the text as it is");
    }

    #[test]
    fn a_long_text_is_cut_to_what_stands_around_the_word_and_never_inside_a_letter() {
        let long = format!("{}teh{}", "word ".repeat(500), " word".repeat(500));
        let text = around(&long, "teh");
        assert!(text.len() <= 2 * MOST_AROUND + "teh".len(), "{} bytes", text.len());
        assert!(text.len() > MOST_AROUND, "enough of it to tell the language by: {} bytes", text.len());
        let russian = format!("{}\u{43f}\u{440}\u{432}\u{438}\u{435}\u{442}{}", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} ".repeat(300), " \u{43c}\u{438}\u{440}".repeat(300));
        let text = around(&russian, "\u{43f}\u{440}\u{432}\u{438}\u{435}\u{442}");
        assert!(text.len() <= 2 * MOST_AROUND + 12, "{} bytes", text.len());
        assert!(text.contains("\u{43f}\u{440}\u{432}\u{438}\u{435}\u{442}"));
    }

    #[test]
    fn the_word_of_a_long_text_is_found_in_the_whole_and_asked_about_in_the_text_around_it() {
        let dictionary = Records::default();
        let long = format!("{}teh{}", "word ".repeat(500), " word".repeat(500));
        let at = long.find("teh").unwrap();
        let (word, _) = under_the_caret(&dictionary, &long, &(at..at), at, &[]).expect("the word of a long text");
        assert_eq!(word, at..at + 3, "the place is the one of the whole text");
        let handed = dictionary.guesses.borrow().last().cloned().unwrap();
        assert!(handed.0.len() <= 2 * MOST_AROUND + 3, "{} bytes", handed.0.len());
        assert_eq!(&handed.0[handed.1.clone()], "teh", "the place is the one of the text that was handed over");
        assert_eq!(*dictionary.wrong.borrow(), [handed.0], "the dictionary was asked the same text for which words are wrong");
    }

    #[test]
    fn the_word_under_the_caret_is_one_that_has_a_line_and_the_caret_may_be_at_either_end_of_it() {
        let dictionary = stand_in::StandIn::parse("teh:the,tea;zzz:");
        let text = "fix teh bug zzz";
        let asked = |selected: Range<usize>, caret: usize| under_the_caret(&dictionary, text, &selected, caret, &[]);
        for caret in 4..=7 {
            assert_eq!(asked(caret..caret, caret), Some((4..7, vec!["the".to_string(), "tea".to_string()])), "the caret at {caret}");
        }
        for caret in [0, 3, 8, 10, 11] {
            assert_eq!(asked(caret..caret, caret), None, "the caret at {caret}");
        }
        assert_eq!(asked(12..12, 13), Some((12..15, Vec::new())), "a word that it has nothing to offer for");
        assert_eq!(asked(4..7, 7), Some((4..7, vec!["the".to_string(), "tea".to_string()])), "a selection that is the word");
        assert_eq!(asked(4..6, 6), None, "a part of a word is no word");
        assert_eq!(asked(0..7, 7), None, "and more than one word is none");
    }

    #[test]
    fn what_the_lines_leave_alone_gets_no_words_either_and_a_chip_is_no_word() {
        let dictionary = stand_in::StandIn::parse("teh:the;refactor:;zzz:");
        let asked = |text: &str, caret: usize, chips: &[Range<usize>]| under_the_caret(&dictionary, text, &(caret..caret), caret, chips).map(|(word, _)| word);
        assert_eq!(asked("Teh bug", 1, &[]), Some(0..3), "a capital that begins a sentence is a word like another");
        assert_eq!(asked("I met Teh", 8, &[]), None, "a capital in the middle of one is a name");
        assert_eq!(asked("fix the refactor", 12, &[]), None, "a word of the work with agents");
        assert_eq!(asked("run `teh` now", 6, &[]), None, "code");
        assert_eq!(asked("see teh_files", 5, &[]), None, "a name");
        assert_eq!(asked("fix teh bug", 5, &one(4..7)), None, "a chip");
        assert_eq!(asked("fix teh bug", 5, &one(8..11)), Some(4..7), "a chip elsewhere in the field leaves it alone");
        assert_eq!(asked("fix teh bug", 5, &one(0..3)), Some(4..7), "a chip that ends before the word");
        let long = format!("{}teh{}", "word ".repeat(500), " word".repeat(500));
        let at = long.find("teh").unwrap();
        assert_eq!(asked(&long, at + 1, &one(at..at + 3)), None, "a chip of a long text, in the text that goes to the dictionary");
    }

    #[test]
    fn what_the_dictionary_offers_is_five_at_most_none_twice_and_not_the_word_itself() {
        let dictionary = stand_in::StandIn::parse("teh:teh,the, ,the,tech,ten,tea,tee,tel,tex");
        let (_, offers) = under_the_caret(&dictionary, "teh", &(0..0), 1, &[]).expect("a word");
        assert_eq!(offers, ["the", "tech", "ten", "tea", "tee"]);
    }

    #[test]
    fn a_test_that_names_a_dictionary_is_given_it_and_one_that_names_none_has_none() {
        ask_instead(Some(Rc::new(Counting(Cell::new(0)))));
        assert!(dictionary().is_some());
        ask_instead(None);
        assert!(dictionary().is_none(), "no test reaches the system's own checker");
    }
}
