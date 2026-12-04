//! `/btw question` and `/side question` (b2426). Claude Code, Codex, Cursor Agent and omp each have a `/btw` on their own screens (Codex a `/side` too) and a Thread has the side of its
//! own (`Ask on the side`: a fork of the session that only reads, its card over the pane), which is a better answer than a note that says where the screen is, or than words for a
//! model that has no such command. So the two words are the window's own wherever the agent has no command of the name, with the words after them for the card's question. Whether a
//! side can be asked of THIS Thread is the window's to say (`Talk::side`, `ChatView::side_offer`), and the Thread says why where it cannot: the words are never for the model.

use super::*;

fn thread_of(who: &str, commands: &[&str]) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    log.commands = commands.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect();
    Talk::of(&log, true)
}

/// A Thread in which a side can be asked now (`Talk::side`, which the window sets).
fn with_a_side(who: &str, commands: &[&str]) -> Talk {
    Talk { side: true, ..thread_of(who, commands) }
}

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: String::new(), path: PathBuf::new(), foreign: false }
}

fn titles(rows: &[Offer]) -> Vec<String> {
    rows.iter().map(Offer::title).collect()
}

/// What `text` is when it is a command of the window's own: the first name of the command and the words after the name.
fn own(talk: &Talk, text: &str) -> Option<(&'static str, String)> {
    match said(talk, &[], text) {
        Said::Own(which, words) => Some((which.names()[0], words)),
        _ => None,
    }
}

/// The rows of the window's own side in `rows`.
fn doors(rows: &[Offer]) -> usize {
    rows.iter().filter(|row| matches!(row, Offer::Builtin(own) if own.which == Builtin::Side)).count()
}

#[test]
fn btw_and_side_are_the_windows_own_in_a_thread_of_any_agent_that_has_no_such_command_of_its_own() {
    for who in ["Claude Code", "Codex", "Cursor Agent", "omp", "OpenCode", "pi", "dsh", "Grok", "Gemini CLI", "Helper"] {
        let talk = thread_of(who, &[]);
        for (text, words) in [("/btw", ""), ("/btw what is a lifetime?", "what is a lifetime?"), ("/side what is a lifetime?", "what is a lifetime?"), ("  /BTW  x  ", "x")] {
            assert_eq!(own(&talk, text), Some(("btw", words.to_string())), "{who}: {text:?}: {:?}", said(&talk, &[], text));
        }
    }
}

#[test]
fn what_the_agent_or_a_skill_says_it_has_under_btw_or_side_is_theirs_and_a_word_that_only_begins_like_them_is_nobodys() {
    assert_eq!(said(&thread_of("Claude Code", &["btw"]), &[], "/btw x"), Said::Agent);
    assert_eq!(said(&thread_of("Codex", &[]), &[skill("side")], "/side x"), Said::Agent);
    // The other word is not touched by it: an agent that has a `/side` of its own is still asked `/btw` on the side.
    assert_eq!(own(&thread_of("Codex", &["side"]), "/btw x"), Some(("btw", "x".to_string())));
    // A word that begins like them, a path and the same name in the middle of words are for the agent.
    for text in ["/btwo what", "/sideways", "/usr/bin/env x", "look at /btw please"] {
        assert_eq!(said(&thread_of("Claude Code", &[]), &[], text), Said::Agent, "{text:?}");
    }
}

#[test]
fn the_menu_lists_btw_as_the_door_where_a_side_can_be_asked_and_in_no_other_thread() {
    for who in ["Claude Code", "Codex", "Cursor Agent", "omp"] {
        let up = with_a_side(who, &[]);
        assert_eq!(titles(&offers(&up, &[], "bt", 40)), ["/btw"], "{who}");
        assert!(titles(&offers(&up, &[], "", 40)).contains(&"/btw".to_string()), "{who}: a bare slash lists it among the window's own");
        // Where no side can be asked the menu has no door that would only refuse (typed, the Thread says why).
        let none = thread_of(who, &[]);
        assert_eq!(doors(&offers(&none, &[], "bt", 40)), 0, "{who}");
        assert_eq!(doors(&offers(&none, &[], "", 40)), 0, "{who}");
    }
    // `side` is the other name of the row: it is found by it.
    assert_eq!(titles(&offers(&with_a_side("Codex", &[]), &[], "sid", 40)), ["/side"]);
}

#[test]
fn a_name_that_the_agent_or_a_skill_has_is_theirs_in_the_menu_and_the_window_offers_the_other() {
    // The agent has `/btw`: its row stays and the window adds none under that name, but `/side` is still the window's.
    let claude = with_a_side("Claude Code", &["btw"]);
    let rows = offers(&claude, &[], "bt", 40);
    assert!(matches!(rows[..], [Offer::Command(_)]), "{rows:?}");
    assert_eq!(titles(&rows), ["/btw"]);
    let rows = offers(&claude, &[], "sid", 40);
    assert_eq!((doors(&rows), titles(&rows)), (1, vec!["/side".to_string()]));
    // A skill of the name is the same.
    let codex = with_a_side("Codex", &[]);
    let rows = offers(&codex, &[skill("side")], "sid", 40);
    assert!(matches!(rows[..], [Offer::Skill(_)]), "{rows:?}");
    assert_eq!(doors(&offers(&codex, &[skill("side")], "bt", 40)), 1);
    // Both names taken: the window has no row of its own for the side at all.
    let both = with_a_side("Codex", &["side", "btw"]);
    assert_eq!(doors(&offers(&both, &[], "", 40)), 0);
}
