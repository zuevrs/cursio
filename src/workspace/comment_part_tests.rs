//! The part of a picture that the person chose to comment on goes into the draft of the Thread that asked for it (`picture_sheet::put_part`), and into no other. A window of GPUI's test platform with
//! two Threads side by side, told what an agent would say: nothing is started, no web view is made and no dialog of the system is asked. The Thread asks for the sheet as the pill of a page does where
//! there is no web view to point at (`ChatEvent::CommentOn`), and the part is what the sheet says it made (`Cropped`), as it says it before it puts itself away. How a part is dragged out of a
//! picture is read by the tests of the sheet itself (`picture_viewer_sheet`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::Event;
use crate::chat_ui::{ChatEvent, ChatView, Cropped, ThreadPicture};
use crate::inline_media::CHIP_WORDS;
use crate::testkit::steps::{press_keys, settle, with};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::{Path, PathBuf};

/// The Thread that has the keyboard, and the Thread beside it in the same tab.
const FRONT: PaneId = 9861;
const BESIDE: PaneId = 9862;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the program of a pane tells, as the pump of the pane does.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A window with one tab of two Threads side by side, the first with the keyboard.
fn scene(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FRONT, BESIDE], "work", window, cx);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    for pane in [FRONT, BESIDE] {
        let hello = Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("comment-part-{pane}")) };
        tell(cx, &workspace, pane, &[Event::Reset, hello]);
    }
    settle(cx, handle);
    with(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(FRONT, window, cx));
    settle(cx, handle);
    (guard, handle, workspace)
}

fn chat_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread"))
}

fn attached(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).attached())
}

fn draft_text(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.read(cx).draft(cx))
}

/// The words of a draft without the chips that stand in them: what the person wrote.
fn without_chips(draft: &str) -> String {
    draft.replace(CHIP_WORDS, "")
}

fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, words: &str) {
    let chat = chat_of(cx, workspace, pane);
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What was written to the program of a pane: an agent that was sent a message or started would have been.
fn written_to(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).written_bytes())
}

/// What the pane that has the keyboard in the tab in front says, as a note: the words, and whether they are of a fault.
fn note(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&ws.tabs[ws.active].focused].note.as_ref().map(|note| (note.text.clone(), note.bad))
    })
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A picture of the test's own, as the sheet keeps a part: a file with bytes of its own (`tail` makes two parts two files).
fn part(dir: &Path, name: &str, tail: u8) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, [0x89, b'P', b'N', b'G', tail]).expect("a file");
    path
}

fn sheet_is_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).viewer.is_some())
}

/// What the pill of a page does where there is no web view to point at: the Thread of `pane` asks the window to open the sheet of parts on a picture, and a frame is drawn with the sheet in it. The
/// file is not there: the sheet is up all the same, with its note, and the part that a test says the sheet made does not depend on it.
fn ask_from(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::CommentOn(ThreadPicture::file(PathBuf::from("/comment-part-test/none.png"), "")))));
    settle(cx, handle);
}

/// What the sheet does when the person has chosen a part and pressed Attach: the part is a picture of its own, the sheet tells whoever holds it (`Cropped`) and puts itself away.
fn finish_with(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, chosen: &Path) {
    with(cx, handle, workspace, |ws, window, cx| {
        let sheet = ws.viewer.clone().expect("the sheet is up");
        sheet.update(cx, |sheet, cx| {
            cx.emit(Cropped(chosen.to_path_buf()));
            sheet.close(window, cx);
        });
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_part_goes_into_the_draft_of_the_thread_that_asked_and_a_retry_from_the_other_thread_goes_into_the_other(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("comment-part-recipient");
    let (first, second) = (part(&dir, "first.png", 1), part(&dir, "second.png", 2));
    let (_guard, handle, workspace) = scene(cx);
    type_into(cx, handle, &workspace, FRONT, "Make this bigger.");
    type_into(cx, handle, &workspace, BESIDE, "Keep the colours.");
    let sent = (written_to(cx, &workspace, FRONT), written_to(cx, &workspace, BESIDE));

    // The Thread in front asks, and while the sheet is up the keyboard is taken to the Thread beside it (what else brings a pane to the front does that). The part is the asker's all the same.
    ask_from(cx, handle, &workspace, FRONT);
    assert!(sheet_is_up(cx, &workspace), "the sheet is up");
    with(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(BESIDE, window, cx));
    finish_with(cx, handle, &workspace, &first);
    assert!(!sheet_is_up(cx, &workspace), "the sheet puts itself away when it is done");
    assert_eq!(attached(cx, &workspace, FRONT), [text(&first)], "the part is in the draft of the Thread that asked");
    let words = draft_text(cx, &workspace, FRONT);
    assert_eq!(words.matches(CHIP_WORDS).count(), 1, "as one picture in the words: {words:?}");
    assert_eq!(without_chips(&words), "Make this bigger.", "and the words round it are the person's own, with nothing taken from the picture or put in");
    assert!(attached(cx, &workspace, BESIDE).is_empty(), "and in no other Thread");
    assert_eq!(draft_text(cx, &workspace, BESIDE), "Keep the colours.", "the draft of the other is as it was");

    // The person asks again, from the other Thread this time: its draft takes the next part, and the first stays where it went.
    ask_from(cx, handle, &workspace, BESIDE);
    assert!(sheet_is_up(cx, &workspace), "the sheet opens again");
    finish_with(cx, handle, &workspace, &second);
    assert_eq!(attached(cx, &workspace, BESIDE), [text(&second)], "the second part is in the draft of the Thread that asked the second time");
    assert_eq!(without_chips(&draft_text(cx, &workspace, BESIDE)), "Keep the colours.");
    assert_eq!(attached(cx, &workspace, FRONT), [text(&first)], "and the first is where it was, with nothing added to it");
    assert_eq!(without_chips(&draft_text(cx, &workspace, FRONT)), "Make this bigger.");
    assert_eq!((written_to(cx, &workspace, FRONT), written_to(cx, &workspace, BESIDE)), sent, "no agent was sent anything");
}

#[gpui_kit::test]
fn escape_puts_the_sheet_away_with_the_draft_as_it_was_and_nothing_sent(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("comment-part-cancel");
    let kept = dir.join("kept.txt");
    std::fs::write(&kept, "words of kept.txt\n").expect("a file");
    let (_guard, handle, workspace) = scene(cx);
    type_into(cx, handle, &workspace, FRONT, "Make this bigger.");
    let chat = chat_of(cx, &workspace, FRONT);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.attach(std::slice::from_ref(&kept), cx)));
    let draft = (draft_text(cx, &workspace, FRONT), attached(cx, &workspace, FRONT));
    assert_eq!(draft.1, [text(&kept)], "the draft has a file of its own to begin with");
    let (sent, told) = (written_to(cx, &workspace, FRONT), note(cx, &workspace));

    ask_from(cx, handle, &workspace, FRONT);
    assert!(sheet_is_up(cx, &workspace), "the sheet is up");
    press_keys(cx, handle, "escape");
    assert!(!sheet_is_up(cx, &workspace), "Escape puts the sheet away");
    assert_eq!((draft_text(cx, &workspace, FRONT), attached(cx, &workspace, FRONT)), draft, "the draft is as it was, its words and its files");
    assert_eq!(written_to(cx, &workspace, FRONT), sent, "nothing was sent");
    assert_eq!(note(cx, &workspace), told, "and a sheet that was put away is no fault to be told of");
}

#[gpui_kit::test]
fn a_part_for_a_thread_that_was_closed_while_the_sheet_was_up_goes_nowhere_and_the_person_is_told(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("comment-part-closed");
    let chosen = part(&dir, "chosen.png", 4);
    let (_guard, handle, workspace) = scene(cx);
    type_into(cx, handle, &workspace, FRONT, "Make this bigger.");
    type_into(cx, handle, &workspace, BESIDE, "Keep the colours.");
    // The Thread beside is held here, so that what is put into it can be read after the window has let go of it.
    let beside = chat_of(cx, &workspace, BESIDE);
    let (sent, told) = (written_to(cx, &workspace, FRONT), note(cx, &workspace));

    ask_from(cx, handle, &workspace, BESIDE);
    assert!(sheet_is_up(cx, &workspace), "the sheet is up");
    with(cx, handle, &workspace, |ws, window, cx| ws.close_pane_of_test(BESIDE, window, cx));
    settle(cx, handle);
    assert!(cx.update(|cx| !workspace.read(cx).panes.contains_key(&BESIDE)), "the Thread that asked is closed");
    finish_with(cx, handle, &workspace, &chosen);

    assert!(cx.update(|cx| beside.read(cx).attached()).is_empty(), "the part is not put into a Thread that is closed, where nobody would see it");
    assert!(attached(cx, &workspace, FRONT).is_empty(), "and it is not put into the Thread that is left instead, which did not ask");
    assert_eq!(draft_text(cx, &workspace, FRONT), "Make this bigger.", "the draft that is left is as it was");
    assert_ne!(note(cx, &workspace), told, "the person is told that nothing was added");
    assert_eq!(written_to(cx, &workspace, FRONT), sent, "and nothing was sent");
}
