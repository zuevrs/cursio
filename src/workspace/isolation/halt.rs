//! A making that stopped at a step that did not end well, on the window's side (`worktree::halt` says what stands where and what may be run again).
//!
//! After git has made the Worktree, the setup of the project and the command that the person's config gives for a new Worktree run in it, and either can fail. The Worktree is
//! made and stays. What is not decided is whether the Thread goes on in it, and that is the person's: the making is HELD. The first message and its files stay in the field, the
//! Thread says which step stopped, how far into the making, the line that was run and the end of what it said, and offers four ways on:
//!
//! * Retry runs that one step again, in the same folder and with the same line, and only where nothing has moved since (the folder, the project, the branch, the commit and the line
//!   are asked of the disk and of the config, and a step that is refused says why and runs nothing). What the step did the first time stays as it is, and the line says so.
//! * Continue goes on in the Worktree as it is, once the folder is looked at and is still the Worktree of the task.
//! * Terminal opens a shell in the Worktree, as a tab of its own.
//! * Cancel lets go: the Worktree is kept and the line at the foot of the window says so, with the button that takes it away.
//!
//! Nothing here runs by itself and nothing goes on by itself, and no press ever falls back on the project's own folder: where the Worktree is gone the Thread stays held until the
//! person cancels. A press while a step runs, or after the making was let go of, finds nothing to do.
//!
//! A making that git stopped before it had made the Worktree is held on the same card (`Stopped`), with two ways: Retry makes the Worktree afresh from the message and files that the
//! Thread kept, and Cancel lets go with the words still in the field. The first message is never lost and nothing is made again by itself. Where git does not answer a Retry (or the look at a
//! making that was found again) nothing is judged: the card keeps what git said when it stopped, says that git did not answer, and offers Retry for the same Worktree, which asks git again.

use super::*;
use crate::chat_ui::IsolationHalt;
use crate::worktree::halt::held::{self, Checked, Held, Kind};
use crate::worktree::halt::{self as ground, Drift, Seal, Stage, Stand};

thread_local! {
    /// The folders of git's that hold the record of a making that a Thread of this window holds, or that was found again for one (`isolation_found`): a record that is held is offered to no second
    /// Thread. The windows of a program share the thread that draws them, so the one list is the program's; a test has a thread of its own, and so its own list.
    static HELD_HERE: std::cell::RefCell<HashSet<PathBuf>> = std::cell::RefCell::new(HashSet::new());
}

fn held_here(admin: &Path) -> bool {
    HELD_HERE.with(|held| held.borrow().contains(admin))
}

pub(super) fn hold_here(admin: &Path) {
    HELD_HERE.with(|held| {
        held.borrow_mut().insert(admin.to_path_buf());
    });
}

pub(super) fn leave_here(admin: &Path) {
    HELD_HERE.with(|held| {
        held.borrow_mut().remove(admin);
    });
}

/// A program is begun again, as a test has it: nothing is held in memory by it, and what was kept on the disk is all that is left of a making.
#[cfg(test)]
pub(super) fn begin_again() {
    HELD_HERE.with(|held| held.borrow_mut().clear());
}

/// A making is let go of (it went on, was cancelled, or its Thread was closed): the record that kept it is taken away, so that no window after this one finds a making that nobody holds. The
/// disk is asked within a blink (`stuck_disk`), as every look of the window at a folder is; a record that a disk did not answer for is left, and is gone with the Worktree.
pub(super) fn let_go(admin: &Path) {
    leave_here(admin);
    let kept = admin.to_path_buf();
    let _ = crate::stuck_disk::looked_in("worktree", admin, move || Held::forget(&kept));
}

/// What a step that did not end well left, as the Thread tells it.
pub(super) struct Failed {
    pub stage: Stage,
    pub command: String,
    pub why: String,
    pub log: PathBuf,
    /// The end of what it said, read once: a frame reads no file.
    pub output: Vec<String>,
    /// How long it took, as far as is known: the making's age when it stopped, and the time of the run for one that was tried again.
    pub after: Duration,
    /// What a retry stands on. None where the commit of the folder could not be read: such a step is not offered again.
    pub seal: Option<Seal>,
}

/// What the job that ran the steps hands over for one that did not end well: read away from the window, where git and the disk are asked.
pub(super) struct Sealed {
    pub stage: Stage,
    pub seal: Option<Seal>,
    pub output: Vec<String>,
}

/// What the window is busy with while the making is held: a step that runs again, or the folder that is looked at before the Thread goes on in it.
pub(super) struct Doing {
    pub since: Instant,
    pub words: String,
}

/// How wide a row of what git said is drawn on the card: the card cuts a row at the pane's edge, so the words are broken here, where most panes have the room, and not left to be cut.
const STOPPED_WIDTH: usize = 72;

/// A making that git stopped before it had made the Worktree, or that was refused before git was asked. There is no folder to go on in, so the making is held with what it kept of the
/// first message and its files (`Making::said`, `Making::files`), the Thread says what git said and offers Retry and Cancel: Retry makes the Worktree afresh from the same words
/// (`isolation_make`), which plans again, and Cancel lets go with the words still in the field. Nothing is made, run or removed until one of the two is pressed. Where git made the folder
/// whole and then stopped (a hook of the project that failed), the Worktree is there and is the one that was being made: Retry goes on in it, as it stands, and makes no second one.
pub(super) struct Stopped {
    /// What git said, in rows, from its start: the reason comes first.
    rows: Vec<String>,
    /// The Worktree that git made whole before it stopped, where it did (`worktree::halt::Leftover`): what Retry goes on in, until something else is chosen (`forget_leftover`).
    left: Option<ground::Leftover>,
    /// Git's folder for that Worktree, which holds the record of this making (`held`), where it was kept.
    admin: Option<PathBuf>,
    /// Why a making that was found again after a window ended is not gone on in: what stands at its folder is not the Worktree that git made whole before it stopped. Nothing is made in its
    /// place, so Retry is not offered, and Cancel lets go of the making with the words still in the field.
    refused: Option<String>,
    /// Git did not answer when a Retry, or the look at a making that was found again, asked whether the Worktree in `left` is as it was left: the card says so in the ink of a warning, under what git
    /// said the first time, and Retry stays offered for the same Worktree. Nothing was made, decided or taken away, and the record of the making stands as it was.
    silent: Option<String>,
    /// The card holds the record of an earlier attempt in `admin` and no Worktree (`keeping`): the Retry that comes carries that record on, so that a Retry that is refused or cancelled in its turn
    /// keeps it, and it is taken away only where one goes well (`worktree::halt::forget_kept`). Not so where something else was chosen (`forget_leftover`): the Retry then lets go of it.
    carried: bool,
}

impl Stopped {
    pub(super) fn new(problem: &str, left: Option<ground::Leftover>) -> Stopped {
        let admin = left.as_ref().map(|left| left.admin().to_path_buf());
        Stopped { rows: ground::rows_of(problem, ground::OUTPUT_LINES, STOPPED_WIDTH), left, admin, refused: None, silent: None, carried: false }
    }

    /// The card says that git did not answer a Retry (`said`: what it said, or why it was not run), beside the rows that it already has, which are what git said when it stopped the making. None leaves
    /// the card as it is.
    pub(super) fn told_silent(mut self, said: Option<&str>) -> Stopped {
        self.silent = said.map(|said| silent_words(Some(said)));
        self
    }

    /// The sentence that the card says for it, where it says one (`told_silent`, or a making that was found again while git did not answer).
    pub(super) fn silent_said(&self) -> Option<&str> {
        self.silent.as_deref()
    }

    /// The record of the making stands in `admin`, git's folder for a Worktree that no Worktree is handed over with the card for (a Retry that was refused before it made one, or that a Cancel
    /// stopped): the card says where it is, so that Cancel and a Thread that is closed let go of it, and a Retry that is pressed again carries it on (`carried`). A card that has a place for it
    /// already keeps that.
    pub(super) fn keeping(mut self, admin: Option<PathBuf>) -> Stopped {
        if self.admin.is_none() {
            self.carried = admin.is_some();
            self.admin = admin;
        }
        self
    }

    /// Whether the card holds only the record of an earlier attempt, which the next Retry carries on (`keeping`).
    pub(super) fn carried(&self) -> bool {
        self.carried
    }

    /// A making that git stopped, found again after the window that held it ended: the Worktree that git made whole is gone on in by Retry where it stands as it was left, and where it does
    /// not the reason is on the card and nothing is offered but Cancel (`worktree::halt::held`).
    pub(super) fn found(checked: &Checked, project: &worktree::Project) -> Stopped {
        let held = &checked.found.held;
        let (left, refused, silent) = match checked.moved {
            None => (Some(held.leftover(&checked.found.admin, project)), None, None),
            // Git did not answer when the Worktree was looked at, which says nothing of it: it is held as it was kept, with Retry, and the Retry asks git again before it goes on in it or says that it moved.
            Some(Drift::Silent) => (Some(held.leftover(&checked.found.admin, project)), None, Some(silent_words(None))),
            Some(moved) => (None, Some(drift_words(moved)), None),
        };
        Stopped { rows: ground::rows_of(&held.problem, ground::OUTPUT_LINES, STOPPED_WIDTH), left, admin: Some(checked.found.admin.clone()), refused, silent, carried: false }
    }

    /// Git's folder for the Worktree that holds the record of this making, where it was kept.
    pub(super) fn admin(&self) -> Option<&Path> {
        self.admin.as_deref()
    }

    /// The person chose something else after git stopped (a base, a branch, the folder): the Worktree that git made whole was made for what was chosen before, so Retry makes the next
    /// one from what is chosen now, as it does where git made nothing.
    pub(super) fn forget_leftover(&mut self) {
        self.left = None;
        self.carried = false;
    }

    /// Whether Retry may be pressed: not for a making that was found again and is not as it was, where a Retry would make another Worktree in the place of the one that was held.
    pub(super) fn can_retry(&self) -> bool {
        self.refused.is_none()
    }

    /// What the Thread draws for it: the sentence that says the Worktree was not made, what git said, and the quiet sentence that says what Retry does.
    pub(super) fn shown(&self) -> IsolationHalt {
        IsolationHalt {
            words: tr!("The Worktree was not made").to_string(),
            command: String::new(),
            output: self.rows.clone(),
            note: match (&self.refused, &self.left) {
                (Some(_), _) => String::new(),
                (None, Some(_)) => tr!("Retry goes on in the Worktree that was made, from the same message and files.").to_string(),
                (None, None) => tr!("Retry makes the Worktree again from the same message and files.").to_string(),
            },
            refused: self.refused.clone().or_else(|| self.silent.clone()),
            busy: false,
            age: Duration::ZERO,
            retry: self.refused.is_none(),
            failed: true,
            git: true,
        }
    }
}

/// A making that waits for the person.
pub(super) struct Halt {
    pub plan: worktree::Plan,
    /// The Worktree as it stands, with what its steps came to (`made.setup`, `made.own`).
    pub made: worktree::Made,
    /// The steps that did not end well, in the order they ran. Retry is for the first.
    pub failed: Vec<Failed>,
    pub doing: Option<Doing>,
    /// Why the last press was not taken, in a sentence.
    pub refused: Option<String>,
    /// What the last retry came to, where it ended well.
    pub mended: Option<String>,
    /// Git's folder for the Worktree, which holds the record of this making (`worktree::halt::held`): where the record is kept, and taken away from when the making is let go of.
    pub admin: Option<PathBuf>,
}

/// The steps of `made` that did not end well, sealed and with the end of what they said. It asks git and reads logs, so it is for the job and not for the window.
pub(super) fn sealed_of(plan: &worktree::Plan, made: &worktree::Made) -> Vec<Sealed> {
    [(Stage::Setup, &made.setup), (Stage::Own, &made.own)]
        .into_iter()
        .filter_map(|(stage, said)| match said {
            worktree::Setup::Failed { command, log, .. } => {
                Some(Sealed { stage, seal: ground::seal(plan, made, command), output: ground::output_of(log, ground::OUTPUT_LINES, ground::OUTPUT_WIDTH) })
            }
            _ => None,
        })
        .collect()
}

/// The most of a line that was run, or of why a step ended, that the card keeps: what is cut is cut at the end of a letter and says so, and the whole line stays in the log.
const COMMAND_MOST: usize = 160;
const WHY_MOST: usize = 60;

/// `text` as it is kept for the card: cut at `most` letters, with an ellipsis where something was left out.
fn shortened(text: &str, most: usize) -> String {
    let kept = crate::graphemes::head(text, most);
    if kept.len() < text.len() { format!("{kept}\u{2026}") } else { kept.to_string() }
}

/// What a step that did not end well says of itself in one line: which step, how long it took and how it ended. The line that was run stands under it, in the face of code.
fn headline(step: &Failed) -> String {
    let after = crate::elapsed::took(step.after);
    let why = shortened(&step.why, WHY_MOST);
    match step.stage {
        Stage::Own => tr_f!("Your command for a new Worktree stopped after {after} ({why})", after = after, why = why),
        _ => tr_f!("The setup stopped after {after} ({why})", after = after, why = why),
    }
}

/// Why a step was not run again, in words: whatever is not as it was, and that nothing was run.
fn drift_words(moved: Drift) -> String {
    match moved {
        Drift::Folder => tr!("The folder of the Worktree is gone, so nothing was run. The project's own folder is not used in its place."),
        Drift::Project => tr!("The Worktree does not belong to the project it was made from any more, so nothing was run."),
        Drift::Branch => tr!("The Worktree is on another branch now, so nothing was run."),
        Drift::Revision => tr!("The Worktree is on another commit now, so nothing was run."),
        Drift::Setup => tr!("The line to run is not the one that failed any more, so nothing was run."),
        Drift::NoStep => tr!("There is nothing to run again for this step."),
        Drift::Identity => tr!("The folder is not the Worktree that was made for this task any more, so nothing was run."),
        Drift::Silent => tr!("Git did not answer, so nothing was run. Retry asks again."),
    }
    .to_string()
}

/// What the card says where git could not be asked whether the Worktree that it left is as it was left: `said` is what git said, or why it was not run (its first line, cut as a line of the card
/// is), and none where that is not known (a making that was found again while git did not answer). Nothing was made, and Retry asks again.
fn silent_words(said: Option<&str>) -> String {
    match said.and_then(said_line) {
        Some(said) => tr_f!("Git did not answer ({said}), so nothing was made. Retry asks again.", said = said),
        None => tr!("Git did not answer, so nothing was made. Retry asks again.").to_string(),
    }
}

/// The first line of what git said, cut as a line of the card is, for the words that tell a person that git did not answer. None where it said nothing.
fn said_line(said: &str) -> Option<String> {
    said.lines().map(str::trim).find(|line| !line.is_empty()).map(|line| shortened(line, COMMAND_MOST))
}

/// Why the Thread does not go on in the folder, in words.
fn stand_words(stood: &Stand) -> String {
    match stood {
        Stand::Whole { .. } => String::new(),
        Stand::Nothing => tr!("The folder of the Worktree is gone, so the Thread cannot go on in it. The project's own folder is not used in its place.").to_string(),
        Stand::Partial { why } => tr_f!("The folder is no whole Worktree of this task any more ({why}), so the Thread cannot go on in it.", why = why),
        // Git did not answer: nothing is known of the folder, so it is not said to be less than a Worktree, and Continue asks again.
        Stand::Silent { said } => {
            let said = said_line(said).unwrap_or_else(|| tr!("git failed without saying why").to_string());
            tr_f!("Git did not answer ({said}), so the Thread cannot go on in the folder yet. Continue asks again.", said = said)
        }
    }
}

impl Halt {
    pub(super) fn new(plan: worktree::Plan, made: worktree::Made, sealed: Vec<Sealed>, after: Duration) -> Halt {
        let admin = sealed.iter().find_map(|item| item.seal.as_ref()).map(|seal| seal.admin.clone()).filter(|admin| !admin.as_os_str().is_empty());
        let mut failed = Vec::new();
        for item in sealed {
            let said = if item.stage == Stage::Setup { &made.setup } else { &made.own };
            if let worktree::Setup::Failed { command, why, log } = said {
                failed.push(Failed { stage: item.stage, command: command.clone(), why: why.clone(), log: log.clone(), output: item.output, after, seal: item.seal });
            }
        }
        Halt { plan, made, failed, doing: None, refused: None, mended: None, admin }
    }

    /// A making that was held when a window before this one ended, found again (`worktree::halt::held`): the same steps, the same lines and the same end of what each said, each sealed
    /// on what it stood on then, so that Retry runs only where all of it stands, and says what has moved where something has, which the card tells at once.
    fn found(checked: &Checked, project: &worktree::Project) -> Halt {
        let held = &checked.found.held;
        let after = Duration::from_millis(held.after_ms);
        let failed = held
            .steps
            .iter()
            .zip(&checked.said)
            .filter_map(|(step, output)| {
                let seal = held.seal_of(&checked.found.admin, &step.command);
                Some(Failed { stage: step.stage()?, command: step.command.clone(), why: step.why.clone(), log: step.log(), output: output.clone(), after, seal: Some(seal) })
            })
            .collect();
        Halt {
            plan: held.plan_on(project),
            made: held.made(),
            failed,
            doing: None,
            refused: checked.moved.map(drift_words),
            mended: None,
            admin: Some(checked.found.admin.clone()),
        }
    }

    /// The lines the window tells for the steps that did not end well (the ones that it told when it went on after one): where the output of each is.
    pub(super) fn told(&self) -> Vec<String> {
        self.failed
            .iter()
            .map(|step| match step.stage {
                Stage::Own => tr_f!("Your command for a new Worktree failed ({command}: {why}). Its output is in {log}.", command = step.command, why = step.why, log = step.log.display()),
                _ => tr_f!("The setup of {} failed ({command}: {why}). Its output is in {}.", self.plan.name, step.log.display(), command = step.command, why = step.why),
            })
            .collect()
    }

    /// What the Thread draws for the held making.
    pub(super) fn shown(&self, home: Option<&Path>) -> IsolationHalt {
        let folder = worktree::shown(&self.made.path, home);
        if let Some(doing) = &self.doing {
            return IsolationHalt { words: doing.words.clone(), command: String::new(), output: Vec::new(), note: String::new(), refused: None, busy: true, age: doing.since.elapsed(), retry: false, failed: !self.failed.is_empty(), git: false };
        }
        match self.failed.first() {
            Some(step) => {
                let note = if step.seal.is_some() {
                    tr_f!("The Worktree is in {folder}. Retry runs the line again there, and what it did the first time stays as it is.", folder = folder)
                } else {
                    tr_f!("The Worktree is in {folder}.", folder = folder)
                };
                IsolationHalt {
                    words: headline(step),
                    command: shortened(&step.command, COMMAND_MOST),
                    output: step.output.clone(),
                    note,
                    refused: self.refused.clone(),
                    busy: false,
                    age: Duration::ZERO,
                    retry: step.seal.is_some(),
                    failed: true,
                    git: false,
                }
            }
            None => {
                let words = self.mended.clone().unwrap_or_else(|| tr!("Nothing is left that failed.").to_string());
                let note = tr_f!("The Worktree is in {folder}. Continue goes on in it.", folder = folder);
                IsolationHalt { words, command: String::new(), output: Vec::new(), note, refused: self.refused.clone(), busy: false, age: Duration::ZERO, retry: false, failed: false, git: false }
            }
        }
    }

    /// The step that was run again ended well: it is not among the ones that failed any more.
    fn mend(&mut self, command: String, log: PathBuf) {
        if self.failed.is_empty() {
            return;
        }
        let step = self.failed.remove(0);
        let done = worktree::Setup::Done { command, log };
        let said = match step.stage {
            Stage::Own => {
                self.made.own = done;
                tr!("Your command for a new Worktree ended well on the second try.")
            }
            _ => {
                self.made.setup = done;
                tr!("The setup ended well on the second try.")
            }
        };
        self.mended = Some(said.to_string());
    }

    /// The step that was run again did not end well either: what it says now replaces what it said before.
    fn fail_again(&mut self, command: String, why: String, log: PathBuf, output: Vec<String>, took: Duration) {
        let Some(step) = self.failed.first_mut() else { return };
        let again = worktree::Setup::Failed { command: command.clone(), why: why.clone(), log: log.clone() };
        match step.stage {
            Stage::Own => self.made.own = again,
            _ => self.made.setup = again,
        }
        step.command = command;
        step.why = why;
        step.log = log;
        step.output = output;
        step.after = took;
    }
}

impl Workspace {
    /// The making of `token` ended, and some step did not end well: it is held, as long as it was not asked to stop. Where it is held nothing is given back; else the
    /// `made` is, for the way a making that went on has always ended (`isolation_made`).
    pub(super) fn isolation_hold(&mut self, token: u64, plan: &worktree::Plan, made: worktree::Made, sealed: Vec<Sealed>, cx: &mut Context<Self>) -> Option<worktree::Made> {
        if sealed.is_empty() {
            return Some(made);
        }
        // The job that ran the steps kept a record of the making (`isolation_make`), which is taken away where nobody holds the making after all.
        let record = sealed.iter().find_map(|item| item.seal.as_ref()).map(|seal| seal.admin.clone()).filter(|admin| !admin.as_os_str().is_empty());
        let drop_record = || record.iter().for_each(|admin| let_go(admin));
        let Some(id) = self.isolation_pane_of(token) else {
            drop_record();
            return Some(made);
        };
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) else {
            drop_record();
            return Some(made);
        };
        // A Cancel that came is the last word, as it is for a making that went well.
        if making.stop.asked() {
            drop_record();
            return Some(made);
        }
        if making.halt.is_some() {
            return Some(made);
        }
        let halt = Halt::new(plan.clone(), made, sealed, making.began.elapsed());
        let told = halt.told();
        if let Some(admin) = &halt.admin {
            hold_here(admin);
        }
        making.step = Step::Setup;
        making.halt = Some(halt);
        // A pane that is too low to draw what is held says it in the line of the window as well.
        if !told.is_empty() {
            cx.emit(WorkspaceEvent::Tell(told.join(" ")));
        }
        cx.notify();
        None
    }

    /// Retry, in the Thread in pane `id`: the first step that did not end well is run again, in its folder and with its line, where nothing has moved (asked away from the
    /// window). A press while a step runs, or where nothing is held or left to run, does nothing.
    pub(super) fn isolation_retry(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        // A making that git stopped has no Worktree to run a step in: the Worktree is made afresh from the message and files that were kept, as the first message makes it, and so a press
        // that comes again while that runs finds a making with nothing stopped in it, and does nothing. Where git had made the folder whole before it stopped, the making goes on in that
        // Worktree if it is as it was left, and only otherwise makes another.
        if self.isolation.panes.get(&id).and_then(|held| held.making.as_ref()).is_some_and(|making| making.stopped.is_some()) {
            // A making that was found again and is not as it was held makes nothing in the place of the Worktree that git made: Retry is not offered for it, and a press that comes is not taken.
            if self.isolation.panes.get(&id).and_then(|held| held.making.as_ref()).and_then(|making| making.stopped.as_ref()).is_some_and(|stopped| !stopped.can_retry()) {
                return;
            }
            let Some(mut making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.take()) else { return };
            let stopped = making.stopped.take();
            let kept = stopped.as_ref().and_then(|stopped| stopped.admin().map(Path::to_path_buf));
            let carried = stopped.as_ref().is_some_and(Stopped::carried);
            let left = stopped.and_then(|stopped| stopped.left);
            // Something else was chosen after git stopped: the Worktree that git made whole is no more what Retry goes on in, and its making is not held for any more. It is left where it is.
            // The record of an earlier attempt that the card only carries (`Stopped::keeping`) is not let go of here: this Retry goes on with it, and keeps it unless it makes a Worktree well.
            if let (None, Some(admin), false) = (&left, &kept, carried) {
                let_go(admin);
            }
            let carried_on = kept.filter(|_| carried);
            self.isolation_make(id, making.said, making.files, left, carried_on, window, cx);
            return;
        }
        let own_now = self.config.worktree_made_command.clone();
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) else { return };
        if making.stop.asked() {
            return;
        }
        let (token, stop) = (making.token, making.stop.clone());
        let Some(halt) = making.halt.as_mut().filter(|halt| halt.doing.is_none()) else { return };
        let Some(step) = halt.failed.first() else { return };
        let Some(seal) = step.seal.clone() else { return };
        let (stage, command) = (step.stage, step.command.clone());
        halt.doing = Some(Doing { since: Instant::now(), words: tr_f!("Running {command} again", command = shortened(&command, WHY_MOST)) });
        halt.refused = None;
        halt.mended = None;
        making.step = Step::Setup;
        let path = seal.path.clone();
        making.work = cx.spawn_in(window, async move |this, cx| {
            let again = cx
                .background_executor()
                .spawn(async move {
                    let began = Instant::now();
                    let said = ground::retry(&seal, stage, own_now.as_deref(), &stop);
                    // The record keeps what the step came to, so that a window opened after this one finds the making as it stands now: a step that ended well is not held for any more.
                    if let Ok(now) = &said {
                        Held::after_retry(&seal.admin, stage, now, began.elapsed());
                    }
                    let output = match &said {
                        Ok(worktree::Setup::Failed { log, .. } | worktree::Setup::Done { log, .. } | worktree::Setup::Stopped { log, .. }) => {
                            ground::output_of(log, ground::OUTPUT_LINES, ground::OUTPUT_WIDTH)
                        }
                        _ => Vec::new(),
                    };
                    (said, output)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.isolation_retried(token, path, again, window, cx));
        });
        cx.notify();
    }

    /// The step that was run again is over: what it came to is kept, and the making stays held. A Cancel that came while it ran lets go of it.
    fn isolation_retried(&mut self, token: u64, path: PathBuf, again: (Result<worktree::Setup, Drift>, Vec<String>), window: &mut Window, cx: &mut Context<Self>) {
        let (said, output) = again;
        let Some(id) = self.isolation_pane_of(token) else {
            // The pane was closed while the step ran: the Worktree is kept, and the line says so, once (a callback that comes again finds no making to say it of). Nobody holds the making
            // now, and the record that the step may have written is taken away.
            if self.isolation.orphans.remove(&token) {
                let asked = path.clone();
                let _ = crate::stuck_disk::looked_in("worktree", &path, move || Held::forget_at(&asked));
                self.notice_asking(tr!(CANCELLED), notice::Action::RemoveWorktree(path), window, cx);
                cx.emit(WorkspaceEvent::Tell(tr!(CANCELLED).to_string()));
            }
            return;
        };
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) else { return };
        let asked = making.stop.asked();
        let Some(halt) = making.halt.as_mut() else { return };
        let took = halt.doing.take().map_or(Duration::ZERO, |doing| doing.since.elapsed());
        match said {
            Err(moved) => halt.refused = Some(drift_words(moved)),
            Ok(worktree::Setup::Done { command, log }) => halt.mend(command, log),
            Ok(worktree::Setup::Failed { command, why, log }) => halt.fail_again(command, why, log, output, took),
            Ok(worktree::Setup::Stopped { .. } | worktree::Setup::Nothing) => {}
        }
        if asked {
            self.isolation_release(id, window, cx);
            return;
        }
        cx.notify();
    }

    /// Continue, in the Thread in pane `id`: the folder is looked at away from the window, and the Thread goes on in it only if it is still the Worktree of the task.
    pub(super) fn isolation_continue(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) else { return };
        if making.stop.asked() {
            return;
        }
        let token = making.token;
        let Some(halt) = making.halt.as_mut().filter(|halt| halt.doing.is_none()) else { return };
        halt.doing = Some(Doing { since: Instant::now(), words: tr!("Looking at the folder of the Worktree\u{2026}").to_string() });
        halt.refused = None;
        let (main, path, branch) = (halt.plan.project.main.clone(), halt.made.path.clone(), halt.made.branch.clone());
        let (looking, kept) = (path.clone(), path);
        // The folder is looked at as the Worktree that was made, and not only as a Worktree of the task: one that was replaced since is not gone on in.
        let admin = halt.admin.clone().unwrap_or_default();
        making.work = cx.spawn_in(window, async move |this, cx| {
            let stood = cx.background_executor().spawn(async move { ground::stand_as(&main, &looking, &branch, &admin) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.isolation_continued(token, kept, stood, window, cx));
        });
        cx.notify();
    }

    /// The folder was looked at: where it is the Worktree of the task the Thread goes on in it, as a making that went well does; else the making stays held and says why.
    fn isolation_continued(&mut self, token: u64, path: PathBuf, stood: Stand, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.isolation_pane_of(token) else {
            if self.isolation.orphans.remove(&token) {
                let asked = path.clone();
                let _ = crate::stuck_disk::looked_in("worktree", &path, move || Held::forget_at(&asked));
                self.notice_asking(tr!(CANCELLED), notice::Action::RemoveWorktree(path), window, cx);
                cx.emit(WorkspaceEvent::Tell(tr!(CANCELLED).to_string()));
            }
            return;
        };
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) else { return };
        let asked = making.stop.asked();
        let Some(halt) = making.halt.as_mut() else { return };
        halt.doing = None;
        if asked {
            self.isolation_release(id, window, cx);
            return;
        }
        if !matches!(stood, Stand::Whole { .. }) {
            halt.refused = Some(stand_words(&stood));
            cx.notify();
            return;
        }
        let Some((id, making)) = self.isolation_done(token) else { return };
        let Some(halt) = making.halt else { return };
        // The Thread goes on in the Worktree, so nothing is held any more: no window after this one is to offer the making again.
        if let Some(admin) = &halt.admin {
            let_go(admin);
        }
        self.isolation_go_on(id, &halt.plan, &halt.made, making.said, making.files, window, cx);
        // A step that did not end well and was not mended is no reason to undo the task: the Thread is in the Worktree, and where the output is stays told.
        // What the window says is what it said of a making that went on after a step that failed: the first note where the setup did not fail, and a line for each step that did.
        let mut told: Vec<String> = Vec::new();
        if !halt.failed.iter().any(|step| step.stage == Stage::Setup) {
            told.extend(halt.made.notes.first().cloned());
        }
        told.extend(halt.told());
        if !told.is_empty() {
            cx.emit(WorkspaceEvent::Tell(told.join(" ")));
        }
        cx.notify();
    }

    /// Terminal, in the Thread in pane `id`: a shell in the folder of the Worktree, as a tab of its own, where the folder is there. The making stays held.
    pub(super) fn isolation_terminal(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.isolation.panes.get(&id).and_then(|held| held.making.as_ref()).and_then(|making| making.halt.as_ref()).map(|halt| halt.made.path.clone()) else { return };
        // A folder that is gone gets no shell in its place: a shell somewhere else would run in the project.
        if crate::stuck_disk::is_dir_in("worktree", &path) != Some(true) {
            if let Some(halt) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()).and_then(|making| making.halt.as_mut()) {
                halt.refused = Some(stand_words(&Stand::Nothing));
            }
            cx.notify();
            return;
        }
        let program = self.terminal_program(Some(&path), cx);
        self.open_tab_with_program(Some(path), None, program, window, cx);
    }

    /// Cancel, or Escape, while the making is held and nothing runs: the Thread is back in its field with the chip as it was and the words and files that were in it, and the
    /// Worktree is kept, which the line at the foot of the window says with the button that takes it away.
    pub(super) fn isolation_release(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.take()) else { return };
        // The making is let go of, so no window after this one is to offer it again.
        let kept = making.halt.as_ref().and_then(|halt| halt.admin.as_deref()).or_else(|| making.stopped.as_ref().and_then(Stopped::admin));
        if let Some(admin) = kept {
            let_go(admin);
        }
        // Where git stopped no Worktree was handed over to the Thread, and the words are still in the field. A Worktree that git had made whole before it stopped (`Stopped::left`) stays
        // where it is, as it was, and nothing is removed.
        if making.stopped.is_some() {
            cx.notify();
            return;
        }
        if let Some(halt) = &making.halt {
            self.notice_asking(tr!(CANCELLED), notice::Action::RemoveWorktree(halt.made.path.clone()), window, cx);
        }
        cx.emit(WorkspaceEvent::Tell(tr!(CANCELLED).to_string()));
        cx.notify();
    }

    /// Whether the making in pane `id` is held with nothing running (a step that did not end well, or git's refusal): a Cancel then lets go of it at once.
    pub(super) fn isolation_waits(&self, id: PaneId) -> bool {
        let Some(making) = self.isolation.panes.get(&id).and_then(|held| held.making.as_ref()) else { return false };
        making.stopped.is_some() || making.halt.as_ref().is_some_and(|halt| halt.doing.is_none())
    }

    /// The words in the fields of the Threads in `folder` that are in their room and have nothing made for them, each as its field holds them: a Thread that holds the words of a message that
    /// a making was held for, when a window before this one ended, is the Thread that making is held for again. A Thread with an empty field asks nothing of git, so the usual new Thread costs none.
    fn isolation_waiting_words(&self, folder: &Path, cx: &gpui_kit::App) -> Vec<String> {
        let mut words: Vec<String> = Vec::new();
        for id in self.isolation.panes.iter().filter(|(_, held)| held.folder == folder && held.making.is_none() && held.can()).map(|(id, _)| id) {
            let Some(chat) = self.panes.get(id).and_then(|pane| pane.chat.clone()) else { continue };
            let chat = chat.read(cx);
            let said = chat.field_words(cx);
            if chat.in_its_room(cx) && !said.is_empty() && !words.contains(&said) {
                words.push(said);
            }
        }
        words
    }

    /// Git has said what `folder` is, and a Thread in it holds words in its field: the project is asked, away from the window, for a making that was held for those words when a window before
    /// this one ended (`worktree::halt::held`), with what stands of its Worktree. Nothing is run, made or removed by it.
    pub(super) fn isolation_recover(&mut self, folder: &Path, project: &worktree::Project, cx: &mut Context<Self>) {
        let words = self.isolation_waiting_words(folder, cx);
        if words.is_empty() {
            return;
        }
        let (main, own_now, folder) = (project.main.clone(), self.config.worktree_made_command.clone(), folder.to_path_buf());
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { held::checked_in(&main, &words, own_now.as_deref()) }).await;
            if !found.is_empty() {
                let _ = this.update(cx, |this, cx| this.isolation_found(&folder, found, cx));
            }
        })
        .detach();
    }

    /// The records that were found for the words of Threads in `folder`: each is held for the first Thread (by its pane) that is still in its room with nothing made for it and still holds
    /// the same words, and for no other. A record that is held already, in this window or in another of this program, is held for its own Thread; one that no Thread holds the words for
    /// any more (the field was written over, the Thread went on, was closed or made a Worktree meanwhile) is left where it is.
    pub(super) fn isolation_found(&mut self, folder: &Path, found: Vec<Checked>, cx: &mut Context<Self>) {
        for checked in found {
            if held_here(&checked.found.admin) {
                continue;
            }
            let wanted = checked.found.held.raw.trim().to_string();
            let mut ids: Vec<PaneId> = self.isolation.panes.iter().filter(|(_, held)| held.folder == folder && held.making.is_none() && held.can()).map(|(id, _)| *id).collect();
            ids.sort_unstable();
            let holder = ids.into_iter().find(|id| {
                self.panes.get(id).and_then(|pane| pane.chat.clone()).is_some_and(|chat| {
                    let chat = chat.read(cx);
                    chat.in_its_room(cx) && chat.field_words(cx) == wanted
                })
            });
            if let Some(id) = holder {
                self.isolation_hold_found(id, checked, cx);
            }
        }
    }

    /// A making that was held when a window before this one ended is held for the Thread in pane `id` again, as it was: the same card, the same steps and the same ways on, with what has moved
    /// since told on it at once, and the first message and its files kept for the Thread to go on with. Nothing runs, and nothing is made, until a press says so.
    fn isolation_hold_found(&mut self, id: PaneId, checked: Checked, cx: &mut Context<Self>) {
        let Some(Ok(project)) = self.isolation.panes.get(&id).and_then(|held| held.project.clone()) else { return };
        let held = checked.found.held.clone();
        let (halt, stopped) = match held.kind {
            Kind::Setup => (Some(Halt::found(&checked, &project)), None),
            Kind::Git => (None, Some(Stopped::found(&checked, &project))),
        };
        self.isolation.makings += 1;
        let making = Making {
            token: self.isolation.makings,
            stop: worktree::Stop::default(),
            step: Step::Setup,
            words: tr!(ISOLATION_MAKING).to_string(),
            began: Instant::now(),
            said: held.said.clone(),
            files: held.files.clone(),
            work: Task::ready(()),
            halt,
            stopped,
        };
        hold_here(&checked.found.admin);
        if let Some(slot) = self.isolation.panes.get_mut(&id) {
            slot.wanted = true;
            slot.making = Some(making);
        }
        if let Some(chat) = self.panes.get(&id).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, _| chat.pressed_again(held.raw.clone()));
        }
        cx.notify();
    }
}
