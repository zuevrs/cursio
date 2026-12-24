//! omp's approval mode as the one chip of the access (`access`): how freely omp acts, which a Thread of omp had no chip for.
//!
//! omp asks before a tool writes a file or runs a command by `tools.approvalMode` of its own config. Its docs word the four values as what each auto-approves: `always-ask` reads by itself and asks
//! before a write and a command, `always-ask-cached` asks so and also before it reads a file it has not been granted ("Ask and remember"), `write` reads and writes by itself and asks before a
//! command, `yolo` (what it does when nothing says otherwise) asks about nothing. The mode is NOT an option of the session that omp tells a window (a Thread of omp tells its model, how much it
//! thinks and its fast switch), so the access chip, which stands where an agent has a mode, was not there for omp, and the one door to the approval was the settings sheet (the Tools tab).
//! omp reads its config again when it changes, so a Thread that runs on omp's own protocol has a change at once: a card came before the very next write after `omp config set tools.approvalMode
//! always-ask` and none after the way back to `yolo` (the real check of `study_thread_parity_group_a_1205/x10_results.md`, part a).
//!
//! The window therefore reads the value the way the sheet reaches omp (`omp config get`, through the runner of the Thread: this computer under the account the Thread runs under, or the
//! computer's ssh) and hands the footer a mode that is the approval (`ChatView::setup`, only where the agent told no mode of its own): the rule of the bar, the chip, its menu, the overflow of a narrow
//! bar and the key that opens it are then the ones every agent has, and a pick goes to `omp config set` (`ChatView::change` hands the option over) and never to the session. The table of levels
//! says which value is which level (`access::TABLE`): `always-ask` is Supervised, `write` is Auto-accept edits, `yolo` is Full access, and `always-ask-cached`, which asks for more than Supervised does, is
//! no level but a row of its own under the levels, in omp's words, so that the chip says what is on and no row says a thing that is not so. Nothing is read, shown or written where the Thread has
//! no approval to give: a start line that sets the mode itself (`--approval-mode`, `--auto-approve`, `--yolo` and the plan flags `--plan-yolo` and `--plan-yolo-into` win over the config for that run
//! of omp, so a change of the config would not reach it),
//! a Thread of omp over `acp` (it tells a Mode of its own, Default and Plan, which keeps its list), a Thread whose omp does not answer, and every other agent.
//!
//! Reads run in the Thread's project. A write to the profile may be overridden there. In that case only the effective setting read back from omp
//! can establish what the Thread may do. Other projects may share that profile, so the key that steps a mode (`key_steps`) never walks this one.

use super::*;
use crate::chat::setting_notes::{Called, Noted, WHAT_APPROVAL};
use crate::chat_options::{ModeControl, ModeRow};
use crate::omp_config::{self, Error, Kind, Runner, Saved, Setting};

/// omp's id for the setting, as `omp config get` and `omp config set` have it.
pub(super) const ID: &str = crate::vendors::omp::APPROVAL_MODE_KEY;

/// The four values of the setting, from the most careful to the freest: omp's own words and the order of its docs.
pub(super) const VALUES: [&str; 4] = ["always-ask", "always-ask-cached", "write", "yolo"];

/// What omp's docs say `always-ask-cached` asks about, in one line under its title.
const REMEMBER_WORDS: &str = tr_const!("Ask before commands, edits and reading new files.");

/// The value that omp starts in when nothing says otherwise (its docs: `yolo` "asks about nothing"): the mode that is on at the start, which the chip of the model says nothing of.
const STARTS_IN: &str = "yolo";

/// The title of a value: the word of the level where the value is one (`access::TABLE`), omp's own heading for the one that is none.
pub(super) fn title_of(value: &str) -> &'static str {
    match value {
        "always-ask" => access::Level::Supervised.word(),
        "always-ask-cached" => tr!("Ask and remember"),
        "write" => access::Level::AutoEdits.word(),
        "yolo" => access::Level::Full.word(),
        _ => "",
    }
}

/// What a value allows, in one line under its title.
pub(super) fn note_of(value: &str) -> &'static str {
    match value {
        "always-ask" => access::Level::Supervised.allows(),
        "always-ask-cached" => tr!(REMEMBER_WORDS),
        "write" => access::Level::AutoEdits.allows(),
        "yolo" => access::Level::Full.allows(),
        _ => "",
    }
}

/// The mode that the footer is given in place of the agent's own, with `current` on. A value that is none of the four (a mode that a newer omp has) is the chip's words as omp said it,
/// and no row is lit: the four rows are still a way to any of them.
pub(super) fn control(current: &str) -> ModeControl {
    let rows = VALUES
        .iter()
        .map(|value| ModeRow { value: value.to_string(), title: title_of(value).to_string(), note: note_of(value).to_string(), current: *value == current })
        .collect();
    let said = if VALUES.contains(&current) { title_of(current).to_string() } else { current.to_string() };
    ModeControl { id: ID.to_string(), chip: said.clone(), bar: said, rows, name: tr!("Approval mode").to_string(), usual: current == STARTS_IN }
}

/// The setting as `omp_config::set` checks a value against it: a choice among the four.
fn setting() -> Setting {
    Setting {
        id: ID.to_string(),
        tab: "tools".to_string(),
        kind: Kind::Choice(VALUES.iter().map(|value| value.to_string()).collect()),
        value: None,
        redacted: false,
        description: String::new(),
    }
}

/// Whether the words that started the Thread's agent set the mode themselves: `--approval-mode`, the two flags that force it to `yolo`, and the plan flags that go on from the plan into a mode of
/// their own (`--plan-yolo`, `--plan-yolo-into`). omp's flag wins over its config for that run, so a change of the config would not reach the Thread and the chip would say what is not so. The card says
/// it (`vendors::omp::approval_pinned`), for the program that keeps the access of the Thread reads the same words.
pub(super) fn pinned_by(command: &str) -> bool {
    crate::vendors::omp::approval_pinned(command)
}

/// What omp's config says the mode is: its own `config get` (the way `omp_config::get` reads it), and where that is not in the form it has, the plain line that the same command prints without
/// `--json` when it is one of the four.
pub(super) fn read_value(runner: &dyn Runner) -> Result<String, Error> {
    match omp_config::get(runner, ID) {
        Ok(got) => got
            .value
            .as_ref()
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .ok_or_else(|| Error::Format("omp did not say a value for the approval mode".to_string())),
        Err(Error::Format(why)) => {
            let plain = runner.run(&["config".to_string(), "get".to_string(), ID.to_string()]).ok().filter(|out| out.status == 0);
            plain.map(|out| out.stdout.trim().trim_matches('"').to_string()).filter(|value| VALUES.contains(&value.as_str())).ok_or(Error::Format(why))
        }
        Err(other) => Err(other),
    }
}

/// A successful set reports the global value even if another layer wins. A missing or unreadable
/// effective value is not confirmation of the pick, either.
fn save_value(runner: &dyn Runner, value: &str) -> Result<Saved, Error> {
    let mut saved = omp_config::set(runner, &setting(), value)?;
    if saved.overridden_by.is_some() || saved.value.as_ref().and_then(|v| v.as_str()) != Some(value) {
        saved.value = read_value(runner).ok().map(serde_json::Value::String);
    }
    Ok(saved)
}

/// What the Thread keeps of the approval.
#[derive(Default)]
pub(super) struct State {
    /// An in-flight read or write is for this run's account. A change drops the pending pick and its old reply.
    account: Option<String>,
    /// What the chip says: the value of omp's config once it is known, and the pick that was made after it. The chip is there from the moment there is one.
    value: Option<String>,
    /// What omp's config is known to hold: the value that was last read, or last written. It is what a write that fails goes back to, and what the note of a change says it came from.
    held: Option<String>,
    /// The newest pick that is not written yet.
    pending: Option<String>,
    /// The one call that reads or writes, in the background: one at a time, so that two writes never race for the file.
    task: Option<gpui_kit::Task<()>>,
    /// The Thread was ready when it was last looked at: coming back to ready (a Thread that was away on omp's own screen may have been changed there) reads the value again.
    ready: bool,
    /// The last read did not come: it is not asked again until the Thread comes back to ready or the settings sheet is closed.
    failed: bool,
    /// The read that is under way was asked because the Thread came back to ready: what the chip says is of the time before it went away, and a read that does not come does not make it so again.
    returning: bool,
    /// The call began before this connection or a change in the sheet. Finish it before starting a fresh read.
    reread: bool,
}

impl ChatView {
    /// The mode that stands in the footer for omp's approval, where it is known (`calm_rows::Setup`).
    pub(super) fn approval_control(&self) -> Option<ModeControl> {
        self.memory.approval.value.as_deref().map(control)
    }

    /// The agent of this Thread is omp, started on the protocol that tells no mode of its own and with no flag that sets the approval: what there is an approval to give for.
    pub(super) fn approval_is_ours(&self, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat().filter(|log| !log.over) else { return false };
        if log.settings.iter().any(|setting| setting.category == "mode" || setting.id == "mode") {
            return false;
        }
        self.is_omp_thread(cx) && !terminal.chat_command().is_some_and(pinned_by)
    }

    /// A scheduled message needs the confirmed value of this account, never the optimistic chip.
    pub(super) fn confirmed_approval(&self, cx: &App) -> Option<&str> {
        let state = &self.memory.approval;
        let account = self.terminal.read(cx).chat()?.account_told();
        if !state.ready || state.failed || state.task.is_some() || state.pending.is_some() || state.account.as_deref() != account {
            return None;
        }
        state.held.as_deref().filter(|value| VALUES.contains(value))
    }

    /// Looks at the Thread after what the program told: reads the value when there is none yet (as soon as the Thread is known for omp's, so that it is there when the bar is) and again where the
    /// Thread came back to ready; and lets go of the value where the Thread is no longer one that has it.
    pub(super) fn approval_follows(&mut self, cx: &mut Context<Self>) {
        let log = self.terminal.read(cx).chat();
        let ready = log.is_some_and(|log| log.ready && !log.over);
        let account = log.and_then(|log| log.account_told());
        if account != self.memory.approval.account.as_deref() {
            self.memory.approval = State { account: account.map(str::to_owned), ..State::default() };
        }
        let came_up = ready && !self.memory.approval.ready;
        self.memory.approval.ready = ready;
        if !self.approval_is_ours(cx) {
            let state = &mut self.memory.approval;
            if state.value.take().is_some() {
                state.held = None;
                state.pending = None;
                cx.notify();
            }
            return;
        }
        if !ready {
            self.memory.approval.pending = None;
            return;
        }
        if !self.may_ask_omp_config() {
            return;
        }
        let state = &mut self.memory.approval;
        if came_up {
            state.failed = false;
            state.reread = state.task.is_some();
        }
        if state.task.is_none() && (came_up || (state.value.is_none() && !state.failed)) {
            state.returning = came_up;
            self.approval_read(cx);
        }
    }

    /// The settings sheet was closed: it may have changed the mode, so the value is read again.
    pub(super) fn approval_refresh(&mut self, cx: &mut Context<Self>) {
        if !self.memory.approval.ready || !self.approval_is_ours(cx) || !self.may_ask_omp_config() {
            return;
        }
        self.memory.approval.failed = false;
        if self.memory.approval.task.is_none() {
            self.approval_read(cx);
        } else {
            self.memory.approval.reread = true;
        }
    }

    /// The result belongs to the old connection. In particular a write in that connection was not
    /// the person's consent to send a waiting message in this one.
    fn approval_outdated(&mut self, cx: &mut Context<Self>) -> bool {
        self.memory.approval.task = None;
        if !self.memory.approval.ready || !self.approval_is_ours(cx) {
            return true;
        }
        let state = &mut self.memory.approval;
        if !std::mem::take(&mut state.reread) {
            return false;
        }
        state.returning = true;
        self.approval_read(cx);
        true
    }

    fn approval_read(&mut self, cx: &mut Context<Self>) {
        let (runner, ..) = self.omp_runner(cx);
        self.memory.approval.task = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { read_value(runner.as_ref()) }).await;
            this.update(cx, |this, cx| this.approval_read_done(read, cx)).ok();
        }));
    }

    fn approval_read_done(&mut self, read: Result<String, Error>, cx: &mut Context<Self>) {
        if self.approval_outdated(cx) {
            return;
        }
        let state = &mut self.memory.approval;
        let returning = std::mem::take(&mut state.returning);
        // What the program is told of it: the value that was read. Where a Thread that came back could not read it, that none was: it is held for want of a word and is not given the one it had before it went away.
        let told = match &read {
            Ok(value) => Some(Some(value.clone())),
            Err(_) if returning => Some(None),
            Err(_) => None,
        };
        match read {
            Ok(value) => {
                // A pick that is waiting to be written is what the chip says, whatever the file held when it was read.
                if state.pending.is_none() {
                    state.value = Some(value.clone());
                }
                state.held = Some(value);
                state.failed = false;
            }
            // What was known stays where a read after it did not come, unless the Thread had been away: omp's own screen or another Thread may have changed the mode meanwhile, and the chip does not say
            // an access that nothing says is still the one in force. A pick that waits to be written stays, for it is the person's word. With nothing known there is no chip, as it was before.
            Err(_) => {
                state.failed = true;
                if returning && state.pending.is_none() {
                    state.value = None;
                    state.held = None;
                }
            }
        }
        self.approval_next(cx);
        if let Some(told) = told {
            self.approval_tell(told.as_deref(), false, cx);
        }
        cx.notify();
    }

    /// Tells the program what omp's config holds, or that it could not be read. A Thread of omp on its own protocol tells no access of its own, so this is the access that the program keeps for the session and
    /// judges a reconnect by (`Input::Approval`): wider than it was, or no word of it, holds what waits until the person says so. `picked` is for the value that the person chose and omp's config took, which
    /// is their word for the Thread. It is told quietly: where the link is down nothing is said, and the read that comes when the Thread is up again tells it once more.
    fn approval_tell(&self, value: Option<&str>, picked: bool, cx: &App) {
        let name = value.map(title_of).unwrap_or_default().to_string();
        self.tell_quietly(&crate::chat::Input::Approval { value: value.map(str::to_string), name, picked }, cx);
    }

    /// A value of `tools.approvalMode` was picked in a menu (`ChatView::change`): the chip says it now and omp's config is asked in the background, after the call that is under way where there is one. It
    /// says whether the pick was taken: a value that is none of omp's four, and a Thread that has no approval to change, are not.
    pub(super) fn approval_pick(&mut self, value: &str, cx: &mut Context<Self>) -> bool {
        if !self.memory.approval.ready || !VALUES.contains(&value) || self.memory.approval.value.is_none() || !self.approval_is_ours(cx) {
            return false;
        }
        let state = &mut self.memory.approval;
        if state.value.as_deref() == Some(value) {
            // The value that is on was pressed: omp's config holds it already and nothing is written, but what waits for the person's word on the access (`Input::Approval`) has it. Not while a call is under
            // way: the chip says what it said before the Thread went away, a read that was asked for the return has not answered, and the press is no word on what omp holds now. That read tells what it finds.
            if state.held.as_deref() == Some(value) && state.task.is_none() {
                self.approval_tell(Some(value), true, cx);
            }
            return true;
        }
        state.value = Some(value.to_string());
        state.pending = Some(value.to_string());
        self.approval_next(cx);
        cx.notify();
        true
    }

    /// Starts the write that is waiting, when no call is under way and the file does not hold the value already.
    fn approval_next(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.memory.approval;
        if state.task.is_some() {
            return;
        }
        let Some(value) = state.pending.take() else { return };
        if state.held.as_deref() == Some(value.as_str()) {
            return;
        }
        let before = state.held.clone();
        let (runner, ..) = self.omp_runner(cx);
        let sent = value.clone();
        self.memory.approval.task = Some(cx.spawn(async move |this, cx| {
            let saved = cx.background_executor().spawn(async move { save_value(runner.as_ref(), &sent) }).await;
            this.update(cx, |this, cx| this.approval_written(&value, before, saved, cx)).ok();
        }));
    }

    /// The write came back. Where it was taken the Thread says it as it says the change of any setting (`Approval mode set to Supervised.`, which a Thread in which nobody has written leaves out, as
    /// the chip says it there), and a line more where omp says a layer above its config decides the value; where it was not, the chip goes back to what the file holds and the Thread says why, unless a newer pick waits: that one stays on the chip and is written next.
    fn approval_written(&mut self, value: &str, before: Option<String>, saved: Result<Saved, Error>, cx: &mut Context<Self>) {
        if self.approval_outdated(cx) {
            return;
        }
        let state = &mut self.memory.approval;
        match saved {
            Ok(saved) if saved.value.as_ref().and_then(|v| v.as_str()) != Some(value) => {
                let effective = saved.value.as_ref().and_then(|v| v.as_str());
                state.held = effective.map(str::to_owned);
                state.value = state.pending.clone().or_else(|| state.held.clone());
                state.failed = effective.is_none();
                self.approval_tell(effective, false, cx);
                if let Some(layer) = saved.overridden_by {
                    self.quiet(&crate::chat_ui::omp_settings::Winner::named(&layer).words(), cx);
                } else {
                    self.quiet(tr!("The approval mode was not changed"), cx);
                }
            }
            Ok(saved) => {
                state.held = Some(value.to_string());
                // The person chose it and omp's config took it: their word for the Thread, told to the program that keeps the access.
                self.approval_tell(Some(value), true, cx);
                let called = Called { what: WHAT_APPROVAL, title: title_of(value).to_string() };
                let noted = self.terminal.update(cx, |terminal, cx| terminal.chat_note_setting(ID, value, &called, before.as_deref(), false, cx));
                if noted == Noted::TookAway {
                    self.retracted += 1;
                }
                self.sync(cx);
                self.retracted = 0;
                if noted == Noted::Added {
                    self.list.update(cx, |list, cx| list.scroll_to_end(cx));
                }
                if let Some(layer) = saved.overridden_by {
                    let words = crate::chat_ui::omp_settings::Winner::named(&layer).words();
                    self.quiet(&words, cx);
                }
            }
            Err(error) => {
                // A pick that was made while this write was under way is the person's last word, and nothing has tried it yet: the chip keeps saying it, and `approval_next` below writes it. Only
                // where there is none does the chip go back to what the file holds.
                state.value = state.pending.clone().or_else(|| state.held.clone());
                let why = crate::chat_ui::omp_settings::failure(&error);
                let words = if why.is_empty() { tr!("The approval mode was not changed").to_string() } else { tr_f!("The approval mode was not changed: {why}", why = why) };
                // Red, as the refusal of a setting by an agent is: the chip has gone back to what omp holds and the person is told why.
                self.terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Note { text: words, bad: true }, cx));
                self.sync(cx);
                self.list.update(cx, |list, cx| list.scroll_to_end(cx));
            }
        }
        self.approval_next(cx);
        cx.notify();
    }
}
