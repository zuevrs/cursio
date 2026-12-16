//! The walk of the key to the next pane that wants a look, without a window: what it remembers, what it lets go of, and that its first press is the choice that `needs_order` makes.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A pane that asks, has asked for `waited` seconds and is `steps` tabs after the one in front.
fn asks(pane: PaneId, waited: u64, steps: usize) -> (PaneId, Want) {
    (pane, Want::of(Stand::NeedsYou, secs(waited), steps).expect("it asks"))
}

/// A pane that failed.
fn failed(pane: PaneId, waited: u64, steps: usize) -> (PaneId, Want) {
    (pane, Want::of(Stand::Failed, secs(waited), steps).expect("it failed"))
}

/// A pane that finished while nobody looked.
fn unseen(pane: PaneId, waited: u64, steps: usize) -> (PaneId, Want) {
    (pane, Want::of(Stand::Unread, secs(waited), steps).expect("it finished"))
}

/// Five agents that ask, pane 1 for the longest and pane 5 for the shortest, in the tabs after the one in front.
fn five() -> Vec<(PaneId, Want)> {
    (1..=5).map(|n| asks(n, 600 - 100 * u64::from(n), n as usize)).collect()
}

/// A person at the key: the pane in front, and the time. Each press comes a second after the last, and the pane it went to is in front.
struct Run {
    walk: Walk,
    front: Option<PaneId>,
    now: Instant,
}

impl Run {
    fn new(front: Option<PaneId>) -> Run {
        Run { walk: Walk::default(), front, now: Instant::now() }
    }

    fn press(&mut self, wants: &[(PaneId, Want)]) -> Option<PaneId> {
        self.now += secs(1);
        let went = self.walk.goes_to(self.front, wants, self.now);
        if let Some(pane) = went {
            self.front = Some(pane);
        }
        went
    }

    fn presses(&mut self, wants: &[(PaneId, Want)], times: usize) -> Vec<PaneId> {
        (0..times).filter_map(|_| self.press(wants)).collect()
    }
}

#[test]
fn five_questions_of_different_ages_are_each_reached_before_one_is_reached_twice() {
    let mut run = Run::new(Some(6));
    assert_eq!(run.presses(&five(), 11), [1, 2, 3, 4, 5, 1, 2, 3, 4, 5, 1], "the oldest first, then each of the others in turn, and round again");
}

#[test]
fn the_first_press_of_a_walk_goes_where_the_order_of_needs_puts_first() {
    let sets: [Vec<(PaneId, Want)>; 5] = [
        five(),
        vec![asks(7, 50, 1), asks(8, 500, 3), unseen(9, 9_000, 2), failed(10, 800, 1)],
        vec![failed(7, 10, 2), failed(8, 10, 1), unseen(9, 5_000, 1)],
        vec![unseen(7, 30, 4), unseen(8, 30, 2), unseen(9, 30, 3)],
        vec![asks(7, 20, 1), asks(8, 20, 1)],
    ];
    for wants in sets {
        let by_order = wants.iter().filter(|(pane, _)| *pane != 6).min_by_key(|(_, want)| want.order()).map(|(pane, _)| *pane);
        assert_eq!(Run::new(Some(6)).press(&wants), by_order, "{wants:?}");
    }
    // The pane in front is never the answer, whatever it asks.
    assert_eq!(Run::new(Some(1)).press(&five()), Some(2), "the oldest of the others");
}

#[test]
fn nothing_one_or_two_that_ask() {
    assert_eq!(Run::new(Some(1)).press(&[]), None, "nothing asks");
    assert_eq!(Run::new(Some(7)).press(&[asks(7, 10, 3)]), None, "the only question is in front");
    let mut run = Run::new(Some(1));
    assert_eq!(run.press(&[asks(7, 10, 3)]), Some(7), "the question is reached");
    assert_eq!(run.press(&[asks(7, 10, 3)]), None, "and is the pane in front, so no other pane asks");
    // Two take turns.
    let two = [asks(7, 200, 1), asks(8, 100, 2)];
    assert_eq!(Run::new(Some(1)).presses(&two, 5), [7, 8, 7, 8, 7]);
    // No pane in front at all: the oldest first, and the walk goes on.
    assert_eq!(Run::new(None).presses(&two, 3), [7, 8, 7]);
}

#[test]
fn what_is_more_pressing_is_gone_to_first_and_stays_first_while_it_asks() {
    // Two questions and a failure and a finish: the key is held to the questions, as it always was, and the others wait for the person to answer them.
    let mixed = [asks(1, 300, 1), asks(2, 200, 2), failed(3, 9_000, 3), unseen(4, 5_000, 1)];
    assert_eq!(Run::new(Some(9)).presses(&mixed, 6), [1, 2, 1, 2, 1, 2]);
    // A question answered: the failure is next, then what finished.
    let answered = [mixed[2], mixed[3]];
    let mut run = Run::new(Some(1));
    assert_eq!(run.presses(&answered, 4), [3, 4, 3, 4], "the failure before the finish; with nothing else the two take turns");
}

#[test]
fn finishes_nobody_looked_at_are_walked_through_as_questions_are() {
    let wants = [unseen(1, 900, 1), unseen(2, 800, 2), unseen(3, 700, 3)];
    assert_eq!(Run::new(Some(9)).presses(&wants, 7), [1, 2, 3, 1, 2, 3, 1]);
}

#[test]
fn a_question_that_comes_while_the_walk_is_on_is_gone_to_first_and_the_walk_goes_on_after_it() {
    let mut wants = vec![unseen(1, 900, 1), unseen(2, 800, 2), unseen(3, 700, 3)];
    let mut run = Run::new(Some(9));
    assert_eq!(run.presses(&wants, 2), [1, 2]);
    wants.push(asks(4, 5, 4));
    assert_eq!(run.press(&wants), Some(4), "what asks is more pressing than what finished, however new");
    wants.pop();
    assert_eq!(run.press(&wants), Some(3), "the question is answered and the walk goes on where it was: pane 3 has not been gone to");
    assert_eq!(run.press(&wants), Some(1), "and begins round again after it");
}

#[test]
fn a_question_that_was_answered_and_asks_again_is_a_new_question() {
    let mut run = Run::new(Some(9));
    assert_eq!(run.presses(&five()[..3], 3), [1, 2, 3]);
    // Pane 1 was answered and asks again: it has waited for five seconds, where it had waited five hundred. The others have waited on.
    let again = [asks(1, 5, 1), asks(2, 410, 2), asks(3, 310, 3)];
    assert_eq!(run.press(&again), Some(1), "it is gone to before pane 2 is gone to twice");
}

#[test]
fn a_pane_that_stands_as_something_else_is_not_the_question_it_was() {
    let mut run = Run::new(Some(9));
    assert_eq!(run.presses(&[asks(1, 300, 1), asks(2, 200, 2)], 2), [1, 2]);
    // Pane 1 failed after it was gone to (what it asked is over): of the failures it is the first to be gone to, and the question that remains is pane 2, in front.
    let now = [failed(1, 3, 1), asks(2, 210, 2), asks(3, 100, 3)];
    assert_eq!(run.press(&now), Some(3), "a question is more pressing than a failure");
    assert_eq!(run.press(&now), Some(2), "of the questions that remain, pane 2 has been gone to, and pane 3 is in front: round again");
}

#[test]
fn a_pane_that_is_closed_is_forgotten() {
    let mut run = Run::new(Some(9));
    assert_eq!(run.presses(&five()[..4], 2), [1, 2]);
    let without_one: Vec<(PaneId, Want)> = five()[1..4].to_vec();
    assert_eq!(run.presses(&without_one, 3), [3, 4, 2], "pane 1 is gone, and the walk goes through what is there and round");
    assert!(run.walk.been.iter().all(|gone| gone.pane != 1), "{:?}", run.walk.been);
}

#[test]
fn a_person_who_moves_by_hand_or_pauses_begins_a_walk_of_their_own() {
    // A walk goes 1, 2: the person goes to pane 4 by hand, and the key goes where it always went (pane 1, the longest wait), not on to pane 3.
    let mut run = Run::new(Some(6));
    assert_eq!(run.presses(&five(), 2), [1, 2]);
    run.front = Some(4);
    assert_eq!(run.press(&five()), Some(1));

    // A pause: pane 2 is in front, and the key goes where it always went (pane 1), not on to pane 3.
    let mut run = Run::new(Some(6));
    assert_eq!(run.presses(&five(), 2), [1, 2]);
    run.now += BURST + secs(1);
    assert_eq!(run.press(&five()), Some(1));

    // Ten seconds after the last press the walk still goes on, and a second more is a pause.
    let mut run = Run::new(Some(6));
    assert_eq!(run.presses(&five(), 2), [1, 2]);
    run.now += BURST - secs(1);
    assert_eq!(run.press(&five()), Some(3), "a press exactly {BURST:?} after the last is still the walk");
}

#[test]
fn the_pane_in_front_that_was_gone_to_and_is_answered_does_not_end_the_walk() {
    let mut run = Run::new(Some(6));
    assert_eq!(run.presses(&five(), 2), [1, 2]);
    // The person answered pane 2, which is in front: it no longer asks. The key goes on to pane 3, as it would have after an answer.
    let rest: Vec<(PaneId, Want)> = five().into_iter().filter(|(pane, _)| *pane != 2).collect();
    assert_eq!(run.press(&rest), Some(3));
    assert_eq!(run.presses(&rest, 3), [4, 5, 1], "and the walk goes round what is left");
}

#[test]
fn a_press_that_finds_nothing_asking_forgets_the_questions_that_were_gone_to() {
    let mut run = Run::new(Some(6));
    assert_eq!(run.presses(&five(), 2), [1, 2]);
    // Every question was answered: there is nothing to go to, and what asks afterwards is asking afresh, so the key goes where it always went.
    assert_eq!(run.press(&[]), None);
    assert!(run.walk.been.is_empty(), "{:?}", run.walk.been);
    assert_eq!(run.press(&five()), Some(1));
}
