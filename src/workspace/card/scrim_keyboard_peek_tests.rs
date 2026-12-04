//! The change that is looked at (`peek.rs`) is a card over the panes, and the file (`card/preview.rs`) is read in the panel, at the right of the tree. Neither has a listener of a press
//! that puts it away: Esc and its cross do, and whichever way it goes, the keyboard is back in the pane and no shortcut is dead. See `scrim_keyboard_tests.rs`.

use super::scrim_keyboard_tests::{Layer, back_to_the_pane, drawn, press_at, put_the_sessions_card_away};
use super::panel_foot_tests::Scaled;
use super::scene_tests::{press, scene};
use super::*;
use crate::disk::Change;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::{AnyWindowHandle, MouseButton, TestAppContext};

/// What a program that began a conversation would have told: pane 1 is a Thread once it has heard it.
fn conversation() -> Vec<crate::chat::Event> {
    use crate::chat::{Event, How};
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/tmp/panel-foot-test".into(), ready: true, session: Some("scrim-keyboard-1".into()) },
        Event::User { text: "show me the code".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A change over the panes: a folder that git does not know, which says so and reads nothing away from the window. It has the keyboard. The Sessions card, which the scene opens with, is
/// put away first (his A1089a: it is a layer over the whole window that shuts at a press elsewhere, so a press meant for the Thread or the card would meet it first).
fn open_the_change(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Layer {
    put_the_sessions_card_away(cx, handle, workspace);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.card_peek(Change { path: "notes/".to_string(), mark: files::Mark::Untracked, from: None }, None, window, cx))
    })
    .expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let held = cx.update(|cx| vec![workspace.read(cx).peek_focus.clone()]);
    let layer = Layer { held, stands: |ws| ws.card_peeking() };
    layer.has_the_keyboard(cx, handle, workspace, "the change that is looked at");
    layer
}

/// A file of the project, read in the panel at the right of the tree. The file is not on the disk, which the panel says. It has the keyboard. The Sessions card is put away first, as for
/// the change.
fn open_the_file(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Layer {
    put_the_sessions_card_away(cx, handle, workspace);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let root = ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()).expect("the stand-in tree");
            ws.preview_open(&root.join("a.rs"), window, cx)
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let held = cx.update(|cx| vec![workspace.read(cx).peek_focus.clone()]);
    let layer = Layer { held, stands: |ws| ws.previewing() };
    layer.has_the_keyboard(cx, handle, workspace, "the file that is looked at");
    layer
}

/// A point at the foot of the file that is read in the panel, under what it shows: a part of the file where nothing is drawn, as the middle of the change's card was.
fn foot_of_the_file(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    let seen = spots(cx, handle, "files-read");
    let [x, y, w, h] = *seen.get("files-read").unwrap_or_else(|| panic!("the file is read in the panel: {:?}", seen.keys().collect::<Vec<_>>()));
    (x + w / 2.0, y + h - 40.0)
}

#[gpui_kit::test]
fn the_change_that_is_looked_at_stays_for_a_press_on_it_and_is_put_away_by_esc_and_its_cross_with_the_keyboard_in_the_pane(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    let change = open_the_change(cx, handle, &workspace);
    // A press on it, where nothing is drawn, is not a press that it listens for: it stays, with the keyboard in it.
    press_at(cx, handle, MouseButton::Left, 700.0, 400.0);
    change.has_the_keyboard(cx, handle, &workspace, "the change that is looked at after a press on it");
    press(cx, handle, "escape");
    change.is_gone(cx, handle, &workspace, "Esc in the change that is looked at");
    back_to_the_pane(cx, handle, &workspace);
    let change = open_the_change(cx, handle, &workspace);
    click(cx, handle, "peek-", "peek-close");
    change.is_gone(cx, handle, &workspace, "the cross of the change that is looked at");
}

#[gpui_kit::test]
fn the_file_that_is_looked_at_stays_for_a_press_on_it_and_is_put_away_by_esc_and_its_cross_with_the_keyboard_in_the_pane(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    let file = open_the_file(cx, handle, &workspace);
    // A press on it, where nothing is drawn, is not a press that it listens for to put it away: it stays, with the keyboard in it.
    let (x, y) = foot_of_the_file(cx, handle);
    press_at(cx, handle, MouseButton::Left, x, y);
    file.has_the_keyboard(cx, handle, &workspace, "the file that is looked at after a press on it");
    press(cx, handle, "escape");
    file.is_gone(cx, handle, &workspace, "Esc in the file that is looked at");
    back_to_the_pane(cx, handle, &workspace);
    let file = open_the_file(cx, handle, &workspace);
    click(cx, handle, "preview-", "preview-close");
    file.is_gone(cx, handle, &workspace, "the cross of the file that is looked at");
}

#[gpui_kit::test]
fn the_file_in_the_panel_stays_for_a_press_on_the_thread_and_is_put_away_by_esc_and_its_cross_with_the_keyboard_in_the_pane(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    // Pane 1 is a Thread: what a program that began a conversation tells makes it one.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&conversation(), cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(workspace.read_with(cx, |ws, _| ws.panes[&1].shows_chat()), "pane 1 is a Thread");
    for way in ["escape", "the cross"] {
        let file = open_the_file(cx, handle, &workspace);
        // A press on the Thread, at the left of its pane: the file is in the panel beside it and stays.
        let thread = workspace.read_with(cx, |ws, _| ws.layout.panes.iter().find(|(pane, _)| *pane == 1).map(|(_, rect)| *rect)).expect("the Thread is laid out");
        press_at(cx, handle, MouseButton::Left, thread.x + 60.0, thread.y + 60.0);
        assert!(file.stands(cx, &workspace), "a press on the Thread put the file in the panel away");
        // A press on the file, where nothing is drawn, takes the keyboard back; then it is put away.
        let (x, y) = foot_of_the_file(cx, handle);
        press_at(cx, handle, MouseButton::Left, x, y);
        file.has_the_keyboard(cx, handle, &workspace, "the file in the panel after a press on it");
        if way == "escape" {
            press(cx, handle, "escape");
        } else {
            click(cx, handle, "preview-", "preview-close");
        }
        file.is_gone(cx, handle, &workspace, &format!("{way} in the file in the panel"));
        back_to_the_pane(cx, handle, &workspace);
    }
}
