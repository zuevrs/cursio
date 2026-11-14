//! The two doors a plugin had that an agent does not. A plugin can be written by an agent in one turn, so what a plugin asks of the server is
//! an agent's request, and the two rules that hold an agent hold it: what a helper asks to be allowed is the user's to allow
//! (`Server::gate_input`, `guard_answer`), and a helper never starts with more power than its Manager (`check_power`).
//!
//! - `agents.answer` types the answer at a helper that waits; at a permission ask it is refused in the words and with the code of an agent's
//!   refusal, whatever it says, and a question is answered as before. The number of an offer may come as a JSON number (the SDK sends it so), and
//!   a call with nothing to type is refused as a bad call before anything else is looked at: a Return alone at a numbered menu takes its default.
//! - `agents.start`, and `panes.spawn` with a command (the same start), is judged by the agent pane that `parent` names exactly as a helper's
//!   start is; a plugin that names no agent as its Manager is held to a start that asks first, which is the lowest of what a start from the
//!   palette gives (a plain start of most agents asks nothing, Claude Code's plain start changes files without asking).
//!
//! The panes are the server's test panes (no program, no terminal), and what the Manager was started with is said by `set_test_words`. EVERY start
//! below names a pane that is there already, so that a start that the look lets through ends at the name (`a pane is already called ...`) and never
//! opens a shell where a line like `claude --dangerously-skip-permissions` would run; a start that did make a pane fails the test.

use super::power_cap::set_test_words;
use super::*;
use crate::plugin_proto::{ERR_BAD_PARAMS, ERR_BUSY_TYPING, ERR_REFUSED, HostCall};

/// The Manager (an agent's pane), the plain shell where a person typed, and the helper whose ask is on its screen. The numbers are unusual: a
/// pane's number is the key of stores that every test of the binary shares.
const MANAGER: u32 = 3510;
const SHELL: u32 = 3511;
const HELPER: u32 = 3520;

/// Claude Code's ask to run a command, as the answer guard's tests draw it: the cursor on the first of three offers.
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

/// A question with nothing in it to allow.
const QUESTION: &str = "\
 Which database should the schema target?

 ❯ 1. Postgres
   2. SQLite
   3. Something else
";

const QUIET: &str = "$ cargo test\n   Finished\n$ ";

const PERMISSION_WORDS: &str = "Claude needs your permission to use Bash";

// What the Manager is: Claude in plan mode asks for every permission (`Safe`), codex in `--full-auto` changes files without asking (`Edits`),
// and Claude with `--dangerously-skip-permissions` asks for nothing (`Full`).
const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
const EDITS: &[&str] = &["codex", "--full-auto"];
const FULL: &[&str] = &["claude", "--dangerously-skip-permissions"];
const SAFE_LINE: &str = "claude --permission-mode plan";
const EDITS_LINE: &str = "codex --full-auto";
const FULL_LINE: &str = "claude --dangerously-skip-permissions";

/// A server with the Manager, a person's shell and a helper (no parent: a child that waits wakes its parent through a store that the tests share).
/// What the helper is sent comes back on the second end.
fn seat() -> (Arc<Server>, mpsc::Receiver<Vec<u8>>) {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let _shell = server.add_test_shell(SHELL);
    let heard = server.add_test_pane(HELPER, None, "claude", None);
    (server, heard)
}

/// The helper waits at `screen`, with `words` as its hooks said them.
fn waits_at(server: &Server, screen: &str, words: &str) {
    server.feed_test_pane(HELPER, &format!("\x1b[2J\x1b[H{}", screen.replace('\n', "\r\n")));
    server.say_test_pane(HELPER, AgentState::Waiting, Some("claude"), Some(words));
}

/// What a plugin's `agents.answer` comes to.
fn answer(server: &Arc<Server>, option: Option<&str>, label: Option<&str>) -> Result<serde_json::Value, (String, String)> {
    server.handle_plugin_call("demo", HostCall::AgentsAnswer { pane: HELPER, option: option.map(String::from), label: label.map(String::from) })
}

/// How long a test waits for the helper to be sent what the server typed.
const WITHIN: Duration = Duration::from_secs(5);

/// A plugin's `agents.answer` as the plugin sends it (`params` is the JSON of the call), at a helper that waits at `screen` with `words` as its hooks
/// said them: what the plugin was told, and what the helper was sent first (`None`: not a byte reached it).
fn answered_at(screen: &str, words: &str, params: serde_json::Value) -> (Result<serde_json::Value, (String, String)>, Option<String>) {
    let (server, heard) = seat();
    waits_at(&server, screen, words);
    let said = HostCall::from_rpc("agents.answer", &params).and_then(|call| server.handle_plugin_call("demo", call));
    // An answer that was typed is out within `WITHIN`. A refusal is told at once, and the Return that an empty answer comes to is out after 160 ms
    // (`SAY_DELAY`), so 300 ms without a byte say that none came.
    let wait = if said.is_ok() { WITHIN } else { Duration::from_millis(300) };
    let typed = heard.recv_timeout(wait).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    (said, typed)
}

#[test]
fn a_plugin_is_refused_at_a_helpers_permission_ask_in_the_words_and_with_the_code_of_an_agents_refusal() {
    let (server, heard) = seat();
    waits_at(&server, CLAUDE_ASK, PERMISSION_WORDS);
    // The words that an agent's own `cursio send` at that ask is given.
    let refused = match server.gate_input(HELPER, Some(MANAGER), false, false, HeldInput::Say { text: "1".into(), enter: true }, Instant::now()) {
        InputDecision::Refuse(words) => words,
        other => panic!("an agent's input at a permission ask is refused: {other:?}"),
    };
    assert_eq!(refused, permission_refusal(HELPER));
    // Whatever the plugin says: an offer by its number, by its words, both. (Saying nothing at all was in this list, for the Return alone is the Yes under
    // the cursor; it is a bad call now, refused before the guard looks and never typed: `a_plugins_answer_by_a_number_types_the_number_and_a_call_with_no_text_...`.)
    for (option, label) in [(Some("1"), None), (Some("2"), None), (None, Some("Yes")), (Some("Yes"), Some("Yes, and don't ask again"))] {
        let said = answer(&server, option, label).expect_err("a plugin's Allow is refused");
        assert_eq!(said, (ERR_REFUSED.to_string(), refused.clone()), "option {option:?}, label {label:?}");
    }
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "not a byte reached the helper");
}

#[test]
fn a_plugin_is_refused_at_a_permission_that_only_the_helpers_words_say() {
    // No list is on the screen yet, as it is for the moment before the list is drawn: the status says that the helper asks for a permission.
    let (server, heard) = seat();
    waits_at(&server, QUIET, PERMISSION_WORDS);
    let said = answer(&server, Some("1"), None).expect_err("refused");
    assert_eq!(said, (ERR_REFUSED.to_string(), permission_refusal(HELPER)));
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn a_plugin_answers_a_helpers_question_and_a_pane_that_asks_nothing_as_before() {
    let (server, heard) = seat();
    waits_at(&server, QUESTION, "Question: which database?");
    let said = answer(&server, Some("2"), None).expect("a question is answered");
    assert_eq!(said, serde_json::json!({ "ok": true, "chosen": "2" }));
    let typed = heard.recv_timeout(WITHIN).expect("the answer reached the helper");
    assert!(String::from_utf8_lossy(&typed).starts_with('2'), "{typed:?}");
    // A pane that asks nothing (no status, nothing to choose on its screen) is typed to as before.
    let (server, heard) = seat();
    server.feed_test_pane(HELPER, QUIET);
    assert_eq!(answer(&server, Some("go"), None).expect("typed"), serde_json::json!({ "ok": true, "chosen": "go" }));
    assert!(heard.recv_timeout(WITHIN).is_ok());
}

#[test]
fn a_plugins_answer_by_a_number_types_the_number_and_a_call_with_no_text_is_refused_before_anything_is_typed() {
    let question = |params| answered_at(QUESTION, "Question: which database?", params);
    let chose = |text: &str| (Ok(serde_json::json!({ "ok": true, "chosen": text })), Some(text.to_string()));
    // The SDK's `agents_answer(pane, Some(1), ..)` sends the number of an offer as a JSON number, and an agent's numbered menu is answered by typing it.
    // It was read as no option at all and a Return alone was typed, which takes the menu's default.
    assert_eq!(question(serde_json::json!({ "pane": HELPER, "option": 1 })), chose("1"));
    assert_eq!(question(serde_json::json!({ "pane": HELPER, "option": 0 })), chose("0"));
    // A text is typed as before: the option's words before the label's, and the label where the option says nothing.
    assert_eq!(question(serde_json::json!({ "pane": HELPER, "option": "2", "label": "SQLite" })), chose("2"));
    assert_eq!(question(serde_json::json!({ "pane": HELPER, "label": "SQLite" })), chose("SQLite"));
    assert_eq!(question(serde_json::json!({ "pane": HELPER, "option": " ", "label": "SQLite" })), chose("SQLite"));
    // No text at all (a number that is not a whole number from 0 up is no option) is a bad call: nothing is typed, at a question or at a permission ask.
    let nothing = (ERR_BAD_PARAMS.to_string(), "agents.answer needs an option or a label".to_string());
    for params in [
        serde_json::json!({ "pane": HELPER }),
        serde_json::json!({ "pane": HELPER, "option": "", "label": "  " }),
        serde_json::json!({ "pane": HELPER, "option": -1 }),
        serde_json::json!({ "pane": HELPER, "option": 1.5 }),
    ] {
        assert_eq!(question(params.clone()), (Err(nothing.clone()), None), "{params}");
        assert_eq!(answered_at(CLAUDE_ASK, PERMISSION_WORDS, params.clone()), (Err(nothing.clone()), None), "at a permission ask: {params}");
    }
}

#[test]
fn the_other_doors_of_a_plugin_were_closed_at_a_waiting_pane_already_and_stay_so() {
    // `panes.send`, `panes.keys` and `agents.prompt` never took the wait away: they are refused in the typing guard's words.
    let (server, heard) = seat();
    waits_at(&server, CLAUDE_ASK, PERMISSION_WORDS);
    for call in [
        HostCall::PanesSend { pane: HELPER, text: "1".into(), enter: true },
        HostCall::PanesKeys { pane: HELPER, keys: vec!["enter".into()] },
        HostCall::AgentsPrompt { pane: HELPER, text: "1".into() },
    ] {
        let said = server.handle_plugin_call("demo", call).expect_err("refused at a pane that waits");
        assert_eq!(said, (ERR_BUSY_TYPING.to_string(), "refused: the agent is waiting for you; answer it first".to_string()));
    }
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err());
}

// ---- agents.start and panes.spawn -------------------------------------------------------------------------------------------------------------

fn refusal(asked: &str) -> String {
    format!("refused: a helper does not get more power than its Manager: it asked {asked} and pane-{MANAGER} has less; ask the user to start it")
}

/// What a plugin that names no agent as its Manager is told when it asks for `asked`.
fn plugin_refusal(asked: &str) -> String {
    format!("refused: a plugin that names no agent as its Manager starts only agents that ask before they act: plugin demo asked {asked}; ask the user to start it")
}

/// The same, for the start of Claude Code that names no mode: the card's own way out stands before the last words.
fn plugin_refusal_bare() -> String {
    let said = plugin_refusal("to change files without asking");
    let front = said.strip_suffix("ask the user to start it").expect("the last words");
    let way = crate::vendors::power::with_way_out(said.clone(), ["claude"], crate::vendors::power::Level::Edits);
    assert!(way.starts_with(front) && way.ends_with(", or ask the user to start it") && way.len() > said.len(), "the card names a way out of a plain `claude`: {way}");
    way
}

/// A plugin's `agents.start` of `command`, named for the pane that is there already (see the top of the file), with `parent` as it says.
fn start(server: &Arc<Server>, command: &str, prompt: Option<&str>, parent: Option<u32>) -> Result<serde_json::Value, (String, String)> {
    server.handle_plugin_call(
        "demo",
        HostCall::AgentsStart { name: Some(format!("pane-{MANAGER}")), cwd: None, command: command.into(), prompt: prompt.map(String::from), parent, idem: None },
    )
}

/// A plugin's `panes.spawn` of `command` (a plain shell where it is none), named in the same way.
fn spawn(server: &Arc<Server>, command: Option<&str>, parent: Option<u32>) -> Result<serde_json::Value, (String, String)> {
    server.handle_plugin_call(
        "demo",
        HostCall::PanesSpawn { name: Some(format!("pane-{MANAGER}")), cwd: None, command: command.map(String::from), parent, idem: None },
    )
}

/// Whether a start was let through the look: it ends at the name, with an answer that is not about power. A start that made a pane is no answer
/// a test can take (a shell with a real line typed into it), so it is a failure here.
fn let_through(said: Result<serde_json::Value, (String, String)>, what: &str) {
    match said {
        Err((_, message)) => assert!(!message.contains("power") && !message.contains("ask before"), "{what}: the look refused it: {message}"),
        Ok(made) => panic!("{what}: a pane was made: {made}"),
    }
}

fn panes_now(server: &Server) -> usize {
    lock(&server.panes).len()
}

#[test]
fn a_plugins_start_is_held_to_the_power_of_the_agent_pane_it_names_whole_and_before_anything_is_made() {
    let (server, _heard) = seat();
    let before = (panes_now(&server), server.launched.load(Ordering::Relaxed));
    set_test_words(MANAGER, SAFE);
    // A Manager in plan mode is refused a helper that changes files and one that asks for nothing, in the words an agent's start is given.
    for (line, asked) in [(EDITS_LINE, "to change files without asking"), (FULL_LINE, "for full access"), ("codex -s danger-full-access", "for full access"), ("gemini --yolo", "for full access")] {
        let said = start(&server, line, None, Some(MANAGER)).expect_err("refused");
        assert_eq!(said, (ERR_REFUSED.to_string(), refusal(asked)), "{line}");
    }
    // With a prompt, as `agents.start` builds the line: a prompt that quotes the flag in its sentence is one long word and asks for nothing.
    let said = start(&server, FULL_LINE, Some("fix it"), Some(MANAGER)).expect_err("refused");
    assert_eq!(said, (ERR_REFUSED.to_string(), refusal("for full access")));
    let_through(start(&server, SAFE_LINE, Some("never run with --dangerously-skip-permissions"), Some(MANAGER)), "a prompt that quotes the flag");
    // A prompt that is the flag alone is a word of the line to the agent that is started, and the line is read as that agent reads it.
    let said = start(&server, SAFE_LINE, Some("--dangerously-skip-permissions"), Some(MANAGER)).expect_err("refused");
    assert_eq!(said, (ERR_REFUSED.to_string(), refusal("for full access")));
    // What asks first is let through, and so is what names no agent.
    for line in [SAFE_LINE, "codex", "cargo test"] {
        let_through(start(&server, line, None, Some(MANAGER)), line);
    }
    assert_eq!((panes_now(&server), server.launched.load(Ordering::Relaxed)), before, "a refused start made no pane");

    // A Manager that changes files may start the same and is refused a helper that asks for nothing.
    set_test_words(MANAGER, EDITS);
    let_through(start(&server, EDITS_LINE, None, Some(MANAGER)), EDITS_LINE);
    let said = start(&server, FULL_LINE, None, Some(MANAGER)).expect_err("refused");
    assert_eq!(said, (ERR_REFUSED.to_string(), refusal("for full access")));
    // And one that asks for nothing may start anything.
    set_test_words(MANAGER, FULL);
    for line in [FULL_LINE, EDITS_LINE, "claude", "gemini --yolo"] {
        let_through(start(&server, line, None, Some(MANAGER)), line);
    }
}

#[test]
fn a_plugins_start_that_names_no_agent_as_its_manager_may_start_only_agents_that_ask_first() {
    let (server, _heard) = seat();
    let before = (panes_now(&server), server.launched.load(Ordering::Relaxed));
    // No parent, and a parent that is a person's plain shell: no person typed this line and no agent holds it, so it is no Manager's.
    for parent in [None, Some(SHELL)] {
        for (line, said) in [
            (FULL_LINE, plugin_refusal("for full access")),
            (EDITS_LINE, plugin_refusal("to change files without asking")),
            ("gemini --yolo", plugin_refusal("for full access")),
            // A plain start of Claude Code begins in `auto` (it changes files without asking): the card's way out is in the words.
            ("claude", plugin_refusal_bare()),
        ] {
            let said_to = start(&server, line, None, parent).expect_err("refused");
            assert_eq!(said_to, (ERR_REFUSED.to_string(), said), "{line}, parent {parent:?}");
        }
        for line in [SAFE_LINE, "codex", "cargo test"] {
            let_through(start(&server, line, None, parent), line);
        }
    }
    assert_eq!((panes_now(&server), server.launched.load(Ordering::Relaxed)), before, "a refused start made no pane");
}

#[test]
fn a_pane_that_is_not_there_is_an_agents_and_counts_as_a_manager_that_asks_first() {
    // As `check_power` takes it for a start of an agent: a Manager that cannot be read is `Safe`.
    let (server, _heard) = seat();
    let said = start(&server, EDITS_LINE, None, Some(999)).expect_err("refused");
    assert_eq!(said.0, ERR_REFUSED);
    assert!(said.1.starts_with("refused: a helper does not get more power than its Manager: it asked to change files without asking"), "{}", said.1);
}

#[test]
fn panes_spawn_with_a_command_is_the_same_start() {
    let (server, _heard) = seat();
    set_test_words(MANAGER, SAFE);
    let before = (panes_now(&server), server.launched.load(Ordering::Relaxed));
    assert_eq!(spawn(&server, Some(FULL_LINE), Some(MANAGER)).expect_err("refused"), (ERR_REFUSED.to_string(), refusal("for full access")));
    assert_eq!(spawn(&server, Some(FULL_LINE), None).expect_err("refused"), (ERR_REFUSED.to_string(), plugin_refusal("for full access")));
    assert_eq!((panes_now(&server), server.launched.load(Ordering::Relaxed)), before);
    // A plain shell, or a command that asks first or names no agent, is not looked at.
    let_through(spawn(&server, None, None), "a plain shell");
    let_through(spawn(&server, Some(SAFE_LINE), Some(MANAGER)), SAFE_LINE);
    let_through(spawn(&server, Some("cargo test"), None), "cargo test");
}
