//! The table of machine speech (`quiet`): a line of what an agent says to its own program is no row of a Thread, and a line that is said to a person is
//! one. Each line below says which it is and what it is; the first half of the table is machine speech (devices and mount lists, hook echoes, JSON, paths
//! with query strings, ids), the second is what a person must still see (an error with a path in it, `Context compacted`, a sentence with a file name,
//! Cursio's own notes, a note in German or Russian). A line that was not in the table and is judged wrongly is a new ROW of it, and no test of its own.
//!
//! Every shape that `quiet` knows (`TOKEN_FORMS`, `LINE_FORMS`) has a row of `FAMILIES` with tokens that have it and neighbours of the same family that do
//! not, so that a rule cannot grow without its row, and a property test says that a sentence is never machine speech whatever stands round it.

use super::quiet::{self, LINE_FORMS, TOKEN_FORMS};
use super::*;

/// A line, whether it is machine speech, and what it is.
const TABLE: &[(&str, bool, &str)] = &[
    // ---- what an agent says to its own program ----
    ("xd://: unmounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, mcp__hindsight_ingest_document", true, "a device takes the tools of a server back"),
    ("xd://: unmounted mcp__node_repl_js, mcp__node_repl_js_add_node_module_dir, mcp__node_repl_js_reset", true, "the same device, a server with an underscore in its name"),
    ("[xd://: unmounted mcp__context7_query_docs]", true, "the same, worded as a status in brackets"),
    ("proc://: killed job_7", true, "another device: a process that was killed"),
    ("skill://: loaded review_pr", true, "another device: a skill that was loaded"),
    ("memory://: saved note_42 note_43", true, "another device: two notes that were saved"),
    ("mcp://: reconnected hindsight node_repl", true, "a device with names that are plain words and one with an underscore"),
    ("ssh://: closed prod-box", true, "a device with one name that has a hyphen in it"),
    ("agent://: spawned reviewer_1 task_id=3", true, "a helper that was started, with its id"),
    ("local://: wrote plan_v2", true, "a device writes a file of its own"),
    ("issue://: opened acme_app_42", true, "a device opens an issue"),
    ("hook:PostToolUse exit=0 duration_ms=12 matcher=Write", true, "the echo of a hook: its event and its settings"),
    ("PreToolUse:Bash hook_event_name=PreToolUse tool_name=Bash", true, "the echo of a hook that begins with the event"),
    ("[hook] SessionStart:startup session_id=7c1d9e04-5b0a-4c8e-9a53-0f2f4f1d7a11", true, "the echo of a hook with a tag in brackets and a session's id"),
    (r#"{"type":"status","state":"idle"}"#, true, "a body of JSON on one line"),
    (r#"{ "ok": true, "count": 3 }"#, true, "a body of JSON with spaces in it"),
    (r#"{"jsonrpc":"2.0","id":7,"result":{}}"#, true, "the answer of a protocol"),
    (r#"[{"name":"read","calls":3},{"name":"edit","calls":1}]"#, true, "a list of JSON objects"),
    ("{\n  \"ready\": true,\n  \"count\": 3\n}", true, "a body of JSON on lines of its own"),
    ("/api/v1/sessions?id=7c1d9e04&limit=20", true, "a path with a query string"),
    ("file:///C:/work/app/index.html?line=12", true, "an address of a file with a query string"),
    (r"C:\Users\u\AppData\Local\app\cache\0f3a9c.json", true, "a path with a drive"),
    ("https://api.example.com/v1/messages?beta=true&stream=1", true, "an address with a query string"),
    ("artifact://run_17/out.json", true, "an address of a device with nothing else"),
    ("req_011CVnTb8mXy4pQz9wLk2dEf", true, "the id of a request"),
    ("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08", true, "a digest"),
    ("7c1d9e04-5b0a-4c8e-9a53-0f2f4f1d7a11", true, "a uuid"),
    ("toolu_01A09q90qw90lq917835lq9 call_id=call_8f2a", true, "the id of a call and its setting"),
    ("ttsr::rule_matched name=no_unwrap count=2", true, "an event with a name of `::` and its settings"),
    ("session_id=ab12cd34 turn_id=7 model=claude_sonnet_4_5", true, "settings and nothing else"),
    // ---- what a person must still see ----
    ("Error: cannot open /var/log/app.log", false, "an error with a path in it"),
    (r"Could not read C:\Users\u\notes.txt: access is denied", false, "an error with a path of a drive"),
    ("Context compacted", false, "what the agent says when it shortened its context"),
    ("Context compacted.", false, "the same with its full stop"),
    ("Compacting context\u{2026}", false, "the work that goes before it"),
    ("compacted: 52k -> 9k", false, "Cursio's own note of what the compaction did, numbers and an arrow"),
    ("Edited src/chat/quiet.rs and 2 other files", false, "a sentence with a file name in it"),
    ("Saved the report to /tmp/report.html", false, "a sentence that ends in a path"),
    ("Opened /tmp/report.html", false, "two words and a path: the words are in the minority only by one"),
    ("Open URL: https://example.com/login?next=/home", false, "Cursio's frame and an address of the agent's"),
    ("Connected to MCP servers: node_repl, context7, hindsight.", false, "Cursio's own note of the servers, with names that have an underscore"),
    ("Model set to Claude Opus 4.1.", false, "Cursio's own note of a setting"),
    ("Retry finished, resuming.", false, "an agent's own sentence of its retry"),
    ("Retrying (1/10) in 30000ms: 529 overloaded_error: Overloaded", false, "a retry with a status and a type in it"),
    ("omp ended before it answered. This Thread starts it again with omp acp.", false, "Cursio's own note of an agent that ended"),
    ("1 message is waiting. Send it now or take it back.", false, "Cursio's own note of a queue"),
    ("Die Datei wurde nicht gefunden: /tmp/bericht.txt", false, "a note in German with a path"),
    ("\u{41d}\u{435} \u{443}\u{434}\u{430}\u{43b}\u{43e}\u{441}\u{44c} \u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c} \u{444}\u{430}\u{439}\u{43b} /tmp/report.txt", false, "a note in Russian with a path"),
    ("\u{424}\u{430}\u{439}\u{43b} \u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{451}\u{43d}", false, "two words in Russian"),
    ("\u{65e0}\u{6cd5}\u{6253}\u{5f00}\u{6587}\u{4ef6} /tmp/x", false, "a note in Chinese, which has no spaces between its words"),
    ("[hindsight: memory ready]", false, "a status of an extension in words, in brackets"),
    ("[plan: step 1 / step 2]", false, "a widget of an extension"),
    ("[Loaded 3 extensions]", false, "a notification of an extension"),
    ("MCP server docs could not start and was left out.", false, "Cursio's own note of a server that was left out"),
    ("The todo list was cleared.", false, "a sentence"),
    ("Using openai/gpt-5 in place of anthropic/claude-sonnet-4-5: overloaded_error", false, "a fallback to another model, with names that have a slash"),
    ("Done", false, "one word"),
    (r#"{"message":"Rate limit exceeded, please wait a minute"}"#, false, "JSON that carries a sentence for a person"),
    ("xd://: the tools of this server are gone, and the next start brings them back", false, "the label of a device and a sentence after it"),
    ("foo://: closed thing", false, "an address whose scheme no dialect knows is no device's"),
    ("xd://: mounted", false, "the label of a device and a verb with nothing named after it: no fact of anything"),
    ("Set model=opus for this Thread", false, "a setting inside a sentence"),
    ("ENOENT: no such file or directory, open '/tmp/x.json'", false, "the words of an error of a system, with a path"),
    ("Error: ECONNRESET", false, "an error with one word of a code"),
    ("42", false, "a number"),
];

#[test]
fn every_line_of_the_table_is_what_its_row_says() {
    let mut wrong = Vec::new();
    for (line, machine, what) in TABLE {
        if quiet::is_machine_speech(line) != *machine {
            wrong.push(format!("{what}: {line:?} is {} machine speech", if *machine { "not" } else { "" }));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_table_has_forty_rows_and_about_half_of_them_are_machine_speech() {
    let machine = TABLE.iter().filter(|(_, machine, _)| *machine).count();
    assert!(TABLE.len() >= 40, "{} rows", TABLE.len());
    assert!(machine * 5 >= TABLE.len() * 2 && machine * 5 <= TABLE.len() * 3, "{machine} of {} rows are machine speech", TABLE.len());
}

#[test]
fn a_line_is_the_same_in_brackets_and_with_space_round_it() {
    for (line, machine, what) in TABLE {
        for wrapped in [format!("  {line}  "), format!("\n[{line}]\n"), format!("[{line}]")] {
            // A line that has brackets of its own, or lines of its own, is not a line in brackets any more: the table says only what a one-line row is.
            if line.contains(['[', '\n']) {
                continue;
            }
            assert_eq!(quiet::is_machine_speech(&wrapped), *machine, "{what}: {wrapped:?}");
        }
    }
}

/// For each row of `TOKEN_FORMS`, in its order: tokens that have the shape and neighbours of the same family that have not.
const FAMILIES: [(&[&str], &[&str]); 8] = [
    // an address with a scheme
    (&["xd://:", "https://example.com/docs", "file:///tmp/x", "proc://job_1/kill", "\"https://a.b/c\","], &["xd", "example.com", "a:b", "://", "1/2"]),
    // a path
    (&["/tmp/x.json", "./run.sh", r"C:\work\a.rs", "src/chat/quiet.rs", "a/b/c", "index.html?id=7", "~/notes", "(/var/log/app.log),"], &["and/or", "1/2", "I/O", "HTTP/1.1", "/", "//", "km/h", "report.html"]),
    // a name with `__` or `::`
    (&["mcp__a_b", "std::io::Error", "__init__", "a::b", "mcp__hindsight_diagnose,"], &["::", "a::", "snake_case", "a_b", "mcp_a"]),
    // a setting
    (&["exit=0", "key=value", "--model=opus", "a=b,", "duration_ms=12"], &["==", ">=", "x>=3", "=1", "plain", "a b"]),
    // a hash or an id
    (&["9f86d081884c7d65", "7c1d9e04-5b0a-4c8e-9a53-0f2f4f1d7a11", "eyJhbGciOiJIUzI1NiIsInR5cCI6", "deadbeef01"], &["deadbeef", "20261116", "abcdefg", "internationalization"]),
    // an identifier with an underscore
    (&["request_id", "req_011abc", "hindsight_diagnose,", "my-file_name.rs", "__init__"], &["snake", "hello", "-_-", "a_"]),
    // two names joined by a colon
    (&["PostToolUse:Write", "hook:PostToolUse", "SessionStart:startup"], &["12:30", "Error:", "a:b", r"C:\x", "e.g.:"]),
    // the punctuation of JSON
    (&["{", "}", "},", "\"key\":", "\"a\",", "{\"a\":1}", "[\"x\",\"y\"]"], &["\"hello\"", "hello", "[1]", "a:b", "{x}"]),
];

#[test]
fn every_shape_of_a_token_has_a_family_with_tokens_that_have_it_and_neighbours_that_have_not() {
    assert_eq!(TOKEN_FORMS.len(), FAMILIES.len(), "a shape that is added has its row in `FAMILIES`, in the same order");
    let mut wrong = Vec::new();
    for (form, (yes, no)) in TOKEN_FORMS.iter().zip(FAMILIES) {
        assert!(!yes.is_empty() && !no.is_empty(), "{}", form.stands_for);
        wrong.extend(yes.iter().filter(|token| !(form.is)(token)).map(|token| format!("{token:?} is not {}", form.stands_for)));
        wrong.extend(no.iter().filter(|token| (form.is)(token)).map(|token| format!("{token:?} is {}, and is its neighbour that is not", form.stands_for)));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The internal addresses that omp's dialect knows (`acp::dialect`, `OMP_URI_SCHEMES`): the device's fact has each of them for its label.
const SCHEMES: [&str; 19] =
    ["xd", "proc", "agent", "skill", "rule", "memory", "history", "artifact", "local", "cfg", "ssh", "security", "vault", "issue", "pr", "mcp", "omp", "attachment", "conflict"];

#[test]
fn the_fact_of_a_device_is_one_family_for_every_internal_scheme_and_a_scheme_that_is_not_known_is_a_neighbour() {
    assert_eq!(LINE_FORMS.len(), 1, "a shape of a whole line that is added has its test here");
    let is = LINE_FORMS[0].is;
    for scheme in SCHEMES {
        for verb in ["mounted", "unmounted", "closed", "refreshed"] {
            let fact = format!("{scheme}://: {verb} name_1 name_2");
            assert!(is(&fact), "{fact}");
            assert!(quiet::is_machine_speech(&fact), "{fact}");
            assert!(quiet::is_machine_speech(&format!("[{fact}]")), "{fact}");
        }
        // The same words with a sentence after the label are a person's, and a label with nothing after it, or a verb that names nothing, says nothing.
        assert!(!quiet::is_machine_speech(&format!("{scheme}://: the tools are back and the next start is quick")));
        assert!(!is(&format!("{scheme}://:")), "{scheme}");
        assert!(!is(&format!("{scheme}://: mounted")), "{scheme}");
    }
    for neighbour in ["foo://: closed name_1", "https://: closed name_1", "xd:// closed name_1", "xd: closed name_1"] {
        assert!(!is(neighbour), "{neighbour}");
    }
}

/// A small dice: the same throws on every run, so a test that fails fails again.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, most: usize) -> usize {
        (self.next() % most as u64) as usize
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

const PLAIN_WORDS: [&str; 24] = [
    "open", "the", "file", "and", "read", "it", "now", "error", "cannot", "find", "config", "Datei", "nicht", "gefunden", "\u{444}\u{430}\u{439}\u{43b}", "\u{43d}\u{435}", "\u{43d}\u{430}\u{439}\u{434}\u{435}\u{43d}", "don't", "well-known",
    "r\u{e9}sum\u{e9}", "na\u{ef}ve", "Thread", "Done.", "ready,",
];

const MACHINE_TOKENS: [&str; 22] = [
    "xd://:", "mcp__a_b,", "req_011CVnTb8mXy", "exit=0", "{\"a\":1}", "/tmp/x.json?y=1", "std::io::Error", "PostToolUse:Write", "9f86d081884c7d65", "--model=opus", r"C:\work\a.rs",
    "7c1d9e04-5b0a-4c8e-9a53-0f2f4f1d7a11", "},", "\"key\":", "duration_ms=12", "hindsight_diagnose", "https://a.b/c?d=e", "proc://job_1", "{", "}", "a=b", "call_id=call_8f2a",
];

#[test]
fn a_line_with_one_sentence_of_three_words_or_more_is_never_machine_speech() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..4000 {
        let mut tokens: Vec<&str> = (0..dice.below(7)).map(|_| dice.pick(&MACHINE_TOKENS)).collect();
        let at = tokens.len();
        // The sentence stands in one run, wherever the line has it: at the front, in the middle or at the end.
        let sentence: Vec<&str> = (0..3 + dice.below(5)).map(|_| dice.pick(&PLAIN_WORDS)).collect();
        let place = dice.below(at + 1);
        for (offset, word) in sentence.iter().enumerate() {
            tokens.insert(place + offset, word);
        }
        let line = tokens.join(if dice.below(5) == 0 { "  " } else { " " });
        let line = match dice.below(3) {
            0 => format!("[{line}]"),
            1 => format!("\n[{line}]\n"),
            _ => line,
        };
        assert!(!quiet::is_machine_speech(&line), "a sentence of {} words stands in {line:?}", sentence.len());
    }
}

#[test]
fn a_line_of_machine_shaped_tokens_alone_is_machine_speech_whatever_their_number() {
    let mut dice = Dice(0x1234_5678_9abc_def1);
    for _ in 0..2000 {
        let line = (0..1 + dice.below(9)).map(|_| dice.pick(&MACHINE_TOKENS)).collect::<Vec<_>>().join(" ");
        assert!(quiet::is_machine_speech(&line), "{line:?}");
    }
}

#[test]
fn whatever_text_is_given_the_decision_is_made_without_a_panic_and_an_empty_line_is_none() {
    const PIECES: [&str; 26] = ["{", "}", "[", "]", "\"", "'", ":", "::", "__", "=", "/", "\\", "://", "?", "&", " ", "\n", "\t", "a", "Z", "9", "_", "\u{e9}", "\u{4e2d}", "\u{1f600}", "\u{0}"];
    let mut dice = Dice(0xdead_beef_cafe_f00d);
    for _ in 0..5000 {
        let text: String = (0..dice.below(60)).map(|_| dice.pick(&PIECES)).collect();
        let _ = quiet::is_machine_speech(&text);
        let _ = quiet::bracketed_line(&text);
    }
    for text in ["", " ", "\n", "[]", "[ ]", "\n[\n]\n"] {
        assert!(!quiet::is_machine_speech(text), "{text:?}");
    }
    // A line that is far longer than what is read is judged by its first part and is not slow.
    let long = "mcp__a_b ".repeat(40_000);
    assert!(quiet::is_machine_speech(&long));
}

// ---- what the log does with them -----------------------------------------------------------------------------------------------------

fn note(text: &str) -> Event {
    Event::Note { text: text.into(), bad: false }
}

fn red(text: &str) -> Event {
    Event::Note { text: text.into(), bad: true }
}

/// A status that the bridge words as a thought of one line in brackets.
fn thought(text: &str) -> Event {
    Event::Thought { text: format!("\n[{text}]\n") }
}

fn hello(session: Option<&str>) -> Event {
    Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: session.is_some(), session: session.map(str::to_string) }
}

fn rows(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .map(|item| match item {
            Item::Note { text, bad } => format!("{}{text}", if *bad { "red: " } else { "note: " }),
            Item::Thought(text) => format!("thought: {}", text.trim()),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn machine_speech_is_no_row_and_every_line_of_it_is_kept_in_the_file_of_the_session() {
    let _dir = quiet::use_test_dir("quiet-keeps");
    let mut log = ChatLog::default();
    log.apply(hello(Some("s-7")));
    let machine: Vec<&str> = TABLE.iter().filter(|(line, machine, _)| *machine && !line.contains('\n')).map(|(line, ..)| *line).collect();
    for line in &machine {
        log.apply(note(line));
        log.apply(thought(line));
    }
    assert_eq!(rows(&log), Vec::<String>::new(), "nothing of it is a row");
    let (count, newest) = quiet::kept("s-7", 1000).expect("a file");
    assert!(count >= machine.len(), "{count} lines of {} kept", machine.len() * 2);
    assert!(
        newest.iter().any(|line| line.ends_with("xd://: unmounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, mcp__hindsight_ingest_document")),
        "the words are whole, after a time and two spaces: {newest:?}"
    );
    assert!(newest.iter().all(|line| line.len() > 24 && &line[19..22] == "Z  "), "every line begins with its time: {newest:?}");
    assert_eq!(quiet::kept("another-session", 10), None, "another session has none");
}

#[test]
fn what_is_said_before_the_agent_names_its_session_waits_and_is_filed_at_the_hello() {
    let _dir = quiet::use_test_dir("quiet-waits");
    let mut log = ChatLog::default();
    log.apply(hello(None));
    log.apply(note("xd://: unmounted mcp__a_b"));
    log.apply(thought("proc://: killed job_7"));
    assert_eq!(quiet::kept("s-8", 10), None, "no session, no file");
    log.apply(hello(Some("s-8")));
    let (count, newest) = quiet::kept("s-8", 10).expect("filed at the hello");
    assert_eq!(count, 2);
    assert!(newest[0].ends_with("xd://: unmounted mcp__a_b") && newest[1].contains("proc://: killed job_7"), "{newest:?}");
    assert_eq!(rows(&log), Vec::<String>::new());
}

#[test]
fn a_flood_of_machine_speech_is_no_row_and_the_file_stays_within_its_bound() {
    let dir = quiet::use_test_dir("quiet-flood");
    let mut log = ChatLog::default();
    log.apply(hello(Some("s-9")));
    for at in 0..3000 {
        log.apply(note(&format!("xd://: unmounted mcp__hindsight_tool_{at}, mcp__hindsight_other_{at}")));
    }
    assert!(log.items.is_empty());
    let path = dir.path().join("s-9.log");
    let size = std::fs::metadata(&path).expect("the file").len();
    assert!(size <= quiet::MOST_BYTES as u64, "{size} bytes");
    let (count, newest) = quiet::kept("s-9", 3).expect("lines");
    assert!(count > 100 && newest.len() == 3, "{count} lines");
    assert!(newest[2].ends_with("mcp__hindsight_tool_2999, mcp__hindsight_other_2999"), "the newest are kept: {newest:?}");
}

#[test]
fn what_the_agent_flagged_as_an_error_is_a_row_whatever_its_form() {
    let _dir = quiet::use_test_dir("quiet-red");
    let mut log = ChatLog::default();
    log.apply(hello(Some("s-10")));
    for (line, ..) in TABLE.iter().filter(|(_, machine, _)| *machine) {
        log.apply(red(line));
    }
    assert_eq!(log.items.len(), TABLE.iter().filter(|(_, machine, _)| *machine).count(), "every one stands, red: {:?}", rows(&log));
    assert_eq!(quiet::kept("s-10", 10), None, "none was kept");
}

#[test]
fn the_plain_notes_after_a_failure_are_its_details_and_stay_and_the_next_machine_speech_after_something_said_is_quiet() {
    let _dir = quiet::use_test_dir("quiet-details");
    let mut log = ChatLog::default();
    log.apply(hello(Some("s-11")));
    log.apply(red("omp ended (exit code 1)"));
    log.apply(note("at run (/work/app/main.js:12:5)"));
    log.apply(note("exit=1 pid=4242 signal=none"));
    assert_eq!(
        rows(&log),
        ["red: omp ended (exit code 1)", "note: at run (/work/app/main.js:12:5)", "note: exit=1 pid=4242 signal=none"],
        "what the program printed with its failure is read by the card of the failure"
    );
    log.apply(Event::Said { text: "I am back.".into(), fresh: true });
    log.apply(note("exit=0 pid=4243 signal=none"));
    assert_eq!(log.items.len(), 4, "{:?}", rows(&log));
    assert_eq!(quiet::kept("s-11", 10).map(|(count, _)| count), Some(1));
}

#[test]
fn a_thought_is_quiet_only_when_it_is_one_line_in_brackets_that_is_machine_speech() {
    let _dir = quiet::use_test_dir("quiet-thoughts");
    let mut log = ChatLog::default();
    log.apply(hello(Some("s-12")));
    // What the agent thinks, as it streams in pieces, is never read: a piece may be a name or an address.
    log.apply(Event::Thought { text: "mcp__hindsight_diagnose".into() });
    log.apply(Event::Thought { text: "https://example.com/a?b=c".into() });
    // A status in words stays.
    log.apply(thought("hindsight: memory ready"));
    log.apply(Event::Said { text: "ok".into(), fresh: true });
    // A status that is a device's fact, a hook's echo or a body of JSON does not.
    log.apply(thought("xd://: unmounted mcp__a_b"));
    log.apply(thought("hook:PostToolUse exit=0 duration_ms=12"));
    log.apply(thought(r#"{"ok":true,"count":3}"#));
    // Two lines in one chunk are not one line in brackets.
    log.apply(Event::Thought { text: "\n[xd://: unmounted mcp__a_b]\n[proc://: killed job_7]\n".into() });
    let thoughts: Vec<&str> = log.items.iter().filter_map(|item| if let Item::Thought(text) = item { Some(text.as_str()) } else { None }).collect();
    assert_eq!(log.items.len(), 3, "two thoughts and what was said between them: {:?}", log.items);
    assert!(thoughts[0].contains("mcp__hindsight_diagnose") && thoughts[0].contains("hindsight: memory ready"), "{thoughts:?}");
    assert!(thoughts[1].contains("[xd://: unmounted mcp__a_b]") && thoughts[1].contains("[proc://: killed job_7]"), "{thoughts:?}");
    assert_eq!(quiet::kept("s-12", 10).map(|(count, _)| count), Some(3));
}

#[test]
fn what_cursio_says_on_purpose_is_never_machine_speech() {
    let own = [
        STEER_BACK.to_string(),
        setting_notes::set_words(setting_notes::WHAT_MODEL, "claude_opus_4_1"),
        setting_notes::set_words(setting_notes::WHAT_THINKING, "Low"),
        "Connected to MCP servers: node_repl, context7, hindsight\nhindsight: capture_initiative, diagnose\nnode_repl: js, js_reset".to_string(),
    ];
    for words in own {
        assert!(!quiet::is_machine_speech(&words), "{words:?}");
    }
    // And the one note that the mounts make is still made, from the fact that brings the tools.
    let mut log = ChatLog::default();
    log.apply(note("xd://: mounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose"));
    assert_eq!(rows(&log), ["note: Connected to MCP server: hindsight\nhindsight: capture_initiative, diagnose"]);
}

/// The notes of the window's own states, which only a window has.
#[test]
fn what_the_states_of_a_thread_say_is_never_machine_speech() {
    use crate::thread_states::{self, words};
    let own = [
        thread_states::NOT_RESUMED_BUSY.to_string(),
        thread_states::NOT_RESUMED_LOST.to_string(),
        thread_states::NOT_RESUMED_RECONNECTING.to_string(),
        thread_states::NOT_RESUMED_UNKNOWN.to_string(),
        thread_states::NOT_SENT_NOT_OPEN.to_string(),
        thread_states::anew_line("omp"),
        thread_states::silent_line("omp"),
        words::ended_empty("omp"),
        words::failed_times(3),
    ];
    for line in own {
        assert!(!quiet::is_machine_speech(&line), "{line:?}");
    }
}

#[test]
fn the_roster_of_tool_commands_is_machine_speech_by_its_label_and_a_sentence_that_begins_like_it_is_not() {
    // omp 19.1.0 and later say what they mounted or took back so (a real `notice` of the source `toolCommands`; the words are those of omp's own source): the label is the
    // speaker, and what follows is `added` or `removed` and names with no space in them, in one part or two.
    for line in [
        "Tool commands: added mcp__stubmcp_echo",
        "Tool commands: removed mcp__stubmcp_echo",
        "Tool commands: added resolve, reject, propose",
        "Tool commands: added mcp__a_x, mcp__a_y; removed mcp__b_z",
        "Tool commands: removed report_issue; added propose",
    ] {
        assert!(quiet::is_machine_speech(line), "{line}");
        assert!(quiet::is_machine_speech(&format!("[{line}]")), "{line}");
    }
    // Neighbours of the same family: a sentence that begins with the label, a part that says neither verb, a name that is words, a third part, and the label with nothing after it.
    for line in [
        "Tool commands: added the new ones and removed the old",
        "Tool commands: none are mounted yet",
        "Tool commands: added",
        "Tool commands: added ,",
        "Tool commands: moved mcp__a_x",
        "Tool commands: added a; removed b; added c",
        "Tool commands:",
        "The tool commands: removed mcp__a_x",
    ] {
        assert!(!quiet::is_machine_speech(line), "{line}");
    }
}
