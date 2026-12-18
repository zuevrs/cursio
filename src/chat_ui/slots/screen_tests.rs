//! Where the screen button stands in the bar and what is left out first where the room is short. The rules are those of the planner (`plan`, `one_row`, `stacked_forms`), here with the
//! screen button among the controls: it stands against the voice, after the wave and before the voice, is kept with them and before the ring, never goes missing (it is in the bar or
//! in the list behind the overflow), and the words give up its room and no more.

use super::super::{COLUMN, S4, field};
use super::*;

/// How wide the bar is in a pane that is `pane` wide (as the planner's other tests have it).
fn bar_in(pane: f32) -> f32 {
    (pane - 2.0 * S4).min(COLUMN) - 2.0 * field::SIDE_CONTROLS
}

/// The controls of a Thread that has a mode, with the wave, the screen button and the voice (the microphone beside Send, as with words written).
fn with_screen() -> Vec<Item> {
    [
        (Slot::Attach, HEIGHT),
        (Slot::Model, 200.0),
        (Slot::Mode, 100.0),
        (Slot::Ring, HEIGHT),
        (Slot::Voice, HEIGHT),
        (Slot::Wave, HEIGHT),
        (Slot::Screen, HEIGHT),
        (Slot::Send, HEIGHT),
    ]
    .into_iter()
    .map(|(slot, width)| Item { slot, width })
    .collect()
}

fn without_screen() -> Vec<Item> {
    with_screen().into_iter().filter(|item| item.slot != Slot::Screen).collect()
}

#[test]
fn the_screen_button_stands_after_the_wave_and_before_the_voice_wherever_they_stand() {
    for pane in (150..=900).step_by(10) {
        let shown = plan(bar_in(pane as f32), &with_screen()).shown();
        let places: Vec<usize> = [Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send].iter().filter_map(|slot| shown.iter().position(|each| each == slot)).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "the ring, the wave, the screen, the voice and the send, in that order, at {pane}: {shown:?}");
    }
}

#[test]
fn the_screen_button_is_kept_with_the_voice_and_the_wave_and_before_the_ring() {
    for pane in (150..=900).step_by(10) {
        let shown = plan(bar_in(pane as f32), &with_screen()).shown();
        let has = |slot: Slot| shown.contains(&slot);
        assert!(!has(Slot::Ring) || has(Slot::Screen), "a ring is not kept where the screen button is left out, at {pane}: {shown:?}");
        assert!(!has(Slot::Screen) || (has(Slot::Voice) && has(Slot::Wave)), "the screen button is not kept where the voice or the wave is left out, at {pane}: {shown:?}");
    }
}

#[test]
fn a_screen_button_that_is_left_out_of_the_bar_is_in_the_list_behind_the_overflow() {
    let mut left_out = 0;
    for pane in (100..=900).step_by(10) {
        let plan = plan(bar_in(pane as f32), &with_screen());
        let shown = plan.shown();
        if shown.contains(&Slot::Screen) {
            continue;
        }
        left_out += 1;
        assert!(plan.behind.contains(&Slot::Screen), "the screen button is not lost at {pane}: {plan:?}");
        assert!(shown.contains(&Slot::More), "and the overflow that lists it is in the bar at {pane}: {plan:?}");
    }
    assert!(left_out > 0, "a bar that is narrow enough leaves the screen button out");
}

#[test]
fn the_row_of_words_gives_up_the_room_of_the_screen_button_and_the_gap_before_it_and_no_more() {
    let (without, with) = (one_row(700.0, &without_screen(), None, None), one_row(700.0, &with_screen(), None, None));
    assert!((without.text - with.text - (GAP + HEIGHT)).abs() < 0.01, "the words have {} with the screen button and {} without it", with.text, without.text);
    assert_eq!(with.plan.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::Model, Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send]]);
}

#[test]
fn the_stacked_card_has_the_screen_button_in_its_row_where_every_control_stands_in_one() {
    let (plan, ..) = stacked_forms(bar_in(700.0), &with_screen(), None, None).expect("all of it fits in one row of 700 points");
    assert_eq!(plan.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::Model, Slot::Ring, Slot::Wave, Slot::Screen, Slot::Voice, Slot::Send]]);
}
