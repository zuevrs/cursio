//! What the card says of what stands under an agent (his A991g, design A): the helpers it told of (subagents, which have no pane) and the panes it began are ONE
//! list to a person, said once, in ONE folded row that opens the list. The card said them three times: a line for the subagents it started (`Started 1 subagent`),
//! a block `Agents · 1 done` with a row for each, and a line for the panes (`2 panes`); the tile said the panes again in small dots.

use super::*;
use crate::activity::{Doing, Tally};
use crate::wire::Subagent;

/// Clears what the rail keeps of every slot when a test ends, whichever way it ends.
struct Tidy;

impl Drop for Tidy {
    fn drop(&mut self) {
        clear_slot_controls();
    }
}

fn agent(pane: u32, look: Look) -> Agent {
    reset_slot(&(None, pane));
    Agent {
        key: (None, pane),
        name: "OpenCode".to_string(),
        seat: None,
        place: Some("~".to_string()),
        look,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

fn helper(name: &str, done: bool) -> Subagent {
    Subagent { id: name.to_string(), name: name.to_string(), task: None, activity: None, done }
}

fn card_of(agent: Agent) -> Card {
    Card { agent, menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() }
}

fn names(blocks: &[Block]) -> Vec<&'static str> {
    blocks.iter().map(Block::name).collect()
}

/// An agent (pane 1) that is `lead`, with the helpers `subagents` that it told of and the panes `kids` that it began (panes 2, 3 ..., each called `Pane N` and
/// begun by it), noted as the window notes them. Calling it again forgets the family of the call before.
fn family(lead: Look, subagents: Vec<Subagent>, kids: &[Look]) -> Agent {
    clear_slot_controls();
    let mut agents = vec![agent(1, lead)];
    agents[0].subagents = subagents;
    for (at, look) in kids.iter().enumerate() {
        let pane = 2 + at as u32;
        let mut kid = agent(pane, *look);
        kid.seat = Some(format!("Pane {pane}"));
        agents.push(kid);
        set_parent(&(None, pane), Some((None, 1)));
    }
    set_family(&agents);
    agents.swap_remove(0)
}

/// What a turn that started `agents` subagents, read `read` files and thought `thoughts` times did, as its tally counts the calls.
fn did(agents: usize, read: usize, thoughts: usize) -> Option<(Doing, u64)> {
    let kinds: Vec<&str> =
        std::iter::repeat_n("subagent", agents).chain(std::iter::repeat_n("read", read)).chain(std::iter::repeat_n("think", thoughts)).collect();
    Some((Doing { tally: Tally::of_kinds(&kinds), ..Doing::default() }, 0))
}

#[test]
fn the_helpers_it_told_of_and_the_panes_it_began_are_one_list_the_helpers_first() {
    let _tidy = Tidy;
    // `general` is a subagent it told of; `pane-3` is the note that the server wrote of the pane 3 it began, which is that pane's row once and no helper as well.
    let lead = family(Look::Done, vec![helper("general", true), helper("pane-3", false)], &[Look::Done, Look::Working]);
    let kin = kin_of(&lead);
    assert_eq!(kin.iter().map(|one| one.title().to_string()).collect::<Vec<_>>(), ["general", "Pane 2", "Pane 3"]);
    assert!(matches!(kin[0], Kin::Helper(_)) && matches!(kin[1], Kin::Pane(_)) && matches!(kin[2], Kin::Pane(_)));
    assert_eq!(kin.iter().map(Kin::look).collect::<Vec<_>>(), [Look::Done, Look::Done, Look::Working]);
    assert_eq!(kin_count(&lead), 3);
    // A helper is at work or done, and says it in the words of the state; a pane says how its agent says it is.
    assert_eq!(kin.iter().map(Kin::word).collect::<Vec<_>>(), ["Done", "Done", "Working"]);
    let helper_at_work = Kin::Helper(helper("b", false));
    assert_eq!((helper_at_work.look(), helper_at_work.word()), (Look::Working, "Working"));
    // An agent with nothing under it has no list.
    let alone = family(Look::Done, Vec::new(), &[]);
    assert!(kin_of(&alone).is_empty());
    assert_eq!(kin_count(&alone), 0);
    assert_eq!(kids_height(&alone), 0.0);
}

#[test]
fn the_one_row_says_how_many_helpers_there_are_and_how_they_stand_in_the_words_the_card_has() {
    let _tidy = Tidy;
    let words = |subagents: Vec<Subagent>, kids: &[Look]| kids_words(&kin_of(&family(Look::Done, subagents, kids)));
    // The scene of the design: one subagent and two panes, all done.
    assert_eq!(words(vec![helper("general", true)], &[Look::Done, Look::Done]), "3 helpers done");
    // The word for one and the word for many; a pane is a helper to a person, as a subagent is.
    assert_eq!(words(vec![helper("general", true)], &[]), "1 helper done");
    assert_eq!(words(Vec::new(), &[Look::Done, Look::Done]), "2 helpers done");
    // At work: all of them, and some of them.
    assert_eq!(words(vec![helper("general", false)], &[]), "1 helper working");
    assert_eq!(words(vec![helper("a", false), helper("b", false)], &[Look::Working]), "3 helpers working");
    assert_eq!(words(vec![helper("a", false), helper("b", true)], &[Look::Done]), "3 helpers \u{b7} 1 working");
    // What asks or failed is told in the words that every list of panes has for it (`family::with_standing`), and the row says no more of what works.
    assert_eq!(words(vec![helper("a", false)], &[Look::Waiting]), "2 helpers \u{b7} 1 needs you");
    assert_eq!(words(Vec::new(), &[Look::Error, Look::Done]), "2 helpers \u{b7} 1 failed");
    assert_eq!(words(Vec::new(), &[Look::Waiting, Look::Error, Look::Working]), "3 helpers \u{b7} 1 needs you, 1 failed");
    // A pane that runs and has said nothing is no helper that is done: it is counted, and no word of how it stands is made up for it.
    assert_eq!(words(Vec::new(), &[Look::Idle, Look::Idle]), "2 helpers");
    assert_eq!(words(Vec::new(), &[Look::Idle, Look::Done]), "2 helpers");
}

#[test]
fn the_card_has_the_one_row_and_neither_a_block_of_helpers_nor_the_line_of_the_subagents_it_started() {
    let _tidy = Tidy;
    // OpenCode, done, asked a helper and began two panes: the turn started one subagent.
    let lead = family(Look::Done, vec![helper("general", true)], &[Look::Done, Look::Done]);
    set_doing(&lead.key, did(1, 0, 0));
    let mut card = card_of(lead.clone());
    card.agent.task = Some("ask a helper about the weather".to_string());
    assert_eq!(names(&blocks_of(&card, false)), ["task", "kids"], "the one row, and no `Agents` block and no `Started 1 subagent`");
    // What else the turn did stays on its line; the subagents it started are the row's to say.
    set_doing(&lead.key, did(1, 2, 0));
    let line = |card: &Card| blocks_of(card, false).into_iter().find_map(|block| if let Block::Activity(words) = block { Some(words) } else { None });
    assert_eq!(line(&card).as_deref(), Some("Explored 2 files"));
    // An agent that began no pane and told of no helper has no row, and keeps the line: it is all that says the subagents.
    // Mended to main's new words (f84e9b08b, the batch line in Cursor's words): a subagent is `1 agent` in the line, no longer `started 1 subagent`.
    let alone = family(Look::Done, Vec::new(), &[]);
    set_doing(&alone.key, did(1, 2, 0));
    assert_eq!(line(&card_of(alone.clone())).as_deref(), Some("Explored 2 files, 1 agent"));
    set_doing(&alone.key, did(1, 0, 0));
    assert_eq!(line(&card_of(alone)).as_deref(), Some("Started 1 agent"));
    // A turn that did nothing but think and start them has nothing to say over a row that says them: the thought is not made the line in its place.
    let lead = family(Look::Done, vec![helper("general", true)], &[]);
    set_doing(&lead.key, did(1, 0, 2));
    assert_eq!(line(&card_of(lead.clone())), None);
    // Where it thought and did nothing else, the line is the thought still.
    set_doing(&lead.key, did(0, 0, 2));
    assert_eq!(line(&card_of(lead)).as_deref(), Some("Thought 2 times"));
}

#[test]
fn a_helper_adds_no_row_to_the_card_of_an_agent_that_has_panes_and_a_pane_adds_none_to_one_that_has_helpers() {
    let _tidy = Tidy;
    // The row is ONE row, folded, whatever stands under the agent: a subagent, a pane, or both.
    let heights: Vec<f64> = [
        (vec![helper("general", true)], vec![]),
        (vec![], vec![Look::Done, Look::Done]),
        (vec![helper("general", true)], vec![Look::Done, Look::Done]),
        (vec![helper("a", false), helper("b", true), helper("c", true)], vec![Look::Working; 4]),
    ]
    .into_iter()
    .map(|(subagents, kids)| card_height(&card_of(family(Look::Done, subagents, &kids))))
    .collect();
    assert!(heights.windows(2).all(|pair| pair[0] == pair[1]), "{heights:?}");
    let bare = card_height(&card_of(family(Look::Done, Vec::new(), &[])));
    // Taller by the one row, in a body of its own, and by the gap that parts the body from the composer: what stands under the agent adds nothing else.
    let card = card_of(family(Look::Done, vec![helper("general", true)], &[]));
    assert_eq!(names(&blocks_of(&card, false)), ["kids"]);
    assert_eq!(body_height(&[Block::Kids], &card), ACTIVITY + BODY_SLACK);
    // MENDED to the new fact (build_rail_card_inside_one_look): the body stands `BLOCK`, the one gap between blocks, under the head (it was `PART`).
    assert_eq!(heights[0], bare + body_height(&[Block::Kids], &card) + BLOCK);
}

#[test]
fn the_list_shows_five_of_them_what_asks_first_and_counts_the_rest() {
    let _tidy = Tidy;
    // Eight: three subagents (done, at work, done) and five panes (at work, asks, done, failed, at work).
    let lead = family(
        Look::Done,
        vec![helper("a", true), helper("b", false), helper("c", true)],
        &[Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Working],
    );
    let kin = kin_of(&lead);
    assert_eq!(kin.len(), 8);
    let (shown, left) = kin_listed(&kin);
    // What asks, what failed and what is at work are listed before what is done, and the rows keep the order they began in: a line does not move when another ends.
    // The five: `b` and the panes 2 (at work), 3 (asks), 5 (failed) and 6 (at work).
    assert_eq!(shown.iter().map(|one| one.title()).collect::<Vec<_>>(), ["b", "Pane 2", "Pane 3", "Pane 5", "Pane 6"]);
    assert_eq!(left, 3);
    // Folded, the one row; open, a row for each it lists and one that says how many it leaves out.
    assert_eq!(kids_height(&lead), ACTIVITY);
    assert!(toggle_expanded(&lead.key));
    assert_eq!(kids_height(&lead), ACTIVITY + KID_ROW * 6.0);
    // Few of them: all, and no row of what is left out.
    let few = family(Look::Done, vec![helper("a", true)], &[Look::Done]);
    let kin = kin_of(&few);
    let (shown, left) = kin_listed(&kin);
    assert_eq!((shown.len(), left), (2, 0));
    assert!(toggle_expanded(&few.key));
    assert_eq!(kids_height(&few), ACTIVITY + KID_ROW * 2.0);
    // Five exactly is all of them too.
    let five = family(Look::Done, vec![helper("a", true), helper("b", true)], &[Look::Done; 3]);
    assert_eq!(kin_listed(&kin_of(&five)).1, 0);
}

#[test]
fn the_number_on_the_tile_counts_what_works_under_it_the_subagents_and_the_panes() {
    let _tidy = Tidy;
    // Two at work among the subagents and the panes, and one that asks: the number is what is at work, as the row of the card says it.
    let lead = family(Look::Done, vec![helper("a", false), helper("b", true)], &[Look::Working, Look::Done, Look::Waiting]);
    assert_eq!(lead.helpers_at_work(), 2);
    let none = family(Look::Working, vec![helper("a", true)], &[Look::Done]);
    assert_eq!(none.helpers_at_work(), 0, "the agent's own work is not a helper's");
}
