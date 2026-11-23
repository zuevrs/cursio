//! Copy mode of a pane as a window does it (`copy_mode`, `view/copy_mode_pane.rs`): the action that begins it and ends it, the keys that the pane takes while it is on and the
//! program never hears, how it ends (a copy, Escape, a press of the pointer, a paste, a screen that left the library's mode by itself) and the badge that says it is on. What each
//! key does to the cursor is in `copy_mode::tests`, on a screen with no window; this is what the view does around it.
use super::ground_window_tests::Pane;
use super::*;
use crate::copy_mode::badge::NAME;
use crate::copy_mode::Note;
use gpui_kit::{Action as _, InputEvent as _, Keystroke, Modifiers, MouseButton, MouseDownEvent, PlatformInput, TestAppContext, point, px};

/// A key as the window hands it to the pane. Whether the pane took it: a press that nobody took goes on to the text.
fn press(pane: &Pane, cx: &mut TestAppContext, key: &str, modifiers: Modifiers, key_char: Option<&str>) -> bool {
    let event = KeyDownEvent {
        keystroke: Keystroke { modifiers, key: key.to_string(), key_char: key_char.map(str::to_string) },
        is_held: false,
        prefer_character_input: false,
    };
    cx.update_window(pane.handle, |_, window, cx| {
        let focus = pane.view.read(cx).focus.clone();
        window.focus(&focus, cx);
        !window.dispatch_event(PlatformInput::KeyDown(event), cx).propagate
    })
    .expect("the window is open")
}

/// Plain keys, one character each as a hand types them: a capital letter is the small letter with Shift, any other sign is the sign itself.
fn typed(pane: &Pane, cx: &mut TestAppContext, text: &str) {
    for letter in text.chars() {
        let name = letter.to_string();
        if letter.is_ascii_uppercase() {
            let shift = Modifiers { shift: true, ..Modifiers::none() };
            assert!(press(pane, cx, &letter.to_ascii_lowercase().to_string(), shift, Some(&name)), "{letter} is taken");
        } else {
            assert!(press(pane, cx, &name, Modifiers::none(), Some(&name)), "{letter} is taken");
        }
    }
    pane.draw(cx);
}

/// A plain key as the system hands it to the window (`Window::dispatch_keystroke`): the pane gets the press first and, when it takes none, the character goes to its text input,
/// as the system's own text does. That is how a letter reaches the program.
fn type_through(pane: &Pane, cx: &mut TestAppContext, letter: &str) {
    cx.update_window(pane.handle, |_, window, cx| {
        let focus = pane.view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_keystroke(Keystroke { modifiers: Modifiers::none(), key: letter.to_string(), key_char: Some(letter.to_string()) }, cx);
    })
    .expect("the window is open");
}

/// The key of copy mode, or the palette's line: the action, to the pane that has the keyboard.
fn toggle(pane: &Pane, cx: &mut TestAppContext) {
    cx.update_window(pane.handle, |_, window, cx| {
        let focus = pane.view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_action(EnterCopyMode.boxed_clone(), cx);
    })
    .expect("the window is open");
    pane.draw(cx);
}

fn in_mode(pane: &Pane, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| pane.view.read(cx).in_copy_mode())
}

/// Whether the screen is in the library's vi mode, which is what the cursor and the selection of copy mode are made of.
fn screen_in_vi(pane: &Pane, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| pane.terminal.read(cx).term.lock().mode().contains(TermMode::VI))
}

/// Where the cursor of copy mode is: the line of the grid (negative in the history) and the column.
fn cursor_at(pane: &Pane, cx: &mut TestAppContext) -> (i32, usize) {
    cx.update(|cx| {
        let point = pane.terminal.read(cx).term.lock().vi_mode_cursor.point;
        (point.line.0, point.column.0)
    })
}

/// What the program was sent since the pane was made.
fn sent(pane: &Pane, cx: &mut TestAppContext) -> Vec<Vec<u8>> {
    cx.update(|cx| pane.terminal.read(cx).written_bytes())
}

fn offset(pane: &Pane, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| pane.terminal.read(cx).term.lock().grid().display_offset())
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

fn selected(pane: &Pane, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| pane.terminal.read(cx).term.lock().selection.is_some())
}

/// What a program that counts prints: more rows than a screen holds, so that there is a history to go over.
fn counting(to: usize) -> String {
    (1..=to).map(|n| format!("row {n}\r\n")).collect()
}

#[gpui_kit::test]
fn the_action_takes_a_pane_into_copy_mode_and_the_same_action_takes_it_out(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 131, false);
    pane.print(cx, "hello world\r\nsecond line\r\n");
    pane.draw(cx);
    assert!(!in_mode(&pane, cx) && !screen_in_vi(&pane, cx), "a pane is not in the mode until it is asked");
    assert!(crate::probe::drawn_of(NAME).is_none(), "and has no badge");

    toggle(&pane, cx);
    assert!(in_mode(&pane, cx) && screen_in_vi(&pane, cx), "the action begins it, on the screen's own mode");
    assert!(crate::probe::drawn_of(NAME).is_some(), "the badge says so");

    toggle(&pane, cx);
    assert!(!in_mode(&pane, cx) && !screen_in_vi(&pane, cx), "the same action ends it");
    assert!(crate::probe::drawn_of(NAME).is_none(), "and takes the badge away");
}

#[gpui_kit::test]
fn the_keys_of_the_mode_move_the_cursor_and_the_program_hears_none_of_them(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 132, false);
    pane.print(cx, "hello world\r\nsecond line\r\n");
    pane.draw(cx);
    toggle(&pane, cx);
    let start = cursor_at(&pane, cx);
    typed(&pane, cx, "kk");
    let up = cursor_at(&pane, cx);
    assert_eq!(up.0, start.0 - 2, "two rows up: {start:?} to {up:?}");
    typed(&pane, cx, "$");
    assert!(cursor_at(&pane, cx).1 > up.1, "the end of the line is to the right");
    // A key that is nothing in the mode is taken all the same, and it is not the program's either: not as a key, and not as the text that the system hands on.
    assert!(press(&pane, cx, "z", Modifiers::none(), Some("z")));
    type_through(&pane, cx, "z");
    type_through(&pane, cx, "h");
    assert!(press(&pane, cx, "u", Modifiers { control: true, ..Modifiers::none() }, None));
    assert!(sent(&pane, cx).is_empty(), "nothing was sent to the program: {:?}", sent(&pane, cx));
    assert!(in_mode(&pane, cx), "the mode goes on");

    // Out of it, the pane is the program's again.
    toggle(&pane, cx);
    type_through(&pane, cx, "a");
    assert_eq!(sent(&pane, cx), vec![b"a".to_vec()], "the key is the program's");
}

#[gpui_kit::test]
fn a_selection_made_by_keys_is_copied_and_stays_in_sight_when_the_mode_ends(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 133, false);
    pane.print(cx, "hello world\r\nsecond line\r\n");
    pane.draw(cx);
    toggle(&pane, cx);
    // Up to the first line, to its start, and a selection to the end of its first word.
    typed(&pane, cx, "kk0ve");
    assert!(selected(&pane, cx), "v begins a selection");
    typed(&pane, cx, "y");
    assert_eq!(clipboard(cx).as_deref(), Some("hello"), "y copied what was selected");
    assert!(!in_mode(&pane, cx) && !screen_in_vi(&pane, cx), "and the mode is over");
    assert!(selected(&pane, cx), "the cells that were copied are still selected, so that they are seen to be");
    assert!(sent(&pane, cx).is_empty(), "no key went to the program");
}

#[gpui_kit::test]
fn a_copy_of_blanks_leaves_the_mode_on_and_says_so(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 134, false);
    pane.print(cx, "hello\r\n");
    pane.draw(cx);
    toggle(&pane, cx);
    // The cursor is on the blank row under the text: one cell of it is selected, and nothing is in it.
    typed(&pane, cx, "vy");
    assert!(in_mode(&pane, cx), "there was nothing to copy, so the mode is not over");
    let note = cx.update(|cx| {
        let view = pane.view.read(cx);
        let terminal = pane.terminal.read(cx);
        let term = terminal.term.lock();
        view.copy_mode.as_ref().expect("the mode").status(&term).note
    });
    assert_eq!(note, Some(Note::NothingToCopy));
}

#[gpui_kit::test]
fn escape_gives_the_mode_up_and_the_pane_goes_back_to_where_it_was_scrolled(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 135, false);
    pane.print(cx, &counting(200));
    pane.draw(cx);
    cx.update(|cx| pane.terminal.read(cx).scroll(Scroll::Delta(15)));
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 15);

    toggle(&pane, cx);
    // To the start of the history, far from where the pane was, and a selection begun there.
    typed(&pane, cx, "ggv");
    assert!(offset(&pane, cx) > 15, "the mode went over the history: {}", offset(&pane, cx));
    // The first Escape lets the selection go, the second gives the mode up.
    assert!(press(&pane, cx, "escape", Modifiers::none(), None));
    assert!(in_mode(&pane, cx) && !selected(&pane, cx));
    assert!(press(&pane, cx, "escape", Modifiers::none(), None));
    pane.draw(cx);
    assert!(!in_mode(&pane, cx) && !screen_in_vi(&pane, cx));
    assert_eq!(offset(&pane, cx), 15, "the pane is where it was");
    assert!(sent(&pane, cx).is_empty(), "Escape was the mode's, not the program's");
}

#[gpui_kit::test]
fn a_press_of_the_pointer_ends_the_mode_where_the_view_is(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 136, false);
    pane.print(cx, &counting(200));
    pane.draw(cx);
    toggle(&pane, cx);
    typed(&pane, cx, "gg");
    let there = offset(&pane, cx);
    assert!(there > 0);
    let at = cx.update(|cx| {
        let bounds = pane.view.read(cx).geometry.bounds;
        point(bounds.origin.x + px(40.0), bounds.origin.y + px(30.0))
    });
    cx.update_window(pane.handle, |_, window, cx| {
        window.dispatch_event(
            MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
    })
    .expect("the window is open");
    pane.draw(cx);
    assert!(!in_mode(&pane, cx) && !screen_in_vi(&pane, cx), "the press ended it");
    assert_eq!(offset(&pane, cx), there, "and the pane stays where the person was looking");
}

#[gpui_kit::test]
fn a_paste_ends_the_mode_before_the_text_goes_to_the_program(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 137, false);
    pane.print(cx, &counting(200));
    pane.draw(cx);
    toggle(&pane, cx);
    typed(&pane, cx, "gg");
    cx.update(|cx| pane.view.update(cx, |view, cx| view.paste_string("abc", cx)));
    pane.draw(cx);
    assert!(!in_mode(&pane, cx) && !screen_in_vi(&pane, cx));
    assert_eq!(offset(&pane, cx), 0, "the paste took the pane to the live screen, as it always does");
}

#[gpui_kit::test]
fn a_screen_that_left_the_libraries_mode_by_itself_takes_copy_mode_with_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 138, false);
    pane.print(cx, "hello\r\n");
    pane.draw(cx);
    toggle(&pane, cx);
    // A reset that a program sends, or a screen made again under the pane, ends the library's mode without asking the view.
    cx.update(|cx| pane.terminal.read(cx).term.lock().toggle_vi_mode());
    pane.draw(cx);
    assert!(!in_mode(&pane, cx), "the next frame finds that the screen is out of it");
    type_through(&pane, cx, "j");
    assert_eq!(sent(&pane, cx), vec![b"j".to_vec()], "and the key is the program's again");
}

#[gpui_kit::test]
fn a_pane_that_was_left_in_the_libraries_mode_is_put_out_of_it_before_the_mode_begins(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 139, false);
    pane.print(cx, "hello\r\n");
    pane.draw(cx);
    cx.update(|cx| pane.terminal.read(cx).term.lock().toggle_vi_mode());
    assert!(screen_in_vi(&pane, cx) && !in_mode(&pane, cx), "the screen is in the mode and the view does not know it");
    toggle(&pane, cx);
    assert!(in_mode(&pane, cx) && screen_in_vi(&pane, cx), "the view begins its own mode on it, whole");
    toggle(&pane, cx);
    assert!(!in_mode(&pane, cx) && !screen_in_vi(&pane, cx));
}

#[gpui_kit::test]
fn a_frame_after_the_history_was_let_go_of_puts_the_cursor_on_the_oldest_line_that_is_kept(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 140, false);
    pane.print(cx, &counting(200));
    pane.draw(cx);
    toggle(&pane, cx);
    typed(&pane, cx, "gg");
    assert!(cursor_at(&pane, cx).0 < -50, "the cursor is far back: {:?}", cursor_at(&pane, cx));
    // A pane in a tab that nobody looks at lets go of most of its history (`Terminal::lighten`), and the person comes back to it.
    cx.update(|cx| {
        let config = alacritty_terminal::term::Config { scrolling_history: 10, ..Default::default() };
        pane.terminal.read(cx).term.lock().set_options(config);
    });
    pane.draw(cx);
    assert_eq!(cursor_at(&pane, cx).0, -10, "the frame found the cursor outside and brought it to the first line that is left");
    assert!(in_mode(&pane, cx) && screen_in_vi(&pane, cx), "and the mode goes on");
    typed(&pane, cx, "j");
    assert_eq!(cursor_at(&pane, cx).0, -9);
    assert!(sent(&pane, cx).is_empty());
}

#[gpui_kit::test]
fn a_program_that_opens_its_own_screen_under_the_cursor_does_not_end_the_mode(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 141, false);
    let (_, rows) = pane.size(cx);
    pane.print(cx, &counting(200));
    pane.draw(cx);
    toggle(&pane, cx);
    typed(&pane, cx, "gg");
    assert!(cursor_at(&pane, cx).0 < 0);
    // An editor or a pager opens the other screen, which has no history, while the person reads far back in the first.
    pane.print(cx, "\x1b[?1049h");
    pane.draw(cx);
    assert!((0..rows as i32).contains(&cursor_at(&pane, cx).0), "the cursor is on the screen that is shown: {:?}", cursor_at(&pane, cx));
    assert!(in_mode(&pane, cx), "the mode goes on");
    typed(&pane, cx, "jl");
    assert_eq!(cursor_at(&pane, cx), (1, 1));
    // The program is done and the first screen is back.
    pane.print(cx, "\x1b[?1049l");
    pane.draw(cx);
    typed(&pane, cx, "k");
    assert!(in_mode(&pane, cx));
    assert!(sent(&pane, cx).is_empty(), "no key went to the program");
}
