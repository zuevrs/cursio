//! Run it, in the window (b1720): Run, Test and Build for the Task that a tab is in, each started in a tab of its own from the Task's Worktree, and `Stop task run`. The facts are in
//! `worktree/run.rs` (which command an action is, which port a Task has, the line that is typed, what the window kept of a start); this file is what the window does with them: it
//! types the line into a new tab behind the one in front (or, for a start that was made before and whose tab is still there, into that tab again, which restarts it), says in one line
//! what it started and on which port, and, for a Run, looks at the tab's own programs until one of them listens and then opens the Browser on the page beside the Thread that asked.
//!
//! Nothing here runs on the window's thread that waits: the services are read from a few small manifest files (as the Services card of a pane reads them), and a look at a started
//! server is a read of what the pane already knows (`Terminal::ports`) and one connection to the port that was asked for, which a port with no listener refuses at once. A window of a
//! Computer has no Task of this Mac to run (`task_here`), and lists none of it.

use super::*;
use crate::project::ProjectService;
use crate::worktree::run::{self, Action, Look, Run};

/// What is said when the project has nothing for `action`: the names that give one, as `worktree::run::Action::names` looks for them.
fn no_command(action: Action) -> String {
    let words = match action {
        Action::Run => tr!("There is no dev command in this project: a script, target or service named dev, start or serve gives one"),
        Action::Test => tr!("There is no test command in this project: a script, target or service named test gives one"),
        Action::Build => tr!("There is no build command in this project: a script, target or service named build gives one"),
    };
    words.to_string()
}

/// The words of a line of the palette and of a pane's menu for `action`.
pub(in crate::workspace) fn action_words(action: Action) -> &'static str {
    match action {
        Action::Run => tr!("Run task"),
        Action::Test => tr!("Test task"),
        Action::Build => tr!("Build task"),
    }
}

impl Workspace {
    /// The Task that the folder of the pane `id` is in, from the files alone: what the lines of that pane's menu are for.
    pub(in crate::workspace) fn task_of_pane(&self, id: PaneId, cx: &gpui_kit::App) -> Option<worktree::Here> {
        if self.machine.is_some() {
            return None;
        }
        let dir = self.panes.get(&id)?.terminal.read(cx).cwd.clone()?;
        worktree::made_in(&dir)
    }

    /// What the Task's project can start for it: the list that the Services card of a pane in the Task's Worktree has (the commands that the person keeps in the config for the project
    /// first, then what the files of the Worktree give, and the project's own folder's for a name the branch has not).
    fn task_services(&self, here: &worktree::Here) -> Vec<ProjectService> {
        let project = self.find_project(&here.root, crate::procinfo::home().as_deref());
        panes::resolve_services_for_dir(Some(&here.root), project.as_ref().map(|found| found.root.as_path()), &self.config.services.list)
    }

    /// The actions that the Task has a command for, in the order of `Action::ALL`: only these are listed.
    pub(in crate::workspace) fn task_run_actions(&self, here: &worktree::Here) -> Vec<Action> {
        run::offered(&self.task_services(here)).into_iter().map(|(action, _)| action).collect()
    }

    /// Whether the Task has a dev server that was started from here and has not ended: its tab is there, and it is still coming up or listens on a port.
    pub(in crate::workspace) fn task_serving(&self, here: &worktree::Here, cx: &gpui_kit::App) -> bool {
        let Some(held) = self.task_runs.get(&here.root, Action::Run) else { return false };
        self.panes.get(&held.pane).is_some_and(|pane| held.waiting || !pane.terminal.read(cx).ports.is_empty())
    }

    /// The lines that a pane's menu has for its Task: each action that the project has a command for, and `Stop task run` while a dev server of the Task is up. None in a pane that is
    /// in no Task.
    pub(in crate::workspace) fn task_run_rows(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, pane_view::HeaderMenuDo, bool)> {
        let Some(here) = self.task_of_pane(id, cx) else { return Vec::new() };
        let mut rows: Vec<_> = self
            .task_run_actions(&here)
            .into_iter()
            .map(|action| (action_words(action).to_string(), format!("task-{}", action.key()), pane_view::HeaderMenuDo::RunTask(action), true))
            .collect();
        if self.task_serving(&here, cx) {
            rows.push((tr!("Stop task run").to_string(), "task-stop".to_string(), pane_view::HeaderMenuDo::StopTaskRun, true));
        }
        rows
    }

    /// `Run task`, `Test task` or `Build task` of the palette: for the Task that the tab in front is in, from the pane that has the keyboard.
    pub(in crate::workspace) fn run_task_command(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(here), Some(from)) = (self.task_here(cx), self.tabs.get(self.active).map(|tab| tab.focused)) else {
            cx.emit(WorkspaceEvent::Tell(tr!("This tab is not in a task that Cursio made.").to_string()));
            return;
        };
        self.run_task_in(here, from, action, window, cx);
    }

    /// The same from a line of the menu of the pane `id`: for the Task that pane is in.
    pub(in crate::workspace) fn run_task_of_pane(&mut self, id: PaneId, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.task_of_pane(id, cx) else {
            cx.emit(WorkspaceEvent::Tell(tr!("This tab is not in a task that Cursio made.").to_string()));
            return;
        };
        self.run_task_in(here, id, action, window, cx);
    }

    /// `Stop task run` of the palette: for the Task that the tab in front is in.
    pub(in crate::workspace) fn stop_task_command(&mut self, cx: &mut Context<Self>) {
        match self.task_here(cx) {
            Some(here) => self.stop_task_in(&here, cx),
            None => cx.emit(WorkspaceEvent::Tell(tr!("This tab is not in a task that Cursio made.").to_string())),
        }
    }

    /// `Stop task run` of a pane's menu.
    pub(in crate::workspace) fn stop_task_of_pane(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(here) = self.task_of_pane(id, cx) {
            self.stop_task_in(&here, cx);
        }
    }

    /// Starts `action` for the Task `here`. The command is the project's own (`worktree::run::pick`), and nothing is made up: a project that has none is told so. A Run is given the
    /// Task's port in `PORT`, the same every time for the same Task and not another Task's (`worktree::run::port_for`). The line is typed in a tab named for the command and the Task,
    /// behind the one in front; where that tab of an earlier start is still there the line goes into it again, after Ctrl-C, on the same port.
    fn run_task_in(&mut self, here: worktree::Here, from: PaneId, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let services = self.task_services(&here);
        let Some(service) = run::pick(&services, action).cloned() else {
            cx.emit(WorkspaceEvent::Tell(no_command(action)));
            return;
        };
        // What was kept for a tab that has been closed since is let go of, so that its port is free again for the Tasks that ask.
        let panes = &self.panes;
        self.task_runs.forget_gone(|pane| panes.contains_key(&pane));
        let before = self.task_runs.get(&here.root, action).filter(|held| self.panes.contains_key(&held.pane)).cloned();
        let port = match (action, &before) {
            (Action::Run, Some(held)) => held.port,
            (Action::Run, None) => {
                let taken = self.task_runs.taken_by_others(&here.root, |pane| self.panes.contains_key(&pane));
                let Some(port) = run::port_for(&here.root, &taken, run::listening) else {
                    cx.emit(WorkspaceEvent::Tell(tr!("No port is free for this task's run").to_string()));
                    return;
                };
                Some(port)
            }
            _ => None,
        };
        let line = match port {
            Some(port) => run::line(crate::os_shell::typed_form(), &service, port),
            None => Some(service.command.trim().to_string()).filter(|line| !line.is_empty()),
        };
        let Some(line) = line else {
            cx.emit(WorkspaceEvent::Tell(no_command(action)));
            return;
        };
        let pane = match &before {
            Some(held) => {
                self.type_into_pane(held.pane, panes::format_service_launch_input(&line, true), cx);
                held.pane
            }
            None => {
                let name = format!("{} \u{b7} {}", service.name, here.name);
                self.open_input_tab(Some(here.root.clone()), &name, panes::format_service_launch_input(&line, false), window, cx)
            }
        };
        self.task_runs.put(here.root.clone(), action, Run { pane, from, port, service: service.name.clone(), waiting: action == Action::Run });
        let (service_name, task_name) = (service.name, here.name.clone());
        let words = match (port, before.is_some()) {
            (Some(port), false) => tr_f!("Started {service} in {task} on port {port}", service = service_name, task = task_name, port = port),
            (Some(port), true) => tr_f!("Restarted {service} in {task} on port {port}", service = service_name, task = task_name, port = port),
            (None, false) => tr_f!("Started {service} in {task}", service = service_name, task = task_name),
            (None, true) => tr_f!("Restarted {service} in {task}", service = service_name, task = task_name),
        };
        cx.emit(WorkspaceEvent::Tell(words));
        if action == Action::Run {
            self.watch_task_run(here.root, window, cx);
        }
        cx.notify();
    }

    /// Ends the dev server that Run started for the Task: Ctrl-C into its tab, which stays where it is with what the server last said. Nothing waits for its port any more. A Task
    /// with no server up is told so, and nothing is typed (a Ctrl-C into a tab that has been used for something else would end that).
    fn stop_task_in(&mut self, here: &worktree::Here, cx: &mut Context<Self>) {
        let Some(held) = self.task_runs.get(&here.root, Action::Run).cloned().filter(|_| self.task_serving(here, cx)) else {
            cx.emit(WorkspaceEvent::Tell(tr_f!("Nothing runs in {task} from here", task = here.name.clone())));
            return;
        };
        self.type_into_pane(held.pane, "\x03".to_string(), cx);
        if let Some(kept) = self.task_runs.get_mut(&here.root, Action::Run) {
            kept.waiting = false;
        }
        cx.emit(WorkspaceEvent::Tell(tr_f!("Stopped {service} in {task}", service = held.service, task = here.name.clone())));
        cx.notify();
    }

    /// What is typed into the pane `pane`, as if the person typed it.
    fn type_into_pane(&self, pane: PaneId, text: String, cx: &mut Context<Self>) {
        if let Some(held) = self.panes.get(&pane) {
            held.terminal.update(cx, |terminal, _| {
                terminal.input(text.into_bytes());
            });
        }
    }

    /// Looks at the Task's started dev server every half second until it listens (the Browser opens on it), its tab is gone, or two minutes are over.
    fn watch_task_run(&mut self, task: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let mut looks = 0;
            loop {
                cx.background_executor().timer(run::LOOK_EVERY).await;
                match this.update_in(cx, |this, window, cx| this.look_at_task_run(&task, looks, window, cx)) {
                    Ok(Look::Wait) => looks += 1,
                    Ok(_) | Err(_) => return,
                }
            }
        })
        .detach();
    }

    /// One look at the Task's dev server: what its tab's programs listen on is what the pane already knows (`Terminal::ports`), and the port that was asked for is tried as well.
    fn look_at_task_run(&mut self, task: &Path, looks: u32, window: &mut Window, cx: &mut Context<Self>) -> Look {
        let Some(held) = self.task_runs.get(task, Action::Run).cloned().filter(|held| held.waiting) else { return Look::Done };
        let Some(asked) = held.port else { return Look::Done };
        let mut listens: Vec<u16> = self.panes.get(&held.pane).map(|pane| pane.terminal.read(cx).ports.clone()).unwrap_or_default();
        // The pane's list of ports is looked at when a program changes and every ten seconds, so a server that came up in between is found where it was asked to be: a connection that is
        // taken on the port that went into `PORT` is that server.
        if listens.is_empty() && run::listening(asked) {
            listens.push(asked);
        }
        let found = run::look(self.panes.contains_key(&held.pane), &listens, asked, looks);
        if found != Look::Wait
            && let Some(kept) = self.task_runs.get_mut(task, Action::Run)
        {
            kept.waiting = false;
        }
        if let Look::Open(port) = found {
            let name = task.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            self.show_task_page(&held, &name, port, window, cx);
        }
        found
    }

    /// The server is up on `port`: the Browser opens on it beside the pane that asked, and the person stays where they were, keyboard and tab (they may have been typing: a page that is
    /// asked for by a click takes both, and this one was not asked for at this moment). Where they have gone to another tab meanwhile nothing is opened over what they are doing: the
    /// line says the address.
    fn show_task_page(&mut self, held: &Run, task: &str, port: u16, window: &mut Window, cx: &mut Context<Self>) {
        let beside = self.panes.contains_key(&held.from) && self.tab_of_pane(held.from) == Some(self.active);
        if beside {
            let front = self.tabs.get(self.active).map(|tab| tab.id);
            self.browser_open_from_chat(held.from, run::address(port), window, cx);
            // A Thread that is too narrow to be halved is left whole, and the page takes a tab of its own that the window goes to.
            if let Some(ix) = front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id))
                && ix != self.active
            {
                self.select_tab_at(ix, window, cx);
            }
            self.focus_pane(held.from, window, cx);
            cx.emit(WorkspaceEvent::Tell(tr_f!("{task} is up on port {port}: opened in the Browser", task = task.to_string(), port = port)));
        } else {
            cx.emit(WorkspaceEvent::Tell(tr_f!("{task} is up on port {port}: open localhost:{port} in the Browser", task = task.to_string(), port = port)));
        }
        cx.notify();
    }
}
