//! A capture of the window in front is put on the line of the Thread that has the focus as a card that goes along with the next message, and the agent is told nothing (b2604, a): the
//! way in is `Workspace::show_agent`, which the key of pointing at the screen uses, and the capture is the same kind of picture, kept in a folder of its own.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::window_capture::{self, StandIn};
use gpui_kit::TestAppContext;

/// What a program that began a conversation would have told: the pane shows a Thread.
fn a_conversation(pane: PaneId) -> [crate::chat::Event; 2] {
    [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("capture-test-{pane}")) },
    ]
}

/// One tab, a shell beside a Thread: the Thread is the only agent there is, so the picture goes to it with no list to pick from.
fn one_tab(cx: &mut TestAppContext, base: PaneId) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>, PaneId) {
    let (shell, thread) = (base + 1, base + 2);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[shell, thread], "one", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
    });
    cx.run_until_parked();
    (guard, handle, workspace, thread)
}

#[gpui_kit::test]
fn a_capture_is_a_card_in_the_draft_of_the_thread_and_nothing_is_said_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, thread) = one_tab(cx, 60);
    let folder = crate::testkit::scratch::Scratch::new("capture-draft");
    let into = folder.join("captures").join(window_capture::picture_name(1_795_000_000, 1));
    let shot = window_capture::capture_front(&StandIn::sample(), &into, true).expect("a capture of the stand-in screen");
    crate::chat_ui::ChatView::forget_told();
    let shown = cx
        .update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| ws.show_agent_with(&crate::region::typed(&shot.path), &shot.path, Some(shot.about.clone()), false, window, cx))
        })
        .expect("the window is open");
    assert!(matches!(shown, Shown::Agent(_)), "the Thread has it: {shown:?}");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let chat = ws.panes[&thread].chat.as_ref().expect("the Thread").read(cx);
        let attached = chat.attached();
        assert_eq!(attached.len(), 2, "the capture is a card of the message that is being written, and the window is the chip beside it: {attached:?}");
        assert_eq!(attached[0], shot.path.to_string_lossy());
        // The name of the file is read from the path as a path (`file_name`) and not looked for in its text after a `/`: a path on Windows has `\` there.
        let name = std::path::Path::new(&attached[1]).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        assert!(attached[1].starts_with(&*crate::chat::context_dir().to_string_lossy()) && name.starts_with("window-"), "the chip is a file of the folder of the chips: {attached:?}");
        assert_eq!(chat.chips(), ["window: Notes \u{b7} Shopping list"], "called by the app and the title of the window that the key took");
        // The words of the window were asked for, and they are in the file under the chip, which is what the agent reads of it.
        let under = std::fs::read_to_string(&attached[1]).expect("the file under the chip");
        assert!(under.contains("App: Notes") && under.contains("Window title: Shopping list") && under.contains("Milk\nEggs\nBread"), "{under}");
        assert!(chat.draft(cx).trim().is_empty(), "and no path of it is in the words: {:?}", chat.draft(cx));
        let note = ws.panes[&thread].note.as_ref().map(|note| note.text.clone());
        assert_eq!(note.as_deref(), Some("Picture attached to the message: say what about it"));
    });
    assert!(crate::chat_ui::ChatView::said_so().is_empty(), "nothing was told to the agent: {:?}", crate::chat_ui::ChatView::said_so());
    assert!(shot.path.exists(), "the capture waits on the disk for as long as the card holds it");
}
