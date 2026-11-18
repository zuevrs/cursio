//! The words that are selected in a Thread, in the menu of its pane (his A998f: the right button on a Thread opens the menu of its pane as it does on a
//! Terminal; that the menu opens at all is pinned in `chat_ui/window_tests/thread_pane_menu.rs`). A Thread's selection is not the screen's. With words
//! selected in it the menu has Copy and Ask agent first, as a Terminal's has; a press on one of those lines lets go of the selection before the line is
//! chosen, and the line still works on the words that were selected when the menu opened; the key that asks takes the Thread's selection too; and Paste
//! puts the clipboard in the Thread's field, and not on the screen of the shell that stands under it. The window is GPUI's test platform, a press goes
//! through the real input path, no program runs and no agent is started.

use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{arrived, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ClipboardItem, MouseButton, TestAppContext};

/// What the answer of the first Thread says besides its first words, and what a test looks for in what was selected.
const ASKED_ABOUT: &str = "calls it twice";

/// What an agent says of a session that is ready. With `rows` a question and its answer too, so that the Thread has an answer to select, blank room under
/// it and a field; without, a Thread that has nothing yet and draws none of the names of an answer. The session and the folder are this file's own: what a
/// Thread has written is kept under them for the whole test process.
fn told(pane: PaneId, rows: bool) -> Vec<crate::chat::Event> {
    let mut told = vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/words-{pane}"), ready: true, session: Some(format!("words-{pane}")) },
    ];
    if rows {
        told.push(crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() });
        told.push(crate::chat::Event::Said { text: format!("src/main.rs {ASKED_ABOUT}."), fresh: true });
        told.push(crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// A window of 1500 by 700 with one tab of two panes side by side, the keyboard in the first, which is a Thread with an answer. The one beside it is a Thread
/// too that says nothing yet (so the names of an answer that the window draws are the first's) where `beside_is_thread`, or else a plain shell.
fn open_two(cx: &mut TestAppContext, first: PaneId, beside_is_thread: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PaneId, PaneId) {
    let beside = first + 1;
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[first, beside], "words", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for pane in [first, beside].into_iter().filter(|pane| beside_is_thread || *pane == first) {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&told(pane, pane == first), cx));
        });
    }
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    // A pane that became a Thread has its field to take the keyboard with now, and not the screen it was made with.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.focus_pane(first, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    (guard, handle, workspace, first, beside)
}

/// A button of the mouse goes down or up at a point of the window, by the real input path: the pointer comes there first, as a hand's does.
#[derive(Clone, Copy)]
enum Hand {
    Down(MouseButton),
    Up(MouseButton),
}

fn hand(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), what: Hand) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let moved = gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        let event = match what {
            Hand::Down(button) => gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
            Hand::Up(button) => gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        };
        window.dispatch_event(event, cx);
    })
    .expect("the window is open");
}

/// Frames are drawn, and what was asked of the window away from it comes back.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, count: usize) {
    for _ in 0..count {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    cx.run_until_parked();
}

/// The right button is pressed and let go at this point, and the frames that the release asks for are drawn.
fn right_click(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    hand(cx, handle, at, Hand::Down(MouseButton::Right));
    hand(cx, handle, at, Hand::Up(MouseButton::Right));
    frames(cx, handle, 2);
}

/// A press on the line of the open menu that goes by this key, as a hand makes it: the left button goes down, the window draws what the press asks of it
/// (a press anywhere in a window lets go of the words that were selected in it, and the next frame drops the bar that held them), and only then does it
/// come up on the line.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    let name = format!("pane-menu-{key}");
    arrived(cx, handle, "pane-menu-");
    let at = crate::probe::centre(&name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", spots(cx, handle, "pane-menu-").keys().collect::<Vec<_>>()));
    hand(cx, handle, at, Hand::Down(MouseButton::Left));
    frames(cx, handle, 2);
    hand(cx, handle, at, Hand::Up(MouseButton::Left));
    frames(cx, handle, 2);
}

/// A place on the first Thread's transcript between its last row and its field, where a press is a press on the Thread and on nothing that it draws.
fn blank_room(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (f32, f32) {
    let said = spots(cx, handle, "chat-said-").values().next().copied().expect("the answer is drawn");
    let field = spots(cx, handle, "chat-field").values().next().copied().expect("the field is drawn");
    let head = spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    assert!(said[1] + said[3] + 40.0 < field[1], "there is blank room under the last row: {said:?} {field:?}");
    (head[0] + head[2] / 2.0, (said[1] + said[3] + field[1]) / 2.0)
}

/// A drag across all of the answer of the Thread, and the frames that its release asks for. What the bar over the words holds comes back.
fn select_the_answer(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    let said = spots(cx, handle, "chat-said-").values().next().copied().expect("the answer is drawn");
    cx.update_window(handle, |_, window, cx| {
        window.drag(
            gpui_kit::point(gpui_kit::px(said[0] + 1.0), gpui_kit::px(said[1] + 2.0)),
            gpui_kit::point(gpui_kit::px(said[0] + said[2] - 2.0), gpui_kit::px(said[1] + said[3] - 2.0)),
            cx,
        );
    })
    .expect("the window is open");
    cx.run_until_parked();
    frames(cx, handle, 2);
    let words = held(cx, workspace, pane).expect("the bar over the selection holds the words that were selected");
    assert!(words.contains(ASKED_ABOUT), "the answer was selected: {words:?}");
    words
}

/// What the bar over the selection of the Thread in `pane` holds now.
fn held(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref().and_then(|chat| chat.read(cx).bar_words()))
}

/// What the open menu says, in the words of `describe`: the labels of its lines in order. None while no menu is open.
fn menu_says(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| workspace.read(cx).pane_menu.as_ref().map(|menu| menu.says.clone()))
}

fn close_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_menu(window, cx))).expect("the window is open");
    frames(cx, handle, 2);
}

/// What is written on the line of the Thread in `pane`.
fn line_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_else(|| "(no thread)".to_string()))
}

/// What the pane was asked to send to its program since the window opened, as text.
fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    let sent = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).written_bytes());
    String::from_utf8_lossy(&sent.concat()).into_owned()
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

const BEFORE: &str = "what was copied before";

#[gpui_kit::test]
fn words_selected_in_a_thread_put_copy_and_ask_agent_first_in_the_menu_of_its_right_button(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread, _beside) = open_two(cx, 301, true);
    let room = blank_room(cx, handle, thread);
    // Nothing is selected: the menu opens with Paste, and has no Copy and no Ask agent to offer.
    right_click(cx, handle, room);
    let says = menu_says(cx, &workspace).expect("the right button on the blank room of a Thread opens the menu of its pane");
    assert!(says.starts_with("Paste, "), "{says}");
    assert!(!says.contains("Copy") && !says.contains("Ask agent"), "nothing is selected, so nothing is to be copied or asked about: {says}");
    close_the_menu(cx, handle, &workspace);
    // The answer is selected: the first two lines are Copy and Ask agent, and the agent beside is who takes the words, so the second is not greyed.
    select_the_answer(cx, handle, &workspace, thread);
    right_click(cx, handle, room);
    let says = menu_says(cx, &workspace).expect("the menu opens again");
    assert!(says.starts_with("Copy, Ask agent, Paste, "), "the words selected in the Thread are what Copy and Ask agent work on: {says}");
    // And that is what is drawn: the lines stand one under the other in that order.
    arrived(cx, handle, "pane-menu-");
    let lines = spots(cx, handle, "pane-menu-");
    let top = |key: &str| lines.get(&format!("pane-menu-{key}")).unwrap_or_else(|| panic!("pane-menu-{key} is not drawn: {:?}", lines.keys().collect::<Vec<_>>()))[1];
    assert!(top("copy") < top("ask") && top("ask") < top("paste") && top("paste") < top("split-right"), "drawn in the order of the words: {lines:?}");
}

#[gpui_kit::test]
fn copy_in_the_menu_of_a_thread_puts_the_selected_words_on_the_clipboard_though_the_press_on_the_line_lets_go_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread, _beside) = open_two(cx, 311, true);
    let room = blank_room(cx, handle, thread);
    let words = select_the_answer(cx, handle, &workspace, thread);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(BEFORE.to_string())));
    right_click(cx, handle, room);
    choose(cx, handle, "copy");
    assert_eq!(clipboard(cx).as_deref(), Some(words.as_str()), "the words that were selected when the menu opened are on the clipboard");
    assert!(menu_says(cx, &workspace).is_none(), "a line puts the menu away");
}

#[gpui_kit::test]
fn ask_agent_in_the_menu_of_a_thread_puts_the_selected_words_on_the_line_of_the_agent_beside(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread, beside) = open_two(cx, 321, true);
    let room = blank_room(cx, handle, thread);
    let words = select_the_answer(cx, handle, &workspace, thread);
    let want = crate::ask::text_for(crate::ask::Matter::Selection(&words)).expect("something to ask about");
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(BEFORE.to_string())));
    right_click(cx, handle, room);
    choose(cx, handle, "ask");
    assert_eq!(line_of(cx, &workspace, beside).trim_end(), want.trim_end(), "the words of the Thread are on the line of the agent beside, as the key puts them");
    assert_eq!(line_of(cx, &workspace, thread), "", "and not on the line of the Thread they were selected in");
    assert_eq!(clipboard(cx).as_deref(), Some(BEFORE), "asking leaves the clipboard as it was");
}

#[gpui_kit::test]
fn the_key_that_asks_takes_the_selection_of_a_thread_too(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread, beside) = open_two(cx, 331, true);
    // Nothing is selected in the Thread: there is nothing to ask about, and nothing goes anywhere.
    let went = cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.ask_agent_in(thread, window, cx))).expect("the window is open");
    assert!(!went, "nothing was selected");
    assert_eq!(line_of(cx, &workspace, beside), "");
    // The answer is selected: the key that asks, with the Thread in front, puts it on the line of the agent beside.
    let words = select_the_answer(cx, handle, &workspace, thread);
    let want = crate::ask::text_for(crate::ask::Matter::Selection(&words)).expect("something to ask about");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.ask_agent(window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(line_of(cx, &workspace, beside).trim_end(), want.trim_end(), "the Thread's own selection is what the key asks about");
}

#[gpui_kit::test]
fn paste_in_the_menu_of_a_thread_goes_in_its_field_and_in_the_menu_of_a_shell_it_goes_to_the_screen(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread, shell) = open_two(cx, 341, false);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("echo hello".to_string())));
    let room = blank_room(cx, handle, thread);
    right_click(cx, handle, room);
    choose(cx, handle, "paste");
    assert_eq!(line_of(cx, &workspace, thread), "echo hello", "the words are in the field of the Thread");
    assert!(!sent_to(cx, &workspace, thread).contains("echo hello"), "and none were typed on the screen that stands under it: {:?}", sent_to(cx, &workspace, thread));
    // The menu of the shell beside: its screen takes the words, and the field of the Thread is not asked again.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_pane_menu(shell, gpui_kit::point(gpui_kit::px(1100.0), gpui_kit::px(300.0)), window, cx));
    })
    .expect("the window is open");
    choose(cx, handle, "paste");
    assert!(sent_to(cx, &workspace, shell).contains("echo hello"), "a shell is pasted into as it always was: {:?}", sent_to(cx, &workspace, shell));
    assert_eq!(line_of(cx, &workspace, thread), "echo hello", "the field of the Thread was left alone");
}
