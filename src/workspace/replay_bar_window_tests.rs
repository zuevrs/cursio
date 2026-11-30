//! The bar under an agent's pane (`replay_bar.rs`, b1703) in a window: it opens at Now, a pane that stands back is sent nothing that is typed, its head says so, Escape and `Live` bring it
//! back, the bar is the pane's own, and it goes with its command. GPUI's test window with a stand-in session that serves the question (`set_reads_for_test`); the answers of the server are
//! handed to the window the way `News::Tape` hands them. What the server answers is `server_tape_at_tests.rs`, and what the bar asks is `replay_tests.rs`.

use super::float_window_tests::{open, run, settle};
use super::*;
use crate::replay::Told;
use crate::testkit::chords::as_the_system;
use crate::wire::Moment;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext, point, px};

/// The session of the window says that it reads the question for the tape.
fn serve(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    cx.update(|cx| workspace.read(cx).session.set_reads_for_test(&[crate::wire::READS_TAPE_AT]));
}

/// The keyboard is in the pane `id`, as it is in use, so that a key goes by the pane's path to the window's keys.
fn give_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    run(cx, handle, workspace, move |ws, window, cx| ws.focus_pane(id, window, cx));
}

fn sent_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
}

fn has_bar(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&id].view.read(cx).replay.is_some())
}

fn stands_back(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&id].view.read(cx).replay.as_ref().is_some_and(|replay| replay.back()))
}

fn words_of_head(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).replay_words(id, cx))
}

fn layer_len(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> usize {
    cx.update(|cx| workspace.read(cx).replay_layer(id, cx).len())
}

/// The pointer is in the body of pane `id`, well under every head, where a hand that works the bar of another pane leaves it.
fn point_into_body_of(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(id)).expect("the pane is drawn");
    let at = point(px(rect.x + rect.w / 2.0), px(rect.y + rect.h - 60.0));
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(gpui_kit::MouseMoveEvent { position: at, pressed_button: None, modifiers: Default::default() }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// Whether the tile of the head of pane `id` is drawn, and not clear.
fn head_is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, id: PaneId) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(("pane-head-tile", id)).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("the head of pane {id} is not in the window"))
}

/// The server's answer to the question of how far the tape goes: ten minutes.
fn tape() -> Told {
    Told { reach_ms: Some(600_000), bursts: vec![60_000, 240_000], ..Told::default() }
}

/// The server's answer to a place: the screen of that time.
fn picture() -> Told {
    Told { reach_ms: Some(600_000), moment: Some(Moment { ago_ms: 300_000, cols: 20, rows: 3, screen: "earlier".into() }), ..Told::default() }
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, told: Told) {
    run(cx, handle, workspace, move |ws, _, cx| ws.replay_told(id, told, cx));
}

/// The bar of pane `id` is opened, has heard how far the tape goes, and is pulled to the middle of its track.
fn stand_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId) {
    serve(cx, workspace);
    run(cx, handle, workspace, |ws, _, cx| ws.toggle_replay(cx));
    tell(cx, handle, workspace, id, tape());
    run(cx, handle, workspace, move |ws, _, cx| {
        let view = ws.panes[&id].view.clone();
        view.update(cx, |view, _| {
            if let Some(replay) = view.replay.as_ref() {
                replay.track.set(Some((100.0, 200.0)));
            }
        });
        ws.replay_scrub(id, point(px(200.0), px(0.0)), true, cx);
    });
}

#[gpui_kit::test]
fn the_bar_opens_at_now_and_the_pane_is_typed_to_as_before(cx: &mut TestAppContext) {
    // Control and C is the interrupt of the program, which a pane on Windows hears in a window that is a PC's: the kit's copy takes it first in a window that reads its keys as a Mac's.
    as_the_system(|| {
        let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
        give_the_keyboard(cx, handle, &workspace, 1);
        serve(cx, &workspace);
        run(cx, handle, &workspace, |ws, _, cx| ws.toggle_replay(cx));
        assert!(has_bar(cx, &workspace, 1), "the pane in front has the bar");
        assert!(!has_bar(cx, &workspace, 2), "the pane beside has none: the bar is the pane's own");
        assert!(!stands_back(cx, &workspace, 1), "it opens at Now");
        assert_eq!(layer_len(cx, &workspace, 1), 0, "nothing lies over the screen at Now");
        assert_eq!(words_of_head(cx, &workspace, 1), None);
        cx.simulate_keystrokes(handle, "ctrl-c");
        assert_eq!(sent_to(cx, &workspace, 1), [vec![3u8]], "the program hears the key as it did");
    });
}

#[gpui_kit::test]
fn a_pane_that_stands_back_is_sent_nothing_that_is_typed_and_escape_brings_it_to_now(cx: &mut TestAppContext) {
    // As above: the window is a PC's where Control and C is the kit's copy (`as_the_system`).
    as_the_system(|| {
        let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
        give_the_keyboard(cx, handle, &workspace, 1);
        stand_back(cx, handle, &workspace, 1);
        assert!(stands_back(cx, &workspace, 1), "a press on the track stands the pane back");
        assert!(words_of_head(cx, &workspace, 1).is_some(), "the head says it");
        assert_eq!(words_of_head(cx, &workspace, 2), None, "and only the head of that pane");

        cx.simulate_keystrokes(handle, "ctrl-c");
        assert!(sent_to(cx, &workspace, 1).is_empty(), "a key that would answer a screen that is not the live one is not sent");
        let wrote = cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).write(b"y".to_vec()));
        assert!(!wrote, "nor is anything else that a person types, however it reaches the pane");
        assert!(sent_to(cx, &workspace, 1).is_empty());
        cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).write(b"\x1b[I".to_vec()));
        assert_eq!(sent_to(cx, &workspace, 1), [b"\x1b[I".to_vec()], "the report of focus is not typing, and goes");

        cx.simulate_keystrokes(handle, "escape");
        settle(cx, handle);
        assert!(!stands_back(cx, &workspace, 1), "Escape brings the pane to Now");
        assert!(has_bar(cx, &workspace, 1), "the bar stays");
        assert_eq!(words_of_head(cx, &workspace, 1), None);
        let before = sent_to(cx, &workspace, 1).len();
        cx.simulate_keystrokes(handle, "ctrl-c");
        assert_eq!(sent_to(cx, &workspace, 1).len(), before + 1, "typing goes to the program again");
    });
}

#[gpui_kit::test]
fn the_head_of_a_pane_that_stands_back_stays_drawn_with_the_pointer_away_and_is_clear_again_at_now(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    give_the_keyboard(cx, handle, &workspace, 1);
    point_into_body_of(cx, handle, &workspace, 2);
    assert!(!head_is_drawn(cx, handle, 1), "a head that asks nothing is clear until the pointer comes");
    stand_back(cx, handle, &workspace, 1);
    settle(cx, handle);
    assert!(head_is_drawn(cx, handle, 1), "the head of a pane that stands back says it where the person looks, with the pointer on the bar");
    assert!(!head_is_drawn(cx, handle, 2), "the head of the pane beside it is as it was");
    run(cx, handle, &workspace, |ws, _, cx| ws.replay_now(1, cx));
    settle(cx, handle);
    assert!(!head_is_drawn(cx, handle, 1), "at Now the head is clear again");
}

#[gpui_kit::test]
fn the_picture_that_comes_lies_over_the_screen_with_a_veil_and_goes_with_the_return(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1]]);
    stand_back(cx, handle, &workspace, 1);
    assert_eq!(layer_len(cx, &workspace, 1), 1, "the veil lies on the live screen until the picture is known");
    tell(cx, handle, &workspace, 1, picture());
    assert_eq!(layer_len(cx, &workspace, 1), 2, "then the picture lies under the veil");
    let nothing = Told { reach_ms: Some(600_000), said: Some("nothing for that time".into()), ..Told::default() };
    run(cx, handle, &workspace, |ws, _, cx| {
        let view = ws.panes[&1].view.clone();
        view.update(cx, |view, _| {
            if let Some(replay) = view.replay.as_ref() {
                replay.track.set(Some((100.0, 200.0)));
            }
        });
        ws.replay_scrub(1, point(px(120.0), px(0.0)), false, cx);
    });
    tell(cx, handle, &workspace, 1, nothing);
    assert_eq!(layer_len(cx, &workspace, 1), 2, "a time with nothing kept for it covers the screen as well, with its word");
    run(cx, handle, &workspace, |ws, _, cx| ws.replay_now(1, cx));
    assert_eq!(layer_len(cx, &workspace, 1), 0, "Live takes it all away");
    assert!(!stands_back(cx, &workspace, 1));
    cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).write(b"z".to_vec()));
    assert_eq!(sent_to(cx, &workspace, 1), [b"z".to_vec()], "typing is on again");
}

#[gpui_kit::test]
fn the_command_closes_the_bar_and_the_pane_is_typed_to_again(cx: &mut TestAppContext) {
    // As above: the window is a PC's where Control and C is the kit's copy (`as_the_system`).
    as_the_system(|| {
        let (_guard, handle, workspace) = open(cx, &[&[1]]);
        give_the_keyboard(cx, handle, &workspace, 1);
        stand_back(cx, handle, &workspace, 1);
        assert!(stands_back(cx, &workspace, 1));
        run(cx, handle, &workspace, |ws, _, cx| ws.toggle_replay(cx));
        assert!(!has_bar(cx, &workspace, 1), "the second press of the command puts the bar away");
        cx.simulate_keystrokes(handle, "ctrl-c");
        assert_eq!(sent_to(cx, &workspace, 1), [vec![3u8]], "and what is typed goes to the program");
        assert_eq!(layer_len(cx, &workspace, 1), 0);
    });
}

#[gpui_kit::test]
fn a_server_that_does_not_read_the_question_gets_no_bar_and_the_pane_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1]]);
    cx.update(|cx| workspace.read(cx).session.set_reads_for_test(&[]));
    assert!(!cx.update(|cx| workspace.read(cx).replay_is_listed(cx)), "the palette has no row for what cannot be done");
    run(cx, handle, &workspace, |ws, _, cx| ws.toggle_replay(cx));
    assert!(!has_bar(cx, &workspace, 1));
    assert!(cx.update(|cx| workspace.read(cx).panes[&1].note.is_some()), "the pane says that there is no tape here");
}

#[gpui_kit::test]
fn the_row_of_the_palette_is_there_over_a_terminal_pane_that_a_server_serves_and_is_the_one_that_closes_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1]]);
    serve(cx, &workspace);
    assert!(cx.update(|cx| workspace.read(cx).replay_is_listed(cx)));
    assert!(!cx.update(|cx| workspace.read(cx).replay_is_open(cx)));
    run(cx, handle, &workspace, |ws, _, cx| ws.toggle_replay(cx));
    assert!(cx.update(|cx| workspace.read(cx).replay_is_open(cx)));
    cx.update(|cx| workspace.read(cx).session.set_reads_for_test(&[]));
    assert!(cx.update(|cx| workspace.read(cx).replay_is_listed(cx)), "a bar that is open can be closed whatever the server says now");
}

#[gpui_kit::test]
fn an_answer_for_a_pane_that_has_no_bar_is_dropped(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1]]);
    tell(cx, handle, &workspace, 1, picture());
    tell(cx, handle, &workspace, 99, picture());
    assert!(!has_bar(cx, &workspace, 1));
    assert_eq!(layer_len(cx, &workspace, 1), 0);
}

#[gpui_kit::test]
fn a_pane_that_stands_back_is_the_one_whose_live_screen_is_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    give_the_keyboard(cx, handle, &workspace, 1);
    let hidden = |cx: &mut TestAppContext, id: PaneId| cx.update(|cx| workspace.read(cx).replay_stands_back(id, cx));
    assert!(!hidden(cx, 1), "at Now the live screen is the one that is drawn");
    stand_back(cx, handle, &workspace, 1);
    assert!(hidden(cx, 1), "a pane that stands back does not draw it, so that the picture lies on the pane's own colour");
    assert!(!hidden(cx, 2), "and the pane beside it draws its own");
    run(cx, handle, &workspace, |ws, _, cx| ws.replay_now(1, cx));
    assert!(!hidden(cx, 1), "Now draws it again");
}
