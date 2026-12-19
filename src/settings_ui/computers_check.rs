//! A check of a computer, held so that the window can give it up and so that an answer never lands on a computer that is not the one that was asked.
//!
//! The window asks a computer over ssh (`remote::reach`) and waits for nothing: the answer comes back with the number of the check it answers. A check is the current one of its
//! computer until it ends, is given up (`Stop`), is asked again, or the computer is taken off the list or is made to point somewhere else; an answer of any other check is not
//! taken, however late it comes. A check that does not end by itself is held too: after `WITHIN` the computer is said not to have answered, and what comes later is not taken.
//!
//! The other things that go out to a computer and come back later (Cursio put on it, a look at its agents, an agent set up there, an update) are held the same way (`Errand`): each has a
//! number, and what it brings back is taken only for the computer that it was sent to, as it stands in the list now (`still_there`), never for another that has its name.
//!
//! The form that adds a computer asks before it saves (`Candidate`): what was typed stays in the boxes until the computer has answered, and whatever the answer is, the person's
//! words are not lost. Nothing here trusts a host key or runs a program that was not asked for: the way of asking is `remote::reach`, which never answers a question of ssh.

use super::*;
use crate::{elapsed, read_later, remote_update};
use futures::future::BoxFuture;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

/// How long the window waits for a computer to answer before it says that it did not. ssh gives up on its own after `remote::CONNECT` (25 seconds) and the questions after the
/// first one go over the same line, so a check that has gone this long is held by something that does not end.
pub(super) const WITHIN: Duration = Duration::from_secs(60);

/// What one asking of a computer brought back.
pub(super) struct Heard {
    /// Whether Cursio there answered, or what was said instead.
    pub(super) answer: Result<(), String>,
    /// Which build of Cursio is there, for a computer that answered.
    pub(super) build: Option<remote::Build>,
    /// The builds that the computer keeps, for one that answered.
    pub(super) kept: Option<remote_update::There>,
}

impl Heard {
    /// A computer that answers, with nothing more to say of itself.
    #[cfg(test)]
    pub(super) fn answered() -> Heard {
        Heard { answer: Ok(()), build: None, kept: None }
    }

    /// A computer that does not, and what ssh said.
    #[cfg(test)]
    pub(super) fn refused(why: impl Into<String>) -> Heard {
        Heard { answer: Err(why.into()), build: None, kept: None }
    }
}

/// How a computer is asked: given where ssh goes, a future of what it said. The window never calls it on its own thread for more than the asking: the work is the future's.
/// A test puts a stand-in in its place, so that no connection is made and an answer comes when the test says.
pub(super) type Transport = Rc<dyn Fn(MachineConfig, gpui_kit::BackgroundExecutor) -> BoxFuture<'static, Heard>>;

/// The way that is used: ssh to the computer, Cursio there saying so, then which build is there and what it keeps. The reads run off the window's thread.
pub(super) fn ssh() -> Transport {
    Rc::new(|machine, executor| {
        Box::pin(async move {
            read_later::off_the_window(&executor, move || {
                let answer = remote::reach(&machine);
                // Which build is there is asked of a computer that answered, and which ones it keeps.
                let build = if answer.is_ok() { remote::build_there(&machine) } else { None };
                let kept = if answer.is_ok() {
                    remote_update::look(&remote_update::Job { ssh: &remote::over(&machine), host: &machine.host, dir: remote_update::home_dir_of(&machine) }).ok()
                } else {
                    None
                };
                Heard { answer, build, kept }
            })
            .await
        })
    })
}

/// What a check is about: where ssh goes and what it is told. The name is not part of it: a computer that is renamed is the same computer, and an answer for it is taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    host: String,
    command: Option<String>,
    ssh_args: Vec<String>,
}

impl Target {
    pub(super) fn of(machine: &MachineConfig) -> Target {
        Target { host: machine.host.trim().to_string(), command: machine.command.clone(), ssh_args: machine.ssh_args.clone() }
    }
}

/// What can be on its way to a computer and come back later, each kind with a number of its own (the one count of `Ledger::number`): the question whether it answers, Cursio being put on it, a look at its
/// agents, an agent being set up there or taken out, Cursio there being brought up to date, and a press of `Reconnect now` that waits for the window to say how it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Errand {
    Check,
    Install,
    Look,
    Change,
    Update,
    Reconnect,
}

/// One errand that is on its way.
struct Run {
    ticket: u64,
    target: Target,
    /// What the window knew of the computer before the check began, to give back when the check is given up (a check only).
    before: Option<Standing>,
}

/// The errands that are on their way: one of each kind at most for each computer.
#[derive(Default)]
pub(super) struct Ledger {
    last: u64,
    runs: HashMap<(Errand, String), Run>,
}

impl Ledger {
    /// A new number: every errand has its own, and the form that adds a computer takes its own from the same count.
    pub(super) fn number(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    /// An errand of `name` begins and takes the place of the one of its kind that was on its way, whose answer is not taken now. What was known before the older check began is what a
    /// give-up goes back to, since the window had only the question to show since then.
    pub(super) fn begin(&mut self, errand: Errand, name: &str, target: Target, before: Option<Standing>) -> u64 {
        let ticket = self.number();
        let before = match self.runs.remove(&(errand, name.to_string())) {
            Some(older) => older.before,
            None => before,
        };
        self.runs.insert((errand, name.to_string()), Run { ticket, target, before });
        ticket
    }

    /// The computer an errand belongs to now, and what it was sent to, when the errand is the current one.
    pub(super) fn find(&self, ticket: u64) -> Option<(String, Target)> {
        self.runs.iter().find(|(_, run)| run.ticket == ticket).map(|((_, name), run)| (name.clone(), run.target.clone()))
    }

    /// What the errand of this kind that is on its way to `name` was sent to, when there is one. The end that the window tells of a `Reconnect now` has the name of the computer and no number, so it is
    /// matched with the host that the press asked (`ends_the_press`).
    pub(super) fn asked(&self, errand: Errand, name: &str) -> Option<&Target> {
        self.runs.get(&(errand, name.to_string())).map(|run| &run.target)
    }

    /// The errand ends (an answer was taken, or it ran out of time).
    pub(super) fn end(&mut self, ticket: u64) {
        self.runs.retain(|_, run| run.ticket != ticket);
    }

    /// `find` for an errand that has one answer: it ends with it, whether the answer is taken or not.
    pub(super) fn take(&mut self, ticket: u64) -> Option<(String, Target)> {
        let found = self.find(ticket)?;
        self.end(ticket);
        Some(found)
    }

    /// The check of a computer is given up: nothing that comes of it is taken. What was known of the computer before it, when the window knew a check was on its way. What else is on its way to
    /// the computer goes on.
    pub(super) fn give_up(&mut self, name: &str) -> Option<Option<Standing>> {
        self.runs.remove(&(Errand::Check, name.to_string())).map(|run| run.before)
    }

    /// The computer is taken off the list: what is on its way to it is let go, whatever kind it is.
    pub(super) fn forget(&mut self, name: &str) {
        self.runs.retain(|(_, run_name), _| run_name != name);
    }

    /// The computer has another name: what is on its way to it goes with it.
    pub(super) fn renamed(&mut self, from: &str, to: &str) {
        let kinds: Vec<Errand> = self.runs.keys().filter(|(_, name)| name == from).map(|(errand, _)| *errand).collect();
        for errand in kinds {
            if let Some(run) = self.runs.remove(&(errand, from.to_string())) {
                self.runs.insert((errand, to.to_string()), run);
            }
        }
    }

    /// The number of the last errand that was given, for a test that asks which number a check that the window began on its own has.
    #[cfg(test)]
    pub(super) fn newest(&self) -> u64 {
        self.last
    }
}

/// The computer that stands under `name` in the list, when it is still reached the way `asked` says: where ssh went, the command and its options. This is what an answer that comes back later is
/// matched with, whatever errand it is of. It is not for any other computer, even one that has the name now, and not for the same one when the file points it somewhere else.
pub(super) fn still_there(name: &str, asked: &Target, listed: &[MachineConfig]) -> Option<MachineConfig> {
    listed.iter().find(|machine| machine.name.trim() == name).filter(|machine| Target::of(machine) == *asked).cloned()
}

/// Whether what the window tells of a connection to the computer called `name` is the end of the press of `Reconnect now` that stands. The window says where its connection went (`ended`: none where it
/// has no computer to name, as when nothing is open under the name) and the press kept the host that it asked (`asked`). Both known and not the same host: the end is of a computer that had the name
/// before, which was taken off the list and given to another host, and it is no end of this press. Otherwise it is taken by the name, as every end always was.
pub(super) fn ends_the_press(asked: Option<&Target>, ended: Option<&Target>) -> bool {
    match (asked, ended) {
        (Some(asked), Some(ended)) => asked == ended,
        _ => true,
    }
}

/// A computer that is asked before it is added.
pub(super) struct Candidate {
    /// What stood in the box of the name and the box of the address when it was asked: an answer is for these, and a form that holds other words has no answer yet.
    pub(super) typed: (String, String),
    /// What it will be called, and where ssh goes.
    pub(super) machine: MachineConfig,
    pub(super) ticket: u64,
    pub(super) phase: Phase,
}

/// How far the asking of a computer to be added has come.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Phase {
    Asking,
    /// It did not answer, and why, as `remote::reach` says it. The form keeps what was typed: the person may ask again, or add it as it is.
    Refused(String),
}

impl SettingsView {
    /// Asks the computer whether it answers: ssh to it, and Cursio there saying so. The window does not wait for it. The answer comes back with the number of this check and is taken only
    /// while it is the check that is current and the computer is still where ssh goes; the check that is not answered within `WITHIN` says so. `put` is where Cursio was just put there,
    /// to be told with the answer.
    pub(super) fn reach(&mut self, machine: MachineConfig, put: Option<String>, cx: &mut Context<Self>) {
        let name = machine.name.trim().to_string();
        let before = self.standing.get(&name).filter(|standing| !matches!(standing, Standing::Trying | Standing::Installing)).cloned();
        let ticket = self.computers.checks.begin(Errand::Check, &name, Target::of(&machine), before);
        self.standing.insert(name, Standing::Trying);
        cx.notify();
        let asking = (self.computers.transport)(machine, cx.background_executor().clone());
        cx.spawn(async move |this, cx| {
            let heard = asking.await;
            let _ = this.update(cx, |this, cx| this.checked(ticket, heard, put, cx));
        })
        .detach();
        let within = self.computers.within;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(within).await;
            let _ = this.update(cx, |this, cx| this.check_ran_out(ticket, cx));
        })
        .detach();
    }

    /// What a computer answered to the check `ticket`.
    pub(super) fn checked(&mut self, ticket: u64, heard: Heard, put: Option<String>, cx: &mut Context<Self>) {
        let Some((name, asked_of)) = self.computers.checks.find(ticket) else { return };
        self.computers.checks.end(ticket);
        // It may have been taken off the list while it was asked, or made to point somewhere else: what it said is not what the computer there says.
        if still_there(&name, &asked_of, &self.config.machines).is_none() {
            return;
        }
        let Heard { answer, build, kept } = heard;
        if answer.is_ok() {
            self.computers.heard.insert(name.clone(), SystemTime::now());
        }
        let standing = match answer {
            Ok(()) => Standing::Reached(put),
            Err(why) => Standing::Failed(why),
        };
        match build {
            Some(build) => self.builds.insert(name.clone(), build),
            None => self.builds.remove(&name),
        };
        self.computers.learned(&name, kept.as_ref());
        self.standing.insert(name, standing);
        if self.page == Page::Computers {
            self.poll_meters_once(cx);
        }
        cx.notify();
    }

    /// The time for a check is up. A computer that has not answered by now is said not to have, and the answer that may still come is not taken.
    fn check_ran_out(&mut self, ticket: u64, cx: &mut Context<Self>) {
        let Some((name, _)) = self.computers.checks.find(ticket) else { return };
        self.computers.checks.end(ticket);
        if self.standing.get(&name) == Some(&Standing::Trying) {
            let why = self.no_answer_words();
            self.standing.insert(name, Standing::Failed(why));
            cx.notify();
        }
    }

    /// What is said of a computer that did not answer in time.
    fn no_answer_words(&self) -> String {
        tr_f!("No answer in {time}", time = elapsed::span(self.computers.within.as_secs()))
    }

    /// `Stop`: the check of a computer is given up. What the window knew of it before the check is what it shows again; a computer that was never asked is as it was.
    pub(super) fn stop_check(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.standing.get(name) != Some(&Standing::Trying) {
            return;
        }
        match self.computers.checks.give_up(name).flatten() {
            Some(before) => {
                self.standing.insert(name.to_string(), before);
            }
            None => {
                self.standing.remove(name);
            }
        }
        cx.notify();
    }

    /// What an errand that has one answer (Cursio put on a computer, a look at its agents, an agent set up there) is of: the computer that it was sent to, as the list holds it now, when the errand is
    /// the current one and the computer is still reached the way it was asked. None for an answer that is of nobody: the computer was taken off the list, was pointed elsewhere, or has the name of
    /// another host now. The errand ends with its answer, taken or not.
    pub(super) fn errand_landed(&mut self, ticket: u64) -> Option<MachineConfig> {
        let (name, asked) = self.computers.checks.take(ticket)?;
        still_there(&name, &asked, &self.config.machines)
    }

    /// `name` is not on the list any more, or is reached another way: how the window had it standing, the build that it said, what it said of the agents there, the agent that was being set up
    /// there and the steps of reaching it that were being shown are of the computer that was there. They are let go, so that the one that stands under the name next shows nothing of the other and is
    /// asked for itself. (The errands that are on their way to it are let go with the rest of what it answered: `Extras::let_go_answers`.)
    pub(super) fn let_go_known(&mut self, name: &str) {
        self.standing.remove(name);
        self.builds.remove(name);
        self.there.remove(name);
        self.there_said.remove(name);
        if self.agents_there.as_deref() == Some(name) {
            self.agents_there = None;
        }
        if self.connecting.as_deref() == Some(name) {
            self.connecting = None;
        }
        if self.there_busy.as_ref().is_some_and(|(busy, _)| busy == name) {
            self.there_busy = None;
        }
    }

    /// The list of computers was read again: a computer that points somewhere else than it did is not the one that was asked, so what the window knew of it and what is on its way
    /// to it are let go, and so is the file that was asked about for it, what it said of its folders and what was read of its load. (A computer is changed in the settings file, or by hand.)
    /// A name that the list does not have any more is let go in the same way as the page's own `Remove` lets it go, whichever door took it out (the rail, the palette, a hand): the
    /// computer that is given the name later is asked for itself, and what was on its way to the old one (a check, Cursio being put on it, a look at its agents, an agent being set up, an update)
    /// has nothing left to land on.
    pub(super) fn computers_retargeted(&mut self, before: &[MachineConfig], cx: &mut Context<Self>) {
        let mut moved = false;
        for machine in &self.config.machines.clone() {
            let name = machine.name.trim();
            let Some(older) = before.iter().find(|one| one.name.trim() == name) else { continue };
            // A file is held to the way its computer was reached when the far end was asked, as the press of `Go on` holds it (`transfer::target_of`: the host as it is written, the options of ssh, the command).
            if crate::transfer::target_of(older) != crate::transfer::target_of(machine) {
                self.computers.refuse_moving(name);
            }
            if Target::of(older) == Target::of(machine) {
                continue;
            }
            self.computers.let_go_answers(name);
            self.computers.let_go_far(name);
            // What was read of its load, and what is on its way to say more of it, are of the host that was asked.
            self.computers.let_go_meters(name);
            self.let_go_known(name);
            moved = true;
        }
        // A computer that the file does not list any more takes its file with it: what is on its way to it is told to stop, and the sheet is free for the others. What it listed of its folders goes too, and what was
        // read of its load, how it stood and what was on its way to it, so that a computer that is given its name later is asked for itself.
        for older in before {
            let name = older.name.trim();
            if !self.config.machines.iter().any(|machine| machine.name.trim() == name) {
                self.let_go_known(name);
                self.computers.forget(name);
            }
        }
        if moved {
            cx.notify();
        }
    }

    /// When the computer last answered, in words, if it did in this run: nothing of it is made up.
    pub(super) fn last_answered(&self, name: &str) -> Option<String> {
        let then = *self.computers.heard.get(name)?;
        Some(tr_f!("Last answered {ago}", ago = elapsed::ago_at(SystemTime::now(), then)))
    }

    /// Presses of `Add`: the computer is asked first, and is saved only when it answers. Where it does not, what was typed stays in the boxes with what to do next.
    pub(super) fn ask_before_adding(&mut self, machine: MachineConfig, window: &mut Window, cx: &mut Context<Self>) {
        let typed = (self.machine_name.read(cx).text().trim().to_string(), self.machine_host.read(cx).text().trim().to_string());
        let ticket = self.computers.checks.number();
        self.machine_note = None;
        self.computers.candidate = Some(Candidate { typed, machine: machine.clone(), ticket, phase: Phase::Asking });
        cx.notify();
        let asking = (self.computers.transport)(machine, cx.background_executor().clone());
        cx.spawn_in(window, async move |this, cx| {
            let heard = asking.await;
            let _ = this.update_in(cx, |this, window, cx| this.candidate_answered(ticket, heard, window, cx));
        })
        .detach();
        let within = self.computers.within;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(within).await;
            let _ = this.update(cx, |this, cx| this.candidate_ran_out(ticket, cx));
        })
        .detach();
    }

    /// Whether the candidate of `ticket` is the one that the form holds now: not given up, not asked again, and the boxes say what they said when it was asked.
    fn candidate_is(&self, ticket: u64, cx: &gpui_kit::App) -> bool {
        let typed = (self.machine_name.read(cx).text().trim().to_string(), self.machine_host.read(cx).text().trim().to_string());
        self.computers.candidate.as_ref().is_some_and(|one| one.ticket == ticket && one.typed == typed)
    }

    pub(super) fn candidate_answered(&mut self, ticket: u64, heard: Heard, window: &mut Window, cx: &mut Context<Self>) {
        if !self.candidate_is(ticket, cx) {
            // Another word was typed since, or the form was put away: this answer is for a computer that is not in the form.
            if self.computers.candidate.as_ref().is_some_and(|one| one.ticket == ticket) {
                self.computers.candidate = None;
                cx.notify();
            }
            return;
        }
        let Heard { answer, build, kept } = heard;
        match answer {
            Ok(()) => {
                let Some(Candidate { machine, .. }) = self.computers.candidate.take() else { return };
                let name = machine.name.trim().to_string();
                self.computers.heard.insert(name.clone(), SystemTime::now());
                self.save_candidate(machine, window, cx);
                // What it said of itself is shown for the line that is added now, and nothing is asked a second time.
                self.standing.insert(name.clone(), Standing::Reached(None));
                match build {
                    Some(build) => self.builds.insert(name.clone(), build),
                    None => self.builds.remove(&name),
                };
                self.computers.learned(&name, kept.as_ref());
                if self.page == Page::Computers {
                    self.poll_meters_once(cx);
                }
            }
            Err(why) => {
                if let Some(one) = self.computers.candidate.as_mut() {
                    one.phase = Phase::Refused(why);
                }
            }
        }
        cx.notify();
    }

    fn candidate_ran_out(&mut self, ticket: u64, cx: &mut Context<Self>) {
        if !self.computers.candidate.as_ref().is_some_and(|one| one.ticket == ticket && one.phase == Phase::Asking) {
            return;
        }
        let why = self.no_answer_words();
        if let Some(one) = self.computers.candidate.as_mut() {
            one.phase = Phase::Refused(why);
        }
        cx.notify();
    }

    /// The computer is put on the list: the form is put away with what was typed in it, and the steps of reaching it are shown under the button that is back.
    fn save_candidate(&mut self, machine: MachineConfig, window: &mut Window, cx: &mut Context<Self>) {
        let (name, host) = (machine.name.trim().to_string(), machine.host.clone());
        self.machine_note = None;
        self.computers.name_open = false;
        self.computers.adding = false;
        self.computers.candidate = None;
        for field in [&self.machine_name, &self.machine_host] {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        window.focus(&self.focus, cx);
        self.pick(Pick::AddMachine { name: name.clone(), host }, cx);
        self.connecting = Some(name);
    }

    /// `Add anyway`: the computer did not answer and is put on the list as it is, to be asked again from its line.
    pub(super) fn add_unchecked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Candidate { machine, phase: Phase::Refused(_), .. }) = self.computers.candidate.take() else { return };
        self.save_candidate(machine, window, cx);
        cx.notify();
    }

    /// The candidate is let go: the form is put away, or what was asked is not what is in it any more.
    pub(super) fn drop_candidate(&mut self) {
        self.computers.candidate = None;
    }

    /// The candidate as the form shows it: the one whose boxes still say what was asked. One that was asked of other words is old, and the form says nothing of it.
    pub(super) fn candidate_shown(&self, cx: &gpui_kit::App) -> Option<&Candidate> {
        self.computers.candidate.as_ref().filter(|one| self.candidate_is(one.ticket, cx))
    }

    /// What the form says under its boxes of a computer that is being asked or that did not answer: the steps of reaching it, then what is wrong and the one thing to do about it.
    pub(super) fn candidate_block(&self, phase: &Phase, machine: &MachineConfig, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let standing = match phase {
            Phase::Asking => Standing::Trying,
            Phase::Refused(why) => Standing::Failed(why.clone()),
        };
        let mut block = div().flex_none().flex().flex_col().gap(px(controls::SM)).child(self.steps_div(computers::steps_of(Some(&standing))));
        let Phase::Refused(why) = phase else { return block };
        let needs = computers::failed_needs(why);
        let (_, line, how) = remote::row_state(needs, false, true, &machine.host);
        let sentence = line.unwrap_or_else(|| why.lines().next().unwrap_or_default().trim().to_string());
        let set_up = needs.filter(|needs| needs.asks_by_hand()).and_then(|_| remote::setup_line(machine));
        let name = machine.name.trim().to_string();
        block = block.child(
            div().pl(px(controls::MD)).flex().flex_col().gap(px(controls::XS)).child(named(
                div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.danger).child(SharedString::from(sentence)),
                || "machine-candidate".to_string(),
            )),
        );
        if let Some(how) = how {
            block = block.child(div().pl(px(controls::MD)).child(named(
                div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(how)),
                || "machine-candidate-how".to_string(),
            )));
        }
        if let Some(line) = set_up {
            block = block.child(div().pl(px(controls::MD)).flex().child(named(
                widgets::button("setup-candidate", tr!("Set up in a Terminal tab"), Kind::Secondary, theme)
                    .tooltip(tr!("Types the ssh line into a new Terminal tab; press Return there."))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::SetUpComputer { name: name.clone(), line: line.clone() }))),
                || "setup-candidate".to_string(),
            )));
        }
        block
    }
}
