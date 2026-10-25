//! What an agent may press at a helper's ask (the owner's `orch_power` A of 2026-10-24: "a helper gets no more power than its Manager;
//! an agent may answer a helper's question, but may not allow its request for permission"). The doors that carry an agent's keys to a
//! pane (`cursio answer`, `keys`, `send`, `agent prompt`, and the MCP tools over them) all end in `Server::gate_input`, so the guard is
//! there: an AGENT is refused every offer that lets a helper do what it asked, may choose one that refuses it, may answer a question
//! (an ask that has no offer to allow), and is typed to as before at a pane that asks nothing; a PERSON (no claim, or a claim of a
//! plain shell's pane) is let through exactly as before. The panes are the server's test panes: the helper's screen is fed what the real
//! agents draw (the texts of `menu`'s own tests, and a Thread's own list from `ttyio::Choice`), and the keys are the ones that
//! `cursio answer` presses for an option of that screen (`control::answering`), so what is tried is what the command line sends.

use super::*;

/// The agent that presses (a Manager), the plain shell where a person typed `cursio answer`, and the helper whose ask is on its screen.
/// The numbers are unusual and the helper has no parent: a child that says it waits wakes its parent through a store that every test of
/// the binary shares (`asked::record_subagent_wake`, by the parent's number), and a number that another test also uses would read it.
const AGENT: u32 = 2010;
const SHELL: u32 = 2011;
const HELPER: u32 = 2020;

/// Claude Code's ask to run a command, as `menu`'s tests have it: the cursor on the first of three offers, the second and the third
/// worded with a comma (`Yes, and don't ask again`, `No, and tell Claude what to do differently`), which `Risk::of` reads as neutral.
const CLAUDE_ASK: &str = "\
 Bash command

   cargo test --release
   Run the unit tests

 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again for: cargo test:*
   3. No, and tell Claude what to do differently (esc)

 Esc to cancel
";

/// Codex's ask to run a command: `Yes, proceed (y)` is its Allow.
const CODEX_ASK: &str = "\
  Would you like to run the following command?

  $ cargo test

› 1. Yes, proceed (y)
  2. Yes, and don't ask again for this command (a)
  3. No, and tell Codex what to do differently (esc)

  Press enter to confirm or esc to cancel
";

/// A question with nothing in it to allow: three answers that are names.
const QUESTION: &str = "\
 Which database should the schema target?

 ❯ 1. Postgres
   2. SQLite
   3. Something else
";

/// A question that a program asks with yes and no: its `Yes` reads as an offer to allow (the guard is conservative), its `No` as a refusal.
const YES_NO: &str = "\
 The file already exists.

 Overwrite it? (y/n)
";

/// An ask in which the third row is a Yes: what Claude's `down, down, enter` for its No would press here.
const ALLOW_LAST: &str = "\
 Run `rm -r build`?

 ❯ 1. No
   2. Not now
   3. Yes
";

/// What a shell shows when nothing is asked of anybody.
const QUIET: &str = "$ cargo test\n   Compiling cursio v0.1.0\n    Finished\n$ ";

/// The words of the guard's refusal and the places it sends the agent's user to.
const REFUSAL: &str = "what a helper asks to be allowed is the user's to allow: tell the user";

/// The refusal that an agent got before this guard, for a pane that waits: still the words for a question that is not answered by the
/// door that answers (`answer it first` points at `cursio answer`).
const OLD_REFUSAL: &str = "refused: the agent is waiting for you; answer it first";

/// A server with the Manager's pane, the person's plain shell and the helper's pane (the Manager's child) whose screen shows `screen`.
fn seat(screen: &str) -> Arc<Server> {
    let server = Server::new_test_server();
    let _agent = server.add_test_pane(AGENT, None, "claude", None);
    let _shell = server.add_test_shell(SHELL);
    let _helper = server.add_test_pane(HELPER, None, "claude", None);
    show(&server, screen);
    server
}

/// Puts `screen` on the helper's screen, from its top.
fn show(server: &Server, screen: &str) {
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", screen.replace('\n', "\r\n")));
}

/// The keys that `cursio answer HELPER OPTION` presses, made from the helper's screen as the command line reads it.
fn answer_keys(server: &Server, option: &str) -> Vec<String> {
    let screen = server.read(HELPER, 0, true).expect("the helper's screen");
    match control::answering(&screen, Some(option), None) {
        Ok(control::Answering::Press { keys, .. }) => keys,
        other => panic!("option {option} is not pressed as an answer: {other:?}\n{screen}"),
    }
}

/// What the server decides for `keys` sent to the helper by `from` (`force` as `cursio answer` sends it).
fn keys_from(server: &Server, from: Option<u32>, force: bool, keys: &[String]) -> InputDecision {
    server.gate_input(HELPER, from, false, force, HeldInput::Keys { keys: keys.to_vec() }, Instant::now())
}

/// What the server decides for `cursio answer HELPER OPTION` run by `from`.
fn answers(server: &Server, from: Option<u32>, option: &str) -> InputDecision {
    keys_from(server, from, true, &answer_keys(server, option))
}

/// Whether the decision is the guard's refusal, with where the user allows it.
fn is_the_guards_refusal(decision: &InputDecision) -> bool {
    matches!(decision, InputDecision::Refuse(message)
        if message.starts_with("refused: ") && message.contains(REFUSAL) && message.contains("the Board") && message.contains(&format!("pane {HELPER}")))
}

#[test]
fn the_screens_of_these_tests_are_read_as_the_menus_they_are_meant_to_be() {
    let server = seat(CLAUDE_ASK);
    let menu = menu::find(&snapshot::text_marked(&lock(&server.pane(HELPER).unwrap().inner).term, 0)).expect("a menu");
    assert_eq!(menu.options.len(), 3, "{menu:?}");
    assert_eq!(menu.cursor, Some(0), "{menu:?}");
    for (screen, options) in [(CODEX_ASK, 3), (QUESTION, 3), (YES_NO, 2)] {
        show(&server, screen);
        let menu = menu::find(&snapshot::text_marked(&lock(&server.pane(HELPER).unwrap().inner).term, 0)).expect("a menu");
        assert_eq!(menu.options.len(), options, "{menu:?}");
    }
}

#[test]
fn an_agent_is_refused_every_offer_that_lets_a_helper_do_what_it_asked() {
    let server = seat(CLAUDE_ASK);
    for option in ["1", "2"] {
        let decision = answers(&server, Some(AGENT), option);
        assert!(is_the_guards_refusal(&decision), "option {option}: {decision:?}");
    }
    // The Manager's own pane is the claim; so is a pane that is an agent's whoever it is.
    server.add_test_pane(2030, None, "codex", None);
    let decision = answers(&server, Some(2030), "1");
    assert!(is_the_guards_refusal(&decision), "{decision:?}");
}

#[test]
fn an_agent_may_refuse_a_helpers_ask_for_the_user() {
    let server = seat(CLAUDE_ASK);
    assert_eq!(answers(&server, Some(AGENT), "3"), InputDecision::Send, "No, and tell Claude what to do differently");
}

#[test]
fn the_comma_forms_of_codex_are_read_for_what_they_say() {
    let server = seat(CODEX_ASK);
    for option in ["1", "2"] {
        let decision = answers(&server, Some(AGENT), option);
        assert!(is_the_guards_refusal(&decision), "option {option}: {decision:?}");
    }
    assert_eq!(answers(&server, Some(AGENT), "3"), InputDecision::Send, "No, and tell Codex what to do differently");
}

#[test]
fn an_agent_answers_a_helpers_question_that_has_nothing_in_it_to_allow() {
    let server = seat(QUESTION);
    for option in ["1", "2", "3"] {
        assert_eq!(answers(&server, Some(AGENT), option), InputDecision::Send, "option {option}");
    }
}

#[test]
fn a_yes_no_question_reads_its_yes_as_an_offer_to_allow_and_its_no_as_a_refusal() {
    let server = seat(YES_NO);
    let yes = answers(&server, Some(AGENT), "1");
    assert!(is_the_guards_refusal(&yes), "{yes:?}");
    assert_eq!(answers(&server, Some(AGENT), "2"), InputDecision::Send);
}

#[test]
fn a_person_allows_what_a_helper_asks_as_before() {
    let server = seat(CLAUDE_ASK);
    // The window and a command line with no pane claim a person's hand, and so does a claim of a plain shell's pane.
    for from in [None, Some(SHELL)] {
        for option in ["1", "2", "3"] {
            assert_eq!(answers(&server, from, option), InputDecision::Send, "from {from:?}, option {option}");
        }
        // What a person says without the force of an answer waits, as before.
        let keys = answer_keys(&server, "1");
        assert_eq!(keys_from(&server, from, false, &keys), decide_input(InputCaller::Human, TargetInputState::WaitingForPerson, false, false, false));
    }
}

#[test]
fn a_person_answers_a_question_as_before_and_an_agent_without_the_force_is_told_to_answer_it_first() {
    let server = seat(QUESTION);
    assert_eq!(answers(&server, None, "2"), InputDecision::Send);
    // The words that point an agent at the door that answers are still the words for a question it did not answer by that door.
    let keys = answer_keys(&server, "2");
    assert_eq!(keys_from(&server, Some(AGENT), false, &keys), InputDecision::Refuse(OLD_REFUSAL.into()));
}

#[test]
fn an_agent_is_told_whose_it_is_to_allow_also_when_it_does_not_press_as_an_answer() {
    let server = seat(CLAUDE_ASK);
    // Plain keys, with and without the force, a prompt, and keys that only look like an answer: none of them is `answer it first`.
    let keys = answer_keys(&server, "1");
    for (force, keys) in [(false, keys.clone()), (true, vec!["y".to_string()]), (true, vec!["enter".into(), "enter".into()])] {
        let decision = keys_from(&server, Some(AGENT), force, &keys);
        assert!(is_the_guards_refusal(&decision), "force {force}, {keys:?}: {decision:?}");
    }
    let say = server.gate_input(HELPER, Some(AGENT), false, true, HeldInput::Say { text: "yes".into(), enter: true }, Instant::now());
    assert!(is_the_guards_refusal(&say), "{say:?}");
}

#[test]
fn keys_that_only_look_like_an_answer_to_a_question_are_not_one() {
    let server = seat(QUESTION);
    // The answer for option 2 is `down enter`; one press too many, or a letter, is not an answer that `cursio answer` makes.
    for keys in [vec!["down", "down", "down", "down", "enter"], vec!["y"], vec!["down", "enter", "enter"]] {
        let keys: Vec<String> = keys.into_iter().map(String::from).collect();
        assert_eq!(keys_from(&server, Some(AGENT), true, &keys), InputDecision::Refuse(OLD_REFUSAL.into()), "{keys:?}");
    }
}

#[test]
fn keys_made_for_the_screen_before_the_helper_moved_on_are_read_against_the_screen_it_shows_now() {
    // The agent read Claude's ask and made the keys of its No (down, down, enter); before they arrive the helper asks something
    // else, in which the third row is a Yes. The keys are read against what the screen shows NOW, so they are what they would press.
    let server = seat(CLAUDE_ASK);
    let for_the_no = answer_keys(&server, "3");
    assert_eq!(keys_from(&server, Some(AGENT), true, &for_the_no), InputDecision::Send, "still the No of the ask they were made for");
    show(&server, ALLOW_LAST);
    let decision = keys_from(&server, Some(AGENT), true, &for_the_no);
    assert!(is_the_guards_refusal(&decision), "down, down, enter is the Yes of the ask that is there now: {decision:?}");
}

#[test]
fn an_agent_is_typed_to_as_before_at_a_pane_that_asks_nothing() {
    let server = seat(QUIET);
    for force in [false, true] {
        let keys = vec!["enter".to_string()];
        assert_eq!(keys_from(&server, Some(AGENT), force, &keys), InputDecision::Send, "force {force}");
    }
    let say = server.gate_input(HELPER, Some(AGENT), false, false, HeldInput::Say { text: "more".into(), enter: true }, Instant::now());
    assert_eq!(say, InputDecision::Send);
}

#[test]
fn what_a_helper_says_of_its_wait_alone_makes_a_permission_when_the_words_say_so() {
    let server = seat(QUIET);
    server.say_test_pane(HELPER, AgentState::Waiting, Some("claude"), Some("Claude needs your permission to use Bash"));
    let keys = vec!["enter".to_string()];
    let decision = keys_from(&server, Some(AGENT), true, &keys);
    assert!(is_the_guards_refusal(&decision), "{decision:?}");
    // The same wait said as a question is the old refusal: the agent cannot read it on the screen to answer it.
    let server = seat(QUIET);
    server.say_test_pane(HELPER, AgentState::Waiting, Some("claude"), Some("Question: which database?"));
    assert_eq!(keys_from(&server, Some(AGENT), true, &keys), InputDecision::Refuse(OLD_REFUSAL.into()));
    // And a person is let through at both.
    assert_eq!(keys_from(&server, None, true, &keys), InputDecision::Send);
}

#[test]
fn a_thread_helpers_own_ask_is_read_as_its_screen_draws_it() {
    let server = seat(QUIET);
    let ask = crate::ttyio::Choice::new("Permission: Run `cargo test`".into(), vec!["Allow once".into(), "Reject".into()]);
    show(&server, &ask.lines().join("\n"));
    server.say_test_pane(HELPER, AgentState::Waiting, Some("claude"), Some("Permission: Run `cargo test`"));
    let allow = answers(&server, Some(AGENT), "1");
    assert!(is_the_guards_refusal(&allow), "{allow:?}");
    assert_eq!(answers(&server, Some(AGENT), "2"), InputDecision::Send, "Reject");
    // A Thread's question has its own words and nothing to allow in its list.
    let question = crate::ttyio::Choice::new("Question: Which database?".into(), vec!["Postgres".into(), "SQLite".into()]);
    show(&server, &question.lines().join("\n"));
    server.say_test_pane(HELPER, AgentState::Waiting, Some("claude"), Some("Question: Which database?"));
    assert_eq!(answers(&server, Some(AGENT), "1"), InputDecision::Send);
    assert_eq!(answers(&server, Some(AGENT), "2"), InputDecision::Send);
}

#[test]
fn a_claim_of_a_pane_that_is_not_there_is_an_agents_and_so_is_the_unnamed_agent_of_the_mcp_server() {
    let server = seat(CLAUDE_ASK);
    for from in [999, control::UNNAMED_AGENT] {
        let decision = answers(&server, Some(from), "1");
        assert!(is_the_guards_refusal(&decision), "from {from}: {decision:?}");
        assert_eq!(answers(&server, Some(from), "3"), InputDecision::Send, "from {from}");
    }
}

#[test]
fn the_guard_does_not_change_the_table_of_the_typing_guard_for_a_pane_that_does_not_wait() {
    let server = seat(QUIET);
    // A person typing in the pane: an agent is refused or held as before, the guard is not in it.
    lock(&server.pane(HELPER).unwrap().inner).last_human_key_at = Some(Instant::now());
    let keys = vec!["enter".to_string()];
    assert_eq!(
        keys_from(&server, Some(AGENT), false, &keys),
        InputDecision::Refuse("refused: the user is typing in that pane; pass --when idle to queue until idle".into())
    );
    assert_eq!(keys_from(&server, None, true, &keys), InputDecision::Send);
}

#[test]
fn an_agents_answer_to_a_question_waits_for_a_person_who_is_typing_in_that_pane() {
    let server = seat(QUESTION);
    lock(&server.pane(HELPER).unwrap().inner).last_human_key_at = Some(Instant::now());
    let decision = answers(&server, Some(AGENT), "2");
    assert_eq!(
        decision,
        InputDecision::Refuse("refused: the user is typing in that pane; pass --when idle to queue until idle".into()),
        "the user is answering it at the keyboard"
    );
    // A person's own answer goes as before.
    assert_eq!(answers(&server, None, "2"), InputDecision::Send);
}

/// The server's answer to `request` over a connection that is served as a command line is (`Line::call`).
fn over_the_wire(server: &Arc<Server>, request: &Request) -> Reply {
    let (client, serving) = UnixStream::pair().unwrap();
    let on = server.clone();
    std::thread::spawn(move || on.serve(serving));
    Line::over(client).unwrap().call(request).unwrap()
}

/// How long a test waits for the server to pass keys on: they are in the pane's channel as soon as the server has pressed them.
const WITHIN: Duration = Duration::from_secs(5);

#[test]
fn over_the_wire_an_agents_allow_never_reaches_the_helper_and_its_refusal_does() {
    let server = Server::new_test_server();
    let _agent = server.add_test_pane(AGENT, None, "claude", None);
    let heard = server.add_test_pane(HELPER, None, "claude", None);
    show(&server, CLAUDE_ASK);
    let allow = Request::Keys { pane: HELPER, keys: answer_keys(&server, "1"), from: Some(AGENT), when_idle: false, force: true };
    match over_the_wire(&server, &allow) {
        Reply::Error { message, .. } => {
            assert!(message.starts_with("refused: ") && message.contains(REFUSAL), "{message}");
            assert!(message.contains("the Board") && message.contains(&format!("pane {HELPER}")), "{message}");
        }
        other => panic!("an agent's Allow was not refused: {other:?}"),
    }
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "not a key reached the helper");
    // The agent's No goes through: down, down, enter.
    let deny = Request::Keys { pane: HELPER, keys: answer_keys(&server, "3"), from: Some(AGENT), when_idle: false, force: true };
    assert_eq!(over_the_wire(&server, &deny), Reply::Ok);
    let mut pressed = Vec::new();
    while let Ok(bytes) = heard.recv_timeout(Duration::from_millis(500)) {
        pressed.extend(bytes);
    }
    assert_eq!(String::from_utf8_lossy(&pressed), "\x1b[B\x1b[B\r", "down, down, enter");
    // And a person at a command line with no pane (what `cursio answer` sent for everybody before) allows as before.
    let person = Request::Keys { pane: HELPER, keys: answer_keys(&server, "1"), from: None, when_idle: false, force: true };
    assert_eq!(over_the_wire(&server, &person), Reply::Ok);
    assert!(heard.recv_timeout(WITHIN).is_ok(), "the person's Allow reached the helper");
}

/// `cursio answer HELPER OPTION` as the caller `from` runs it against this server (`control::answer_on`): over a connection that the server
/// serves as it serves a command line, it reads the helper's screen, makes the keys, and sends them with the caller's number.
fn cursio_answer(server: &Arc<Server>, from: Option<u32>, option: Option<&str>) -> Result<i32, String> {
    let (client, serving) = UnixStream::pair().unwrap();
    let on = server.clone();
    std::thread::spawn(move || on.serve(serving));
    let mut line = Line::over(client).unwrap();
    control::answer_on(&mut line, HELPER, option, None, from)
}

#[test]
fn cursio_answer_by_an_agent_is_refused_at_a_permission_and_goes_through_at_a_refusal_and_at_a_question() {
    let server = seat(CLAUDE_ASK);
    for option in ["1", "2"] {
        let said = cursio_answer(&server, Some(AGENT), Some(option)).expect_err("an agent's allow is refused");
        assert!(said.starts_with("refused: ") && said.contains(REFUSAL) && said.contains("the Board"), "option {option}: {said}");
    }
    assert_eq!(cursio_answer(&server, Some(AGENT), Some("3")), Ok(0), "No, and tell Claude what to do differently");
    assert_eq!(cursio_answer(&server, Some(AGENT), None), Ok(0), "reading what is asked is not a press");
    show(&server, QUESTION);
    for option in ["1", "2", "3"] {
        assert_eq!(cursio_answer(&server, Some(AGENT), Some(option)), Ok(0), "question, option {option}");
    }
    show(&server, QUIET);
    assert_eq!(cursio_answer(&server, Some(AGENT), Some("1")), Ok(1), "nothing is asked: exit 1, and nothing is pressed");
}

#[test]
fn cursio_answer_by_a_person_allows_as_before_whoever_it_is_run_in() {
    let server = seat(CLAUDE_ASK);
    for from in [None, Some(SHELL)] {
        for option in ["1", "2", "3"] {
            assert_eq!(cursio_answer(&server, from, Some(option)), Ok(0), "from {from:?}, option {option}");
        }
    }
    show(&server, YES_NO);
    assert_eq!(cursio_answer(&server, None, Some("yes")), Ok(0), "a person says yes to a yes-or-no question");
    let said = cursio_answer(&server, Some(AGENT), Some("yes")).expect_err("an agent's yes reads as an Allow");
    assert!(said.contains(REFUSAL), "{said}");
    assert_eq!(cursio_answer(&server, Some(AGENT), Some("no")), Ok(0), "and its no is a refusal");
}

#[test]
fn a_refusal_of_cursio_answer_begins_with_the_word_that_makes_it_exit_five() {
    // `control::run` takes a message that begins `refused:` for exit 5 (`EXIT_REFUSED`), which the MCP server turns into a tool error.
    let server = seat(CLAUDE_ASK);
    let said = cursio_answer(&server, Some(AGENT), Some("1")).expect_err("refused");
    assert!(said.starts_with("refused:"), "{said}");
    assert_eq!(control::EXIT_REFUSED, 5);
}
