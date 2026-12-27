//! A read-only browser. No selection is installed in the window's general
//! Files panel, which can follow a different Thread or widen to a repository.
use super::*;
use super::assistants::Of;
use crate::assistant_tasks::evidence::{Facts, Reach, WorktreeId, assess, saved::{ProjectTree, Proof, identity}};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::Operation;
use std::path::{Path, PathBuf};
use crate::assistants::project_files as path;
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
    revision: u64,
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
    Draft(Box<Page>, std::sync::Arc<str>),
    Linked(Box<Page>, usize),
    Handoff(PathBuf),
    Filter(Folder),
    Find(Folder),
    Task(OperationId, String),
    File(Folder, String, usize),
    Changes(usize),
    Result(usize, OperationId, String, Option<String>, usize),
    Locations,
    Select(usize),
    OpenAt(usize, Box<Page>),
    Project,
    Retry,
    Restore(Box<Page>),
}

impl Page {
    fn origin(&self) -> &Page {
        match self {
            Page::Linked(inner, _) => inner.as_ref(),
            other => other,
        }
    }
}

struct Row(String, String, Option<Page>);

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

impl Workspace {
    fn files_for_assistant(&self, pane: PaneId, selected: Option<usize>, cx: &gpui_kit::App) -> Option<Scope> {
        if self.tabs.get(self.active)?.focused != pane { return None }
        let tie = self.space_tie(pane, cx)?;
        let people = self.assistants.store.read();
        if !tie.host.is_empty() || self.tie_of_pane(pane, &people, cx)? != tie { return None }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let thread = terminal.chat()?.folder()?;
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
            let home = self.assistants.store.home_of(&tie.assistant, "");
            if place.folder != place.root || crate::assistants::store::owner_of_home(&grant.root).as_ref() != Some(&tie.assistant) {
                return None;
            }
            path::Directory::personal(home.parent()?.parent()?, &place.root, tie.assistant.as_str())?
        } else {
            path::Directory::cleared(&place)?
        };
        let personal = folder.personal_folder();
        if people.all().iter().any(|person| person.allowed.iter().any(|other| {
            let other_root = Path::new(&other.root);
            (other.project != grant.project && other_root.starts_with(folder.path()))
                || (personal && person.id != one.id && folder.path().starts_with(other_root))
        })) {
            return None;
        }
        Some(Scope { tie, thread, root: place.root, folder, selected, current, grant: grant.clone(), revision: people.revision() })
    }

    pub(super) fn assistant_reference(&mut self, pane: PaneId, target: &Path, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> bool {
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
        let rows = vec![
            Row(tr!("Check the assistant’s folder and Project access, then reopen Files.").into(), "unavailable".into(), None),
            Row(tr!("Manage projects…").into(), "project".into(), Some(Page::Project)),
            Row(tr!("Retry").into(), "retry".into(), Some(Page::Retry)),
        ];
        self.files_menu_rows(pane, None, rows, window, cx);
    }

    fn files_locations(&mut self, pane: PaneId, scope: Scope, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.assistants.store.read();
        let Some(one) = people.get(&scope.tie.assistant).filter(|_| people.revision() == scope.revision) else {
            return self.files_recover(pane, window, cx);
        };
        let rows = rows::locations(one.allowed.iter().map(|grant| {
            if crate::assistants::store::is_home(&grant.root) {
                return (crate::assistants::store::owner_of_home(&grant.root).as_ref() == Some(&one.id))
                    .then(|| tr!("Personal files").to_owned());
            }
            path::location(Path::new(&grant.root)).then(|| crate::graphemes::middle(&grant.root, 52))
        }));
        self.files_menu_rows(pane, Some(scope), rows, window, cx);
    }

    fn files_lost(&mut self, pane: PaneId, held: &Scope, retry: Page, window: &mut Window, cx: &mut Context<Self>) {
        let rows = vec![
            Row(tr!("This file or folder is no longer available.").into(), "missing".into(), None),
            Row(tr!("Retry").into(), "retry".into(), Some(Page::Restore(Box::new(retry)))),
            Row(tr!("Switch folder…").into(), "locations".into(), Some(Page::Locations)),
            Row(tr!("Manage projects…").into(), "project".into(), Some(Page::Project)),
        ];
        self.files_menu_rows(pane, Some(held.clone()), rows, window, cx);
    }

    // Keep the capability in the window, never in the editable answer or palette history.
    fn files_find(&mut self, pane: PaneId, scope: Scope, folder: Folder, window: &mut Window, cx: &mut Context<Self>) {
        let ask = crate::palette::Ask {
            what: "assistant-files-find", state: String::new(),
            hint: tr!("File name or relative path in this folder").into(), preset: folder.query.clone(),
        };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette.clone(), window, cx);
        self.palette_events = Some(cx.subscribe_in(&palette, window, move |this, card, event: &PaletteEvent, window, cx| {
            if this.palette.as_ref() != Some(&card) { return }
            let next = match event {
                PaletteEvent::Dismiss | PaletteEvent::Back => folder.clone(),
                PaletteEvent::Answer { text, .. } => Folder {
                    query: text.trim().to_owned(), extension: String::new(), offset: 0, ..folder.clone()
                },
                _ => return,
            };
            this.close_palette(window, cx);
            if this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane) { return }
            if this.files_for_assistant(pane, Some(scope.selected), cx).as_ref() != Some(&scope) {
                return this.files_lost(pane, &scope, Page::Browse(next), window, cx);
            }
            this.files_load(pane, scope.clone(), Page::Browse(next), window, cx);
        }));
    }

    fn files_load(&mut self, pane: PaneId, scope: Scope, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let stores = self.delegate.stores.clone();
        let held = scope.clone();
        let loading = self.files_menu_rows(pane, Some(scope.clone()), vec![
            Row(tr!("Reading files…").into(), "loading".into(), None),
        ], window, cx);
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
                    if people.revision() != scope.revision { return None }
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
                if people.revision() != held.revision
                    || people.get(&held.tie.assistant)?.allowed.get(held.selected)? != &held.grant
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
                    Page::Browse(folder) => {
                        let mut rows = rows::browse(&held.folder, folder)?;
                        let kind = if held.folder.personal_folder() { tr!("Personal files") } else { tr!("Project files") };
                        rows.insert(0, Row(format!("{kind} · {}", tr!("Switch folder…")), "locations".into(), Some(Page::Locations)));
                        if held.selected == held.current && held.root == held.folder.path() {
                            rows.insert(2, Row(tr!("Changes").into(), "changes".into(), Some(Page::Changes(0))));
                        }
                        Some(rows)
                    }
                    Page::Filter(folder) => rows::filters(&held.folder, folder),
                    Page::File(folder, name, start) => {
                        let back = Page::Browse(folder.clone());
                        let file = folder.relative.join(&name);
                        let content = reference::inspect(&held.folder, file.to_str()?)?;
                        let label = held.folder.path().file_name()?.to_str()?;
                        let title = format!("{label} · {}", file.display());
                        let start = rows::linked_offset(&content, line, start);
                        Some(rows::preview(&title, content, start, back, held.selected == held.current, |at| Page::File(folder.clone(), name.clone(), at)))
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
                    Page::Draft(..) | Page::Handoff(_) | Page::Linked(..) | Page::Find(_) | Page::Task(..) | Page::Restore(_) | Page::Retry | Page::Project | Page::Locations | Page::Select(_) => None,
                }
            }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.sidebar.menu.is_none() || loading.upgrade().is_none_or(|menu| this.sidebar.menu_focus.as_ref() != Some(&menu.focus_handle(cx))) {
                    return;
                }
                if this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane) {
                    return this.close_tab_menu(window, cx);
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
                            this.close_tab_menu(window, cx);
                            this.focus_current(window, cx);
                            return;
                        }
                        rows.insert(0, Row(tr!("Open this Thread with an empty draft to edit a copy.").into(), "occupied".into(), None));
                    } else {
                        rows.insert(0, Row(tr!("The file changed. Review it again before editing a copy.").into(), "changed".into(), None));
                    }
                }
                if let Page::Result(_, id, key, _, _) = retry.origin() {
                    rows.insert(1, Row(tr!("Task").into(), "open-task".into(), Some(Page::Task(id.clone(), key.clone()))));
                }
                this.files_menu_rows(pane, Some(scope), rows, window, cx);
            });
        }).detach();
    }

    fn files_menu_rows(&mut self, pane: PaneId, scope: Option<Scope>, rows: Vec<Row>, window: &mut Window, cx: &mut Context<Self>)
        -> gpui_kit::WeakEntity<gpui_kit::component::menu::PopupMenu>
    {
        let (theme, owner) = (self.theme, cx.entity().downgrade());
        let assistant = scope.as_ref().map(|held| held.tie.assistant.clone()).or_else(|| self.files_settings_owner(pane, cx));
        let menu = controls::build_menu(window, cx, None, move |mut menu, _, menu_cx| {
            menu = menu.min_w(px(302.0)).max_w(px(480.0));
            for Row(label, key, action) in rows {
                let enabled = action.is_some();
                let item = controls::menu_item(move |_, _| {
                    let row = controls::menu_line(label.clone(), controls::MenuLook::default(), enabled, theme).max_w(px(460.0));
                    probe::named(row, || format!("assistant-files-{key}"))
                });
                let Some(action) = action else {
                    menu = menu.item(item.disabled(true));
                    continue;
                };
                let (owner, scope, assistant) = (owner.clone(), scope.clone(), assistant.clone());
                let focus = menu.focus_handle(menu_cx);
                menu = menu.item(item.on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        if this.sidebar.menu_focus.as_ref() != Some(&focus) { return }
                        this.close_tab_menu(window, cx);
                        if this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane) { return }
                        match &action {
                            Page::Locations => {
                                let Some(held) = &scope else { return };
                                let Some(current) = this.files_for_assistant(pane, None, cx)
                                    .filter(|now| now.tie == held.tie && now.thread == held.thread) else {
                                    return this.files_recover(pane, window, cx);
                                };
                                this.files_locations(pane, current, window, cx);
                            }
                            Page::Restore(retry) => {
                                // A removed grant can shift every index. Retry only the
                                // original grant in the same Thread, even after a reorder.
                                let Some(held) = &scope else { return };
                                let people = this.assistants.store.read();
                                let index = people.get(&held.tie.assistant)
                                    .and_then(|one| one.allowed.iter().position(|grant| grant == &held.grant));
                                let next = index.and_then(|at| this.files_for_assistant(pane, Some(at), cx))
                                    .filter(|next| next.tie == held.tie && next.thread == held.thread
                                        && next.grant == held.grant && next.folder == held.folder);
                                if let Some(next) = next {
                                    let page = retry.as_ref().clone();
                                    match page {
                                        Page::Find(folder) => this.files_find(pane, next, folder, window, cx),
                                        _ => this.files_load(pane, next, page, window, cx),
                                    }
                                } else {
                                    this.files_lost(pane, held, retry.as_ref().clone(), window, cx);
                                }
                            }
                            Page::Retry => {
                                if assistant.is_some() && this.files_settings_owner(pane, cx) == assistant {
                                    this.assistant_files(pane, window, cx);
                                } else {
                                    this.say_here_error(tr!("Open the assistant’s Thread again").to_string(), cx);
                                }
                            }
                            Page::Project => {
                                if let Some(id) = assistant.as_ref().filter(|id| this.files_settings_owner(pane, cx).as_ref() == Some(*id)) {
                                    this.open_assistant_preferences(id.clone(), false, window, cx);
                                } else {
                                    this.say_here(tr!("Check the assistant’s folder and Project access, then reopen Files.").to_string(), true, cx);
                                }
                            }
                            _ => {
                                let Some(scope) = scope.clone() else { return };
                                if this.files_for_assistant(pane, Some(scope.selected), cx).as_ref() != Some(&scope) {
                                    // A location index can point to another grant after a reorder.
                                    let retry = match &action {
                                        Page::Select(_) | Page::OpenAt(..) | Page::Task(..) => Page::Browse(Folder::default()),
                                        _ => action.clone(),
                                    };
                                    return this.files_lost(pane, &scope, retry, window, cx);
                                }
                                match &action {
                                    Page::Find(folder) => this.files_find(pane, scope, folder.clone(), window, cx),
                                    Page::Task(id, key) => {
                                        let book = this.delegate.stores.tasks.read();
                                        let people = this.assistants.store.read();
                                        let valid = book.get(id).is_some_and(|task| {
                                            belongs(task, &scope) && identity(task).as_ref() == Some(key)
                                                && caller_matches(task, &people, &scope.tie)
                                                && this.delegate.stores.people.still(task).is_ok()
                                        });
                                        if valid {
                                            this.space_open_task(pane, &scope.tie, id.as_str(), window, cx);
                                        } else {
                                            this.files_load(pane, scope, Page::Changes(0), window, cx);
                                        }
                                    }
                                    Page::Select(index) | Page::OpenAt(index, _) => {
                                        let Some(next) = this.files_for_assistant(pane, Some(*index), cx)
                                            .filter(|next| next.tie == scope.tie && next.thread == scope.thread && next.revision == scope.revision) else {
                                            let rows = match &action {
                                                Page::OpenAt(..) => rows::unavailable(action.clone()),
                                                _ => rows::missing_location(*index),
                                            };
                                            this.files_menu_rows(pane, Some(scope), rows, window, cx);
                                            return;
                                        };
                                        let page = match &action {
                                            Page::OpenAt(_, file) => file.as_ref().clone(),
                                            _ => Page::Browse(Folder::default()),
                                        };
                                        this.files_load(pane, next, page, window, cx);
                                    }
                                    _ => this.files_load(pane, scope, action.clone(), window, cx),
                                }
                            }
                        }
                    }).ok();
                }));
            }
            menu
        });
        let weak = menu.downgrade();
        self.show_tab_menu("assistant-files-menu", None, window.mouse_position(), menu, window, cx);
        weak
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
