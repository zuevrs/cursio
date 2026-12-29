//! A Thread that goes back to an agent that was in it (`handoff::back`): the window holds every row of that agent's own session, so the line that brings the agent back says so (`--held`), the agent
//! is asked to go on from the session by the quietest way it has, what it tells of the session is not told again, a session that it will not open is no end of the Thread (a new one is begun and the
//! window finds out from the session it is told it has), and what it is sent first is only what it has not seen. A fake agent stands for each of them; no real one runs.

use super::custom_instructions::{TEXT, bare_thread_of, begun, blocks_sent, finish, mine, note_of, say};
use super::*;
use crate::acp::{parse_args, walk_options};
use crate::chat::Item;
use crate::config::ChatTools;
use crate::handoff::back::{Start, Visits, delta_markdown, departure, first_prompt_back, rows_match, start_for, unseen};
use crate::handoff::{DEFAULT_LIMIT, Origin, Where, carried_from, first_prompt};
use crate::vendors::VendorId;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// The options of a start that goes back to `session` with the window holding every row of it: the line `cursio acp` is given, read as the program reads it. The word it says is taken by the
/// engine that is made next, so nothing is parsed between this and `Talk::new`.
fn held_options(session: &str) -> Options {
    let line = format!("--resume {session} --held -- /opt/fake/agent --acp");
    let parsed = parse_args(&words(&line), true, false, 80).expect("the line of a return");
    Options { chat: true, cwd: PathBuf::from("/work/project"), ..parsed }
}

/// A Thread of omp that goes back to the session `old` with the window holding its rows, and that has heard `capabilities`: the request that goes back is out, and not yet answered.
fn returning(capabilities: Value) -> Talk {
    begun(Options { name: Some("omp".into()), ..held_options("old") }, capabilities, mine)
}

fn load_only() -> Value {
    json!({"loadSession": true})
}

fn loads_and_resumes() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"resume": {}}})
}

fn answers_the_last_request(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
}

fn told_rows(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::User { .. } | chat::Event::Said { .. } | chat::Event::Thought { .. } | chat::Event::ToolBegan { .. })).count()
}

fn said_hello(told: &[chat::Event], session: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(held), .. } if held == session))
}

#[test]
fn the_word_that_says_the_window_holds_the_rows_goes_with_a_session_to_go_back_to_and_takes_no_word_of_its_own() {
    let said = parse_args(&words("--resume old --held -- omp"), false, false, 80).expect("a line");
    assert_eq!(said.resume.as_deref(), Some("old"));
    assert!(crate::acp::options::take_parsed_held(), "the line said it");
    assert!(!crate::acp::options::take_parsed_held(), "and it is taken once");
    // A line that does not say it is the usual one, and the line before it does not stand for it.
    parse_args(&words("--resume old --held -- omp"), false, false, 80).expect("a line");
    parse_args(&words("--resume old -- omp"), false, false, 80).expect("a line");
    assert!(!crate::acp::options::take_parsed_held(), "a Thread that comes back after the app was closed is shown what the agent tells of its session");
    let line = words("--resume old --held -- omp");
    let walked = walk_options(&line);
    assert_eq!((walked.own.as_slice(), walked.agent_at, walked.dashed), (&[("--resume", Some("old")), ("--held", None)][..], 4, true));
    // No session to go back to: the word is a mistake of the line and says so, and leaves nothing standing.
    for line in ["--held -- omp", "--held --fork old -- omp"] {
        let error = parse_args(&words(line), false, false, 80).expect_err(line);
        assert!(error.starts_with("--held says that the window holds every row"), "{line}: {error}");
        assert!(!crate::acp::options::take_parsed_held(), "{line}");
    }
}

#[test]
fn a_held_session_is_gone_on_from_where_the_agent_can_and_is_loaded_where_it_cannot_and_what_it_tells_of_it_is_not_told_again() {
    // An agent that can do either is asked to go on from it: there is nothing to tell again, so nothing is asked to be told.
    let mut talk = returning(loads_and_resumes());
    assert_eq!(talk.sent_methods(), ["initialize", "session/resume"]);
    assert_eq!(talk.sent[1]["params"]["sessionId"], "old");
    answers_the_last_request(&mut talk);
    let told = talk.heard();
    assert!(said_hello(&told, "old"), "{told:?}");
    assert!(told.contains(&chat::Event::Resumed { loaded: false, told: 0 }), "{told:?}");

    // One that can only load tells it all again, and none of it is told to the window, which has the rows: the Thread is up in the session and says that it is.
    let mut talk = returning(load_only());
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    in_session(&mut talk, "old", user_said("m1", "fix the parser"));
    in_session(&mut talk, "old", said("The parser is fixed."));
    in_session(&mut talk, "old", call("t1", "Read parser.rs", "read", "completed"));
    answers_the_last_request(&mut talk);
    let told = talk.heard();
    assert_eq!(told_rows(&told), 0, "{told:?}");
    assert!(said_hello(&told, "old"), "{told:?}");
    assert!(told.contains(&chat::Event::Resumed { loaded: true, told: 0 }), "{told:?}");
    assert!(!talk.plain().contains("fix the parser") && !talk.plain().contains("The parser is fixed."), "{}", talk.plain());

    // The same load of a session that nobody holds the rows of tells them (the word is what says they are held).
    let mut plain = Talk::new(Options { resume: Some("old".into()), ..chatty() });
    up_with(&mut plain, load_only());
    in_session(&mut plain, "old", said("The parser is fixed."));
    answers_the_last_request(&mut plain);
    assert!(plain.heard().iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "The parser is fixed.")));
}

#[test]
fn what_a_held_session_is_told_first_is_what_it_is_told_and_nothing_of_the_first_turn_of_a_session_is_owed_to_it() {
    // A session that its load tells nothing of is taken for one that was made and never spoken to, and its first words carry the note of a first turn (`resume_note.rs`): not one that the window holds
    // the rows of, which has had its turns.
    let mut talk = returning(load_only());
    answers_the_last_request(&mut talk);
    say(&mut talk, "While you were away: the lexer was changed.");
    assert_eq!(blocks_sent(&talk), [["While you were away: the lexer was changed."]], "{:?}", talk.sent_methods());
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "old");
}

#[test]
fn a_session_that_the_agent_will_not_open_is_replaced_by_a_new_one_and_the_thread_goes_on_with_no_word_of_it_here() {
    let mut talk = returning(load_only());
    let refused = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": refused, "error": {"code": -32603, "message": "no such session"}}));
    // Not the end, and no bad word: a new session is asked for, and the window finds out from the one it is told it has.
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/new"]);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. } | chat::Event::Over)), "{told:?}");
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "fresh-1"}}));
    let told = talk.heard();
    assert!(said_hello(&told, "fresh-1"), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Resumed { .. })), "a new session is not one that was gone back to: {told:?}");
    assert!(notes(&told).iter().all(|(text, _)| !text.contains("Started a new session")), "{told:?}");
    // It is a new session, and its first turn is owed what any first turn is: the note goes with the words, which are the whole brief.
    say(&mut talk, "The whole brief.");
    assert_eq!(blocks_sent(&talk), [[note_of(VendorId::Omp, ChatTools::None, TEXT), "The whole brief.".to_string()]]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "fresh-1");

    // What is today's, with no word of it, is the end that it was: the Thread says that there is no session and stays for the person to choose.
    let mut today = Talk::new(Options { resume: Some("old".into()), ..bare_thread_of("omp") });
    up_with(&mut today, load_only());
    let refused = last_id(&today);
    today.hears(json!({"jsonrpc": "2.0", "id": refused, "error": {"code": -32603, "message": "no such session"}}));
    assert_eq!(today.sent_methods(), ["initialize", "session/load"]);
    assert!(notes(&today.heard()).iter().any(|(text, bad)| *bad && text.starts_with("no session:")));
}

#[test]
fn an_agent_that_can_neither_load_nor_resume_begins_a_new_session_of_a_held_return_with_no_word_of_it_here() {
    let mut talk = returning(json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "fresh-2"}}));
    let told = talk.heard();
    assert!(said_hello(&told, "fresh-2"), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Resumed { .. })), "{told:?}");
    assert!(notes(&told).iter().all(|(text, _)| !text.contains("Started a new session")), "the window says so itself, in its own words: {told:?}");
    assert_eq!(talk.exit, None);
}

/// A new session of an agent whose session is `session`: up, and told no more than its handshake.
fn opened(options: Options, capabilities: Value, session: &str) -> Talk {
    let mut talk = Talk::new(options);
    up_with(&mut talk, capabilities);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": session}}));
    talk
}

/// A turn of the agent in `session`: it is asked `ask`, changes `file`, says `answer`, and the turn ends well.
fn turn(talk: &mut Talk, session: &str, ask: &str, file: &str, answer: &str) {
    say(talk, ask);
    in_session(talk, session, call(&format!("edit-{file}"), &format!("Edit {file}"), "edit", "completed"));
    in_session(talk, session, said(answer));
    finish(talk);
}

/// The rows of a pane, as the window keeps them from what the engine told: the rows that the switch carries are put as the window puts them, so that the note of the switch is one that the window made and
/// stays when the agent says it is up.
fn log_of(rows: Vec<Item>, told: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for row in rows {
        log.put(row);
    }
    for event in told {
        log.apply(event);
    }
    log
}

/// The order of events of a Thread that goes from one agent to another and back, as the window runs it: each agent's pane (a fake agent that the engine talks to), the stay that the Thread keeps
/// as the agent leaves, what each start is, and what the agent that is gone back to is asked for and is sent.
#[test]
fn a_thread_that_goes_from_one_agent_to_another_and_back_loads_the_first_ones_session_and_sends_it_only_the_others_rows() {
    let (first, second) = ("Claude Code", "Codex");
    let folder = "/work/project";
    let plain = || Options { name: None, ..chatty() };
    let mut visits = Visits::default();

    // The first agent: a new session, one turn that changed a file.
    let mut one = opened(plain(), load_only(), "a1");
    turn(&mut one, "a1", "fix the parser", "src/parser.rs", "The parser is fixed.");
    let one_log = log_of(Vec::new(), one.heard());
    assert_eq!(one_log.session.as_deref(), Some("a1"));
    assert!(one_log.items.iter().any(|row| matches!(row, Item::Tool(tool) if tool.title.contains("src/parser.rs"))), "{:?}", one_log.items);

    // The switch to the second agent, which was never in the Thread: a new session and the whole brief, as a switch always did.
    let seed = crate::chat_restart::seed_for_switch(&one_log.items);
    visits.leave(departure(first, one_log.session.as_deref(), &one_log.items, &seed.from, 1_797_171_000).expect("the first agent said something"));
    assert_eq!(start_for(second, &visits, true, |_| true, |_| true), Start::First);
    let whole = first_prompt(first, folder, Where::Inline("# Handoff brief\n\n## Goal\n\n> fix the parser\n"));
    let mut two = opened(plain(), load_only(), "b1");
    say(&mut two, &whole);
    in_session(&mut two, "b1", said("Ready."));
    finish(&mut two);
    turn(&mut two, "b1", "also the lexer", "src/lexer.rs", "The lexer is done.");
    let mut rows: Vec<Item> = seed.items.clone();
    rows.push(Item::Note { text: format!("{}Codex \u{b7} Full", crate::handoff::CONTINUED), bad: false });
    let two_log = log_of(rows, two.heard());
    assert_eq!(two_log.session.as_deref(), Some("b1"));
    assert!(two_log.items.iter().any(|row| matches!(row, Item::Tool(tool) if tool.title.contains("src/lexer.rs"))), "{:?}", two_log.items);

    // The switch back: the second agent leaves, and the first is in the Thread with a session whose file is there and whose rows stand where it left them.
    let rows_now = two_log.items.to_vec();
    let seed_back = crate::chat_restart::seed_for_switch(&rows_now);
    visits.leave(departure(second, two_log.session.as_deref(), &rows_now, &seed_back.from, 1_797_174_600).expect("the second agent said something"));
    let start = start_for(first, &visits, true, |id| id == "a1" || id == "b1", |visit| rows_match(&rows_now, visit));
    let Start::Back(visit) = start else { panic!("the third start goes back to the first agent's session: {start:?}") };
    assert_eq!(visit.session.as_deref(), Some("a1"));

    // What it is told is the second agent's rows and files, and none of its own.
    let news = unseen(&rows_now, visit.seen);
    let touched = visits.touched_since(visit.seen);
    assert_eq!(touched, ["src/lexer.rs".to_string()]);
    let origin = Origin { product: second.into(), session: two_log.session.clone(), folder: folder.into(), branch: None };
    let brief = delta_markdown(origin, &news, &touched, false, DEFAULT_LIMIT).expect("the second agent did something");
    let prompt = first_prompt_back(second, folder, Where::Inline(&brief));
    for must in ["also the lexer", "The lexer is done.", "src/lexer.rs", "session b1"] {
        assert!(prompt.contains(must), "{must}: {prompt}");
    }
    for must_not in ["fix the parser", "The parser is fixed.", "src/parser.rs", "# Handoff brief\n\n## Goal"] {
        assert!(!prompt.contains(must_not), "{must_not}: {prompt}");
    }
    assert_eq!(carried_from(&prompt).map(|carried| carried.from).as_deref(), Some(second));

    // The third start: the agent is asked for its own session, by the id the record has, and tells the window nothing of it that the window holds.
    let mut three = Talk::new(Options { name: None, ..held_options("a1") });
    up_with(&mut three, load_only());
    assert_eq!(three.sent_methods(), ["initialize", "session/load"]);
    assert_eq!(three.sent[1]["params"]["sessionId"], "a1");
    in_session(&mut three, "a1", user_said("m1", "fix the parser"));
    in_session(&mut three, "a1", call("t1", "Edit src/parser.rs", "edit", "completed"));
    in_session(&mut three, "a1", said("The parser is fixed."));
    answers_the_last_request(&mut three);
    let told = three.heard();
    assert!(said_hello(&told, "a1"), "{told:?}");
    assert_eq!(told_rows(&told), 0, "{told:?}");
    // And what it is sent is the brief of the second agent's rows, in its own session, once.
    say(&mut three, &prompt);
    assert_eq!(prompts_sent(&three), [prompt]);
    assert_eq!(three.sent.last().unwrap()["params"]["sessionId"], "a1");
}
