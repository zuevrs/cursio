//! An Option-click at a prompt (`alt_click_moves_cursor`, b3631), in a window of GPUI's test platform: the click sends as many Left or Right arrows as there are characters between the
//! cursor and the cell, in the form the program asked for; it sends nothing where the setting is off, where more than Option is held, where the program is not a shell or has a screen of
//! its own or takes the mouse, where the pane looks into its history, for a drag, or for a cell that is on another line. The panes are stand-ins whose sessions are closed: what a pane was
//! asked to send is read from its `Terminal`. No shell, no agent and no pty is used.
use super::path_link_window_tests::Pane;
use super::*;
use alacritty_terminal::grid::Scroll;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{InputEvent as _, Modifiers, TestAppContext};

const LEFT: &[u8] = b"\x1b[D";
const RIGHT: &[u8] = b"\x1b[C";

fn option() -> Modifiers {
    Modifiers { alt: true, ..Modifiers::none() }
}

/// A pane that has `text` on its screen, the cursor after it.
fn prompt(cx: &mut TestAppContext, id: u32, text: &str) -> Pane {
    let pane = Pane::open(cx, id);
    pane.show(cx, text);
    pane
}

/// A press and its release on a cell, as a mouse makes them, with these keys held.
fn click(cx: &mut TestAppContext, pane: &Pane, row: usize, column: usize, modifiers: Modifiers) {
    let at = pane.centre(cx, row, column);
    cx.update_window(pane.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers, click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at, modifiers, click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the pane was asked to send since it opened.
fn sent(cx: &mut TestAppContext, pane: &Pane) -> Vec<Vec<u8>> {
    cx.update(|cx| pane.terminal.read(cx).written_bytes())
}

fn arrows(key: &[u8], count: usize) -> Vec<Vec<u8>> {
    vec![key.repeat(count)]
}

#[gpui_kit::test]
fn an_option_click_left_of_the_cursor_sends_that_many_left_arrows_in_one_piece(cx: &mut TestAppContext) {
    let pane = prompt(cx, 41, "$ echo hello");
    click(cx, &pane, 0, 7, option());
    assert_eq!(sent(cx, &pane), arrows(LEFT, 5), "the cursor is after the `o` (column 12) and the click is on the `h` (column 7)");
}

#[gpui_kit::test]
fn an_option_click_right_of_the_cursor_sends_right_arrows_and_never_past_the_end_of_the_text(cx: &mut TestAppContext) {
    // The cursor goes back over `llo`, to column 9.
    let pane = prompt(cx, 42, "$ echo hello\x1b[3D");
    click(cx, &pane, 0, 11, option());
    assert_eq!(sent(cx, &pane), arrows(RIGHT, 2));
    click(cx, &pane, 0, 30, option());
    assert_eq!(sent(cx, &pane), [arrows(RIGHT, 2), arrows(RIGHT, 3)].concat(), "a click in the blank cells after the text goes to the end of the text and no further");
}

#[gpui_kit::test]
fn a_click_on_the_cursor_or_on_another_line_sends_nothing(cx: &mut TestAppContext) {
    let pane = prompt(cx, 43, "output of a command\r\n$ echo hello");
    click(cx, &pane, 1, 12, option());
    click(cx, &pane, 0, 3, option());
    assert_eq!(sent(cx, &pane), Vec::<Vec<u8>>::new(), "the cursor's own cell, and a line that is the output of the command before");
}

#[gpui_kit::test]
fn a_program_that_asked_for_the_cursor_keys_of_an_application_is_sent_the_form_it_asked_for(cx: &mut TestAppContext) {
    let pane = prompt(cx, 44, "\x1b[?1h$ echo hello");
    click(cx, &pane, 0, 9, option());
    assert_eq!(sent(cx, &pane), arrows(b"\x1bOD", 3));
}

#[gpui_kit::test]
fn the_setting_off_and_any_other_key_held_with_option_send_nothing(cx: &mut TestAppContext) {
    let pane = prompt(cx, 45, "$ echo hello");
    for modifiers in [
        Modifiers::none(),
        Modifiers { alt: true, shift: true, ..Modifiers::none() },
        Modifiers { alt: true, control: true, ..Modifiers::none() },
        Modifiers { alt: true, platform: true, ..Modifiers::none() },
    ] {
        click(cx, &pane, 0, 7, modifiers);
    }
    assert_eq!(sent(cx, &pane), Vec::<Vec<u8>>::new(), "a plain click is a selection's, and Shift, Control and Command are gestures of their own");
    cx.update(|cx| pane.view.update(cx, |view, _| view.alt_click_moves_cursor = false));
    click(cx, &pane, 0, 7, option());
    assert_eq!(sent(cx, &pane), Vec::<Vec<u8>>::new(), "the setting is off");
    cx.update(|cx| pane.view.update(cx, |view, _| view.alt_click_moves_cursor = true));
    click(cx, &pane, 0, 7, option());
    assert_eq!(sent(cx, &pane), arrows(LEFT, 5), "and on it moves");
}

#[gpui_kit::test]
fn a_program_that_is_not_a_shell_or_has_a_screen_of_its_own_or_takes_the_mouse_is_sent_no_arrows(cx: &mut TestAppContext) {
    let folder = crate::testkit::scratch::fresh("alt-click-program");
    let pane = prompt(cx, 46, "$ echo hello");
    pane.runs(cx, &folder, Some("vim"));
    click(cx, &pane, 0, 7, option());
    assert_eq!(sent(cx, &pane), Vec::<Vec<u8>>::new(), "a program that is not a shell has its own idea of an arrow");
    pane.runs(cx, &folder, Some("zsh"));
    click(cx, &pane, 0, 7, option());
    assert_eq!(sent(cx, &pane), arrows(LEFT, 5), "a shell is one");
    // A full-screen program draws its own screen: the alternate screen is not a prompt.
    let other = prompt(cx, 47, "\x1b[?1049h$ echo hello");
    click(cx, &other, 0, 7, option());
    assert_eq!(sent(cx, &other), Vec::<Vec<u8>>::new());
    // A program that takes the mouse is told of the click, as it always was, and no arrow is made of it.
    let mouse = prompt(cx, 48, "\x1b[?1000h\x1b[?1006h$ echo hello");
    click(cx, &mouse, 0, 7, option());
    let told = sent(cx, &mouse);
    assert!(!told.is_empty() && told.iter().all(|bytes| bytes.starts_with(b"\x1b[<")), "the program is told of the mouse and of nothing else: {told:?}");
}

#[gpui_kit::test]
fn a_pane_that_looks_into_its_history_sends_nothing(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 49);
    let lines: String = (0..60).map(|n| format!("line {n}\r\n")).collect();
    pane.show(cx, &format!("{lines}$ echo hello"));
    cx.update(|cx| pane.terminal.update(cx, |terminal, _| terminal.term.lock().scroll_display(Scroll::Delta(3))));
    pane.draw(cx);
    click(cx, &pane, 5, 3, option());
    assert_eq!(sent(cx, &pane), Vec::<Vec<u8>>::new(), "the rows on show are not the live ones, and the cursor is not under them");
}

#[gpui_kit::test]
fn a_drag_with_option_held_selects_a_block_and_sends_nothing(cx: &mut TestAppContext) {
    let pane = prompt(cx, 50, "$ echo hello\r\n$ echo world");
    let (from, to) = (pane.centre(cx, 0, 7), pane.centre(cx, 1, 3));
    cx.update_window(pane.handle, |_, window, cx| {
        let modifiers = option();
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: from, modifiers, click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: to, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: to, modifiers, click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(sent(cx, &pane), Vec::<Vec<u8>>::new(), "the pointer left the cell it pressed: that is a selection, not a click");
    assert!(cx.update(|cx| pane.terminal.read(cx).selection_rows().is_some()), "and the block is selected as it always was");
}
