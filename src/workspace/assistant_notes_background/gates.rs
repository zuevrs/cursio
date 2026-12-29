//! Keep the wire selector out of the task field. A manual sample never advances a scheduled watch.
#![cfg(feature = "gui")]

use super::*;
use crate::assistant_triggers::{event::Source, gate::{DAILY_LIMIT, GateState}, gate_probes::{Observation, Watch}, record::Trigger};
use crate::field::{Field, FieldEvent};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind { Pr, Branch, File, Url, Patrol }

impl Kind {
    fn spec(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Pr => ("pr", "pr-checks", tr!("PR checks"), tr!("PR number in this Project")),
            Self::Branch => ("branch", "branch-head", tr!("Branch head"), tr!("Local branch name")),
            Self::File => ("file", "file-hash", tr!("File hash"), tr!("Path relative to this Project")),
            Self::Url => ("url", "url", tr!("URL"), tr!("Public HTTPS URL")),
            Self::Patrol => ("patrol", "patrol", tr!("Read-only patrol"), tr!("Read-only command")),
        }
    }

    fn encode(self, target: &str, task: &str) -> Result<String, ()> {
        Watch::encode(self.spec().1, target, task)
    }
}

const KINDS: [Kind; 5] = [Kind::Pr, Kind::Branch, Kind::File, Kind::Url, Kind::Patrol];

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

pub(super) fn summary(rule: &Trigger, now: i64) -> Option<String> {
    let (Some((kind, target)), _) = split(&rule.brief).ok()? else { return None };
    let mut title = format!("{} · {}", kind.spec().2, target);
    if let Some(last) = Observation::load(rule) {
        let time = precise_time(&crate::zone::Zone::local(), last.at);
        let state = if last.digest.is_none() { tr!("Probe failed") } else if last.changed { tr!("Changed") } else { tr!("Unchanged") };
        let short = last.digest.as_deref().map(|value| crate::graphemes::head(value, 16)).unwrap_or("—");
        title = format!("{title} · {time} · {state} · {short}");
    }
    if kind == Kind::Patrol { return Some(format!("{title} · {}", tr!("Read-only patrol · New items only"))) }
    let zone = crate::assistant_triggers::make::zone_of(rule.tz.as_deref()).ok()?;
    let state = GateState::load(&Watch::file(rule)).ok()?;
    let left = state.remaining(zone.local_of(now).div_euclid(86400));
    let value = state.baseline();
    let baseline = match value.as_deref() {
        Some(_) if kind == Kind::Pr => tr!("Baseline recorded"),
        Some(value) => crate::graphemes::head(value, 16),
        None => "—",
    };
    let status = tr_f!("Watch Gate · Baseline {value} · {left} of {total} wakes left today", value = baseline, left = left, total = DAILY_LIMIT);
    Some(format!("{title} · {status}"))
}

pub(super) struct Draft {
    owner: Whose,
    kind: Kind,
    target: Entity<Field>,
    _typing: gpui_kit::Subscription,
    busy: bool,
    last: Option<(i64, Option<String>, &'static str)>,
}

impl Draft {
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
        // Scheduled patrols hash their history, whereas a manual probe samples the current items.
        if gate.kind == Kind::Patrol { return }
        if let Some(last) = Observation::load(rule) {
            let state = if last.digest.is_none() { tr!("Probe failed") } else if last.changed { tr!("Changed") } else { tr!("Unchanged") };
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
                    let status = match (&old, &sample) {
                        (_, None) => tr!("Probe failed"),
                        (None, _) => tr!("Baseline recorded"),
                        (Some(a), Some(b)) if a == b => tr!("Unchanged"),
                        _ => tr!("Changed"),
                    };
                    g.last = Some((now, sample.or(old), status));
                }
                cx.notify();
            });
        }).detach();
    }

    pub(super) fn gate_editor(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let draft = self.gate(card);
        let mut row = div().flex().flex_wrap().gap(px(design::XS));
        for kind in KINDS.into_iter().map(Some).chain([None]) {
            let (key, _, label, _) = kind.map(Kind::spec).unwrap_or(("off", "", tr!("Off"), ""));
            let selected = draft.map(|d| d.kind) == kind;
            row = row.child(self.notes_button(format!("assistant-watch-{key}"), label,
                if selected { widgets::Kind::Secondary } else { widgets::Kind::Quiet }, cx, move |this, window, cx| {
                    if !selected { this.choose_gate(kind.map(|k| (k, if k == Kind::Patrol { "git status" } else { "" })), window, cx); }
                }));
        }
        let mut block = div().flex().flex_col().gap(px(design::XS)).child(Self::notes_line(tr!("Watch Gate").into(), self.theme.text_dim)).child(row);
        if let Some(g) = draft {
            block = block.child(Self::notes_line(g.kind.spec().3.into(), self.theme.text_dim))
                .child(self.notes_well(&g.target, "assistant-watch-target", window, cx));
            let mut status = div().flex().items_center().flex_wrap().gap(px(design::XS));
            if g.busy {
                status = status.child(Self::notes_line(tr!("Checking…").into(), self.theme.text_dim));
            } else if g.watch(cx).is_some() {
                status = status.child(self.notes_button("assistant-watch-probe".into(), tr!("Probe now"), widgets::Kind::Secondary, cx,
                    |this, _, cx| this.probe_gate(cx)));
            } else {
                status = status.child(Self::notes_line(tr!("Check the watch target").into(), self.theme.warn));
            }
            if let Some((at, digest, state)) = &g.last {
                let time = precise_time(&crate::zone::Zone::local(), *at);
                let short = digest.as_deref().map(|s| crate::graphemes::head(s, 16)).unwrap_or("—");
                status = status.child(Self::notes_line(format!("{time} · {state} · {short}"), self.theme.text));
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
