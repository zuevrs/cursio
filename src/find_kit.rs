//! The kit of the find bars (b2692): what the find bar of a terminal and the find bar of a Thread have in common, so that the two say the same things
//! and cannot drift apart. Three switches (`Aa`: capitals count, `ab`: a match stands by itself, `.*`: the words are a pattern), the keys that turn
//! them (Option with C, W and R; Alt on a keyboard that has no Option), the button that empties the field, and what each switch makes of a text: the
//! rule of a whole word, the pattern that a regular expression is made into, and the `Matcher` that a bar asks of each text. What a bar does with a
//! match is its own: the one lights cells of its pane, the other a row of its list.

use crate::keymap::chord::{Chord, Mods};
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{App, ClickEvent, Div, InteractiveElement, Keystroke, MouseButton, ParentElement, Stateful, StatefulInteractiveElement, Styled, Window, div, svg};
use regex::{Regex, RegexBuilder};
use std::ops::Range;
use crate::design::{Form, Shaped};

/// How the words of a find bar are read: the three switches. The default is what a bar did before them: the letters as typed, a capital and its
/// small letter alike, a match anywhere, even inside a longer word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// A capital and its small letter are two letters (`Aa`).
    pub case: bool,
    /// A match stands by itself (`ab`): the letter before it and the letter after it are no part of a word (see `stands_alone`).
    pub word: bool,
    /// The words are a regular expression (`.*`). A match with no letter in it is no match.
    pub regex: bool,
}

/// One of the three switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Case,
    Word,
    Regex,
}

impl Switch {
    /// In the order that a bar draws them.
    pub const ALL: [Switch; 3] = [Switch::Case, Switch::Word, Switch::Regex];

    /// The mark on the switch.
    pub fn face(self) -> &'static str {
        match self {
            Switch::Case => tr!("Aa"),
            Switch::Word => tr!("ab"),
            Switch::Regex => ".*",
        }
    }

    /// What it says when it is rested on.
    pub fn says(self) -> &'static str {
        match self {
            Switch::Case => tr!("Match case"),
            Switch::Word => tr!("Match whole word"),
            Switch::Regex => tr!("Regular expression"),
        }
    }

    /// The letter that turns it with Option.
    fn letter(self) -> &'static str {
        match self {
            Switch::Case => "c",
            Switch::Word => "w",
            Switch::Regex => "r",
        }
    }

    /// The keys that turn it, as a person reads them on the keys of the system the window runs on (`⌥C`, `Alt+C`).
    pub fn key(self) -> String {
        Chord::new(Mods { alt: true, ..Mods::NONE }, self.letter()).glyphs()
    }

    /// Whether `options` have it on.
    pub fn is_on(self, options: Options) -> bool {
        match self {
            Switch::Case => options.case,
            Switch::Word => options.word,
            Switch::Regex => options.regex,
        }
    }

    /// `options` with this switch turned the other way.
    pub fn flipped(self, options: Options) -> Options {
        match self {
            Switch::Case => Options { case: !options.case, ..options },
            Switch::Word => Options { word: !options.word, ..options },
            Switch::Regex => Options { regex: !options.regex, ..options },
        }
    }
}

/// The switch that a key press turns: Option with C, W or R, and nothing else held. Alt does it on a keyboard that has no Option. A letter that is
/// typed with Option is no text for a find field, so the bar takes the press for itself.
pub fn switch_for(keystroke: &Keystroke) -> Option<Switch> {
    let held = &keystroke.modifiers;
    if !held.alt || held.control || held.platform || held.shift || held.function {
        return None;
    }
    match keystroke.key.as_str() {
        "c" => Some(Switch::Case),
        "w" => Some(Switch::Word),
        "r" => Some(Switch::Regex),
        _ => None,
    }
}

/// A letter, a digit or an underscore: what a word is made of.
pub fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Whether a match stands by itself, with `before` and `after` on its two sides (none at the ends of the text), `first` and `last` its own first
/// and last letter: each side is where a word ends, either because the letter beside it is no part of a word, or because the match itself begins (ends)
/// with a letter that is none. `foo.` is a whole word in `foo.bar`, as an editor reads it; `foo` is not one in `foobar` nor in `foo_bar`.
pub fn stands_alone(before: Option<char>, first: char, last: char, after: Option<char>) -> bool {
    let left = !before.is_some_and(is_word) || !is_word(first);
    let right = !after.is_some_and(is_word) || !is_word(last);
    left && right
}

/// `stands_alone` for the match at `start..end` of `text` (byte places on letter edges): the letters beside it are the text's own. A match with nothing in it stands
/// nowhere.
pub fn stands_alone_in(text: &str, start: usize, end: usize) -> bool {
    let inside = &text[start..end];
    match (inside.chars().next(), inside.chars().next_back()) {
        (Some(first), Some(last)) => stands_alone(text[..start].chars().next_back(), first, last, text[end..].chars().next()),
        _ => false,
    }
}

/// A letter made small the way a find compares one letter with another (`crate::fold::letter`: the sigma that ends a word is the sigma, b2728).
pub fn fold(ch: char) -> char {
    crate::fold::letter(ch)
}

/// The regular expression that `query` is under `options`: none where it does not parse (or is too big to be made). With the switch for a whole word the
/// pattern is held between word edges (`\b`) where it begins and ends with a letter of a word, so that the search can look for another way to match where one
/// does not stand by itself; a pattern that does not parse on its own is none, though held between those it might (`a)(b`). What it matches is still to be read
/// with `stands_alone_in` where the switch is on: a pattern that begins or ends in a mark of the pattern (`\d+`, `do.`) has no edge to hold, and what it matches
/// may be inside a longer word.
pub fn pattern(query: &str, options: Options) -> Option<Regex> {
    // `^` and `$` are the start and the end of each line of a text, as an editor's find reads them: an answer is many lines, and a pattern for the lines that begin with a word is asked of all of them.
    let build = |source: &str| RegexBuilder::new(source).case_insensitive(!options.case).multi_line(true).build().ok();
    let plain = build(query)?;
    if !options.word {
        return Some(plain);
    }
    let first = if query.chars().next().is_some_and(is_word) { r"\b" } else { "" };
    let last = if query.chars().next_back().is_some_and(is_word) { r"\b" } else { "" };
    build(&format!("{first}(?:{query}){last}"))
}

/// Whether `haystack`, made small, has `needle_lower` in it. For plain text a haystack shorter than the needle cannot, and that test is
/// made there only: a capital that grows when it is made small (`Ⱥ` is two bytes and its small form three) makes the small text longer than
/// the text, so a text that is exactly the words typed would be turned away for being too short.
pub fn contains_folded(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        if haystack.len() < needle_lower.len() {
            return false;
        }
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        let first = n[0];
        let first_up = first.to_ascii_uppercase();
        let rest = &n[1..];
        let end = h.len() - n.len();
        for i in 0..=end {
            let b = h[i];
            if (b == first || b == first_up) && h[i + 1..i + n.len()].eq_ignore_ascii_case(rest) {
                return true;
            }
        }
        false
    } else {
        crate::fold::lower(haystack).contains(needle_lower)
    }
}

/// The words of a bar, made ready once and asked of each text: whether the text says them, as the three switches read them.
#[derive(Clone, Debug, Default)]
pub struct Matcher {
    how: How,
}

#[derive(Clone, Debug, Default)]
enum How {
    /// Nothing is asked: no text says it.
    #[default]
    Nothing,
    /// A pattern that does not parse: no text says it either.
    Invalid,
    /// The words made small, looked for in a text made small: capitals do not count, and a match may be inside a word. `letters` are the same words one letter at a time, each made small as a text's
    /// letter is when the places are counted (`fold`), made once for all the texts that are asked.
    Folded { words: String, letters: Vec<char> },
    /// The words as they are, in the one form (`fold::form`), looked for in a text in the one form: a letter and its mark apart are the letter written as one (b4368).
    Exact(String),
    /// The words as letters (in the one form, as `Exact` has them), looked for where they stand by themselves; `folded` where capitals do not count.
    Whole { needle: Vec<char>, folded: bool },
    /// A regular expression; with `whole`, a hit counts where it stands by itself.
    Pattern { regex: Regex, whole: bool },
}

impl Matcher {
    pub fn new(query: &str, options: Options) -> Matcher {
        let how = if query.is_empty() {
            How::Nothing
        } else if options.regex {
            // The pattern is in the one form as the text is (`says`): a letter typed with its mark apart is the letter written as one, as under the other switches.
            pattern(&crate::fold::form(query), options).map_or(How::Invalid, |regex| How::Pattern { regex, whole: options.word })
        } else if options.word {
            How::Whole { needle: crate::fold::form(query).chars().map(|ch| if options.case { ch } else { fold(ch) }).collect(), folded: !options.case }
        } else if options.case {
            How::Exact(crate::fold::form(query).into_owned())
        } else {
            let words = crate::fold::lower(query);
            let letters = words.chars().map(fold).collect();
            How::Folded { words, letters }
        };
        Matcher { how }
    }

    /// Whether the words are a pattern that does not parse.
    pub fn is_invalid(&self) -> bool {
        matches!(self.how, How::Invalid)
    }

    /// Whether `text` says the words. Under the ways that read letters (the letters as typed, capitals counting, a whole word, a pattern) a letter written as one character and the same letter
    /// written as a letter and its mark are one letter (b4368), and a match that would end between a letter and its mark, or begin at a mark, is none.
    pub fn says(&self, text: &str) -> bool {
        self.says_with(text, || crate::fold::lower(text))
    }

    /// `says`, for a bar that reads the same texts again for each letter that is typed: where the words are read in a text made small and in the one form (`fold::lower`, the first switch's way, for a text
    /// that is not plain ASCII), that text is asked of `small_form` and not made here, so that the caller can keep it. Every other way reads `text` itself and never asks.
    pub fn says_with<S: AsRef<str>>(&self, text: &str, small_form: impl FnOnce() -> S) -> bool {
        match &self.how {
            How::Nothing | How::Invalid => false,
            How::Folded { words, .. } => says_folded(text, words, small_form),
            How::Exact(needle) => next_place(&crate::fold::form(text), needle, 0).is_some(),
            How::Whole { needle, folded } => says_whole(&crate::fold::form(text), needle, *folded),
            How::Pattern { regex, whole } => {
                // The pattern reads the text in the one form, as the other ways do: `e` and its accent apart are the one letter that `.` and `\w` take for one.
                let text = crate::fold::form(text);
                regex.find_iter(&text).any(|hit| !hit.is_empty() && (!*whole || stands_alone_in(&text, hit.start(), hit.end())))
            }
        }
    }

    /// Where `text` says the words: the byte places of each match, in order, none inside another (the next is looked for after the last one ends). A bar that lights the
    /// words in a line asks this, where `says` only tells that the line has them. Letters are compared one for one, so a letter written as itself in the text and as a letter
    /// and its mark in the words (`says` reads both as one) is said by `says` and may have no place here: the caller lights the whole line for such a text. A place never begins at a mark that
    /// belongs to the letter before it, and never ends before one that belongs to its own last letter (b4368).
    pub fn spans(&self, text: &str) -> Vec<Range<usize>> {
        match &self.how {
            How::Nothing | How::Invalid => Vec::new(),
            How::Exact(needle) => {
                let mut places = Vec::new();
                let mut from = 0;
                while let Some(place) = next_place(text, needle, from) {
                    from = place.end;
                    places.push(place);
                }
                places
            }
            How::Folded { letters, .. } => {
                let mut places = Vec::new();
                walk_spans(text, letters.iter().copied(), true, false, |place| places.push(place));
                places
            }
            How::Whole { needle, folded } => spans_of(text, needle, *folded, true),
            How::Pattern { regex, whole } => regex
                .find_iter(text)
                .filter(|hit| !hit.is_empty() && (!*whole || stands_alone_in(text, hit.start(), hit.end())))
                .map(|hit| hit.range())
                .collect(),
        }
    }

    /// How many places `places` finds in `text`, counted without making the list of them: a bar that only counts (the find in a long Thread asks it of every answer that says the words, for each letter that is typed)
    /// asks this one. Where the words have a line break in them, or are a pattern (which may reach over lines), the list is made and counted.
    pub fn count_places(&self, text: &str) -> usize {
        let in_line = |line: &str| match &self.how {
            How::Exact(needle) => {
                let (mut count, mut from) = (0, 0);
                while let Some(place) = next_place(line, needle, from) {
                    from = place.end;
                    count += 1;
                }
                count
            }
            How::Folded { letters, .. } => {
                let mut count = 0;
                walk_spans(line, letters.iter().copied(), true, false, |_| count += 1);
                count
            }
            How::Whole { needle, folded } => {
                let mut count = 0;
                walk_spans(line, needle.iter().copied(), *folded, true, |_| count += 1);
                count
            }
            How::Nothing | How::Invalid | How::Pattern { .. } => 0,
        };
        let by_line = match &self.how {
            How::Nothing | How::Invalid => return 0,
            How::Pattern { .. } => false,
            How::Exact(needle) | How::Folded { words: needle, .. } => !needle.contains('\n'),
            How::Whole { needle, .. } => !needle.contains(&'\n'),
        };
        if !by_line {
            return self.places(text).len();
        }
        // A line that has no place of its own and says the words (a letter written the other way) is one place as a whole, as `places` has it.
        text.split('\n').map(|line| match in_line(line) {
            0 => usize::from(self.says(line)),
            found => found,
        }).sum()
    }

    /// Every place of `text` that says the words, in the order of the text, for a find that lights them one by one and counts them: where each is (`spans`), and for a line that says the words
    /// with a letter written the other way (`says` reads both as one letter and `spans` compares letter for letter, so the line has no place of its own) the whole line. A line that has a place of
    /// its own is lit there and nowhere else.
    pub fn places(&self, text: &str) -> Vec<Range<usize>> {
        let mut found = self.spans(text);
        let mut whole = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let end = start + line.len();
            // The places are in order and none is inside another, so the first that ends after the line begins is the one that could be in it.
            let at = found.partition_point(|place| place.end <= start);
            if found.get(at).is_none_or(|place| place.start >= end) && self.says(line) {
                whole.push(start..end);
            }
            start = end + 1;
        }
        found.extend(whole);
        found.sort_by_key(|place| place.start);
        found
    }
}

/// The places of `needle` in `text`, one letter for one (`folded`: each letter of the text is made small before it is compared), none inside another; with `whole`
/// only where the match stands by itself (`stands_alone`).
fn spans_of(text: &str, needle: &[char], folded: bool, whole: bool) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    walk_spans(text, needle.iter().copied(), folded, whole, |place| spans.push(place));
    spans
}

/// `spans_of`, each place given to `found` as it is met, so that a reader that only counts them makes no list of them. The letters of the words come from an iterator that is made again for each place tried.
fn walk_spans<I: Iterator<Item = char> + Clone>(text: &str, needle: I, folded: bool, whole: bool, mut found: impl FnMut(Range<usize>)) {
    let Some(head) = needle.clone().next() else { return };
    let mut next = 0;
    for (start, first) in text.char_indices() {
        if start < next {
            continue;
        }
        // The first letter of the words is held up first, here, and the rest only where it is the same: most places of a text fail at it.
        if (if folded { fold(first) } else { first }) != head {
            continue;
        }
        let mut chars = text[start..].chars();
        let mut length = 0;
        let mut last = first;
        let said = needle.clone().all(|want| {
            let Some(got) = chars.next() else { return false };
            last = got;
            length += got.len_utf8();
            (if folded { fold(got) } else { got }) == want
        });
        if !said {
            continue;
        }
        let end = start + length;
        if !between_letters(text, start, end) {
            continue;
        }
        if whole && !stands_alone(text[..start].chars().next_back(), first, last, text[end..].chars().next()) {
            continue;
        }
        found(start..end);
        next = end;
    }
}

/// Whether `text` has `needle` in it where it stands by itself (`folded`: each letter of the text is made small before it is compared). The text is in the one form (`fold::form`), as the
/// needle is, and a match that begins at a mark or ends before one is none (`between_letters`).
fn says_whole(text: &str, needle: &[char], folded: bool) -> bool {
    if needle.is_empty() {
        return false;
    }
    text.char_indices().any(|(start, _)| {
        let mut chars = text[start..].chars();
        let mut length = 0;
        for &want in needle {
            let Some(got) = chars.next() else { return false };
            let small = if folded { fold(got) } else { got };
            if small != want {
                return false;
            }
            length += got.len_utf8();
        }
        let end = start + length;
        if !between_letters(text, start, end) {
            return false;
        }
        let first = text[start..].chars().next().unwrap_or(' ');
        let last = text[..end].chars().next_back().unwrap_or(' ');
        stands_alone(text[..start].chars().next_back(), first, last, text[end..].chars().next())
    })
}

/// Whether the letters of the words under the first switch are in `text`: the text made small and in the one form holds them, and not where a match would cut a letter from its mark.
/// Plain ASCII on both sides has no mark to cut and is looked at as it always was; a plain ASCII text has no letter that a word with another one in it could be (both are small and in the one form),
/// so it does not say it. Any other text is looked in made small and in the one form, as `folded` gives it (asked only then).
fn says_folded<S: AsRef<str>>(text: &str, needle_lower: &str, folded: impl FnOnce() -> S) -> bool {
    if text.is_ascii() {
        return needle_lower.is_ascii() && contains_folded(text, needle_lower);
    }
    next_place(folded().as_ref(), needle_lower, 0).is_some()
}

/// A mark that is put on the letter before it: a combining character of a canonical class other than 0 (the acute of `e` and an acute, the breve of `и` and a breve, the two marks of the
/// Vietnamese `ệ`). Nothing under U+0300 is one. A letter and its marks are one letter, and what is not one (an emoji's joiner, a flag's halves) is left as it was.
fn is_mark(ch: char) -> bool {
    const CLASSES: icu_normalizer::properties::CanonicalCombiningClassMapBorrowed<'static> = icu_normalizer::properties::CanonicalCombiningClassMapBorrowed::new();
    ch >= '\u{300}' && CLASSES.get_u8(ch) != 0
}

/// Whether a match at `start..end` of `text` (byte places on edges of characters) begins and ends between whole letters (b4368): it does not begin with a mark, which belongs to the letter before it,
/// and no mark follows it, which would belong to its own last letter. `cafe` is not the first four letters of `cafe` and an acute, and an acute alone is not found in the letter that wears it.
fn between_letters(text: &str, start: usize, end: usize) -> bool {
    !text[start..].chars().next().is_some_and(is_mark) && !text[end..].chars().next().is_some_and(is_mark)
}

/// The first place of `needle` in `text` at or after `from` (a byte place on a character's edge) that begins and ends between whole letters: a match that would cut a letter from its mark is passed over
/// and the search goes on from the next character. None where there is none (and for no words, which are no place).
fn next_place(text: &str, needle: &str, mut from: usize) -> Option<Range<usize>> {
    if needle.is_empty() {
        return None;
    }
    while let Some(at) = text.get(from..)?.find(needle) {
        let start = from + at;
        let end = start + needle.len();
        if between_letters(text, start, end) {
            return Some(start..end);
        }
        from = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// Which bar a control is in: the names that the tests and the scripts find it by are the bar's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    Terminal,
    Thread,
    /// The bar under the head of a change that is looked at over the panes (b3573).
    Diff,
    /// The row of the find in a file that is read in the panel (`workspace/card/preview/find.rs`).
    File,
}

impl Bar {
    pub fn switch_name(self, switch: Switch) -> &'static str {
        match (self, switch) {
            (Bar::Terminal, Switch::Case) => "find-case",
            (Bar::Terminal, Switch::Word) => "find-word",
            (Bar::Terminal, Switch::Regex) => "find-regex",
            (Bar::Thread, Switch::Case) => "chat-find-case",
            (Bar::Thread, Switch::Word) => "chat-find-word",
            (Bar::Thread, Switch::Regex) => "chat-find-regex",
            (Bar::Diff, Switch::Case) => "peek-find-case",
            (Bar::Diff, Switch::Word) => "peek-find-word",
            (Bar::Diff, Switch::Regex) => "peek-find-regex",
            (Bar::File, Switch::Case) => "file-find-case",
            (Bar::File, Switch::Word) => "file-find-word",
            (Bar::File, Switch::Regex) => "file-find-regex",
        }
    }

    pub fn empty_name(self) -> &'static str {
        match self {
            Bar::Terminal => "find-empty",
            Bar::Thread => "chat-find-empty",
            Bar::Diff => "peek-find-empty",
            Bar::File => "file-find-empty",
        }
    }
}

/// A switch of the bar that is a mark in letters, lit while it is on.
pub fn switch_button(bar: Bar, switch: Switch, options: Options, theme: Theme) -> Stateful<Div> {
    let id = bar.switch_name(switch);
    let on = switch.is_on(options);
    let button = div()
        .id(id)
        .h(px(24.0))
        .min_w(px(26.0))
        .px(px(4.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(if on { theme.text } else { theme.text_faint })
        // The switch that is on takes the plain fill, as it did: an eased fill laid over its own would come to a third colour. The other one eases.
        .when(on, |button| button.bg(theme.pill_active).hover(|style| style.bg(theme.pill_hover)))
        .when(!on, |button| crate::controls::fade_fill(button, theme.pill_hover))
        // The press is the button's: the pane under the bar does not take the keyboard from the field for it (a Thread's does, for a press nothing took).
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .tooltip(crate::widgets::tip(switch.says(), None, Some(switch.key()), theme))
        .child(switch.face());
    crate::probe::named(button, || id.to_string())
}

/// The three switches in a row, lit as `options` say; `press` gives the listener of each (a bar listens for its own entity).
pub fn strip<L>(bar: Bar, options: Options, theme: Theme, press: impl Fn(Switch) -> L) -> Div
where
    L: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let mut row = div().flex_none().flex().items_center().gap(px(2.0));
    for switch in Switch::ALL {
        row = row.child(switch_button(bar, switch, options, theme).on_click(press(switch)));
    }
    row
}

/// The button that empties the field: a small eraser, which a bar draws while the field has something in it.
pub fn empty_button(bar: Bar, theme: Theme) -> Stateful<Div> {
    let id = bar.empty_name();
    let button = crate::controls::fade_fill(
        div().id(id).size(px(24.0)).flex_none().flex().items_center().justify_center().shaped(Form::Round).cursor_pointer(),
        theme.pill_hover,
    )
    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    .tooltip(crate::widgets::tip(tr!("Empty the field"), None, None, theme))
        .child(svg().path(crate::assets::ERASER).size(px(crate::controls::ICON)).flex_none().text_color(theme.text_faint));
    crate::probe::named(button, || id.to_string())
}

#[cfg(test)]
mod matcher_tests;
#[cfg(test)]
mod spans_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod places_tests;
#[cfg(test)]
mod count_tests;

#[cfg(test)]
mod says_with_tests;
