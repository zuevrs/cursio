//! Which folders of the tabs are looked at for git, and where that is decided (`keep_facts`, `due_folders`). Each folder of a window's tabs is asked how it stands about once a second, and a folder on a mount
//! that never answers is waited for a moment (`stuck_disk`): the thread that draws the window must not spend that moment, once for each folder, so the asking is done out of its way.

use super::*;
use crate::testkit::steps::with;
use crate::workspace::asleep_watch_tests::thread_window;
use gpui_kit::TestAppContext;

/// A project `name` as the pass is given it: `last` is how long ago it was looked at and how its folder was stamped then.
fn project(name: &str, front: bool, last: Option<(Duration, Stamp)>, now: Instant) -> Project {
    Project {
        root: PathBuf::from(format!("/work/{name}")),
        front,
        branch: Some("main".to_string()),
        said: 0,
        last: last.map(|(ago, stamp)| (now - ago, Some("main".to_string()), stamp)),
    }
}

fn written(secs: u64) -> Stamp {
    Stamp { head: Some(UNIX_EPOCH + Duration::from_secs(secs)), index: None, said: 0 }
}

fn names(due: &[(PathBuf, Stamp)]) -> Vec<String> {
    due.iter().map(|(root, _)| root.file_name().expect("a folder").to_string_lossy().into_owned()).collect()
}

#[test]
fn folders_that_were_never_looked_at_are_due_a_few_at_once_and_the_one_in_front_goes_first() {
    let now = Instant::now();
    let roots: Vec<Project> = (0..10).map(|n| project(&format!("p{n}"), n == 7, None, now)).collect();
    let due = due_folders(roots, now, |_, _| Some(Stamp::default()));
    assert_eq!(due.len(), FOLDERS_AT_ONCE, "no more than a few look at git at once");
    assert_eq!(names(&due)[0], "p7", "the folder that a tab in front is in goes first");
}

#[test]
fn a_folder_that_does_not_answer_is_left_alone_and_the_others_go_on() {
    let now = Instant::now();
    let roots = vec![project("stuck", true, None, now), project("fine", false, None, now)];
    let due = due_folders(roots, now, |root, _| (!root.ends_with("stuck")).then(Stamp::default));
    assert_eq!(names(&due), ["fine"]);
}

#[test]
fn a_folder_that_git_wrote_in_is_due_again_and_one_that_it_did_not_write_in_is_not() {
    let now = Instant::now();
    let looked = Some((Duration::from_secs(10), written(100)));
    let roots = vec![project("written", false, looked, now), project("same", false, looked, now)];
    let due = due_folders(roots, now, |root, _| Some(if root.ends_with("written") { written(200) } else { written(100) }));
    assert_eq!(names(&due), ["written"]);
}

#[test]
fn a_look_that_is_old_is_made_again_by_the_clock_and_a_look_that_is_new_waits_whatever_was_heard() {
    let now = Instant::now();
    let seen = |secs: u64| Some((Duration::from_secs(secs), written(100)));
    let roots = vec![
        project("front_old", true, seen(40), now),
        project("behind_old", false, seen(40), now),
        project("behind_very_old", false, seen(200), now),
        project("front_new_but_written", true, seen(2), now),
    ];
    let due = due_folders(roots, now, |root, _| Some(if root.ends_with("front_new_but_written") { written(300) } else { written(100) }));
    assert_eq!(names(&due), ["front_old", "behind_very_old"], "a folder in front is looked at again after half a minute, one behind after three, and none within a few seconds of its last look");
}

/// The folders of the tabs are asked how they stand by the pass that `keep_facts` starts, and not by the thread that draws the window: that thread asks none of forty folders, whatever each
/// would be waited for.
#[gpui_kit::test]
fn the_window_asks_none_of_its_folders_how_they_stand_on_the_thread_that_draws(cx: &mut TestAppContext) {
    let ids: Vec<PaneId> = (0..40).map(|n| 7300 + n).collect();
    let (_guard, handle, workspace) = thread_window(cx, &ids);
    let base = std::env::temp_dir().join(format!("cursio-facts-pass-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    with(cx, handle, &workspace, |ws, _, _| {
        for (n, id) in ids.iter().enumerate() {
            let root = base.join(format!("p{n}"));
            std::fs::create_dir_all(&root).expect("a folder for the project");
            ws.panes.get_mut(id).expect("the pane").project = Some(crate::projects::Found::new(root, Some("main".to_string())));
        }
    });
    let asked = || crate::stuck_disk::ASKED_HERE.with(|asked| asked.get());
    let before = asked();
    with(cx, handle, &workspace, |ws, _, cx| {
        // The window made a pass of its own at its first frame; this one is the test's.
        ws.facts.asked_at = None;
        ws.facts.reading = None;
        ws.keep_facts(cx);
        // And it is the only one. MENDED to what holds on a PC where starting a program takes a while (a Windows PC that scans each one it starts: the pass of three folders is a second of git): the next
        // pass is due a second after this one began (`ASKED_EVERY`, the real clock), and by the time this one came back it was. It looked at the next three folders, and the look that the window makes
        // of where its panes are (`PROJECTS_EVERY`) took away the projects that this test names by hand, so that the folders the pass had looked at were let go (`keep_facts`: a folder that no pane
        // is in is not kept). The test is of the first pass: the clock of the passes is held after it.
        ws.facts.asked_at = Some(Instant::now() + Duration::from_secs(3600));
    });
    assert_eq!(asked(), before, "forty folders were asked how they stand, and none of them by the thread that draws");
    cx.run_until_parked();
    let looked = workspace.read_with(cx, |ws, _| ws.facts.seen.len());
    assert_eq!(looked, FOLDERS_AT_ONCE, "the pass went on to look at git in the first few folders, as it did when it asked them itself");
    let _ = std::fs::remove_dir_all(&base);
}
