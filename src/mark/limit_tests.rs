//! The mark of a failure that is a limit (`fix186` t1, b767; the grill's F6 and his answer A544a to its Q2). A limit of an agent's plan ends by itself or
//! another agent goes on with it, so its mark is the amber of waiting and not the red of a failure: `Status::Limit`. It is as pressing as a failure, it is
//! a failure to the grid of notifications, and it is said only of a failure.

use super::*;
use crate::rail::Look;
use crate::theme::{Appearance, Theme, schemes};

#[test]
fn only_a_failure_that_is_a_limit_is_the_amber_mark_and_every_other_look_is_what_it_was() {
    assert_eq!(Status::of_stop(Look::Error, true, true), Some(Status::Limit));
    // A failure that was seen has no dot of its own to give: the mark of `of` is what it is for a failure either way.
    assert_eq!(Status::of_stop(Look::Error, false, true), Some(Status::Limit));
    assert_eq!(Status::of_stop(Look::Error, true, false), Some(Status::Failed));
    // A limit is said of a failure and of nothing else.
    for look in [Look::Working, Look::Waiting, Look::Done, Look::Idle] {
        for unseen in [true, false] {
            assert_eq!(Status::of_stop(look, unseen, true), Status::of(look, unseen), "{look:?} / {unseen}");
        }
    }
}

#[test]
fn a_limit_is_as_pressing_as_a_failure_and_less_than_one_that_asks_and_a_broken_pane_beats_it_in_a_tab() {
    assert!(Status::Needs < Status::Failed && Status::Failed < Status::Limit && Status::Limit < Status::Unseen && Status::Unseen < Status::Working);
    assert_eq!(Status::most_pressing([Some(Status::Limit), Some(Status::Unseen), Some(Status::Working)]), Some(Status::Limit));
    assert_eq!(Status::most_pressing([Some(Status::Limit), Some(Status::Failed)]), Some(Status::Failed), "what is broken is told before what waits");
    assert_eq!(Status::most_pressing([Some(Status::Limit), Some(Status::Needs)]), Some(Status::Needs));
}

#[test]
fn the_dot_and_the_ring_of_a_limit_are_the_amber_of_waiting_and_its_words_are_warn_and_never_the_red_of_a_failure() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let name = scheme.name;
        assert_eq!(Status::Limit.colour(theme), theme.waiting, "{name}: the dot and the ring");
        assert_eq!(Status::Limit.word_colour(theme), theme.warn, "{name}: the words");
        assert_ne!(Status::Limit.colour(theme), theme.danger, "{name}");
        assert_ne!(Status::Limit.word_colour(theme), theme.danger, "{name}");
    }
    let light = Theme::new(Appearance::Light);
    assert_ne!(Status::Limit.colour(light), Status::Failed.colour(light));
}

#[test]
fn a_limit_is_an_error_to_the_grid_of_notifications_so_a_person_who_turned_the_error_marks_off_has_none_for_a_limit_either() {
    use crate::config::grid::State;
    assert_eq!(crate::notify::marks::state_of(Status::Limit), State::Error);
    assert_eq!(crate::notify::marks::state_of(Status::Failed), State::Error);
}
