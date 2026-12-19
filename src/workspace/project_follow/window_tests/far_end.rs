//! The window of a Computer whose far end is the real one (`testkit::far_computer::serving_here`) while one folder of its disk does not answer (`testkit::disk_watch::Watch::stalling`): the other
//! Projects go on showing what is true, the stalled one keeps what it had and shows its Project once it answers, and a pane that went to another Project is not touched by what the stalled folder
//! says late. The folders are real ones that the test makes in this machine's temporary folder; no other computer is reached.

use super::*;
use crate::testkit::disk_watch::Watch;
use crate::testkit::far_computer::serving_here;
use crate::testkit::scratch;

/// A project of the test's own: a folder that is on `branch`.
fn project_on(base: &Path, name: &str, branch: &str) -> PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    dir
}

/// The program of a pane went to `folder` (its shell says so with a title), and the window looks at once.
fn go_to(cx: &mut TestAppContext, scene: &Scene, place: usize, folder: &Path) {
    cx.update(|cx| {
        scene.2.update(cx, |ws, cx| {
            ws.panes[&pane_at(place)].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.to_path_buf()));
        })
    });
    title_changed(cx, scene);
}

#[gpui_kit::test]
fn a_folder_of_the_far_end_that_does_not_answer_leaves_the_other_projects_alive_and_is_followed_again_when_it_answers(cx: &mut TestAppContext) {
    let base = scratch::fresh("far-stalled-window");
    let (fast, second, stuck) = (project_on(&base, "fast", "main"), project_on(&base, "second", "release"), project_on(&base, "stuck", "dev"));
    let (fast_text, second_text, stuck_text) = (crate::far::text_of(&fast), crate::far::text_of(&second), crate::far::text_of(&stuck));
    // The folder of the third pane does not answer. The far end lets go of it after a moment that the test can wait for (the real one is a second).
    let stall = Watch::stalling(&stuck);
    crate::testkit::far::stalled::quickly(&stuck_text, Duration::from_millis(300));
    let scene = open(cx, serving_here(), &[(fast_text.as_str(), Some("stale")), (second_text.as_str(), Some("stale")), (stuck_text.as_str(), Some("old"))]);
    frame(cx, &scene);
    until(cx, "the ready Projects showed their branch", |cx| branch_of(cx, &scene, 0).as_deref() == Some("main") && branch_of(cx, &scene, 1).as_deref() == Some("release"));
    assert_eq!(branch_of(cx, &scene, 2).as_deref(), Some("old"), "the stalled folder keeps the branch it had");
    // The far end said that the folder does not answer, and the window is not left waiting for it for the time of its own patience.
    until(cx, "the window stopped waiting for the stalled folder", |cx| !waiting(cx, &scene));
    assert_eq!(branch_of(cx, &scene, 2).as_deref(), Some("old"), "a question that ended with no project leaves what was there");
    stall.until_held(1);
    // The other Projects go on being followed while that folder is stuck, and the stuck folder, asked again at each look, holds the one call that it held.
    std::fs::write(fast.join(".git/HEAD"), "ref: refs/heads/next\n").unwrap();
    clock_look(cx, &scene);
    until(cx, "the changed branch of a ready Project came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("next"));
    assert_eq!(branch_of(cx, &scene, 1).as_deref(), Some("release"));
    assert_eq!(branch_of(cx, &scene, 2).as_deref(), Some("old"), "still what it had: the folder has said nothing");
    assert_eq!(stall.stalled_calls(), 1, "asking the stuck folder again does not hold more of the far end");
    // A pane of the stuck folder goes to another Project: it shows the Project it is in, whatever the stuck folder says.
    go_to(cx, &scene, 2, &second);
    until(cx, "the pane that left the stuck folder shows the Project it is in", |cx| branch_of(cx, &scene, 2).as_deref() == Some("release"));
    // The stall ends and the far end learns what the folder said, late. The pane that is in another Project is not touched by it.
    stall.open();
    quiet_for(cx, Duration::from_millis(400));
    clock_look(cx, &scene);
    quiet_for(cx, Duration::from_millis(200));
    assert_eq!(branch_of(cx, &scene, 2).as_deref(), Some("release"), "a pane in another Project keeps that Project when the folder it left answers");
    assert_eq!(branch_of(cx, &scene, 0).as_deref(), Some("next"));
    // A pane that goes back to the folder, which answers again, shows its Project.
    go_to(cx, &scene, 2, &stuck);
    until(cx, "the pane that went back to the folder shows its Project", |cx| branch_of(cx, &scene, 2).as_deref() == Some("dev"));
    until(cx, "the window stopped waiting", |cx| !waiting(cx, &scene));
}
