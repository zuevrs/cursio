//! Joining a session that runs (`build273_one_server_many_screens`): what asking a door comes to, from literals. No agent is asked and no variable of whoever runs the
//! tests is read: the card says which door each agent has, and each answer is a function of what it is handed.

use super::join::{Asked, Served, attach_answer, held_answer, is_address, remembered, server_answer};
use super::*;
use crate::vendors::join::{Door, Holder};

const CHAT: &str = "5a1b0c9e-1111-4222-8333-444455556666";
const OTHER: &str = "9c8d7e6f-aaaa-4bbb-8ccc-dddd00001111";
const OPEN: &[&str] = &["attach", "{address}", "--session", "{id}"];
const SECRET: &str = "OPENCODE_SERVER_PASSWORD";

fn served(address: &str, password: bool) -> Served {
    Served { address: address.to_string(), password }
}

fn pair(name: &str, chat: &str) -> (String, String) {
    (name.to_string(), chat.to_string())
}

#[test]
fn an_address_is_a_scheme_a_host_and_a_port_and_never_a_way_to_add_a_word_to_a_line() {
    for good in ["http://127.0.0.1:4096", "http://localhost:4096/", "https://my-box.local:443", "http://[::1]:4096"] {
        assert!(is_address(good), "{good}");
    }
    for bad in [
        "",
        "127.0.0.1:4096",
        "ftp://host:1",
        "http://",
        "http:///",
        "http://host:1 --dir /",
        "http://host:1;ls",
        "http://host:1\nls",
        "http://a b",
        "http://$(x):1",
        "http://host:1?x=1",
        "http://host:1'",
    ] {
        assert!(!is_address(bad), "{bad:?}");
    }
    assert!(!is_address(&format!("http://{}", "a".repeat(300))), "an address is not as long as a page");
}

#[test]
fn a_server_whose_address_was_not_kept_is_not_joined() {
    let given = |_: &str| true;
    assert_eq!(server_answer(Product::OpenCode, CHAT, OPEN, Some(SECRET), None, given), Asked::NoAddress);
    // An address that is not one is the same as none: it is never typed.
    assert_eq!(server_answer(Product::OpenCode, CHAT, OPEN, Some(SECRET), Some(&served("http://host:1 --dir /", false)), given), Asked::NoAddress);
    assert_eq!(remembered(Product::OpenCode, CHAT), None, "nothing keeps the address of a server yet: a press on one says so");
}

#[test]
fn a_server_that_asks_for_a_password_is_joined_only_where_the_person_gave_it() {
    let at = served("http://127.0.0.1:4096", true);
    let asked_for = std::cell::RefCell::new(Vec::new());
    let not_given = |name: &str| {
        asked_for.borrow_mut().push(name.to_string());
        false
    };
    assert_eq!(server_answer(Product::OpenCode, CHAT, OPEN, Some(SECRET), Some(&at), not_given), Asked::Token(SECRET));
    assert_eq!(*asked_for.borrow(), [SECRET], "only whether the variable is there is asked: its value is never read");
    let given = |name: &str| name == SECRET;
    assert_eq!(
        server_answer(Product::OpenCode, CHAT, OPEN, Some(SECRET), Some(&at), given),
        Asked::Screen(format!("opencode attach http://127.0.0.1:4096 --session {CHAT}")),
        "with the password given, the screen is the agent's own, with the address and the session"
    );
}

#[test]
fn a_server_that_asks_for_no_password_needs_none_and_nothing_says_a_token() {
    let open = served("http://127.0.0.1:4096", false);
    let none_given = |_: &str| false;
    let line = format!("opencode attach http://127.0.0.1:4096 --session {CHAT}");
    assert_eq!(server_answer(Product::OpenCode, CHAT, OPEN, Some(SECRET), Some(&open), none_given), Asked::Screen(line.clone()));
    // A card that names no variable has nothing to ask for, whatever the server wants.
    assert_eq!(server_answer(Product::OpenCode, CHAT, OPEN, None, Some(&served("http://127.0.0.1:4096", true)), none_given), Asked::Screen(line));
}

#[test]
fn what_is_typed_for_a_server_is_the_agents_own_screen_and_an_id_that_is_not_one_is_not_typed() {
    let at = served("https://my-box.local:443/", false);
    let given = |_: &str| true;
    let Asked::Screen(line) = server_answer(Product::OpenCode, "ses_01HZ", OPEN, None, Some(&at), given) else { panic!("a screen is the answer") };
    assert_eq!(line, "opencode attach https://my-box.local:443/ --session ses_01HZ");
    for id in ["", "-x", "a b", "a;b", "a\nb"] {
        assert!(matches!(server_answer(Product::OpenCode, id, OPEN, None, Some(&at), given), Asked::Unsaid(_)), "{id:?} is not typed after --session");
    }
}

#[test]
fn a_persistent_session_of_cursor_agent_is_attached_by_its_name_and_not_by_the_id_of_its_chat() {
    let list = vec![pair("cursor-agent-aaa", OTHER), pair("cursor-agent-bbb", CHAT)];
    assert_eq!(attach_answer(list, CHAT, "cursor-agent"), Asked::Screen("cursor-agent persist attach cursor-agent-bbb".to_string()));
}

#[test]
fn a_chat_that_no_session_runs_any_more_is_one_that_ended() {
    assert_eq!(attach_answer(vec![pair("cursor-agent-aaa", OTHER)], CHAT, "cursor-agent"), Asked::Ended);
    assert_eq!(attach_answer(Vec::new(), CHAT, "cursor-agent"), Asked::Ended, "no session at all");
    // A session that no chat has begun in has an empty id, which is no chat's: it is never the one that an empty id names.
    assert_eq!(attach_answer(vec![pair("cursor-agent-aaa", "")], "", "cursor-agent"), Asked::Ended);
}

#[test]
fn a_name_that_cannot_be_typed_is_not_typed() {
    let long = "n".repeat(81);
    for name in ["", "-x", "a b", "a;b", "a\tb", long.as_str()] {
        assert!(matches!(attach_answer(vec![pair(name, CHAT)], CHAT, "cursor-agent"), Asked::Unsaid(_)), "{name:?}");
    }
}

#[test]
fn a_thread_that_the_shared_server_holds_is_rejoined_by_the_agents_own_screen() {
    let want = Product::Codex.resume(CHAT).expect("codex goes back to a session by its id");
    assert!(want.starts_with("codex resume "), "{want}");
    assert_eq!(held_answer(Product::Codex, CHAT, Ok(true)), Asked::Screen(want));
}

#[test]
fn a_thread_that_the_server_does_not_hold_ended_and_a_screen_for_it_would_begin_a_program_of_its_own() {
    assert_eq!(held_answer(Product::Codex, CHAT, Ok(false)), Asked::Ended);
}

#[test]
fn a_shared_server_that_is_not_there_is_told_from_one_that_could_not_be_asked() {
    let none = format!("no control socket of the shared Codex server at /tmp/x or /tmp/y: {}", crate::codex_bridge::NONE_RUNNING);
    assert_eq!(held_answer(Product::Codex, CHAT, Err(none)), Asked::NoServer);
    // Mended to the new fact: Windows goes to the socket of the shared server as a Unix does, so there is no answer of its own for it (it was `NotHere`, from words that said a Windows has none).
    assert_eq!(held_answer(Product::Codex, CHAT, Err("the proxy has no input or output".to_string())), Asked::Unsaid("the proxy has no input or output".to_string()));
    // What the system wrote is one line, and not longer than a line is.
    let Asked::Unsaid(long) = held_answer(Product::Codex, CHAT, Err(format!("one\ntwo\n{}", "word ".repeat(80)))) else { panic!("unsaid") };
    assert!(!long.contains('\n') && long.chars().count() <= 90, "{long:?}");
    assert!(matches!(held_answer(Product::Codex, "-x", Ok(true)), Asked::Unsaid(_)), "an id that is not one is not typed");
}

#[test]
fn each_agent_card_says_which_door_it_has_and_only_two_of_them_hold_a_session_apart_from_the_screens() {
    let door = |product: Product| product.spec().join;
    assert_eq!(door(Product::Cursor), Door::Held(Holder::Tmux));
    assert_eq!(door(Product::Codex), Door::Held(Holder::SharedServer));
    assert!(matches!(door(Product::OpenCode), Door::Server { password: Some(SECRET), .. }), "OpenCode has a server, which can ask for a password");
    for product in [Product::Claude, Product::Omp, Product::Pi, Product::Dsh, Product::Gemini] {
        let Door::Nothing { why } = door(product) else { panic!("{product:?} has no second screen that is opened") };
        assert!(!why.trim().is_empty() && !why.contains('\n'), "{product:?} says why in a clause: {why:?}");
    }
}

#[test]
fn a_door_that_is_a_server_has_the_words_that_the_answer_fills_in_and_no_others() {
    let Door::Server { attach, .. } = Product::OpenCode.spec().join else { panic!("OpenCode has a server") };
    assert_eq!(attach, OPEN, "the card's words are the ones the tests ask with");
    assert_eq!(attach.iter().filter(|word| word.starts_with('{')).count(), 2, "an address and an id");
    assert!(attach.iter().all(|word| !word.contains("password") && !word.contains("token")), "no word of a line names a secret");
}
