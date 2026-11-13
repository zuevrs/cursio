//! The editor that a door to the editor started last (`editor_door.rs`): Auto takes it first, and the layout file keeps it and not the config.
//! No editor is started (`editor::catching`), and what the machine has and what its environment says is told by the test (`editor::pretend`).

use super::popover_kit::window;
use super::*;
use crate::editor::{self, Chosen, Editor, Environment, Found, Which};
use gpui_kit::TestAppContext;

/// Editors that are not run: only what they are asked is looked at.
fn has(editors: &[Editor]) -> Vec<Found> {
    editors.iter().map(|&editor| Found { editor, launcher: PathBuf::from("/usr/bin/true") }).collect()
}

/// The editor that the chosen door means in this window now.
fn chosen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<Editor> {
    cx.update(|cx| match editor::choose(Which::Chosen, workspace.read(cx).editor_ask(), &editor::found()) {
        Chosen::Is(have) => Some(have.editor),
        Chosen::Absent(_) | Chosen::Nobody => None,
    })
}

fn kept(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| workspace.read(cx).state(cx).last_editor)
}

#[gpui_kit::test]
fn the_editor_a_door_started_is_the_one_auto_takes_from_then_on_and_the_layout_keeps_its_word(cx: &mut TestAppContext) {
    let _machine = editor::pretend(has(&[Editor::Cursor, Editor::VsCode, Editor::Zed]), Environment::Unset);
    let (_guard, _handle, workspace) = window(cx, super::door_tests::quiet_workspace);
    let folder = crate::testkit::scratch::fresh("editor-last");
    let open = |cx: &mut TestAppContext, which: Which| {
        editor::catching(|| cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_in_editor(which, folder.clone(), None, cx)))).1
    };
    assert_eq!((chosen(cx, &workspace), kept(cx, &workspace)), (Some(Editor::Cursor), None), "nothing was opened yet: the first that is installed");
    // The door of Zed starts Zed, and the chosen door is Zed's from now on, and the layout file has the word.
    assert_eq!(open(cx, Which::Is(Editor::Zed)).len(), 1);
    assert_eq!((chosen(cx, &workspace), kept(cx, &workspace)), (Some(Editor::Zed), Some("zed".to_string())));
    assert_eq!(open(cx, Which::Chosen), vec![(PathBuf::from("/usr/bin/true"), vec![folder.clone().into_os_string()])], "Open in Editor starts the last one");
    // A door that started nothing remembers nothing (Xcode is not installed here).
    assert!(open(cx, Which::Is(Editor::Xcode)).is_empty());
    assert_eq!(chosen(cx, &workspace), Some(Editor::Zed));
    // A word of the config is before it; `auto` is the key left out.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.editor = Some("vscode".to_string())));
    assert_eq!(chosen(cx, &workspace), Some(Editor::VsCode), "the person's word beats the last one");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.editor = Some("auto".to_string())));
    assert_eq!(chosen(cx, &workspace), Some(Editor::Zed));
    // The memory is not the config: the config's `editor` is as it was.
    assert_eq!(cx.update(|cx| workspace.read(cx).config.editor.clone()), Some("auto".to_string()));
}

#[gpui_kit::test]
fn an_editor_that_goes_off_the_machine_is_passed_over_and_the_environment_is_after_the_last_one(cx: &mut TestAppContext) {
    let _machine = editor::pretend(has(&[Editor::Cursor, Editor::Zed]), Environment::Is(Editor::Zed, "EDITOR"));
    let (_guard, _handle, workspace) = window(cx, super::door_tests::quiet_workspace);
    assert_eq!(chosen(cx, &workspace), Some(Editor::Zed), "$EDITOR names Zed, and it is installed");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.last_editor = Some(Editor::Cursor)));
    assert_eq!(chosen(cx, &workspace), Some(Editor::Cursor), "the one opened last is before the environment");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.last_editor = Some(Editor::Xcode)));
    assert_eq!(chosen(cx, &workspace), Some(Editor::Zed), "an editor that is not installed any more is not taken");
}
