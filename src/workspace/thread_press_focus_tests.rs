//! A press anywhere on a Thread's own area makes its pane the one that has the keyboard, as a press on a Terminal pane does. Before, only a press on the
//! Thread's field switched to it, so in a tab of two Threads the one that was pointed at on its transcript or its blank room stayed behind the other: Command
//! and W closed the wrong pane, the star of the focused pane stayed on the other, and a script's `chat` read the wrong Thread. A control inside that takes the
//! press itself (a button that keeps the keyboard where it was) is left alone, and a drag that selects words still selects them. The window is GPUI's test
//! platform; a press goes through the real input path.
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click_at, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const FIRST: PaneId = 91;
const SECOND: PaneId = 92;

/// What the agent says of a session that is ready: a question and its answer, so that the Thread has rows, blank room under them, and a field.
fn a_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("press-{pane}")) },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of 1500 by 700 with one tab of two panes side by side (stand-ins: nothing runs in them), the keyboard in the first. The second is a Thread; the
/// first is one too, or a plain shell where `first_is_thread` is false.
fn two_panes(cx: &mut TestAppContext, first_is_thread: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, SECOND], "press", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for pane in [FIRST, SECOND].into_iter().filter(|pane| first_is_thread || *pane == SECOND) {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(pane), cx));
        });
    }
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    // A pane that became a Thread has its field to take the keyboard with now, and not the screen it was made with.
    give_the_keyboard_to(cx, handle, &workspace, FIRST);
    (guard, handle, workspace)
}

/// The pane that the tab in front says has the keyboard.
fn focused_pane(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Whether the keyboard is in what that pane takes it with (a Thread's field to write in, a Terminal's screen).
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&pane].focus_handle(cx).is_focused(window)).expect("the window is open")
}

/// The keyboard goes to this pane as a key of the keyboard or the rail sends it, and a frame is drawn.
fn give_the_keyboard_to(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.focus_pane(pane, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Where a part of the Thread of `pane` stands, as the box that a frame drew under `name` (or under the first name that begins with it, for the row of an
/// answer, whose number depends on what stands before it). Two Threads draw the same names and what is read is the one painted last, so a box that lies in
/// the other pane is moved by the distance between the two heads: the panes are of one width and hold the same rows.
fn in_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId, name: &str) -> [f32; 4] {
    let heads = spots(cx, handle, "pane-head-");
    let boxes = spots(cx, handle, name);
    let at = *boxes.get(name).or_else(|| boxes.values().next()).unwrap_or_else(|| panic!("{name} is not drawn"));
    let head = |pane: PaneId| heads[&format!("pane-head-{pane}")];
    let owner = [FIRST, SECOND].into_iter().find(|owner| at[0] >= head(*owner)[0] && at[0] < head(*owner)[0] + head(*owner)[2]).expect("the box lies in a pane");
    let moved = head(pane)[0] - head(owner)[0];
    [at[0] + moved, at[1], at[2], at[3]]
}

/// The middle of the head of a pane across, so that a press there is over the Thread's column.
fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> f32 {
    let head = spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    head[0] + head[2] / 2.0
}

/// A drag across all of the answer that stands in the row `said`, and the frames that its release asks for.
fn select_the_answer(cx: &mut TestAppContext, handle: AnyWindowHandle, said: [f32; 4]) {
    cx.update_window(handle, |_, window, cx| {
        window.drag(
            gpui_kit::point(gpui_kit::px(said[0] + 1.0), gpui_kit::px(said[1] + 2.0)),
            gpui_kit::point(gpui_kit::px(said[0] + said[2] - 2.0), gpui_kit::px(said[1] + said[3] - 2.0)),
            cx,
        );
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Whether something of the window is selected, and whether the bar over the selection is drawn.
fn selection_and_bar(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (bool, bool) {
    let selected = cx.update_window(handle, |_, window, cx| gpui_kit::base::TextSelection::has_selection(window, cx)).expect("the window is open");
    (selected, !spots(cx, handle, "chat-selection-menu").is_empty())
}

fn the_press_on_a_thread_gives_its_pane_the_keyboard(cx: &mut TestAppContext, first_is_thread: bool) {
    let (_guard, handle, workspace) = two_panes(cx, first_is_thread);
    assert_eq!((focused_pane(cx, &workspace), keyboard_in(cx, handle, &workspace, FIRST), keyboard_in(cx, handle, &workspace, SECOND)), (FIRST, true, false), "the start");

    // A press on the blank room of the second Thread's transcript, between its last row and its field: the second is the pane with the keyboard, and its field has it.
    let said = in_pane(cx, handle, SECOND, "chat-said-");
    let field = in_pane(cx, handle, SECOND, "chat-field");
    assert!(said[1] + said[3] + 40.0 < field[1], "there is blank room under the last row: {said:?} {field:?}");
    let across = middle_of(cx, handle, SECOND);
    click_at(cx, handle, across, (said[1] + said[3] + field[1]) / 2.0);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert_eq!(focused_pane(cx, &workspace), SECOND, "a press on the blank room of a Thread makes it the pane in front");
    assert!(keyboard_in(cx, handle, &workspace, SECOND), "and its field has the keyboard");
    assert!(!keyboard_in(cx, handle, &workspace, FIRST), "the pane beside has let go of it");

    // A press on a button of the second Thread that keeps the keyboard where it was (the round button in Send's place, the microphone while nothing is written, says so with `prevent_default`;
    // mended to the new fact, the owner's A959, P2) does what it did and moves nothing.
    give_the_keyboard_to(cx, handle, &workspace, FIRST);
    assert_eq!((focused_pane(cx, &workspace), keyboard_in(cx, handle, &workspace, FIRST)), (FIRST, true), "back at the first");
    let send = in_pane(cx, handle, SECOND, "chat-voice");
    click_at(cx, handle, send[0] + send[2] / 2.0, send[1] + send[3] / 2.0);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert_eq!(focused_pane(cx, &workspace), FIRST, "a press on a button that keeps the keyboard does not make its pane the one in front");
    assert!(keyboard_in(cx, handle, &workspace, FIRST) && !keyboard_in(cx, handle, &workspace, SECOND), "and the keyboard stays where it was");

    // A press that begins a selection in the words of the second Thread: the pane is the one in front, and the words are selected, with their bar.
    let said = in_pane(cx, handle, SECOND, "chat-said-");
    select_the_answer(cx, handle, said);
    assert_eq!(focused_pane(cx, &workspace), SECOND, "a drag over the words of a Thread makes it the pane in front");
    assert_eq!(selection_and_bar(cx, handle), (true, true), "and what it selected is selected, with the bar over it");

    // A drag that selects the words of the Thread that has the keyboard already leaves them selected, with their bar (the press that begins it is the one
    // that reaches the root of the Thread).
    if first_is_thread {
        give_the_keyboard_to(cx, handle, &workspace, FIRST);
        let said = in_pane(cx, handle, FIRST, "chat-said-");
        select_the_answer(cx, handle, said);
        assert_eq!(focused_pane(cx, &workspace), FIRST);
        assert_eq!(selection_and_bar(cx, handle), (true, true), "the selection in the first Thread is there after the drag, with its bar");
    }
}

#[gpui_kit::test]
fn a_press_on_a_thread_beside_another_thread_gives_it_the_keyboard(cx: &mut TestAppContext) {
    the_press_on_a_thread_gives_its_pane_the_keyboard(cx, true);
}

#[gpui_kit::test]
fn a_press_on_a_thread_in_a_split_beside_a_terminal_gives_it_the_keyboard(cx: &mut TestAppContext) {
    the_press_on_a_thread_gives_its_pane_the_keyboard(cx, false);
}
