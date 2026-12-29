//! The table of commands (`table.rs`) and the bindings made from it (`bindings.rs`): that each row is well made, and that what a person's file says
//! changes the keys it names and no others. That the default table makes the same keys as the hand-written list did is `app/bind_keys_tests.rs`.

use super::bindings::bindings;
use super::chord::Chord;
use super::table::{Group, ROWS, row_of};
use crate::config::KeysConfig;
use gpui_kit::KeyBinding;
use std::collections::HashSet;

/// The rows that are a place for a key and have none until a person gives one. `Split pane up` is the one: Rex's chord for it, Command-Shift-Up, is the Terminal's `Select the output of
/// the last command` here, and two places that can both be pressed may not share a chord. (`Insert recent path...`, which was the one before it (`build186`, l2), has Control-Command-I.)
/// `Recently used tabs, newest first` and its pair are the same (b3647, b3648): Cursor's chord for them, Control-Tab, opens the list of the agents here (`recent-agents`), and a person who wants Cursor's for the tabs takes it from there and gives it.
/// `Go to recent tab` is the same (b3540): Rex Beta's chord for it, Command-apostrophe, is the key of the 4 on a French keyboard, where it is how Go to tab 4 is heard.
/// Every row has a chord in each of its contexts; a row is added here with the reason, never to excuse one that lost its chord by a slip.
const WITHOUT_A_KEY: &[&str] = &["split-up", "recent-tabs", "recent-tabs-oldest", "go-to-recent-tab"];

/// The bindings as `chord TAB action TAB context` lines.
fn lines(all: &[KeyBinding]) -> Vec<String> {
    all.iter()
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            let context = binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default();
            format!("{chord}\t{}\t{context}", binding.action().name())
        })
        .collect()
}

fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// What `bindings` makes for a person's keys, as lines. The kit's loader reads the app's key mapper, so it needs an app.
fn made(cx: &gpui_kit::TestAppContext, config: &KeysConfig) -> Vec<String> {
    cx.update(|cx| lines(&bindings(config, cx)))
}

#[test]
fn every_row_has_its_own_id_in_the_words_a_config_key_can_have() {
    let mut seen = HashSet::new();
    for row in ROWS {
        assert!(seen.insert(row.id), "{} is twice in the table", row.id);
        assert!(
            !row.id.is_empty() && row.id.split('-').all(|word| !word.is_empty() && word.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())),
            "{} is not lower case words joined by hyphens, which a bare key of [keys] must be",
            row.id
        );
        assert!(!row.words.trim().is_empty() && !row.words.ends_with('.'), "{} says nothing", row.id);
    }
    assert!(row_of("next-tab").is_some() && row_of("no-such-command").is_none());
}

#[test]
fn every_chord_of_the_table_is_a_chord_that_is_written_as_gpui_writes_it() {
    for row in ROWS {
        assert!(!row.binds.is_empty(), "{} has no place for a key", row.id);
        // A row that is made to have no key (`WITHOUT_A_KEY`) has no chord, and so no hint to choose among them.
        let keyless = WITHOUT_A_KEY.contains(&row.id);
        assert!(!keyless || row.default_chords().is_empty(), "{} is listed as having no key and has one", row.id);
        assert!(keyless || row.hint < row.default_chords().len(), "{}: the hint is the chord that is not there", row.id);
        for bind in row.binds {
            assert!(keyless || !bind.chords.is_empty(), "{} has a context with no chord", row.id);
            for text in bind.chords {
                let chord = Chord::parse(text).unwrap_or_else(|| panic!("{}: {text} is not a chord", row.id));
                assert_eq!(chord.unparse(), *text, "{}: the table writes {text} as GPUI does not", row.id);
            }
        }
    }
}

#[test]
fn the_nine_tab_rows_go_to_the_tab_of_their_number() {
    for number in 1..=9usize {
        let row = row_of(&format!("tab-{number}")).expect("a row for each number");
        let action = (row.make)();
        assert_eq!(action.as_any().downcast_ref::<crate::actions::SelectTab>().map(|select| select.0), Some(number - 1));
        assert_eq!(row.default_chords(), [format!("cmd-{number}")]);
    }
}

#[test]
fn every_heading_of_the_page_has_commands_and_no_command_is_without_one() {
    for group in Group::ALL {
        assert!(super::table::all().iter().any(|row| row.group == group), "{} has no command", group.words());
    }
    // Mended to the new fact (b3549): the eighth heading is `More commands`, the rows that are made for the commands of the palette that the table writes none for (`commands.rs`).
    assert_eq!(Group::ALL.len(), 8);
    assert!(ROWS.iter().all(|row| row.group != Group::More), "a command that the table writes is under one of the seven that were, and the made rows are the eighth's");
}

#[gpui_kit::test]
fn a_command_that_the_file_names_has_the_chords_of_the_file_in_each_of_its_contexts_and_no_other(cx: &mut gpui_kit::TestAppContext) {
    let own = made(cx, &given(&[("close-pane", &["cmd-shift-x"]), ("next-tab", &["alt-cmd-y"])]));
    // Control-Tab is the key of the list of recent agents (a row that the file did not name), and was a second key of Next tab before: it is no longer the next tab's, whatever the file says.
    let ctrl_tab = own.iter().filter(|line| line.starts_with("ctrl-tab\t") && line.contains("NextTab")).collect::<Vec<_>>();
    assert!(ctrl_tab.is_empty(), "ctrl-tab is no longer the next tab: {ctrl_tab:?}");
    assert!(own.contains(&"ctrl-tab\tcursio::OpenRecentAgents\tWorkspace".to_string()), "it stays the key of the recent agents");
    assert!(!own.iter().any(|line| line.starts_with("cmd-shift-]\tcursio::NextTab")));
    assert!(own.contains(&"alt-cmd-y\tcursio::NextTab\tWorkspace".to_string()));
    // The chord that the file gave works wherever the old one did: the five places that Close pane has.
    for context in ["Workspace", "Settings", "Welcome", "Import", "QuickEntry"] {
        assert!(own.contains(&format!("cmd-shift-x\tcursio::ClosePane\t{context}")), "{context}");
        assert!(!own.contains(&format!("cmd-w\tcursio::ClosePane\t{context}")), "{context}");
    }
    // And with the palette open the new chord does nothing, as the old one did.
    assert!(own.contains(&"alt-cmd-y\tzed::NoAction\tPalette".to_string()));
    assert!(own.contains(&"cmd-shift-x\tzed::NoAction\tPalette".to_string()));
    // And with a menu open (b4778): the chord that the file gave is quiet there too, and the chord it took the place of is not bound at all.
    assert!(own.contains(&"alt-cmd-y\tzed::NoAction\tPopupMenu".to_string()));
    assert!(own.contains(&"cmd-shift-x\tzed::NoAction\tPopupMenu".to_string()));
    assert!(!own.contains(&"cmd-w\tzed::NoAction\tPopupMenu".to_string()) && !own.contains(&"cmd-shift-]\tzed::NoAction\tPopupMenu".to_string()));
}

#[gpui_kit::test]
fn a_command_named_with_no_chord_has_no_key_and_one_not_named_keeps_its_own(cx: &mut gpui_kit::TestAppContext) {
    let default = made(cx, &KeysConfig::default());
    let bare = made(cx, &given(&[("split-right", &[])]));
    assert!(default.contains(&"cmd-d\tcursio::SplitRight\tWorkspace".to_string()));
    assert!(!bare.iter().any(|line| line.contains("cursio::SplitRight")), "no key for it");
    assert!(!bare.contains(&"cmd-d\tzed::NoAction\tPalette".to_string()), "and no quiet key for the palette");
    assert!(!bare.contains(&"cmd-d\tzed::NoAction\tPopupMenu".to_string()), "nor for a menu");
    // Mended to the new fact in b4778: three lines go with the row's chord, its own and its quiet key behind the palette and behind a menu (it was two before a menu had one).
    assert_eq!(bare.len(), default.len() - 3);
    assert!(bare.contains(&"cmd-shift-d\tcursio::SplitDown\tWorkspace".to_string()), "the others stay");
}

#[gpui_kit::test]
fn the_palette_key_that_is_not_quiet_stays_not_quiet_when_it_is_given_another_chord(cx: &mut gpui_kit::TestAppContext) {
    let own = made(cx, &given(&[("command-palette", &["cmd-shift-space"])]));
    for context in ["Workspace", "Chat", "Palette"] {
        assert!(own.contains(&format!("cmd-shift-space\tcursio::TogglePalette\t{context}")), "{context}: {own:#?}");
    }
    assert!(!own.iter().any(|line| line.starts_with("cmd-p\t") && line.contains("TogglePalette")), "cmd-p is not its key now");
    assert!(!own.iter().any(|line| line.contains("space") && line.contains("zed::NoAction\tPalette")), "the palette's own key is not quieted");
}

#[gpui_kit::test]
fn a_command_that_is_not_rebindable_and_a_word_that_is_no_command_are_left_as_they_are(cx: &mut gpui_kit::TestAppContext) {
    let default = made(cx, &KeysConfig::default());
    let own = made(cx, &given(&[("emoji-and-symbols", &["cmd-e"]), ("context-menu", &[]), ("no-such-command", &["cmd-e"])]));
    assert_eq!(own, default);
}

#[gpui_kit::test]
fn a_word_in_the_file_that_is_not_a_chord_binds_nothing(cx: &mut gpui_kit::TestAppContext) {
    let own = made(cx, &given(&[("find", &["cmd-+-+", "", "prefix %", "double-cmd", "cmd-shift-f"])]));
    let finds: Vec<&String> = own.iter().filter(|line| line.contains("cursio::OpenFind")).collect();
    assert_eq!(finds.len(), 1, "{finds:?}");
    assert!(finds[0].starts_with("cmd-shift-f\t"), "{finds:?}");
}

#[test]
fn the_chords_a_command_shows_are_the_pcs_on_a_pc_and_the_macs_everywhere_else() {
    let new_tab = row_of("new-tab").unwrap();
    assert_eq!(new_tab.default_chords_as(false), ["cmd-t"]);
    assert_eq!(new_tab.default_chords_as(true), ["ctrl-shift-t"]);
    // The test's window is not a PC's, so the plain call is the Mac's.
    assert_eq!(new_tab.default_chords(), new_tab.default_chords_as(false));
    // A command with no key on a PC shows none there and keeps the Mac's chord elsewhere.
    let hide = row_of("hide").unwrap();
    assert_eq!(hide.default_chords_as(false), ["cmd-h"]);
    assert!(hide.default_chords_as(true).is_empty());
    // Of the nine tab rows each shows the chord of its own number, on a PC too.
    for (id, number) in ["tab-1", "tab-2", "tab-9"].into_iter().zip([1, 2, 9]) {
        let shown = row_of(id).unwrap().default_chords_as(true);
        assert!(!shown.is_empty() && shown.iter().all(|chord| chord.ends_with(&number.to_string())), "{id}: {shown:?}");
    }
}

/// The ids that `docs/REFERENCE.md` lists for `[keys]`, as the words between backticks in its list of them (`tab-1` to `tab-9` is a range).
fn ids_in_the_reference() -> Vec<String> {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let start = reference.find("**The ids of the commands**").expect("the reference lists the ids");
    let end = start + reference[start..].find("A key is written as GPUI writes it").expect("and says how a key is written after them");
    let mut ids: Vec<String> = Vec::new();
    for (at, part) in reference[start..end].split('`').enumerate() {
        // The odd parts are what stood between backticks; the first line of the list has some of its own in its brackets, which are no ids.
        if at % 2 == 1 && !part.contains(' ') && !part.starts_with('[') && part != "tab-1" && part != "tab-9" {
            ids.push(part.to_string());
        }
    }
    ids.extend((1..=9).map(|number| format!("tab-{number}")));
    ids
}

#[test]
fn the_reference_lists_every_command_the_keys_table_takes_and_nothing_that_is_not_one() {
    let mut listed = ids_in_the_reference();
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    assert!(reference.contains("`tab-1` to `tab-9`"), "the range of the numbered tabs");
    listed.sort();
    // Words of the first line of the list (the ones in brackets there are not ids) are dropped above; what is left is the ids and nothing else.
    let mut table: Vec<String> = ROWS.iter().map(|row| row.id.to_string()).collect();
    table.sort();
    let missing: Vec<&String> = table.iter().filter(|id| !listed.contains(id)).collect();
    let extra: Vec<&String> = listed.iter().filter(|id| !table.contains(id)).collect();
    assert!(missing.is_empty(), "commands that the reference does not list: {missing:?}");
    assert!(extra.is_empty(), "words in the reference's list that are no command: {extra:?}");
}

#[test]
fn the_reference_says_which_commands_the_page_shows_and_does_not_change() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    for row in ROWS.iter().filter(|row| !row.rebindable) {
        let line = reference.lines().find(|line| line.contains("are shown on the page and are not changed there")).expect("the sentence");
        assert!(line.contains(&format!("`{}`", row.id)), "{} is a command that is not changed, and the reference says so", row.id);
    }
}
