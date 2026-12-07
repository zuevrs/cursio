//! Devin CLI in the list of agents that a Thread can be with (the card of Devin, its eighth part: the window test). The list shows an agent that is here and that Cursio has a
//! card for, one line each, and the tip of its row says what its card lacks; a Devin that is not here is no row. No agent runs: the panes are stand-ins whose session is
//! closed, and the agents of the catalogue are the config's own, named as the cards name them, whose program is `sh`.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch::agent_rows;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::catalogue::{Entry, Kind as EntryKind, State};
use crate::config::AcpAgentConfig;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 87;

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
fn devin_is_a_row_of_the_list_where_its_program_is_here_and_none_where_it_is_not() {
    let entries = vec![entry("claude-code", "Claude Code"), entry("devin", "Devin")];
    let has_devin = |state: fn() -> State| agent_rows(&entries, None, None, "Claude Code", &|_| state(), &|_| None, &|_| 0).rows.iter().any(|row| row.name == "Devin");
    assert!(has_devin(|| State::Ready), "its program is here and its card is known");
    assert!(has_devin(|| State::Found));
    assert!(has_devin(|| State::NeedsSignIn), "a row that waits for a sign-in, with the word `Sign in` at its right");
    assert!(!has_devin(|| State::NotFound), "an agent that is not here is no row: the last line of the list is the way to it");
}

#[gpui_kit::test]
fn the_threads_list_has_devin_as_one_row_with_the_mark_and_the_tip_that_its_card_gives(cx: &mut TestAppContext) {
    let home = TestHome::new("devin-row");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.builtin_agents = Some(false);
            ws.config.default_chat_agent = Some("Claude Code".to_string());
            let own = |name: &str| AcpAgentConfig { name: name.to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() };
            ws.config.own_acp = vec![own("Claude Code"), own("Devin")];
        })
    });
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    let list = cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx)).expect("the Thread has the list");
    let names: Vec<&str> = list.rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Claude Code", "Devin"], "the agent in use first, then Devin, once");
    let devin = list.rows.iter().find(|row| row.name == "Devin").expect("Devin is a row");
    assert!(devin.word.is_empty() && !devin.in_use, "a program that is here and has said nothing is ready: no word at its right");
    // What its card lacks: no numbers of its plan. Mended to the new fact: its card says where `initialize` tells that a second prompt is taken into the turn that runs
    // (`prompt_in_turn_flag`), so `Send now` no longer stops its turn and the line has no third fact. Mended again, over the line: its card has a side now (its mode `ask`), so side questions are no longer
    // among the things it lacks.
    assert_eq!(devin.lacks, "no usage numbers");
    assert_eq!(devin.tip_lines(), [crate::testkit::PROGRAM_HERE, "Devin does not tell how much of its plan is left"]);
    assert!(matches!(crate::chat_ui::agent_list::face_of("Devin"), crate::widgets::Face::Logo("cursio/logo-devin.svg")), "its mark is the logo that its card names");
}
