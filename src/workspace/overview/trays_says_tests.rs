//! What a card says beyond its sentence (`trays_says.rs`): what it counts, how an ask is worded and what a card is titled. The first ones
//! are plain functions; the last ones are read through a real window of GPUI's test platform with panes that say how they stand (no
//! program starts).

use super::names_tests::{attach_seen_tab, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::says::{asked_last, ask_words, card_title_words};
use super::*;
use crate::activity::{Doing, Tally};
use crate::chat::Detail;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// A tally with what `set` puts in it: a tally has a private field, so that it is not made with `..Default::default()` from here.
fn tally(set: impl FnOnce(&mut Tally)) -> Tally {
    let mut tally = Tally::default();
    set(&mut tally);
    tally
}

fn lines(added: usize, removed: usize) -> Delta {
    Delta::Lines(crate::diff::Count { added, removed, binary: false })
}

#[test]
fn counts_say_the_steps_an_agent_took_and_its_own_lines_only_where_the_size_of_its_edits_was_told() {
    assert_eq!(Counts::of(&Tally::default()), None, "an agent that has done nothing counted says nothing");
    // Steps of every kind: what the agent did.
    let steps = Counts::of(&tally(|t| (t.read, t.searched, t.ran) = (3, 1, 2))).expect("six calls");
    assert_eq!((steps.steps, steps.lines()), (6, None), "no edit told its size: no lines");
    // Edits that told their size say it, and in how many files.
    let edits = Counts::of(&tally(|t| (t.edited, t.read, t.added, t.removed, t.files) = (2, 1, 41, 6, 2))).expect("three calls");
    assert_eq!((edits.steps, edits.lines().as_deref()), (3, Some("+41 -6")));
    assert_eq!(edits.files, 2);
}

#[test]
fn a_card_says_what_its_own_agent_counted_and_the_folders_numbers_only_where_it_is_to_be_looked_over_and_told_nothing_of_its_own() {
    let own = Counts { steps: 8, added: 52, removed: 2, files: 2 };
    let folder = lines(6, 1);
    // The agent's own lines first, and the files they are in when they are more than one.
    assert_eq!(card_counts(Some(own), Column::ReviewReady, folder).as_deref(), Some("+52 -2 \u{b7} 2 files"));
    assert_eq!(card_counts(Some(Counts { files: 1, ..own }), Column::IdleDone, folder).as_deref(), Some("+52 -2"));
    // An agent that told no sizes says how many steps it took, never the folder's lines, which are the same on every card of the folder.
    let steps_only = Counts { steps: 8, ..Default::default() };
    assert_eq!(card_counts(Some(steps_only), Column::ReviewReady, folder).as_deref(), Some("8 steps"));
    assert_eq!(card_counts(Some(Counts { steps: 1, ..steps_only }), Column::Working, Delta::Unknown).as_deref(), Some("1 step"));
    // A card that is to be looked over and has nothing of its own says what the folder has to look over, as it always did.
    assert_eq!(card_counts(None, Column::ReviewReady, folder).as_deref(), Some("+6 -1"));
    assert_eq!(card_counts(None, Column::ReviewReady, Delta::Files(1)).as_deref(), Some("1 file"));
    assert_eq!(card_counts(None, Column::ReviewReady, Delta::Files(4)).as_deref(), Some("4 files"));
    // Any other card, with nothing counted of its own, says no number: the folder's are not its own.
    assert_eq!(card_counts(None, Column::Working, folder), None);
    assert_eq!(card_counts(None, Column::IdleDone, Delta::Files(3)), None);
}

#[test]
fn the_words_of_an_ask_are_its_command_its_file_and_its_changed_lines_and_not_what_a_tool_printed() {
    let details = [
        Detail::Output("$ cargo test --locked".to_string()),
        Detail::File("src/lib.rs".to_string()),
        Detail::Added("fn answer() -> u32 { 42 }".to_string()),
        Detail::Removed("fn answer() -> u32 { 41 }".to_string()),
        Detail::Same("}".to_string()),
        Detail::Skip(3),
        Detail::More(2),
        Detail::Left(4),
        Detail::Exit(1),
    ];
    assert_eq!(
        ask_words(&details),
        ["$ cargo test --locked", "src/lib.rs", "+ fn answer() -> u32 { 42 }", "- fn answer() -> u32 { 41 }"],
        "the command and the file as they are, the changed lines with their sign"
    );
    assert!(ask_words(&[Detail::Skip(2), Detail::Exit(2)]).is_empty(), "an ask with nothing to say of what it is about has no lines");
}

#[test]
fn a_thread_is_titled_by_what_it_was_asked_last_and_cut_to_one_line() {
    let said = |text: &str| crate::chat::Item::User { text: text.to_string(), queued: false, files: Vec::new() };
    assert_eq!(asked_last(&[]), None, "a Thread that was asked nothing has nothing to be titled by");
    let items = [said("fix the build"), crate::chat::Item::Said("done".to_string()), said("now run the\n   tests, please")];
    assert_eq!(asked_last(&items).as_deref(), Some("now run the tests, please"), "the last thing said to it, on one line");
    assert_eq!(asked_last(&[said("   "), said("the first")]).as_deref(), Some("the first"), "a blank message is not a title");
    let long = "word ".repeat(40);
    assert!(asked_last(&[said(&long)]).is_some_and(|title| title.chars().count() <= 81), "a long message is cut");
}

#[test]
fn a_thread_that_another_agent_asked_is_titled_by_its_words_and_not_by_the_mark_in_front_of_them() {
    let sent = |text: &str| crate::chat::Item::User { text: text.to_string(), queued: false, files: Vec::new() };
    assert_eq!(asked_last(&[sent("[cursio: from pane 3 (lead)] run the\n   tests, please")]).as_deref(), Some("run the tests, please"), "the words of the prompt, on one line");
    // Words that only look like the mark are the person's own.
    assert_eq!(asked_last(&[sent("[cursio: from nowhere] hi")]).as_deref(), Some("[cursio: from nowhere] hi"));
}

#[test]
fn a_card_is_titled_by_what_its_agent_was_asked_unless_a_person_named_the_tab_or_the_hook_told_nothing() {
    let strip = || "claude".to_string();
    assert_eq!(card_title_words(false, Some("Review pull request #482"), strip()), "Review pull request #482");
    assert_eq!(card_title_words(false, None, strip()), "claude", "the hook told nothing: the tab's name as the strip says it");
    assert_eq!(card_title_words(false, Some("   "), strip()), "claude", "a task of blanks is no task");
    assert_eq!(card_title_words(true, Some("Refactor the parser"), "Parser tests".to_string()), "Parser tests", "a name a person gave is kept");
}

/// What the faces of the cards of the first three tabs of the window say, as the Board draws them.
fn titles_of(cx: &mut TestAppContext, opened: &super::names_tests::Opened, tabs: usize) -> Vec<String> {
    opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        (0..tabs).map(|ix| ws.inbox_face(ix, &laid, &agents, &titles, overview, false, cx).title).collect()
    })
}

#[gpui_kit::test]
fn the_card_of_a_terminal_agent_is_titled_by_its_task_and_by_the_tabs_name_when_its_hook_told_none(cx: &mut TestAppContext) {
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // A lone agent, which the strip calls by its program: its card says what it was asked.
        let asked = pane_info(1, "claude", Some(status_of(AgentState::Working, "Working", "Review pull request #482", 1)));
        attach_tab(&mut ws, &asked, None, window, cx);
        // An agent whose hook told no task: its card says what the strip does.
        let mut silent = status_of(AgentState::Working, "Working", "", 1);
        silent.task = None;
        attach_tab(&mut ws, &pane_info(2, "codex", Some(silent)), None, window, cx);
        // A tab that a person named keeps the name, whatever its agent was asked.
        let named = pane_info(3, "claude", Some(status_of(AgentState::Working, "Working", "Refactor the parser", 1)));
        attach_tab(&mut ws, &named, Some("Parser tests"), window, cx);
        ws.active = 0;
        ws
    });
    open(cx, &opened);
    let strip = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        ws.strip_tab_words(&agents, cx).1.into_iter().map(|(title, _)| title).collect::<Vec<String>>()
    });
    assert_eq!(strip, ["claude", "codex", "Parser tests"], "the strip does not say the task of a tab that has no twin");
    assert_eq!(titles_of(cx, &opened, 3), ["Review pull request #482", "codex", "Parser tests"]);
}

#[gpui_kit::test]
fn a_card_that_finished_says_what_its_agent_counted_and_one_that_works_says_how_many_steps(cx: &mut TestAppContext) {
    let reply = "Added six tests.\nAll 31 tests pass; the public API is untouched.";
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // What each agent's hooks told: the tool calls of its turn (`doing`) and the words it ended with (the message is what a reply is read from).
        let told = |state, task: &str, tally: Tally| {
            let mut status = status_of(state, reply, task, 1);
            status.doing = Some(Doing { tally, ..Default::default() });
            status
        };
        let done = told(AgentState::Done, "Add tests for the empty input", tally(|t| (t.read, t.edited, t.added, t.removed, t.files) = (3, 2, 52, 2, 2)));
        attach_seen_tab(&mut ws, &pane_info(1, "claude", Some(done)), None, window, cx);
        let busy = told(AgentState::Working, "Write the docs", tally(|t| t.ran = 4));
        attach_seen_tab(&mut ws, &pane_info(2, "codex", Some(busy)), None, window, cx);
        ws.active = 0;
        ws
    });
    open(cx, &opened);
    let faces = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        (0..2)
            .map(|ix| {
                let face = ws.inbox_face(ix, &laid, &agents, &titles, overview, false, cx);
                card_counts(face.counts, face.column, face.glance.delta)
            })
            .collect::<Vec<_>>()
    });
    let (finished, working) = (&faces[0], &faces[1]);
    assert_eq!(finished.as_deref(), Some("+52 -2 \u{b7} 2 files"), "its own edits, in how many files");
    // What it concluded is the line under the title, as the rail says it; the card has no open part that says it again (`design23` o2).
    assert_eq!(working.as_deref(), Some("4 steps"), "an agent that told no sizes says how many steps");
}

#[gpui_kit::test]
fn a_card_whose_turn_failed_says_the_error_in_the_agents_own_words_and_has_open_and_no_fix(cx: &mut TestAppContext) {
    // MENDED to the new fact (`limit_mark`): a message that tells of a limit is said in the window's own words, with the time it lifts where the agent said it, so the words of the agent that the card
    // keeps are asked of a message that is no limit.
    let error = "The CRM API said 404: no such list, after 312 of 1,312 contacts";
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let failed = pane_info(1, "claude", Some(status_of(AgentState::Error, error, "Clean up the CRM contacts", 1)));
        attach_tab(&mut ws, &failed, None, window, cx);
        ws.active = 0;
        ws
    });
    open(cx, &opened);
    let (said, buttons, failed) = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        let face = ws.inbox_face(0, &laid, &agents, &titles, overview, false, cx);
        (face.glance.said.clone(), face.glance.offer.acts().map(|act| act.label()).collect::<Vec<_>>(), face.failed)
    });
    assert!(failed, "the card tells of a turn that failed");
    assert!(said.contains(error), "the card says what failed, as the agent said it: {said:?}");
    assert_eq!(buttons, ["Open"], "a failed turn has Open and nothing to fix: no button is made of an error");
}
