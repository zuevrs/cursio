//! The lint of the words of the settings (the calm shape, `settings_ui/calm.rs`): the name of a row is at most three words, the line under it at most ninety letters, a page lists at most seven
//! rows before its `More`, the title over a card is at most two words and the lead of a page is one sentence of at most ten words. It is a test of LOGIC about words and counts; it pins no size,
//! no colour and no gap (rule 8).
//!
//! The pages that have not been made calm yet break the rule in many places, and `calm_offenders.tsv` is the list of them: one line for each offender (what is broken, the page, the row and how
//! far: the words, the letters or the rows counted). The list only SHRINKS. A row that is not in it and breaks the rule turns this test red; a row that is in it and has been mended, or is shorter
//! than the list says, turns it red too until the line is taken out or lowered (`CURSIO_BLESS=1 cargo test --locked --release --features offscreen calm_words` does that and refuses to add or to
//! raise a line). The pack that makes a page calm leaves none of that page's lines in the list. A kind that has no line in the list (the leads) is held to the rule outright.
//! `CURSIO_BLESS=seed` writes the list from scratch: it is for the first time only, and for a rule that gains a kind.

use super::*;
use crate::settings_ui::calm;
use std::collections::BTreeMap;

/// What is broken, which page, which row (a dash where it is the page).
type Key = (String, String, String);

fn table_path() -> std::path::PathBuf {
    crate::testkit::tree::root().join("src/settings_ui/calm_offenders.tsv")
}

const HEADER: &str = "# The rows of the settings that break the calm shape and have not been made calm yet (`window_tests/calm_words.rs`). The list only shrinks: a pack that makes a page calm takes its lines out.\n\
# One line for an offender: what is broken (`name`: more than three words; `hint`: a line under it of more than ninety letters; `group`: a title over a card of more than two words; `rows`: more\n\
# rows than seven before `More`), the page, the row (a dash for the page) and how far it goes, with a tab between them.\n";

/// Put an offender into `found` with the most that it goes to.
fn note(found: &mut BTreeMap<Key, usize>, kind: &str, page: &str, title: &str, size: usize) {
    let at = found.entry((kind.to_string(), page.to_string(), title.to_string())).or_insert(0);
    *at = (*at).max(size);
}

/// What one page lists, judged: the rows that break the rule are put into `found` with how far they go, and `rows` counts what stands before the `More` of the page.
fn judge(page: &str, items: &[Item], inside_more: bool, rows: &mut usize, found: &mut BTreeMap<Key, usize>) {
    for item in items {
        match item {
            // The commands of the Keyboard page are a table of the keymap: the palette is where a person asks for one.
            Item::Row(row) if !row.searched => {}
            // A command's line of the keymap, under the head of its area, is a line of the table of keys and not a setting: it is named by what it does, as the palette names it, and the page is
            // judged by what stands outside that table.
            Item::Row(row) if page == "shortcuts" && crate::keymap::table::all().iter().any(|command| command.title() == row.title) => {}
            Item::Row(row) | Item::Pointer(row) => {
                if !inside_more {
                    *rows += 1;
                }
                let name = calm::words_of(row.title);
                if name > calm::NAME_WORDS_MOST {
                    note(found, "name", page, row.title, name);
                }
                let hint = row.detail.as_ref().map_or(0, |(detail, _)| detail.chars().count());
                if hint > calm::HINT_CHARS_MOST {
                    note(found, "hint", page, row.title, hint);
                }
            }
            Item::Within { title, detail, .. } => {
                if !inside_more {
                    *rows += 1;
                }
                if calm::words_of(title) > calm::NAME_WORDS_MOST {
                    note(found, "name", page, title, calm::words_of(title));
                }
                if detail.chars().count() > calm::HINT_CHARS_MOST {
                    note(found, "hint", page, title, detail.chars().count());
                }
            }
            // Mended to the NEW fact: a block or a card with no label of its own is a picture that goes with the rows around it (the miniature of the window over the Appearance page), and it is no row
            // to the person who reads the page, as `calm::rows_in` counts it; one that has a label is a row.
            Item::Block { label, .. } | Item::Card { label, .. } => {
                if !inside_more && !label.is_empty() {
                    *rows += 1;
                }
            }
            Item::Heading(title) => {
                if calm::words_of(title) > calm::GROUP_WORDS_MOST {
                    note(found, "group", page, title, calm::words_of(title));
                }
            }
            Item::Advanced(more) => judge(page, &more.items, true, rows, found),
            _ => {}
        }
    }
}

/// Every offender of every page, as the pages draw them with nothing set and with everything on, once each, with the most that it goes to.
fn current(cx: &mut TestAppContext) -> BTreeMap<Key, usize> {
    let mut found: BTreeMap<Key, usize> = BTreeMap::new();
    let _guard = lock_window();
    for config in [Config::default(), super::setting_doors::everything_on()] {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for page in Page::ALL {
            let name = page.name();
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.go(page, window, cx);
                    let items = view.items(page, window, cx);
                    let mut rows = 0;
                    judge(&name, &items, false, &mut rows, &mut found);
                    if rows > calm::ROWS_BEFORE_MORE {
                        note(&mut found, "rows", &name, "-", rows);
                    }
                    let lead = crate::settings_ui::page_leads::lead_of(page);
                    if calm::words_of(lead) > calm::PURPOSE_WORDS_MOST || lead.trim_end_matches('.').contains(". ") {
                        note(&mut found, "lead", &name, "-", calm::words_of(lead));
                    }
                })
            })
            .expect("the window is open");
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    found
}

fn read(table: &str) -> BTreeMap<Key, usize> {
    table
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            let &[kind, page, title, size] = &cells[..] else { return None };
            Some(((kind.to_string(), page.to_string(), title.to_string()), size.parse().ok()?))
        })
        .collect()
}

fn written(found: &BTreeMap<Key, usize>) -> String {
    let mut lines: Vec<String> = found.iter().map(|((kind, page, title), size)| format!("{kind}\t{page}\t{title}\t{size}")).collect();
    lines.sort();
    format!("{HEADER}{}\n", lines.join("\n"))
}

fn table() -> String {
    std::fs::read_to_string(table_path()).unwrap_or_default()
}

#[gpui_kit::test]
fn every_row_of_every_page_keeps_to_the_calm_words_unless_the_list_of_offenders_still_holds_it(cx: &mut TestAppContext) {
    let found = current(cx);
    let (listed, mode) = (read(&table()), std::env::var("CURSIO_BLESS").unwrap_or_default());
    if mode == "seed" {
        std::fs::write(table_path(), written(&found)).expect("the list of offenders is written");
        return;
    }
    if mode == "1" {
        // Only a smaller list: a line that stays takes the size that is now, a line that is mended goes, and what is not in the list yet is refused.
        let mut shrunk = BTreeMap::new();
        for (key, size) in &found {
            match listed.get(key) {
                Some(had) if size <= had => {
                    shrunk.insert(key.clone(), *size);
                }
                other => panic!("{key:?} goes to {size} and the list has {other:?}: the list does not take a line or a bigger number; mend the row"),
            }
        }
        std::fs::write(table_path(), written(&shrunk)).expect("the list of offenders is written");
        return;
    }
    let (mut new, mut grown, mut lower, mut mended) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (key, size) in &found {
        match listed.get(key) {
            None => new.push(format!("{key:?} goes to {size}")),
            Some(had) if size > had => grown.push(format!("{key:?} went from {had} to {size}")),
            Some(had) if size < had => lower.push(format!("{key:?} is {size} now, the list says {had}")),
            Some(_) => {}
        }
    }
    // A row that only a Mac draws is not in the list of a computer that is not one.
    if cfg!(target_os = "macos") {
        mended.extend(listed.keys().filter(|key| !found.contains_key(*key)).map(|key| format!("{key:?} is mended or gone")));
    }
    assert!(
        new.is_empty() && grown.is_empty(),
        "a name has at most {} words, the line under it at most {} letters, a page lists at most {} rows before `More`, a title over a card at most {} words and a lead at most {} words; these break it and are not in `calm_offenders.tsv`:\n  new: {new:#?}\n  grown: {grown:#?}\n  Mend the row; the list does not grow.",
        calm::NAME_WORDS_MOST,
        calm::HINT_CHARS_MOST,
        calm::ROWS_BEFORE_MORE,
        calm::GROUP_WORDS_MOST,
        calm::PURPOSE_WORDS_MOST
    );
    assert!(
        lower.is_empty() && mended.is_empty(),
        "the list of offenders holds what is mended: take the lines out (`CURSIO_BLESS=1 cargo test --locked --release --features offscreen calm_words` shrinks the file).\n  shorter: {lower:#?}\n  mended: {mended:#?}"
    );
}

#[test]
fn the_list_of_offenders_holds_only_what_breaks_the_rule_and_none_of_the_calm_pages() {
    let listed = read(&table());
    for ((kind, page, title), size) in &listed {
        let most = match kind.as_str() {
            "name" => calm::NAME_WORDS_MOST,
            "hint" => calm::HINT_CHARS_MOST,
            "rows" => calm::ROWS_BEFORE_MORE,
            "group" => calm::GROUP_WORDS_MOST,
            other => panic!("{other}: a kind that the list does not hold; the leads are held to the rule outright"),
        };
        assert!(*size > most, "{kind} {page} {title}: {size} is within the rule of {most}, so it is no offender");
        // The pages that are made calm have no line (the proof page of the shell is the first).
        assert!(page != "rail", "{kind} {page} {title}: the Rail page is calm and has no line in the list");
    }
    assert!(!listed.is_empty() || !table().is_empty(), "the list is there");
}
