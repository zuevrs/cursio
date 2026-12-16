//! The details of a card: which lines an agent has, where what it does stands (the card's own line while the agent works or has said nothing, a detail beside an answer), and how tall the
//! row is shut and open. The tables here are decisions on what the card says and when, and none of them pins a look.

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

/// The lines that the row of the details has when it is open, by name.
fn detail_lines(card: &Card) -> Vec<&'static str> {
    match blocks_of(card, false).last() {
        Some(Block::Details(rows, _)) => rows.iter().map(|(detail, _)| detail.name()).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_short_greeting_is_the_card_and_what_the_agent_did_is_a_detail_of_it() {
    let mut hello = agent(Look::Done);
    hello.task = Some("hello".to_string());
    hello.message = Some("Hello! What shall we work on?".to_string());
    hello.activity = Some("Read 3 files".to_string());
    hello.how = Some("omp \u{b7} high".to_string());
    let card = card_of(hello);
    // What it was asked, what it said and, behind one row, what it did and what it runs on: the line of its work does not stand between the question and the answer.
    assert_eq!(names_of(&card), ["task", "said", "details"]);
    assert_eq!(detail_lines(&card), ["doing", "model"]);
    assert!(matches!(blocks_of(&card, false).last(), Some(Block::Details(_, false))), "the details are shut until the person asks");
}

#[test]
fn while_the_agent_works_what_it_does_is_the_cards_own_line_and_said_once() {
    let mut busy = agent(Look::Working);
    busy.task = Some("fix the build".to_string());
    busy.activity = Some("Reading rail.rs".to_string());
    busy.how = Some("omp".to_string());
    let card = card_of(busy);
    assert_eq!(names_of(&card), ["task", "activity", "details"]);
    assert_eq!(detail_lines(&card), ["model"], "what it does is not said again behind the row");
}

#[test]
fn an_agent_that_has_said_nothing_has_what_it_does_as_the_body() {
    let mut quiet = agent(Look::Idle);
    quiet.activity = Some("Ran cargo test".to_string());
    assert_eq!(names_of(&card_of(quiet.clone())), ["activity"]);
    quiet.how = Some("omp".to_string());
    assert_eq!(names_of(&card_of(quiet)), ["activity", "details"]);
}

#[test]
fn an_agent_that_tells_no_model_no_cost_and_no_work_has_no_row_of_details() {
    let mut told = agent(Look::Done);
    told.message = Some("Done.".to_string());
    assert_eq!(names_of(&card_of(told)), ["said"]);
}

#[test]
fn the_cost_is_a_detail_after_the_model_and_in_the_words_of_dollars() {
    let mut told = agent(Look::Done);
    told.message = Some("Done.".to_string());
    told.how = Some("omp \u{b7} high".to_string());
    let card = card_of(told.with_cost_usd(0.04));
    assert_eq!(detail_lines(&card), ["model", "cost"]);
    let Some(Block::Details(rows, _)) = blocks_of(&card, false).pop() else {
        panic!("the details end the body");
    };
    assert_eq!(rows[1].1, "$0.04");
}

#[test]
fn the_row_is_one_line_shut_and_a_line_more_for_each_detail_when_it_is_open() {
    assert_eq!(details::height(3, false), ACTIVITY);
    assert_eq!(details::height(3, true), ACTIVITY + 3.0 * details::LINE);
    let mut told = agent(Look::Done);
    told.message = Some("Done.".to_string());
    told.how = Some("omp".to_string());
    let told = told.with_cost_usd(0.04);
    let key = told.key.clone();
    let card = card_of(told);
    let shut = body_height(&blocks_of(&card, false), &card);
    assert!(toggle_details(&key), "the first press opens them");
    let open = body_height(&blocks_of(&card, false), &card);
    assert_eq!(open - shut, 2.0 * details::LINE, "a line for the model and one for the cost");
    assert!(!toggle_details(&key), "the next shuts them");
    assert_eq!(body_height(&blocks_of(&card, false), &card), shut);
    reset_slot(&key);
}

#[test]
fn the_details_of_one_agent_are_open_without_those_of_another_and_a_pane_of_another_computer_is_another() {
    let (one, other) = ((None, 7_200_001), (None, 7_200_002));
    reset_slot(&one);
    reset_slot(&other);
    assert!(toggle_details(&one));
    assert!(details_open(&one) && !details_open(&other));
    assert!(!details_open(&(Some("devbox".to_string()), 7_200_001)), "the same number on another computer is another agent");
    reset_slot(&one);
}

#[test]
fn the_line_under_the_head_is_the_place_and_the_time_and_the_model_and_the_cost_are_not_in_it() {
    let mut told = agent(Look::Done);
    told.how = Some("omp \u{b7} high".to_string());
    let told = told.with_cost_usd(0.04);
    assert_eq!(place_line(&told).expect("it has a place").text(), "Home \u{b7} 2m");
    assert_eq!(facts_line(&told).expect("it has facts").text(), "Home \u{b7} 2m \u{b7} omp \u{b7} high \u{b7} $0.04");
    reset_slot(&told.key);
}

#[test]
fn a_failure_keeps_its_words_and_the_work_it_did_waits_behind_the_row() {
    let mut failed = agent(Look::Error);
    failed.message = Some("the model is overloaded (try later)".to_string());
    failed.activity = Some("Ran cargo test".to_string());
    let card = card_of(failed);
    // What failed is the card: the sentence of the failure, and the way to the Thread to see the rest; no retry stands on it.
    assert_eq!(names_of(&card), ["said", "details"]);
    assert_eq!(said_of(&card), Some(failure_words(Look::Error, "the model is overloaded (try later)").into_owned()));
    assert_eq!(tools_of(&card.agent), [Tool::Open, Tool::Seen, Tool::Send]);
}
