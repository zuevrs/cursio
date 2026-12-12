//! The words typed in the Sessions panel look through every project (`session_wide`): the sessions that they find in the folders of other projects join the rows of the project and say which
//! project they were in, and when the words are taken back the list is the project's own again. The window is a real one, with the real input path; what a read of every folder tells is set by hand.

use super::session_archive_tests::{ROOT, described, line_of, panel, past, settle};
use super::*;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A folder that is no part of the project the panel is of. It need not exist: nothing here goes back to a session.
#[cfg(not(windows))]
const OTHER: &str = "/tmp/sessions-wide-other-project";
#[cfg(windows)]
const OTHER: &str = r"C:\tmp\sessions-wide-other-project";

/// Words typed in the field of the head, as the person's own: the list is asked again by the frame that follows.
fn type_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    // The field is made with the first frame of the panel.
    crate::workspace::popover_kit::spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset(words, window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// The rows of the sessions that are over, as the dump tells them.
fn rows_of(out: &str) -> Vec<&str> {
    out.lines().filter(|line| line.starts_with("session ")).collect()
}

/// A session of the other project, as a read of every folder tells it.
fn elsewhere(id: &str, title: &str, minutes: u64) -> sessions::Past {
    sessions::Past { cwd: PathBuf::from(OTHER), ..past(id, title, minutes) }
}

#[gpui_kit::test]
fn words_typed_in_the_panel_find_sessions_of_other_projects_and_say_which_project(cx: &mut TestAppContext) {
    let own = past("wide-own-1", "Fix the loader", 30);
    let (_guard, handle, view) = panel(cx, 244.0, vec![own.clone(), past("wide-own-2", "Write the changelog", 60)]);
    // What a read of every folder tells: the sessions of the project again, and the ones of another project.
    let read = vec![own, elsewhere("wide-other-1", "Fix the importer", 40), elsewhere("wide-other-2", "Tune the build", 50)];
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.set_test_wide(PathBuf::from(ROOT), read);
            cx.notify();
        })
    });
    settle(cx, handle);

    let out = described(cx, &view);
    assert_eq!(rows_of(&out).len(), 2, "nothing typed: the list of the project, whatever else was read: {out}");
    assert!(!out.contains("Fix the importer"), "{out}");

    type_in_the_field(cx, handle, &view, "fix");
    let out = described(cx, &view);
    assert_eq!(rows_of(&out).len(), 2, "the session of the project that answers and the one of the other project, none of them twice: {out}");
    assert!(!line_of(&out, "Fix the loader").contains("sessions-wide-other-project"), "{out}");
    assert!(line_of(&out, "Fix the importer").contains("sessions-wide-other-project"), "the row of the other project says which project it was in: {out}");
    assert!(!out.contains("Tune the build"), "a session that the words do not answer is no row, whatever project it was in: {out}");

    // Words that only the project's own sessions answer.
    type_in_the_field(cx, handle, &view, "changelog");
    let out = described(cx, &view);
    assert_eq!(rows_of(&out).len(), 1, "{out}");
    assert!(out.contains("Write the changelog") && !out.contains("Fix the importer"), "{out}");

    // The words are taken back: the list is the project's again.
    type_in_the_field(cx, handle, &view, "");
    let out = described(cx, &view);
    assert_eq!(rows_of(&out).len(), 2, "{out}");
    assert!(!out.contains("Fix the importer"), "{out}");
}
