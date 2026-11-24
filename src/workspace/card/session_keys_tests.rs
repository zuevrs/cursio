//! The keyboard in the Sessions list, through the real input path (the third audit's S3-2, S3-4 and S3-5): the walk goes on from the last
//! session to the rows under it that are a press (`More sessions`, the agents that are loaded, the fold of the archived ones) and Enter
//! presses them; a search that only an archived session answers says so and its line lists it; and the ring is for a key and not for a click.

use super::session_archive_tests::{described, key, panel, past};
use super::*;
use crate::workspace::popover_kit::{click, click_at, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A key pressed where the keyboard is, and the frames after it.
pub(super) fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The keyboard given to the list, as the key that opens the panel does (`focus_sessions_panel`).
pub(super) fn focus_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_sessions_panel(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Where the row that has the ring is (left, top, width, height), when one has.
pub(super) fn ringed(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<[f32; 4]> {
    spots(cx, handle, "session-").get("session-ringed").copied()
}

/// What the list has picked, as a place in the walk.
fn pick(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).files.card.session_pick)
}

#[gpui_kit::test]
fn a_click_in_the_list_gives_it_the_keyboard_and_no_ring_and_the_first_key_draws_the_ring(cx: &mut TestAppContext) {
    let list = vec![past("ring-1", "Fix the loader", 30), past("ring-2", "Write the changelog", 90), past("ring-3", "Tune the build", 150)];
    let (_guard, handle, _view) = panel(cx, 244.0, list);
    // A click on the room under the last row, which is no row (a flat list has no heading to click on, build4_left_sidebar): the list
    // takes the keyboard for any click inside it.
    let rows = spots(cx, handle, "session-earlier-");
    let last = rows["session-earlier-2"];
    let room = (last[0] + last[2] / 2.0, last[1] + last[3] + 40.0);
    click_at(cx, handle, room.0, room.1);
    let here = cx.update_window(handle, |_, window, _| controls::stop_here(window)).expect("the window is open");
    assert_eq!(here.as_deref(), Some("sessions-list"), "the click gave the list the keyboard");
    assert!(ringed(cx, handle).is_none(), "no key was pressed: a ring would say that a session is picked and that Enter opens it");

    press_key(cx, handle, "down");
    let ring = ringed(cx, handle).expect("a key draws the ring");
    let rows = spots(cx, handle, "session-earlier-");
    assert_eq!(ring[1], rows["session-earlier-1"][1], "the ring is on the row that the key went to: {ring:?} and {rows:?}");

    // The mouse is what was used last: the ring goes, the keyboard stays where it is.
    click_at(cx, handle, room.0, room.1);
    assert!(ringed(cx, handle).is_none(), "a click takes the ring away");
}

#[gpui_kit::test]
fn the_keys_walk_on_to_more_the_agents_that_load_and_the_fold_and_press_them(cx: &mut TestAppContext) {
    // Fifteen sessions: twelve show before "More sessions", and the last is archived. Two agents of a person's own that a package runner
    // fetches are asked when they are pressed (mended to the new fact of build164 s1: Claude Code and Codex were the two, until their
    // files were read and their `Load` lines taken away).
    let mut list: Vec<sessions::Past> = (0..14).map(|n| past(&format!("tail-{n}"), &format!("Session number {n}"), 10 + n)).collect();
    list.push(past("tail-away", "Put away", 4000));
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = ["Fetched one", "Fetched two"]
                .iter()
                .map(|name| crate::agents::Agent {
                    name: name.to_string(),
                    command: format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- npx fetched-agent"),
                    listed: true,
                    twin: None,
                })
                .collect();
            ws.found = ["npx"].iter().map(|program| program.to_string()).collect();
            ws.mark_session(&key(&list[14]), session_marks::Edit::Archive(true), cx);
            cx.notify();
        })
    });
    spots(cx, handle, "session-");
    focus_the_list(cx, handle, &view);

    // The stops: twelve sessions, then More, the two agents, and the fold.
    press_key(cx, handle, "end");
    assert_eq!(pick(cx, &view), 15, "End goes to the last of the stops, which is under the last session");
    let (ring, boxes) = (ringed(cx, handle).expect("the last stop has the ring"), spots(cx, handle, "session-"));
    assert_eq!(ring[1], boxes["session-hidden"][1], "it is the fold: {boxes:?}");

    press_key(cx, handle, "up");
    let ring = ringed(cx, handle).expect("a ring");
    assert_eq!(ring[1], spots(cx, handle, "session-")["session-ask-1"][1], "the line of the second agent");
    press_key(cx, handle, "up");
    press_key(cx, handle, "up");
    let ring = ringed(cx, handle).expect("a ring");
    assert_eq!(ring[1], spots(cx, handle, "session-")["session-more"][1], "More sessions");
    press_key(cx, handle, "up");
    assert_eq!(pick(cx, &view), 11, "and the last session before it");

    // Enter on More sessions lists the rest, and the walk goes on in them.
    press_key(cx, handle, "down");
    assert_eq!(pick(cx, &view), 12);
    press_key(cx, handle, "enter");
    // Mended to the new fact of b3722: `more` counts the rows that were asked for and no longer says whether they were.
    assert!(cx.update(|cx| view.read(cx).files.card.more > 0), "Enter pressed More sessions");
    assert!(!spots(cx, handle, "session-").contains_key("session-more"), "and the line is gone");
    assert_eq!(pick(cx, &view), 12, "the ring is on the first row that came");

    // Enter on the fold opens it, and the ring stays on it, which now says what it does.
    press_key(cx, handle, "end");
    assert_eq!(described(cx, &view).lines().filter(|line| line.starts_with("sessions foot:")).collect::<Vec<_>>(), ["sessions foot: Archived (1)"]);
    press_key(cx, handle, "enter");
    let after = described(cx, &view);
    assert!(after.contains("sessions foot: Hide archived (1)"), "the fold is open: {after}");
    let (ring, boxes) = (ringed(cx, handle).expect("a ring"), spots(cx, handle, "session-"));
    assert_eq!(ring[1], boxes["session-hidden"][1], "the ring stayed on the fold: {boxes:?}");
    press_key(cx, handle, "space");
    assert!(described(cx, &view).contains("sessions foot: Archived (1)"), "Space shuts it again");
}

#[gpui_kit::test]
fn a_search_that_only_an_archived_session_answers_says_so_and_the_line_lists_it(cx: &mut TestAppContext) {
    let list = vec![past("only-1", "Rename the parser", 30), past("only-2", "Tune the build", 40)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[0]), session_marks::Edit::Archive(true), cx)));
    // The field of the filter is made with the first frame of the panel.
    spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset("rename", window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    let boxes = spots(cx, handle, "session-");
    assert!(boxes.contains_key("session-only-archived"), "the one match is archived, and the list says that and not that nothing goes with it: {boxes:?}");
    assert!(!boxes.contains_key("session-earlier-0"), "no session is listed yet");
    let said = described(cx, &view);
    assert!(said.contains("sessions search: Only in Archived (1)"), "{said}");

    click(cx, handle, "session-", "session-only-archived");
    let boxes = spots(cx, handle, "session-");
    assert!(boxes.contains_key("session-earlier-0"), "a press of the line lists the archived session: {boxes:?}");
    assert!(!boxes.contains_key("session-only-archived"), "and the line is not needed any more");
    let said = described(cx, &view);
    assert!(said.contains("sessions listed: 1 (0 pinned, 1 more archived)"), "{said}");
    assert!(!said.contains("sessions search:"), "{said}");
}
