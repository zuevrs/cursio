//! `/upgrade` as a door (`slash_doors::Door::Upgrade`): the update of the Thread's agent, found by typing its word and never in a bare slash, taking the place of the row that an agent's card holds
//! for its own screen, and left to an agent that advertises an `/upgrade` of its own. No window and no agent: `Talk` is the copy of a Thread that the menu and Enter read.

use crate::chat::Command;
use crate::chat_offer::{self, Offer, Talk};
use crate::chat_ui::slash_doors::{self, Door};

fn claude() -> Talk {
    Talk { who: "Claude".into(), ready: true, screen: true, ..Talk::default() }
}

fn command(name: &str) -> Command {
    Command { name: name.into(), about: "The agent's own".into(), hint: None }
}

/// The rows of a menu for `typed`, with the doors woven in, and which of the rows are doors.
fn menu(talk: &Talk, typed: &str) -> (Vec<Offer>, Vec<Option<Door>>) {
    slash_doors::woven(chat_offer::offers(talk, &[], typed, 40), talk, &[], typed, 40)
}

#[test]
fn upgrade_is_a_door_by_its_bare_name_whatever_its_case_and_by_nothing_else() {
    assert_eq!(Door::named("upgrade"), Some(Door::Upgrade));
    assert_eq!(Door::named("UPGRADE"), Some(Door::Upgrade));
    for name in ["", "upgrad", "upgrades", "/upgrade", "update", "up"] {
        assert_eq!(Door::named(name), None, "{name:?}");
    }
    assert_eq!(slash_doors::typed(&claude(), &[], "/upgrade"), Some(Door::Upgrade));
    assert_eq!(slash_doors::typed(&claude(), &[], "  /Upgrade  "), Some(Door::Upgrade), "the field's spaces and the case are no matter");
    // Words after the name are no door's: they go where `chat_offer::said` sends them.
    for words in ["/upgrade now", "upgrade", "/upgrades", "/ upgrade"] {
        assert_eq!(slash_doors::typed(&claude(), &[], words), None, "{words:?}");
    }
}

#[test]
fn an_agent_that_advertises_an_upgrade_of_its_own_keeps_it() {
    let theirs = Talk { commands: vec![command("upgrade")], ..claude() };
    assert_eq!(slash_doors::typed(&theirs, &[], "/upgrade"), None, "an agent that advertises an /upgrade of its own is not taken from");
    assert!(!slash_doors::open_in(&theirs, &[]).contains(&Door::Upgrade));
    let (rows, doors) = menu(&theirs, "upg");
    assert!(doors.iter().all(Option::is_none), "no door is woven in for a name that is the agent's: {:?}", rows.iter().map(Offer::title).collect::<Vec<_>>());
}

#[test]
fn a_bare_slash_does_not_list_it_and_the_beginning_of_its_word_finds_it_once() {
    let (rows, doors) = menu(&claude(), "");
    assert!(!rows.iter().any(|row| row.title() == "/upgrade"), "an update runs an installer: one Return too many must not begin it");
    assert!(doors.iter().flatten().all(|door| door.listed_bare()), "only the doors that a bare slash lists");
    for typed in ["upg", "UPGRADE", "grade"] {
        let (rows, doors) = menu(&claude(), typed);
        let at: Vec<usize> = rows.iter().enumerate().filter(|(_, row)| row.title() == "/upgrade").map(|(at, _)| at).collect();
        assert_eq!(at.len(), 1, "{typed:?}: one row, not the window's and the agent's screen's: {:?}", rows.iter().map(Offer::title).collect::<Vec<_>>());
        assert_eq!(doors[at[0]], Some(Door::Upgrade), "{typed:?}: and it is the door's");
    }
}

#[test]
fn the_card_help_does_not_list_it_either() {
    let talk = claude();
    let (all, all_doors) = slash_doors::woven(chat_offer::offers(&talk, &[], "", slash_doors::HELP_MOST), &talk, &[], "", slash_doors::HELP_MOST);
    let card = slash_doors::help_of(&talk.who, &all, &all_doors);
    assert!(card.window.iter().chain(&card.agent).all(|row| row.name != "/upgrade"), "{:?}", card.window);
}
