//! Words that were being typed for a comment on a line, and were not put down, are in a file after a pause in the typing (`typed_keep`), and the window that follows a kill gives them back when the
//! line is opened again, as it does after Escape (`unsaid_window_tests`). A kill is stood in for by letting go of the first window with nothing told to it (the files stand as they were), and the
//! second is built over the same project and the same folder of drafts. The scene is `add_key_tests`': a folder of the test's own with real git and a Thread.

use super::add_key_tests::{Scene, frame, open, project, scene};
use super::*;
use crate::scrollsave;
use crate::workspace::typed_keep::unsaid_key;
use gpui_kit::TestAppContext;

fn root_of(cx: &mut TestAppContext, scene: &Scene) -> PathBuf {
    scene.workspace.read_with(cx, |ws, _| ws.files.tree.as_ref().expect("a project is shown").root().to_path_buf())
}

/// The pause of the typing goes by, with frames of the window that see it go: what a window is to write by itself is written.
fn rest(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_millis(400));
        frame(cx, scene);
    }
}

/// The place of the comment is opened under the line that has `needle` in it, and what stands in it afterwards is told: `words` are typed there first where there are some, and not put down.
pub(super) fn typed_in_the_place(cx: &mut TestAppContext, scene: &Scene, needle: &str, words: Option<&str>) -> String {
    let at = cx
        .update_window(scene.handle, |_, window, cx| {
            scene.workspace.update(cx, |ws, cx| {
                let (hunk, line) = {
                    let peek = ws.files.card.peek.as_ref().expect("a change is looked at");
                    let Looked::Shown(shown) = &peek.state else { panic!("the change is shown") };
                    shown
                        .hunks
                        .iter()
                        .enumerate()
                        .find_map(|(at, hunk)| hunk.lines.iter().position(|line| line.text.contains(needle)).map(|place| (at, place)))
                        .expect("the line is in the change")
                };
                ws.comment_on(hunk, line, window, cx);
                let field = ws.files.card.field.clone().expect("the place for the words is there");
                if let Some(words) = words {
                    field.update(cx, |field, cx| field.preset(words, window, cx));
                }
                field.read(cx).text().to_string()
            })
        })
        .expect("the window is open");
    frame(cx, scene);
    at
}

#[gpui_kit::test]
fn words_that_were_being_typed_for_a_line_are_back_under_it_in_the_window_that_follows_a_kill(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-unsaid");
    let folder = project("typed-unsaid");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    // The words are in the place of the comment and were not put down (no Enter, no Add): the window dies there.
    typed_in_the_place(cx, &first, "changed 5", Some("a comment that nobody put down"));
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(scrollsave::draft_path(drafts.path(), &unsaid_key("", &root)).exists(), "the words are in a file after the pause");
    drop(first);

    let second = scene(cx, &folder.0);
    frame(cx, &second);
    open(cx, &second);
    assert!(second.workspace.read_with(cx, |ws, _| ws.files.card.review.is_none()), "the words are no comment of the review");
    assert_eq!(typed_in_the_place(cx, &second, "line 6", None), "", "another line has none of them");
    assert_eq!(typed_in_the_place(cx, &second, "changed 5", None), "a comment that nobody put down", "under its own line they are back");
}

#[gpui_kit::test]
fn words_that_were_put_down_are_not_kept_as_unsaid_and_leave_no_file(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("typed-window-unsaid-down");
    let folder = project("typed-unsaid-down");
    let first = scene(cx, &folder.0);
    open(cx, &first);
    typed_in_the_place(cx, &first, "changed 5", Some("half of it"));
    let root = root_of(cx, &first);
    rest(cx, &first);
    assert!(scrollsave::draft_path(drafts.path(), &unsaid_key("", &root)).exists());
    // The words are put down, as Enter does it: they are a comment of the review now, and nothing is left unsaid.
    cx.update_window(first.handle, |_, window, cx| first.workspace.update(cx, |ws, cx| ws.comment_down(window, cx))).expect("the window is open");
    rest(cx, &first);
    assert!(!scrollsave::draft_path(drafts.path(), &unsaid_key("", &root)).exists(), "put down, the words are the review's and the file of what is unsaid goes");
}
