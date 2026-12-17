//! What the window tells the Settings window of the agents' versions while an update runs in place (`WorkspaceEvent::AgentVersions`), and what the window's own mark, list and press say of
//! it, for the three stand-in lines of the Updates page's trouble: one that really changes the version it prints, one that ends well and changes nothing, and one that changes another copy than
//! the one the window launches. The agents are stand-in programs of the test's own in a folder of the test's own (`agent_update_in_place_tests`); no real agent runs and the Settings window is not
//! open (its page is tested where it is: `settings_ui::window_tests::updates_truth`). Nothing here pins a word: it reads what the window holds, what it counts and what it tells.

#[cfg(unix)]
use super::agent_update_in_place_tests::{CLAUDE, ends, finish, open_agents, ran, runs_of, tabs_of};
#[cfg(unix)]
use super::agent_update_window_tests::pass;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::agent_update_run::State;
#[cfg(unix)]
use crate::update_check::{self, Record};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::cell::RefCell;
#[cfg(unix)]
use std::rc::Rc;
#[cfg(unix)]
use std::time::Duration;

/// The records that the window tells the Settings window, in the order they were told.
#[cfg(unix)]
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<Record>>> {
    let told: Rc<RefCell<Vec<Record>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::AgentVersions(record) = event {
                log.borrow_mut().push(record.clone());
            }
        })
        .detach();
    });
    told
}

#[cfg(unix)]
fn mark(cx: &mut TestAppContext, scene: &super::agent_update_window_tests::Scene) -> usize {
    scene.2.read_with(cx, |ws, _| ws.update_mark_count())
}

/// `Update` as the Updates page of Settings presses it: the window is asked for the agent by its key (`agent_update_by_key`), and the bar's list is not opened by it, as it is by a press on the
/// list's own row (`press_update`).
#[cfg(unix)]
fn press_page(cx: &mut TestAppContext, scene: &super::agent_update_window_tests::Scene) {
    let (handle, workspace) = (scene.1, &scene.2);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_by_key("claude", false, window, cx))).expect("the window is open");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_took_tells_the_new_version_with_its_words_and_again_when_the_words_are_let_go_of_so_the_page_has_nothing_behind_for_the_old_press(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "told-took", &[CLAUDE]);
    let told = listen(cx, &scene.2);
    press_page(cx, &scene);
    assert_eq!(told.borrow().last().map(|record| record.agents[0].installed.clone()), Some("2.1.2".to_string()), "the line begins: what the window holds is what it was");
    finish(cx, &scene);
    // The end of the line: the window holds the version that runs now, and tells it with the words that say so.
    let at_the_end = told.borrow().last().cloned().expect("the page is told when the line ends");
    assert_eq!(at_the_end.agents[0].installed, "2.1.9");
    assert!(update_check::agents::newer(&at_the_end).is_empty(), "nothing is behind: the page has no row to bring back when the words are gone");
    // The moments are over: the row is let go of and the page is told again, with the same truth.
    let before = told.borrow().len();
    pass(cx, Duration::from_secs(4));
    assert!(runs_of(cx, &scene).is_empty());
    assert!(told.borrow().len() > before, "the letting go is told too");
    let after = told.borrow().last().cloned().expect("told");
    assert!(update_check::agents::newer(&after).is_empty() && update_check::agents::stuck(&after).is_empty());
    assert_eq!(mark(cx, &scene), 0);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_changed_nothing_is_remembered_at_once_with_no_list_ever_opened_and_the_mark_the_page_and_the_press_follow(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "told-same", &[CLAUDE]);
    ends(&scene.3, "claude", "same");
    let told = listen(cx, &scene.2);
    assert_eq!(mark(cx, &scene), 1, "before: Claude Code is behind and the mark counts it");
    assert!(!scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")), "before: the press runs the line in place");
    press_page(cx, &scene);
    finish(cx, &scene);
    // Nobody opened a list. The pair is kept at once, and the mark, the count and `Update all` do not offer it.
    assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")));
    assert_eq!(mark(cx, &scene), 0, "the bar's line and the mark count nothing for a pair that was tried");
    let record = told.borrow().last().cloned().expect("told");
    assert!(update_check::agents::newer(&record).is_empty(), "the page's count has none");
    assert_eq!(update_check::agents::stuck(&record).len(), 1, "and the page knows which one was tried, to say so");
    // The press of that agent is now the Terminal's: the same line run in place again would do what it did.
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")));
    // And it stays so when the run that said it is let go of: the pair is what the window keeps.
    scene.2.update(cx, |ws, _| ws.update.runs.clear());
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")));
    // A newer version that comes later is offered afresh: the row is back, with the press that runs the line.
    let mut later = scene.2.read_with(cx, |ws, _| ws.update.record.clone());
    later.agents[0].newest = "2.2.0".into();
    scene.2.update(cx, |ws, cx| ws.update_learn(later, false, cx));
    assert_eq!(mark(cx, &scene), 1);
    assert!(!scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")));
    assert_eq!(ran(&scene.3), ["claude"], "the line was run once, and no press ran it a second time");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_words_of_a_line_that_changed_nothing_go_when_a_newer_version_is_found_and_the_agent_is_offered_afresh(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "told-newer", &[CLAUDE]);
    ends(&scene.3, "claude", "same");
    press_page(cx, &scene);
    finish(cx, &scene);
    assert!(matches!(&runs_of(cx, &scene)[..], [("claude", State::Stayed { .. })]));
    let mut later = scene.2.read_with(cx, |ws, _| ws.update.record.clone());
    later.agents[0].newest = "2.2.0".into();
    scene.2.update(cx, |ws, cx| ws.update_learn(later, false, cx));
    assert!(runs_of(cx, &scene).is_empty(), "the words were for the version that was tried, and that is not the newest any more");
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_said()).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_press_for_a_pair_that_was_tried_types_the_line_into_a_tab_and_runs_nothing_in_place(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "told-terminal", &[CLAUDE]);
    ends(&scene.3, "claude", "same");
    press_page(cx, &scene);
    finish(cx, &scene);
    // The run that said it is let go of, as a shut list does: what is left is the pair.
    scene.2.update(cx, |ws, _| ws.update.runs.clear());
    let tabs = tabs_of(cx, &scene);
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_by_key("claude", true, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(tabs_of(cx, &scene), tabs + 1, "a tab opened: the line is typed there for the person");
    assert_eq!(ran(&scene.3), ["claude"], "and nothing was run in place a second time");
    assert!(runs_of(cx, &scene).is_empty());
}

/// A stand-in `claude` of a folder of the test's own (`dir/NAME/claude`) that says the version of the file `NAME.version`, and whose `update` writes `newest` into that file and notes its NAME in
/// `ran`: a copy of the agent that is not the one in the folder the window launches from.
#[cfg(unix)]
fn another_copy(dir: &std::path::Path, name: &str, installed: &str, newest: &str) -> std::path::PathBuf {
    let here = dir.display();
    std::fs::write(dir.join(format!("{name}.version")), format!("{installed} (Claude Code)\n")).unwrap();
    std::fs::create_dir_all(dir.join(name)).unwrap();
    let program = crate::testkit::stage::executable(
        &dir.join(name).join("claude"),
        format!("#!/bin/sh\ncase \"$1\" in\n  --version) cat '{here}/{name}.version' ;;\n  update) echo '{name}' >> '{here}/ran'; echo '{newest} (Claude Code)' > '{here}/{name}.version' ;;\nesac\n"),
    );
    crate::testkit::stage::first_run(&program);
    let _ = std::fs::remove_file(dir.join("ran"));
    dir.join(name)
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_updated_another_copy_changes_nothing_for_the_one_that_runs_and_is_said_so_and_not_offered_again(cx: &mut TestAppContext) {
    // The shell that runs the line finds another copy first: its `update` changes that copy and no `--version` of the program that the window launches reads it. What the window reads after the
    // line is the program that it launched, so the end is the one of a line that changed nothing.
    let scene = open_agents(cx, "told-other-copy", &[CLAUDE]);
    let other = another_copy(&scene.3, "other", "2.1.2", "2.1.9");
    scene.2.update(cx, |ws, _| ws.update.way = crate::agent_update_run::Way::stand_in("/bin/sh", &["-c"], Duration::from_secs(30)).with_path(&other));
    press_page(cx, &scene);
    finish(cx, &scene);
    assert_eq!(ran(&scene.3), ["other"], "the line changed the other copy");
    assert!(matches!(&runs_of(cx, &scene)[..], [("claude", State::Stayed { still, .. })] if still == "2.1.2"), "{:?}", runs_of(cx, &scene));
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_is_stuck("claude")));
    assert_eq!(mark(cx, &scene), 0, "the pair that was tried is not counted");
    assert_eq!(std::fs::read_to_string(scene.3.join("other.version")).unwrap().trim(), "2.1.9 (Claude Code)", "and the other copy is the one that is new now");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_reading_that_was_stale_right_after_the_line_is_read_again_before_the_row_says_that_nothing_changed(cx: &mut TestAppContext) {
    // The first `--version` after the line says the old version (a launcher that is replaced a moment after the line's end, a link that is moved when the program that ran the line has gone); the
    // second one says the new. The row says what the second one says.
    let scene = open_agents(cx, "told-stale", &[CLAUDE]);
    let d = scene.3.display();
    std::fs::write(scene.3.join("old.version"), "2.1.2 (Claude Code)\n").unwrap();
    let program = crate::testkit::stage::executable(
        &scene.3.join("bin").join("claude"),
        format!(
            "#!/bin/sh\ncase \"$1\" in\n  --version)\n    if [ -f '{d}/updated' ] && [ ! -f '{d}/read-once' ]; then touch '{d}/read-once'; cat '{d}/old.version'; else cat '{d}/claude.version'; fi ;;\n  update) echo claude >> '{d}/ran'; echo '2.1.9 (Claude Code)' > '{d}/claude.version'; touch '{d}/updated' ;;\nesac\n"
        ),
    );
    crate::testkit::stage::first_run(&program);
    let _ = std::fs::remove_file(scene.3.join("ran"));
    press_page(cx, &scene);
    finish(cx, &scene);
    assert!(scene.3.join("read-once").exists(), "the first reading after the line was the stale one");
    assert_eq!(runs_of(cx, &scene), [("claude", State::Done { now: "2.1.9".into() })], "the second reading is what the row says");
    assert!(!scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9")), "the update took: nothing is remembered as tried");
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.record.agents[0].installed.clone()), "2.1.9");
}
