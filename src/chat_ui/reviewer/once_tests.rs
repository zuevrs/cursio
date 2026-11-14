//! One review at a time for a turn, and asking again: what has been asked of a turn, as data; what the list says of it; and that
//! nothing but the pick of a person begins a review.

use super::menu::{ALREADY, HEADING, REVIEWED, UNDER_WAY, Way, plan};
use super::offer::Candidate;
use super::verdicts::{Asked, TurnKey, Verdicts};

impl crate::chat_ui::ChatView {
    /// A review begun as the pick of the list begins it, for a test that asks for what a press that was already on its way would (the list offers nobody while a review reads). It
    /// stands here, in a file of tests, so that the map of the doors below does not count it as a door.
    pub(crate) fn begin_review_for_tests(&mut self, ix: usize, candidate: Candidate, cx: &mut gpui_kit::Context<Self>) {
        self.begin_review(ix, candidate, cx);
    }
}

fn key() -> TurnKey {
    TurnKey { n: 1, fp: 7 }
}

fn other() -> TurnKey {
    TurnKey { n: 2, fp: 9 }
}

fn candidate(id: &str, name: &str, same: bool, refused: Option<&str>) -> Candidate {
    Candidate { id: id.into(), name: name.into(), same, refused: refused.map(str::to_string), line: refused.is_none().then(|| format!("{id} line")) }
}

fn list() -> Vec<Candidate> {
    vec![candidate("codex", "Codex", false, None), candidate("pi", "pi", false, Some("pi has no way that only reads")), candidate("claude-code", "Claude Code", true, None)]
}

#[test]
fn a_turn_is_free_until_a_review_reads_then_it_is_under_way_and_once_one_has_answered_it_is_done_by_that_agent() {
    let mut cards = Verdicts::default();
    assert_eq!(cards.asked(key()), Asked::Not);
    let codex = cards.begin(key(), "codex".into(), "Codex".into());
    assert_eq!(cards.asked(key()), Asked::Reading(vec!["Codex".to_string()]));
    assert_eq!(cards.asked(other()), Asked::Not, "another turn of the Thread is its own");
    cards.say(codex, "Fine.");
    assert_eq!(cards.asked(key()), Asked::Done(vec![("codex".to_string(), "Codex".to_string())]));
    // A second agent: while it reads, the turn is under way again, and when it has answered both are done, in the order of the cards.
    let gemini = cards.begin(key(), "gemini".into(), "Gemini".into());
    assert_eq!(cards.asked(key()), Asked::Reading(vec!["Gemini".to_string()]));
    cards.say(gemini, "Also fine.");
    assert_eq!(cards.asked(key()), Asked::Done(vec![("codex".to_string(), "Codex".to_string()), ("gemini".to_string(), "Gemini".to_string())]));
    // A card that is put away asks nothing of its agent any more.
    cards.dismiss(codex);
    assert_eq!(cards.asked(key()), Asked::Done(vec![("gemini".to_string(), "Gemini".to_string())]));
    cards.dismiss(gemini);
    assert_eq!(cards.asked(key()), Asked::Not);
}

#[test]
fn a_card_that_failed_asks_nothing_of_the_turn_and_asking_that_agent_again_takes_its_place() {
    let mut cards = Verdicts::default();
    let first = cards.begin(key(), "codex".into(), "Codex".into());
    cards.fail(first, "it could not be reached");
    assert_eq!(cards.asked(key()), Asked::Not, "a review that could not be done is no review: the person may ask again");
    assert_eq!(cards.clear_failed(key(), "gemini"), 0, "only the card of the agent that is asked again goes");
    assert_eq!(cards.clear_failed(other(), "codex"), 0, "and only under the turn that is asked");
    assert_eq!(cards.clear_failed(key(), "codex"), 1);
    assert!(cards.all().is_empty());
    // An answer is never taken away by asking again.
    let done = cards.begin(key(), "codex".into(), "Codex".into());
    cards.say(done, "ok");
    assert_eq!(cards.clear_failed(key(), "codex"), 0);
    assert_eq!(cards.all().len(), 1);
}

#[test]
fn the_list_of_a_turn_nobody_reviewed_is_the_plain_list_and_the_agent_that_cannot_only_read_stays_a_row_that_cannot_be_chosen() {
    let plain = plan(list(), &Asked::Not);
    assert_eq!((plain.heading, plain.state, plain.note.as_deref(), plain.none), (HEADING, None, None, false));
    let ways: Vec<Way> = plain.rows.iter().map(|row| row.way.clone()).collect();
    assert_eq!(ways, [Way::Open, Way::Refused("pi has no way that only reads".to_string()), Way::Open]);
    assert!(plan(Vec::new(), &Asked::Not).none, "where no agent is ready the list says so");
}

#[test]
fn a_turn_that_was_reviewed_says_reviewed_already_keeps_the_agent_that_did_out_and_offers_the_others() {
    let done = Asked::Done(vec![("codex".to_string(), "Codex".to_string())]);
    let said = plan(list(), &done);
    assert_eq!((said.heading, said.state), (ALREADY, Some("chat-review-already")));
    assert_eq!(said.note.as_deref(), Some("Codex reviewed this turn. Ask another agent, and its card stands under the first."));
    let ways: Vec<Way> = said.rows.iter().map(|row| row.way.clone()).collect();
    assert!(matches!(&ways[0], Way::Reviewed(tip) if tip.contains("Codex reviewed this turn already") && tip.contains("Dismiss the card to ask it again")), "{ways:?}");
    assert!(matches!(&ways[1], Way::Refused(_)), "the agent that has no way that only reads is refused for its own reason");
    assert_eq!(ways[2], Way::Open, "another agent may be asked: its card stands under the first");
    assert_eq!(REVIEWED, "reviewed");
    // Two that reviewed are named as a sentence names them.
    let two = plan(list(), &Asked::Done(vec![("codex".to_string(), "Codex".to_string()), ("claude-code".to_string(), "Claude Code".to_string())]));
    assert_eq!(two.note.as_deref(), Some("Codex and Claude Code reviewed this turn. Ask another agent, and its card stands under the first."));
    // Where the only agent that was ready has reviewed, the list still says the turn was, and offers nobody it would refuse.
    let all = plan(vec![candidate("codex", "Codex", false, None)], &done);
    assert_eq!(all.rows.len(), 1);
    assert!(matches!(all.rows[0].way, Way::Reviewed(_)));
}

#[test]
fn while_a_review_is_reading_the_list_says_it_is_under_way_and_offers_nobody() {
    let busy = plan(list(), &Asked::Reading(vec!["Codex".to_string()]));
    assert_eq!((busy.heading, busy.state), (UNDER_WAY, Some("chat-review-busy")));
    assert_eq!(busy.note.as_deref(), Some("Codex is reading this turn. One review at a time: wait for its card, or dismiss it."));
    assert!(busy.rows.is_empty() && !busy.none, "nobody is listed, and the list does not say that no agent is ready");
    let two = plan(list(), &Asked::Reading(vec!["Codex".to_string(), "Gemini".to_string()]));
    assert_eq!(two.note.as_deref(), Some("Codex and Gemini are reading this turn. One review at a time: wait for its card, or dismiss it."));
}

/// How many lines of the files of `src/` that are not tests have `needle` (a line that is a comment is not counted), by file.
fn places_of(needle: &str) -> Vec<(String, usize)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    crate::inbound_doors_tests::walk(&root.join("src"), &mut files);
    let mut found = Vec::new();
    for path in files {
        // The names are written with `/`, as the table in the test is: a path of the disk reads `src\chat_ui\...` on Windows.
        let name = path.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        if name.contains("tests") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let count = text.lines().filter(|line| line.contains(needle) && !line.trim_start().starts_with("//")).count();
        if count > 0 {
            found.push((name, count));
        }
    }
    found
}

#[test]
fn a_review_is_begun_by_the_pick_of_a_person_in_the_list_and_by_nothing_else() {
    // The reviewer is never started by itself: no turn that ends, no card that is drawn, no window that is opened begins one. What begins a review is `begin_review`,
    // which has ONE caller, `review_picked`, which has ONE caller, the pick closure of the list that `open_review_menu` opens, and that has ONE caller, the strip's action.
    // A new door fails here until a person has read it and given it a row.
    let doors = |needle: &str| places_of(needle);
    assert_eq!(doors("begin_review("), [("src/chat_ui/reviewer/run.rs".to_string(), 1), ("src/chat_ui/reviewer/slot.rs".to_string(), 1)], "its definition and the one call");
    assert_eq!(doors("review_picked("), [("src/chat_ui/reviewer/slot.rs".to_string(), 2)], "its definition and the one call, in the list's pick");
    assert_eq!(doors("start_reviewer("), [("src/chat_ui/reviewer/run.rs".to_string(), 2)], "its definition and the one call, in `begin_review`");
    assert_eq!(doors("open_review_menu("), [("src/chat_ui/cards.rs".to_string(), 1), ("src/chat_ui/reviewer/slot.rs".to_string(), 1)], "its definition and the one call, the strip's action");
}
