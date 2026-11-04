//! What the list of agents says an agent lacks (`fix186` t6, b766; research29 F5: the owner found `Ask on the side` by pressing it and being refused, and
//! `Send now` by seeing the turn he had running end). The words are facts of the agents' cards, one line for each agent, and an agent that lacks nothing its
//! card knows of, or that no card knows, says nothing. Pure: no window and no agent.

use crate::chat_ui::agent_list::{lacks_in, lacks_line, lacks_of};
use crate::vendors::{self, VendorId};

/// What each of the nine cards says today, written out. A card that gains a way (a side question, a steer into the turn) loses its word and the line here
/// follows it; a card that is new has to be put here (`every_card_is_in_the_table`).
const TABLE: [(VendorId, &str); 9] = [
    (VendorId::Claude, ""),
    (VendorId::Codex, ""),
    (VendorId::Omp, "no usage numbers"),
    (VendorId::Pi, "no side questions \u{b7} stops to send \u{b7} no usage numbers"),
    (VendorId::Cursor, "stops to send \u{b7} no usage numbers"),
    (VendorId::OpenCode, "stops to send \u{b7} no usage numbers"),
    (VendorId::Gemini, "stops to send \u{b7} no usage numbers"),
    (VendorId::Grok, "no side questions \u{b7} stops to send \u{b7} no usage numbers"),
    (VendorId::Dsh, "stops to send \u{b7} no usage numbers"),
];

#[test]
fn each_card_says_what_its_agent_lacks_and_the_two_that_lack_nothing_say_nothing() {
    for (vendor, said) in TABLE {
        let spec = vendor.spec();
        assert_eq!(lacks_line(spec.display_name), said, "{}", spec.key);
    }
}

#[test]
fn every_card_is_in_the_table() {
    let in_table: Vec<VendorId> = TABLE.iter().map(|(vendor, _)| *vendor).collect();
    for vendor in vendors::all() {
        assert!(in_table.contains(vendor), "{} has a card and no row in the table of what the list says it lacks: look at the line it gets", vendor.spec().key);
    }
}

#[test]
fn the_line_has_no_word_but_the_three_and_keeps_their_order() {
    let known = ["no side questions", "stops to send", "no usage numbers"];
    for vendor in vendors::all() {
        let spec = vendor.spec();
        let said = lacks_in(spec, crate::limits::tells_plan_usage(spec.display_name));
        let places: Vec<usize> = said.iter().map(|word| known.iter().position(|one| one == word).unwrap_or_else(|| panic!("{} says {word:?}", spec.key))).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{}: the words stand in the order side questions, send, usage: {said:?}", spec.key);
    }
}

#[test]
fn an_agent_that_no_card_knows_lacks_nothing_that_is_said() {
    for name in ["Alpha", "my-own-agent", "", "   ", "Gamma 2.0"] {
        assert!(lacks_of(name).is_empty(), "{name:?}: nothing is known of it, so nothing is said");
        assert_eq!(lacks_line(name), "");
    }
}

#[test]
fn a_name_the_agent_wrote_is_the_same_card_as_the_name_of_the_catalogue() {
    // What an agent says it is in `initialize` (`Claude Agent 0.99.0`, `omp 18.13.3`) is looked up as every other name is (`vendors::by_name`).
    assert_eq!(lacks_line("Claude Agent 0.99.0"), "");
    assert_eq!(lacks_line("Codex 0.43.0"), "");
    assert_eq!(lacks_line("omp 18.13.3"), "no usage numbers");
    assert_eq!(lacks_line("Cursor Agent"), "stops to send \u{b7} no usage numbers");
}

#[test]
fn only_claude_code_and_codex_tell_how_much_of_their_plan_is_used() {
    for name in ["Claude Code", "Claude Agent 0.99.0", "Codex", "Codex 0.43.0"] {
        assert!(crate::limits::tells_plan_usage(name), "{name}");
    }
    for name in ["omp", "Cursor Agent", "OpenCode", "Gemini CLI", "pi", "Grok", "dsh", "Alpha", ""] {
        assert!(!crate::limits::tells_plan_usage(name), "{name}");
    }
}
