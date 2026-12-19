//! The first screen where the person said which program starts an agent (`[agent_program]`). The card is told the lines when it opens and when Settings or the file changes them (`programs_said`), and looks
//! at the Mac again at once, whatever the time since the last look; a look that goes on is not begun twice, and the lines that changed meanwhile are looked at when its answers are in. What a line comes to for
//! an agent (its file is not there, is there, or is another file) is what the look makes of it (`firstrun::rows`, tested beside it with files), and what the card does with it is `come_in`: the agents here
//! are those of the test (`stand_in_agents`), nothing of this Mac is looked at and no program is asked.

use super::program_changed::{asking, comes_back, file_of, here, long_ago};
use super::*;

/// An agent that is here by the file of the line that was said, which nothing is asked of.
fn by_line(agent: Agent, file: &str) -> Row {
    Row { program: Some(PathBuf::from(file)), probe: Probe::NotAsked, hooks: Standing::Open, ..ready(agent) }
}

/// An agent whose line names a file that is not there: it is not here, whatever else this Mac has of that name.
fn line_without_file(agent: Agent) -> Row {
    Row { program: None, probe: Probe::NotAsked, hooks: Standing::Absent, ..away(agent) }
}

/// The lines of a config that say the program of Codex, or none.
fn lines(codex: Option<&str>) -> BTreeMap<String, String> {
    codex.into_iter().map(|line| (Agent::Codex.spec().key.to_string(), line.to_string())).collect()
}

/// Settings (or the file) changes the lines, and the card is told as the window tells it.
fn said(cx: &mut TestAppContext, view: &Entity<WelcomeView>, programs: &BTreeMap<String, String>) {
    cx.update(|cx| view.update(cx, |view, cx| view.programs_said(programs, cx)));
}

fn codex_row(cx: &mut TestAppContext, view: &Entity<WelcomeView>) -> (bool, Option<PathBuf>, Probe) {
    cx.update(|cx| view.read(cx).rows.iter().find(|row| row.agent == Agent::Codex).map(|row| (row.here, row.program.clone(), row.probe.clone())).expect("a row for Codex"))
}

#[gpui_kit::test]
fn the_card_follows_a_line_as_its_file_is_not_there_comes_back_changes_and_is_taken_out(cx: &mut TestAppContext) {
    // The Mac has a file for Codex on its PATH, and the card says that Codex is here.
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, WIDE);
    assert_eq!(codex_row(cx, &view), (true, Some(PathBuf::from("/stand-in")), Probe::Answered { version: Some("1.0".into()), signed_in: Some(true) }));

    // Settings says a path where there is no file: the card looks at once, though it looked a moment ago, and Codex is not here, whatever the PATH has of its name. Claude Code is as it was.
    stand_in_agents(vec![ready(Agent::Claude), line_without_file(Agent::Codex)]);
    said(cx, &view, &lines(Some("/said/codex")));
    assert!(asking(cx, &view), "a line is looked at at once");
    cx.run_until_parked();
    assert_eq!(codex_row(cx, &view), (false, None, Probe::NotAsked));
    assert_eq!(here(cx, &view), [true, false]);
    assert!(!asking(cx, &view));

    // The file is put where the line says, outside Cursio, and the window comes back: Codex is here by that file.
    stand_in_agents(vec![ready(Agent::Claude), by_line(Agent::Codex, "/said/codex")]);
    long_ago(cx, &view);
    comes_back(cx, handle);
    assert_eq!(codex_row(cx, &view), (true, Some(PathBuf::from("/said/codex")), Probe::NotAsked));
    assert!(!asking(cx, &view));

    // The line is changed to another file that is there: the card follows it, at once.
    stand_in_agents(vec![ready(Agent::Claude), by_line(Agent::Codex, "/other/codex")]);
    said(cx, &view, &lines(Some("/other/codex")));
    cx.run_until_parked();
    assert_eq!(file_of(cx, &view, Agent::Codex), Some(PathBuf::from("/other/codex")));

    // To a file that is not there: Codex is not here again.
    stand_in_agents(vec![ready(Agent::Claude), line_without_file(Agent::Codex)]);
    said(cx, &view, &lines(Some("/gone/codex")));
    cx.run_until_parked();
    assert_eq!(codex_row(cx, &view), (false, None, Probe::NotAsked));

    // The line is taken out: the program is the one that the Mac has again, and the card asks it as it asks any.
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    said(cx, &view, &lines(None));
    cx.run_until_parked();
    assert_eq!(here(cx, &view), [true, true]);
    assert_ne!(codex_row(cx, &view).2, Probe::NotAsked, "an agent that has no line is asked as it was");
}

#[gpui_kit::test]
fn the_same_lines_look_at_nothing_and_lines_that_change_while_the_programs_are_asked_are_looked_at_when_the_answers_are_in(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, WIDE);
    stand_in_agents(vec![ready(Agent::Claude), ready(Agent::Codex)]);
    // The lines that the card has are told again: nothing is looked at.
    said(cx, &view, &BTreeMap::new());
    assert!(!asking(cx, &view), "the same lines change nothing");

    // The programs are being asked, and one of them is slow.
    hold_answers();
    cx.update(|cx| view.update(cx, |view, cx| view.ask(cx)));
    assert!(asking(cx, &view));

    // Settings changes a line meanwhile: no second look begins, and what the Mac would say now is not yet the card's.
    stand_in_agents(vec![ready(Agent::Claude), line_without_file(Agent::Codex)]);
    said(cx, &view, &lines(Some("/said/codex")));
    assert_eq!(here(cx, &view), [true, true], "the look that goes on is not begun twice");

    // The slow program answers: the line that changed is looked at now, with the line that stands, and Codex is not here.
    for told in held_answers() {
        told(Found::Done);
    }
    cx.run_until_parked();
    assert_eq!(here(cx, &view), [true, false], "the line that changed while the programs were asked is looked at when their answers are in");
    assert!(!asking(cx, &view));
}

#[gpui_kit::test]
fn a_line_that_changes_while_the_look_waits_for_its_turn_is_the_line_that_the_look_reads(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], None, WIDE);
    stand_in_agents(vec![ready(Agent::Claude), line_without_file(Agent::Codex)]);
    // The look that the first line asks for has not begun (the Mac has not answered yet) when the person changes the line again.
    let let_go = hold_the_look();
    said(cx, &view, &lines(Some("/said/codex")));
    said(cx, &view, &lines(Some("/other/codex")));
    cx.update(|cx| assert_eq!(view.read(cx).programs, lines(Some("/other/codex")), "the card keeps the line that stands"));
    assert_eq!(here(cx, &view), [true, true], "the look has not begun: the Mac has not answered");
    drop(let_go);
    cx.run_until_parked();
    assert_eq!(here(cx, &view), [true, false]);
    assert!(!asking(cx, &view), "the looks are over: the one that the first line asked for, and the one that the second asked for when that was done");
}

#[test]
fn a_return_looks_again_at_an_agent_that_is_here_by_a_line_and_not_at_one_that_is_here_by_a_file_that_was_found() {
    let long = LOOK_AGAIN_AFTER * 2;
    let found = vec![ready(Agent::Claude), ready(Agent::Codex)];
    assert!(!worth_another_look(&found, false, long, false), "every agent is here by a file that was found: none can have come");
    let said = vec![ready(Agent::Claude), by_line(Agent::Codex, "/said/codex")];
    assert!(worth_another_look(&said, false, long, false), "the file of a line may have been moved or taken away: the look at it is one `stat`");
    assert!(!worth_another_look(&said, true, long, false), "not while the programs are asked");
    assert!(!worth_another_look(&said, false, LOOK_AGAIN_AFTER / 2, false), "and not a moment after the last look");
}
