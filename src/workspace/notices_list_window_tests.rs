//! The list of the notices in a window (`notices_list.rs`, build240, item 4; his A709 and A710): it opens from the `...` of a pane, from the View menu and from the
//! palette; its row in the menu counts only the problems that nobody has looked at, and a `...` wears a quiet dot for the ones of its own pane; what the foot line said,
//! what an agent said of its tool servers (which is no row of the Thread any more), a command that ended where nobody looked and the end of an agent's own update are
//! in it. GPUI's test window with plain panes; no agent runs.

use super::float_window_tests::{open, run, settle};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::popover_kit::{click, click_at, drawn, spots};
use super::*;
use crate::chat::{Event, Item};
use crate::notices::{Kind, Notice};
use crate::update_check::follow::Ending;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn at() -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0))
}

/// The words of the list, the newest first.
fn words(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| view.read(cx).notices_list.list.newest_first().map(|notice| notice.words.clone()).collect())
}

/// The numbers of the notices, the newest first.
fn ids(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<u64> {
    cx.update(|cx| view.read(cx).notices_list.list.newest_first().map(|notice| notice.id).collect())
}

fn is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).notices_list.open)
}

/// What the row of the pane's head menu says: its words.
fn menu_row(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx)).groups.into_iter().flatten().find(|line| line.key == "notices").map(|line| line.label)
    })
}

fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, notice: Notice) -> u64 {
    run(cx, handle, view, |ws, _, cx| ws.tell_notice(notice, cx))
}

fn omp_thread(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, said: Vec<Event>) {
    let terminal = cx.update(|cx| view.read(cx).panes[&pane].terminal.clone());
    let mut events = vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("omp-1".into()) }];
    events.extend(said);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_list_opens_from_the_pane_menu_and_says_so_when_there_is_nothing_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, window, cx| ws.open_head_menu(1, at(), window, cx));
    assert!(drawn(cx, handle, "pane-menu-").contains(&"pane-menu-notices".to_string()), "the menu of the head has the line: {:?}", drawn(cx, handle, "pane-menu-"));
    click(cx, handle, "pane-menu-", "pane-menu-notices");
    let names = drawn(cx, handle, "notices-");
    assert!(names.contains(&"notices-list".to_string()) && names.contains(&"notices-empty".to_string()), "{names:?}");
    assert!(!names.contains(&"notices-clear".to_string()), "nothing to clear: {names:?}");
    assert!(is_open(cx, &view));
    assert!(drawn(cx, handle, "pane-menu-").is_empty(), "the menu is gone");
}

#[gpui_kit::test]
fn the_row_counts_only_the_problems_nobody_has_seen_and_a_head_wears_a_dot_for_its_own_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    assert_eq!(menu_row(cx, &view, 1).as_deref(), Some("Notices"));
    tell(cx, handle, &view, Notice::fact("Session ID copied"));
    tell(cx, handle, &view, Notice::fact("Connected to MCP server: docs").about(2, "tab 0", "omp"));
    assert_eq!(menu_row(cx, &view, 1).as_deref(), Some("Notices"), "facts never count, however many");
    assert!(drawn(cx, handle, "pane-move-dot-").is_empty(), "and mark no head");
    // A problem of pane 2: the row counts it and the `...` of pane 2 wears the dot, pane 1's does not.
    tell(cx, handle, &view, Notice::problem("docs did not start. Continuing without it.").about(2, "tab 0", "omp"));
    assert_eq!(menu_row(cx, &view, 1).as_deref(), Some("Notices (1)"));
    assert_eq!(drawn(cx, handle, "pane-move-dot-"), ["pane-move-dot-2"]);
    // A problem of the window itself is on the pane in front, which is pane 1.
    tell(cx, handle, &view, Notice::problem("The config was not saved"));
    assert_eq!(menu_row(cx, &view, 1).as_deref(), Some("Notices (2)"));
    assert_eq!(drawn(cx, handle, "pane-move-dot-"), ["pane-move-dot-1", "pane-move-dot-2"]);
    // The `...` with a dot is drawn without the pointer on its head; the list sees everything, and the dots and the count are gone.
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    assert_eq!(menu_row(cx, &view, 1).as_deref(), Some("Notices"));
    assert!(drawn(cx, handle, "pane-move-dot-").is_empty());
    // A problem that comes while the list is open is seen as it comes.
    tell(cx, handle, &view, Notice::problem("Another"));
    assert_eq!(cx.update(|cx| view.read(cx).notices_unseen()), 0);
}

/// A pane has one note, and the next word said there takes the place of the one before it: an error that a later "Copied" took the place of is still in the list.
#[gpui_kit::test]
fn an_error_of_a_pane_is_in_the_list_when_a_later_note_takes_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, _, cx| ws.say_error(1, "git refused the push".to_string(), cx));
    assert_eq!(words(cx, &view), ["git refused the push"], "the error is in the list at once");
    run(cx, handle, &view, |ws, _, cx| ws.say(1, "Copied".to_string(), false, cx));
    let note = cx.update(|cx| view.read(cx).panes[&1].note.as_ref().map(|note| (note.text.clone(), note.error)));
    assert_eq!(note, Some(("Copied".to_string(), false)), "the pane's one note is the later one");
    assert_eq!(words(cx, &view), ["git refused the push"], "and the error did not go with the note that it was taken the place of");
    // The same error told again is the one row, as the same words at the foot are.
    run(cx, handle, &view, |ws, _, cx| ws.say_error_above_field(1, "git refused the push".to_string(), cx));
    assert_eq!(words(cx, &view), ["git refused the push"]);
}

#[gpui_kit::test]
fn the_list_has_the_newest_first_with_its_details_and_each_row_is_dismissed_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    let old = tell(cx, handle, &view, Notice::fact("Worktree removed"));
    let new = tell(cx, handle, &view, Notice::problem("docs did not start. Continuing without it.").about(2, "tab 0", "omp").with_details("docs: npx was not found"));
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    let all = spots(cx, handle, "notices-");
    let (first, second) = (all[&format!("notices-row-{new}")], all[&format!("notices-row-{old}")]);
    assert!(first[1] < second[1], "the newest is the first row: {first:?} {second:?}");
    assert!(all.contains_key("notices-clear"));
    // Only the row that has details has the toggle, and the toggle opens the raw words and shuts them.
    assert!(all.contains_key(&format!("notices-details-{new}")) && !all.contains_key(&format!("notices-details-{old}")), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key(&format!("notices-details-lines-{new}")));
    click(cx, handle, "notices-", &format!("notices-details-{new}"));
    assert!(drawn(cx, handle, "notices-details-lines-").contains(&format!("notices-details-lines-{new}")));
    click(cx, handle, "notices-", &format!("notices-details-{new}"));
    assert!(drawn(cx, handle, "notices-details-lines-").is_empty());
    assert!(is_open(cx, &view), "the toggle does not shut the list");
    // One row goes with its own X, and the other stays.
    click(cx, handle, "notices-", &format!("notices-dismiss-{new}"));
    assert_eq!(ids(cx, &view), [old]);
    assert!(is_open(cx, &view));
    // Clear all takes the rest and the list says that there is nothing.
    click(cx, handle, "notices-", "notices-clear");
    assert!(ids(cx, &view).is_empty());
    assert!(drawn(cx, handle, "notices-").contains(&"notices-empty".to_string()));
}

#[gpui_kit::test]
fn escape_and_a_click_beside_shut_the_list_and_the_keyboard_goes_back_to_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    tell(cx, handle, &view, Notice::fact("Worktree removed"));
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    assert!(drawn(cx, handle, "notices-").contains(&"notices-list".to_string()));
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).notices_list.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).unwrap(), "the list has the keyboard");
    cx.simulate_keystrokes(handle, "escape");
    assert!(!is_open(cx, &view) && drawn(cx, handle, "notices-").is_empty(), "Escape shuts it");
    assert!(!cx.update_window(handle, |_, window, cx| view.read(cx).notices_list.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).unwrap(), "and the keyboard is the pane's again");
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    assert!(is_open(cx, &view));
    click_at(cx, handle, 40.0, 500.0);
    assert!(!is_open(cx, &view), "a click on the window beside the card shuts it too");
}

#[gpui_kit::test]
fn a_row_of_a_thread_goes_to_its_pane_and_shuts_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    let id = tell(cx, handle, &view, Notice::fact("Connected to MCP server: docs").about(2, "tab 0", "omp"));
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), 1);
    click(cx, handle, "notices-", &format!("notices-row-{id}"));
    assert!(!is_open(cx, &view));
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), 2, "the Thread it is about is the one that has the keyboard");
    // The row of a Thread that is gone goes nowhere, and still shuts the list.
    let gone = tell(cx, handle, &view, Notice::fact("Said once").about(99, "closed", "omp"));
    run(cx, handle, &view, |ws, window, cx| ws.toggle_notices(window, cx));
    click(cx, handle, "notices-", &format!("notices-row-{gone}"));
    assert!(!is_open(cx, &view));
    assert_eq!(cx.update(|cx| view.read(cx).tabs[0].focused), 2);
}

#[gpui_kit::test]
fn the_view_menu_and_the_palette_open_the_same_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1]]);
    // An action goes by the path of the pane that has the keyboard, as the menu bar sends it.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).panes[&1].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    cx.dispatch_action(handle, crate::actions::OpenNotices);
    settle(cx, handle);
    assert!(is_open(cx, &view), "the line of the View menu");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(crate::palette::Command::Notices, window, cx));
    assert!(!is_open(cx, &view), "the command of the palette is the same toggle");
    assert_eq!(crate::palette::Command::Notices.title(), "Notices");
}

#[gpui_kit::test]
fn what_the_foot_line_says_is_kept_and_the_same_words_are_one_row_and_a_question_is_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, _, cx| {
        ws.notice("Task canceled. Its worktree is still there", false, cx);
        ws.notice("Task canceled. Its worktree is still there", false, cx);
        ws.tell("Worktree removed".to_string(), cx);
        ws.tell_to_read("Archived two sessions. Undo is in the list".to_string(), cx);
        ws.notice("The config was not saved", true, cx);
        ws.notice_offering("Archived", super::notice::Action::UndoArchive { key: "k".into(), before: super::card::Archiving::default() }, cx);
    });
    let said = words(cx, &view);
    assert_eq!(said.len(), 5, "{said:?}");
    assert_eq!(said[0], "Archived", "the one that offers a button is a fact too");
    assert!(said.contains(&"Task canceled. Its worktree is still there".to_string()) && said.contains(&"Worktree removed".to_string()), "{said:?}");
    let problems: Vec<Kind> = cx.update(|cx| view.read(cx).notices_list.list.newest_first().map(|notice| notice.kind).collect());
    assert_eq!(problems.iter().filter(|kind| **kind == Kind::Problem).count(), 1, "only the line that said something went wrong is a problem: {problems:?}");
    assert_eq!(cx.update(|cx| view.read(cx).notices_unseen()), 1);
    // What waits for an answer is not a notice: it is asked, and the person answers it.
    run(cx, handle, &view, |ws, window, cx| ws.notice_asking("Remove the worktree?", super::notice::Action::RemoveWorktree(PathBuf::from("/tmp/none")), window, cx));
    assert_eq!(words(cx, &view).len(), 5, "a line that waits for an answer is not in the list");
}

#[gpui_kit::test]
fn what_an_agent_says_of_its_tool_servers_is_a_notice_of_the_window_and_no_row_of_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    let said = vec![
        Event::Note { text: "xd://: mounted mcp__docs_query, mcp__docs_pages".into(), bad: false },
        Event::Note { text: "MCP server hind could not start and was left out.".into(), bad: false },
        Event::Thought { text: "\n[xd://: mounted mcp__docs_query, mcp__docs_pages]\n".into() },
        Event::Note { text: "Connected to MCP servers: a, b.".into(), bad: false },
    ];
    omp_thread(cx, &view, 2, said.clone());
    let list = cx.update(|cx| view.read(cx).notices_list.list.newest_first().cloned().collect::<Vec<_>>());
    assert_eq!(list.len(), 2, "one notice of the servers that are there and one of the one that was left out: {list:?}");
    let (left, there) = (&list[0], &list[1]);
    assert_eq!((there.kind, there.words.as_str()), (Kind::Fact, "Connected to MCP server: docs"));
    assert_eq!(there.details.as_deref(), Some("docs: query, pages"), "what the server brought is behind Details");
    assert_eq!((left.kind, left.words.as_str()), (Kind::Problem, "hind did not start. Continuing without it."));
    assert!(there.pane == Some(2) && left.pane == Some(2) && there.agent == "omp" && there.thread == "tab 0", "{there:?}");
    // The Thread keeps the words that only begin like the note, and none of the two it gave to the list.
    let notes = cx.update(|cx| {
        let terminal = view.read(cx).panes[&2].terminal.clone();
        terminal.read(cx).chat().expect("a Thread").items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect::<Vec<_>>()
    });
    assert_eq!(notes, ["Connected to MCP servers: a, b."], "no row of the Thread says what the servers are");
    // The session is told again (a load of it says the same): nothing is new, and the notices are as they were.
    let before = ids(cx, &view);
    omp_thread(cx, &view, 2, said);
    assert_eq!(ids(cx, &view), before, "a fact that comes again changes nothing");
    // The problem counts, and the pane of the Thread wears its dot.
    assert_eq!(menu_row(cx, &view, 1).as_deref(), Some("Notices (1)"));
    assert_eq!(drawn(cx, handle, "pane-move-dot-"), ["pane-move-dot-2"]);
    // A second server that was left out is told in place, with both names.
    omp_thread(cx, &view, 2, vec![Event::Note { text: "MCP server pages could not start (npx was not found) and was left out.".into(), bad: false }]);
    let again = cx.update(|cx| view.read(cx).notices_list.list.newest_first().next().cloned()).expect("a notice");
    assert_eq!(again.words, "hind, pages did not start. Continuing without them.");
    assert_eq!(again.details.as_deref(), Some("pages: npx was not found"));
    assert_eq!(ids(cx, &view).len(), 2, "still one of each");
}

#[gpui_kit::test]
fn what_a_thread_said_of_its_tool_servers_is_not_kept_for_a_pane_that_was_closed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    omp_thread(cx, &view, 2, vec![Event::Note { text: "xd://: mounted mcp__docs_query, mcp__docs_pages".into(), bad: false }]);
    let told = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).notices_list.told.len());
    assert_eq!(told(cx), 1, "what the Thread of the pane said is kept for the pane while it is there");
    run(cx, handle, &view, |ws, window, cx| ws.close_pane_by_id(2, window, cx));
    assert_eq!(told(cx), 0, "a window that stays open for weeks does not keep the words of every Thread that was closed");
}

#[gpui_kit::test]
fn an_update_that_failed_in_front_of_the_open_update_list_is_kept_and_lights_no_dot_and_one_that_failed_out_of_sight_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1]]);
    run(cx, handle, &view, |ws, _, cx| {
        ws.update.list = true;
        ws.agent_update_noted("codex", &Ending::DidNotTake { still: "0.40".into() }, cx);
    });
    assert_eq!(words(cx, &view), ["Codex is still on 0.40: the update did not take"], "it is kept in the list of notices");
    assert_eq!(cx.update(|cx| view.read(cx).notices_unseen()), 0, "the open list of updates said the same words, so the person had it in front of them");
    assert!(drawn(cx, handle, "pane-move-dot-").is_empty(), "and no `...` wears a dot for it");
    run(cx, handle, &view, |ws, _, cx| {
        ws.update.list = false;
        ws.agent_update_noted("codex", &Ending::DidNotTake { still: "0.40".into() }, cx);
    });
    assert_eq!(cx.update(|cx| view.read(cx).notices_unseen()), 1, "told again with the list shut, it is the one trace of the failure");
    assert_eq!(drawn(cx, handle, "pane-move-dot-"), ["pane-move-dot-1"], "and the head's `...` wears the dot");
}

#[gpui_kit::test]
fn a_command_that_ended_where_nobody_looked_is_kept_and_the_end_of_an_agents_update_is_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    let terminal = cx.update(|cx| view.read(cx).panes[&2].terminal.clone());
    cx.update(|cx| terminal.update(cx, |_, cx| cx.emit(TerminalEvent::CommandDone { failed: true, text: "Command finished: exit 2".to_string() })));
    cx.run_until_parked();
    let list = cx.update(|cx| view.read(cx).notices_list.list.newest_first().cloned().collect::<Vec<_>>());
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!((list[0].words.as_str(), list[0].kind, list[0].pane), ("Command finished: exit 2", Kind::Fact, Some(2)), "a command is not Cursio's problem");
    // An agent's own update: on its new version it is a fact, one that did not take is a problem, the tab that was closed says nothing.
    run(cx, handle, &view, |ws, _, cx| {
        ws.agent_update_noted("claude", &Ending::Took { now: "2.1.9".into() }, cx);
        ws.agent_update_noted("codex", &Ending::DidNotTake { still: "0.40".into() }, cx);
        ws.agent_update_noted("omp", &Ending::Closed, cx);
        ws.agent_update_noted("no-such-agent", &Ending::NotEnded, cx);
    });
    let said = words(cx, &view);
    assert_eq!(said, ["Codex is still on 0.40: the update did not take", "Claude Code is now on 2.1.9", "Command finished: exit 2"]);
    assert_eq!(cx.update(|cx| view.read(cx).notices_unseen()), 1);
}
