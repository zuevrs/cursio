// Who `cursio answer`, `keys` and `send` say they are to the server, and how the server can tell the keys of an answer from keys that
// only look like one (the owner's `orch_power` A of 2026-10-24: an agent may not allow what a helper asks). `answer` sent no pane at all
// before, which the server takes for a person's hand; it sends the pane it runs in now, and the MCP server marks the commands it runs
// for an agent, so that an agent the server does not know for one is not a person by its pane alone. The server's side of it, with the
// test panes, is `server_answer_guard_tests.rs`; the whole way, from the MCP tool to a helper's screen, is `answer_guard_gui.sh`.
use super::*;

#[test]
fn a_command_that_the_mcp_server_runs_for_an_agent_is_an_agent_whatever_its_pane() {
    assert_eq!(sender_from(Some(3), Some(CALLER_IS_AGENT)), Some(UNNAMED_AGENT));
    assert_eq!(sender_from(None, Some(CALLER_IS_AGENT)), Some(UNNAMED_AGENT), "an MCP server that runs outside a pane is an agent's too");
    assert_eq!(sender_from(Some(3), None), Some(3), "a command that is run by hand keeps the pane it runs in");
    assert_eq!(sender_from(None, None), None, "and none outside a pane: a person at a shell, or a window");
}

#[test]
fn only_the_word_the_mcp_server_puts_in_marks_an_agent() {
    for other in ["", "person", "AGENT", "agent ", "1", "true", "human"] {
        assert_eq!(sender_from(Some(3), Some(other)), Some(3), "{other:?}");
        assert_eq!(sender_from(None, Some(other)), None, "{other:?}");
    }
    assert_eq!(CALLER_VARIABLE, "CURSIO_CALLER");
    assert_eq!(CALLER_IS_AGENT, "agent");
}

#[test]
fn the_unnamed_agent_is_a_number_that_no_pane_has() {
    // Pane numbers count up from 1 (the server's own, 1048576 and more for a tab's children); a claim of this one names nobody, and
    // the server takes a claim of a pane it does not have for an agent's, an old server too.
    assert_eq!(UNNAMED_AGENT, u32::MAX);
}

/// The menu on a screen, as `cursio answer` reads it.
fn menu_of(screen: &str) -> menu::Menu {
    menu::find(screen).expect("a menu")
}

/// What `answer` presses for `option` (counted from 1) of the menu on `screen`.
fn pressed_for(screen: &str, option: &str) -> Vec<String> {
    match answering(screen, Some(option), None) {
        Ok(Answering::Press { keys, .. }) => keys,
        other => panic!("{other:?}"),
    }
}

const ASK_WITH_A_CURSOR: &str = "\
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again
   3. No, and tell Claude what to do differently (esc)
";

/// A list that shows no cursor (its highlight is only a colour), so it is read as a list by the hint under it and is answered by numbers.
const ASK_WITH_NO_CURSOR: &str = "\
 Which one?
   1. Postgres
   2. SQLite
   3. Something else

 Enter to select
";

#[test]
fn the_keys_of_an_answer_are_the_option_they_choose_and_none_other() {
    for screen in [ASK_WITH_A_CURSOR, ASK_WITH_NO_CURSOR] {
        let menu = menu_of(screen);
        for option in 1..=3 {
            let keys = pressed_for(screen, &option.to_string());
            assert_eq!(chosen_by(&menu, &keys), Some(option - 1), "option {option} of {screen}: {keys:?}");
        }
    }
    let with = menu_of(ASK_WITH_A_CURSOR);
    // Down twice and Enter is the third; one press more, or one less, is the fourth that is not there, or the second.
    assert_eq!(chosen_by(&with, &["down".into(), "down".into(), "enter".into()]), Some(2));
    assert_eq!(chosen_by(&with, &["down".into(), "enter".into()]), Some(1));
    assert_eq!(chosen_by(&with, &["enter".into()]), Some(0));
    for keys in [
        vec![],
        vec!["down", "down", "down", "enter"],
        vec!["enter", "enter"],
        vec!["down", "down"],
        vec!["y"],
        vec!["esc"],
        vec!["up", "enter"],
        vec!["down", "down", "enter", "enter"],
    ] {
        let keys: Vec<String> = keys.into_iter().map(String::from).collect();
        assert_eq!(chosen_by(&with, &keys), None, "{keys:?}");
    }
    // A list with no cursor is answered by the number of the option: the number alone, not the number and something after it.
    let bare = menu_of(ASK_WITH_NO_CURSOR);
    assert_eq!(chosen_by(&bare, &["2".into()]), Some(1));
    assert_eq!(chosen_by(&bare, &["2".into(), "enter".into()]), None);
    assert_eq!(chosen_by(&bare, &["4".into()]), None);
}

#[test]
fn a_yes_or_no_is_answered_by_its_letter_and_enter() {
    let menu = menu_of("The file exists.\n\nOverwrite it? (y/n)\n");
    assert_eq!(menu.kind, menu::Kind::YesNo);
    assert_eq!(chosen_by(&menu, &["y".into(), "enter".into()]), Some(0));
    assert_eq!(chosen_by(&menu, &["n".into(), "enter".into()]), Some(1));
    assert_eq!(chosen_by(&menu, &["y".into()]), None, "the letter alone is not what `answer` presses");
    assert_eq!(chosen_by(&menu, &["enter".into()]), None);
}

#[test]
fn a_menu_that_has_no_keys_for_an_option_makes_no_answer_of_empty_keys() {
    // Boxes to tick with no cursor to start from: `menu::answer` gives no keys, and no keys must not be taken for the answer.
    let boxes = menu::Menu {
        kind: menu::Kind::Boxes,
        question: Some("Which?".into()),
        options: vec!["A".into(), "B".into(), "send".into()],
        cursor: None,
        more: false,
    };
    assert_eq!(chosen_by(&boxes, &[]), None);
    assert_eq!(chosen_by(&boxes, &["enter".into()]), Some(2), "the last row sends what is ticked, and Enter is its answer");
    let row = menu::Menu {
        kind: menu::Kind::Row,
        question: Some("Which?".into()),
        options: vec!["Yes".into(), "No".into()],
        cursor: None,
        more: false,
    };
    assert_eq!(chosen_by(&row, &[]), None);
}
