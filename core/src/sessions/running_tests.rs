//! The sessions that run now (`running`): each source from literals, the files that lie, what is put together, and the one look at the files of a
//! computer that is made of folders that the test makes (never the files of whoever runs it).

use super::codex_fixture::at::{APP, APP_CRATE, OTHER};
use super::running::*;
use super::*;
use crate::asked;
use serde_json::json;
use std::cell::Cell;
use std::io::Write;

/// An instant of the tests' own, so that nothing here reads the clock of the machine.
fn instant(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000 + secs)
}

fn past(product: Product, id: &str, folder: &str, title: &str, at: SystemTime) -> Past {
    Past { product, id: id.into(), title: title.into(), cwd: PathBuf::from(folder), at, file: Some(PathBuf::from(format!("/files/{id}.jsonl"))), archived: false, named: false }
}

fn one(product: Product, id: &str, folder: &str, known: Known, since: Option<SystemTime>, at: SystemTime) -> Running {
    Running { product, id: id.into(), folder: PathBuf::from(folder), title: String::new(), since, at, known, file: None, doing: None }
}

fn roots(folders: &[&str]) -> Vec<PathBuf> {
    folders.iter().map(PathBuf::from).collect()
}

fn ids(list: &[Running]) -> Vec<&str> {
    list.iter().map(|running| running.id.as_str()).collect()
}

/// A pid file as Claude Code writes one, as far as Cursio knows its shape.
fn marker_text(pid: i64, id: &str, folder: &str, started_ms: u64) -> String {
    serde_json::json!({ "pid": pid, "sessionId": id, "cwd": folder, "startedAt": started_ms }).to_string()
}

// ---- Claude Code: the pid file ------------------------------------------------------------------------------------------------

#[test]
fn a_pid_file_says_the_program_the_session_and_where_and_when_it_began() {
    let ms = (1_800_000_000 + 100) * 1000;
    let text = marker_text(4242, "11111111-aaaa", APP, ms);
    let marker = marker_of(&text, Some(instant(500))).expect("a marker");
    assert_eq!((marker.pid, marker.id.as_str()), (4242, "11111111-aaaa"));
    assert_eq!(marker.folder, Some(PathBuf::from(APP)));
    assert_eq!(marker.began, Some(instant(100)), "milliseconds, from the size of the number");
    assert_eq!(marker.written, Some(instant(500)));
    // Seconds are read as seconds.
    let secs = marker_of(&marker_text(1, "x1", APP, 1_800_000_100), None).expect("a marker");
    assert_eq!(secs.began, Some(instant(100)));
    // A key that is not known is of no matter, and a file with only what it takes is a marker.
    let bare = marker_of(r#"{"pid": 7, "sessionId": "s-1", "kind": "interactive", "entrypoint": "cli"}"#, None).expect("a marker");
    assert_eq!((bare.pid, bare.folder, bare.began), (7, None, None));
}

#[test]
fn a_pid_file_that_lies_or_is_damaged_is_not_one() {
    let bad = [
        "",
        "not json",
        "[]",
        "null",
        r#"{"pid": 7}"#,
        r#"{"sessionId": "s-1"}"#,
        r#"{"pid": 0, "sessionId": "s-1"}"#,
        r#"{"pid": -3, "sessionId": "s-1"}"#,
        r#"{"pid": 4294967296, "sessionId": "s-1"}"#,
        r#"{"pid": 7.5, "sessionId": "s-1"}"#,
        r#"{"pid": "7", "sessionId": "s-1"}"#,
        r#"{"pid": 7, "sessionId": ""}"#,
        r#"{"pid": 7, "sessionId": "--resume"}"#,
        r#"{"pid": 7, "sessionId": "a b"}"#,
        r#"{"pid": 7, "sessionId": "a;rm -rf"}"#,
        r#"{"pid": 7, "sessionId": 12}"#,
        // A number that JSON itself cannot hold damages the whole file: nothing in it is believed.
        r#"{"pid": 7, "sessionId": "s-1", "startedAt": 1e400}"#,
    ];
    for text in bad {
        assert_eq!(marker_of(text, None), None, "{text:?}");
    }
    // The numbers of a program end where those of a pid do (`i32::MAX`): the last of them is a program, the one after it is not, and the first is one.
    let with_pid = |pid: i64| marker_of(&format!(r#"{{"pid": {pid}, "sessionId": "s-1"}}"#), None);
    assert_eq!(with_pid(i64::from(i32::MAX)).map(|marker| marker.pid), Some(i64::from(i32::MAX)));
    assert_eq!(with_pid(i64::from(i32::MAX) + 1), None);
    assert_eq!(with_pid(1).map(|marker| marker.pid), Some(1));
    // A time that no clock holds is no start, and a folder that is not whole is none: the marker is still one.
    for started in ["-5", "0", "\"yesterday\"", "99999999999999999999", "null"] {
        let text = format!(r#"{{"pid": 7, "sessionId": "s-1", "cwd": "relative/dir", "startedAt": {started}}}"#);
        let marker = marker_of(&text, None).unwrap_or_else(|| panic!("{started}"));
        assert_eq!((marker.began, marker.folder), (None, None), "{started}");
    }
}

#[test]
fn a_program_that_is_there_is_a_running_session_with_what_its_transcript_says() {
    let marker = marker_of(&marker_text(10, "s-1", APP, 0), Some(instant(100))).unwrap();
    let transcript = past(Product::Claude, "s-1", APP_CRATE, "Fix the parser", instant(95));
    let found = by_pid(&[marker], |_| Program::There(Some(instant(40))), |id| Some(past(Product::Claude, id, APP_CRATE, "Fix the parser", instant(95))));
    assert_eq!(found.len(), 1);
    let running = &found[0];
    assert_eq!((running.product, running.known), (Product::Claude, Known::Pid));
    assert_eq!((running.id.as_str(), running.title.as_str()), ("s-1", "Fix the parser"));
    assert_eq!(running.folder, PathBuf::from(APP_CRATE), "the transcript says where it is, the marker only where it began");
    assert_eq!((running.since, running.at), (Some(instant(40)), instant(95)), "it began when its program did");
    assert_eq!(running.file, transcript.file);
}

#[test]
fn a_pid_file_whose_program_is_gone_is_not_a_running_session_whatever_its_age() {
    let markers = [
        marker_of(&marker_text(10, "gone", APP, 0), Some(instant(1))).unwrap(),
        marker_of(&marker_text(11, "gone-too", APP, 0), Some(instant(0))).unwrap(),
    ];
    let asked_for = Cell::new(0);
    let found = by_pid(&markers, |_| Program::Gone, |_| {
        asked_for.set(asked_for.get() + 1);
        None
    });
    assert!(found.is_empty());
    assert_eq!(asked_for.get(), 0, "no file is looked into for a program that is not there");
}

#[test]
fn a_number_that_was_given_to_another_program_is_no_running_session() {
    // The marker was written at 100; a program with that number began at 100 + 121: not the one that wrote it.
    let marker = marker_of(&marker_text(10, "s-1", APP, 0), Some(instant(100))).unwrap();
    let transcript = |id: &str| Some(past(Product::Claude, id, APP, "t", instant(100)));
    let reused = by_pid(std::slice::from_ref(&marker), |_| Program::There(Some(instant(221))), transcript);
    assert!(reused.is_empty(), "began after the marker was written: another program");
    let same = by_pid(std::slice::from_ref(&marker), |_| Program::There(Some(instant(219))), transcript);
    assert_eq!(ids(&same), ["s-1"], "began a moment after: the file was written as it began");
    // Where the system does not say when it began, the number is all there is.
    let unsaid = by_pid(&[marker], |_| Program::There(None), transcript);
    assert_eq!(ids(&unsaid), ["s-1"]);
}

#[test]
fn a_session_nobody_has_spoken_in_is_known_by_its_marker_alone_and_one_without_a_folder_is_not_listed() {
    let with = marker_of(&marker_text(10, "new-1", APP, 1_800_000_050_000), Some(instant(60))).unwrap();
    let without = marker_of(r#"{"pid": 11, "sessionId": "new-2"}"#, Some(instant(60))).unwrap();
    let found = by_pid(&[with, without], |_| Program::There(None), |_| None);
    assert_eq!(ids(&found), ["new-1"]);
    assert_eq!((found[0].folder.clone(), found[0].title.as_str(), found[0].file.clone()), (PathBuf::from(APP), "", None));
    assert_eq!((found[0].since, found[0].at), (Some(instant(50)), instant(60)), "its own word of when it began, the file's of its last write");
}

#[test]
fn a_transcript_of_another_session_is_not_the_one_of_the_marker() {
    let marker = marker_of(&marker_text(10, "s-1", APP, 0), None).unwrap();
    let found = by_pid(&[marker], |_| Program::There(None), |_| Some(past(Product::Claude, "someone-else", OTHER, "not mine", instant(1))));
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].title.as_str(), found[0].folder.clone()), ("", PathBuf::from(APP)));
}

// ---- Claude Code: what the pid file says the session does -------------------------------------------------------------------

/// A pid file of a program and a session that are there, with the keys of `extra` put over it.
fn marker_with(extra: serde_json::Value) -> Option<Marker> {
    let mut report = json!({ "pid": 7, "sessionId": "s-1", "cwd": APP });
    report.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    marker_of(&report.to_string(), None)
}

#[test]
fn a_pid_file_says_what_the_session_is_doing_by_its_status_and_its_kind() {
    let doing = |extra: serde_json::Value| marker_with(extra).map(|marker| marker.doing);
    assert_eq!(doing(json!({ "status": "busy" })), Some(Some(Doing::Working)));
    assert_eq!(doing(json!({ "status": "waiting" })), Some(Some(Doing::Waiting)));
    assert_eq!(doing(json!({ "status": "shell" })), Some(Some(Doing::Command)));
    assert_eq!(doing(json!({ "status": "idle", "kind": "interactive" })), Some(Some(Doing::Idle)));
    // No word of its status, or one that is not known: the row has no word of it and the folder stays in its place.
    for status in [json!(null), json!("dreaming"), json!(""), json!(3), json!(["busy"])] {
        assert_eq!(doing(json!({ "status": status })), Some(None), "{status}");
    }
    assert_eq!(doing(json!({})), Some(None));
    // A session that was begun in the background says so while it is idle or says nothing, and says what it does while it works or is held.
    assert_eq!(doing(json!({ "kind": "bg", "status": "idle" })), Some(Some(Doing::Background)));
    assert_eq!(doing(json!({ "kind": "bg" })), Some(Some(Doing::Background)));
    assert_eq!(doing(json!({ "kind": "bg", "status": "busy" })), Some(Some(Doing::Working)));
    assert_eq!(doing(json!({ "kind": "bg", "status": "waiting" })), Some(Some(Doing::Waiting)));
    assert!(Doing::Waiting.asks() && !Doing::Working.asks() && !Doing::Idle.asks(), "only a session that is held for the person asks something of them");
}

#[test]
fn the_programs_that_supervise_and_a_kind_that_is_not_known_are_no_session() {
    for kind in [json!("daemon"), json!("daemon-worker"), json!("agent"), json!(""), json!("BG"), json!(null), json!(5), json!(["bg"])] {
        assert_eq!(marker_with(json!({ "kind": kind })), None, "{kind}");
    }
    for kind in [json!("interactive"), json!("bg")] {
        assert!(marker_with(json!({ "kind": kind })).is_some(), "{kind}");
    }
    assert!(marker_with(json!({})).is_some(), "a file that says no kind is a session in a terminal, as the files of before the kinds were");
}

#[test]
fn the_name_that_claude_code_gives_a_session_is_its_title_and_a_transcript_is_the_title_of_one_with_none() {
    let marker = marker_with(json!({ "name": "  Port   the\nparser\t" })).unwrap();
    assert_eq!(marker.name.as_deref(), Some("Port the parser"));
    let transcript = |id: &str| Some(past(Product::Claude, id, APP, "First words of the transcript", instant(5)));
    let named = by_pid(&[marker], |_| Program::There(None), transcript);
    assert_eq!(named[0].title, "Port the parser", "the name that its own list of agents shows");
    let unnamed = marker_with(json!({})).unwrap();
    assert_eq!(unnamed.name, None);
    assert_eq!(by_pid(&[unnamed], |_| Program::There(None), transcript)[0].title, "First words of the transcript");
    for name in [json!(""), json!(" \n\t "), json!(7), json!(null), json!(["a"])] {
        assert_eq!(marker_with(json!({ "name": name })).unwrap().name, None, "{name}");
    }
    let long = marker_with(json!({ "name": "word ".repeat(60) })).unwrap().name.unwrap();
    assert!(long.chars().count() <= 90 && long.ends_with('\u{2026}'), "{long:?}");
}

#[test]
fn a_program_that_began_long_after_the_one_the_file_names_is_another_that_was_given_the_number() {
    let started_ms = (1_800_000_000 + 100) * 1000;
    let marker = marker_of(&marker_text(10, "s-1", APP, started_ms), None).unwrap();
    assert_eq!(marker.written, None, "only the file's own word of when the program began is there to go by");
    let transcript = |id: &str| Some(past(Product::Claude, id, APP, "t", instant(100)));
    let other = by_pid(std::slice::from_ref(&marker), |_| Program::There(Some(instant(100 + 121))), transcript);
    assert!(other.is_empty(), "it began two minutes and a second after the file says it did");
    let same = by_pid(std::slice::from_ref(&marker), |_| Program::There(Some(instant(100 + 119))), transcript);
    assert_eq!(ids(&same), ["s-1"]);
}

#[test]
fn what_a_session_does_is_the_word_of_the_firmest_source_and_a_blank_is_filled_from_the_other() {
    let roots = roots(&[APP]);
    let mut from_pid = one(Product::Claude, "same", APP, Known::Pid, Some(instant(50)), instant(90));
    from_pid.doing = Some(Doing::Working);
    let from_file = one(Product::Claude, "same", APP, Known::File, None, instant(95));
    let mut from_list = one(Product::Claude, "same", APP, Known::Acp, None, instant(10));
    from_list.doing = Some(Doing::Idle);
    for (parts, expect) in [([&from_pid, &from_file], Doing::Working), ([&from_file, &from_pid], Doing::Working), ([&from_pid, &from_list], Doing::Working), ([&from_list, &from_pid], Doing::Working)] {
        let listed = merge(parts.iter().map(|part| (*part).clone()).collect(), &[], Scope::Folders(&roots));
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].doing, Some(expect), "the firmest source's word, or the only one there is");
    }
    // A firmer source that says nothing leaves the word of the other.
    let silent = one(Product::Claude, "same", APP, Known::Pid, None, instant(90));
    let listed = merge(vec![silent, from_list], &[], Scope::Folders(&roots));
    assert_eq!(listed[0].doing, Some(Doing::Idle));
}

// ---- the readers: what each says when there is nothing, or nothing can be read ---------------------------------------------------

#[test]
fn the_reader_of_claude_code_has_nothing_to_read_where_it_never_ran_and_says_so_where_its_folder_cannot_be_read() {
    let dir = folder("claude-reader");
    let homes = homes_in(&dir);
    let look = Look { homes: homes.clone(), roots: roots_of(&dir), now: SystemTime::now(), caches: Vec::new() };
    assert_eq!(claude_registry(&look), Reading::Absent, "no folder of its own: it never ran here");
    // The place of the pid files is a file: it cannot be read, which is not the same as nothing being there.
    std::fs::create_dir_all(&homes.claude).unwrap();
    std::fs::write(homes.claude.join("sessions"), "not a folder").unwrap();
    let Reading::Unreadable(why) = claude_registry(&look) else { panic!("a list that cannot be read is said so") };
    assert!(!why.is_empty() && !why.contains("os error"), "{why:?}");
    // A folder that is there and holds no pid file: nothing runs, and that is an answer.
    std::fs::remove_file(homes.claude.join("sessions")).unwrap();
    std::fs::create_dir_all(homes.claude.join("sessions")).unwrap();
    assert_eq!(claude_registry(&look), Reading::Said(Vec::new()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn omp_and_pi_that_are_told_one_folder_for_their_sessions_are_not_told_apart_and_pi_says_nothing() {
    let dir = folder("omp-and-pi");
    let (now, root) = (SystemTime::now(), dir.join("proj"));
    std::fs::create_dir_all(&root).unwrap();
    let mut homes = homes_in(&dir);
    homes.pi = homes.omp.clone();
    omp_file(&homes, &root, "shared-1", "asked in one folder", 2, now);
    let look = Look { homes, roots: roots_of(&root), now, caches: Vec::new() };
    assert_eq!(write_clock(Product::Pi, &look), Reading::Absent, "whose it is cannot be said, and it is omp's");
    let Reading::Said(found) = write_clock(Product::Omp, &look) else { panic!("omp reads its own folder") };
    assert_eq!(ids(&found), ["shared-1"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_card_says_how_what_runs_is_read_and_the_agent_whose_list_needs_a_server_says_nothing() {
    let mut ways: Vec<(&str, Option<Way>)> = Product::all().iter().map(|product| (product.key(), product.spec().running.map(|reader| reader.way))).collect();
    ways.sort_unstable_by_key(|(key, _)| *key);
    assert_eq!(
        ways,
        [
            // Mended to the new fact (the door of Antigravity): Antigravity is a product now (its program, `agy`, is its key), and its card has no reader: where it keeps what runs is not known.
            ("agy", None),
            ("claude", Some(Way::Files)),
            ("codex", Some(Way::Files)),
            ("cursor-agent", Some(Way::Command)),
            // Mended to the new fact (the door of Devin): Devin is a product now, and its card has no reader either: its sessions are asked of it too.
            ("devin", None),
            // Mended to the new fact (the door of Droid): Droid is a product now, and its card has no reader: its sessions are asked of it, and no list of what runs is read.
            ("droid", None),
            ("dsh", Some(Way::Files)),
            // Gemini CLI keeps no list of what runs and has no server to ask: a card with no reader (this pin first left it out, and `Product::all` does name it).
            ("gemini", None),
            // Mended to the new fact (the door of Grok): Grok is a product now, and its card has no reader (build272): no list of what runs that a program which only looks can read.
            ("grok", None),
            // Mended to the new fact (the door of Hermes Agent): Hermes Agent is a product now, and its card has no reader: its sessions are asked of it, and no list of what runs is read.
            ("hermes", None),
            ("omp", Some(Way::Files)),
            // OpenCode lists its sessions only through a server that its person starts and names (`opencode serve`), and keeps them in a database: no list that is read.
            ("opencode", None),
            ("pi", Some(Way::Files)),
        ]
    );
}

// ---- Codex, omp and pi: the file that is written as it goes -----------------------------------------------------------------

#[test]
fn a_file_written_less_than_the_going_time_ago_is_a_running_session_and_the_boundary_is_the_lists_own() {
    let now = instant(1_000);
    let ago = |secs: u64| now - Duration::from_secs(secs);
    let pasts = [
        past(Product::Codex, "fresh", APP, "just now", ago(1)),
        past(Product::Omp, "almost", APP, "almost over", ago(LIVE.as_secs() - 1)),
        past(Product::Pi, "edge", APP, "at the edge", ago(LIVE.as_secs())),
        past(Product::Codex, "old", APP, "an hour ago", ago(3_600)),
        past(Product::Omp, "ahead", APP, "a file dated ahead of the clock", now + Duration::from_secs(60)),
    ];
    let found = by_write(&pasts, now);
    assert_eq!(ids(&found), ["fresh", "almost"], "the edge is where the list of earlier sessions takes a session back");
    for running in &found {
        assert_eq!((running.known, running.since), (Known::File, None));
    }
    assert_eq!(found[0].title, "just now");
    assert_eq!(found[0].file, pasts[0].file);
}

#[test]
fn a_session_that_was_put_away_or_has_an_id_that_cannot_be_typed_is_not_listed_even_when_it_is_written_to() {
    let now = instant(1_000);
    let mut away = past(Product::Codex, "away", APP, "put away", now);
    away.archived = true;
    let pasts = [away, past(Product::Codex, "--resume", APP, "dash", now), past(Product::Codex, "a b", APP, "space", now), past(Product::Codex, "", APP, "none", now)];
    assert!(by_write(&pasts, now).is_empty());
}

// ---- what they said they had ------------------------------------------------------------------------------------------------

fn said(id: &str, folder: &str, title: Option<&str>, at: Option<u64>) -> asked::Said {
    asked::Said { agent: String::new(), id: id.into(), cwd: folder.into(), title: title.map(str::to_string), at }
}

fn cache(agent: &str, when: SystemTime, sessions: Vec<asked::Said>) -> asked::Cache {
    asked::Cache { agent: agent.into(), root: APP.into(), machine: None, when: when.duration_since(UNIX_EPOCH).unwrap().as_secs(), sessions }
}

fn secs(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).unwrap().as_secs()
}

#[test]
fn an_agent_that_says_when_a_session_was_updated_is_believed_while_its_answer_is_fresh() {
    let (now, answered) = (instant(1_000), instant(980));
    let caches = [cache(
        "Cursor Agent",
        answered,
        vec![
            said("c-running", APP, Some("Port the parser"), Some(secs(answered) - 5)),
            said("c-older", APP, Some("Updated a while before it answered"), Some(secs(answered) - 120)),
            said("c-ahead", APP, Some("Updated after it answered"), Some(secs(answered) + 60)),
            said("c-no-time", APP, Some("No time"), None),
        ],
    )];
    let found = by_asked(&caches, now, |_, _| None);
    assert_eq!(ids(&found), ["c-running"]);
    assert_eq!((found[0].product, found[0].known), (Product::Cursor, Known::Acp));
    assert_eq!((found[0].title.as_str(), found[0].folder.clone(), found[0].at), ("Port the parser", PathBuf::from(APP), instant(975)));
    // The same answer, a minute and a bit later: it says what ran then, and no more.
    assert!(by_asked(&caches, instant(980) + ASKED_FRESH + Duration::from_secs(1), |_, _| None).is_empty());
    // And an answer dated ahead of the clock is no answer that was given.
    assert!(by_asked(&caches, instant(900), |_, _| None).is_empty());
}

#[test]
fn an_agent_whose_log_is_kept_by_the_file_system_is_looked_at_again_by_the_time_of_its_file() {
    let (now, answered) = (instant(5_000), instant(100));
    // dsh gave no time, and its answer is old (it is asked every ten minutes): its log says it is written to now.
    let caches = [cache("dsh", answered, vec![said("d-writing", APP, Some("Write the docs"), None), said("d-quiet", APP, Some("Over"), None)])];
    let found = by_asked(&caches, now, |product, said| {
        assert_eq!(product, Product::Dsh);
        Some(if said.id == "d-writing" { now - Duration::from_secs(4) } else { now - Duration::from_secs(600) })
    });
    assert_eq!(ids(&found), ["d-writing"]);
    assert_eq!((found[0].known, found[0].at), (Known::File, instant(4_996)));
    // A log that is not there is no word, and the answer decides, which is too old.
    assert!(by_asked(&caches, now, |_, _| None).is_empty());
}

#[test]
fn what_an_agent_said_that_cannot_be_used_is_left_out() {
    let (now, answered) = (instant(1_000), instant(995));
    let at = Some(secs(answered) - 1);
    let caches = [
        cache("Nobody Agent", answered, vec![said("n-1", APP, Some("An agent that is not known"), at)]),
        cache(
            "OpenCode",
            answered,
            vec![
                said("--resume", APP, Some("an id that is an option"), at),
                said("o x", APP, Some("an id with a space"), at),
                said("o-nowhere", "  ", Some("no folder"), at),
                said("o-ok", APP, Some("Two\nlines  and a very long tail ".repeat(20).as_str()), at),
            ],
        ),
    ];
    let found = by_asked(&caches, now, |_, _| None);
    assert_eq!(ids(&found), ["o-ok"]);
    assert!(!found[0].title.contains('\n') && found[0].title.chars().count() <= 100, "one short line: {:?}", found[0].title);
}

#[test]
fn the_window_never_says_that_an_agent_runs_from_a_list_that_has_no_running_flag() {
    // Homes that are made of nothing: a name that reads no file of whoever runs the test.
    let homes = Homes { claude: PathBuf::from("/nowhere/claude"), codex: PathBuf::from("/nowhere/codex"), omp: PathBuf::from("/nowhere/omp"), pi: PathBuf::from("/nowhere/pi") };
    let told = said("s-1", APP, Some("A title"), Some(1_800_000_000));
    // Cursor Agent and OpenCode say when a session was updated and nothing of whether it runs (and asking starts the agent): the window gives them
    // the oldest time there is, so that what they name is an earlier session until a real check says where their files tell better.
    for product in [Product::Cursor, Product::OpenCode] {
        assert_eq!(file_clock(&homes, product, &told), Some(UNIX_EPOCH), "{product:?}");
    }
    let caches = [cache("OpenCode", instant(1_000), vec![said("o-fresh", APP, Some("Updated a second ago"), Some(secs(instant(999))))])];
    assert!(by_asked(&caches, instant(1_000), |product, said| file_clock(&homes, product, said)).is_empty(), "a list alone claims nothing");
    // The agents whose files are read as files have no clock to give here, and a dsh session whose folder is not there has none either.
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Dsh] {
        assert_eq!(file_clock(&homes, product, &told), None, "{product:?}");
    }
}

// ---- what is put together ----------------------------------------------------------------------------------------------------

#[test]
fn a_session_that_a_pane_of_this_window_holds_is_not_listed_and_nor_is_one_of_another_folder() {
    let found = vec![
        one(Product::Claude, "held", APP, Known::Pid, None, instant(10)),
        one(Product::Codex, "here", APP, Known::File, None, instant(20)),
        one(Product::Omp, "inside", APP_CRATE, Known::File, None, instant(30)),
        one(Product::Omp, "elsewhere", OTHER, Known::File, None, instant(40)),
        one(Product::Omp, "nowhere", "", Known::File, None, instant(50)),
        one(Product::Omp, "climbing", &format!("{APP}/../../../etc"), Known::File, None, instant(60)),
    ];
    let roots = roots(&[APP]);
    let listed = merge(found.clone(), &["held"], Scope::Folders(&roots));
    let mut got = ids(&listed);
    got.sort_unstable();
    assert_eq!(got, ["here", "inside"]);
    // Every folder: the one of another project is listed, and one that says no place or climbs out of where it began is, as it is, a folder.
    let everywhere = merge(found, &["held"], Scope::Everywhere);
    assert_eq!(everywhere.len(), 5);
    assert!(!ids(&everywhere).contains(&"held"));
}

#[test]
fn two_sources_that_name_one_session_are_one_row_made_of_both() {
    let mut from_pid = one(Product::Claude, "same", APP, Known::Pid, Some(instant(50)), instant(90));
    from_pid.title = String::new();
    let mut from_file = one(Product::Claude, "same", APP, Known::File, Some(instant(40)), instant(95));
    from_file.title = "Named by its file".into();
    from_file.file = Some(PathBuf::from("/files/same.jsonl"));
    let mut from_list = one(Product::Claude, "same", APP, Known::Acp, None, instant(10));
    from_list.title = "Named by its answer".into();
    let roots = roots(&[APP]);
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
        let parts = [from_pid.clone(), from_file.clone(), from_list.clone()];
        let listed = merge(order.iter().map(|at| parts[*at].clone()).collect(), &[], Scope::Folders(&roots));
        assert_eq!(listed.len(), 1, "{order:?}");
        let row = &listed[0];
        assert_eq!(row.known, Known::Pid, "{order:?}: the firmest way of knowing");
        assert_eq!(row.title, "Named by its file", "{order:?}: a blank is filled from the next firmest");
        assert_eq!((row.since, row.at), (Some(instant(40)), instant(95)), "{order:?}: the earlier start and the later write");
        assert_eq!(row.file, Some(PathBuf::from("/files/same.jsonl")), "{order:?}");
    }
    // Ids of different agents do not meet.
    let two = merge(
        vec![one(Product::Claude, "7", APP, Known::Pid, None, instant(1)), one(Product::Codex, "7", APP, Known::File, None, instant(2))],
        &[],
        Scope::Everywhere,
    );
    assert_eq!(two.len(), 2);
}

#[test]
fn the_list_is_the_newest_first_and_the_same_every_time() {
    let found = vec![
        one(Product::Codex, "b", APP, Known::File, Some(instant(100)), instant(900)),
        one(Product::Omp, "c", APP, Known::File, Some(instant(300)), instant(100)),
        one(Product::Claude, "a", APP, Known::Pid, Some(instant(200)), instant(500)),
        // No word of when it began: its last write stands in.
        one(Product::Pi, "d", APP, Known::File, None, instant(250)),
        // The same start: the later write first, then the agent, then the id.
        one(Product::Codex, "e2", APP, Known::File, Some(instant(50)), instant(60)),
        one(Product::Codex, "e1", APP, Known::File, Some(instant(50)), instant(60)),
        one(Product::Claude, "e0", APP, Known::File, Some(instant(50)), instant(60)),
    ];
    let expect = ["c", "d", "a", "b", "e0", "e1", "e2"];
    let roots = roots(&[APP]);
    for turn in 0..found.len() {
        let mut shuffled = found.clone();
        shuffled.rotate_left(turn);
        assert_eq!(ids(&merge(shuffled, &[], Scope::Folders(&roots))), expect, "rotated by {turn}");
    }
}

#[test]
fn the_window_counts_from_the_first_time_it_saw_a_session_unless_its_source_says_more() {
    let mut memory = Memory::default();
    let read = |memory: &mut Memory, secs: u64, with: &[(&str, Option<SystemTime>)]| {
        let mut found: Vec<Running> = with.iter().map(|(id, since)| one(Product::Codex, id, APP, Known::File, *since, instant(secs))).collect();
        memory.settle(&mut found, instant(secs));
        found.iter().map(|running| (running.id.clone(), running.since.unwrap())).collect::<Vec<_>>()
    };
    assert_eq!(read(&mut memory, 1_000, &[("a", None), ("b", Some(instant(100)))]), [("a".to_string(), instant(1_000)), ("b".to_string(), instant(100))]);
    // Five seconds later: `a` has the time it was first seen at.
    assert_eq!(read(&mut memory, 1_005, &[("a", None)]), [("a".to_string(), instant(1_000))]);
    // It stopped and began again: it is a run of its own.
    assert!(read(&mut memory, 1_010, &[]).is_empty());
    assert_eq!(read(&mut memory, 1_015, &[("a", None)]), [("a".to_string(), instant(1_015))]);
    // A window that did not look for longer than it forgets after has not seen what is there now.
    assert_eq!(read(&mut memory, 1_015 + FORGET_AFTER.as_secs() + 1, &[("a", None)]), [("a".to_string(), instant(1_046))]);
    // A clock that went back is a window that did not look: nothing is carried over.
    assert_eq!(read(&mut memory, 500, &[("a", None)]), [("a".to_string(), instant(500))]);
}

// ---- the look at the files of a computer ------------------------------------------------------------------------------------

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-running-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

fn json_in(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap();
    quoted[1..quoted.len() - 1].to_string()
}

/// A file of lines that was last written `age` seconds before `now`.
fn write(path: &Path, lines: &[String], age: u64, now: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = std::fs::File::create(path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(now - Duration::from_secs(age)).unwrap();
}

fn claude_file(homes: &Homes, root: &Path, id: &str, asked: &str, age: u64, now: SystemTime) {
    let cwd = root.to_str().unwrap();
    let line = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"{asked}"}}}}"#, cwd = json_in(cwd));
    write(&homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl")), &[line], age, now);
}

fn marker_file(homes: &Homes, name: &str, text: &str, age: u64, now: SystemTime) {
    write(&homes.claude.join("sessions").join(name), &[text.to_string()], age, now);
}

fn codex_file(homes: &Homes, root: &Path, id: &str, asked: &str, age: u64, now: SystemTime) {
    let cwd = root.to_str().unwrap();
    let rollout = [
        format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd)),
        format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"{asked}"}}}}"#),
    ];
    write(&homes.codex.join(format!("sessions/2026/10/12/rollout-2026-10-12T10-00-00-{id}.jsonl")), &rollout, age, now);
}

fn omp_file(homes: &Homes, root: &Path, id: &str, asked: &str, age: u64, now: SystemTime) {
    let cwd = root.to_str().unwrap();
    let lines = [
        r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#, cwd = json_in(cwd)),
        format!(r#"{{"type":"message","id":"m1","message":{{"role":"user","content":[{{"type":"text","text":"{asked}"}}]}}}}"#),
    ];
    write(&homes.omp.join("sessions").join(omp_folder(root)).join(format!("2026-10-12T10-00-00-000Z_{id}.jsonl")), &lines, age, now);
}

/// A number that no program has: the largest one there is, which no system hands out.
fn gone_pid() -> i64 {
    i64::from(i32::MAX)
}

#[test]
fn the_files_of_a_computer_say_what_runs_in_a_folder_and_leave_out_the_stale_the_foreign_and_the_corrupt() {
    let dir = folder("read");
    let (now, root, other) = (SystemTime::now(), dir.join("proj"), dir.join("another"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let homes = homes_in(&dir);
    let (cwd, other_cwd) = (root.to_str().unwrap(), other.to_str().unwrap());
    let me = i64::from(std::process::id());

    // Claude Code: a program that is there (this one), its transcript, and the ones that are not.
    claude_file(&homes, &root, "running", "what was asked in Claude", 2, now);
    marker_file(&homes, "1.json", &marker_text(me, "running", cwd, 0), 1, now);
    claude_file(&homes, &root, "stopped", "a session whose program is gone", 3_600, now);
    marker_file(&homes, "2.json", &marker_text(gone_pid(), "stopped", cwd, 0), 3_600, now);
    claude_file(&homes, &other, "foreign", "the same program, in another folder", 2, now);
    marker_file(&homes, "3.json", &marker_text(me, "foreign", other_cwd, 0), 1, now);
    marker_file(&homes, "4.json", "this is not json at all", 600, now);
    marker_file(&homes, "5.json", &marker_text(me, "--resume", cwd, 0), 600, now);
    marker_file(&homes, "6.txt", &marker_text(me, "wrong-name", cwd, 0), 600, now);
    // No transcript yet: the session of a program that no one has spoken in, in the folder.
    marker_file(&homes, "7.json", &marker_text(me, "unspoken", cwd, 0), 1, now);

    // Codex and omp: one written a moment ago and one an hour ago each, and one of another folder.
    codex_file(&homes, &root, "cx-fresh", "what was asked in Codex", 3, now);
    codex_file(&homes, &root, "cx-old", "asked an hour ago", 3_600, now);
    codex_file(&homes, &other, "cx-foreign", "asked elsewhere", 3, now);
    omp_file(&homes, &root, "omp-fresh", "what was asked in omp", 4, now);
    omp_file(&homes, &root, "omp-old", "asked long ago", 7_200, now);

    let roots = roots_of(&root);
    let mut found = merge(read_running(&homes, &roots, now), &[], Scope::Folders(&roots));
    found.sort_by(|a, b| a.id.cmp(&b.id));
    let listed: Vec<(&str, Known, &str)> = found.iter().map(|running| (running.id.as_str(), running.known, running.title.as_str())).collect();
    assert_eq!(
        listed,
        [
            ("cx-fresh", Known::File, "what was asked in Codex"),
            ("omp-fresh", Known::File, "what was asked in omp"),
            ("running", Known::Pid, "what was asked in Claude"),
            ("unspoken", Known::Pid, ""),
        ]
    );
    let claude = found.iter().find(|running| running.id == "running").unwrap();
    assert_eq!(claude.folder, root);
    assert!(claude.since.is_some(), "the system says when the program began");
    // The same files, all folders: the foreign ones too, and the sessions of an hour ago still not.
    let everywhere = merge(read_running(&homes, &[root.clone(), other.clone()], now), &[], Scope::Everywhere);
    let mut got = ids(&everywhere);
    got.sort_unstable();
    assert_eq!(got, ["cx-foreign", "cx-fresh", "foreign", "omp-fresh", "running", "unspoken"]);
    // A session that a pane of this window is in is the pane's row.
    let held = merge(read_running(&homes, &roots, now), &["running", "cx-fresh"], Scope::Folders(&roots));
    let mut got = ids(&held);
    got.sort_unstable();
    assert_eq!(got, ["omp-fresh", "unspoken"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_computer_with_no_files_of_agents_has_nothing_running_and_a_crowd_of_markers_is_read_to_a_bound() {
    let dir = folder("none");
    let (now, root) = (SystemTime::now(), dir.join("proj"));
    std::fs::create_dir_all(&root).unwrap();
    let homes = homes_in(&dir);
    assert!(read_running(&homes, &roots_of(&root), now).is_empty(), "no folder of any agent");
    // Four hundred files that say the same program: only so many are read, and what is read is listed once.
    let me = i64::from(std::process::id());
    for n in 0..400 {
        marker_file(&homes, &format!("m{n}.json"), &marker_text(me, &format!("crowd-{n}"), root.to_str().unwrap(), 0), 10, now);
    }
    let found = merge(read_running(&homes, &roots_of(&root), now), &[], Scope::Folders(&roots_of(&root)));
    assert!(!found.is_empty() && found.len() <= 256, "{} listed", found.len());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_program_is_looked_at_by_its_number_and_a_number_that_cannot_be_one_is_gone() {
    assert_eq!(Program::look(0), Program::Gone);
    assert_eq!(Program::look(-1), Program::Gone);
    assert_eq!(Program::look(i64::MAX), Program::Gone);
    assert_eq!(Program::look(gone_pid()), Program::Gone);
    let Program::There(began) = Program::look(i64::from(std::process::id())) else { panic!("this program is there") };
    if let Some(began) = began {
        assert!(began <= SystemTime::now() + Duration::from_secs(2), "it began before now");
    }
}
