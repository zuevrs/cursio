//! Settings, Keyboard: a key that is about to be given to a command is asked about before it is saved. The page names the command that stands in the way (the same key, a longer key that the
//! new one begins, a key that it goes on from, or the commands that have a chord that is about to be the prefix), goes to it and back, and offers the answers that lose nothing: Replace when the
//! key can be taken from every command that has it, Keep both when the commands only wait for each other, and Cancel, which leaves the file and the command's own key as they were.

use super::keyboard_page::{given, hit, open, plus, touch};
use super::*;
use crate::keymap::table::row_of;

/// A command's keys as the table gives them, in the words a file writes them in.
fn own(id: &str) -> Vec<String> {
    row_of(id).expect("a command").default_chords().iter().map(|chord| chord.to_string()).collect()
}

/// Whether a part of the page is inside the body that scrolls, after the frames that the page takes to get where a jump sends it (a jump scrolls twice, the second time by where the page stands).
fn in_sight(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    for _ in 0..4 {
        let boxes = drawn(cx, handle);
        if boxes.has(name) && boxes.at(name).y >= boxes.at("settings-body").y && boxes.at(name).bottom() <= boxes.at("settings-body").bottom() {
            return true;
        }
    }
    false
}

/// What the row of a command says under its name.
fn under(cx: &mut TestAppContext, view: &Entity<SettingsView>, id: &str) -> Option<String> {
    cx.read(|cx| view.read(cx).key_detail(row_of(id).expect("a command of the table")).map(|(words, _)| words.to_string()))
}

#[gpui_kit::test]
fn a_key_that_begins_the_longer_key_of_another_command_is_asked_about_and_kept_when_both_are_kept(cx: &mut TestAppContext) {
    // New tab has a sequence that begins with Control O: a command that is given Control O alone would run only when the time for the next key is over.
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"ctrl-o>t\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "next-tab");
    hit(cx, handle, "ctrl-o");
    assert!(picked.borrow().is_empty(), "nothing is written before the question is answered: {:?}", picked.borrow());
    let told = said(cx, &view);
    assert!(told.contains("keys: asking whether next-tab takes \u{2303}O, which waits with new-tab"), "{told}");
    let said_under = under(cx, &view, "next-tab").expect("the row asks");
    assert!(said_under.contains("would wait for the next key") && said_under.contains("New tab"), "{said_under}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-keep-next-tab") && boxes.has("key-cancel-next-tab") && boxes.has("key-show-next-tab"), "Keep both, Cancel and Show are offered");
    assert!(!boxes.has("key-replace-next-tab"), "a key that only waits is taken from no one, so there is no Replace");
    // The other command says that it is asked about, and the way back.
    assert!(boxes.has("key-back-new-tab"), "the command that is named has the way back to the row that asks");
    assert!(under(cx, &view, "new-tab").is_some_and(|words| words.contains("wants")), "{:?}", under(cx, &view, "new-tab"));
    // Keep both writes the key beside the command's own.
    touch(cx, handle, &view, "key-keep-next-tab");
    let mut mine = own("next-tab");
    mine.push("ctrl-o".to_string());
    assert_eq!(*picked.borrow(), [Pick::Keys(vec![("next-tab", Some(mine))])]);
    assert!(!said(cx, &view).contains("keys: asking"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn each_way_that_a_key_meets_another_is_said_in_words_that_name_the_command(cx: &mut TestAppContext) {
    use super::super::keyboard_page::Pending;
    use crate::keymap::chord::Chord;
    use crate::keymap::conflict::{Hold, Holder};
    use crate::keymap::edit::Token;
    let (_guard, _handle, view) = open(cx, &Config::default());
    let held = |id: &str, hold: Hold, path: &[&str]| Holder { row: row_of(id).expect("a command"), hold, path: path.iter().map(|word| Chord::parse(word).expect("a chord")).collect() };
    let ask = |id: &'static str, token: &str, held: Vec<Holder>| Pending {
        id,
        at: None,
        token: Token::parse(token).expect("a key"),
        press: Chord::parse("ctrl-o").expect("a chord"),
        other: held[0].row.id,
        held,
    };
    let said_of = |cx: &mut TestAppContext, pending: Pending| cx.read(|cx| view.read(cx).keys_question(&pending));
    let same = said_of(cx, ask("find", "ctrl-o", vec![held("new-tab", Hold::Same, &["ctrl-o"])]));
    assert_eq!(same, "\u{2303}O is used by New tab");
    let several = said_of(cx, ask("find", "ctrl-o", vec![held("new-tab", Hold::Same, &["ctrl-o"]), held("close-pane", Hold::Same, &["ctrl-o"]), held("quit", Hold::Same, &["ctrl-o"])]));
    assert_eq!(several, "\u{2303}O is used by New tab and 2 more");
    let starts = said_of(cx, ask("find", "ctrl-o", vec![held("new-tab", Hold::Starts, &["ctrl-o", "t"])]));
    assert_eq!(starts, "\u{2303}O would wait for the next key: New tab has \u{2303}O T");
    let follows = said_of(cx, ask("find", "ctrl-o>t", vec![held("new-tab", Hold::Follows, &["ctrl-o", "t"])]));
    assert!(follows.contains("goes on from the key of New tab, which would then wait for it"), "{follows}");
    let prefix = said_of(cx, ask("prefix", "ctrl-o", vec![held("clear-screen", Hold::Same, &["ctrl-o"])]));
    assert!(prefix.contains("also a key of Clear screen") && prefix.contains("the prefix is heard first"), "{prefix}");
}

#[gpui_kit::test]
fn cancel_keeps_the_file_and_the_key_the_command_had(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &given("[keys]\nnew-tab = [\"ctrl-o>t\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "key-chord-next-tab-0");
    hit(cx, handle, "ctrl-o");
    assert!(said(cx, &view).contains("keys: asking whether next-tab takes \u{2303}O, which waits with new-tab"), "{}", said(cx, &view));
    // The key that is replaced stays on the row while the question is open.
    assert!(drawn(cx, handle).has("key-chord-next-tab-0"), "the command still has the key it had");
    touch(cx, handle, &view, "key-cancel-next-tab");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    assert!(!said(cx, &view).contains("keys: asking"), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("key-chord-next-tab-0"), "and has it after Cancel");
}

#[gpui_kit::test]
fn replace_takes_the_key_from_every_command_that_has_it(cx: &mut TestAppContext) {
    // Two commands that the file gave the same key: a key that one of them keeps is not the new command's.
    let (_guard, handle, view) = open(cx, &given("[keys]\nzoom-pane = [\"ctrl-alt-j\"]\nsplit-down = [\"ctrl-alt-j\"]\n"));
    let (picked, _listening) = listen(cx, &view);
    plus(cx, handle, &view, "next-tab");
    hit(cx, handle, "ctrl-alt-j");
    let said_under = under(cx, &view, "next-tab").expect("the row asks");
    assert!(said_under.contains("and 1 more"), "the second command is counted: {said_under}");
    touch(cx, handle, &view, "key-replace-next-tab");
    let picks = picked.borrow().clone();
    let [Pick::Keys(rows)] = picks.as_slice() else { panic!("one pick: {picks:?}") };
    let mut ids: Vec<&str> = rows.iter().map(|(id, _)| *id).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["next-tab", "split-down", "zoom-pane"], "{rows:?}");
    for (id, keys) in rows {
        match *id {
            "next-tab" => assert!(keys.as_ref().is_some_and(|keys| keys.contains(&"ctrl-alt-j".to_string())), "{keys:?}"),
            _ => assert_eq!(*keys, Some(Vec::new()), "{id} lost the key and has none"),
        }
    }
}

#[gpui_kit::test]
fn show_goes_to_the_command_that_has_the_key_and_back_goes_to_the_row_that_asks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    // Find is far down the page from New tab, which has Command T.
    plus(cx, handle, &view, "find");
    hit(cx, handle, "cmd-t");
    assert!(said(cx, &view).contains("asking whether find takes \u{2318}T from new-tab"), "{}", said(cx, &view));
    assert!(in_sight(cx, handle, "key-row-find"), "the row that asks is where it was left");
    touch(cx, handle, &view, "key-show-find");
    drawn(cx, handle);
    assert!(cx.read(|cx| view.read(cx).flash.is_some()), "the command that has the key is lit");
    assert!(in_sight(cx, handle, "key-row-new-tab"), "and the page is taken to it");
    assert!(said(cx, &view).contains("asking whether find takes"), "the question is still open: {}", said(cx, &view));
    // Back goes to the row that asks, whose question is as it was.
    touch(cx, handle, &view, "key-back-new-tab");
    drawn(cx, handle);
    assert!(in_sight(cx, handle, "key-row-find"), "back at the row that asks");
    assert!(drawn(cx, handle).has("key-replace-find"));
}

#[gpui_kit::test]
fn a_command_that_the_filter_leaves_out_is_shown_by_emptying_the_filter_and_undo_brings_its_words_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_keys_filter("split", window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!drawn(cx, handle).has("key-row-new-tab"), "the filter leaves New tab out");
    plus(cx, handle, &view, "split-right");
    hit(cx, handle, "cmd-t");
    touch(cx, handle, &view, "key-show-split-right");
    drawn(cx, handle);
    assert!(drawn(cx, handle).has("key-row-new-tab"), "Show puts the filter away so that the command it names is on the page");
    assert!(said(cx, &view).contains("asking whether split-right takes"), "{}", said(cx, &view));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.keys_filter.read(cx).focus.clone(), cx))).expect("the window is open");
    hit(cx, handle, "cmd-z");
    assert_eq!(cx.update(|cx| view.read(cx).keys_filter.read(cx).text().to_string()), "split", "the words are one Command Z away");
}

#[gpui_kit::test]
fn a_chord_that_is_about_to_be_the_prefix_names_the_commands_that_have_it_where_a_terminal_hears_the_prefix_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The prefix is behind `More` while none is set: the page is taken to its row before the plus is pressed.
    drawn_to(cx, handle, &view, "key-row-prefix");
    plus(cx, handle, &view, "prefix");
    hit(cx, handle, "cmd-k");
    assert!(picked.borrow().is_empty(), "the prefix is not set before the question is answered: {:?}", picked.borrow());
    let told = said(cx, &view);
    assert!(told.contains("keys: asking whether prefix takes \u{2318}K from clear-screen"), "{told}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("key-keep-prefix") && boxes.has("key-cancel-prefix") && boxes.has("key-show-prefix"), "Keep both, Cancel and Show");
    assert!(!boxes.has("key-replace-prefix"), "the prefix takes a key from no command");
    touch(cx, handle, &view, "key-cancel-prefix");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    // The prefix is behind `More` while none is set: the page is taken to its row before the plus is pressed.
    drawn_to(cx, handle, &view, "key-row-prefix");
    plus(cx, handle, &view, "prefix");
    hit(cx, handle, "cmd-k");
    touch(cx, handle, &view, "key-keep-prefix");
    assert_eq!(*picked.borrow(), [Pick::KeymapPrefix(Some("cmd-k".to_string()))]);
    // A chord that no command has in a terminal is the prefix at once, as it was.
    picked.borrow_mut().clear();
    // The prefix is behind `More` while none is set: the page is taken to its row before the plus is pressed.
    drawn_to(cx, handle, &view, "key-row-prefix");
    plus(cx, handle, &view, "prefix");
    hit(cx, handle, "ctrl-alt-j");
    assert_eq!(*picked.borrow(), [Pick::KeymapPrefix(Some("ctrl-alt-j".to_string()))]);
}
