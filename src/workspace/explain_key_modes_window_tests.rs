//! `Explain a shortcut` in the pane that will really receive the press, in the states a pane has of its own (`view/key_reads.rs`, `chat_ui/key_reads.rs`): a Terminal in copy mode, which takes every key; Option held with
//! a letter, which is Alt for the program or the text of the layout; a Thread whose agent asks leave to run a command, which has Tab for its card and, once the keyboard is in the card, every key of the card; and a Thread
//! that has nothing to switch with Option, which leaves the key to its field. And what the hand does after the press that was explained: a key that stays down is sent again and again, and none of those repeats may run what
//! was asked about (a command, a key of a key mode, a byte to the program). The window is GPUI's test platform with stand-in panes and the app's own keys; what a press really reaches is read from what the panes were given and
//! from the state of the Thread, never from a word, and two lines are told apart or alike, never compared with a sentence of this file. What each pane says of itself is `view/key_reads_window_tests.rs` and
//! `chat_ui/window_tests/key_reads.rs`; the ends of the wait are `explain_key_window_tests.rs`.

use super::explain_key_recipient_window_tests::{default_keys, draft_of, give_the_keyboard_to, press_as, russian, scene_of_a_terminal_and_a_thread, sent_to};
use super::explain_key_window_tests::{Scene, ask, line, press, scene_with, settle, waiting};
use crate::chat::{AskKind, Event, Shape};
use crate::config::KeysConfig;
use crate::keymap::chord::{Chord, Mods};
use crate::keymap::listen;
use crate::keymap::table::row_of;
use crate::testkit::steps::send;
use crate::workspace::*;
use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, PlatformInput, TestAppContext};

/// A key as the system sends it, the first time or while the hand stays on it.
fn key_down(keys: &str, held: bool) -> PlatformInput {
    let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
    PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: held, prefer_character_input: false })
}

/// The first press of a key: the hand is on it still, and the release comes later.
fn down(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    settle(cx, scene);
    send(cx, scene.handle, vec![key_down(keys, false)]);
    cx.run_until_parked();
}

/// The same key as the system sends it while the hand stays on it: a press that says it is held.
fn repeat(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    settle(cx, scene);
    send(cx, scene.handle, vec![key_down(keys, true)]);
    cx.run_until_parked();
}

/// The key is let go of.
fn up(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
    send(cx, scene.handle, vec![PlatformInput::KeyUp(KeyUpEvent { keystroke })]);
    cx.run_until_parked();
}

/// The window has been sent a repeat of a key already, as in any session: a window that was never sent one is not taken for a hand that holds a key.
fn the_system_repeats_keys(cx: &mut TestAppContext, scene: &Scene) {
    repeat(cx, scene, "f19");
    up(cx, scene, "f19");
}

/// What the panes of the window were given so far: the words in the field of the Thread (pane 101) and what each pane was asked to send to its program. A press that was only explained leaves it as it was.
struct Given {
    words: String,
    terminal: Vec<Vec<u8>>,
    thread: Vec<Vec<u8>>,
}

fn given(cx: &mut TestAppContext, scene: &Scene) -> Given {
    Given { words: draft_of(cx, scene, 101), terminal: sent_to(cx, scene, 100), thread: sent_to(cx, scene, 101) }
}

/// Nothing reached anyone since `before`: the agent was told nothing (a permission was neither answered nor refused), no word was written in the field of the Thread, and neither the Terminal
/// nor the program of the Thread was asked to send a byte. The agent's side is read since the last `forget_told`.
fn assert_nothing_given(cx: &mut TestAppContext, scene: &Scene, before: &Given, what: &str) {
    let told = crate::chat_ui::ChatView::said_so();
    assert!(told.is_empty(), "{what}: the agent was told something: {told:?}");
    let now = given(cx, scene);
    assert_eq!(now.words, before.words, "{what}: the field of the Thread was written");
    assert_eq!(now.terminal, before.terminal, "{what}: the Terminal was asked to send something");
    assert_eq!(now.thread, before.thread, "{what}: the program of the Thread was asked to send something");
}

/// Whether the agent was told, since the last `forget_told`, an answer to the question that is numbered `ask`.
fn answered(ask: u64) -> bool {
    crate::chat_ui::ChatView::said_so().iter().any(|input| matches!(input, crate::chat::Input::Answer { ask: number, .. } if *number == ask))
}

fn terminal_view(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Entity<crate::view::TerminalView> {
    cx.update(|cx| scene.ws.read(cx).panes[&pane].view.clone())
}

fn in_copy_mode(cx: &mut TestAppContext, view: &Entity<crate::view::TerminalView>) -> bool {
    cx.update(|cx| view.read(cx).in_copy_mode())
}

fn toggle_copy_mode(cx: &mut TestAppContext, scene: &Scene, view: &Entity<crate::view::TerminalView>) {
    cx.update(|cx| view.update(cx, |view, cx| view.toggle_copy_mode(cx)));
    settle(cx, scene);
}

/// Where the keyboard is in the Thread of `pane`: on the card that asks, and in the field of the message.
fn keyboard_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> (bool, bool) {
    cx.update_window(scene.handle, |_, window, cx| {
        let chat = scene.ws.read(cx).panes[&pane].chat.clone().expect("the pane is a Thread");
        let (card, _, field) = chat.read(cx).keyboard_place(window);
        (card, field)
    })
    .expect("the window is open")
}

/// The keyboard is given to the field of the message of the Thread of `pane`, where it is when a person writes.
fn into_the_field(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    cx.update_window(scene.handle, |_, window, cx| {
        let field = scene.ws.read(cx).panes[&pane].chat.clone().expect("the pane is a Thread").read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .expect("the window is open");
    settle(cx, scene);
}

/// The program of the Thread of `pane` says `said`, as the pane's pump tells a conversation: the events are applied as one batch, and the batch ends with the one notice that every batch ends with. That
/// notice is what makes the Thread take up what stands on it, and above all a card that asks and who has the keyboard as it comes up (`ask_sync`). Events told one by one with no such notice (`hears`) leave a
/// Thread that has not looked yet: its card is drawn from nothing, has no room for the keyboard, and a press of Tab is no press for it, which is no state that a window is ever in.
fn the_agent_says(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, said: &[Event]) {
    let frames: Vec<String> = said.iter().map(|event| serde_json::to_string(event).expect("an event is JSON")).collect();
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears_batch(frames, cx));
    });
    cx.run_until_parked();
    settle(cx, scene);
}

/// The agent of the Thread of `pane` asks leave to run a command, as it is told in the window: the Thread was at work, and the question comes.
fn the_agent_asks_leave(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    let said = [
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::ToolBegan { id: "call-1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "cargo test".into(),
            details: Vec::new(),
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: Shape::default(),
        },
    ];
    the_agent_says(cx, scene, pane, &said);
}

#[gpui_kit::test]
fn a_key_that_is_held_down_after_it_was_explained_is_explained_once_and_nothing_runs_for_its_repeats(cx: &mut TestAppContext) {
    // A repeat is told from a press by how soon it follows the last one, on the clock that motion reads: it is held, so that a window that draws slowly does not turn the one into the other.
    let _clock = crate::widgets::step_clock_in_test();
    let scene = scene_with(cx, &default_keys());
    the_system_repeats_keys(cx, &scene);

    // A key of a command: the hand stays on it, and the command is not run by any of the repeats.
    ask(cx, &scene);
    down(cx, &scene, "f9");
    assert!(!waiting(cx, &scene), "the first press is the one that was explained");
    assert!(line(cx, &scene).is_some(), "and it is said");
    for _ in 0..3 {
        repeat(cx, &scene, "f9");
    }
    assert_eq!(scene.reached.get(), 0, "the command was not run by the repeats of a key that was explained");
    up(cx, &scene, "f9");
    down(cx, &scene, "f9");
    assert_eq!(scene.reached.get(), 1, "a press of its own, after the hand let go, goes where it goes");
    up(cx, &scene, "f9");

    // A key that goes to the program of a Terminal: the program is sent nothing until the hand presses again.
    let before = sent_to(cx, &scene, 100).concat();
    ask(cx, &scene);
    down(cx, &scene, "ctrl-a");
    for _ in 0..3 {
        repeat(cx, &scene, "ctrl-a");
    }
    assert_eq!(sent_to(cx, &scene, 100).concat(), before, "the program was given nothing for the key that was explained, nor for its repeats");
    up(cx, &scene, "ctrl-a");
    down(cx, &scene, "ctrl-a");
    let after = sent_to(cx, &scene, 100).concat();
    assert_eq!(&after[before.len()..], [1u8], "a press of its own is the program's, as it was before: {after:?}");
}

#[gpui_kit::test]
fn the_repeats_of_a_key_of_a_key_mode_that_was_explained_do_not_run_the_modes_command_and_a_press_of_a_hand_after_them_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let table: toml::Table = toml::from_str("[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\nq = \"key-mode-leave\"\n").expect("a file that is TOML");
    let keys = KeysConfig { modes: crate::config::key_modes::KeyModes::read(table.get("key_mode")), ..KeysConfig::default() };
    let scene = scene_with(cx, &keys);
    assert!(cx.update(|cx| listen::enter_mode(scene.handle, "panes", cx)), "the file defines the mode");
    cx.run_until_parked();
    the_system_repeats_keys(cx, &scene);

    // The key that leaves the mode is explained and held: the mode stays on through every repeat of it.
    ask(cx, &scene);
    down(cx, &scene, "q");
    assert_eq!(listen::active_mode(scene.handle).as_deref(), Some("panes"), "the mode's command was not run for the explanation");
    for _ in 0..3 {
        repeat(cx, &scene, "q");
    }
    assert_eq!(listen::active_mode(scene.handle).as_deref(), Some("panes"), "nor for the repeats of the key that was explained");

    // The hand lets go and presses again: that is a press of its own, and the mode hears it as it always did.
    up(cx, &scene, "q");
    down(cx, &scene, "q");
    assert_eq!(listen::active_mode(scene.handle), None, "a key that leaves the mode, pressed by a hand, leaves it");
}

#[gpui_kit::test]
fn copy_mode_takes_every_key_and_the_line_says_so_with_a_latin_and_with_a_russian_keyboard_and_the_program_is_given_none(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    let view = terminal_view(cx, &scene, 100);
    let latin = Keystroke { modifiers: Modifiers::default(), key: "j".into(), key_char: Some("j".into()) };
    let cyrillic = russian("j", Mods::NONE);
    let (latin_glyphs, cyrillic_glyphs) = (Chord::parse("j").expect("a chord").glyphs(), Chord::new(Mods::NONE, "\u{43e}").glyphs());
    assert!(cyrillic.key.is_ascii() && cyrillic.key_char.as_deref().is_some_and(|typed| !typed.is_ascii()), "the key of a bare press on a Russian keyboard is Latin and the letter it types is not: {cyrillic:?}");

    // At rest the letter is the program's, and the line says so.
    ask(cx, &scene);
    press_as(cx, &scene, latin.clone());
    let latin_at_rest = line(cx, &scene).expect("a line");
    ask(cx, &scene);
    press_as(cx, &scene, cyrillic.clone());
    let cyrillic_at_rest = line(cx, &scene).expect("a line");

    toggle_copy_mode(cx, &scene, &view);
    assert!(in_copy_mode(cx, &view), "the pane is in copy mode");
    ask(cx, &scene);
    press_as(cx, &scene, latin.clone());
    let latin_in_mode = line(cx, &scene).expect("a line");
    ask(cx, &scene);
    press_as(cx, &scene, cyrillic.clone());
    let cyrillic_in_mode = line(cx, &scene).expect("a line");
    assert_ne!(latin_in_mode, latin_at_rest, "the pane is in another state: the line says whose the key is now");
    assert_ne!(cyrillic_in_mode, cyrillic_at_rest, "and so it does for the letter of a Russian keyboard");
    assert!(latin_in_mode.contains(&latin_glyphs) && cyrillic_in_mode.contains(&cyrillic_glyphs), "each line names the key as it arrived: {latin_in_mode} {cyrillic_in_mode}");
    assert_eq!(
        latin_in_mode.replace(&latin_glyphs, "*"),
        cyrillic_in_mode.replace(&cyrillic_glyphs, "*"),
        "the two keys are copy mode's alike: the lines differ by the name of the key and by nothing else"
    );
    assert!(in_copy_mode(cx, &view), "a key that is explained does not leave the mode or move in it");
    assert!(sent_to(cx, &scene, 100).is_empty(), "the program was given nothing for the explanation");

    // The press after it is what the line said: copy mode has it and the program is given nothing, for either keyboard.
    press_as(cx, &scene, latin.clone());
    press_as(cx, &scene, cyrillic.clone());
    assert!(in_copy_mode(cx, &view), "the mode is on still");
    assert!(sent_to(cx, &scene, 100).is_empty(), "the program was given none of the keys of copy mode: {:?}", sent_to(cx, &scene, 100));

    // The mode ends, and the same press is the program's again.
    toggle_copy_mode(cx, &scene, &view);
    assert!(!in_copy_mode(cx, &view));
    press_as(cx, &scene, latin);
    assert_eq!(sent_to(cx, &scene, 100).concat(), b"j".to_vec(), "as the line at rest said: the program is given the letter");
}

#[gpui_kit::test]
fn option_with_a_letter_is_said_as_alt_for_the_program_or_as_the_text_of_the_layout_as_the_pane_has_it_and_the_program_is_given_that(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    let view = terminal_view(cx, &scene, 100);
    let option = Modifiers { alt: true, ..Modifiers::default() };
    let as_alt = Keystroke { modifiers: option, key: "b".into(), key_char: None };
    let as_text = Keystroke { modifiers: option, key: "b".into(), key_char: Some("\u{222b}".into()) };

    // Option is Alt: the program is given an Escape before the key.
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.option_as_meta = true;
            view.option_key = crate::config::OptionKey::Alt;
        })
    });
    ask(cx, &scene);
    press_as(cx, &scene, as_alt.clone());
    let alt_line = line(cx, &scene).expect("a line");
    assert!(sent_to(cx, &scene, 100).is_empty(), "the program was given nothing for the explanation");
    press_as(cx, &scene, as_alt);
    assert_eq!(sent_to(cx, &scene, 100).concat(), b"\x1bb".to_vec(), "the press after it reaches the program as Alt, which is what the line was for");

    // Option is not Alt: the pane types the character that the keyboard makes of the key, and the program is given that.
    cx.update(|cx| view.update(cx, |view, _| view.option_as_meta = false));
    let before = sent_to(cx, &scene, 100).concat();
    ask(cx, &scene);
    press_as(cx, &scene, as_text.clone());
    let text_line = line(cx, &scene).expect("a line");
    assert_ne!(text_line, alt_line, "the pane has Option another way now, and the line says so");
    assert_eq!(sent_to(cx, &scene, 100).concat(), before, "the program was given nothing for the explanation");
    press_as(cx, &scene, as_text);
    let after = sent_to(cx, &scene, 100).concat();
    assert_eq!(&after[before.len()..], "\u{222b}".as_bytes(), "the press after it gives the program the character, as the line said: {after:?}");
}

#[gpui_kit::test]
fn tab_is_said_to_bring_the_keyboard_to_the_card_that_asks_and_moves_nothing_for_the_answer(cx: &mut TestAppContext) {
    crate::chat_ui::ChatView::forget_told();
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    // What Tab is while nothing asks: no command of the pane's has it.
    ask(cx, &scene);
    press(cx, &scene, "tab");
    let nothing_asks = line(cx, &scene).expect("a line");

    the_agent_asks_leave(cx, &scene, 101);
    into_the_field(cx, &scene, 101);
    assert_eq!(keyboard_of(cx, &scene, 101), (false, true), "the keyboard is in the field of the message, and the card that asks does not have it");
    crate::chat_ui::ChatView::forget_told();
    let before = given(cx, &scene);
    ask(cx, &scene);
    press(cx, &scene, "tab");
    let a_permission_waits = line(cx, &scene).expect("a line");
    assert_ne!(a_permission_waits, nothing_asks, "a permission that waits changes what Tab is: the line says so");
    assert_eq!(keyboard_of(cx, &scene, 101), (false, true), "the keyboard did not move for the explanation");
    assert_nothing_given(cx, &scene, &before, "the Tab that was explained");

    // The press after it is what the line said: the keyboard goes to the card, and the Tab is no answer of the permission and no word of the field.
    press(cx, &scene, "tab");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "the keyboard is on the card that asks");
    assert_nothing_given(cx, &scene, &before, "the Tab that brought the keyboard to the card");
}

#[gpui_kit::test]
fn a_key_of_the_card_that_has_the_keyboard_is_said_to_be_the_cards_and_answers_nothing_until_the_press_after_it(cx: &mut TestAppContext) {
    crate::chat_ui::ChatView::forget_told();
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    the_agent_asks_leave(cx, &scene, 101);
    // What Return says where the keyboard is in the field of the message while the card asks, which is what the card's line is told from. The wait is on as the hand takes the keyboard
    // there from the card that came up: where the keyboard is inside the pane is no end of the wait.
    ask(cx, &scene);
    into_the_field(cx, &scene, 101);
    assert!(waiting(cx, &scene), "the keyboard moved inside the pane: the wait goes on");
    assert_eq!(keyboard_of(cx, &scene, 101), (false, true), "the keyboard is in the field of the message");
    crate::chat_ui::ChatView::forget_told();
    let before = given(cx, &scene);
    press(cx, &scene, "enter");
    let in_the_field = line(cx, &scene).expect("a line");
    assert!(!waiting(cx, &scene), "the press ended the wait");
    assert_nothing_given(cx, &scene, &before, "the Return that was explained in the field");

    // The keyboard is brought to the card the way a hand does it, and has been used there.
    press(cx, &scene, "tab");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "the card has the keyboard");

    crate::chat_ui::ChatView::forget_told();
    ask(cx, &scene);
    press(cx, &scene, "enter");
    let in_the_card = line(cx, &scene).expect("a line");
    assert_ne!(in_the_card, in_the_field, "Return is not the message field's while the card has the keyboard: the line does not say it is");
    assert_nothing_given(cx, &scene, &before, "the Return that was explained on the card");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "and the keyboard is on the card still");

    // The press after it is what the line said of Return: the card answers the question that asks, as it would have without the explanation, and no other pane is given the key.
    press(cx, &scene, "enter");
    assert!(answered(1), "the press after it answered the permission, as it would have without the explanation");
    assert_eq!(sent_to(cx, &scene, 100), before.terminal, "the Terminal beside was given nothing");
    assert_eq!(draft_of(cx, &scene, 101), before.words, "and the Return was written in no field");
}

#[gpui_kit::test]
fn a_card_that_comes_up_while_the_wait_is_on_does_not_end_it_and_the_line_follows_where_the_keyboard_is(cx: &mut TestAppContext) {
    crate::chat_ui::ChatView::forget_told();
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    ask(cx, &scene);
    the_agent_asks_leave(cx, &scene, 101);
    assert!(waiting(cx, &scene), "the pane has the keyboard still, with the card or with the field: the wait goes on");

    // A field with nothing in it gives the keyboard to a card that comes up: the press is explained for where the keyboard is, and the permission is answered by nobody.
    let in_the_card = keyboard_of(cx, &scene, 101).0;
    crate::chat_ui::ChatView::forget_told();
    let before = given(cx, &scene);
    press(cx, &scene, "enter");
    let said = line(cx, &scene).expect("a line");
    assert!(!waiting(cx, &scene), "the press ended the wait");
    assert_nothing_given(cx, &scene, &before, "the Return that was explained as the card came up");

    // The keyboard was used in no key of the card: the Return after it answers nothing and is no word of the field (a Return that was meant for the field, pressed as the card came up, never lets a command run).
    press(cx, &scene, "enter");
    assert_nothing_given(cx, &scene, &before, "the Return after it, with no key of the card used before");

    // What the same press says where the keyboard is in the field, with the same card asking: the line is the field's, and it is another where the card had the keyboard.
    into_the_field(cx, &scene, 101);
    ask(cx, &scene);
    press(cx, &scene, "enter");
    let in_the_field = line(cx, &scene).expect("a line");
    assert_eq!(said != in_the_field, in_the_card, "the line says the card's when the card has the keyboard and the field's when the field has it");
    assert_nothing_given(cx, &scene, &before, "the Return that was explained in the field");
}

#[gpui_kit::test]
fn a_permission_that_comes_after_the_explanation_is_not_answered_by_the_return_that_follows_it(cx: &mut TestAppContext) {
    crate::chat_ui::ChatView::forget_told();
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    the_agent_asks_leave(cx, &scene, 101);
    into_the_field(cx, &scene, 101);
    // The keyboard is on the card and has been used there: a Return would answer the permission that asks.
    press(cx, &scene, "tab");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "the card has the keyboard");
    crate::chat_ui::ChatView::forget_told();
    let before = given(cx, &scene);
    ask(cx, &scene);
    press(cx, &scene, "enter");
    assert!(line(cx, &scene).is_some(), "the press is said");
    assert_nothing_given(cx, &scene, &before, "the Return that was explained");

    // Before the next press the question that asked is answered by someone else and the agent asks leave for another command: a card that nobody has used, which the keyboard is on all the same.
    the_agent_says(
        cx,
        &scene,
        101,
        &[
            Event::Answered { id: 1, label: Some("Allow once".into()), ok: true },
            Event::ToolBegan { id: "call-2".into(), title: "cargo build".into(), kind: "execute".into(), parent: None, agent: None, args: None },
            Event::Ask {
                id: 2,
                what: AskKind::Permission,
                title: "cargo build".into(),
                details: Vec::new(),
                offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
                shape: Shape::default(),
            },
        ],
    );
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "the keyboard is on the card that asks now");
    crate::chat_ui::ChatView::forget_told();
    let before = given(cx, &scene);
    press(cx, &scene, "enter");
    assert_nothing_given(cx, &scene, &before, "the Return after the explanation, over a question that was not there when it was explained");

    // A key of the new card is what answers it, and the answer is the new question's.
    press(cx, &scene, "tab");
    press(cx, &scene, "enter");
    assert!(answered(2), "the question that asks now is answered once the keyboard was used in its card");
    assert!(!answered(1), "and the one before it is not answered again");
}

#[gpui_kit::test]
fn escape_ends_the_wait_over_a_card_that_has_the_keyboard_without_refusing_it_and_the_next_escape_does(cx: &mut TestAppContext) {
    crate::chat_ui::ChatView::forget_told();
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    the_agent_asks_leave(cx, &scene, 101);
    into_the_field(cx, &scene, 101);
    press(cx, &scene, "tab");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "the card has the keyboard");

    // Escape is the key that lets go of the card's question, and the key that ends the wait: the wait has it, and the card is not given it.
    let before = given(cx, &scene);
    crate::chat_ui::ChatView::forget_told();
    ask(cx, &scene);
    assert!(waiting(cx, &scene), "the window waits for a press");
    press(cx, &scene, "escape");
    assert!(!waiting(cx, &scene), "Esc ends the wait");
    assert_nothing_given(cx, &scene, &before, "the Esc that ended the wait");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "and the keyboard is on the card still");

    // The Esc after it goes where it goes: the question is let go of, and a permission is refused.
    press(cx, &scene, "escape");
    assert!(answered(1), "the next Esc refused the permission, as it would have without the wait");
}

#[gpui_kit::test]
fn a_cyrillic_letter_is_said_to_be_the_message_fields_while_the_card_has_the_keyboard_and_is_typed_there_by_the_next_press_only(cx: &mut TestAppContext) {
    crate::chat_ui::ChatView::forget_told();
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    the_agent_asks_leave(cx, &scene, 101);
    into_the_field(cx, &scene, 101);
    let letter = russian("k", Mods::NONE);
    assert!(letter.key.is_ascii() && letter.key_char.as_deref().is_some_and(|typed| !typed.is_ascii()), "the key of a bare press is Latin and the letter it types Cyrillic: {letter:?}");

    // The keyboard is in the field of the message while a card asks: the letter is said, and typed nowhere.
    let before = given(cx, &scene);
    crate::chat_ui::ChatView::forget_told();
    ask(cx, &scene);
    press_as(cx, &scene, letter.clone());
    let in_the_field = line(cx, &scene).expect("a line");
    assert!(in_the_field.contains(&Chord::new(Mods::NONE, "л").glyphs()), "the line names the letter that was typed, and not the Latin key of its place: {in_the_field}");
    assert_nothing_given(cx, &scene, &before, "the letter that was explained in the field");

    // The keyboard is on the card: a permission has buttons and no row for a letter, so the letter begins a message there as it does in the field, and the line says the same.
    press(cx, &scene, "tab");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "the card has the keyboard");
    crate::chat_ui::ChatView::forget_told();
    ask(cx, &scene);
    press_as(cx, &scene, letter.clone());
    let on_the_card = line(cx, &scene).expect("a line");
    assert_eq!(on_the_card, in_the_field, "a letter is the message's wherever the keyboard is, while the card has no row for it");
    assert_nothing_given(cx, &scene, &before, "the letter that was explained on the card");
    assert_eq!(keyboard_of(cx, &scene, 101), (true, false), "and the keyboard is on the card still");

    // The press after it is what the line said: the card lets the keyboard go to the field with the letter, and the permission is answered by nobody.
    press_as(cx, &scene, letter);
    assert_eq!(draft_of(cx, &scene, 101), "л", "the next press of it is typed in the field of the Thread, as the line said");
    assert_eq!(keyboard_of(cx, &scene, 101), (false, true), "and the keyboard went there with it");
    assert!(crate::chat_ui::ChatView::said_so().is_empty(), "no answer was given by it");
    assert_eq!(sent_to(cx, &scene, 100), before.terminal, "and the Terminal beside was given nothing");
}

#[gpui_kit::test]
fn option_with_a_letter_is_typed_by_a_thread_that_has_no_model_to_switch_to_and_the_line_does_not_name_the_command(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    // The keyboard makes a character of Option and P (as on the layouts that type one); the Thread has no model to step to, so its command leaves the press to the field.
    let typed = Keystroke { modifiers: Modifiers { alt: true, ..Modifiers::default() }, key: "p".into(), key_char: Some("\u{3c0}".into()) };
    ask(cx, &scene);
    press_as(cx, &scene, typed.clone());
    let said = line(cx, &scene).expect("a line");
    let command = row_of("thread-next-model").expect("a command of the table").title();
    assert!(!said.contains(command), "the Thread has nothing to switch to: the key is not that command's here: {said}");
    assert!(draft_of(cx, &scene, 101).is_empty(), "the explained press was typed nowhere");
    press_as(cx, &scene, typed);
    assert_eq!(draft_of(cx, &scene, 101), "\u{3c0}", "the press after it is typed in the field of the Thread, as the line said");
}
