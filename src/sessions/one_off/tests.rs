//! The one-off sessions of "Write for me" (`one_off`): which are told as one, which the lists leave out, and which files are taken out of an
//! agent's own folder. Each agent has a throwaway home of this test's own and no program is run: what is read and removed here is a file that
//! the test wrote.

use super::*;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::io::Write as _;

/// The first words of the question that `Write for me` asks, as a session of an agent keeps them.
const ASKED: &str = "[Cursio one-off] Write a git commit message.";

/// The four agents that keep a session as a file.
const FILING: [Product; 4] = [Product::Claude, Product::Codex, Product::Omp, Product::Pi];

/// The agents' folders, each one in a folder of its own in `dir`.
fn homes_in(dir: &Path) -> Homes {
    Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
}

/// A throwaway folder as `write_within` makes one: `cursio-write-PID-COUNT` in the temporary folder. It is not made on the disk, for it is
/// gone when the sessions are listed.
fn throwaway_folder(count: u32) -> PathBuf {
    std::env::temp_dir().join(format!("{FOLDER}-{}-{count}", std::process::id()))
}

/// The session file that `product` writes for a session `id` that was in `cwd` and was first asked `asked`, in the folder where `homes` keeps
/// such files, last written `age` seconds ago. Where it is.
fn session(homes: &Homes, product: Product, id: &str, cwd: &Path, asked: &str, age: u64) -> PathBuf {
    let cwd_text = cwd.to_string_lossy();
    let (path, lines): (PathBuf, Vec<Value>) = match product {
        Product::Claude => (
            homes.claude.join("projects").join(claude_folder(cwd)).join(format!("{id}.jsonl")),
            vec![json!({"type": "user", "cwd": cwd_text, "message": {"role": "user", "content": asked}})],
        ),
        Product::Codex => (
            homes.codex.join("sessions/2026/10/28").join(format!("rollout-2026-10-28T10-00-00-{id}.jsonl")),
            vec![
                json!({"type": "session_meta", "payload": {"id": id, "cwd": cwd_text}}),
                json!({"type": "event_msg", "payload": {"type": "user_message", "message": asked}}),
            ],
        ),
        Product::Omp | Product::Pi => {
            let home = if product == Product::Omp { &homes.omp } else { &homes.pi };
            (
                home.join("sessions").join(omp_folder(cwd)).join(format!("20261028_{id}.jsonl")),
                vec![
                    json!({"type": "session", "version": 3, "id": id, "cwd": cwd_text}),
                    json!({"type": "message", "id": "m1", "parentId": null, "message": {"role": "user", "content": [{"type": "text", "text": asked}]}}),
                ],
            )
        }
        other => unreachable!("{other:?} keeps no file"),
    };
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = File::create(&path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
    path
}

fn past(title: &str, cwd: &Path) -> Past {
    Past { product: Product::Claude, id: "p1".into(), title: title.into(), cwd: cwd.to_path_buf(), at: UNIX_EPOCH, file: None, archived: false, named: false }
}

fn ids_of(found: &[Past]) -> Vec<&str> {
    let mut ids: Vec<&str> = found.iter().map(|past| past.id.as_str()).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn a_session_is_a_one_off_when_it_begins_with_the_mark_and_not_when_it_only_has_the_mark_inside() {
    assert!(marked(ASKED));
    assert!(marked("  [Cursio one-off] Write the text of a pull request."));
    assert!(marked(MARK));
    for other in ["", "Fix the login bug", "Fix [Cursio one-off] things", "[Cursio one-off", "[cursio one-off] Write", "Cursio one-off", "\u{200b}[Cursio one-off]"] {
        assert!(!marked(other), "{other:?}");
    }
}

#[test]
fn the_throwaway_folder_is_told_by_its_name_and_by_its_place() {
    let temp = std::env::temp_dir();
    let real = temp.canonicalize().expect("the temporary folder is there");
    for folder in [temp.join("cursio-write-123-0"), temp.join("cursio-write-4-17"), real.join("cursio-write-123-0"), throwaway_folder(9)] {
        assert!(throwaway(&folder), "{folder:?}");
    }
    // A Mac's temporary folder is behind a link, and an agent says its folder as it likes: with and without `/private`.
    if let Ok(rest) = real.strip_prefix("/private") {
        assert!(throwaway(&Path::new("/").join(rest).join("cursio-write-1-1")));
    }
    for other in [
        temp.join("cursio-write"),
        temp.join("cursio-write-"),
        temp.join("cursio-write-12"),
        temp.join("cursio-write-a-b"),
        temp.join("cursio-write-1-2-3"),
        temp.join("cursio-writer-1-2"),
        temp.join("other").join("cursio-write-1-2"),
        temp.join("cursio-write-1-2").join("sub"),
        PathBuf::from("/w/app/cursio-write-1-2"),
        PathBuf::from("/"),
        PathBuf::new(),
    ] {
        assert!(!throwaway(&other), "{other:?}");
    }
}

#[test]
fn a_session_is_hidden_by_its_first_words_or_by_the_folder_it_was_in_and_a_persons_own_is_not() {
    let folder = throwaway_folder(3);
    assert!(hidden(&past(ASKED, Path::new("/w/app"))), "the words");
    assert!(hidden(&past("Write a commit message", &folder)), "the folder, where the agent made a title of its own");
    assert!(!hidden(&past("Write a commit message", &folder.join("deeper"))), "only the folder itself is the question's");
    assert!(!hidden(&past("Fix the login bug", Path::new("/w/app"))));
    assert!(!hidden(&past("Fix [Cursio one-off] things", &std::env::temp_dir().join("app"))));
}

/// The scene of every agent that keeps files: the one-off, a session of a person in the same throwaway folder, one that only has the mark
/// inside its words, one that begins like a one-off but was in a project, and a one-off that is older than the question. Only the first goes.
fn the_one_off_goes_and_the_rest_stay(product: Product) {
    let scratch = Scratch::new(&format!("one-off-sweep-{}", product.key()));
    let dir = scratch.create();
    let homes = homes_in(dir);
    let folder = throwaway_folder(1);
    let project = dir.join("app");
    let began = SystemTime::now() - Duration::from_secs(600);
    let one_off = session(&homes, product, "one-off-1", &folder, ASKED, 120);
    let person = session(&homes, product, "person-1", &folder, "Fix the login bug", 120);
    let quoting = session(&homes, product, "quoting-1", &folder, "Do not touch [Cursio one-off] in the text", 120);
    let in_a_project = session(&homes, product, "project-1", &project, ASKED, 120);
    let before = session(&homes, product, "before-1", &folder, ASKED, 3600);

    let gone = sweep(&folder, &homes, began);
    assert_eq!(gone, [(product, one_off.clone())], "{product:?}");
    assert!(!one_off.exists(), "{product:?}: the file of the question is gone");
    for kept in [&person, &quoting, &in_a_project, &before] {
        assert!(kept.exists(), "{product:?}: {kept:?} stays");
    }
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn the_one_off_of_claude_code_goes_and_the_sessions_beside_it_stay() {
    the_one_off_goes_and_the_rest_stay(Product::Claude);
}

#[test]
fn the_one_off_of_codex_goes_and_the_sessions_beside_it_stay() {
    the_one_off_goes_and_the_rest_stay(Product::Codex);
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn the_one_off_of_omp_goes_and_the_sessions_beside_it_stay() {
    the_one_off_goes_and_the_rest_stay(Product::Omp);
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn the_one_off_of_pi_goes_and_the_sessions_beside_it_stay() {
    the_one_off_goes_and_the_rest_stay(Product::Pi);
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn the_folder_an_agent_made_for_a_one_off_goes_with_it_when_nothing_else_is_in_it_and_the_agents_own_folder_stays() {
    for product in FILING {
        let scratch = Scratch::new(&format!("one-off-folder-{}", product.key()));
        let dir = scratch.create();
        let homes = homes_in(dir);
        let folder = throwaway_folder(2);
        let file = session(&homes, product, "alone", &folder, ASKED, 120);
        let made_for_it = file.parent().unwrap().to_path_buf();
        let gone = sweep(&folder, &homes, SystemTime::now() - Duration::from_secs(600));
        assert_eq!(gone.len(), 1, "{product:?}: {gone:?}");
        assert!(!made_for_it.exists(), "{product:?}: the folder made for it is empty, and goes");
        let own = product.spec().sessions.expect("it keeps files").home_in(&homes).to_path_buf();
        assert!(own.exists(), "{product:?}: the agent's own folder stays");
    }
}

#[cfg(unix)]
#[test]
fn a_link_in_the_agents_folder_is_left_alone_and_so_is_what_it_points_at() {
    let scratch = Scratch::new("one-off-link");
    let dir = scratch.create();
    let homes = homes_in(dir);
    let folder = throwaway_folder(5);
    let file = session(&homes, Product::Claude, "real", &folder, ASKED, 120);
    // The real file is somewhere else, and the agent's folder has a link to it.
    let moved = dir.join("elsewhere").join("real.jsonl");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::rename(&file, &moved).unwrap();
    crate::os_fs::symlink(&moved, &file).unwrap();
    let gone = sweep(&folder, &homes, SystemTime::now() - Duration::from_secs(600));
    assert!(gone.is_empty(), "{gone:?}");
    assert!(moved.exists(), "what the link points at stays");
    assert!(file.symlink_metadata().is_ok(), "and so does the link");
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn where_omp_and_pi_keep_their_sessions_in_one_folder_the_file_goes_once_and_is_told_as_omps() {
    let scratch = Scratch::new("one-off-one-folder");
    let dir = scratch.create();
    let mut homes = homes_in(dir);
    homes.pi = homes.omp.clone();
    let folder = throwaway_folder(6);
    let file = session(&homes, Product::Omp, "same", &folder, ASKED, 120);
    let gone = sweep(&folder, &homes, SystemTime::now() - Duration::from_secs(600));
    assert_eq!(gone, [(Product::Omp, file)]);
}

#[test]
fn nothing_to_sweep_is_nothing_done_where_an_agent_was_never_used_or_asked_nothing_here() {
    let scratch = Scratch::new("one-off-nothing");
    let dir = scratch.create();
    let homes = homes_in(dir);
    let folder = throwaway_folder(7);
    assert!(sweep(&folder, &homes, SystemTime::now()).is_empty());
    let other = session(&homes, Product::Claude, "mine", &dir.join("app"), "Fix the login bug", 10);
    assert!(sweep(&folder, &homes, SystemTime::now() - Duration::from_secs(60)).is_empty());
    assert!(other.exists());
}

#[cfg_attr(windows, ignore = "the session files written for a folder are not found by the listing on Windows, where a path has a drive or the verbatim prefix")]
#[test]
fn the_lists_of_a_projects_sessions_leave_a_one_off_out_and_spend_still_reads_it() {
    let scratch = Scratch::new("one-off-project-lists");
    let dir = scratch.create();
    let homes = homes_in(dir);
    // A project that holds the throwaway folders is the one place where a project's list could meet a one-off (a path as a project says it,
    // with no slash at its end: the temporary folder of a Mac has one).
    let root: PathBuf = std::env::temp_dir().components().collect();
    let folder = throwaway_folder(8);
    let mine = root.join(format!("one-off-app-{}", std::process::id()));
    session(&homes, Product::Claude, "person", &mine, "Fix the login bug", 300);
    session(&homes, Product::Claude, "words", &folder, ASKED, 300);
    session(&homes, Product::Codex, "codex-words", &folder, ASKED, 300);
    // An agent that gave the session a title of its own: the folder is what tells it.
    let titled = session(&homes, Product::Omp, "titled", &folder, "Write a commit message", 300);
    assert!(titled.exists());
    let now = SystemTime::now();
    assert_eq!(ids_of(&earlier(&root, &homes, 20, now)), ["codex-words", "person", "titled", "words"], "what a session used is read from all of them");
    assert_eq!(ids_of(&earlier_listed(&root, &homes, 20, now)), ["person"]);
}

#[cfg(feature = "gui")]
#[test]
fn the_list_of_every_folder_leaves_a_one_off_out_before_it_counts_what_is_left() {
    let scratch = Scratch::new("one-off-everywhere");
    let dir = scratch.create();
    let homes = homes_in(dir);
    let folder = throwaway_folder(10);
    // The one-offs are the NEWEST, so they would fill a list of two if they were counted.
    session(&homes, Product::Claude, "words", &folder, ASKED, 60);
    session(&homes, Product::Omp, "titled", &folder, "Write a commit message", 70);
    session(&homes, Product::Codex, "codex-words", &folder, ASKED, 80);
    session(&homes, Product::Claude, "person-a", &dir.join("app"), "Fix the login bug", 600);
    session(&homes, Product::Omp, "person-b", &dir.join("lib"), "Add the cache", 900);
    let now = SystemTime::now();
    assert_eq!(ids_of(&earlier_everywhere(&homes, 2, now)), ["person-a", "person-b"]);
    assert_eq!(ids_of(&earlier_everywhere(&homes, 20, now)), ["person-a", "person-b"]);
}

#[test]
fn what_an_agent_says_it_has_leaves_a_one_off_out_by_its_words_or_by_its_folder() {
    let said = |id: &str, cwd: &str, title: Option<&str>, at: u64| crate::asked::Said {
        agent: String::new(),
        id: id.into(),
        cwd: cwd.into(),
        title: title.map(str::to_string),
        at: Some(at),
    };
    let folder = throwaway_folder(4).to_string_lossy().into_owned();
    let cache = crate::asked::Cache {
        agent: "OpenCode".into(),
        root: "/".into(),
        machine: None,
        when: 1,
        sessions: vec![
            said("by-words", "/w/app", Some(ASKED), 400),
            said("by-folder", &folder, Some("Commit message for the staged changes"), 300),
            said("by-folder-untitled", &folder, None, 250),
            said("person", "/w/app", Some("Fix the login bug"), 200),
        ],
    };
    let shown = crate::asked::shown(&[cache], &[PathBuf::from("/")], &HashSet::new(), 10);
    assert_eq!(shown.rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["person"]);
}
