//! The commands that only the window has (`slash_doors`): which names are doors, which command or skill of the agent keeps a name for itself, and where the doors stand among the rows
//! of the `/` menu. No window and no agent: `Talk` is the copy of a Thread that the menu and Enter read.

use crate::chat::Command;
use crate::chat_offer::{self, Offer, Section, Skill, Talk};
use crate::chat_ui::slash_doors::{self, Door};
use std::path::PathBuf;

fn claude() -> Talk {
    Talk { who: "Claude".into(), ready: true, screen: true, ..Talk::default() }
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

#[test]
fn the_names_of_the_doors_are_known_whatever_their_case_and_nothing_else_is() {
    for (name, door) in [("copy", Door::Copy), ("COPY", Door::Copy), ("Copy", Door::Copy), ("skills", Door::Skills), ("Skills", Door::Skills), ("help", Door::Help), ("HELP", Door::Help)] {
        assert_eq!(Door::named(name), Some(door), "{name}");
    }
    for name in ["", "cop", "copy ", "copyall", "/copy", "clipboard", "skill", "skills ", "hel", "helps", "/help", "?"] {
        assert_eq!(Door::named(name), None, "{name:?}");
    }
    // Mended to the new fact (b2399): `/exit` and `/quit` are doors too, after the three that were.
    // Mended to the new fact: `/mcp` (with `/mcps` and `/connectors`) is a door after `/skills`, for the agents that have servers to read (`slash_servers_door`); and `/upgrade` is the last one, after `/quit`.
    assert_eq!(Door::ALL.map(|door| door.names()[0]), ["copy", "skills", "mcp", "help", "exit", "quit", "upgrade"], "the order of the menu");
}

#[test]
fn a_message_is_a_door_only_as_the_bare_name_and_a_command_or_a_skill_of_the_agent_with_that_name_keeps_it() {
    assert_eq!(slash_doors::typed(&claude(), &[], "/copy"), Some(Door::Copy));
    assert_eq!(slash_doors::typed(&claude(), &[], "/skills"), Some(Door::Skills));
    assert_eq!(slash_doors::typed(&claude(), &[], "/help"), Some(Door::Help));
    assert_eq!(slash_doors::typed(&claude(), &[], "  /Copy  "), Some(Door::Copy), "the field's spaces and the case are no matter");
    // Words after the name are no door's: they go where `chat_offer::said` sends them. Nor is a name that only begins as one.
    for words in ["/copy 2", "/copy\nmore", "copy", "/ copy", "//copy", "/copyright", "/skills list", "/skill", "/help me", "/helpful", "help"] {
        assert_eq!(slash_doors::typed(&claude(), &[], words), None, "{words:?}");
    }
    let theirs = Talk { commands: vec![command("copy")], ..claude() };
    assert_eq!(slash_doors::typed(&theirs, &[], "/copy"), None, "an agent that has a /copy of its own is not taken from");
    // Mended to the new fact (b2399): the two doors that close the Thread are open too.
    // Mended again to the new fact in `/upgrade`: that door is open here too, last.
    assert_eq!(slash_doors::open_in(&theirs, &[]), [Door::Skills, Door::Help, Door::Exit, Door::Quit, Door::Upgrade], "and keeps only that name");
    assert_eq!(slash_doors::typed(&claude(), &[skill("Copy")], "/copy"), None, "a skill of that name is the agent's too");
    // Codex tells `skills` among its commands: its own `/skills` lists them.
    let codex = Talk { commands: vec![command("Skills")], ..claude() };
    assert_eq!(slash_doors::typed(&codex, &[], "/skills"), None);
    assert_eq!(slash_doors::typed(&codex, &[], "/copy"), Some(Door::Copy), "the other doors stay open");
    // An agent that advertises a `/help` of its own is asked it, as Codex is asked its `/skills`.
    let helps = Talk { commands: vec![command("help")], ..claude() };
    assert_eq!(slash_doors::typed(&helps, &[], "/help"), None);
    assert_eq!(slash_doors::typed(&claude(), &[skill("help")], "/help"), None, "a skill of that name too");
    assert_eq!(slash_doors::open_in(&helps, &[]), [Door::Copy, Door::Skills, Door::Exit, Door::Quit, Door::Upgrade]);
    assert_eq!(slash_doors::open_in(&claude(), &[]), [Door::Copy, Door::Skills, Door::Help, Door::Exit, Door::Quit, Door::Upgrade]);
}

#[test]
fn the_doors_stand_after_the_windows_own_rows_and_before_the_agents_and_the_row_of_the_screen_with_a_doors_name_is_not_listed_beside_it() {
    let talk = Talk { commands: vec![command("review")], ..claude() };
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", 40), &talk, &[], "", 40);
    assert_eq!(rows.len(), doors.len(), "a door is told for every row");
    let names = titles(&rows);
    let at = names.iter().position(|name| name == "/copy").expect("a bare slash lists it");
    assert!(rows[..at].iter().all(|row| matches!(row, Offer::Builtin(_))), "only the window's own commands before it: {names:?}");
    assert_eq!(names.get(at + 1).map(String::as_str), Some("/skills"), "the doors stand together, in the order of the table: {names:?}");
    assert_eq!(names.get(at + 2).map(String::as_str), Some("/help"), "the doors stand together, in the order of the table: {names:?}");
    assert_eq!(names.get(at + 3).map(String::as_str), Some("/review"), "the agent's commands come after the window's: {names:?}");
    assert_eq!(doors.iter().flatten().count(), 3, "three rows are doors");
    assert_eq!((doors[at], doors[at + 1], doors[at + 2]), (Some(Door::Copy), Some(Door::Skills), Some(Door::Help)));

    // Once `co` is typed Claude's screen has a `/copy` too, which the door takes the place of.
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "co", 40), &talk, &[], "co", 40);
    let copies: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.title() == "/copy").map(|(at, _)| at).collect();
    assert_eq!(copies.len(), 1, "once: {:?}", titles(&rows));
    assert_eq!(doors[copies[0]], Some(Door::Copy));
    assert!(matches!(rows[copies[0]], Offer::Command(_)));
    assert!(!titles(&rows).contains(&"/skills".to_string()), "a door that does not go with what was typed is not listed: {:?}", titles(&rows));
    assert!(!titles(&rows).contains(&"/help".to_string()), "nor this one: {:?}", titles(&rows));

    // Where the agent has a /copy it is the agent's row, and no door is woven in for that name.
    let theirs = Talk { commands: vec![command("copy")], ..claude() };
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&theirs, &[], "co", 40), &theirs, &[], "co", 40);
    assert!(doors.iter().all(Option::is_none), "{rows:?}");
    assert_eq!(titles(&rows).iter().filter(|name| *name == "/copy").count(), 1, "the agent's, once: {:?}", titles(&rows));
}

#[test]
fn what_is_typed_ranks_the_doors_as_it_ranks_the_windows_own_commands() {
    let talk = claude();
    for (typed, wanted) in [
        ("sk", vec!["/skills"]),
        ("SKI", vec!["/skills"]),
        ("skills", vec!["/skills"]),
        ("ills", vec!["/skills"]),
        ("copy", vec!["/copy"]),
        ("he", vec!["/help"]),
        ("HELP", vec!["/help"]),
        ("elp", vec!["/help"]),
        ("zzz", vec![]),
    ] {
        let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], typed, 40), &talk, &[], typed, 40);
        let ours: Vec<String> = rows.iter().zip(&doors).filter(|(_, door)| door.is_some()).map(|(row, _)| row.title()).collect();
        assert_eq!(ours, wanted, "{typed}");
    }
    // Only so many rows are kept, and a door is told for each of them.
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", 40), &talk, &[], "", 3);
    assert_eq!((rows.len(), doors.len()), (3, 3));
}

#[test]
fn a_door_is_of_the_part_of_the_windows_own_for_the_heads_of_the_list_though_its_row_is_shaped_as_the_agents() {
    let (rows, doors) = slash_doors::woven(Vec::new(), &claude(), &[], "copy", 40);
    let sections = slash_doors::sections(&rows, &doors);
    assert_eq!(sections, [Some(Section::Thread)]);
    assert!(!slash_doors::parted(&sections), "a list of the one part has no head");
    assert_eq!(rows[0].section(), Some(Section::Agent), "`Offer::section` alone would have put it under the agent's");
    // With a command of the agent's after it there are two parts, and each has its head.
    let (mut rows, mut doors) = (rows, doors);
    rows.push(Offer::Command(command("review")));
    doors.push(None);
    let sections = slash_doors::sections(&rows, &doors);
    assert_eq!(sections, [Some(Section::Thread), Some(Section::Agent)]);
    assert!(slash_doors::parted(&sections));
}

#[test]
fn the_row_of_the_agents_settings_is_of_the_windows_own_part_so_no_head_is_said_twice() {
    // The window's rows, then `/settings`, then the doors, then the agent's: the row of the settings had no part, which broke the run of the Thread's rows and said the head again over the doors.
    let talk = claude();
    let rows = chat_offer::with_settings(chat_offer::offers(&talk, &[], "", 40), "", 40, "Claude Code");
    let (mut rows, mut doors) = slash_doors::woven(rows, &talk, &[], "", 40);
    rows.push(Offer::Command(command("review")));
    doors.push(None);
    let at = rows.iter().position(|row| matches!(row, Offer::Settings(_))).expect("a bare slash lists the settings of the agent");
    assert!(doors.iter().skip(at + 1).any(Option::is_some), "the doors stand after the row of the settings: {:?}", titles(&rows));
    let sections = slash_doors::sections(&rows, &doors);
    assert_eq!(sections[at], Some(Section::Thread));
    assert!(sections.iter().all(Option::is_some), "every row of the menu stands in a part: {sections:?}");
    // Two parts, the window's and the agent's: one change from the first to the second and no part again.
    assert_eq!(sections.windows(2).filter(|pair| pair[0] != pair[1]).count(), 1, "{sections:?}");
    assert!(slash_doors::parted(&sections));
}

#[test]
fn the_row_of_the_screen_with_the_name_of_help_is_the_doors_and_is_not_listed_beside_it() {
    // The window's table of what a Thread has not (`Not available in a Thread`) has a `/help` of the agent's screen, shown once a name is typed: the card of the Thread is what answers now.
    let talk = claude();
    let before = chat_offer::offers(&talk, &[], "help", 40);
    let (rows, doors) = slash_doors::woven(before.clone(), &talk, &[], "help", 40);
    let helps: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.title() == "/help").map(|(at, _)| at).collect();
    assert_eq!(helps.len(), 1, "once: {:?}", titles(&rows));
    assert_eq!(doors[helps[0]], Some(Door::Help));
    assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(away) if away.name == "help")), "the row of the screen is gone: {:?} (it was {:?})", titles(&rows), titles(&before));
}

#[test]
fn the_card_of_help_is_the_rows_of_a_bare_slash_the_windows_own_in_one_part_and_the_agents_in_the_other() {
    let init = Command { name: "init".into(), about: "Set up the project".into(), hint: Some("path".into()) };
    let talk = Talk { commands: vec![command("review"), init], ..claude() };
    let lint = [skill("lint")];
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &lint, "", slash_doors::HELP_MOST), &talk, &lint, "", slash_doors::HELP_MOST);
    let card = slash_doors::help_of(&talk.who, &rows, &doors);
    assert_eq!(card.who, "Claude");
    let window: Vec<&str> = card.window.iter().map(|row| row.name.as_str()).collect();
    assert!(window.ends_with(&["/copy", "/skills", "/help"]), "the doors end the window's part: {window:?}");
    let own = window.iter().position(|name| *name == "/diff").expect("the one command that every Thread has is in it");
    assert!(own < window.len() - 3, "and the window's own commands come before the doors: {window:?}");
    let agent: Vec<(&str, &str)> = card.agent.iter().map(|row| (row.name.as_str(), row.note.as_str())).collect();
    assert_eq!(agent, [("/review", "The agent's own"), ("/init", "<path>  Set up the project")], "the agent's commands in its order, each as the menu words it, and no skill among them");
    assert_eq!(card.window.iter().find(|row| row.name == "/skills").map(|row| row.note.as_str()), Some(Door::Skills.about()));
    assert_eq!(card.window.iter().find(|row| row.name == "/help").map(|row| row.note.as_str()), Some(Door::Help.about()));
    assert_eq!(card.line(), format!("help of Claude: {} of the window, 2 of the agent", card.window.len()));
}

#[test]
fn the_card_of_help_has_every_command_of_the_agent_where_the_menu_shows_only_the_first_forty_and_the_menu_is_its_beginning() {
    let many: Vec<Command> = (0..60).map(|at| command(&format!("c{at:02}"))).collect();
    let talk = Talk { commands: many, ..claude() };
    let (menu, menu_doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", 40), &talk, &[], "", 40);
    let (all, all_doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", slash_doors::HELP_MOST), &talk, &[], "", slash_doors::HELP_MOST);
    assert_eq!(menu.len(), 40, "the menu keeps forty");
    assert_eq!(titles(&all)[..40], titles(&menu)[..], "the card says what the menu says, and goes on");
    assert_eq!(all_doors[..40], menu_doors[..]);
    let card = slash_doors::help_of(&talk.who, &all, &all_doors);
    assert_eq!(card.agent.len(), 60, "every command of the agent");
    assert_eq!(card.agent.first().map(|row| row.name.as_str()), Some("/c00"));
    assert_eq!(card.agent.last().map(|row| row.name.as_str()), Some("/c59"));
}

#[test]
fn the_card_of_help_of_an_agent_that_told_no_commands_is_the_windows_part_alone_and_an_agents_own_help_is_not_ours() {
    let card = slash_doors::help_of("", &[], &[]);
    assert_eq!((card.window.len(), card.agent.len()), (0, 0));
    let talk = claude();
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", slash_doors::HELP_MOST), &talk, &[], "", slash_doors::HELP_MOST);
    let card = slash_doors::help_of(&talk.who, &rows, &doors);
    assert!(card.agent.is_empty(), "{:?}", card.agent);
    assert!(card.window.iter().any(|row| row.name == "/help"), "the window's part is there: {:?}", card.window);
    // An agent with a `/help` of its own: the row of the agent's part is the agent's, and the window's part has none.
    let theirs = Talk { commands: vec![command("help")], ..claude() };
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&theirs, &[], "", slash_doors::HELP_MOST), &theirs, &[], "", slash_doors::HELP_MOST);
    let card = slash_doors::help_of(&theirs.who, &rows, &doors);
    assert!(card.window.iter().all(|row| row.name != "/help"), "{:?}", card.window);
    assert_eq!(card.agent.iter().filter(|row| row.name == "/help").count(), 1, "{:?}", card.agent);
}
