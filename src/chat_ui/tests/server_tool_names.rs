//! How a call of Cursio's own tool reads in a Thread of dsh (build90 q4). dsh's calls carry the name that its model sees, `mcp__cursio__pane_list`:
//! the shape that Claude Code and omp give a tool of any server (`mcp__github__search_issues`). The row of such a call is two names, the server and
//! the tool (`rich.rs::by_server`, whose pieces `row_look.rs` pins for this very name), and here is what the LIVE line says of one that goes on:
//! it must say it as it says it for any server, so that nothing of dsh's reads otherwise than the rows of the agents that were there first.

use crate::chat::{Item, Tool, ToolState};
use crate::chat_ui::live_line::doing_of;

fn running(title: &str) -> Vec<Item> {
    vec![
        Item::User { text: "go".into(), queued: false, files: Vec::new() },
        Item::Tool(Tool {
            id: "t1".into(),
            title: title.into(),
            kind: "other".into(),
            state: ToolState::Running,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        }),
    ]
}

#[test]
fn the_live_line_says_a_call_of_cursios_tool_from_dsh_as_it_says_a_call_of_any_servers_tool_and_nothing_of_it_is_dshs_alone() {
    let dsh = doing_of(&running("mcp__cursio__pane_list")).expect("a call that goes on is said");
    let claude = doing_of(&running("mcp__github__search_issues")).expect("a call that goes on is said");
    println!("the live line of dsh says {dsh:?}; the one of a call of another server says {claude:?}");
    // The same words, with the names of the other server and tool put in: the line has no rule for dsh.
    let same = claude.replace("github", "cursio").replace("search_issues", "pane_list");
    let same_raw = claude.replace("mcp__github__search_issues", "mcp__cursio__pane_list");
    assert!(dsh == same || dsh == same_raw, "dsh: {dsh:?}, the other server's with its names put in: {same:?} / {same_raw:?}");
    // And it names the tool that is called.
    assert!(dsh.contains("pane_list"), "{dsh:?}");
}

#[test]
fn the_window_reads_the_title_that_dsh_gives_as_a_server_and_a_tool_as_it_reads_any_other() {
    assert_eq!(crate::chat_tools::server_of("mcp__cursio__pane_list"), Some(("cursio".to_string(), "pane_list".to_string())));
    assert_eq!(crate::chat_tools::server_of("mcp__github__search_issues"), Some(("github".to_string(), "search_issues".to_string())));
    // The bare word that the door is called with is no server's tool: the row of it has no server to say.
    assert_eq!(crate::chat_tools::server_of("pane_list"), None);
}
