//! `Explain a shortcut` against where the press really goes, with the presses of a Russian keyboard and with the keyboard moving between a Terminal pane and a Thread of one window (GPUI's test platform: stand-in
//! panes, the app's own keys bound as the app binds them). A press is made as the Mac hands it over for that layout (`parse_keystroke`: the key of every press is read from the Command row, so it is the Latin letter of its
//! place, and the letter that was typed rides beside it as `key_char` only while no Control, Option or Command is held). Nothing is started and no command of the table is run for the answer: what a press really
//! reaches is read from what the panes were given (the bytes a Terminal was asked to send, the words of a Thread's field), from the state of a Thread, and from the test's own actions, which stand where the commands stand.
//! What the keymap says of a press, in which order and on which keyboard, is `app/key_explain_tests.rs`; the ends of the wait are `explain_key_window_tests.rs`.

use super::explain_key_window_tests::{Scene, ask, line, palette_is_open, press, scene_with, settle, waiting};
use crate::config::KeysConfig;
use crate::keymap::chord::{Chord, Mods};
use crate::keymap::explain::{Said, Where};
use crate::keymap::layout::POSITIONS;
use crate::keymap::layout_fixtures_tests::{RUSSIAN, nine};
use crate::keymap::listen;
use crate::keymap::table::row_of;
use crate::workspace::*;
use gpui_kit::{Keystroke, Modifiers, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

gpui_kit::actions!(explain_key_recipient_tests, [ProbedDeep, ProbedWide]);

/// The press of the key of the Latin `place` on a Russian keyboard, as the Mac hands it to GPUI.
pub(super) fn russian(place: &str, held: Mods) -> Keystroke {
    let layout = nine().into_iter().find(|(name, _)| *name == "Russian").expect("the nine layouts have a Russian one").1;
    let at = POSITIONS.iter().position(|(_, legend)| *legend == place).expect("a key of the main block");
    let arrived = layout.delivered(at, held);
    let typed = (!held.cmd && !held.ctrl && !held.alt).then(|| RUSSIAN[at].1[usize::from(held.shift)].to_string());
    Keystroke {
        modifiers: Modifiers { control: arrived.mods.ctrl, alt: arrived.mods.alt, shift: arrived.mods.shift, platform: arrived.mods.cmd, function: false },
        key: arrived.key,
        key_char: typed,
    }
}

/// A press that is made by hand, as the keyboard makes it, through the window's own input path.
pub(super) fn press_as(cx: &mut TestAppContext, scene: &Scene, keystroke: Keystroke) {
    settle(cx, scene);
    cx.dispatch_keystroke(scene.handle, keystroke);
    cx.run_until_parked();
    settle(cx, scene);
}

/// What an agent that is ready says of a conversation: a question and its answer, so that the Thread has rows and a field.
fn a_thread() -> [crate::chat::Event; 6] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: "/w/101".into(), ready: true, session: Some("explain-recipient".into()) },
        crate::chat::Event::Takes { image: true },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window of two panes with the keyboard in the first: the pane 100 is a Terminal and the pane 101 a Thread.
pub(super) fn scene_of_a_terminal_and_a_thread(cx: &mut TestAppContext, keys: &KeysConfig) -> Scene {
    let scene = scene_with(cx, keys);
    let events = a_thread();
    cx.update(|cx| {
        let terminal = scene.ws.read(cx).panes[&101].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
    settle(cx, &scene);
    // The window forms the Thread over a pane that tells a conversation; where it has not by now, it is formed by hand as the other tests of the window do.
    cx.update_window(scene.handle, |_, window, cx| {
        scene.ws.update(cx, |ws, cx| {
            if ws.panes[&101].chat.is_none() {
                let terminal = ws.panes[&101].terminal.clone();
                let theme = ws.theme;
                let chat = cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx));
                ws.panes.get_mut(&101).expect("the pane is open").chat = Some(chat);
                cx.notify();
            }
        });
    })
    .expect("the window is open");
    settle(cx, &scene);
    assert!(cx.update(|cx| scene.ws.read(cx).panes[&101].shows_chat()), "the pane that was told what an agent says is a Thread");
    give_the_keyboard_to(cx, &scene, 100);
    scene
}

/// The keyboard goes to `pane`, as a press on it takes it there.
pub(super) fn give_the_keyboard_to(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.focus_pane(pane, window, cx))).expect("the window is open");
    settle(cx, scene);
}

/// What the Terminal pane `pane` was asked to send, one entry for each time.
pub(super) fn sent_to(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| scene.ws.read(cx).panes[&pane].terminal.read(cx).written_bytes())
}

/// The words in the field of the Thread `pane`.
pub(super) fn draft_of(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> String {
    cx.update(|cx| scene.ws.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

/// How many notices the window keeps in its list.
fn kept(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.ws.read_with(cx, |ws, _| ws.notices_list.list.len())
}

fn find_is_open(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> bool {
    cx.update(|cx| scene.ws.read(cx).panes[&pane].chat.as_ref().is_some_and(|chat| chat.read(cx).find_is_open()))
}

pub(super) fn default_keys() -> KeysConfig {
    KeysConfig::default()
}

#[gpui_kit::test]
fn a_cyrillic_letter_is_said_to_be_the_panes_in_a_terminal_and_in_a_thread_in_turn_and_is_typed_by_the_next_press_only(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    let letter = russian("k", Mods::NONE);
    assert!(letter.key.is_ascii() && letter.key_char.as_deref().is_some_and(|typed| !typed.is_ascii()), "the key of a bare press is Latin and the letter it types Cyrillic: {letter:?}");

    // The keyboard is in the Terminal: the letter is said, and nobody is given it.
    assert!(sent_to(cx, &scene, 100).is_empty());
    ask(cx, &scene);
    press_as(cx, &scene, letter.clone());
    assert!(!waiting(cx, &scene), "one press ends the wait");
    let in_terminal = line(cx, &scene).expect("the window says what the press comes to");
    assert!(in_terminal.contains(&Chord::new(Mods::NONE, "л").glyphs()), "the line names the letter that was typed, and not the Latin key of its place: {in_terminal}");
    assert!(sent_to(cx, &scene, 100).is_empty(), "the shell was sent nothing for the explained press");
    assert!(draft_of(cx, &scene, 101).is_empty(), "and the field of the Thread was written nothing");
    // The next press is the pane's: the letter reaches the program as the text that it is.
    press_as(cx, &scene, letter.clone());
    assert_eq!(sent_to(cx, &scene, 100).concat(), chars_as_bytes("л"), "the next press of it goes where it goes: the Terminal is sent the letter");

    // The keyboard is in the Thread: the same press is said to be the field's.
    give_the_keyboard_to(cx, &scene, 101);
    ask(cx, &scene);
    press_as(cx, &scene, letter.clone());
    let in_thread = line(cx, &scene).expect("a line");
    assert_ne!(in_thread, in_terminal, "the recipient is another: the line says so");
    assert_eq!(sent_to(cx, &scene, 100).concat(), chars_as_bytes("л"), "nothing more was sent to the Terminal");
    assert!(draft_of(cx, &scene, 101).is_empty(), "the explained press was typed nowhere");
    press_as(cx, &scene, letter);
    assert_eq!(draft_of(cx, &scene, 101), "л", "the next press of it is typed in the field of the Thread, as the line said");
}

pub(super) fn chars_as_bytes(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

#[gpui_kit::test]
fn a_chord_on_a_russian_keyboard_is_said_as_the_press_of_a_latin_one_that_it_arrives_as_and_is_run_by_nobody(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    let under_command = Mods { cmd: true, ..Mods::NONE };
    for pane in [100, 101] {
        give_the_keyboard_to(cx, &scene, pane);
        ask(cx, &scene);
        press_as(cx, &scene, russian("k", under_command));
        let cyrillic = line(cx, &scene).expect("a line");
        ask(cx, &scene);
        press(cx, &scene, "cmd-k");
        let latin = line(cx, &scene).expect("a line");
        assert_eq!(cyrillic, latin, "Command with the key of the letter that is `к` is the press that Command with `k` is, in pane {pane}");
    }

    // A command that shows itself: the palette. The press is said and the palette is not open; the same press, pressed again, opens it.
    give_the_keyboard_to(cx, &scene, 100);
    let with_shift = Mods { cmd: true, shift: true, ..Mods::NONE };
    ask(cx, &scene);
    press_as(cx, &scene, russian("p", with_shift));
    assert!(!palette_is_open(cx, &scene), "the press is explained and not run");
    let said = line(cx, &scene).expect("a line");
    assert!(said.contains(row_of("command-palette").expect("a command of the table").title()), "the command that the press runs is named: {said}");
    press_as(cx, &scene, russian("p", with_shift));
    assert!(palette_is_open(cx, &scene), "and what the line named is what the next press does");
}

#[gpui_kit::test]
fn two_commands_on_one_chord_are_said_in_the_order_the_press_reaches_them_and_the_press_takes_that_order_then_the_keys_are_put_right(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    let (deep, wide, pass_on) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
    let (saw_deep, saw_wide, passes) = (deep.clone(), wide.clone(), pass_on.clone());
    cx.update(|cx| {
        cx.bind_keys([gpui_kit::KeyBinding::new("ctrl-alt-k", ProbedWide, None), gpui_kit::KeyBinding::new("ctrl-alt-k", ProbedDeep, Some("Terminal"))]);
        cx.on_action(move |_: &ProbedDeep, cx| {
            saw_deep.set(saw_deep.get() + 1);
            if passes.get() {
                cx.propagate();
            }
        });
        cx.on_action(move |_: &ProbedWide, _| saw_wide.set(saw_wide.get() + 1));
    });
    let chord = Mods { ctrl: true, alt: true, ..Mods::NONE };
    let at = |said: &str, name: &str| said.find(name).unwrap_or_else(|| panic!("{name} is said: {said}"));

    // In the Terminal the deeper place has the chord first, and the one behind it gets it only if it is passed on.
    ask(cx, &scene);
    press_as(cx, &scene, russian("k", chord));
    let said = line(cx, &scene).expect("a line");
    assert!(at(&said, "Probed deep") < at(&said, "Probed wide"), "the deeper place is first: {said}");
    assert_eq!((deep.get(), wide.get()), (0, 0), "nothing ran for the explanation");
    press_as(cx, &scene, russian("k", chord));
    assert_eq!((deep.get(), wide.get()), (1, 0), "the press went to the one the line said first, and it kept it");
    pass_on.set(true);
    press_as(cx, &scene, russian("k", chord));
    assert_eq!((deep.get(), wide.get()), (2, 1), "and a press that is passed on reaches the one behind it, as the line said");

    // In the Thread the place of the first is not under the keyboard: the line has only the other.
    give_the_keyboard_to(cx, &scene, 101);
    ask(cx, &scene);
    press_as(cx, &scene, russian("k", chord));
    let said = line(cx, &scene).expect("a line");
    assert!(said.contains("Probed wide") && !said.contains("Probed deep"), "the keyboard moved, and so did the answer: {said}");
    assert_eq!((deep.get(), wide.get()), (2, 1));

    // The keys are put right (the chord is bound again as the app binds it): the two are gone, the line says no command has it, and nothing runs for it.
    cx.update(|cx| crate::app::rebind_keys(cx, &default_keys()));
    ask(cx, &scene);
    press_as(cx, &scene, russian("k", chord));
    let said = line(cx, &scene).expect("a line");
    assert!(!said.contains("Probed"), "no command has the chord now: {said}");
    assert_eq!((deep.get(), wide.get()), (2, 1));
}

#[gpui_kit::test]
fn the_keyboard_that_moves_to_another_pane_during_the_wait_ends_it_and_the_next_cyrillic_letter_is_typed_there(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    ask(cx, &scene);
    give_the_keyboard_to(cx, &scene, 101);
    press_as(cx, &scene, russian("k", Mods::NONE));
    assert!(!waiting(cx, &scene), "the wait was for the pane that had the keyboard");
    assert_eq!(draft_of(cx, &scene, 101), "л", "the letter was not taken: it went to the pane that has the keyboard now");
    assert!(sent_to(cx, &scene, 100).is_empty(), "and the pane that had it was sent nothing");

    // The same after a wait that was left to run out, and after Escape: the next letter is the pane's.
    ask(cx, &scene);
    cx.executor().advance_clock(std::time::Duration::from_secs(14));
    cx.run_until_parked();
    assert!(!waiting(cx, &scene), "the wait is over");
    press_as(cx, &scene, russian("k", Mods::NONE));
    assert_eq!(draft_of(cx, &scene, 101), "лл");
    ask(cx, &scene);
    press(cx, &scene, "escape");
    press_as(cx, &scene, russian("k", Mods::NONE));
    assert_eq!(draft_of(cx, &scene, 101), "ллл", "Escape ended the wait and is not what the letter after it is");
}

#[gpui_kit::test]
fn what_the_press_came_to_is_for_the_moment_and_is_not_kept_in_the_notices_of_the_window(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    let before = kept(cx, &scene);
    // A typed letter is the person's words: the line that names it is shown at the foot and written down nowhere, and neither is the line that asks for the press.
    ask(cx, &scene);
    assert_eq!(kept(cx, &scene), before, "the line that asks for a press is no notice");
    press_as(cx, &scene, russian("k", Mods::NONE));
    assert!(line(cx, &scene).is_some(), "the line is up");
    assert_eq!(kept(cx, &scene), before, "and the answer, which names the letter that was typed, is kept nowhere");
    ask(cx, &scene);
    press_as(cx, &scene, russian("p", Mods { cmd: true, shift: true, ..Mods::NONE }));
    assert_eq!(kept(cx, &scene), before, "no answer is");
}

#[gpui_kit::test]
fn a_key_that_a_thread_reads_by_itself_is_not_said_to_go_to_its_field_and_is_not_run_for_the_answer(cx: &mut TestAppContext) {
    let scene = scene_of_a_terminal_and_a_thread(cx, &default_keys());
    give_the_keyboard_to(cx, &scene, 101);
    // What the line would be if the key were the field's: the words for a key of text, with the key's own name.
    let for_text = |key: &str| {
        Said { received: Chord::parse(key).expect("a chord").glyphs(), holders: Vec::new(), starts: None, goes_to: Some(Where::Thread), cost: None }.words()
    };
    ask(cx, &scene);
    press(cx, &scene, "f3");
    let said = line(cx, &scene).expect("a line");
    assert_ne!(said, for_text("f3"), "F3 is read by the Thread and the field gets nothing of it: {said}");
    assert!(!find_is_open(cx, &scene, 101), "the Thread did nothing for the explanation");
    press(cx, &scene, "f3");
    assert!(find_is_open(cx, &scene, 101), "and the next press of it is read by the Thread, which opens its find");
}

#[gpui_kit::test]
fn a_key_of_a_key_mode_that_is_on_is_said_to_be_the_modes_and_a_cyrillic_letter_too_and_the_pane_is_given_nothing(cx: &mut TestAppContext) {
    let table: toml::Table = toml::from_str("[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\nq = \"key-mode-leave\"\n").expect("a file that is TOML");
    let keys = KeysConfig { modes: crate::config::key_modes::KeyModes::read(table.get("key_mode")), ..KeysConfig::default() };
    let scene = scene_of_a_terminal_and_a_thread(cx, &keys);
    assert!(cx.update(|cx| listen::enter_mode(scene.handle, "panes", cx)), "the file defines the mode");
    cx.run_until_parked();

    // `р` is the key of `h` on a Russian keyboard: the mode has it, so the Terminal is not given the letter, and the line says whose key it is.
    ask(cx, &scene);
    press_as(cx, &scene, russian("h", Mods::NONE));
    let said = line(cx, &scene).expect("a line");
    assert!(said.contains("panes"), "the line names the key mode that has the key: {said}");
    assert_eq!(scene.ws.read_with(cx, |ws, _| ws.tabs[0].focused), 100, "the mode's command was not run for the answer");

    // The next press of `й`, the key of `q`, is the mode's: the mode is left and the Terminal is sent nothing.
    assert_eq!(listen::active_mode(scene.handle).as_deref(), Some("panes"));
    press_as(cx, &scene, russian("q", Mods::NONE));
    assert_eq!(listen::active_mode(scene.handle), None, "the key was the mode's, as the line said of its neighbour");
    assert!(sent_to(cx, &scene, 100).is_empty(), "the letter of a key that a mode has is not typed");
}
