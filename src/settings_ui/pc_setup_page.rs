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
use crate::controls::card_kit;
use crate::pc_setup::{self, Facts, Mark, Say, Start, State, Step, Typing, Which, Who};
use gpui_kit::ClipboardItem;
use std::time::Duration;
use crate::design::{Form, Shaped};

/// How often the PC is looked at again while the page is open: a person who pastes the commands and comes back finds the step ready without pressing anything.
const EVERY: Duration = Duration::from_secs(15);

const INTRO: &str = tr_const!(
    "Your Mac reaches this PC over ssh, so four things have to be right here, and each is checked while this page is open. What is missing comes as commands to copy into a PowerShell that you open yourself with Run as administrator. Cursio changes nothing on this PC."
);
const THIS_PC: &str = tr_const!("This PC");
const LOOKING_AT_PC: &str = tr_const!("Looking at this PC\u{2026}");
const ALL_READY: &str = tr_const!("All four steps are ready: add this PC on the Mac with the two things of step 4.");
const NOT_SURE: &str = tr_const!("Some of this PC could not be checked.");

const CURSIO_TITLE: &str = tr_const!("Where Cursio is");
const CURSIO_ABOUT: &str = tr_const!("The Mac starts Cursio on this PC with this command.");
const SSH_TITLE: &str = tr_const!("OpenSSH Server and port 22");
const SSH_ABOUT: &str = tr_const!("The Mac gets in over ssh: the service has to run, and the firewall has to let it in on the network of this PC.");
const KEY_TITLE: &str = tr_const!("The Mac's key");
const KEY_ABOUT: &str = tr_const!("The key lets the Mac in without a password, and only administrators may touch the file it is in.");
const MAC_TITLE: &str = tr_const!("On the Mac");
const MAC_ABOUT: &str = tr_const!("Type these two things on the Mac once steps 1 to 3 are ready.");

const PASTE: &str = tr_const!("Paste into a PowerShell opened with Run as administrator:");
const HOST_CAPTION: &str = tr_const!("In the box of Add a computer, on the Computers page:");
const ADDRESS_CAPTION: &str = tr_const!("Or, where the Mac cannot find the name of this PC, its address:");
const COMMAND_CAPTION: &str = tr_const!("In the config file (Open config file, at the left), in the entry of that Computer:");
const WAITING_FOR_LOOK: &str = tr_const!("The name of this PC and the place of Cursio could not be read, so there is nothing to type yet.");

const PC_WORDS: &str = "set up this pc windows computer ssh mac remote check again steps ready checklist";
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
                if this.pc_setup.seen.as_ref() != Some(&facts) {
                    this.pc_setup.seen = Some(facts);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Looks now and again every `EVERY` while this page is the open one; the timer is let go of when the page is left, and what was copied is forgotten with it.
    pub(super) fn sync_pc_setup_polling(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::PcSetup {
            self.pc_setup.polling = None;
            self.pc_setup.copied = None;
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
        self.pc_setup.seen = Some(facts);
        cx.notify();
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

    /// The items of the page: what the page is for, a line that sums up how the PC stands with the button that looks again, and a card for each of the four steps.
    pub(super) fn pc_setup_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let (steps, summary) = self.pc_setup_plan();
        let again = named(
            widgets::button(
                "pc-setup-check-again",
                if self.pc_setup.reading.is_some() { tr!("Looking\u{2026}") } else { tr!("Check again") },
                Kind::Secondary,
                self.theme,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pc_setup_look(cx))),
            || "pc-setup-check-again".to_string(),
        );
        let theme = self.theme;
        let head = card_kit::Row::new(card_kit::Lead::Nothing, tr!(THIS_PC)).note(SharedString::from(summary.0)).note_ink(self.pc_setup_ink(summary.1)).tail(again).parts("pc-setup-summary");
        let summary_card = named(controls::settings_card(&theme).p(px(controls::MD)).child(head.build(&theme)), || "pc-setup-summary".to_string());
        let mut items = vec![Item::About(tr!(INTRO)), Item::Card { label: tr!(THIS_PC), words: PC_WORDS, body: summary_card.into_any_element() }];
        for (at, step) in steps.iter().enumerate() {
            let (title, _, words) = step_words(step.which);
            items.push(Item::Card { label: title, words, body: self.pc_setup_card(at, step, cx).into_any_element() });
        }
        items
    }

    /// What a search looks through on this page, which must be what `searchable(items)` makes of the page's items.
    pub(super) fn pc_setup_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let (steps, _) = self.pc_setup_plan();
        let mut rows = vec![(tr!(THIS_PC), String::new(), PC_WORDS, None)];
        rows.extend(steps.iter().map(|step| {
            let (title, _, words) = step_words(step.which);
            (title, String::new(), words, None)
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

    /// The round mark at the head of a step: its number, or a check where it is ready and a sign where something is to be done.
    fn pc_setup_badge(&self, at: usize, state: State) -> Div {
        let theme = self.theme;
        let badge = div().size(px(controls::ICON_LARGE)).flex_none().flex().items_center().justify_center().shaped(Form::Round).text_size(px(11.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD);
        match state {
            State::Ready => badge.bg(theme.ok).child(glyph(assets::CHECK, controls::ICON_SMALL, theme.on_fill)),
            State::Todo => badge.bg(theme.waiting).child(glyph(assets::ALERT, controls::ICON_SMALL, theme.on_fill)),
            State::Looking | State::Unsure | State::Waits => badge.tone(&theme, Tone::Sunken).text_color(theme.text_faint).child((at + 1).to_string()),
        }
    }

    /// The card of one step: its head (number, name, what it is for and how it stands), a line for each thing that was checked, and what is to be pasted or typed.
    fn pc_setup_card(&self, at: usize, step: &Step, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let stem = format!("pc-step-{}", step.which.name());
        let (title, about, _) = step_words(step.which);
        let state = named(
            div()
                .flex_none()
                .text_size(px(card_kit::NOTE))
                .line_height(px(card_kit::NOTE_LINE))
                .text_color(self.pc_setup_ink(state_ink(step.state)))
                .child(SharedString::from(state_word(step.state))),
            {
                let name = format!("{stem}-state");
                move || name
            },
        );
        let mark = self.pc_setup_badge(at, step.state).into_any_element();
        let head = card_kit::Row::new(card_kit::Lead::Mark(mark), title).note(about).tail(state).parts(format!("{stem}-head"));
        let mut rows: Vec<AnyElement> = step.lines.iter().enumerate().map(|(place, line)| self.pc_setup_line(&stem, place, line)).collect();
        if let Some(commands) = &step.commands {
            rows.push(self.pc_setup_commands(step.which, commands, cx));
        }
        rows.extend(self.pc_setup_typed(step, cx));
        if step.which == Which::Mac && step.typed.is_empty() && step.state == State::Unsure {
            rows.push(self.pc_setup_caption(tr!(WAITING_FOR_LOOK)));
        }
        let mut body = div().w_full().flex().flex_col().child(head.build(&theme));
        if !rows.is_empty() {
            body = body.child(card_kit::hairline(&theme, Tone::Card, 0.0)).children(card_kit::between(rows, |_| card_kit::hairline(&theme, Tone::Card, controls::MD).into_any_element()));
        }
        controls::settings_card(&theme).p(px(controls::MD)).child(named(body, move || stem))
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

#[cfg(test)]
mod tests;
