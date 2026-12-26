//! Project handoffs. Opening this menu neither refreshes policy nor starts a task.
use super::*;
use crate::assistant_grants::{
    book::Book,
    record::{By, Grant, Rule, State, Why},
    refusal::Refused,
    rule,
    scope::{Action, Actions, Class, Material},
};
use crate::assistant_tasks::file::Found;
use crate::assistants::id::ProjectId;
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
    Allow,
    Automations,
    Project(ProjectId),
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

pub(super) type Anchor = gpui_kit::Point<gpui_kit::Pixels>;

impl Workspace {
    pub(super) fn assistant_access(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else {
            return self.say_here_error(tr!("Open the assistant’s Thread again").to_string(), cx);
        };
        // Keep the full height clear even when the overview and confirmation have different row counts.
        let mut at = window.mouse_position();
        at.y = at.y.min((crate::scale::viewport(window).height - px(456.0)).max(px(8.0)));
        self.access_list(pane, at, tie.project, None, window, cx);
    }

    pub(super) fn access_back(&mut self, pane: PaneId, at: Anchor, project: ProjectId, window: &mut Window, cx: &mut Context<Self>) {
        self.access_list(pane, at, project, None, window, cx);
    }

    fn access_list(&mut self, pane: PaneId, at: Anchor, project: ProjectId, review: Option<Target>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else {
            return self.say_here_error(tr!("Open the assistant’s Thread again").to_string(), cx);
        };
        let stores = &self.delegate.stores;
        let people = stores.people.read();
        let Some(owner) = people.get(&tie.assistant).filter(|a| a.is_active() && a.allowed.iter().any(|p| p.project == tie.project)) else {
            return self.say_here_error(tr!("Project access changed").to_string(), cx);
        };
        let Some(one) = owner.allowed.iter().find(|p| p.project == project) else {
            return self.access_list(pane, at, tie.project, None, window, cx);
        };
        let here_project = project == tie.project;
        let mut rows = vec![
            Row(crate::report::redact(&owner.name), "owner".into(), None),
            Row(crate::report::redact(&self.config.project_label(std::path::Path::new(&one.root))), "project".into(), None),
            Row(crate::report::redact(&one.root), "root".into(), None),
        ];
        if review.is_none() {
            if !here_project {
                rows.insert(0, Row(tr!("Back").into(), "back".into(), Some(Press::Project(tie.project.clone()))));
            }
            rows.push(Row(tr!("Refresh permissions").into(), "refresh".into(), Some(Press::Refresh)));
            if owner.scope.project().is_none() && owner.host.is_empty() && self.machine.is_none()
                && people.unread().is_empty() && people.found().forbids_writing().is_none() {
                rows.push(Row(tr!("Allow another Project…").into(), "allow".into(), Some(Press::Allow)));
            }
            if self.machine.is_none() {
                rows.push(Row(tr!("Review Automation requests…").into(), "automations".into(), Some(Press::Automations)));
            }
            rows.push(Row(tr!("Each request needs approval or a matching rule.").into(), "approval".into(), None));
            rows.push(Row(tr!("Sharing a role gives no Project access.").into(), "boundary".into(), None));
        }
        let book = stores.grants.read();
        let tasks = stores.tasks.read();
        let now = stores.grants.now();
        let revision = book.revision();
        let owner_version = owner.revision;
        let people_revision = people.revision();
        let task_revision = tasks.revision();
        // A permission belongs to an exact Automation. Resolve it only inside this assistant's Project.
        let title = |key: &str| {
            let id = policy::trigger(key)?;
            let rule = self.assistants.notes.wake.original(&id)?;
            if !policy::same_origin((&tie.assistant, &project, &id), (&rule.assistant, &rule.project, &rule.id)) {
                return None;
            }
            let name = crate::report::redact(&rule.name);
            (!name.trim().is_empty()).then_some(name)
        };
        let mut found = false;
        if people.found().forbids_writing().is_some() || !people.unread().is_empty()
            || !matches!(book.found(), Found::Read | Found::Nothing) || !book.unread().is_empty()
            || !matches!(tasks.found(), Found::Read | Found::Nothing) || !tasks.unread().is_empty() {
            rows.push(Row(tr!("Permission records incomplete. Refresh to retry.").into(), "error".into(), None));
        } else {
            if review.is_none() {
                rows.push(Row(tr!("Rules for this Project").into(), "rules".into(), None));
            }

            let mut count = 0;
            for r in book.rules().iter().filter(|r| r.owner == tie.assistant && r.project == project) {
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
                let [source, rights, content] = scope(&r.class, r.actions, r.material, title);
                rows.push(Row(source, format!("scope-{count}-0"), None));
                rows.push(Row(format!("{rights} · {content}"), format!("scope-{count}-1"), None));
                if review.is_some() {
                    found = true;
                    if let Class::Automation { automation } = &r.class {
                        rows.push(Row(crate::report::redact(automation), "automation-id".into(), None));
                    }
                    if let Some(model) = r.executor.model.as_deref().filter(|model| !model.is_empty()) {
                        rows.push(Row(crate::report::redact(model), "executor".into(), None));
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
            let mut active: Vec<_> = book.grants().iter()
                .filter(|g| g.owner == tie.assistant && g.project == project && g.state.is_live())
                .collect();
            active.sort_by_key(|g| g.state != State::Offered);
            for g in active {
                let Some(task) = tasks.get(&g.operation) else { continue };
                if task.owner != tie.assistant || task.project != project || task.phase.is_ended() { continue }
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
                rows.push(Row(label, format!("task-{shown}"), here_project.then(|| Press::Open(task.id.to_string()))));
                let agent = crate::vendors::by_key(&g.executor.agent).map(|id| id.spec().display_name).unwrap_or(&g.executor.agent);
                let [source, rights, content] = scope(&g.class, g.actions, g.material, title);
                rows.push(Row(format!("{agent} · {source}"), format!("agent-{shown}"), None));
                rows.push(Row(format!("{rights} · {content}"), format!("task-scope-{shown}-1"), None));
                if g.state == State::Given && task.start.is_none() {
                    found = true;
                    if review.is_some() {
                        if let Class::Automation { automation } = &g.class {
                            rows.push(Row(crate::report::redact(automation), "automation-id".into(), None));
                        }
                        if let Some(By::Rule { rule }) = &g.by {
                            rows.push(Row(rule.to_string(), "rule-id".into(), None));
                        }
                        rows.push(Row(g.id.to_string(), "grant-id".into(), None));
                        if let Some(model) = g.executor.model.as_deref().filter(|model| !model.is_empty()) {
                            rows.push(Row(crate::report::redact(model), "executor".into(), None));
                        }
                    }
                    if review.is_none() {
                        rows.push(Row(tr!("Revoke this approval…").into(), format!("grant-{shown}"), Some(Press::Review(target))));
                    }
                }
                shown += 1;
            }
            if shown == 0 && review.is_none() {
                rows.push(Row(tr!("No pending or active handoffs").into(), "no-tasks".into(), None));
            }
        }
        // A request must be reachable before a long list of standing rules.
        if review.is_none()
            && let Some(start) = rows.iter().position(|row| row.1 == "rules")
            && let Some(tasks) = rows.iter().position(|row| row.1 == "tasks")
            && rows.iter().any(|row| matches!(&row.2, Some(Press::Open(_)))) {
            rows[start..].rotate_left(tasks - start);
        }
        if let Some(target) = review {
            if !found {
                self.say_here_error(tr!("Permissions changed. Refresh to retry.").to_string(), cx);
                return self.access_list(pane, at, project, None, window, cx);
            }
            // The detail view keeps the exact target and consequences next to the confirmation.
            for row in &mut rows {
                row.2 = None;
            }
            if let Target::Once(g) = &target {
                rows.push(Row(tr_f!("Revoke approval for task {id}?", id = g.operation), "selected".into(), None));
            }
            rows.push(Row(tr!("Running tasks will continue.").into(), "running".into(), None));
            rows.insert(0, Row(tr!("Back").into(), "cancel".into(), Some(Press::Refresh)));
            rows.push(Row(tr!("Confirm revocation").into(), "confirm".into(), Some(Press::Confirm(target))));
        } else if here_project && people.unread().is_empty() && people.found().forbids_writing().is_none() {
            for (i, other) in owner.allowed.iter().filter(|p| p.project != project).enumerate() {
                let folder = crate::report::redact(&self.config.project_label(std::path::Path::new(&other.root)));
                rows.push(Row(tr_f!("Also allowed · {folder}", folder = folder).to_string(), format!("other-{i}"), Some(Press::Project(other.project.clone()))));
                rows.push(Row(crate::report::redact(&other.root), format!("other-root-{i}"), None));
            }
        }
        let here = cx.entity().downgrade();
        let theme = self.theme;
        let tie = Rc::new(tie);
        let popup = controls::build_menu(window, cx, Some(440.0), move |mut menu, win, _| {
            let width = (f32::from(crate::scale::viewport(win).width) - 24.0).clamp(160.0, 420.0);
            menu = menu.min_w(px(width)).max_w(px(width));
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
                let project = project.clone();
                menu = menu.item(item.on_click(move |_, window, cx| {
                    here.update(cx, |this, cx| {
                        // Let the old popup finish its dismissal before restoring focus to the next page.
                        let press = press.clone();
                        let tie = tie.clone();
                        let project = project.clone();
                        this.close_tab_menu(window, cx);
                        cx.defer_in(window, move |this, window, cx| {
                            if this.space_tie(pane, cx).as_ref() != Some(tie.as_ref())
                                || !this.tabs.get(this.active).is_some_and(|tab| tab.focused == pane) {
                                return this.say_here_error(tr!("Project access changed").to_string(), cx);
                            }
                            if !matches!(&press, Press::Refresh | Press::Project(_)) {
                                let stores = &this.delegate.stores;
                                let people = stores.people.read();
                                let tasks = stores.tasks.read();
                                let grants = stores.grants.read();
                                if people.revision() != people_revision || tasks.revision() != task_revision || grants.revision() != revision
                                    || people.found().forbids_writing().is_some() || !people.unread().is_empty()
                                    || !matches!(tasks.found(), Found::Read | Found::Nothing) || !tasks.unread().is_empty()
                                    || !matches!(grants.found(), Found::Read | Found::Nothing) || !grants.unread().is_empty() {
                                    this.say_here_error(tr!("Permissions changed. Refresh to retry.").to_string(), cx);
                                    return this.access_list(pane, at, project, None, window, cx);
                                }
                            }
                            match &press {
                                Press::Refresh => this.access_list(pane, at, project, None, window, cx),
                                Press::Project(id) => this.access_list(pane, at, id.clone(), None, window, cx),
                                Press::Automations => this.open_assistant_notes_in(tie.assistant.clone(), super::assistant_notes::View::Background, Some(&project), window, cx),
                                Press::Allow => {
                                    if !this.add_access_project(tie.assistant.clone(), pane, owner_version, at, window, cx) {
                                        this.say_here_error(tr!("Project access changed").to_string(), cx);
                                        this.access_list(pane, at, project, None, window, cx);
                                    }
                                }
                                Press::Open(key) => this.space_open_task(pane, &tie, key, window, cx),
                                Press::Review(target) => {
                                    this.access_list(pane, at, project, Some(target.clone()), window, cx);
                                }
                                Press::Confirm(target) => {
                                    // Re-read the exact record under the same ledger lock as the write.
                                    let result = this.delegate.stores.grants.change(|book, now| {
                                        if !matches!(book.found(), Found::Read) || !book.unread().is_empty() {
                                            return Err(Refused::Changed("permissions"));
                                        }
                                        target.revoke(book, revision, now)
                                    });
                                    if result.is_err() {
                                        this.say_here_error(tr!("Access is unchanged. Check the rule or task.").to_string(), cx);
                                        return this.access_list(pane, at, project, None, window, cx);
                                    }
                                    this.access_withdraw_orphans();
                                    this.say_plain_here(tr!("Permission revoked").to_string(), cx);
                                    this.access_list(pane, at, project, None, window, cx);
                                }
                            }
                        });
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("assistant-access", None, at, popup, window, cx);
    }
}
