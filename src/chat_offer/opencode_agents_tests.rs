//! `/agents` in a Thread of OpenCode (b2397). What OpenCode calls its agents are `build` and `plan`, which is what its footer lists as modes, so its `/agents` is the window's
//! `/mode` under the word that OpenCode's own screen has for it: the picks of the modes, or the mode that the words name. Before this the card listed `agents` among the
//! commands of OpenCode's screen, and a typed `/agents` was a note that says it is a screen. The word is OpenCode's alone: Claude Code's and Codex's list their subagents under
//! it and omp's browses them, and each of those is theirs.

use super::*;
use crate::chat_options::fixtures;

fn thread_of(who: &str, settings: Vec<Setting>) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, settings, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    Talk::of(&log, true)
}

fn opencode() -> Talk {
    thread_of("OpenCode", fixtures::learned(&fixtures::opencode()))
}

/// What `text` is when it is a command of the window's own: the first name of the command and the words after the name.
fn own(talk: &Talk, text: &str) -> Option<(&'static str, String)> {
    match said(talk, &[], text) {
        Said::Own(which, words) => Some((which.names()[0], words)),
        _ => None,
    }
}

#[test]
fn agents_is_the_mode_command_in_a_thread_of_opencode_that_has_a_mode_and_the_screens_where_it_has_none() {
    for (text, words) in [("/agents", ""), ("/agents plan", "plan"), ("/AGENTS  build ", "build")] {
        assert_eq!(own(&opencode(), text), Some(("mode", words.to_string())), "{text:?}: {:?}", said(&opencode(), &[], text));
    }
    // Before OpenCode has listed what it can change there is no mode to change: the word is the command of its screen that it was, and no words for its model.
    assert_eq!(said(&thread_of("OpenCode", Vec::new()), &[], "/agents"), Said::Away("agents"));
}

#[test]
fn agents_is_a_row_of_the_menu_that_changes_the_mode_and_there_is_no_second_row_for_the_screen() {
    let rows = offers(&opencode(), &[], "agents", 40);
    assert!(rows.iter().any(|row| matches!(row, Offer::Builtin(own) if own.name == "agents")), "the row is the command of the window's own: {rows:?}");
    assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(away) if away.name == "agents")), "and the screen has no row of its own for the name: {rows:?}");
    // Where there is nothing to change, the row of the screen is what it was.
    let rows = offers(&thread_of("OpenCode", Vec::new()), &[], "agents", 40);
    assert!(rows.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "agents")), "{rows:?}");
}

#[test]
fn nobody_elses_agents_is_the_mode_command() {
    // Each of these has modes that `/mode` changes, and an `/agents` of its own screen or of its own advertising.
    for (who, handshake) in [("Claude Code", fixtures::claude_code()), ("Codex", fixtures::codex()), ("omp", fixtures::omp_reasoning()), ("Cursor Agent", fixtures::cursor_select())] {
        let talk = thread_of(who, fixtures::learned(&handshake));
        assert_eq!(own(&talk, "/agents"), None, "{who}: {:?}", said(&talk, &[], "/agents"));
    }
    assert_eq!(said(&thread_of("Codex", fixtures::learned(&fixtures::codex())), &[], "/agents"), Said::Away("agents"));
    assert_eq!(said(&thread_of("omp", fixtures::learned(&fixtures::omp_reasoning())), &[], "/agents"), Said::Held("agents"));
}
