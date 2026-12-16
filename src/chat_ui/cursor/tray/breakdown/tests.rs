//! What the tray lists of the parts of a context: logic only, no window. A part is listed as it was said, with the window's words for the eight that every agent has; the figures of a tip are
//! the ones of the shape, and no part is made up. Nothing here pins a size, a colour or a gap.

use super::*;
use crate::chat::parts::{Category, Item, Kind, Snapshot};

fn category(id: &str, name: &str, tokens: Option<u64>, items: usize) -> Category {
    let items = (0..items)
        .map(|at| Item { id: format!("{id}/{at}"), name: format!("item {at}"), kind: Kind::Other, tokens: Some(1), measure: Measure::Estimated, detail: None, turn: None })
        .collect();
    Category { id: id.into(), name: name.into(), tokens, measure: Measure::Estimated, items }
}

/// The eight of the owner's reference: 2.0, 7.2, 5.7, 5.9, 6.5, 2.0, 11.6 and 212.3 thousand tokens in a window of 300 thousand.
fn owner() -> Snapshot {
    let said = [
        (Known::SYSTEM_PROMPT, "System prompt", 2_000),
        (Known::TOOLS, "System tools", 7_200),
        (Known::RULES, "Memory files", 5_700),
        (Known::SKILLS, "Skills", 5_900),
        (Known::MCP, "MCP tools", 6_500),
        (Known::SUBAGENTS, "Custom agents", 2_000),
        (Known::SUMMARIZED, "Summary", 11_600),
        (Known::CONVERSATION, "Messages", 212_300),
    ];
    Snapshot { window: Some(300_000), categories: said.iter().map(|(id, name, tokens)| category(id, name, Some(*tokens), 0)).collect(), ..Snapshot::default() }
}

fn made(snapshot: &Snapshot, ring: Option<u64>) -> Breakdown {
    breakdown_of(&Shape::of(snapshot, ring), Source::ClaudeContext, "Claude Code").expect("a breakdown")
}

#[test]
fn the_legs_are_the_parts_that_were_said_in_the_order_of_the_legend_with_the_windows_own_words() {
    let breakdown = made(&owner(), None);
    let said: Vec<(&str, &str)> = breakdown.legs.iter().map(|leg| (leg.id.as_str(), leg.name.as_str())).collect();
    assert_eq!(
        said,
        [
            (Known::SYSTEM_PROMPT, "System prompt"),
            (Known::TOOLS, "Tool definitions"),
            (Known::RULES, "Rules"),
            (Known::SKILLS, "Skills"),
            (Known::MCP, "MCP & dynamic tools"),
            (Known::SUBAGENTS, "Subagent definitions"),
            (Known::SUMMARIZED, "Summarized messages"),
            (Known::CONVERSATION, "Messages"),
        ],
        "what the agent called each is the window's word for it"
    );
    assert_eq!(breakdown.legs.iter().map(|leg| leg.value.clone()).collect::<Vec<_>>(), [2_000, 7_200, 5_700, 5_900, 6_500, 2_000, 11_600, 212_300].map(chat::compact));
    assert_eq!((breakdown.used, breakdown.track), (253_200, 300_000), "the bar is the window, and the parts are what is used of it");
    assert!(breakdown.estimated, "what the agent says it estimated is an estimate");
}

#[test]
fn a_part_of_the_agents_own_keeps_the_agents_name_and_stands_after_the_eight() {
    let mut snapshot = owner();
    snapshot.categories.push(category("x-system-context", "System context", Some(1_200), 0));
    let breakdown = made(&snapshot, None);
    let last = breakdown.legs.last().expect("a leg");
    assert_eq!((last.id.as_str(), last.name.as_str()), ("x-system-context", "System context"));
}

#[test]
fn a_tip_says_the_count_the_share_and_what_the_share_is_of() {
    let breakdown = made(&owner(), None);
    let conversation = breakdown.legs.iter().find(|leg| leg.id == Known::CONVERSATION).expect("the conversation");
    assert_eq!(conversation.facts[0], tr_f!("{tokens} tokens \u{b7} {share} {of}", tokens = chat::compact(212_300), share = "70.7%", of = tr_f!("of the {window} window", window = chat::compact(300_000))));
    assert_eq!(conversation.facts[1], tr_f!("Estimated by {agent}", agent = "Claude Code"));
    // A part that lists items says how many, and a part that lists none says nothing of them.
    let mut snapshot = owner();
    snapshot.categories[2] = category(Known::RULES, "Memory files", Some(5_700), 2);
    let rules = made(&snapshot, None).legs.into_iter().find(|leg| leg.id == Known::RULES).expect("rules");
    assert_eq!(rules.facts.last().cloned(), Some(tr_n!(2usize, "{n} item listed", "{n} items listed")));
    assert!(conversation.facts.iter().all(|fact| !fact.contains("listed")));
}

#[test]
fn where_the_window_is_not_known_a_share_is_of_what_was_counted_and_the_ring_may_say_the_window() {
    let mut snapshot = owner();
    snapshot.window = None;
    let counted = made(&snapshot, None);
    assert_eq!(counted.track, 253_200, "no window, so the bar is what was counted and has no room left in it");
    assert!(counted.legs[0].facts[0].contains(&tr_f!("of the {total} counted", total = chat::compact(253_200))), "{:?}", counted.legs[0].facts);
    let from_the_ring = made(&snapshot, Some(300_000));
    assert_eq!(from_the_ring.track, 300_000, "the ring knows the window where the snapshot does not");
}

#[test]
fn what_the_total_holds_that_no_part_names_is_other_and_says_that_it_was_made_here() {
    let snapshot = Snapshot { window: Some(300_000), total: Some(50_000), categories: vec![category(Known::CONVERSATION, "Messages", Some(30_000), 0)], ..Snapshot::default() };
    let breakdown = made(&snapshot, None);
    let other = breakdown.legs.last().expect("a leg");
    assert_eq!((other.id.as_str(), other.tokens, other.residual), (Known::OTHER, 20_000, true));
    assert_eq!(other.name, "Other");
    assert!(other.facts.iter().any(|fact| fact == tr!("What the total holds that no part names")), "{:?}", other.facts);
    assert!(other.facts.iter().all(|fact| !fact.contains("Estimated by")), "nobody counted it");
}

#[test]
fn a_snapshot_that_counted_no_part_has_nothing_to_list() {
    let snapshot = Snapshot { window: Some(300_000), categories: vec![category(Known::CONVERSATION, "Messages", None, 0)], ..Snapshot::default() };
    assert_eq!(breakdown_of(&Shape::of(&snapshot, None), Source::ClaudeContext, "Claude Code"), None);
    assert_eq!(breakdown_of(&Shape::of(&Snapshot::default(), None), Source::Agent, "agent"), None);
}

#[test]
fn the_caption_says_who_counted_and_how() {
    let who = "Claude Code";
    assert_eq!(caption_of(Source::ClaudeContext, true, who), tr_f!("Estimated by {agent} from /context", agent = who));
    assert_eq!(caption_of(Source::OmpContext, true, "omp"), tr_f!("Estimated by {agent} from /context", agent = "omp"));
    assert_eq!(caption_of(Source::Agent, false, who), tr_f!("Counted by {agent}", agent = who));
    assert_eq!(caption_of(Source::Agent, true, who), tr_f!("Estimated by {agent}", agent = who));
    assert_eq!(caption_of(Source::Local, true, who), tr!("Estimated by Cursio from this Thread"));
}

#[test]
fn a_share_is_written_in_tenths_and_a_count_that_is_something_is_never_none() {
    for (tenths, words) in [(0, "<0.1%"), (1, "0.1%"), (5, "0.5%"), (84, "8.4%"), (844, "84.4%"), (1_000, "100.0%")] {
        assert_eq!(tenths_words(tenths), words);
    }
}
