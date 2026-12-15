//! Words typed for a comment and let go of with Escape come back when their line is opened again, and they are not a comment of the review until they are put down. A folder of the test's own with real
//! git, the change over the panes; the place of the comment is opened, written in and let go of as the keys and the clicks of a person do it.

use super::more_tests::{Scene, frame, open, project, scene};
use super::*;
use gpui_kit::TestAppContext;

/// The hunk and the line in it of the line of the change that has `needle` in it.
fn line_of(ws: &Workspace, needle: &str) -> (usize, usize) {
    let peek = ws.files.card.peek.as_ref().expect("a change is looked at");
    let Looked::Shown(shown) = &peek.state else { panic!("the change is shown") };
    shown
        .hunks
        .iter()
        .enumerate()
        .find_map(|(at, hunk)| hunk.lines.iter().position(|line| line.text.contains(needle)).map(|place| (at, place)))
        .expect("the line is in the change")
}

/// Opens the place of the comment under the line that has `needle` in it and says what stands in it. With `typed`, words are put there and the place is let go of, as Escape does.
fn opened(cx: &mut TestAppContext, scene: &Scene, needle: &str, typed: Option<&str>) -> String {
    let at_open = cx
        .update_window(scene.handle, |_, window, cx| {
            scene.workspace.update(cx, |ws, cx| {
                let (hunk, line) = line_of(ws, needle);
                ws.comment_on(hunk, line, window, cx);
                let field = ws.files.card.field.clone().expect("the place for the words is there");
                let at_open = field.read(cx).text().to_string();
                if let Some(words) = typed {
                    field.update(cx, |field, cx| field.preset(words, window, cx));
                    ws.comment_leave(window, cx);
                }
                at_open
            })
        })
        .expect("the window is open");
    frame(cx, scene);
    at_open
}

/// The words written on the line that has `needle` in it are put down, as Enter does it.
fn put_down(cx: &mut TestAppContext, scene: &Scene, needle: &str, words: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let (hunk, line) = line_of(ws, needle);
            ws.comment_on(hunk, line, window, cx);
            let field = ws.files.card.field.clone().expect("the place for the words is there");
            field.update(cx, |field, cx| field.preset(words, window, cx));
            ws.comment_down(window, cx);
        })
    })
    .expect("the window is open");
    frame(cx, scene);
}

/// The words of the comments of the review, in the order that they stand.
fn written(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    scene.workspace.read_with(cx, |ws, _| {
        ws.files.card.review.as_ref().map(|review| review.comments.iter().map(|comment| comment.said.clone()).collect()).unwrap_or_default()
    })
}

#[gpui_kit::test]
fn words_that_were_let_go_of_come_back_when_their_line_is_opened_again(cx: &mut TestAppContext) {
    let folder = project("unsaid-back", 6, &[3]);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(opened(cx, &scene, "changed 3", Some("why this one?")), "", "the line has nothing written yet");
    assert_eq!(opened(cx, &scene, "line 4", None), "", "another line has words of its own, and these are not on it");
    assert_eq!(opened(cx, &scene, "changed 3", None), "why this one?", "the words that were let go of are back under their line");
    assert!(written(cx, &scene).is_empty(), "and they were never a comment of the review");
}

#[gpui_kit::test]
fn words_typed_over_a_written_comment_are_kept_apart_from_it(cx: &mut TestAppContext) {
    let folder = project("unsaid-over", 6, &[3]);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    put_down(cx, &scene, "changed 3", "written");
    assert_eq!(opened(cx, &scene, "changed 3", Some("written, and more")), "written");
    assert_eq!(opened(cx, &scene, "line 4", None), "");
    assert_eq!(opened(cx, &scene, "changed 3", None), "written, and more", "the words that were typed over it are back");
    assert_eq!(written(cx, &scene), vec!["written".to_string()], "the review holds what was put down until the new words are");
}
