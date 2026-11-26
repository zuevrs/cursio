//! `/stage` and `/commit` in the menu of a Thread (`g4`): what each does for the files that the Thread changed, in the folder of the Thread,
//! by the doors that already exist and no git step of its own: `Do::Status`, `Do::Stage` and `Do::Commit` through `ship::ask`, the guards of the
//! panel's commit (`commit_block`) and the panel's words for what went wrong (`explain`). The files are the ones the line over the field names
//! (`Said`): what the Thread changed, and nothing else that happens to be changed in the folder. Staged by hand already is committed too, as it is
//! by the panel's own commit. The Thread says what was done in ONE note of its own kind (not a row of the agent's).
//!
//! `run` is the whole of it as a function of a door, so that a test gives it a door of its own and no git is needed; the window side
//! (`git_slash`) asks it away from the window thread and puts the note in the Thread.

use super::*;
use crate::chat_ui::GitAsk;
use serde_json::Value;

/// One step of git for the folder of the Thread, as `ship::ask` answers it.
pub(super) type Door<'a> = &'a dyn Fn(&Do) -> Result<Value, gitops::Error>;

/// What came of it: the words of the note, whether it is a trouble (the note is red), and how the folder stands now, when git said.
pub(super) struct Done {
    pub words: String,
    pub bad: bool,
    pub status: Option<gitops::Status>,
}

fn told(words: impl Into<String>, status: Option<gitops::Status>) -> Done {
    Done { words: words.into(), bad: false, status }
}

fn refused(words: impl Into<String>, status: Option<gitops::Status>) -> Done {
    Done { words: words.into(), bad: true, status }
}

/// A step of git that did not go: in the panel's words, with the one command that mends it where there is one.
fn failed(error: &gitops::Error, status: Option<gitops::Status>) -> Done {
    let (words, command) = explain(error);
    refused(
        match command {
            Some(command) => format!("{words} {command}"),
            None => words,
        },
        status,
    )
}

fn status_of(value: &Value) -> Option<gitops::Status> {
    field::<gitops::Status>(value, "status")
}

fn unreadable() -> gitops::Error {
    gitops::Error::Failed { code: None, output: tr!("what git said of the files could not be read").to_string() }
}

/// How many files, in words.
fn files(count: usize) -> String {
    tr_n!(count, "{count} file", "{count} files", count = crate::diff::thousands(count))
}

/// The first line of a message, cut to what a note holds, with a mark where it was cut.
fn first_line(message: &str) -> String {
    let line = message.lines().find(|line| !line.trim().is_empty()).unwrap_or("").trim();
    let head = crate::graphemes::head(line, 60);
    if head.len() < line.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// Does `what` for the files of `said` in the folder that `door` asks of. `message` is the words of a commit: those typed after `/commit`, or
/// else what is written in the panel's commit box for this folder (`Write it for me` writes there).
pub(super) fn run(door: Door, said: &Said, what: &GitAsk, message: &str) -> Done {
    let status = match door(&Do::Status).and_then(|value| status_of(&value).ok_or_else(unreadable)) {
        Ok(status) => status,
        Err(error) => return failed(&error, None),
    };
    let mine: Vec<&gitops::File> = status.files.iter().filter(|file| said.has(file)).collect();
    if mine.is_empty() {
        // One whole sentence for each verb: a verb put into a sentence is no word of another language's.
        let words = match what {
            GitAsk::Stage => tr!("Nothing to stage: no file this Thread changed is waiting"),
            GitAsk::Commit(_) => tr!("Nothing to commit: no file this Thread changed is waiting"),
        };
        return told(words, Some(status));
    }
    let message = message.trim();
    if matches!(what, GitAsk::Commit(_)) {
        // The refusals come before anything is staged, so that a commit that cannot be made leaves the files as they were.
        let conflicts = status.conflicted().count();
        if conflicts > 0
            && let Some(why) = commit_block(1, conflicts, false, false, false)
        {
            return refused(why, Some(status));
        }
        if message.is_empty() {
            return refused(tr!("Say what it is for: /commit and a few words"), Some(status));
        }
    }
    // What is not staged is staged by the panel's own door.
    let loose: Vec<String> = mine.iter().filter(|file| file.is_unstaged()).flat_map(|file| file.here()).collect();
    let count = mine.len();
    let first = mine.first().map(|file| file.path.trim_end_matches('/').to_string()).unwrap_or_default();
    let mut status = status;
    if !loose.is_empty() {
        let staged = loose.len();
        match door(&Do::Stage(loose)) {
            Err(error) => return failed(&error, Some(status)),
            Ok(value) => match status_of(&value).map(Ok).unwrap_or_else(|| door(&Do::Status).and_then(|value| status_of(&value).ok_or_else(unreadable))) {
                Ok(now) => status = now,
                Err(error) => return failed(&error, Some(status)),
            },
        }
        if matches!(what, GitAsk::Stage) {
            let words = if count == 1 { tr_f!("Staged {first}", first = first) } else { tr_f!("Staged {}", files(staged)) };
            return told(words, Some(status));
        }
    } else if matches!(what, GitAsk::Stage) {
        return told(tr_f!("Already staged: {}", files(count)), Some(status));
    }
    // The commit, as the panel's button makes it.
    if let Some(why) = commit_block(status.staged().count(), 0, false, false, false) {
        return refused(why, Some(status));
    }
    match door(&Do::Commit { message: message.to_string(), amend: false }) {
        Err(error) => failed(&error, Some(status)),
        Ok(value) => {
            let oid = field::<String>(&value, "oid").unwrap_or_default();
            told(tr_f!("Committed {}: {}", crate::graphemes::head(&oid, 7), first_line(message)), status_of(&value).or(Some(status)))
        }
    }
}

impl Workspace {
    /// A `/stage` or `/commit` typed in the Thread of this pane. One thing is done at a time in the folder (a push, a stage or a commit that is
    /// under way is waited for), and the answer comes back to the Thread as a note.
    pub(in crate::workspace) fn git_slash(&mut self, id: PaneId, what: GitAsk, cx: &mut Context<Self>) {
        let Some(root) = self.branch_folder_of(id) else { return };
        if self.files.card.ship.bars.acting.is_some() {
            self.git_note(id, tr!("Something is being done: wait for it"), true, cx);
            return;
        }
        let Some(said) = self.panes.get(&id).and_then(|pane| pane.chat.as_ref()).map(|chat| Said::new(&root, &chat.read(cx).changed_paths(cx))) else { return };
        // The words of a commit: those typed, or the message that the panel's commit box holds for this folder.
        let message = match &what {
            GitAsk::Commit(words) if !words.trim().is_empty() => words.trim().to_string(),
            GitAsk::Commit(_) if self.files.card.ship.is_shown(&root) => self.ship_text(cx).trim().to_string(),
            _ => String::new(),
        };
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let (at, back) = (root.clone(), root.clone());
        let work = cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { run(&|step| ask(&place, &at, step), &said, &what, &message) }).await;
            let _ = this.update(cx, |this, cx| this.git_slash_done(id, back, done, cx));
        });
        self.files.card.ship.bars.acting = Some(Acting { root, push: false, _work: work });
        cx.notify();
    }

    /// The answer came back: the folder is known as it stands now, the panel reads it again, and the Thread says what was done.
    fn git_slash_done(&mut self, id: PaneId, root: PathBuf, done: Done, cx: &mut Context<Self>) {
        let ship = &mut self.files.card.ship;
        ship.bars.acting = None;
        if let Some(looked) = ship.bars.folders.get_mut(&root) {
            match done.status {
                Some(status) => {
                    looked.status = Some(Ok(status));
                    looked.at = Some(Instant::now());
                }
                None => looked.due = true,
            }
        }
        ship.stale = true;
        if let Some(folder) = ship.folders.get_mut(&root) {
            folder.watcher.nudge();
        }
        self.git_note(id, &done.words, done.bad, cx);
        cx.notify();
    }

    /// One note of the Thread's own kind in the Thread of this pane.
    fn git_note(&mut self, id: PaneId, words: &str, bad: bool, cx: &mut Context<Self>) {
        if let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.put_note(words, bad, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn file(path: &str, index: Option<gitops::Kind>, worktree: Option<gitops::Kind>) -> gitops::File {
        gitops::File { path: path.to_string(), index, worktree, ..gitops::File::default() }
    }

    fn status_with(files: Vec<gitops::File>) -> gitops::Status {
        gitops::Status { files, ..gitops::Status::default() }
    }

    fn said_of(paths: &[&str]) -> Said {
        // On Windows a path with no drive is no whole path, so the folder of the fixtures has the drive of `C:` there.
        let work = if cfg!(windows) { "C:/work" } else { "/work" };
        Said::new(Path::new(work), &paths.iter().map(|path| format!("{work}/{path}")).collect::<Vec<_>>())
    }

    /// A door that answers what each step is given, and keeps the steps that it was asked.
    struct Fake {
        asked: RefCell<Vec<String>>,
        status: RefCell<gitops::Status>,
        stage_fails: Option<gitops::Error>,
        commit_fails: Option<gitops::Error>,
    }

    impl Fake {
        fn new(status: gitops::Status) -> Fake {
            Fake { asked: RefCell::new(Vec::new()), status: RefCell::new(status), stage_fails: None, commit_fails: None }
        }

        fn door(&self, step: &Do) -> Result<Value, gitops::Error> {
            self.asked.borrow_mut().push(step.words().join(" "));
            match step {
                Do::Status => Ok(serde_json::json!({ "status": &*self.status.borrow() })),
                Do::Stage(paths) => {
                    if let Some(error) = &self.stage_fails {
                        return Err(error.clone());
                    }
                    for file in self.status.borrow_mut().files.iter_mut().filter(|file| paths.contains(&file.path)) {
                        file.index = file.worktree.take().or(Some(gitops::Kind::Added));
                    }
                    Ok(serde_json::json!({ "status": &*self.status.borrow() }))
                }
                Do::Commit { .. } => match &self.commit_fails {
                    Some(error) => Err(error.clone()),
                    None => Ok(serde_json::json!({ "oid": "0123456789abcdef", "status": &gitops::Status::default() })),
                },
                _ => Err(gitops::Error::Failed { code: None, output: "not asked".into() }),
            }
        }

        fn run(&self, said: &Said, what: &GitAsk, message: &str) -> Done {
            run(&|step| self.door(step), said, what, message)
        }

        fn asked(&self) -> Vec<String> {
            self.asked.borrow().clone()
        }
    }

    fn modified(path: &str) -> gitops::File {
        file(path, None, Some(gitops::Kind::Modified))
    }

    #[test]
    fn stage_stages_the_files_the_thread_changed_and_not_the_others_and_says_how_many() {
        let fake = Fake::new(status_with(vec![modified("a.txt"), modified("b.txt"), modified("c.txt")]));
        let done = fake.run(&said_of(&["a.txt", "b.txt"]), &GitAsk::Stage, "");
        assert_eq!((done.words.as_str(), done.bad), ("Staged 2 files", false));
        assert_eq!(fake.asked(), ["status", "stage -- a.txt b.txt"], "the panel's own step, for these two and not for c.txt");
        let done = fake.run(&said_of(&["a.txt"]), &GitAsk::Stage, "");
        assert_eq!((done.words.as_str(), done.bad), ("Already staged: 1 file", false), "what is staged is not staged again");
        assert!(done.status.is_some(), "and the folder is known as it stands");
    }

    #[test]
    fn a_single_file_is_named() {
        let fake = Fake::new(status_with(vec![modified("src/a.txt")]));
        assert_eq!(fake.run(&said_of(&["src/a.txt"]), &GitAsk::Stage, "").words, "Staged src/a.txt");
    }

    #[test]
    fn nothing_the_thread_changed_waiting_is_a_quiet_word_and_no_step() {
        let fake = Fake::new(status_with(vec![modified("c.txt")]));
        let done = fake.run(&said_of(&["a.txt"]), &GitAsk::Stage, "");
        assert_eq!((done.words.as_str(), done.bad), ("Nothing to stage: no file this Thread changed is waiting", false));
        assert_eq!(fake.run(&said_of(&["a.txt"]), &GitAsk::Commit("x".into()), "x").words, "Nothing to commit: no file this Thread changed is waiting");
        assert_eq!(fake.asked(), ["status", "status"], "nothing was staged or committed");
    }

    #[test]
    fn commit_stages_the_files_of_the_thread_and_commits_with_the_words_it_was_given() {
        let fake = Fake::new(status_with(vec![modified("a.txt"), modified("c.txt")]));
        let done = fake.run(&said_of(&["a.txt"]), &GitAsk::Commit("Fix the line".into()), "Fix the line");
        assert_eq!((done.words.as_str(), done.bad), ("Committed 0123456: Fix the line", false));
        assert_eq!(fake.asked(), ["status", "stage -- a.txt", "commit -m Fix the line"]);
    }

    #[test]
    fn a_commit_with_no_words_is_refused_before_anything_is_staged() {
        let fake = Fake::new(status_with(vec![modified("a.txt")]));
        let done = fake.run(&said_of(&["a.txt"]), &GitAsk::Commit(String::new()), "  ");
        assert_eq!((done.words.as_str(), done.bad), ("Say what it is for: /commit and a few words", true));
        assert_eq!(fake.asked(), ["status"], "the files are left as they were");
    }

    #[test]
    fn files_in_conflict_are_settled_first_in_the_words_of_the_panel() {
        let mut clash = modified("a.txt");
        clash.conflict = Some(gitops::Conflict::BothModified);
        let fake = Fake::new(status_with(vec![clash]));
        let done = fake.run(&said_of(&["a.txt"]), &GitAsk::Commit("x".into()), "x");
        assert_eq!((done.words.as_str(), done.bad), ("Files are in conflict: settle them first", true));
        assert_eq!(fake.asked(), ["status"]);
    }

    #[test]
    fn a_hook_that_says_no_and_a_stage_that_fails_are_told_in_the_words_of_the_panel() {
        let mut fake = Fake::new(status_with(vec![modified("a.txt")]));
        fake.commit_fails = Some(gitops::Error::Hook { output: "lint failed\nsee the log".into() });
        let done = fake.run(&said_of(&["a.txt"]), &GitAsk::Commit("x".into()), "x");
        assert_eq!((done.words.as_str(), done.bad), ("a git hook stopped it: lint failed", true));
        let mut fake = Fake::new(status_with(vec![modified("a.txt")]));
        fake.stage_fails = Some(gitops::Error::NoIdentity);
        let done = fake.run(&said_of(&["a.txt"]), &GitAsk::Stage, "");
        assert!(done.bad && done.words.starts_with("Git does not know who you are") && done.words.contains("git config --global user.name"), "{}", done.words);
        assert_eq!(fake.asked(), ["status", "stage -- a.txt"], "and nothing came after it");
    }

    #[test]
    fn a_long_first_line_is_cut_whole_with_a_mark_and_only_the_first_line_is_said() {
        assert_eq!(first_line("Short\n\nmore"), "Short");
        let long = "x".repeat(80);
        assert_eq!(first_line(&long), format!("{}\u{2026}", "x".repeat(60)));
        assert_eq!(first_line("\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}".repeat(30).as_str()).chars().filter(|ch| *ch == '\u{200d}').count() % 2, 0, "a family of emoji is never cut in the middle");
    }
}
