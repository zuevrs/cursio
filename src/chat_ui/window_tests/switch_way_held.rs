//! The sentence that says where omp's Plan mode is names the way that the window has to the agent's own screen (`build133` t5): the head's button where the
//! head draws it, the key of the switch where the person hid the button (the calm set hides it), the palette's line where the key is gone as well. The window
//! tells its Thread which (`set_screen_way_source`); a Thread that was not told names the button, as it always did (`omp_plan_held.rs`). No agent runs: what
//! is read is the quiet note.

use super::*;
use crate::chat_offer::ScreenWay;

/// The Thread of omp over rpc, as its bridge tells it (a model, and no mode), told by the window how to name the way to omp's own screen; none says
/// nothing, as a Thread that no window has told. Returns the quiet notes after `/plan` was typed and sent.
fn notes_after_plan(cx: &mut TestAppContext, way: Option<ScreenWay>) -> Vec<String> {
    let mut events = vec![
        Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) },
        Event::Settings {
            items: vec![slash_setting("model", "Model", "model", "anthropic/claude-sonnet-4-5", &[("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5")])],
        },
    ];
    events.extend(one_turn());
    let (_guard, handle, terminal, view) = slash_window(cx, events);
    if let Some(way) = way {
        view.update(cx, |view, _| view.set_screen_way_source(std::rc::Rc::new(move |_| way)));
    }
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/plan add a retry", window, cx)).unwrap();
    assert!(said_so().is_empty(), "nothing is said to omp: {:?}", said_so());
    cx.update(|cx| quiet_notes(&terminal, cx))
}

#[gpui_kit::test]
fn a_thread_that_no_window_has_told_names_the_button(cx: &mut TestAppContext) {
    assert_eq!(notes_after_plan(cx, None), ["omp's Plan mode is in its own screen: Show Terminal opens it."]);
}

#[gpui_kit::test]
fn where_the_head_draws_the_button_the_sentence_names_it(cx: &mut TestAppContext) {
    assert_eq!(notes_after_plan(cx, Some(ScreenWay::Button)), ["omp's Plan mode is in its own screen: Show Terminal opens it."]);
}

#[gpui_kit::test]
fn where_the_person_hid_the_button_the_sentence_names_the_key(cx: &mut TestAppContext) {
    assert_eq!(notes_after_plan(cx, Some(ScreenWay::Key("\u{2303}\u{2318}T"))), ["omp's Plan mode is in its own screen: \u{2303}\u{2318}T opens it."]);
}

#[gpui_kit::test]
fn where_the_key_is_gone_as_well_the_sentence_names_the_palettes_line(cx: &mut TestAppContext) {
    assert_eq!(notes_after_plan(cx, Some(ScreenWay::Palette)), ["omp's Plan mode is in its own screen: Switch omp to Terminal, in the palette, opens it."]);
}
