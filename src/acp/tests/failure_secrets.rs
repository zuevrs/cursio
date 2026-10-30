//! What an agent printed on its error output is shown in the card of a failure and is saved with the Thread (`Engine::fatal`: the last six lines of
//! it, and the first of it in the words of an end before a session), and a line of it may hold a key (b437, `fix146`; T3 Code #24015, #23313 and
//! #24698: the card of a failed start showed the API key that the agent had echoed). The lines pass through the redaction of a report
//! (`report::redact`) when they are kept, so that no note, no word of the agent's state and no row of the screen holds what a key is made of, and
//! the line still says what the agent printed around the key.

use super::*;

/// The body of a key that the lines below hold: what no text of the failure may hold. It is made of capitals and digits, so that it is the shape
/// of a key for every service in the list and for no word.
const BODY: &str = "Q7ZK4M2XJ9PV5BTW8NHC3RDY6LFA1GSE";

/// Everything that a window and a terminal were told, as one text to look for a key in.
fn all_told(talk: &mut Talk) -> String {
    let told = talk.heard();
    format!("{told:?}\n{}\n{:?}", talk.screen, talk.told)
}

#[test]
fn an_api_key_in_the_last_lines_of_a_failed_agent_is_in_no_note_and_no_row() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.ev(Ev::Log(format!("ANTHROPIC_API_KEY=sk-ant-api03-{BODY}")));
    talk.ev(Ev::Log("Error: 401 invalid x-api-key".into()));
    talk.ev(Ev::Gone(Some(1)));
    let plain = talk.plain();
    let told = talk.heard();
    let everything = format!("{told:?}\n{}\n{:?}", talk.screen, talk.told);
    assert!(!everything.contains(BODY), "the key is in what the window and the terminal were told: {everything}");
    // The card still says what the agent printed: the name, that something was there, and the line after it.
    assert!(plain.contains("ANTHROPIC_API_KEY=<removed>") && plain.contains("Error: 401 invalid x-api-key"), "{plain}");
    let note = told.iter().find_map(|event| match event {
        chat::Event::Note { text, bad: false } => Some(text.clone()),
        _ => None,
    });
    let note = note.expect("the last lines of the agent are a note of the Thread");
    assert!(note.contains("ANTHROPIC_API_KEY=<removed>") && !note.contains("sk-ant-"), "{note}");
}

#[test]
fn a_key_in_the_first_line_of_an_agent_that_ended_before_a_session_is_not_in_the_words_of_its_end() {
    let mut talk = Talk::new(Options { chat: true, ..options(true) });
    talk.ev(Ev::Start);
    talk.ev(Ev::Log(format!("Error: invalid x-api-key sk-ant-api03-{BODY}")));
    talk.ev(Ev::Gone(Some(1)));
    let plain = talk.plain();
    assert!(plain.contains("the first it printed was: Error: invalid x-api-key <removed>"), "{plain}");
    let everything = all_told(&mut talk);
    assert!(!everything.contains(BODY), "the key is in the words of the end, or in what the pane's state says: {everything}");
}

/// The lines that agents and their services print with a key in them: each is a line of the error output of a failed start, and none may reach a
/// Thread with its key. The key is `BODY` after the prefix that its service gives it.
fn lines_with_a_key() -> Vec<(&'static str, String)> {
    vec![
        ("Claude Code, the variable", format!("ANTHROPIC_API_KEY=sk-ant-api03-{BODY}")),
        ("Claude Code, a sign-in token", format!("CLAUDE_CODE_OAUTH_TOKEN=sk-ant-oat01-{BODY}")),
        ("Claude Code, the service's own words", format!("401 {{\"error\":\"invalid x-api-key\"}} sk-ant-api03-{BODY}")),
        ("Codex, the variable", format!("OPENAI_API_KEY=sk-proj-{BODY}")),
        ("Codex, the service's own words", format!("Incorrect API key provided: sk-proj-{BODY}.")),
        ("Gemini, the variable", format!("GEMINI_API_KEY=AIzaSy{BODY}x")),
        ("Gemini, the service's own words", format!("API key not valid. key=AIzaSy{BODY}x, try another")),
        ("Cursor Agent, the variable", format!("CURSOR_API_KEY=crsr_{BODY}")),
        ("Cursor Agent, in a header", format!("authorization: Bearer crsr_{BODY}")),
        ("Grok, the variable", format!("XAI_API_KEY=xai-{BODY}")),
        ("dsh and the others, a name of the person's own", format!("DEEPSEEK_API_KEY=sk-{BODY}")),
        ("OpenCode and omp through a router", format!("OPENROUTER_API_KEY=sk-or-v1-{BODY}")),
        ("Pi through a provider", format!("GROQ_API_KEY=gsk_{BODY}")),
        ("a token in the address of a place", format!("fatal: unable to access 'https://user:{BODY}@git.example.com/repo.git/'")),
        ("a web token", format!("session eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.{BODY}")),
    ]
}

#[test]
fn a_key_of_each_agent_is_taken_out_wherever_the_line_holds_it() {
    let mut missed: Vec<String> = Vec::new();
    for (who, line) in lines_with_a_key() {
        for up in [true, false] {
            let mut talk = Talk::new(Options { chat: true, prompt: up.then(|| "go".to_string()), ..options(true) });
            if up {
                talk.up();
            } else {
                talk.ev(Ev::Start);
            }
            talk.ev(Ev::Log(line.clone()));
            talk.ev(Ev::Gone(Some(1)));
            if all_told(&mut talk).contains(BODY) {
                missed.push(format!("{who} ({}): {line}", if up { "in a session" } else { "before one" }));
            }
        }
    }
    assert!(missed.is_empty(), "{} lines reached the Thread with their key:\n{}", missed.len(), missed.join("\n"));
}

#[test]
fn the_lines_that_hold_no_key_are_shown_as_the_agent_printed_them() {
    let lines = [
        "Error: no API key",
        "node:internal/process: EPERM: operation not permitted, uv_cwd",
        "    at frame 3 (node:internal/modules/cjs/loader:1228:14)",
        "error: commit 5d41402abc4b2a76b9719d911017c592e2e31 is not in /Users/someone/work/app (12 files, 3 tries)",
        "warning: key = ctrl-alt-c is bound twice in ~/.config/cursio/config.toml",
        "request id req_01HZX failed with 502 after 3 tries",
    ];
    let mut talk = Talk::new(Options { width: 300, ..options(true) });
    talk.ev(Ev::Start);
    for line in lines {
        talk.ev(Ev::Log(line.into()));
    }
    talk.ev(Ev::Gone(Some(1)));
    let plain = talk.plain();
    for line in &lines[lines.len() - 6..] {
        assert!(plain.contains(line.trim()), "{line:?} was changed: {plain}");
    }
}
