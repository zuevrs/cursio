//! The sessions that a dsh superagent makes for its tickets (`worker-<ticket id>`), as the Sessions panel would show them (b1859).
//!
//! The facts come from dsh's own package and from the superagent's source (deepseek-ai/dsh-superagent-prototype): a worker's session is made at the
//! ticket's own folder (`git worktree add` by its prepare command, so a copy of the project), its id is `worker-` and the ticket's key (32 hex
//! characters), it is renamed to the ticket's title, and what the superagent delivers into it (the mandate, what it relays) is marked with the
//! superagent's own source (`dsh-superagent`) and never with a person's (`src/app/delivery.ts`). dsh's `session/list` gives the sessions of EXACTLY the
//! folder that it is asked about, and the panel asks about the project's folder only (`Workspace::card_hear`), so a session in a ticket's folder is
//! listed when somebody has asked dsh about that folder and not otherwise. That is not run here (no agent runs): what is pinned is what Cursio does
//! with such a session once dsh has said it. Since b2571 the panel's own question adds the sessions of the project's linked worktrees from dsh's logs, and names each by its log
//! (`workspace::card::with_workers_and_titles`, pinned in `card/dsh_workers_tests.rs`). The folders are made in a place of the test's own.

use super::*;
use crate::acp::dsh_history::load_from;
use crate::asked::{Cache, Said};
use crate::testkit::scratch::Scratch;
use crate::vendors::dsh::{dsh_project_key, dsh_segment, dsh_session_has_no_turn, dsh_time};
use ruzstd::encoding::{CompressionLevel, compress_to_vec};
use std::collections::HashSet;

const TICKET: &str = "3f9a1c0e5b7d42a8916e0d4c7b2a85f1";
const TITLE: &str = "Fix the flaky login test";

/// A project, the folder of a ticket as `git worktree add` leaves it, and dsh's home, in a place of the test's own.
struct Ticket {
    _keep: Scratch,
    dir: PathBuf,
    project: PathBuf,
    folder: PathBuf,
    id: String,
}

impl Ticket {
    fn sessions(&self) -> PathBuf {
        self.dir.join(".dsh").join("sessions")
    }

    fn asked(&self) -> PathBuf {
        self.dir.join("asked")
    }

    fn folder_text(&self) -> String {
        self.folder.to_string_lossy().into_owned()
    }
}

fn ticket(name: &str) -> Ticket {
    let keep = Scratch::new(name);
    // The folders are told as the disk spells them (a temporary folder on a Mac is behind a link).
    let dir = crate::os_fs::canonical(keep.create()).unwrap();
    let project = dir.join("app");
    // Joined a part at a time: a `/` inside one part is a second spelling of the separator on Windows, and the cache of what dsh said is named by the text of the folder.
    let folder = dir.join("work").join("fix-login");
    let admin = project.join(".git").join("worktrees").join("fix-login");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(dir.join("asked")).unwrap();
    std::fs::write(project.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(folder.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    std::fs::write(admin.join("gitdir"), format!("{}\n", folder.join(".git").display())).unwrap();
    std::fs::write(admin.join("commondir"), "../..\n").unwrap();
    std::fs::write(admin.join("HEAD"), "ref: refs/heads/fix-login\n").unwrap();
    Ticket { _keep: keep, dir, project, folder, id: format!("worker-{TICKET}") }
}

/// The header of the worker's log, as `session/new` writes one, with the folder of the ticket in it.
fn header(ticket: &Ticket) -> String {
    format!(
        "{{\"type\":\"session\",\"version\":3,\"id\":\"{}\",\"createdAt\":1700000000000,\"cwd\":{}}}\n",
        ticket.id,
        serde_json::to_string(&ticket.folder_text()).unwrap()
    )
}

/// The mandate, as the superagent delivers it: a `user/message` that carries ITS source, as `delivery.ts` marks what it sends so that it is never taken
/// for a message that a person wrote.
const MANDATE: &str = "{\"type\":\"user/message\",\"seq\":1,\"time\":1700000000100,\"data\":{\"id\":\"m1\",\"source\":{\"kind\":\"dsh-superagent\",\"form\":\"relay\"},\"content\":[{\"type\":\"text\",\"text\":\"Make the login test stop flaking\"}]},\"surfaceOp\":\"append\"}\n";
const RENAMED: &str = "{\"type\":\"session/title\",\"seq\":2,\"time\":1700000000102,\"data\":{\"title\":\"Fix the flaky login test\"}}\n";
const REPLY: &str = "{\"type\":\"assistant/message\",\"seq\":3,\"time\":1700000000300,\"data\":{\"turn\":1,\"step\":1,\"message\":{\"id\":\"a1\",\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"Looking at the test now.\"}]}}}\n";
/// What a person writes straight into the worker's session (the superagent's documented door): a message that has a person's source.
const PERSON: &str = "{\"type\":\"user/message\",\"seq\":4,\"time\":1700000000400,\"data\":{\"id\":\"u1\",\"source\":{\"kind\":\"user\"},\"content\":[{\"type\":\"text\",\"text\":\"Use the staging fixture\"}]},\"surfaceOp\":\"append\"}\n";

/// The worker's log in the folder that dsh keeps it in (`<sessions>/<the ticket's folder>/<id>/session.v3.jsonl.zstd`), one frame for each line as dsh appends them.
fn write_log(ticket: &Ticket, lines: &[&str]) -> PathBuf {
    let folder = ticket.sessions().join(dsh_project_key(&ticket.folder_text())).join(dsh_segment(&ticket.id));
    std::fs::create_dir_all(&folder).unwrap();
    let mut bytes = Vec::new();
    for line in lines {
        bytes.extend_from_slice(&compress_to_vec(line.as_bytes(), CompressionLevel::Uncompressed));
    }
    let log = folder.join("session.v3.jsonl.zstd");
    std::fs::write(&log, bytes).unwrap();
    log
}

/// What dsh says to `session/list` for `root`: only the id and the folder (its `listSessions` gives nothing else), with the time that the folder says (`dsh_times`).
fn said_for(ticket: &Ticket) -> Said {
    Said {
        agent: String::new(),
        id: ticket.id.clone(),
        cwd: ticket.folder_text(),
        title: None,
        at: dsh_time(&ticket.sessions(), &ticket.folder_text(), &ticket.id),
    }
}

fn kept(ticket: &Ticket, root: &Path, sessions: Vec<Said>) {
    let cache = Cache { agent: Product::Dsh.name().to_string(), root: root.to_string_lossy().into_owned(), machine: None, when: crate::asked::unix_now(), sessions };
    crate::asked::save(&ticket.asked(), &cache).unwrap();
}

fn rows(ticket: &Ticket) -> Vec<Past> {
    crate::asked::earlier(&ticket.asked(), &ticket.project, &HashSet::new(), 10)
}

#[test]
fn a_worker_session_is_a_row_of_the_project_only_where_dsh_was_asked_about_the_tickets_folder() {
    let ticket = ticket("worker-rows");
    write_log(&ticket, &[&header(&ticket), MANDATE, RENAMED, REPLY]);
    let said = said_for(&ticket);
    assert!(said.at.is_some(), "the folder of the session has a time, and dsh gave none");

    // What dsh answers for the project's folder, which is all that the panel asks about: not a session of a folder in it, and not one of a copy of it.
    kept(&ticket, &ticket.project, Vec::new());
    assert!(rows(&ticket).is_empty(), "the question about the project's folder has no worker's session in its answer");

    // What it answers for the ticket's own folder, as it does where a pane stands in that folder and the Thread is asked for (`refresh_direct`): the folder is a
    // copy of the project, so the project's list has the session, called by its agent for it has no title, and the id is one that a start line takes.
    kept(&ticket, &ticket.folder, vec![said.clone()]);
    let found = rows(&ticket);
    assert_eq!(found.len(), 1, "{found:?}");
    let row = &found[0];
    assert_eq!((row.product, row.id.as_str(), row.cwd.as_path()), (Product::Dsh, ticket.id.as_str(), ticket.folder.as_path()));
    assert_eq!(row.title, Product::Dsh.name(), "the title that the superagent gave it is a `session/title` line of the log; dsh lists none, and the answer that is kept has the log's only once the panel's own question has read it (`card::with_workers_and_titles`)");
    assert_eq!(row.at, said.when().unwrap());
    assert!(Product::Dsh.resume(&ticket.id).is_some(), "an id of the superagent's kind is one that a start line takes");

    // A folder that is no copy of the project is no part of it: what dsh said of a ticket that was made somewhere else is not looked for.
    let elsewhere = ticket.dir.join("elsewhere").join("other-ticket");
    std::fs::create_dir_all(&elsewhere).unwrap();
    kept(&ticket, &ticket.folder, Vec::new());
    kept(&ticket, &elsewhere, vec![Said { cwd: elsewhere.to_string_lossy().into_owned(), ..said }]);
    assert!(rows(&ticket).is_empty(), "a ticket's folder that is not a worktree of the project is not the project's");
}

#[test]
fn a_worker_log_that_holds_only_what_the_superagent_said_is_no_turn_and_the_workers_words_make_it_one() {
    let ticket = ticket("worker-turn");
    let sessions = ticket.sessions();
    // The mandate has arrived and the worker has said nothing: the superagent is not a person, so there is nothing to go back to and the row is not listed.
    write_log(&ticket, &[&header(&ticket), MANDATE]);
    assert!(dsh_session_has_no_turn(&sessions, &ticket.folder_text(), &ticket.id));
    // The worker's first words make it a session.
    write_log(&ticket, &[&header(&ticket), MANDATE, REPLY]);
    assert!(!dsh_session_has_no_turn(&sessions, &ticket.folder_text(), &ticket.id));
    // So does a person's own message written straight into it.
    write_log(&ticket, &[&header(&ticket), MANDATE, PERSON]);
    assert!(!dsh_session_has_no_turn(&sessions, &ticket.folder_text(), &ticket.id));
}

/// MENDED TO THE NEW FACT by b2571: the Thread of a worker session opens with the mandate. This pin said the opposite (the mandate was left out as any message that is not a person's is, and
/// the first thing that a Thread of the session showed was the worker's reply, so what the worker was asked to do was nowhere in it); the superagent's own words after the mandate are still left
/// out, and a person's message is still a message of the person's.
#[test]
fn what_a_thread_shows_of_a_worker_session_is_its_title_the_mandate_the_workers_words_and_a_persons() {
    let ticket = ticket("worker-history");
    write_log(&ticket, &[&header(&ticket), MANDATE, RENAMED, REPLY, PERSON]);
    let history = load_from(&ticket.sessions(), &ticket.id, &ticket.folder).expect("the log is read");
    let kinds: Vec<&str> = history.updates.iter().filter_map(|update| update.get("sessionUpdate").and_then(|kind| kind.as_str())).collect();
    assert_eq!(kinds, ["session_info_update", "user_message_chunk", "agent_message_chunk", "user_message_chunk"]);
    assert_eq!(history.updates[0]["title"], TITLE);
    assert_eq!(history.updates[1]["content"]["text"], "Make the login test stop flaking");
    assert_eq!(history.updates[2]["content"]["text"], "Looking at the test now.");
    assert_eq!(history.updates[3]["content"]["text"], "Use the staging fixture");
}