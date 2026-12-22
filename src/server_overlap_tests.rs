//! Two helpers of one Manager whose Worktrees changed the same file (`server_overlap`, b28). The panes are the server's test panes (no program, no
//! terminal) whose folders are Worktrees of a real repository in a temporary folder; no real agent, and the clock is a parameter, so nothing
//! waits and nothing sleeps.

use super::*;
use overlap::{Look, Told, due_to_tell, words};
use std::path::{Path, PathBuf};

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

/// A repository with `src/x.rs`, `a.txt` and `b.txt` on `main`, and a Worktree `wt1` and `wt2` cut from it, in a folder of this test's own.
struct Repo {
    dir: PathBuf,
    one: PathBuf,
    two: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Option<Repo> {
        let git = crate::disk::git()?;
        let dir = std::env::temp_dir().join(format!("cursio-overlap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join("src")).ok()?;
        let this = Repo { one: dir.join("wt1"), two: dir.join("wt2"), dir };
        let say = |at: &Path, args: &[&str]| {
            let ran = std::process::Command::new(&git)
                .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
                .args(args)
                .current_dir(at)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .output()
                .expect("git runs");
            assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
        };
        say(&repo, &["init", "-q", "."]);
        for (name, text) in [("src/x.rs", "fn x() {}\n"), ("a.txt", "alpha\n"), ("b.txt", "beta\n")] {
            std::fs::write(repo.join(name), text).ok()?;
        }
        say(&repo, &["add", "-A"]);
        say(&repo, &["commit", "-q", "-m", "base"]);
        say(&repo, &["worktree", "add", "-q", "-b", "one", this.one.to_str()?]);
        say(&repo, &["worktree", "add", "-q", "-b", "two", this.two.to_str()?]);
        Some(this)
    }

    fn write(tree: &Path, name: &str, text: &str) {
        let path = tree.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A Terminal Manager (pane 1, done and idle) and two helpers that work, `builder` (pane 2) in `one` and `tester` (pane 3) in `two`.
fn family(server: &Server, repo: &Repo) -> mpsc::Receiver<Vec<u8>> {
    let manager = server.add_test_pane(1, None, "claude", None);
    server.say_test_pane(1, AgentState::Done, Some("claude"), None);
    for (id, name, folder) in [(2, "builder", &repo.one), (3, "tester", &repo.two)] {
        let _rx = server.add_test_pane(id, Some(1), "codex", None);
        server.say_test_pane(id, AgentState::Working, Some("codex"), None);
        let pane = server.pane(id).unwrap();
        let mut inner = lock(&pane.inner);
        inner.name = Some(name.into());
        inner.cwd = Some(folder.display().to_string());
    }
    while manager.try_recv().is_ok() {}
    manager
}

fn panes(server: &Server) -> Vec<Arc<Pane>> {
    let mut all: Vec<Arc<Pane>> = lock(&server.panes).values().cloned().collect();
    all.sort_by_key(|pane| pane.id);
    all
}

/// How many times the question of a check is asked before a family that git was too late to answer is taken as not answered. A start of git is slow
/// where something looks at every program that starts, and slower still when the tests of a batch start it together; the whole question has 30 s in a
/// test (`gitops::overlap::find`), and when they are over it says nothing, as it does for a git that is not there. The watch asks again a minute
/// later, and a test that waits for no clock asks again at once.
const ASKS: usize = 4;

/// One whole check at `now`, as the watch makes it but on this thread: whether one was due. A family that has no answer (`found` is `None`) is asked
/// again, up to `ASKS` times in all.
fn check(server: &Server, now: Instant) -> bool {
    match server.look_overlap(&panes(server), now) {
        Look::Nothing => false,
        Look::Due(helpers) => {
            let mut found = Server::ask_overlap(&helpers);
            for _ in 1..ASKS {
                if found.iter().all(|family| family.found.is_some()) {
                    break;
                }
                found = Server::ask_overlap(&helpers);
            }
            server.settle_overlap(&helpers, found, now);
            true
        }
    }
}

/// What the Manager was typed, without the Enter that follows each report as a chunk of its own.
fn said_to(rx: &mpsc::Receiver<Vec<u8>>) -> Vec<String> {
    rx.try_iter().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).filter(|text| text != "\r").collect()
}

fn same_file_of(server: &Server, pane: u32) -> Option<wire::SameFile> {
    let pane = server.pane(pane).unwrap();
    match pane.info_reply(&lock(&pane.inner)) {
        Reply::Info { same_file, .. } => same_file,
        other => panic!("not an info: {other:?}"),
    }
}

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn the_sentence_names_who_which_file_and_how_many_more_and_nothing_it_does_not_know() {
    let one = vec!["src/x.rs".to_string()];
    assert_eq!(
        words("builder", "tester", &one, false),
        "builder and tester both changed src/x.rs: their Worktrees will clash when they are merged"
    );
    let three = vec!["src/x.rs".to_string(), "a.txt".to_string(), "b.txt".to_string()];
    assert_eq!(
        words("builder", "tester", &three, false),
        "builder and tester both changed src/x.rs (and 2 more): their Worktrees will clash when they are merged"
    );
    assert!(words("builder", "tester", &three, true).contains("src/x.rs (and many more):"));
    // A name or a path may hold anything: one line, never a break, never a long name.
    let odd = words("bu\nilder", &"n".repeat(300), &["a\tb.rs".to_string()], false);
    assert!(!odd.contains('\n') && odd.chars().count() < 200, "{odd}");
    assert!(odd.starts_with("bu ilder and nnn"), "{odd}");
}

#[test]
fn a_long_path_is_cut_from_its_start_at_a_whole_family_of_emoji() {
    let path = format!("docs/{}/f.rs", FAMILY.repeat(40));
    let cut = overlap::cut_path(&path);
    let body = cut.strip_prefix('\u{2026}').expect("a long path begins with the ellipsis");
    assert!(path.ends_with(body) && body.chars().count() <= 80, "{cut}");
    let (heads, tails) = (body.matches('\u{1F468}').count(), body.matches('\u{1F466}').count());
    assert_eq!(heads, tails, "no family is cut through: {cut}");
    assert!(!body.starts_with('\u{200d}'), "{cut}");
    assert_eq!(overlap::cut_path("src/x.rs"), "src/x.rs", "a short one is as it is");
}

#[test]
fn a_pair_is_told_once_and_again_only_for_a_new_path_and_not_within_ten_minutes() {
    let mut told: std::collections::HashMap<(u32, PathBuf, PathBuf), Told> = std::collections::HashMap::new();
    let key = || (1, PathBuf::from("/w/one"), PathBuf::from("/w/two"));
    let paths = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    let start = Instant::now();
    assert!(due_to_tell(&mut told, key(), &paths(&["a.rs"]), start), "the first time");
    assert!(!due_to_tell(&mut told, key(), &paths(&["a.rs"]), start + 30 * MINUTE), "the same paths are never told again, however long");
    assert!(!due_to_tell(&mut told, key(), &paths(&["a.rs", "b.rs"]), start + 5 * MINUTE), "a new path within ten minutes waits");
    assert!(due_to_tell(&mut told, key(), &paths(&["a.rs", "b.rs"]), start + 11 * MINUTE), "and is told when the ten minutes are over");
    assert!(!due_to_tell(&mut told, key(), &paths(&["a.rs", "b.rs"]), start + 30 * MINUTE));
    // Another pair is its own.
    assert!(due_to_tell(&mut told, (1, PathBuf::from("/w/one"), PathBuf::from("/w/three")), &paths(&["a.rs"]), start + 12 * MINUTE));
}

#[test]
fn the_manager_is_told_once_and_both_helpers_carry_the_other_s_name_and_the_first_path() {
    let Some(repo) = Repo::new("told") else { return };
    let server = Server::new_test_server();
    let manager = family(&server, &repo);
    Repo::write(&repo.one, "src/x.rs", "fn x() { builder() }\n");
    Repo::write(&repo.two, "src/x.rs", "fn x() { tester() }\n");
    Repo::write(&repo.two, "a.txt", "alpha, tester\n");
    Repo::write(&repo.one, "a.txt", "alpha, builder\n");
    let start = Instant::now();

    assert!(check(&server, start));

    let told = said_to(&manager).concat();
    assert_eq!(
        told.trim_end_matches(['\r', '\n']),
        "[cursio] builder and tester both changed a.txt (and 1 more): their Worktrees will clash when they are merged"
    );
    assert_eq!(same_file_of(&server, 2), Some(wire::SameFile { name: "tester".into(), path: "a.txt".into() }));
    assert_eq!(same_file_of(&server, 3), Some(wire::SameFile { name: "builder".into(), path: "a.txt".into() }));
    assert_eq!(same_file_of(&server, 1), None, "the Manager is in no clash");

    // The same clash at later checks is not told again, however often it is looked at.
    for minute in [1, 2, 3, 20, 40] {
        check(&server, start + minute * MINUTE);
    }
    let more = said_to(&manager);
    assert!(more.is_empty(), "told once for the pair and its paths: {more:?}");
    assert!(same_file_of(&server, 2).is_some(), "the card keeps saying it");
}

#[test]
fn a_new_path_is_told_but_not_within_ten_minutes_of_the_last_telling() {
    let Some(repo) = Repo::new("newpath") else { return };
    let server = Server::new_test_server();
    let manager = family(&server, &repo);
    for tree in [&repo.one, &repo.two] {
        Repo::write(tree, "a.txt", &format!("alpha, {}\n", tree.display()));
    }
    let start = Instant::now();
    assert!(check(&server, start));
    assert_eq!(said_to(&manager).len(), 1);

    for tree in [&repo.one, &repo.two] {
        Repo::write(tree, "b.txt", &format!("beta, {}\n", tree.display()));
    }
    assert!(check(&server, start + 2 * MINUTE));
    assert!(said_to(&manager).is_empty(), "b.txt joined the clash two minutes after the telling: it waits");
    check(&server, start + 12 * MINUTE);
    let later = said_to(&manager).concat();
    assert!(later.contains("both changed a.txt (and 1 more)"), "told when ten minutes are over: {later:?}");
}

#[test]
fn different_files_and_the_same_change_made_twice_tell_nobody_and_a_reset_takes_the_words_away() {
    let Some(repo) = Repo::new("none") else { return };
    let server = Server::new_test_server();
    let manager = family(&server, &repo);
    let start = Instant::now();
    // Different files, and one file edited the same way in both.
    Repo::write(&repo.one, "a.txt", "alpha, builder\n");
    Repo::write(&repo.two, "b.txt", "beta, tester\n");
    Repo::write(&repo.one, "src/x.rs", "fn x() { same() }\n");
    Repo::write(&repo.two, "src/x.rs", "fn x() { same() }\n");
    assert!(check(&server, start));
    assert!(said_to(&manager).is_empty(), "no report");
    assert_eq!((same_file_of(&server, 2), same_file_of(&server, 3)), (None, None), "and no word on either card");

    // They come to differ: told, and the cards say it. Then one Worktree is put back: the words are gone at the next check.
    Repo::write(&repo.two, "src/x.rs", "fn x() { other() }\n");
    check(&server, start + 2 * MINUTE);
    assert_eq!(said_to(&manager).len(), 1);
    assert_eq!(same_file_of(&server, 2).map(|same| same.path), Some("src/x.rs".to_string()));
    Repo::write(&repo.two, "src/x.rs", "fn x() {}\n");
    assert!(check(&server, start + 4 * MINUTE), "a check is due every minute while a card says it");
    assert_eq!((same_file_of(&server, 2), same_file_of(&server, 3)), (None, None));
}

#[test]
fn a_check_is_due_for_a_change_of_state_and_each_minute_while_two_work_and_not_otherwise_and_runs_no_git_for_one_helper() {
    let Some(repo) = Repo::new("due") else { return };
    let server = Server::new_test_server();
    let _manager = family(&server, &repo);
    let start = Instant::now();
    assert!(check(&server, start), "the first look at two helpers");
    assert!(!check(&server, start + Duration::from_secs(5)), "nothing changed");
    assert!(!check(&server, start + Duration::from_secs(59)), "a minute is not over");
    assert!(check(&server, start + MINUTE), "two work: once in a minute");
    // A helper is done: that is a change, and it is looked at, but not sooner than the gap after the last look.
    server.say_test_pane(3, AgentState::Done, Some("codex"), Some("done"));
    assert!(!check(&server, start + MINUTE + Duration::from_secs(3)), "too soon after the last look");
    assert!(check(&server, start + MINUTE + Duration::from_secs(11)), "a change of state, a little later");
    // One works and one is done, no clash shown: nothing to ask on a timer.
    assert!(!check(&server, start + 10 * MINUTE));
    // One helper alive: no look at all.
    server.say_test_pane(3, AgentState::Working, Some("codex"), None);
    lock(&server.pane(3).unwrap().inner).exited = Some(0);
    assert!(!check(&server, start + 20 * MINUTE), "fewer than two helpers: nothing is asked");
}

#[test]
fn a_thread_manager_is_told_by_a_wake_with_the_sentence_as_its_note_and_its_report() {
    let Some(repo) = Repo::new("thread") else { return };
    let server = Server::new_test_server();
    let manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    for (id, name, folder) in [(2, "builder", &repo.one), (3, "tester", &repo.two)] {
        let _rx = server.add_test_pane(id, Some(1), "codex", None);
        server.say_test_pane(id, AgentState::Working, Some("codex"), None);
        let pane = server.pane(id).unwrap();
        let mut inner = lock(&pane.inner);
        inner.name = Some(name.into());
        inner.cwd = Some(folder.display().to_string());
    }
    while manager.try_recv().is_ok() {}
    for tree in [&repo.one, &repo.two] {
        Repo::write(tree, "a.txt", &format!("alpha, {}\n", tree.display()));
    }

    assert!(check(&server, Instant::now()));

    let mut decoder = crate::ttyio::Decoder::default();
    let mut wakes = Vec::new();
    while let Ok(chunk) = manager.try_recv() {
        for key in decoder.feed(&chunk) {
            if let crate::ttyio::Key::Chat(json) = key
                && let Ok(crate::chat::Input::SubagentWake(wake)) = serde_json::from_str(&json)
            {
                wakes.push(wake);
            }
        }
    }
    assert_eq!(wakes.len(), 1, "{wakes:?}");
    let sentence = "builder and tester both changed a.txt: their Worktrees will clash when they are merged";
    assert_eq!((wakes[0].parent_pane, wakes[0].state, wakes[0].waited), (1, AgentState::Working, false));
    assert_eq!(wakes[0].message.as_deref(), Some(sentence));
    assert_eq!(wakes[0].report.as_deref(), Some(format!("[cursio] {sentence}").as_str()));
}

#[test]
fn what_an_older_window_reads_and_what_a_newer_one_reads_of_an_older_server() {
    // The new message, read the way a window of the build before reads a pane (it knows `quiet` and not `same_file`).
    #[derive(serde::Deserialize, Debug)]
    enum Before {
        Info {
            pane: u32,
            process: String,
            parent: Option<u32>,
            quiet: Option<u64>,
        },
    }
    let said = serde_json::to_value(Reply::Info {
        pane: 4,
        process: "zsh".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: Some(1),
        quiet: Some(17),
        same_file: Some(wire::SameFile { name: "tester".into(), path: "src/x.rs".into() }),
        closed: Vec::new(),
        password: false,
        wake_mode: None,
        front: None,
    })
    .unwrap();
    assert_eq!(said["Info"]["same_file"], serde_json::json!({ "name": "tester", "path": "src/x.rs" }));
    let Before::Info { pane, process, parent, quiet } = serde_json::from_value(said).expect("an older window still reads the pane");
    assert_eq!((pane, process.as_str(), parent, quiet), (4, "zsh", Some(1), Some(17)), "and its quiet minutes are what they were");
    // A pane that clashes with none says nothing of it: the bytes are those of the build before.
    let bare = serde_json::to_value(Reply::Info {
        pane: 4,
        process: "zsh".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: None,
        quiet: None,
        same_file: None,
        closed: Vec::new(),
        password: false,
        wake_mode: None,
        front: None,
    })
    .unwrap();
    assert!(!bare.to_string().contains("same_file"), "{bare}");
    // The newer reader of a server from before: no key, no word.
    let old = br#"{"Info":{"pane":4,"process":"zsh","cwd":null,"parent":1,"quiet":15}}"#;
    let Reply::Info { quiet, same_file, .. } = serde_json::from_slice(old).unwrap() else { panic!("not an info") };
    assert_eq!((quiet, same_file), (Some(15), None));
}

#[test]
fn a_report_with_its_own_sentence_is_told_as_it_stands_alone_and_among_others() {
    let report = |said: Option<&str>| ChildReport {
        background: 0,
        child_pane: 2,
        child_name: "builder".into(),
        state: AgentState::Working,
        duration: Duration::ZERO,
        detail: String::new(),
        at: Instant::now(),
        folder: None,
        said: said.map(str::to_string),
        wait: None,
    };
    let sentence = "builder and tester both changed a.txt: their Worktrees will clash when they are merged";
    assert_eq!(format_single_child_report(&report(Some(sentence)), 0), format!("[cursio] {sentence}"));
    // Without a sentence it is the quiet helper's clause, as before.
    assert!(format_single_child_report(&report(None), 0).contains("has shown nothing for"));
}
