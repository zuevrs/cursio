//! Where the work of a new Thread runs, on the window's side: `This folder` or a `New worktree` (`design27_new_task_as_a_chip`).
//!
//! The Thread draws the chip in the row over its field (`chat_ui::isolation`); what it says, and what a press of it does, is the window's, which knows
//! the folder of the pane and asks git. A Thread that is in its room asks the window to look at its folder (`Choice::Look`, once), git is asked away from the
//! window (`worktree::look`), and only when that says the folder has a commit to make a worktree from is the Thread told that there is a choice: nothing
//! waits for the look, so a Thread in this folder opens exactly as fast as it did, and the chip comes a moment after the row. A Thread that has said or
//! holds something never asks.
//!
//! The first message of a Thread whose work is to run in a worktree is not said to the agent that is up in the folder. The window makes the worktree, with
//! the code that the sheet of a new task used (`worktree::plan`, `make_files_unless`, `make_setup_unless`, and `Stop` for Cancel), and then the Thread goes
//! on in the worktree's folder in the same pane (`replace_chat_in_pane`, as a Thread that is started again does): the agent's session is made again there,
//! because the folder is a fact of the process that runs it, and the first message waits as one that is held, which is told to the agent once it is up.

use super::tasks::{bases_of, existing_of, sentence, CANCELLED};
use super::*;
use crate::chat_ui::{Isolation, IsolationBranch, IsolationChoice, IsolationMaking, ISOLATION_MAKING, STOPPING_GIT, STOPPING_SETUP};
use crate::worktree;
use std::collections::HashSet;

/// How long what git said of a folder is trusted for the next Thread that opens in it.
const LOOK_KEPT: Duration = Duration::from_secs(30);

/// How far the making of a worktree has come, which is what Cancel does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Git makes the worktree (or has not begun): Cancel lets that step end and goes no further.
    Git,
    /// The project's setup runs: Cancel ends it.
    Setup,
}

/// A worktree that is being made for the first message of a Thread.
struct Making {
    /// Which making this is. The window may move the Thread to another pane while git works (the agent of an empty Thread was switched), so an answer
    /// finds its Thread by this and not by the pane it began in.
    token: u64,
    stop: worktree::Stop,
    step: Step,
    /// What the Thread says under its field.
    words: String,
    /// When the making began: the Thread says how long it has gone on (`wait_ladder::Wait::Making`).
    began: std::time::Instant,
    /// The first message and what was attached to it: they stay in the field until the worktree is there.
    said: String,
    files: Vec<String>,
    /// The job: it runs for as long as this is held, and goes on alone when the pane is closed (`isolation_forget`).
    work: Task<()>,
    /// Set when a step of the making did not end well: the making is held, and the Thread goes on only when the person says so (`halt`).
    halt: Option<halt::Halt>,
    /// Set when git stopped before it had made the Worktree: the making is held with the message and files above, and Retry makes the Worktree again from them, or goes on in the one that git
    /// made whole before it stopped (`halt::Stopped`).
    stopped: Option<halt::Stopped>,
}

/// What the window keeps of one Thread's choice of where its work runs.
pub(super) struct Where {
    /// The folder the Thread is in, which git was asked about.
    folder: PathBuf,
    /// What git said of it: none while it is being looked at.
    project: Option<Result<worktree::Project, String>>,
    /// A worktree was chosen, by the person or by the door that opened the Thread (`New task...`). It stands only where the folder can make one.
    wanted: bool,
    /// The branches a worktree can be made from, and the one chosen.
    bases: Vec<String>,
    base: usize,
    /// The branch that was chosen before git had said which there are (a door that was given one): taken once it is among them.
    want_base: Option<String>,
    /// `Existing branch` was chosen: the worktree is made on `on[on_at]` as it is, and not on a branch of its own. It stands with `wanted`.
    existing: bool,
    /// The branches a worktree can be made on that are there already, and the one chosen.
    on: Vec<IsolationBranch>,
    on_at: usize,
    /// The name of the task, where something handed it over with the words (an issue or a pull request): else it is made from the first message.
    name: Option<String>,
    /// The look at the folder, while it goes on.
    work: Option<Task<()>>,
    /// The worktree that is being made for the first message, while it is.
    making: Option<Making>,
    /// `task_worktree = "always"` opened this Thread (`open_task_thread`): the worktree stays on and the Thread draws no chip to turn it off.
    fixed: bool,
    /// This Thread is the first Task that has a worktree to make, and says once, in a line under its field, that a copy of the project is made for it.
    says_copy: bool,
}

impl Where {
    fn new(folder: PathBuf) -> Self {
        Where {
            folder,
            project: None,
            wanted: false,
            bases: Vec::new(),
            base: 0,
            want_base: None,
            existing: false,
            on: Vec::new(),
            on_at: 0,
            name: None,
            work: None,
            making: None,
            fixed: false,
            says_copy: false,
        }
    }

    /// Whether the folder can make a worktree: git said it is a project and it has a commit to make one from.
    fn can(&self) -> bool {
        matches!(&self.project, Some(Ok(project)) if !project.without_commits())
    }
}

/// What the window keeps for all its Threads: the choice of each, and what git said of the folders lately.
#[derive(Default)]
pub(super) struct State {
    panes: HashMap<PaneId, Where>,
    looks: HashMap<PathBuf, (Instant, Result<worktree::Project, String>)>,
    /// The number of the last making, so that each has its own.
    makings: u64,
    /// The makings whose pane was closed while a step of a held making ran: what that step came to is said once, when it ends (`halt`).
    orphans: HashSet<u64>,
    /// The first Task said, in a line under its field, that it makes a copy of the project: said once and never again. The layout file keeps it
    /// (`config::State::task_worktree_told`), so that a Cursio that is opened again does not say it again. It is said when the Thread has drawn the line
    /// (`isolation_note_drawn`), not when the window decides that the Thread is to say it.
    told: bool,
}

impl State {
    /// What a window begins with: nothing chosen, and the line said or not, as the layout file has it.
    pub(super) fn from_state(told: bool) -> Self {
        State { told, ..State::default() }
    }

    /// Whether the line was said, for the layout file.
    pub(super) fn told(&self) -> bool {
        self.told
    }
}

impl Workspace {
    /// The Thread in pane `id` is in its room (it asked, `Choice::Look`): git looks at its folder, away from the window, so that the Thread can say there is
    /// a choice of where its work runs. Only a Thread that is in its room asks, and only on this Mac, so a Thread that was restored with its history runs no git.
    pub(super) fn isolation_begin(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let Some(folder) = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).cwd.clone()) else { return };
        let known = self.isolation.panes.get(&id).is_some_and(|held| held.project.is_some() || held.work.is_some());
        if known {
            return;
        }
        let held = self.isolation.panes.entry(id).or_insert_with(|| Where::new(folder.clone()));
        held.folder = folder.clone();
        let kept = self.isolation.looks.get(&folder).filter(|(when, _)| when.elapsed() < LOOK_KEPT).map(|(_, looked)| looked.clone());
        if let Some(looked) = kept {
            self.isolation_looked(&folder, looked, cx);
            return;
        }
        let looking = folder.clone();
        let work = cx.spawn(async move |this, cx| {
            let project = cx.background_executor().spawn({
                let folder = looking.clone();
                async move { worktree::look(&folder) }
            });
            let project = project.await;
            let _ = this.update(cx, |this, cx| this.isolation_looked(&looking, project, cx));
        });
        if let Some(held) = self.isolation.panes.get_mut(&id) {
            held.work = Some(work);
        }
    }

    /// Git has said what the folder is: every Thread that waits for it takes it (a Thread that was moved to another pane while git looked is found by its
    /// folder), and what it says is kept for the Threads that open in the folder next.
    fn isolation_looked(&mut self, folder: &Path, project: Result<worktree::Project, String>, cx: &mut Context<Self>) {
        self.isolation.looks.insert(folder.to_path_buf(), (Instant::now(), project.clone()));
        // A Thread that a door opened for a task (`open_task_thread`) in a folder that cannot make a worktree is told so, once: it works in the folder.
        let mut refused = Vec::new();
        for (id, held) in self.isolation.panes.iter_mut().filter(|(_, held)| held.folder == folder && held.project.is_none()) {
            if let Ok(project) = &project {
                held.bases = bases_of(project);
                held.base = held.want_base.take().and_then(|wanted| held.bases.iter().position(|base| *base == wanted)).unwrap_or(0);
                held.on = existing_of(project);
            }
            held.project = Some(project.clone());
            held.work = None;
            if held.wanted && !held.can() {
                held.wanted = false;
                refused.push(*id);
            } else if held.wanted && !held.fixed && !self.isolation.told {
                // The first Task that has a copy to make is to say so, once, in a line of its own (`COPY_NOTE`). That it was said is not decided here: the line may have no room
                // (a pane too low for it, a tab that nobody looks at), and a line that was never drawn was read by nobody. The window counts it as said when a Thread draws it
                // (`isolation_note_drawn`), and the layout file keeps that. One that `always` made says nothing (the person said it for every Task), and one in a folder that
                // cannot make a worktree has no copy to speak of.
                held.says_copy = true;
            }
        }
        let why = match &project {
            Ok(project) if project.without_commits() => sentence(tr!(worktree::NO_COMMITS)),
            _ => tr!("This folder is not a git repository, so there is no worktree to make.").to_string(),
        };
        for id in refused {
            self.say_why(id, tr_f!("{why} This Thread works in the folder itself.", why = why), false, cx);
        }
        // A Thread that holds words in its field may be the one that a making was held for when a window before this one ended (`halt`).
        if let Ok(project) = &project {
            self.isolation_recover(folder, project, cx);
        }
        cx.notify();
    }

    /// The Thread in pane `id` has the line of the first Task (`COPY_NOTE`) in a frame that it draws: it is said, once for the window, and the layout file keeps it (`State::told`).
    /// A Thread that was told to say it and has not drawn it (a pane too low for it, a tab nobody looks at) is told to say nothing now, as the line is said once; the one that drew
    /// it keeps the line for as long as it is in its room. A Thread that was not told to say it (the line was said already, or it is not a Task that makes a copy) is left alone.
    fn isolation_note_drawn(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if self.isolation.told || !self.isolation.panes.get(&id).is_some_and(|held| held.says_copy) {
            return;
        }
        self.isolation.told = true;
        for (other, held) in self.isolation.panes.iter_mut() {
            if *other != id {
                held.says_copy = false;
            }
        }
        cx.notify();
    }

    /// What the chip over the field of the Thread in pane `id` says: none where the folder cannot make a worktree, or has not been looked at yet, or is on
    /// another computer.
    pub(super) fn isolation_for(&self, id: PaneId) -> Option<Isolation> {
        if self.machine.is_some() {
            return None;
        }
        let held = self.isolation.panes.get(&id).filter(|held| held.can())?;
        let Some(Ok(project)) = &held.project else { return None };
        let home = crate::procinfo::home();
        let making = held.making.as_ref().map(|making| IsolationMaking {
            words: making.words.clone(),
            stopping: making.stop.asked(),
            age: making.began.elapsed(),
            halt: making.halt.as_ref().map(|halt| halt.shown(home.as_deref())).or_else(|| making.stopped.as_ref().map(halt::Stopped::shown)),
        });
        // Where the copy would go, as the chip says it: the folder of this project's tasks, with `~` for the home folder. Where `worktree_dir` is no whole path
        // there is none to say, and making says why in its own words (`isolation_make`).
        let kept_in = match self.config.worktree_dir.as_deref().map(|setting| worktree::resolve_dir(setting, home.as_deref())) {
            Some(Err(_)) => None,
            Some(Ok(dir)) => worktree::holder(&project.main, Some(&dir)),
            None => worktree::holder(&project.main, None),
        }
        .map(|holder| worktree::shown(&holder, home.as_deref()));
        Some(Isolation {
            project: self.config.project_label(&project.main),
            worktree: held.wanted,
            bases: held.bases.clone(),
            base: held.base,
            existing: held.wanted && held.existing && !held.on.is_empty(),
            branches: held.on.clone(),
            branch: held.on_at,
            making,
            kept_in,
            fixed: held.fixed,
            says_copy: held.says_copy,
        })
    }

    /// What the chip of the Thread in front says, for a script: where its work will run, from which branch, the name that a door gave the task (an issue or a
    /// pull request handed over), and what is being done while the worktree is made (the words of the line under the field). Nothing for a Thread with no chip.
    pub(super) fn isolation_report(&self) -> String {
        let Some(said) = self.tabs.get(self.active).and_then(|tab| self.isolation_for(tab.focused)) else { return String::new() };
        let from = if said.existing { said.branch_name().map(|branch| tr_f!(", on {branch}", branch = branch)) } else { said.base_name().map(|base| format!(", from {base}")) }.unwrap_or_default();
        let named = self.tabs.get(self.active).and_then(|tab| self.isolation.panes.get(&tab.focused)).and_then(|held| held.name.as_ref());
        let named = named.map(|name| format!(", named {name:?}")).unwrap_or_default();
        let doing = said.making.as_ref().map(|making| format!(", doing: {}{}", making.words, if making.stopping { " (stopping)" } else { "" })).unwrap_or_default();
        match said.making.as_ref().and_then(|making| making.halt.as_ref()) {
            Some(halt) => format!("thread isolation: {}{from}{named}{doing}, held: {}\n", said.words(), halt.words),
            None => format!("thread isolation: {}{from}{named}{doing}\n", said.words()),
        }
    }

    /// A choice in the menu of the chip, or under the field while a worktree is made, was pressed in pane `id`.
    pub(super) fn isolation_choose(&mut self, id: PaneId, choice: IsolationChoice, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            IsolationChoice::Look => self.isolation_begin(id, cx),
            IsolationChoice::Make { words, files } => self.isolation_make(id, words, files, None, None, window, cx),
            IsolationChoice::Cancel => self.isolation_cancel(id, window, cx),
            IsolationChoice::Retry => self.isolation_retry(id, window, cx),
            IsolationChoice::GoOn => self.isolation_continue(id, window, cx),
            IsolationChoice::Terminal => self.isolation_terminal(id, window, cx),
            IsolationChoice::NoteDrawn => self.isolation_note_drawn(id, cx),
            IsolationChoice::Folder | IsolationChoice::Worktree | IsolationChoice::Base(_) | IsolationChoice::Existing | IsolationChoice::Branch(_) => {
                let Some(held) = self.isolation.panes.get_mut(&id) else { return };
                match choice {
                    IsolationChoice::Folder => held.wanted = false,
                    IsolationChoice::Worktree => {
                        held.wanted = true;
                        held.existing = false;
                    }
                    IsolationChoice::Base(at) if at < held.bases.len() => held.base = at,
                    // Only where there is a branch to be on: a project with none has no such way, and a press that comes for it is left unheard.
                    IsolationChoice::Existing if !held.on.is_empty() => {
                        held.wanted = true;
                        held.existing = true;
                    }
                    IsolationChoice::Branch(at) if at < held.on.len() => held.on_at = at,
                    _ => {}
                }
                // A Worktree that git made whole before it stopped was made for what was chosen then: a choice that comes after is the one that Retry makes the Worktree for.
                if let Some(stopped) = held.making.as_mut().and_then(|making| making.stopped.as_mut()) {
                    stopped.forget_leftover();
                }
                cx.notify();
            }
        }
    }

    /// The pane `old` was replaced by `new` (the agent of an empty Thread was switched, a Thread was started again): what was chosen goes with it.
    pub(super) fn isolation_moved(&mut self, old: PaneId, new: PaneId) {
        if let Some(held) = self.isolation.panes.remove(&old) {
            self.isolation.panes.insert(new, held);
        }
    }

    /// The pane `id` is gone: what was chosen for it is let go of. A worktree that was being made is asked to stop, as a Cancel would, and the job goes on
    /// alone to its end: what it made is kept, and the line at the foot of the window says so (`isolation_made`), where letting the job go would leave a
    /// worktree that nobody was told of.
    pub(super) fn isolation_forget(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(making) = self.isolation.panes.remove(&id).and_then(|held| held.making) else { return };
        making.stop.ask();
        match &making.halt {
            // Held, with no step running: nobody is left to say that the Worktree is there, so the line at the foot of the window does, with the button that takes it away. Nobody holds the
            // making any more, and no window after this one is to offer it again.
            Some(halt) if halt.doing.is_none() => {
                if let Some(admin) = &halt.admin {
                    halt::let_go(admin);
                }
                self.notices.ask(tr!(CANCELLED), notice::Action::RemoveWorktree(halt.made.path.clone()));
                cx.emit(WorkspaceEvent::Tell(tr!(CANCELLED).to_string()));
                cx.notify();
            }
            // A step runs: it is asked to stop, and what it came to is said when it ends (`halt`), which is when the record of the making is taken away.
            Some(halt) => {
                if let Some(admin) = &halt.admin {
                    halt::leave_here(admin);
                }
                self.isolation.orphans.insert(making.token);
                making.work.detach();
            }
            None => {
                if let Some(admin) = making.stopped.as_ref().and_then(halt::Stopped::admin) {
                    halt::let_go(admin);
                }
                making.work.detach();
            }
        }
    }

    // ---- the first message makes the worktree -------------------------------

    /// The name a task gets: the one it was handed over with, else the one the first message makes, with a number after it when that is in use (a branch of
    /// that name is there, or its folder). The branch is the name after the prefix that the config gives (`worktree_branch_prefix`).
    fn isolation_name(project: &worktree::Project, dir: Option<&Path>, prefix: Option<&str>, said: &str) -> String {
        let taken = |name: &str| {
            let branch = worktree::branch_for(prefix, name);
            project.branches.contains(&branch) || worktree::place(&project.main, name, dir).is_some_and(|path| folder_in_use(&path))
        };
        worktree::name_for(said, taken)
    }

    /// The first message was sent in pane `id` with `New worktree` chosen: the worktree is made away from the window, then the project's setup is run if it
    /// has one (which can take minutes, and the Thread says so), and then the Thread goes on in it. The words stay in the field until then. A Retry after git stopped
    /// hands over the Worktree that git had made whole before it stopped (`leftover`): the making goes on in it if it stands as it was left, and makes another only if not. A Retry that comes
    /// after one that was refused or cancelled before it made a Worktree hands over the place of that attempt's record (`kept`), which stands until a Worktree is made well (`forget_kept`).
    fn isolation_make(&mut self, id: PaneId, said: String, files: Vec<String>, leftover: Option<worktree::halt::Leftover>, kept: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.isolation.panes.get(&id).filter(|held| held.making.is_none()) else { return };
        let Some(Ok(project)) = held.project.clone() else { return };
        // A Worktree that git made in the repository of another project is not one to go on in. The project is told by its place and not by the letters of its path: where the system does not tell a
        // capital letter from a small one, the project that was renamed in its case since the making was held is the same one, and the Retry goes on in its Worktree and makes no second.
        let leftover = leftover.filter(|left| left.is_of(&project));
        let (base, typed) = (held.bases.get(held.base).cloned(), held.name.clone());
        // The branch to be on, when `Existing branch` is chosen: the name of the task is then made from it and not from the first message.
        let on = held.existing.then(|| held.on.get(held.on_at).cloned()).flatten();
        let said_for_name = on.as_ref().map_or_else(|| said.clone(), |on| on.name.clone());
        let home = crate::procinfo::home();
        let dir = match self.config.worktree_dir.as_deref() {
            Some(setting) => worktree::resolve_dir(setting, home.as_deref()).map(Some),
            None => Ok(None),
        };
        let dir = match dir {
            Ok(dir) => dir,
            Err(problem) => {
                self.say_why(id, problem, true, cx);
                return;
            }
        };
        let chosen = typed.is_some();
        let prefix = self.config.worktree_branch_prefix.clone();
        let derived = typed.unwrap_or_else(|| Self::isolation_name(&project, dir.as_deref(), prefix.as_deref(), &said_for_name));
        if let Err(problem) = worktree::tidy_name(&derived) {
            self.say_why(id, sentence(&problem), true, cx);
            return;
        }
        let cow_cfg = self.config.worktree_cow;
        // What the person gave to run in a new Worktree (`worktree_made_command`): after the project's setup, if it has one.
        let own = self.config.worktree_made_command.clone();
        // What the record of this making keeps (`worktree::halt::held`), should a step stop it: the message as it was said, the words that stood in the field when it was pressed (the Thread that
        // holds the same words after a window ended is the one the making is held for) and the files. The Worktree that a Retry goes on from has the old record, which is taken away once the making
        // went well in another Worktree (`forget_moved`) or git stopped on another and kept a record of its own, and stands where the Retry is refused or stopped (`isolation_failed`).
        let raw = self.panes.get(&id).and_then(|pane| pane.chat.clone()).and_then(|chat| chat.read(cx).pressed_words()).unwrap_or_else(|| said.clone());
        let (first_message, setup_message) = {
            let message = worktree::halt::held::Message { said: said.clone(), raw, files: files.clone() };
            (message.clone(), message)
        };
        let old_admin = leftover.as_ref().map(|left| left.admin().to_path_buf()).or_else(|| kept.clone());
        let began = std::time::Instant::now();
        self.isolation.makings += 1;
        let token = self.isolation.makings;
        let stop = worktree::Stop::default();
        let job = stop.clone();
        let work = cx.spawn_in(window, async move |this, cx| {
            let first = cx
                .background_executor()
                .spawn({
                    let stop = job.clone();
                    async move {
                        // A Worktree that git made whole before it stopped is gone on in as it stands: git is asked to make nothing, so no second branch is made and the hook that failed is not run
                        // again. One that is not as it was left (it was gone on in, moved, or removed) is no more the one that was being made, and the Worktree is made afresh, as below.
                        let resumed = leftover.as_ref().and_then(|left| worktree::halt::resume(left, &stop).map(|made| (left.plan.clone(), made)));
                        let resumed_whole = matches!(&resumed, Some((_, Ok(_))));
                        let (plan, made) = match resumed {
                            Some(done) => done,
                            None => {
                                let cow = if !cow_cfg { Some(false) } else { project.cow.or(Some(cow_cfg)) };
                                let options = worktree::Options { branch: None, dir, cow, prefix };
                                // A name that was made from the first message may meet one that is taken in a way the Thread could not see (more branches than it
                                // knows, or one the remote has): the next number is tried. A name that was handed over is not.
                                let mut tried: Vec<String> = Vec::new();
                                let mut name = derived.clone();
                                let plan = loop {
                                    let planned = match &on {
                                        Some(on) => worktree::plan_on(&project, &name, &on.name, None, &options),
                                        None => worktree::plan(&project, &name, base.as_deref(), &options),
                                    };
                                    match planned {
                                        Err(why) if !chosen && worktree::is_name_taken(&why) && tried.len() < 20 => {
                                            tried.push(name.clone());
                                            name = worktree::unique_name(&derived, |candidate| tried.iter().any(|known| known == candidate));
                                        }
                                        other => break other?,
                                    }
                                };
                                let made = worktree::halt::make_files_leaving(&plan, &stop);
                                (plan, made)
                            }
                        };
                        let made = match made {
                            Ok(made) => made,
                            // A Retry that could not ask git whether the Worktree that git left is as it was left decided nothing: the record that kept the making is not written again (it holds what git said
                            // the first time, which stays what the card says), and the Worktree stays the one that was being made. Where the record cannot be read the card has only what git said now.
                            Err(unmade) if unmade.silent.is_some() => {
                                let first = unmade
                                    .left
                                    .as_ref()
                                    .and_then(|left| worktree::halt::held::Held::read(left.admin()))
                                    .map(|held| held.problem)
                                    .filter(|problem| !problem.trim().is_empty());
                                return Err(match first {
                                    Some(first) => worktree::halt::Unmade { why: first, ..unmade },
                                    None => worktree::halt::Unmade { silent: None, ..unmade },
                                });
                            }
                            // What git left where it stopped is said with what it said (a Worktree of the project that was there whole, or a part of one that is not removed): only looked at.
                            Err(unmade) if unmade.why != worktree::STOPPED_FIRST => {
                                let home = crate::procinfo::home();
                                let why = match worktree::halt::left_behind(&plan, home.as_deref()) {
                                    Some(left) => format!("{}; {left}", unmade.why),
                                    None => unmade.why,
                                };
                                // Where git made the Worktree whole and then stopped, the making is kept on the disk as it stands, for a window that is opened after this one (a Cancel that came is the last word).
                                if let Some(left) = unmade.left.as_ref().filter(|_| !stop.asked()) {
                                    let _ = worktree::halt::held::Held::after_git(left, &sentence(&why), &first_message, began.elapsed()).store(left.admin());
                                }
                                return Err(worktree::halt::Unmade { why, left: unmade.left, silent: None });
                            }
                            Err(unmade) => return Err(unmade),
                        };
                        // A Worktree that was gone on in after git stopped is held for no more: the record that kept the making is taken away, and a step of the setup that fails writes it again. So is the record
                        // of one that was found not as it was left once the Worktree is made afresh elsewhere and went well, and only then: where the making is refused or stopped it is kept (`forget_moved`).
                        if resumed_whole {
                            worktree::halt::held::Held::forget_at(&made.path);
                        } else if let Some(left) = leftover.as_ref() {
                            worktree::halt::forget_moved(left, &made.path, &stop);
                        } else if let Some(admin) = kept.as_deref() {
                            worktree::halt::forget_kept(admin, &made.path, &stop);
                        }
                        Ok::<_, worktree::halt::Unmade>((plan, made))
                    }
                })
                .await;
            let (plan, made) = match first {
                Ok(done) => done,
                Err(unmade) => {
                    // What the record kept of a refusal is a sentence already (`Held::after_git` was given one); what git says now is not.
                    let silent = unmade.silent;
                    let problem = if silent.is_some() { unmade.why } else { sentence(&unmade.why) };
                    let _ = this.update_in(cx, |this, _, cx| this.isolation_failed(token, problem, unmade.left, old_admin, silent, cx));
                    return;
                }
            };
            // The setup is what can take a while: it is said, and the Thread stays as it is. A Cancel that came while git worked is the last word: the setup
            // is not started.
            let (made, sealed) = match plan.project.setup.clone().or_else(|| own.clone()) {
                Some(command) if !job.asked() => {
                    let _ = this.update(cx, |this, cx| this.isolation_says(token, tr_f!("Running the setup: {command}", command = command), cx));
                    let (again, stop, own) = (plan.clone(), job.clone(), own.clone());
                    cx.background_executor()
                        .spawn(async move {
                            let made = worktree::make_setup_with(&again, made, own.as_deref(), &stop);
                            // What each step that did not end well stood on and said, asked of git and of its log here, away from the window (`halt`).
                            let sealed = halt::sealed_of(&again, &made);
                            // A step that did not end well holds the making, and the record keeps it on the disk as it stands, for a window that is opened after this one (a Cancel that came is the last word).
                            let sealed_on = sealed.iter().find_map(|item| item.seal.as_ref()).filter(|seal| !seal.admin.as_os_str().is_empty());
                            if let Some(seal) = sealed_on.filter(|_| !stop.asked()) {
                                let _ = worktree::halt::held::Held::after_steps(&again, &made, &seal.head, &setup_message, began.elapsed()).store(&seal.admin);
                            }
                            (made, sealed)
                        })
                        .await
                }
                _ => (made, Vec::new()),
            };
            let _ = this.update_in(cx, |this, window, cx| this.isolation_made(token, &plan, made, sealed, window, cx));
        });
        if let Some(held) = self.isolation.panes.get_mut(&id) {
            held.making = Some(Making { token, stop, step: Step::Git, words: tr!(ISOLATION_MAKING).to_string(), began: std::time::Instant::now(), said, files, work, halt: None, stopped: None });
        }
        cx.notify();
    }

    /// The pane of the Thread whose worktree the making `token` makes: it may not be the pane it began in.
    fn isolation_pane_of(&self, token: u64) -> Option<PaneId> {
        self.isolation.panes.iter().find(|(_, held)| held.making.as_ref().is_some_and(|making| making.token == token)).map(|(id, _)| *id)
    }

    /// What is being done now: the setup runs (and what Cancel does is another thing from now on). A Cancel that has come keeps its own words.
    fn isolation_says(&mut self, token: u64, words: String, cx: &mut Context<Self>) {
        let Some(id) = self.isolation_pane_of(token) else { return };
        if let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) {
            making.step = Step::Setup;
            if !making.stop.asked() {
                making.words = words;
            }
            cx.notify();
        }
    }

    /// Cancel, or Escape, while the worktree is made: while git makes it, git is let finish and the setup is not run; while the setup runs, it is ended. The
    /// Thread is back in its field, with the chip as it was, when that is done, and what is made is kept.
    fn isolation_cancel(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        // A making that is held with nothing running is let go of at once: there is no step to wait for, and what is made is kept.
        if self.isolation_waits(id) {
            self.isolation_release(id, window, cx);
            return;
        }
        let Some(making) = self.isolation.panes.get_mut(&id).and_then(|held| held.making.as_mut()) else { return };
        if making.stop.asked() {
            return;
        }
        making.stop.ask();
        making.words = match making.step {
            Step::Git => tr!(STOPPING_GIT),
            Step::Setup => tr!(STOPPING_SETUP),
        }
        .to_string();
        cx.notify();
    }

    /// The making is over: the Thread is out of it and in its field again, with the chip as it was. Its pane, and what the making was.
    fn isolation_done(&mut self, token: u64) -> Option<(PaneId, Making)> {
        let id = self.isolation_pane_of(token)?;
        let making = self.isolation.panes.get_mut(&id)?.making.take()?;
        Some((id, making))
    }

    /// The worktree could not be made: the Thread says why in its own words, in a note of the pane and on the card that holds the making (`halt::Stopped`), and keeps what was typed, with
    /// the chip as it was. The making stays held until the person presses Retry, which makes the Worktree afresh from the same message and files (or goes on in the one that git made whole
    /// before it stopped, `left`), or Cancel, which lets go with the words still in the field: nothing is made again by itself. After a Cancel that came while git worked the reason is said
    /// in a note of the window (the person asked to be out of it). A Retry that could not ask git whether the Worktree that git left is as it was left says `silent` (what git said, or why it was
    /// not run): `problem` is then what git said when it stopped the making, as the record kept it, and `left` is the same Worktree, so the card is the one that was there, with the line that says
    /// git did not answer, and Retry stays offered. The record of the making is not taken away (`old` is that Worktree's own folder of git's, which `left` names again). Nor is it where the Retry
    /// was refused before a Worktree was made, or a Cancel stopped it: nothing carries the making on then, so the record stands with what git said when it stopped the making, and the card says where it
    /// is, so that Cancel lets go of it and a Retry that is pressed again carries it on (`Stopped::keeping`). It is taken away only where git stopped on another Worktree and kept a record of its own, which carries the making on, and where the
    /// Thread was closed. Where a Cancel stopped the Retry it stands, no card holds it, and no Thread of this program is held to it any more, so the next window or look is offered the making.
    fn isolation_failed(&mut self, token: u64, problem: String, left: Option<worktree::halt::Leftover>, old: Option<PathBuf>, silent: Option<String>, cx: &mut Context<Self>) {
        let Some((id, mut making)) = self.isolation_done(token) else {
            // Its Thread was closed while git worked, and nobody holds the making now: the record that the job kept just before, and the one that the Retry went on from, are taken away, as they are
            // for a held making whose Thread is closed (`isolation_forget`), so that no window after this one offers it again. What git left stays where it is.
            for admin in left.iter().map(|left| left.admin()).chain(old.as_deref()) {
                halt::let_go(admin);
            }
            return;
        };
        let asked = making.stop.asked();
        // The Worktree that a Retry went on from is held by its record no more where git stopped on another one and kept a record of its own (a Cancel that came is the last word: none was kept then).
        let replaced = old.as_deref().filter(|old| left.as_ref().is_some_and(|left| left.admin() != *old));
        if let Some(old) = replaced.filter(|_| !asked) {
            halt::let_go(old);
        }
        if asked {
            // A record that the job kept just before the Cancel came is taken away: the person let go. The record that the Retry went on from is not that one, and stands on the disk. The card that held it
            // is gone, so no Thread of this program holds it now: a window that is opened after this one, or a look of a Thread that holds its words, is offered it again, as one after a restart is.
            if let Some(left) = left.as_ref().filter(|left| old.as_deref() != Some(left.admin())) {
                halt::let_go(left.admin());
            }
            if let Some(old) = old.as_deref() {
                halt::leave_here(old);
            }
            let said = if problem == sentence(worktree::STOPPED_FIRST) { tr!("Stopped: nothing was made.").to_string() } else { tr_f!("Stopped. {problem}", problem = problem) };
            cx.emit(WorkspaceEvent::Tell(said));
        } else {
            making.stopped = Some(halt::Stopped::new(&problem, left).told_silent(silent.as_deref()).keeping(old));
            if let Some(admin) = making.stopped.as_ref().and_then(halt::Stopped::admin) {
                halt::hold_here(admin);
            }
            // Where git did not answer, the note says that and not what it said the first time, which stands on the card.
            let said = making.stopped.as_ref().and_then(halt::Stopped::silent_said).map_or(problem, str::to_string);
            if let Some(held) = self.isolation.panes.get_mut(&id) {
                held.making = Some(making);
            }
            self.say_why(id, said, true, cx);
        }
        cx.notify();
    }

    /// The worktree is made, or the person cancelled and it was made all the same. A Cancel that came is the last word, also when the setup had just ended: no
    /// agent is started, what is made is kept, and the line at the foot of the window says so with the button that takes it away. Else the Thread goes on in
    /// the worktree's folder.
    fn isolation_made(&mut self, token: u64, plan: &worktree::Plan, made: worktree::Made, sealed: Vec<halt::Sealed>, window: &mut Window, cx: &mut Context<Self>) {
        // A step that did not end well holds the making: the Worktree is made and stays, and the Thread goes on in it only when the person says so (`halt`).
        let Some(made) = self.isolation_hold(token, plan, made, sealed, cx) else { return };
        let Some((id, making)) = self.isolation_done(token) else {
            // The pane was closed while the worktree was made: what was made is kept, and the line says so.
            self.notice_asking(tr!(CANCELLED), notice::Action::RemoveWorktree(made.path.clone()), window, cx);
            cx.emit(WorkspaceEvent::Tell(tr!(CANCELLED).to_string()));
            return;
        };
        if making.stop.asked() {
            self.notice_asking(tr!(CANCELLED), notice::Action::RemoveWorktree(made.path.clone()), window, cx);
            cx.emit(WorkspaceEvent::Tell(tr!(CANCELLED).to_string()));
            cx.notify();
            return;
        }
        self.isolation_go_on(id, plan, &made, making.said, making.files, window, cx);
        // A setup that did not end well is no reason to undo the task: it is there, and what the setup said is kept.
        let mut told: Vec<String> = Vec::new();
        if let worktree::Setup::Failed { command, why, log } = &made.setup {
            told.push(tr_f!("The setup of {} failed ({command}: {why}). Its output is in {}.", plan.name, log.display(), command = command, why = why));
        } else if let Some(note) = made.notes.first() {
            told.push(note.clone());
        }
        // The command that the person gave for a new Worktree is told in the same line, where it did not end well.
        if let worktree::Setup::Failed { command, why, log } = &made.own {
            told.push(tr_f!("Your command for a new Worktree failed ({command}: {why}). Its output is in {log}.", command = command, why = why, log = log.display()));
        }
        if !told.is_empty() {
            cx.emit(WorkspaceEvent::Tell(told.join(" ")));
        }
        cx.notify();
    }

    /// The Thread in pane `id` goes on in the worktree's folder, in the same pane and with the same agent, and the first message is said to the agent once it is
    /// up there. A Thread that cannot be started again says so and leaves the worktree, which is made, where it is.
    #[allow(clippy::too_many_arguments)]
    fn isolation_go_on(&mut self, id: PaneId, plan: &worktree::Plan, made: &worktree::Made, said: String, files: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.source_of_pane(id, cx);
        let from = self.panes.get(&id).and_then(|pane| {
            let terminal = pane.terminal.read(cx);
            Some((terminal.chat_command().map(str::to_string), terminal.chat()?.who.clone()))
        });
        let Some((command, log_who)) = from else { return };
        let command = command.or_else(|| source.as_ref().and_then(|source| source.product.chat(None)));
        let who = if log_who.is_empty() { source.as_ref().map(|source| source.product.name().to_string()).unwrap_or_else(|| tr!("This agent").to_string()) } else { log_who };
        let Some(command) = command else {
            self.say_why(id, tr_f!("{who} cannot be started again here", who = who), true, cx);
            self.notice_asking(tr_f!("The worktree {} is made, and {who} could not be started in it", plan.name, who = who), notice::Action::RemoveWorktree(made.path.clone()), window, cx);
            return;
        };
        // What the person wrote in the field after the message was pressed (a making that was held leaves the field theirs) is no part of the message: it is asked here, while the pane is the one that
        // has it, and stands in the field of the Thread that goes on (`first_message_goes_on`).
        let kept = self.panes.get(&id).and_then(|pane| pane.chat.clone()).and_then(|chat| chat.read(cx).written_since_press(cx));
        // The pane that was left lets go of the draft it saved as it went (`replace_chat_in_pane`): the words of the first message went on with the Thread.
        let Some(new) = self.replace_chat_in_pane(id, &command, Some(made.path.clone()), who, &[], String::new(), None, None, window, cx) else { return };
        // The Thread is in the worktree now: its first message waits for the agent there, and the room is behind it (the choice of this pane is spent).
        self.isolation.panes.remove(&new);
        if let Some(chat) = self.panes.get(&new).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.first_message_goes_on(said, files, kept, window, cx));
        }
        let found = self.find_project(&made.path, crate::procinfo::home().as_deref());
        if let Some(pane) = self.panes.get_mut(&new) {
            pane.project = found;
        }
        if let Some(tab) = self.tab_of_pane(new).and_then(|at| self.tabs.get_mut(at)) {
            tab.name = tabs::clean_name(&plan.name);
        }
        self.touch(cx);
    }
}

/// Whether something is at `path` already (a folder of a task that has the name), asked of its disk for a blink (`stuck_disk`): one that does not answer has not said that the name is taken, and the making that
/// goes on away from the window meets the name if it is, and tries the next number (`isolation_make`).
pub(super) fn folder_in_use(path: &Path) -> bool {
    let asked = path.to_path_buf();
    crate::stuck_disk::looked_in("worktree", path, move || std::fs::symlink_metadata(&asked).is_ok()).unwrap_or(false)
}

mod doors;
mod halt;

#[cfg(all(test, feature = "offscreen"))]
mod tests;
