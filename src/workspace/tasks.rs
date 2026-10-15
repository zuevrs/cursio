//! Tasks, in the window: a git worktree and an agent in it, made in one step (New Task, in the palette), and taken away
//! in one step when the work is over (Archive Task). What a task is, and what it takes to make one or to take one away
//! without losing work, is `worktree`; this file is the form that asks for one, the question that asks before one goes,
//! and what happens to the tabs on the way. Nothing is run on the window's thread that waits for git or for the
//! project's setup: the form says what is being done while that runs, and what goes wrong is said in words, in the
//! form, so that the name that was typed is not lost.

use super::*;
use crate::worktree::{self, Mode};

/// The branches that the form offers to make a task from: the rest are a word away on the command line.
const MOST_BASES: usize = 12;

/// How wide the form and the question are.
const TASK_WIDTH: f32 = 540.0;

/// What is asked of the person over the window: one thing at a time.
pub(super) enum Dialog {
    New(Box<NewTask>),
    Archive(Box<ArchiveTask>),
}

/// How far the making of a task has come, which is what Cancel does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Git makes the worktree (or has not begun): Cancel lets that step end and goes no further.
    Git,
    /// The project's setup runs: Cancel ends it.
    Setup,
}

/// The form of a new task.
pub(super) struct NewTask {
    name: Entity<Field>,
    /// Known git repositories the person can create the task in (current tab's repo, recent projects, scanned projects).
    repos: Vec<PathBuf>,
    repo: Option<usize>,
    /// What the project is, once git has said (it is asked away from the window); why it is none, if it is none.
    project: Option<Result<worktree::Project, String>>,
    /// The folder of the config that holds the tasks of every project, or what is wrong with it.
    dir: Result<Option<PathBuf>, String>,
    agents: Vec<Agent>,
    agent: Option<usize>,
    /// The branches to make it from, the one that is checked out first, and the one that is chosen.
    bases: Vec<String>,
    base: usize,
    /// What is being done, in words, while the task is made.
    making: Option<String>,
    /// How far it has come, and the request to stop it that Cancel makes (a new one for each try).
    step: Step,
    stop: worktree::Stop,
    problem: Option<String>,
    work: Option<Task<()>>,
    _typing: Subscription,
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
}

/// A sentence that begins with a capital letter, for what `worktree` says in lower case.
fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect::<String>() + ".",
        None => String::new(),
    }
}

/// Names for a line of the form: the first few, and how many more there are (`.worktreeinclude` can name a hundred files).
fn names_shown(names: &[String]) -> String {
    const SHOWN: usize = 6;
    match names.split_at_checked(SHOWN) {
        Some((first, more)) if !more.is_empty() => format!("{} and {} more", first.join(", "), more.len()),
        _ => names.join(", "),
    }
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

    /// The line the name of a new task is typed in, for a script that types.
    pub(super) fn task_field(&self) -> Option<Entity<Field>> {
        match &self.task {
            Some(Dialog::New(form)) => Some(form.name.clone()),
            _ => None,
        }
    }

    /// Whether something is being done that cannot be taken back: the question is not to be closed over it.
    fn task_busy(&self) -> bool {
        match &self.task {
            Some(Dialog::New(form)) => form.making.is_some(),
            Some(Dialog::Archive(ask)) => ask.working,
            None => false,
        }
    }

    /// Puts the form away (not while a task is being made).
    pub(super) fn close_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.task_busy() || self.task.is_none() {
            return;
        }
        self.task = None;
        probe::forget_named("task-");
        self.focus_current(window, cx);
        cx.notify();
    }

    /// Cancel and Escape. Over a task that is being made they stop it: the setup is ended, or, while git is making the worktree,
    /// git is let finish and the setup is not run; the form goes when that is done, and the worktree is kept. Anywhere else
    /// they put the form away.
    pub(super) fn cancel_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && form.making.is_some()
        {
            if !form.stop.asked() {
                form.stop.ask();
                let words = match form.step {
                    Step::Git => "Stopping: git is let finish first\u{2026}",
                    Step::Setup => "Stopping the setup\u{2026}",
                };
                form.making = Some(words.to_string());
                cx.notify();
            }
            return;
        }
        self.close_task(window, cx);
    }

    // ---- a new task ---------------------------------------------------------

    /// Opens the form: a name, the agent, the branch to start from, and a line that says where it all goes. The project is
    /// looked at away from the window, and the form is there while that is done.
    pub(super) fn open_new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            cx.emit(WorkspaceEvent::Tell("A task is made on this Mac, from a tab of this Mac: this tab is on another computer.".to_string()));
            return;
        }
        let Some(from) = self.current_directory(cx) else {
            cx.emit(WorkspaceEvent::Tell("There is no folder to make a task from.".to_string()));
            return;
        };
        let theme = self.theme;
        let name = cx.new(|cx| Field::new("Name it, like fix-login", theme, 13.0, window, cx));
        let typing = cx.subscribe_in(&name, window, |this, _, _: &FieldEvent, _, cx| this.task_typed(cx));
        let focus = name.read(cx).focus.clone();
        window.focus(&focus, cx);
        let home = crate::procinfo::home();
        let dir = match self.config.worktree_dir.as_deref() {
            Some(setting) => worktree::resolve_dir(setting, home.as_deref()).map(Some),
            None => Ok(None),
        };
        let agents = agents::available(&self.candidates, &self.found);
        let agent = if agents.is_empty() { None } else { Some(0) };
        let current_repo = projects::find(&from, home.as_deref()).map(|found| found.root);
        let mut repos: Vec<PathBuf> = Vec::new();
        if let Some(root) = &current_repo {
            repos.push(root.clone());
        }
        for recent in self.projects.recents.list() {
            if !repos.contains(recent) && recent.is_dir() {
                repos.push(recent.clone());
            }
        }
        for scanned in &self.projects.scanned {
            if !repos.contains(scanned) && scanned.is_dir() {
                repos.push(scanned.clone());
            }
        }
        repos.truncate(8);
        // When opened from a non-git folder (like /tmp) in interactive use, fall back to the most recent git repository
        // so the person can create a task immediately without switching folders first.
        let (look_from, repo) = if current_repo.is_some() {
            (from, Some(0))
        } else if std::env::var_os("CURSIO_SCRIPT").is_none() && let Some(first) = repos.first().cloned() {
            (first, Some(0))
        } else {
            (from, None)
        };
        let work = cx.spawn(async move |this, cx| {
            let project = cx.background_executor().spawn(async move { worktree::look(&look_from) }).await;
            let _ = this.update(cx, |this, cx| this.task_looked(project, cx));
        });
        self.task = Some(Dialog::New(Box::new(NewTask {
            name,
            repos,
            repo,
            project: None,
            dir,
            agents,
            agent,
            bases: Vec::new(),
            base: 0,
            making: None,
            step: Step::Git,
            stop: worktree::Stop::default(),
            problem: None,
            work: Some(work),
            _typing: typing,
        })));
        cx.notify();
    }

    fn task_pick_repo(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &mut self.task else {
            return;
        };
        if form.making.is_some() || ix >= form.repos.len() || form.repo == Some(ix) {
            return;
        }
        let from = form.repos[ix].clone();
        form.repo = Some(ix);
        form.project = None;
        form.bases.clear();
        form.base = 0;
        form.problem = None;
        probe::forget_named("task-base-");
        form.work = Some(cx.spawn(async move |this, cx| {
            let project = cx.background_executor().spawn(async move { worktree::look(&from) }).await;
            let _ = this.update(cx, |this, cx| this.task_looked(project, cx));
        }));
        cx.notify();
    }

    /// Git has said what the project is.
    fn task_looked(&mut self, project: Result<worktree::Project, String>, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &mut self.task else {
            return;
        };
        if let Ok(project) = &project {
            // The branch that is checked out is the one to start from, unless another is chosen.
            let mut bases: Vec<String> = project.branch.iter().cloned().collect();
            for branch in &project.branches {
                if !bases.contains(branch) {
                    bases.push(branch.clone());
                }
            }
            bases.truncate(MOST_BASES);
            form.bases = bases;
            form.base = 0;
        }
        form.project = Some(project);
        form.work = None;
        cx.notify();
    }

    /// The name is different: what was said to be wrong with the last one is not said of this one.
    fn task_typed(&mut self, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.problem = None;
        }
        cx.notify();
    }

    fn task_pick_agent(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && form.making.is_none()
            && ix < form.agents.len()
        {
            form.agent = Some(ix);
            cx.notify();
        }
    }

    fn task_pick_base(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task
            && form.making.is_none()
            && ix < form.bases.len()
        {
            form.base = ix;
            form.problem = None;
            cx.notify();
        }
    }

    /// Makes the task: the worktree and the files away from the window, then the project's setup if it has one (which can
    /// take minutes, and the form says so), and then the tab.
    pub(super) fn create_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::New(form)) = &mut self.task else {
            return;
        };
        if form.making.is_some() {
            return;
        }
        let typed = form.name.read(cx).text().to_string();
        let project = match &form.project {
            Some(Ok(project)) => project.clone(),
            Some(Err(problem)) => {
                form.problem = Some(problem.clone());
                cx.notify();
                return;
            }
            None => {
                form.problem = Some("The project is still being looked at: a moment.".to_string());
                cx.notify();
                return;
            }
        };
        let dir = match &form.dir {
            Ok(dir) => dir.clone(),
            Err(problem) => {
                form.problem = Some(problem.clone());
                cx.notify();
                return;
            }
        };
        if let Err(problem) = worktree::tidy_name(&typed) {
            form.problem = Some(sentence(&problem));
            cx.notify();
            return;
        }
        let base = form.bases.get(form.base).cloned();
        let agent = form.agent.and_then(|ix| form.agents.get(ix).cloned());
        let cow_cfg = self.config.worktree_cow;
        form.making = Some("Making the worktree\u{2026}".to_string());
        form.step = Step::Git;
        form.stop = worktree::Stop::default();
        let stop = form.stop.clone();
        form.problem = None;
        form.work = Some(cx.spawn_in(window, async move |this, cx| {
            let first = cx
                .background_executor()
                .spawn({
                    let stop = stop.clone();
                    async move {
                        let cow = if !cow_cfg { Some(false) } else { project.cow.or(Some(cow_cfg)) };
                        let options = worktree::Options { branch: None, dir, cow };
                        let plan = worktree::plan(&project, &typed, base.as_deref(), &options)?;
                        let made = worktree::make_files_unless(&plan, &stop)?;
                        Ok::<_, String>((plan, made))
                    }
                })
                .await;
            let (plan, made) = match first {
                Ok(done) => done,
                Err(problem) => {
                    let _ = this.update_in(cx, |this, window, cx| this.task_failed(sentence(&problem), window, cx));
                    return;
                }
            };
            // The setup is what can take a while: it is said, and the form stays up. A Cancel that came while git worked
            // is the last word: the setup is not started.
            let made = match plan.project.setup.clone() {
                Some(command) if !stop.asked() => {
                    let _ = this.update(cx, |this, cx| this.task_says(format!("Running the setup: {command}"), cx));
                    let (again, stop) = (plan.clone(), stop.clone());
                    cx.background_executor().spawn(async move { worktree::make_setup_unless(&again, made, &stop) }).await
                }
                _ => made,
            };
            let _ = this.update_in(cx, |this, window, cx| this.task_made(&plan, made, agent, window, cx));
        }));
        cx.notify();
    }

    /// What is being done now: the setup runs (and what Cancel does is another thing from now on). A Cancel that has come
    /// keeps its own words.
    fn task_says(&mut self, words: String, cx: &mut Context<Self>) {
        if let Some(Dialog::New(form)) = &mut self.task {
            form.step = Step::Setup;
            if !form.stop.asked() {
                form.making = Some(words);
            }
            cx.notify();
        }
    }

    /// The task could not be made: the form stays, with the name that was typed, and says why. After a Cancel it does not
    /// stay (the person asked to be out of it): the reason is said in a note.
    fn task_failed(&mut self, problem: String, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.task, Some(Dialog::New(form)) if form.stop.asked()) {
            self.task = None;
            probe::forget_named("task-");
            self.focus_current(window, cx);
            let said = if problem == sentence(worktree::STOPPED_FIRST) { "Stopped: nothing was made.".to_string() } else { format!("Stopped. {problem}") };
            cx.emit(WorkspaceEvent::Tell(said));
            cx.notify();
            return;
        }
        if let Some(Dialog::New(form)) = &mut self.task {
            form.making = None;
            form.problem = Some(problem);
            form.work = None;
            cx.notify();
        }
    }

    /// The person cancelled and git had made the worktree, or the setup was ended: no tab is opened and no agent started. What
    /// is made is kept (nothing of a person's is taken away by a Cancel), and the note says where it is and how it goes.
    fn task_stopped(&mut self, made: &worktree::Made, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
        let began = matches!(made.setup, worktree::Setup::Stopped { .. });
        let home = crate::procinfo::home();
        cx.emit(WorkspaceEvent::Tell(format!(
            "{} The worktree is kept at {}; Archive Task removes it.",
            if began { "Setup stopped." } else { "Stopped before the setup." },
            worktree::shown(&made.path, home.as_deref())
        )));
        cx.notify();
    }

    /// The task is made: a tab in its folder with the agent started as "New session" starts it, named after the task.
    fn task_made(&mut self, plan: &worktree::Plan, made: worktree::Made, agent: Option<Agent>, window: &mut Window, cx: &mut Context<Self>) {
        // A Cancel that came before the tab was opened is the last word, also when the setup had just ended.
        let stopped = matches!(&self.task, Some(Dialog::New(form)) if form.stop.asked());
        self.task = None;
        probe::forget_named("task-");
        if stopped {
            self.task_stopped(&made, window, cx);
            return;
        }
        let input = agent.map(|agent| format!("{}\r", agent.command));
        self.open_tab(Some(made.path.clone()), input, window, cx);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.name = tabs::clean_name(&plan.name);
        }
        self.touch(cx);
        // A setup that did not end well is no reason to undo the task: it is there, and what the setup said is kept.
        if let worktree::Setup::Failed { command, why, log } = &made.setup {
            cx.emit(WorkspaceEvent::Tell(format!(
                "The setup of {} did not end well ({command}: {why}). What it said is in {}.",
                plan.name,
                log.display()
            )));
        } else if let Some(note) = made.notes.first() {
            cx.emit(WorkspaceEvent::Tell(note.clone()));
        }
        cx.notify();
    }

    // ---- taking a task away -------------------------------------------------

    /// Opens the question for the task that the tab in front is in: how it stands is looked at first, away from the window.
    pub(super) fn open_archive_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.task_here(cx) else {
            cx.emit(WorkspaceEvent::Tell("This tab is not in a task that Cursio made.".to_string()));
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
        self.task = Some(Dialog::Archive(Box::new(ArchiveTask { here, standing: None, working: false, problem: None, focus, work: Some(work) })));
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
    pub(super) fn archive_task_now(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Archive(ask)) = &mut self.task else {
            return;
        };
        let (at_risk, main) = match &ask.standing {
            Some(Ok((state, main))) if !ask.working => (state.at_risk(), main.clone()),
            _ => return,
        };
        if at_risk && !force {
            return;
        }
        let (root, name) = (ask.here.root.clone(), ask.here.name.clone());
        let mode = if force { Mode::Force } else { Mode::Remove };
        ask.working = true;
        ask.problem = None;
        ask.work = Some(cx.spawn_in(window, async move |this, cx| {
            let from = root.clone();
            let done = cx.background_executor().spawn(async move { worktree::archive(&from, &from, mode) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.task_archived(done, &root, &name, main, window, cx));
        }));
        cx.notify();
    }

    /// The task is gone, or git would not: then the question stays, and says why.
    fn task_archived(
        &mut self,
        done: Result<worktree::Archived, String>,
        root: &Path,
        name: &str,
        main: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let problem = match done {
            Ok(done) if done.removed => {
                self.task = None;
                probe::forget_named("task-");
                self.close_tabs_in(root, main, window, cx);
                let told = match (&done.state.branch, done.branch_deleted) {
                    (Some(branch), true) => format!("{name} was archived, and its branch {branch} with it: it was merged."),
                    (Some(branch), false) => format!("{name} was archived. Its branch {branch} is kept, with its commits."),
                    (None, _) => format!("{name} was archived."),
                };
                cx.emit(WorkspaceEvent::Tell(told));
                cx.notify();
                return;
            }
            Ok(done) => done.kept.unwrap_or_else(|| "it was not taken away".to_string()),
            Err(problem) => problem,
        };
        if let Some(Dialog::Archive(ask)) = &mut self.task {
            ask.working = false;
            ask.work = None;
            ask.problem = Some(sentence(&problem));
        }
        cx.notify();
    }

    /// The panes that have their shell in the folder that is gone are closed, and a tab goes when none of its panes is
    /// left: a split keeps the panes that are somewhere else, and a pinned tab that would be left with none asks, as it
    /// does when it is closed by hand. When every tab goes, a tab in the project is opened first, so that the window is not
    /// left with none.
    fn close_tabs_in(&mut self, root: &Path, main: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let inside: HashSet<PaneId> = self
            .panes
            .iter()
            .filter(|(_, pane)| pane.terminal.read(cx).cwd.as_deref().is_some_and(|cwd| cwd.starts_with(root)))
            .map(|(id, _)| *id)
            .collect();
        let tabs: Vec<(u64, bool, Vec<PaneId>)> = self.tabs.iter().map(|tab| (tab.id, tab.pinned, tab.root.leaves())).collect();
        let closing = closing_in(&tabs, &inside);
        if closing.tabs_gone >= self.tabs.len() {
            let project = main.filter(|folder| folder.is_dir()).or_else(|| root.parent().map(Path::to_path_buf));
            self.open_tab(project, None, window, cx);
        }
        for pane in closing.panes {
            self.close_pane_by_id(pane, window, cx);
        }
        for id in closing.asked {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                self.request_close_tab(ix, window, cx);
            }
        }
    }

    /// Whether an agent is at work in a pane that has its shell in the folder of a task: what taking the task away cuts
    /// short. The same as the badges of the panes say: a conversation that has a turn going, an agent that says it is working
    /// or waiting, or one whose screen shows it.
    fn task_agent_working(&self, root: &Path, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none()
                && !terminal.lost
                && terminal.cwd.as_deref().is_some_and(|cwd| cwd.starts_with(root))
                && (terminal.chat().is_some_and(|chat| chat.working.is_some())
                    || terminal.status.as_ref().is_some_and(|status| matches!(status.state, AgentState::Working | AgentState::Waiting))
                    || pane.seen.is_some())
        })
    }

    /// The scheme changed while the form is open, as the system's light and dark can do by themselves: the field of
    /// the name is the one part of it that holds its colours.
    pub(super) fn task_dress(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        if let Some(Dialog::New(form)) = &self.task {
            form.name.update(cx, |field, cx| field.set_theme(theme, cx));
        }
    }

    // ---- for a script ---------------------------------------------------------

    /// What the form says, for a script: what is typed and chosen, the lines under it, and what is being done.
    pub(super) fn task_report(&self, cx: &gpui_kit::App) -> String {
        let said = |lines: Vec<(String, Line)>| lines.into_iter().map(|(words, _)| format!("    {words}\n")).collect::<String>();
        match &self.task {
            None => String::new(),
            Some(Dialog::New(form)) => {
                let typed = form.name.read(cx).text().to_string();
                format!(
                    "task form: name {typed:?}, agent {}, from {}{}{}\n{}",
                    form.agent.and_then(|ix| form.agents.get(ix)).map_or("none", |agent| agent.name.as_str()),
                    form.bases.get(form.base).map_or("(not known yet)", String::as_str),
                    form.making.as_ref().map(|words| format!(", doing: {words}")).unwrap_or_default(),
                    form.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
                    said(self.new_task_lines(form, &typed)),
                )
            }
            Some(Dialog::Archive(ask)) => {
                let (lines, risky) = self.archive_task_lines(ask, cx);
                format!(
                    "task archive: {}{}{}\n{}",
                    ask.here.name,
                    if risky { ", something would be lost" } else { "" },
                    ask.problem.as_ref().map(|problem| format!(", problem: {problem}")).unwrap_or_default(),
                    said(lines),
                )
            }
        }
    }

    // ---- keys ---------------------------------------------------------------

    /// Enter does what the form is for, and Escape puts it away. A task that would lose work is not archived by Enter: it
    /// has a button that says so.
    fn task_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.task, event.keystroke.key.as_str()) {
            (Some(_), "escape") => {
                cx.stop_propagation();
                self.cancel_task(window, cx);
            }
            (Some(Dialog::New(_)), "enter") => {
                cx.stop_propagation();
                self.create_task(window, cx);
            }
            (Some(Dialog::Archive(_)), "enter") => {
                cx.stop_propagation();
                self.archive_task_now(false, window, cx);
            }
            _ => {}
        }
    }

    // ---- what is drawn ------------------------------------------------------

    /// The form or the question, over the whole window, when there is one.
    pub(super) fn render_task(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let (body, focus) = match self.task.as_ref()? {
            Dialog::New(form) => (self.new_task_body(form, cx), None),
            Dialog::Archive(ask) => (self.archive_task_body(ask, cx), Some(ask.focus.clone())),
        };
        let viewport = crate::scale::viewport(window);
        Some(
            div()
                .id("task-dialog")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(px((f32::from(viewport.height) * 0.12).max(40.0)))
                .bg(theme.scrim)
                .when_some(focus, |root, focus| root.track_focus(&focus))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.task_key(event, window, cx)))
                // A click beside the card puts it away, as it does the palette (and not while something is being done).
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_task(window, cx)))
                .child(widgets::arrive(
                    widgets::card(theme)
                        .w(px(TASK_WIDTH))
                        .max_w(gpui_kit::relative(0.94))
                        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                        .child(body),
                    "task-card",
                ))
                .into_any_element(),
        )
    }

    /// The first lines of a dialog: what it is, and in a word what it does.
    fn task_head(&self, title: String, said: &'static str) -> gpui_kit::AnyElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(div().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(title)))
            .child(div().text_size(px(12.5)).text_color(theme.text_dim).child(said))
            .into_any_element()
    }

    /// A line of what is going to happen, or of what is wrong: the second in the colour of a warning.
    fn task_line(&self, words: String, how: Line) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ink = match how {
            Line::Plain => theme.text_dim,
            Line::Good => theme.ok,
            Line::Warning => theme.warn,
            Line::Bad => theme.danger,
        };
        div().text_size(px(12.5)).text_color(ink).child(SharedString::from(words)).into_any_element()
    }

    /// The small word above a thing to choose.
    fn task_label(&self, words: &'static str) -> gpui_kit::AnyElement {
        div()
            .text_size(px(11.5))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(self.theme.text_faint)
            .child(words)
            .into_any_element()
    }

    /// What is said at the foot: what is being done, or what went wrong.
    fn task_status(&self, making: Option<&String>, problem: Option<&String>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        match (making, problem) {
            (Some(words), _) => Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(widgets::spinner(14.0, theme.accent, "task-spinner"))
                    .child(div().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(words.clone())))
                    .into_any_element(),
            ),
            (None, Some(problem)) => Some(self.task_line(problem.clone(), Line::Bad)),
            _ => None,
        }
    }

    /// Where it all goes, as far as it is known before anything is made: the lines under the choices of the form.
    fn new_task_lines(&self, form: &NewTask, typed: &str) -> Vec<(String, Line)> {
        let home = crate::procinfo::home();
        let mut lines: Vec<(String, Line)> = Vec::new();
        match &form.project {
            None => lines.push(("Looking at the project\u{2026}".to_string(), Line::Plain)),
            Some(Err(problem)) => lines.push((sentence(problem), Line::Bad)),
            Some(Ok(project)) => {
                match worktree::tidy_name(typed) {
                    Err(_) if typed.trim().is_empty() => lines.push((
                        "It gets a folder of its own next to the project, and a branch of its own.".to_string(),
                        Line::Plain,
                    )),
                    Err(problem) => lines.push((sentence(&problem), Line::Warning)),
                    Ok(name) => match &form.dir {
                        Err(problem) => lines.push((problem.clone(), Line::Bad)),
                        Ok(dir) => {
                            if let Some(path) = worktree::place(&project.main, &name, dir.as_deref()) {
                                lines.push((
                                    format!("Goes to {}, on a new branch cursio/{name}.", worktree::shown(&path, home.as_deref())),
                                    Line::Plain,
                                ));
                            }
                        }
                    },
                }
                // What goes into it besides the files: the folders that `.worktreeinclude` names, which are cloned, not copied.
                let copies = (!project.carry.is_empty()).then(|| format!("Copies {} into it.", names_shown(&project.carry)));
                let clones = (!project.include_folders.is_empty())
                    .then(|| format!("Clones {} into it, with Copy-on-Write.", names_shown(&project.include_folders)));
                if copies.is_none() && clones.is_none() {
                    lines.push(("No file is copied into it.".to_string(), Line::Plain));
                }
                lines.extend(copies.into_iter().chain(clones).map(|line| (line, Line::Plain)));
                if let Some(setup) = &project.setup {
                    lines.push((format!("Then runs {setup} in it, once."), Line::Plain));
                }
                if let Some(trouble) = &project.trouble {
                    lines.push((sentence(trouble), Line::Warning));
                }
            }
        }
        lines
    }

    fn new_task_body(&self, form: &NewTask, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let typed = form.name.read(cx).text().to_string();
        let busy = form.making.is_some();
        let lines = self.new_task_lines(form, &typed);
        let field = probe::named(
            div()
                .h(px(controls::CONTROL))
                .px(px(controls::MD))
                .flex()
                .items_center()
                .rounded(px(controls::RADIUS))
                .bg(theme.chip)
                .border_1()
                .border_color(theme.overlay_border)
                .child(div().flex_1().min_w_0().child(form.name.clone())),
            || "task-name".to_string(),
        );
        let repos = (!form.repos.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(controls::SM))
                .children(form.repos.iter().enumerate().map(|(ix, root)| {
                    let active = form.repo == Some(ix);
                    let label = root.file_name().and_then(|n| n.to_str()).unwrap_or("repo").to_string();
                    let pill = div()
                        .id(("task-repo", ix))
                        .h(px(28.0))
                        .px(px(controls::MD))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .rounded(px(controls::RADIUS))
                        .bg(if active { crate::theme::mix(theme.chip, theme.accent, 0.16) } else { theme.chip })
                        .border_1()
                        .border_color(if active { theme.accent.opacity(0.65) } else { theme.overlay_border })
                        .cursor_pointer()
                        .hover(|s| s.bg(if active { crate::theme::mix(theme.chip, theme.accent, 0.22) } else { theme.pill_hover }))
                        .text_size(px(12.0))
                        .font_weight(if active { gpui_kit::FontWeight::SEMIBOLD } else { gpui_kit::FontWeight::MEDIUM })
                        .text_color(if active { theme.text } else { theme.text_dim })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_pick_repo(ix, cx)))
                        .child(glyph(assets::FOLDER, controls::ICON_SMALL, if active { theme.accent } else { theme.text_faint }))
                        .child(SharedString::from(label.clone()));
                    probe::named(pill, move || format!("task-repo-{}", probe::slug(&label, || ix.to_string())))
                }))
                .into_any_element()
        });
        let agents = if form.agents.is_empty() {
            self.task_line("No agent was found: the task opens as a shell.".to_string(), Line::Plain)
        } else {
            div()
                .flex()
                .flex_wrap()
                .gap(px(controls::SM))
                .children(form.agents.iter().enumerate().map(|(ix, agent)| {
                    let active = form.agent == Some(ix);
                    let name = agent.name.clone();
                    let face = mark::auto_logo(&agent.name)
                        .or_else(|| mark::auto_logo(&agent.command))
                        .map_or(widgets::Face::Glyph(assets::BOT), widgets::Face::Logo);
                    let rgb = crate::mark::auto_rgb(&name);
                    let brand: gpui_kit::Hsla = gpui_kit::rgb(rgb).into();
                    let tile = widgets::brand_tile(18.0, 4.5, rgb, face, None, theme);
                    let chip = div()
                        .id(("task-agent", ix))
                        .h(px(30.0))
                        .pl(px(6.0))
                        .pr(px(10.0))
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .rounded(px(controls::RADIUS))
                        .bg(if active { crate::theme::mix(theme.chip, brand, 0.16) } else { theme.chip })
                        .border_1()
                        .border_color(if active { brand.opacity(0.65) } else { theme.overlay_border })
                        .cursor_pointer()
                        .hover(|s| s.bg(if active { crate::theme::mix(theme.chip, brand, 0.22) } else { theme.pill_hover }))
                        .text_size(px(12.0))
                        .font_weight(if active { gpui_kit::FontWeight::SEMIBOLD } else { gpui_kit::FontWeight::MEDIUM })
                        .text_color(if active { theme.text } else { theme.text_dim })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_pick_agent(ix, cx)))
                        .child(tile)
                        .child(SharedString::from(name.clone()));
                    probe::named(chip, move || format!("task-agent-{}", probe::slug(&name, || ix.to_string())))
                }))
                .into_any_element()
        };
        let bases = div()
            .flex()
            .flex_wrap()
            .gap(px(controls::SM))
            .children(form.bases.iter().enumerate().map(|(ix, branch)| {
                let active = form.base == ix;
                let name = branch.clone();
                let chip = div()
                    .id(("task-base", ix))
                    .h(px(28.0))
                    .px(px(controls::MD))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .rounded(px(controls::RADIUS))
                    .bg(if active { crate::theme::mix(theme.chip, theme.accent, 0.16) } else { theme.chip })
                    .border_1()
                    .border_color(if active { theme.accent.opacity(0.65) } else { theme.overlay_border })
                    .cursor_pointer()
                    .hover(|s| s.bg(if active { crate::theme::mix(theme.chip, theme.accent, 0.22) } else { theme.pill_hover }))
                    .text_size(px(12.0))
                    .font_weight(if active { gpui_kit::FontWeight::SEMIBOLD } else { gpui_kit::FontWeight::MEDIUM })
                    .text_color(if active { theme.text } else { theme.text_dim })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.task_pick_base(ix, cx)))
                    .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, if active { theme.accent } else { theme.text_faint }))
                    .child(SharedString::from(name.clone()));
                probe::named(chip, move || format!("task-base-{}", probe::slug(&name, || ix.to_string())))
            }));
        // Cancel works while the task is made, and its tooltip says what it does there: it dims once it has been pressed.
        let mut cancel = widgets::button("task-cancel", "Cancel", widgets::Kind::Secondary, theme)
            .when(form.stop.asked(), |button| button.opacity(0.5))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.cancel_task(window, cx)));
        if busy {
            let (label, hint) = match form.step {
                Step::Git => ("Waits for git, then stops", "The worktree git is making is kept, and the setup is not run"),
                Step::Setup => ("Stops the setup", "The worktree is kept; Archive Task removes it"),
            };
            cancel.interactivity().tooltip(widgets::tip(label, Some(hint), None, theme));
        }
        let buttons = div()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(task_hint("\u{21b5}", "make it", theme))
                    .child(task_hint("esc", if busy { "stop" } else { "close" }, theme)),
            )
            .child(probe::named(cancel, || "task-cancel".to_string()))
            .child(probe::named(
                widgets::button("task-create", if busy { "Making\u{2026}" } else { "Create Task" }, widgets::Kind::Primary, theme)
                    .when(busy, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.create_task(window, cx))),
                || "task-create".to_string(),
            ));
        div()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .p(px(controls::XL))
            .child(self.task_head("New Task".to_string(), "A git worktree of its own and an agent in it, in one step."))
            .when_some(repos, |body, repos| body.child(self.task_label("Repository")).child(repos))
            .child(self.task_label("Name"))
            .child(field)
            .child(self.task_label("Agent"))
            .child(agents)
            .when(!form.bases.is_empty(), |body| body.child(self.task_label("Start from")).child(bases))
            .child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(crate::theme::to_hsla(theme.term.bg).opacity(0.42))
                    .border_1()
                    .border_color(theme.card_border.opacity(0.65))
                    .flex()
                    .flex_col()
                    .gap(px(controls::XS))
                    .children(lines.into_iter().map(|(words, how)| self.task_line(words, how))),
            )
            .children(self.task_status(form.making.as_ref(), form.problem.as_ref()))
            .child(buttons)
            .into_any_element()
    }

    /// What the question says of the task, a line each, and whether something would be lost.
    fn archive_task_lines(&self, ask: &ArchiveTask, cx: &gpui_kit::App) -> (Vec<(String, Line)>, bool) {
        let home = crate::procinfo::home();
        let many = |count: usize, one: &str, more: &str| format!("{count} {}", if count == 1 { one } else { more });
        let mut lines: Vec<(String, Line)> = vec![(format!("Folder: {}", worktree::shown(&ask.here.root, home.as_deref())), Line::Plain)];
        let mut risky = false;
        match &ask.standing {
            None => lines.push(("Looking at what is in it\u{2026}".to_string(), Line::Plain)),
            Some(Err(problem)) => lines.push((sentence(problem), Line::Bad)),
            Some(Ok((state, _))) => {
                risky = state.at_risk();
                lines.push(if state.changed > 0 {
                    (format!("{} not committed.", many(state.changed, "file with changes", "files with changes")), Line::Warning)
                } else {
                    ("No file has changes.".to_string(), Line::Good)
                });
                lines.push(if state.alone > 0 {
                    (format!("{} that no other branch has.", many(state.alone, "commit", "commits")), Line::Warning)
                } else if state.ahead > 0 {
                    (format!("{} not in {}, but pushed.", many(state.ahead, "commit", "commits"), state.base), Line::Plain)
                } else {
                    (format!("Nothing that {} has not.", state.base), Line::Good)
                });
                lines.push(if state.merged {
                    (format!("All of it is in {}: its branch goes with it.", state.base), Line::Good)
                } else {
                    (
                        format!(
                            "Not merged into {}: its branch {} stays, with its commits.",
                            state.base,
                            state.branch.as_deref().unwrap_or("(none)")
                        ),
                        Line::Plain,
                    )
                });
                if risky {
                    lines.push((
                        "Archiving it anyway loses what is not committed, and leaves the commits on the branch alone.".to_string(),
                        Line::Warning,
                    ));
                }
            }
        }
        if self.task_agent_working(&ask.here.root, cx) {
            lines.push(("An agent is working in this task: archiving it ends what it is doing.".to_string(), Line::Warning));
        }
        (lines, risky)
    }

    fn archive_task_body(&self, ask: &ArchiveTask, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (lines, risky) = self.archive_task_lines(ask, cx);
        let ready = matches!(ask.standing, Some(Ok(_))) && !ask.working;
        let buttons = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(controls::SM))
            .child(probe::named(
                widgets::button("task-archive-cancel", "Cancel", widgets::Kind::Secondary, theme)
                    .when(ask.working, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_task(window, cx))),
                || "task-archive-cancel".to_string(),
            ))
            .child(if risky {
                probe::named(
                    widgets::button("task-archive-force", "Archive Anyway", widgets::Kind::Secondary, theme)
                        .when(!ready, |button| button.opacity(0.5))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(true, window, cx))),
                    || "task-archive-force".to_string(),
                )
            } else {
                probe::named(
                    widgets::button(
                        "task-archive-confirm",
                        if ask.working { "Archiving\u{2026}" } else { "Archive" },
                        widgets::Kind::Primary,
                        theme,
                    )
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(false, window, cx))),
                    || "task-archive-confirm".to_string(),
                )
            });
        div()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .p(px(controls::XL))
            .child(self.task_head(
                format!("Archive {}?", ask.here.name),
                "Takes the folder of this task away. What is in git stays in git.",
            ))
            .child(div().flex().flex_col().gap(px(controls::XS)).children(lines.into_iter().map(|(words, how)| self.task_line(words, how))))
            .children(self.task_status(ask.working.then(|| "Taking it away\u{2026}".to_string()).as_ref(), ask.problem.as_ref()))
            .child(buttons)
            .into_any_element()
    }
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

/// How a line of a dialog is to be read.
#[derive(Clone, Copy)]
enum Line {
    Plain,
    Good,
    Warning,
    Bad,
}

/// A key and what it does, small, at the foot of the form.
fn task_hint(keys: &'static str, what: &'static str, theme: crate::theme::Theme) -> impl IntoElement {
    div().flex().items_center().gap(px(controls::SM)).child(controls::key_cap(keys, &theme)).child(what)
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

    #[test]
    fn a_list_of_names_in_the_form_is_short_and_says_how_many_more_there_are() {
        let names = |count: usize| (0..count).map(|n| format!("f{n}")).collect::<Vec<_>>();
        assert_eq!(names_shown(&names(0)), "");
        assert_eq!(names_shown(&[".env".to_string()]), ".env", "the line a script looks for does not change");
        assert_eq!(names_shown(&names(6)), "f0, f1, f2, f3, f4, f5");
        assert_eq!(names_shown(&names(7)), "f0, f1, f2, f3, f4, f5 and 1 more");
        assert_eq!(names_shown(&names(128)), "f0, f1, f2, f3, f4, f5 and 122 more");
    }
}
