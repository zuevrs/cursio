//! A click on `Add` under a comment that is being written puts the comment down, as Enter does. A hand takes time between the press and the let-go, and a frame is drawn in it: if the press takes
//! the keyboard out of the place of the comment, that frame reads it as the place being left (`card_keep_keyboard`) and the click comes to a comment that is not being written.

use super::more_tests::{Scene, frame, open, project, scene};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{InputEvent as _, TestAppContext};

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

/// The place of the comment under the line that has `needle` in it is opened and `words` are written in it.
fn write_on(cx: &mut TestAppContext, scene: &Scene, needle: &str, words: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let (hunk, line) = line_of(ws, needle);
            ws.comment_on(hunk, line, window, cx);
            let field = ws.files.card.field.clone().expect("the place for the words is there");
            field.update(cx, |field, cx| field.preset(words, window, cx));
        })
    })
    .expect("the window is open");
    frame(cx, scene);
}

/// A press on the control of this name, a frame drawn while it is held, and the let-go: a click as a hand makes it.
fn press_held_a_frame(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    let mut at = None;
    for _ in 0..6 {
        crate::workspace::popover_kit::spots(cx, scene.handle, "peek-comment");
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(scene.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The words of the comments of the review, in the order that they stand.
fn written(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    scene.workspace.read_with(cx, |ws, _| {
        ws.files.card.review.as_ref().map(|review| review.comments.iter().map(|comment| comment.said.clone()).collect()).unwrap_or_default()
    })
}

#[gpui_kit::test]
fn a_click_on_add_puts_the_comment_down_though_a_frame_is_drawn_while_it_is_held(cx: &mut TestAppContext) {
    let folder = project("add-click", 6, &[3]);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    write_on(cx, &scene, "changed 3", "why this one?");
    press_held_a_frame(cx, &scene, "peek-comment-add");
    assert_eq!(written(cx, &scene), vec!["why this one?".to_string()], "the words that were written are the comment of the review");
}

#[gpui_kit::test]
fn a_click_on_cancel_lets_the_comment_go_and_puts_nothing_down(cx: &mut TestAppContext) {
    let folder = project("cancel-click", 6, &[3]);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    write_on(cx, &scene, "changed 3", "not this");
    press_held_a_frame(cx, &scene, "peek-comment-leave");
    assert!(written(cx, &scene).is_empty(), "Cancel puts nothing down");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_none())), "and the place is not being written in any more");
}
