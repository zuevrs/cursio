//! Keep the wire selector out of the task field. A manual sample never advances a scheduled watch.
#![cfg(feature = "gui")]

use super::*;
use crate::assistant_triggers::{event::Source, gate::{DAILY_LIMIT, GateState}, gate_probes::{Observation, Watch}, record::Trigger};
use crate::field::{Field, FieldEvent};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind { Pr, Branch, File, Url, Patrol }

impl Kind {
    pub(super) fn spec(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Pr => ("pr", "pr-checks", tr!("PR"), tr!("PR number")),
            Self::Branch => ("branch", "branch-head", tr!("Branch"), tr!("Branch name")),
            Self::File => ("file", "file-hash", tr!("File"), tr!("Path in Project")),
            Self::Url => ("url", "url", tr!("URL"), tr!("https://…")),
            Self::Patrol => ("patrol", "patrol", tr!("Patrol"), tr!("Read-only command")),
        }
    }

    fn encode(self, target: &str, task: &str) -> Result<String, ()> {
        Watch::encode(self.spec().1, target, task)
    }
}

pub(super) const KINDS: [Kind; 5] = [Kind::Pr, Kind::Branch, Kind::File, Kind::Url, Kind::Patrol];

pub(super) fn split(brief: &str) -> Result<(Option<(Kind, &str)>, &str), ()> {
    let (watch, task) = Watch::split(brief)?;
    if watch.is_none() { return Ok((None, task)) }
    let (name, value) = brief.strip_prefix("[watch ").and_then(|v| v.split_once("] "))
        .and_then(|(selector, _)| selector.split_once(' ')).ok_or(())?;
    let kind = KINDS.into_iter().find(|k| k.spec().1 == name).ok_or(())?;
    Ok((Some((kind, value)), task))
}

pub(in crate::workspace) fn validate(schedule: &str, brief: &str) -> Result<(), ()> {
    if Watch::split(brief)?.0.is_none() { return Ok(()) }
    let Ok(Source::Time(spec)) = Source::parse(schedule) else { return Err(()) };
    if matches!(spec, crate::schedule::Spec::Once { .. }) { Err(()) } else { Ok(()) }
}

fn probe_time(at: i64) -> String {
    let local = crate::zone::Zone::local().civil(at);
    format!("{:02}:{:02}", local.hour, local.minute)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sample { Failed, Baseline, Changed, Unchanged }

impl Sample {
    fn observed(last: &Observation) -> Self {
        if last.digest.is_none() { Self::Failed } else if last.changed { Self::Changed } else { Self::Unchanged }
    }

    fn preview(old: Option<&str>, new: Option<&str>) -> Self {
        match (old, new) {
            (_, None) => Self::Failed,
            (None, _) => Self::Baseline,
            (Some(a), Some(b)) if a == b => Self::Unchanged,
            _ => Self::Changed,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Failed => tr!("Probe failed"),
            Self::Baseline => tr!("Baseline recorded"),
            Self::Changed => tr!("Changed"),
            Self::Unchanged => tr!("Unchanged"),
        }
    }
}

fn summary_lines(rule: &Trigger, now: i64) -> Option<(String, String)> {
    use crate::assistant_triggers::record::State;
    let (Some((kind, target)), _) = split(&rule.brief).ok()? else { return None };
    let title = if kind == Kind::Pr { tr_f!("PR #{number} checks", number = target) }
        else {
            let short = target.split_whitespace().take(5).collect::<Vec<_>>().join(" ");
            format!("{} · {}", kind.spec().2, widgets::tip_words(&short, 48))
        };
    let last = Observation::load(rule);
    let budget = (kind != Kind::Patrol).then(|| {
        let zone = crate::assistant_triggers::make::zone_of(rule.tz.as_deref()).ok()?;
        let state = GateState::load(&Watch::file(rule)).ok()?;
        Some(state.remaining(zone.local_of(now).div_euclid(crate::zone::DAY)))
    }).flatten();
    let state = match &rule.state {
        State::Disabled => tr!("Off"),
        State::Paused { .. } => tr!("Paused"),
        State::Done { .. } => tr!("Done"),
        State::Enabled { .. } if last.as_ref().is_some_and(|o| o.digest.is_none()) => tr!("Probe failed"),
        State::Enabled { .. } if budget == Some(0) => tr!("Limit reached"),
        State::Enabled { .. } if last.as_ref().is_some_and(|o| o.changed) => tr!("Changed"),
        State::Enabled { .. } => tr!("Watching"),
    };
    let mut detail = Vec::new();
    if let State::Paused { why, .. } = &rule.state {
        detail.push(pause_words(*why));
    } else if let Some(last) = &last {
        let observed = Sample::observed(last).label();
        if observed != state { detail.push(observed.to_owned()); }
    } else {
        detail.push(tr!("No probes yet").to_owned());
    }
    if let Some(last) = last {
        detail.push(probe_time(last.at));
        if last.queued > 0 { detail.push(tr_f!("{n} queued", n = last.queued)); }
        if let Some(until) = last.until.filter(|at| *at > now && *at <= 253_402_300_799) {
            detail.push(tr_f!("Usage limit resets at {time}", time = crate::zone::Zone::local().show(until)));
        }
    }
    if let Some(left) = budget && !matches!(rule.state, State::Paused { .. }) {
        detail.push(tr_f!("{left}/{total} wakes left", left = left, total = DAILY_LIMIT));
    }
    Some((format!("{title} · {state}"), detail.join(" · ")))
}

// The surrounding Automation list takes one text element.
pub(super) fn summary(rule: &Trigger, now: i64) -> Option<String> {
    let (title, status) = summary_lines(rule, now)?;
    Some(format!("{title}\n{status}"))
}

pub(super) struct Draft {
    owner: Whose,
    kind: Kind,
    target: Entity<Field>,
    _typing: gpui_kit::Subscription,
    busy: bool,
    last: Option<(i64, Option<String>, Sample)>,
}

impl Draft {
    pub(super) fn standard(&self, cx: &gpui_kit::App) -> bool {
        self.kind == Kind::Patrol && self.target.read(cx).text() == "git status"
    }

    pub(super) fn belongs(&self, id: &AssistantId) -> bool { self.owner.assistant == *id }

    fn watch(&self, cx: &gpui_kit::App) -> Option<Watch> {
        Watch::split(&self.kind.encode(self.target.read(cx).text(), "_").ok()?).ok()?.0
    }
}

impl Workspace {
    pub(super) fn gate(&self, card: &Card) -> Option<&Draft> {
        let owner = card.whose_lines()?;
        self.assistants.notes.unsent.gates.iter().find(|g| g.owner == owner)
    }

    pub(super) fn gate_brief(&self, card: &Card, cx: &gpui_kit::App) -> Result<String, ()> {
        let task = card.what.read(cx).text().trim();
        if task.is_empty() || task.starts_with("[watch ") { return Err(()) }
        match self.gate(card) {
            Some(g) => g.kind.encode(g.target.read(cx).text(), task),
            None => Ok(task.into()),
        }
    }

    pub(super) fn choose_gate(&mut self, choice: Option<(Kind, &str)>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let Some(owner) = card.whose_lines() else { return };
        card.fault = None;
        let drafts = &mut self.assistants.notes.unsent.gates;
        drafts.retain(|d| d.owner != owner);
        if let Some((kind, value)) = choice {
            self.assistants.notes.unsent.selected = None;
            let target = cx.new(|cx| Field::new(kind.spec().3, self.theme, 13.0, window, cx));
            target.update(cx, |line, cx| line.preset(value, window, cx));
            let typing = cx.subscribe(&target, |this, field, _: &FieldEvent, cx| {
                if let Some(gate) = this.assistants.notes.unsent.gates.iter_mut().find(|d| d.target == field) {
                    gate.last = None;
                }
                cx.notify();
            });
            let focus = target.read(cx).focus.clone();
            window.focus(&focus, cx);
            drafts.push(Draft { owner, kind, target, _typing: typing, busy: false, last: None });
        }
        cx.notify();
    }

    pub(super) fn restore_gate_status(&mut self, rule: &Trigger) {
        let Some(owner) = self.assistants.notes.card.as_ref().and_then(Card::whose_lines) else { return };
        let Some(gate) = self.assistants.notes.unsent.gates.iter_mut().find(|g| g.owner == owner) else { return };
        if let Some(last) = Observation::load(rule) {
            let state = Sample::observed(&last);
            gate.last = Some((last.at, last.digest, state));
        }
    }

    fn probe_gate(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(gate) = self.gate(card).filter(|g| !g.busy) else { return };
        let Some(watch) = gate.watch(cx) else { return };
        let owner = gate.owner.clone();
        let field = gate.target.clone();
        let Some(root) = card.base.get(&owner.assistant).and_then(|a| a.allowed.iter().find(|p| p.project == owner.project))
            .map(|p| std::path::PathBuf::from(&p.root)) else { return };
        let store = self.assistants.store.clone();
        for draft in &mut self.assistants.notes.unsent.gates {
            if draft.target == field { draft.busy = true }
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let query = watch.clone();
            let sample = cx.background_executor().spawn(async move {
                let clear = store.clear(&owner.assistant, "", &root).ok()?;
                if clear.project != owner.project { return None }
                query.preview_digest(&clear.root)
            }).await;
            let _ = this.update(cx, |this, cx| {
                let now = this.notes_now();
                let Some(g) = this.assistants.notes.unsent.gates.iter_mut().find(|g| g.target == field) else { return };
                g.busy = false;
                if g.watch(cx).as_ref() == Some(&watch) {
                    let old = g.last.take().and_then(|(_, digest, _)| digest);
                    let status = Sample::preview(old.as_deref(), sample.as_deref());
                    g.last = Some((now, sample.or(old), status));
                }
                cx.notify();
            });
        }).detach();
    }

    /// A draft is not itself a running watch. Offer Pause only when it is
    /// still identical to the enabled Automation selected in this Project.
    fn selected_watch<'a>(&self, card: &'a Card, cx: &gpui_kit::App) -> Option<&'a Trigger> {
        let rule = card.inspected_rule.as_ref()?;
        if card.expanded_wake.as_ref() != Some(&rule.id) || !rule.is_enabled() || rule.assistant != card.id
            || card.work_place().is_none_or(|(p, _)| p != &rule.project)
            || card.when.read(cx).text().trim() != rule.when || self.gate_brief(card, cx).ok()? != rule.brief
        {
            return None;
        }
        card.wakes.iter().any(|wake| wake.status.id == rule.id && wake.status.revision == rule.revision
            && acts_of(wake).contains(&Do::Pause)).then_some(rule)
    }

    pub(super) fn gate_editor(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let draft = self.gate(card);
        let theme = self.theme;
        let group = "assistant-watch-editor";
        let mut block = div().group(group).flex().flex_col().gap(px(design::XS));
        if let Some(g) = draft {
            block = block.child(self.notes_well(&g.target, "assistant-watch-target", window, cx));
            let mut status = div().flex().min_w_0().items_center().gap(px(design::XS));
            if g.busy {
                status = status.child(widgets::spinner(crate::controls::ICON_SMALL, theme.working(), "assistant-watch-checking"))
                    .child(Self::notes_line(tr!("Checking…").into(), theme.text_dim));
            } else if g.watch(cx).is_none() {
                status = status.child(Self::notes_line(tr!("Check the watch target").into(), theme.warn));
            } else {
                if let Some((at, digest, state)) = &g.last {
                    let (dot, ink) = match state {
                        Sample::Failed => (theme.danger, theme.warn),
                        Sample::Changed => (theme.waiting, theme.accent),
                        Sample::Baseline => (theme.done, theme.ok),
                        Sample::Unchanged => (theme.done, theme.text_dim),
                    };
                    let mut label = div().id("assistant-watch-status").flex().items_center().gap(px(design::XS))
                        .child(widgets::dot(dot, 6.0)).child(Self::notes_line(state.label().into(), ink))
                        .child(Self::notes_line(probe_time(*at), theme.text_faint));
                    if let Some(value) = digest && *state != Sample::Failed {
                        label = label.tooltip(widgets::tip_of(crate::graphemes::head(value, 16).to_owned(), None, theme));
                    }
                    status = status.child(label);
                } else {
                    status = status.child(widgets::dot(theme.text_faint, 6.0)).child(Self::notes_line(tr!("No probes yet").into(), theme.text_dim));
                }
                let probe = self.notes_button("assistant-watch-probe".into(), tr!("Probe now"), widgets::Kind::Quiet, cx,
                    |this, _, cx| this.probe_gate(cx));
                let mut ways = div().id("assistant-watch-actions").flex_none().flex().items_center().opacity(0.0)
                    .group_hover(group, |style| style.opacity(1.0)).in_focus(|style| style.opacity(1.0)).child(probe);
                if let Some(selected) = self.selected_watch(card, cx) {
                    if g.kind == Kind::Patrol && let Some(last) = Observation::load(selected).filter(|o| o.queued > 0) {
                        let rule = selected.clone();
                        let label = tr_f!("Dismiss {n} queued", n = last.queued);
                        ways = ways.child(self.notes_button("assistant-watch-dismiss".into(), label, widgets::Kind::Quiet, cx,
                            move |this, _, cx| {
                                let current = this.assistants.notes.card.as_ref().and_then(|card| this.selected_watch(card, cx));
                                let dismissed = current == Some(&rule) && this.assistants.notes.wake.clock()
                                    .is_some_and(|clock| clock.dismiss_patrol(&rule, &last.token, this.notes_now()).is_ok());
                                this.notes_reload();
                                if !dismissed && let Some(card) = this.assistants.notes.card.as_mut() {
                                    card.fault = Some(tr!("The rule or its permissions changed. Review it again.").to_string());
                                }
                                cx.notify();
                            }));
                    }
                    let rule = selected.clone();
                    ways = ways.child(self.notes_button("assistant-watch-pause".into(), Do::Pause.words(), widgets::Kind::Quiet, cx,
                        move |this, window, cx| {
                            this.notes_reload();
                            let current = this.assistants.notes.card.as_ref().and_then(|card| this.selected_watch(card, cx));
                            if current != Some(&rule) || this.assistants.notes.wake.original(&rule.id).as_ref() != Some(&rule) {
                                if let Some(card) = this.assistants.notes.card.as_mut() {
                                    card.fault = Some(tr!("The rule or its permissions changed. Review it again.").to_string());
                                }
                                cx.notify();
                                return;
                            }
                            this.notes_wake_do(rule.id.clone(), Do::Pause, window, cx);
                        }));
                }
                status = status.child(ways);
            }
            block = block.child(status);
        }
        block.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_probes_distinguish_failure_first_sample_and_change() {
        assert_eq!(Sample::preview(Some("a"), None), Sample::Failed);
        assert_eq!(Sample::preview(None, Some("a")), Sample::Baseline);
        assert_eq!(Sample::preview(Some("a"), Some("a")), Sample::Unchanged);
        assert_eq!(Sample::preview(Some("a"), Some("b")), Sample::Changed);
    }

    #[test]
    fn selector_round_trip_and_rejections() {
        for (kind, target) in [(Kind::Pr, "42"), (Kind::Branch, "release/1"), (Kind::File, "src/a b"),
            (Kind::Url, "https://example.com/status"), (Kind::Patrol, "git status")] {
            let brief = kind.encode(target, "inspect").unwrap();
            assert!(split(&brief).unwrap() == (Some((kind, target)), "inspect"));
            assert!(validate(WHEN_FOUR_HOURS, &brief).is_ok());
            assert!(validate(WHEN_FILES, &brief).is_err());
        }
        assert!(split("inspect").unwrap() == (None, "inspect"));
        for (kind, target) in [(Kind::File, "../outside"), (Kind::Branch, "-d"), (Kind::Pr, "0"),
            (Kind::Url, "https://localhost"), (Kind::Patrol, "git push"), (Kind::File, "file] other")] {
            assert!(kind.encode(target, "inspect").is_err());
        }
    }
}
