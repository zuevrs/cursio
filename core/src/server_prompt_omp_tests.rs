//! What `Server::explain` says of a pane whose agent is omp, in each of the eight shapes that omp draws its box in (`vendors::draft_frame_omp_shapes_tests`: the screens that omp 19.4.9
//! really drew, four states of each). The box is found by what each shape draws (`draft_frame::prompt_row`), so the row of a prompt is the first row of the words, and a pane that is
//! at its empty box is idle: until the card read the shapes that was said of the shape omp 18.16.0 drew alone, and nothing for the default one, `band`.

use super::prompt::{screen_prompt_match, AT_REST};
use crate::control::{classify_wait_state, WaitState};
use crate::vendors::draft_frame_omp_shapes_tests::{COLUMNS, HINT, SHAPES, STATES, screens, typed_in};
use std::time::Duration;

/// A pane that has just printed: nothing is a prompt on the strength of its box yet.
const BUSY: Duration = Duration::from_millis(200);

fn said(screen: &str, quiet: Duration) -> Option<String> {
    screen_prompt_match(screen, screen, COLUMNS, quiet)
}

#[test]
fn the_box_of_omp_is_a_prompt_in_every_shape_and_every_state_once_the_pane_is_quiet() {
    for shape in &SHAPES {
        for (state, screen) in screens(shape.capture).iter().enumerate() {
            let says = said(screen, AT_REST).unwrap_or_default();
            let row = says.strip_prefix("prompt: ").unwrap_or_else(|| panic!("{} {}: {says:?}", shape.name, STATES[state]));
            // The row of the box that holds the first words (or the hint of an empty box), and never the status row that omp draws over or under it.
            let typed = typed_in(state);
            let first = typed.split(' ').next().unwrap_or_default();
            assert!(row.contains(if state == 0 { HINT } else { first }), "{} {}: {row:?}", shape.name, STATES[state]);
            assert!(!row.contains("glm-5.3-flash"), "{} {}: {row:?}", shape.name, STATES[state]);
        }
    }
}

#[test]
fn an_agent_of_omp_at_its_empty_box_is_idle_in_every_shape() {
    for shape in &SHAPES {
        let empty = &screens(shape.capture)[0];
        let says = said(empty, AT_REST);
        assert!(says.as_deref().is_some_and(|says| says.starts_with("prompt: ")), "{}: {says:?}", shape.name);
        assert_eq!(classify_wait_state(None, None, None, says.as_deref(), 30.0, 600.0), Some(WaitState::Idle), "{}", shape.name);
    }
}

#[test]
fn a_pane_of_omp_that_still_prints_is_not_at_its_prompt_in_any_shape() {
    for shape in &SHAPES {
        for (state, screen) in screens(shape.capture).iter().enumerate() {
            assert_eq!(said(screen, BUSY), None, "{} {}", shape.name, STATES[state]);
        }
    }
}
