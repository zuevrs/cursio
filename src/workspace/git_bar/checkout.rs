//! `Checkout {branch}` of the line over the field that says the folder is on another branch than the Thread (`chat_ui/branch_notice.rs`): the folder of the Thread is taken back to the
//! branch the Thread was on, by the doors that already exist and no git step of its own: `Do::Status` to see whether anything stands in the way, `Do::Switch` for the move, and
//! where changes of the project's files are in the way, the one thing out of three that the person chose for them: `Do::StashSave` (put aside), `Do::StageAll` with `Do::Commit`
//! (committed), or `Do::UnstageAll` with `Do::Discard` (thrown away), each through `ship::ask` and with the panel's words for what went wrong (`explain`). A file that git does not
//! know yet is no change in the way: a switch carries it along, the stash and the commit take it in as the panel's own do, and a discard leaves it where it is.
//!
//! `run` is the whole of it as a function of a door, so that a test gives it a door of its own and no git is needed; the window side (`git_checkout`) asks it away from the window
//! thread and tells the Thread what came of it.

use super::slash::Door;
use super::*;
use crate::chat_ui::{CheckoutAnswer, CheckoutWay};
use serde_json::Value;

/// What came of one press.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    /// The folder is on the branch. The words are the Thread's note of what was done with the changes (none where there were none), and the status is how git says the folder stands now,
    /// where it said.
    Went { words: String, status: Option<gitops::Status> },
    /// Changes of the project's files stand in the way, this many: nothing was touched, and the person is asked what to do with them.
    InTheWay(usize),
    /// What went wrong, in the panel's words, with the one command that mends it where there is one.
    Failed(String),
}

fn status_of(value: &Value) -> Option<gitops::Status> {
    field::<gitops::Status>(value, "status")
}

fn unreadable() -> gitops::Error {
    gitops::Error::Failed { code: None, output: "what git said of the files could not be read".to_string() }
}

/// A step of git that did not go, in the panel's words.
fn failed(error: &gitops::Error) -> Outcome {
    let (words, command) = explain(error);
    Outcome::Failed(match command {
        Some(command) => format!("{words} {command}"),
        None => words,
    })
}

fn status_now(door: Door) -> Result<gitops::Status, gitops::Error> {
    door(&Do::Status).and_then(|value| status_of(&value).ok_or_else(unreadable))
}

/// The files whose changes would be in the way of a switch: those that git knows. A file that is new to it goes along with the person to the other branch.
fn in_the_way(status: &gitops::Status) -> Vec<&gitops::File> {
    status.files.iter().filter(|file| !file.untracked).collect()
}

/// The message of the commit that `Commit` makes: what it is and why, in one line.
fn checkpoint(branch: &str) -> String {
    tr_f!("Save changes before switching to {}", branch)
}

/// What was done with the changes, for the note of the Thread.
fn said(way: CheckoutWay, branch: &str) -> String {
    match way {
        CheckoutWay::Plain => String::new(),
        CheckoutWay::Stash => tr_f!("Put the changes aside and switched to {}", branch),
        CheckoutWay::Commit => tr_f!("Committed the changes and switched to {}", branch),
        CheckoutWay::Discard => tr_f!("Threw the changes away and switched to {}", branch),
    }
}

/// What the person chose for the changes, done before the folder moves. Nothing for `Plain`.
fn clear(door: Door, branch: &str, way: CheckoutWay) -> Result<(), gitops::Error> {
    match way {
        CheckoutWay::Plain => Ok(()),
        CheckoutWay::Stash => door(&Do::StashSave).map(|_| ()),
        CheckoutWay::Commit => {
            door(&Do::StageAll)?;
            door(&Do::Commit { message: checkpoint(branch), amend: false }).map(|_| ())
        }
        CheckoutWay::Discard => {
            // What is staged is taken out of the index first, as `discard` leaves what is staged as it is; what is then changed in the folder is thrown away.
            door(&Do::UnstageAll)?;
            let paths: Vec<String> = in_the_way(&status_now(door)?).iter().filter(|file| file.worktree.is_some()).map(|file| file.path.clone()).collect();
            if paths.is_empty() { Ok(()) } else { door(&Do::Discard(paths)).map(|_| ()) }
        }
    }
}

/// Takes the folder that `door` asks of to `branch`. `Plain` is the first press: where changes stand in the way nothing is done and they are counted (`InTheWay`). The other three are the
/// person's answer to that, and the changes are put aside, committed or thrown away before the move.
pub(super) fn run(door: Door, branch: &str, way: CheckoutWay) -> Outcome {
    let status = match status_now(door) {
        Ok(status) => status,
        Err(error) => return failed(&error),
    };
    let waiting = in_the_way(&status).len();
    if way == CheckoutWay::Plain && waiting > 0 {
        return Outcome::InTheWay(waiting);
    }
    if waiting > 0
        && let Err(error) = clear(door, branch, way)
    {
        return failed(&error);
    }
    match door(&Do::Switch { branch: branch.to_string(), create: false }) {
        Err(error) => failed(&error),
        Ok(value) => Outcome::Went { words: if waiting > 0 { said(way, branch) } else { String::new() }, status: status_of(&value) },
    }
}

impl Workspace {
    /// The press of `Checkout {branch}` on the Thread of this pane, or the person's answer to what it asked. One thing is done at a time in the folder (a push, a stage or a commit that is
    /// under way is waited for), and the Thread is told what came of it.
    pub(in crate::workspace) fn git_checkout(&mut self, id: PaneId, branch: String, way: CheckoutWay, cx: &mut Context<Self>) {
        let Some(root) = self.branch_folder_of(id) else { return };
        if self.files.card.ship.bars.acting.is_some() {
            self.checkout_told(id, CheckoutAnswer::Failed(tr!("Something is being done: wait for it").to_string()), cx);
            return;
        }
        let place = match place_of(&self.config, self.machine.as_deref()) {
            Ok(place) => place,
            Err(why) => {
                self.checkout_told(id, CheckoutAnswer::Failed(why), cx);
                return;
            }
        };
        let (at, back, target) = (root.clone(), root.clone(), branch.clone());
        let work = cx.spawn(async move |this, cx| {
            let outcome = cx.background_executor().spawn(async move { run(&|step| ask(&place, &at, step), &branch, way) }).await;
            let _ = this.update(cx, |this, cx| this.git_checkout_done(id, back, target, outcome, cx));
        });
        self.files.card.ship.bars.acting = Some(Acting { root, push: false, _work: work });
        cx.notify();
    }

    /// The answer came back: the folder is known as it stands now where git said, the panes that are in it know their branch at once (the line over the field of their Thread goes with the
    /// difference, and the project is read again at the next look all the same), and the Thread is told.
    fn git_checkout_done(&mut self, id: PaneId, root: PathBuf, branch: String, outcome: Outcome, cx: &mut Context<Self>) {
        let ship = &mut self.files.card.ship;
        ship.bars.acting = None;
        ship.stale = true;
        if let Some(folder) = ship.folders.get_mut(&root) {
            folder.watcher.nudge();
        }
        let answer = match outcome {
            Outcome::Went { words, status } => {
                if let Some(looked) = ship.bars.folders.get_mut(&root) {
                    match status {
                        Some(status) => {
                            looked.status = Some(Ok(status));
                            looked.at = Some(Instant::now());
                        }
                        None => looked.due = true,
                    }
                }
                for found in self.panes.values_mut().filter_map(|pane| pane.project.as_mut()).filter(|found| found.worktree() == root.as_path()) {
                    found.branch = Some(branch.clone());
                }
                self.projects.at = None;
                CheckoutAnswer::Went(words)
            }
            Outcome::InTheWay(count) => CheckoutAnswer::InTheWay(count),
            Outcome::Failed(words) => CheckoutAnswer::Failed(words),
        };
        self.checkout_told(id, answer, cx);
        cx.notify();
    }

    /// What came of the press, in the Thread of this pane.
    fn checkout_told(&mut self, id: PaneId, answer: CheckoutAnswer, cx: &mut Context<Self>) {
        if let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.checkout_answer(answer, cx));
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

    fn modified(path: &str) -> gitops::File {
        file(path, None, Some(gitops::Kind::Modified))
    }

    fn new_to_git(path: &str) -> gitops::File {
        gitops::File { path: path.to_string(), untracked: true, ..gitops::File::default() }
    }

    fn status_with(files: Vec<gitops::File>) -> gitops::Status {
        gitops::Status { files, ..gitops::Status::default() }
    }

    /// A door that answers what each step is given, and keeps the steps that it was asked.
    struct Fake {
        asked: RefCell<Vec<String>>,
        status: RefCell<gitops::Status>,
        switch_fails: Option<gitops::Error>,
        commit_fails: Option<gitops::Error>,
    }

    impl Fake {
        fn new(status: gitops::Status) -> Fake {
            Fake { asked: RefCell::new(Vec::new()), status: RefCell::new(status), switch_fails: None, commit_fails: None }
        }

        fn door(&self, step: &Do) -> Result<Value, gitops::Error> {
            // The message of a commit is data that is given to git, not a step: it is asked to be there and is not read for its words.
            let words = match step {
                Do::Commit { message, .. } => {
                    assert!(!message.trim().is_empty(), "a commit is given a message");
                    "commit".to_string()
                }
                other => other.words().join(" "),
            };
            self.asked.borrow_mut().push(words);
            match step {
                Do::Status => Ok(serde_json::json!({ "status": &*self.status.borrow() })),
                // What was staged is changed in the folder and not staged, once it is taken out of the index.
                Do::UnstageAll => {
                    for file in self.status.borrow_mut().files.iter_mut() {
                        file.worktree = file.worktree.take().or(file.index.take());
                    }
                    Ok(serde_json::json!({}))
                }
                Do::StashSave | Do::StageAll | Do::Discard(_) => Ok(serde_json::json!({})),
                Do::Commit { .. } => match &self.commit_fails {
                    Some(error) => Err(error.clone()),
                    None => Ok(serde_json::json!({ "oid": "0123456789abcdef" })),
                },
                Do::Switch { .. } => match &self.switch_fails {
                    Some(error) => Err(error.clone()),
                    None => Ok(serde_json::json!({ "status": &gitops::Status::default() })),
                },
                _ => Err(gitops::Error::Failed { code: None, output: "not asked".into() }),
            }
        }

        fn run(&self, way: CheckoutWay) -> Outcome {
            run(&|step| self.door(step), "dev", way)
        }

        fn asked(&self) -> Vec<String> {
            self.asked.borrow().clone()
        }
    }

    #[test]
    fn a_clean_folder_is_switched_at_once_with_nothing_else_asked() {
        let fake = Fake::new(status_with(Vec::new()));
        let outcome = fake.run(CheckoutWay::Plain);
        assert!(matches!(&outcome, Outcome::Went { words, status: Some(_) } if words.is_empty()), "{outcome:?}");
        assert_eq!(fake.asked(), ["status", "switch -- dev"]);
    }

    #[test]
    fn a_file_that_git_does_not_know_is_no_change_in_the_way() {
        let fake = Fake::new(status_with(vec![new_to_git("notes.txt")]));
        assert!(matches!(fake.run(CheckoutWay::Plain), Outcome::Went { .. }));
        assert_eq!(fake.asked(), ["status", "switch -- dev"], "it goes along to the other branch");
    }

    #[test]
    fn changes_in_the_way_are_counted_and_nothing_is_touched_until_the_person_chooses() {
        let fake = Fake::new(status_with(vec![modified("a.txt"), modified("b.txt"), new_to_git("c.txt")]));
        assert_eq!(fake.run(CheckoutWay::Plain), Outcome::InTheWay(2), "the two files git knows, and not the new one");
        assert_eq!(fake.asked(), ["status"], "no switch, no stash, nothing");
    }

    #[test]
    fn stash_puts_the_changes_aside_and_then_switches() {
        let fake = Fake::new(status_with(vec![modified("a.txt")]));
        let outcome = fake.run(CheckoutWay::Stash);
        assert!(matches!(&outcome, Outcome::Went { words, .. } if words.contains("dev")), "the note names the branch: {outcome:?}");
        assert_eq!(fake.asked(), ["status", "stash save", "switch -- dev"]);
    }

    #[test]
    fn commit_stages_everything_and_commits_with_a_checkpoint_message_and_then_switches() {
        let fake = Fake::new(status_with(vec![modified("a.txt")]));
        let outcome = fake.run(CheckoutWay::Commit);
        assert!(matches!(&outcome, Outcome::Went { words, .. } if words.contains("dev")), "the note names the branch: {outcome:?}");
        assert_eq!(fake.asked(), ["status", "stage --all", "commit", "switch -- dev"]);
    }

    #[test]
    fn discard_unstages_what_is_staged_throws_away_what_is_changed_and_then_switches() {
        let fake = Fake::new(status_with(vec![modified("a.txt"), file("b.txt", Some(gitops::Kind::Modified), None)]));
        let outcome = fake.run(CheckoutWay::Discard);
        assert!(matches!(&outcome, Outcome::Went { words, .. } if words.contains("dev")), "the note names the branch: {outcome:?}");
        assert_eq!(
            fake.asked(),
            ["status", "unstage --all", "status", "discard --yes -- a.txt b.txt", "switch -- dev"],
            "what was staged is taken out of the index first, so that it goes with the rest"
        );
    }

    #[test]
    fn a_way_chosen_over_a_folder_that_has_no_changes_any_more_just_switches() {
        let fake = Fake::new(status_with(Vec::new()));
        let outcome = fake.run(CheckoutWay::Stash);
        assert!(matches!(&outcome, Outcome::Went { words, .. } if words.is_empty()), "nothing was put aside, so nothing is said of it: {outcome:?}");
        assert_eq!(fake.asked(), ["status", "switch -- dev"]);
    }

    #[test]
    fn a_step_that_fails_is_told_in_the_words_of_the_panel_and_the_switch_is_not_tried() {
        let mut fake = Fake::new(status_with(vec![modified("a.txt")]));
        fake.commit_fails = Some(gitops::Error::NoIdentity);
        let outcome = fake.run(CheckoutWay::Commit);
        assert_eq!(outcome, failed(&gitops::Error::NoIdentity), "what went wrong is told in the panel's own words for it");
        assert_eq!(fake.asked(), ["status", "stage --all", "commit"], "no switch after a commit that did not go");
    }

    #[test]
    fn a_switch_that_git_refuses_is_told_and_nothing_is_said_of_a_move() {
        let mut fake = Fake::new(status_with(Vec::new()));
        let refused = gitops::Error::Dirty { output: "a.txt".into() };
        fake.switch_fails = Some(refused.clone());
        let outcome = fake.run(CheckoutWay::Plain);
        assert_eq!(outcome, failed(&refused), "what went wrong is told in the panel's own words for it");
    }
}
