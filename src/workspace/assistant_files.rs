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

#[derive(Clone, PartialEq, Eq)]
struct Scope {
    tie: Of,
    thread: PathBuf,
    root: PathBuf,
    folder: path::Directory,
    selected: usize,
    current: usize,
    since: u64,
    revision: u64,
}

#[derive(Clone, Default)]
struct Folder {
    relative: PathBuf,
    extension: String,
    offset: usize,
}

#[derive(Clone)]
enum Page {
    Browse(Folder),
    Filter(Folder),
    File(Folder, String, usize),
    Changes(usize),
    Result(usize, OperationId, String, Option<String>, usize),
    Locations,
    Select(usize),
    Project,
    Retry,
}

struct Row(String, String, Option<Page>);

fn belongs(task: &Operation, scope: &Scope) -> bool {
    let tie = &scope.tie;
    scope.current == scope.selected && task.owner == tie.assistant && task.project == tie.project && task.host.is_empty()
        && task.caller.host.is_empty() && task.account == tie.account && task.caller.agent == tie.agent && task.replaced_by.is_none()
        && task.tree.is_some() && task.report.is_some() && Path::new(&task.folder) == scope.root && scope.root == scope.folder.path()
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
            if !path::allowed(&place.root) { return None }
            path::Directory::project(&place.folder)?
        };
        let personal = folder.personal_folder();
        if people.all().iter().any(|person| person.allowed.iter().any(|other| {
            let other_root = Path::new(&other.root);
            (other.project != grant.project && other_root.starts_with(folder.path()))
                || (personal && person.id != one.id && folder.path().starts_with(other_root))
        })) {
            return None;
        }
        Some(Scope { tie, thread, root: place.root, folder, selected, current, since: grant.since, revision: people.revision() })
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
        if let Some(tie) = self.space_tie(pane, cx) { return Some(tie.assistant) }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let people = self.assistants.store.read();
        let (one, binding) = people.sole_holder_of(terminal.session()?)?;
        (one.is_active() && binding.who.host.is_empty()).then(|| one.id.clone())
    }

    fn files_recover(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let rows = vec![
            Row(tr!("Check the assistant’s folder and Project access, then reopen Files.").into(), "unavailable".into(), None),
            Row(tr!("Manage Projects…").into(), "project".into(), Some(Page::Project)),
            Row(tr!("Retry").into(), "retry".into(), Some(Page::Retry)),
        ];
        self.files_menu_rows(pane, None, rows, window, cx);
    }

    fn files_load(&mut self, pane: PaneId, scope: Scope, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let stores = self.delegate.stores.clone();
        let held = scope.clone();
        let loading = self.files_menu_rows(pane, Some(scope.clone()), vec![
            Row(tr!("Reading files…").into(), "loading".into(), None),
        ], window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let ready = cx.background_executor().spawn(async move {
                match page {
                    Page::Browse(folder) => {
                        let mut rows = rows::browse(&held.folder, folder)?;
                        let kind = if held.folder.personal_folder() { tr!("Personal files") } else { tr!("Project files") };
                        rows.insert(0, Row(format!("{kind} · {}", tr!("Switch folder…")), "locations".into(), Some(Page::Locations)));
                        if held.selected == held.current {
                            rows.insert(2, Row(tr!("Changes").into(), "changes".into(), Some(Page::Changes(0))));
                        }
                        Some(rows)
                    }
                    Page::Filter(folder) => rows::filters(&held.folder, folder),
                    Page::File(folder, name, start) => {
                        let back = Page::Browse(folder.clone());
                        let file = folder.relative.join(&name);
                        let content = held.folder.inspect(file.to_str()?)?;
                        Some(rows::preview(&name, content, start, back, |at| Page::File(folder.clone(), name.clone(), at)))
                    }
                    Page::Changes(offset) => {
                        let book = stores.tasks.read();
                        let people = stores.people.read();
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
                        if proof.partial || !proof.has_snapshot() || !current() { return None }
                        let result = |file, at| Page::Result(offset, id.clone(), key.clone(), file, at);
                        let lines = if let Some(file) = name {
                            if !proof.paths.contains(&file) { return None }
                            let content = path::Directory::project(&root)?.inspect(&file)?;
                            if !current() { return None }
                            rows::preview(&file, content, start, result(None, 0), |at| result(Some(file.clone()), at))
                        } else {
                            rows::results(&root, &proof.paths, offset, start, result)
                        };
                        let fresh = stores.tasks.read();
                        let now = fresh.get(&id)?;
                        (belongs(now, &held) && identity(now)? == key && now.tree == WorktreeId::of(&root)
                            && Proof::read(now)?.paths == proof.paths && caller_matches(now, &stores.people.read(), &held.tie)
                            && stores.people.still(now).is_ok()).then_some(lines)
                    }
                    Page::Retry | Page::Project | Page::Locations | Page::Select(_) => None,
                }
            }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if loading.upgrade().is_none() || !this.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "assistant-files-menu") {
                    return;
                }
                if this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane) {
                    return this.close_tab_menu(window, cx);
                }
                if this.files_for_assistant(pane, Some(scope.selected), cx).as_ref() != Some(&scope) {
                    return this.files_recover(pane, window, cx);
                }
                let rows = ready.unwrap_or_else(rows::unavailable);
                this.files_menu_rows(pane, Some(scope), rows, window, cx);
            });
        }).detach();
    }

    fn files_menu_rows(&mut self, pane: PaneId, scope: Option<Scope>, rows: Vec<Row>, window: &mut Window, cx: &mut Context<Self>)
        -> gpui_kit::WeakEntity<gpui_kit::component::menu::PopupMenu>
    {
        let (theme, owner) = (self.theme, cx.entity().downgrade());
        let assistant = scope.as_ref().map(|held| held.tie.assistant.clone()).or_else(|| self.files_settings_owner(pane, cx));
        let menu = controls::build_menu(window, cx, None, move |mut menu, _, _| {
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
                menu = menu.item(item.on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        if this.tabs.get(this.active).is_none_or(|tab| tab.focused != pane) { return }
                        match &action {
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
                                let Some(scope) = scope.clone().filter(|held| this.files_for_assistant(pane, Some(held.selected), cx).as_ref() == Some(held)) else {
                                    return this.files_recover(pane, window, cx);
                                };
                                match &action {
                                    Page::Locations => {
                                        let people = this.assistants.store.read();
                                        let Some(one) = people.get(&scope.tie.assistant).filter(|_| people.revision() == scope.revision) else {
                                            return this.files_recover(pane, window, cx);
                                        };
                                        let rows = rows::locations(one.allowed.iter().map(|grant| {
                                            if crate::assistants::store::is_home(&grant.root) {
                                                return (crate::assistants::store::owner_of_home(&grant.root).as_ref() == Some(&one.id))
                                                    .then(|| tr!("Personal files").to_owned());
                                            }
                                            path::allowed(Path::new(&grant.root)).then(|| crate::graphemes::middle(&grant.root, 52))
                                        }));
                                        this.files_menu_rows(pane, Some(scope), rows, window, cx);
                                    }
                                    Page::Select(index) => {
                                        let Some(next) = this.files_for_assistant(pane, Some(*index), cx)
                                            .filter(|next| next.tie == scope.tie && next.thread == scope.thread && next.revision == scope.revision) else {
                                            let rows = rows::missing_location(*index);
                                            this.files_menu_rows(pane, Some(scope), rows, window, cx);
                                            return;
                                        };
                                        this.files_load(pane, next, Page::Browse(Folder::default()), window, cx);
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
