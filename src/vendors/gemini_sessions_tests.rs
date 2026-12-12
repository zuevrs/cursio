//! What `gemini_sessions` makes of the chat files that Gemini CLI keeps, and which files it opens to do it.
//!
//! The files are made by the test in a home of its own, in the shape that a real 0.68.0 was SEEN to write (a header, the program's own context as the first record of the user's, a record for each message,
//! `$set` lines that update the header); every word in them is made up. The program is not run, and nothing of a person's own home is read.

use super::gemini_sessions::{fill, home, opened_in_test, sessions_in};
use super::session_picks_fixture::place;
use crate::asked::Said;
use crate::sessions::Product;
use serde_json::json;
use std::path::PathBuf;

const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const C: &str = "cccccccc-0000-4000-8000-000000000003";
const D: &str = "dddddddd-0000-4000-8000-000000000004";
const OTHER: &str = "eeeeeeee-0000-4000-8000-000000000005";

fn header(id: &str, at: &str) -> String {
    json!({"sessionId": id, "projectHash": "0".repeat(64), "startTime": at, "lastUpdated": at, "kind": "main"}).to_string()
}

fn set(at: &str) -> String {
    json!({"$set": {"lastUpdated": at}}).to_string()
}

fn user(at: &str, text: &str) -> String {
    json!({"id": "u1", "timestamp": at, "type": "user", "content": [{"text": text}]}).to_string()
}

/// The first record of the user's in every chat file: the program's own context, which nobody typed.
fn context(at: &str) -> String {
    user(at, "<session_context>\nToday is a made-up day.\nThe folder holds three made-up files.\n</session_context>")
}

fn reply(at: &str) -> String {
    json!({"id": "g1", "timestamp": at, "type": "gemini", "model": "gemini-3-flash-preview", "thoughts": [], "tokens": {"input": 1}, "content": "a made-up answer"}).to_string()
}

fn seconds(at: &str) -> u64 {
    u64::try_from(crate::limits::rfc3339(at).expect("a time")).expect("after 1970")
}

/// The files that a program of this kind keeps for two projects, `work` and `other`, in a home of its own: the program's folder, the project folders (real ones, so that they have a real place), and
/// files of the program that no reader of sessions has any business with.
struct Home {
    /// The person's home: what `procinfo::home()` is pinned to where a test needs it.
    person: PathBuf,
    /// The program's own folder: `.gemini` in it.
    gemini: PathBuf,
    work: PathBuf,
    other: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let base = crate::os_fs::canonical(place(name)).expect("the scratch folder is there");
        let (person, work, other) = (base.join("person"), base.join("projects/work"), base.join("projects/other"));
        let gemini = person.join(".gemini");
        for folder in [&work, &other, &gemini.join("tmp/work/chats"), &gemini.join("tmp/other/chats"), &gemini.join("history/work")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let projects = json!({"projects": {work.to_string_lossy(): "work", other.to_string_lossy(): "other"}});
        std::fs::write(gemini.join("projects.json"), projects.to_string()).unwrap();
        std::fs::write(gemini.join("tmp/work/.project_root"), work.to_string_lossy().as_bytes()).unwrap();
        std::fs::write(gemini.join("tmp/other/.project_root"), other.to_string_lossy().as_bytes()).unwrap();
        // What else is in the program's folder, and is the person's alone: a login, the accounts, the settings with their `security` table, an id, a history of commands.
        std::fs::write(gemini.join("oauth_creds.json"), r#"{"access_token":"made-up"}"#).unwrap();
        std::fs::write(gemini.join("google_accounts.json"), r#"{"active":"made-up@example.com"}"#).unwrap();
        std::fs::write(gemini.join("settings.json"), r#"{"model":{"name":"gemini-3-flash-preview"},"security":{"auth":"made-up"}}"#).unwrap();
        std::fs::write(gemini.join("installation_id"), "made-up").unwrap();
        std::fs::write(gemini.join("history/work/.project_root"), work.to_string_lossy().as_bytes()).unwrap();
        std::fs::write(gemini.join("tmp/work/logs.json"), "[]").unwrap();
        Home { person, gemini, work, other }
    }

    /// A chat file of the project `project` (`work` or `other`), named as the program names one: the time and the first eight of the id.
    fn chat(&self, project: &str, id: &str, lines: &[String]) -> PathBuf {
        let file = self.gemini.join("tmp").join(project).join("chats").join(format!("session-2026-12-04T10-00-{}.jsonl", &id[..8]));
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        file
    }

    fn work(&self) -> Vec<Said> {
        sessions_in(&self.gemini, &self.work)
    }
}

fn ids(sessions: &[Said]) -> Vec<&str> {
    sessions.iter().map(|said| said.id.as_str()).collect()
}

#[test]
fn the_chat_files_of_a_folder_are_its_sessions_newest_first_each_titled_by_what_the_person_asked_first() {
    let home = Home::new("gemini-sessions-list");
    // The older one, whole: the context, two questions, the last time in a `$set` line after the last reply.
    home.chat(
        "work",
        A,
        &[
            set("2026-12-04T10:00:00.000Z"),
            header(A, "2026-12-04T10:00:00.000Z"),
            context("2026-12-04T10:00:01.000Z"),
            user("2026-12-04T10:00:05.000Z", "Add a retry to the fetch helper"),
            reply("2026-12-04T10:00:20.000Z"),
            user("2026-12-04T10:01:00.000Z", "Now a test for it"),
            set("2026-12-04T10:01:21.123Z"),
        ],
    );
    // The newer one, TORN: the program was ended in the middle of writing its last line.
    let torn = home.chat(
        "work",
        B,
        &[
            header(B, "2026-12-04T12:00:00.000Z"),
            context("2026-12-04T12:00:01.000Z"),
            user("2026-12-04T12:00:05.000Z", "Why does the build fail on CI?\nThe log says nothing."),
            reply("2026-12-04T12:00:30.000Z"),
            set("2026-12-04T12:08:00.000Z"),
        ],
    );
    let mut whole = std::fs::read_to_string(&torn).unwrap();
    whole.push_str(r#"{"id":"u2","timestamp":"2026-12-04T12:09:00.000Z","type":"user","content":[{"text":"half a mes"#);
    std::fs::write(&torn, whole).unwrap();
    // One that the person never said a word in: the program was opened and left.
    home.chat("work", C, &[header(C, "2026-12-04T14:00:00.000Z"), context("2026-12-04T14:00:01.000Z"), set("2026-12-04T14:00:02.000Z")]);
    // A session of ANOTHER project, which is not this folder's.
    home.chat("other", OTHER, &[header(OTHER, "2026-12-04T16:00:00.000Z"), context("2026-12-04T16:00:01.000Z"), user("2026-12-04T16:00:05.000Z", "Something else entirely")]);
    // Files of the same folder that are not the program's chats.
    std::fs::write(home.gemini.join("tmp/work/chats/notes.txt"), "not a chat").unwrap();
    std::fs::write(home.gemini.join("tmp/work/chats/session-2026-12-04T09-00-ffffffff.json"), r#"{"sessionId":"ffffffff-0000-4000-8000-000000000006"}"#).unwrap();

    let _ = opened_in_test();
    let sessions = home.work();
    let opened = opened_in_test();

    assert_eq!(ids(&sessions), [B, A], "the newer first; the one with no words of the person's and the other project's are not here: {sessions:?}");
    assert_eq!(sessions[0].title.as_deref(), Some("Why does the build fail on CI?"), "the first line of the first words of the person's, and not the program's own context");
    assert_eq!(sessions[1].title.as_deref(), Some("Add a retry to the fetch helper"), "the first of the two questions");
    assert_eq!(sessions[0].at, Some(seconds("2026-12-04T12:08:00.000Z")), "the last time written, read up to the torn line");
    assert_eq!(sessions[1].at, Some(seconds("2026-12-04T10:01:21.123Z")), "the last `$set` of the file");
    for said in &sessions {
        assert_eq!(said.cwd, home.work.to_string_lossy(), "a row says the folder it was asked for");
        assert_eq!(Product::Gemini.resume(&said.id), Some(format!("gemini --resume {}", said.id)), "a click goes back with the line that Gemini CLI takes");
        assert!(!said.past(Product::Gemini).title.is_empty());
    }

    // What was opened: `projects.json`, the file that says whose the folder of chats is, the folder of chats and the chat files of the ONE folder. Nothing else of the program's home, no login, and no chat of another project.
    let chats = home.gemini.join("tmp/work/chats");
    let mut allowed = vec![home.gemini.join("projects.json"), home.gemini.join("tmp/work/.project_root"), chats.clone()];
    allowed.extend(["aaaaaaaa", "bbbbbbbb", "cccccccc"].map(|first| chats.join(format!("session-2026-12-04T10-00-{first}.jsonl"))));
    assert!(opened.iter().all(|path| allowed.contains(path)), "the reader touched a file that is not its business: {opened:?}");
    for must in [&allowed[0], &allowed[1], &allowed[2], &allowed[3], &allowed[4]] {
        assert!(opened.contains(must), "{} was not read: {opened:?}", must.display());
    }
    for never in ["oauth_creds.json", "google_accounts.json", "settings.json", "installation_id", "notes.txt", "logs.json", "history", "tmp/other"] {
        assert!(opened.iter().all(|path| !path.to_string_lossy().contains(never)), "{never} was touched: {opened:?}");
    }
}

#[test]
fn a_folder_with_no_row_in_projects_json_or_with_a_row_that_is_not_its_own_lists_nothing() {
    let home = Home::new("gemini-sessions-rows");
    let lines = [header(A, "2026-12-04T10:00:00.000Z"), context("2026-12-04T10:00:01.000Z"), user("2026-12-04T10:00:05.000Z", "A question")];
    home.chat("work", A, &lines);
    assert_eq!(ids(&home.work()), [A]);

    // No `projects.json`: nothing is listed, and nothing is said.
    std::fs::rename(home.gemini.join("projects.json"), home.gemini.join("projects.old")).unwrap();
    assert!(home.work().is_empty());
    std::fs::rename(home.gemini.join("projects.old"), home.gemini.join("projects.json")).unwrap();

    // No row for this folder: another folder of the program's is not offered in its place.
    let folder = home.work.parent().unwrap().join("third");
    std::fs::create_dir_all(&folder).unwrap();
    assert!(sessions_in(&home.gemini, &folder).is_empty());

    // A `projects.json` that is not one: not JSON, a list, rows that are not names.
    for said in ["not json at all", "[1, 2, 3]", r#"{"projects": ["work"]}"#, r#"{"projects": {"x": 7}}"#, ""] {
        std::fs::write(home.gemini.join("projects.json"), said).unwrap();
        assert!(home.work().is_empty(), "{said:?}");
    }

    // A name that is a path would take the reader out of the folder of chats: it is none, and nothing outside is opened.
    let outside = home.gemini.parent().unwrap().join("outside");
    std::fs::create_dir_all(outside.join("chats")).unwrap();
    std::fs::write(outside.join("chats/session-2026-12-04T10-00-dddddddd.jsonl"), format!("{}\n", [header(D, "2026-12-04T10:00:00.000Z"), user("2026-12-04T10:00:05.000Z", "Not yours")].join("\n"))).unwrap();
    for name in ["../../outside", "a/b", "..", ".", ""] {
        let projects = json!({"projects": {home.work.to_string_lossy(): name}});
        std::fs::write(home.gemini.join("projects.json"), projects.to_string()).unwrap();
        let _ = opened_in_test();
        assert!(home.work().is_empty(), "{name:?}");
        assert!(opened_in_test().iter().all(|path| !path.starts_with(&outside)), "{name:?}");
    }

    // The folder of chats says that it is another folder's (`.project_root`): the name was given to another project since, and its chats are not this one's.
    let projects = json!({"projects": {home.work.to_string_lossy(): "work"}});
    std::fs::write(home.gemini.join("projects.json"), projects.to_string()).unwrap();
    assert_eq!(ids(&home.work()), [A]);
    std::fs::write(home.gemini.join("tmp/work/.project_root"), home.other.to_string_lossy().as_bytes()).unwrap();
    assert!(home.work().is_empty(), "a folder of chats that is another's is not listed");
    // Where the program wrote no `.project_root`, the row of `projects.json` is what there is.
    std::fs::remove_file(home.gemini.join("tmp/work/.project_root")).unwrap();
    assert_eq!(ids(&home.work()), [A]);
}

#[test]
fn a_history_gone_back_to_is_one_row_and_a_helpers_chat_and_a_file_with_no_header_or_a_bad_id_are_none() {
    let home = Home::new("gemini-sessions-odd");
    let words = user("2026-12-04T10:00:05.000Z", "A question");
    // The same session in two files, as a `--resume` leaves them: one row, with the later time.
    home.chat("work", A, &[header(A, "2026-12-04T10:00:00.000Z"), context("2026-12-04T10:00:01.000Z"), words.clone(), set("2026-12-04T10:05:00.000Z")]);
    std::fs::write(
        home.gemini.join("tmp/work/chats/session-2026-12-04T11-00-aaaaaaaa.jsonl"),
        [header(A, "2026-12-04T11:00:00.000Z"), words.clone(), set("2026-12-04T11:30:00.000Z")].join("\n"),
    )
    .unwrap();
    // A chat of a helper (`kind` that is not `main`), a file that has no header, and ids that are no id.
    let helper = header(B, "2026-12-04T13:00:00.000Z").replace(r#""kind":"main""#, r#""kind":"subagent""#);
    home.chat("work", B, &[helper, words.clone()]);
    home.chat("work", C, &[context("2026-12-04T13:00:01.000Z"), words.clone()]);
    home.chat("work", D, &[header("not an id; rm -rf", "2026-12-04T13:00:00.000Z"), words.clone()]);
    // A folder that has the name of a chat is no chat.
    std::fs::create_dir_all(home.gemini.join("tmp/work/chats/session-2026-12-04T10-00-99999999.jsonl")).unwrap();
    let sessions = home.work();
    assert_eq!(ids(&sessions), [A]);
    assert_eq!(sessions[0].at, Some(seconds("2026-12-04T11:30:00.000Z")), "the later of the two files");
}

#[test]
fn a_long_file_is_read_by_its_head_and_its_end_and_what_is_in_its_middle_is_not() {
    let home = Home::new("gemini-sessions-long");
    // The words of the person's are near the head; the last time is at the end; between them is a tool's output of two megabytes on one line.
    let flood = json!({"id": "g2", "timestamp": "2026-12-04T10:00:30.000Z", "type": "gemini", "content": "x".repeat(2 << 20)}).to_string();
    home.chat(
        "work",
        A,
        &[
            header(A, "2026-12-04T10:00:00.000Z"),
            context("2026-12-04T10:00:01.000Z"),
            user("2026-12-04T10:00:05.000Z", "A question"),
            flood,
            set("2026-12-04T10:59:00.000Z"),
            reply("2026-12-04T10:59:30.000Z"),
        ],
    );
    let sessions = home.work();
    assert_eq!(ids(&sessions), [A]);
    assert_eq!(sessions[0].title.as_deref(), Some("A question"));
    assert_eq!(sessions[0].at, Some(seconds("2026-12-04T10:59:00.000Z")), "the time is the last `lastUpdated`, which is at the end of the file");
}

#[test]
fn the_folder_of_the_program_is_dot_gemini_in_the_home_that_its_variable_names() {
    let files = Home::new("gemini-sessions-variable");
    let _person = crate::procinfo::pin_home_in_test(files.person.clone());
    {
        let _unset = super::forced_effort::pin_environment_in_test(&[]);
        assert_eq!(home(), Some(files.gemini.clone()), "with no variable it is the folder of the person's own home");
    }
    let elsewhere = files.person.parent().unwrap().join("elsewhere");
    let named = elsewhere.to_string_lossy().into_owned();
    let _moved = super::forced_effort::pin_environment_in_test(&[("GEMINI_CLI_HOME", named.as_str())]);
    assert_eq!(home(), Some(elsewhere.join(".gemini")), "the variable names the home that holds the folder, as the program treats it");
    let _empty = super::forced_effort::pin_environment_in_test(&[("GEMINI_CLI_HOME", "")]);
    assert_eq!(home(), Some(files.gemini.clone()), "an empty variable names nothing");
}

#[test]
fn fill_gives_the_sessions_only_in_place_of_the_answer_that_gemini_could_not_give() {
    let home = Home::new("gemini-sessions-fill");
    home.chat("work", A, &[header(A, "2026-12-04T10:00:00.000Z"), context("2026-12-04T10:00:01.000Z"), user("2026-12-04T10:00:05.000Z", "A question"), set("2026-12-04T10:05:00.000Z")]);
    let _home = crate::procinfo::pin_home_in_test(home.person.clone());
    let _environment = super::forced_effort::pin_environment_in_test(&[]);
    let said = |answer: Result<Vec<Said>, String>| {
        let mut answer = answer;
        fill(&mut answer, &home.work);
        answer
    };

    // `Method not found` is no failure: the files are the list.
    let filled = said(Err(crate::acp::NO_LIST.to_string())).expect("the sessions of the files");
    assert_eq!(ids(&filled), [A]);
    // A program that did not start, or answered with a fault, is a failure that stays as it was; so is a list that it gave.
    assert_eq!(said(Err("it ended with code 1".to_string())), Err("it ended with code 1".to_string()));
    let own = vec![Said { agent: String::new(), id: "own".into(), cwd: "/x".into(), title: None, at: Some(1) }];
    assert_eq!(said(Ok(own.clone())), Ok(own));
    // A folder with nothing of the program's is no row and no change: the empty answer stands as it came.
    let nothing = {
        let mut answer = Err(crate::acp::NO_LIST.to_string());
        fill(&mut answer, &home.work.parent().unwrap().join("third"));
        answer
    };
    assert_eq!(nothing, Err(crate::acp::NO_LIST.to_string()));
}

#[cfg(unix)]
#[test]
fn a_project_that_is_opened_through_a_link_is_found_by_the_real_place_that_the_program_wrote() {
    let home = Home::new("gemini-sessions-link");
    home.chat("work", A, &[header(A, "2026-12-04T10:00:00.000Z"), context("2026-12-04T10:00:01.000Z"), user("2026-12-04T10:00:05.000Z", "A question")]);
    let link = home.work.parent().unwrap().join("link");
    std::os::unix::fs::symlink(&home.work, &link).unwrap();
    let sessions = sessions_in(&home.gemini, &link);
    assert_eq!(ids(&sessions), [A], "the program wrote the real path, and the pane is in the link");
    assert_eq!(sessions[0].cwd, link.to_string_lossy(), "the row is of the folder that was asked about");
}
