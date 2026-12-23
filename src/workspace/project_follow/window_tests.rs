//! The window of a Computer whose folders answer one by one (`testkit::far_computer`, the real `Far` over pipes): while one folder stalls, the folders that are ready show their
//! project at once and can be chosen, the stalled one keeps the branch it had and is asked again when its question ended, and an answer that comes late changes nothing that is
//! not its own. The folders are made up (`/srv/...`) and the Computer is a stand-in in this process: no program runs, no disk of this machine is read, no network is used. The tests of `far_end` are the one
//! exception: their far end is the real one, and it reads folders that the test made for itself in the temporary folder.

use super::*;
use crate::far::Far;
use crate::testkit::far_computer::{FolderComputer, Say, When};
use crate::testkit::slack_for;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::strip_scope::Target;
use crate::workspace::strip_scope_tests::{Scene, pick, scope_of, with};
use gpui_kit::TestAppContext;
use std::sync::Arc;
use std::time::Duration;

const FAST: &str = "/srv/fast";
const SECOND: &str = "/srv/second";
const SLOW: &str = "/srv/slow";

/// The pane of the folder at `place` in `open`'s list.
fn pane_at(place: usize) -> PaneId {
    100 + place as PaneId
}

/// A window of the Computer `far`, with a tab for each folder that is named, each in front of a stand-in pane whose shell is in that folder. A folder that has a branch in the list
/// was a project of the window before (its pane knows it and the list of recent projects has it), and a folder that has none is looked at for the first time.
fn open(cx: &mut TestAppContext, far: Arc<Far>, folders: &[(&str, Option<&str>)]) -> Scene {
    // The real reader of Far wakes this window from its own thread, outside the test executor.
    cx.executor().allow_parking();
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                for (place, (folder, _)) in folders.iter().enumerate() {
                    tab_of(&mut ws, &[pane_at(place)], folder, window, cx);
                }
                ws.active = 0;
                ws.machine = Some("devbox".to_string());
                ws.far = Some(far);
                ws
            })
        })
        .expect("a window")
    });
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let mut known = Vec::new();
            for (place, (folder, branch)) in folders.iter().enumerate() {
                let pane = pane_at(place);
                ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from(folder)));
                if let Some(branch) = branch {
                    ws.panes.get_mut(&pane).expect("the pane").project = Some(Found::new(PathBuf::from(folder), Some(branch.to_string())));
                    known.push(PathBuf::from(folder));
                }
            }
            ws.projects.recents = projects::Recents::new(&known);
            // Nothing has been looked at yet: the first frame asks for every folder.
            ws.projects.at = None;
            ws.projects.reading = None;
        })
    });
    (guard, handle, view)
}

/// The window draws a frame: it looks at its folders when it has to.
fn frame(cx: &mut TestAppContext, scene: &Scene) {
    cx.update(|cx| scene.2.update(cx, |ws, cx| ws.follow_projects(cx)));
    cx.run_until_parked();
}

/// The clock of the window comes to the next look, as it does every second and a half, and a frame follows.
fn clock_look(cx: &mut TestAppContext, scene: &Scene) {
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.projects.at = Instant::now().checked_sub(Duration::from_secs(5))));
    frame(cx, scene);
}

/// The title of a terminal changed, which is how a program tells that it went to another folder: the window is to look at once.
fn title_changed(cx: &mut TestAppContext, scene: &Scene) {
    cx.update(|cx| scene.2.update(cx, |ws, _| ws.projects.at = None));
    frame(cx, scene);
}

fn until(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    let until = Instant::now() + slack_for(Duration::from_secs(10));
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Time passes where the window does not look: a negative needs a moment in which what must not happen could have.
fn quiet_for(cx: &mut TestAppContext, how_long: Duration) {
    std::thread::sleep(slack_for(how_long));
    cx.run_until_parked();
}

fn branch_of(cx: &mut TestAppContext, scene: &Scene, place: usize) -> Option<String> {
    cx.update(|cx| scene.2.read(cx).panes[&pane_at(place)].project.as_ref().and_then(|found| found.branch.clone()))
}

fn waiting(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.2.read(cx).projects.reading.is_some())
}

/// A Computer with two folders: the first answers at once, the second when `slow_when` says.
fn two_folders(fast: Say, slow: Say, slow_when: When) -> FolderComputer {
    FolderComputer::new().folder(FAST, fast, When::AtOnce).folder(SLOW, slow, slow_when)
}

#[gpui_kit::test]
fn a_ready_folder_shows_its_project_at_once_while_a_stalled_one_keeps_what_it_had_and_is_asked_once(cx: &mut TestAppContext) {
    let computer = two_folders(Say::project(FAST, "main"), Say::project(SLOW, "dev"), When::Held);
    let scene = open(cx, computer.far(), &[(FAST, Some("stale")), (SLOW, Some("old"))]);
    frame(cx, &scene);
    until(cx, "the ready folder's project came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("main"));
    assert_eq!(branch_of(cx, &scene, 1).as_deref(), Some("old"), "the stalled folder keeps the branch it had");
    assert!(waiting(cx, &scene), "the window knows that a folder has not answered");
    let refreshing = |cx: &mut TestAppContext, place| cx.update(|cx| scene.2.read(cx).branch_refreshing(place, cx));
    // The looks that follow while the folder is still out do not ask it again.
    for _ in 0..3 {
        clock_look(cx, &scene);
        quiet_for(cx, Duration::from_millis(60));
    }
    assert_eq!(computer.times_asked(SLOW), 1, "a folder with a question out is not asked again");
    assert_eq!(branch_of(cx, &scene, 1).as_deref(), Some("old"));
    assert!(refreshing(cx, 1), "the previous branch is marked as still being refreshed");
    assert!(!refreshing(cx, 0), "a slow neighbour never marks the ready branch");
    computer.release(SLOW);
    until(cx, "the stalled folder's answer came", |cx| branch_of(cx, &scene, 1).as_deref() == Some("dev"));
    assert!(!refreshing(cx, 1), "the mark ends with the read");
    assert_eq!(branch_of(cx, &scene, 0).as_deref(), Some("main"), "the late answer changed no other project");
    until(cx, "the window stopped waiting", |cx| !waiting(cx, &scene));
}

#[gpui_kit::test]
fn a_ready_project_can_be_chosen_and_the_strip_follows_it_while_another_folder_is_out(cx: &mut TestAppContext) {
    let computer = two_folders(Say::project(FAST, "main"), Say::project(SLOW, "dev"), When::Held).folder(SECOND, Say::project(SECOND, "release"), When::AtOnce);
    let scene = open(cx, computer.far(), &[(FAST, None), (SECOND, None), (SLOW, Some("old"))]);
    frame(cx, &scene);
    until(cx, "the ready folders were looked at", |cx| {
        cx.update(|cx| {
            let ws = scene.2.read(cx);
            ws.tab_root_at(0).as_deref() == Some(Path::new(FAST)) && ws.tab_root_at(1).as_deref() == Some(Path::new(SECOND))
        })
    });
    assert!(waiting(cx, &scene), "the third folder has not answered");
    // The list of projects says what each is on: the ready ones their branch, the stalled one the branch it had.
    let rows: Vec<(PathBuf, String, bool)> = cx.update(|cx| {
        scene
            .2
            .read(cx)
            .project_entries(cx)
            .into_iter()
            .filter_map(|(entry, open)| match entry.choice {
                crate::palette::Choice::Project(root) => Some((root, entry.detail.unwrap_or_default(), open)),
                _ => None,
            })
            .collect()
    });
    for (root, branch) in [(FAST, "main"), (SECOND, "release"), (SLOW, "old")] {
        let row = rows.iter().find(|(shown, _, _)| shown == Path::new(root));
        assert!(row.is_some_and(|(_, detail, open)| detail.contains(branch) && *open), "{root} is listed with {branch} and a tab: {rows:?}");
    }
    // Choosing a ready project brings its tab to the front.
    with(cx, scene.1, &scene.2, |ws, window, cx| ws.open_project(PathBuf::from(SECOND), false, window, cx));
    assert_eq!(cx.update(|cx| scene.2.read(cx).active), 1, "the tab of the chosen project is in front");
    // The strip's chip names a project, and it goes where the front tab goes.
    pick(cx, scene.1, &scene.2, Target::Project(PathBuf::from(FAST)));
    assert_eq!(scope_of(cx, &scene.2).as_deref(), Some(Path::new(FAST)));
    with(cx, scene.1, &scene.2, |ws, window, cx| ws.select_tab_at(1, window, cx));
    cx.update(|cx| scene.2.update(cx, |ws, cx| ws.settle_scope(cx)));
    assert_eq!(scope_of(cx, &scene.2).as_deref(), Some(Path::new(SECOND)), "the scope follows the tab that was chosen, though a folder is still out");
    assert!(waiting(cx, &scene));
}

#[gpui_kit::test]
fn a_stalled_folder_is_asked_again_when_its_question_ended_and_shows_its_answer_when_it_comes(cx: &mut TestAppContext) {
    let computer = two_folders(Say::project(FAST, "main"), Say::project(SLOW, "dev"), When::Held);
    let scene = open(cx, computer.far_within(slack_for(Duration::from_millis(400))), &[(FAST, Some("stale")), (SLOW, Some("old"))]);
    frame(cx, &scene);
    until(cx, "the ready folder's project came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("main"));
    until(cx, "the window gave up waiting for the stalled folder", |cx| !waiting(cx, &scene));
    assert_eq!(branch_of(cx, &scene, 1).as_deref(), Some("old"), "what a question that ended with no answer leaves is what was there");
    assert_eq!(computer.times_asked(SLOW), 1);
    // The next look asks it again, and it is the only folder out that is waited for.
    clock_look(cx, &scene);
    until(cx, "the stalled folder was asked again", |_| computer.times_asked(SLOW) == 2);
    assert!(waiting(cx, &scene));
    computer.release(SLOW);
    until(cx, "the stalled folder's answer came", |cx| branch_of(cx, &scene, 1).as_deref() == Some("dev"));
    assert_eq!(branch_of(cx, &scene, 0).as_deref(), Some("main"));
    until(cx, "the window stopped waiting", |cx| !waiting(cx, &scene));
}

#[gpui_kit::test]
fn answers_of_the_computer_that_was_left_change_no_project_of_the_new_one(cx: &mut TestAppContext) {
    let old = two_folders(Say::project(FAST, "old-main"), Say::project(SLOW, "old-dev"), When::Held);
    let new = two_folders(Say::project(FAST, "new-main"), Say::project(SLOW, "new-dev"), When::Held);
    let old_far = old.far();
    let scene = open(cx, old_far.clone(), &[(FAST, None), (SLOW, Some("kept"))]);
    frame(cx, &scene);
    until(cx, "the old Computer's ready folder came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("old-main"));
    // The window is given another Computer while a question of the first is out. A redraw can ask the second immediately. Hold its reply until the first has answered.
    with(cx, scene.1, &scene.2, |ws, _, _| ws.far = Some(new.far()));
    old.release(SLOW);
    old.wait_answered(SLOW);
    quiet_for(cx, Duration::from_millis(60));
    assert_eq!(branch_of(cx, &scene, 1).as_deref(), Some("kept"), "a late answer of the Computer that was left is nobody's");
    clock_look(cx, &scene);
    until(cx, "the new Computer was asked", |_| new.times_asked(SLOW) > 0);
    new.release(SLOW);
    until(cx, "the new Computer's answers came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("new-main") && branch_of(cx, &scene, 1).as_deref() == Some("new-dev"));
    until(cx, "the window stopped waiting", |cx| !waiting(cx, &scene));
    drop(old_far);
}

#[gpui_kit::test]
fn an_answer_of_the_computer_that_was_left_comes_after_the_new_ones_and_changes_nothing(cx: &mut TestAppContext) {
    let old = two_folders(Say::project(FAST, "old-main"), Say::project(SLOW, "old-dev"), When::Held);
    let new = two_folders(Say::project(FAST, "new-main"), Say::project(SLOW, "new-dev"), When::AtOnce);
    let old_far = old.far();
    let scene = open(cx, old_far.clone(), &[(FAST, None), (SLOW, Some("kept"))]);
    frame(cx, &scene);
    until(cx, "the old Computer's ready folder came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("old-main"));
    with(cx, scene.1, &scene.2, |ws, _, _| ws.far = Some(new.far()));
    clock_look(cx, &scene);
    until(cx, "the new Computer's answers came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("new-main") && branch_of(cx, &scene, 1).as_deref() == Some("new-dev"));
    // Now the first Computer's folder answers, after the second has said everything.
    old.release(SLOW);
    old.wait_answered(SLOW);
    quiet_for(cx, Duration::from_millis(60));
    assert_eq!(branch_of(cx, &scene, 0).as_deref(), Some("new-main"));
    assert_eq!(branch_of(cx, &scene, 1).as_deref(), Some("new-dev"), "the late answer from the other Computer did not change the project");
    assert!(!waiting(cx, &scene));
    // And the window still looks: a folder of the new Computer that changes its branch shows it.
    new.answer_with(FAST, Say::project(FAST, "new-next"));
    clock_look(cx, &scene);
    until(cx, "the new branch came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("new-next"));
    drop(old_far);
}

#[gpui_kit::test]
fn a_look_that_a_person_asked_for_does_not_ask_the_ready_folders_again_and_again_while_one_is_out(cx: &mut TestAppContext) {
    let computer = two_folders(Say::project(FAST, "main"), Say::project(SLOW, "dev"), When::Held);
    let scene = open(cx, computer.far(), &[(FAST, Some("stale")), (SLOW, Some("old"))]);
    frame(cx, &scene);
    until(cx, "the ready folder's project came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("main"));
    // A program went to another folder (a title that changed): the window is to look at once, and the stalled folder is still out.
    title_changed(cx, &scene);
    until(cx, "the ready folder was asked again for it", |_| computer.times_answered(FAST) == 2);
    let asked = computer.times_asked(FAST);
    // The frames that follow have nothing to look for: nobody is asked. The time is kept well under the clock's own look (a second and a half).
    for _ in 0..4 {
        quiet_for(cx, Duration::from_millis(20));
        frame(cx, &scene);
    }
    quiet_for(cx, Duration::from_millis(20));
    assert_eq!(computer.times_asked(FAST), asked, "the ready folder was asked again by frames that had nothing to look for");
    assert_eq!(computer.times_asked(SLOW), 1);
}

#[gpui_kit::test]
fn a_folder_that_has_not_answered_yet_does_not_make_the_ready_ones_asked_at_every_frame(cx: &mut TestAppContext) {
    let computer = two_folders(Say::project(FAST, "main"), Say::project(SLOW, "dev"), When::Held);
    // Neither folder is a project of the window yet: the pane of the stalled one has none to show, and the window wants one for it.
    let scene = open(cx, computer.far(), &[(FAST, None), (SLOW, None)]);
    frame(cx, &scene);
    until(cx, "the ready folder's project came", |cx| branch_of(cx, &scene, 0).as_deref() == Some("main"));
    for _ in 0..4 {
        quiet_for(cx, Duration::from_millis(20));
        frame(cx, &scene);
    }
    quiet_for(cx, Duration::from_millis(20));
    assert!(computer.times_asked(FAST) <= 2, "the ready folder was asked {} times by frames that had nothing to look for", computer.times_asked(FAST));
    assert_eq!(computer.times_asked(SLOW), 1);
}

// The same Computer with the real far end, while one folder of its disk does not answer.
mod far_end;
