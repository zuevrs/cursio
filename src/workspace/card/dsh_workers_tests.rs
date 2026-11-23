//! What dsh's workers' sessions in the linked worktrees of a project come to in the Sessions panel (b2571): the rows are read from dsh's own logs and put into what dsh answered, and a session is called what
//! its log says it was named. Nothing here starts an agent: the logs are plain lines of JSON in a place of the test's own, in the places dsh makes them.

use super::*;
use crate::asked::{Cache, Said};
use crate::testkit::scratch::Scratch;

fn record(kind: &str, seq: u32, data: serde_json::Value) -> String {
    format!("{}\n", serde_json::json!({ "type": kind, "seq": seq, "data": data }))
}

/// The log of a session in `cwd`: its header, the title when it has one, the mandate that the superagent gave it, and what the worker said.
fn log_of(cwd: &str, title: Option<&str>, mandate: bool, said: Option<&str>) -> String {
    let mut text = format!("{}\n", serde_json::json!({ "type": "session", "version": 3, "id": "x", "createdAt": 1, "cwd": cwd }));
    if let Some(title) = title {
        text.push_str(&record("session/title", 1, serde_json::json!({ "title": title })));
    }
    if mandate {
        text.push_str(&record("user/message", 2, serde_json::json!({ "id": "m1", "source": { "kind": "dsh-superagent", "form": "relay" }, "content": [{ "type": "text", "text": "Fix the parser." }] })));
    }
    if let Some(said) = said {
        text.push_str(&record("assistant/message", 3, serde_json::json!({ "message": { "id": "a1", "content": [{ "type": "text", "text": said }] } })));
    }
    text
}

/// Writes the log of session `id` of `cwd` where dsh keeps it, with the time that its folder and its log say.
fn write(sessions: &Path, cwd: &str, id: &str, text: &str, at: u64) {
    let folder = sessions.join(asked::dsh_project_key(cwd)).join(asked::dsh_segment(id));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("session.v3.jsonl");
    std::fs::write(&file, text).unwrap();
    for path in [&file, &folder] {
        crate::os_fs::set_modified(path, std::time::UNIX_EPOCH + Duration::from_secs(at)).unwrap();
    }
}

/// What dsh says to `session/list`: the id and the folder, and a title where it gave one.
fn listed(id: &str, cwd: &str, title: Option<&str>, at: Option<u64>) -> Said {
    Said { agent: "dsh".into(), id: id.into(), cwd: cwd.into(), title: title.map(str::to_string), at }
}

fn answer(sessions: Vec<Said>) -> Cache {
    Cache { agent: "dsh".into(), root: "/work/app".into(), machine: None, when: 1, sessions }
}

fn scratch(name: &str) -> (Scratch, PathBuf) {
    let keep = Scratch::new(name);
    let dir = crate::os_fs::canonical(keep.create()).unwrap();
    (keep, dir)
}

const WT1: &str = "/work/app-wt1";
const WT2: &str = "/work/app-wt2";

#[test]
fn each_linked_worktree_with_logs_gives_its_sessions_as_rows_newest_first() {
    let (_keep, dir) = scratch("dsh-workers-rows");
    write(&dir, WT1, "worker-aaaa", &log_of(WT1, Some("Ticket 1"), true, Some("On it.")), 3_000);
    write(&dir, WT1, "worker-bbbb", &log_of(WT1, None, true, Some("On it.")), 2_000);
    write(&dir, WT2, "worker-cccc", &log_of(WT2, Some("Ticket 3"), true, Some("On it.")), 4_000);
    // What is no row: a session that nothing was said in, one that holds only the mandate, a name that dsh had to write out, a file that is no session's folder.
    write(&dir, WT2, "worker-empty", &log_of(WT2, None, false, None), 5_000);
    write(&dir, WT2, "worker-mandate-only", &log_of(WT2, None, true, None), 5_000);
    write(&dir, WT2, "worker/odd", &log_of(WT2, None, true, Some("Hi.")), 5_000);
    std::fs::write(dir.join(asked::dsh_project_key(WT2)).join("stray.jsonl"), log_of(WT2, None, true, Some("Hi."))).unwrap();

    // A third worktree that dsh never worked in has no folder, and a copy that is not a worktree of this project is not asked about.
    let copies: Vec<PathBuf> = [WT1, WT2, "/work/app-wt3"].iter().map(PathBuf::from).collect();
    let rows = dsh_worker_rows(&dir, &copies, "dsh");
    let found: Vec<(&str, &str, Option<u64>)> = rows.iter().map(|row| (row.id.as_str(), row.cwd.as_str(), row.at)).collect();
    assert_eq!(found, [("worker-cccc", WT2, Some(4_000)), ("worker-aaaa", WT1, Some(3_000)), ("worker-bbbb", WT1, Some(2_000))]);
    assert!(rows.iter().all(|row| row.agent == "dsh" && row.title.is_none()), "the titles are the log's to say, in the next step");
}

#[test]
fn a_session_that_dsh_listed_is_not_added_twice_and_keeps_what_dsh_said_of_it() {
    let (_keep, dir) = scratch("dsh-workers-twice");
    write(&dir, WT1, "worker-aaaa", &log_of(WT1, Some("The log's own name"), true, Some("On it.")), 3_000);
    write(&dir, WT2, "worker-cccc", &log_of(WT2, Some("Ticket 3"), true, Some("On it.")), 4_000);
    let said = answer(vec![listed("worker-aaaa", WT1, Some("What dsh called it"), Some(3_000))]);
    let all = with_workers_and_titles(said, &dir, &[PathBuf::from(WT1), PathBuf::from(WT2)]);
    let seen: Vec<(&str, Option<&str>)> = all.sessions.iter().map(|session| (session.id.as_str(), session.title.as_deref())).collect();
    assert_eq!(seen, [("worker-aaaa", Some("What dsh called it")), ("worker-cccc", Some("Ticket 3"))]);
}

#[test]
fn a_session_is_called_what_its_log_says_and_one_with_no_title_stays_in_the_fold() {
    let (_keep, dir) = scratch("dsh-workers-titles");
    let cwd = "/work/app";
    write(&dir, cwd, "named-in-its-log", &log_of(cwd, Some("Rename the flag"), false, Some("Done.")), 3_000);
    write(&dir, cwd, "named-by-nobody", &log_of(cwd, None, false, Some("Done.")), 2_000);
    let said = answer(vec![listed("named-in-its-log", cwd, None, Some(3_000)), listed("named-by-nobody", cwd, None, Some(2_000)), listed("no-log-at-all", cwd, None, Some(1_000))]);
    let all = with_workers_and_titles(said, &dir, &[]);
    assert_eq!(all.sessions[0].title.as_deref(), Some("Rename the flag"));
    assert!(!all.sessions[0].is_untitled());
    for session in &all.sessions[1..] {
        assert!(session.is_untitled(), "{session:?}: no title in the log is no title, and the row waits behind `No title (N)` as it did");
        assert_eq!(session.title_said(), "dsh", "and it is called by its agent, as it was");
    }
}

#[test]
fn only_the_newest_sessions_with_no_title_are_read_for_one() {
    let (_keep, dir) = scratch("dsh-workers-most");
    let cwd = "/work/app";
    let count = MOST_TITLES_FROM_LOGS as u64 + 2;
    let mut sessions = Vec::new();
    for at in 0..count {
        let id = format!("s-{at:03}");
        write(&dir, cwd, &id, &log_of(cwd, Some(&format!("Title {at}")), false, Some("Done.")), 1_000 + at);
        sessions.push(listed(&id, cwd, None, Some(1_000 + at)));
    }
    let all = with_workers_and_titles(answer(sessions), &dir, &[]);
    let titled = all.sessions.iter().filter(|session| !session.is_untitled()).count();
    assert_eq!(titled, MOST_TITLES_FROM_LOGS, "a log is read whole for its head, so a long list is read for its newest and the rest wait");
    assert!(all.sessions[0].is_untitled() && all.sessions[1].is_untitled(), "the two oldest are the ones that wait");
    assert_eq!(all.sessions.last().unwrap().title.as_deref(), Some(format!("Title {}", count - 1).as_str()));
}

#[test]
fn the_rows_of_the_worktrees_are_the_projects_in_the_list_and_fold_as_every_session_does() {
    let (_keep, dir) = scratch("dsh-workers-list");
    write(&dir, WT1, "worker-aaaa", &log_of(WT1, Some("Ticket 1"), true, Some("On it.")), 3_000);
    write(&dir, WT2, "worker-cccc", &log_of(WT2, None, true, Some("On it.")), 4_000);
    let all = with_workers_and_titles(answer(Vec::new()), &dir, &[PathBuf::from(WT1), PathBuf::from(WT2)]);
    let project = PathBuf::from("/work/app");
    let roots = [project.clone(), PathBuf::from(WT1), PathBuf::from(WT2)];
    let shown = asked::shown(std::slice::from_ref(&all), &roots, &HashSet::new(), 10);
    let rows: Vec<(&str, bool)> = shown.rows.iter().map(|row| (row.id.as_str(), row.is_untitled())).collect();
    assert_eq!(rows, [("worker-cccc", true), ("worker-aaaa", false)], "newest first; the one the log names is in the run of the list, the other is behind the fold");
    assert!(asked::shown(std::slice::from_ref(&all), std::slice::from_ref(&project), &HashSet::new(), 10).rows.is_empty(), "a project's list holds a worktree's session only where the worktree is known as its copy");
}

#[test]
fn the_worktrees_of_a_project_are_where_a_program_started_in_one_of_them_knows_its_folder() {
    let (_keep, dir) = scratch("dsh-workers-copies");
    // A project and a worktree of it, as `git worktree add` leaves them.
    let project = dir.join("app");
    let folder = dir.join("work").join("fix-login");
    let admin = project.join(".git").join("worktrees").join("fix-login");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(project.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(folder.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    std::fs::write(admin.join("gitdir"), format!("{}\n", folder.join(".git").display())).unwrap();
    std::fs::write(admin.join("commondir"), "../..\n").unwrap();
    std::fs::write(admin.join("HEAD"), "ref: refs/heads/fix-login\n").unwrap();

    assert_eq!(copy_roots(&project), std::slice::from_ref(&folder));
    assert!(copy_roots(&dir.join("nothing")).is_empty());

    let sessions = dir.join(".dsh").join("sessions");
    let text = folder.to_string_lossy().into_owned();
    write(&sessions, &text, "worker-aaaa", &log_of(&text, Some("Fix the login"), true, Some("On it.")), 3_000);
    let all = with_workers_and_titles(answer(Vec::new()), &sessions, &copy_roots(&project));
    assert_eq!(all.sessions.len(), 1);
    assert_eq!((all.sessions[0].id.as_str(), all.sessions[0].cwd.as_str(), all.sessions[0].title.as_deref()), ("worker-aaaa", text.as_str(), Some("Fix the login")));
}

#[test]
fn what_another_agent_answered_is_left_as_it_was_and_nothing_is_written_for_it() {
    let (_keep, dir) = scratch("dsh-workers-other");
    let mut other = answer(vec![listed("one", "/work/app", None, Some(1))]);
    other.agent = "Codex".into();
    let kept = asked::cache_file(&dir, None, "Codex", Path::new("/work/app"));
    assert_eq!(with_dsh_workers(&dir, Path::new("/work/app"), other.clone()), other);
    assert!(!kept.exists(), "an answer that is not dsh's is not touched or kept again");
}
