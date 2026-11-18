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

#[test]
fn the_names_of_the_doors_are_known_whatever_their_case_and_nothing_else_is() {
    for name in ["copy", "COPY", "Copy"] {
        assert_eq!(Door::named(name), Some(Door::Copy), "{name}");
    }
    for name in ["", "cop", "copy ", "copyall", "/copy", "clipboard"] {
        assert_eq!(Door::named(name), None, "{name:?}");
    }
}

#[test]
fn a_message_is_a_door_only_as_the_bare_name_and_a_command_or_a_skill_of_the_agent_with_that_name_keeps_it() {
    assert_eq!(slash_doors::typed(&claude(), &[], "/copy"), Some(Door::Copy));
    assert_eq!(slash_doors::typed(&claude(), &[], "  /Copy  "), Some(Door::Copy), "the field's spaces and the case are no matter");
    // Words after the name are no door's: they go where `chat_offer::said` sends them. Nor is a name that only begins as one.
    for words in ["/copy 2", "/copy\nmore", "copy", "/ copy", "//copy", "/copyright"] {
        assert_eq!(slash_doors::typed(&claude(), &[], words), None, "{words:?}");
    }
    let theirs = Talk { commands: vec![command("copy")], ..claude() };
    assert_eq!(slash_doors::typed(&theirs, &[], "/copy"), None, "an agent that has a /copy of its own is not taken from");
    assert!(slash_doors::open_in(&theirs, &[]).is_empty());
    assert_eq!(slash_doors::typed(&claude(), &[skill("Copy")], "/copy"), None, "a skill of that name is the agent's too");
    assert_eq!(slash_doors::open_in(&claude(), &[]), [Door::Copy]);
}

#[test]
fn the_doors_stand_after_the_windows_own_rows_and_before_the_agents_and_the_row_of_the_screen_with_a_doors_name_is_not_listed_beside_it() {
    let talk = Talk { commands: vec![command("review")], ..claude() };
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", 40), &talk, &[], "", 40);
    assert_eq!(rows.len(), doors.len(), "a door is told for every row");
    let names: Vec<String> = rows.iter().map(Offer::title).collect();
    let at = names.iter().position(|name| name == "/copy").expect("a bare slash lists it");
    assert!(rows[..at].iter().all(|row| matches!(row, Offer::Builtin(_))), "only the window's own commands before it: {names:?}");
    assert_eq!(names.get(at + 1).map(String::as_str), Some("/review"), "the agent's commands come after the window's: {names:?}");
    assert_eq!(doors.iter().flatten().count(), 1, "one row is a door");
    assert_eq!(doors[at], Some(Door::Copy));

    // Once `co` is typed Claude's screen has a `/copy` too, which the door takes the place of.
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "co", 40), &talk, &[], "co", 40);
    let copies: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.title() == "/copy").map(|(at, _)| at).collect();
    assert_eq!(copies.len(), 1, "once: {:?}", rows.iter().map(Offer::title).collect::<Vec<_>>());
    assert_eq!(doors[copies[0]], Some(Door::Copy));
    assert!(matches!(rows[copies[0]], Offer::Command(_)));

    // Where the agent has a /copy it is the agent's row, and no door is woven in.
    let theirs = Talk { commands: vec![command("copy")], ..claude() };
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&theirs, &[], "co", 40), &theirs, &[], "co", 40);
    assert!(doors.iter().all(Option::is_none), "{rows:?}");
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
