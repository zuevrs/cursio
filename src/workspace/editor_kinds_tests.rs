//! Which program opens each kind of file (`[editor_kinds]`): the editor the config names for the kind of the file that is opened, and the one editor for every other
//! file and for a folder, as it was. No editor is started (`editor::catching`), and what the machine has is told by the test (`editor::pretend`).

use super::popover_kit::window;
use super::*;
use crate::editor::{self, Editor, Environment, Found, Which};
use gpui_kit::TestAppContext;

/// Editors that are not run, each with a program of its own: what starts says which editor it was.
fn has(editors: &[Editor]) -> Vec<Found> {
    editors.iter().map(|&editor| Found { editor, launcher: PathBuf::from(format!("/fake/{}", editor.word())) }).collect()
}

/// The program that each start of an editor was made with, in order.
fn programs(started: Vec<(PathBuf, Vec<std::ffi::OsString>)>) -> Vec<PathBuf> {
    started.into_iter().map(|(program, _)| program).collect()
}

#[gpui_kit::test]
fn a_file_opens_in_the_editor_the_config_names_for_its_kind_and_every_other_file_in_the_one_editor(cx: &mut TestAppContext) {
    let _machine = editor::pretend(has(&[Editor::Cursor, Editor::VsCode, Editor::Zed]), Environment::Unset);
    let (_guard, _handle, workspace) = window(cx, super::door_tests::quiet_workspace);
    let folder = crate::testkit::scratch::fresh("editor-kinds");
    let (code, notes) = (folder.join("main.rs"), folder.join("notes.md"));
    std::fs::write(&code, "fn main() {}\n").unwrap();
    std::fs::write(&notes, "# notes\n").unwrap();
    let open = |cx: &mut TestAppContext, path: &Path| {
        programs(editor::catching(|| cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_in_editor(Which::Chosen, path.to_path_buf(), Some(1), cx)))).1)
    };
    let said = |cx: &mut TestAppContext, text: &str| cx.update(|cx| workspace.update(cx, |ws, cx| ws.apply_config(&Config::parse(text).expect("a config"), cx)));
    let (zed, vs_code) = (PathBuf::from("/fake/zed"), PathBuf::from("/fake/vscode"));

    // No kind is named: every file goes to the one editor, as it did.
    said(cx, "editor = \"vscode\"\n");
    assert_eq!((open(cx, &code), open(cx, &notes)), (vec![vs_code.clone()], vec![vs_code.clone()]));

    // Rust is named: a Rust file goes to the editor named for it, and nothing else moves.
    said(cx, "editor = \"vscode\"\n[editor_kinds]\nrust = \"zed\"\n");
    assert_eq!(open(cx, &code), vec![zed.clone()], "a Rust file opens in the editor that the config names for Rust");
    assert_eq!(open(cx, &notes), vec![vs_code.clone()], "a kind that names none opens in the one editor");
    assert_eq!(open(cx, &folder), vec![vs_code.clone()], "a folder is no kind of file");

    // The editor named for a kind that is not installed is passed over, as the one editor is when it is not there.
    let _without_zed = editor::pretend(has(&[Editor::Cursor, Editor::VsCode]), Environment::Unset);
    assert_eq!(open(cx, &code), vec![vs_code], "an editor that is not installed is not taken for a kind");
}
