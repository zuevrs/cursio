//! The overflow of a card and its details: which acts and which lines an agent has, where what it does stands (the card's own line while the agent works or has said nothing, a detail beside an
//! answer), and how tall the card is with the overflow shut and open. The tables here are decisions on what the card says and when, and none of them pins a look.

use super::*;

/// The Thread of an agent called `omp` that has done its turn, in a pane of its own, with nothing told of it yet.
fn agent(look: Look) -> Agent {
    let key = (None, 7_200_001);
    reset_slot(&key);
    Agent {
        key,
        name: "omp".to_string(),
        seat: None,
        place: Some("~".to_string()),
        look,
        message: None,
        task: None,
        activity: None,
        for_secs: 120,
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

fn card_of(agent: Agent) -> Card {
    Card { agent, menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() }
}

fn names_of(card: &Card) -> Vec<&'static str> {
    blocks_of(card, false).iter().map(Block::name).collect()
}

/// The names of the blocks once the overflow of the card is open (and shut again after, so that the next test finds the slot as it was).
fn open_names_of(card: &Card) -> Vec<&'static str> {
    let open = !details_open(&card.agent.key) && toggle_details(&card.agent.key);
    assert!(open, "it was shut");
    let names = names_of(card);
    toggle_details(&card.agent.key);
    names
}

/// The lines that the details have when the overflow is open, by name.
fn detail_lines(card: &Card) -> Vec<&'static str> {
    toggle_details(&card.agent.key);
    let lines = match blocks_of(card, false).last() {
        Some(Block::Details(rows)) => rows.iter().map(|(detail, _)| detail.name()).collect(),
        _ => Vec::new(),
    };
    toggle_details(&card.agent.key);
    lines
}

#[test]
fn a_short_greeting_is_the_card_and_what_the_agent_did_is_a_detail_in_the_overflow() {
    let mut hello = agent(Look::Done);
    hello.task = Some("hello".to_string());
    hello.message = Some("Hello! What shall we work on?".to_string());
    hello.activity = Some("Read 3 files".to_string());
    hello.how = Some("omp \u{b7} high".to_string());
    let card = card_of(hello);
    // What it was asked and what it said: the line of its work does not stand between the question and the answer, and nothing of the details stands there until the person asks.
    assert_eq!(names_of(&card), ["task", "said"]);
    assert_eq!(open_names_of(&card), ["task", "said", "details"]);
    assert_eq!(detail_lines(&card), ["doing", "model"]);
    assert!(!details_open(&card.agent.key), "the details are shut until the person asks");
}

#[test]
fn while_the_agent_works_what_it_does_is_the_cards_own_line_and_said_once() {
    let mut busy = agent(Look::Working);
    busy.task = Some("fix the build".to_string());
    busy.activity = Some("Reading rail.rs".to_string());
    busy.how = Some("omp".to_string());
    let card = card_of(busy);
    assert_eq!(names_of(&card), ["task", "activity"]);
    assert_eq!(open_names_of(&card), ["task", "activity", "details"]);
    assert_eq!(detail_lines(&card), ["model"], "what it does is not said again in the overflow");
}

#[test]
fn an_agent_that_has_said_nothing_has_what_it_does_as_the_body() {
    let mut quiet = agent(Look::Idle);
    quiet.activity = Some("Ran cargo test".to_string());
    assert_eq!(names_of(&card_of(quiet.clone())), ["activity"]);
    quiet.how = Some("omp".to_string());
    let card = card_of(quiet);
    assert_eq!(names_of(&card), ["activity"]);
    assert_eq!(detail_lines(&card), ["model"]);
}

#[test]
fn an_agent_that_tells_no_model_no_cost_and_no_work_has_no_line_of_details_and_still_the_acts() {
    let mut told = agent(Look::Done);
    told.message = Some("Done.".to_string());
    let card = card_of(told);
    assert_eq!(names_of(&card), ["said"]);
    assert!(detail_lines(&card).is_empty());
    assert_eq!(open_names_of(&card), ["said", "details"], "an open overflow lists what can be done, which every card has");
}

#[test]
fn the_cost_is_a_detail_after_the_model_and_in_the_words_of_dollars() {
    let mut told = agent(Look::Done);
    told.message = Some("Done.".to_string());
    told.how = Some("omp \u{b7} high".to_string());
    let card = card_of(told.with_cost_usd(0.04));
    assert_eq!(detail_lines(&card), ["model", "cost"]);
    toggle_details(&card.agent.key);
    let Some(Block::Details(rows)) = blocks_of(&card, false).pop() else {
        panic!("the details end the body");
    };
    assert_eq!(rows[1].1, "$0.04");
    reset_slot(&card.agent.key);
}

#[test]
fn what_the_overflow_lists_to_do_follows_the_state_and_the_place_of_the_agent() {
    let acts = |look: Look| details::acts_of(&agent(look));
    let place = [details::Act::Pin, details::Act::Mute, details::Act::Order, details::Act::Away];
    let with = |first: &[details::Act]| first.iter().chain(&place).copied().collect::<Vec<_>>();
    assert_eq!(acts(Look::Done), with(&[details::Act::Open, details::Act::Seen]));
    assert_eq!(acts(Look::Error), with(&[details::Act::Open, details::Act::Seen]));
    assert_eq!(acts(Look::Working), with(&[details::Act::Open, details::Act::Stop]));
    assert_eq!(acts(Look::Waiting), with(&[details::Act::Open, details::Act::Stop]));
    assert_eq!(acts(Look::Idle), with(&[details::Act::Open]));
    // An agent outside Cursio and the entry of a computer that cannot be reached have no pane to open, to stop or to mark: what is done to the rail's place is all they have.
    let mut outside = agent(Look::Done);
    outside.outside = Some(Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None });
    assert_eq!(details::acts_of(&outside), place);
}

#[test]
fn the_overflow_is_a_row_for_each_act_and_a_line_for_each_detail_when_it_is_open_and_nothing_when_it_is_shut() {
    assert_eq!(details::height(0, 0), 0.0);
    assert_eq!(details::height(3, 0), 3.0 * details::ACT);
    assert_eq!(details::height(3, 2), 3.0 * details::ACT + details::GAP + 2.0 * details::LINE);
    let mut told = agent(Look::Done);
    told.message = Some("Done.".to_string());
    told.how = Some("omp".to_string());
    let told = told.with_cost_usd(0.04);
    let key = told.key.clone();
    let acts = details::acts_of(&told).len();
    let card = card_of(told);
    let shut = body_height(&blocks_of(&card, false), &card);
    assert!(toggle_details(&key), "the first press opens it");
    let open = body_height(&blocks_of(&card, false), &card);
    assert_eq!(open - shut, BLOCK + details::height(acts, 2), "a gap between blocks, a row for each act, and a line for the model and one for the cost");
    assert!(!toggle_details(&key), "the next shuts it");
    assert_eq!(body_height(&blocks_of(&card, false), &card), shut);
    reset_slot(&key);
}

#[test]
fn the_overflow_of_one_agent_is_open_without_that_of_another_and_a_pane_of_another_computer_is_another() {
    let (one, other) = ((None, 7_200_001), (None, 7_200_002));
    reset_slot(&one);
    reset_slot(&other);
    assert!(toggle_details(&one));
    assert!(details_open(&one) && !details_open(&other));
    assert!(!details_open(&(Some("devbox".to_string()), 7_200_001)), "the same number on another computer is another agent");
    reset_slot(&one);
}

#[test]
fn the_line_of_the_head_is_the_place_and_the_time_and_the_model_and_the_cost_are_not_in_it() {
    let mut told = agent(Look::Done);
    told.how = Some("omp \u{b7} high".to_string());
    let told = told.with_cost_usd(0.04);
    assert_eq!(place_line(&told).expect("it has a place").text(), "Home \u{b7} 2m");
    assert_eq!(facts_line(&told).expect("it has facts").text(), "Home \u{b7} 2m \u{b7} omp \u{b7} high \u{b7} $0.04");
    reset_slot(&told.key);
}

#[test]
fn a_failure_keeps_its_words_and_the_work_it_did_waits_in_the_overflow() {
    let mut failed = agent(Look::Error);
    failed.message = Some("the model is overloaded (try later)".to_string());
    failed.activity = Some("Ran cargo test".to_string());
    let card = card_of(failed);
    // What failed is the card: the sentence of the failure, and the way to the Thread to see the rest; no retry stands on it.
    assert_eq!(names_of(&card), ["said"]);
    assert_eq!(open_names_of(&card), ["said", "details"]);
    assert_eq!(detail_lines(&card), ["doing"]);
    assert_eq!(said_of(&card), Some(failure_words(Look::Error, "the model is overloaded (try later)").into_owned()));
    assert_eq!(tools_of(&card.agent), [Tool::Open, Tool::Seen, Tool::Send]);
}
