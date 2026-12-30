//! The sheet borrows the active Thread's permissions and tool report. A
//! profile or a launch configuration alone cannot vouch for a connection.
use super::*;
use crate::workspace::{assistant_rules, assistant_toolbox, assistants::Act, delegate};
use crate::assistant_grants::rule_offer::StandingRuleSummary;
use crate::assistants::id::ProjectId;
use crate::chat_ui::RulePresentation;

impl Workspace {
    pub(super) fn bot_computer(&self, sheet: &Sheet, owner: Option<&AssistantId>, cx: &mut Context<Self>) -> gpui_kit::Div {
        let host = match owner {
            Some(id) => sheet.base.get(id).map(|one| one.host.as_str()),
            None => self.machine.as_deref(),
        }.unwrap_or_default();
        let name = if host.is_empty() {
            crate::sidebar::this_mac().to_owned()
        } else {
            crate::report::redact(host).replace(char::is_control, " ")
        };
        let row = div().flex_none().w_full().flex().gap(px(design::SM)).items_center()
            .child(anatomy::label(&self.theme, tr!("Computer")))
            .child(anatomy::sub(self.theme.text_dim).flex_1().min_w_0().truncate().child(name));
        let Some(id) = owner.cloned() else { return row };
        let pause = !sheet.paused;
        let label = if pause { tr!("Pause bot") } else { tr!("Resume bot") };
        row.child(self.notes_button("assistant-sheet-pause".into(), label, widgets::Kind::Secondary, cx,
            move |this, window, cx| {
                this.commit_bot_edit(window, cx);
                let Some(sheet) = this.assistants.sheet.as_mut() else { return };
                let Which::Edit { id: current, seen } = &sheet.form else { return };
                if current != &id || sheet.refused.is_some() || !sheet.base.get(&id).is_some_and(|one| sheet.fields.matches_saved(one)) {
                    return;
                }
                let result = crate::assistant_availability::set_paused(id.as_str(), Some(*seen), pause);
                sheet.paused = crate::assistant_availability::paused(id.as_str());
                sheet.fault = result.err();
                if sheet.fault.is_none() {
                    this.delegate.forget();
                    this.mend_waiting_hand_offs();
                    if !pause { this.keep_triggers_stepped(window, cx); this.refresh_bot_look(id.clone(), cx); }
                    cx.refresh_windows();
                }
                cx.notify();
            }))
    }

    pub(super) fn access_rules(&self, owner: &AssistantId, project: &ProjectId) -> Option<Vec<StandingRuleSummary>> {
        delegate::rule_door(&self.delegate.stores, |door| assistant_rules::standing_rules(door, owner, project)).ok()
    }

    pub(super) fn bot_grant(&self, id: &AssistantId, project: &ProjectId, grant: &StandingRuleSummary,
        cx: &mut Context<Self>) -> gpui_kit::Div {
        let label = grant.authoring_scope();
        let key = format!("assistant-permission-revoke-{}", grant.id());
        let (owner, project, grant) = (id.clone(), project.clone(), grant.clone());
        let revoke = self.notes_button(key, tr!("Revoke"), widgets::Kind::Quiet, cx, move |this, _, cx| {
            let Some(source) = this.current_access(&owner, cx).filter(|s| s.project == project) else { return };
            let pane = source.pane;
            let ok = delegate::rule_door(&this.delegate.stores, |door| assistant_rules::revoke(door, &owner, &project, &grant)).is_ok();
            let rules = this.access_rules(&owner, &project);
            if let Some(sheet) = this.assistants.sheet.as_mut()
                && let Some(view) = sheet.access.as_mut().filter(|s| s.pane == pane) {
                view.rules = rules;
                sheet.fault = (!ok).then(|| tr!("The rule or its permissions changed. Review it again.").into());
            }
            this.delegate.forget();
            cx.notify();
        });
        div().flex_none().flex().items_center().gap(px(design::SM))
            .child(anatomy::sub(self.theme.text_dim).flex_1().min_w_0().child(label)).child(revoke)
    }

    pub(super) fn current_access(&self, id: &AssistantId, cx: &gpui_kit::App) -> Option<&tabs::AccessView> {
        let sheet = self.assistants.sheet.as_ref()?;
        let source = sheet.access.as_ref()?;
        let pane = self.tabs.get(self.active)?.focused;
        if source.pane != pane || self.panes.get(&pane)?.chat.as_ref()? != &source.chat { return None }
        let tie = self.space_tie(pane, cx)?;
        (tie.assistant == *id && tie.agent == sheet.fields.agent && tie.project == source.project
            && source.chat.read(cx).assistant_settings_visible(id.as_str())).then_some(source)
    }

    pub(super) fn bot_servers(&self, source: &tabs::AccessView, cx: &gpui_kit::App) -> Option<Vec<String>> {
        let log = self.panes.get(&source.pane)?.terminal.read(cx).chat()?;
        let live = log.ready && !log.over && !log.asleep && !log.waking && !log.agentless;
        assistant_toolbox::names::reported(live, !log.voices.is_empty(), log.carried_by_fork, log.brief_rows.max(log.history))
            .then(|| assistant_toolbox::names::inventory(&log.mounts.toolbox_entries()).0)
    }

    pub(super) fn open_access_thread(&mut self, owner: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        use crate::open_door::Said;
        let Some(sheet) = self.assistants.sheet.as_ref() else { return };
        if !matches!(&sheet.form, Which::Edit { id, .. } if id == owner) || sheet.tab != Tab::Access || sheet.connecting.is_some() { return }
        let project = sheet.project.clone();
        let act = self.assistant_act_in(owner.as_str(), project.as_ref(), cx);
        if let Act::Refuse(words) | Act::Repair { words, .. } = act {
            if let Some(sheet) = &mut self.assistants.sheet { sheet.fault = Some(words); }
            cx.notify();
            return;
        }
        let opened = match act {
            Act::Back => true,
            Act::Front(_) | Act::Begin { .. } | Act::Resume { .. } =>
                matches!(self.assistant_do(act, window, cx), Said::Opened | Said::Went),
            _ => false,
        };
        if self.assistants.sheet.is_none() { self.open_assistant_sheet(Some(owner.clone()), window, cx); }
        let Some(sheet) = self.assistants.sheet.as_mut() else { return };
        sheet.tab = Tab::Access;
        sheet.project = project;
        sheet.fault = None;
        window.focus(&sheet.focus, cx);
        if !opened {
            sheet.fault = Some(tr!("Open the assistant’s Thread and try again").into());
        } else if !self.attach_access(owner, cx) {
            // Startup can publish the ChatView after the pane. Stop waiting on
            // navigation or close, and never retry the launch itself.
            let id = owner.clone();
            let pending = cx.spawn_in(window, async move |this, cx| {
                for attempt in 1..=40 {
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    let done = this.update_in(cx, |this, _, cx| {
                        if !this.attach_access(&id, cx) && attempt < 40 { return false }
                        if let Some(sheet) = &mut this.assistants.sheet {
                            sheet.connecting = None;
                            if sheet.access.is_none() { sheet.fault = Some(tr!("Thread offline or starting").into()); }
                        }
                        cx.notify();
                        true
                    });
                    if done.unwrap_or(true) { break }
                }
            });
            if let Some(sheet) = self.assistants.sheet.as_mut() { sheet.connecting = Some(pending); }
        }
        cx.notify();
    }
}
