//! The key on "Discard hunk" asks before it throws one piece of a change away, as a click on the button does: the first press turns the button into the question and discards nothing, a press that
//! comes before the question could be read is no answer, and the press after is. A folder of the test's own with real git, the change over the panes, and the press made as the ring of the key makes it.

use super::more_tests::{frame, open, project, scene, Scene};
use super::*;
use gpui_kit::TestAppContext;

fn text_of(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("f.txt")).expect("the file is there")
}

/// The press of the key on the button of the first piece of the change, and the frames after it.
fn key(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.ship_revert_hunk(0, window, cx))).expect("the window is open");
    cx.run_until_parked();
    frame(cx, scene);
}

fn asked(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.workspace.read(cx).files.card.ship.discarding.asked().is_some())
}

#[gpui_kit::test]
fn the_key_on_discard_hunk_asks_first_and_discards_only_on_a_press_that_could_be_read(cx: &mut TestAppContext) {
    let folder = project("revert-key", 6, &[3]);
    let changed = text_of(folder.path());
    assert!(changed.contains("changed 3"), "the piece is there to throw away: {changed}");
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));

    key(cx, &scene);
    assert_eq!(text_of(folder.path()), changed, "the first press only asks");
    assert!(asked(cx, &scene), "and the button is the question");

    // A press that comes at once is part of the same gesture, and nobody has read the question yet.
    key(cx, &scene);
    assert_eq!(text_of(folder.path()), changed, "a press before the question could be read is no answer");

    // The press after the time to read it is the answer: the piece goes, and the rest of the file stays.
    scene.workspace.update(cx, |ws, _| ws.files.card.ship.discarding.age_for_test(Duration::from_secs(1)));
    key(cx, &scene);
    for _ in 0..40 * crate::testkit::slack() as usize {
        if !text_of(folder.path()).contains("changed 3") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        cx.run_until_parked();
        frame(cx, &scene);
    }
    assert!(!text_of(folder.path()).contains("changed 3"), "the second press, once it could be read, discards the piece");
    assert!(!asked(cx, &scene), "and the question is answered");
}
