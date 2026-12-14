//! The field of an old Thread in the window of the app, the part that a Thread's own window does not have (A1115: a person hovered the field of an old Thread and was thrown out of it for a couple of
//! seconds while the Thread loaded): the pane's keyboard that the window moves (`chat_changed` and `focus_current` run for each change the program of the pane tells), the tab, and the look at the
//! Threads that let one go to sleep and bring it back at a key (`asleep_watch.rs`). The Thread here is one that was let go of and is on the screen, and each test is ONE way of touching its field:
//! the pointer alone, a press in it, the first key that is typed in it, and a helper's pane that opens (beside it, or in a tab behind with the note that tells of it) while the keyboard is in it. Every frame of what follows is written down: the box of the field
//! and of its text, whether the keyboard is in it, what it holds, and what is drawn over it. The words that stand in the field when the load begins are the person's and stay in it, where the caret left them.

use crate::chat::{Event, Input};
use crate::workspace::door_tests::{pane_info, quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click_at, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

const PANE: PaneId = 91;

/// The names of what may stand over the field and must not while a Thread loads.
const COVERS: [&str; 4] = ["chat-state-card", "chat-starting", "chat-edge", "chat-foot-card"];

/// The names of the controls of the card's row: written down with their places, so that a width of the text that is not as it should be says which control came or went.
const CONTROLS: [&str; 7] = ["chat-attach", "chat-voice", "chat-model", "chat-send", "chat-stop", "chat-setting", "chat-more"];

/// What a person sees of the field after a frame, and what the Thread is in.
#[derive(Clone, Debug)]
struct Stand {
    /// The milliseconds of the window's clock since the first frame.
    at: u64,
    /// The box of the card of the field and of the text in it: left, top, width, height.
    field: Option<[f32; 4]>,
    input: Option<[f32; 4]>,
    /// Whether the keyboard is in the field of the pane, and whether the window moved the pane's seat to the screen.
    keyboard: bool,
    shown: bool,
    /// What the field holds.
    draft: String,
    /// What the log says: the agent let go of, being brought back, up.
    asleep: bool,
    waking: bool,
    ready: bool,
    /// How many times the agent was asked to come back.
    wakes: usize,
    /// The cards that cross the field's box.
    over: Vec<String>,
    /// The controls of the card's row that are drawn, with the left and right edge of each.
    controls: Vec<String>,
}

impl Stand {
    fn line(&self) -> String {
        format!(
            "{:>5} ms | field {:?} input {:?} | keyboard {} shown {} | draft {:?} | asleep {} waking {} ready {} wakes {} | over {:?} | controls {:?}",
            self.at, self.field, self.input, self.keyboard, self.shown, self.draft, self.asleep, self.waking, self.ready, self.wakes, self.over, self.controls
        )
    }
}

fn timeline(stands: &[Stand]) -> String {
    stands.iter().map(Stand::line).collect::<Vec<_>>().join("\n")
}

fn same_box(a: Option<[f32; 4]>, b: Option<[f32; 4]>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 0.5),
        (None, None) => true,
        _ => false,
    }
}

/// The two boxes stand at the same height: the same top edge and the same height (what a pane that gets a neighbour keeps, while it gives up width).
fn same_height(a: Option<[f32; 4]>, b: Option<[f32; 4]>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a[1] - b[1]).abs() <= 0.5 && (a[3] - b[3]).abs() <= 0.5,
        (None, None) => true,
        _ => false,
    }
}

/// The two boxes start at the same place and are as high: the width is not compared. The text of the field is as wide as the controls at the right end of the field leave it (they come and go with
/// the agent and with what is typed), which is no moving of the field or of the place where the words begin.
fn same_start(a: Option<[f32; 4]>, b: Option<[f32; 4]>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a[0] - b[0]).abs() <= 0.5 && (a[1] - b[1]).abs() <= 0.5 && (a[3] - b[3]).abs() <= 0.5,
        (None, None) => true,
        _ => false,
    }
}

fn crosses(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] - 1.0 && a[0] + a[2] > b[0] + 1.0 && a[1] < b[1] + b[3] - 1.0 && a[1] + a[3] > b[1] + 1.0
}

/// A window with one tab of the panes `ids` side by side (stand-ins: nothing runs in them), the keyboard in the first, and the keys of the app bound.
fn thread_window(cx: &mut TestAppContext, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let ids = ids.to_vec();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "field-kept", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    (guard, handle, workspace)
}

/// What the agent of the Claude Thread in `pane` says when a turn is behind it and it waits.
fn a_thread(pane: PaneId, session: Option<&str>) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: session.map(str::to_string) },
        Event::Wakeable { can: true },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The program of the pane says these things, and the window is told that the pane changed, as it is when the program speaks (`chat_changed` runs).
fn hear(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    terminal.update(cx, |terminal, cx| {
        terminal.hears(events, cx);
        cx.notify();
    });
    cx.run_until_parked();
}

/// The look that the timer makes at the Threads.
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.let_idle_threads_sleep(window, cx))).expect("the window is open");
}

/// How many times the pane was asked to bring its agent back.
fn wakes(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> usize {
    let wake = crate::chat::input_command(&Input::Wake).into_bytes();
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).written_bytes().iter().filter(|written| **written == wake).count())
}

/// Words typed as a hand does, by the window's own input path: they go where the keyboard is.
fn type_keys(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| window.input(text, cx)).expect("the window is open");
    cx.run_until_parked();
}

/// The window drawn, `ms` of the clock after the last frame, and what the field of the Thread in `pane` stood as in it.
fn stand(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, at: u64, ms: u64) -> Stand {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    let boxes = spots(cx, handle, "chat-");
    let count = wakes(cx, workspace, pane);
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        let pane = &ws.panes[&pane];
        let log = pane.terminal.read(cx).chat();
        let field = boxes.get("chat-field").copied();
        let over = field.map_or_else(Vec::new, |field| boxes.iter().filter(|(name, at)| COVERS.iter().any(|cover| name.starts_with(cover)) && crosses(**at, field)).map(|(name, _)| name.clone()).collect());
        Stand {
            at,
            field,
            input: boxes.get("chat-input").copied(),
            keyboard: pane.chat.is_some() && pane.focus_handle(cx).is_focused(window),
            shown: pane.shows_chat(),
            draft: pane.chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default(),
            asleep: log.is_some_and(|log| log.asleep),
            waking: log.is_some_and(|log| log.waking),
            ready: log.is_some_and(|log| log.ready),
            wakes: count,
            over,
            controls: field.map_or_else(Vec::new, |field| {
                boxes
                    .iter()
                    .filter(|(name, at)| CONTROLS.iter().any(|control| name.starts_with(control)) && crosses(**at, field))
                    .map(|(name, at)| format!("{name} {:.0}..{:.0}", at[0], at[0] + at[2]))
                    .collect()
            }),
        }
    })
    .expect("the window is open")
}

/// A Thread that was let go of, on the screen, with `draft` in its field and the keyboard in it: its first stand. The words were typed while the agent was up and the look at the Threads saw them
/// there before it was let go of, so that they are no key of this sleep (`asleep_key_tests`: the first look only learns what stands in the field).
fn sleeping_thread(cx: &mut TestAppContext, draft: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Stand) {
    crate::notify::pretend_active(Some(true));
    let (guard, handle, workspace) = thread_window(cx, &[PANE]);
    hear(cx, &workspace, PANE, &a_thread(PANE, Some("field-91")));
    // A frame, so that the field is drawn and takes what is typed.
    let _ = stand(cx, handle, &workspace, PANE, 0, 0);
    if !draft.is_empty() {
        type_keys(cx, handle, draft);
    }
    look(cx, handle, &workspace);
    hear(cx, &workspace, PANE, &[Event::Asleep { on: true }]);
    look(cx, handle, &workspace);
    let first = stand(cx, handle, &workspace, PANE, 0, 0);
    assert!(first.keyboard && first.shown && first.asleep, "the Thread is on the screen, asleep, with the keyboard in its field: {}", first.line());
    assert!(first.draft == draft && first.wakes == 0, "the field holds what was typed and nothing was asked of the agent: {}", first.line());
    (guard, handle, workspace, first)
}

/// The box of the field is what it was, its text begins where it began and is as high, the keyboard is in it, and nothing stands over it. `narrower`: the pane may give up width (a neighbour came
/// beside it), and the field and its text keep their heights and their top edges.
fn as_it_stood(stands: &[Stand], what: &str, narrower: bool) {
    let first = &stands[0];
    let field_alike = |a: Option<[f32; 4]>, b: Option<[f32; 4]>| if narrower { same_height(a, b) } else { same_box(a, b) };
    let text_alike = |a: Option<[f32; 4]>, b: Option<[f32; 4]>| if narrower { same_height(a, b) } else { same_start(a, b) };
    assert!(first.field.is_some() && first.input.is_some(), "{what}: the field is drawn in the first frame:\n{}", timeline(stands));
    for stand in stands {
        assert!(
            field_alike(stand.field, first.field) && text_alike(stand.input, first.input),
            "{what}: the box of the field, or the place where its text begins, changed at {} ms (it stood at {:?}, its text at {:?}):\n{}",
            stand.at,
            first.field,
            first.input,
            timeline(stands)
        );
        assert!(stand.keyboard && stand.shown, "{what}: the keyboard left the field, or the pane left the conversation, at {} ms:\n{}", stand.at, timeline(stands));
        assert!(stand.over.is_empty(), "{what}: {:?} stands over the field at {} ms:\n{}", stand.over, stand.at, timeline(stands));
    }
}

/// The pointer is put over the middle of the field, as a hand does.
fn point_at_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = crate::probe::centre("chat-input").expect("the field is drawn");
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

// ---- (d) the pointer alone -------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_pointer_over_the_field_of_a_sleeping_thread_starts_no_load_and_moves_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, first) = sleeping_thread(cx, "");
    let mut stands = vec![first];
    point_at_the_field(cx, handle);
    // The timer looks at the Threads for ten minutes, a minute at a time, with the pointer over the field.
    for minute in 1..=10u64 {
        look(cx, handle, &workspace);
        stands.push(stand(cx, handle, &workspace, PANE, minute * 60_000, 60_000));
    }
    as_it_stood(&stands, "the pointer over the field of a sleeping Thread", false);
    for stand in &stands {
        assert!(stand.asleep && !stand.waking && stand.wakes == 0, "the pointer alone brings nothing back at {} ms:\n{}", stand.at, timeline(&stands));
    }
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_press_in_the_field_of_a_sleeping_thread_starts_no_load_and_leaves_its_keyboard_its_words_and_its_box(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, first) = sleeping_thread(cx, "alpha beta");
    let mut stands = vec![first];
    // The field is pressed, far to the right of its words. (That a press takes the keyboard from where it was is tried in the window of the Thread alone, by `nothing_covers_the_field_while_a_session_loads_and_a_press_in_it_takes_the_keyboard_in_every_frame`.)
    let (x, y) = crate::probe::centre("chat-input").expect("the field is drawn");
    click_at(cx, handle, x, y);
    look(cx, handle, &workspace);
    stands.push(stand(cx, handle, &workspace, PANE, 100, 100));
    // And a look a minute later, and ten.
    for minute in [1u64, 10] {
        look(cx, handle, &workspace);
        stands.push(stand(cx, handle, &workspace, PANE, 100 + minute * 60_000, minute * 60_000));
    }
    as_it_stood(&stands, "a press in the field of a sleeping Thread", false);
    for stand in &stands {
        assert!(stand.asleep && !stand.waking && stand.wakes == 0 && stand.draft == "alpha beta", "a press brings nothing back and takes nothing from the field at {} ms:\n{}", stand.at, timeline(&stands));
    }
    // A key typed after the press goes into the field at its end.
    type_keys(cx, handle, "!");
    let typed = stand(cx, handle, &workspace, PANE, 200, 100);
    assert!(typed.keyboard && typed.draft == "alpha beta!", "a key goes in: {}", typed.line());
    crate::notify::pretend_active(None);
}

// ---- (b) the first key, and the load that follows -----------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_first_key_in_the_field_of_a_sleeping_thread_starts_the_load_and_the_field_keeps_its_box_its_keyboard_and_its_words_through_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, first) = sleeping_thread(cx, "");
    let mut stands = vec![first];
    point_at_the_field(cx, handle);
    // The first key: the look finds it, and the agent is asked to come back.
    type_keys(cx, handle, "a");
    look(cx, handle, &workspace);
    stands.push(stand(cx, handle, &workspace, PANE, 100, 100));
    assert_eq!(stands[1].wakes, 1, "the first key asks the agent to come back:\n{}", timeline(&stands));
    // The engine brings the agent back as it does (`acp/engine/asleep.rs`): the window is told that the Thread is awake and not ready, with a note, and the rows stay; what the agent tells of the
    // session is not shown, and the agent is up when it says so. Keys are typed all the while, and each frame is looked at.
    let session = Some("field-91".to_string());
    hear(
        cx,
        &workspace,
        PANE,
        &[
            Event::Asleep { on: false },
            Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: false, session: session.clone() },
            Event::Note { text: "waking Claude".into(), bad: false },
        ],
    );
    stands.push(stand(cx, handle, &workspace, PANE, 200, 100));
    type_keys(cx, handle, "b");
    stands.push(stand(cx, handle, &workspace, PANE, 300, 100));
    stands.push(stand(cx, handle, &workspace, PANE, 600, 300));
    type_keys(cx, handle, "c");
    stands.push(stand(cx, handle, &workspace, PANE, 700, 100));
    stands.push(stand(cx, handle, &workspace, PANE, 1000, 300));
    type_keys(cx, handle, "d");
    hear(cx, &workspace, PANE, &[Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: true, session }, Event::Note { text: "Claude is back".into(), bad: false }]);
    stands.push(stand(cx, handle, &workspace, PANE, 1100, 100));
    stands.push(stand(cx, handle, &workspace, PANE, 2100, 1000));
    stands.push(stand(cx, handle, &workspace, PANE, 7100, 5000));
    type_keys(cx, handle, "e");
    stands.push(stand(cx, handle, &workspace, PANE, 7200, 100));
    as_it_stood(&stands, "the first key in the field of a sleeping Thread", false);
    // Every key went in, in order, at the end of what was there (the caret was never put elsewhere).
    let drafts: Vec<&str> = stands.iter().map(|stand| stand.draft.as_str()).collect();
    assert_eq!(drafts, ["", "a", "a", "ab", "ab", "abc", "abc", "abcd", "abcd", "abcd", "abcde"], "the words went in as they were typed:\n{}", timeline(&stands));
    assert!(stands.iter().all(|stand| stand.wakes == 1 || stand.at == 0), "one wake, and no other:\n{}", timeline(&stands));
    assert!(stands.last().unwrap().ready && !stands.last().unwrap().waking, "the agent is up at the end:\n{}", timeline(&stands));
    crate::notify::pretend_active(None);
}

// ---- (b) a helper's pane that opens while the field has the keyboard -------------------------------------------------------------

/// A helper that the Thread in `parent` started, running `omp`.
fn helper_of(parent: PaneId, id: PaneId, name: &str) -> PaneInfo {
    PaneInfo { parent: Some(parent), process: "omp".to_string(), name: Some(name.to_string()), ..pane_info(id) }
}

#[gpui_kit::test]
fn a_helper_that_opens_in_its_own_tab_or_beside_the_thread_leaves_the_keyboard_the_words_and_the_box_of_its_field_alone(cx: &mut TestAppContext) {
    for beside in [false, true] {
        let (_guard, handle, workspace, _) = sleeping_thread(cx, "");
        // The Thread is awake and has its words in the field.
        hear(cx, &workspace, PANE, &[Event::Asleep { on: false }, Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: true, session: Some("field-91".into()) }]);
        type_keys(cx, handle, "alpha beta");
        let mut stands = vec![stand(cx, handle, &workspace, PANE, 0, 0)];
        assert!(stands[0].keyboard && stands[0].draft == "alpha beta", "the field has the keyboard and its words: {}", stands[0].line());
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, _| {
                ws.config.orchestration.helpers_open = if beside { crate::config::HelpersOpen::Beside } else { crate::config::HelpersOpen::Tab };
                ws.session.set_manager(PANE, true);
            });
            window.render_frame(cx);
        })
        .expect("the window is open");
        // A helper opens, a second one, and a third; each is looked at, and the window gets its frames.
        for (n, id) in [crate::wire::LAUNCHED_FROM, crate::wire::LAUNCHED_FROM + 1, crate::wire::LAUNCHED_FROM + 2].into_iter().enumerate() {
            cx.update_window(handle, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.adopt(&helper_of(PANE, id, &format!("omp-{}", n + 1)), window, cx);
                    ws.session.unregister(id);
                });
                window.render_frame(cx);
            })
            .expect("the window is open");
            cx.run_until_parked();
            stands.push(stand(cx, handle, &workspace, PANE, 100 * (n as u64 + 1), 100));
        }
        let what = if beside { "helpers that open beside the Thread" } else { "helpers that open in tabs of their own" };
        // The Thread's tab is the one in front in both ways, and its field is where it was (a pane that got neighbours is narrower, and stands as high as it stood).
        as_it_stood(&stands, what, beside);
        assert!(stands.iter().all(|stand| stand.draft == "alpha beta"), "{what}: the words stay in the field:\n{}", timeline(&stands));
        type_keys(cx, handle, "!");
        let typed = stand(cx, handle, &workspace, PANE, 500, 100);
        assert!(typed.keyboard && typed.draft == "alpha beta!", "{what}: a key goes in at the caret: {}", typed.line());
        crate::notify::pretend_active(None);
    }
}

// ---- (c) a note of the window over the field ---------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_tab_that_opens_behind_is_told_of_in_a_note_and_the_field_of_the_thread_in_front_keeps_its_place_and_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, first) = sleeping_thread(cx, "");
    hear(cx, &workspace, PANE, &[Event::Asleep { on: false }, Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: true, session: Some("field-91".into()) }]);
    let field = stand(cx, handle, &workspace, PANE, 0, 0).field.or(first.field).expect("the field is drawn");
    // A helper that the Thread started opens in a tab of its own, behind the one in front: the window tells the person of it, in a note.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.adopt(&helper_of(PANE, crate::wire::LAUNCHED_FROM, "omp-1"), window, cx);
            ws.session.unregister(crate::wire::LAUNCHED_FROM);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    let note = spots(cx, handle, "tab-pill").get("tab-pill").copied();
    let after = stand(cx, handle, &workspace, PANE, 100, 100);
    assert!(same_box(after.field, Some(field)) && after.keyboard, "the field stays where it was and keeps the keyboard: {}", after.line());
    // The pin of where the note stands against the field (it floats at the foot of the panes and reaches the lowest rows of a field that stands as low as it does now) is gone: it held a gap, and the
    // note is an 8-second line that never takes the keyboard (`pill.rs`).
    assert!(note.is_some(), "a tab that opened behind is told of, in a note");
    crate::notify::pretend_active(None);
}

// ---- (e) the bar of the find, and the width of the words ---------------------------------------------------------------------------

#[gpui_kit::test]
fn the_keyboard_in_the_find_bar_of_a_thread_stays_there_while_its_agent_is_brought_back_and_comes_up(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _) = sleeping_thread(cx, "");
    let chat = cx.update(|cx| workspace.read(cx).panes[&PANE].chat.clone().expect("the Thread has its view"));
    cx.update_window(handle, |_, window, cx| {
        chat.update(cx, |chat, cx| chat.open_find(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let in_the_bar = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| chat.read(cx).find_has_keyboard(window, cx)).expect("the window is open");
    let report = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| chat.read(cx).find_report(window, cx)).expect("the window is open");
    assert!(in_the_bar(cx), "the bar of the find has the keyboard after Command-F: {}", report(cx));
    let session = Some("field-91".to_string());
    hear(
        cx,
        &workspace,
        PANE,
        &[
            Event::Asleep { on: false },
            Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: false, session: session.clone() },
            Event::Note { text: "waking Claude".into(), bad: false },
        ],
    );
    assert!(in_the_bar(cx), "the keyboard stays in the bar of the find when the Thread says that its agent is waking: {}", report(cx));
    let _ = stand(cx, handle, &workspace, PANE, 100, 100);
    assert!(in_the_bar(cx), "the keyboard stays in the bar of the find in the frame that draws a Thread whose agent is waking: {}", report(cx));
    hear(cx, &workspace, PANE, &[Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: true, session }, Event::Note { text: "Claude is back".into(), bad: false }]);
    assert!(in_the_bar(cx), "the keyboard stays in the bar of the find when the agent is up: {}", report(cx));
    let _ = stand(cx, handle, &workspace, PANE, 200, 100);
    assert!(in_the_bar(cx), "the keyboard stays in the bar of the find in the frame that draws a Thread whose agent is up: {}", report(cx));
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_words_of_the_field_have_the_width_that_they_have_when_the_agent_is_up_while_it_is_brought_back(cx: &mut TestAppContext) {
    // Words are in the field (the bare microphone and the other round buttons stand beside them as they do for words), the Thread was let go of and comes back: the text is as wide in each
    // frame as it is once the agent is up, so that the lines of what is written do not break in other places as the agent comes (A1115, «это плохой ux»).
    let (_guard, handle, workspace, first) = sleeping_thread(cx, "alpha beta gamma delta epsilon");
    let mut stands = vec![first];
    let session = Some("field-91".to_string());
    hear(
        cx,
        &workspace,
        PANE,
        &[
            Event::Asleep { on: false },
            Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: false, session: session.clone() },
            Event::Note { text: "waking Claude".into(), bad: false },
        ],
    );
    stands.push(stand(cx, handle, &workspace, PANE, 100, 100));
    stands.push(stand(cx, handle, &workspace, PANE, 400, 300));
    hear(cx, &workspace, PANE, &[Event::Hello { who: "Claude".into(), cwd: format!("/w/{PANE}"), ready: true, session }, Event::Note { text: "Claude is back".into(), bad: false }]);
    stands.push(stand(cx, handle, &workspace, PANE, 500, 100));
    stands.push(stand(cx, handle, &workspace, PANE, 1500, 1000));
    let widths: Vec<f32> = stands.iter().filter_map(|stand| stand.input.map(|input| input[2])).collect();
    assert_eq!(widths.len(), stands.len(), "the words of the field are drawn in every frame:\n{}", timeline(&stands));
    let up = *widths.last().unwrap();
    assert!(widths.iter().all(|width| (width - up).abs() <= 0.5), "the text of the field is {widths:?} wide as the agent comes back, and {up} wide once it is up:\n{}", timeline(&stands));
    crate::notify::pretend_active(None);
}
