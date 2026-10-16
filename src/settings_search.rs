//! The search of the settings: which rows go with what was typed, best first, and which letters of a row's name to write
//! stronger.
//!
//! A row is found by its label, by what it says under the label, by the words it keeps for being found (its keywords: they
//! default to the label) and by the name of its page. Every word that was typed has to be somewhere in one of them. A word
//! is best when it is a word of the label, then when the label begins with it, then when a word of it does, then when it is
//! inside a word, and last when it is a word with a letter wrong, which is allowed for words of four letters or more (a word
//! of three with a letter wrong is another word). The label counts most, the keywords next, then what the row says, then the
//! page. Rows that score the same keep the order of the list they were given in, the shorter label first.

use std::ops::Range;

/// What a row offers to be found by.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    pub page: &'a str,
    pub label: &'a str,
    pub detail: &'a str,
    pub keywords: &'a str,
}

/// A row that goes with what was typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Where the row is in the list that was asked about.
    pub index: usize,
    pub score: u32,
    /// The letters of the label that were looked for, as ranges of its characters: what is written stronger.
    pub marks: Vec<Range<usize>>,
}

/// How a typed word goes with a text, from the weakest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// A word of the text with one letter wrong, missing, added or swapped with its neighbour.
    Typo,
    /// Inside a word.
    Inside,
    /// What a word of the text begins with.
    WordStart,
    /// What the whole text begins with.
    Prefix,
    /// A word of the text, whole.
    Exact,
}

/// The fields a row is found by, with what each kind of match is worth in each.
#[derive(Clone, Copy)]
enum Field {
    Label,
    Keywords,
    Detail,
    Page,
}

fn worth(field: Field, kind: Kind) -> u32 {
    let row = match field {
        Field::Label => [50, 64, 88, 96, 100],
        Field::Keywords => [24, 30, 52, 56, 60],
        Field::Detail => [10, 14, 30, 32, 36],
        Field::Page => [4, 10, 24, 26, 28],
    };
    row[kind as usize]
}

/// The score that every word being in the label adds: a row that is named by what was typed comes before one that only
/// says it somewhere.
const NAMED: u32 = 16;

/// The shortest word that is let have a letter wrong.
const TYPO_FROM: usize = 4;

fn lower(text: &str) -> Vec<char> {
    // One character for one, so that a place in the lower-cased text is a place in the text.
    text.chars().map(|ch| ch.to_lowercase().next().unwrap_or(ch)).collect()
}

/// The words of a text, as ranges of its characters.
fn words(chars: &[char]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut from = None;
    for (at, ch) in chars.iter().enumerate() {
        if ch.is_alphanumeric() {
            from.get_or_insert(at);
        } else if let Some(start) = from.take() {
            out.push(start..at);
        }
    }
    if let Some(start) = from {
        out.push(start..chars.len());
    }
    out
}

/// Whether `a` is `b`, or is it with one letter wrong, missing, added, or two neighbours swapped.
fn one_off(a: &[char], b: &[char]) -> bool {
    if a == b {
        return true;
    }
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    if a.len() == b.len() {
        let apart: Vec<usize> = (0..a.len()).filter(|at| a[*at] != b[*at]).collect();
        return match apart.as_slice() {
            [_] => true,
            [first, second] => *second == *first + 1 && a[*first] == b[*second] && a[*second] == b[*first],
            _ => false,
        };
    }
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let skip = (0..short.len()).find(|at| short[*at] != long[*at]).unwrap_or(short.len());
    short[skip..] == long[skip + 1..]
}

fn find_inside(text: &[char], word: &[char]) -> Option<usize> {
    (0..=text.len().checked_sub(word.len())?).find(|at| text[*at..*at + word.len()] == *word)
}

/// How one typed word goes with a text, and the letters of the text it is.
fn go_with(word: &[char], text: &[char], places: &[Range<usize>]) -> Option<(Kind, Range<usize>)> {
    let mut best: Option<(Kind, Range<usize>)> = None;
    let mut keep = |kind: Kind, range: Range<usize>| {
        if best.as_ref().is_none_or(|(held, _)| kind > *held) {
            best = Some((kind, range));
        }
    };
    for (n, place) in places.iter().enumerate() {
        let there = &text[place.clone()];
        if there == word {
            keep(Kind::Exact, place.clone());
        } else if there.starts_with(word) {
            keep(if n == 0 { Kind::Prefix } else { Kind::WordStart }, place.start..place.start + word.len());
        } else if word.len() >= TYPO_FROM {
            if one_off(word, there) {
                keep(Kind::Typo, place.clone());
            } else if there.len() > word.len() && one_off(word, &there[..word.len()]) {
                keep(Kind::Typo, place.start..place.start + word.len());
            }
        }
    }
    if let Some(at) = find_inside(text, word) {
        keep(Kind::Inside, at..at + word.len());
    }
    best
}

/// The ranges, in order and with the ones that touch made one.
fn joined(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut out: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match out.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => out.push(range),
        }
    }
    out
}

/// The rows of `entries` that go with `query`, best first. Nothing for a query that has no words.
pub fn rank(query: &str, entries: &[Entry]) -> Vec<Hit> {
    let typed: Vec<Vec<char>> = query.split_whitespace().map(lower).collect();
    if typed.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(Hit, usize)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let fields = [
            (Field::Label, lower(entry.label)),
            (Field::Keywords, lower(entry.keywords)),
            (Field::Detail, lower(entry.detail)),
            (Field::Page, lower(entry.page)),
        ];
        let places: Vec<Vec<Range<usize>>> = fields.iter().map(|(_, text)| words(text)).collect();
        let mut score = 0;
        let mut marks = Vec::new();
        let mut all_in_label = true;
        let mut found_all = true;
        for word in &typed {
            let mut best = 0;
            let mut in_label = false;
            for (n, (field, text)) in fields.iter().enumerate() {
                let Some((kind, range)) = go_with(word, text, &places[n]) else { continue };
                best = best.max(worth(*field, kind));
                if matches!(field, Field::Label) {
                    in_label = true;
                    marks.push(range);
                }
            }
            if best == 0 {
                found_all = false;
                break;
            }
            all_in_label &= in_label;
            score += best;
        }
        if !found_all {
            continue;
        }
        if all_in_label {
            score += NAMED;
        }
        hits.push((Hit { index, score, marks: joined(marks) }, entry.label.chars().count()));
    }
    hits.sort_by(|(a, a_len), (b, b_len)| b.score.cmp(&a.score).then(a_len.cmp(b_len)).then(a.index.cmp(&b.index)));
    hits.into_iter().map(|(hit, _)| hit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry<'a>(label: &'a str) -> Entry<'a> {
        Entry { page: "Appearance", label, detail: "", keywords: label }
    }

    fn order(query: &str, entries: &[Entry]) -> Vec<usize> {
        rank(query, entries).into_iter().map(|hit| hit.index).collect()
    }

    #[test]
    fn a_word_of_the_label_comes_before_a_prefix_before_a_word_start_before_the_inside_of_a_word() {
        let entries = [
            entry("Monofont"),   // inside a word
            entry("Text fonts"), // a word starts with it
            entry("Fontaine"),   // the label starts with it
            entry("Font"),       // the word, whole
        ];
        assert_eq!(order("font", &entries), [3, 2, 1, 0]);
    }

    #[test]
    fn a_word_that_begins_a_word_is_found_and_so_is_one_inside() {
        let entries = [entry("Color scheme"), entry("Theme"), entry("Tabs")];
        assert_eq!(order("sch", &entries), [0]);
        // Inside a word is found too; the two score the same, and the shorter label goes first.
        assert_eq!(order("eme", &entries), [1, 0]);
        assert_eq!(order("zzz", &entries), Vec::<usize>::new());
    }

    #[test]
    fn a_letter_wrong_is_let_for_a_word_of_four_letters_or_more_and_comes_last() {
        let entries = [entry("Tabs"), entry("Theme"), entry("Text size"), entry("Font")];
        // A letter wrong, one swapped, one missing, one more.
        assert_eq!(order("tabz", &entries), [0]);
        assert_eq!(order("thmee", &entries), [1]);
        assert_eq!(order("fnot", &entries), [3]);
        assert_eq!(order("themme", &entries), [1]);
        assert_eq!(order("thme", &entries), [1]);
        // Two wrong is another word.
        assert_eq!(order("tbzs", &entries), Vec::<usize>::new());
        // Three letters are too few for it: "tbs" is not Tabs.
        assert_eq!(order("tbs", &entries), Vec::<usize>::new());
        assert_eq!(order("fnt", &entries), Vec::<usize>::new());
        // A typo does not outrank a word that is right.
        let both = [entry("Tabz"), entry("Tabs")];
        assert_eq!(order("tabs", &both), [1, 0]);
    }

    #[test]
    fn a_typed_prefix_with_a_letter_wrong_goes_with_the_longer_word() {
        let entries = [entry("Translucent window"), entry("Tabs")];
        assert_eq!(order("transluscent", &entries), [0], "an added letter in the middle");
        assert_eq!(order("transl", &entries), [0]);
        assert_eq!(order("trnaslucent", &entries), [0], "two swapped");
    }

    #[test]
    fn every_word_that_was_typed_has_to_be_found() {
        let entries = [
            Entry { page: "Appearance", label: "Theme", detail: "Auto follows the system", keywords: "dark light colours" },
            Entry { page: "Appearance", label: "Text size", detail: "What every pane uses", keywords: "font zoom" },
        ];
        assert_eq!(order("dark theme", &entries), [0]);
        assert_eq!(order("size zoom", &entries), [1]);
        assert_eq!(order("size dark", &entries), Vec::<usize>::new());
        assert_eq!(order("   ", &entries), Vec::<usize>::new());
        assert_eq!(order("", &entries), Vec::<usize>::new());
    }

    #[test]
    fn the_label_counts_more_than_the_keywords_and_those_more_than_what_the_row_says_and_the_page() {
        let entries = [
            Entry { page: "Terminal", label: "Scrollback", detail: "How many lines a pane keeps", keywords: "history" },
            Entry { page: "Terminal", label: "History file", detail: "Where the shell keeps it", keywords: "zsh" },
            Entry { page: "History", label: "Visual bell", detail: "Flash instead of a sound", keywords: "alert" },
            Entry { page: "Terminal", label: "Suggest", detail: "Shown after the history is typed", keywords: "autocomplete" },
        ];
        // The label (1), then the keywords (0), then the page (2), then the detail (3)? The page is worth less than words the
        // row says, so the detail goes before it.
        assert_eq!(order("history", &entries), [1, 0, 3, 2]);
    }

    #[test]
    fn rows_that_score_the_same_keep_their_order_and_the_shorter_label_goes_first() {
        let entries = [entry("Tabs layout"), entry("Tabs"), entry("Tabs"), entry("Tabs bar")];
        // "tabs" is a whole word of each, and the label is named by it in each.
        assert_eq!(order("tabs", &entries), [1, 2, 3, 0], "the shorter first, then by place");
        let same = [entry("Notifications"), entry("Notifications")];
        assert_eq!(order("notif", &same), [0, 1]);
    }

    #[test]
    #[allow(clippy::single_range_in_vec_init)]
    fn the_letters_that_were_looked_for_are_marked_in_the_label() {
        let entries = [entry("Color scheme"), entry("Text size")];
        let hit = &rank("sch", &entries)[0];
        assert_eq!(hit.marks, [6..9]);
        let hit = &rank("text size", &entries)[0];
        assert_eq!(hit.marks, [0..4, 5..9], "two words with a space between are two runs");
        let hit = &rank("co lor", &entries)[0];
        assert_eq!(hit.marks, [0..5], "two that touch are one run");
        let hit = &rank("co sch", &entries)[0];
        assert_eq!(hit.marks, [0..2, 6..9]);
        // A typo marks the word it stands for.
        let hit = &rank("thmee", &[entry("Theme")])[0];
        assert_eq!(hit.marks, [0..5]);
        // What was found in the keywords alone marks nothing in the label.
        let kept = [Entry { page: "Appearance", label: "Theme", detail: "", keywords: "dark light" }];
        assert!(rank("dark", &kept)[0].marks.is_empty());
    }

    #[test]
    fn capitals_and_other_alphabets_are_found_as_they_are_typed() {
        let entries = [entry("Язык"), entry("Dictation language")];
        assert_eq!(order("ЯЗ", &entries), [0]);
        assert_eq!(order("LANG", &entries), [1]);
    }

    #[test]
    fn a_page_of_a_hundred_rows_is_ranked_at_once() {
        let labels: Vec<String> = (0..2000).map(|n| format!("Setting number {n} of the page")).collect();
        let entries: Vec<Entry> = labels.iter().map(|label| entry(label)).collect();
        let mut hits = Vec::new();
        let best = (0..5)
            .map(|_| {
                let began = std::time::Instant::now();
                hits = rank("settin pag", &entries);
                began.elapsed()
            })
            .min()
            .unwrap();
        assert!(best < std::time::Duration::from_millis(500), "{best:?}");
        assert_eq!(hits.len(), 2000);
    }
}
