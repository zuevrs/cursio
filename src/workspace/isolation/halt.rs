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
//! Thread kept, and Cancel lets go with the words still in the field. The first message is never lost and nothing is made again by itself.

use super::*;
use crate::chat_ui::IsolationHalt;
use crate::worktree::halt::{self as ground, Drift, Seal, Stage, Stand};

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
}

impl Stopped {
    pub(super) fn new(problem: &str, left: Option<ground::Leftover>) -> Stopped {
        Stopped { rows: ground::rows_of(problem, ground::OUTPUT_LINES, STOPPED_WIDTH), left }
    }

    /// The person chose something else after git stopped (a base, a branch, the folder): the Worktree that git made whole was made for what was chosen before, so Retry makes the next
    /// one from what is chosen now, as it does where git made nothing.
    pub(super) fn forget_leftover(&mut self) {
        self.left = None;
    }

    /// What the Thread draws for it: the sentence that says the Worktree was not made, what git said, and the quiet sentence that says what Retry does.
    pub(super) fn shown(&self) -> IsolationHalt {
        IsolationHalt {
            words: tr!("The Worktree was not made").to_string(),
            command: String::new(),
            output: self.rows.clone(),
            note: match self.left {
                Some(_) => tr!("Retry goes on in the Worktree that was made, from the same message and files.").to_string(),
                None => tr!("Retry makes the Worktree again from the same message and files.").to_string(),
            },
            refused: None,
            busy: false,
            age: Duration::ZERO,
            retry: true,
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
    }
    .to_string()
}

/// Why the Thread does not go on in the folder, in words.
fn stand_words(stood: &Stand) -> String {
    match stood {
        Stand::Whole { .. } => String::new(),
        Stand::Nothing => tr!("The folder of the Worktree is gone, so the Thread cannot go on in it. The project's own folder is not used in its place.").to_string(),
        Stand::Partial { why } => tr_f!("The folder is no whole Worktree of this task any more ({why}), so the Thread cannot go on in it.", why = why),
    }
}

impl Halt {
    pub(super) fn new(plan: worktree::Plan, made: worktree::Made, sealed: Vec<Sealed>, after: Duration) -> Halt {
        let mut failed = Vec::new();
        for item in sealed {
            let said = if item.stage == Stage::Setup { &made.setup } else { &made.own };
            if let worktree::Setup::Failed { command, why, log } = said {
                failed.push(Failed { stage: item.stage, command: command.clone(), why: why.clone(), log: log.clone(), output: item.output, after, seal: item.seal });
            }
        }
        Halt { plan, made, failed, doing: None, refused: None, mended: None }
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
        let Some(id) = self.isolation_pane_of(token) else { return Some(made) };
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) else { return Some(made) };
        // A Cancel that came is the last word, as it is for a making that went well.
        if making.stop.asked() || making.halt.is_some() {
            return Some(made);
        }
        let halt = Halt::new(plan.clone(), made, sealed, making.began.elapsed());
        let told = halt.told();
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
            let Some(mut making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.take()) else { return };
            let left = making.stopped.take().and_then(|stopped| stopped.left);
            self.isolation_make(id, making.said, making.files, left, window, cx);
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
                    let said = ground::retry(&seal, stage, own_now.as_deref(), &stop);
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
            // The pane was closed while the step ran: the Worktree is kept, and the line says so, once (a callback that comes again finds no making to say it of).
            if self.isolation.orphans.remove(&token) {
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
        making.work = cx.spawn_in(window, async move |this, cx| {
            let stood = cx.background_executor().spawn(async move { ground::stand(&main, &looking, &branch) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.isolation_continued(token, kept, stood, window, cx));
        });
        cx.notify();
    }

    /// The folder was looked at: where it is the Worktree of the task the Thread goes on in it, as a making that went well does; else the making stays held and says why.
    fn isolation_continued(&mut self, token: u64, path: PathBuf, stood: Stand, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.isolation_pane_of(token) else {
            if self.isolation.orphans.remove(&token) {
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
}
