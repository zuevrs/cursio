//! The row of a helper whose Thread has not come up, in the family card over the field (`Event::Starting`, `Bar::event_of`): the state word `Starting` in place of the `Idle` or `Started`
//! that told a person nothing of a slow start, and under the name what the start waits for where the Thread says it. A helper that is not starting is as it was. No agent runs: the window
//! is told the bar by hand, as the workspace tells it at every drawing (what the workspace tells is `workspace/family_starting_tests.rs`'s).

use super::*;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

const GETTING_READY: &str = "Getting omp ready (first time only)\u{2026}";

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None }
}

/// The window, with the pane 900 points wide and told this bar, drawn until what is laid out has settled: what the bar says in words, and the boxes of what is named.
fn drawn(cx: &mut TestAppContext, bar: Bar) -> (Vec<String>, Boxes) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(700.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                window.render_frame(cx);
            }
            view.update(cx, |view, cx| {
                view.set_family_source(Rc::new(move |_| bar.clone()));
                cx.notify();
            });
            // The card is the one that the chip `Agents` of the row over the field opens.
            frames_with_card(window, cx, &view, "chat-foot-chip-agents")
        })
        .unwrap();
    let said = cx.update(|cx| view.read(cx).family_describe(cx));
    (said, boxes)
}

#[gpui_kit::test]
fn a_helper_that_is_starting_says_starting_and_one_that_is_not_says_what_it_did(cx: &mut TestAppContext) {
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle), kin(6, "scout", Look::Idle)], None).with_starting(vec![(4, None)]);
    let (said, boxes) = drawn(cx, bar);
    assert!(said.contains(&"family bar row: builder | Starting".to_string()), "{said:?}");
    assert!(said.contains(&"family bar row: scout | Idle".to_string()), "{said:?}");
    // Each row has its state word drawn, and a start that waits for nothing in particular has nothing under its name.
    for name in ["chat-family-word-4", "chat-family-word-6"] {
        assert!(boxes.contains_key(name), "{name} is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.contains_key("chat-family-says-4"), "nothing is made up for the line under a start: {:?}", boxes.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_start_that_waits_for_the_first_install_of_its_agent_says_so_under_the_name(cx: &mut TestAppContext) {
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle), kin(6, "scout", Look::Idle)], None).with_starting(vec![(4, Some(GETTING_READY.into()))]);
    let (said, boxes) = drawn(cx, bar);
    assert!(said.contains(&format!("family bar row: builder | Starting: {GETTING_READY}")), "{said:?}");
    let (word, says) = (boxes["chat-family-word-4"], *boxes.get("chat-family-says-4").unwrap_or_else(|| panic!("the line is drawn: {:?}", boxes.keys().collect::<Vec<_>>())));
    assert!(says.2 > 0.0 && says.3 > 0.0, "it has its room: {says:?}");
    assert!(says.0 + says.2 <= word.0 + 0.5, "it stands in the name's column, at the left of the state word and not under it: {says:?} {word:?}");
    assert!(!boxes.contains_key("chat-family-says-6"), "and the helper that is not starting has none: {:?}", boxes.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_helper_that_works_is_not_told_as_starting_though_its_thread_says_it_is(cx: &mut TestAppContext) {
    // A pane that works says what it does. The Thread may still be called starting by the window for the moment (a start that begins again after a sign-in), and the row does not
    // go back to a word that is a step behind what the pane says of itself.
    let mut working = kin(4, "builder", Look::Working);
    working.said = Some("Writing the settings page".into());
    let bar = Bar::new(vec![working], None).with_starting(vec![(4, None)]);
    let (said, _) = drawn(cx, bar);
    assert!(said.contains(&"family bar row: builder | Writing the settings page".to_string()), "{said:?}");
}
