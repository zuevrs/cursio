//! The list of agents says how many panes of an agent are open now (`build159_one_agent_row`, item 9): a quiet `2 open` at the right of the row of an agent
//! that has panes in the window, and nothing for one that has none. Pure: no window and no agent.

use crate::chat_ui::agent_list::{AgentList, AgentRow, describe, open_words};

fn row(name: &str, open: usize) -> AgentRow {
    AgentRow {
        id: name.to_lowercase(),
        name: name.into(),
        word: "Ready".into(),
        command: String::new(),
        note: String::new(),
        lacks: String::new(),
        in_use: false,
        install: None,
        open,
    }
}

#[test]
fn the_agent_list_says_how_many_are_open() {
    // The words: none for an agent with no pane, and the number for one that has some.
    assert_eq!([0, 1, 2, 12].map(open_words), [None, Some("1 open".to_string()), Some("2 open".to_string()), Some("12 open".to_string())]);
    // What a script is told of the list carries them after the brackets, where the old words of a row still stand.
    let list = AgentList { rows: vec![row("Claude Code", 2), row("Codex", 0), AgentRow { lacks: "no usage numbers".into(), ..row("omp", 1) }], ..AgentList::default() };
    assert_eq!(describe(&list), "Claude Code [Ready] (2 open); Codex [Ready]; omp [Ready] (lacks: no usage numbers) (1 open)");
}
