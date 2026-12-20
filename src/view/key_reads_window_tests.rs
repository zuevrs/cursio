//! What a pane says it does with a press by itself (`key_reads.rs`, which `Explain a shortcut` asks) against what the same press then does, in each state that changes it: the keys that scroll the history on
//! the screen of a shell and not on the screen of a program, copy mode, which takes every key, the list that Tab opened, the line that Tab asks the shell about, Option held with a letter, which is Alt
//! for the program or the layout's own character, a pane that shows an earlier time, which takes every key, and text that an input method composes, which takes every key but a chord of Control or
//! Command. The answer is asked first and the press is made after it, in the same window of GPUI's test platform, so that the two are one fact. Nothing is started: what the program was sent is read from
//! the pane's own record of what it was asked to write. The keys that are the pane's on a PC only (Control-C, Control-V, AltGr) are in `windows_pane_keys_tests`, and the order itself is `key_reads/keeps.rs`.

use super::wheel_window_tests::Pane;
use super::*;
use crate::keymap::explain::{Place, Reads, Where};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

fn stroke(words: &str) -> gpui_kit::Keystroke {
    crate::testkit::keys::parse(words).expect("a keystroke")
}

/// What the pane says it does by itself with the press `keys`, as it stands: what the explanation asks.
fn reads(pane: &Pane, cx: &mut TestAppContext, keys: &str) -> Option<Reads> {
    let keys = stroke(keys);
    cx.update(|cx| pane.view.read(cx).reads_by_itself(&keys, cx))
}

/// The press is made, as the window hands it to the pane that has the keyboard: the key first and, where nothing took it, the text that the system gives it.
fn press(pane: &Pane, cx: &mut TestAppContext, keys: &str) {
    let keystroke = stroke(keys);
    cx.update_window(pane.handle, |_, window, cx| {
        let focus = pane.view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_keystroke(keystroke, cx);
    })
    .expect("the window is open");
    pane.draw(cx);
}

/// What the program was asked to be sent since the pane was made, one entry for each call.
fn sent(pane: &Pane, cx: &mut TestAppContext) -> Vec<Vec<u8>> {
    cx.update(|cx| pane.terminal.read(cx).written_bytes())
}

/// What the program prints.
fn print(pane: &Pane, cx: &mut TestAppContext, text: &str) {
    cx.update(|cx| {
        pane.terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), text.as_bytes());
        })
    });
}

fn toggle_copy_mode(pane: &Pane, cx: &mut TestAppContext) {
    cx.update(|cx| pane.view.update(cx, |view, cx| view.toggle_copy_mode(cx)));
    pane.draw(cx);
}

fn in_copy_mode(pane: &Pane, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| pane.view.read(cx).in_copy_mode())
}

/// Which word of the list that Tab opened is chosen; none where no list is open.
fn picked(pane: &Pane, cx: &mut TestAppContext) -> Option<usize> {
    cx.update(|cx| pane.view.read(cx).offer.as_ref().map(Choices::picked))
}

/// The pane stands back in time, as a bar that has heard how far the tape goes and has been pulled to the middle of its track leaves it (`replay_bar_window_tests`, `replay_tests`).
fn stand_back(pane: &Pane, cx: &mut TestAppContext) {
    let now = std::time::Instant::now();
    let mut replay = crate::replay::Replay::new(1);
    let _ = replay.told(crate::replay::Told { reach_ms: Some(600_000), ..Default::default() }, &crate::theme::Theme::new(crate::theme::Appearance::Dark).term, now);
    let _ = replay.drag_to(0.5, now);
    assert!(replay.back(), "the bar is pulled back");
    cx.update(|cx| pane.view.update(cx, |view, _| view.replay = Some(replay)));
}

/// The input method marks `text` as what it is composing in the pane, as it does while a word is made up (`composition_window_tests`).
fn compose(pane: &Pane, cx: &mut TestAppContext, text: &str) {
    cx.update_window(pane.handle, |_, window, cx| pane.view.update(cx, |view, cx| view.compose_input(text, None, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn composing(pane: &Pane, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| pane.view.read(cx).composing().map(str::to_string))
}

#[gpui_kit::test]
fn the_scroll_keys_are_the_panes_on_the_screen_of_a_shell_and_the_programs_on_a_screen_of_its_own(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1401);
    for keys in ["shift-pageup", "shift-pagedown", "shift-home", "shift-end", "cmd-home", "cmd-end"] {
        let said = reads(&pane, cx, keys);
        assert!(matches!(said, Some(Reads::Command(_, Place::Terminal))), "{keys} scrolls the history of the pane: {said:?}");
    }
    press(&pane, cx, "shift-pageup");
    assert!(pane.up(cx) > 0, "the press scrolled the history, as the answer said");
    press(&pane, cx, "cmd-end");
    assert_eq!(pane.up(cx), 0, "and the other brought it to the newest line");
    assert!(sent(&pane, cx).is_empty(), "the program was given none of them");

    // The program has a screen of its own: the same keys are its, and the pane scrolls nothing.
    print(&pane, cx, "\x1b[?1049h");
    assert_eq!(reads(&pane, cx, "shift-pageup"), None, "the program has the screen: the key goes to it");
    press(&pane, cx, "shift-pageup");
    assert!(!sent(&pane, cx).is_empty(), "the program was given the key");
    assert_eq!(pane.up(cx), 0, "and the pane scrolled nothing");
}

#[gpui_kit::test]
fn copy_mode_takes_every_key_and_the_program_is_given_none_of_them(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1402);
    print(&pane, cx, "hello world\r\nsecond line\r\n");
    assert_eq!(reads(&pane, cx, "j"), None, "at rest the letter goes to the program");
    toggle_copy_mode(&pane, cx);
    assert!(in_copy_mode(&pane, cx), "the pane is in copy mode");
    // A letter of a Russian keyboard is the key of its Latin place with the letter beside it: copy mode has it too.
    for keys in ["j", "k", "x", "tab", "ctrl-c", "alt-b", "shift-pageup", "j->\u{43e}"] {
        assert_eq!(reads(&pane, cx, keys), Some(Reads::GivenTo(Where::CopyMode)), "{keys} is copy mode's");
    }
    for keys in ["j", "k", "j->\u{43e}"] {
        press(&pane, cx, keys);
    }
    assert!(in_copy_mode(&pane, cx), "the mode is on still");
    for keys in ["tab", "alt-b", "x"] {
        press(&pane, cx, keys);
    }
    assert!(sent(&pane, cx).is_empty(), "the program was given none of the keys: {:?}", sent(&pane, cx));

    toggle_copy_mode(&pane, cx);
    assert!(!in_copy_mode(&pane, cx), "the mode is off");
    assert_eq!(reads(&pane, cx, "j"), None, "and the letter is the program's again");
    press(&pane, cx, "j->j");
    assert_eq!(sent(&pane, cx).concat(), b"j".to_vec(), "as the answer said: it reaches the program");
}

#[gpui_kit::test]
fn option_with_a_letter_is_alt_for_the_program_where_option_is_alt_and_the_layouts_text_where_it_is_not(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1403);
    cx.update(|cx| {
        pane.view.update(cx, |view, _| {
            view.option_as_meta = true;
            view.option_key = crate::config::OptionKey::Alt;
        })
    });
    assert_eq!(reads(&pane, cx, "alt-b"), Some(Reads::GivenTo(Where::AltKey)), "Option is Alt in this pane");
    press(&pane, cx, "alt-b");
    assert_eq!(sent(&pane, cx).concat(), b"\x1bb".to_vec(), "the program was given an Escape before the key");

    cx.update(|cx| pane.view.update(cx, |view, _| view.option_as_meta = false));
    let typed = "alt-b->\u{222b}";
    assert_eq!(reads(&pane, cx, typed), Some(Reads::GivenTo(Where::OptionText)), "Option types the character of the layout in this pane");
    let before = sent(&pane, cx).concat();
    press(&pane, cx, typed);
    let after = sent(&pane, cx).concat();
    assert_eq!(&after[before.len()..], "\u{222b}".as_bytes(), "the program was given the character: {after:?}");
}

#[gpui_kit::test]
fn the_list_that_tab_opened_takes_the_keys_that_move_in_it_and_the_program_is_given_none_of_them(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1404);
    let list = Choices::new(vec![Candidate::new("status", "show the state"), Candidate::new("stash", "put changes aside")], "s");
    cx.update(|cx| pane.view.update(cx, |view, _| view.offer = Some(list)));
    for keys in ["down", "up", "tab", "shift-tab", "ctrl-n", "ctrl-p", "pagedown", "pageup", "enter"] {
        let said = reads(&pane, cx, keys);
        assert!(matches!(said, Some(Reads::Command(_, Place::Terminal))), "{keys} is the list's: {said:?}");
    }
    // What the shell has as always: the letters it is typed and the keys that edit the line. The list follows them.
    for keys in ["a->a", "left", "backspace", "ctrl-a"] {
        assert_eq!(reads(&pane, cx, keys), None, "{keys} goes to the shell");
    }
    assert_eq!(picked(&pane, cx), Some(0));
    press(&pane, cx, "down");
    assert_eq!(picked(&pane, cx), Some(1), "the press moved in the list, as the answer said");
    assert!(sent(&pane, cx).is_empty(), "and the program was given nothing");
    press(&pane, cx, "enter");
    assert_eq!(picked(&pane, cx), None, "Return took a word and the list is done");
    assert!(!sent(&pane, cx).concat().contains(&b'\r'), "and the shell was not given the Return of the key: it was given the word: {:?}", sent(&pane, cx));
}

#[gpui_kit::test]
fn tab_at_the_prompt_of_a_shell_that_can_be_asked_is_the_panes_and_nothing_else_is_ever_asked(cx: &mut TestAppContext) {
    // The pane asks the shell that it runs for what a line can be completed with: that is a shell this Mac has, and the answer is what a test never asks of it.
    if !crate::complete::available_for(history::Kind::Zsh) {
        return;
    }
    let pane = Pane::open(cx, 1405);
    print(&pane, cx, "% git s");
    let at = cx.update(|cx| pane.terminal.read(cx).term.lock().grid().cursor.point);
    cx.update(|cx| {
        pane.terminal.update(cx, |terminal, _| {
            terminal.process = Some("zsh".into());
            terminal.cwd = Some(std::env::temp_dir());
        });
        pane.view.update(cx, |view, _| {
            view.tab_menu = true;
            view.typing = Typing::From(GridPoint::new(at.line, Column(2)));
        })
    });
    assert_eq!(reads(&pane, cx, "tab"), Some(Reads::GivenTo(Where::Completion)), "a line is typed at the prompt of a zsh that can be asked");
    assert_eq!(reads(&pane, cx, "shift-tab"), None, "only the plain Tab is the question");
    // Where the line was not typed, or the pane has not the switch on, or the program has the screen, or the shell is one that is not asked, Tab is the program's.
    cx.update(|cx| pane.view.update(cx, |view, _| view.typing = Typing::Fresh));
    assert_eq!(reads(&pane, cx, "tab"), None, "nothing was typed after the prompt");
    cx.update(|cx| pane.view.update(cx, |view, _| view.typing = Typing::From(GridPoint::new(at.line, Column(2)))));
    cx.update(|cx| pane.terminal.update(cx, |terminal, _| terminal.process = Some("bash".into())));
    assert_eq!(reads(&pane, cx, "tab"), None, "bash is not asked");
    cx.update(|cx| pane.terminal.update(cx, |terminal, _| terminal.process = Some("zsh".into())));
    cx.update(|cx| pane.view.update(cx, |view, _| view.tab_menu = false));
    assert_eq!(reads(&pane, cx, "tab"), None, "the switch is off");
    cx.update(|cx| pane.view.update(cx, |view, _| view.tab_menu = true));
    print(&pane, cx, "\x1b[?1049h");
    assert_eq!(reads(&pane, cx, "tab"), None, "a program has the screen");
}

#[gpui_kit::test]
fn a_pane_that_shows_an_earlier_time_takes_every_key_and_the_program_is_given_none_of_them(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1406);
    assert_eq!(reads(&pane, cx, "j->j"), None, "at Now the letter goes to the program");
    stand_back(&pane, cx);
    // A letter of a Russian keyboard is the key of its Latin place with the letter beside it: the pane has it as well. So has it every other key, Escape included, which brings it to Now.
    let keys = ["j->j", "j->\u{43e}", "enter", "right", "tab", "ctrl-d", "alt-b", "shift-pageup", "cmd-end", "escape"];
    for keys in keys {
        assert_eq!(reads(&pane, cx, keys), Some(Reads::GivenTo(Where::Replay)), "{keys}: typing is off");
    }
    for keys in ["j->j", "j->\u{43e}", "enter", "tab", "ctrl-d", "alt-b", "shift-pageup"] {
        press(&pane, cx, keys);
    }
    assert!(sent(&pane, cx).is_empty(), "the program was given none of the keys, as the answer said: {:?}", sent(&pane, cx));
    assert_eq!(pane.up(cx), 0, "and the pane scrolled nothing");

    cx.update(|cx| pane.view.update(cx, |view, _| view.replay.as_mut().expect("a bar").go_now()));
    assert_eq!(reads(&pane, cx, "j->j"), None, "at Now again the letter is the program's");
    press(&pane, cx, "j->j");
    assert_eq!(sent(&pane, cx).concat(), b"j".to_vec(), "as the answer said: it reaches the program");
}

#[gpui_kit::test]
fn text_that_an_input_method_composes_takes_every_key_but_a_chord_of_control_or_command_and_the_program_is_given_none(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1407);
    assert_eq!(reads(&pane, cx, "enter"), None, "at rest the key goes to the program");
    compose(&pane, cx, "\u{43a}\u{43e}");
    assert_eq!(composing(&pane, cx).as_deref(), Some("\u{43a}\u{43e}"), "the method composes Russian letters");
    for keys in ["j->\u{43e}", "j->j", "enter", "left", "tab", "alt-b", "shift-pageup", "right"] {
        assert_eq!(reads(&pane, cx, keys), Some(Reads::GivenTo(Where::Composing)), "{keys}: the method has it");
    }
    // A chord with Control or Command is not part of a composition: it is what it is at rest (no selection, no agent, no suggestion: the program's).
    for keys in ["ctrl-d", "ctrl-a", "ctrl-c", "ctrl-right", "cmd-j"] {
        assert_ne!(reads(&pane, cx, keys), Some(Reads::GivenTo(Where::Composing)), "{keys}");
    }
    for keys in ["j->\u{43e}", "enter", "left", "tab", "alt-b", "shift-pageup"] {
        press(&pane, cx, keys);
    }
    assert!(sent(&pane, cx).is_empty(), "the program was given none of the keys, as the answer said: {:?}", sent(&pane, cx));
    assert_eq!(composing(&pane, cx).as_deref(), Some("\u{43a}\u{43e}"), "and the letters are composed still");

    // Escape ends the composition, and the keys are the program's again.
    press(&pane, cx, "escape");
    assert_eq!(composing(&pane, cx), None, "Escape ended the composition");
    assert!(sent(&pane, cx).is_empty(), "and was not sent");
    assert_eq!(reads(&pane, cx, "enter"), None, "at rest again");
}
