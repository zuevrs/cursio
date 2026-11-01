//! The checkpoints of a chat's turns (see `checkpoint`): the files of the project are kept as they stand before the agent is told of a
//! prompt, and again when the turn is over, so that what the agent did in the turn is told apart from what the person did, and can be
//! taken back. They are made only where the owner asked for them (`Options::checkpoints`), by the engine's own thread, and a slow
//! project never holds the agent up for more than a hook of an agent in a pane would.

use super::*;
use crate::checkpoint::{self, Limits};

/// How long the end of a turn is waited for. Nothing waits on it but the line under the turn, so a project that is slower than this
/// has its turn told as over and the line left out.
const END_WITHIN: Duration = Duration::from_secs(10);

/// What the engine remembers of the checkpoints: of the turn that goes on, and of the chat.
#[derive(Default)]
pub(super) struct Keeping {
    /// The start of the turn that goes on, when it was kept: the end is made only for a turn whose start was.
    open: Option<Open>,
    /// A turn whose way back was lost is said once as a row (red, it failed), and not at each turn; it is said again after a checkpoint was
    /// made, for then it is news. That undo is off is the quiet word of the footer, which is told when it changes (`set_quiet`).
    lost_said: bool,
}

struct Open {
    scope: String,
    root: PathBuf,
    limits: Limits,
    start: checkpoint::Checkpoint,
}

/// The scope that a chat keeps its checkpoints under: its session, which is what the agent knows it by and what it can be gone back to
/// by, so that a chat that goes back to a session goes on counting its turns where they were. Never the number of the pane: those
/// begin again with each server. An id that is not a plain word (or is too long to be one) is hashed, so that it still tells sessions
/// apart, and is always the same word for the same id.
pub(super) fn scope_of_session(session: &str) -> String {
    let plain = !session.is_empty() && session.len() <= 58 && session.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    if plain {
        format!("chat-{session}")
    } else {
        // FNV-1a: the same in every build, which `DefaultHasher` does not promise.
        let hash = session.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
        format!("chat-{hash:016x}")
    }
}

/// Runs what takes as long as the project is large on a thread of its own, and waits for it so long: none when it was not done by then
/// (it goes on, and what it comes to is let go of).
fn within<T: Send + 'static>(wait: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    heard.recv_timeout(wait).ok()
}

/// The start of a turn, as the engine's thread makes it. A project that said it was too big a moment ago (this Thread did, or another one) is
/// not walked again and `checkpoint` answers it with nothing; it is no less too big for that, and this Thread says so in its footer as the
/// first did, so that a Thread with no way back never has none in silence.
fn start_of(scope: &str, root: &Path, limits: &Limits) -> checkpoint::Result<Option<checkpoint::Checkpoint>> {
    #[cfg(test)]
    gate::pass(root);
    match checkpoint::on_turn_start_with(scope, root, limits)? {
        None => match checkpoint::why_off(root) {
            Some(what) => Err(checkpoint::Error::TooBig { what, files: 0, bytes: 0 }),
            None => Ok(None),
        },
        made => Ok(made),
    }
}

/// The end of a turn, as the engine's thread makes it: the files as they stand, and how many of them the turn changed. None when what was made
/// is not the end of the turn whose start was kept (the scope moved on under it) or when nothing was made.
fn end_of(scope: &str, root: &Path, limits: &Limits, start: &checkpoint::Checkpoint) -> checkpoint::Result<Option<(Option<u32>, usize)>> {
    #[cfg(test)]
    gate::pass(root);
    let end = checkpoint::on_turn_end_with(scope, root, limits)?;
    Ok(match end {
        Some(end) if end.turn == start.turn => Some((end.turn, checkpoint::turn_diff(root, &start.tree, &end.tree)?.len())),
        _ => None,
    })
}

fn start_within(
    wait: Duration,
    root: &Path,
    work: impl FnOnce() -> checkpoint::Result<Option<checkpoint::Checkpoint>> + Send + 'static,
) -> Option<checkpoint::Result<Option<checkpoint::Checkpoint>>> {
    start_within_thread(wait, root, work).0
}

fn start_within_thread(
    wait: Duration,
    root: &Path,
    work: impl FnOnce() -> checkpoint::Result<Option<checkpoint::Checkpoint>> + Send + 'static,
) -> (Option<checkpoint::Result<Option<checkpoint::Checkpoint>>>, std::thread::JoinHandle<()>) {
    let (done, heard) = mpsc::sync_channel(0);
    let root = root.to_path_buf();
    let handle = std::thread::spawn(move || {
        let made = work();
        if let Err(mpsc::SendError(Ok(Some(orphan)))) = done.send(made) {
            checkpoint::discard(&root, &orphan);
        }
    });
    (heard.recv_timeout(wait).ok(), handle)
}

impl Engine {
    /// A turn begins: the files are kept as they are before the agent hears the prompt, for what it does with them is what the
    /// checkpoint is to tell apart. It waits as a hook of an agent in a pane does and no longer; a snapshot that is slower is lost, and
    /// the turn goes on without one (and is not given an end).
    pub(super) fn keep_start(&mut self, out: &mut Vec<Out>) {
        self.keeping.open = None;
        let Some(ask) = self.opts.checkpoints else {
            return;
        };
        let (Some(limits), Some(session)) = (ask(&self.opts.cwd), self.session.clone()) else {
            return;
        };
        let (scope, root) = (scope_of_session(&session), self.opts.cwd.clone());
        let made = {
            let (scope, root, limits) = (scope.clone(), root.clone(), limits.clone());
            start_within(checkpoint::HOOK_WAIT, &self.opts.cwd, move || start_of(&scope, &root, &limits))
        };
        match made {
            Some(Ok(Some(start))) => {
                self.keep_works(out);
                self.keeping.open = Some(Open { scope, root, limits, start });
            }
            // One that is too slow is lost.
            Some(Ok(None)) | None => {}
            Some(Err(error)) => self.keep_failed(&error, false, out),
        }
    }

    /// The turn is over: the files are kept as they are, and a window is told how many of them the turn changed.
    pub(super) fn keep_end(&mut self, out: &mut Vec<Out>) {
        let Some(Open { scope, root, limits, start }) = self.keeping.open.take() else {
            return;
        };
        let made = {
            let (scope, root) = (scope.clone(), root.clone());
            within(END_WITHIN, move || end_of(&scope, &root, &limits, &start))
        };
        match made {
            Some(Ok(Some((Some(turn), files)))) => {
                let root = root.to_string_lossy().into_owned();
                self.keep_works(out);
                self.window(out, chat::Event::Checkpoint { turn, scope, root, files });
            }
            // The start of this turn was kept and its end could not be: that is the one case where something is lost, the way back.
            Some(Err(error)) => self.keep_failed(&error, true, out),
            _ => {}
        }
    }

    /// A checkpoint was made, so undo works here: the quiet word that said it did not is taken away, and a way back that is lost later
    /// is news again.
    fn keep_works(&mut self, out: &mut Vec<Out>) {
        self.keeping.lost_said = false;
        self.set_quiet(out, chat::QuietKey::Undo, None);
    }

    /// What went wrong with a checkpoint is no error of the turn: the footer says, quietly and once (`set_quiet` tells a window only what
    /// changed), that undo is off, why, and what to do (`undo_state`). Only a turn whose start was kept and whose end could not be has lost
    /// something, its way back (`lost`), and that is one red row besides, which says so and keeps the reason behind its `Details`.
    fn keep_failed(&mut self, error: &checkpoint::Error, lost: bool, out: &mut Vec<Out>) {
        let state = undo_state(error);
        if lost && !std::mem::replace(&mut self.keeping.lost_said, true) {
            let more = [state.reason.as_str(), state.details.as_str()].into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>();
            self.window(out, chat::Event::Note { text: format!("This turn cannot be undone\n{}", more.join("\n")), bad: true });
        }
        self.set_quiet(out, chat::QuietKey::Undo, Some(state));
    }
}

/// What the footer of a chat says when checkpoints cannot be made, as a table: the word, why in one sentence, what a person can do, and
/// what the program said in its own words. One row for each reason that `checkpoint::Error` has (a folder that is not a git repository is
/// no reason since the shadow store: Cursio keeps the files itself there). `word`, `reason` and `what_to_do` are plain words that a
/// person reads: no code, no path, no flag; a key that raises a limit is `details`, for the one who looks.
///
/// `NotARepo` carries its reason as words, which are told apart by what they say.
pub(super) fn undo_state(error: &checkpoint::Error) -> chat::Quiet {
    use checkpoint::Error;
    let (reason, what_to_do, details) = match error {
        Error::NoGit => (
            "Cursio keeps the files as they were before each turn with git, and git is not installed on this computer.".to_string(),
            "Install git, then open a new Thread.".to_string(),
            String::new(),
        ),
        Error::NotARepo(said) if said.contains("bare repository") => (
            "This folder is a bare git repository, which has no files to keep.".to_string(),
            "Open the Thread in a folder that has the files.".to_string(),
            String::new(),
        ),
        Error::NotARepo(said) if said.ends_with("is not a folder") => (
            "The folder of this Thread is not there any more.".to_string(),
            "Open the Thread in a folder that exists.".to_string(),
            said.clone(),
        ),
        Error::NotARepo(said) => (
            "Cursio could not open this folder to keep its files for undo.".to_string(),
            "Open the Thread in a folder with a git repository, or none.".to_string(),
            said.trim_end_matches('.').to_string(),
        ),
        // `what` is the limit that was passed, as `more than 50000 files` or `more than 2.0 GiB of files`: which of the two it is says which
        // key of the config file raises it.
        Error::TooBig { what, .. } => {
            let (key, much) = if what.ends_with(" of files") { ("checkpoints_max_mib", "much") } else { ("checkpoints_max_files", "many") };
            (
                format!("This folder has {what}, which is too {much} for undo to keep."),
                "Open the Thread in a smaller folder.".to_string(),
                format!("To keep more, raise {key} in the config file."),
            )
        }
        Error::BadName(name) => (
            "The name of this Thread cannot be used to keep its files.".to_string(),
            "Open a new Thread.".to_string(),
            format!("The name is {name}"),
        ),
        Error::Missing(what) => (
            "Cursio lost the place where it keeps the files for undo.".to_string(),
            "Open a new Thread.".to_string(),
            what.trim_end_matches('.').to_string(),
        ),
        Error::Git(said) => {
            let first = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it said nothing");
            (
                "Git could not save the files for undo.".to_string(),
                "Try again in the next turn. If it stays, check that git works in this folder.".to_string(),
                format!("git said: {}", crate::graphemes::head(first.trim_end_matches('.'), 160)),
            )
        }
    };
    chat::Quiet { word: "Undo off".to_string(), reason, what_to_do, details }
}

/// A snapshot that waits for a test to let it go (fix156): a test that needs a slow project holds the folder, runs the engine on a given
/// clock, and lets the snapshot go when the case is ready for it, so that no test sleeps to be slow. The place is `start_of` and `end_of`,
/// which are the thread's own work, so the engine and its clock are never in it. Where there is no gate for a folder it costs one look at a list.
#[cfg(test)]
pub(in crate::acp) mod gate {
    use std::ops::Deref;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    /// How long a test waits for the other side before it says it is stuck, which is a fault of the test and not a thing to wait out.
    const STUCK: Duration = Duration::from_secs(30);

    static GATES: Mutex<Vec<Arc<Gate>>> = Mutex::new(Vec::new());

    #[derive(Default)]
    struct State {
        open: bool,
        /// How many snapshots came to the gate.
        reached: usize,
    }

    pub(in crate::acp) struct Gate {
        root: PathBuf,
        state: Mutex<State>,
        changed: Condvar,
    }

    /// A gate that is held for a folder, and is taken away (and opened, so that no thread is left waiting) when it goes.
    pub(in crate::acp) struct Hold(Arc<Gate>);

    impl Deref for Hold {
        type Target = Gate;
        fn deref(&self) -> &Gate {
            &self.0
        }
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            GATES.lock().unwrap_or_else(PoisonError::into_inner).retain(|gate| !Arc::ptr_eq(gate, &self.0));
            self.0.release();
        }
    }

    /// Holds every snapshot of the folder `root` at the gate, until `release`.
    pub(in crate::acp) fn hold(root: &Path) -> Hold {
        let gate = Arc::new(Gate { root: root.to_path_buf(), state: Mutex::new(State::default()), changed: Condvar::new() });
        GATES.lock().unwrap_or_else(PoisonError::into_inner).push(Arc::clone(&gate));
        Hold(gate)
    }

    impl Gate {
        fn state(&self) -> MutexGuard<'_, State> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// Lets what waits at the gate go, and what comes after it.
        pub(in crate::acp) fn release(&self) {
            self.state().open = true;
            self.changed.notify_all();
        }

        /// Waits until `n` snapshots have come to the gate: the thread is up and is held, which is when a test may go on to its case.
        pub(in crate::acp) fn reached(&self, n: usize) {
            let state = self.state();
            let (state, _) = self.changed.wait_timeout_while(state, STUCK, |state| state.reached < n).unwrap_or_else(PoisonError::into_inner);
            assert!(state.reached >= n, "{n} snapshots were to come to the gate, {} came", state.reached);
        }
    }

    fn gate_of(root: &Path) -> Option<Arc<Gate>> {
        GATES.lock().unwrap_or_else(PoisonError::into_inner).iter().find(|gate| gate.root == root).cloned()
    }

    /// The snapshot of `root` comes here before it is made: it waits if the folder is held.
    pub(super) fn pass(root: &Path) {
        let Some(gate) = gate_of(root) else { return };
        let mut state = gate.state();
        state.reached += 1;
        gate.changed.notify_all();
        let (_state, _) = gate.changed.wait_timeout_while(state, STUCK, |state| !state.open).unwrap_or_else(PoisonError::into_inner);
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_keeps_its_checkpoints_under_its_session_and_a_session_that_is_not_a_plain_word_under_a_hash_of_it() {
        assert_eq!(scope_of_session("0198a7e0-1c4d-7000-8000-abcdef012345"), "chat-0198a7e0-1c4d-7000-8000-abcdef012345");
        assert_eq!(scope_of_session("ses_2f9d"), "chat-ses_2f9d");
        let odd = scope_of_session("a:b/c d");
        assert!(odd.starts_with("chat-") && odd.len() == 5 + 16, "{odd}");
        assert_eq!(odd, scope_of_session("a:b/c d"), "the same id is the same scope");
        assert_ne!(odd, scope_of_session("a:b/c e"));
        // A session that is too long to be a word of 64 letters is not cut (two would be one).
        let long = "x".repeat(80);
        let longer = format!("{long}y");
        assert!(scope_of_session(&long).len() <= 64 && scope_of_session(&longer).len() <= 64);
        assert_ne!(scope_of_session(&long), scope_of_session(&longer));
        // And what is made of any of them is a scope that `checkpoint` takes.
        for session in ["", "..", "-x", "a.lock", "é", &long] {
            let scope = scope_of_session(session);
            assert!(checkpoint::snapshot_with(Path::new("/nonexistent"), &scope, "x", &Limits::default()).is_err_and(|error| !matches!(error, checkpoint::Error::BadName(_))), "{session:?} -> {scope}");
        }
    }

    #[test]
    fn what_takes_longer_than_it_is_waited_for_is_let_go_of_and_what_does_not_is_had() {
        assert_eq!(within(Duration::from_secs(5), || 7), Some(7));
        let late = within(Duration::from_millis(50), || {
            std::thread::sleep(Duration::from_millis(400));
            7
        });
        assert_eq!(late, None);
    }

    #[test]
    fn a_late_start_checkpoint_does_not_leave_an_orphan_ref_behind() {
        let dir = std::env::temp_dir().join(format!("cursio-keep-late-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(git) = crate::disk::git() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let run = |args: &[&str]| {
            let mut cmd = std::process::Command::new(&git);
            cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir);
            assert!(crate::testkit::git::hermetic(&mut cmd).output().unwrap().status.success());
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "init"]);

        let scope = "chat-late";
        let root = dir.clone();
        let (go_tx, go_rx) = mpsc::channel();
        let (late, handle) = start_within_thread(Duration::from_millis(5), &dir, move || {
            let _ = go_rx.recv();
            checkpoint::on_turn_start(scope, &root)
        });
        assert!(late.is_none());
        let _ = go_tx.send(());
        handle.join().unwrap();
        assert!(checkpoint::list(&dir, scope).unwrap().is_empty(), "the late start checkpoint ref was cleaned up");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_snapshot_of_a_held_folder_waits_at_the_gate_until_the_test_lets_it_go_and_one_of_another_folder_does_not() {
        let dir = std::env::temp_dir().join(format!("cursio-keep-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(git) = crate::disk::git() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let run = |args: &[&str]| {
            let mut cmd = std::process::Command::new(&git);
            cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"]).args(args).current_dir(&dir);
            assert!(crate::testkit::git::hermetic(&mut cmd).output().unwrap().status.success());
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "init"]);
        let hold = gate::hold(&dir);
        let root = dir.clone();
        let held = std::thread::spawn(move || start_of("chat-gate", &root, &Limits::default()));
        hold.reached(1);
        assert!(!held.is_finished(), "it waits at the gate: it cannot be done before the test lets it go");
        // Another folder is not held by it.
        assert!(matches!(start_of("chat-gate", Path::new("/nonexistent/other"), &Limits::default()), Err(_) | Ok(None)));
        hold.release();
        assert!(held.join().unwrap().unwrap().is_some(), "and what it makes after the gate is a checkpoint, as ever");
        drop(hold);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_that_said_it_was_too_big_is_too_big_for_the_next_thread_too_and_not_in_silence() {
        let dir = std::env::temp_dir().join(format!("cursio-keep-toobig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let Some(git) = crate::disk::git() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let run = |args: &[&str]| {
            let mut cmd = std::process::Command::new(&git);
            cmd.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"]).args(args).current_dir(&dir);
            assert!(crate::testkit::git::hermetic(&mut cmd).output().unwrap().status.success());
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "init"]);
        let small = Limits { max_files: 0, ..Limits::default() };
        // The first thread meets the refusal; `checkpoint` then answers the next with nothing, for it is not walked again, and the second thread
        // is told the same reason all the same.
        let first = start_of("chat-one", &dir, &small);
        let second = start_of("chat-two", &dir, &small);
        let _ = std::fs::remove_dir_all(&dir);
        match (first, second) {
            (Err(checkpoint::Error::TooBig { what: one, .. }), Err(checkpoint::Error::TooBig { what: two, .. })) => assert_eq!(one, two),
            other => panic!("both are told that the folder is too big: {other:?}"),
        }
    }

    /// Every reason that `checkpoint` has that makes undo unavailable, as the project says it: eight, since a folder that is not a git
    /// repository is no reason any more (the shadow store keeps its copies).
    fn reasons() -> Vec<checkpoint::Error> {
        use checkpoint::Error;
        vec![
            Error::NoGit,
            Error::NotARepo("a bare repository has no files to keep a checkpoint of".into()),
            Error::NotARepo("/work/gone is not a folder".into()),
            Error::TooBig { what: "more than 50000 files".into(), files: 60_000, bytes: 0 },
            Error::TooBig { what: "more than 2.0 GiB of files".into(), files: 900, bytes: 3 << 30 },
            Error::BadName("a b".into()),
            Error::Missing("no such checkpoint".into()),
            Error::Git("fatal: unable to read tree\nsecond line".into()),
        ]
    }

    /// What every word of the footer is, whatever it says: at most two words, a reason and a thing to do in one plain sentence each (no
    /// code, no path), a reason that is one line, and details of one line.
    fn is_plain_and_short(which: &str, state: &chat::Quiet) {
        assert!(state.word.split_whitespace().count() <= 2, "{which}: a word of at most two words: {}", state.word);
        for (part, text) in [("word", &state.word), ("reason", &state.reason), ("what to do", &state.what_to_do)] {
            assert!(!text.contains('`'), "{which}: no backtick in the {part}: {text}");
            assert!(!text.contains('\n') && !text.is_empty(), "{which}: the {part} is one line: {text}");
            assert!(!text.contains("/work/gone"), "{which}: no path in the {part}: {text}");
        }
        assert!(state.reason.ends_with('.') && state.what_to_do.ends_with('.'), "{which}: sentences: {state:?}");
        assert!(state.reason.chars().count() <= 110, "{which}: a reason of one line: {}", state.reason);
        assert!(!state.details.contains('\n'), "{which}: the details are one line: {}", state.details);
    }

    #[test]
    fn each_reason_that_makes_undo_unavailable_has_one_short_word_and_a_reason_with_no_backtick() {
        let all = reasons();
        assert_eq!(all.len(), 8, "the table has eight reasons");
        for error in &all {
            let state = undo_state(error);
            assert_eq!(state.word, "Undo off", "{error:?}");
            is_plain_and_short(&format!("{error:?}"), &state);
            assert!(!state.reason.contains("not a git repository"), "a plain folder is no reason now: {}", state.reason);
        }
    }

    #[test]
    fn the_word_of_an_agent_that_takes_no_tools_is_as_short_and_plain_as_the_words_of_undo() {
        let state = super::super::session::tools_state("Fake Agent 1.2");
        assert_eq!(state.word, "No tools");
        is_plain_and_short("no tools", &state);
        assert!(state.reason.starts_with("Fake Agent 1.2 does not take tools"), "{}", state.reason);
        assert!(state.details.is_empty(), "there is nothing more to say of it");
    }

    #[test]
    fn the_table_says_each_reason_in_its_own_words_and_the_program_s_words_only_as_details() {
        let all: Vec<_> = reasons().iter().map(undo_state).collect();
        let words = |ix: usize| (all[ix].reason.as_str(), all[ix].what_to_do.as_str(), all[ix].details.as_str());
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(
            words(0),
            ("Cursio keeps the files as they were before each turn with git, and git is not installed on this computer.", "Install git, then open a new Thread.", "")
        );
        assert_eq!(
            words(1),
            ("This folder is a bare git repository, which has no files to keep.", "Open the Thread in a folder that has the files.", "")
        );
        assert_eq!(
            words(2),
            ("The folder of this Thread is not there any more.", "Open the Thread in a folder that exists.", "/work/gone is not a folder")
        );
        assert_eq!(
            words(3),
            (
                "This folder has more than 50000 files, which is too many for undo to keep.",
                "Open the Thread in a smaller folder.",
                "To keep more, raise checkpoints_max_files in the config file."
            )
        );
        assert_eq!(
            words(4),
            (
                "This folder has more than 2.0 GiB of files, which is too much for undo to keep.",
                "Open the Thread in a smaller folder.",
                "To keep more, raise checkpoints_max_mib in the config file."
            )
        );
        assert_eq!(words(5), ("The name of this Thread cannot be used to keep its files.", "Open a new Thread.", "The name is a b"));
        assert_eq!(words(6), ("Cursio lost the place where it keeps the files for undo.", "Open a new Thread.", "no such checkpoint"));
        assert_eq!(
            words(7),
            (
                "Git could not save the files for undo.",
                "Try again in the next turn. If it stays, check that git works in this folder.",
                "git said: fatal: unable to read tree"
            )
        );
        // What git says goes in the details and is cut: a long line does not make a long card.
        let long = undo_state(&checkpoint::Error::Git(format!("fatal: {}", "x".repeat(400))));
        assert!(long.details.chars().count() <= "git said: ".len() + 160, "{}", long.details.len());
    }
}
