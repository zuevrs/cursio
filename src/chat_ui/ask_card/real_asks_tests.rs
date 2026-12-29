//! What the card makes of the three real asks of 2026-12-08 (the frames are in `src/acp/tests/real_asks/`, and `acp::tests::real_asks` replays them through the engine): every option that the agent offered
//! is on the card, in its own words and order, and each button sends the option of the agent that does what the button says. The three options of Gemini CLI and of Droid are the two buttons and the quiet
//! `Always allow`, whose tip is the agent's own sentence (Droid's says what it will do: `Allow & auto-run medium risk commands`). The four of Grok, two of which say no, cannot be told as buttons, so
//! they are a list of four rows and none is left out. The words of the card's own buttons are not read here.

use super::{Foot, plan_of, spec_of};
use crate::chat::{self, Ask, AskKind};

const GEMINI: &str = include_str!("../../../core/src/acp/tests/real_asks/gemini-0.72.1-shell.json");
const GROK: &str = include_str!("../../../core/src/acp/tests/real_asks/grok-1.0.106-bash.json");
const DROID: &str = include_str!("../../../core/src/acp/tests/real_asks/droid-1.25.0-normal.json");

/// The ask that a real agent's request makes, as the Thread tells it: the options in the agent's words and order, each with the protocol's kind of it.
fn ask_of(recording: &str) -> Ask {
    let file: serde_json::Value = serde_json::from_str(recording).expect("a recording");
    let request = file["frames"].as_array().expect("its frames").iter().map(|line| &line["frame"]).find(|frame| frame["method"] == "session/request_permission").expect("the ask");
    let options = request["params"]["options"].as_array().expect("its options");
    let words = |key: &str| -> Vec<String> { options.iter().map(|option| option[key].as_str().expect("a word").to_string()).collect() };
    Ask {
        id: 1,
        what: AskKind::Permission,
        title: request["params"]["toolCall"]["title"].as_str().unwrap_or("a command").to_string(),
        details: Vec::new(),
        offers: words("name"),
        shape: chat::Shape { ways: words("kind"), ..chat::Shape::default() },
        answer: None,
    }
}

#[test]
fn the_real_ask_of_gemini_cli_is_its_two_buttons_and_its_own_always_in_its_own_words() {
    let ask = ask_of(GEMINI);
    let spec = spec_of(&ask, "execute", None, None);
    // The offers are `Allow for this session`, `Allow` and `Reject`, in that order: the buttons send the second and the third, the quiet one the first.
    let Foot::Permit { allow, reject, always } = &spec.foot else { panic!("a permission with its buttons: {:?}", spec.foot) };
    assert_eq!((allow.offer, reject.as_ref().map(|verb| verb.offer)), (1, Some(2)));
    let always = always.as_ref().expect("the agent's own always");
    assert_eq!((always.offer, always.scope.as_str()), (Some(0), "Allow for this session"));
    assert!(!spec.permission_list);
}

#[test]
fn the_real_ask_of_droid_is_its_two_buttons_and_an_always_that_says_what_it_will_do_in_the_agents_words() {
    let ask = ask_of(DROID);
    let spec = spec_of(&ask, "execute", None, None);
    // The offers are `Allow`, `Allow & auto-run medium risk commands` and `No, cancel`: the consequence of the second is not worded again by the card, it is the tip as the agent said it.
    let Foot::Permit { allow, reject, always } = &spec.foot else { panic!("a permission with its buttons: {:?}", spec.foot) };
    assert_eq!((allow.offer, reject.as_ref().map(|verb| verb.offer)), (0, Some(2)));
    let always = always.as_ref().expect("the agent's own always");
    assert_eq!((always.offer, always.scope.as_str()), (Some(1), "Allow & auto-run medium risk commands"));
    assert!(!spec.permission_list);
}

#[test]
fn the_real_ask_of_grok_is_a_list_of_its_four_rows_in_its_words_and_order_with_the_second_no_a_row_of_its_own() {
    let ask = ask_of(GROK);
    // Of the four, the one that says no for good is none of the three buttons (`Run`, `Always`, `Skip`), so the card is the list that leaves nothing of the agent's out.
    let plan = plan_of(&ask.offers, &ask.shape.ways);
    assert_eq!((plan.allow, plan.always, plan.reject, plan.strays), (Some(1), Some(0), Some(2), true));
    let spec = spec_of(&ask, "execute", None, None);
    assert!(spec.permission_list);
    assert_eq!(spec.foot, Foot::Pick);
    let rows: Vec<(&str, usize)> = spec.rows.iter().map(|row| (row.label.as_str(), row.offer)).collect();
    assert_eq!(
        rows,
        [
            ("Yes, and don't ask again for bash commands", 0),
            ("Yes, proceed", 1),
            ("No, and tell Grok what to do differently", 2),
            ("No, and don't ask again for this command", 3),
        ]
    );
}
