//! What the list of agents knows of what each agent lacks (`fix186` t6, b766; research29 F5: `Ask on the side` was found by pressing it and being refused, and
//! `Send now` by seeing the turn that ran end). It is a fact of the agent's card. Since `build162_agent_list_plain` (the owner's A610, "непонятные надписи хз для
//! чего") it is NOT a line under the name: every row is one line, the facts stay as data (what a script is told) and the tip of the row says each as a sentence.
//! No agent runs: the panes are stand-ins whose session is closed, and the agents of the catalogue are the config's own, named as the cards name their agents,
//! whose program is `sh`.

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::agent_switch::agent_rows;
use super::super::popover_kit::spots;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::catalogue::{Entry, Kind as EntryKind, State};
use crate::config::AcpAgentConfig;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THREAD: PaneId = 87;

/// A catalogue of four: three that the cards of Claude Code, Cursor Agent and pi know by their names, and Alpha, whom no card knows.
fn named_as_the_cards_do(ws: &mut Workspace) {
    ws.config.builtin_agents = Some(false);
    ws.config.default_chat_agent = Some("Claude Code".to_string());
    let own = |name: &str| AcpAgentConfig { name: name.to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() };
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
    // Alpha stands for an agent of the person's own that no card knows: it is a row because the person added it (`is_a_row`).
    let entries = vec![entry("claude-code", "Claude Code"), entry("cursor-agent", "Cursor Agent"), entry("gemini", "Gemini CLI"), Entry { own: true, ..entry("alpha", "Alpha") }, entry("omp", "omp"), entry("delta", "Delta")];
    let state = |entry: &Entry| if entry.id == "delta" { State::NotFound } else { State::Ready };
    let list = agent_rows(&entries, None, None, "Claude Code", &state, &|_| None, &|_| 0);
    let lacks = |name: &str| list.rows.iter().find(|row| row.name == name).unwrap_or_else(|| panic!("{name} is a row")).lacks.clone();
    assert_eq!(lacks("Claude Code"), "", "Claude Code lacks none of the three");
    // Mended to the new fact (`limits::reads_plan_usage`): the window reads the plan numbers of Cursor Agent and omp, so their rows no longer say that they tell none.
    assert_eq!(lacks("Cursor Agent"), "stops to send");
    assert_eq!(lacks("Gemini CLI"), "stops to send \u{b7} no usage numbers");
    assert_eq!(lacks("omp"), "");
    assert_eq!(lacks("Alpha"), "", "no card knows Alpha, and nothing is said of what is not known");
    assert!(list.rows.iter().all(|row| row.name != "Delta"), "an agent that is not here is no row, so nothing is said of what it lacks");
    // An agent in use that is not in the catalogue at all is a row too, with what its card says.
    let list = agent_rows(&[], None, None, "Cursor Agent 1.2", &state, &|_| None, &|_| 0);
    assert_eq!(list.rows[0].lacks, "stops to send", "the agent in use that no entry is: its card is found by the name it gave");
}

#[gpui_kit::test]
fn every_row_is_one_line_whatever_its_agent_lacks_and_the_tip_of_the_row_says_what_it_lacks(cx: &mut TestAppContext) {
    // MENDED to the new fact (`build162_agent_list_plain`, A610). It pinned that a row of an agent that lacks something is two lines tall and has the quiet line
    // `agent-list-NAME-lacks` under its name (and that the others have none); now NO row has that line, every row is the one line of the others, and what the agent
    // lacks is said by the tip of its row.
    let home = TestHome::new("lacks-rows");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| named_as_the_cards_do(ws)));
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    open_list(cx, handle, &ws);
    let seen = spots(cx, handle, "agent-list-");
    let names = || format!("{:?}", seen.keys().collect::<Vec<_>>());
    assert!(seen.keys().all(|name| !name.ends_with("-lacks")), "no row has a line of what its agent lacks under its name: {}", names());
    let one_line = seen["agent-list-claude-code"][3];
    assert!((one_line - crate::controls::MENU_ROW).abs() < 0.5, "a row is one line, as tall as a row of any menu: {one_line}");
    for slug in ["claude-code", "cursor-agent", "pi", "alpha"] {
        let row = *seen.get(&format!("agent-list-{slug}")).unwrap_or_else(|| panic!("{slug} is a row: {}", names()));
        assert!((row[3] - one_line).abs() < 0.5, "{slug}: a row is one line tall, whatever its agent lacks: {row:?} against {one_line}");
    }
    // Mended to the new fact, over the line: pi has a side now, so of the three facts it lacks two. They are the sentences of the tip of its row, after the command (the stand-ins run `sh`), and Claude Code, which lacks
    // none, and Alpha, which no card knows, have the command only.
    let list = cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx)).expect("the Thread has the list");
    let tip = |name: &str| list.rows.iter().find(|row| row.name == name).unwrap_or_else(|| panic!("{name} is a row")).tip_lines();
    assert_eq!(
        tip("pi"),
        [crate::testkit::PROGRAM_HERE, "Send now stops pi's turn and sends the message as a new one", "pi does not tell how much of its plan is left"]
    );
    assert_eq!(tip("Claude Code"), [crate::testkit::PROGRAM_HERE]);
    assert_eq!(tip("Alpha"), [crate::testkit::PROGRAM_HERE], "an agent that no card knows says nothing of what it lacks");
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
    // MENDED to the new fact (`build162_agent_list_plain`): an agent that is only found has no word, so no brackets (they were `[Found]` on every row); what an
    // agent lacks stands where the brackets were.
    assert!(said.contains("Claude Code (in use) (1 open); "), "a row that lacks nothing is told by its name, and what follows is its count and then the next row: {said}");
    assert!(said.contains("Cursor Agent (lacks: stops to send)"), "{said}");
    assert!(said.contains("pi (lacks: stops to send \u{b7} no usage numbers)"), "{said}");
    assert!(said.contains("Alpha") && !said.contains("Alpha (lacks"), "{said}");
}
