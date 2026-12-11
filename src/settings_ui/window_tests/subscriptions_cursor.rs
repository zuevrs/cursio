//! The card of the unified Cursor Agent on the Subscriptions page. Its program has a command that prints the plan's usage limit, and writes the plan into no file, so where that program is on the computer and has not
//! been asked the page has a card with the sign that asks it (in the place of the line that only names its screen's command), and what it says when it is asked is on the card at once, with a block for each window, as the
//! card of any agent has. The windows are GPUI's test platform: no program is started (the answer is the test's own, `limits::answer_cursor_in_test`), and "on the computer" is what the test says
//! (`limits::cursor_present_in_test`, which also says that the program is the unified one).

use super::*;
use crate::limits::{self, Limits, Window};
use crate::vendors::VendorId;

/// What Cursor Agent says when it is asked: the 5 hours and the week.
fn said_when_asked() -> Limits {
    let now = limits::now();
    Limits {
        five_hour: Some(Window { used: 42.0, resets_at: now + 3 * 3600 }),
        week: Some(Window { used: 61.0, resets_at: now + 4 * 86_400 }),
        month: None,
        seen_at: now,
        plan: None,
    }
}

fn names_of(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().filter(|key| key.starts_with("card-subscriptions")).collect()
}

#[gpui_kit::test]
fn a_unified_cursor_agent_that_is_here_and_has_not_been_asked_has_a_card_with_the_sign_and_not_the_line_that_names_its_screen(cx: &mut TestAppContext) {
    let _own = crate::testkit::limits::own_usage::present_in_test(&[VendorId::Cursor]);
    {
        // The program that is here and cannot be asked (the older one, or one not known yet) is named in the one line of the agents that say it on their own screens (the calm Accounts page has no card for
        // each of them), and has nothing to press.
        let (_guard, handle, _view) = settings_window(cx, Page::Subscriptions, &Config::default());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("settings-row-other-agents"), "the line that names the agents that say it on their own screens: {:?}", names_of(&boxes));
        assert!(!boxes.has("card-subscriptions-cursor-agent") && !boxes.has("card-subscriptions-cursor-agent-refresh"), "and no card and no sign: {:?}", names_of(&boxes));
    }
    let _here = crate::testkit::limits::cursor_present_in_test();
    let (_guard, handle, view) = settings_window(cx, Page::Subscriptions, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("card-subscriptions-cursor-agent"), "the unified program is here and has said nothing: its card is on the page: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-cursor-agent-refresh"), "with the sign that asks it: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-cursor-agent-unasked"), "and the line that says what the sign does: {:?}", names_of(&boxes));
    assert!(!boxes.has("settings-row-other-agents"), "the line of the agents that say it on their own screens does not name it beside its card: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-cursor-agent-0"), "nothing was said, so no block of a window: {:?}", names_of(&boxes));
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Subscriptions));
    assert_eq!(rows.iter().filter(|row| row.0 == "Cursor Agent").count(), 1, "one card, found once by the search: {rows:?}");
}

#[gpui_kit::test]
fn a_press_of_the_sign_of_cursor_agent_puts_what_it_said_on_its_card_at_once_and_what_went_wrong_is_said_in_its_head(cx: &mut TestAppContext) {
    let _here = crate::testkit::limits::cursor_present_in_test();
    let (_guard, handle, _view) = settings_window(cx, Page::Subscriptions, &Config::default());
    drawn(cx, handle);
    // Asked, Cursor Agent is not signed in: the head says so, and the card is still the one that has no numbers.
    {
        let _answering = crate::testkit::limits::answer_cursor_in_test(Err(crate::testkit::limits::CursorFailure::SignIn));
        click(cx, handle, "card-subscriptions-cursor-agent-refresh");
        let boxes = drawn(cx, handle);
        assert!(matches!(limits::ask_state_for("Cursor Agent"), limits::Ask::Failed(why) if !why.is_empty()), "what went wrong is kept for the head");
        assert!(boxes.has("card-subscriptions-cursor-agent-head-note"), "the head says why: {:?}", names_of(&boxes));
        assert!(boxes.has("card-subscriptions-cursor-agent-unasked") && !boxes.has("card-subscriptions-cursor-agent-0"), "and nothing was said: {:?}", names_of(&boxes));
        assert_eq!(limits::ask_state_for("Antigravity"), limits::Ask::Idle, "Antigravity's own question is not the one that went wrong");
    }
    // Asked again, it says the 5 hours and the week: a block for each, and no line that asks to be pressed.
    let _answering = crate::testkit::limits::answer_cursor_in_test(Ok(said_when_asked()));
    click(cx, handle, "card-subscriptions-cursor-agent-refresh");
    let boxes = drawn(cx, handle);
    assert_eq!(limits::ask_state_for("Cursor Agent"), limits::Ask::Idle, "and the sign is as it was");
    assert!(boxes.has("card-subscriptions-cursor-agent-0") && boxes.has("card-subscriptions-cursor-agent-1"), "the 5 hours and the week, a block each: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-cursor-agent-2"), "no third window was said: {:?}", names_of(&boxes));
    assert!(!boxes.has("card-subscriptions-cursor-agent-unasked"), "the line that asks to be pressed is gone: {:?}", names_of(&boxes));
    assert!(boxes.has("card-subscriptions-cursor-agent-refresh"), "the sign stays, to ask again: {:?}", names_of(&boxes));
}
