//! Keep keyboard focus in the lens while the worker looks through saved content.
use super::super::*;
use super::{Flight, content::{Hit, Page, Request, Sources, Target}};
use crate::assistant_rooms::record::Room;
use crate::assistant_space::messages::saved;
use crate::assistants::{binding::Binding, snapshot::Snapshot};
use std::cell::RefCell;
use std::sync::{Arc, atomic::Ordering};

type Owner = gpui_kit::WeakEntity<Workspace>;

pub(in crate::workspace::assistant_strip) fn listen(
    field: &Entity<Field>, rows: Rc<Vec<Destination>>, scope: Option<AssistantId>, owner: Owner, theme: Theme,
    window: &mut Window, cx: &mut Context<PopupMenu>,
) {
    let flight = Rc::new(RefCell::new(Flight::default()));
    let closing = flight.clone();
    cx.on_release(move |_, _| closing.borrow_mut().cancel()).detach();
    cx.subscribe_in(field, window, move |menu, field, _: &FieldEvent, window, cx| {
        let stop = flight.borrow_mut().start();
        let query = field.read(cx).text().to_string();
        let words: Vec<_> = query.split_whitespace().take(13).map(crate::fold::lower).collect();
        let search = (1..=12).contains(&words.len()) && words.iter().all(|word| word.len() <= 256)
            && crate::session_index::Words::parse(&query).is_some();
        menu.rebuild(window, cx, |menu, _, _| {
            let (menu, count) = assistant_results(menu.item(assistant_field(field, theme)), &rows, &query, &owner, theme);
            if search {
                menu.item(assistant_status(theme, tr!("Searching"), "assistant-search-busy"))
            } else { empty(menu, count, theme) }
        });
        let presses = if query.trim().is_empty() { 1 } else { 2 };
        window.defer(cx, move |window, cx| assistant_down(presses, window, cx));
        if !search { return }
        let scope = scope.clone();
        let (field, rows, owner) = (field.downgrade(), rows.clone(), owner.clone());
        cx.spawn_in(window, async move |menu, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(160)).await;
            if stop.load(Ordering::Acquire) { return }
            let Ok(Some(request)) = owner.update(cx, |ws, cx| ws.bot_request(scope.as_ref(), words, stop.clone(), cx)) else { return };
            let sources = request.sources.clone();
            let page = cx.background_executor().spawn(async move { request.run_in(scope.as_ref()) }).await;
            if stop.load(Ordering::Acquire) { return }
            let _ = menu.update_in(cx, |menu, window, cx| {
                let Some(field) = field.upgrade() else { return };
                if stop.load(Ordering::Acquire) || field.read(cx).text() != query { return }
                let Some(workspace) = owner.upgrade() else { return };
                let ws = workspace.read(cx);
                if ws.sidebar.menu.as_ref().and_then(|m| m.field.as_ref()) != Some(&field) { return }
                let page = page.filter(|_| ws.bot_context(&sources, cx));
                let snapshot = ws.assistants_seen().snapshot;
                let labels = ws.bot_labels(&snapshot);
                let mut hits = Vec::new();
                let mut status = Some(tr!("Search bots again"));
                if let Some(Page { hits: found, partial }) = page {
                    status = if !sources.enabled { Some(tr!("Partial results · Thread search is off")) }
                        else if partial { Some(tr!("Some results may be missing")) } else { None };
                    for hit in found {
                        if let Target::Thread(place) = &hit.target && !ws.bot_place(place, &snapshot, cx) { continue }
                        let Some(label) = labels.get(&hit.project) else { continue };
                        hits.push((hit, label.clone()));
                    }
                }
                menu.rebuild(window, cx, |menu, _, _| {
                    let (mut menu, count) = assistant_results(menu.item(assistant_field(&field, theme)), &rows, &query, &owner, theme);
                    let total = count + hits.len();
                    for (n, (hit, label)) in hits.into_iter().enumerate() {
                        menu = menu.item(content_item(hit, label, n, sources.clone(), owner.clone(), theme));
                    }
                    if let Some(note) = status {
                        menu.item(assistant_status(theme, note, "assistant-search-partial"))
                    } else { empty(menu, total, theme) }
                });
                window.defer(cx, move |window, cx| {
                    if !stop.load(Ordering::Acquire) { assistant_down(2, window, cx) }
                });
            });
        }).detach();
    }).detach();
}

fn empty(menu: PopupMenu, count: usize, theme: Theme) -> PopupMenu {
    if count == 0 { menu.item(assistant_status(theme, tr!("No matches"), "assistant-search-nothing")) } else { menu }
}

fn content_item(hit: Hit, project: String, n: usize, sources: Sources, owner: Owner, theme: Theme) -> PopupMenuItem {
    let kind = match hit.target {
        Target::Thread(_) => tr!("Thread"), Target::Task(_) => tr!("Task"),
        Target::Room { .. } => tr!("Room"), Target::Memory { .. } => tr!("Memory"),
    };
    let context = format!("{kind} · {project} · {}", hit.name);
    let snippet = crate::graphemes::on_one_line(&hit.snippet).into_owned();
    controls::menu_item(move |_, _| {
        let item = div().w_full().min_w_0().flex().flex_col().py(px(controls::XS)).px(px(controls::SM))
            .child(div().truncate().text_size(px(13.0)).text_color(theme.text).child(snippet.clone()))
            .child(div().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(context.clone()));
        probe::named(item, move || format!("assistant-content-{n}"))
    }).on_click(move |_, window, cx| {
        owner.update(cx, |ws, cx| {
            ws.close_tab_menu(window, cx);
            ws.visit_bot_hit(sources.clone(), hit.clone(), window, cx);
        }).ok();
    })
}

impl Workspace {
    fn bot_room_project(&self, cx: &gpui_kit::App) -> ProjectId {
        let root = self.memory_key_of(self.current_directory(cx).as_deref())
            .unwrap_or_else(|| crate::config::data_dir().join("assistant_rooms"));
        ProjectId::of("", &root)
    }

    fn bot_context(&self, sources: &Sources, cx: &gpui_kit::App) -> bool {
        self.machine.is_none() && self.bot_room_project(cx) == sources.here
            && self.assistants_seen().snapshot.revision() == sources.revision
            && crate::session_index::limit_of(self.config.search_threads_mb()).is_some() == sources.enabled
    }

    fn bot_labels(&self, people: &Snapshot) -> HashMap<ProjectId, String> {
        let places = people.active().flat_map(|one| &one.allowed).collect::<Vec<_>>();
        let names = self.names_told_apart(places.iter().map(|p| std::path::Path::new(&p.root)));
        let mut labels = HashMap::new();
        labels.insert(Room::home_project().clone(), tr!("Personal").to_owned());
        for place in places {
            let root = std::path::Path::new(&place.root);
            let name = if crate::assistants::store::is_home(&place.root) { tr!("Its own folder").to_owned() }
                else { names.get(root).cloned().unwrap_or_else(|| self.config.project_label(root)) };
            labels.insert(place.project.clone(), name);
        }
        labels
    }

    fn bot_thread(&self, binding: &Binding, root: &str, cx: &gpui_kit::App) -> Option<saved::Thread> {
        let agent = &binding.who.agent;
        let session = binding.conversation.as_deref()?;
        let past = self.assistant_resume_row(agent, session).ok()?;
        if past.is_some_and(|p| p.archived || p.cwd != std::path::Path::new(root))
            || self.thread_marks(agent, session, past.map(|p| p.at)).1 { return None }
        let local = self.strip_holder(binding, session, root, cx).ok()?;
        if !super::can_edit(local, self.assistant_holder(session, agent, cx)) { return None }
        Some(saved::Thread {
            binding: binding.id.as_str().to_owned(), session: session.to_owned(),
            pane: local.map_or(PaneId::MAX, |(id, _)| id), file: past.and_then(|p| p.file.clone()),
        })
    }

    fn bot_place(&self, place: &saved::Place, people: &Snapshot, cx: &gpui_kit::App) -> bool {
        let scope = &place.key.scope;
        let Some(one) = people.get(&scope.assistant) else { return false };
        let Some(folder) = one.bound_folder(&scope.project) else { return false };
        scope.permits(people, place.thread()) && one.bindings.iter().find(|b| b.id.as_str() == place.thread().binding)
            .and_then(|b| self.bot_thread(b, &folder.root, cx)).as_ref() == Some(place.thread())
    }

    fn bot_request(&self, scope: Option<&AssistantId>, words: Vec<String>, stop: Arc<std::sync::atomic::AtomicBool>, cx: &gpui_kit::App) -> Option<Request> {
        if self.machine.is_some() { return None }
        let people = self.assistants_seen().snapshot;
        let enabled = crate::session_index::limit_of(self.config.search_threads_mb()).is_some();
        let sources = Sources {
            people: self.assistants.store.clone(), tasks: self.delegate.stores.tasks.clone(), memory: self.assistants.notes.memory.clone(),
            data: crate::config::data_dir(), here: self.bot_room_project(cx), revision: people.revision(), enabled,
        };
        let mut keys = Vec::new();
        let mut left = 64;
        let mut limited = false;
        if enabled {
            'bots: for one in people.active().filter(|one| one.host.is_empty() && super::in_scope(scope, &one.id)) {
                for folder in &one.allowed {
                    let mut group: Vec<saved::Key> = Vec::new();
                    for binding in one.bindings.iter().rev().filter(|b| b.project == folder.project && b.part == Part::Talks) {
                        let Some(thread) = self.bot_thread(binding, &folder.root, cx) else { continue };
                        let scope = saved::Scope {
                            assistant: one.id.clone(), project: folder.project.clone(), root: folder.root.clone().into(),
                            who: binding.who.clone(), revision: people.revision(), current: None,
                        };
                        if !scope.permits(&people, &thread) || one.answers_for(&folder.project, "", binding.made).is_err() { continue }
                        if let Some(key) = group.iter_mut().find(|key| key.scope == scope) {
                            key.threads.push(thread);
                        } else {
                            group.push(saved::Key { scope, threads: vec![thread], words: words.clone() });
                        }
                        left -= 1;
                        if left == 0 { limited = true; break }
                    }
                    keys.extend(group.into_iter().map(Arc::new));
                    if limited { break 'bots }
                }
            }
        }
        let index = if enabled && scope.is_none() { self.bot_task_index() } else { None };
        Some(Request { sources, keys, index, stop, words, limited })
    }

    fn visit_bot_hit(&mut self, sources: Sources, row: Hit, window: &mut Window, cx: &mut Context<Self>) {
        if !self.bot_context(&sources, cx) { return self.notice_error(tr!("Search bots again"), cx) }
        let at = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused));
        cx.spawn_in(window, async move |this, cx| {
            let check = sources.clone();
            let opened = cx.background_executor().spawn(async move {
                let people = check.snapshot()?;
                let mut message = None;
                let mut task = None;
                match &row.target {
                    Target::Thread(place) => {
                        let job = saved::Job { key: place.key.clone(), store: check.people, stop: Default::default() };
                        message = Some(job.open(place)?);
                    }
                    Target::Task(hit) => task = Some(check.task(hit)?),
                    Target::Room { .. } if !check.room_current(&row, &people) => return None,
                    Target::Memory { .. } if !check.note_current(&row, &people) => return None,
                    _ => {}
                }
                Some((row, message, task))
            }).await;
            let _ = this.update_in(cx, |ws, window, cx| {
                if at != ws.tabs.get(ws.active).map(|tab| (tab.id, tab.focused)) { return }
                let Some((row, message, task)) = opened.filter(|_| ws.bot_context(&sources, cx)) else {
                    return ws.notice_error(tr!("Search bots again"), cx);
                };
                let Some(people) = sources.snapshot() else { return ws.notice_error(tr!("Search bots again"), cx) };
                match row.target {
                    Target::Thread(place) => {
                        let scope = &place.key.scope;
                        if !ws.bot_place(&place, &people, cx) || !scope.allowed(&people) || !place.unchanged() {
                            return ws.notice_error(tr!("Search bots again"), cx);
                        }
                        let Some(hit) = message else { return };
                        let Ok(holder) = ws.assistant_holder(&hit.id, &scope.who.agent, cx) else { return };
                        let mut line = None;
                        if holder.is_none() {
                            let Some(entry) = ws.assistant_entry(&scope.who.agent) else { return ws.notice_error(tr!("Search bots again"), cx) };
                            if entry.own {
                                line = entry.resume_line(&hit.id);
                                if line.is_none() { return ws.notice_error(tr!("Search bots again"), cx) }
                            }
                        }
                        ws.open_found_message(&hit, false, line, Some(place.exact()), false, false, window, cx);
                        if let Some(pane) = holder { ws.space_leave(pane, cx) }
                    }
                    Target::Task(hit) => {
                        let Some(task) = task else { return };
                        if hit.part == crate::task_find::hit::Part::Answer
                            && let Some(parent) = ws.assistant_task_destination(&task, true, cx) {
                            ws.task_jump(parent, window, cx);
                            ws.delegate_saved_result(parent, task, cx);
                        } else if matches!(hit.source, crate::task_find::hit::Source::Nowhere) {
                            ws.visit_branch_task(&task, window, cx);
                        } else { ws.open_found_task(&hit, false, false, window, cx) }
                    }
                    Target::Room { id, turn, entry, revision } => {
                        // Only this invocation may consume the location. A failed
                        // open must never redirect a future sidebar click.
                        ws.goto.room_turn = Some(crate::workspace::goto::RoomTurn {
                            id: id.clone(), project: row.project, revision, turn, entry,
                        });
                        ws.open_room(Some(id), window, cx);
                    }
                    Target::Memory { id, revision } => {
                        if let Some(owner) = row.owner { ws.open_history_decision(&owner, &row.project, &id, revision, window, cx) }
                    }
                }
            });
        }).detach();
    }
}
