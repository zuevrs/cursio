//! `/mcp`, `/mcps` and `/connectors` as one door (`slash_doors`, `Door::Servers`): the sheet of Customize on its Servers pill, narrowed to the agent of the Thread. Which words are the door's, which
//! agents have it, which agent keeps a word for itself, and where its row stands in the `/` menu. The agents' screens spell the one command each its own way (Cursor Agent and OpenCode `/mcps`, pi
//! `/mcp`, others `/connectors`), and where the sheet reads the agent's servers a typed one of the three words opens it instead of sending the person to a terminal. No window and no agent:
//! `Talk` is the copy of a Thread that the menu and Enter read.

use crate::chat::Command;
use crate::chat_offer::{self, Offer, Said, Skill, Talk};
use crate::chat_ui::slash_doors::{self, Door};
use crate::vendors::customize::Cell;
use crate::vendors::own_screen::Way;
use std::path::PathBuf;

const WORDS: [&str; 3] = ["mcp", "mcps", "connectors"];

fn thread_of(who: &str) -> Talk {
    Talk { who: who.into(), ready: true, screen: true, ..Talk::default() }
}

fn command(name: &str) -> Command {
    Command { name: name.into(), about: "The agent's own".into(), hint: None }
}

fn skill(name: &str) -> Skill {
    Skill { name: name.into(), about: String::new(), badge: "Project".into(), path: PathBuf::new(), foreign: false }
}

fn titles(rows: &[Offer]) -> Vec<String> {
    rows.iter().map(Offer::title).collect()
}

/// The rows of a menu for `typed`, with the doors woven in, and which of the rows are doors.
fn menu(talk: &Talk, typed: &str) -> (Vec<Offer>, Vec<Option<Door>>) {
    slash_doors::woven(chat_offer::offers(talk, &[], typed, 40), talk, &[], typed, 40)
}

#[test]
fn the_three_words_are_the_one_door_whatever_their_case_and_nothing_else_is() {
    assert_eq!(Door::Servers.names(), WORDS);
    assert_eq!(Door::Servers.names()[0], "mcp", "a bare slash lists it by the first");
    for name in ["mcp", "MCP", "Mcp", "mcps", "MCPS", "connectors", "Connectors", "CONNECTORS"] {
        assert_eq!(Door::named(name), Some(Door::Servers), "{name}");
    }
    for name in ["", "mc", "mcpp", "mcp ", "/mcp", "server", "servers", "mcp-servers", "connector", "connect", "connectorss"] {
        assert_eq!(Door::named(name), None, "{name:?}");
    }
    assert!(Door::ALL.contains(&Door::Servers));
    assert!(Door::Servers.listed_bare(), "it closes nothing, so a bare slash lists it");
    assert!(!Door::Servers.about().is_empty(), "a row says what it does");
}

#[test]
fn cursor_agent_opencode_and_pi_have_the_door_by_each_of_the_three_words() {
    for who in ["Cursor Agent", "OpenCode", "pi"] {
        let talk = thread_of(who);
        assert!(slash_doors::open_in(&talk, &[]).contains(&Door::Servers), "{who}");
        for text in ["/mcp", "/mcps", "/connectors", "  /MCP  ", "/Mcps", "/CONNECTORS"] {
            assert_eq!(slash_doors::typed(&talk, &[], text), Some(Door::Servers), "{who}: {text:?}");
        }
        // Words after the name are no door's, and nor is a name that only begins as one: they go where `chat_offer::said` sends them.
        for text in ["/mcp list", "/mcps\nmore", "mcp", "/ mcp", "//mcp", "/mcpx", "/connect", "/servers"] {
            assert_eq!(slash_doors::typed(&talk, &[], text), None, "{who}: {text:?}");
        }
    }
    // What the door takes the place of: Cursor Agent's and OpenCode's `/mcps` and every agent's `/mcp` were a screen of the agent's terminal.
    for who in ["Cursor Agent", "OpenCode"] {
        assert_eq!(chat_offer::said(&thread_of(who), &[], "/mcps"), Said::Away("mcps"), "{who}");
    }
    assert_eq!(chat_offer::said(&thread_of("pi"), &[], "/mcp"), Said::Away("mcp"));
}

#[test]
fn an_agent_that_runs_its_own_mcp_in_the_thread_or_whose_servers_are_not_read_has_no_door() {
    // Claude Code, Codex and omp advertise `/mcp` and run it in the Thread: it is theirs even before they have told their commands.
    for who in ["Claude", "Codex", "omp"] {
        let talk = thread_of(who);
        assert!(!slash_doors::open_in(&talk, &[]).contains(&Door::Servers), "{who}");
        for word in WORDS {
            assert_eq!(slash_doors::typed(&talk, &[], &format!("/{word}")), None, "{who}: /{word}");
        }
    }
    let omp = Talk { commands: vec![command("mcp")], ..thread_of("omp") };
    assert_eq!(slash_doors::typed(&omp, &[], "/mcp"), None, "omp advertises /mcp: it keeps it as the agent's");
    // dsh's servers are not read, and an agent that the cards do not know has no sheet to narrow to.
    for who in ["dsh", "Helper", ""] {
        assert!(!slash_doors::open_in(&thread_of(who), &[]).contains(&Door::Servers), "{who:?}");
    }
    // The word is still what it was for them: the agent's screen.
    assert_eq!(chat_offer::said(&thread_of("Claude"), &[], "/mcp"), Said::Away("mcp"));
}

#[test]
fn the_door_is_there_for_exactly_the_cards_that_have_servers_to_read_and_run_no_mcp_in_the_thread() {
    let mut with = Vec::new();
    for id in crate::testkit::vendors::all() {
        let card = id.spec();
        let talk = thread_of(card.display_name);
        let wanted = matches!(card.customize.servers, Cell::Has(_)) && !matches!(card.own_screen.servers, Way::Thread(_));
        assert_eq!(slash_doors::open_in(&talk, &[]).contains(&Door::Servers), wanted, "{}: the card's servers are {:?} and its own screen takes `/mcp` as {:?}", card.display_name, card.customize.servers, card.own_screen.servers);
        if wanted {
            with.push(card.key);
        }
    }
    for key in ["cursor", "opencode", "pi"] {
        assert!(with.contains(&key), "{key} has the door: {with:?}");
    }
    for key in ["claude", "codex", "omp", "dsh"] {
        assert!(!with.contains(&key), "{key} has none: {with:?}");
    }
}

#[test]
fn a_name_that_the_agent_advertises_or_a_skill_has_stays_the_agents_and_the_others_stay_the_doors() {
    let theirs = Talk { commands: vec![command("mcps")], ..thread_of("Cursor Agent") };
    assert_eq!(slash_doors::typed(&theirs, &[], "/mcps"), None, "an agent that advertises a /mcps of its own is not taken from");
    assert_eq!(slash_doors::typed(&theirs, &[], "/mcp"), Some(Door::Servers), "its other names are still the door's");
    assert_eq!(slash_doors::typed(&theirs, &[], "/connectors"), Some(Door::Servers));
    assert!(slash_doors::open_in(&theirs, &[]).contains(&Door::Servers));
    assert_eq!(slash_doors::typed(&thread_of("OpenCode"), &[skill("Connectors")], "/connectors"), None, "a skill of that name is the agent's too");
    assert_eq!(slash_doors::typed(&thread_of("OpenCode"), &[skill("Connectors")], "/mcp"), Some(Door::Servers));
    // Where the agent has taken all three there is no door left.
    let all = Talk { commands: WORDS.iter().map(|word| command(word)).collect(), ..thread_of("pi") };
    assert!(!slash_doors::open_in(&all, &[]).contains(&Door::Servers));
    for word in WORDS {
        assert_eq!(slash_doors::typed(&all, &[], &format!("/{word}")), None, "/{word}");
    }
    // In the menu the door is listed by a name that is left, and the agent's own row of the name it has is the agent's and no door's.
    let (rows, doors) = menu(&theirs, "mc");
    let names = titles(&rows);
    let ours: Vec<String> = rows.iter().zip(&doors).filter(|(_, door)| door.is_some()).map(|(row, _)| row.title()).collect();
    assert_eq!(ours, ["/mcp"], "the name that the agent has not taken: {names:?}");
    assert_eq!(names.iter().filter(|name| *name == "/mcps").count(), 1, "the agent's own, once: {names:?}");
}

#[test]
fn a_bare_slash_lists_the_door_after_skills_for_an_agent_that_has_it_and_never_for_one_that_has_not() {
    let (rows, doors) = menu(&thread_of("Cursor Agent"), "");
    let names = titles(&rows);
    let at = names.iter().position(|name| name == "/mcp").expect("a bare slash lists it");
    assert_eq!(doors[at], Some(Door::Servers));
    assert!(matches!(rows[at], Offer::Command(_)), "a door's row has the shape of the agent's, as the others have");
    assert_eq!(names.get(at - 1).map(String::as_str), Some("/skills"), "it stands with the doors, after /skills: {names:?}");
    assert_eq!(names.iter().filter(|name| *name == "/mcp").count(), 1, "once: {names:?}");
    assert!(!names.iter().any(|name| name == "/mcps" || name == "/connectors"), "a bare slash lists the door by its first name only: {names:?}");
    for who in ["Claude", "omp"] {
        let (rows, doors) = menu(&thread_of(who), "");
        assert!(!titles(&rows).iter().any(|name| name == "/mcp"), "{who}: {:?}", titles(&rows));
        assert!(doors.iter().flatten().all(|door| *door != Door::Servers), "{who}");
    }
}

#[test]
fn what_is_typed_finds_the_door_by_any_of_its_words_and_the_row_of_the_screen_beside_it_is_not_listed() {
    for who in ["Cursor Agent", "OpenCode", "pi"] {
        let talk = thread_of(who);
        for (typed, wanted) in [("mcp", "/mcp"), ("mcps", "/mcps"), ("MCPS", "/mcps"), ("conn", "/connectors"), ("connectors", "/connectors"), ("ectors", "/connectors")] {
            let before = chat_offer::offers(&talk, &[], typed, 40);
            let (rows, doors) = menu(&talk, typed);
            let ours: Vec<String> = rows.iter().zip(&doors).filter(|(_, door)| door.is_some()).map(|(row, _)| row.title()).collect();
            assert_eq!(ours, [wanted], "{who}: {typed}");
            // The rows of the screen under any of the door's words are gone: the door is what answers them now.
            for word in WORDS {
                assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(away) if away.name == word)), "{who}: {typed}: {:?} (it was {:?})", titles(&rows), titles(&before));
            }
        }
    }
    // The premise: Cursor Agent's screen has an `/mcps` row once the word is typed, which the door takes the place of.
    let before = chat_offer::offers(&thread_of("Cursor Agent"), &[], "mcps", 40);
    assert!(before.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == "mcps")), "{:?}", titles(&before));
    // OpenCode's own `/connect` is another command, and stays beside the door that begins like it.
    let (rows, doors) = menu(&thread_of("OpenCode"), "connect");
    let names = titles(&rows);
    assert!(names.iter().any(|name| name == "/connect"), "{names:?}");
    assert_eq!(rows.iter().zip(&doors).filter(|(row, door)| door.is_some() && row.title() == "/connectors").count(), 1, "{names:?}");
    // Nothing that goes with neither is listed.
    let (rows, doors) = menu(&thread_of("Cursor Agent"), "zzz");
    assert!(doors.iter().all(Option::is_none), "{:?}", titles(&rows));
}

#[test]
fn the_card_of_help_lists_the_door_in_the_windows_part_for_an_agent_that_has_it() {
    let talk = thread_of("pi");
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", slash_doors::HELP_MOST), &talk, &[], "", slash_doors::HELP_MOST);
    let card = slash_doors::help_of(&talk.who, &rows, &doors);
    assert!(card.window.iter().any(|row| row.name == "/mcp"), "{:?}", card.window);
    assert!(card.agent.iter().all(|row| row.name != "/mcp"), "{:?}", card.agent);
    assert_eq!(card.window.iter().find(|row| row.name == "/mcp").map(|row| row.note.as_str()), Some(Door::Servers.about()));
}
