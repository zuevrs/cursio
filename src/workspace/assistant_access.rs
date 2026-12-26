//! Project handoffs. Opening this menu neither refreshes policy nor starts a task.
use super::*;
use super::assistants::Of;
use crate::assistant_grants::{
    book::Book,
    record::{By, Grant, Rule, State, Why},
    refusal::Refused,
    rule,
    scope::{Action, Actions, Class, Material},
};
use crate::assistant_tasks::file::Found;
use crate::assistants::snapshot::Snapshot;
use std::rc::Rc;

mod policy;

#[derive(Clone, PartialEq)]
enum Target {
    Standing(Rule),
    Once(Grant),
}

impl Target {
    fn revoke(&self, book: &mut Book, revision: u64, now: u64) -> Result<(), Refused> {
        match self {
            Self::Standing(r) if r.is_active() && policy::current(r, book.rule(&r.id), revision, book.revision(), now, r.until) => {
                book.revoke_rule(&r.id, now)
            }
            Self::Once(g) if g.state == State::Given && policy::current(g, book.grant(&g.id), revision, book.revision(), now, g.until) => {
                book.revoke(&g.id, Why::Person, now)
            }
            _ => Err(Refused::Changed("permission")),
        }
    }
}

#[derive(Clone)]
enum Press {
    Refresh,
    Open(String),
    Review(Target),
    Confirm(Target),
}

struct Row(String, String, Option<Press>);

fn scope(class: &Class, actions: Actions, material: Material, title: impl FnOnce(&str) -> Option<String>) -> [String; 3] {
    let source = match class {
        Class::Asked => tr!("On request").to_string(),
        Class::Automation { automation } => title(automation)
            .map(|name| format!("{} · {}", tr!("Automation"), name))
            .unwrap_or_else(|| tr_f!("Automation {id}", id = automation).to_string()),
    };
    let rights = if actions.list().contains(&Action::EditInWorktree) {
        tr!("Edit in a separate Worktree")
    } else {
        tr!("Read only")
    };
    let content = match material {
        Material::Words => tr!("Brief"),
        Material::Excerpts => tr!("Brief and excerpts"),
        Material::Files => tr!("Brief, excerpts and files"),
        Material::Decisions => tr!("Brief, excerpts, files and decisions"),
    };
    [source, rights.to_string(), content.to_string()]
}

fn context_rows(people: &Snapshot, tie: &Of) -> Option<Vec<Row>> {
    let one = people.get(&tie.assistant).filter(|one| one.is_active())?;
    let place = one.allowed.iter().find(|place| place.project == tie.project)?;
    let folder_name = |root: &str| std::path::Path::new(root).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut rows = vec![
        Row(tr!("Who can ask").into(), "who".into(), None),
        Row(tr!("You can ask in this assistant’s Threads.").into(), "caller".into(), None),
        Row(tr!("Configured Automations can also request tasks.").into(), "scheduled".into(), None),
        Row(tr!("These rules cover handoffs on this Computer.").into(), "local".into(), None),
        Row(tr!("A request needs your approval or a matching rule.").into(), "approval".into(), None),
        Row(tr!("Thread tools follow the agent’s own permissions.").into(), "boundary".into(), None),
        Row(if one.allowed.len() == 1 { one.name.clone() } else {
            tr_f!("{name} · {count} allowed Projects", name = one.name, count = one.allowed.len()).to_string()
        }, "owner".into(), None),
        Row(tr_f!("Current Project · {folder}", folder = folder_name(&place.root)).to_string(), "project".into(), None),
    ];
    for (i, other) in one.allowed.iter().filter(|other| other.project != tie.project).enumerate() {
        rows.push(Row(tr_f!("Also allowed · {folder}", folder = folder_name(&other.root)).to_string(), format!("other-{i}"), None));
    }
    Some(rows)
}

impl Workspace {
    pub(super) fn assistant_access(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.access_list(pane, None, window, cx);
    }

    fn access_list(&mut self, pane: PaneId, review: Option<Target>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else {
            return self.say_here_error(tr!("Open the assistant’s Thread again").to_string(), cx);
        };
        let stores = &self.delegate.stores;
        let people = stores.people.read();
        let Some(mut rows) = context_rows(&people, &tie) else {
            return self.say_here_error(tr!("Project access changed").to_string(), cx);
        };
        let book = stores.grants.read();
        let tasks = stores.tasks.read();
        let now = stores.grants.now();
        let revision = book.revision();
        let people_revision = people.revision();
        let task_revision = tasks.revision();
        // A permission belongs to an exact Automation. Resolve it only inside this assistant's Project.
        let title = |key: &str| {
            let id = policy::trigger(key)?;
            let rule = self.assistants.notes.wake.original(&id)?;
            if rule.assistant != tie.assistant || rule.project != tie.project || rule.id != id { return None }
            let name = crate::report::redact(&rule.name);
            (!name.trim().is_empty()).then_some(name)
        };
        let mut found = false;
        if !people.unread().is_empty() || !matches!(book.found(), Found::Read | Found::Nothing) || !book.unread().is_empty()
            || !matches!(tasks.found(), Found::Read | Found::Nothing) || !tasks.unread().is_empty() {
            rows.push(Row(tr!("Permission records incomplete. Refresh to retry.").into(), "error".into(), None));
        } else {
            rows.push(Row(tr!("Rules for this Project").into(), "rules".into(), None));
            let Some(one) = people.get(&tie.assistant).and_then(|a| a.allowed.iter().find(|p| p.project == tie.project)) else { return };
            let mut count = 0;
            for r in book.rules().iter().filter(|r| r.owner == tie.assistant && r.project == tie.project) {
                let Some(left) = policy::remaining(r.is_active(), r.used, r.uses, now, r.until) else { continue };
                let target = Target::Standing(r.clone());
                if review.as_ref().is_some_and(|seen| seen != &target) { continue }
                let status = if rule::health(&people, r).is_err() || r.folder.is_empty()
                    || r.folder != one.root || r.host != tie.host || r.account != tie.account {
                    tr!("Unavailable here").to_string()
                } else {
                    tr_f!("{left} uses left", left = left).to_string()
                };
                let agent = crate::vendors::by_key(&r.executor.agent).map(|id| id.spec().display_name).unwrap_or(&r.executor.agent);
                let label = if review.is_some() {
                    format!("{agent} · {status}")
                } else {
                    format!("{agent} · {status} · {}…", tr!("Review access"))
                };
                rows.push(Row(label, format!("rule-{count}"), Some(Press::Review(target))));
                for (i, text) in scope(&r.class, r.actions, r.material, title).into_iter().enumerate() {
                    rows.push(Row(text, format!("scope-{count}-{i}"), None));
                }
                if review.is_some() {
                    found = true;
                    if let Some(model) = r.executor.model.as_deref().filter(|model| !model.is_empty()) {
                        rows.push(Row(model.to_owned(), "executor".into(), None));
                    }
                    rows.push(Row(r.id.to_string(), "rule-id".into(), None));
                    rows.push(Row(tr_f!("Expires in {time}", time = crate::elapsed::span(r.until - now)).to_string(), "expires".into(), None));
                    rows.push(Row(tr!("Also withdraws unused approvals from this rule.").into(), "effect".into(), None));
                }
                count += 1;
            }
            if count == 0 && review.is_none() {
                rows.push(Row(tr!("No standing rules").into(), "empty".into(), None));
            }
            if review.is_none() {
                rows.push(Row(tr!("Tasks in this Project").into(), "tasks".into(), None));
            }
            let mut shown = 0;
            for g in book.grants().iter().filter(|g| g.owner == tie.assistant && g.project == tie.project && g.state.is_live()) {
                let Some(task) = tasks.get(&g.operation) else { continue };
                if task.owner != tie.assistant || task.project != tie.project || task.phase.is_ended() { continue }
                let target = Target::Once(g.clone());
                if review.as_ref().is_some_and(|seen| seen != &target) { continue }
                if book.live_of(&task.id) != Some(g) { continue }
                let covered = g.host == tie.host && g.account == tie.account
                    && g.covers(task, now).is_ok()
                    && rule::held_since(&people, &g.owner, &g.project, &g.standing, task.made).is_ok();
                let status = match g.state {
                    State::Offered if now < g.until => tr!("Review request"),
                    State::Given if covered && matches!(g.by, Some(By::Rule { .. })) => tr!("Approved by rule"),
                    State::Given if covered => tr!("Approved once"),
                    State::Given if now < g.until => tr!("Approval unavailable"),
                    State::Starting { .. } => tr!("Starting"),
                    State::Uncertain { .. } => tr!("Check start"),
                    State::Started { .. } if covered => tr!("Existing Thread only"),
                    State::Started { .. } => tr!("Thread access unavailable"),
                    _ => continue,
                };
                let label = format!("{} · {}", status, crate::report::redact(&task.title));
                rows.push(Row(label, format!("task-{shown}"), Some(Press::Open(task.id.to_string()))));
                rows.push(Row(g.executor.agent.clone(), format!("agent-{shown}"), None));
                for (i, text) in scope(&g.class, g.actions, g.material, title).into_iter().enumerate() {
                    rows.push(Row(text, format!("task-scope-{shown}-{i}"), None));
                }
                if g.state == State::Given && task.start.is_none() {
                    found = true;
                    rows.push(Row(tr!("Revoke this approval…").into(), format!("grant-{shown}"), Some(Press::Review(target))));
                }
                shown += 1;
            }
            if shown == 0 && review.is_none() {
                rows.push(Row(tr!("No pending or active handoffs").into(), "no-tasks".into(), None));
            }
        }
        if let Some(target) = review {
            if !found {
                return self.say_here_error(tr!("Permissions changed. Open Permissions again.").to_string(), cx);
            }
            // The detail view keeps the exact target and consequences next to the confirmation.
            rows.retain(|row| !matches!(row.1.as_str(), "rules" | "who" | "caller" | "scheduled" | "local" | "approval" | "boundary")
                && !row.1.starts_with("grant-") && !row.1.starts_with("other-"));
            for row in &mut rows {
                row.2 = None;
            }
            if let Target::Once(g) = &target {
                rows.push(Row(tr_f!("Revoke approval for task {id}?", id = g.operation), "selected".into(), None));
            }
            rows.push(Row(tr!("Running tasks will continue.").into(), "running".into(), None));
            rows.push(Row(tr!("Cancel").into(), "cancel".into(), Some(Press::Refresh)));
            rows.push(Row(tr!("Confirm revocation").into(), "confirm".into(), Some(Press::Confirm(target))));
        } else {
            rows.push(Row(tr!("Refresh permissions").into(), "refresh".into(), Some(Press::Refresh)));
        }
        let here = cx.entity().downgrade();
        let theme = self.theme;
        let at = window.mouse_position();
        let tie = Rc::new(tie);
        let popup = controls::build_menu(window, cx, Some(440.0), move |mut menu, _, _| {
            for Row(label, key, press) in rows {
                let enabled = press.is_some();
                let item = controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { destructive: key == "confirm", ..Default::default() };
                    let line = controls::menu_line(label.clone(), look, enabled, theme);
                    let name = format!("assistant-access-{key}");
                    probe::named(line, move || name.clone())
                });
                let Some(press) = press else {
                    menu = menu.item(item.disabled(true));
                    continue;
                };
                let here = here.clone();
                let tie = tie.clone();
                menu = menu.item(item.on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        if this.space_tie(pane, cx).as_ref() != Some(tie.as_ref())
                            || !this.tabs.get(this.active).is_some_and(|tab| tab.focused == pane) {
                            return this.say_here_error(tr!("Project access changed").to_string(), cx);
                        }
                        if !matches!(&press, Press::Refresh) {
                            let stores = &this.delegate.stores;
                            if stores.people.read().revision() != people_revision || stores.tasks.read().revision() != task_revision {
                                return this.say_here_error(tr!("Permissions changed. Open Permissions again.").to_string(), cx);
                            }
                        }
                        match &press {
                            Press::Refresh => this.assistant_access(pane, window, cx),
                            Press::Open(key) => this.space_open_task(pane, &tie, key, window, cx),
                            Press::Review(target) => {
                                if this.delegate.stores.grants.read().revision() != revision {
                                    return this.say_here_error(tr!("Permissions changed. Open Permissions again.").to_string(), cx);
                                }
                                this.access_list(pane, Some(target.clone()), window, cx);
                            }
                            Press::Confirm(target) => {
                                // Re-read the exact record under the same ledger lock as the write.
                                let result = this.delegate.stores.grants.change(|book, now| {
                                    if !book.unread().is_empty() {
                                        return Err(Refused::Changed("permissions"));
                                    }
                                    target.revoke(book, revision, now)
                                });
                                if result.is_err() {
                                    return this.say_here_error(tr!("Access is unchanged. Reopen Permissions and check the rule or task.").to_string(), cx);
                                }
                                this.access_withdraw_orphans();
                                this.say_plain_here(tr!("Permission revoked").to_string(), cx);
                                this.assistant_access(pane, window, cx);
                            }
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-access", None, at, popup, window, cx);
    }
}
