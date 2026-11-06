//! The list of agents says, in ONE quiet line under an agent's name, what the agent lacks (`fix186` t6, b766; research29 F5: `Ask on the side` was found by
//! pressing it and being refused, and `Send now` by seeing the turn that ran end). The line is a fact of the agent's card and is drawn only where something is
//! missing, so Claude Code and Codex stand as they did, in one line; the whole words are in the row's tip and in what a script is told. No agent runs: the panes
//! are stand-ins whose session is closed, and the agents of the catalogue are the config's own, named as the cards name their agents, whose program is `sh`.

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::agent_switch::agent_rows;
use super::super::popover_kit::spots;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::catalogue::{Entry, Kind as EntryKind, State};
use crate::config::AcpAgentConfig;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THREAD: PaneId = 87;

/// A catalogue of four: three that the cards of Claude Code, Cursor Agent and pi know by their names, and Alpha, whom no card knows.
fn named_as_the_cards_do(ws: &mut Workspace) {
    ws.config.builtin_agents = Some(false);
    ws.config.default_chat_agent = Some("Claude Code".to_string());
    let own = |name: &str| AcpAgentConfig { name: name.to_string(), command: "sh".to_string(), ..Default::default() };
    ws.config.own_acp = vec![own("Claude Code"), own("Cursor Agent"), own("pi"), own("Alpha")];
}

/// The list of agents, opened from the name in the head of the Thread as the pane's head opens it.
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let at = ws.head_door_at(THREAD);
            ws.open_head_door(THREAD, at, window, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn entry(id: &str, name: &str) -> Entry {
    Entry {
        id: id.to_string(),
        name: name.to_string(),
        kind: EntryKind::Acp,
        command: vec![id.to_string()],
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: id.to_string(),
        own: false,
    }
}

#[test]
fn a_row_is_made_with_what_the_card_of_its_agent_says_it_lacks() {
    let entries = vec![entry("claude-code", "Claude Code"), entry("cursor-agent", "Cursor Agent"), entry("gemini", "Gemini CLI"), entry("alpha", "Alpha"), entry("omp", "omp"), entry("delta", "Delta")];
    let state = |entry: &Entry| if entry.id == "delta" { State::NotFound } else { State::Ready };
    let list = agent_rows(&entries, None, None, "Claude Code", &state, &|_| None, &|_| 0);
    let lacks = |name: &str| list.rows.iter().find(|row| row.name == name).unwrap_or_else(|| panic!("{name} is a row")).lacks.clone();
    assert_eq!(lacks("Claude Code"), "", "Claude Code lacks none of the three");
    assert_eq!(lacks("Cursor Agent"), "stops to send \u{b7} no usage numbers");
    assert_eq!(lacks("Gemini CLI"), "stops to send \u{b7} no usage numbers");
    assert_eq!(lacks("omp"), "no usage numbers");
    assert_eq!(lacks("Alpha"), "", "no card knows Alpha, and nothing is said of what is not known");
    assert!(list.more.iter().all(|row| row.lacks.is_empty()), "an agent that is not here says that it is not, and what installs it: nothing else");
    // An agent in use that is not in the catalogue at all is a row too, with what its card says.
    let list = agent_rows(&[], None, None, "Cursor Agent 1.2", &state, &|_| None, &|_| 0);
    assert_eq!(list.rows[0].lacks, "stops to send \u{b7} no usage numbers", "the agent in use that no entry is: its card is found by the name it gave");
}

#[gpui_kit::test]
fn a_row_that_lacks_something_has_one_quiet_line_under_its_name_and_the_others_have_none(cx: &mut TestAppContext) {
    let home = TestHome::new("lacks-rows");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| named_as_the_cards_do(ws)));
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    open_list(cx, handle, &ws);
    let seen = spots(cx, handle, "agent-list-");
    let names = || format!("{:?}", seen.keys().collect::<Vec<_>>());
    for none in ["claude-code", "alpha"] {
        assert!(!seen.contains_key(&format!("agent-list-{none}-lacks")), "{none} lacks nothing that is said, so no line: {}", names());
    }
    let one_line = seen["agent-list-claude-code"][3];
    assert!((seen["agent-list-alpha"][3] - one_line).abs() < 0.5, "a row that lacks nothing is one line tall, as it was: {:?} {:?}", seen["agent-list-alpha"], seen["agent-list-claude-code"]);
    for slug in ["cursor-agent", "pi"] {
        let (row, line) = (seen[&format!("agent-list-{slug}")], *seen.get(&format!("agent-list-{slug}-lacks")).unwrap_or_else(|| panic!("{slug} has its line: {}", names())));
        assert!(row[3] >= 39.5 && row[3] > one_line + 8.0, "{slug}: a row with the line is two lines tall: {row:?} against {one_line}");
        assert!(line[1] >= row[1] && line[1] + line[3] <= row[1] + row[3] + 0.5, "{slug}: the line is in its row: {line:?} {row:?}");
        assert!(line[3] < 20.0, "{slug}: the line is one line of 11.5 points, never two: {line:?}");
        assert!(line[0] >= row[0] + 20.0, "{slug}: it stands to the right of the mark, under the name: {line:?} {row:?}");
        assert!(line[0] + line[2] <= row[0] + row[2] + 0.5, "{slug}: and ends inside the row, cut with an ellipsis where it is long: {line:?} {row:?}");
    }
}

#[gpui_kit::test]
fn a_script_is_told_what_each_agent_lacks_after_its_word_and_the_rows_that_lack_nothing_are_told_as_they_were(cx: &mut TestAppContext) {
    let home = TestHome::new("lacks-describe");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| named_as_the_cards_do(ws)));
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    open_list(cx, handle, &ws);
    let said = cx.update(|cx| {
        let ws = ws.read(cx);
        ws.door_describe(ws.pane_menu.as_ref().and_then(|menu| menu.door.as_ref()).expect("a door"), cx)
    });
    // Since build159 item 9 an agent that is open in a pane of this window says how many after its brackets, `(1 open)`: what follows the brackets of this row, which
    // lacks nothing, is that count and then the next row.
    assert!(said.contains("Claude Code (in use) [Found] (1 open); "), "a row that lacks nothing is told as it was, and what follows its brackets is its count and then the next row: {said}");
    assert!(said.contains("Cursor Agent [Found] (lacks: stops to send \u{b7} no usage numbers)"), "{said}");
    assert!(said.contains("pi [Found] (lacks: no side questions \u{b7} stops to send \u{b7} no usage numbers)"), "{said}");
    assert!(said.contains("Alpha [Found]") && !said.contains("Alpha [Found] (lacks"), "{said}");
}
