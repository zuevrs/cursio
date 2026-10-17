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
    /// A chat says that checkpoints are off here once, and not at each turn.
    said_off: bool,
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
        let (Some(limits), Some(session)) = (ask(), self.session.clone()) else {
            return;
        };
        let (scope, root) = (scope_of_session(&session), self.opts.cwd.clone());
        let made = {
            let (scope, root, limits) = (scope.clone(), root.clone(), limits.clone());
            start_within(checkpoint::HOOK_WAIT, &self.opts.cwd, move || checkpoint::on_turn_start_with(&scope, &root, &limits))
        };
        match made {
            Some(Ok(Some(start))) => self.keeping.open = Some(Open { scope, root, limits, start }),
            // A project that said it was too big a moment ago is not looked at again, and says nothing more; one that is too slow is lost.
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
            within(END_WITHIN, move || {
                let end = checkpoint::on_turn_end_with(&scope, &root, &limits)?;
                let counted = match end {
                    Some(end) if end.turn == start.turn => Some((end.turn, checkpoint::turn_diff(&root, &start.tree, &end.tree)?.len())),
                    _ => None,
                };
                Ok::<_, checkpoint::Error>(counted)
            })
        };
        match made {
            Some(Ok(Some((Some(turn), files)))) => {
                let root = root.to_string_lossy().into_owned();
                self.window(out, chat::Event::Checkpoint { turn, scope, root, files });
            }
            // The start of this turn was kept and its end could not be: that is the one case where something is lost, the way back.
            Some(Err(error)) => self.keep_failed(&error, true, out),
            _ => {}
        }
    }

    /// What went wrong with a checkpoint is no error of the turn: the chat says once, quietly, that undo is not there, why, and what to do. It
    /// is a note like the others unless something was lost (`off_note`).
    fn keep_failed(&mut self, error: &checkpoint::Error, lost: bool, out: &mut Vec<Out>) {
        if std::mem::replace(&mut self.keeping.said_off, true) {
            return;
        }
        let (text, bad) = off_note(error, lost);
        self.window(out, chat::Event::Note { text, bad });
    }
}

/// What a chat says when checkpoints cannot be made, and whether it is an error. Plain words of why, and of what a person can do about
/// it where there is something: backticks make a name or a command code in the note (`git init`). Said once for a chat, and quietly,
/// because nothing was lost: the files are as the agent left them and the turn went on. Only a turn whose start was kept and whose end
/// could not be has lost something, its way back (`lost`), and that is said as a failure.
///
/// The reasons are those of `checkpoint::Error`; `NotARepo` carries its reason as words, which are told apart by what they say.
pub(super) fn off_note(error: &checkpoint::Error, lost: bool) -> (String, bool) {
    use checkpoint::Error;
    let why = match error {
        Error::NoGit => "git is not installed on this computer. Install git to turn it on.".to_string(),
        Error::NotARepo(said) if said.contains("bare repository") => "this is a bare git repository, which has no files to keep.".to_string(),
        Error::NotARepo(said) if said.ends_with("is not in a git repository") => {
            "this folder is not a git repository. Run `git init` in it to turn it on.".to_string()
        }
        Error::NotARepo(said) => format!("{}.", said.trim_end_matches('.')),
        // `what` is the limit that was passed, as `more than 50000 files` or `more than 2.0 GiB of files`: which of the two it is says which
        // key of the config file raises it.
        Error::TooBig { what, .. } => {
            let (key, much) = if what.ends_with(" of files") { ("checkpoints_max_mib", "much") } else { ("checkpoints_max_files", "many") };
            format!("this folder has {what}, which is too {much} to keep. To allow more, set `{key}` in the config file.")
        }
        Error::BadName(_) => "the name of this thread cannot be used to keep its files.".to_string(),
        Error::Missing(what) => format!("{}.", what.trim_end_matches('.')),
        Error::Git(said) => {
            let first = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it said nothing");
            format!("git said: {}.", first.trim_end_matches('.').chars().take(160).collect::<String>())
        }
    };
    if lost {
        (format!("The turn that just ended cannot be undone: {why}"), true)
    } else {
        (format!("Undo is not available here: {why}"), false)
    }
}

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

    /// Every reason that `checkpoint` has, as the project says it: what the folder is and what to do, in plain words.
    fn reasons() -> Vec<checkpoint::Error> {
        use checkpoint::Error;
        vec![
            Error::NoGit,
            Error::NotARepo("/work/a is not in a git repository".into()),
            Error::NotARepo("a bare repository has no files to keep a checkpoint of".into()),
            Error::NotARepo("/work/gone is not a folder".into()),
            Error::TooBig { what: "more than 50000 files".into(), files: 60_000, bytes: 0 },
            Error::TooBig { what: "more than 2.0 GiB of files".into(), files: 900, bytes: 3 << 30 },
            Error::BadName("a b".into()),
            Error::Missing("no such checkpoint".into()),
            Error::Git("fatal: unable to read tree\nsecond line".into()),
        ]
    }

    #[test]
    fn a_chat_that_cannot_keep_checkpoints_says_in_plain_words_why_and_what_to_do() {
        let said = |error: checkpoint::Error| off_note(&error, false).0;
        let all = reasons();
        assert_eq!(said(all[0].clone()), "Undo is not available here: git is not installed on this computer. Install git to turn it on.");
        assert_eq!(said(all[1].clone()), "Undo is not available here: this folder is not a git repository. Run `git init` in it to turn it on.");
        assert_eq!(said(all[2].clone()), "Undo is not available here: this is a bare git repository, which has no files to keep.");
        assert_eq!(said(all[3].clone()), "Undo is not available here: /work/gone is not a folder.");
        assert_eq!(
            said(all[4].clone()),
            "Undo is not available here: this folder has more than 50000 files, which is too many to keep. To allow more, set `checkpoints_max_files` in the config file."
        );
        assert_eq!(
            said(all[5].clone()),
            "Undo is not available here: this folder has more than 2.0 GiB of files, which is too much to keep. To allow more, set `checkpoints_max_mib` in the config file."
        );
        assert_eq!(said(all[6].clone()), "Undo is not available here: the name of this thread cannot be used to keep its files.");
        assert_eq!(said(all[7].clone()), "Undo is not available here: no such checkpoint.");
        assert_eq!(said(all[8].clone()), "Undo is not available here: git said: fatal: unable to read tree.");
    }

    #[test]
    fn no_reason_is_said_in_the_old_words_and_each_is_a_sentence_that_a_person_can_read() {
        for error in reasons() {
            let (text, bad) = off_note(&error, false);
            assert!(!text.contains("Checkpoints are off"), "{text}");
            assert!(text.starts_with("Undo is not available here: ") && text.ends_with('.'), "{text}");
            assert!(!bad, "{error:?} lost nothing: {text}");
            assert!(!text.contains('\n') && text.chars().count() < 220, "one short line: {text}");
        }
    }

    #[test]
    fn it_is_an_error_only_where_something_was_lost_and_then_it_says_so() {
        for error in reasons() {
            let (text, bad) = off_note(&error, true);
            assert!(bad, "the end of a turn that was begun is the way back that is lost: {text}");
            assert!(text.starts_with("The turn that just ended cannot be undone: "), "{text}");
        }
    }
}
