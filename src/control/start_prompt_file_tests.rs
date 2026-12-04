//! What `cursio agent start --prompt` does with the first message of a Thread (`start_prompt`): it goes WITH the start, in a file that the line which
//! starts the Thread names, and the call is done as soon as the pane is there, so that a Manager whose tool calls run one after the other does not pay a
//! whole start for each helper. Here are the decision, the line, the file and the guard on the server's build; that the Thread says the message as its
//! first turn is `acp::tests::prompt_file`.

use super::*;
use crate::os_socket::Stream as UnixStream;
use crate::wire::{VERSION, control, read_raw};
use std::io::Write as _;

const THREAD_LINE: &str = "\"$CURSIO_BIN\" acp --name \"omp\" -- omp acp";

/// A line to a stand-in server that greets as a server of this `build` does and then says nothing.
fn line_of_build(build: Option<&str>) -> Line {
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let build = build.map(str::to_string);
    std::thread::spawn(move || {
        let mut stream = server_stream;
        let mut hello = std::io::BufReader::new(stream.try_clone().unwrap());
        let _ = read_raw(&mut hello);
        let welcome = Reply::Welcome {
            version: VERSION,
            server_id: 7,
            pid: 1,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: false,
            manager: true,
            wake: None,
            park: true,
            reads: Vec::new(),
            build,
        };
        let _ = stream.write_all(&control(&welcome));
        let mut rest = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stream, &mut rest);
    });
    Line::over(client_stream).unwrap()
}

/// A line to a real server of this process that has a Manager, pane 1, which is a Thread.
fn line_to_a_server_with_a_manager() -> Line {
    let server = crate::server::Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("omp"));
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    std::thread::spawn(move || server.serve(server_stream));
    Line::over(client_stream).unwrap()
}

fn request_for(command: &str) -> Launch {
    Launch { input: Some(format!("{command}\r")), parent_pane: Some(1), ..Launch::default() }
}

#[test]
fn the_prompt_goes_with_the_start_of_a_thread_that_nothing_else_asks_to_wait_for() {
    // A Thread, on this computer, by the build that is running, with nothing to be refused and no answer to wait for.
    assert_eq!(prompt_goes_with_the_start(true, false, false, "review the diff", true, true), cfg!(not(windows)));
    assert!(!prompt_goes_with_the_start(false, false, false, "review the diff", true, true), "a program in its own screen is typed to");
    assert!(!prompt_goes_with_the_start(true, true, false, "review the diff", true, true), "a model, effort or mode may be refused: that is the answer");
    assert!(!prompt_goes_with_the_start(true, false, true, "review the diff", true, true), "--wait waits for the answer, which has the way it always had");
    assert!(!prompt_goes_with_the_start(true, false, false, "review the diff", false, true), "another computer has no file of this one's");
    assert!(!prompt_goes_with_the_start(true, false, false, "review the diff", true, false), "a server of another build may not read the flag");
}

#[test]
fn a_prompt_with_no_words_or_a_command_for_the_thread_is_typed_as_it_always_was() {
    assert!(!prompt_goes_with_the_start(true, false, false, "", true, true));
    assert!(!prompt_goes_with_the_start(true, false, false, " \n ", true, true));
    // The Thread's field reads a slash as a command of its own: only typing it there says it so.
    assert!(!prompt_goes_with_the_start(true, false, false, "/compact", true, true));
    assert!(!prompt_goes_with_the_start(true, false, false, "  /review the diff", true, true));
    // A slash further in is a path in a sentence.
    assert_eq!(prompt_goes_with_the_start(true, false, false, "read /etc/hosts and say what it is", true, true), cfg!(not(windows)));
}

#[test]
fn the_flag_goes_among_cursios_own_words_and_the_agent_after_the_dashes_is_found_as_before() {
    let file = std::path::Path::new("/tmp/cursio-data/start-prompts/1-2-3.txt");
    let typed = with_prompt_file(THREAD_LINE, file).unwrap();
    assert_eq!(typed, "\"$CURSIO_BIN\" acp --name \"omp\" --prompt-file /tmp/cursio-data/start-prompts/1-2-3.txt -- omp acp");
    assert_eq!(crate::agents::acp_command_of(&typed), Some("omp acp"));
    assert_eq!(crate::agents::form_of(&typed), crate::agents::Form::Chat);
    // A model is a flag of the same kind and keeps its place before it.
    let with_model = with_prompt_file("\"$CURSIO_BIN\" acp --name \"omp\" --model x -- omp acp", file).unwrap();
    assert!(with_model.contains("--model x --prompt-file /tmp/cursio-data/start-prompts/1-2-3.txt -- omp acp"), "{with_model}");
}

#[test]
fn a_folder_with_a_space_in_it_is_one_word_of_the_line() {
    let file = std::path::Path::new("/Users/me/Library/Application Support/Cursio/start-prompts/1-2-3.txt");
    let typed = with_prompt_file(THREAD_LINE, file).unwrap();
    assert!(typed.contains("--prompt-file '/Users/me/Library/Application Support/Cursio/start-prompts/1-2-3.txt' -- omp acp"), "{typed}");
    assert_eq!(crate::agents::acp_command_of(&typed), Some("omp acp"));
}

#[test]
fn a_path_that_could_not_stay_one_word_is_not_put_in_a_line_and_nor_is_one_in_a_line_with_no_place() {
    for odd in ["/tmp/it's/1.txt", "/tmp/a\"b/1.txt", "/tmp/a\\b/1.txt", "/tmp/a\nb/1.txt", "/tmp/a -- b/1.txt"] {
        assert_eq!(with_prompt_file(THREAD_LINE, std::path::Path::new(odd)), None, "{odd:?}");
    }
    // Not a Thread's line: there is no ` -- ` that begins an agent's own words.
    assert_eq!(with_prompt_file("omp", std::path::Path::new("/tmp/1.txt")), None);
}

#[test]
fn a_thread_started_again_from_the_line_of_one_that_had_a_first_message_is_started_without_it() {
    // The file is gone once the first Thread read it: the fresh one has no message, and must not be told to read what is not there.
    let typed = with_prompt_file(THREAD_LINE, std::path::Path::new("/tmp/cursio-data/start-prompts/1-2-3.txt")).unwrap();
    assert_eq!(crate::agents::fresh_chat_command(&typed).as_deref(), Some(THREAD_LINE));
    let quoted = with_prompt_file(THREAD_LINE, std::path::Path::new("/Users/me/Application Support/1-2-3.txt")).unwrap();
    assert_eq!(crate::agents::fresh_chat_command(&quoted).as_deref(), Some(THREAD_LINE));
}

// Not on Windows, for the reason that `a_prompt_from_no_pane_is_saved_as_it_was_said` has below: a message does not go in a file there.
#[cfg(not(windows))]
#[test]
fn the_message_is_saved_with_the_senders_mark_and_only_the_flag_is_typed_so_a_long_one_is_no_trouble() {
    let mut line = line_to_a_server_with_a_manager();
    let mut request = request_for(THREAD_LINE);
    let long = format!("review the diff, \"carefully\", it's long\n{}", "word ".repeat(20_000));
    let file = put_prompt_in_start(&mut line, &mut request, THREAD_LINE, &long, Some(1)).expect("the message is saved");
    let saved = std::fs::read_to_string(&file).unwrap();
    assert_eq!(saved, format!("[cursio: from pane 1 (pane-1)] {long}"), "what is typed to an agent's Thread says who sent it");
    let typed = request.input.as_deref().unwrap();
    assert!(typed.starts_with("\"$CURSIO_BIN\" acp --name \"omp\" --prompt-file ") && typed.ends_with(" -- omp acp\r"), "{typed}");
    assert!(typed.len() < crate::handoff::MOST_TYPED_LINE, "the line holds the path and not the words: {} bytes", typed.len());
    assert_eq!(file.parent(), Some(crate::start_prompt::folder().as_path()));
    crate::start_prompt::discard(&file);
}

// Not on Windows: the message does not go in a file there. `prompt_goes_with_the_start` is off for it, and `with_prompt_file` refuses a path with a `\` (the line is a
// shell's, where a `\` quotes), so no path of a Windows is one that the flag can name; a test that saves a message and reads it back would end at its `expect`
// (this one, and `the_message_is_saved_with_the_senders_mark_...` above). The Windows has its own test below.
#[cfg(not(windows))]
#[test]
fn a_prompt_from_no_pane_is_saved_as_it_was_said() {
    let mut line = line_to_a_server_with_a_manager();
    let mut request = request_for(THREAD_LINE);
    let file = put_prompt_in_start(&mut line, &mut request, THREAD_LINE, "review the diff", None).expect("the message is saved");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "review the diff", "a command run by hand is no pane's word");
    crate::start_prompt::discard(&file);
}

/// What a Windows does in place of the two tests that save the message: it is saved, its path is refused by the line (a `\`), the file is taken away and the line is as it was.
#[cfg(windows)]
#[test]
fn on_windows_the_message_is_not_carried_in_a_file_and_the_line_is_as_it_was() {
    // The reason: a file of the folder of the messages is a path of the system, with a `\` in it, and the line has no place for one.
    let place = crate::start_prompt::folder().join("1-2-3.txt");
    assert_eq!(with_prompt_file(THREAD_LINE, &place), None, "{}", place.display());
    let mut line = line_to_a_server_with_a_manager();
    let mut request = request_for(THREAD_LINE);
    assert_eq!(put_prompt_in_start(&mut line, &mut request, THREAD_LINE, "review the diff", None), None);
    assert_eq!(request.input.as_deref(), Some(format!("{THREAD_LINE}\r").as_str()), "the line is as it was");
}

#[test]
fn a_line_with_no_place_for_the_flag_keeps_the_old_way_and_leaves_no_file_to_be_forgotten() {
    let mut line = line_to_a_server_with_a_manager();
    let mut request = request_for("omp");
    assert_eq!(put_prompt_in_start(&mut line, &mut request, "omp", "review the diff", Some(1)), None);
    assert_eq!(request.input.as_deref(), Some("omp\r"), "the line is as it was");
}

#[test]
fn a_prompt_that_was_not_taken_away_by_a_refused_start_is_discarded() {
    let file = crate::start_prompt::save("nobody will read this").unwrap();
    assert!(file.exists());
    discard_prompt_file(Some(&file));
    assert!(!file.exists());
    discard_prompt_file(None);
}

#[test]
fn only_a_server_of_the_same_build_is_taken_to_read_the_flag() {
    assert!(line_of_build(Some(env!("CURSIO_BUILD"))).same_build());
    assert!(!line_of_build(Some("another-build")).same_build(), "a server that was started by an older build");
    assert!(!line_of_build(None).same_build(), "a server that does not say its build");
}
