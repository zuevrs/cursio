//! `/exit` and `/quit` as doors (`slash_doors`, b2399): which words are theirs, which agent keeps them for itself, and where they stand in the `/` menu. They close the pane of the Thread, so a bare
//! slash does not list them: they are found by typing. No window and no agent: `Talk` is the copy of a Thread that the menu and Enter read.

use crate::chat::Command;
use crate::chat_offer::{self, Offer, Skill, Talk};
use crate::chat_ui::slash_doors::{self, Door};
use std::path::PathBuf;

fn claude() -> Talk {
    Talk { who: "Claude".into(), ready: true, screen: true, ..Talk::default() }
}

fn omp() -> Talk {
    Talk { who: "omp".into(), ready: true, screen: true, ..Talk::default() }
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
fn exit_and_quit_are_doors_by_their_bare_name_whatever_its_case_and_by_nothing_else() {
    for (name, door) in [("exit", Door::Exit), ("EXIT", Door::Exit), ("Exit", Door::Exit), ("quit", Door::Quit), ("QUIT", Door::Quit), ("Quit", Door::Quit)] {
        assert_eq!(Door::named(name), Some(door), "{name}");
    }
    for name in ["", "exi", "exit ", "exits", "/exit", "qui", "quit ", "quits", "/quit", "bye", "close"] {
        assert_eq!(Door::named(name), None, "{name:?}");
    }
    assert_eq!(slash_doors::typed(&claude(), &[], "/exit"), Some(Door::Exit));
    assert_eq!(slash_doors::typed(&claude(), &[], "  /QUIT  "), Some(Door::Quit), "the field's spaces and the case are no matter");
    // Words after the name are no door's: they go where `chat_offer::said` sends them. Nor is a name that only begins as one.
    for words in ["/exit now", "/exit\nmore", "exit", "/ exit", "//exit", "/exiting", "/quit 1", "/quitter", "quit"] {
        assert_eq!(slash_doors::typed(&claude(), &[], words), None, "{words:?}");
    }
}

#[test]
fn a_command_or_a_skill_of_the_agent_with_the_name_keeps_it() {
    let theirs = Talk { commands: vec![command("exit")], ..claude() };
    assert_eq!(slash_doors::typed(&theirs, &[], "/exit"), None, "an agent that advertises an /exit of its own is not taken from");
    assert_eq!(slash_doors::typed(&theirs, &[], "/quit"), Some(Door::Quit), "and /quit stays open");
    assert!(!slash_doors::open_in(&theirs, &[]).contains(&Door::Exit));
    assert!(slash_doors::open_in(&theirs, &[]).contains(&Door::Quit));
    assert_eq!(slash_doors::typed(&claude(), &[skill("Quit")], "/quit"), None, "a skill of that name is the agent's too");
    let (rows, doors) = slash_doors::woven(chat_offer::offers(&theirs, &[], "exit", 40), &theirs, &[], "exit", 40);
    assert!(doors.iter().all(Option::is_none), "no door is woven in for a name that is the agent's: {:?}", titles(&rows));
}

#[test]
fn a_bare_slash_lists_neither_and_the_card_of_help_has_neither() {
    for talk in [claude(), omp()] {
        let (rows, doors) = menu(&talk, "");
        let names = titles(&rows);
        assert!(!names.iter().any(|name| name == "/exit" || name == "/quit"), "{}: {names:?}", talk.who);
        assert!(doors.iter().flatten().all(|door| door.listed_bare()), "{}: only the doors that a bare slash lists", talk.who);
        let (all, all_doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", slash_doors::HELP_MOST), &talk, &[], "", slash_doors::HELP_MOST);
        let card = slash_doors::help_of(&talk.who, &all, &all_doors);
        assert!(card.window.iter().chain(&card.agent).all(|row| row.name != "/exit" && row.name != "/quit"), "{}: {:?}", talk.who, card.window);
    }
}

#[test]
fn what_is_typed_finds_them_as_it_finds_any_command_of_the_windows_own() {
    let talk = claude();
    for (typed, wanted) in [("exi", vec!["/exit"]), ("EXIT", vec!["/exit"]), ("xit", vec!["/exit"]), ("qui", vec!["/quit"]), ("QUIT", vec!["/quit"]), ("q", vec!["/quit"]), ("zzz", vec![])] {
        let (rows, doors) = menu(&talk, typed);
        let ours: Vec<String> = rows.iter().zip(&doors).filter(|(_, door)| door.is_some()).map(|(row, _)| row.title()).collect();
        assert_eq!(ours, wanted, "{typed}");
    }
    let (rows, doors) = menu(&talk, "e");
    let ours: Vec<String> = rows.iter().zip(&doors).filter(|(_, door)| door.is_some()).map(|(row, _)| row.title()).collect();
    assert_eq!(ours.first().map(String::as_str), Some("/exit"), "the name that begins with it comes before the one that only has it: {ours:?}");
}

#[test]
fn the_row_of_the_agents_screen_with_the_name_is_the_doors_and_is_not_listed_beside_it() {
    // omp's card names `exit` and `quit` among what only its screen has: once the word is typed the menu lists a row of the screen for each, which the door takes the place of.
    let talk = omp();
    for name in ["exit", "quit"] {
        let before = chat_offer::offers(&talk, &[], name, 40);
        assert!(before.iter().any(|row| matches!(row, Offer::TerminalOnly(away) if away.name == name)), "the row of the screen is what a door replaces: {:?}", titles(&before));
        let (rows, doors) = slash_doors::woven(before, &talk, &[], name, 40);
        let at: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.title() == format!("/{name}")).map(|(at, _)| at).collect();
        assert_eq!(at.len(), 1, "once: {:?}", titles(&rows));
        assert!(doors[at[0]].is_some(), "and it is the door's");
        assert!(rows.iter().all(|row| !matches!(row, Offer::TerminalOnly(away) if away.name == name)), "{:?}", titles(&rows));
    }
}

#[test]
fn a_door_that_closes_the_thread_is_a_row_of_the_windows_own_part_with_words_of_its_own() {
    let (rows, doors) = menu(&claude(), "exit");
    let at = doors.iter().position(|door| *door == Some(Door::Exit)).expect("the row is there");
    assert!(matches!(rows[at], Offer::Command(_)), "a door's row has the shape of the agent's, as the others have");
    assert!(!rows[at].note().is_empty(), "a row says what it does");
    assert_eq!(Door::Exit.about(), Door::Quit.about(), "the two words do the one thing, and the row says so");
}
