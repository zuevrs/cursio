//! The row `Call mode` of the Dictation page, behind `More`: how the next call begins, hands-free or hold to talk (`voice.call_mode`, `Pick::CallMode`). It is one row of its title, on a Mac's page and
//! on a PC's, and not before the fold (the page keeps to its seven rows, `calm.rs`); a press on a word picks it (the file decides which is chosen, and a way of the file that is none of the two is left out
//! and reads as hands-free); the fold opens by itself where the file says hold; and a search finds it by what a person would call it. What the wave and the strip do with the choice is
//! `shell/call/tests/settings_way.rs`. Nothing is started and nothing is written.

use super::keyboard_page::touch;
use super::mac_only_rows::PretendWindows;
use super::*;
use crate::config::CallMode;

const TITLE: &str = "Call mode";

#[gpui_kit::test]
fn the_row_stands_once_behind_more_and_not_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Dictation, window, cx);
            let before: Vec<&'static str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
            assert!(!before.contains(&TITLE), "the rows before the fold are the page's seven and no more: {before:?}");
            let behind: Vec<Vec<&'static str>> = items
                .iter()
                .filter_map(|item| match item {
                    Item::Advanced(more) if more.id == dictation_page::MORE_ID => Some(titles_of(&more.items)),
                    _ => None,
                })
                .collect();
            assert_eq!(behind.len(), 1, "the page has the one fold `More`");
            assert_eq!(behind[0].iter().filter(|title| **title == TITLE).count(), 1, "one row of its title stands behind it: {:?}", behind[0]);
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_press_on_a_word_picks_it_whichever_word_the_file_has_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    let boxes = drawn(cx, handle);
    let shown = boxes.0.keys().filter(|name| name.contains("call-mode")).collect::<Vec<_>>();
    for name in ["voice-call-mode-hands-free", "voice-call-mode-hold-to-talk"] {
        assert!(boxes.has(name), "{name} is drawn; the names of the row: {shown:?}");
    }
    // The file says nothing, which is hands-free: a press on the other word picks it.
    touch(cx, handle, &view, "voice-call-mode-hold-to-talk");
    assert_eq!(*picked.borrow(), [Pick::CallMode(CallMode::Hold)]);
    // The file says hold: a press on the first word picks that.
    let held = Config::parse("[voice]\ncall_mode = \"hold\"\n").expect("a config");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&held, ThemeChoice::Auto, cx))).expect("the window is open");
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    touch(cx, handle, &view, "voice-call-mode-hands-free");
    assert_eq!(picked.borrow().last(), Some(&Pick::CallMode(CallMode::HandsFree)));
}

#[gpui_kit::test]
fn a_word_of_the_file_that_is_none_of_the_two_reads_as_hands_free_and_either_choice_writes_the_key(cx: &mut TestAppContext) {
    let (config, left_out) = Config::parse_keeping_the_good_keys("[voice]\nenabled = true\ncall_mode = \"sometimes\"\nspeech_rate = \"fast\"\n").expect("a file that is TOML");
    assert!(left_out.iter().any(|one| one.key.contains("call_mode")), "the word was left out and said so: {left_out:?}");
    assert_eq!(config.voice.call_mode, CallMode::HandsFree, "what is left out is the default");
    assert!(config.voice.enabled, "and the keys that were good are kept");
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    let (picked, _listening) = listen(cx, &view);
    open_more(cx, handle, &view, dictation_page::MORE_ID);
    touch(cx, handle, &view, "voice-call-mode-hold-to-talk");
    touch(cx, handle, &view, "voice-call-mode-hands-free");
    assert_eq!(*picked.borrow(), [Pick::CallMode(CallMode::Hold), Pick::CallMode(CallMode::HandsFree)], "each writes the key over the word that was left out");
}

#[gpui_kit::test]
fn a_pc_has_the_row_too_and_its_line_names_no_key_to_hold(cx: &mut TestAppContext) {
    // The window is held while the pages are drawn as Windows draws them: the flag is shared by the window tests of one run.
    let (_guard, _handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    let line_of = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).searchable_of(Page::Dictation)).into_iter().find(|(title, ..)| *title == TITLE).map(|(_, line, ..)| line)
    };
    let mac = line_of(cx).expect("a Mac's page has the row");
    let _windows = PretendWindows::on();
    let pc = line_of(cx).expect("a PC's page has it as well: a spoken conversation is begun there too");
    assert_ne!(pc, mac, "a PC holds no key for talking, so its line is not the Mac's");
    assert!(!pc.contains("key"), "and it names none: {pc}");
    assert_eq!(pc, dictation_page::call_mode_about(), "the page and the search say the same line");
}

#[gpui_kit::test]
fn the_row_is_found_by_what_a_person_would_call_it(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    for typed in ["call mode", "hands free", "hold to talk", "push to talk", "voice call"] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::Dictation && hit.title == TITLE),
            "{typed:?} finds `{TITLE}` on Dictation; what it finds: {:?}",
            found.iter().map(|hit| format!("{:?}/{}", hit.page, hit.title)).collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_file_that_says_hold_to_talk_opens_the_fold_that_holds_the_row_and_one_that_says_hands_free_opens_none() {
    let opened_by = |file: &str| advanced_set(Page::Dictation, &Config::parse(file).expect("a config"), false);
    assert_eq!(opened_by("[voice]\ncall_mode = \"hold\"\n"), [dictation_page::MORE_ID], "what was set is in view");
    assert!(opened_by("[voice]\ncall_mode = \"hands-free\"\n").is_empty(), "a file that says what is so by default moves nothing");
    assert!(opened_by("").is_empty());
}
