//! `cursio acp --prompt-file FILE`: the first message of a Thread that `cursio agent start` saved for it (`start_prompt`). It is read when the
//! line is parsed and taken as `--prompt` is, so the Thread says it as its first turn the moment its session is ready, and the file is gone. No
//! agent runs: the frames are the stand-in's.

use super::*;

fn args_with_file(file: &std::path::Path, rest: &str) -> Vec<String> {
    let mut args = vec!["--name".to_string(), "omp".to_string(), "--prompt-file".to_string(), file.display().to_string()];
    args.extend(rest.split_whitespace().map(String::from));
    args
}

#[test]
fn a_prompt_file_is_the_first_message_and_is_taken_away_once_it_is_read() {
    let text = "[cursio: from pane 3 (lead)] review the diff\nand say what\u{2019}s \"wrong\"";
    let file = crate::start_prompt::save(text).unwrap();
    let options = parse_args(&args_with_file(&file, "-- omp acp"), false, false, 80).unwrap();
    assert_eq!(options.prompt.as_deref(), Some(text));
    assert!(!file.exists(), "the message is read once");
}

#[test]
fn a_thread_that_was_given_its_first_message_in_a_file_says_it_when_its_session_is_ready() {
    let file = crate::start_prompt::save("check the build").unwrap();
    let parsed = parse_args(&args_with_file(&file, "-- omp acp"), false, false, 80).unwrap();
    let mut talk = Talk::new(Options { prompt: parsed.prompt, ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": { "protocolVersion": PROTOCOL, "agentInfo": { "name": "omp", "title": "omp" } }
    }));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({ "jsonrpc": "2.0", "id": 2, "result": { "sessionId": "sess-1" } }));
    assert_eq!(talk.sent[2]["method"], "session/prompt", "{:?}", talk.sent);
    assert_eq!(talk.sent[2]["params"]["prompt"][0]["text"], "check the build");
}

#[test]
fn a_prompt_and_a_prompt_file_together_are_refused_and_the_file_is_left_where_it_is() {
    let file = crate::start_prompt::save("from the file").unwrap();
    let mut args = args_with_file(&file, "--prompt from-the-line -- omp acp");
    let said = parse_args(&args, false, false, 80).unwrap_err();
    assert!(said.contains("--prompt and --prompt-file"), "{said}");
    assert!(file.exists(), "a refused line reads nothing and takes nothing away");
    // Each alone is fine, and the order of the two on the line does not matter.
    args.retain(|word| word != "--prompt" && word != "from-the-line");
    assert_eq!(parse_args(&args, false, false, 80).unwrap().prompt.as_deref(), Some("from the file"));
}

#[test]
fn a_file_that_is_no_saved_message_is_refused_in_words_and_not_read() {
    let stranger = std::env::temp_dir().join(format!("cursio-prompt-file-stranger-{}.txt", std::process::id()));
    std::fs::write(&stranger, "not a message of the Thread").unwrap();
    let said = parse_args(&args_with_file(&stranger, "-- omp acp"), false, false, 80).unwrap_err();
    assert!(said.contains("is not a first message that Cursio saved"), "{said}");
    assert!(stranger.exists(), "a file of another place is never removed");
    let _ = std::fs::remove_file(&stranger);
}

#[test]
fn a_prompt_file_with_no_file_after_it_says_what_it_wants() {
    let said = parse_args(&["--prompt-file".to_string()], false, false, 80).unwrap_err();
    assert!(said.contains("--prompt-file"), "{said}");
}
