//! A session in which nothing was said is no session (fix130, g5): a file or a folder that an agent makes when a session begins, with its header and no turn
//! after it, is no row of a list. The facts are the orchestrator's canary of 2026-10-29 (`.par/ref/real_checks_2026-10-29.md`): a run of omp leaves a session file
//! and a run of dsh leaves a session folder. omp's own list had it (with only an id, a folder and a time); dsh's own `session/list` had it in the canary's report
//! of 02:03 (with only an id and a folder) and had no item in the raw handshake before it, so the list that the Sessions card shows is cut as well as the files.
//! omp's file here is shaped as its real ones are (`live.rs` has the same lines): a `title` record with no title (`source: auto`), then the `session` header with
//! the id, the cwd and a time, and no `message` after it. dsh's is a folder with the log (`session.v3.jsonl.zstd`, its header in the first frame) and one more
//! entry: what that one is called is not claimed here, and the reader takes the log file and looks at no other name. The records of a turn have the shape that
//! `acp/dsh_history.rs` reads. NO file is removed by anything in these tests or in what they try: a person's file is only not listed.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::dsh::{dsh_project_key, dsh_segment, dsh_session_has_no_turn};
use std::io::Write;

const ID: &str = "01a14ffa-3e4a-75ce-9d6b-8ee87c471914";
const ASKED: &str = "why is the build slow";

/// A folder of the test's own with a project in it, the homes of the agents beside it, and the time that the lists are read at.
struct Place {
    _keep: Scratch,
    dir: PathBuf,
    root: PathBuf,
    homes: Homes,
    now: SystemTime,
}

fn place(name: &str) -> Place {
    let keep = Scratch::new(name);
    let dir = keep.create().to_path_buf();
    let root = dir.join("app");
    std::fs::create_dir_all(&root).unwrap();
    let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
    Place { _keep: keep, dir, root, homes, now: SystemTime::now() }
}

/// Every list that is made of what the agents keep on disk, as `(who, id, title)` for each row of each: the project's (`earlier`, which also feeds Spend and the
/// command `cursio sessions`), the one that the Sessions card is given (`earlier_listed`, and `project::threads::listed` with what the agents say they have),
/// and the one of every folder, which only a build with a window has (`LISTS`).
fn listed_everywhere(place: &Place) -> Vec<(Product, String, String)> {
    let mut found = Vec::new();
    let mut take = |past: Vec<Past>| found.extend(past.into_iter().map(|past| (past.product, past.id, past.title)));
    take(earlier(&place.root, &place.homes, 20, place.now));
    take(earlier_listed(&place.root, &place.homes, 20, place.now));
    take(crate::project::threads::listed(&place.root, &place.homes, &place.dir.join("asked"), 20, place.now));
    #[cfg(feature = "gui")]
    take(earlier_everywhere(&place.homes, 20, place.now));
    found
}

/// How many lists `listed_everywhere` reads: the last of them is the window's.
const LISTS: usize = if cfg!(feature = "gui") { 4 } else { 3 };

fn json_of(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

/// That no list has a row, with what each has said if one has.
fn nothing_is_listed(place: &Place, why: &str) {
    let found = listed_everywhere(place);
    assert!(found.is_empty(), "{why}: {found:?}");
}

// ---- omp ----

/// The file of the session `ID` of omp in the project's folder, written as `lines` say, an hour ago (a file that is written to a moment ago is a session that is
/// going on, which is another reason for it to be left out).
fn write_omp(place: &Place, lines: &[String]) -> PathBuf {
    let folder = place.homes.omp.join("sessions").join(omp_folder(&place.root));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("2026-10-29T02-15-50-123Z_{ID}.jsonl"));
    let mut file = File::create(&path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(place.now - Duration::from_secs(3600)).unwrap();
    path
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn an_omp_file_with_its_header_and_no_turn_is_no_row_of_any_list_and_a_turn_makes_it_one() {
    let place = place("no-turn-omp");
    let title = r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string();
    let header = format!(r#"{{"type":"session","version":3,"id":"{ID}","timestamp":"2026-10-29T02:15:50.123Z","cwd":{}}}"#, json_of(&place.root.to_string_lossy()));
    // What pi documents after its header and omp keeps in the same way: the settings the session began with. They are records, and no turn.
    let settings = [
        r#"{"type":"model_change","id":"a1","parentId":null,"timestamp":"2026-10-29T02:15:50.200Z","provider":"provider-a","modelId":"model-a"}"#.to_string(),
        r#"{"type":"thinking_level_change","id":"a2","parentId":"a1","timestamp":"2026-10-29T02:15:50.300Z","thinkingLevel":"high"}"#.to_string(),
    ];
    let asked = format!(r#"{{"type":"message","id":"m1","parentId":"a2","message":{{"role":"user","content":[{{"type":"text","text":"{ASKED}"}}]}}}}"#);

    // The header alone; the title record that omp writes before it; and the settings after it.
    let path = write_omp(&place, std::slice::from_ref(&header));
    nothing_is_listed(&place, "the header alone is no session");
    write_omp(&place, &[title.clone(), header.clone()]);
    nothing_is_listed(&place, "with the empty title that omp writes first");
    write_omp(&place, &[title.clone(), header.clone(), settings[0].clone(), settings[1].clone()]);
    nothing_is_listed(&place, "with the settings it began with");
    assert!(path.is_file(), "the file is where it was: it is only not listed");

    // The same file after the first thing that a person asked is a session, in each of the lists that read files.
    write_omp(&place, &[title, header, settings[0].clone(), settings[1].clone(), asked]);
    let found = listed_everywhere(&place);
    assert_eq!(found.len(), LISTS, "{found:?}");
    assert!(found.iter().all(|row| *row == (Product::Omp, ID.to_string(), ASKED.to_string())), "{found:?}");
}

// ---- dsh ----

/// The folder of the session `ID` of dsh in the project's, with its log of one frame for each of `frames` (as dsh appends them) and one more entry, written an hour
/// ago. The log is the one that the reader takes; the other entry is a stand-in whose real name is not claimed.
fn write_dsh(place: &Place, frames: &[&str]) -> PathBuf {
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    let cwd = place.root.to_string_lossy().into_owned();
    let folder = place.dir.join(".dsh").join("sessions").join(dsh_project_key(&cwd)).join(dsh_segment(ID));
    std::fs::create_dir_all(&folder).unwrap();
    let mut bytes = Vec::new();
    for frame in frames {
        bytes.extend_from_slice(&compress_to_vec(frame.as_bytes(), CompressionLevel::Uncompressed));
    }
    let log = folder.join("session.v3.jsonl.zstd");
    std::fs::write(&log, bytes).unwrap();
    File::options().write(true).open(&log).unwrap().set_modified(place.now - Duration::from_secs(3600)).unwrap();
    std::fs::write(folder.join("meta.json"), "{}").unwrap();
    log
}

/// The header of dsh's log, as `session/new` writes it, and the first record of a turn: the person's `user/message` (as `dsh_history.rs` reads one, with the
/// kind in `type`), or the one that a plugin puts there (its source is the plugin's).
fn dsh_header(place: &Place) -> String {
    format!("{{\"type\":\"session\",\"version\":3,\"id\":\"{ID}\",\"createdAt\":1700000000000,\"cwd\":{}}}\n", json_of(&place.root.to_string_lossy()))
}

fn dsh_user_message(source: &str, text: &str) -> String {
    format!(
        "{{\"type\":\"user/message\",\"seq\":1,\"time\":1700000000100,\"data\":{{\"source\":{{\"kind\":\"{source}\"}},\"content\":[{{\"type\":\"text\",\"text\":{}}}]}},\"surfaceOp\":\"append\"}}\n",
        json_of(text)
    )
}

#[test]
fn a_dsh_log_that_is_only_its_header_is_no_row_of_any_list_and_its_first_turn_makes_it_a_log_that_is_read() {
    let place = place("no-turn-dsh");
    let header = dsh_header(&place);
    let turn = dsh_user_message("user", ASKED);

    // The folder with its log of one frame and its other entry, and nothing said in it.
    let log = write_dsh(&place, &[&header]);
    nothing_is_listed(&place, "a log that is its header is no session, not even the one that `earlier` keeps for Spend and `cursio sessions`");
    assert!(log.is_file() && log.with_file_name("meta.json").is_file(), "nothing was taken away: it is only not listed");

    // The first turn is the second frame. `earlier` reads the log then (it is what Spend and `cursio sessions` read), and the Sessions card still does not list
    // it from the file: dsh says what it has (`VendorSpec::asked_sessions`; the next test is that list).
    write_dsh(&place, &[&header, &turn]);
    let found = earlier(&place.root, &place.homes, 20, place.now);
    assert_eq!(found.iter().map(|past| (past.product, past.id.as_str(), past.title.as_str())).collect::<Vec<_>>(), [(Product::Dsh, ID, ASKED)]);
    assert!(earlier_listed(&place.root, &place.homes, 20, place.now).is_empty(), "the card lists dsh by what it says it has");
    #[cfg(feature = "gui")]
    assert!(earlier_everywhere(&place.homes, 20, place.now).is_empty(), "dsh's sessions are not in files, as far as the list of every folder goes");
}

#[test]
fn what_a_plugin_wrote_into_the_log_is_no_turn_and_a_log_that_is_not_known_is_never_taken_for_empty() {
    let place = place("no-turn-dsh-shapes");
    let header = dsh_header(&place);
    // A plugin's context is a `user/message` whose source is the plugin: nobody said anything, and the session is still none.
    write_dsh(&place, &[&header, &dsh_user_message("plugin", "context that a plugin put in")]);
    nothing_is_listed(&place, "a plugin's message is no turn");
    // The kind may be in `event`, as `dsh_head_info` has always read it.
    let old = format!("{{\"type\":\"event\",\"seq\":1,\"event\":\"user/message\",\"data\":{{\"source\":{{\"kind\":\"user\"}},\"content\":[{{\"type\":\"text\",\"text\":\"{ASKED}\"}}]}}}}\n");
    write_dsh(&place, &[&header, &old]);
    assert_eq!(earlier(&place.root, &place.homes, 20, place.now).len(), 1, "a person's message in the other shape is a turn all the same");
    // No header, or lines that are not records: not said to be empty. A session is never taken for empty on a guess.
    let reply = "{\"type\":\"assistant/message\",\"seq\":2,\"data\":{\"message\":{\"id\":\"a1\",\"content\":\"hello\"}}}\n";
    write_dsh(&place, &[reply]);
    assert_eq!(earlier(&place.root, &place.homes, 20, place.now).len(), 1, "no header to read: it stays");
    write_dsh(&place, &["this is not a record\n"]);
    assert_eq!(earlier(&place.root, &place.homes, 20, place.now).len(), 1, "lines that are not records: it stays");
}

#[test]
fn what_dsh_lists_with_no_title_and_no_time_is_not_a_row_when_nothing_was_said_in_it() {
    // The canary of 2026-10-29: dsh's own `session/list` has the session that `session/new` made, with only `cwd` and `sessionId`. The list that the
    // Sessions card, the one search and `@` show is this one, so that is where such a session has to be left out (`asked::dsh_without_empty_logs`).
    let place = place("no-turn-dsh-listed");
    let (header, turn) = (dsh_header(&place), dsh_user_message("user", ASKED));
    let sessions = place.dir.join(".dsh").join("sessions");
    let cwd = place.root.to_string_lossy().into_owned();
    let said = |id: &str| crate::asked::Said { agent: "dsh".into(), id: id.into(), cwd: cwd.clone(), title: None, at: None };
    let listed = |id: &str| crate::acp::Listed { session_id: id.into(), cwd: cwd.clone(), title: None, updated_at: None, resume: "session/resume".into() };

    // The three that dsh lists: one with nothing said in it (the folder is ID's), one with a turn, and one whose folder is not there.
    let first = write_dsh(&place, &[&header]);
    let second_id = "02b25ffb-4d9f-7b0d-8ee9-9f98d6bd8a25";
    let second = first.parent().unwrap().parent().unwrap().join(dsh_segment(second_id));
    std::fs::create_dir_all(&second).unwrap();
    let mut bytes = Vec::new();
    for frame in [header.replace(ID, second_id), turn] {
        bytes.extend_from_slice(&ruzstd::encoding::compress_to_vec(frame.as_bytes(), ruzstd::encoding::CompressionLevel::Uncompressed));
    }
    std::fs::write(second.join("session.v3.jsonl.zstd"), bytes).unwrap();

    let mut told = vec![said(ID), said(second_id), said("03c36fc0-5eaf-7c1e-9ffa-a0a9e7ce9b36")];
    crate::asked::dsh_without_empty_logs(&sessions, &mut told);
    assert_eq!(told.iter().map(|session| session.id.as_str()).collect::<Vec<_>>(), [second_id, "03c36fc0-5eaf-7c1e-9ffa-a0a9e7ce9b36"], "the one with nothing said in it is out; the one with a turn and the one that cannot be looked into stay");
    let mut over_the_wire = vec![listed(ID), listed(second_id)];
    crate::asked::dsh_listed_without_empty_logs(&sessions, &mut over_the_wire);
    assert_eq!(over_the_wire.iter().map(|session| session.session_id.as_str()).collect::<Vec<_>>(), [second_id], "a window on another computer is told the same list");
    assert!(first.is_file(), "nothing was taken away: it is only not listed");

    // A log that is too big is not looked into at all (a stat and no read), and a damaged one is not read as empty.
    std::fs::write(second.join("session.v3.jsonl.zstd"), vec![0u8; 80 * 1024]).unwrap();
    assert!(!dsh_session_has_no_turn(&sessions, &cwd, second_id), "a log of 80 KiB is not looked into");
    std::fs::write(second.join("session.v3.jsonl.zstd"), b"not zstd").unwrap();
    assert!(!dsh_session_has_no_turn(&sessions, &cwd, second_id), "a log that cannot be decoded stays");
}

#[test]
fn a_dsh_log_that_cannot_be_read_is_kept_in_the_list_it_was_in_and_not_taken_for_a_session_with_no_turn() {
    // The mend above drops what is READ to be a header and nothing else. A file that is no log (bytes that are not frames, a log cut in the middle) may hold
    // a person's turns that cannot be read here, and it is listed as it always was, under the words for a session with no title.
    let place = place("no-turn-dsh-damaged");
    let cwd = place.root.to_string_lossy().into_owned();
    let folder = place.dir.join(".dsh").join("sessions").join(dsh_project_key(&cwd)).join(dsh_segment(ID));
    std::fs::create_dir_all(&folder).unwrap();
    let log = folder.join("session.v3.jsonl.zstd");
    std::fs::write(&log, b"not zstd and not json").unwrap();
    File::options().write(true).open(&log).unwrap().set_modified(place.now - Duration::from_secs(3600)).unwrap();
    let found = earlier(&place.root, &place.homes, 20, place.now);
    assert_eq!(found.iter().map(|past| (past.product, past.title.as_str())).collect::<Vec<_>>(), [(Product::Dsh, "dsh session")], "{found:?}");
    assert!(log.is_file());
}
