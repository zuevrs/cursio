//! The search of the settings: which rows go with what was typed, best first, and which letters of a row's name to write
//! stronger.
//!
//! A row is found by its label, by what it says under the label, by the words it keeps for being found (its keywords: they
//! default to the label) and by the name of its page. Every word that was typed has to be somewhere in one of them. A word
//! is best when it is a word of the label, then when the label begins with it, then when a word of it does, then when it is
//! inside a word, and last when it is a word with a letter wrong, which is allowed for words of six letters or more whose first
//! letter is right, and only in what a row shows (its label, what it says, its page): a shorter word with a letter wrong is
//! another word ("chat" is not "changes"), and the keywords that a row keeps out of sight never match by a near miss, so that
//! nothing is found by a word that the person cannot see. The label counts most, the keywords next, then what the row says,
//! then the page. Letters in the middle of a word are worth less than any whole word or beginning of a word, in any of the
//! fields (a row that has "omp" as a word comes before one that has "prompts"), and a word of three letters or fewer is not
//! looked for in the middle of a word at all ("pin" is not "jumping"). Rows that score the same keep the order of the list they
//! were given in, the shorter label first.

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

/// What a kind of match is worth in a field, from the weakest kind (`Kind` is in this order). The two weak kinds, a letter wrong and the
/// middle of a word, are below the beginning of a word in every field, so that the name of an agent (a keyword, whole) comes before the
/// rows that merely have its letters inside their words.
fn worth(field: Field, kind: Kind) -> u32 {
    let row = match field {
        Field::Label => [8, 22, 88, 96, 100],
        Field::Keywords => [6, 18, 52, 56, 60],
        Field::Detail => [4, 14, 30, 32, 36],
        Field::Page => [2, 10, 24, 26, 28],
    };
    row[kind as usize]
}

/// The score that every word being in the label adds: a row that is named by what was typed comes before one that only
/// says it somewhere.
const NAMED: u32 = 16;

/// The shortest word that is let have a letter wrong: with fewer letters it is another word ("chat" and "that", "hook" and
/// "hotkey").
const TYPO_FROM: usize = 6;

/// The shortest word that is looked for in the middle of a word: three letters are the beginning of a word or nothing, since in the
/// middle they are anything ("pin" is in "jumping", and "omp" in "computers" and "prompts": the name of an agent was found under
/// sixteen rows that only had its letters).
const INSIDE_FROM: usize = 4;

fn lower(text: &str) -> Vec<char> {
    // One character for one, so that a place in the lower-cased text is a place in the text.
    text.chars().map(crate::fold::letter).collect()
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

/// Whether a typed word may be taken for `there` with a letter wrong: it is long enough, and its first letter is right (the
/// letter a person looks at first is the one they do not get wrong).
fn near(word: &[char], there: &[char]) -> bool {
    word.len() >= TYPO_FROM && word.first() == there.first() && one_off(word, there)
}

/// How one typed word goes with a text, and the letters of the text it is. `typos` says whether a word with a letter wrong
/// counts: not in the words that a row keeps out of sight.
fn go_with(word: &[char], text: &[char], places: &[Range<usize>], typos: bool) -> Option<(Kind, Range<usize>)> {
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
        } else if typos {
            if near(word, there) {
                keep(Kind::Typo, place.clone());
            } else if there.len() > word.len() && near(word, &there[..word.len()]) {
                keep(Kind::Typo, place.start..place.start + word.len());
            }
        }
    }
    // A short word of letters is a word or the beginning of one; a sign or a figure may be anywhere.
    let may_be_inside = word.len() >= INSIDE_FROM || !word.iter().all(|ch| ch.is_alphabetic());
    if let Some(at) = find_inside(text, word).filter(|_| may_be_inside) {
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

/// The rows of `entries` that go with `query`, best first. Nothing for a query that has no words. A query that goes with no row as it was typed is looked for once more as the same keys on the other
/// layout (`ьфшт` for `main`, `ghbdtn` for `привет`: `fuzzy::other_layout`), for the person who forgot which one was on; what a query finds as typed is what it always found.
pub fn rank(query: &str, entries: &[Entry]) -> Vec<Hit> {
    let hits = rank_words(query, entries);
    if !hits.is_empty() {
        return hits;
    }
    match crate::fuzzy::other_layout(query) {
        Some(other) => rank_words(&other, entries),
        None => hits,
    }
}

/// The rows that go with the words of `query` just as they are (`rank`).
fn rank_words(query: &str, entries: &[Entry]) -> Vec<Hit> {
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
                let Some((kind, range)) = go_with(word, text, &places[n], !matches!(field, Field::Keywords)) else { continue };
                best = best.max(worth(*field, kind));
                if matches!(field, Field::Label) {
                    // The label is named by a word of it, or the beginning of one: the middle of a word is no name.
                    in_label |= kind >= Kind::WordStart;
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

/// Hits grouped by the page they are on, the page of the best hit first and the hits of a page in the order they were ranked in
/// (`hits` are in the order `rank` gave them): what a person looks for is at the top of the first page, and not wherever its
/// page happens to stand in the list of pages.
pub fn best_page_first<T, P: PartialEq>(mut hits: Vec<T>, page_of: impl Fn(&T) -> P) -> Vec<T> {
    let mut pages: Vec<P> = Vec::new();
    for hit in &hits {
        let page = page_of(hit);
        if !pages.contains(&page) {
            pages.push(page);
        }
    }
    // A stable sort, so that a page keeps its own order.
    hits.sort_by_key(|hit| pages.iter().position(|page| *page == page_of(hit)));
    hits
}

/// The hits of the page `last` moved behind the hits of every other page, each side in the order it had, unless `keep` says that the page is what was meant. A page that has a row
/// for each of a long list of things (the Keyboard page has one for every command) shares its words with many commands, and a word like `tab` would put all of them before any setting.
pub fn page_after_the_rest<T, P: PartialEq>(hits: Vec<T>, page_of: impl Fn(&T) -> P, last: &P, keep: bool) -> Vec<T> {
    if keep {
        return hits;
    }
    let (theirs, rest): (Vec<T>, Vec<T>) = hits.into_iter().partition(|hit| page_of(hit) == *last);
    rest.into_iter().chain(theirs).collect()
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
        // Inside a word is found too, from four letters; the two score the same, and the shorter label goes first.
        assert_eq!(order("heme", &entries), [1, 0]);
        assert_eq!(order("zzz", &entries), Vec::<usize>::new());
    }

    #[test]
    fn letters_in_the_middle_of_a_word_come_after_every_whole_word_and_beginning_of_a_word_in_any_field() {
        // "romp" is inside the label of the first row, and a word of what the second says: a label that merely has the letters
        // inside a word is no name, and the row that has the word comes first (P3-12 of the third audit).
        let entries = [entry("Prompts"), Entry { page: "Terminal", label: "Settings", detail: "A romp through the pages", keywords: "pages" }];
        assert_eq!(order("romp", &entries), [1, 0]);
        // Still found, and last: the middle of a word of four letters is a match.
        assert_eq!(order("rompt", &entries), [0]);
        // The same in the fields that are not the label: the middle of a word of the keywords is behind a word of the page's name.
        let named = [
            Entry { page: "Appearance", label: "Fonts", detail: "", keywords: "monofont" },
            Entry { page: "Font", label: "Size", detail: "", keywords: "zoom" },
        ];
        assert_eq!(order("font", &named), [0, 1], "a word of the label first, then a word of the page's name, then the middle of a word");
        let inside = [Entry { page: "Appearance", label: "Size", detail: "", keywords: "monofont" }, Entry { page: "Font", label: "Zoom", detail: "", keywords: "zoom" }];
        assert_eq!(order("font", &inside), [1, 0], "the page named by it comes before a keyword that has it inside");
    }

    #[test]
    fn a_word_of_three_letters_or_fewer_is_the_beginning_of_a_word_and_never_the_middle_of_one() {
        // "omp" is the name of an agent. It is inside "prompts" and "computer", which buried it under sixteen rows; "pin" is inside
        // "jumping" (P3-12 of the third audit).
        let entries = [
            entry("Prompts"),
            Entry { page: "Agents", label: "Agents on this computer", detail: "", keywords: "agents claude codex pi opencode omp" },
            Entry { page: "Terminal", label: "Pinned tabs", detail: "Jumping between panes", keywords: "tabs" },
        ];
        assert_eq!(order("omp", &entries), [1], "only the row that has the word");
        assert_eq!(order("pin", &entries), [2], "the beginning of \"pinned\", and not the middle of \"jumping\"");
        assert_eq!(order("jum", &entries), [2]);
        assert_eq!(order("mpt", &entries), Vec::<usize>::new(), "the middle of \"prompts\" is no word");
        // Four letters are enough to be looked for inside a word.
        assert_eq!(order("ompt", &entries), [0]);
        // One letter is a beginning, as it always was; a figure or a sign is not a letter and may be anywhere.
        assert_eq!(order("p", &entries), [0, 2, 1], "a word that begins with it: Prompts, Pinned tabs, and the keywords of Agents");
        let signs = [entry("5-hour limit"), entry("Row 15"), entry("Cmd+Shift")];
        assert_eq!(order("5", &signs), [0, 1], "a figure is found inside \"15\" too");
        assert_eq!(order("+", &signs), [2]);
    }

    #[test]
    fn a_letter_wrong_is_let_for_a_word_of_six_letters_or_more_with_its_first_letter_right_and_comes_last() {
        let entries = [entry("Tabs"), entry("Terminal"), entry("Scrollback"), entry("Font")];
        // A letter wrong, one swapped, one missing, one more.
        assert_eq!(order("termynal", &entries), [1]);
        assert_eq!(order("termianl", &entries), [1]);
        assert_eq!(order("termnal", &entries), [1]);
        assert_eq!(order("terminall", &entries), [1]);
        assert_eq!(order("scrolback", &entries), [2]);
        // Two wrong is another word.
        assert_eq!(order("tarmynal", &entries), Vec::<usize>::new());
        assert_eq!(order("scrolbak", &entries), Vec::<usize>::new());
        // Five letters and fewer are too few for it: a word of four with a letter wrong is another word.
        for short in ["tabz", "tbs", "thmee", "tarmi", "fnot", "fnt"] {
            assert_eq!(order(short, &entries), Vec::<usize>::new(), "{short:?} is not a near miss of anything");
        }
        // The first letter is never the wrong one: it is the letter that a person looks at first.
        assert_eq!(order("xerminal", &entries), Vec::<usize>::new(), "a first letter wrong");
        assert_eq!(order("etrminal", &entries), Vec::<usize>::new(), "a first letter swapped");
        // A first letter missing is no typo: the rest is inside the word, and what is inside a word is found as it always was.
        assert_eq!(order("erminal", &entries), [1]);
        // A typo does not outrank a word that is right.
        let both = [entry("Terminl"), entry("Terminal")];
        assert_eq!(order("terminal", &both), [1, 0]);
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
        // (Three letters are not looked for in the middle of a word, so the two runs are of longer words.)
        let hit = &rank("trans lucent", &[entry("Translucent window")])[0];
        assert_eq!(hit.marks, [0..11], "two that touch are one run");
        let hit = &rank("co sch", &entries)[0];
        assert_eq!(hit.marks, [0..2, 6..9]);
        // A typo marks the word it stands for.
        let hit = &rank("themme", &[entry("Theme")])[0];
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

    /// Rows with the words that the settings give them (the audit of 2026-10-18 found these matched by a word one letter off).
    fn real_rows() -> Vec<Entry<'static>> {
        let row = |page, label, detail, keywords| Entry { page, label, detail, keywords };
        vec![
            row("Appearance", "Density", "", "density compact comfortable tight rows spacing dense roomy lists sessions files changes tabs palette"),
            row("Appearance", "Pane text size", "", "text size font zoom bigger smaller what every pane uses"),
            row(
                "Appearance",
                "Tab details",
                "",
                "tab details facts branch git dirty files changed ports localhost server last message agent said sidebar overview card",
            ),
            row("Appearance", "Translucent window", "", "glass blur transparent translucent frosted vibrancy desktop see through contrast text"),
            row("Notifications", "Long commands", "Tells you if it ran this long", "finished long running command"),
            row(
                "Shortcuts",
                "Next waiting agent",
                "Press again for the next",
                "hotkey global rail jump next waiting agent asks finished failed longest cycle",
            ),
            row("Shortcuts", "Show Cursio", "Works from any app. Press it again to hide Cursio", "hotkey global summon window"),
            row(
                "Agents",
                "Agents on this computer",
                "",
                "agents list set up setup your my about hooks hook skill skills teach welcome thread threads terminal opens as claude codex pi opencode",
            ),
            row(
                "Agents",
                "Add an agent\u{2026}",
                "",
                "catalogue add own custom thread chat agent acp command program arguments environment variable name",
            ),
            row(
                "Tools",
                "Tools for Threads",
                "New Threads get them too; a running Thread keeps what it began with",
                "mcp tools thread threads chat chats acp give agents panes browser screen",
            ),
        ]
    }

    #[test]
    fn a_word_of_four_letters_is_never_found_by_a_near_miss_in_the_real_words_of_the_rows() {
        let rows = real_rows();
        let names = |query: &str| -> Vec<&str> { order(query, &rows).into_iter().map(|at| rows[at].label).collect() };
        // "chat" is one letter from "changes" (Density), "changed" (Tab details), "what" (Pane text size) and "that" (two rows), and
        // none of them is what the person means: the rows that are about Threads are (Thread has its capital: fix6_thread_capital).
        // Mended to the new fact: the label of the row on the Agents page is the shorter of the two now, and of two rows that score the same the shorter label comes first.
        assert_eq!(names("chat"), ["Add an agent\u{2026}", "Tools for Threads"]);
        // "hook" is one letter from "hotkey", which six rows keep, and finds the row that is about hooks.
        assert_eq!(names("hook"), ["Agents on this computer"]);
        // "font" finds the row that has the word, and not rows that only have one like it.
        assert_eq!(names("font"), ["Pane text size"]);
    }

    #[test]
    fn what_is_shown_is_found_with_a_letter_wrong_and_what_is_kept_out_of_sight_is_not() {
        let shown = [Entry { page: "Appearance", label: "Translucent window", detail: "", keywords: "" }];
        let said = [Entry { page: "Appearance", label: "Window", detail: "Translucent, a little frosted", keywords: "" }];
        let kept = [Entry { page: "Appearance", label: "Window", detail: "", keywords: "translucent frosted" }];
        assert_eq!(order("transluscent", &shown), [0], "the label");
        assert_eq!(order("transluscent", &said), [0], "what the row says");
        assert_eq!(order("transluscent", &kept), Vec::<usize>::new(), "the keywords are not shown, so a near miss is not theirs");
        assert_eq!(order("translucent", &kept), [0], "a word that is right is found there");
    }

    #[test]
    fn the_page_of_the_best_hit_comes_first_and_a_page_keeps_its_hits_in_the_order_they_were_ranked_in() {
        let ranked = vec![("tools", 'a'), ("agents", 'b'), ("tools", 'c'), ("appearance", 'd'), ("agents", 'e')];
        let grouped = best_page_first(ranked, |hit| hit.0);
        assert_eq!(grouped.iter().map(|hit| hit.1).collect::<String>(), "acbed");
        assert!(best_page_first(Vec::<(&str, char)>::new(), |hit| hit.0).is_empty());
        // What the rank puts first is the first of the first page, whatever page stands first in the sidebar (Agents does, and the
        // shorter label of the two that score the same is on Agents now; Thread has its capital: fix6_thread_capital).
        let rows = real_rows();
        let hits = rank("chat", &rows);
        let pages = best_page_first(hits, |hit| rows[hit.index].page);
        assert_eq!(rows[pages[0].index].label, "Add an agent\u{2026}");
    }

    #[test]
    fn a_page_of_a_long_list_of_commands_stands_behind_the_other_pages_unless_it_was_meant() {
        let ranked = vec![("keyboard", 'a'), ("keyboard", 'b'), ("tabs", 'c'), ("agents", 'd'), ("keyboard", 'e'), ("tabs", 'f')];
        let behind = page_after_the_rest(ranked.clone(), |hit| hit.0, &"keyboard", false);
        assert_eq!(behind.iter().map(|hit| hit.1).collect::<String>(), "cdfabe", "each side keeps its order");
        let kept = page_after_the_rest(ranked.clone(), |hit| hit.0, &"keyboard", true);
        assert_eq!(kept, ranked, "a page that was meant stays where the ranking put it");
        let none = page_after_the_rest(ranked, |hit| hit.0, &"computers", false);
        assert_eq!(none.iter().map(|hit| hit.1).collect::<String>(), "abcdef", "a page that has no hit moves nothing");
        assert!(page_after_the_rest(Vec::<(&str, char)>::new(), |hit| hit.0, &"keyboard", false).is_empty());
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

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod layout_tests;
