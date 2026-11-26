//! Spelling in the field of a Thread (b1695): a right-click on a word that the spell checker of the system does not know puts what it would write at the top of the menu, and a press on one
//! writes it in the place of the word, as one step that Undo takes back. The rest of the menu is the field's own (`Cut`, `Copy`, `Paste`, `Select All`, with the same lines greyed as the
//! kit greys them) and the guesses stand over it with a line between, as in the text fields of the system. Nothing is underlined while a person types, nothing is changed without a press and no word
//! leaves the computer: the checker is the system's, and where a system has none the menu is the field's own.
//!
//! What is asked about is a word of a language: letters, with an apostrophe inside. A name with a digit, a dash, a dot, a slash or an underscore in it, a command, a mention, a word in capitals
//! (`API`), one with a capital inside (`ChatView`) and what stands in backticks are code or names, and the menu does not call them wrong. The checker is given the text around the word and not the word
//! alone, because it finds the language of a text from what there is of it (`context_around`). `word_at`, `context_around` and `Speller` are plain and have their own tests; the system's checker is
//! `mac::System`, which is built in a test but never asked.

use gpui_kit::component::input::{Copy as CopyText, Cut, Paste, SelectAll, TextareaState};
use gpui_kit::component::native_menu::NativeMenu;
use gpui_kit::{Action, App, Context, Entity, SharedString, Window};
use std::ops::Range;
use std::rc::Rc;

use super::ChatView;

/// The line of the menu that says the checker has nothing to offer for a word that it does not know.
const NO_GUESSES: &str = tr_const!("No Guesses Found");
const CUT: &str = tr_const!("Cut");
const COPY: &str = tr_const!("Copy");
const PASTE: &str = tr_const!("Paste");
const SELECT_ALL: &str = tr_const!("Select All");

/// How many guesses the menu lists at most.
pub(super) const MOST_GUESSES: usize = 5;

/// What a spell checker says of a word.
pub(super) trait Speller {
    /// `text` is what stands around the word and `word` is where the word stands in it. `None` for a word that is spelled well, or one that the checker cannot say anything of. Otherwise what the
    /// checker would write in its place, the best first (maybe nothing).
    fn guesses(&self, text: &str, word: Range<usize>) -> Option<Vec<String>>;
}

/// A press on a guess: the word `was` stands at `from..to` of the field, and `with` is written in its place. An empty `with` is the line that says there is no guess, which is greyed and
/// never pressed.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub(super) struct Respell {
    pub from: usize,
    pub to: usize,
    pub was: String,
    pub with: String,
}

/// One line of the menu of the field, as a plain value that a test can read (`native` makes the menu of it).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    Guess(Respell),
    NoGuesses,
    Rule,
    Cut { off: bool },
    Copy { off: bool },
    Paste { off: bool },
    SelectAll,
}

/// The checker of the system where there is one. A test never asks it: the checker of a test is the one that the test sets up (`use_in_test`), and with none no word is wrong.
fn system() -> Rc<dyn Speller> {
    #[cfg(target_os = "macos")]
    {
        if !cfg!(test) {
            return Rc::new(mac::System);
        }
    }
    Rc::new(Silent)
}

/// Where the system has no checker that Cursio asks, and in every test, no word is wrong.
struct Silent;

impl Speller for Silent {
    fn guesses(&self, _: &str, _: Range<usize>) -> Option<Vec<String>> {
        None
    }
}

#[cfg(test)]
thread_local! {
    static IN_TEST: std::cell::RefCell<Option<Rc<dyn Speller>>> = const { std::cell::RefCell::new(None) };
}

/// The checker that the menu asks: the system's, and in a test the one that the test set up.
fn current() -> Rc<dyn Speller> {
    #[cfg(test)]
    {
        IN_TEST.with(|slot| slot.borrow().clone()).unwrap_or_else(system)
    }
    #[cfg(not(test))]
    {
        system()
    }
}

/// A test says which checker the menus of its window ask, until the guard is dropped.
#[cfg(test)]
pub(super) fn use_in_test(speller: Rc<dyn Speller>) -> impl Drop {
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            IN_TEST.with(|slot| *slot.borrow_mut() = None);
        }
    }
    IN_TEST.with(|slot| *slot.borrow_mut() = Some(speller));
    Back
}

fn opens(c: char) -> bool {
    matches!(c, '(' | '[' | '{' | '<' | '"' | '\'' | '\u{2018}' | '\u{201c}' | '\u{201e}' | '\u{ab}')
}

fn closes(c: char) -> bool {
    matches!(c, ')' | ']' | '}' | '>' | '"' | '\'' | '\u{2019}' | '\u{201d}' | '\u{bb}' | ',' | '.' | ';' | ':' | '!' | '?' | '\u{2026}')
}

/// Whether `word` is one that a checker is asked about (see the top of the file).
fn is_word(word: &str) -> bool {
    let letters: Vec<char> = word.chars().collect();
    let inside = |at: usize| at > 0 && at + 1 < letters.len() && letters[at - 1].is_alphabetic() && letters[at + 1].is_alphabetic();
    letters.len() >= 2
        && letters.iter().enumerate().all(|(at, c)| c.is_alphabetic() || (matches!(c, '\'' | '\u{2019}') && inside(at)))
        && !letters.iter().all(|c| c.is_uppercase())
        && !letters.iter().skip(1).any(|c| c.is_uppercase())
}

/// The word at the place `at` of `text`, as the range of its bytes, when it is one that a checker is asked about. The place may be at either end of the word.
pub(super) fn word_at(text: &str, at: usize) -> Option<Range<usize>> {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let mut from = text[..at].char_indices().rev().find(|(_, c)| c.is_whitespace()).map_or(0, |(place, c)| place + c.len_utf8());
    let mut to = text[at..].char_indices().find(|(_, c)| c.is_whitespace()).map_or(text.len(), |(place, _)| at + place);
    while let Some(c) = text[from..to].chars().next().filter(|c| opens(*c)) {
        from += c.len_utf8();
    }
    while let Some(c) = text[from..to].chars().next_back().filter(|c| closes(*c)) {
        to -= c.len_utf8();
    }
    (from <= at && at <= to && is_word(&text[from..to])).then_some(from..to)
}

/// The word that a selection is, when the selection is exactly one.
fn word_selected(text: &str, selected: &Range<usize>) -> Option<Range<usize>> {
    let word = text.get(selected.clone())?;
    is_word(word).then(|| selected.clone())
}

/// How much of the text on either side of a word goes to the checker at most: a field is usually shorter, and a pasted log is not handed over whole.
const MOST_AROUND: usize = 400;

/// What of `text` goes to the checker with `word`, as a range of it: the text on either side of the word, `MOST_AROUND` bytes at most, cut at a whole letter. A checker finds the language of a text from
/// what it is given, and a text says much more of it than one word does: `teh` alone has no language, and in a text of English it is a word of English that is spelled wrong.
fn context_around(text: &str, word: &Range<usize>) -> Range<usize> {
    let mut from = word.start.saturating_sub(MOST_AROUND);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let mut to = (word.end + MOST_AROUND).min(text.len());
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    from..to
}

/// What the menu of the field holds now: the guesses for the word under the cursor, or the word that is selected, and the field's own lines.
pub(super) fn lines(input: &TextareaState, speller: &dyn Speller) -> Vec<Line> {
    lines_of(input.is_editable(), input.is_copyable(), &input.value(), input.selected_range(), input.cursor(), speller)
}

/// `lines` for what the field says of itself: whether the person may type in it, whether anything that can be copied is selected, its text, the selection and the cursor. A field that
/// cannot be typed in is offered nothing to change, so it has no guesses and its Cut and Paste are greyed.
pub(super) fn lines_of(editable: bool, copyable: bool, text: &str, selected: Range<usize>, cursor: usize, speller: &dyn Speller) -> Vec<Line> {
    let word = if selected.is_empty() { word_at(text, cursor) } else { word_selected(text, &selected) };
    let mut lines = Vec::new();
    if let Some(range) = word.filter(|_| editable) {
        let was = text[range.clone()].to_string();
        let around = context_around(text, &range);
        if let Some(guesses) = speller.guesses(&text[around.clone()], range.start - around.start..range.end - around.start) {
            let mut guesses = guesses.into_iter().filter(|guess| *guess != was && !guess.trim().is_empty()).take(MOST_GUESSES).peekable();
            if guesses.peek().is_none() {
                lines.push(Line::NoGuesses);
            }
            lines.extend(guesses.map(|with| Line::Guess(Respell { from: range.start, to: range.end, was: was.clone(), with })));
            lines.push(Line::Rule);
        }
    }
    lines.extend([
        Line::Cut { off: !(editable && copyable) },
        Line::Copy { off: !copyable },
        Line::Paste { off: !editable },
        Line::Rule,
        Line::SelectAll,
    ]);
    lines
}

/// The menu that the system shows for `lines`.
pub(super) fn native(lines: Vec<Line>) -> NativeMenu {
    lines.into_iter().fold(NativeMenu::new(), |menu, line| match line {
        Line::Guess(respell) => menu.menu(SharedString::from(respell.with.clone()), Box::new(respell)),
        Line::NoGuesses => menu.menu_with_disabled(SharedString::from(tr!(NO_GUESSES).to_string()), true, Box::new(Respell::default())),
        Line::Rule => menu.separator(),
        Line::Cut { off } => menu.menu_with_disabled(SharedString::from(tr!(CUT).to_string()), off, Box::new(Cut)),
        Line::Copy { off } => menu.menu_with_disabled(SharedString::from(tr!(COPY).to_string()), off, Box::new(CopyText)),
        Line::Paste { off } => menu.menu_with_disabled(SharedString::from(tr!(PASTE).to_string()), off, Box::new(Paste)),
        Line::SelectAll => menu.menu(SharedString::from(tr!(SELECT_ALL).to_string()), Box::new(SelectAll)),
    })
}

/// What the field's right-click asks for its menu: the field is read when the menu is asked for, because the cursor has been put at the click by then.
pub(super) fn menu_of(composer: Entity<TextareaState>) -> impl Fn(NativeMenu, &mut Window, &mut App) -> NativeMenu + 'static {
    move |_, _, cx| native(lines(composer.read(cx), &*current()))
}

impl ChatView {
    /// A press on a guess of the menu: the word is written over, if it still stands where the menu saw it.
    pub(super) fn respell(&mut self, respell: &Respell, window: &mut Window, cx: &mut Context<Self>) {
        if respell.with.is_empty() {
            return;
        }
        self.composer.update(cx, |input, cx| {
            if input.value().get(respell.from..respell.to) != Some(respell.was.as_str()) {
                return;
            }
            input.set_selected_range(respell.from..respell.to, cx);
            input.replace(respell.with.clone(), window, cx);
        });
    }
}

/// The checker of the system on a Mac: the text checking of `NSSpellChecker`, asked about the text around the word, which finds the language of each sentence by itself as the text fields of the system
/// do: an English word in a sentence of Russian is not called wrong, and a typing mistake in either language gets the guesses of that language. A very short text may get none, as the language cannot be
/// told from a word or three. The classes are looked up by name, so that no feature of the bindings is added for one call; a selector that the checker does not answer is not sent.
#[cfg(target_os = "macos")]
mod mac {
    use super::Speller;
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2_foundation::{NSRange, NSString};
    use std::ops::Range;

    pub(super) struct System;

    /// `NSTextCheckingTypeSpelling`: the kind of result that names a word that is spelled wrong.
    const SPELLING: u64 = 1 << 1;

    impl Speller for System {
        fn guesses(&self, text: &str, word: Range<usize>) -> Option<Vec<String>> {
            // SAFETY: the shared checker is asked from the window's own thread. Every selector below is one that `NSSpellChecker` has had since macOS 10.6, each is checked with `respondsToSelector:`
            // before it is sent, the argument types are those of the header (`NSRange`, `NSInteger`, objects that may be nil, a place for the orthography to be written to), and the answers are read
            // as an array of results or of strings, or nil.
            unsafe {
                let class = objc2::class!(NSSpellChecker);
                let checker: Option<Retained<AnyObject>> = msg_send![class, sharedSpellChecker];
                let checker = checker?;
                let checks: Bool = msg_send![&*checker, respondsToSelector: objc2::sel!(checkString:range:types:options:inSpellDocumentWithTag:orthography:wordCount:)];
                let guesses: Bool = msg_send![&*checker, respondsToSelector: objc2::sel!(guessesForWordRange:inString:language:inSpellDocumentWithTag:)];
                if !checks.as_bool() || !guesses.as_bool() {
                    return None;
                }
                let units = |part: &str| part.encode_utf16().count();
                let string = NSString::from_str(text);
                let from = units(&text[..word.start]);
                let to = from + units(&text[word]);
                let mut orthography: *mut AnyObject = std::ptr::null_mut();
                let results: Option<Retained<AnyObject>> = msg_send![
                    &*checker,
                    checkString: &*string,
                    range: NSRange { location: 0, length: units(text) },
                    types: SPELLING,
                    options: None::<&AnyObject>,
                    inSpellDocumentWithTag: 0isize,
                    orthography: &mut orthography as *mut *mut AnyObject,
                    wordCount: std::ptr::null_mut::<isize>()
                ];
                let wrong = wrong_at(results.as_deref(), from, to)?;
                // `und` is what the checker says of a text whose language it could not tell, and it is then asked in the language it has.
                let language: Option<Retained<NSString>> = Retained::retain(orthography).and_then(|found| msg_send![&*found, dominantLanguage]);
                let language = language.filter(|name| name.to_string() != "und");
                let list: Option<Retained<AnyObject>> = msg_send![
                    &*checker,
                    guessesForWordRange: wrong,
                    inString: &*string,
                    language: language.as_deref(),
                    inSpellDocumentWithTag: 0isize
                ];
                Some(strings(list.as_deref()))
            }
        }
    }

    /// Where the checker says that a word is spelled wrong, as the range of the result that is a spelling and overlaps `from..to` (in UTF-16 units, as the system counts).
    ///
    /// # Safety
    /// `results` is nil or an `NSArray` of `NSTextCheckingResult`.
    unsafe fn wrong_at(results: Option<&AnyObject>, from: usize, to: usize) -> Option<NSRange> {
        let results = results?;
        let count: usize = unsafe { msg_send![results, count] };
        (0..count).find_map(|at| {
            let item: Option<Retained<AnyObject>> = unsafe { msg_send![results, objectAtIndex: at] };
            let item = item?;
            let kind: u64 = unsafe { msg_send![&*item, resultType] };
            let range: NSRange = unsafe { msg_send![&*item, range] };
            (kind == SPELLING && range.location < to && from < range.location + range.length).then_some(range)
        })
    }

    /// The strings of an `NSArray` of `NSString`, or none for nil.
    ///
    /// # Safety
    /// `list` is nil or an `NSArray` of `NSString`.
    unsafe fn strings(list: Option<&AnyObject>) -> Vec<String> {
        let Some(list) = list else { return Vec::new() };
        let count: usize = unsafe { msg_send![list, count] };
        (0..count)
            .filter_map(|at| {
                let item: Option<Retained<NSString>> = unsafe { msg_send![list, objectAtIndex: at] };
                item.map(|text| text.to_string())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
