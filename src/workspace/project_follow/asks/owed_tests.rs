//! A look that a person's action asked for (a checkout, a program that went to another folder) while a folder of a Computer had a question out, and what the window knows of the
//! folders that were asked about: the ledger alone, without a window or a Computer.

use super::*;
use std::time::Duration;

fn strings<const N: usize>(items: [&str; N]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn arrived(dir: &str, request: u64) -> Arrived<()> {
    Arrived { dir: dir.to_string(), request, answer: Ok(()) }
}

fn not_answered(dir: &str, request: u64) -> Arrived<()> {
    Arrived { dir: dir.to_string(), request, answer: Err("no answer".to_string()) }
}

fn dirs_of(ask: &[(String, u64)]) -> Vec<&str> {
    ask.iter().map(|(dir, _)| dir.as_str()).collect()
}

fn number_of(ask: &[(String, u64)], dir: &str) -> u64 {
    ask.iter().find(|(asked, _)| asked == dir).map(|(_, number)| *number).unwrap_or_else(|| panic!("{dir} was not asked: {ask:?}"))
}

/// Two folders asked, `/a` answered, and then a look that was asked for while `/b` is still out: it asks `/a` again and owes `/b`.
fn look_asked_for_while_b_is_out(asks: &mut FarAsks) -> (Vec<(String, u64)>, Vec<(String, u64)>) {
    let wanted = strings(["/a", "/b"]);
    let first = asks.look(None, &wanted, MOST_OUT);
    assert_eq!(asks.take_in(arrived("/a", number_of(&first.ask, "/a"))), Taken::Said(()));
    let demanded = asks.look(None, &wanted, MOST_OUT);
    assert_eq!(dirs_of(&demanded.ask), ["/a"], "the folder that is out is not asked again");
    assert!(demanded.busy);
    asks.owe_busy(&wanted, &demanded.ask);
    (first.ask, demanded.ask)
}

#[test]
fn a_look_asked_for_while_a_folder_was_out_is_made_for_that_folder_alone_when_its_question_is_over() {
    let mut asks = FarAsks::default();
    let (first, demanded) = look_asked_for_while_b_is_out(&mut asks);
    assert_eq!(asks.take_in(arrived("/a", number_of(&demanded, "/a"))), Taken::Said(()));
    assert!(asks.top_up(MOST_OUT).is_empty(), "the folder that was asked for the look is not asked again for it");
    assert_eq!(asks.take_in(arrived("/b", number_of(&first, "/b"))), Taken::Said(()));
    let owed = asks.top_up(MOST_OUT);
    assert_eq!(dirs_of(&owed), ["/b"], "the folder that was out is asked once more, and it alone");
    assert!(asks.waiting());
    assert_eq!(asks.take_in(arrived("/b", number_of(&owed, "/b"))), Taken::Said(()));
    assert!(asks.top_up(MOST_OUT).is_empty() && !asks.waiting(), "and then the look is made");
}

#[test]
fn a_question_that_ended_with_no_answer_owes_nothing_and_its_folder_is_asked_at_the_next_look() {
    let mut asks = FarAsks::default();
    let (first, demanded) = look_asked_for_while_b_is_out(&mut asks);
    assert_eq!(asks.take_in(arrived("/a", number_of(&demanded, "/a"))), Taken::Said(()));
    assert_eq!(asks.take_in(not_answered("/b", number_of(&first, "/b"))), Taken::Failed);
    assert!(asks.top_up(MOST_OUT).is_empty() && !asks.waiting(), "a Computer that does not answer is not asked at once again");
    let next = asks.look(None, &strings(["/a", "/b"]), MOST_OUT);
    let mut asked = dirs_of(&next.ask);
    asked.sort();
    assert_eq!(asked, ["/a", "/b"]);
}

#[test]
fn a_look_owes_nothing_for_folders_that_were_not_out() {
    let wanted = strings(["/a", "/b"]);
    let mut asks = FarAsks::default();
    let first = asks.look(None, &wanted, MOST_OUT);
    for (dir, request) in &first.ask {
        assert_eq!(asks.take_in(arrived(dir, *request)), Taken::Said(()));
    }
    let demanded = asks.look(None, &wanted, MOST_OUT);
    assert!(!demanded.busy);
    asks.owe_busy(&wanted, &demanded.ask);
    for (dir, request) in &demanded.ask {
        assert_eq!(asks.take_in(arrived(dir, *request)), Taken::Said(()));
    }
    assert!(asks.top_up(MOST_OUT).is_empty() && !asks.waiting());
}

#[test]
fn what_was_owed_is_let_go_of_with_the_questions() {
    let mut asks = FarAsks::default();
    let (first, _) = look_asked_for_while_b_is_out(&mut asks);
    asks.forget_all();
    // The answer of a question that was let go of is nobody's, and the folder that was owed is not asked for it.
    assert_eq!(asks.take_in(arrived("/b", number_of(&first, "/b"))), Taken::Late);
    assert!(asks.top_up(MOST_OUT).is_empty() && !asks.waiting());
    // The same folder asked afresh, and answered, owes nothing from before.
    let again = asks.look(None, &strings(["/b"]), MOST_OUT);
    assert_eq!(asks.take_in(arrived("/b", number_of(&again.ask, "/b"))), Taken::Said(()));
    assert!(asks.top_up(MOST_OUT).is_empty() && !asks.waiting());
}

#[test]
fn a_folder_that_was_asked_about_since_a_pane_began_is_not_looked_for_again_until_the_clock_asks() {
    let mut asks = FarAsks::default();
    let began = Instant::now();
    assert!(!asks.asked_since("/a", began), "a folder that nobody asked about is looked for");
    let plan = asks.look(None, &strings(["/a"]), MOST_OUT);
    assert!(asks.asked_since("/a", began), "a question that is out is what the pane waits for");
    let ended_before = Instant::now();
    assert_eq!(asks.take_in(not_answered("/a", number_of(&plan.ask, "/a"))), Taken::Failed);
    assert!(asks.asked_since("/a", began), "a question that ended with no answer was asked");
    assert!(asks.asked_since("/a", ended_before));
    let later = Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    assert!(!asks.asked_since("/a", later), "a pane that began after the question ended is looked for");
    asks.forget_all();
    assert!(!asks.asked_since("/a", began), "what was asked of another Computer is not what this one said");
}
