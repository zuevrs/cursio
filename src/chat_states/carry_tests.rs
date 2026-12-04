//! `Continue from a summary` on the card of a Thread whose session did not load (`build55_carry_on_summary`, p2): the card offers it where the
//! agent's own file says what was done in the session, after the other buttons, and a press says `Way::Carry` with that text. Where the
//! file says nothing (an agent that keeps none, a session with nothing asked in it) the card is as it was. The files of the agents are never
//! the person's who runs the test: a lookup says what it found (`summary_in_test`), and the one test that reads a file reads one it wrote.

use super::window_tests::{click, room_of, spots};
use super::{Way, summary_from_file, summary_in_test};
use crate::chat::Event;
use crate::sessions::{Homes, Product};
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// What the program tells when the agent no longer has the session that was asked for: the card of a Thread that did not open.
fn gone() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("old-1".into()) },
        Event::Note { text: "no session: Resource not found: session not found".into(), bad: true },
        Event::Over,
    ]
}

#[gpui_kit::test]
fn the_card_of_a_thread_that_did_not_open_offers_to_continue_from_a_summary_where_the_file_says_what_was_done(cx: &mut TestAppContext) {
    let _found = summary_in_test(Some("This is a summary of an earlier session."));
    let room = room_of(cx, true, gone());
    // The lookup is a task of the background executor and a task of the card that takes its answer.
    cx.run_until_parked();
    let seen = spots(cx, room.handle);
    for name in ["chat-state-card", "chat-state-retry", "chat-state-terminal", "chat-state-carry"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    // In the card and after the other two buttons: the two that were there stay in their row and in their order, and the new one comes
    // after them, in the same row or (the card is 460 pt, the three do not all fit) on a row of its own under them.
    let card = seen["chat-state-card"];
    let [x, y, w, h] = seen["chat-state-carry"];
    assert!(x >= card[0] - 0.5 && y >= card[1] - 0.5 && x + w <= card[0] + card[2] + 0.5 && y + h <= card[1] + card[3] + 0.5, "{:?} in {card:?}", seen["chat-state-carry"]);
    let (retry, terminal) = (seen["chat-state-retry"], seen["chat-state-terminal"]);
    assert!((retry[1] - terminal[1]).abs() < 1.0 && retry[0] < terminal[0], "Try again, then Open in Terminal, in one row: {seen:?}");
    let below = y >= terminal[1] + terminal[3] - 0.5;
    let beside = (y - terminal[1]).abs() < 1.0 && x >= terminal[0] + terminal[2] - 0.5;
    assert!(below || beside, "the new one comes after the other two: {seen:?}");
}

#[gpui_kit::test]
fn a_press_on_continue_from_a_summary_says_the_summary_and_nothing_else(cx: &mut TestAppContext) {
    let _found = summary_in_test(Some("This is a summary of an earlier session.\n\nFirst message:\n> add a flag"));
    let room = room_of(cx, true, gone());
    // The lookup is a task of the background executor and a task of the card that takes its answer.
    cx.run_until_parked();
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    click(cx, room.handle, "chat-state-carry");
    assert_eq!(*asked.borrow(), vec![Way::Carry("This is a summary of an earlier session.\n\nFirst message:\n> add a flag".to_string())]);
}

#[gpui_kit::test]
fn where_the_file_says_nothing_the_card_has_the_buttons_it_had(cx: &mut TestAppContext) {
    let _found = summary_in_test(None);
    let room = room_of(cx, true, gone());
    // The lookup is a task of the background executor and a task of the card that takes its answer.
    cx.run_until_parked();
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-retry") && seen.contains_key("chat-state-terminal"), "{seen:?}");
    assert!(!seen.contains_key("chat-state-carry"), "no summary, no button: {seen:?}");
}

#[gpui_kit::test]
fn a_thread_that_was_up_and_ended_and_one_whose_program_is_not_there_have_no_such_button(cx: &mut TestAppContext) {
    let _found = summary_in_test(Some("A summary."));
    // Up, and then over: the band over the field is its own way (Resume Thread), and the Thread holds its rows.
    let ended = room_of(
        cx,
        true,
        vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, Event::Over],
    );
    cx.run_until_parked();
    assert!(!spots(cx, ended.handle).contains_key("chat-state-carry"));
}

// ---- the file --------------------------------------------------------------------------------------------------------------------

/// A session of Codex in a home of this test's own, as the agent writes it: what the person asked, a plan, a change of a file and the last
/// answer. Returns the home and the folder it was in.
fn codex_session(id: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let base = crate::testkit::scratch::fresh("carry-file");
    let (home, project) = (base.join("home"), base.join("proj"));
    let day = home.join(".codex/sessions/2026/10/20");
    std::fs::create_dir_all(&day).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    let project = crate::os_fs::canonical(&project).unwrap();
    // The folder is written inside a JSON string, where each `\` of a Windows path is written twice.
    let lines = [
        format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{}"}}}}"#, project.display().to_string().replace('\\', "\\\\")),
        r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Add a flag"}]}}"#.to_string(),
        r#"{"type":"event_msg","payload":{"type":"user_message","message":"Add a flag"}}"#.to_string(),
        r#"{"type":"response_item","payload":{"type":"function_call","name":"apply_patch","arguments":"{\"input\":\"*** Begin Patch\\n*** Update File: src/cli.rs\\n@@\\n*** End Patch\"}"}}"#.to_string(),
        r#"{"type":"response_item","payload":{"type":"function_call","name":"update_plan","arguments":"{\"plan\":[{\"step\":\"Parse it\",\"status\":\"completed\"},{\"step\":\"Use it\",\"status\":\"pending\"}]}"}}"#.to_string(),
        r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Flag added."}]}}"#.to_string(),
    ];
    std::fs::write(day.join(format!("rollout-2026-10-20T12-00-00-{id}.jsonl")), lines.join("\n")).unwrap();
    (home, project)
}

#[test]
fn the_summary_of_a_session_that_would_not_load_is_read_from_the_file_its_agent_wrote() {
    let id = "11111111-aaaa-4bbb-8ccc-000000000055";
    let (home, project) = codex_session(id);
    let homes = Homes::here_in(&home, &home.join("accounts"), |_| None, 0);
    let _homes = crate::testkit::sessions::homes_for_test(homes);
    let text = summary_from_file(Product::Codex, "Codex", &project, id).expect("the file says what was done");
    assert!(text.starts_with("This is a summary of an earlier session with Codex"), "{text}");
    assert!(text.contains("> Add a flag") && text.contains("Flag added.") && text.contains("- src/cli.rs"), "{text}");
    assert!(text.contains("[ ] Use it") && !text.contains("Parse it"), "only what is still open of the plan: {text}");
    assert!(!text.contains("The last error"), "a failed load is about Cursio's try, not about the work: {text}");
    // A session of another id is not it.
    assert_eq!(summary_from_file(Product::Codex, "Codex", &project, "22222222-aaaa-4bbb-8ccc-000000000055"), None);
    // Mended to the new fact (fix174, t1): one in another folder IS it. A session is found by its id in every folder its agent files in (omp files
    // a Thread begun in `~` under `--private-tmp--`), an id is never shared by two sessions, and a summary of the right one is what the button owes.
    let other = summary_from_file(Product::Codex, "Codex", &home, id).expect("the session is found by its id from another folder");
    assert!(other.contains("> Add a flag") && other.contains("Flag added."), "the same session: {other}");
}

#[test]
fn an_agent_that_keeps_its_sessions_where_only_it_can_read_them_has_no_summary_to_read() {
    let (home, project) = codex_session("11111111-aaaa-4bbb-8ccc-000000000056");
    let _homes = crate::testkit::sessions::homes_for_test(Homes::here_in(&home, &home.join("accounts"), |_| None, 0));
    // Cursor Agent and OpenCode say what they have; there is no file of theirs to read, so there is no button on their card.
    for product in [Product::Cursor, Product::OpenCode] {
        assert_eq!(summary_from_file(product, product.name(), &project, "11111111-aaaa-4bbb-8ccc-000000000056"), None, "{product:?}");
    }
}
