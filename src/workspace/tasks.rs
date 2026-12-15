//! Tasks, in the window: what is asked of the person about a task that Cursio made, and what happens to the tabs on the way. A task is an
//! agent with a job, in a copy of the project of its own; it is made by the chip over the field of a new Thread (`isolation`: New task of
//! the palette, the bar and the Board opens such a Thread), and it is taken away in one step when the work is over (Archive task), merged
//! on GitHub (Merge) or left behind with its branch (the clean-up). What a task is, and what it takes to make one or to take one away
//! without losing work, is `worktree`; this file is the questions that ask before one goes and what happens to the tabs on the way.
//! Nothing is run on the window's thread that waits for git: a question says what is being done while that runs, and what goes wrong is
//! said in one line, in the question.

use super::*;
use crate::gitops;
use crate::worktree::{self, Mode};
use gpui_kit::base::FocusTrapElement as _;

mod sheet;
#[cfg(all(test, feature = "offscreen"))]
mod archive_button_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_archive_tests;
#[cfg(all(test, feature = "offscreen"))]
mod merge_sheet_tests;
#[cfg(all(test, feature = "offscreen"))]
mod cleanup_sheet_tests;
#[cfg(all(test, feature = "offscreen"))]
mod keys_tests;
#[cfg(all(test, feature = "offscreen"))]
mod click_away_tests;
#[cfg(all(test, feature = "offscreen"))]
mod merge_poll_tests;
#[cfg(all(test, feature = "offscreen"))]
mod archive_order_tests;
#[cfg(all(test, feature = "offscreen"))]
mod origin_base_words_tests;
// Run, Test and Build for a Task, each with a port of the Task's own (b1720).
mod run;
#[cfg(all(test, feature = "offscreen"))]
mod run_tests;
// The room a Worktree takes and `Clear build output` (build99, t7 and t8).
mod clear_build;
pub(in crate::workspace) use clear_build::Build;
#[cfg(all(test, feature = "offscreen"))]
mod clear_build_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_in_tests;

/// How long Archive Task waits, when the panes of a task are closed, for what they ran to end before it asks git for the folder. The server
/// hangs a pane's programs up and kills what ignores that after 2 s (`close_one`), so 3 s is the time to let them end and a little over.
const PANES_END_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The branches that the chip of a new Thread offers to make a task from: the rest are a word away on the command line.
const MOST_BASES: usize = 12;

/// What is said when a task was cancelled after its worktree was made: the worktree is there, and that is all that changed.
pub(super) const CANCELLED: &str = tr_const!("Task canceled. Its worktree is still there");

/// How wide the question is.
const TASK_WIDTH: f32 = 640.0;

/// How much of the card is kept at the least, whatever the window: the head and the first lines of the body.
const CARD_LEAST: f32 = 160.0;

/// How far under the top of the window the card begins: a small step of the window's height, and not less than 40 points.
fn card_top(window_height: f32) -> f32 {
    (window_height * 0.12).max(40.0)
}

/// How tall the card may be: what the window has under the card's top, less the margin the card keeps at its foot. A card that has
/// more in it than that scrolls inside this (its head stays), so that at the smallest window the card ends inside the window and
/// Start is still one scroll away.
fn card_room(window_height: f32) -> f32 {
    (window_height - card_top(window_height) - controls::LG).max(CARD_LEAST)
}

/// What is asked of the person over the window: one thing at a time.
pub(super) enum Dialog {
    Archive(Box<ArchiveTask>),
    Merge(Box<MergeTask>),
    /// The branches of the project that are merged or whose upstream is gone, to delete the ticked ones (`sheet/cleanup.rs`).
    Cleanup(Box<sheet::CleanSheet>),
}

/// The question that comes before a task is taken away.
pub(super) struct ArchiveTask {
    here: worktree::Here,
    /// How it stands and where the project is, once git has said; why not, if it could not.
    standing: Option<Result<(worktree::State, Option<PathBuf>), String>>,
    working: bool,
    problem: Option<String>,
    focus: FocusHandle,
    work: Option<Task<()>>,
    /// The number of the task's pull request when the Board has read that GitHub merged it. A squash merge never makes the branch an ancestor
    /// of its base, so git alone cannot say that its work is in; what GitHub said can, and the question is calm for it (`sheet::archive_words_for`).
    merged_pr: Option<u64>,
}

/// What the question that comes before a merge looked at, away from the window: the pull request of the task's branch (none when it has
/// none) and how the worktree stands, which says what is not in the pull request.
pub(super) struct MergeFacts {
    pr: Option<gitops::Pr>,
    state: worktree::State,
}

/// The question that comes before the pull request of a task is merged on GitHub: the one place it is done.
pub(super) struct MergeTask {
    here: worktree::Here,
    /// What was looked at once it has been; why not, if it could not.
    facts: Option<Result<MergeFacts, String>>,
    /// The merge was asked of GitHub and its answer is waited for: nothing on the sheet works meanwhile, and it is not put away.
    working: bool,
    /// What GitHub, or `gh`, said when it would not, in its own words.
    problem: Option<String>,
    focus: FocusHandle,
    work: Option<Task<()>>,
}

/// A sentence that begins with a capital letter, for what `worktree` says in lower case.
pub(super) fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect::<String>() + ".",
        None => String::new(),
    }
}

/// The branches the chip offers to make a task from: the one that is checked out first, then the others. A branch that nothing was
/// committed to has nothing to make a task from, so it is not offered.
pub(super) fn bases_of(project: &worktree::Project) -> Vec<String> {
    let mut bases: Vec<String> = project.branch.iter().filter(|_| !project.unborn).cloned().collect();
    for branch in &project.branches {
        if !bases.contains(branch) {
            bases.push(branch.clone());
        }
    }
    bases.truncate(MOST_BASES);
    bases
}

/// The branches the chip offers to make a task ON, as they are: the project's own that no folder has checked out (git keeps a branch in one folder at a time), the one touched
/// last first, then the ones that only `origin` has. A Task is never made on a pull request's number, only on a branch.
pub(super) fn existing_of(project: &worktree::Project) -> Vec<crate::chat_ui::IsolationBranch> {
    let here = project.branches.iter().filter(|branch| !project.in_use.contains(branch)).map(|name| (name, false));
    let there = project.remote_branches.iter().map(|name| (name, true));
    here.chain(there).take(MOST_BASES).map(|(name, remote)| crate::chat_ui::IsolationBranch { name: name.clone(), remote }).collect()
}

impl Workspace {
    // ---- what is asked ------------------------------------------------------

    /// The task that the tab in front is in, when Cursio made it: found from the files alone, so that the palette can ask
    /// each time it is opened. A tab on another computer is in none that this Mac could take away.
    pub(super) fn task_here(&self, cx: &gpui_kit::App) -> Option<worktree::Here> {
        if self.machine.is_some() {
            return None;
        }
        worktree::made_in(&self.current_directory(cx)?)
    }

    /// Whether something is being done that cannot be taken back: the question is not to be closed over it.
    fn task_busy(&self) -> bool {
        match &self.task {
            Some(Dialog::Archive(ask)) => ask.working,
            Some(Dialog::Merge(ask)) => ask.working,
            Some(Dialog::Cleanup(sheet)) => sheet.works(),
            None => false,
        }
    }

    /// Puts the question away (not while something is being done).
    pub(super) fn close_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.task_busy() || self.task.is_none() {
            return;
        }
        self.task = None;
        probe::forget_named("task-");
        self.keyboard_after_form(window, cx);
        cx.notify();
    }

    /// Where the keyboard goes when the question is put away: back into the overview that it came up over (the Board, say), so that its keys
    /// work at once and it is not taken for left; else into the pane in front. The settling of the overview asks before each frame, so
    /// this is done in the same step that clears the question.
    fn keyboard_after_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_overview(window, cx) {
            self.focus_current(window, cx);
        }
    }

    // ---- taking a task away -------------------------------------------------

    /// Opens the question for the task that the tab in front is in: how it stands is looked at first, away from the window.
    pub(super) fn open_archive_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.task_here(cx) else {
            cx.emit(WorkspaceEvent::Tell(tr!("This tab is not in a task that Cursio made.").to_string()));
            return;
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let root = here.root.clone();
        let work = cx.spawn(async move |this, cx| {
            let standing = cx
                .background_executor()
                .spawn(async move {
                    let looked = worktree::archive(&root, &root, Mode::Check)?;
                    let main = worktree::list(&root)?.into_iter().next().map(|entry| entry.path);
                    Ok::<_, String>((looked.state, main))
                })
                .await;
            let _ = this.update(cx, |this, cx| this.task_standing(standing, cx));
        });
        // What the Board read of the task's pull request is what the question goes by when git alone would be alarmed by a squash merge.
        let merged_pr = self.board_merged_pull(&here.root, here.branch.as_deref());
        // How much room the Worktree takes is measured away from the window, for this sheet (`clear_build.rs`).
        let sized = here.root.clone();
        self.task =
            Some(Dialog::Archive(Box::new(ArchiveTask { here, standing: None, working: false, problem: None, focus, work: Some(work), merged_pr })));
        self.build_for_sheet(&sized, cx);
        cx.notify();
    }

    /// Git has said how the task stands.
    fn task_standing(&mut self, standing: Result<(worktree::State, Option<PathBuf>), String>, cx: &mut Context<Self>) {
        if let Some(Dialog::Archive(ask)) = &mut self.task {
            ask.standing = Some(standing);
            ask.work = None;
            // The button that fits what was found is Archive or Archive Anyway: the name of the other is not to be
            // left behind, where a script (or a click by name) would take it for a button that is there.
            probe::forget_named("task-archive-");
            cx.notify();
        }
    }

    /// Takes the task away. When something would be lost it is only done with `force`, which is a button of its own.
    ///
    /// The panes that work in the folder go FIRST, and git is asked for the folder after, away from the window and once what the panes ran
    /// has ended (`PANES_END_WITHIN`): the question says that an agent that works in the task "will be stopped", and an agent that is alive
    /// writes into a folder that git is taking away (`git worktree remove` fails on one that is not empty, or leaves one half done). Where git
    /// then refuses, the question stays with its words and its button, and the tabs that were closed are not brought back: the task is
    /// still there as a folder and a branch, and a tab opened in its folder asks again.
    pub(super) fn archive_task_now(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The build output is being taken out of the Worktree: it is not taken away from under that (the button is dim, and so is the key).
        if self.build.busy() {
            return;
        }
        // An agent that works in a window of its own is not one of this window's panes: the removal would neither stop it nor close its pane (the button is dim, and so is the key).
        if let Some(Dialog::Archive(ask)) = &self.task
            && self.task_agent_in_own_window(&ask.here.root, cx)
        {
            return;
        }
        let Some(Dialog::Archive(ask)) = &mut self.task else {
            return;
        };
        // The question has not yet said which of the files that git ignores go with the folder (the button is dim, and so is the key).
        if self.build.looking(&ask.here.root) {
            return;
        }
        let (state, main) = match &ask.standing {
            Some(Ok((state, main))) if !ask.working => (state.clone(), main.clone()),
            _ => return,
        };
        if sheet::archive_risky(&state, ask.merged_pr) && !force {
            return;
        }
        let (root, name) = (ask.here.root.clone(), ask.here.name.clone());
        let mode = sheet::archive_mode(force, &state, ask.merged_pr);
        // Without `force` and with commits that no remote has, the pull request is merged (else the question would have been the red one), and
        // `Mode::Merged` is what lets the worktree go: git is asked without `--force`, so it keeps a file that came after the look. It is looked at again at the moment of the removal
        // all the same, for the words of the question.
        let looked_again = !force && mode == Mode::Merged;
        ask.working = true;
        ask.problem = None;
        let held = ask.focus.clone();
        // What the person gave to run before a Worktree goes (`worktree_removed_command`).
        let before = self.config.worktree_removed_command.clone();
        let running = self.close_tabs_in(&root, main, window, cx);
        // Closing a pane gives the keyboard to the pane in front: the question keeps it, for the Escape and the Enter after a refusal.
        window.focus(&held, cx);
        let work = cx.spawn_in(window, async move |this, cx| {
            let from = root.clone();
            let done = cx
                .background_executor()
                .spawn(async move {
                    // The programs of the panes were told to end when the panes were closed: git is asked when they have, or when they will not.
                    worktree::wait_gone(&running, PANES_END_WITHIN);
                    if looked_again {
                        let again = worktree::archive(&from, &from, Mode::Check)?.state;
                        // The same question as the first look: a status that fails again is not a folder with nothing in it.
                        if again.unread {
                            return Err(tr_f!("{why}: look at it again", why = tr!(worktree::UNREAD)));
                        }
                        if again.changed > 0 {
                            return Err(tr!("files in it changed since the question was asked: look at it again").to_string());
                        }
                    }
                    worktree::archive_with(&from, &from, mode, before.as_deref())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.task_archived(done, &name, window, cx));
        });
        if let Some(Dialog::Archive(ask)) = &mut self.task {
            ask.work = Some(work);
        }
        cx.notify();
    }

    /// The task is gone, or git would not: then the question stays, and says why. The panes were closed before git was asked.
    fn task_archived(&mut self, done: Result<worktree::Archived, String>, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let problem = match done {
            Ok(done) if done.removed => {
                self.task = None;
                probe::forget_named("task-");
                // The keyboard goes to the pane in front, as it did when the tabs were closed after the removal: an overview that was up is
                // left, as it was, and not given the keyboard back as Escape does (`keyboard_after_form`).
                self.focus_current(window, cx);
                let told = match (&done.state.branch, done.branch_deleted) {
                    (Some(branch), true) => tr_f!("{name} was archived, and its branch {branch} with it: it was merged.", name = name, branch = branch),
                    (Some(branch), false) => tr_f!("{name} was archived. Its branch {branch} is kept, with its commits.", name = name, branch = branch),
                    (None, _) => tr_f!("{name} was archived.", name = name),
                };
                // The command that the person gave to run before it went is told where it did not end well: the task is gone all the same.
                let told = match removal_command_words(&done.before) {
                    Some(words) => format!("{told} {words}"),
                    None => told,
                };
                cx.emit(WorkspaceEvent::Tell(told));
                cx.notify();
                return;
            }
            Ok(done) => done.kept.unwrap_or_else(|| tr!("it was not taken away").to_string()),
            Err(problem) => problem,
        };
        if let Some(Dialog::Archive(ask)) = &mut self.task {
            ask.working = false;
            ask.work = None;
            ask.problem = Some(sentence(&problem));
        }
        cx.notify();
    }

    // ---- the worktree that a cancelled task leaves --------------------------

    /// Remove worktree, on the line that says a cancelled task left one: the removal that Archive Task makes, with the same guard (the
    /// backend looks first, and what would be lost is not taken away), made away from the window. The line says that it is being done,
    /// and then what came of it.
    pub(super) fn remove_kept_worktree(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.notice(tr!("Removing the worktree\u{2026}"), false, cx);
        let before = self.config.worktree_removed_command.clone();
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { worktree::archive_with(&path, &path, Mode::Remove, before.as_deref()) }).await;
            let _ = this.update(cx, |this, cx| this.kept_worktree_removed(done, cx));
        })
        .detach();
    }

    /// The removal is over: the worktree is gone, or it stays and the line says why.
    fn kept_worktree_removed(&mut self, done: Result<worktree::Archived, String>, cx: &mut Context<Self>) {
        match done {
            Ok(done) if done.removed => match removal_command_words(&done.before) {
                Some(words) => self.notice(tr_f!("Worktree removed. {words}", words = words), true, cx),
                None => self.notice(tr!("Worktree removed"), false, cx),
            },
            Ok(done) => self.notice(kept_words(&done.state, done.kept.as_deref()), true, cx),
            Err(problem) => self.notice(tr_f!("The worktree was not removed: {problem}", problem = problem), true, cx),
        }
    }

    /// The panes that have their shell in the folder of a task that is being taken away are closed, and a tab goes when none of its panes is
    /// left: a split keeps the panes that are somewhere else, and a pinned tab that would be left with none asks, as it
    /// does when it is closed by hand. When every tab goes, a tab in the project is opened first, so that the window is not
    /// left with none. Gives the programs that the closed panes ran, as they were when they were closed (`programs_of`), for the removal
    /// to wait for.
    fn close_tabs_in(&mut self, root: &Path, main: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Vec<u32> {
        let inside: HashSet<PaneId> = self
            .panes
            .iter()
            .filter(|(_, pane)| pane_in(pane.terminal.read(cx).cwd.as_deref(), root))
            .map(|(id, _)| *id)
            .collect();
        let tabs: Vec<(u64, bool, Vec<PaneId>)> = self.tabs.iter().map(|tab| (tab.id, tab.pinned, self.float.panes(tab))).collect();
        let closing = closing_in(&tabs, &inside);
        if closing.tabs_gone >= self.tabs.len() {
            // A main folder that is gone, or that does not answer, is no folder to open a tab in: the tab opens in the folder above the one that was removed.
            let project = main.filter(|folder| super::project_follow::folder_asked(folder) == Some(true)).or_else(|| root.parent().map(Path::to_path_buf));
            self.open_tab(project, None, window, cx);
        }
        let running = self.programs_of(&closing.panes, cx);
        for pane in closing.panes {
            self.close_pane_by_id(pane, window, cx);
        }
        for id in closing.asked {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                self.request_close_tab(ix, window, cx);
            }
        }
        running
    }

    /// What the panes `ids` run, as it is now: each pane's own program (its shell, which the server named when this window looked at the
    /// pane) and what that started. A pane that has ended has none, and a number from another computer is no process here, so a pane on
    /// another computer has none either. It is read BEFORE the panes are closed: closing one makes the server forget it.
    fn programs_of(&self, ids: &[PaneId], cx: &gpui_kit::App) -> Vec<u32> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let mut programs = Vec::new();
        for id in ids {
            let Some(pane) = self.panes.get(id) else { continue };
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost {
                continue;
            }
            let shell = self.session.shell_pid(*id).or_else(|| self.session.panes().iter().find(|info| info.id == *id).map(|info| info.pid));
            let Some(shell) = shell.filter(|pid| *pid > 1) else { continue };
            programs.push(shell);
            if let Ok(shell) = crate::os_process::Pid::try_from(shell) {
                programs.extend(crate::procinfo::child_tree(shell));
            }
        }
        programs
    }

    /// Whether an agent is at work in a pane that has its shell in the folder of a task: what taking the task away cuts
    /// short. The same as the badges of the panes say: a conversation that has a turn going, an agent that says it is working
    /// or waiting, or one whose screen shows it.
    fn task_agent_working(&self, root: &Path, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none()
                && !terminal.lost
                && pane_in(terminal.cwd.as_deref(), root)
                && (terminal.chat().is_some_and(|chat| chat.working.is_some())
                    || terminal.status.as_ref().is_some_and(|status| matches!(status.state, AgentState::Working | AgentState::Waiting))
                    || pane.seen.is_some())
        })
    }

    /// Whether an agent that was taken out into a window of its own is at work in the folder of a task. Its panes are no panes of this window, so taking the task away would
    /// neither stop it nor close its pane, and it would go on working in a folder that is gone: the question says so and does not go on until it is stopped there.
    pub(super) fn task_agent_in_own_window(&self, root: &Path, cx: &gpui_kit::App) -> bool {
        self.agent_window_workspaces().iter().any(|window| window.read(cx).task_agent_working(root, cx))
    }

    /// The programs that the Threads in the folder of a task left running, by name, all panes together and oldest first: the list that the tray over a Thread's
    /// field draws (`thread_programs`), so that the question counts as it does. Taking the task away closes those panes, and what they left goes with them.
    fn task_programs(&self, root: &Path, cx: &gpui_kit::App) -> Vec<String> {
        let told: Vec<crate::running::Left> = self
            .panes
            .iter()
            .filter(|(_, pane)| pane_in(pane.terminal.read(cx).cwd.as_deref(), root))
            .flat_map(|(id, _)| self.thread_programs(*id, cx).unwrap_or_default())
            .collect();
        crate::running::listed(&told)
            .into_iter()
            .map(|left| crate::running::label(left).unwrap_or_else(|| tr!(crate::words_running::PROCESSES.unnamed).to_string()))
            .collect()
    }

    // ---- for a script ---------------------------------------------------------

    /// What the question says, for a script: its title, the lines of words and its button.
    pub(super) fn task_report(&self, cx: &gpui_kit::App) -> String {
        let said = |lines: Vec<(String, Line)>| lines.into_iter().map(|(words, _)| format!("    {words}\n")).collect::<String>();
        match &self.task {
            None => String::new(),
            Some(Dialog::Archive(ask)) => {
                let (lines, risky) = self.archive_task_lines(ask, cx);
                format!(
                    "task archive: {}{}{}{}\n{}{}    button: {}\n",
                    ask.here.name,
                    if risky { ", something would be lost" } else { "" },
                    ask.merged_pr.map(|number| format!(", merged as #{number}")).unwrap_or_default(),
                    ask.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
                    said(lines),
                    self.build_report(&ask.here.root),
                    sheet::archive_button(risky, ask.working),
                )
            }
            Some(Dialog::Merge(ask)) => {
                let sheet = self.merge_task_view(ask);
                format!(
                    "task merge: {}, {}{}{}\n    title: {}\n{}    button: {}\n",
                    ask.here.name,
                    if sheet.ready { "ready" } else { "held" },
                    if ask.working { ", merging" } else { "" },
                    ask.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
                    sheet.title,
                    said(sheet.lines),
                    sheet.button,
                )
            }
            Some(Dialog::Cleanup(sheet)) => self.cleanup_report(sheet),
        }
    }

    // ---- keys ---------------------------------------------------------------

    /// Enter does what the question is for, and Escape puts it away. A task that would lose work is not archived by Enter: it
    /// has a button that says so.
    fn task_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A held key repeats, and a repeat is nobody's second press: Enter and Space act once, with the press that began them. A held Space ticked and unticked a branch at every repeat, and a
        // held Enter outlasted the quiet moment of the second question and answered it. The arrows keep walking, which is what a held arrow is for.
        if event.is_held && self.task.is_some() && matches!(event.keystroke.key.as_str(), "enter" | "space") {
            cx.stop_propagation();
            return;
        }
        match (&self.task, event.keystroke.key.as_str()) {
            // The second question of the branches goes back to the list, and the list is what puts the sheet away.
            (Some(Dialog::Cleanup(sheet)), "escape") if sheet.asks_again() => {
                cx.stop_propagation();
                self.cleanup_back(window, cx);
            }
            (Some(_), "escape") => {
                cx.stop_propagation();
                self.close_task(window, cx);
            }
            (Some(Dialog::Archive(_)), "enter") => {
                cx.stop_propagation();
                self.archive_task_now(false, window, cx);
            }
            // Enter is the sheet's own `Merge into main` and no more: `merge_now` does nothing while the sheet is still looking, holds the
            // merge back, or waits for GitHub.
            (Some(Dialog::Merge(_)), "enter") => {
                cx.stop_propagation();
                self.merge_now(window, cx);
            }
            // The list of branches: Enter is the sheet's own button (the second question comes first where a ticked branch needs it), the
            // arrows walk the rows (Home, End and the page keys go further) and the space bar ticks the row they are on.
            (Some(Dialog::Cleanup(_)), "enter") => {
                cx.stop_propagation();
                self.cleanup_press(window, cx);
            }
            (Some(Dialog::Cleanup(_)), key @ ("up" | "down" | "home" | "end" | "pageup" | "pagedown")) => {
                cx.stop_propagation();
                self.cleanup_step(key, event.is_held, cx);
            }
            (Some(Dialog::Cleanup(_)), "space") => {
                cx.stop_propagation();
                self.cleanup_toggle_at_cursor(cx);
            }
            _ => {}
        }
    }

    // ---- what is drawn ------------------------------------------------------

    /// The question, over the whole window, when there is one.
    pub(super) fn render_task(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        // The sheet holds Tab (`focus_trap`): its stops go round, and the stops of the window behind it, which nobody can see, are never reached.
        let (body, held) = match self.task.as_ref()? {
            Dialog::Archive(ask) => (self.archive_task_body(ask, cx), ask.focus.clone()),
            Dialog::Merge(ask) => (self.merge_task_body(ask, cx), ask.focus.clone()),
            Dialog::Cleanup(sheet) => (self.cleanup_task_body(sheet, window, cx), sheet.focus.clone()),
        };
        let viewport = crate::scale::viewport(window);
        Some(
            div()
                .id("task-dialog")
                .focus_trap("task-trap", &held)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(card_top(f32::from(viewport.height))))
                .bg(theme.scrim)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.task_key(event, window, cx)))
                // A click beside the card puts it away, as it does the palette (and not while something is being done). The root of the sheet
                // tracks a focus handle (`focus_trap`), and GPUI gives the focus to such an element after the element's own listeners have
                // run: without `prevent_default` the keyboard that `close_task` has put back into the window would go into the handle of the
                // sheet that is gone, and no shortcut would work until the next click on a pane.
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    this.close_task(window, cx);
                }))
                .child(widgets::arrive(
                    div()
                        .w(px(TASK_WIDTH))
                        .max_w(gpui_kit::relative(0.94))
                        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                        .child(body),
                    "task-card",
                ))
                .into_any_element(),
        )
    }
}

/// Whether a pane whose shell says it is at `cwd` is in the folder `root` or below it. The two come from different places (the pane's program, and git or
/// `canonical`), and a shell spells a folder as it likes, so the spellings that Windows reads alike are one place (`os_fs::is_within`).
pub(super) fn pane_in(cwd: Option<&Path>, root: &Path) -> bool {
    cwd.is_some_and(|cwd| crate::os_fs::is_within(cwd, root))
}

/// What taking the folder of a task away does to the tabs: the panes that go, the pinned tabs that are asked about
/// instead, and how many tabs go whole.
#[derive(Debug, Default, PartialEq, Eq)]
struct Closing {
    panes: Vec<PaneId>,
    asked: Vec<u64>,
    tabs_gone: usize,
}

/// Of the tabs (id, whether pinned, its panes) and the panes that have their shell in the folder: the panes of the folder
/// go and no others; a tab whose every pane is one of them goes with the last (and counts as gone), unless it is pinned,
/// which is asked about and stays.
fn closing_in(tabs: &[(u64, bool, Vec<PaneId>)], inside: &HashSet<PaneId>) -> Closing {
    let mut closing = Closing::default();
    for (id, pinned, leaves) in tabs {
        let here: Vec<PaneId> = leaves.iter().copied().filter(|pane| inside.contains(pane)).collect();
        if here.is_empty() {
            continue;
        }
        let whole = here.len() == leaves.len();
        if whole && *pinned {
            closing.asked.push(*id);
            continue;
        }
        if whole {
            closing.tabs_gone += 1;
        }
        closing.panes.extend(here);
    }
    closing
}

/// What a line says of the command that the person gave to run before a Worktree goes (`worktree_removed_command`), where it did not end well: nothing
/// where it ended well or there was none. The Worktree is taken away all the same, and what the command said is in the log that is named.
fn removal_command_words(ran: &worktree::Setup) -> Option<String> {
    match ran {
        worktree::Setup::Failed { command, why, log } => {
            Some(tr_f!("Your command before the Worktree was removed failed ({command}: {why}). Its output is in {log}.", command = command, why = why, log = log.display()))
        }
        worktree::Setup::Nothing | worktree::Setup::Done { .. } | worktree::Setup::Stopped { .. } => None,
    }
}

/// What stays of a worktree that was not taken away, and why, in one line: the files that are not committed are named (the first few,
/// the rest counted), and the commits that only the worktree has are counted. When neither is the reason (a worktree that is locked),
/// what the backend said is said as it was.
fn kept_words(state: &worktree::State, why: Option<&str>) -> String {
    let mut reasons: Vec<String> = Vec::new();
    if state.changed > 0 {
        let shown: Vec<&str> = state.files.iter().take(3).map(String::as_str).collect();
        let more = state.changed.saturating_sub(shown.len());
        // Each way of naming the files is a whole sentence with its own verb: the names are the person's, and a language joins them its own way.
        reasons.push(match (shown.as_slice(), more) {
            ([], _) => tr_n!(state.changed, "{count} file is not committed", "{count} files are not committed", count = crate::diff::thousands(state.changed)),
            ([one], 0) => tr_f!("{name} is not committed", name = one),
            ([first, last], 0) => tr_f!("{first} and {last} are not committed", first = first, last = last),
            ([first, second, last], 0) => tr_f!("{first}, {second} and {last} are not committed", first = first, second = second, last = last),
            (shown, more) => tr_n!(
                more,
                "{names} and {left} more are not committed",
                "{names} and {left} more are not committed",
                names = shown.join(", "),
                left = crate::diff::thousands(more)
            ),
        });
    }
    if state.alone > 0 {
        reasons.push(tr_n!(state.alone, "it has {n} commit that no other branch has", "it has {n} commits that no other branch has"));
    }
    if reasons.is_empty() {
        reasons.push(why.unwrap_or(tr!("it was not taken away")).to_string());
    }
    match reasons.as_slice() {
        [first, second, ..] => tr_f!("Worktree kept: {first}, and {second}", first = first, second = second),
        [one] => tr_f!("Worktree kept: {}", one),
        [] => String::new(),
    }
}

/// How a line of a dialog is to be read.
#[derive(Clone, Copy)]
enum Line {
    Plain,
    Good,
    Warning,
    Bad,
}

/// The question of an Archive Task put over the window by hand, with nothing asked of git: for the tests of the parts of the window that a
/// sheet comes up over (the Board), which need a sheet and not what it says.
#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    pub(in crate::workspace) fn put_up_an_archive_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = worktree::Here { root: PathBuf::from("/projects/alpha-worktrees/fix"), name: "fix".to_string(), branch: Some("cursio/fix".to_string()) };
        let state = worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), ..Default::default() };
        let ask = ArchiveTask { here, standing: Some(Ok((state, None))), working: false, problem: None, focus: cx.focus_handle(), work: None, merged_pr: None };
        let held = ask.focus.clone();
        self.task = Some(Dialog::Archive(Box::new(ask)));
        window.focus(&held, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_a_task_away_closes_its_panes_and_not_the_other_panes_of_a_split() {
        let inside: HashSet<PaneId> = [1, 3, 4, 5].into_iter().collect();
        let tabs = vec![
            (10, false, vec![1, 2]),
            (11, false, vec![3]),
            (12, true, vec![4]),
            (13, true, vec![5, 6]),
            (14, false, vec![7]),
        ];
        let closing = closing_in(&tabs, &inside);
        assert_eq!(closing.panes, vec![1, 3, 5], "pane 2 and pane 6 are somewhere else, and pane 7 is in a tab of its own");
        assert_eq!(closing.asked, vec![12], "the pinned tab that would be left with no pane is asked about, and stays");
        assert_eq!(closing.tabs_gone, 1, "only the tab whose every pane is in the folder goes whole");
        assert_eq!(closing_in(&tabs, &HashSet::new()), Closing::default(), "a folder with no pane in it closes nothing");
        // Every tab in the folder: all go, and the window is not left with none (the caller opens a tab first).
        let alone = closing_in(&[(1, false, vec![1]), (2, false, vec![2, 3])], &[1, 2, 3].into_iter().collect());
        assert_eq!((alone.tabs_gone, alone.panes), (2, vec![1, 2, 3]));
    }

    #[test]
    fn what_the_backend_says_in_lower_case_is_said_as_a_sentence() {
        assert_eq!(sentence("a task needs a name"), "A task needs a name.");
        assert_eq!(sentence("é"), "É.");
        assert_eq!(sentence(""), "");
    }

    /// How a worktree stands that has this much in it: the files not committed (named as the backend names them) and the commits that
    /// no other branch has.
    fn left(changed: usize, files: &[&str], alone: usize) -> worktree::State {
        worktree::State { changed, files: files.iter().map(|name| name.to_string()).collect(), alone, ..Default::default() }
    }

    #[test]
    fn a_worktree_that_stays_says_what_is_in_the_way_by_name_in_one_line() {
        assert_eq!(kept_words(&left(1, &["notes.txt"], 0), None), "Worktree kept: notes.txt is not committed");
        assert_eq!(kept_words(&left(2, &["a.txt", "b.txt"], 0), None), "Worktree kept: a.txt and b.txt are not committed");
        assert_eq!(kept_words(&left(3, &["a", "b", "c"], 0), None), "Worktree kept: a, b and c are not committed");
        // More than three: the first three are named and the rest counted, whatever the backend kept by name.
        let many: Vec<String> = (0..8).map(|n| format!("f{n}.rs")).collect();
        let names: Vec<&str> = many.iter().map(String::as_str).collect();
        assert_eq!(kept_words(&left(4, &names[..4], 0), None), "Worktree kept: f0.rs, f1.rs, f2.rs and 1 more are not committed");
        assert_eq!(kept_words(&left(11, &names, 0), None), "Worktree kept: f0.rs, f1.rs, f2.rs and 8 more are not committed");
        // A folder that is all new is one name, as git says it.
        assert_eq!(kept_words(&left(1, &["scratch/"], 0), None), "Worktree kept: scratch/ is not committed");
        // b205: the files that are counted, because none is named or because they are the rest, have their thousands told apart from 1,000.
        assert_eq!(kept_words(&left(1432, &[], 0), None), "Worktree kept: 1,432 files are not committed");
        assert_eq!(kept_words(&left(1432, &names, 0), None), "Worktree kept: f0.rs, f1.rs, f2.rs and 1,429 more are not committed");
        assert_eq!(kept_words(&left(999, &[], 0), None), "Worktree kept: 999 files are not committed");
        // Commits that only the worktree has, with or without files.
        assert_eq!(kept_words(&left(0, &[], 1), None), "Worktree kept: it has 1 commit that no other branch has");
        assert_eq!(kept_words(&left(0, &[], 3), None), "Worktree kept: it has 3 commits that no other branch has");
        assert_eq!(
            kept_words(&left(1, &["notes.txt"], 2), None),
            "Worktree kept: notes.txt is not committed, and it has 2 commits that no other branch has"
        );
    }

    #[test]
    fn what_the_backend_said_is_said_when_no_file_or_commit_is_the_reason() {
        let locked = "it is locked: unlock it with git first";
        assert_eq!(kept_words(&left(0, &[], 0), Some(locked)), format!("Worktree kept: {locked}"));
        assert_eq!(kept_words(&left(0, &[], 0), None), "Worktree kept: it was not taken away");
        // With a file in the way, that is the reason, and not what git added to it.
        assert_eq!(kept_words(&left(1, &["a"], 0), Some(locked)), "Worktree kept: a is not committed");
    }

    #[test]
    fn the_card_ends_inside_the_window_and_one_that_fits_is_left_alone() {
        for height in [360.0, 400.0, 600.0, 836.0, 1400.0] {
            assert!(card_top(height) + card_room(height) <= height, "at {height} the card ends inside the window");
            assert!(card_room(height) >= CARD_LEAST);
        }
        // The smallest window: 12 per cent of 360 is 43.2 under the top, and the margin at the foot is 16.
        assert!((card_room(360.0) - 300.8).abs() < 0.01, "{}", card_room(360.0));
        // A window of an ordinary size has room for a card with everything open, so nothing is cut or scrolled there.
        assert!(card_room(836.0) > 600.0);
        assert_eq!(card_room(100.0), CARD_LEAST, "a window too small for it still keeps the head and a few lines");
    }

    fn project(unborn: bool, branches: &[&str]) -> worktree::Project {
        worktree::Project {
            top: PathBuf::from("/p"),
            main: PathBuf::from("/p"),
            branch: Some("main".to_string()),
            branches: branches.iter().map(|branch| branch.to_string()).collect(),
            remote_branches: Vec::new(),
            in_use: Vec::new(),
            carry: Vec::new(),
            caches: Vec::new(),
            include_folders: Vec::new(),
            cow: None,
            setup: None,
            trouble: None,
            unborn,
        }
    }

    #[test]
    fn a_branch_that_has_no_commit_is_not_offered_to_make_a_task_from() {
        let mut one = project(false, &["main", "feature-x"]);
        one.branch = Some("feature-x".to_string());
        assert_eq!(bases_of(&one), ["feature-x", "main"], "the branch that is checked out comes first");
        let mut begun = project(true, &["main"]);
        begun.branch = Some("new".to_string());
        assert_eq!(bases_of(&begun), ["main"], "a branch that was begun with nothing committed has nothing to start from");
        assert!(bases_of(&project(true, &[])).is_empty());
    }
}
