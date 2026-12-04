//! The real words of a failed load, as six agents said them when they were asked for a session that is not there (`real_checks_2026-10-29.md`, C14,
//! the id `00000000-0000-4000-8000-00000000c014`), put through what the card of a Thread that did not open reads: the reason without the name of
//! the code and without the id, and behind `Details` only what a person can use. Three of the agents print noise after their failure as a second
//! quiet note (Claude Code's adapter its debug lines, pi and OpenCode the tail of an object that they dumped), and no one of those lines is a
//! thing to read. The words are strings in a table: no agent is run, and none is needed.

use super::*;
use crate::chat::Event;
use crate::testkit::thread_states::describe;

const ID: &str = "00000000-0000-4000-8000-00000000c014";

/// One agent's failure as the Thread is told it: the note that the engine makes of the answer to `session/load` (`no session: ...`), what the program
/// printed after it as a second quiet note (none where it printed nothing), and what a person reads.
struct Case {
    agent: &'static str,
    said: String,
    printed: Option<String>,
    /// What `failure_words` makes of the note: the reason, with no code's name and no id.
    reason: &'static str,
    /// What the card says as its one line.
    card: &'static str,
    /// What the failure keeps of the second note: its lines with the noise taken out.
    kept: Vec<&'static str>,
    /// What stands behind `Details`, in order: the program's own words where the card's line says them in other words, then `kept`.
    behind: Vec<&'static str>,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            agent: "Codex",
            said: format!("no session: Internal error (no rollout found for thread id {ID})"),
            printed: None,
            reason: "no rollout found for thread id",
            // MENDED to the new fact (`errors_form`): the card's line is the window's own sentence for a session that the agent no longer has, and the agent's
            // own words are behind `Details` (they were the line, as a first sentence).
            card: "The agent no longer has the earlier messages",
            kept: vec![],
            behind: vec!["no rollout found for thread id"],
        },
        Case {
            agent: "Claude Code",
            said: "no session: Resource not found".to_string(),
            printed: Some(format!(
                "[session/create] sessionId={ID} phase=settings durationMs=12 cwd=/tmp/proj\n[session/create] sessionId={ID} phase=mcp durationMs=3 servers=1"
            )),
            reason: "Resource not found",
            // MENDED likewise: `Resource not found` is how an agent says a session that it has not got, a row of the table, so the line is the window's own sentence and the
            // agent's words are behind `Details`.
            card: "The agent no longer has the earlier messages",
            kept: vec![],
            behind: vec!["Resource not found"],
        },
        Case {
            agent: "pi",
            said: format!("no session: Invalid params (Unknown sessionId: {ID})"),
            printed: Some(format!(" }}\n}} {{\n code: -32602,\n message: 'Invalid params',\n data: 'Unknown sessionId: {ID}'\n}}")),
            reason: "Unknown sessionId",
            card: "The agent no longer has the earlier messages",
            kept: vec!["message: 'Invalid params',", "data: 'Unknown sessionId: 00000000-0000-4000-8000-00000000c014'"],
            behind: vec!["Unknown sessionId", "message: 'Invalid params',", "data: 'Unknown sessionId: 00000000-0000-4000-8000-00000000c014'"],
        },
        Case {
            agent: "OpenCode",
            said: "no session: Internal error: OpenCode service failure".to_string(),
            printed: Some("code: -32603,\n message: \"Internal error: OpenCode service failure\",\n data: {\n service: \"session\",\n },\n}".to_string()),
            reason: "OpenCode service failure",
            // MENDED likewise: its words are the first line behind `Details`, before what it printed.
            card: "The agent stopped with an error",
            kept: vec!["message: \"Internal error: OpenCode service failure\",", "service: \"session\","],
            behind: vec!["OpenCode service failure", "message: \"Internal error: OpenCode service failure\",", "service: \"session\","],
        },
        Case {
            agent: "Cursor Agent",
            said: format!("no session: Invalid params (Session \"{ID}\" not found)"),
            printed: None,
            reason: "Session not found",
            card: "The agent no longer has the earlier messages",
            kept: vec![],
            behind: vec!["Session not found"],
        },
        Case {
            agent: "dsh",
            said: format!("no session: Invalid params: session is not resumable: {ID}"),
            printed: None,
            reason: "session is not resumable",
            // MENDED likewise: a session that the agent will not go back to is one that it could not load, and its words are behind `Details`.
            card: "The agent could not load the earlier messages",
            kept: vec![],
            behind: vec!["session is not resumable"],
        },
    ]
}

/// The Thread as the window has it a moment after the load failed: the program said it is going back to the session, then the failure, then
/// (for three of them) the second note, then it was over.
fn thread_of(case: &Case) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events_of(case) {
        log.apply(event);
    }
    log
}

/// What the program tells, in the order it tells it.
fn events_of(case: &Case) -> Vec<Event> {
    let mut told = vec![Event::Hello { who: case.agent.into(), cwd: "~/work".into(), ready: false, session: Some(ID.to_string()) }];
    told.push(Event::Note { text: case.said.clone(), bad: true });
    told.extend(case.printed.iter().map(|text| Event::Note { text: text.clone(), bad: false }));
    told.push(Event::Over);
    told
}

/// Whether a line is one that no person can use: only brackets, a debug line of an adapter, or the first fields of a dumped error object.
fn is_junk(line: &str) -> bool {
    let line = line.trim();
    line.chars().all(|ch| ch.is_whitespace() || "{}[]()".contains(ch) || ch == ',')
        || line.starts_with("[session/")
        || line.starts_with("code: -32")
        || line.starts_with("data: {")
}

#[test]
fn the_reason_of_each_of_the_six_agents_is_said_without_the_name_of_the_code_and_without_the_id() {
    for case in cases() {
        assert_eq!(failure_words(&case.said, Some(ID)), case.reason, "{}", case.agent);
        let State::Failed { words, .. } = state_of(&thread_of(&case), None, false) else { panic!("{}: not a failure", case.agent) };
        assert_eq!(words, case.reason, "{}: what the card is given", case.agent);
        assert!(!words.contains(ID), "{}: the id is what the card is about already: {words}", case.agent);
        for name in CODE_NAMES {
            assert!(!words.to_ascii_lowercase().contains(&name.to_ascii_lowercase()), "{}: the name of a code in {words:?}", case.agent);
        }
    }
}

#[test]
fn the_card_says_one_plain_line_for_each_and_it_is_the_windows_own_whatever_the_agent_said() {
    for case in cases() {
        assert_eq!(plain_error(case.reason).line, case.card, "{}", case.agent);
    }
}

#[test]
fn behind_details_is_what_the_program_said_that_a_person_can_use_and_none_of_the_noise_around_it() {
    for case in cases() {
        let State::Failed { words, details } = state_of(&thread_of(&case), None, false) else { panic!("{}: not a failure", case.agent) };
        assert_eq!(details, case.kept, "{}: what the failure keeps of what was printed", case.agent);
        let shown = detail_lines(&words, &details);
        assert_eq!(shown, case.behind, "{}: what stands behind Details", case.agent);
        for line in &shown {
            assert!(!is_junk(line), "{}: a line that is noise stands behind Details: {line:?}", case.agent);
        }
    }
}

#[test]
fn a_card_with_no_line_left_behind_details_counts_none_and_has_no_details() {
    // MENDED to the new fact: the words of none of the six agents are a line of the window's own any more, so each has them behind `Details`. A card that has
    // nothing behind it is one whose reason is the engine's own sentence, which the line says as it was written (`errors_form::OWN`), and Claude Code's
    // debug lines after it are noise.
    let case = Case {
        agent: "Claude Code",
        said: "no session: it stopped before it was up".to_string(),
        printed: Some(format!("[session/create] sessionId={ID} phase=settings durationMs=12 cwd=/tmp/proj")),
        reason: "it stopped before it was up",
        card: "It stopped before it was up",
        kept: vec![],
        behind: vec![],
    };
    assert!(cases().iter().all(|other| !other.behind.is_empty()), "no one of the six agents has a card that says all of it");
    let state = state_of(&thread_of(&case), None, false);
    let described = describe(&state, case.agent);
    assert!(described.ends_with("[0 lines]"), "{}: {described}", case.agent);
    assert!(described.contains(case.card), "{described}");
    let State::Failed { words, details } = state else { panic!("{}: not a failure", case.agent) };
    assert!(detail_lines(&words, &details).is_empty(), "{}", case.agent);
}

#[test]
fn the_noise_is_cut_by_its_shape_and_the_words_of_a_dump_stay() {
    for noise in ["}", " } ", "} {", "},", "{", "[", "]", ")", "[session/create] sessionId=s1 phase=settings durationMs=12 ...", "[session/load] sessionId=s1", "code: -32602,", "code:-32603", "data: {", "data:{"] {
        assert!(is_noise(noise), "{noise:?}");
    }
    for words in [
        "message: 'Invalid params',",
        "data: 'Unknown sessionId: s1'",
        "service: \"session\",",
        "at open (adapter.js:12:3)",
        "ECONNRESET: socket hang up",
        "code: ENOENT",
        "[warn] a line in brackets that is not a debug line of a session",
        "{\"error\":\"x\"}",
    ] {
        assert!(!is_noise(words), "{words:?}");
    }
}

#[test]
fn the_names_of_the_codes_come_off_in_both_shapes_and_a_name_that_stands_alone_stays() {
    for (said, reason) in [
        ("no session: Parse error (bad json)", "bad json"),
        ("no session: Invalid request (no id)", "no id"),
        ("no session: Method not found: session/resume", "session/resume"),
        ("no session: invalid params: nope", "nope"),
        ("no session: INTERNAL ERROR (it broke)", "it broke"),
        ("no session: Internal error", "Internal error"),
        ("no session: Invalid params:", "Invalid params:"),
        ("no session: Internal errors are rare", "Internal errors are rare"),
        ("no session: Resource not found", "Resource not found"),
    ] {
        assert_eq!(failure_words(said, None), reason, "{said}");
    }
}

#[test]
fn an_id_in_quotes_goes_wherever_it_stands_and_the_words_around_it_close_up() {
    assert_eq!(failure_words("no session: Session \"s-1\" not found", Some("s-1")), "Session not found");
    assert_eq!(failure_words("no session: Session 's-1' not found", Some("s-1")), "Session not found");
    assert_eq!(failure_words("no session: \"s-1\" is not there", Some("s-1")), "is not there");
    assert_eq!(failure_words("no session: Session \"other\" not found", Some("s-1")), "Session \"other\" not found", "another id is not this session's");
}

#[test]
fn omps_failed_resume_of_a_session_that_it_began_anew_reads_like_the_six() {
    // What the engine says when omp's own protocol answers a resume with a session of another id (`acp/tests/omp_resume_new.rs`): the card's
    // sentence is the one of Cursor Agent's and pi's, and what omp said is behind `Details`, as theirs is.
    let case = Case {
        agent: "omp",
        said: format!("no session: omp does not have the session {ID}"),
        printed: None,
        reason: "omp does not have the session",
        card: "The agent no longer has the earlier messages",
        kept: vec![],
        behind: vec!["omp does not have the session"],
    };
    assert_eq!(failure_words(&case.said, Some(ID)), case.reason);
    let state = state_of(&thread_of(&case), None, false);
    assert_eq!(plain_error(case.reason).line, case.card);
    let State::Failed { words, details } = state else { panic!("not a failure") };
    assert_eq!(words, case.reason);
    assert_eq!(details, case.kept);
    assert_eq!(detail_lines(&words, &details), case.behind);
}
