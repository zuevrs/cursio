//! What a tile of the new tab's page says of how its agent opens (`AgentList::opens`, `Tile::opens_screen`, `Tile::offers_other`): the list is the window's word and the tile only shows it.
//! A tile that waits for a sign-in offers nothing, and a tile that is no agent's has no other form. Pure: no window and no agent.

use crate::chat_ui::agent_list::{AgentList, AgentRow, Opens};
use crate::chat_ui::start_page::tiles;

fn row(id: &str, name: &str, word: &str, in_use: bool) -> AgentRow {
    AgentRow { id: id.into(), name: name.into(), word: word.into(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

#[test]
fn a_tile_opens_in_the_form_the_list_says_and_offers_the_other_only_where_it_can_be_had() {
    let rows = vec![row("claude-code", "Claude Code", "", true), row("codex", "Codex", "Sign in", false), row("gemini-cli", "Gemini CLI", "", false), row("opencode", "OpenCode", "", false)];
    let opens = [("claude-code", Opens { terminal: true, other: true }), ("codex", Opens { terminal: false, other: true }), ("gemini-cli", Opens { terminal: false, other: true })]
        .into_iter()
        .map(|(id, opens)| (id.to_string(), opens))
        .collect();
    let all = tiles(&AgentList { rows, opens, terminal: true, browser: true, ..AgentList::default() });
    let of = |id: &str| all.iter().find(|tile| tile.id == id).unwrap_or_else(|| panic!("a tile {id}"));
    assert!(of("claude-code").opens_screen && of("claude-code").offers_other, "the Terminal that was chosen, and the Thread as the other form");
    assert!(!of("gemini-cli").opens_screen && of("gemini-cli").offers_other, "a Thread, and the screen as the other form");
    assert!(!of("codex").opens_screen && !of("codex").offers_other, "a tile that waits for a sign-in offers nothing");
    assert!(!of("opencode").opens_screen && !of("opencode").offers_other, "an agent that the list says nothing of is a Thread with no other form");
    for id in ["terminal", "browser"] {
        assert!(!of(id).opens_screen && !of(id).offers_other, "{id} is no agent's");
    }
}
