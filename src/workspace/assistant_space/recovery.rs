//! A missing pane can be restored. An ended conversation cannot pass its approval to another Thread.
use super::*;
use crate::assistant_tasks::record::{Caller, Operation};
use crate::assistants::{id::ProjectId, snapshot::Snapshot};

pub(in crate::workspace) fn source_is_current(people: &Snapshot, owner: &AssistantId, project: &ProjectId, caller: &Caller) -> bool {
    let Some((person, binding)) = people.sole_holder_of(&caller.thread) else { return false };
    &person.id == owner && &binding.project == project && binding.part == Part::Talks
        && caller.binding.as_ref() == Some(&binding.id) && binding.who.agent == caller.agent
        && binding.who.host == caller.host && caller.host.is_empty()
}

/// A missing or ambiguous holder can also mean revoked access or a read failure.
/// Only an exact, retired local binding is evidence for the decline menu.
pub(super) fn ended_source(people: &Snapshot, owner: &AssistantId, project: &ProjectId, caller: &Caller) -> bool {
    let Some(id) = caller.binding.as_ref() else { return false };
    people.get(owner).is_some_and(|one| one.bindings.iter().any(|binding| {
        &binding.id == id && binding.part == Part::Talks && &binding.project == project && !binding.is_active()
            && binding.conversation.as_deref() == Some(caller.thread.as_str())
            && binding.who.agent == caller.agent && binding.who.host == caller.host
            && crate::assistants::reopen::eligible(people, owner, binding)
    }))
}

#[path = "reissue.rs"]
mod reissue;

impl Workspace {
    fn can_reissue(&self, pane: PaneId, task: &Operation, cx: &gpui_kit::App) -> bool {
        if !reissue::eligible(task) || !self.delegate_may_read(&task.id)
            || self.assistant_task_destination(task, true, cx) != Some(pane)
        {
            return false;
        }
        if self.delegate.stores.tasks.read().all().iter().any(|other| reissue::needs_review(task, &other.press)) {
            return false;
        }
        task.child.is_some() && self.helper_absent(task, cx)
    }

    // Resolve the old receipt before offer_with can reject an ended operation.
    // Only a new request can enter the preview flow, even after a lost reply.
    pub(in crate::workspace) fn reissue_review(&self, pane: PaneId, owner: &AssistantId, caller: &Caller,
        press: &str, cx: &gpui_kit::App) -> Result<bool, String> {
        let book = self.delegate.stores.tasks.read();
        if let Some(old) = book.by_press(press) {
            if !reissue::same_source((&old.owner, &old.caller), (owner, caller)) {
                return Err(tr!("This request key is unavailable").to_string());
            }
            // The same pending card can still be read using its original key.
            // Its preview and approval are checked again by the grant store.
            if matches!(old.phase, crate::assistant_tasks::phase::Phase::Proposed | crate::assistant_tasks::phase::Phase::Waiting)
                && old.start.is_none()
            {
                return Ok(true);
            }
            if self.can_reissue(pane, old, cx) {
                return Err(tr!("This request ended. Open it in Tasks in the original Thread and copy a new request key for review.").to_string());
            }
            if old.is_active() || old.phase == crate::assistant_tasks::phase::Phase::Interrupted
                || matches!(old.outcome, Some(crate::assistant_tasks::phase::Outcome::Failed
                    | crate::assistant_tasks::phase::Outcome::Stopped | crate::assistant_tasks::phase::Outcome::Dropped))
            {
                return Err(tr!("Check the existing task in the original Thread before requesting more work.").to_string());
            }
        }
        // Ordinary handoffs need no history scan. Scoped tool requests
        // arrive as a digest and are compared against recorded identities.
        if !reissue::candidate(press) {
            return Ok(false);
        }
        for old in book.all() {
            if reissue::needs_review(old, press) {
                if !reissue::same_source((&old.owner, &old.caller), (owner, caller)) || !self.can_reissue(pane, old, cx) {
                    return Err(tr!("Reopen the task to check its current state and access").to_string());
                }
                return Ok(true);
            }
        }
        if press.starts_with("reissue-") {
            return Err(tr!("This request key is unavailable").to_string());
        }
        Ok(false)
    }

    fn reissue_menu(&mut self, pane: PaneId, task: &Operation, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let at = window.mouse_position();
        let seen = task.clone();
        let popup = controls::build_menu(window, cx, Some(360.0), move |menu, _, _| {
            let seen = seen.clone();
            let source = seen.clone();
            let source_here = here.clone();
            menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Open original Thread"), Default::default(), true, theme),
                    || "task-reissue-source".to_string())
            }).on_click(move |_, window, cx| {
                source_here.update(cx, |this, cx| {
                    this.close_tab_menu(window, cx);
                    if this.assistant_task_destination(&source, true, cx) == Some(pane) {
                        this.visit_task_source(&source, window, cx);
                    } else {
                        this.space_says(tr!("Reopen the task to check its current state and access").to_string(), cx);
                    }
                }).ok();
            })).item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Copy a new request key for review"), Default::default(), true, theme),
                    || "task-copy-new-press".to_string())
            }).on_click(move |_, window, cx| {
                here.update(cx, |this, cx| {
                    this.close_tab_menu(window, cx);
                    if this.can_reissue(pane, &seen, cx) {
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(reissue::fresh_press(&seen)));
                        this.space_leave(pane, cx);
                        this.space_says(tr!("Ask for a new handoff in this Thread using the copied key as press. Review the new card before starting.").to_string(), cx);
                    } else {
                        this.space_says(tr!("Reopen the task to check its current state and access").to_string(), cx);
                    }
                }).ok();
            }))
        });
        self.show_tab_menu("assistant-task-review", None, at, popup, window, cx);
    }

    // Recovery records an observation. It never calls the starter or sends a cancel.
    pub(super) fn task_review(&mut self, pane: PaneId, task: &Operation, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use crate::assistant_tasks::recover::Decision;
        if self.can_reissue(pane, task, cx) {
            self.reissue_menu(pane, task, window, cx);
            return true;
        }
        let rows = if Decision::Review.available(task) {
            vec![
                (Decision::Review, "task-review-start", tr!("I verified it never started. Review again")),
                (Decision::Abandon, "task-drop-start", tr!("Stop tracking without cancelling work")),
            ]
        } else if Decision::Stopped.available(task) {
            let mut replies = vec![(Decision::Observe, "task-observe", tr!("It is still running. Keep watching"))];
            if self.helper_quiet(task, cx) {
                replies.push((Decision::Stopped, "task-confirm-stop", tr!("I verified that it stopped")));
            }
            replies
        } else if Decision::Missing.available(task) && self.helper_absent(task, cx) {
            vec![(Decision::Missing, "task-confirm-missing", tr!("I verified that the worker is gone"))]
        } else {
            return false;
        };
        if !self.delegate_may_read(&task.id)
            || task.start.as_ref().is_some_and(|mark| self.delegate_knows_start(&task.id, &mark.key))
        {
            return false;
        }
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let at = window.mouse_position();
        let task = task.clone();
        let popup = controls::build_menu(window, cx, Some(360.0), move |menu, _, _| {
            let mut menu = menu;
            for (decision, name, label) in rows {
                let label = label.to_string();
                let here = here.clone();
                let seen = task.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label.clone(), Default::default(), true, theme), move || name.to_string())
                }).on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let people = this.assistants.store.read();
                        let tie = this.tie_of_pane(pane, &people, cx);
                        let valid = this.machine.is_none() && this.delegate_parent_of(&seen.caller, cx) == Some(pane)
                            && source_is_current(&people, &seen.owner, &seen.project, &seen.caller)
                            && this.delegate_may_read(&seen.id)
                            && seen.start.as_ref().is_none_or(|mark| !this.delegate_knows_start(&seen.id, &mark.key))
                            && (decision != Decision::Missing || this.helper_absent(&seen, cx))
                            && (decision != Decision::Stopped || this.helper_quiet(&seen, cx));
                        if let Some(tie) = tie.filter(|tie| valid && tie.binding == seen.caller.binding)
                            && this.delegate.stores.tasks.change(|book, now| {
                                book.confirm_recovery(&seen, &tie.assistant, &tie.project, decision, now)
                            }).is_ok()
                        {
                            this.delegate.forget();
                            if decision == Decision::Review {
                                this.space_leave(pane, cx);
                            }
                            if decision == Decision::Missing && this.delegate_restore_later(pane, cx) {
                                this.delegate_watch(window, cx);
                            }
                            if decision == Decision::Observe {
                                let tasks = this.delegate.stores.tasks.read();
                                if this.delegate_relink(&tasks, &seen.caller.thread, pane, cx) {
                                    this.delegate_watch(window, cx);
                                }
                            }
                            cx.notify();
                        } else {
                            this.space_says(tr!("Reopen the task to check its current state and access").to_string(), cx);
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-task-review", None, at, popup, window, cx);
        true
    }

    fn helper_quiet(&self, task: &Operation, cx: &gpui_kit::App) -> bool {
        let Some(session) = self.task_worker_session(task) else { return false };
        let holder = self.assistant_holder(session, &task.executor.agent, cx);
        let unique = self.single_local_session(session, matches!(holder, Ok(Some(_))), cx);
        super::task_route::worker_settled(session, holder, unique, |id| {
            self.assistant_task_destination(task, false, cx) == Some(id)
                && self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).chat().is_some_and(|log| {
                    log.working.is_none() && log.asked().is_none() && (log.ready || log.over)
                }))
        })
    }

    fn helper_absent(&self, task: &Operation, cx: &gpui_kit::App) -> bool {
        // A provider mismatch, a pending tie or a detached window can hide
        // live work from the local task lookup. Check again on confirmation.
        let Some(session) = self.task_worker_session(task) else { return false };
        super::task_route::may_reconnect(session, self.assistant_holder(session, &task.executor.agent, cx),
            self.single_local_session(session, false, cx))
    }

    pub(super) fn recover_proposal(&mut self, pane: PaneId, tie: &super::super::assistants::Of, task: &Operation, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.assistants.store.read();
        let Some(id) = task.caller.binding.as_ref() else { return };
        if source_is_current(&people, &task.owner, &task.project, &task.caller) {
            return self.space_open_conversation(pane, tie, id.as_str(), window, cx);
        }
        if !ended_source(&people, &task.owner, &task.project, &task.caller) {
            return self.space_says(tr!("The Thread that wrote it is not open here").to_string(), cx);
        }
        let origin = tie.binding.clone();
        let key = task.id.clone();
        let caller = task.caller.clone();
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let at = window.mouse_position();
        let popup = controls::build_menu(window, cx, Some(360.0), move |menu, _, _| {
            let here = here.clone();
            let origin = origin.clone();
            let key = key.clone();
            let caller = caller.clone();
            menu.item(controls::menu_item(move |_, _| {
                controls::menu_line(tr!("The original Thread ended"), Default::default(), false, theme)
            }).disabled(true)).separator()
                .item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(tr!("Don't hand over"), Default::default(), true, theme), || "assistant-ended-decline".to_string())
                }).on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let people = this.assistants.store.read();
                        let tasks = this.delegate.stores.tasks.read();
                        let current = this.machine.is_none().then(|| this.tie_of_pane(pane, &people, cx)).flatten();
                        if let (Some(now), Some(task)) = (current, tasks.get(&key))
                            && now.binding == origin && task.owner == now.assistant && task.project == now.project
                            && task.caller == caller && Stand::of(task) == Stand::NeedsYou(Need::Yes) && task.start.is_none()
                            && ended_source(&people, &task.owner, &task.project, &caller) {
                            this.delegate_decline(&key.to_string(), cx);
                        } else {
                            this.space_says(tr!("The Thread that wrote it is not open here").to_string(), cx);
                        }
                    }).ok();
                }))
        });
        self.show_tab_menu("assistant-ended", None, at, popup, window, cx);
    }
}

/// A sidebar visit has no pane until the user actually chooses a Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
enum HomeLink {
    Start,
    Resume(String),
    Repair,
    Memory,
    History,
    Task(String),
    Settings,
}

type HomeRow = (String, &'static str, Option<HomeLink>);

/// The same project projection as a live pane, with explicit destinations.
/// An empty list of conversations is never a request to create one.
fn project_rows(space: &page::Space, main: Option<(String, HomeLink)>) -> Vec<HomeRow> {
    let mut rows = Vec::new();
    let mut work = space.tasks.iter().filter(|task| task.stand.asks_you()).peekable();
    if work.peek().is_some() {
        rows.push((tr!("Needs you").to_owned(), "pending", None));
    }
    for item in work {
        rows.push((item.title.clone(), "task", Some(HomeLink::Task(item.key.clone()))));
    }
    if let Some(note) = space.notes.iter().find(|note| note.waits) {
        rows.push((format!("{} · {}", tr!("Suggested"), note.words), "decision", Some(HomeLink::Memory)));
    }
    if let Some((label, link)) = main {
        let label = match &link {
            HomeLink::Resume(id) => space.chats.iter().find(|chat| &chat.binding == id)
                .map(|chat| format!("{} · {}", label, chat.title)).unwrap_or(label),
            _ => label,
        };
        let alternate = match &link {
            HomeLink::Resume(id) => space.chats.iter().find(|chat| !chat.retired && !chat.binding.is_empty() && &chat.binding != id),
            _ => None,
        };
        rows.push((label, "main", Some(link)));
        if let Some(chat) = alternate {
            rows.push((format!("{} · {}", tr!("Thread"), chat.title), "other", Some(HomeLink::Resume(chat.binding.clone()))));
        }
    }
    if let Some(item) = space.tasks.iter().filter(|item| item.stand == Stand::Done).max_by_key(|item| item.at) {
        rows.push((format!("{} · {}", tr!("Latest completed task"), item.title), "result", Some(HomeLink::Task(item.key.clone()))));
    }
    for item in space.tasks.iter().filter(|item| matches!(item.stand, Stand::Working | Stand::Blocked | Stand::Failed)).take(2) {
        rows.push((format!("{} · {}", item.stand.words(), item.title), "progress", Some(HomeLink::Task(item.key.clone()))));
    }
    if space.tasks.is_empty() {
        rows.push((page::empty_words(page::Tab::Tasks).to_owned(), "empty", None));
    }
    for note in space.pinned().take(2) {
        rows.push((note.words.clone(), "pinned", Some(HomeLink::Memory)));
    }
    rows.push((tr!("Memory").to_string(), "memory", Some(HomeLink::Memory)));
    rows.push((tr!("History").to_string(), "history", Some(HomeLink::History)));
    rows
}

impl Workspace {
    pub(in crate::workspace) fn project_home(&mut self, one: &Assistant, project: &ProjectId, at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window, cx: &mut Context<Self>) {
        use super::super::assistants::{Act, Of};
        let act = self.assistant_act_in(one.id.as_str(), Some(project), cx);
        if matches!(act, Act::Front(_)) {
            self.assistant_do(act, window, cx);
            return;
        }
        let Some(place) = one.allowed.iter().find(|place| &place.project == project) else { return };
        let title = format!("{} · {}", one.name, self.assistant_folder_choice(one, &place.root));
        let mut rows: Vec<HomeRow> = vec![(title, "title", None)];
        let main = match &act {
            Act::Begin { .. } => Some((tr!("New Thread").to_owned(), HomeLink::Start)),
            Act::Resume { binding, .. } => Some((tr!("Open Thread").to_owned(), HomeLink::Resume(binding.as_str().to_owned()))),
            Act::Repair { words, next, .. } => {
                let action = super::super::assistants::next_words(*next);
                Some((format!("{action} · {words}"), HomeLink::Repair))
            }
            Act::Refuse(words) => Some((words.clone(), HomeLink::Settings)),
            _ => None,
        };
        // A stored grant can outlive its folder. Never show cached work until
        // the folder still resolves to this exact Project on this Computer.
        if self.machine.is_none() && one.host.is_empty() && one.is_active()
            && one.check_use("", std::path::Path::new(&place.root)).is_ok_and(|clear| &clear.project == project)
        {
            let tie = Of {
                assistant: one.id.clone(), project: project.clone(), host: String::new(),
                agent: one.seat_for(Part::Talks).agent.clone(), account: String::new(), binding: None,
            };
            let space = self.space_built(None, &tie, one, cx);
            rows.extend(project_rows(&space, main));
        } else {
            rows.push((tr!("The assistant may not be used in that folder now").to_string(), "denied", None));
        }
        rows.push((tr!("Settings").to_string(), "settings", Some(HomeLink::Settings)));
        let theme = self.theme;
        let here = cx.entity().downgrade();
        let id = one.id.clone();
        let grant = place.clone();
        let revision = one.revision;
        let popup = controls::build_menu(window, cx, Some(360.0), move |menu, _, _| {
            let mut menu = menu;
            for (index, (label, key, link)) in rows.into_iter().enumerate() {
                let here = here.clone();
                let id = id.clone();
                let grant = grant.clone();
                let active = link.is_some();
                let row = controls::menu_item(move |_, _| {
                    let line = controls::menu_line(label.clone(), Default::default(), active, theme);
                    probe::named(line, move || match key {
                        "task" | "progress" | "pinned" => format!("assistant-home-{key}-{index}"),
                        _ => format!("assistant-home-{key}"),
                    })
                });
                menu = match link {
                    None => menu.item(row.disabled(true)),
                    Some(link) => menu.item(row.on_click(move |_, window, cx| {
                        here.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            let snapshot = this.assistants.store.read();
                            let Some(current) = snapshot.get(&id).filter(|one| one.is_active() && this.machine.is_none()) else { return };
                            if matches!(&link, HomeLink::Settings) {
                                return this.open_assistant_sheet(Some(id.clone()), window, cx);
                            }
                            if current.revision != revision || !current.allowed.contains(&grant)
                                || !current.check_use("", std::path::Path::new(&grant.root)).is_ok_and(|clear| clear.project == grant.project) {
                                return this.space_says(tr!("The assistant may not be used in that folder now").to_string(), cx);
                            }
                            use super::super::assistant_notes::View as Notes;
                            match &link {
                                HomeLink::Memory => this.open_assistant_notes_in(id.clone(), Notes::Decisions, Some(&grant.project), window, cx),
                                HomeLink::History => this.open_assistant_notes_in(id.clone(), Notes::History, Some(&grant.project), window, cx),
                                HomeLink::Task(key) => this.home_task(&id, &grant.project, key, window, cx),
                                HomeLink::Resume(binding) => this.open_bound_thread(&id, &grant.project, binding, window, cx),
                                HomeLink::Start | HomeLink::Repair => {
                                    let next = this.assistant_act_in(id.as_str(), Some(&grant.project), cx);
                                    if matches!((&link, &next), (HomeLink::Start, Act::Begin { .. }) | (HomeLink::Repair, Act::Repair { .. })) {
                                        this.assistant_do(next, window, cx);
                                    } else {
                                        this.project_home(current, &grant.project, at, window, cx);
                                    }
                                }
                                HomeLink::Settings => {}
                            }
                        }).ok();
                    })),
                };
            }
            menu
        });
        self.show_tab_menu("assistant-home", None, at, popup, window, cx);
    }

    fn home_task(&mut self, owner: &AssistantId, project: &ProjectId, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let task = OperationId::parse(key).and_then(|id| self.delegate.stores.tasks.read().get(&id).cloned());
        let Some(task) = task.filter(|task| &task.owner == owner && &task.project == project) else {
            return self.space_says(tr!("That task is not there any more").to_string(), cx);
        };
        let caller = self.assistant_task_destination(&task, true, cx);
        let helper = self.assistant_task_destination(&task, false, cx);
        if let Some(pane) = caller && let Some(tie) = self.space_tie(pane, cx)
            && &tie.assistant == owner && &tie.project == project {
            return self.space_open_task(pane, &tie, key, window, cx);
        }
        if let Some(helper) = helper
            && matches!(Stand::of(&task), Stand::Working | Stand::NeedsYou(Need::Answer))
            && self.delegate_may_read(&task.id) {
            return self.space_go_to(helper, window, cx);
        }
        if let Some(report) = self.home_report(&task) {
            self.say_here(format!("{} · {report}", tr!("Changes unverified")), false, cx);
        } else if let Some(binding) = &task.caller.binding && source_is_current(&self.assistants.store.read(), owner, project, &task.caller) {
            self.open_bound_thread(owner, project, binding.as_str(), window, cx);
        } else {
            self.space_says(tr!("The Thread that wrote it is not open here").to_string(), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::binding::Identity;
    use crate::testkit::assistants::{personal, place, store_at};

    #[test]
    fn reading_home_never_creates_a_start_action_and_revisiting_drops_the_previous_owner() {
        let blank = page::Space::default();
        let first = project_rows(&blank, None);
        assert!(first.iter().all(|row| !matches!(row.2, Some(HomeLink::Start | HomeLink::Resume(_)))));
        let mut returning = page::Space::default();
        returning.notes.push(page::Note {
            key: "shared".into(), words: "private".into(), waits: false, required: false, at: 1,
        });
        let saved = project_rows(&returning, Some((String::new(), HomeLink::Resume("saved".into()))));
        assert!(saved.iter().any(|row| matches!(&row.2, Some(HomeLink::Resume(id)) if id == "saved")));
        assert!(saved.iter().any(|row| row.0 == returning.notes[0].words && matches!(row.2, Some(HomeLink::Memory))));
        assert!(project_rows(&blank, None).iter().all(|row| row.0 != returning.notes[0].words));
    }

    #[test]
    fn closing_then_restoring_the_source_invalidates_a_pending_decline() {
        let path = place("home-decline");
        let store = store_at(&path);
        let owner = store.create(personal("Ada")).unwrap();
        let other = store.create(personal("Kit")).unwrap();
        let root = path.parent().unwrap().join("work");
        std::fs::create_dir_all(&root).unwrap();
        let project = store.allow_folder(&owner, store.read().get(&owner).unwrap().revision, &root).unwrap().project;
        let who = Identity { agent: "claude".into(), ..Identity::default() };
        let id = store.bind(&owner, Part::Talks, &project, &who).unwrap();
        store.attach_conversation(&owner, &id, "original").unwrap();
        let caller = Caller { host: String::new(), agent: who.agent, thread: "original".into(), binding: Some(id.clone()) };
        assert!(source_is_current(&store.read(), &owner, &project, &caller));
        store.close_binding(&owner, &id).unwrap();
        let closed = store.read();
        assert!(ended_source(&closed, &owner, &project, &caller));
        assert!(!ended_source(&closed, &other, &project, &caller));
        let binding = closed.get(&owner).unwrap().bindings.iter().find(|row| row.id == id).unwrap();
        crate::assistants::reopen::visit(&store, closed.revision(), &owner, binding).unwrap();
        assert!(!ended_source(&store.read(), &owner, &project, &caller));
        assert!(source_is_current(&store.read(), &owner, &project, &caller));
    }
}
