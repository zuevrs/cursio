//! The twelve names that Claude Code's own screen hides (b2387). Its adapter advertises them with the rest, and the `/` menu of a Thread offered each of them as a row, though
//! Claude Code's screen shows none. The card of Claude Code lists them now (`VendorAcpQuirks::hidden_commands`) and the menu leaves them out. Only the menu: the same name typed
//! by hand is answered as any advertised name is, and every name that is not on the list is a row as it was.

use super::*;
use crate::vendors::VendorId;

/// The twelve, written out here and not read off the card, so that a name that leaves or joins the card shows in the diff of this file.
const HIDDEN: [&str; 12] = [
    "__remote-workflow",
    "workflow-launch-exec",
    "heapdump",
    "design-consent",
    "design-revoke",
    "install-slack-app",
    "project",
    "extra-usage",
    "version",
    "advisor",
    "agents",
    "config",
];

/// What the adapter of Claude Code advertises in these tests: the twelve, and two names that its own screen shows.
const SHOWN: [&str; 2] = ["review", "init"];

/// A Thread of the agent as its card names it, up, with a turn behind it and these commands advertised.
fn thread_of(who: &str, names: &[&str]) -> Talk {
    let mut log = ChatLog { who: who.into(), ready: true, ..ChatLog::default() };
    log.items = vec![Item::User { text: "hello".into(), queued: false, files: Vec::new() }].into();
    log.commands = names.iter().map(|name| Command { name: (*name).into(), about: "what it does".into(), hint: None }).collect();
    Talk::of(&log, true)
}

/// Every name that Claude Code's adapter advertises in these tests, hidden or not.
fn advertised() -> Vec<&'static str> {
    HIDDEN.iter().chain(SHOWN.iter()).copied().collect()
}

fn titles(rows: &[Offer]) -> Vec<String> {
    rows.iter().map(Offer::title).collect()
}

#[test]
fn the_menu_of_a_claude_thread_whose_adapter_advertises_the_twelve_shows_none_and_still_shows_a_name_that_is_not_hidden() {
    let talk = thread_of("Claude Code", &advertised());
    let rows = titles(&offers(&talk, &[], "", usize::MAX));
    for name in HIDDEN {
        assert!(!rows.contains(&format!("/{name}")), "{name}: the screen of Claude Code hides it, and the menu does as well: {rows:?}");
    }
    for name in SHOWN {
        assert!(rows.contains(&format!("/{name}")), "{name}: advertised and not hidden, so it stays a row: {rows:?}");
    }
}

#[test]
fn what_is_typed_of_a_hidden_name_finds_no_row_and_what_is_typed_of_a_shown_name_finds_its_row() {
    let talk = thread_of("Claude Code", &advertised());
    for name in HIDDEN {
        // The whole name and the beginning of it: the same list is looked into with what was typed.
        for typed in [name.to_string(), name.chars().take(3).collect::<String>()] {
            let rows = titles(&offers(&talk, &[], &typed, usize::MAX));
            assert!(!rows.contains(&format!("/{name}")), "{name}, typed {typed:?}: {rows:?}");
        }
    }
    for name in SHOWN {
        let rows = titles(&offers(&talk, &[], name, usize::MAX));
        assert!(rows.contains(&format!("/{name}")), "{name}, typed whole: {rows:?}");
    }
}

#[test]
fn a_hidden_name_typed_by_hand_is_still_the_agents_and_goes_to_it_as_it_was_typed() {
    let talk = thread_of("Claude Code", &advertised());
    for name in HIDDEN {
        for text in [format!("/{name}"), format!("/{name} some words"), format!("/{}", name.to_uppercase())] {
            assert_eq!(said(&talk, &[], &text), Said::Agent, "{text:?}: the agent advertises it, so it is the agent's, as it was before the menu left it out");
        }
    }
    // The same words in a Thread of an agent whose card hides nothing are answered the same way, and show as rows there.
    let other = thread_of("Codex", &advertised());
    let rows = titles(&offers(&other, &[], "", usize::MAX));
    for name in HIDDEN {
        assert_eq!(said(&other, &[], &format!("/{name}")), Said::Agent, "{name}: Codex");
        assert!(rows.contains(&format!("/{name}")), "{name}: a card that hides nothing offers every name its adapter advertises: {rows:?}");
    }
}

#[test]
fn a_name_that_the_adapter_does_not_advertise_is_not_made_a_row_by_the_list() {
    // The list hides rows. It adds none: a Thread that advertises two of the twelve and one more shows that one more only.
    let talk = thread_of("Claude Code", &["heapdump", "agents", "review"]);
    let rows = titles(&offers(&talk, &[], "", usize::MAX));
    assert!(rows.contains(&"/review".to_string()), "{rows:?}");
    for name in HIDDEN {
        assert!(!rows.contains(&format!("/{name}")), "{name}: {rows:?}");
    }
}

#[test]
fn a_skill_of_a_hidden_name_is_a_skill_of_the_person_and_stays_a_row() {
    let skill = Skill { name: "project".into(), about: String::new(), badge: "Claude".into(), path: PathBuf::new(), foreign: false };
    let talk = thread_of("Claude Code", &advertised());
    let rows = offers(&talk, &[skill], "proj", usize::MAX);
    assert!(rows.iter().any(|row| matches!(row, Offer::Skill(skill) if skill.name == "project")), "a person's own skill is not what the adapter advertises: {rows:?}");
    assert!(!rows.iter().any(|row| matches!(row, Offer::Command(command) if command.name == "project")), "{rows:?}");
}

#[test]
fn the_list_is_the_card_of_claude_code_alone_and_its_names_are_plain() {
    for &id in crate::vendors::all() {
        let card = id.spec().acp_quirks.hidden_commands();
        if id == VendorId::Claude {
            assert_eq!(card, HIDDEN, "the twelve of Claude Code, in this order");
            continue;
        }
        assert!(card.is_empty(), "{}: a fact of one agent is its card's alone", id.spec().key);
    }
    let mut seen: Vec<&str> = Vec::new();
    for &name in VendorId::Claude.spec().acp_quirks.hidden_commands() {
        assert!(!name.starts_with('/') && !name.contains(char::is_whitespace) && name == name.to_lowercase(), "{name}: a name as an adapter advertises it: no slash, no space, lower case");
        assert!(!seen.contains(&name), "{name} is in the list twice");
        seen.push(name);
    }
}

#[test]
fn the_names_of_every_agent_are_looked_up_by_the_name_its_thread_tells() {
    // The Thread's `who` is the card's name, the `--name` of its start line, or what the adapter said in `initialize`: all three are Claude Code's.
    for who in ["Claude Code", "claude", "Claude Agent 0.99.0", "claude-code"] {
        let rows = titles(&offers(&thread_of(who, &advertised()), &[], "", usize::MAX));
        assert!(!rows.contains(&"/heapdump".to_string()), "{who}: {rows:?}");
        assert!(rows.contains(&"/review".to_string()), "{who}: {rows:?}");
    }
    // An agent that no card knows hides nothing.
    let rows = titles(&offers(&thread_of("Some Helper", &advertised()), &[], "", usize::MAX));
    assert!(rows.contains(&"/heapdump".to_string()), "{rows:?}");
}
