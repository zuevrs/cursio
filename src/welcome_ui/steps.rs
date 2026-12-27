//! The three steps of the first run: the agent, the folder (`folders_page`), and the review, which says what will be done before any of it is. Nothing is written, fetched or started until
//! the review's one button is pressed, and what that button does is what the review said: the same plan, read again from the disk at the press, and refused for one look more when it is not
//! the plan that was shown (a file of the agent changed meanwhile).
//!
//! Back goes one step and keeps what was chosen. Skip (and Esc) ends the card on any step with nothing written, fetched or started, and no promise that what a failed apply wrote can be
//! taken back: an apply that stopped halfway says which lines were done and which were not, and its next press goes on from there. The agent that is not here, or cannot be run, is looked at
//! again by the press (`recheck`), and so is one that has to sign in when the window comes back to the front, so that a person who signs in elsewhere finds the review where it was. One apply
//! opens ONE Thread, with the agent and the folder that were reviewed, and sends nothing into it.

use super::choosing::{ChangeLine, Under, change_lines};
use super::folders_page::Step;
use super::*;
use gpui_kit::component::Disableable as _;

/// The quiet line at the foot of the first tab after Skip on the first run: nothing was written, fetched or started, and where it comes back.
pub(super) const SKIPPED: &str = tr_const!("Setup skipped. Nothing was changed. Settings, General has it again.");

/// What the dump for the scripts says after the name of a button that cannot be pressed yet.
const OFF: &str = "off";

/// The mark that follows a button's name in the dump for the scripts when it cannot be pressed yet, and nothing when it can.
pub(super) fn off_mark(off: bool) -> String {
    if off { format!(" ({OFF})") } else { String::new() }
}

impl WelcomeView {
    /// The card was opened again on a person's word (Settings, General), and not by a first start: how it ends says nothing of itself that a first start would (`skip`).
    pub fn reopen(&mut self) {
        self.reopened = true;
    }

    /// Whether the card is the three steps: the first run's, which asks, and the one that Settings opens again.
    pub(super) fn wizard(&self) -> bool {
        self.first_run()
    }

    /// Goes to a step, keeping everything that was chosen. The press that came here is not a press on the next step too (`Settling`).
    pub(super) fn go_to(&mut self, step: Step, cx: &mut Context<Self>) {
        self.folders.step = step;
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.settling.begin(Instant::now());
        match step {
            Step::Folder => self.folders.take_keyboard = true,
            Step::Review => {
                self.refresh_plan();
                self.review_changed = false;
                self.review_details = false;
                self.focus_card = true;
            }
            Step::Agent => self.focus_card = true,
        }
        cx.notify();
    }

    /// Back: one step, and everything that was chosen stays.
    pub(super) fn back(&mut self, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        self.continue_when_heard = false;
        match self.folders.step {
            Step::Review => self.go_to(Step::Folder, cx),
            Step::Folder => self.go_to(Step::Agent, cx),
            Step::Agent => {}
        }
    }

    /// Continue on the agent step: the folder step follows. With nobody chosen it does nothing (the button is off, and the line under the marks says what to do). While the programs are still being
    /// asked nothing is known of whether the agent that was chosen is here, so the press waits for them, with the ring beside it (`heard`).
    pub(super) fn leave_agent_step(&mut self, cx: &mut Context<Self>) {
        if self.ended || self.choice.agent().is_none() {
            return;
        }
        if self.asking {
            self.continue_when_heard = true;
            cx.notify();
            return;
        }
        // From here the agent is the person's own word: a card that chose it for them does not take it back when the programs answer again.
        self.by_person = true;
        self.to_folder_step(cx);
    }

    /// Skip on any step, and Esc: the card ends with nothing written, fetched or started, and the window shows what it showed. A person who is seeing the first run is told once where it comes
    /// back; one who opened it again from Settings is told nothing. What an apply that stopped halfway had written is said as it is and never as "nothing was changed".
    pub(super) fn skip(&mut self, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        self.continue_when_heard = false;
        if !self.done.is_empty() || !self.failed.is_empty() {
            let note_failed = self.trouble.take().is_some();
            self.finish(note_failed, cx);
            return;
        }
        match (!self.reopened).then(|| tr!(SKIPPED).to_string()) {
            Some(told) => self.end(WelcomeEvent::Continued { told: Some(told), note: false }, cx),
            None => self.end(WelcomeEvent::Done, cx),
        }
    }

    /// The chosen agent is looked at again: what the session kept of it (that it is signed out, that it said nothing) is let go and its program is asked afresh, with the programs that were not
    /// asked at all and the Mac's own look, as the window's coming back does. An answer of an older look cannot reach the card after this one has begun (`ask` replaces the task that hears).
    pub(super) fn recheck(&mut self, cx: &mut Context<Self>) {
        if self.ended || self.asking {
            return;
        }
        self.look_again(cx);
    }

    /// Returning from another window can also mean that a working session ended.
    pub(super) fn chosen_needs_a_look(&self) -> bool {
        matches!(self.under(), Under::Served(_) | Under::NeedsSignIn(_) | Under::Broken(_))
    }

    fn can_check_sign_in(&self) -> bool {
        match self.under() {
            Under::NeedsSignIn(_) => true,
            Under::Served(agent) => self.rows.iter().any(|row| row.agent == agent && Dot::of_row(row) == Dot::Found),
            _ => false,
        }
    }

    /// What the review's button does. The agent that is not here or cannot be run is looked at again and nothing else happens. Otherwise: the folder is looked at once more, the plan is read
    /// again and must be the one that was shown (else it is shown again and the press is not an apply), and then it is written once, for the chosen agent only. An apply that stops halfway
    /// stays on the review with which lines were done and which not; the next press goes on from there, and the switch lets the person proceed without retrying.
    pub(super) fn apply(&mut self, clicks: usize, cx: &mut Context<Self>) {
        if self.ended {
            return;
        }
        // The review is read before it is answered: a press that comes with the step (a key that was still down, the second click of a double click) is nobody's, and neither is one that comes at
        // once after a failure or a changed plan was put in front of the person.
        if !self.settling.takes(Instant::now(), clicks) {
            return;
        }
        let Some(agent) = self.choice.agent() else { return };
        match self.under() {
            Under::Served(_) | Under::NeedsSignIn(_) => {}
            Under::Looking => return,
            _ => {
                self.recheck(cx);
                return;
            }
        }
        let selected = self.rows.iter().find(|row| row.agent == agent);
        if !selected.is_some_and(|row| plan::review::present(row, |path| stood_in() || crate::os_fs::is_executable(path))) {
            self.recheck(cx);
            return;
        }
        let Some(folder) = self.selected_folder() else {
            self.go_to(Step::Folder, cx);
            return;
        };
        // The folder is looked at once more, as the last thing before anything is written: it may be gone, or no longer be a folder, since it was chosen, or the system may have closed it. It is
        // said on the step of the folders; a folder that may yet be let in keeps its row there, ticked, so that the review comes again with the same agent and the same folder.
        if let Some(refused) = self.refused_folder(&folder) {
            self.say_refused(&folder, refused, cx);
            self.go_to(Step::Folder, cx);
            return;
        }
        let plan = self.choice.plan(&self.rows, self.on);
        let places = self.places.clone().unwrap_or_else(Places::current);
        let now = choice::changes(&plan, &places);
        let files = choosing::reviewed_files(&now);
        if now != self.planned || files != self.reviewed_files {
            self.reviewed_files = files;
            // What would be done is not what was shown: it is shown now, and the next press is the person's word on that.
            self.planned = now;
            self.review_changed = true;
            self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
            self.settling.begin(Instant::now());
            cx.notify();
            return;
        }
        self.review_changed = false;
        let note_failed = self.trouble.take().is_some();
        let before: Vec<ChangeLine> = self.planned.iter().flat_map(|change| change_lines(change, crate::procinfo::home().as_deref())).collect();
        let written = choice::write(&plan, &self.done, |agent| agents_page::change(&places, agent, false));
        for agent in written.done {
            self.failed.retain(|(failed, _)| *failed != agent);
            self.done.push(agent);
        }
        for (agent, lines) in written.failed {
            self.failed.retain(|(failed, _)| *failed != agent);
            self.failed.push((agent, cause_of(agent, &lines)));
        }
        if !self.failed.is_empty() {
            self.review_details = false;
            self.planned = choice::changes(&plan, &places);
            self.reviewed_files = choosing::reviewed_files(&self.planned);
            let after: Vec<ChangeLine> = self.planned.iter().flat_map(|change| change_lines(change, crate::procinfo::home().as_deref())).collect();
            self.partial.get_or_insert_with(Partial::default).record(&before, &after);
            self.settling.begin(Instant::now());
            self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
            cx.notify();
            return;
        }
        // The adapter of the agent that was reviewed is put on this computer now, while the Thread opens, as the review said (`adapters`): nothing was fetched before this press.
        fetch_adapters(&plan);
        let (told, note) = self.result(note_failed);
        self.end(WelcomeEvent::Started { folder, agent: Some(agent), told, note }, cx);
    }

    // ---- what the steps say --------------------------------------------------

    /// The words of the strip that names the steps.
    fn step_words(step: Step) -> (&'static str, &'static str) {
        match step {
            Step::Agent => ("1", tr!("Agent")),
            Step::Folder => ("2", tr!("Folder")),
            Step::Review => ("3", tr!("Review")),
        }
    }

    /// The strip that names the three steps and lights the one that is shown: "1 · Agent › 2 · Folder › 3 · Review".
    pub(super) fn step_strip(&self) -> AnyElement {
        let theme = self.theme;
        let mut row = div().flex().flex_wrap().items_center().gap_x(px(6.0)).text_size(px(12.0)).line_height(px(16.0)).font_weight(gpui_kit::FontWeight::NORMAL);
        for (at, step) in [Step::Agent, Step::Folder, Step::Review].into_iter().enumerate() {
            if at > 0 {
                row = row.child(div().text_color(theme.text_faint).child("\u{203A}"));
            }
            let (number, word) = Self::step_words(step);
            let here = self.folders.step == step;
            row = row.child(
                div()
                    .text_color(if here { theme.text } else { theme.text_dim })
                    .when(here, |item| item.font_weight(gpui_kit::FontWeight::MEDIUM))
                    .child(SharedString::from(format!("{number} \u{B7} {word}"))),
            );
        }
        named(row, || "welcome-steps".to_string()).into_any_element()
    }

    /// The line that says, in the review, what stands as the review stands: nothing has changed yet, or what an apply that stopped did.
    pub(super) fn review_lead(&self, agent: Agent) -> String {
        if !self.failed.is_empty() && !self.review_changed {
            tr_f!("Setting up {name} did not finish.", name = agent.title())
        } else if self.review_changed {
            tr!("What would be done changed since you looked. Check it, then go on.").to_string()
        } else if !self.on || self.planned.iter().all(|change| change_lines(change, None).is_empty()) {
            tr_f!("Nothing has changed yet. {name}'s own settings stay as they are.", name = agent.title())
        } else {
            tr_f!("Nothing has changed yet. Only {name} will be set up.", name = agent.title())
        }
    }

    /// The agent's state, in words, as the review says it: how it stands now.
    fn agent_state(&self, agent: Agent, plain: bool) -> String {
        if self.asking {
            return tr!("Checking sign-in…").to_string();
        }
        match self.rows.iter().find(|row| row.agent == agent) {
            Some(row) if !plain && Dot::of_row(row) == Dot::Ready => tr!("Signed in").to_string(),
            Some(row) if !plain && Dot::of_row(row) == Dot::Found => tr!("Sign-in status unknown").to_string(),
            Some(row) if plain => Dot::of_row(row).stand().plain(),
            Some(row) => Dot::of_row(row).stand().word().to_string(),
            None => tr!("Not installed").to_string(),
        }
    }

    /// The label of the review's one button, and whether it can be pressed: the agent that is here opens the Thread (the button tries again after an apply that stopped), and the one that is not,
    /// or cannot be run, is looked at again.
    pub(super) fn review_button(&self) -> (&'static str, bool) {
        match self.under() {
            Under::Served(_) | Under::NeedsSignIn(_) if !self.failed.is_empty() => (tr!("Try again"), false),
            Under::Served(_) if self.on && !self.planned.is_empty() => (tr!("Set up and open"), false),
            Under::Served(_) | Under::NeedsSignIn(_) => (tr!("Open Thread"), false),
            Under::NotHere(_) | Under::Broken(_) => (tr!("Check again"), false),
            _ => (tr!("Open Thread"), true),
        }
    }

    /// One thing that the review rests on: its tile, what it is and where it stands, and the word that goes back to change it.
    fn review_row(&self, id: &'static str, tile: AnyElement, title: SharedString, sub: SharedString, back_to: Step, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .id(id)
                .flex_none()
                .w_full()
                .min_h(px(52.0))
                .px(px(10.0))
                .py(px(6.0))
                .shaped(design::Form::Control)
                .border_1()
                .border_color(design::edge(&theme, Tone::Floating))
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(tile)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_size(px(13.5)).text_color(theme.text).child(title))
                        .child(div().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(sub)),
                )
                .child(named(
                    widgets::button(SharedString::from(format!("{id}-change")), tr!("Change"), Kind::Quiet, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.go_to(back_to, cx))),
                    move || format!("{id}-change"),
                )),
            move || id.to_string(),
        )
        .into_any_element()
    }

    /// The body of the review: the agent and the folder that the Thread will be of and in, each with the word that goes back to change it, what is wrong with the agent if something is, and
    /// what will be done for it, said before it is. What the switch holds (the one thing that can be left out) stands under the body, with the button.
    pub(super) fn review_parts(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let Some(agent) = self.choice.agent() else { return Vec::new() };
        let mut parts = Vec::new();
        if self.review_changed || !self.failed.is_empty() {
            parts.push(self.said(self.review_lead(agent)).pb(px(8.0)).into_any_element());
        }
        let tile = agent_tile(theme, agent.title(), 24.0, None).into_any_element();
        let status = match self.under() {
            Under::Looking => "welcome-sign-in-checking",
            Under::NeedsSignIn(_) => "welcome-sign-in-required",
            Under::Served(_) if self.can_check_sign_in() => "welcome-sign-in-unknown",
            Under::Served(_) => "welcome-sign-in-confirmed",
            _ => "welcome-program-unavailable",
        };
        let agent_row = self.review_row("welcome-review-agent", tile, SharedString::from(agent.title()), SharedString::from(self.agent_state(agent, false)), Step::Agent, cx);
        parts.push(named(div().flex_none().w_full().child(agent_row), move || status.to_string()).into_any_element());
        if let Some(folder) = self.folders.pick.as_ref().map(|pick| pick.folder().clone()) {
            let glyph = div()
                .flex_none()
                .size(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::workspace::glyph(assets::FOLDER_OPEN, controls::ICON, theme.text_dim))
                .into_any_element();
            parts.push(
                div()
                    .flex_none()
                    .pt(px(6.0))
                    .child(self.review_row("welcome-review-folder", glyph, SharedString::from(folder.name), SharedString::from(folder.shown), Step::Folder, cx))
                    .into_any_element(),
            );
        }
        match self.under() {
            Under::NotHere(agent) => {
                parts.push(self.line(self.sentence(&Self::not_here_marked(agent), 13.5, cx)).into_any_element());
                parts.push(self.said(tr!("Check again once it is installed.")).pt(px(2.0)).into_any_element());
            }
            Under::NeedsSignIn(agent) => {
                parts.push(self.line(self.sentence(&plan::sign_in_marked_of(&[agent]), 13.5, cx)).into_any_element());
                parts.push(self.said(tr!("It is looked at again when you come back to this window.")).pt(px(2.0)).into_any_element());
            }
            _ => {}
        }
        for (agents, why) in self.cannot_run().into_iter().filter(|(agents, _)| agents.contains(&agent)) {
            parts.push(
                div()
                    .flex_none()
                    .pt(px(8.0))
                    .flex()
                    .flex_col()
                    .text_size(px(12.5))
                    .line_height(px(18.0))
                    .text_color(theme.danger)
                    .child(no_widow(&plan::cannot_run_what(&agents)))
                    .child(no_widow(&crate::thread_states::capitalised(crate::firstrun::broken_cause(&why))))
                    .into_any_element(),
            );
        }
        for (agents, cause) in by_cause(&self.failed) {
            parts.push(div().flex_none().pt(px(8.0)).text_size(px(12.5)).line_height(px(18.0)).text_color(theme.danger).child(no_widow(&failure_said(&agents, &cause))).into_any_element());
        }
        if !self.failed.is_empty() && matches!(self.under(), Under::Served(_)) {
            parts.push(self.said(tr!("Retry or turn off setup to open the Thread.")).pt(px(4.0)).into_any_element());
        }
        if let Some(partial) = self.partial.clone().filter(|_| !self.review_changed) {
            for (header, lines) in [(tr!("Done so far:"), partial.done), (tr!("Not done yet:"), partial.left)] {
                if lines.is_empty() {
                    continue;
                }
                parts.push(
                    div()
                        .flex_none()
                        .pt(px(8.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(header))
                        .children(lines.into_iter().map(|line| div().pl(px(10.0)).text_size(px(12.5)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(line))))
                        .into_any_element(),
                );
            }
        } else if matches!(self.under(), Under::Served(_) | Under::NeedsSignIn(_)) {
            let (header, lines) = self.changes_said(agent);
            if lines.is_empty() {
                parts.push(self.said(header).pt(px(6.0)).into_any_element());
            } else if self.review_changed || lines.iter().any(|line| line.bad) {
                parts.push(self.changes_for(header, lines));
            } else {
                let label = if self.review_details { tr!("Hide details") } else { tr!("View changes") };
                let toggle = widgets::button("welcome-details", label, Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.review_details = !this.review_details;
                        cx.notify();
                    }));
                let summary = div().flex_none().flex().flex_wrap().items_center().justify_between().pt(px(4.0));
                let adapter = self.planned.iter().any(|change| change.adapter.is_some());
                let note = self.planned.iter().any(|change| change.note);
                let scope = match (adapter, note) {
                    (true, true) => tr!("Adapter and session note"),
                    (true, false) => tr!("Downloads an adapter"),
                    (false, true) => tr!("Adds a session note"),
                    (false, false) => tr!("Agent settings"),
                };
                let summary = summary.child(self.said(scope));
                parts.push(summary.child(named(toggle, || "welcome-details".to_string())).into_any_element());
                if self.review_details {
                    parts.push(self.changes_for(header, lines));
                }
            }
        }
        if let Some(problem) = self.trouble.clone() {
            parts.push(div().flex_none().pt(px(8.0)).text_size(px(12.5)).text_color(theme.danger).child(SharedString::from(problem)).into_any_element());
        }
        parts
    }

    /// What will be done for the agent, in the words and colours of the card.
    fn changes_for(&self, header: String, lines: Vec<ChangeLine>) -> AnyElement {
        let theme = self.theme;
        let list = div()
            .flex_none()
            .pt(px(self.gap(8.0, 14.0)))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(div().text_size(px(13.0)).line_height(px(18.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(no_widow(&header)))
            .children(lines.into_iter().map(|line| {
                div().pl(px(10.0)).text_size(px(12.5)).line_height(px(17.0)).text_color(if line.bad { theme.danger } else { theme.text_dim }).child(SharedString::from(line.text))
            }));
        named(list, || "welcome-changes".to_string()).into_any_element()
    }

    /// The switch of the review, for the one agent that was chosen: its words name the agent, and its sentence says what it edits and where it is taken out again. Only where the agent can be
    /// written for: where nothing would be written there is nothing to switch.
    pub(super) fn review_switch(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        matches!(self.under(), Under::Served(_)).then(|| self.switch_row(window, cx))
    }

    /// The foot of the three steps: Back and Skip at the left (Skip alone on the first step), and the one button of the step at the right.
    pub(super) fn wizard_foot(&self, short: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let step = self.folders.step;
        let (skip_name, primary_name) = match step {
            Step::Agent => ("welcome-skip", "welcome-next"),
            Step::Folder => ("welcome-folders-skip", "welcome-folders-start"),
            Step::Review => ("welcome-review-skip", "welcome-review-open"),
        };
        let (label, off) = match step {
            Step::Agent => (tr!("Continue"), self.choice.agent().is_none()),
            Step::Folder if self.folders.offered() == 0 => (tr!(folders::FIRST), false),
            Step::Folder => (tr!("Continue"), false),
            Step::Review => self.review_button(),
        };
        let mut foot = div().min_h(px(if short { 44.0 } else { 56.0 })).flex_none().px(px(controls::XL)).flex().items_center().gap(px(10.0));
        if step != Step::Agent {
            foot = foot.child(named(
                widgets::button("welcome-back", tr!("Back"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.back(cx))),
                || "welcome-back".to_string(),
            ));
        }
        foot = foot.child(named(
            widgets::button(skip_name, tr!(folders::SKIP), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.skip(cx))),
            move || skip_name.to_string(),
        ));
        foot = foot.child(div().flex_1());
        // The ring that turns beside the button while the card waits: for the programs, for the history of the agents, for the dialog's answer, or for the look at the agent.
        if self.continue_when_heard || self.folders.choosing.is_some() || (step == Step::Review && self.asking) {
            foot = foot.child(self.ring("welcome-continue"));
        }
        if step == Step::Review && self.can_check_sign_in() {
            foot = foot.child(named(
                widgets::button("welcome-recheck", tr!("Check again"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.recheck(cx))),
                || "welcome-recheck".to_string(),
            ));
        }
        let button = widgets::button(primary_name, label, Kind::Primary, theme).disabled(off).on_click(cx.listener(move |this, event: &ClickEvent, _, cx| match step {
            Step::Agent => this.press_continue(event.click_count(), cx),
            Step::Folder => this.leave_folder_step(event.click_count(), cx),
            Step::Review => this.apply(event.click_count(), cx),
        }));
        let button = if step == Step::Agent { button.track_focus(&self.next_focus).key_context(controls::stop_context("welcome-next")) } else { button };
        foot.child(named(button, move || primary_name.to_string()))
    }

    /// What the review says, for tests and scripts.
    pub(super) fn describe_review(&self) -> String {
        let Some(agent) = self.choice.agent() else { return "welcome: open\n  page: review\n".to_string() };
        let (label, off) = self.review_button();
        let mut out = format!(
            "welcome: open\n  page: review\n  footer: [{}] [{}] [{}{}]\n",
            tr!("Back"),
            tr!(folders::SKIP),
            label,
            off_mark(off)
        );
        out.push_str(&format!("  line: {}\n  said: {}\n", tr!("Review your setup"), self.review_lead(agent)));
        out.push_str(&format!("  details: {}\n", self.review_details || self.review_changed || self.partial.is_some()));
        out.push_str(&format!("  agent: {} ({})\n", agent.title(), self.agent_state(agent, true)));
        if let Some(folder) = self.folders.pick.as_ref().map(|pick| pick.folder()) {
            out.push_str(&format!("  folder: {} ({})\n", folder.name, folder.shown));
        }
        match self.under() {
            Under::NotHere(agent) => out.push_str(&format!("  line: {}\n  said: {}\n", pointer::plain(&Self::not_here_marked(agent)), tr!("Check again once it is installed."))),
            Under::NeedsSignIn(agent) => out.push_str(&format!("  line: {}\n  said: {}\n", plan::sign_in_line_of(&[agent]), tr!("It is looked at again when you come back to this window."))),
            _ => {}
        }
        for (agents, why) in self.cannot_run().into_iter().filter(|(agents, _)| agents.contains(&agent)) {
            out.push_str(&format!("  cannot run: {}\n", plan::cannot_run_line(&agents, &why)));
        }
        for (agents, cause) in by_cause(&self.failed) {
            out.push_str(&format!("  failed: {}\n", failure_said(&agents, &cause)));
        }
        if let Some(partial) = self.partial.as_ref().filter(|_| !self.review_changed) {
            for line in &partial.done {
                out.push_str(&format!("  done: {line}\n"));
            }
            for line in &partial.left {
                out.push_str(&format!("  left: {line}\n"));
            }
        } else if matches!(self.under(), Under::Served(_) | Under::NeedsSignIn(_)) {
            let (header, lines) = self.changes_said(agent);
            out.push_str(&format!("  changes: {header}\n"));
            for line in lines {
                out.push_str(&format!("  {}: {}\n", if line.bad { "fails" } else { "will" }, line.text));
            }
        }
        if matches!(self.under(), Under::Served(_)) {
            out.push_str(&format!("  switch: {} ({})\n", if self.on { "on" } else { "off" }, plan::switch_words_of(agent)));
            out.push_str(&format!("  note: {}\n", pointer::plain(&plan::switch_note_marked_of(agent))));
        }
        if !self.done.is_empty() {
            let names: Vec<&str> = self.done.iter().map(|agent| agent.title()).collect();
            out.push_str(&format!("  set up: {}\n", names.join(", ")));
        }
        if let Some(problem) = &self.trouble {
            out.push_str(&format!("  trouble: {problem}\n"));
        }
        out
    }
}
