//! The Board's card and the family bar over a Thread's field say the same words for the same facts (`build159_one_agent_row`, item 6): both are
//! made through the one row of an agent's panel (`agent_row`), so the name, the state's word, its tone and the model line of one agent read the same
//! in either, in every state. The cards keep their own shape; what is pinned here is what they SAY. No program starts: the panes say how they stand.

use super::names_tests::{attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::agent_row::{self, Row};
use crate::rail::Look;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_board_and_the_family_bar_say_the_same_words_for_the_same_facts(cx: &mut TestAppContext) {
    let states = [
        (AgentState::Working, Look::Working, "Working"),
        (AgentState::Waiting, Look::Waiting, "Needs you"),
        (AgentState::Error, Look::Error, "Failed"),
        (AgentState::Done, Look::Done, "Done"),
    ];
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, (state, _, _)) in states.iter().enumerate() {
            let task = format!("Task number {n}");
            attach_tab(&mut ws, &pane_info(n as u32 + 1, "claude", Some(status_of(*state, "It said something", &task, 1))), None, window, cx);
        }
        ws.active = 0;
        ws
    });
    open(cx, &opened, ViewMode::Board);
    let faces = opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let (laid, titles) = (ws.board_layout(&agents, cx), ws.tab_titles(&agents, cx));
        let overview = ws.overview.as_ref().expect("the overview is open");
        (0..states.len()).map(|ix| ws.inbox_face(ix, &laid, &agents, &titles, overview, false, cx).row()).collect::<Vec<Row>>()
    });
    for (row, (_, look, word)) in faces.iter().zip(states) {
        // The family bar makes the row of the same agent through the same constructor from the same look.
        let bar = Row::standing(row.name.clone(), look, false);
        let (board, family) = (agent_row::lines(row, 300.0), agent_row::lines(&bar, 300.0));
        assert_eq!(board.name, family.name, "{word}: the name");
        assert_eq!(board.word, family.word, "{word}: the state's word");
        assert_eq!(board.word.as_deref(), Some(word), "{word}: the one set of words of every list of agents");
        assert_eq!((row.tone, row.status), (bar.tone, bar.status), "{word}: the colour of its word and of its mark");
        assert_eq!(row.how, None, "{word}: a Terminal agent says no model: nothing is made up");
        assert!(row.says.as_deref().is_some_and(|says| !says.is_empty()), "{word}: and the card has its sentence: {row:?}");
    }
    // A Thread that knows its model says it the same way in both (`family::how_words` is the one place that words it).
    let mut with = faces[0].clone();
    with.how = Some("Sonnet 5.5 \u{b7} high".to_string());
    let text = agent_row::lines(&with, 300.0).text();
    assert!(text.ends_with("Sonnet 5.5 \u{b7} high"), "the model is the last line of the row, as in the bar's: {text:?}");
}
