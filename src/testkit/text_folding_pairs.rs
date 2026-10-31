//! Tests only: the pairs of a text and a query that a reader of Russian, German, Turkish and the other written languages expects to
//! find, or not to find (the audit `night_text_folding_and_unicode_search`), and what each place that looks for a person's words does
//! with them. One table, so every surface is held against the same words: a surface's test gives `run` a line of `Y` and `-`, one
//! for each pair, saying what the surface finds TODAY, and the names of the pairs where that is not what the reader expects.
//!
//! The reader's side is `Reader`: `Yes` is what every reader expects (a capital letter is its small one, a family of emoji is found by
//! the family, text that has an invisible character in it is found by the words that are seen), `No` is what none expects (the
//! flag of a country in the middle of two others), and `Maybe` is a choice that a place may make either way (`ё` for `е`, `ß` for
//! `ss`, a ligature for its letters): a `Maybe` pair is never a deviation, but it is in the matrix.
//!
//! Every mark that a surface gives is checked here, once, for all of them: it lies on `char` boundaries of the ORIGINAL text, within
//! it, in order, and is not empty. Every line the run prints begins with `FOLDING`, so that `--nocapture` is the matrix itself.

use crate::testkit::mutate::thread_cpu_time;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

/// What a reader expects of a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    Yes,
    No,
    Maybe,
}

/// One text, as a list shows it, and one query, as the field is typed.
pub struct Pair {
    pub name: &'static str,
    pub text: &'static str,
    pub query: &'static str,
    pub reader: Reader,
}

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

macro_rules! pair {
    ($name:literal, $text:expr, $query:expr, $reader:ident) => {
        Pair { name: $name, text: $text, query: $query, reader: Reader::$reader }
    };
}

/// The table. A new language goes at the END: the lines that surfaces keep are read against the order.
pub const PAIRS: &[Pair] = &[
    // Russian: the capital is the small letter; `й` is one letter, or `и` and a breve (what a Mac gives a file name); `ё` and `е`.
    pair!("ru_capital_for_small", "Жираф", "жираф", Yes),
    pair!("ru_small_for_capital", "жираф", "ЖИРАФ", Yes),
    pair!("ru_yo_both_cases", "Ёлка", "ёЛКА", Yes),
    pair!("ru_ye_typed_for_yo", "ёлка", "елка", Maybe),
    pair!("ru_yo_typed_for_ye", "елка", "ёлка", No),
    pair!("ru_short_i_one_letter", "Йод", "йод", Yes),
    pair!("ru_short_i_two_in_text", "\u{418}\u{306}од", "йод", Yes),
    pair!("ru_short_i_two_in_query", "Йод", "\u{438}\u{306}од", Yes),
    pair!("ru_stress_mark_in_text", "до\u{301}м", "дом", Maybe),
    // Turkish: `İ` is a dotted capital `i`, `ı` is the dotless small one that `I` is the capital of.
    pair!("tr_dotted_capital_itself", "İstanbul", "İstanbul", Yes),
    pair!("tr_dotted_capital_for_i", "İstanbul", "istanbul", Yes),
    pair!("tr_i_for_dotted_capital", "istanbul", "İSTANBUL", Yes),
    pair!("tr_dotless_itself", "ısparta", "ısparta", Yes),
    pair!("tr_dotless_for_capital_i", "ısparta", "ISPARTA", Maybe),
    pair!("tr_dotless_for_dotted_i", "ısparta", "isparta", No),
    pair!("tr_capital_i_for_small_i", "ISPARTA", "isparta", Yes),
    // German.
    pair!("de_sharp_s_itself", "Straße", "STRAßE", Yes),
    pair!("de_capital_sharp_s", "STRAẞE", "straße", Yes),
    pair!("de_ss_typed_for_sharp_s", "Straße", "strasse", Maybe),
    pair!("de_sharp_s_typed_for_ss", "STRASSE", "straße", Maybe),
    pair!("de_umlaut_case", "Überläufer", "überläufer", Yes),
    pair!("de_plain_vowel_for_umlaut", "Müller", "muller", Maybe),
    // Greek: a capital sigma is `σ` inside a word and `ς` at its end.
    pair!("el_final_sigma_for_capital", "ΟΔΟΣ", "οδος", Yes),
    pair!("el_capital_for_final_sigma", "οδος", "ΟΔΟΣ", Yes),
    pair!("el_medial_and_final_sigma", "ΣΊΣΥΦΟΣ", "σίσυφος", Yes),
    // Georgian (a capital Mtavruli letter is the Mkhedruli one), Armenian, Vietnamese (stacked marks: one letter, or three characters).
    pair!("ka_capital_for_small", "\u{1c92}\u{1c90}\u{1c9b}\u{1c90}\u{1ca0}\u{1caf}\u{1c9d}\u{1c91}\u{1c90}", "გამარჯობა", Yes),
    pair!("ka_small_for_capital", "გამარჯობა", "\u{1c92}\u{1c90}\u{1c9b}\u{1c90}\u{1ca0}\u{1caf}\u{1c9d}\u{1c91}\u{1c90}", Yes),
    pair!("hy_capital_for_small", "ԵՐԵՎԱՆ", "երեվան", Yes),
    pair!("vi_stacked_capital", "VIỆT NAM", "việt nam", Yes),
    pair!("vi_stacked_apart_in_text", "Vie\u{323}\u{302}t Nam", "việt nam", Yes),
    pair!("vi_stacked_apart_in_query", "Việt Nam", "vie\u{323}\u{302}t nam", Yes),
    // Korean: a syllable is one character, or three jamo (what a Mac gives a file name).
    pair!("ko_syllable_prefix", "한국어", "한", Yes),
    pair!("ko_jamo_query_for_syllables", "한국어", "\u{1112}\u{1161}\u{11ab}", Yes),
    pair!("ko_syllable_query_for_jamo", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}", "한국", Yes),
    // Forms that Unicode keeps apart by compatibility: a letter in its own shape is the letter only to a reader who is told so.
    pair!("fullwidth_case", "ＡＢＣ", "ａｂｃ", Yes),
    pair!("fullwidth_typed_for_ascii", "ＡＢＣ", "abc", Maybe),
    pair!("ligature_fi_typed_as_letters", "\u{fb01}le", "file", Maybe),
    pair!("ligature_fi_typed_as_ligature", "file", "\u{fb01}le", Maybe),
    pair!("dz_capital_for_titlecase", "\u{1c4}", "\u{1c5}", Yes),
    pair!("roman_numeral_case", "\u{2163}", "\u{2173}", Yes),
    pair!("roman_numeral_typed_as_letters", "\u{2163}", "iv", Maybe),
    pair!("circled_letter_case", "\u{24b6}", "\u{24d0}", Yes),
    pair!("circled_letter_typed_as_letter", "\u{24b6}", "a", Maybe),
    // Clusters: a skin tone, a joiner, two regional letters, a keycap.
    pair!("emoji_skin_whole", "👍🏽 ok", "👍🏽", Yes),
    pair!("emoji_skin_base_only", "👍🏽 ok", "👍", Maybe),
    pair!("emoji_skin_other_tone", "👍🏽 ok", "👍🏿", No),
    pair!("family_whole", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} home", FAMILY, Yes),
    pair!("family_one_member", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} home", "\u{1F469}", Maybe),
    pair!("flag_whole", "🇷🇺 Россия", "🇷🇺", Yes),
    pair!("flag_across_two_flags", "🇷🇺🇸🇯", "🇺🇸", No),
    pair!("keycap_whole", "1\u{fe0f}\u{20e3} first", "1\u{fe0f}\u{20e3}", Yes),
    pair!("keycap_digit_only", "1\u{fe0f}\u{20e3} first", "1", Maybe),
    // What the eye does not see, and what is not a letter at all.
    pair!("bidi_override_before_text", "\u{202e}gpj.txt", "gpj.txt", Yes),
    pair!("bidi_override_in_the_middle", "evil\u{202e}gpj.exe", "evilgpj.exe", Maybe),
    pair!("zero_width_space_in_a_word", "he\u{200b}llo", "hello", Yes),
    pair!("byte_order_mark_before_text", "\u{feff}hello", "hello", Yes),
    pair!("line_separator_between_words", "one\u{2028}two", "two", Yes),
    pair!("line_separator_typed_as_space", "one\u{2028}two", "one two", Maybe),
    pair!("no_break_space_typed_as_space", "5\u{a0}км в день", "5 км", Yes),
];

/// What a surface did with one pair.
#[derive(Debug, Default, Clone)]
pub struct Outcome {
    pub found: bool,
    /// The letters that the surface marked, as byte ranges of the text it was given (a surface that marks nothing leaves it empty).
    pub marked: Vec<Range<usize>>,
    /// The text that the marks are of, when it is not the text that was given: a line that the surface made of it.
    pub shown: Option<String>,
}

impl Outcome {
    pub fn not_found() -> Outcome {
        Outcome::default()
    }

    pub fn found(marked: Vec<Range<usize>>) -> Outcome {
        Outcome { found: true, marked, shown: None }
    }

    /// Marks that are of a line the surface made, and not of the text it was given.
    pub fn found_in(shown: String, marked: Vec<Range<usize>>) -> Outcome {
        Outcome { found: true, marked, shown: Some(shown) }
    }

    /// The marked letters, one after the other.
    pub fn marked_text(&self, text: &str) -> String {
        let text = self.shown.as_deref().unwrap_or(text);
        self.marked.iter().map(|range| &text[range.clone()]).collect()
    }
}

/// Byte ranges of `text` for marks that a surface gives as places among the characters.
pub fn byte_ranges(text: &str, places: &[Range<usize>]) -> Vec<Range<usize>> {
    let at: Vec<usize> = text.char_indices().map(|(at, _)| at).chain(Some(text.len())).collect();
    places.iter().filter_map(|place| Some(*at.get(place.start)?..*at.get(place.end)?)).collect()
}

/// Holds `surface` against every pair. `golden` has a letter for each, `Y` for found and `-` for not found: what the surface does
/// today. `deviations` are the names of the pairs where that is not what the reader expects (a `Yes` pair not found, a `No` pair
/// found), in the table's order: one that comes or goes without the list being told is a change of what a person sees. Marks are
/// checked here. A pair that makes the surface panic fails the run with its name. Returns what each did, in the table's order.
pub fn run(surface: &str, golden: &str, deviations: &[&str], mut ask: impl FnMut(&Pair) -> Outcome) -> Vec<Outcome> {
    assert_eq!(golden.chars().count(), PAIRS.len(), "{surface}: the golden line has a letter for each of the {} pairs", PAIRS.len());
    let (mut done, mut wrong, mut apart) = (Vec::new(), Vec::new(), Vec::new());
    for (pair, want) in PAIRS.iter().zip(golden.chars()) {
        let outcome = match catch_unwind(AssertUnwindSafe(|| ask(pair))) {
            Ok(outcome) => outcome,
            Err(_) => {
                wrong.push(format!("{}: panicked", pair.name));
                Outcome::not_found()
            }
        };
        if let Some(fault) = fault_in_marks(outcome.shown.as_deref().unwrap_or(pair.text), &outcome.marked) {
            wrong.push(format!("{}: {fault}", pair.name));
        }
        let row = if outcome.found { 'Y' } else { '-' };
        println!("FOLDING {surface} | {} | {row} | {:?}", pair.name, outcome.marked);
        if row != want {
            wrong.push(format!("{}: the line says {want} and the surface says {row}", pair.name));
        }
        let reader_found = match pair.reader {
            Reader::Yes => Some(true),
            Reader::No => Some(false),
            Reader::Maybe => None,
        };
        if reader_found.is_some_and(|expected| expected != outcome.found) {
            apart.push(pair.name);
        }
        done.push(outcome);
    }
    let line: String = done.iter().map(|outcome| if outcome.found { 'Y' } else { '-' }).collect();
    println!("FOLDING {surface} | line | {line}");
    println!("FOLDING {surface} | apart | {apart:?}");
    assert!(wrong.is_empty(), "{surface}:\n  {}", wrong.join("\n  "));
    assert_eq!(apart, deviations, "{surface}: the pairs where the surface and the reader differ");
    done
}

/// Whether `range` begins and ends on the edges of the clusters of `text` (UAX #29, read here by the crate that reads them and not by `graphemes`, so that the
/// check does not lean on what it checks, and in the headless build too): a mark is never the half of a letter, of a family or of a flag.
fn on_cluster_edges(text: &str, range: &Range<usize>) -> bool {
    use unicode_segmentation::UnicodeSegmentation;
    let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
    edges.binary_search(&range.start).is_ok() && edges.binary_search(&range.end).is_ok()
}

/// What is wrong with the marks of one text, or nothing.
fn fault_in_marks(text: &str, marked: &[Range<usize>]) -> Option<String> {
    let mut last_end = 0;
    for range in marked {
        if range.start >= range.end || range.end > text.len() {
            return Some(format!("the mark {range:?} is empty or outside {text:?}"));
        }
        if !text.is_char_boundary(range.start) || !text.is_char_boundary(range.end) {
            return Some(format!("the mark {range:?} is not between characters of {text:?}"));
        }
        if range.start < last_end {
            return Some(format!("the mark {range:?} is out of order in {text:?}"));
        }
        last_end = range.end;
    }
    None
}

/// One letter in its two spellings, and the queries that must not find half of a letter or fail at nothing: what a place that looks for a person's
/// words through `crate::fold` is held against besides the table (fix153 t3). `é` as one character and as `e` and an acute, `ё` as one and as `е` and
/// a diaeresis (the two forms that a Mac and a keyboard give), a query that is only a combining mark, and a query that is empty.
pub const SPELLINGS: &[Pair] = &[
    pair!("fr_acute_one_in_text_two_in_query", "Caf\u{e9} noir", "cafe\u{301}", Yes),
    pair!("fr_acute_two_in_text_one_in_query", "Cafe\u{301} noir", "caf\u{e9}", Yes),
    pair!("ru_yo_one_in_text_two_in_query", "\u{401}лка", "\u{435}\u{308}лка", Yes),
    pair!("ru_yo_two_in_text_one_in_query", "\u{435}\u{308}лка", "\u{451}лка", Yes),
    pair!("lone_mark_in_a_letter_of_one", "caf\u{e9}", "\u{301}", No),
    pair!("lone_mark_in_a_letter_of_two", "cafe\u{301}", "\u{301}", No),
    pair!("empty_query_in_a_letter_of_one", "caf\u{e9}", "", Maybe),
    pair!("empty_query_in_a_letter_of_two", "cafe\u{301}", "", Maybe),
];

/// Holds `ask` against `SPELLINGS`: each pair is found or not as its `Reader` says, a mark lies on whole letters (a letter that was two characters
/// is marked whole, never its base or its mark alone), nothing panics, and an empty query does the same with the letter in either spelling.
pub fn spellings(surface: &str, mut ask: impl FnMut(&Pair) -> Outcome) {
    let (mut wrong, mut empty) = (Vec::new(), Vec::new());
    for pair in SPELLINGS {
        let outcome = match catch_unwind(AssertUnwindSafe(|| ask(pair))) {
            Ok(outcome) => outcome,
            Err(_) => {
                wrong.push(format!("{}: panicked", pair.name));
                continue;
            }
        };
        let shown = outcome.shown.as_deref().unwrap_or(pair.text);
        if let Some(fault) = fault_in_marks(shown, &outcome.marked) {
            wrong.push(format!("{}: {fault}", pair.name));
        }
        for range in &outcome.marked {
            if !on_cluster_edges(shown, range) {
                wrong.push(format!("{}: the mark {range:?} is half a letter of {shown:?}", pair.name));
            }
        }
        println!("FOLDING {surface} | {} | {} | {:?}", pair.name, if outcome.found { 'Y' } else { '-' }, outcome.marked);
        match pair.reader {
            Reader::Yes if !outcome.found => wrong.push(format!("{}: not found", pair.name)),
            Reader::No if outcome.found => wrong.push(format!("{}: found", pair.name)),
            _ => {}
        }
        if pair.query.is_empty() {
            empty.push(outcome.found);
        }
    }
    if empty.windows(2).any(|two| two[0] != two[1]) {
        wrong.push(format!("an empty query does {empty:?} with the letter in its two spellings"));
    }
    assert!(wrong.is_empty(), "{surface}:\n  {}", wrong.join("\n  "));
}

/// Ten thousand entries of what a person has: the texts of the table, numbered so that none is another's, and a few that are
/// long and hostile (a capital that grows when it is made small, a line that has nothing but combining marks).
pub fn entries(count: usize) -> Vec<String> {
    let mut all: Vec<String> = (0..count).map(|n| format!("{} {n}", PAIRS[n % PAIRS.len()].text)).collect();
    if count >= 4 {
        all[0] = "İ".repeat(20_000);
        all[1] = format!("e{}", "\u{301}".repeat(20_000));
        all[2] = "ß".repeat(20_000);
        all[3] = FAMILY.repeat(3_000);
    }
    all
}

/// The queries that the time bound is run with: plain, Cyrillic, the one that grows, a cluster, one that is long.
pub const QUERIES: &[&str] = &["main", "жираф", "İstanbul", "ß", FAMILY, "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii"];

/// Runs `work` and fails when it took more than `seconds` of this thread's CPU: the crate is at opt-level 0 in a test, which is the
/// slowest it is, and a busy machine does not count. Prints what it cost.
pub fn within(surface: &str, seconds: u64, work: impl FnOnce()) {
    let began = thread_cpu_time();
    work();
    let spent = thread_cpu_time().saturating_sub(began);
    println!("FOLDING {surface} | ten thousand entries | {} ms of CPU", spent.as_millis());
    assert!(spent < Duration::from_secs(seconds), "{surface}: ten thousand entries took {spent:?} of CPU");
}

/// The cell of a terminal at which `marker` begins in `line`: how wide what comes before it is, as a terminal counts it (a wide letter two, a
/// mark that goes on its letter none). The lines of a table that is in columns have the same cell for the marker of a column.
pub fn cell_of(line: &str, marker: &str) -> usize {
    let at = line.find(marker).unwrap_or_else(|| panic!("{marker:?} is not in {line:?}"));
    unicode_width::UnicodeWidthStr::width(&line[..at])
}

/// Names that take other room in a column than their count of `char`s: the han (two cells each), a family of emoji, a letter with two marks
/// apart from it (none for the marks), and the plain ones that a column also holds.
pub const COLUMN_NAMES: &[&str] = &[
    "nightly",
    "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{671d}",
    "\u{436}\u{438}\u{440}\u{430}\u{444}",
    "e\u{301}\u{323}\u{302}x",
    "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} home",
    "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}",
];
