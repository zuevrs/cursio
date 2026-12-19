//! The first screen when the program of an agent is another file than the card had: the person mended the path of the one that could not be run, or put an agent in while the programs were still being
//! asked. A look at the Mac takes in an agent that is here at another file as it takes in one that came (`come_in`), and a return to the window while the programs are being asked is not lost: it is
//! looked at when the answers are in (`back_in_front`). The agents are those of the test: nothing of this Mac is looked at and no program is asked (`stand_in_agents`).

use super::first_thread::{choose, first_run_card};
use super::*;
use gpui_kit::VisualTestContext;

/// An agent that is here at this file, and says `probe` of it.
fn at(agent: Agent, file: &str, probe: Probe) -> Row {
    Row { program: Some(PathBuf::from(file)), probe, ..ready(agent) }
}

fn cannot_run() -> Probe {
    Probe::Broken("it ended with exit code 127: a program that it needs was not found".into())
}

fn runs(version: &str) -> Probe {
    Probe::Answered { version: Some(version.into()), signed_in: Some(true) }
}

/// The window leaves the front and comes back to it, as it does for a person who went to Settings or a terminal and returned.
pub(super) fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

/// The card looked at the Mac long ago: the window's coming back is a reason to look again.
pub(super) fn long_ago(cx: &mut TestAppContext, view: &Entity<WelcomeView>) {
    cx.update(|cx| view.update(cx, |view, _| view.asked_at = Instant::now().checked_sub(LOOK_AGAIN_AFTER * 2).unwrap_or_else(Instant::now)));
}

pub(super) fn file_of(cx: &mut TestAppContext, view: &Entity<WelcomeView>, agent: Agent) -> Option<PathBuf> {
    cx.update(|cx| view.read(cx).rows.iter().find(|row| row.agent == agent).and_then(|row| row.program.clone()))
}

pub(super) fn asking(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> bool {
    cx.update(|cx| view.read(cx).asking)
}

pub(super) fn here(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> Vec<bool> {
    cx.update(|cx| view.read(cx).rows.iter().map(|row| row.here).collect())
}

#[test]
fn an_agent_that_is_here_at_another_file_takes_its_row_from_the_look_and_one_at_the_same_file_does_not() {
    let claude = at(Agent::Claude, "/bin/claude", runs("1.0"));
    let typed = at(Agent::Codex, "/typed/codex", cannot_run());
    let mended = at(Agent::Codex, "/mended/codex", Probe::Pending);
    let mut rows = vec![claude.clone(), typed.clone()];

    // The look finds both where they were: nothing changes, and what the card knows of each stays on its row.
    come_in(&mut rows, vec![at(Agent::Claude, "/bin/claude", Probe::Pending), at(Agent::Codex, "/typed/codex", Probe::Pending)]);
    assert_eq!(rows, [claude.clone(), typed], "the same files are not taken in again");

    // The look finds Codex at the file that was mended: its row is the look's, to be asked afresh, where it stood. Claude Code's file is the same, so its row is as it was.
    come_in(&mut rows, vec![at(Agent::Claude, "/bin/claude", Probe::Pending), mended.clone()]);
    assert_eq!(rows, [claude.clone(), mended.clone()], "the mended file is the agent's program now");

    // The look finds Codex nowhere (a folder that did not answer is no word that the program is gone): the row stays as it was.
    come_in(&mut rows, vec![away(Agent::Claude), away(Agent::Codex)]);
    assert_eq!(rows, [claude, mended]);
}

#[gpui_kit::test]
fn a_chosen_agent_that_cannot_be_run_is_served_by_the_mended_file_when_the_window_comes_back(cx: &mut TestAppContext) {
    let (home, places) = home_of("program-changed-mended");
    for agent in [Agent::Claude, Agent::Codex] {
        folder_of(&home, agent);
    }
    let (_guard, handle, view) = first_run_card(cx, vec![ready(Agent::Claude), at(Agent::Codex, "/typed/codex", cannot_run())], Some(places));
    choose(cx, handle, &view, Agent::Codex);
    let under = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).under());
    assert_eq!(under(cx), Under::Broken(Agent::Codex), "the file that was given cannot be run");

    // The path is mended: the Mac has Codex at another file now, and it runs.
    stand_in_agents(vec![ready(Agent::Claude), at(Agent::Codex, "/mended/codex", runs("2.0"))]);
    long_ago(cx, &view);
    comes_back(cx, handle);
    assert_eq!(file_of(cx, &view, Agent::Codex), Some(PathBuf::from("/mended/codex")), "the card has the mended file and not the one it knew");
    assert_eq!(under(cx), Under::Served(Agent::Codex), "the mended file is what the card says of Codex now");
    assert!(!asking(cx, &view));
    finish(&home);
}

#[gpui_kit::test]
fn a_window_that_came_back_while_the_programs_were_asked_is_looked_at_when_the_answers_are_in(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    stand_in_agents(vec![ready(Agent::Claude), away(Agent::Codex)]);
    long_ago(cx, &view);
    // The look finds nothing new and the programs are being asked: one of them is slow.
    hold_answers();
    comes_back(cx, handle);
    assert!(asking(cx, &view), "the programs are being asked");

    // Meanwhile Codex is put in, and the window comes back to the front: no second look begins while one goes on.
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    comes_back(cx, handle);
    assert_eq!(here(cx, &view), [true, false], "the Mac has not been looked at since Codex was put in");

    // The slow program answers, long after the look began: the return that came meanwhile is looked at now, and Codex is found.
    long_ago(cx, &view);
    for told in held_answers() {
        told(Found::Done);
    }
    cx.run_until_parked();
    assert_eq!(here(cx, &view), [true, true], "Codex, which was put in while the programs were asked, is found when their answers are in");
    assert!(!asking(cx, &view));
}

#[gpui_kit::test]
fn a_return_that_came_while_the_programs_were_asked_looks_no_more_where_every_agent_is_here(cx: &mut TestAppContext) {
    // Every agent is here: nothing can have come, so the answers that end the look end it.
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, WIDE);
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    hold_answers();
    cx.update(|cx| view.update(cx, |view, cx| view.ask(cx)));
    assert!(asking(cx, &view));
    comes_back(cx, handle);
    long_ago(cx, &view);
    let _second = hold_the_look();
    for told in held_answers() {
        told(Found::Done);
    }
    cx.run_until_parked();
    assert!(!asking(cx, &view), "the one look ended it");
    assert!(LOOK_HELD.with(|barrier| barrier.borrow().is_some()), "and no second look began, for none could find an agent that is not here");
}

#[gpui_kit::test]
fn a_return_that_came_while_the_programs_were_asked_looks_no_more_when_the_look_was_a_moment_ago(cx: &mut TestAppContext) {
    // An agent is not here, but the look went on only a moment: the rule that a window is not looked at again so soon holds for a return that was waiting too.
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], None, WIDE);
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    hold_answers();
    cx.update(|cx| view.update(cx, |view, cx| view.ask(cx)));
    comes_back(cx, handle);
    let _second = hold_the_look();
    for told in held_answers() {
        told(Found::Done);
    }
    cx.run_until_parked();
    assert_eq!(here(cx, &view), [true, false], "the look was a moment ago, so the card did not look again");
    assert!(LOOK_HELD.with(|barrier| barrier.borrow().is_some()));
}
