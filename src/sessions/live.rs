//! The session that an agent is in right now, found by what it wrote, for when nobody said which it is.
//!
//! An agent in its own screen tells Cursio its session through its hooks. One whose hooks are not installed, or have not fired
//! yet, tells nothing, and a pane that switches it to the other form would then begin another conversation without saying so.
//! What it did write is in its files: the newest session of that agent in that folder, written to since the agent began.

use super::*;

/// The session of `product` that was in `cwd` and was written to since `since`, the newest of them. A session in `not` is
/// left out (the ones that other panes hold: a session is not in two agents at once). None where there is nothing to tell by:
/// pi keeps its sessions where omp keeps its own when the two are told one folder, and whose is which cannot be said.
pub fn live_in(product: Product, homes: &Homes, cwd: &Path, since: SystemTime, not: &[String]) -> Option<Past> {
    let roots = roots_of(cwd);
    listed(product, homes, &roots)
        .into_iter()
        // In this folder and not in one inside it: that is another place, where another agent may have been.
        .filter(|past| roots.contains(&past.cwd) || past.cwd.canonicalize().is_ok_and(|real| roots.contains(&real)))
        .filter(|past| past.at >= since && !not.contains(&past.id))
        .max_by_key(|past| past.at)
}

/// The folder as the agents say it: as the system tells it (never through a link), and as the shell may have said it.
fn roots_of(cwd: &Path) -> Vec<PathBuf> {
    let mut roots = vec![cwd.to_path_buf()];
    if let Ok(real) = cwd.canonicalize()
        && real != cwd
    {
        roots.push(real);
    }
    roots
}

/// The sessions of `product` in these folders, the ones that are going on among them.
fn listed(product: Product, homes: &Homes, roots: &[PathBuf]) -> Vec<Past> {
    let now = SystemTime::now();
    match product {
        Product::Claude => claude_sessions(roots, &homes.claude, true),
        Product::Codex => codex_sessions(roots, &homes.codex, now, true),
        Product::Omp => omp_sessions(Product::Omp, roots, &homes.omp, now, true),
        Product::Pi if homes.pi != homes.omp => omp_sessions(Product::Pi, roots, &homes.pi, now, true),
        _ => Vec::new(),
    }
}

/// Whether the session `id` of `product`, which was in `cwd`, has something in it: it is one that its agent keeps, and something
/// was asked in it (a session that was begun and not used is no more than a header). It is for a window that was told by an
/// agent that it went back to a session and has nothing of it to show.
pub fn has_content(product: Product, homes: &Homes, cwd: &Path, id: &str) -> bool {
    listed(product, homes, &roots_of(cwd)).iter().any(|past| past.id == id)
}

/// The same, among the agents of this computer.
pub fn has_content_here(product: Product, cwd: &Path, id: &str) -> bool {
    Homes::here().is_some_and(|homes| has_content(product, &homes, cwd, id))
}

/// The same, among the agents of this computer.
pub fn live_here(product: Product, cwd: &Path, since: SystemTime, not: &[String]) -> Option<Past> {
    live_in(product, &Homes::here()?, cwd, since, not)
}

/// What the other form of an agent goes back to when a pane is switched to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Back {
    /// The session the pane is in: the agent said so, or it was started to go back to it.
    Known(String),
    /// Nobody said, and the files of the agent tell one: the newest it wrote in the folder since it began.
    Found(String),
    /// Neither: the other form begins a conversation that is new, and says that it does and why.
    New,
}

impl Back {
    /// The session to go back to, when there is one.
    pub fn session(&self) -> Option<&str> {
        match self {
            Back::Known(id) | Back::Found(id) => Some(id),
            Back::New => None,
        }
    }
}

/// Which conversation a switch goes on from: the session that is known, else (only then is it looked for) the one that the
/// files tell, else none.
pub fn back_to(known: Option<&str>, found: impl FnOnce() -> Option<Past>) -> Back {
    if let Some(id) = known {
        return Back::Known(id.to_string());
    }
    match found() {
        Some(past) => Back::Found(past.id),
        None => Back::New,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn homes_in(dir: &Path) -> Homes {
        Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
    }

    /// A file of lines that was last written `age` seconds before `now`.
    fn write(path: &Path, lines: &[String], age: u64, now: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = File::create(path).unwrap();
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
        file.set_modified(now - Duration::from_secs(age)).unwrap();
    }

    fn claude_file(homes: &Homes, root: &Path, id: &str, cwd: &str, asked: &str, age: u64, now: SystemTime) {
        let line = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"{asked}"}}}}"#);
        write(&homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl")), &[line], age, now);
    }

    fn omp_file(homes: &Homes, root: &Path, id: &str, cwd: &str, asked: &str, age: u64, now: SystemTime) {
        let lines = [
            r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
            format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#),
            format!(r#"{{"type":"message","id":"m1","message":{{"role":"user","content":[{{"type":"text","text":"{asked}"}}]}}}}"#),
        ];
        write(&homes.omp.join("sessions").join(omp_folder(root)).join(format!("2026-10-12T10-00-00-000Z_{id}.jsonl")), &lines, age, now);
    }

    #[test]
    fn the_session_of_claude_code_is_the_newest_one_in_the_folder_written_since_it_began() {
        let dir = folder("claude");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        // Written before the agent began: an old session of the folder, which is not the one it is in.
        claude_file(&homes, &root, "old", cwd, "an old question", 3600, now);
        // Two since: the newest is the one.
        claude_file(&homes, &root, "first", cwd, "what the first pane asked", 120, now);
        claude_file(&homes, &root, "second", cwd, "what was asked last", 20, now);
        // Another place: a folder inside this one has its own folder, and its sessions say where they were.
        let inside = root.join("sub");
        claude_file(&homes, &inside, "inside", inside.to_str().unwrap(), "in a folder of it", 5, now);
        let since = now - Duration::from_secs(300);
        let found = live_in(Product::Claude, &homes, &root, since, &[]).expect("a session");
        assert_eq!((found.id.as_str(), found.title.as_str()), ("second", "what was asked last"));
        assert_eq!(found.cwd, root);
        // The program began after the old one was written, and before the first.
        let found = live_in(Product::Claude, &homes, &root, now - Duration::from_secs(60), &[]).expect("a session");
        assert_eq!(found.id, "second");
        // Where the one that another pane holds is left out, the one before it is.
        let found = live_in(Product::Claude, &homes, &root, since, &["second".to_string()]).expect("a session");
        assert_eq!(found.id, "first");
        // Nothing was written since: none.
        assert_eq!(live_in(Product::Claude, &homes, &root, now - Duration::from_secs(10), &[]), None);
        // And nothing is found where the agent was not.
        assert_eq!(live_in(Product::Claude, &homes, &dir.join("elsewhere"), since, &[]), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_that_is_going_on_is_found_though_the_lists_of_earlier_ones_leave_it_out() {
        let dir = folder("going");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        // Claude Code: a program of that id is there.
        claude_file(&homes, &root, "going", cwd, "this is going on", 2, now);
        let sessions = homes.claude.join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::write(
            sessions.join("1.json"),
            format!(r#"{{"pid": {}, "sessionId": "going", "cwd": "{cwd}"}}"#, std::process::id()),
        )
        .unwrap();
        // Codex and omp: written to a moment ago.
        let rollout = [
            format!(r#"{{"type":"session_meta","payload":{{"id":"cx-1","cwd":"{cwd}"}}}}"#),
            r#"{"type":"event_msg","payload":{"type":"user_message","message":"a question for codex"}}"#.to_string(),
        ];
        write(&homes.codex.join("sessions/2026/10/12/rollout-2026-10-12T10-00-00-cx-1.jsonl"), &rollout, 3, now);
        omp_file(&homes, &root, "omp-1", cwd, "a question for omp", 4, now);
        let since = now - Duration::from_secs(60);
        for (product, id) in [(Product::Claude, "going"), (Product::Codex, "cx-1"), (Product::Omp, "omp-1")] {
            assert_eq!(live_in(product, &homes, &root, since, &[]).map(|past| past.id).as_deref(), Some(id), "{product:?}");
        }
        // They are not among the earlier sessions: that is what they are told apart by.
        assert!(earlier(&root, &homes, 10, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_has_something_in_it_when_its_file_says_that_something_was_asked() {
        let dir = folder("content");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        claude_file(&homes, &root, "full", cwd, "something was asked", 3600, now);
        // Begun and never used: a header, and nothing asked.
        let header = format!(r#"{{"type":"summary","cwd":"{cwd}"}}"#);
        write(&homes.claude.join("projects").join(claude_folder(&root)).join("empty.jsonl"), &[header], 3600, now);
        omp_file(&homes, &root, "omp-full", cwd, "asked", 3600, now);
        assert!(has_content(Product::Claude, &homes, &root, "full"));
        assert!(!has_content(Product::Claude, &homes, &root, "empty"));
        assert!(!has_content(Product::Claude, &homes, &root, "never-was"));
        assert!(!has_content(Product::Claude, &homes, &dir.join("elsewhere"), "full"));
        assert!(has_content(Product::Omp, &homes, &root, "omp-full"));
        // An agent that is told by nothing here has nothing in it.
        assert!(!has_content(Product::Codex, &homes, &root, "full"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_switch_goes_back_to_the_session_that_is_known_and_only_then_looks_for_one_by_the_files() {
        let past = |id: &str| Past {
            product: Product::Omp,
            id: id.to_string(),
            title: "t".into(),
            cwd: PathBuf::from("/w"),
            at: SystemTime::now(),
            file: None,
        };
        // Known: the files are not looked into at all.
        let asked = std::cell::Cell::new(false);
        let back = back_to(Some("known-1"), || {
            asked.set(true);
            Some(past("other"))
        });
        assert_eq!((back.clone(), back.session(), asked.get()), (Back::Known("known-1".into()), Some("known-1"), false));
        // Not known: the files say.
        let back = back_to(None, || Some(past("found-1")));
        assert_eq!((back.clone(), back.session()), (Back::Found("found-1".into()), Some("found-1")));
        // Neither: a new conversation, with no session to be gone back to by.
        let back = back_to(None, || None);
        assert_eq!((back.clone(), back.session()), (Back::New, None));
    }

    #[test]
    fn what_codex_and_omp_wrote_is_theirs_by_the_folder_and_the_time() {
        let dir = folder("others");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        let rollout = |id: &str, cwd: &str| {
            [
                format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}"#),
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"asked"}}"#.to_string(),
            ]
        };
        write(&homes.codex.join(format!("sessions/2026/10/11/rollout-2026-10-11T10-00-00-before.jsonl")), &rollout("before", cwd), 90_000, now);
        write(&homes.codex.join("sessions/2026/10/12/rollout-2026-10-12T10-00-00-here.jsonl"), &rollout("here", cwd), 30, now);
        write(&homes.codex.join("sessions/2026/10/12/rollout-2026-10-12T11-00-00-there.jsonl"), &rollout("there", "/not/here"), 1, now);
        let since = now - Duration::from_secs(600);
        assert_eq!(live_in(Product::Codex, &homes, &root, since, &[]).map(|past| past.id).as_deref(), Some("here"));
        // omp: a session of the folder, and one of the folder that only begins with its name.
        let other = dir.join("proj-two");
        omp_file(&homes, &root, "mine", cwd, "mine", 30, now);
        omp_file(&homes, &other, "theirs", other.to_str().unwrap(), "theirs", 1, now);
        assert_eq!(live_in(Product::Omp, &homes, &root, since, &[]).map(|past| past.id).as_deref(), Some("mine"));
        // pi, and omp's own, in one folder that both are told: whose is which cannot be said.
        let same = Homes { pi: homes.omp.clone(), ..homes.clone() };
        assert_eq!(live_in(Product::Pi, &same, &root, since, &[]), None);
        assert_eq!(live_in(Product::Omp, &same, &root, since, &[]).map(|past| past.id).as_deref(), Some("mine"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
