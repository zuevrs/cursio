//! Project handoffs. Opening this menu neither refreshes policy nor starts a task.
use super::*;
use crate::assistant_grants::{
    record::{By, Grant, RuleState, State, Why},
    refusal::Refused,
    rule,
    scope::{Action, Actions, Class, Material},
};
use crate::assistant_tasks::file::Found;
use crate::assistants::id::ProjectId;
use std::rc::Rc;

mod policy;
mod target;
#[cfg(test)]
mod tests;
use target::{Target, outstanding, remaining};

#[derive(Clone)]
enum Press {
    Toolbox,
    Refresh,
    Allow,
    Automations,
    Project(ProjectId),
    Open(Grant),
    Review(Target),
    Confirm(Target),
}

struct Row(String, String, Option<Press>);

fn reason_for(why: Why) -> String {
    match why {
        Why::Person => tr!("Approval withdrawn"),
        Why::Owner => tr!("Assistant settings changed"),
        Why::Scope => tr!("Allowed Projects changed"),
        Why::Project => tr!("Project access lost"),
        Why::Binding => tr!("Thread or account changed"),
        Why::Task => tr!("Task changed or removed"),
        Why::Rule => tr!("Rule ended or revoked"),
        Why::Replaced => tr!("Preview replaced"),
    }.to_string()
}

fn scope(class: &Class, actions: Actions, material: Material, title: impl FnOnce(&str) -> Option<String>) -> [String; 3] {
    let source = match class {
        Class::Asked => tr!("On request").to_string(),
        Class::Automation { automation } => title(automation)
            .map(|name| format!("{} · {}", tr!("Automation"), name))
            .unwrap_or_else(|| tr_f!("Automation {id}", id = crate::report::redact(automation)).to_string()),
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
            if here_project && self.panes.get(&pane).and_then(|held| held.chat.as_ref())
                .is_some_and(|chat| chat.read(cx).assistant_settings_visible(tie.assistant.as_str())) {
                rows.push(Row(tr!("This assistant · Slash commands and MCP permission requests").into(), "toolbox".into(), Some(Press::Toolbox)));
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
            let mut past_rules = Vec::new();
            let header = rows.len();
            let mut count = 0;
            for r in book.rules().iter().filter(|r| r.owner == tie.assistant && r.project == project) {
                let Some(left) = remaining(&book, r, now) else {
                    if review.is_none() {
                        // Reads do not sweep the ledger. Treat the deadline exactly like a persisted lapse.
                        let reason = match r.state {
                            RuleState::Revoked { .. } => tr!("Rule revoked").to_string(),
                            RuleState::Invalid { why, .. } => reason_for(why),
                            RuleState::Lapsed { .. } => tr!("Rule expired").to_string(),
                            RuleState::Active | RuleState::Spent { .. } if now >= r.until => tr!("Rule expired").to_string(),
                            RuleState::Spent { .. } => tr!("Rule used up").to_string(),
                            RuleState::Active => continue,
                        };
                        let [source, _, _] = scope(&r.class, r.actions, r.material, title);
                        past_rules.push(Row(format!("{reason} · {source} · {}", r.id), format!("past-rule-{}", past_rules.len()), None));
                    }
                    continue;
                };
                let target = Target::Standing(r.clone());
                if review.as_ref().is_some_and(|seen| seen != &target) { continue }
                let status = if rule::health(&people, r).is_err() || r.folder.is_empty()
                    || !here_project || r.folder != one.root || r.host != tie.host || r.account != tie.account {
                    tr!("Unavailable here").to_string()
                } else if left == 0 {
                    tr!("No uses left · approval pending").to_string()
                } else {
                    tr_n!(left, "{n} use left", "{n} uses left").to_string()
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
                    rows.push(Row(tr_f!("Uses spent: {used} of {total}", used = r.used, total = r.uses).to_string(), "usage".into(), None));
                    let affected = outstanding(&book, r, now);
                    rows.push(Row(tr_f!("Pending approvals to withdraw: {count}", count = affected).to_string(), "effect".into(), None));
                }
                count += 1;
            }
            if review.is_none() {
                rows.insert(header, Row(tr_f!("Rules for this Project · {count}", count = count).to_string(), "rules".into(), None));
                if count == 0 {
                    rows.push(Row(tr!("No standing rules").into(), "empty".into(), None));
                }
                rows.push(Row(tr!("Tasks in this Project").into(), "tasks".into(), None));
            }
            let mut shown = 0;
            let mut pending = 0usize;
            let mut active: Vec<_> = book.grants().iter()
                .filter(|g| g.owner == tie.assistant && g.project == project && g.state.is_live())
                .collect();
            active.sort_by_key(|g| (g.state != State::Offered || now >= g.until, g.made));
            for g in active {
                let record = tasks.get(&g.operation);
                if record.is_some_and(|t| t.owner != tie.assistant || t.project != project) { continue }
                let task = record.filter(|t| !t.phase.is_ended());
                // An unused approval can outlive its task record. Keep it withdrawable by id only.
                let withdraw = g.state == State::Given && now < g.until && record.is_none_or(|t| t.start.is_none());
                if task.is_none() && !withdraw { continue }
                let target = Target::Once(g.clone());
                if review.as_ref().is_some_and(|seen| seen != &target) { continue }
                if book.live_of(&g.operation) != Some(g) { continue }
                let (label, open, verified, held) = if let Some(task) = task {
                    let local = here_project && g.host == tie.host && g.account == tie.account
                        && !g.folder.is_empty() && g.folder == one.root && task.folder == one.root;
                    let held = rule::held_since(&people, &g.owner, &g.project, &g.standing, task.made);
                    let covered = local && held.is_ok() && g.covers(task, now).is_ok();
                    let unchanged = g.task == task.digest && (g.state != State::Offered
                        || g.shown.as_ref().is_some_and(|preview| preview.is_the_task(task).is_ok()
                            && preview.actions() == g.actions && preview.material() == g.material
                            && preview.digest() == g.preview.as_str() && preview.brief_digest() == g.brief.as_str())
                            && g.class == Class::of(&task.origin));
                    let status = match g.state {
                        State::Offered if now >= g.until => tr!("Request expired"),
                        State::Offered if !unchanged => tr!("Preview changed"),
                        State::Offered if !local || held.is_err() => tr!("Request unavailable"),
                        State::Offered => tr!("Review request"),
                        State::Given if covered && matches!(g.by, Some(By::Rule { .. })) => tr!("Approved by rule"),
                        State::Given if covered => tr!("Approved once"),
                        State::Given if now >= g.until => tr!("Approval expired"),
                        State::Given => tr!("Approval unavailable"),
                        State::Starting { .. } => tr!("Starting"),
                        State::Uncertain { .. } => tr!("Check start"),
                        State::Started { .. } if covered => tr!("Existing Thread only"),
                        State::Started { .. } => tr!("Thread access unavailable"),
                        _ => continue,
                    };
                    if review.is_none() && g.state == State::Offered && now < g.until {
                        pending += 1;
                    }
                    let name = if unchanged { crate::report::redact(&task.title) } else { task.id.to_string() };
                    let label = format!("{status} · {name}");
                    let open = here_project && unchanged && (!matches!(g.state, State::Offered | State::Given) || now < g.until);
                    (label, open, local && unchanged, held)
                } else {
                    (format!("{} · {}", tr!("Approval unavailable"), g.operation), false, false, Err(Why::Task))
                };
                rows.push(Row(label, format!("task-{shown}"), open.then(|| Press::Open(g.clone()))));
                let agent = crate::vendors::by_key(&g.executor.agent).map(|id| id.spec().display_name).unwrap_or(&g.executor.agent);
                let [source, rights, content] = scope(&g.class, g.actions, g.material, title);
                rows.push(Row(format!("{agent} · {source}"), format!("agent-{shown}"), None));
                rows.push(Row(format!("{rights} · {content}"), format!("task-scope-{shown}-1"), None));
                if let Some(task) = task.filter(|_| g.state == State::Offered) {
                    let bound = super::assistant_space::source_is_current(&people, &task.owner, &task.project, &task.caller);
                    let caller = if bound && verified { tr!("Linked local Thread") } else { tr!("Unverified source") };
                    rows.push(Row(format!("{} · {}", caller, g.operation), format!("caller-{shown}"), None));
                    if let Some(model) = g.executor.model.as_deref().filter(|m| !m.is_empty()) {
                        rows.push(Row(crate::report::redact(model), format!("model-{shown}"), None));
                    }
                }
                if matches!(g.state, State::Offered | State::Given) && now < g.until {
                    rows.push(Row(tr_f!("Expires in {time}", time = crate::elapsed::span(g.until - now)).to_string(), format!("until-{shown}"), None));
                }
                if let Err(why) = held {
                    rows.push(Row(reason_for(why), format!("reason-{shown}"), None));
                }
                if withdraw {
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
            if pending > 0 && let Some(group) = rows.iter_mut().find(|row| row.1 == "tasks") {
                group.0 = tr_f!("Pending requests · {count}", count = pending).to_string();
                let next = format!("task-{pending}");
                if shown > pending && let Some(at) = rows.iter().position(|row| row.1 == next) {
                    rows.insert(at, Row(tr!("Other handoffs").into(), "active".into(), None));
                }
            }
            if shown == 0 && review.is_none() {
                rows.push(Row(tr!("No pending or active handoffs").into(), "no-tasks".into(), None));
            }
            if review.is_none() {
                let mut ended: Vec<_> = book.grants().iter().filter(|g| {
                    g.owner == tie.assistant && g.project == project
                        && policy::historical(*g, book.of_operation(&g.operation), g.state.is_live())
                }).collect();
                ended.sort_by_key(|g| std::cmp::Reverse(g.changed));
                if !ended.is_empty() || !past_rules.is_empty() {
                    rows.push(Row(tr!("Past decisions").into(), "history".into(), None));
                }
                for (i, g) in ended.into_iter().enumerate() {
                    let reason = match g.state {
                        State::Declined { .. } => tr!("Request declined").to_string(),
                        State::Revoked { why, .. } => reason_for(why),
                        State::Lapsed { .. } => tr!("Approval expired").to_string(),
                        _ => continue,
                    };
                    let name = tasks.get(&g.operation)
                        .filter(|t| t.owner == tie.assistant && t.project == project && t.digest == g.task)
                        .map(|t| crate::report::redact(&t.title)).unwrap_or_else(|| g.operation.to_string());
                    rows.push(Row(format!("{reason} · {name}"), format!("decision-{i}"), None));
                }
                rows.extend(past_rules);
            }
        }
        // A request must be reachable before a long list of standing rules.
        if review.is_none()
            && let Some(start) = rows.iter().position(|row| row.1 == "rules")
            && let Some(tasks) = rows.iter().position(|row| row.1 == "tasks")
            && rows.iter().any(|row| matches!(&row.2, Some(Press::Open(_)))) {
            let end = rows.iter().position(|row| row.1 == "history").unwrap_or(rows.len());
            rows[start..end].rotate_left(tasks - start);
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
                if matches!(&g.by, Some(By::Rule { .. })) {
                    rows.push(Row(tr!("This leaves the rule unchanged.").into(), "rule-effect".into(), None));
                }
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
                                let stale_task = if let Press::Open(seen) = &press {
                                    let until = if matches!(seen.state, State::Offered | State::Given) { seen.until } else { u64::MAX };
                                    !policy::current(seen, grants.live_of(&seen.operation), revision, grants.revision(), stores.grants.now(), until)
                                        || !tasks.get(&seen.operation).is_some_and(|task| task.owner == tie.assistant && task.project == project
                                            && task.digest == seen.task && !task.phase.is_ended())
                                } else {
                                    false
                                };
                                if stale_task || people.revision() != people_revision || tasks.revision() != task_revision || grants.revision() != revision
                                    || people.found().forbids_writing().is_some() || !people.unread().is_empty()
                                    || !matches!(tasks.found(), Found::Read | Found::Nothing) || !tasks.unread().is_empty()
                                    || !matches!(grants.found(), Found::Read | Found::Nothing) || !grants.unread().is_empty() {
                                    this.say_here_error(tr!("Permissions changed. Refresh to retry.").to_string(), cx);
                                    return this.access_list(pane, at, project, None, window, cx);
                                }
                            }
                            match &press {
                                Press::Toolbox => this.assistant_toolbox(pane, window, cx),
                                Press::Refresh => this.access_list(pane, at, project, None, window, cx),
                                Press::Project(id) => this.access_list(pane, at, id.clone(), None, window, cx),
                                Press::Automations => this.open_assistant_notes_in(tie.assistant.clone(), super::assistant_notes::View::Background, Some(&project), window, cx),
                                Press::Allow => {
                                    if !this.add_access_project(tie.assistant.clone(), pane, owner_version, at, window, cx) {
                                        this.say_here_error(tr!("Project access changed").to_string(), cx);
                                        this.access_list(pane, at, project, None, window, cx);
                                    }
                                }
                                Press::Open(seen) => this.space_open_task(pane, &tie, &seen.operation.to_string(), window, cx),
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
