//! A comment on a line of one project does not put away, unasked, the comments that are written in another (`comment_down`): a review is of one project at a time, and those words are kept
//! nowhere else. The scene is `add_key_tests`': a folder of the test's own with real git and a Thread. The other project's review is put into the window by hand, as it stands after a person
//! wrote it there and looked at another project.

use super::add_key_tests::{Scene, open, project, scene};
use super::sent_notes_tests::write;
use super::*;
use gpui_kit::TestAppContext;

/// What the review of a project that is not the one looked at holds: `waiting` comments that are not on the prompt, and `sent` that are.
fn put_other_review(cx: &mut TestAppContext, scene: &Scene, waiting: usize, sent: usize) {
    let shown = diff::parse("@@ -1,2 +1,2 @@\n-old line\n+new line\n context\n");
    scene.workspace.update(cx, |ws, _| {
        let mut comments = Vec::new();
        for ix in 0..waiting + sent {
            let mut note = diff::Comment::on("README.md", &shown.hunks[0].lines[1], &format!("words {ix}"));
            if ix >= waiting {
                note.hand_over("Alpha", std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000));
            }
            comments.push(note);
        }
        ws.files.card.review = Some(Review { root: PathBuf::from("/elsewhere/project"), comments });
    });
}

/// Where the review stands: the folder that it is of and how many comments it holds, and whether the question of putting them away is asked.
fn standing(cx: &mut TestAppContext, scene: &Scene) -> (Option<(PathBuf, usize)>, bool) {
    scene.workspace.read_with(cx, |ws, _| {
        (ws.files.card.review.as_ref().map(|review| (review.root.clone(), review.comments.len())), ws.closing_pinned.asked() == Some(&OTHER_REVIEW_ASKED))
    })
}

fn looked_at(cx: &mut TestAppContext, scene: &Scene) -> PathBuf {
    scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.as_ref().map(|peek| peek.root.clone())).expect("a change is looked at")
}

#[gpui_kit::test]
fn a_comment_asks_before_it_puts_away_the_comments_that_wait_in_another_project(cx: &mut TestAppContext) {
    let folder = project("other-review-asks");
    let scene = scene(cx, &folder.0);
    open(cx, &scene);
    put_other_review(cx, &scene, 2, 0);
    write(cx, &scene, "changed 5", "words about five");
    assert_eq!(standing(cx, &scene), (Some((PathBuf::from("/elsewhere/project"), 2)), true), "the comments of the other project are where they were, and the question is asked");
    let (writing, typed) = scene.workspace.read_with(cx, |ws, cx| {
        (ws.files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_some()), ws.files.card.field.as_ref().map(|field| field.read(cx).text().to_string()))
    });
    assert!(writing && typed.as_deref() == Some("words about five"), "the words that were typed stay where they are: {typed:?}");

    // The same press, once the question could be read, is the answer.
    scene.workspace.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1)));
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.comment_down(window, cx))).expect("the window is open");
    let here = looked_at(cx, &scene);
    assert_eq!(standing(cx, &scene), (Some((here, 1)), false), "the comment is written, and the ones of the other project are put away");
}

#[gpui_kit::test]
fn a_comment_with_no_words_takes_nothing_away_from_another_project(cx: &mut TestAppContext) {
    let folder = project("other-review-empty");
    let scene = scene(cx, &folder.0);
    open(cx, &scene);
    put_other_review(cx, &scene, 2, 0);
    write(cx, &scene, "changed 5", "");
    assert_eq!(standing(cx, &scene), (Some((PathBuf::from("/elsewhere/project"), 2)), false), "nothing was written, so nothing is asked and nothing goes");
}

#[gpui_kit::test]
fn comments_of_another_project_that_are_on_the_prompt_already_are_not_asked_about(cx: &mut TestAppContext) {
    let folder = project("other-review-sent");
    let scene = scene(cx, &folder.0);
    open(cx, &scene);
    put_other_review(cx, &scene, 0, 2);
    write(cx, &scene, "changed 5", "words about five");
    let here = looked_at(cx, &scene);
    assert_eq!(standing(cx, &scene), (Some((here, 1)), false), "they are on the prompt, so there is nothing to lose with them and the comment goes down at once");
}
