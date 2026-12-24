//! The window's memory of the agents that asked to sign in (`sign_in_memory.rs`, his A1273): logic only, no real agent. A story is what the Threads of a window showed, in order; what
//! a plain new Thread takes after each step is read from the same functions the window asks (`as_asked`, `agent_for_new_thread`).

use super::agent_switch::{agent_for_new_thread, as_asked};
use super::sign_in_memory::{sight_of, Memory};
use crate::catalogue::{self, Kind as EntryKind, State as Standing};
use crate::chat;
use std::time::{Duration, Instant};

const GEMINI: &str = "Gemini CLI";

fn entry(id: &str) -> catalogue::Entry {
    catalogue::Entry {
        id: id.to_string(),
        name: id.to_string(),
        kind: EntryKind::Acp,
        command: vec![id.to_string()],
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: id.to_string(),
        own: false,
    }
}

/// A Thread of `who` with `events` told to it, in order.
fn thread(who: &str, events: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog { who: who.to_string(), ..Default::default() };
    for event in events {
        log.apply(event);
    }
    log
}

fn card(id: u64) -> chat::Event {
    chat::Event::Ask {
        id,
        what: chat::AskKind::Question,
        title: "Gemini CLI is not signed in".into(),
        details: Vec::new(),
        offers: vec!["Log in with Google".into()],
        shape: chat::Shape { sign_in: true, ..chat::Shape::default() },
    }
}

fn way_chosen(id: u64) -> chat::Event {
    chat::Event::Answered { id, label: Some("Log in with Google".into()), ok: true }
}

fn said() -> chat::Event {
    chat::Event::Said { text: "Hello".into(), fresh: true }
}

/// What the window's memory says, with no check having found anything.
fn asked(memory: &Memory) -> Vec<String> {
    memory.asked(|_, _| false)
}

/// What a plain new Thread takes: the agent used last is Gemini, nothing is named, and `states` is how a quick look found each agent.
fn takes(asked: &[String], states: &[(&str, Standing)], named: Option<&str>) -> Option<String> {
    let entries = [entry("gemini-cli"), entry("claude-code"), entry("codex")];
    let state_of = |one: &catalogue::Entry| {
        let seen = states.iter().find(|(id, _)| *id == one.id).map(|(_, state)| state.clone()).unwrap_or(Standing::NotFound);
        as_asked(one, seen, asked)
    };
    agent_for_new_thread(&entries, named, Some("gemini-cli"), None, &state_of).map(|chosen| chosen.id.clone())
}

const ALL_FOUND: [(&str, Standing); 3] = [("gemini-cli", Standing::Found), ("claude-code", Standing::Found), ("codex", Standing::Found)];

#[test]
fn a_thread_is_read_for_what_its_log_says_of_its_agents_sign_in() {
    assert!(sight_of(&thread("", vec![card(1)])).is_none(), "a Thread that has not heard its agent's name has nothing to say of it");
    let of = |events: Vec<chat::Event>| sight_of(&thread(GEMINI, events)).expect("a Thread with a name");
    assert!(!of(Vec::new()).asking, "nothing in it");
    assert!(of(vec![card(1)]).asking, "the card is up");
    assert!(of(vec![card(1), chat::Event::Answered { id: 1, label: None, ok: false }]).asking, "left with Escape");
    assert!(of(vec![card(1), way_chosen(1)]).asking, "a way was chosen: no proof of a sign-in");
    let mut at_the_screen = thread(GEMINI, vec![card(1), way_chosen(1)]);
    at_the_screen.apply(chat::Event::Login { on: true });
    assert!(sight_of(&at_the_screen).unwrap().asking, "the sign-in goes on at the agent's own screen");
    let spoke = of(vec![card(1), way_chosen(1), said()]);
    assert!((spoke.asking, spoke.signs) == (false, 1), "the agent said something after the card: {spoke:?}");
    let again = of(vec![said(), card(2)]);
    assert!((again.asking, again.signs) == (true, 1), "it said something, and then asked again: the card is the newest sign: {again:?}");
}

#[test]
fn a_thread_that_went_to_its_file_is_read_for_its_sign_in_without_its_rows_being_read_back() {
    let mut log = thread(GEMINI, Vec::new());
    log.items.extend((0..chat::filed_rows::MIN_ROWS).map(|at| chat::Item::Said(format!("Answer {at}\n"))));
    log.apply(card(1));
    let before = sight_of(&log).expect("a Thread with a name");
    assert!((before.signs, before.asking) == (chat::filed_rows::MIN_ROWS, true), "the agent spoke, and the card is the newest sign: {before:?}");
    // The window asks what its looks ask while the rows are in memory, just before it files them (`Terminal::let_go_of_rows`).
    assert!(log.items.look_asking(true, true, |rows| {
        rows.memo(chat::filed_rows::SIGN_IN, chat::sign_in_signs::of_rows);
    }));
    assert!(log.items.is_filed());
    assert_eq!(sight_of(&log), Some(before), "the same sight as before the rows went to their file");
    assert!(log.items.is_filed(), "its rows were not read back for it: the window looks at every Thread at every event of its pane");
}

#[test]
fn an_agent_that_asked_is_remembered_through_a_way_chosen_a_pane_turned_into_the_agents_screen_and_a_tab_closed() {
    let now = Instant::now();
    let mut memory = Memory::default();
    assert!(asked(&memory).is_empty(), "a new window remembers nothing");
    // A Thread of Gemini shows the card.
    memory.look(1, sight_of(&thread(GEMINI, vec![card(1)])), now);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "the card is shown");
    // A way is chosen on it, and the sign-in goes on at the agent's own screen.
    let mut at_the_screen = thread(GEMINI, vec![card(1), way_chosen(1)]);
    memory.look(1, sight_of(&at_the_screen), now);
    at_the_screen.apply(chat::Event::Login { on: true });
    memory.look(1, sight_of(&at_the_screen), now);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "a way was chosen: it is no proof");
    // The pane is turned into the agent's own screen: it has no Thread, and what the Thread asked stays.
    memory.look(1, None, now);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "the pane has no Thread now");
    // The tab is closed.
    memory.keep_panes(|_| false);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "the tab is gone");
}

#[test]
fn an_agent_is_taken_back_by_what_it_says_in_a_thread_after_the_card_and_not_by_an_old_thread_that_never_changed() {
    let now = Instant::now();
    let mut memory = Memory::default();
    memory.look(1, sight_of(&thread(GEMINI, vec![card(1), way_chosen(1)])), now);
    memory.keep_panes(|_| false);
    // Another Thread of the agent, which had said a great deal before the window looked at it for the first time, does not take it back.
    memory.look(2, sight_of(&thread(GEMINI, vec![said(), said(), said()])), now);
    memory.look(2, sight_of(&thread(GEMINI, vec![said(), said(), said()])), now);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "an old Thread that does nothing new takes nothing back");
    // A Thread of another agent speaking takes back nothing of this one.
    memory.look(3, sight_of(&thread("Claude Code", vec![])), now);
    memory.look(3, sight_of(&thread("Claude Code", vec![said()])), now);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "another agent speaking is no word of this one's");
    // The Thread that Gemini speaks in, new from its first look: the agent is signed in.
    memory.look(4, sight_of(&thread(GEMINI, vec![])), now);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "a Thread that has said nothing yet");
    memory.look(4, sight_of(&thread(GEMINI, vec![said()])), now);
    assert!(asked(&memory).is_empty(), "the agent said something in a Thread: it is signed in");
    // And it asks again later: it is remembered again.
    memory.look(4, sight_of(&thread(GEMINI, vec![said(), card(2)])), now);
    assert_eq!(asked(&memory), vec![GEMINI.to_string()], "the card came again");
}

#[test]
fn the_thread_that_showed_the_card_and_goes_on_takes_its_agent_back_and_the_order_of_the_panes_changes_nothing() {
    let now = Instant::now();
    let mut memory = Memory::default();
    memory.look(1, sight_of(&thread(GEMINI, vec![card(1)])), now);
    memory.look(1, sight_of(&thread(GEMINI, vec![card(1), way_chosen(1), said()])), now);
    assert!(asked(&memory).is_empty(), "the same Thread went on after the card");
    // One Thread of the agent shows the card while another of it speaks: the card that stands is what the agent just said of itself, whichever pane is looked at first.
    for order in [[0, 1], [1, 0]] {
        let mut memory = Memory::default();
        let panes = [(1, sight_of(&thread(GEMINI, vec![said()]))), (2, sight_of(&thread(GEMINI, vec![card(1)])))];
        memory.look_all(vec![(1, sight_of(&thread(GEMINI, vec![]))), (2, None)], now);
        memory.look_all(order.iter().map(|at| panes[*at].clone()).collect(), now);
        assert_eq!(asked(&memory), vec![GEMINI.to_string()], "order {order:?}");
    }
}

#[test]
fn a_check_that_was_made_after_the_card_and_finds_the_agent_ready_takes_it_back_and_one_before_does_not() {
    let before = Instant::now();
    let card_at = before + Duration::from_secs(10);
    let after = card_at + Duration::from_secs(10);
    let mut memory = Memory::default();
    memory.look(1, sight_of(&thread(GEMINI, vec![card(1)])), card_at);
    assert_eq!(memory.asked(|_, since| before > since), vec![GEMINI.to_string()], "a check that found it ready before the card is older than the card");
    assert!(memory.asked(|_, since| after > since).is_empty(), "a check after the card that finds it ready takes it back");
    // The card is seen again after the check: it is what the agent says now.
    memory.look(1, sight_of(&thread(GEMINI, vec![card(1)])), after + Duration::from_secs(1));
    assert_eq!(memory.asked(|_, since| after > since), vec![GEMINI.to_string()], "the card is newer than the check");
}

#[test]
fn the_catalogue_says_when_a_check_found_an_agent_ready() {
    let one = entry("sign-in-memory-test-agent");
    let before = Instant::now();
    assert!(!catalogue::found_ready_since(&one, before), "nothing was checked");
    let ready = catalogue::Checked { state: Standing::Ready, reply: None, who: None, ways: Vec::new() };
    catalogue::remember(&one, &ready);
    let after = Instant::now() + Duration::from_secs(60);
    assert!(catalogue::found_ready_since(&one, before), "found ready after `before`");
    assert!(!catalogue::found_ready_since(&one, after), "and not after a time that has not come");
    let asks = catalogue::Checked { state: Standing::NeedsSignIn, reply: None, who: None, ways: Vec::new() };
    catalogue::remember(&one, &asks);
    assert!(!catalogue::found_ready_since(&one, before), "a check that says it needs a sign-in is not a check that finds it ready");
}

#[test]
fn a_first_reply_in_questions_returns_the_agent_to_the_new_tab() {
    let now = Instant::now();
    let mut memory = Memory::default();
    let mut log = thread(GEMINI, vec![card(1), way_chosen(1)]);
    memory.look(1, sight_of(&log), now);
    assert!(memory.waiting_in(1));
    assert!(!memory.waiting_in(2));
    assert_eq!(takes(&asked(&memory), &ALL_FOUND, None).as_deref(), Some("claude-code"));
    log.apply(chat::Event::User { text: "Hello".into(), queued: false, files: Vec::new() });
    log.apply(chat::Event::Ask {
        id: 2,
        what: chat::AskKind::Question,
        title: "What shall I work on?".into(),
        offers: vec!["Review".into()],
        details: Vec::new(),
        shape: chat::Shape { paged: true, ..Default::default() },
    });
    memory.look(1, sight_of(&log), now);
    assert!(!memory.waiting_in(1));
    assert_eq!(takes(&asked(&memory), &ALL_FOUND, None).as_deref(), Some("gemini-cli"));
}

// His A1273: a plain new Thread opened Gemini four times while Gemini could not sign in. After each way the card was left, the next plain Thread takes the next agent that can be started,
// and Gemini again once it has said something in a Thread; the person's own word for it, the settings' and an agent that is all there is are untouched.
#[test]
fn a_plain_new_thread_takes_the_next_agent_after_the_card_however_it_was_left_and_gemini_again_once_it_has_spoken() {
    let now = Instant::now();
    let mut memory = Memory::default();
    assert_eq!(takes(&asked(&memory), &ALL_FOUND, None).as_deref(), Some("gemini-cli"), "nothing asked: the agent used last");
    // The card is shown, a way is chosen and the pane goes to the agent's own screen, and the tab is closed: each step leaves Gemini aside.
    let steps: [(&str, Option<chat::ChatLog>); 4] = [
        ("card shown", Some(thread(GEMINI, vec![card(1)]))),
        ("way chosen", Some(thread(GEMINI, vec![card(1), way_chosen(1)]))),
        ("pane turned into the agent's own screen", None),
        ("tab closed", None),
    ];
    for (step, log) in &steps {
        memory.look(1, log.as_ref().and_then(sight_of), now);
        if *step == "tab closed" {
            memory.keep_panes(|_| false);
        }
        assert_eq!(takes(&asked(&memory), &ALL_FOUND, None).as_deref(), Some("claude-code"), "{step}: the next agent that can be started");
        // The same word for the others: a ready agent comes first, and the one used last is not asked for.
        let one_ready = [("gemini-cli", Standing::Found), ("claude-code", Standing::Found), ("codex", Standing::Ready)];
        assert_eq!(takes(&asked(&memory), &one_ready, None).as_deref(), Some("codex"), "{step}: the one that is ready");
        // The person's own word: the settings name it, and a new Thread still starts it and shows its card.
        assert_eq!(takes(&asked(&memory), &ALL_FOUND, Some("gemini-cli")).as_deref(), Some("gemini-cli"), "{step}: named in the settings");
        // It is all there is: it is taken.
        let alone = [("gemini-cli", Standing::Found), ("claude-code", Standing::NotFound), ("codex", Standing::NotFound)];
        assert_eq!(takes(&asked(&memory), &alone, None).as_deref(), Some("gemini-cli"), "{step}: the only agent that can be started");
    }
    // The person picked Gemini in the agent picker, and it said something in that Thread: it is taken again.
    memory.look(2, sight_of(&thread(GEMINI, vec![])), now);
    memory.look(2, sight_of(&thread(GEMINI, vec![said()])), now);
    assert_eq!(takes(&asked(&memory), &ALL_FOUND, None).as_deref(), Some("gemini-cli"), "after the agent said something in a Thread");
}
