//! One Russian text is the words of one English label. A Russian window names a control by the English of its text (`probe::slug` asks `i18n::source` for it), and `source` gives the English
//! back only for a text that one label, or labels that make one name (`Split Down` and `Split down`), are told by. Where two labels that make two names share a text, the control is named by
//! the Russian as it stands, which has no Latin letter in it, and the script that presses `settings-row-bring-back` finds no such control in a Russian window. These tests read the table of
//! Russian words against the labels that a person meets in Settings and in the palette, and against the names that the rows of Settings are given. They pin no word: what the table says of a
//! label is its own affair, so long as no two labels that a person can meet are told alike.

use crate::i18n::{self, Lang, Row};
use crate::settings_ui::rows;
use crate::testkit::test_files::is_test_file;
use crate::testkit::words::{literals, without_test_items};
use std::collections::{BTreeMap, BTreeSet};

/// The table of Russian words, as the program has it.
const RU: &str = include_str!("../../../i18n/ru.tsv");

/// The labels that one Russian text is told by on purpose, each group with why it is no fault: no page of Settings and no list of the palette shows them together, or Russian has one word for what
/// the two English words say. A group that the table no longer tells alike leaves this list (`every_listed_group_is_still_told_alike_and_says_why`).
const LISTED: &[(&[&str], &str)] = &[
    (&["None", "No"], "Russian has one word for no and none; None is the value of a row or a choice and No the answer to the one question of ending the server"),
    (&["Keep", "Keep it"], "Keep is the button of an Automation and Keep it the answer to taking a project out: two pages that never meet"),
    // MENDED to the new fact: Retry, the button of Updates, is read with the two that share its Russian word, and the reason says where each stands.
    (
        &["Redo", "Retry", "Try again"],
        "Redo is a command of the palette and of the Edit menu that has no row on any page (its row of keys is Redo the last archive); Retry is the button of an update that did not take, on Updates alone, and Try again the one of a connection or a set-up that failed, on other pages",
    ),
    (&["Apply", "Use"], "Apply is the button of a preset on Keyboard and of a change on Customize; Use is the one beside a typed value on the other pages"),
    (&["Running", "Working"], "one state to a Russian reader: Running is the word of About and Diagnostics, Working the word of the preview of a tab's icon on Appearance"),
    (&["Dismiss", "Hide"], "Hide is the other half of Show, and Dismiss answers a notice of the Plugins page: no page has both"),
    (&["Sure? Reset it", "Sure? Reset them"], "the English differs in a pronoun only, and the two buttons stand on two pages (Diagnostics and the browser card)"),
];

/// The texts that a source asks the language for through `tr!`, `tr_const!` and `tr_f!`, outside its tests. The counted nouns (`tr_n!`) have four columns in the table and are not read here.
fn texts_asked(source: &str) -> Vec<String> {
    literals(&without_test_items(source)).into_iter().filter(|lit| lit.wrapped.is_some_and(|(macro_name, _)| macro_name != "tr_n!")).map(|lit| lit.text).collect()
}

/// Every text that the pages of Settings ask the language for: the titles of rows, the words of buttons, choices and states.
fn texts_of_the_pages() -> BTreeSet<String> {
    crate::testkit::sources::by_path()
        .iter()
        .filter(|(path, _)| (*path == "src/settings_ui.rs" || path.starts_with("src/settings_ui/")) && !is_test_file(path))
        .flat_map(|(_, source)| texts_asked(source))
        .collect()
}

/// The titles of the commands of the palette, in English.
fn command_titles() -> BTreeSet<&'static str> {
    crate::palette::Command::ALL.iter().map(|command| command.title()).collect()
}

/// The words of the rows of the table of keys, in English: the Keyboard page lists a row for each command that has keys, by them.
fn key_rows() -> BTreeSet<&'static str> {
    crate::keymap::table::all().iter().map(|row| crate::os_words::title_of(row.id, row.words)).collect()
}

/// The titles of the rows that the pages of Settings list.
fn row_titles() -> BTreeSet<&'static str> {
    rows::doors().iter().map(|door| door.title).collect()
}

/// Every label that a person can meet in Settings or in the palette's list of commands.
fn labels() -> BTreeSet<String> {
    let mut all = texts_of_the_pages();
    all.extend(command_titles().into_iter().chain(key_rows()).map(str::to_string));
    all.extend(row_titles().into_iter().map(str::to_string));
    all
}

/// The Russian texts that two or more of `labels` are told by in `table`, when the labels make different names, each with the labels that share it. A text that one label is told by, or that
/// labels that make one name are told by, is no clash: `i18n::source` gives the English back for it.
fn clashes(table: &str, labels: &BTreeSet<String>) -> Vec<(String, Vec<String>)> {
    let mut told: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (_, row) in i18n::rows(table) {
        if let Row::Words { key, words } = row {
            let key = i18n::unescape(key);
            if labels.contains(&key) {
                told.entry(i18n::unescape(words)).or_default().insert(key);
            }
        }
    }
    told.into_iter()
        .filter(|(_, group)| group.iter().map(|label| i18n::letters_of(label, String::new)).collect::<BTreeSet<_>>().len() > 1)
        .map(|(russian, group)| (russian, group.into_iter().collect()))
        .collect()
}

/// What the row called `title` is named by in a script: the name that `settings-row-NAME` is made of, for the language that this thread speaks.
fn row_name(title: &'static str) -> String {
    crate::probe::slug(i18n::source(i18n::text(title)), || "row".to_string())
}

#[test]
fn the_reading_of_a_source_keeps_what_is_asked_of_the_language_in_every_branch_and_leaves_the_rest() {
    let source = r#"
        const KEPT: &str = tr_const!("Kept");
        fn draw(asked: bool, n: usize) {
            button(if asked { tr!("Sure? Restore") } else { tr!("Restore") });
            say(tr_f!("Open {name}", name = "a value"), "a plain text", tr_n!(n, "{n} agent", "{n} agents"));
        }
    "#;
    assert_eq!(texts_asked(source), ["Kept", "Sure? Restore", "Restore", "Open {name}"]);
}

#[test]
fn the_reading_of_the_table_finds_labels_that_are_told_alike_and_leaves_the_rest() {
    let table = "Restore\tВернуть\nPut back\tВернуть\nBring back\tВернуть\nSplit Down\tРазделить вниз\nSplit down\tРазделить вниз\nOpen\tОткрыть\nSave\tСохранить\n\
        Close\tЗакрыть\nClose all\tЗакрыть\n{n} agent\t{n} агент\t{n} агента\t{n} агентов\nThe thread\tВернуть\n";
    let labels: BTreeSet<String> = ["Restore", "Put back", "Bring back", "Split Down", "Split down", "Open", "Save", "{n} agent"].into_iter().map(str::to_string).collect();
    assert_eq!(
        clashes(table, &labels),
        [("Вернуть".to_string(), vec!["Bring back".to_string(), "Put back".to_string(), "Restore".to_string()])],
        "three labels of the list share a text; two that make one name, one that is no label of the list, a counted noun and labels that are told apart are no clash"
    );
}

#[test]
fn no_two_labels_that_a_person_can_meet_are_told_by_one_russian_text_but_the_groups_that_are_listed() {
    let (pages, commands, keys, titles) = (texts_of_the_pages(), command_titles(), key_rows(), row_titles());
    assert!(
        pages.len() > 1_000 && commands.len() > 300 && keys.len() > 100 && titles.len() > 200,
        "the reading found too little to say anything: {} texts of the pages, {} commands, {} rows of keys and {} rows of the pages",
        pages.len(),
        commands.len(),
        keys.len(),
        titles.len()
    );
    let unlisted: Vec<String> = clashes(RU, &labels())
        .into_iter()
        .filter(|(_, group)| !LISTED.iter().any(|(listed, _)| group.iter().all(|label| listed.contains(&label.as_str()))))
        .map(|(russian, group)| format!("{russian:?} is the words of {group:?}"))
        .collect();
    assert!(
        unlisted.is_empty(),
        "A Russian window names a control by the English of its text and cannot tell the English back from a text that these labels share. Give each of them words of its own in i18n/ru.tsv (the one that \
         is seen longest keeps its words, and a sentence that quotes a word says the new one), or list the group in LISTED with the reason that no person meets them together: {unlisted:#?}"
    );
}

#[test]
fn every_listed_group_is_still_told_alike_and_says_why() {
    let labels = labels();
    for (group, why) in LISTED {
        assert!(group.len() >= 2 && why.len() > 20, "{group:?} is listed with no reason");
        assert!(group.iter().all(|label| labels.contains(*label)), "{group:?} names a label that no page and no command has any more: take the group out of LISTED");
        let own: BTreeSet<String> = group.iter().map(|label| label.to_string()).collect();
        let told = clashes(RU, &own);
        assert_eq!(told.len(), 1, "{group:?} is listed as told alike, and the table tells the labels apart now: take the group out of LISTED");
        assert_eq!(told[0].1.len(), group.len(), "{group:?} is listed as one group, and the table tells a part of it alike: {told:?}");
    }
}

#[test]
fn a_row_of_the_settings_is_named_in_a_russian_window_as_it_is_in_an_english_one() {
    let titles: BTreeSet<&'static str> = row_titles().into_iter().chain(key_rows()).collect();
    assert!(titles.len() > 300, "the rows that the pages list and the rows of keys that the Keyboard page lists: {}", titles.len());
    let english: Vec<(&'static str, String)> = titles.iter().map(|title| (*title, row_name(title))).collect();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let lost: Vec<String> = english
        .into_iter()
        .filter_map(|(title, name)| {
            let russian = row_name(title);
            (russian != name).then(|| format!("{title:?} is {name:?} in an English window and {russian:?} in a Russian one"))
        })
        .collect();
    assert!(lost.is_empty(), "a row that has another name in a Russian window than in an English one is not found by the script that presses it: {lost:#?}");
}
