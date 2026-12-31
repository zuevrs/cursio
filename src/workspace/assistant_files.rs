//! The assistant's scoped Files dock. Its selection never enters the general
//! tree, which can follow a different Thread or widen to a repository.
use super::*;
use super::assistants::Of;
use crate::assistant_tasks::evidence::{Facts, Reach, WorktreeId, assess, saved::{ProjectTree, Proof, identity}};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::Operation;
use std::path::{Path, PathBuf};
use crate::assistants::project_files as path;
use crate::assistants::remote::{CAPABILITIES, RemoteFault, RemotePlan};
mod panel;
pub(super) use panel::Panel;
mod rows;
mod reference;

#[derive(Clone, PartialEq, Eq)]
struct Scope {
    tie: Of,
    thread: PathBuf,
    root: PathBuf,
    folder: path::Directory,
    selected: usize,
    current: usize,
    grant: crate::assistants::record::Allowed,
    owner_revision: u64,
}

#[derive(Clone, Default)]
struct Folder {
    relative: PathBuf,
    extension: String,
    query: String,
    offset: usize,
}

#[derive(Clone)]
enum Page {
    Browse(Folder),
    Edit(std::sync::Arc<path::Edit>),
    New(bool),
    Save,
    Cancel,
    Draft(Box<Page>, std::sync::Arc<str>),
    Linked(Box<Page>, usize),
    Handoff(PathBuf),
    Filter(Folder),
    Find(Folder),
    Task(OperationId, String),
    File { folder: Folder, name: String, start: usize, siblings: Vec<Row> },
    Changes(usize),
    Result(usize, OperationId, String, Option<String>, usize),
    Locations,
    Choose,
    Select(usize),
    OpenAt(usize, Box<Page>),
    Project,
    Retry,
    Restore(Box<Page>),
    Remote(String, usize),
    Reconnect,
}

impl Page {
    fn file(folder: Folder, name: String) -> Self {
        Self::File { folder, name, start: 0, siblings: Vec::new() }
    }

    // Only the opened file carries the listing. The actions inside that listing stay shallow,
    // even after switching files repeatedly or paging through a preview.
    fn keep_listing(&mut self, current: Option<&Page>, rows: &[Row]) {
        if let Self::Draft(source, _) = self {
            return source.keep_listing(current, rows);
        }
        let Self::File { siblings, .. } = self else { return };
        if !siblings.is_empty() { return }
        match current.map(Page::origin) {
            Some(Self::Browse(_)) => *siblings = rows.to_vec(),
            Some(Self::File { siblings: held, .. }) => siblings.clone_from(held),
            _ => {}
        }
    }

    fn origin(&self) -> &Page {
        match self {
            Page::Linked(inner, _) | Page::Draft(inner, _) => inner.origin(),
            other => other,
        }
    }
}

#[derive(Clone)]
struct Row(String, String, Option<Page>);

fn remote_rows(plan: &RemotePlan, fault: Option<RemoteFault>) -> Vec<Row> {
    let mut rows = vec![
        Row(crate::report::redact(&plan.machine_name), "remote-computer".into(), None),
        Row(crate::report::redact(&plan.remote_cwd), "remote-root".into(), None),
    ];
    if let Some(fault) = fault {
        rows.push(Row(fault.to_string(), "remote-fault".into(), None));
        if fault == RemoteFault::Offline {
            rows.push(Row(tr!("Reconnect now").into(), "remote-reconnect".into(), Some(Page::Reconnect)));
        } else {
            rows.push(Row(tr!("Reopen this Thread from its assistant and check Project access.").into(), "remote-access".into(), None));
        }
        rows.push(Row(tr!("Reopen").into(), "remote-reopen".into(), Some(Page::Retry)));
    }
    let caps = CAPABILITIES;
    let labels = [
        (caps.cold_acp_thread, tr!("New Thread")), (caps.portable_identity_and_rules, tr!("Role")),
        (caps.portable_identity_and_rules, tr!("Rules")), (caps.ssh_folder_browsing, tr!("Files")),
        (caps.local_private_memory, tr!("Memory")), (caps.local_credentials, tr!("Agent account")),
        (caps.local_skills, tr!("Skills")), (caps.host_mcp_allowlist, tr!("MCP")),
    ];
    for (remote, label, key) in [(true, tr!("Remote"), "remote-works"), (false, tr!("Local"), "remote-private")] {
        let words = labels.iter().filter_map(|(works, word)| (*works == remote).then_some(*word)).collect::<Vec<_>>();
        rows.push(Row(format!("{label} · {}", words.join(" · ")), key.into(), None));
    }
    rows
}

// Build the folder choices from paths indexed under the one grant. Never send a joined child path
// back to SSH: the ordinary workspace's List and Glance can follow links outside that grant.
fn remote_listing(files: &[String], prefix: &str, offset: usize) -> Vec<Row> {
    let mut entries = std::collections::BTreeSet::new();
    for file in files {
        if file.contains('\\') || file.chars().any(|c| c.is_control() || crate::wire::is_turning(c))
            || file.split('/').any(|part| matches!(part, "" | "." | "..")) { continue }
        let Some(rest) = file.strip_prefix(prefix) else { continue };
        entries.insert(match rest.split_once('/') {
            Some((dir, _)) => (false, dir),
            None => (true, rest),
        });
    }
    let mut rows = vec![Row(tr!("Read only").into(), "remote-read".into(), None)];
    if !prefix.is_empty() {
        let parent = prefix.trim_end_matches('/').rsplit_once('/').map_or(String::new(), |(p, _)| format!("{p}/"));
        rows.push(Row(format!("{} · {}", tr!("Back"), crate::report::redact(prefix)), "remote-back".into(),
            Some(Page::Remote(parent, 0))));
    }
    if entries.is_empty() { rows.push(Row(tr!("No files here").into(), "remote-empty".into(), None)) }
    let offset = offset.min(entries.len().saturating_sub(1) / rows::PAGE * rows::PAGE);
    for (i, (file, name)) in entries.iter().skip(offset).take(rows::PAGE).enumerate() {
        let action = (!*file).then(|| Page::Remote(format!("{prefix}{name}/"), 0));
        let label = crate::report::redact(name);
        rows.push(Row(if *file { label } else { format!("{label}/") }, format!("remote-item-{i}"), action));
    }
    if offset > 0 {
        rows.push(Row(tr!("Previous").into(), "previous".into(), Some(Page::Remote(prefix.into(), offset - rows::PAGE))));
    }
    if offset + rows::PAGE < entries.len() {
        rows.push(Row(tr!("Next").into(), "next".into(), Some(Page::Remote(prefix.into(), offset + rows::PAGE))));
    }
    rows
}

#[cfg(test)]
#[test]
fn remote_folder_choices_only_descend_through_safe_index_names() {
    let files = ["src/lib.rs", "src/main.rs", "src/../other", "/absolute", "a//b", "../private", "other\\file"]
        .map(str::to_string);
    let dirs = remote_listing(&files, "", 0).into_iter().filter_map(|row| match row.2 {
        Some(Page::Remote(dir, _)) => Some(dir),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(dirs, vec!["src/"]);
    assert!(!remote_listing(&files, "src/", 0).iter().any(|row| matches!(&row.2, Some(Page::Remote(dir, _)) if !dir.is_empty())));
}

fn recovery_rows() -> Vec<Row> {
    vec![
        Row(tr!("Check the assistant’s folder and Project access, then reopen Files.").into(), "unavailable".into(), None),
        Row(tr!("Manage projects…").into(), "project".into(), Some(Page::Project)),
        Row(tr!("Retry").into(), "retry".into(), Some(Page::Retry)),
    ]
}

fn belongs(task: &Operation, scope: &Scope) -> bool {
    let tie = &scope.tie;
    scope.current == scope.selected && task.owner == tie.assistant && task.project == tie.project && task.host.is_empty()
        && task.caller.host.is_empty() && task.account == tie.account && task.caller.agent == tie.agent && task.replaced_by.is_none()
        && task.tree.is_some() && task.report.is_some() && Path::new(&task.folder) == scope.root && scope.root == scope.folder.path()
}

// Outside the Thread only an exact, unambiguous worktree path can name
// a result. Keep its operation and round through retries. Page::Result
// checks live access, tree identity and evidence before reading any file.
fn result_reference(scope: &Scope, people: &crate::assistants::snapshot::Snapshot, tasks: &[Operation], target: &Path) -> Option<Page> {
    let mut candidates = tasks.iter().filter_map(|task| {
        if !belongs(task, scope) || !caller_matches(task, people, &scope.tie) { return None }
        let place = task.place.as_ref()?;
        let name = reference::relative(Path::new(&place.path), target)?;
        let proof = Proof::read(task)?;
        let file = proof.paths.into_iter().find(|saved| Path::new(saved) == Path::new(name))?;
        Some(Page::Result(0, task.id.clone(), identity(task)?, Some(file), 0))
    });
    let page = candidates.next()?;
    candidates.next().is_none().then_some(page)
}

// Grants record canonical paths, but CURSIO_HOME may use a system alias such
// as /tmp on macOS. Resolve only the data directory. The store and bot folders
// below it must still pass Directory::personal's exact path and link checks.
fn personal_base(base: &Path) -> Option<PathBuf> {
    let store = base.parent()?;
    let data = crate::os_fs::canonical(store.parent()?).ok()?;
    Some(data.join(store.file_name()?).join(base.file_name()?))
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn personal_base_resolves_the_mac_temp_alias_without_following_bot_folders() {
    let base = Path::new("/tmp/assistants/assistant-homes");
    let expected = crate::os_fs::canonical("/tmp").unwrap().join("assistants/assistant-homes");
    assert_eq!(personal_base(base), Some(expected));
}

impl Scope {
    fn resolve(store: &crate::assistants::store::Store, people: &crate::assistants::snapshot::Snapshot,
        tie: Of, thread: PathBuf, selected: Option<usize>) -> Option<Self>
    {
        let cleared = people.clear(&tie.assistant, "", &thread).ok()?;
        if thread != cleared.folder || cleared.project != tie.project { return None }
        let one = people.get(&tie.assistant)?;
        let current = one.allowed.iter().position(|grant| grant.project == tie.project)?;
        let selected = selected.unwrap_or(current);
        let grant = one.allowed.get(selected)?;
        // An explicit switch reads only an existing grant. Keep the live Thread's
        // narrower boundary when returning to its Project.
        let place = if selected == current {
            cleared
        } else {
            people.clear(&tie.assistant, "", Path::new(&grant.root)).ok()?
        };
        if place.project != grant.project || Path::new(&grant.root) != place.root { return None }
        let folder = if crate::assistants::store::is_home(&grant.root) {
            let home = store.home_of(&tie.assistant, "");
            if place.folder != place.root || crate::assistants::store::owner_of_home(&grant.root).as_ref() != Some(&tie.assistant) {
                return None;
            }
            path::Directory::personal(&personal_base(home.parent()?.parent()?)?, &place.root, tie.assistant.as_str())?
        } else {
            path::Directory::cleared(&place)?
        };
        if !folder.exclusive(people, &tie.assistant, grant) { return None }
        Some(Self { tie, thread, root: place.root, folder, selected, current, grant: grant.clone(), owner_revision: one.revision })
    }

    // Location buttons hold indices into this assistant’s grants. A store-wide
    // counter also changes when someone edits an entirely different assistant.
    fn held_in(&self, people: &crate::assistants::snapshot::Snapshot) -> bool {
        people.get(&self.tie.assistant).is_some_and(|one| {
            one.revision == self.owner_revision && one.allowed.get(self.selected) == Some(&self.grant)
        }) && self.folder.exclusive(people, &self.tie.assistant, &self.grant)
    }
}

impl Workspace {
    // Remote Threads deliberately have no local space_tie. Follow the ordinary Files command
    // only for the exact terminal created by the remote start, never a reused pane number.
    pub(super) fn track_remote_files(&mut self, pane: PaneId, plan: RemotePlan, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.panes.get(&pane) else { return };
        self.assistants.remote_panes.insert(pane, (held.terminal.entity_id(), plan));
        if self.assistants.remote_files_watch.is_some() { return }
        self.assistants.remote_files_watch = Some(cx.observe_in(&cx.entity(), window, |this, _, window, cx| {
            this.assistants.remote_panes.retain(|pane, (terminal, _)| {
                this.panes.get(pane).is_some_and(|p| p.terminal.entity_id() == *terminal)
            });
            if this.assistants.remote_panes.is_empty() {
                this.assistants.remote_files_watch = None;
                return;
            }
            if !this.files.open || this.files.card.view != card::View::Files { return }
            let Some(pane) = this.tabs.get(this.active).map(|tab| tab.focused) else { return };
            let Some((_, plan)) = this.assistants.remote_panes.get(&pane) else { return };
            if let Some(panel) = this.files.card.assistant.as_ref().filter(|panel| panel.pane == pane) {
                // Invalidate a listing or pending read on disconnect or revocation; never retry automatically.
                if !matches!(panel.page, Some(Page::Remote(..))) { return }
                let people = this.assistants_seen().snapshot;
                let status = if plan.holds_grant(&people) { this.remote_connection(plan, cx) } else { Err(RemoteFault::ChangedGrant) };
                if let Err(fault) = status {
                    let rows = remote_rows(plan, Some(fault));
                    this.files_panel_rows(pane, None, rows, None, window, cx);
                }
                return;
            }
            this.assistant_files(pane, window, cx);
        }));
    }

    fn remote_connection(&self, plan: &RemotePlan, cx: &gpui_kit::App) -> Result<(), RemoteFault> {
        let machine = crate::assistants::remote::configured_machine(&plan.machine_name, &self.config.machines)?;
        if self.machine.as_deref() != Some(plan.machine_name.as_str()) || !plan.matches_machine(machine) {
            return Err(RemoteFault::ChangedGrant);
        }
        if self.remote_status(machine, cx)? != crate::machines::Status::Ready
            || !self.far.as_ref().is_some_and(|far| far.host() == plan.host)
            || !matches!(self.session.condition(), crate::session::Condition::Up) || self.session.is_quiet()
        { return Err(RemoteFault::Offline) }
        Ok(())
    }

    pub(super) fn remote_files_ready(&self, pane: PaneId, plan: &RemotePlan, cx: &gpui_kit::App) -> Result<(), RemoteFault> {
        if self.tabs.get(self.active).is_none_or(|tab| tab.focused != pane)
            || !self.assistants.remote_panes.get(&pane).is_some_and(|(terminal, held)| {
                held == plan && self.panes.get(&pane).is_some_and(|p| p.terminal.entity_id() == *terminal)
            })
        { return Err(RemoteFault::ChangedGrant) }
        self.check_remote_plan(plan, cx)?;
        self.remote_connection(plan, cx)
    }

    fn remote_files(&mut self, pane: PaneId, prefix: String, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, plan)) = self.assistants.remote_panes.get(&pane).cloned() else { return };
        if let Err(fault) = self.remote_files_ready(pane, &plan, cx) {
            self.files_panel_rows(pane, None, remote_rows(&plan, Some(fault)), None, window, cx);
            return;
        }
        let Some(far) = self.far.clone() else { return };
        let mut rows = remote_rows(&plan, None);
        rows.push(Row(tr!("Reading files…").into(), "loading".into(), None));
        let page = Page::Remote(prefix.clone(), offset);
        let live = self.files_panel_rows(pane, None, rows, Some(page.clone()), window, cx);
        let folder = plan.folder_question();
        let index = Question::Index { root: plan.remote_cwd.clone() };
        let asking = far.clone();
        let connected = crate::returns::back_for(&plan.machine_name);
        cx.spawn_in(window, async move |this, cx| {
            let answers = cx.background_executor().spawn(async move { asking.ask_all(vec![folder, index]) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if live.upgrade().is_none() || !this.files.open || this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane) { return }
                let result = this.remote_files_ready(pane, &plan, cx).and_then(|_| {
                    if !this.far.as_ref().is_some_and(|now| Arc::ptr_eq(now, &far))
                        || crate::returns::back_for(&plan.machine_name) != connected { return Err(RemoteFault::Offline) }
                    let [Ok(folder), Ok(index)] = answers.as_slice() else { return Err(RemoteFault::Offline) };
                    plan.check_folder(folder)?;
                    Ok(remote_listing(&index.files, &prefix, offset))
                });
                let mut rows = remote_rows(&plan, result.as_ref().err().copied());
                let page = result.ok().map(|listing| { rows.extend(listing); page });
                this.files_panel_rows(pane, None, rows, page, window, cx);
            });
        }).detach();
    }

    fn files_for_assistant(&self, pane: PaneId, selected: Option<usize>, cx: &gpui_kit::App) -> Option<Scope> {
        if self.tabs.get(self.active)?.focused != pane { return None }
        let tie = self.space_tie(pane, cx)?;
        let people = self.assistants.store.read();
        if !tie.host.is_empty() || self.tie_of_pane(pane, &people, cx)? != tie { return None }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let thread = terminal.chat()?.folder()?;
        Scope::resolve(&self.assistants.store, &people, tie, thread, selected)
    }

    pub(super) fn assistant_reference(&mut self, pane: PaneId, target: &Path, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.assistants.remote_panes.contains_key(&pane) {
            self.assistant_files(pane, window, cx);
            return true;
        }
        let Some(scope) = self.files_for_assistant(pane, None, cx) else {
            // A revoked binding must not fall through to the general editor.
            let claimed = self.panes.get(&pane).is_some_and(|held| {
                let terminal = held.terminal.read(cx);
                terminal.draft_scope().is_some() || terminal.session().is_some_and(|session| {
                    self.assistants_seen().snapshot.all().iter().any(|one| one.bindings.iter().any(|binding| {
                        binding.conversation.as_deref() == Some(session) && Self::assistant_agent_matches(terminal, &binding.who.agent)
                    }))
                })
            });
            if !claimed && !self.assistant_waits_for_tie(pane) && !self.is_a_task_thread(pane) { return false }
            self.files_recover(pane, window, cx);
            return true;
        };
        let page = if let Some(name) = reference::relative(&scope.thread, target) {
            rows::file_page(name)
        } else {
            Page::Handoff(target.to_owned())
        };
        let page = if let Some(at) = line.filter(|at| *at > 0) {
            Page::Linked(Box::new(page), at)
        } else {
            page
        };
        self.files_load(pane, scope, page, window, cx);
        true
    }

    pub(super) fn assistant_result_files(&mut self, pane: PaneId, task: Operation, stamp: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scope) = self.files_for_assistant(pane, None, cx) else {
            return self.files_recover(pane, window, cx);
        };
        self.files_load(pane, scope, Page::Result(0, task.id, stamp, None, 0), window, cx);
    }

    pub(super) fn assistant_files(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.remote_panes.contains_key(&pane) {
            return self.remote_files(pane, String::new(), 0, window, cx);
        }
        let Some(scope) = self.files_for_assistant(pane, None, cx) else {
            return self.files_recover(pane, window, cx);
        };
        self.files_load(pane, scope, Page::Browse(Folder::default()), window, cx);
    }

    // A moved Project can break the live tie. Its unique session holder
    // can still lead to settings, never to a filesystem read.
    fn files_settings_owner(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<crate::assistants::id::AssistantId> {
        if self.machine.is_some() { return None }
        let people = self.assistants.store.read();
        if let Some(tie) = self.tie_of_pane(pane, &people, cx) { return Some(tie.assistant) }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let (one, binding) = people.sole_holder_of(terminal.session()?)?;
        (one.is_active() && binding.who.host.is_empty() && Self::assistant_agent_matches(terminal, &binding.who.agent)).then(|| one.id.clone())
    }

    fn files_recover(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let rows = recovery_rows();
        self.files_panel_rows(pane, None, rows, None, window, cx);
    }

    fn files_lost(&mut self, pane: PaneId, held: &Scope, retry: Page, window: &mut Window, cx: &mut Context<Self>) {
        let rows = vec![
            Row(tr!("This file or folder is no longer available.").into(), "missing".into(), None),
            Row(tr!("Retry").into(), "retry".into(), Some(Page::Restore(Box::new(retry)))),
            Row(tr!("Manage projects…").into(), "project".into(), Some(Page::Project)),
        ];
        self.files_panel_rows(pane, Some(held.clone()), rows, None, window, cx);
    }

    fn files_load(&mut self, pane: PaneId, scope: Scope, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let stores = self.delegate.stores.clone();
        let held = scope.clone();
        let loading = self.files_panel_rows(pane, Some(scope.clone()), vec![
            Row(tr!("Reading files…").into(), "loading".into(), None),
        ], Some(page.clone()), window, cx);
        cx.spawn_in(window, async move |this, cx| {
            // Reading the task journal can block. Pin the exact receipt
            // before loading, even if the file disappears during the read.
            let page = if let Page::Handoff(target) = page.origin() {
                let target = target.clone();
                let stores = stores.clone();
                let scope = held.clone();
                let request = page.clone();
                cx.background_executor().spawn(async move {
                    let people = stores.people.read();
                    if !scope.held_in(&people) { return None }
                    let book = stores.tasks.read();
                    if let Some(result) = result_reference(&scope, &people, book.all(), &target) {
                        return Some(match request {
                            Page::Linked(_, at) => Page::Linked(Box::new(result), at),
                            _ => result,
                        });
                    }
                    // A missing or ambiguous receipt must not fall through to
                    // a broader grant containing the task's worktree.
                    if book.all().iter().filter_map(|task| task.place.as_ref()).any(|place| target.starts_with(&place.path)) {
                        return None;
                    }
                    let one = people.get(&scope.tie.assistant)?;
                    let roots = one.allowed.iter().map(|grant| Path::new(&grant.root));
                    let (index, name) = reference::attached(&target, scope.current, roots)?;
                    let root = &one.allowed[index].root;
                    let place = people.clear(&one.id, "", Path::new(root)).ok()?;
                    if place.project != one.allowed[index].project || place.root != Path::new(root) || !path::granted(&place) {
                        return None;
                    }
                    Some(rows::open_at(index, name, &request))
                }).await.unwrap_or(page)
            } else {
                page
            };
            // Run the same read again, including the task receipt and grant checks.
            let (page, requested) = match page {
                Page::Draft(source, seen) => (*source, Some(seen)),
                other => (other, None),
            };
            let retry = page.clone();
            let ready = cx.background_executor().spawn(async move {
                // The worker may have waited while another window removed a grant.
                let people = stores.people.read();
                if !held.held_in(&people)
                    || people.clear(&held.tie.assistant, "", &held.thread).ok()?.project != held.tie.project
                    || people.clear(&held.tie.assistant, "", held.folder.path()).ok()?.project != held.grant.project
                {
                    return None;
                }
                let (page, line) = match page {
                    Page::Linked(inner, line) => (*inner, Some(line)),
                    other => (other, None),
                };
                match page {
                    Page::Browse(folder) => rows::browse(&held.folder, folder),
                    Page::Filter(folder) => rows::filters(&held.folder, folder),
                    Page::File { folder, name, start, .. } => {
                        let back = Page::Browse(folder.clone());
                        let file = folder.relative.join(&name);
                        let (content, edit) = held.folder.inspect_for_edit(file.to_str()?)?;
                        let label = held.folder.path().file_name()?.to_str()?;
                        let title = format!("{label} · {}", file.display());
                        let start = rows::linked_offset(&content, line, start);
                        let mut rows = rows::preview(&title, content, start, back, held.selected == held.current, |start| Page::File {
                            folder: folder.clone(), name: name.clone(), start, siblings: Vec::new(),
                        });
                        if let Some(edit) = edit {
                            rows.insert(2, Row(tr!("Edit").into(), "edit".into(), Some(Page::Edit(std::sync::Arc::new(edit)))));
                        }
                        Some(rows)
                    }
                    Page::Changes(offset) => {
                        let book = stores.tasks.read();
                        let mut tasks: Vec<_> = book.all().iter().filter(|task| {
                            belongs(task, &held) && caller_matches(task, &people, &held.tie)
                                && Proof::read(task).is_some_and(|proof| proof.has_snapshot() && !proof.partial && !proof.paths.is_empty())
                                && people.held_for(&task.owner, &task.project, "", task.made).is_ok()
                        }).collect();
                        tasks.sort_by_key(|task| std::cmp::Reverse(task.changed));
                        Some(rows::changes(&tasks, offset))
                    }
                    Page::Result(offset, id, key, name, start) => {
                        let book = stores.tasks.read();
                        let task = book.get(&id)?;
                        let proof = Proof::read(task)?;
                        if !belongs(task, &held) || identity(task)? != key || !caller_matches(task, &stores.people.read(), &held.tie)
                            || stores.people.still(task).is_err() || task.tree != WorktreeId::of_task(task) {
                            return None;
                        }
                        let place = task.place.as_ref()?;
                        let root = crate::os_fs::canonical(Path::new(&place.path)).ok()?;
                        if !path::allowed(&root) || root != Path::new(&place.path) || root == held.root
                            || held.root.starts_with(&root) || !Path::new(&place.cwd).starts_with(&root)
                            || stores.people.read().all().iter().flat_map(|person| &person.allowed).any(|other| {
                                let other_root = Path::new(&other.root);
                                other.project != held.tie.project && (root.starts_with(other_root) || other_root.starts_with(&root))
                            }) {
                            return None;
                        }
                        let facts = Facts { folder: task.tree, ..Default::default() };
                        let current = || proof.matches(&assess(task, stores.tasks.now(), &stores.people, &ProjectTree(task), &facts));
                        if proof.partial || proof.paths.is_empty() || !proof.has_snapshot() || !current() { return None }
                        let result = |file, at| Page::Result(offset, id.clone(), key.clone(), file, at);
                        let lines = if let Some(file) = name {
                            let index = proof.paths.iter().position(|path| path == &file)?;
                            let content = reference::inspect(&path::Directory::project(&root)?, &file)?;
                            if !current() { return None }
                            let start = rows::linked_offset(&content, line, start);
                            rows::preview(&file, content, start, result(None, index / rows::PAGE * rows::PAGE), true, |at| result(Some(file.clone()), at))
                        } else {
                            rows::results(&root, &proof.paths, offset, start, result)
                        };
                        let fresh = stores.tasks.read();
                        let now = fresh.get(&id)?;
                        (belongs(now, &held) && identity(now)? == key && now.tree == WorktreeId::of(&root)
                            && Proof::read(now)?.paths == proof.paths && caller_matches(now, &stores.people.read(), &held.tie)
                            && stores.people.still(now).is_ok()).then_some(lines)
                    }
                    Page::OpenAt(index, file) => {
                        let root = &people.get(&held.tie.assistant)?.allowed.get(index)?.root;
                        Some(rows::confirm_switch(index, *file, root))
                    }
                    Page::Remote(..) | Page::Reconnect | Page::Edit(_) | Page::New(_) | Page::Save | Page::Cancel
                    | Page::Draft(..) | Page::Handoff(_) | Page::Linked(..) | Page::Find(_) | Page::Task(..) | Page::Restore(_) | Page::Retry | Page::Project | Page::Locations | Page::Choose | Page::Select(_) => None,
                }
            }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                // A later click, a closed panel or a different Thread retires this read.
                if loading.upgrade().is_none() || this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane) {
                    return;
                }
                if this.files_for_assistant(pane, Some(scope.selected), cx).as_ref() != Some(&scope) {
                    // Never restore a numeric grant index after a revision change.
                    let retry = if matches!(&retry, Page::OpenAt(..)) { Page::Browse(Folder::default()) } else { retry };
                    return this.files_lost(pane, &scope, retry, window, cx);
                }
                // A saved task can outlive its worktree. Navigation reads the
                // task again and grants no access to the missing worktree.
                let mut rows = ready.unwrap_or_else(|| rows::unavailable(retry.clone()));
                if let Some(seen) = requested {
                    let actual = rows.iter().find_map(|row| match &row.2 {
                        Some(Page::Draft(_, text)) => Some(text.as_ref()),
                        _ => None,
                    });
                    if let Some(words) = reference::reviewed(&seen, actual) {
                        let owner = format!("{}:{}", scope.tie.assistant.as_str(), scope.tie.project.as_str());
                        let chat = this.panes.get(&pane).filter(|held| {
                            held.shows_chat() && held.terminal.read(cx).draft_scope() == Some(owner.as_str())
                        }).and_then(|held| held.chat.clone());
                        if let Some(chat) = chat
                            && this.draft_scope_of(pane, cx).as_deref() == Some(owner.as_str())
                            && !this.assistant_waits_for_tie(pane)
                            && !this.draft_edits.iter().any(|edit| edit.thread == pane)
                            && chat.read(cx).editing_draft(cx).is_none()
                            && !chat.read(cx).has_draft(cx) && chat.read(cx).draft(cx).is_empty()
                        {
                            this.space_conversation(pane, &scope.tie.assistant, cx);
                            chat.update(cx, |chat, cx| chat.add_text(words, window, cx));
                            this.toggle_files(window, cx);
                            this.focus_current(window, cx);
                            return;
                        }
                        rows.insert(0, Row(tr!("Open this Thread with an empty draft to edit a copy.").into(), "occupied".into(), None));
                    } else {
                        rows.insert(0, Row(tr!("The file changed. Review it again before editing a copy.").into(), "changed".into(), None));
                    }
                }
                if let Page::Result(_, id, key, _, _) = retry.origin() {
                    rows.insert(rows.len().min(1), Row(tr!("Task").into(), "open-task".into(), Some(Page::Task(id.clone(), key.clone()))));
                }
                this.files_panel_rows(pane, Some(scope), rows, Some(retry), window, cx);
            });
        }).detach();
    }

    fn files_action(&mut self, mut action: Page, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.files.card.assistant.as_mut() else { return };
        let (pane, scope, assistant) = (panel.pane, panel.scope.clone(), panel.owner.clone());
        if self.tabs.get(self.active).is_none_or(|tab| tab.focused != pane) { return }
        if panel.writing() && !matches!(action, Page::Save | Page::Cancel) { return }
        action.keep_listing(panel.page.as_ref(), &panel.rows);
        let picking = panel.locations.take().is_some();
        if picking { window.focus(&self.card_stop_handle("assistant-files-locations", cx), cx); }
        cx.notify();
        if let Some((_, plan)) = self.assistants.remote_panes.get(&pane) {
            let id = plan.assistant_id.clone();
            return match action {
                Page::Reconnect => self.reconnect_bot_computer(&id, cx),
                Page::Remote(prefix, offset) => self.remote_files(pane, prefix, offset, window, cx),
                Page::Browse(_) | Page::Retry => self.assistant_files(pane, window, cx),
                Page::Changes(_) => self.notice_error(tr!("Read only"), cx),
                _ => {}
            };
        }
        match &action {
            Page::Locations => {
                if picking { return }
                let Some(held) = &scope else { return };
                let Some(current) = self.files_for_assistant(pane, None, cx)
                    .filter(|now| now.tie == held.tie && now.thread == held.thread) else {
                    return self.files_recover(pane, window, cx);
                };
                if current.owner_revision != held.owner_revision {
                    return self.files_load(pane, current, Page::Browse(Folder::default()), window, cx);
                }
                self.files_locations(pane, held, window, cx);
            }
            Page::Restore(retry) => {
                // A removed grant can shift every index. Retry only the
                // original grant in the same Thread, even after a reorder.
                let Some(held) = &scope else { return };
                let people = self.assistants.store.read();
                let index = people.get(&held.tie.assistant)
                    .and_then(|one| one.allowed.iter().position(|grant| grant == &held.grant));
                let next = index.and_then(|at| self.files_for_assistant(pane, Some(at), cx))
                    .filter(|next| next.tie == held.tie && next.thread == held.thread
                        && next.grant == held.grant && next.folder == held.folder);
                if let Some(next) = next {
                    let page = retry.as_ref().clone();
                    match page {
                        Page::Find(folder) => self.files_load(pane, next, Page::Browse(folder), window, cx),
                        _ => self.files_load(pane, next, page, window, cx),
                    }
                } else {
                    self.files_lost(pane, held, retry.as_ref().clone(), window, cx);
                }
            }
            Page::Retry => {
                if assistant.is_some() && self.files_settings_owner(pane, cx) == assistant {
                    self.assistant_files(pane, window, cx);
                } else {
                    self.say_here_error(tr!("Open the assistant’s Thread again").to_string(), cx);
                }
            }
            Page::Project => {
                if let Some(id) = assistant.as_ref().filter(|id| self.files_settings_owner(pane, cx).as_ref() == Some(*id)) {
                    self.open_assistant_preferences(id.clone(), false, window, cx);
                } else {
                    self.say_here(tr!("Check the assistant’s folder and Project access, then reopen Files.").to_string(), true, cx);
                }
            }
            _ => {
                let Some(scope) = scope.clone() else { return };
                if self.files_for_assistant(pane, Some(scope.selected), cx).as_ref() != Some(&scope) {
                    if matches!(action, Page::Edit(_) | Page::New(_) | Page::Save | Page::Cancel) {
                        return self.files_recover(pane, window, cx);
                    }
                    // A location index can point to another grant after a reorder.
                    let retry = match &action {
                        Page::Select(_) | Page::OpenAt(..) | Page::Task(..) | Page::Choose => Page::Browse(Folder::default()),
                        _ => action.clone(),
                    };
                    return self.files_lost(pane, &scope, retry, window, cx);
                }
                match &action {
                    Page::Edit(_) | Page::New(_) | Page::Save | Page::Cancel => self.files_write_action(action, scope, window, cx),
                    Page::Find(folder) => self.files_find(folder.clone(), window, cx),
                    Page::Choose => self.files_choose(pane, scope, window, cx),
                    Page::Task(id, key) => {
                        let book = self.delegate.stores.tasks.read();
                        let people = self.assistants.store.read();
                        let valid = book.get(id).is_some_and(|task| {
                            belongs(task, &scope) && identity(task).as_ref() == Some(key)
                                && caller_matches(task, &people, &scope.tie)
                                && self.delegate.stores.people.still(task).is_ok()
                        });
                        if valid {
                            self.space_open_task(pane, &scope.tie, id.as_str(), window, cx);
                        } else {
                            self.files_load(pane, scope, Page::Changes(0), window, cx);
                        }
                    }
                    Page::Select(index) | Page::OpenAt(index, _) => {
                        let Some(next) = self.files_for_assistant(pane, Some(*index), cx)
                            .filter(|next| next.tie == scope.tie && next.thread == scope.thread && next.owner_revision == scope.owner_revision) else {
                            let rows = match &action {
                                Page::OpenAt(..) => rows::unavailable(action.clone()),
                                _ => rows::missing_location(*index),
                            };
                            self.files_panel_rows(pane, Some(scope), rows, None, window, cx);
                            return;
                        };
                        let page = match &action {
                            Page::OpenAt(_, file) => file.as_ref().clone(),
                            _ => Page::Browse(Folder::default()),
                        };
                        self.files_load(pane, next, page, window, cx);
                    }
                    _ => self.files_load(pane, scope, action.clone(), window, cx),
                }
            }
        }
    }
}

fn caller_matches(task: &Operation, people: &crate::assistants::snapshot::Snapshot, tie: &Of) -> bool {
    let Some(id) = &task.caller.binding else { return false };
    let Some(one) = people.get(&task.owner) else { return false };
    one.bindings.iter().any(|binding| {
        binding.id == *id && binding.project == task.project
            && binding.retired.is_none_or(|end| matches!(end.why, crate::assistants::binding::Ended::Closed))
            && binding.who.host.is_empty() && binding.who.agent == task.caller.agent
            && binding.who.account == tie.account && binding.conversation.as_deref() == Some(task.caller.thread.as_str())
    })
}
