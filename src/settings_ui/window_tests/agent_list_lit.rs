//! The line of an agent in the Agents list is lit as ONE thing: the part of the window that the pointer lights is the whole line, the button at its end included, so that the fill does
//! not stop short of the button and leave a seam under it.

use super::agent_list::{entries_named, home_of, row_of, the_list};
use super::*;
use crate::catalogue::State;

/// The name that the button at the end of an agent's line is drawn under.
fn button_of(name: &str) -> String {
    row_of(name).replacen("agent-page-row-", "agent-list-action-", 1)
}

#[gpui_kit::test]
fn the_box_that_is_lit_for_a_line_of_the_list_holds_the_button_at_its_end(cx: &mut TestAppContext) {
    let home = home_of("lit-holds-button");
    // One agent that is not on this computer: its line has the button that gets it at its end.
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::NotFound)).collect();
    let (_guard, handle, _view) = the_list(cx, &Config::default(), agents, &home);
    // MENDED to the new fact: where nothing is here yet the list is one line that counts the agents, and a press on it opens their lines.
    click(cx, handle, "agents-missing-toggle");
    let boxes = drawn(cx, handle);
    let (line, button) = (row_of("Claude Code"), button_of("Claude Code"));
    assert!(boxes.has(&line) && boxes.has(&button), "the line and its button are drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("agent-")).collect::<Vec<_>>());
    let (line, button) = (boxes.at(&line), boxes.at(&button));
    assert!(
        button.x >= line.x && button.right() <= line.right() && button.y >= line.y && button.bottom() <= line.bottom(),
        "the fill of the line lies under its button: the line is {line:?} and the button {button:?}"
    );
    assert!(line.x < button.x, "the line begins before its button, and a press there opens the page of the agent: {line:?} and {button:?}");
    let _ = std::fs::remove_dir_all(&home);
}
