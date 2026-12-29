//! The session that an agent is in right now, found by what it wrote, for when nobody said which it is.
//!
//! An agent in its own screen tells Cursio its session through its hooks. One whose hooks are not installed, or have not fired
//! yet, tells nothing, and a pane that switches it to the other form would then begin another conversation without saying so.
//! What it did write is in its files: the newest session of that agent in that folder, written to since the agent began.
//!
//! The guess is for the session that NOBODY said, so it is made as narrow as that: it leaves out every session that a pane was told of (`said`: the Thread's own, a
//! side's, a fork's, an earlier one of the same tab), every one that another pane holds, and every file that was made before the program began (`Since::made`: a
//! session that already was is not one that the program made). And a screen that nothing was sent into has no session of its own to find (`Workspace::back_of`).

use super::*;

/// The session of `product` that was in `cwd` and was written to since `since`, the newest of them. A session in `not` is
/// left out (the ones that other panes hold: a session is not in two agents at once). None where there is nothing to tell by:
/// pi keeps its sessions where omp keeps its own when the two are told one folder, and whose is which cannot be said.
pub fn live_in(product: Product, homes: &Homes, cwd: &Path, since: impl Into<Since>, not: &[String]) -> Option<Past> {
    let roots = roots_of(cwd);
    let since = since.into();
    // Only the files written since the agent began can be its session, and only the newest of them are looked into: this is asked on
    // the thread that draws, and what is not looked into would be filtered out below.
    choose_live(
        listed(product, homes, &roots, Reach { files: LIVE_FILES, since: Some(since.written), only: None }),
        &roots,
        since,
        not,
    )
}

/// The same, with both the homes of the agents whose files are read and the folder of what agents said they had (`dir`,
/// see [`crate::asked`]).
pub fn live_of(
    product: Product,
    homes: Option<&Homes>,
    dir: &Path,
    cwd: &Path,
    since: impl Into<Since>,
    not: &[String],
) -> Option<Past> {
    if product.spec().asked_sessions.is_some() {
        let roots = roots_of(cwd);
        let since = since.into();
        let reach = Reach { files: LIVE_FILES, since: Some(since.written), only: None };
        choose_live(listed_of(product, homes, dir, &roots, reach), &roots, since, not)
    } else {
        live_in(product, homes?, cwd, since, not)
    }
}

/// How far back a session may reach to be the one that a program made: its file was written to since `written` (the agent began a moment before the pane noticed it, and
/// a file is written as it begins, so the caller looks back a little), and, where the file system says when a file was made, it was made no earlier than `made`. A session
/// that already was when the program began is not one that the program made, however lately it was written to (a conversation that went on in another tab).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Since {
    pub written: SystemTime,
    pub made: Option<SystemTime>,
}

impl From<SystemTime> for Since {
    /// Written to since this time, whenever it was made.
    fn from(written: SystemTime) -> Self {
        Since { written, made: None }
    }
}

/// How long before the pane's own count of its program's start a file may have been made and still be the program's. The pane learns of a program from the server's look at
/// what runs in it, which is made every 700 ms (`watch_panes`), so it counts the start up to that much late, and an agent that files its session as it starts has made the file
/// in those moments; a file system that keeps whole seconds (HFS+ and ext3 do) adds one more. Two seconds are those, and no more: the look back at the LAST write is five
/// (`SWITCH_FOUND_SLACK`), and a first write that long before the screen began is how the conversation of another tab was taken for the screen's.
pub const MADE_SLACK: Duration = Duration::from_secs(2);

/// Whether `made`, when a file was made as the file system says (none where it does not say), is before `born`.
fn made_before(made: Option<SystemTime>, born: SystemTime) -> bool {
    made.is_some_and(|made| made < born)
}

/// When the file of `past` was made. None for a session that has no file here (Cursor Agent's and OpenCode's are asked for) and where the file system keeps no such time.
fn made_of(past: &Past) -> Option<SystemTime> {
    past.file.as_deref()?.metadata().ok()?.created().ok()
}

/// Pure selection over candidate [`Past`] records: keeps only sessions in `roots` (not a subfolder or another folder),
/// with a valid timestamp (`past.at > UNIX_EPOCH`) at or after `since.written`, made no earlier than `since.made`, not held in `not`, and picks the newest.
pub fn choose_live(
    candidates: impl IntoIterator<Item = Past>,
    roots: &[PathBuf],
    since: impl Into<Since>,
    not: &[String],
) -> Option<Past> {
    let since = since.into();
    candidates
        .into_iter()
        // In this folder and not in one inside it: that is another place, where another agent may have been.
        .filter(|past| roots.contains(&past.cwd) || real_place(&past.cwd).is_some_and(|real| roots.contains(&real)))
        .filter(|past| past.at > UNIX_EPOCH && past.at >= since.written && !not.contains(&past.id))
        .filter(|past| !since.made.is_some_and(|born| made_before(made_of(past), born)))
        .max_by(|a, b| a.at.cmp(&b.at).then_with(|| b.id.cmp(&a.id)))
}

/// The folder as the agents say it: as the system tells it (never through a link), and as the shell may have said it.
fn roots_of(cwd: &Path) -> Vec<PathBuf> {
    let mut roots = vec![cwd.to_path_buf()];
    if let Some(real) = real_place(cwd)
        && real != cwd
    {
        roots.push(real);
    }
    roots
}

/// The sessions of `product` in these folders, the ones that are going on among them.
fn listed(product: Product, homes: &Homes, roots: &[PathBuf], reach: Reach) -> Vec<Past> {
    if product == Product::Pi && homes.pi == homes.omp {
        return Vec::new();
    }
    let Some(store) = product.spec().sessions else {
        return Vec::new();
    };
    store.sessions(roots, store.home_in(homes), SystemTime::now(), true, reach)
}

/// The sessions of `product` in `roots`, routing through `VendorSpec::asked_sessions` when the vendor keeps its sessions
/// where only it can read them (discovered via `session/list` in `dir`), or through `VendorSpec::sessions` when the vendor
/// keeps local session files under `homes`.
fn listed_of(product: Product, homes: Option<&Homes>, dir: &Path, roots: &[PathBuf], reach: Reach) -> Vec<Past> {
    if let Some(store) = product.spec().asked_sessions {
        return store.sessions(roots, dir, reach);
    }
    homes.map(|homes| listed(product, homes, roots, reach)).unwrap_or_default()
}

/// Whether the session `id` of `product`, which was in `cwd`, has something in it: it is one that its agent keeps, and something
/// was asked in it (a session that was begun and not used is no more than a header). It is for a window that was told by an
/// agent that it went back to a session and has nothing of it to show. The one session is looked up by its id, where its file is
/// named by it: not among the newest files of the folder (a session of last year is as good as one of today), and what was
/// asked first is looked for further into the file than a list of titles reads. It is looked for in the folders that are named after
/// `cwd` first, and where they have none, in every folder of the agent (`filed::anywhere`): the agent files a session where IT works
/// (omp moves itself out of the home folder, to `/tmp`), which is not always the folder a Thread was begun in, and an id is the
/// same session wherever it is. The lists of a project keep to the project's folders, as they always did.
pub fn has_content(product: Product, homes: &Homes, cwd: &Path, id: &str) -> bool {
    listed(product, homes, &roots_of(cwd), Reach::one(id)).iter().any(|past| past.id == id) || filed::anywhere(product, homes, id).is_some()
}

/// The same, among the agents of this computer. `who` is what the chat list calls the agent. The session is looked for where the agent that was in `cwd` keeps its files: on the account of
/// the project of `cwd`, where that project has one of its own (`Homes::here_for`).
pub fn has_content_here(product: Product, who: &str, cwd: &Path, id: &str) -> bool {
    has_content_of(product, who, Homes::here_for(Some(cwd)).as_ref(), &crate::config::data_dir(), cwd, id)
}

/// The session `id` of `product`, which was in `cwd`, as the files of its agent give it: `file` is the one that says what was done in it
/// (`handoff::read_file`). None where the agent keeps no file of its own (Cursor Agent and OpenCode say what they have, and there is nothing of
/// theirs to read), where the file is not there, or where nothing was asked in the session.
pub fn past_of(product: Product, homes: &Homes, cwd: &Path, id: &str) -> Option<Past> {
    if !product.keeps_files() {
        return None;
    }
    listed(product, homes, &roots_of(cwd), Reach::one(id)).into_iter().find(|past| past.id == id).or_else(|| filed::anywhere(product, homes, id))
}

/// The same, among the agents of this computer.
pub fn past_here(product: Product, cwd: &Path, id: &str) -> Option<Past> {
    past_of(product, homes_here_for(Some(cwd)).as_ref()?, cwd, id)
}

/// The same with the places to look given: the homes of the agents whose files are read, and the folder of what agents said they
/// had. Cursor Agent and OpenCode keep their sessions where only they can read them, so there is no file of theirs to look into:
/// for them it is what they said when they were asked (`VendorAskedStore::has_content`). The agents whose files are read are looked
/// into as they were, and what an agent said of one of them is not what is believed.
pub fn has_content_of(product: Product, who: &str, homes: Option<&Homes>, dir: &Path, cwd: &Path, id: &str) -> bool {
    if let Some(store) = product.spec().asked_sessions {
        store.has_content(dir, who, cwd, id)
    } else if product.keeps_files() {
        homes.is_some_and(|homes| has_content(product, homes, cwd, id))
    } else {
        crate::asked::has_content(dir, who, cwd, id)
    }
}

/// The same, among the agents of this computer.
pub fn live_here(product: Product, cwd: &Path, since: impl Into<Since>, not: &[String]) -> Option<Past> {
    live_of(product, homes_here_for(Some(cwd)).as_ref(), &crate::config::data_dir(), cwd, since, not)
}

/// Where the agents of this computer keep their files: `Homes::here`, and in a test the homes that the test said (`homes_for_test`), so that a
/// look into the files is never a look into the files of whoever runs it. It was only some of the lookups that went through the seam: `live_here`
/// read the real homes in a test, and a switch that must find the session an agent wrote since its pane began could not be tried (fix174, the
/// matrix of `workspace::switch_matrix_tests`).
pub fn homes_here() -> Option<Homes> {
    homes_here_for(None)
}

/// `homes_here` for the work in `folder`: the files of the account that the project of the folder works on, where it has one of its own (`Homes::here_for`).
pub fn homes_here_for(folder: Option<&Path>) -> Option<Homes> {
    #[cfg(any(test, test_support))]
    {
        let _ = folder;
        TEST_HOMES.with(|homes| homes.borrow().clone())
    }
    #[cfg(not(any(test, test_support)))]
    {
        Homes::here_for(folder)
    }
}

/// Whether the session `id`, which a pane of `product` was in at `cwd`, is one that its agent can be sent back to: the agent has
/// written it, with something asked in it. An agent that keeps its sessions in files writes one only with the first message (omp's
/// `--mode rpc` and the adapters of Claude Code and Codex hand out an id at once), so a Thread that has said nothing yet knows an id
/// that its agent's own screen does not: `omp --resume <id>` says it has no such session and ends.
///
/// True wherever the files cannot say, so that what was done before is still done there: an agent that keeps no files here (OpenCode
/// is asked what it has, by `asked`, and its own screen does see a Thread's session), no home of the agents to look in, and pi where it
/// has one folder with omp (whose is which cannot be said). Cursor Agent keeps no files that are read here either, but its Thread's store
/// is looked at (`cursor_live`). False only where the files were looked into and the session is not in them.
pub fn written_of(product: Product, homes: Option<&Homes>, cwd: &Path, id: &str) -> bool {
    if !product.keeps_files() {
        return super::cursor_live::thread_written(product, id);
    }
    let Some(homes) = homes else {
        return true;
    };
    if product == Product::Pi && homes.pi == homes.omp {
        return true;
    }
    has_content(product, homes, cwd, id)
}

/// The same, among the agents of this computer.
pub fn written_here(product: Product, cwd: &Path, id: &str) -> bool {
    written_of(product, homes_here_for(Some(cwd)).as_ref(), cwd, id)
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// Where a window test says that the agents keep their files. A test that says nothing has no home to look in, and so no look at the
    /// files of the person who runs it (see `written_of`).
    static TEST_HOMES: std::cell::RefCell<Option<Homes>> = const { std::cell::RefCell::new(None) };
}

std::thread_local! {
    /// The sessions that a pane of this process was told of, by a Thread's hello or by an agent's hooks (`said`), oldest first. The window runs on one thread, which asks
    /// and tells; a test is its own thread.
    static SAID: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The most sessions that are remembered as said. The oldest go first, and a session as old as that is none that a screen of this window's life could have made.
const MOST_SAID: usize = 1024;

/// Takes note that a pane was told that `id` is a session: a Thread said it was in it (every Thread, a side's and a fork's among them), or the hooks of an agent's own
/// screen said so. What the guess of a screen's session looks for is the session that NOBODY said, so none of these is its (`said_ids`).
pub fn said(id: &str) {
    if id.is_empty() {
        return;
    }
    SAID.with(|said| {
        let mut said = said.borrow_mut();
        if said.iter().any(|seen| seen == id) {
            return;
        }
        if said.len() == MOST_SAID {
            said.remove(0);
        }
        said.push(id.to_string());
    });
}

/// The sessions that were said (`said`), for a guess to leave out.
pub fn said_ids() -> Vec<String> {
    SAID.with(|said| said.borrow().clone())
}

/// Puts the agents' homes of this test thread where `homes` says until the guard is dropped. A test that says where the agents keep their files starts with no session
/// said, and leaves none behind: the cases of one test run on one thread and use the same ids, and a session that an earlier case's Thread said is not said in the next.
#[cfg(any(test, test_support))]
pub fn homes_for_test(homes: Homes) -> TestHomes {
    SAID.with(|said| said.borrow_mut().clear());
    TestHomes(TEST_HOMES.with(|slot| slot.replace(Some(homes))))
}

#[cfg(any(test, test_support))]
pub struct TestHomes(Option<Homes>);

#[cfg(any(test, test_support))]
impl Drop for TestHomes {
    fn drop(&mut self) {
        let before = self.0.take();
        TEST_HOMES.with(|slot| *slot.borrow_mut() = before);
        SAID.with(|said| said.borrow_mut().clear());
    }
}

/// What the other form of an agent goes back to when a pane is switched to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Back {
    /// The session the pane is in: the agent said so, or it was started to go back to it, and it has written it (`written_of`).
    Known(String),
    /// Nobody said, and the files of the agent tell one: the newest it wrote in the folder since it began.
    Found(String),
    /// Neither, or the one that the pane knows was never written (nothing was said in it): the other form begins a conversation that is
    /// new, and says that it does and why.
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

/// Which conversation a switch goes on from: the session that is known when the agent has written it (`written`, asked of that one id),
/// else (only when nothing is known is it looked for) the one that the files tell, else none. A session that is known and was never
/// written is no one that the agent can go back to, and the newest one that it did write in the folder is not this one either (it may
/// be a program of the person's in another tab): the other form begins a new conversation.
pub fn back_to(known: Option<&str>, written: impl FnOnce(&str) -> bool, found: impl FnOnce() -> Option<Past>) -> Back {
    if let Some(id) = known {
        return if written(id) { Back::Known(id.to_string()) } else { Back::New };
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

    /// `text` as it stands inside the quotes of a JSON string: a path of Windows has backslashes, which JSON reads as the start of an escape.
    fn json_in(text: &str) -> String {
        let quoted = serde_json::to_string(text).unwrap();
        quoted[1..quoted.len() - 1].to_string()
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
        let line = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"{asked}"}}}}"#, cwd = json_in(cwd));
        write(&homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl")), &[line], age, now);
    }

    fn omp_file(homes: &Homes, root: &Path, id: &str, cwd: &str, asked: &str, age: u64, now: SystemTime) {
        let lines = [
            r#"{"type":"title","v":1,"title":"","source":"auto"}"#.to_string(),
            format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#, cwd = json_in(cwd)),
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
    fn the_session_an_agent_is_in_is_found_without_opening_the_files_written_before_it_began() {
        let dir = folder("many");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        let sessions = homes.claude.join("projects").join(claude_folder(&root));
        std::fs::create_dir_all(&sessions).unwrap();
        // 150 sessions of earlier days, each with a head of 400 KiB of blank lines after its first: the worst thing to copy line by
        // line (the window asks on the thread that draws, when a pane is switched and its agent never said which session it is in).
        let old = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"an old question"}}}}"#, cwd = json_in(cwd)) + "\n" + &"\n".repeat(400 << 10);
        for n in 0..150 {
            let path = sessions.join(format!("old-{n}.jsonl"));
            std::fs::write(&path, &old).unwrap();
            File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(86_400 + n)).unwrap();
        }
        claude_file(&homes, &root, "going", cwd, "what is asked now", 20, now);
        let since = now - Duration::from_secs(300);
        // What it costs is the work of this thread (the files are in the page cache, just written), which is its CPU clock and not the wall's:
        // a process that is not run for seconds moves the wall clock for nothing.
        let began = crate::testkit::mutate::thread_cpu_time();
        let found = live_in(Product::Claude, &homes, &root, since, &[]);
        let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(began);
        assert_eq!(found.map(|past| past.id).as_deref(), Some("going"));
        assert!(took < Duration::from_millis(300), "{took:?} of CPU time: the files of earlier days were read for it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_listing_reaches_the_newest_files_written_since_and_no_more_than_it_is_told_to() {
        let dir = folder("reach");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        // Sixty sessions of each kind of file, written 10, 20 ... 600 seconds ago; the rollouts are named the other way about (the
        // oldest written is the newest named), as a session that is going on after a long time is.
        for n in 1..=60u64 {
            claude_file(&homes, &root, &format!("c{n}"), cwd, "asked", n * 10, now);
            omp_file(&homes, &root, &format!("o{n}"), cwd, "asked", n * 10, now);
            let rollout = [
                format!(r#"{{"type":"session_meta","payload":{{"id":"x{n}","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd)),
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"asked"}}"#.to_string(),
            ];
            write(&homes.codex.join(format!("sessions/2026/10/12/rollout-2026-10-12T10-{n:02}-00-x{n}.jsonl")), &rollout, n * 10, now);
        }
        let roots = roots_of(&root);
        let ids = |found: Vec<Past>| found.into_iter().map(|past| past.id).collect::<HashSet<String>>();
        let named = |prefix: &str, last: u64| (1..=last).map(|n| format!("{prefix}{n}")).collect::<HashSet<String>>();
        // The first thirty were written since 305 seconds ago, and of them the newest twenty are looked into.
        let reach = Reach { files: LIVE_FILES, since: Some(now - Duration::from_secs(305)), only: None };
        assert_eq!(LIVE_FILES, 20);
        assert_eq!(ids(claude_sessions(&roots, &homes.claude, true, reach)), named("c", 20));
        assert_eq!(ids(omp_sessions(Product::Omp, &roots, &homes.omp, now, true, reach)), named("o", 20));
        assert_eq!(ids(codex_sessions(&roots, &homes.codex, now, true, reach)), named("x", 20));
        // Ones that were written since and are fewer than that are all there, and a time before them all keeps none out.
        let reach = Reach { files: LIVE_FILES, since: Some(now - Duration::from_secs(95)), only: None };
        assert_eq!(ids(claude_sessions(&roots, &homes.claude, true, reach)), named("c", 9));
        assert_eq!(ids(codex_sessions(&roots, &homes.codex, now, true, reach)), named("x", 9));
        // The lists of earlier sessions reach as far as they did: every file.
        assert_eq!(ids(claude_sessions(&roots, &homes.claude, true, Reach::ALL)), named("c", 60));
        assert_eq!(ids(omp_sessions(Product::Omp, &roots, &homes.omp, now, true, Reach::ALL)), named("o", 60));
        assert_eq!(ids(codex_sessions(&roots, &homes.codex, now, true, Reach::ALL)), named("x", 60));
        // And the one that an agent is in is the newest of them, whatever the number of files.
        let found = live_in(Product::Codex, &homes, &root, now - Duration::from_secs(600), &[]).expect("a session");
        assert_eq!(found.id, "x1");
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
            format!(r#"{{"pid": {}, "sessionId": "going", "cwd": "{cwd}"}}"#, std::process::id(), cwd = json_in(cwd)),
        )
        .unwrap();
        // Codex and omp: written to a moment ago.
        let rollout = [
            format!(r#"{{"type":"session_meta","payload":{{"id":"cx-1","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd)),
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
    fn what_cursor_and_opencode_listed_with_a_title_has_content_and_the_agents_whose_files_are_read_are_looked_into_as_before() {
        let dir = folder("listed");
        let (now, root, data) = (SystemTime::now(), dir.join("proj"), dir.join("data"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        let said = |id: &str, title: Option<&str>| crate::asked::Said {
            agent: String::new(),
            id: id.into(),
            cwd: cwd.into(),
            title: title.map(str::to_string),
            at: Some(500),
        };
        let keep = |agent: &str, sessions: Vec<crate::asked::Said>| {
            crate::asked::save(&data, &crate::asked::Cache { agent: agent.into(), root: cwd.into(), machine: None, when: 1_000, sessions }).unwrap();
        };
        keep("Cursor Agent", vec![said("c-titled", Some("Fix the parser")), said("c-untitled", None)]);
        keep("OpenCode", vec![said("o-titled", Some("Add a flag")), said("o-untitled", None)]);
        // What Claude Code listed is not what is believed of it: its files are.
        keep("Claude Code", vec![said("listed-only", Some("Said to be there"))]);
        claude_file(&homes, &root, "in-a-file", cwd, "something was asked", 3600, now);
        let has = |product, who: &str, id: &str| has_content_of(product, who, Some(&homes), &data, &root, id);
        assert!(has(Product::Cursor, "Cursor Agent", "c-titled"), "listed with a title");
        assert!(!has(Product::Cursor, "Cursor Agent", "c-untitled"), "listed without one");
        assert!(!has(Product::Cursor, "Cursor Agent", "not-listed"), "not listed: as before");
        assert!(has(Product::OpenCode, "OpenCode", "o-titled"));
        assert!(!has(Product::OpenCode, "OpenCode", "o-untitled") && !has(Product::OpenCode, "OpenCode", "c-titled"));
        assert!(!has(Product::Cursor, "OpenCode", "c-titled"), "the answer of the agent that was asked, and no other's");
        // A product that reads files: its file says, and a list in the store does not.
        assert!(has(Product::Claude, "Claude Code", "in-a-file"));
        assert!(!has(Product::Claude, "Claude Code", "listed-only"));
        assert!(!has_content_of(Product::Claude, "Claude Code", None, &data, &root, "in-a-file"), "no home to look in, no answer");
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
        let header = format!(r#"{{"type":"summary","cwd":"{cwd}"}}"#, cwd = json_in(cwd));
        write(&homes.claude.join("projects").join(claude_folder(&root)).join("empty.jsonl"), &[header], 3600, now);
        omp_file(&homes, &root, "omp-full", cwd, "asked", 3600, now);
        assert!(has_content(Product::Claude, &homes, &root, "full"));
        assert!(!has_content(Product::Claude, &homes, &root, "empty"));
        assert!(!has_content(Product::Claude, &homes, &root, "never-was"));
        // Mended to the new fact (fix174): a session is looked up by its id, which is the same session wherever its agent filed it, so a
        // Thread of another folder that knows the id finds it too. What the lists of a folder hold is a thing of its own, and unchanged.
        assert!(has_content(Product::Claude, &homes, &dir.join("elsewhere"), "full"));
        assert!(has_content(Product::Omp, &homes, &root, "omp-full"));
        // An agent that is told by nothing here has nothing in it.
        assert!(!has_content(Product::Codex, &homes, &root, "full"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_is_looked_up_by_its_id_and_found_as_the_oldest_of_nine_hundred_files_and_with_its_first_words_far_in() {
        let dir = folder("one");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        let rollout = |id: &str| {
            [
                format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd)),
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"asked"}}"#.to_string(),
            ]
        };
        // Nine hundred sessions of each kind that are newer than the one that is wanted, which is the oldest of its folder (the
        // newest rollout is the one whose name has the latest time): a list stops at the newest 800 files and never gets to it.
        for n in 1..=900u64 {
            claude_file(&homes, &root, &format!("c{n}"), cwd, "asked", n * 10, now);
            omp_file(&homes, &root, &format!("o{n}"), cwd, "asked", n * 10, now);
            let later = 900 - n;
            let name = format!("sessions/2026/10/12/rollout-2026-10-12T10-{:02}-{:02}-x{n}.jsonl", later / 60, later % 60);
            write(&homes.codex.join(name), &rollout(&format!("x{n}")), n * 10, now);
        }
        claude_file(&homes, &root, "c0", cwd, "the oldest", 400_000, now);
        omp_file(&homes, &root, "o0", cwd, "the oldest", 400_000, now);
        write(&homes.codex.join("sessions/2026/09/01/rollout-2026-09-01T10-00-00-x0.jsonl"), &rollout("x0"), 400_000, now);
        let roots = roots_of(&root);
        let listed_ids = |product| listed(product, &homes, &roots, Reach::ALL).into_iter().map(|past| past.id).collect::<HashSet<String>>();
        for (product, oldest, newest, part) in [(Product::Claude, "c0", "c1", "1"), (Product::Omp, "o0", "o1", "1"), (Product::Codex, "x0", "x1", "1")] {
            let list = listed_ids(product);
            assert_eq!(list.len(), MOST_FILES, "{product:?}: a list reaches this many files");
            assert!(!list.contains(oldest) && list.contains(newest), "{product:?}: the oldest is beyond the reach of a list");
            assert!(has_content(product, &homes, &root, oldest), "{product:?}: and it is found by its id");
            assert!(has_content(product, &homes, &root, newest), "{product:?}");
            assert!(!has_content(product, &homes, &root, part), "{product:?}: an id is the whole end of a name, and not the end of another id");
            assert!(!has_content(product, &homes, &root, &format!("{oldest}x")), "{product:?}: and none is made up of a name that is there");
            // Mended to the new fact (fix174): by its id a session is found from any folder, the lists of a folder being the ones that keep to it.
            assert!(has_content(product, &homes, &dir.join("elsewhere"), oldest), "{product:?}: an id is the same session wherever it is filed");
        }
        // A session whose first message holds a file that was pasted whole: its first words are further in than the part of a file
        // that a list reads (and it is not listed), and asked for by its id it is looked into as far as that goes.
        claude_file(&homes, &root, "pasted", cwd, &"x".repeat(500 << 10), 5, now);
        assert!(!listed_ids(Product::Claude).contains("pasted"));
        assert!(has_content(Product::Claude, &homes, &root, "pasted"));
        // Nothing was asked in it, however far its file goes: a header and a very long line that says nothing.
        let long = format!(r#"{{"type":"summary","cwd":"{cwd}","pad":"{}"}}"#, "y".repeat(500 << 10), cwd = json_in(cwd));
        write(&homes.claude.join("projects").join(claude_folder(&root)).join("nothing.jsonl"), &[long], 5, now);
        assert!(!has_content(Product::Claude, &homes, &root, "nothing"));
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
            archived: false,
            named: false,
        };
        // Known, and written: the files are not looked into for another.
        let asked = std::cell::Cell::new(false);
        let back = back_to(Some("known-1"), |_| true, || {
            asked.set(true);
            Some(past("other"))
        });
        assert_eq!((back.clone(), back.session(), asked.get()), (Back::Known("known-1".into()), Some("known-1"), false));
        // Not known: the files say.
        let back = back_to(None, |_| unreachable!("there is no id to ask of"), || Some(past("found-1")));
        assert_eq!((back.clone(), back.session()), (Back::Found("found-1".into()), Some("found-1")));
        // Neither: a new conversation, with no session to be gone back to by.
        let back = back_to(None, |_| unreachable!("there is no id to ask of"), || None);
        assert_eq!((back.clone(), back.session()), (Back::New, None));
    }

    #[test]
    fn a_session_that_is_known_and_was_never_written_is_not_gone_back_to_and_no_other_is_taken_for_it() {
        let past = Past {
            product: Product::Omp,
            id: "somebody-elses".to_string(),
            title: "t".into(),
            cwd: PathBuf::from("/w"),
            at: SystemTime::now(),
            file: None,
            archived: false,
            named: false,
        };
        let (asked_of, looked) = (std::cell::RefCell::new(Vec::new()), std::cell::Cell::new(false));
        let back = back_to(
            Some("never-written"),
            |id| {
                asked_of.borrow_mut().push(id.to_string());
                false
            },
            || {
                looked.set(true);
                Some(past.clone())
            },
        );
        // A new conversation, though a newer session of the folder is there: it may be the person's own, in another tab.
        assert_eq!((back.clone(), back.session()), (Back::New, None));
        assert_eq!((asked_of.into_inner(), looked.get()), (vec!["never-written".to_string()], false));
    }

    /// A session of Claude Code in `root` as the agent writes it when the person has asked something, made now and last written `ahead` seconds from now. The time of the last
    /// write is never set to one before the file was made, which on macOS would move the time that the file was made back to it: `write` and `claude_file` do, and the tests
    /// of when a file was made (`Since::made`) are not theirs.
    fn made_now(homes: &Homes, root: &Path, id: &str, asked: &str, ahead: u64) {
        let line = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"{asked}"}}}}"#, cwd = json_in(root.to_str().unwrap()));
        let path = homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, line + "\n").unwrap();
        File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(ahead)).unwrap();
    }

    /// What a switch asks of the files for a screen that nobody told the session of: Claude Code's sessions of `root` that were not said (`said_ids`) and were made as
    /// `since` says. The way the window asks (`Workspace::back_of`), without its panes.
    fn guess(homes: &Homes, root: &Path, since: impl Into<Since>) -> Back {
        back_to(None, |_| unreachable!("there is no id to ask of"), || live_in(Product::Claude, homes, root, since, &said_ids()))
    }

    #[test]
    fn the_guess_of_a_screens_session_leaves_out_every_session_that_a_thread_was_in_a_side_and_a_fork_and_the_tabs_earlier_one_among_them() {
        // A Thread was asked on the side and was switched to the agent's screen, and the guess took the newest file of the folder, which is the
        // side's fork, for the screen's own; the same with the Thread's own earlier session, which the agent filed a moment late.
        let dir = folder("guess-said");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        let _homes = homes_for_test(homes_in(&dir));
        let since = Since::from(now - Duration::from_secs(300));
        claude_file(&homes, &root, "tab-earlier", cwd, "asked in the Thread before the screen", 40, now);
        claude_file(&homes, &root, "tab-earlier-fork", cwd, "asked on the side", 10, now);
        // Nobody said either: the newest is guessed, which is the side's.
        assert_eq!(guess(&homes, &root, since), Back::Found("tab-earlier-fork".into()));
        // The side's Thread said the fork's id, as every Thread says the one it is in: the Thread's own earlier session is what is left, and it was said too.
        said("tab-earlier-fork");
        assert_eq!(guess(&homes, &root, since), Back::Found("tab-earlier".into()));
        said("tab-earlier");
        assert_eq!(guess(&homes, &root, since), Back::New);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_guess_of_a_screens_session_leaves_out_a_file_that_was_made_before_the_program_began_though_it_was_written_to_since() {
        // Another conversation of the same agent in the same folder, written to while the screen was open, is the newest and is none of the screen's.
        let dir = folder("guess-made");
        let root = dir.join("proj");
        std::fs::create_dir_all(&root).unwrap();
        let homes = homes_in(&dir);
        let _homes = homes_for_test(homes_in(&dir));
        // The newest written, and made first.
        made_now(&homes, &root, "another-tab", "asked in another tab", 600);
        let file = homes.claude.join("projects").join(claude_folder(&root)).join("another-tab.jsonl");
        // A file system that does not say when a file was made has nothing to leave a file out by.
        let Ok(made) = std::fs::metadata(&file).and_then(|meta| meta.created()) else { return };
        let began = made + Duration::from_millis(20);
        std::thread::sleep(Duration::from_millis(40));
        // The screen's own: made after the program began, and written to longer ago than the other.
        made_now(&homes, &root, "this-screen", "asked on this screen", 0);
        let written = SystemTime::now() - Duration::from_secs(300);
        assert_eq!(guess(&homes, &root, Since { written, made: Some(began) }), Back::Found("this-screen".into()));
        // Told only when they were written to, the other is the newest: the first line is the one that leaves it out.
        assert_eq!(guess(&homes, &root, written), Back::Found("another-tab".into()));
        // Nothing was made since the program began: none, and not the one before.
        assert_eq!(guess(&homes, &root, Since { written, made: Some(SystemTime::now() + Duration::from_secs(60)) }), Back::New);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_screen_the_person_spoke_in_still_comes_back_to_the_file_the_agent_made_for_it_among_sessions_that_were_said() {
        // The guess is narrow and not blind: the agent made a file when the person spoke on the screen, after the program began, and the window was told no session of it
        // (its hooks are off or late); the Thread's own earlier session, which was said, stands in the same folder and is newer written.
        let dir = folder("guess-own");
        let root = dir.join("proj");
        std::fs::create_dir_all(&root).unwrap();
        let homes = homes_in(&dir);
        let _homes = homes_for_test(homes_in(&dir));
        made_now(&homes, &root, "tab-earlier", "asked in the Thread", 600);
        said("tab-earlier");
        let began = SystemTime::now();
        std::thread::sleep(Duration::from_millis(20));
        made_now(&homes, &root, "the-screens-own", "asked on the screen", 0);
        let since = Since { written: began - Duration::from_secs(300), made: Some(began - MADE_SLACK) };
        assert_eq!(guess(&homes, &root, since), Back::Found("the-screens-own".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_pane_was_told_of_is_remembered_once_and_not_for_ever_and_a_test_starts_with_none() {
        let dir = folder("said-list");
        let homes = homes_for_test(homes_in(&dir));
        assert!(said_ids().is_empty(), "a test that names its homes starts with no session said");
        said("a");
        said("a");
        said("");
        assert_eq!(said_ids(), ["a"], "an id is kept once, and no id at all is none");
        for n in 0..MOST_SAID + 5 {
            said(&format!("s{n}"));
        }
        let ids = said_ids();
        assert_eq!((ids.len(), ids.contains(&"a".to_string()), ids.last().map(String::as_str)), (MOST_SAID, false, Some("s1028")), "the oldest are forgotten first");
        drop(homes);
        assert!(said_ids().is_empty(), "and none is left behind for the next test of this thread");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A session of each of the four agents whose files are read, written as that agent writes one (with `asked` in it), or as only a header.
    fn seed(homes: &Homes, root: &Path, product: Product, id: &str, asked: bool, now: SystemTime) {
        let cwd = root.to_str().unwrap();
        match (product, asked) {
            (Product::Claude, true) => claude_file(homes, root, id, cwd, "something was asked", 3600, now),
            (Product::Claude, false) => {
                let header = format!(r#"{{"type":"summary","cwd":"{cwd}"}}"#, cwd = json_in(cwd));
                write(&homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl")), &[header], 3600, now);
            }
            (Product::Codex, asked) => {
                let mut lines = vec![format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd))];
                if asked {
                    lines.push(r#"{"type":"event_msg","payload":{"type":"user_message","message":"something was asked"}}"#.to_string());
                }
                write(&homes.codex.join(format!("sessions/2026/10/12/rollout-2026-10-12T10-00-00-{id}.jsonl")), &lines, 3600, now);
            }
            (Product::Omp, true) => omp_file(homes, root, id, cwd, "something was asked", 3600, now),
            (Product::Pi, true) => {
                let lines = [
                    format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#, cwd = json_in(cwd)),
                    r#"{"type":"message","id":"m1","message":{"role":"user","content":[{"type":"text","text":"something was asked"}]}}"#.to_string(),
                ];
                write(&homes.pi.join("sessions").join(omp_folder(root)).join(format!("2026-10-12T10-00-00-000Z_{id}.jsonl")), &lines, 3600, now);
            }
            (Product::Omp | Product::Pi, false) => {
                let home = if product == Product::Omp { &homes.omp } else { &homes.pi };
                let header = format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#, cwd = json_in(cwd));
                write(&home.join("sessions").join(omp_folder(root)).join(format!("2026-10-12T10-00-00-000Z_{id}.jsonl")), &[header], 3600, now);
            }
            (other, _) => panic!("{other:?} keeps no files"),
        }
    }

    #[test]
    fn the_four_agents_that_keep_files_have_written_a_session_when_something_was_asked_in_it() {
        let dir = folder("written");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let homes = homes_in(&dir);
        for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
            let name = product.key();
            seed(&homes, &root, product, &format!("{name}-said"), true, now);
            seed(&homes, &root, product, &format!("{name}-header"), false, now);
            let written = |id: &str, homes: Option<&Homes>, cwd: &Path| written_of(product, homes, cwd, id);
            assert!(written(&format!("{name}-said"), Some(&homes), &root), "{product:?}: one message was exchanged");
            assert!(!written(&format!("{name}-header"), Some(&homes), &root), "{product:?}: begun, and nothing asked");
            assert!(!written(&format!("{name}-new"), Some(&homes), &root), "{product:?}: no message was sent, and there is no file");
            // Mended to the new fact (fix174): the session that a Thread knows by its id was written wherever its agent filed it.
            assert!(written(&format!("{name}-said"), Some(&homes), &dir.join("elsewhere")), "{product:?}: a session of another folder, found by its id");
            // The decision, as the window takes it, for the three cases of an agent.
            let said = format!("{name}-said");
            let back = |id: &str| back_to(Some(id), |id| written(id, Some(&homes), &root), || None);
            assert_eq!(back(&said), Back::Known(said.clone()), "{product:?}");
            assert_eq!(back(&format!("{name}-new")), Back::New, "{product:?}");
            assert_eq!(back(&format!("{name}-header")), Back::New, "{product:?}");
            // Where the files cannot say there is no news in their saying nothing: the pane goes back as it did.
            assert!(written(&format!("{name}-new"), None, &root), "{product:?}: no home to look in");
        }
        // pi, and omp's own, in one folder that both are told: whose is which cannot be said.
        let same = Homes { pi: homes.omp.clone(), ..homes.clone() };
        assert!(written_of(Product::Pi, Some(&same), &root, "pi-new"), "pi in omp's folder");
        assert!(!written_of(Product::Omp, Some(&same), &root, "omp-new"), "omp in its own folder is looked into as before");
        // Cursor Agent and OpenCode say what they have when asked, and what they have is not read from files here.
        for product in [Product::Cursor, Product::OpenCode, Product::Gemini, Product::Dsh] {
            assert!(written_of(product, Some(&homes), &root, "never-written"), "{product:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_test_that_names_no_home_has_no_look_at_the_files_of_the_person_who_runs_it() {
        // The window's question, with no home given: as it was before, true for any id.
        assert!(written_here(Product::Omp, Path::new("/tmp"), "never-written-anywhere"));
        let dir = folder("test-homes");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let homes = homes_in(&dir);
        seed(&homes, &root, Product::Omp, "said-in-omp", true, now);
        {
            let _homes = homes_for_test(homes);
            assert!(written_here(Product::Omp, &root, "said-in-omp"));
            assert!(!written_here(Product::Omp, &root, "never-written-anywhere"));
        }
        assert!(written_here(Product::Omp, &root, "never-written-anywhere"), "the guard gave the homes back");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_codex_and_omp_wrote_is_theirs_by_the_folder_and_the_time() {
        let dir = folder("others");
        let (now, root) = (SystemTime::now(), dir.join("proj"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        let rollout = |id: &str, cwd: &str| {
            [
                format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd)),
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"asked"}}"#.to_string(),
            ]
        };
        write(&homes.codex.join("sessions/2026/10/11/rollout-2026-10-11T10-00-00-before.jsonl"), &rollout("before", cwd), 90_000, now);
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

    #[test]
    fn choose_live_table_covers_empty_older_newer_multiple_held_subfolder_and_timeless_entries() {
        let now = UNIX_EPOCH + Duration::from_secs(10_000);
        let since = now - Duration::from_secs(300);
        let root = PathBuf::from("/work/proj");
        let roots = vec![root.clone()];
        let mk = |id: &str, cwd: &str, at: SystemTime| Past {
            product: Product::Cursor,
            id: id.to_string(),
            title: id.to_string(),
            cwd: PathBuf::from(cwd),
            at,
            file: None,
            archived: false,
            named: false,
        };
        let older = now - Duration::from_secs(600);
        let newer_1 = now - Duration::from_secs(120);
        let newer_2 = now - Duration::from_secs(20);

        let cases = vec![
            ("none", Vec::new(), Vec::new(), None),
            ("one older", vec![mk("old", "/work/proj", older)], Vec::new(), None),
            ("one newer", vec![mk("new-1", "/work/proj", newer_1)], Vec::new(), Some("new-1")),
            (
                "two newer picks newest",
                vec![mk("new-1", "/work/proj", newer_1), mk("new-2", "/work/proj", newer_2)],
                Vec::new(),
                Some("new-2"),
            ),
            (
                "newest held picks next newest",
                vec![mk("new-1", "/work/proj", newer_1), mk("new-2", "/work/proj", newer_2)],
                vec!["new-2".to_string()],
                Some("new-1"),
            ),
            (
                "only newer held",
                vec![mk("new-1", "/work/proj", newer_1)],
                vec!["new-1".to_string()],
                None,
            ),
            (
                "other folder and subfolder ignored",
                vec![
                    mk("other", "/work/other", newer_2),
                    mk("sub", "/work/proj/sub", newer_2),
                ],
                Vec::new(),
                None,
            ),
            (
                "entry with no time is never chosen",
                vec![mk("timeless", "/work/proj", UNIX_EPOCH)],
                Vec::new(),
                None,
            ),
        ];

        for (label, candidates, held, expected) in cases {
            let got = choose_live(candidates, &roots, since, &held);
            assert_eq!(got.as_ref().map(|p| p.id.as_str()), expected, "{label}");
        }
    }

    #[test]
    fn cursor_and_opencode_vendor_asked_stores_return_live_session_in_cwd_since_began() {
        let dir = folder("asked-stores");
        let (now, root, data) = (SystemTime::now(), dir.join("proj"), dir.join("data"));
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let cwd = root.to_str().unwrap();
        let sub = root.join("sub");
        let sub_cwd = sub.to_str().unwrap();
        let now_secs = now.duration_since(UNIX_EPOCH).unwrap().as_secs();
        let since = now - Duration::from_secs(300);

        for (product, prefix) in [(Product::Cursor, "cur"), (Product::OpenCode, "oc")] {
            assert!(product.spec().asked_sessions.is_some(), "{product:?} must provide asked_sessions");
            let said = |id: &str, folder: &str, at: Option<u64>| crate::asked::Said {
                agent: String::new(),
                id: format!("{prefix}-{id}"),
                cwd: folder.to_string(),
                title: Some(format!("Title {id}")),
                at,
            };
            crate::asked::save(
                &data,
                &crate::asked::Cache {
                    agent: product.name().to_string(),
                    root: cwd.to_string(),
                    machine: None,
                    when: now_secs,
                    sessions: vec![
                        said("old", cwd, Some(now_secs - 600)),
                        said("first", cwd, Some(now_secs - 120)),
                        said("second", cwd, Some(now_secs - 20)),
                        said("sub", sub_cwd, Some(now_secs - 5)),
                        said("other", "/elsewhere/other", Some(now_secs - 5)),
                        said("bare", cwd, None),
                    ],
                },
            )
            .unwrap();

            // Picks newest in `root` written since `since`.
            let found = live_of(product, None, &data, &root, since, &[]).expect("live session");
            assert_eq!(found.id, format!("{prefix}-second"), "{product:?}");
            assert_eq!(found.cwd, root, "{product:?}");

            // When the newest is held by another pane, picks the next newest in `root`.
            let held = [format!("{prefix}-second")];
            let found = live_of(product, None, &data, &root, since, &held).expect("fallback live session");
            assert_eq!(found.id, format!("{prefix}-first"), "{product:?}");

            // When all newer sessions in `root` are held, returns None (ignores `sub`, `other`, `old`, and `bare`).
            let held_both = [format!("{prefix}-second"), format!("{prefix}-first")];
            assert_eq!(live_of(product, None, &data, &root, since, &held_both), None, "{product:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn back_table_covers_all_six_products_for_known_found_and_new() {
        let dir = folder("back-all-six");
        let (now, root, data) = (SystemTime::now(), dir.join("proj"), dir.join("data"));
        std::fs::create_dir_all(&root).unwrap();
        let (homes, cwd) = (homes_in(&dir), root.to_str().unwrap());
        let now_secs = now.duration_since(UNIX_EPOCH).unwrap().as_secs();
        let since = now - Duration::from_secs(300);

        // Seed all 6 products: 4 file-backed (`Claude`, `Codex`, `Omp`, `Pi`) and 2 `asked`-backed (`Cursor`, `OpenCode`).
        claude_file(&homes, &root, "claude-live", cwd, "claude prompt", 20, now);
        let rollout = [
            format!(r#"{{"type":"session_meta","payload":{{"id":"codex-live","cwd":"{cwd}"}}}}"#, cwd = json_in(cwd)),
            r#"{"type":"event_msg","payload":{"type":"user_message","message":"codex prompt"}}"#.to_string(),
        ];
        write(
            &homes.codex.join("sessions/2026/10/12/rollout-2026-10-12T10-00-00-codex-live.jsonl"),
            &rollout,
            20,
            now,
        );
        omp_file(&homes, &root, "omp-live", cwd, "omp prompt", 20, now);
        let pi_lines = [
            format!(r#"{{"type":"session","version":3,"id":"pi-live","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#, cwd = json_in(cwd)),
            r#"{"type":"message","id":"m1","message":{"role":"user","content":[{"type":"text","text":"pi prompt"}]}}"#.to_string(),
        ];
        write(
            &homes.pi.join("sessions").join(omp_folder(&root)).join("2026-10-12T10-00-00-000Z_pi-live.jsonl"),
            &pi_lines,
            20,
            now,
        );
        for (product, id) in [(Product::Cursor, "cursor-live"), (Product::OpenCode, "opencode-live")] {
            crate::asked::save(
                &data,
                &crate::asked::Cache {
                    agent: product.name().to_string(),
                    root: cwd.to_string(),
                    machine: None,
                    when: now_secs,
                    sessions: vec![crate::asked::Said {
                        agent: String::new(),
                        id: id.to_string(),
                        cwd: cwd.to_string(),
                        title: Some("Asked prompt".to_string()),
                        at: Some(now_secs - 20),
                    }],
                },
            )
            .unwrap();
        }

        let products = [
            (Product::Claude, "claude-live"),
            (Product::Codex, "codex-live"),
            (Product::Omp, "omp-live"),
            (Product::Pi, "pi-live"),
            (Product::Cursor, "cursor-live"),
            (Product::OpenCode, "opencode-live"),
        ];

        let empty_dir = dir.join("empty-data");
        let empty_homes = homes_in(&dir.join("empty-homes"));
        for (product, expected_id) in products {
            // 1. Known: returns Back::Known without needing the store.
            let known = back_to(Some("already-known"), |_| true, || {
                live_of(product, Some(&homes), &data, &root, since, &[])
            });
            assert_eq!(known, Back::Known("already-known".to_string()), "{product:?} known");

            // 2. Found: returns Back::Found(expected_id) when the store has a newer session in `root`.
            let found = back_to(None, |_| true, || live_of(product, Some(&homes), &data, &root, since, &[]));
            assert_eq!(found, Back::Found(expected_id.to_string()), "{product:?} found");

            // 3. New: returns Back::New when the store has no newer session in `root`.
            let new = back_to(None, |_| true, || {
                live_of(product, Some(&empty_homes), &empty_dir, &root, since, &[])
            });
            assert_eq!(new, Back::New, "{product:?} new");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod real_place_tests;
