//! `cursio events` as the command line holds it: what a line asks and what it refuses (with the kinds that there are), the words and the JSON that an event is printed as (and that every kind of it keeps the shape file), what it does with
//! a server that hangs up, one that refuses and one that is older, and the real server of this build over a socket pair. No agent runs: the news comes from a hand-made server, or from the test panes of the real one.

use super::*;
use crate::os_socket::Stream as UnixStream;
use crate::testkit::shapes::conforms;
use crate::wire::{Incoming, VERSION, control, read_raw};
use std::io::Write as _;
use std::sync::mpsc;
use std::time::Duration;

/// The shape that the contract tests hold `cursio events --json` to (`cli_contract_tests/shapes_tests.rs` says that it has one).
pub(super) fn shape() -> Value {
    serde_json::from_str(include_str!("../../../../src/cli_contract_tests/shapes/events.json")).expect("the shape file of events is JSON")
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

fn asked(line: &str) -> Asked {
    read(&words(line)).unwrap_or_else(|why| panic!("{line}: {why}"))
}

fn refused_with(line: &str) -> String {
    read(&words(line)).expect_err(line)
}

/// An event with everything that one can have, of the kind `kind`.
pub(super) fn event(kind: EventKind) -> PaneEvent {
    PaneEvent {
        kind,
        pane: 3,
        name: Some("worker".into()),
        program: "claude".into(),
        folder: Some("/srv/app".into()),
        title: Some("fix the build".into()),
        state: Some(AgentState::Working),
        message: Some("reading".into()),
        exited: matches!(kind, EventKind::Exited).then_some(3),
        parent: Some(1),
        manager: false,
        tab: None,
        lost: None,
    }
}

/// An event that says as little as one can.
pub(super) fn bare(kind: EventKind) -> PaneEvent {
    PaneEvent { kind, pane: 9, name: None, program: String::new(), folder: None, title: None, state: None, message: None, exited: None, parent: None, manager: false, tab: None, lost: None }
}

// ---- what a line asks -----------------------------------------------------------------------------------------------------------

#[test]
fn a_line_asks_for_json_some_panes_and_some_kinds_and_nothing_else() {
    assert_eq!(asked(""), Asked { json: false, panes: Vec::new(), kinds: Vec::new() }, "no word asks for everything, in words");
    assert_eq!(asked("--json"), Asked { json: true, panes: Vec::new(), kinds: Vec::new() });
    assert_eq!(asked("--pane 3 --pane 5 --pane 3").panes, [3, 5], "a pane each time it is said, once, in the order given");
    assert_eq!(asked("--pane 3,5 --pane=7").panes, [3, 5, 7], "or several with commas, or with an equals sign");
    assert_eq!(asked("--kind bell --kind state").kinds, [EventKind::Bell, EventKind::State]);
    assert_eq!(asked("--kind bell,title,BELL").kinds, [EventKind::Bell, EventKind::Title], "in any case, and once");
    assert_eq!(asked("--json --pane 2 --kind=exited --kind gone"), Asked { json: true, panes: vec![2], kinds: vec![EventKind::Exited, EventKind::Gone] });
}

#[test]
fn a_line_that_asks_for_what_there_is_not_is_refused_in_words_that_say_what_there_is() {
    for flag in ["--pane", "--kind"] {
        assert!(refused_with(flag).contains("wants a value"), "{flag}: {}", refused_with(flag));
    }
    let name = refused_with("--pane worker");
    assert!(name.contains("number of a pane") && name.contains("`worker`"), "a pane is its number here, as `cursio ps` says it: {name}");
    assert!(refused_with("--pane -3").contains("`-3`"));
    assert!(refused_with("--pane 3,").contains("number of a pane"), "a comma with nothing after it");
    assert!(refused_with("--pane 99999999999").contains("number of a pane"), "a number that is no pane's");

    let kind = refused_with("--kind frobnicate");
    assert!(kind.contains("`frobnicate`"), "{kind}");
    for word in ["appeared", "gone", "state", "bell", "title", "cwd", "exited"] {
        assert!(kind.contains(word), "the refusal lists the kinds that there are, and `{word}` is one: {kind}");
    }
    assert!(refused_with("--kind bell,nope").contains("`nope`"), "of several, the one that is no kind is the one named");
    assert!(!kind.starts_with("refused:"), "a fault of the words, which ends 2, and no refusal of the server, which ends 5: {kind}");

    let word = refused_with("work");
    assert!(word.contains("takes no words") && word.contains("`work`"), "{word}");
    assert!(refused_with("--nope").contains("not an option"), "{}", refused_with("--nope"));
}

#[test]
fn a_refused_line_ends_2_before_a_server_is_asked_anything() {
    assert!(run_known("events"), "the binary hands the word to this module");
    for line in ["--kind nope", "--pane x", "somebody", "--pane"] {
        assert_eq!(run("events", &words(line)), Some(2), "{line}");
    }
}

// ---- what a line prints ---------------------------------------------------------------------------------------------------------

#[test]
fn every_kind_is_one_line_of_words_that_says_who_it_is_and_what_happened() {
    let lines: Vec<String> = EventKind::ALL.iter().map(|kind| words_line(&event(*kind))).collect();
    assert_eq!(
        lines,
        [
            "pane 3 (worker) appeared: claude in /srv/app",
            "pane 3 (worker) is gone",
            "pane 3 (worker) is working: reading",
            "pane 3 (worker) rang the bell",
            "pane 3 (worker) title: fix the build",
            "pane 3 (worker) moved to /srv/app",
            "pane 3 (worker) exited 3",
        ]
    );
    let bare_lines: Vec<String> = EventKind::ALL.iter().map(|kind| words_line(&bare(*kind))).collect();
    assert_eq!(
        bare_lines,
        [
            "pane 9 appeared",
            "pane 9 is gone",
            "pane 9 has no state now",
            "pane 9 rang the bell",
            "pane 9 has no title now",
            "pane 9 is in no folder now",
            "pane 9 exited 0",
        ]
    );
}

#[test]
fn what_an_agent_that_waits_or_fails_says_is_told_with_its_words() {
    let waiting = PaneEvent { state: Some(AgentState::Waiting), message: Some("needs a file".into()), ..event(EventKind::State) };
    assert_eq!(words_line(&waiting), "pane 3 (worker) is waiting: needs a file");
    let done = PaneEvent { state: Some(AgentState::Done), message: None, ..event(EventKind::State) };
    assert_eq!(words_line(&done), "pane 3 (worker) is done");
    let failed = PaneEvent { state: Some(AgentState::Error), message: Some("the build broke".into()), ..event(EventKind::State) };
    assert_eq!(words_line(&failed), "pane 3 (worker) has an error: the build broke");
    assert_eq!(words_line(&PaneEvent { message: None, ..failed }), "pane 3 (worker) has an error");
}

#[test]
fn a_line_of_words_is_one_line_whatever_the_names_and_titles_hold() {
    let hostile = PaneEvent { name: Some("a\nb\tc".into()), title: Some("x\r\ny ".repeat(100)), folder: Some("/srv/a\nb".into()), ..event(EventKind::Title) };
    for kind in EventKind::ALL {
        let line = words_line(&PaneEvent { kind, ..hostile.clone() });
        assert!(!line.contains(['\n', '\r', '\t']), "{kind:?}: {line:?}");
        assert!(line.chars().count() < 240, "{kind:?}: a title is cut, as every other line of the command is: {line:?}");
    }
}

#[test]
fn the_json_of_every_kind_has_the_same_keys_in_the_same_order_and_keeps_its_shape_file() {
    let shape = shape();
    // Mended to the new fact: the three keys that the news came with (`manager`, `tab`, `lost`) are in every line, after `parent`.
    let order = ["kind", "pane", "name", "program", "folder", "title", "state", "message", "exited", "parent", "manager", "tab", "lost"];
    for kind in EventKind::ALL {
        for told in [event(kind), bare(kind)] {
            let line = json_line(&told);
            assert!(!line.contains('\n'), "one line for one event: {line}");
            let value: Value = serde_json::from_str(&line).expect("a line of JSON");
            let keys: Vec<&str> = value.as_object().expect("an object").keys().map(String::as_str).collect();
            assert_eq!(keys, order, "{line}");
            let faults = conforms(&shape, &value);
            assert!(faults.is_empty(), "{kind:?}: {faults:?}\n{line}");
            assert_eq!(value["kind"], kind.word());
            assert_eq!(value["pane"], told.pane);
        }
    }
}

#[test]
fn the_json_says_the_pane_as_it_stood_with_the_state_as_a_word_and_what_is_not_there_as_null() {
    let line = json_line(&event(EventKind::State));
    let value: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        value,
        json!({ "kind": "state", "pane": 3, "name": "worker", "program": "claude", "folder": "/srv/app", "title": "fix the build", "state": "working", "message": "reading", "exited": null, "parent": 1, "manager": false, "tab": null, "lost": null })
    );
    let ended: Value = serde_json::from_str(&json_line(&event(EventKind::Exited))).unwrap();
    assert_eq!(ended["exited"], 3);
    let nothing: Value = serde_json::from_str(&json_line(&bare(EventKind::Gone))).unwrap();
    assert_eq!(nothing, json!({ "kind": "gone", "pane": 9, "name": null, "program": "", "folder": null, "title": null, "state": null, "message": null, "exited": null, "parent": null, "manager": false, "tab": null, "lost": null }));
    assert_eq!(printed(&event(EventKind::Bell), true), json_line(&event(EventKind::Bell)));
    assert_eq!(printed(&event(EventKind::Bell), false), words_line(&event(EventKind::Bell)));
}

// ---- the usage, the completions and the tables ----------------------------------------------------------------------------------

#[test]
fn the_usage_names_every_flag_and_says_how_the_command_ends_and_the_completions_know_it() {
    let mut said = String::new();
    let mut lines = USAGE.lines().skip_while(|line| !line.starts_with("       cursio events"));
    said.push_str(lines.next().expect("the usage has a line for events"));
    for line in lines.take_while(|line| !line.starts_with("       cursio ")) {
        said.push(' ');
        said.push_str(line.trim());
    }
    for part in ["[--json]", "[--pane N]...", "[--kind NAME]...", "Ctrl-C", "exit 1", "exit 2", "standard error", "`ps`"] {
        assert!(said.contains(part), "the usage of events does not say `{part}`: {said}");
    }
    for kind in EventKind::ALL {
        assert!(said.contains(kind.word()), "the kind {kind:?} is not in the usage, which is where a person looks for the words that --kind takes: {said}");
    }
    assert!(PANE_VERBS.contains(&"events"), "a command about panes: it takes --machine, and is looked at by the sweep of the computers");
    let row = crate::completions::VERBS.iter().find(|verb| verb.name == "events").expect("the completions have no row for it");
    for flag in ["--json", "--pane", "--kind"] {
        assert!(row.flags.contains(&flag), "the completions do not know {flag}");
    }
}

#[test]
fn the_skill_the_reference_and_the_scripts_page_all_say_how_to_listen() {
    let skill = SKILL_MARKDOWN.split_whitespace().collect::<Vec<_>>().join(" ");
    for part in ["`cursio events [--json] [--pane <n>]... [--kind <kind>]...`", "exit `1`", "in the background", "never run it as a call that you wait for"] {
        assert!(skill.contains(part), "the skill does not say {part:?}");
    }
    let page = |relative: &str| std::fs::read_to_string(crate::testkit::tree::root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}"));
    assert!(page("docs/REFERENCE.md").lines().any(|row| row.starts_with("| `cursio events` |")), "the reference has no row for it");
    let scripts = page("docs/scripts.md");
    assert!(scripts.contains("## Listen to the panes") && scripts.contains("cursio events --json"), "the scripts page has no section for it");
    for kind in EventKind::ALL {
        assert!(scripts.contains(&format!("`{}`", kind.word())), "the scripts page does not name the kind {kind:?}");
    }
}

// ---- over a line to a hand-made server ------------------------------------------------------------------------------------------

/// What a hand-made server of these tests does after it has greeted.
pub(super) enum Then {
    /// Answers `Ok`, tells `news`, and hangs up: the server ended.
    Tell(Vec<Reply>),
    /// Refuses the request in these words.
    Refuse(&'static str),
}

/// A line to a hand-made server that greets with `reads`, reads the first request that comes, and does `then`. What the request was is what the handle gives back.
pub(super) fn line_to_a_server(reads: &[&str], then: Then) -> (Line, std::thread::JoinHandle<Option<Request>>) {
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let reads: Vec<String> = reads.iter().map(|word| word.to_string()).collect();
    let thread = std::thread::spawn(move || {
        let mut stream = server_stream;
        let mut input = std::io::BufReader::new(stream.try_clone().unwrap());
        let _hello = read_raw(&mut input);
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
            reads,
            build: None,
        };
        let _ = stream.write_all(&control(&welcome));
        let asked = match read_raw(&mut input).and_then(|raw| raw.into_incoming()) {
            Ok(Incoming::Request(request)) => request,
            _ => return None,
        };
        match then {
            Then::Tell(news) => {
                let _ = stream.write_all(&control(&Reply::Ok));
                for reply in news {
                    let _ = stream.write_all(&control(&reply));
                }
            }
            Then::Refuse(words) => {
                let _ = stream.write_all(&control(&Reply::Error { pane: None, message: words.into() }));
            }
        }
        Some(asked)
    });
    (Line::over(client_stream).unwrap(), thread)
}

#[test]
fn a_line_prints_what_it_is_told_in_the_order_it_comes_and_ends_1_when_the_server_does() {
    let news = vec![
        Reply::Event(event(EventKind::Title)),
        // News that every connection gets, and a second `Ok`, are not events: they are let by.
        Reply::Panes(Vec::new()),
        Reply::Ok,
        Reply::Event(event(EventKind::Bell)),
        Reply::Event(bare(EventKind::Gone)),
    ];
    for json in [false, true] {
        let (mut line, server) = line_to_a_server(&["float", "events"], Then::Tell(news.clone()));
        let wanted = Asked { json, panes: vec![3], kinds: vec![EventKind::Bell, EventKind::Title] };
        let mut printed_lines = Vec::new();
        let ended = listen_on(&mut line, &wanted, |text| {
            printed_lines.push(text);
            true
        });
        assert_eq!(ended, Ok(1), "the server hung up, which ends the stream: code 1");
        let expected: Vec<String> = [event(EventKind::Title), event(EventKind::Bell), bare(EventKind::Gone)].iter().map(|told| printed(told, json)).collect();
        assert_eq!(printed_lines, expected, "one line for each event, as it came");
        // What the line asked the server for is what the person asked.
        assert_eq!(server.join().unwrap(), Some(Request::Events { panes: vec![3], kinds: vec![EventKind::Bell, EventKind::Title] }));
    }
}

#[test]
fn a_reader_that_has_gone_ends_the_stream_at_the_line_that_finds_it_so_with_code_0_and_no_word_of_the_server() {
    // `cursio events | head -n 1`: the pipe is shut once the first line is read and the write of the next one fails. A `println!` panics on that, so what a write says is what the stream is told.
    let news = vec![Reply::Event(event(EventKind::Title)), Reply::Event(event(EventKind::Bell)), Reply::Event(bare(EventKind::Gone))];
    let (mut line, server) = line_to_a_server(&["float", "events"], Then::Tell(news));
    let wanted = Asked { json: false, panes: Vec::new(), kinds: Vec::new() };
    let mut written = 0;
    let ended = listen_on(&mut line, &wanted, |_| {
        written += 1;
        written < 2
    });
    assert_eq!(written, 2, "the second line is the one that found the reader gone, and nothing is written after it");
    assert_eq!(ended, Ok(0), "a reader that is gone is no fault of the server: the stream ends with code 0");
    assert!(server.join().unwrap().is_some());
}

#[test]
fn a_server_that_refuses_is_the_fault_of_its_own_words_and_ends_the_stream() {
    let (mut line, server) = line_to_a_server(&["events"], Then::Refuse("no room for one more"));
    let mut printed_lines = Vec::new();
    let ended = listen_on(&mut line, &Asked { json: true, panes: Vec::new(), kinds: Vec::new() }, |text| {
        printed_lines.push(text);
        true
    });
    let words = ended.expect_err("a refusal is a fault");
    assert!(words.contains("no room for one more"), "{words}");
    assert!(printed_lines.is_empty());
    assert_eq!(server.join().unwrap(), Some(Request::Events { panes: Vec::new(), kinds: Vec::new() }));
}

#[test]
fn a_server_that_did_not_say_events_is_told_in_words_and_is_sent_nothing() {
    for reads in [&[][..], &["float", "restart", "tape_at"][..]] {
        let (mut line, server) = line_to_a_server(reads, Then::Tell(Vec::new()));
        let words = listen_on(&mut line, &Asked { json: false, panes: Vec::new(), kinds: Vec::new() }, |_| panic!("nothing is printed")).expect_err("an older server is refused");
        assert!(words.contains("`events`") && words.contains("Quit and End All Panes"), "the word and the way out: {words}");
        // The hand-made server waits for a request and gets none: the line hangs up, and the server ends with nothing read.
        drop(line);
        assert_eq!(server.join().unwrap(), None, "a server that cannot read the word is not sent it (it would hang up)");
    }
}

#[test]
fn the_words_that_end_the_stream_say_it_was_the_server_and_that_there_is_no_more() {
    let said = ended_words();
    assert!(said.contains("session server") && said.contains("no more events"), "{said}");
}

#[test]
fn the_words_that_end_the_stream_do_not_blame_a_healthy_server_for_a_listener_that_it_dropped() {
    // A listener whose line is full is dropped by the server (`server_events_tests.rs` holds that), and the command sees only the end of the stream: it says both ways it can have ended.
    let said = ended_words();
    assert!(said.contains("ended, or dropped this listener for not keeping up"), "{said}");
}

// ---- over a line to the server of this build ------------------------------------------------------------------------------------

#[test]
fn the_server_of_this_build_tells_a_line_what_an_agent_says_and_holds_it_to_what_it_asked_for() {
    let server = crate::server::Server::new_test_server();
    // The numbers of these panes are not the small ones that other tests use: a pane's number is the key of stores that every test of the binary shares.
    let (watched, other) = (7301_u32, 7302_u32);
    let _watched_typed = server.add_test_pane(watched, None, "claude", None);
    let _other_typed = server.add_test_pane(other, None, "codex", None);
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let hang_up = client_stream.try_clone().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    assert!(line.serves(READS_EVENTS), "the real server says the word in its welcome");

    let wanted = asked(&format!("--json --pane {watched} --kind state"));
    let (told, lines) = mpsc::channel::<String>();
    let listening = std::thread::spawn(move || listen_on(&mut line, &wanted, move |text| told.send(text).is_ok()));

    // The line says what it asks, and the server takes it a moment later: an agent that changes its state again and again is told once it does.
    let mut line_of_json = None;
    for round in 0..400 {
        let state = if round % 2 == 0 { AgentState::Working } else { AgentState::Done };
        server.say_test_pane(other, state, Some("Codex"), Some("not watched"));
        server.say_test_pane(watched, state, Some("Claude Code"), Some("watched"));
        if let Ok(text) = lines.recv_timeout(crate::testkit::slack_for(Duration::from_millis(100))) {
            line_of_json = Some(text);
            break;
        }
    }
    let first: Value = serde_json::from_str(&line_of_json.expect("an event came within the time that it was waited for")).unwrap();
    assert_eq!((first["kind"].as_str(), first["pane"].as_u64(), first["name"].as_str()), (Some("state"), Some(u64::from(watched)), Some("pane-7301")), "{first}");
    assert!(first["state"].is_string() && first["message"] == "watched", "{first}");

    // What came since is only about the pane that was asked for.
    let mut more = Vec::new();
    while let Ok(text) = lines.recv_timeout(crate::testkit::slack_for(Duration::from_millis(300))) {
        more.push(serde_json::from_str::<Value>(&text).unwrap());
    }
    assert!(more.iter().all(|event| event["pane"] == watched && event["kind"] == "state"), "the other pane's states are not told: {more:?}");

    // The person ends the stream, or the server does: here the connection is cut, which is a clean end with code 1.
    hang_up.shutdown(std::net::Shutdown::Both).unwrap();
    assert_eq!(listening.join().unwrap(), Ok(1));
}
