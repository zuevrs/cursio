//! The page `Set up this PC` of the settings (b2449): what a Windows PC needs before a Mac can open tabs and agents on it as a Computer, as four steps that are checked while the page is open.
//!
//! The four are where Cursio is on this PC (the place that the Mac is told to run), OpenSSH Server running with port 22 let in on a network that Windows calls Private, the Mac's key in the file that sshd reads
//! with the access list that sshd demands, and the two things that a person types on the Mac. What each step finds is `pc_setup`'s (`pc_setup::gather` looks, `pc_setup::steps` judges): this file puts sentences
//! round the verdicts and draws them. The look is made in the background when the page is entered, every `EVERY` while it is open and when `Check again` is pressed, never while the page is drawn.
//!
//! Nothing here changes the PC, and nothing asks for the rights of an administrator: where a step is not right it shows the commands that make it right, in a box, with `Copy`, for the person to paste into a
//! PowerShell that they opened themselves with `Run as administrator`. The page lists on a Windows PC only (`Page::listed`); a scripted run is given a PC to show (`pc_setup::stood_in`).

use super::diagnostics_page::Ink;
use super::*;
use walk::{Action, Change};
use crate::controls::card_kit;
use crate::pc_setup::{self, Facts, Mark, Say, Start, State, Step, Typing, Which, Who};
use gpui_kit::ClipboardItem;
use std::time::Duration;

/// How often the PC is looked at again while the page is open: a person who pastes the commands and comes back finds the step ready without pressing anything.
const EVERY: Duration = Duration::from_secs(15);

const THIS_PC: &str = tr_const!("This PC");
const LOOKING_AT_PC: &str = tr_const!("Looking at this PC\u{2026}");
const ALL_READY: &str = tr_const!("All set. Now add this PC on the Mac.");
const NOT_SURE: &str = tr_const!("Some of this PC could not be checked.");

const CURSIO_TITLE: &str = tr_const!("Where Cursio is");
const CURSIO_ABOUT: &str = tr_const!("The Mac starts Cursio on this PC with this command.");
const SSH_TITLE: &str = tr_const!("OpenSSH Server");
const SSH_ABOUT: &str = tr_const!("The service runs, and the firewall lets the Mac in on port 22.");
const KEY_TITLE: &str = tr_const!("The Mac's key");
const KEY_ABOUT: &str = tr_const!("Lets the Mac in without a password; only administrators may change the file.");
const MAC_TITLE: &str = tr_const!("On the Mac");
const MAC_ABOUT: &str = tr_const!("Type these on the Mac once the three above are ready.");

const PASTE: &str = tr_const!("Paste into a PowerShell opened with Run as administrator:");
const HOST_CAPTION: &str = tr_const!("In the box of Add a computer, on the Computers page:");
const ADDRESS_CAPTION: &str = tr_const!("Or, where the Mac cannot find the name of this PC, its address:");
const COMMAND_CAPTION: &str = tr_const!("In the entry of that Computer in the settings file:");
const WAITING_FOR_LOOK: &str = tr_const!("The name of this PC and the place of Cursio could not be read.");
const DO_PASTE: &str = tr_const!("Paste the commands below into PowerShell as administrator, then check again");
const DO_MEND: &str = tr_const!("Put right what is marked below, then check again");
const DO_LOOK: &str = tr_const!("This could not be read. Check again");

const PC_WORDS: &str = "set up this pc windows computer ssh mac remote check again steps ready checklist reaches over changes nothing";
const CURSIO_WORDS: &str = "set up this pc windows where cursio is command launcher path program computer mac";
const SSH_WORDS: &str = "set up this pc windows openssh server sshd port 22 ssh network private public firewall rule service start boot administrator powershell copy";
const KEY_WORDS: &str = "set up this pc windows key keys authorized administrators file access list icacls public key mac password sshd administrator powershell copy";
const MAC_WORDS: &str = "set up this pc windows on the mac host address user computer name command config settings file add a computer type copy";

/// What the page keeps: what the last look found (none until the first one is in), the look that is out, the timer that looks again, and what was copied since the page was entered.
#[derive(Default)]
pub(super) struct PcSetup {
    pub(super) seen: Option<Facts>,
    reading: Option<Task<()>>,
    polling: Option<Task<()>>,
    copied: Option<Copied>,
    /// The steps that are open once the person has pressed a line (none of them, or some): until they do, the first step that is not ready is open.
    picked: Option<Vec<Which>>,
    /// How each step stood at the look before, and the step that the page pointed to then: what a look is compared with (`walk`).
    states: Vec<(Which, State)>,
    pointed: Option<Which>,
    /// What the last look that changed something changed: the page says it in its summary until another look changes something, or the page is left.
    news: Vec<Change>,
}

/// What a `Copy` button puts on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Copied {
    /// The commands of a step.
    Commands(Which),
    /// A thing to type on the Mac: the host by its name or (`true`) by its address, or the line that says where Cursio is.
    Typed(Typing, bool),
}

impl Copied {
    /// The name that a script presses the button by.
    fn probe(self) -> String {
        match self {
            Copied::Commands(which) => format!("pc-setup-copy-{}", which.name()),
            Copied::Typed(Typing::Host, false) => "pc-setup-copy-host".to_string(),
            Copied::Typed(Typing::Host, true) => "pc-setup-copy-address".to_string(),
            Copied::Typed(Typing::Command, _) => "pc-setup-copy-command".to_string(),
        }
    }
}

fn step_words(which: Which) -> (&'static str, &'static str, &'static str) {
    match which {
        Which::Cursio => (tr!(CURSIO_TITLE), tr!(CURSIO_ABOUT), CURSIO_WORDS),
        Which::OpenSsh => (tr!(SSH_TITLE), tr!(SSH_ABOUT), SSH_WORDS),
        Which::Key => (tr!(KEY_TITLE), tr!(KEY_ABOUT), KEY_WORDS),
        Which::Mac => (tr!(MAC_TITLE), tr!(MAC_ABOUT), MAC_WORDS),
    }
}

fn state_word(state: State) -> &'static str {
    match state {
        State::Looking => tr!("Looking\u{2026}"),
        State::Ready => tr!("Ready"),
        State::Todo => tr!("To do"),
        State::Unsure => tr!("Not sure"),
        State::Waits => tr!("Waiting"),
    }
}

fn state_ink(state: State) -> Ink {
    match state {
        State::Ready => Ink::Good,
        State::Todo => Ink::Care,
        State::Looking | State::Unsure | State::Waits => Ink::Quiet,
    }
}

fn who_word(who: Who) -> &'static str {
    match who {
        Who::Everyone => tr!("Everyone"),
        Who::Users => tr!("Users"),
        Who::AuthenticatedUsers => tr!("Authenticated Users"),
        Who::Other => tr!("another account"),
    }
}

/// What a person is to do about the step that the page points to.
fn action_words(action: Action) -> &'static str {
    match action {
        Action::Paste => tr!(DO_PASTE),
        Action::Mend => tr!(DO_MEND),
        Action::Look => tr!(DO_LOOK),
    }
}

/// What a line of a step says, in words: the sentence, and a second line where there is more to tell.
fn line_words(say: &Say) -> (String, Option<String>) {
    let plain = |words: &'static str| (words.to_string(), None);
    match say {
        Say::CursioAt { path, launcher: true } => (tr!("The launcher of Cursio is here, and follows updates").to_string(), Some(path.clone())),
        Say::CursioAt { path, launcher: false } => (tr!("Cursio runs from this program").to_string(), Some(path.clone())),
        Say::CursioUnknown => plain(tr!("Where Cursio is on this PC could not be read")),
        Say::SshdAbsent => plain(tr!("OpenSSH Server is not installed")),
        Say::SshdStopped => plain(tr!("OpenSSH Server is installed, and stopped")),
        Say::SshdNotAutomatic(Start::Disabled) => plain(tr!("OpenSSH Server runs, but is turned off at start")),
        Say::SshdNotAutomatic(_) => plain(tr!("OpenSSH Server runs, but only starts by hand")),
        Say::SshdRuns => plain(tr!("OpenSSH Server runs, and starts with Windows")),
        Say::SshdUnknown => plain(tr!("OpenSSH Server could not be read")),
        Say::PortAnswers(banner) => (tr_f!("Port 22 answers: {banner}", banner = banner), None),
        Say::PortNotSsh => plain(tr!("Something that is not ssh answers on port 22")),
        Say::PortSilent => (tr!("Nothing answers on port 22").to_string(), Some(tr!("sshd_config may name another port.").to_string())),
        Say::PortUnknown => plain(tr!("Port 22 could not be asked")),
        Say::NetworkPrivate(name) => (tr_f!("This PC is on {name}, a Private network", name = name), None),
        Say::NetworkDomain(name) => (tr_f!("This PC is on {name}, a network of a domain", name = name), None),
        Say::NetworkPublic(name) => (tr_f!("{name} is a Public network, and the firewall does not let ssh in on it", name = name), None),
        Say::NetworkPublicOpen(name) => (tr_f!("This PC is on {name}, a Public network, and the firewall rule lets ssh in on it too", name = name), None),
        Say::NoNetwork => plain(tr!("This PC is not connected to a network")),
        Say::NetworkUnknown => plain(tr!("The networks of this PC could not be read")),
        Say::RuleOpen => plain(tr!("The firewall rule for ssh is on")),
        Say::RuleUnknown => plain(tr!("The firewall rule for ssh could not be read")),
        Say::RuleAbsent => plain(tr!("The firewall has no rule for ssh")),
        Say::RuleOff => plain(tr!("The firewall rule for ssh is turned off")),
        Say::RuleNotFor(pc_setup::Kind::Domain) => plain(tr!("The firewall rule for ssh does not hold for networks of a domain")),
        Say::RuleNotFor(_) => plain(tr!("The firewall rule for ssh does not hold for Private networks")),
        Say::KeyPlace { path, shared: true } => (tr!("The key file of the administrators").to_string(), Some(path.clone())),
        Say::KeyPlace { path, shared: false } => (tr!("The key file of this account").to_string(), Some(path.clone())),
        Say::KeyMissing => plain(tr!("The key file is not there yet")),
        Say::KeyEmpty => plain(tr!("The key file has no key in it")),
        Say::KeyHolds(count) => (tr_n!(*count, "{n} key is in the file", "{n} keys are in the file"), None),
        Say::KeyThere => plain(tr!("The key file is there, and this window may not read it")),
        Say::KeyUnknown => plain(tr!("The key file could not be read")),
        Say::AccessClosed { inferred: false } => plain(tr!("Only administrators and SYSTEM can open the key file")),
        Say::AccessClosed { inferred: true } => (tr!("Only administrators and SYSTEM can open the key file").to_string(), Some(tr!("This window could not open it, which is what the list is for.").to_string())),
        Say::AccessOpen(who) => {
            let mut names: Vec<&str> = Vec::new();
            for one in who.iter().map(|one| who_word(*one)) {
                if !names.contains(&one) {
                    names.push(one);
                }
            }
            (tr!("Other accounts can open the key file, and sshd refuses a file like that").to_string(), (!names.is_empty()).then(|| names.join(", ")))
        }
        Say::AccessUnknown => plain(tr!("Who can open the key file could not be read")),
    }
}

impl SettingsView {
    /// The steps, from what the last look found (or the four that say they are looking), and the line that sums them up.
    fn pc_setup_plan(&self) -> (Vec<Step>, (String, Ink)) {
        let steps = match &self.pc_setup.seen {
            Some(facts) => pc_setup::steps(facts),
            None => pc_setup::looking(),
        };
        let summary = if steps.iter().all(|step| step.state == State::Looking) {
            (tr!(LOOKING_AT_PC).to_string(), Ink::Quiet)
        } else if let Some(news) = self.pc_setup_news(&steps) {
            news
        } else if steps.iter().all(|step| step.state == State::Ready) {
            (tr!(ALL_READY).to_string(), Ink::Good)
        } else {
            match steps.iter().filter(|step| step.state == State::Todo).count() {
                0 => (tr!(NOT_SURE).to_string(), Ink::Quiet),
                todo => (tr_n!(todo, "{n} step needs something from you", "{n} steps need something from you"), Ink::Care),
            }
        };
        (steps, summary)
    }

    fn pc_setup_ink(&self, ink: Ink) -> Hsla {
        match ink {
            Ink::Quiet => self.theme.text_dim,
            Ink::Good => self.theme.ok,
            Ink::Care => self.theme.warn,
        }
    }

    /// Looks at this PC, out of the way of the window, when no look is out; what came is shown when it differs from what was shown. A test is not given a look (it would read the PC it runs on): it says
    /// what the look found (`pc_setup_found`).
    pub(super) fn pc_setup_look(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) || self.pc_setup.reading.is_some() {
            return;
        }
        self.pc_setup.reading = Some(cx.spawn(async move |this, cx| {
            let facts = cx.background_executor().spawn(async move { pc_setup::gather() }).await;
            let _ = this.update(cx, |this, cx| {
                this.pc_setup.reading = None;
                this.pc_setup_took(facts, cx);
            });
        }));
        cx.notify();
    }

    /// What a look found is taken: shown when it differs from what was shown, and compared with the look before. A step that is confirmed ready moves the page on to the next one that is
    /// not, and a step that was ready and is not any more takes the page back to it: the step that the page points to is open then, whatever was open before.
    fn pc_setup_took(&mut self, facts: Facts, cx: &mut Context<Self>) {
        let steps = pc_setup::steps(&facts);
        if self.pc_setup.seen.as_ref() != Some(&facts) {
            self.pc_setup.seen = Some(facts);
        }
        let changes = walk::changes(&self.pc_setup.states, &steps);
        if !changes.is_empty() {
            self.pc_setup.news = changes;
        }
        let pointed = walk::first_incomplete(&steps);
        if pointed != self.pc_setup.pointed {
            self.pc_setup.picked = None;
        }
        self.pc_setup.pointed = pointed;
        self.pc_setup.states = walk::states(&steps);
        cx.notify();
    }

    /// What the last look that changed something says, for the line that sums the page up: a step that is not ready any more first, since it is what a person has to see to, and
    /// otherwise the step that was confirmed, with the one that is next.
    fn pc_setup_news(&self, steps: &[Step]) -> Option<(String, Ink)> {
        let title = |which| step_words(which).0;
        if let Some(Change::Undone(which, _)) = self.pc_setup.news.iter().find(|change| matches!(change, Change::Undone(..))) {
            return Some((tr_f!("{step}: not ready any more", step = title(*which)), Ink::Care));
        }
        let done = self.pc_setup.news.iter().rev().find_map(|change| match change {
            Change::Done(which) => Some(*which),
            Change::Undone(..) => None,
        })?;
        let next = walk::first_incomplete(steps)?;
        Some((tr_f!("{step}: ready. Next: {next}", step = title(done), next = title(next)), Ink::Good))
    }

    /// Looks now and again every `EVERY` while this page is the open one; the timer is let go of when the page is left, and what was copied is forgotten with it.
    pub(super) fn sync_pc_setup_polling(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::PcSetup {
            self.pc_setup.polling = None;
            self.pc_setup.copied = None;
            self.pc_setup.picked = None;
            self.pc_setup.news.clear();
            return;
        }
        self.pc_setup_look(cx);
        if self.pc_setup.polling.is_none() {
            self.pc_setup.polling = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(EVERY).await;
                    let keep_going = this.update(cx, |this, cx| {
                        if this.page != Page::PcSetup {
                            this.pc_setup.polling = None;
                            return false;
                        }
                        this.pc_setup_look(cx);
                        true
                    });
                    if !keep_going.unwrap_or(false) {
                        break;
                    }
                }
            }));
        }
    }

    /// The test says what the look found.
    #[cfg(test)]
    pub(super) fn pc_setup_found(&mut self, facts: Facts, cx: &mut Context<Self>) {
        self.pc_setup_took(facts, cx);
    }

    /// A `Copy` button was pressed: the text that it stands for, as the page shows it now, goes on the clipboard.
    fn pc_setup_copy(&mut self, copied: Copied, cx: &mut Context<Self>) {
        let (steps, _) = self.pc_setup_plan();
        let text = match copied {
            Copied::Commands(which) => steps.iter().find(|step| step.which == which).and_then(|step| step.commands.clone()),
            Copied::Typed(what, by_address) => steps
                .iter()
                .flat_map(|step| &step.typed)
                .find(|typed| typed.what == what)
                .and_then(|typed| if by_address { typed.address.clone() } else { Some(typed.text.clone()) }),
        };
        let Some(text) = text else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.pc_setup.copied = Some(copied);
        cx.notify();
    }

    /// The items of the page: ONE card of five lines, the PC (how it stands, and the button that looks again) and the four steps with how each stands; what a step found and the commands that
    /// mend it stand under its line while it is open. The step that has something to do is open until the person presses another.
    pub(super) fn pc_setup_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let (steps, summary) = self.pc_setup_plan();
        let theme = self.theme;
        let again = named(
            widgets::button(
                "pc-setup-check-again",
                if self.pc_setup.reading.is_some() { tr!("Looking\u{2026}") } else { tr!("Check again") },
                Kind::Secondary,
                theme,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pc_setup_look(cx))),
            || "pc-setup-check-again".to_string(),
        );
        let this_pc = match self.row_told(tr!(THIS_PC), Some((SharedString::from(calm::cut_hint(&summary.0)), self.pc_setup_ink(summary.1))), PC_WORDS, again) {
            Item::Row(row) => Item::Row(super::Row { calm: true, ..row }),
            other => other,
        };
        let open = self.pc_setup_open(&steps);
        let this = cx.entity();
        let mut lines = vec![calm::ListLine::new(this_pc).probe("pc-setup-summary")];
        for step in &steps {
            let (title, about, words) = step_words(step.which);
            let which = step.which;
            let shown = open.contains(&which);
            let stem = format!("pc-step-{}", which.name());
            let state = named(
                div().flex_none().text_size(px(13.0)).text_color(self.pc_setup_ink(state_ink(step.state))).child(SharedString::from(state_word(step.state))),
                {
                    let name = format!("{stem}-state");
                    move || name
                },
            );
            let control = div()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .child(state)
                .child(glyph(if shown { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_dim));
            let flip: Flip = {
                let this = this.clone();
                Rc::new(move |_: &ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| this.update(cx, |this, cx| this.pc_setup_toggle(which, cx)))
            };
            // The step that the page points to says what to do, in the accent and under its title; the others say what they are about, quietly.
            let told = match (walk::first_incomplete(&steps) == Some(which)).then(|| walk::action_of(step)).flatten() {
                Some(action) => (SharedString::from(action_words(action)), theme.accent),
                None => (SharedString::from(about), theme.text_dim),
            };
            let row = match self.row_told(title, Some(told), words, control) {
                Item::Row(row) => Item::Row(super::Row { calm: true, flip: Some(flip), ..row }),
                other => other,
            };
            lines.push(calm::ListLine::new(row).probe(stem).under(shown.then(|| self.pc_setup_detail(step, cx).into_any_element())));
        }
        let mut items = vec![self.calm_list(tr!(THIS_PC), PC_WORDS, lines)];
        // The four steps are drawn inside that card, so the search is told of them as of rows it can go to.
        items.extend(steps.iter().map(|step| {
            let (title, _about, _words) = step_words(step.which);
            Item::Within { title, #[cfg(test)] detail: _about.to_string(), #[cfg(test)] words: _words }
        }));
        items
    }

    /// The steps that are open: the ones the person has left open, or, until they press a line, the first that is not ready.
    fn pc_setup_open(&self, steps: &[Step]) -> Vec<Which> {
        match &self.pc_setup.picked {
            Some(picked) => picked.clone(),
            None => walk::first_incomplete(steps).into_iter().collect(),
        }
    }

    /// A press on the line of a step: it opens, or, where it was open, shuts; the others stay as they are.
    fn pc_setup_toggle(&mut self, which: Which, cx: &mut Context<Self>) {
        let (steps, _) = self.pc_setup_plan();
        let mut open = self.pc_setup_open(&steps);
        match open.iter().position(|one| *one == which) {
            Some(at) => {
                open.remove(at);
            }
            None => open.push(which),
        }
        self.pc_setup.picked = Some(open);
        cx.notify();
    }

    /// What a search looks through on this page, which must be what `searchable(items)` makes of the page's items.
    pub(super) fn pc_setup_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let (steps, _) = self.pc_setup_plan();
        let mut rows = vec![(tr!(THIS_PC), String::new(), PC_WORDS, None)];
        rows.extend(steps.iter().map(|step| {
            let (title, about, words) = step_words(step.which);
            (title, about.to_string(), words, None)
        }));
        rows
    }

    /// What the page says, for tests and scripts: how each step stands and the facts that its lines say, the commands that it offers and the things to type.
    pub(super) fn pc_setup_describe(&self) -> String {
        if self.page != Page::PcSetup {
            return String::new();
        }
        let (steps, _) = self.pc_setup_plan();
        let mut out = format!("  pc-setup: {}\n", steps.iter().map(|step| format!("{} {}", step.which.name(), step.state.name())).collect::<Vec<_>>().join("; "));
        if let Some(next) = walk::first_incomplete(&steps) {
            out.push_str(&format!("  pc-setup next: {}\n", next.name()));
        }
        for change in &self.pc_setup.news {
            match change {
                Change::Done(which) => out.push_str(&format!("  pc-setup news: {} done\n", which.name())),
                Change::Undone(which, state) => out.push_str(&format!("  pc-setup news: {} undone, now {}\n", which.name(), state.name())),
            }
        }
        for step in &steps {
            let name = step.which.name();
            if !step.lines.is_empty() {
                out.push_str(&format!("  pc-setup {name}: {}\n", step.lines.iter().map(|line| line.say.code()).collect::<Vec<_>>().join(", ")));
            }
            for command in step.commands.iter().flat_map(|commands| commands.lines()) {
                out.push_str(&format!("  pc-setup {name} command: {command}\n"));
            }
            for typed in &step.typed {
                out.push_str(&format!("  pc-setup {name} type: {}\n", typed.text));
                if let Some(address) = &typed.address {
                    out.push_str(&format!("  pc-setup {name} type by address: {address}\n"));
                }
            }
        }
        if let Some(copied) = self.pc_setup.copied {
            out.push_str(&format!("  pc-setup copied: {}\n", copied.probe()));
        }
        out
    }

    /// What stands under the line of an open step: a line for each thing that was checked, and what is to be pasted or typed.
    fn pc_setup_detail(&self, step: &Step, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let stem = format!("pc-step-{}", step.which.name());
        let mut rows: Vec<AnyElement> = step.lines.iter().enumerate().map(|(place, line)| self.pc_setup_line(&stem, place, line)).collect();
        if let Some(commands) = &step.commands {
            rows.push(self.pc_setup_commands(step.which, commands, cx));
        }
        rows.extend(self.pc_setup_typed(step, cx));
        if step.which == Which::Mac && step.typed.is_empty() && step.state == State::Unsure {
            rows.push(self.pc_setup_caption(tr!(WAITING_FOR_LOOK)));
        }
        // A step that is not ready has its own way to look again, under what it found and what to paste: the person who pasted the commands stays where they are.
        if walk::action_of(step).is_some() {
            rows.push(self.pc_setup_retry(step.which, cx));
        }
        named(
            div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .px(px(controls::MD))
                .pb(px(controls::MD))
                .children(card_kit::between(rows, |_| card_kit::hairline(&theme, Tone::Card, 0.0).into_any_element())),
            move || format!("{stem}-detail"),
        )
    }

    /// One thing that was checked: a dot that says how it stands, the sentence, and a second line where there is one.
    fn pc_setup_line(&self, stem: &str, place: usize, line: &pc_setup::Line) -> AnyElement {
        let theme = self.theme;
        let dot = match line.mark {
            Mark::Good => theme.done,
            Mark::Care => theme.waiting,
            Mark::Unsure | Mark::Quiet => theme.text_faint,
        };
        let (title, note) = line_words(&line.say);
        let mut row = card_kit::Row::new(card_kit::Lead::Dot(dot), title).parts(format!("{stem}-line-{place}"));
        if let Some(note) = note {
            row = row.note(note).note_name(format!("{stem}-line-{place}-note"));
        }
        let code = line.say.code();
        named(div().w_full().child(row.build(&theme)), move || format!("pc-line-{code}")).into_any_element()
    }

    /// `Check again` under a step that is not ready, with the word that the page looks again by itself.
    fn pc_setup_retry(&self, which: Which, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let name = format!("pc-step-{}-check-again", which.name());
        let looking = self.pc_setup.reading.is_some();
        let button = named(
            card_kit::row_button(SharedString::from(name.clone()), if looking { tr!("Looking\u{2026}") } else { tr!("Check again") }, Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pc_setup_look(cx))),
            {
                let name = name.clone();
                move || name
            },
        );
        let again = tr_f!("Looks again by itself every {time}", time = crate::elapsed::span(EVERY.as_secs()));
        div()
            .w_full()
            .py(px(controls::SM))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .child(div().flex_1().min_w_0().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_dim).child(SharedString::from(again)))
            .child(div().flex_none().child(button))
            .into_any_element()
    }

    /// A line of words in the quiet ink, as the caption of a box.
    fn pc_setup_caption(&self, words: &'static str) -> AnyElement {
        div().w_full().py(px(controls::SM)).text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(self.theme.text_dim).child(words).into_any_element()
    }

    /// The box of a step's commands with its `Copy`, under the line that says what to paste them into, and, where the Mac's key is to be put in, the line that says what to put in its place.
    fn pc_setup_commands(&self, which: Which, commands: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut column = div().w_full().flex().flex_col().gap(px(controls::SM)).py(px(controls::SM));
        column = column.child(div().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_dim).child(tr!(PASTE)));
        column = column.child(self.pc_setup_well(commands.lines().map(str::to_string).collect(), Copied::Commands(which), cx));
        if commands.contains(pc_setup::KEY_PLACEHOLDER) {
            let hint = tr_f!("Put the line that `cat ~/.ssh/id_ed25519.pub` prints on the Mac where {word} stands, before you press Enter.", word = pc_setup::KEY_PLACEHOLDER);
            column = column.child(div().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_dim).child(SharedString::from(hint)));
        }
        column.into_any_element()
    }

    /// The things to type on the Mac, each in a box with its `Copy` under the line that says where it goes.
    fn pc_setup_typed(&self, step: &Step, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut rows = Vec::new();
        let caption = |words: &'static str| div().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_dim).child(words);
        for typed in &step.typed {
            let column = |caption: Div, well: AnyElement| div().w_full().flex().flex_col().gap(px(controls::SM)).py(px(controls::SM)).child(caption).child(well).into_any_element();
            match typed.what {
                Typing::Host => {
                    rows.push(column(caption(tr!(HOST_CAPTION)), self.pc_setup_well(vec![typed.text.clone()], Copied::Typed(Typing::Host, false), cx)));
                    if let Some(address) = &typed.address {
                        rows.push(column(caption(tr!(ADDRESS_CAPTION)), self.pc_setup_well(vec![address.clone()], Copied::Typed(Typing::Host, true), cx)));
                    }
                }
                Typing::Command => rows.push(column(caption(tr!(COMMAND_CAPTION)), self.pc_setup_well(vec![typed.text.clone()], Copied::Typed(Typing::Command, false), cx))),
            }
        }
        rows
    }

    /// A box of text in the mono face with the button that copies it at its right end: what is to be pasted or typed is seen before it is copied.
    fn pc_setup_well(&self, lines: Vec<String>, copy: Copied, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let name = copy.probe();
        let said = if self.pc_setup.copied == Some(copy) { tr!("Copied") } else { tr!("Copy") };
        let button = named(
            card_kit::row_button(SharedString::from(name.clone()), said, Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pc_setup_copy(copy, cx))),
            {
                let name = name.clone();
                move || name
            },
        );
        let text = div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).children(lines.into_iter().map(|line| {
            div().min_w_0().font_family(mono.clone()).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text).child(SharedString::from(line))
        }));
        named(card_kit::block(&theme, Tone::Card).flex_row().items_start().child(text).child(div().flex_none().child(button)), move || format!("{name}-well")).into_any_element()
    }
}

mod walk;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod walk_tests;
