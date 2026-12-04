//! Where the settings page of a throwaway home looks for the folder of each agent that has hooks: ONE list, made from the cards (`Places::under`), so that a card that is added is looked in, and written
//! to, with no member of its own. A throwaway home of the test's own: no real agent's folder is looked at or touched, and no agent is run.

use super::*;
use crate::vendors::VendorId;
use crate::testkit::vendors::with_tenth;
use crate::welcome::Standing as Hooks;
use agents_page::Places;

fn throwaway(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-places-list-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_page_of_a_throwaway_home_has_a_place_for_every_agent_that_has_hooks_and_none_for_one_that_has_none() {
    let home = throwaway("every");
    let places = Places::under(&home);
    for &agent in welcome::Agent::all() {
        let card = agent.spec();
        // `Open`: the folder where its hooks go was looked in and has none of Cursio's. An agent with no place to look in would stand `Absent`, and one with no hooks has no standing to show.
        // Hermes where Cursio does not offer its hooks (`hermes_hooks::offered_on`: a Windows) is the one card whose folder answers with the words that say why (`Trouble`), which no page turns into a `Set up`.
        let refused = if agent.id() == VendorId::Hermes { crate::vendors::hermes_hooks::refusal_on(cfg!(windows)) } else { None };
        let wanted = card.hooks.map(|_| refused.map_or(Hooks::Open, |why| Hooks::Trouble(why.to_string())));
        assert_eq!(places.look(agent).hooks, wanted, "{}", card.key);
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_card_that_is_added_has_its_folder_looked_in_where_its_card_says_with_no_member_of_its_own() {
    with_tenth(|| {
        let home = throwaway("tenth");
        let places = Places::under(&home);
        let tenth = welcome::Agent::from(VendorId::Tenth);
        assert!(welcome::Agent::all().contains(&tenth), "the card of the tests is among the agents inside `with_tenth`");
        assert_eq!(places.look(tenth).hooks, Some(Hooks::Open), "the folder of the card that is added is looked in");
        // The card of the tests keeps an extension, as the cards of pi and OpenCode do, and an extension has a place of its own: its hooks are no file of the agent's folder, so there is none
        // for a Set up that fails half-way to take back.
        assert_eq!(places.hooks_file(tenth), None);
        // The folder that is looked in is the one its card names: Cursio's extension, put there, is what the page finds.
        let which = crate::plugins::Which::from_word(tenth.spec().key).expect("the card of the tests has an extension");
        let file = which.file_in(&tenth.spec().default_home_in(&home));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, which.source()).unwrap();
        assert_eq!(places.look(tenth).hooks, Some(Hooks::Done), "{}", file.display());
        let _ = std::fs::remove_dir_all(&home);
    });
}

#[test]
fn the_file_of_hooks_is_known_for_a_card_that_keeps_it_in_its_folder_and_for_none_that_keeps_it_beside_it() {
    let home = throwaway("files");
    let places = Places::under(&home);
    for (id, name) in [(VendorId::Droid, "hooks.json"), (VendorId::Devin, "config.json")] {
        let agent = welcome::Agent::from(id);
        assert_eq!(places.hooks_file(agent), Some(agent.spec().default_home_in(&home).join(name)), "{id:?}");
    }
    // Antigravity keeps its hooks in a root beside its folder (`own_places`), so that file is not "a file of that folder".
    assert_eq!(places.hooks_file(welcome::Agent::from(VendorId::Antigravity)), None);
    let _ = std::fs::remove_dir_all(&home);
}
