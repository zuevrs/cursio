//! What the roster of a Thread says of the starts that are no pane yet (`Bar::with_waiting`): a Manager whose work waits for a Computer has a card to show it even with no pane started,
//! the head counts the starts that wait beside the panes and never changes what it said of the panes, and a start that is held for the person is a row but is not counted as waiting.
//! Plain words, no window.

use super::*;
use crate::rail::Look;

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None }
}

fn waiting(id: &str, waits: bool) -> Waiting {
    Waiting { id: id.into(), name: "builder".into(), word: "w".into(), says: Some("devbox: full".into()), waits }
}

#[test]
fn a_manager_with_a_start_that_waits_and_no_pane_has_a_card_and_a_head_that_counts_the_start() {
    let bar = Bar::new(Vec::new(), None).with_waiting(vec![waiting("dsp-1", true)]);
    assert!(!bar.is_empty(), "the start that waits is something to show over the field");
    assert_eq!(bar.waits(), 1);
    assert_eq!(bar.head(), waits_words(1));
    // With none it is as empty as it was.
    assert!(Bar::new(Vec::new(), None).is_empty());
}

#[test]
fn the_head_adds_the_starts_that_wait_after_what_it_says_of_the_panes_and_changes_none_of_that() {
    let kids = vec![kin(4, "builder", Look::Working), kin(5, "scout", Look::Done)];
    let before = Bar::new(kids.clone(), None).head();
    let after = Bar::new(kids, None).with_waiting(vec![waiting("dsp-1", true), waiting("dsp-2", true)]).head();
    assert_eq!(after, format!("{before} \u{b7} {}", waits_words(2)));
    // Every pane has ended: what the head says of how they ended is what it said, with the starts that wait after it.
    let ended = vec![kin(4, "builder", Look::Done), kin(5, "scout", Look::Done)];
    let said = Bar::new(ended.clone(), None).head();
    assert_eq!(Bar::new(ended, None).with_waiting(vec![waiting("dsp-1", true)]).head(), format!("{said} \u{b7} {}", waits_words(1)));
}

#[test]
fn a_start_that_is_held_for_the_person_is_a_row_and_is_not_counted_as_waiting() {
    let bar = Bar::new(Vec::new(), None).with_waiting(vec![waiting("dsp-1", false)]);
    assert!(!bar.is_empty(), "it is a row the person looks at");
    assert_eq!(bar.waits(), 0);
    assert_eq!(bar.head(), "", "with no pane and no start that waits, the head has nothing to count");
}

#[test]
fn a_refusal_stays_the_head_of_a_card_with_no_pane_and_the_rows_come_under_it() {
    let bar = Bar::new(Vec::new(), Some("refused: too many workers".into())).with_waiting(vec![waiting("dsp-1", true)]);
    assert_eq!(bar.head(), "refused: too many workers");
    assert_eq!(bar.waiting.len(), 1);
}
