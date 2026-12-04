//! The Tools page lists every agent that has a card (it listed Devin, an agent that is not even installed, and not Antigravity and the rest):
//! the parts that need no window. A row for each card, the agents that are on this Mac first, a row that cannot be given tools saying one plain line of why, and what the tools
//! of an agent come to said for that agent. One test for each promise, named for it. What is read is the model of the rows (`rows_of`, `row_stands`, `Stands`), never a size or a
//! colour, and never a count of cards that a new card would break.

use super::tools_page::{Stands, agents_words, apart_words, rows_of, row_stands};
use super::*;
use crate::vendors::VendorId;
use mcp_setup::{Apart, Standing};
use std::collections::BTreeSet;

const PANES: config::ToolsSet = config::ToolsSet::Panes;

#[test]
fn every_card_has_a_row_and_a_card_that_is_added_has_its_row_with_no_edit_of_the_page() {
    let rows = rows_of(mcp_setup::every_card(), |_| true, |_| Standing::Absent);
    assert_eq!(rows.len(), crate::testkit::vendors::all().len(), "one row for each card, and not one for anything else");
    for card in crate::testkit::vendors::all() {
        assert_eq!(rows.iter().filter(|row| row.agent.id() == *card).count(), 1, "{card:?} has no row, or has two, on the Tools page");
    }
    // The card that only the test build has (`Tenth Agent`) is a card as the rest: it comes into the list by what it says, and its row is there without a line for it in the page.
    crate::testkit::vendors::with_tenth(|| {
        let rows = rows_of(mcp_setup::every_card(), |_| true, |_| Standing::Absent);
        assert_eq!(rows.len(), crate::testkit::vendors::all().len());
        assert!(rows.iter().any(|row| row.agent.id() == VendorId::Tenth), "a card that is added has its row");
        assert!(rows.iter().any(|row| row.agent.id() == VendorId::Droid), "and the cards that were there stay");
    });
}

#[test]
fn the_agents_on_this_mac_come_first_and_each_group_keeps_the_order_of_the_cards() {
    let cards = mcp_setup::every_card();
    let order = |rows: Vec<ToolEntry>| rows.iter().map(|row| row.agent.id()).collect::<Vec<VendorId>>();
    // Every second card is here: the cards that are here, in their order, then the others, in theirs.
    let here = |vendor: VendorId| cards.iter().position(|card| *card == vendor).is_some_and(|at| at % 2 == 0);
    let (first, rest): (Vec<VendorId>, Vec<VendorId>) = cards.iter().copied().partition(|vendor| here(*vendor));
    let want: Vec<VendorId> = first.into_iter().chain(rest).collect();
    let rows = rows_of(cards, here, |_| Standing::Absent);
    assert_eq!(rows.iter().map(|row| row.agent.id()).collect::<Vec<_>>(), want);
    let at = rows.iter().take_while(|row| row.here).count();
    assert!(rows[..at].iter().all(|row| row.here) && rows[at..].iter().all(|row| !row.here), "installed ones first, then the others, with nothing between");
    // Where all are here, or none, nothing moves: the order is the cards'.
    for all_here in [true, false] {
        assert_eq!(order(rows_of(cards, |_| all_here, |_| Standing::Absent)), cards, "all here: {all_here}");
    }
    // The six that were given tools come first among them, in the order `cursio mcp` names them (it is the one order of every list that has agents).
    let named: Vec<&str> = order(rows_of(cards, |_| true, |_| Standing::Absent)).iter().take(6).map(|vendor| vendor.spec().key).collect();
    assert_eq!(named, ["claude", "codex", "cursor", "omp", "pi", "opencode"]);
}

#[test]
fn an_agent_that_is_not_installed_has_the_same_word_whichever_card_it_is() {
    let wanted = PANES.options().words();
    let words: BTreeSet<&str> = rows_of(mcp_setup::every_card(), |_| false, |_| Standing::Current(wanted.clone()))
        .iter()
        .map(|row| row_stands(row, None, &wanted).word())
        .collect();
    assert_eq!(words.len(), 1, "every row of an agent that is not here says the one word that Devin's row says: {words:?}");
    // And it is the word of that state, not the word of one that has a reason of its own.
    assert_eq!(words.into_iter().next(), Some(Stands::NotHere.word()));
}

#[test]
fn an_agent_that_cannot_be_given_tools_says_one_plain_line_of_why_and_names_no_file_and_no_fact_of_a_card() {
    let wanted = PANES.options().words();
    let rows = rows_of(mcp_setup::every_card(), |_| true, |_| Standing::Absent);
    for entry in &rows {
        let (name, stands) = (entry.agent.title(), row_stands(entry, None, &wanted));
        match entry.give() {
            // An agent that is given tools has its own states, and none of them is the one that says why not.
            Some(_) => assert!(!matches!(stands, Stands::Apart(..)), "{name} is given tools and says that it cannot be"),
            None => {
                let Stands::Apart(why, said_name) = stands.clone() else { panic!("{name} cannot be given tools and says nothing of why: {stands:?}") };
                assert_eq!(said_name, name, "the line says the agent's name as its row does");
                assert_eq!(Some(why), mcp_setup::apart(entry.agent.id()), "{name}: the reason is what its card says");
                let line = stands.sentence(PANES);
                assert_eq!(line, apart_words(why, name));
                assert!(line.contains(name), "{name}: {line}");
                // One line of a sentence or two, in words of what a person can do.
                assert!(!line.trim().is_empty() && !line.contains('\n') && line.trim() == line, "{name}: {line:?}");
                for word in ["mcp_install", "mcp_cli", "mcp_shape", "mcp_config", "vendorspec", "card", ".json", ".toml", ".yaml", ".yml"] {
                    assert!(!line.to_lowercase().contains(word), "{name}: the line names {word:?}, which is a word of the code and not of a person: {line}");
                }
                // Nothing in it is pressed and nothing is taken away; it is the whole of what its row has to say.
                assert!(stands.step().is_none() && !stands.can_take() && stands.can_line(PANES).is_none(), "{name}");
                assert!(stands.count_line(PANES, false).is_none(), "{name} takes no tools, so it has no count of them");
            }
        }
    }
}

#[test]
fn the_reason_names_the_agent_each_time_it_is_asked_and_the_two_causes_are_two_sentences() {
    // What the words say is not held here (a word of the window is not a thing a test pins): that the agent is named, whichever one it is, and that a cause is a sentence of its own.
    for why in [Apart::NoPlace, Apart::NoWay] {
        for name in ["Droid", "Hermes Agent"] {
            let line = apart_words(why, name);
            assert!(line.contains(name), "{why:?}: {line}");
        }
        assert_ne!(apart_words(why, "Droid"), apart_words(why, "Hermes Agent"), "{why:?}: the sentence is about the agent that was named");
    }
    assert_ne!(apart_words(Apart::NoPlace, "Droid"), apart_words(Apart::NoWay, "Droid"), "the two causes are two sentences");
}

#[test]
fn a_card_that_says_how_tools_are_put_on_its_list_is_given_tools_and_one_that_does_not_is_apart_by_what_the_card_names() {
    for card in crate::testkit::vendors::all() {
        let spec = card.spec();
        assert_eq!(mcp_setup::apart(*card).is_none(), spec.mcp_install, "{card:?}: a card is apart or given by its own line, and by nothing else");
        assert_eq!(mcp_setup::Agent::try_from(*card).is_ok(), spec.mcp_install, "{card:?}");
        if let Some(why) = mcp_setup::apart(*card) {
            let has_a_place = spec.mcp_shape.is_some() && spec.mcp_config_rel.is_some();
            assert_eq!(why == Apart::NoWay, has_a_place, "{card:?}: the card names a file for the list, or it does not");
        }
    }
}

#[test]
fn the_page_finds_the_card_of_the_list_by_the_name_of_every_agent_in_it() {
    let words = agents_words();
    for card in mcp_setup::every_card() {
        assert!(words.split_whitespace().any(|known| known == card.spec().key), "{:?} is not found by its name", card.spec().key);
    }
    // What the card had before is still in it.
    for known in page_words::AGENTS_WITH_THE_TOOLS_WORDS.split_whitespace() {
        assert!(words.split_whitespace().any(|word| word == known), "{known:?} was found and is not any more");
    }
}

#[test]
fn what_the_tools_come_to_is_said_for_each_agent_by_the_level_it_has_and_is_none_for_an_agent_that_takes_none() {
    use config::ToolsSet::{Look, Screen};
    for set in [PANES, Look, Screen] {
        let served = crate::mcp::cost::served_by(&set.options());
        let tools = crate::diff::thousands(served.tools);
        let tokens = crate::diff::thousands((served.tokens() + 50) / 100 * 100);
        let own = set.options().words();
        // An agent that has the level: its count and its tokens, and the same when its list has another level than the one chosen (it is the level of ITS list that counts).
        for chosen in [PANES, Look, Screen] {
            let line = Stands::Holds(own.clone()).count_line(chosen, false).unwrap_or_else(|| panic!("{set:?} gives a count"));
            let other = Stands::Other(own.clone()).count_line(chosen, false).unwrap_or_else(|| panic!("{set:?} gives a count"));
            assert_eq!(line, other, "an agent that has a level has its count, whichever level the page has chosen");
            assert!(line.contains(&tools) && line.contains(&tokens), "{set:?}: {line}");
        }
        // An agent that has none yet: what Give would add, which is the chosen level's.
        let give = Stands::NoTools.count_line(set, false).unwrap_or_else(|| panic!("{set:?} gives a count"));
        assert!(give.contains(&tools) && give.contains(&tokens), "{set:?}: {give}");
        // An agent that finds its tools when it needs them does not carry them on every turn: the count, and no tokens that it does not spend.
        for line in [Stands::Holds(own.clone()).count_line(PANES, true), Stands::NoTools.count_line(set, true)] {
            let line = line.unwrap_or_else(|| panic!("{set:?} gives a count"));
            assert!(line.contains(&tools) && !line.contains(&tokens), "{set:?}: {line}");
        }
    }
    // The three levels are three counts, as the line under the levels has it.
    let counts: BTreeSet<String> = [PANES, Look, Screen].iter().filter_map(|set| Stands::NoTools.count_line(*set, false)).collect();
    assert_eq!(counts.len(), 3);

    // Every state in which an agent takes no tools, or in which the page does not know the count, says none.
    let unknown_set = vec!["--only".to_string(), "somewhere".to_string()];
    for stands in [
        Stands::Working,
        Stands::NotHere,
        Stands::Cannot("its list is not valid JSON".into()),
        Stands::Elsewhere { command: "/old/cursio".into(), gone: true },
        Stands::Apart(Apart::NoWay, "Droid"),
        Stands::Holds(unknown_set.clone()),
        Stands::Other(unknown_set),
    ] {
        assert_eq!(stands.count_line(PANES, false), None, "{stands:?}");
    }
}
