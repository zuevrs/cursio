//! The computers whose shells the window shows: this Mac, and any others
//! reached over ssh. Each is one chip in the bar; the one in front says whose
//! tabs are below it.

use crate::assets;
use crate::design::{self, Lit, Surface as _, Tone};
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use crate::sidebar::Row;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, Hsla, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, svg,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use crate::design::{Form, Shaped};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// ssh is being asked to reach the machine.
    Connecting,
    Ready,
    /// It could not be reached; the window says why.
    Failed,
    /// The connection dropped after it had been made, and the window is picking it up again: this is the number of
    /// the try that is being made.
    Reconnecting(u32),
    /// The connection dropped, and no number of tries mends it: a person has to do something first (the words are
    /// what, in two or three words). Cursio tries again when it is asked to.
    Stuck(&'static str),
}

/// What the chip of a computer shows of how the conversation with it stands.
pub fn status_of(link: &crate::session::Condition) -> Status {
    use crate::session::Condition;
    match link {
        Condition::Up => Status::Ready,
        Condition::Mending { tries } => Status::Reconnecting(*tries),
        Condition::Stuck { short, .. } => Status::Stuck(short),
    }
}

/// How loud the sign of a computer that cannot be reached is, which is the colour it takes: the same two that the chip of the bar
/// uses for the same states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// A person has to do something: it could not be reached, or no waiting will mend it.
    Danger,
    /// It is down for now and the window is picking it up again by itself.
    Warn,
}

impl Severity {
    /// The ink of the sign. A mark that stands on the sidebar, so the pair that is read as words there (`danger` and `warn`) and not
    /// the bright ones of a dot (`waiting`).
    pub fn ink(self, theme: &Theme) -> Hsla {
        match self {
            Severity::Danger => theme.danger,
            Severity::Warn => theme.warn,
        }
    }
}

/// What stands first in the row of a computer in the vertical list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    /// The computer's own icon, quiet: a server, or the laptop for this Mac.
    Own,
    /// The alert sign where the icon would be, so that a computer that cannot be reached is read at a glance and not from a dot at
    /// the far end of the row.
    Alert(Severity),
}

/// What leads the row of a computer that stands in `status`. A computer over ssh that is down says so with the sign in place of its
/// icon; one that is being reached, or is ready, keeps its icon. This Mac has no link to lose, so it keeps its icon whatever it is told.
pub fn lead_of(status: Status, remote: bool) -> Lead {
    if !remote {
        return Lead::Own;
    }
    match status {
        Status::Failed | Status::Stuck(_) => Lead::Alert(Severity::Danger),
        Status::Reconnecting(_) => Lead::Alert(Severity::Warn),
        Status::Connecting | Status::Ready => Lead::Own,
    }
}

#[derive(Clone, Debug)]
pub struct Chip {
    pub name: SharedString,
    /// What ssh is told to connect to; `None` for this Mac.
    pub host: Option<SharedString>,
    pub status: Status,
    /// How many panes rang, or finished, while nobody was looking.
    pub attention: usize,
}

impl Chip {
    pub fn is_remote(&self) -> bool {
        self.host.is_some()
    }

    /// What the chip is called where a person reads it: a computer over ssh by its name, and this Mac by `this_mac`, the word that the list of
    /// tabs and the Computers page use for it (`sidebar::this_mac_label`: the name from `this_mac_name`, `This Mac` while there is none), so that
    /// the bar, the palette and the list say one word. `name` stays what scripts and the tabs of a computer find the chip by, and is the system's
    /// own name for this Mac, which is what the network says that day.
    pub fn shown(&self, this_mac: &str) -> SharedString {
        if self.is_remote() { self.name.clone() } else { SharedString::from(this_mac.to_string()) }
    }
}

/// A machine the config knows, whether or not it is open.
#[derive(Clone, Debug)]
pub struct Known {
    pub name: SharedString,
    pub host: SharedString,
}

pub enum MachinesEvent {
    /// The chip at this position was picked.
    Selected(usize),
    /// The chip at this position was closed: the connection ends, the
    /// programs on that machine carry on.
    Closed(usize),
    /// The list of machines was asked for.
    Browse,
    /// The computer at this position is to be tried again now, whatever the pause.
    Reconnect(usize),
    /// A row of the computer at this position was pressed in the list of tabs: that computer comes to the front and the tab with this
    /// number is gone to (`build131_tab_list_computers_and_eye`: the list has the rows of every computer under its heading).
    OpenTab { machine: usize, tab: u64 },
    /// The computer at this position is to be logged in to by hand: the line that does it is typed into a new Terminal tab of this Mac, where ssh
    /// can ask what it needs (`b3339`, the menu of a computer's heading).
    SetUp(usize),
    /// The card of what ssh asks while the computer at this position is reached is to be shown again: it was put away, and the menu of the heading says that it waits.
    Answer(usize),
    /// The computer at `ix` is to be logged in to by hand for ONE forward of it that was refused a login (the one that listens on `local` here and goes to `remote` there): the line is typed into a new Terminal
    /// tab as `SetUp` has it typed, and the end of its command asks that forward to try now and nothing else.
    SetUpForward { ix: usize, local: u16, remote: u16 },
}

impl EventEmitter<MachinesEvent> for Machines {}

pub struct Machines {
    pub chips: Vec<Chip>,
    pub active: usize,
    /// Every machine of the config, open or not.
    pub known: Vec<Known>,
    /// The computers that are up and have not answered for a few seconds (`session::News::Quiet`): their chip says so and offers
    /// `Retry now`. It is no `Status`: a quiet link is a link that is up, and what asks for `Status::Ready` still finds it so.
    pub quiet: Vec<SharedString>,
    /// The tabs of each computer that is not in front, as its own window last told them (`Shell::publish_far_tabs`), for the list of tabs to
    /// draw them under that computer's heading (`build131_tab_list_computers_and_eye`, b754). The window that is in front is the one that draws
    /// the list, and it knows its own tabs; every other window is held live by the shell, so what it tells here is as new as what it knows.
    /// Nothing is asked of a computer to fill it. A computer with no window (still being reached, or it could not be) has none.
    tabs: HashMap<String, Arc<Vec<Row>>>,
    /// The computers whose heading is folded in the list of tabs: their rows are put away but what waits. The fold is the list's, shared by every window: each computer's
    /// window keeps a fold of its own for its projects, and a computer's fold that went with the window in front would change with it. It is kept with the layout of this Mac's
    /// window by the computer's name (`State::computers_folded`; `folded_names` and `restore_folds`), as the folds of the Sessions' groups are.
    folded: Vec<SharedString>,
    /// The computers that could not be reached the first time because ssh has to ask something of a person (`Needs::asks_by_hand`: a login, a host
    /// key that was never trusted). Their status is `Failed`, which says nothing of why, and the menu of the heading offers the one thing that mends
    /// those: the ssh line, typed into a Terminal tab (`b3339`). In memory, by name.
    by_hand: Vec<SharedString>,
    /// The computers whose button of a new try was pressed a moment ago and whose row still says so (`RETRY_SHOWN`). In memory, by name.
    retrying: Vec<Retry>,
    /// The computers that ssh is asking something of while they are reached (`ssh_ask`): the window has a card for the question, its heading says that
    /// it waits and its menu has a row that brings the card back. In memory, by name.
    asking: Vec<SharedString>,
    /// What ssh said when a computer could not be reached the first time, as the shell worded it (`remote::told`): the heading of the list says why from it in two or three words, and the
    /// popover that the heading opens shows it. Kept for as long as the computer stays unreached and dropped when it is reached. In memory, by name.
    told: Vec<(SharedString, SharedString)>,
}

/// How long the row of a computer says that a new try is being made after the button was pressed, whatever the try comes to and however soon: a try that is
/// over before it could be read is a button that seems to have done nothing, and the answer of a refusal comes in a few hundred milliseconds.
pub const RETRY_SHOWN: Duration = Duration::from_millis(1500);

/// A press of the button of a new try whose time of being shown is not over.
struct Retry {
    name: SharedString,
    /// What the computer stood in when the button was pressed: the row goes back to it if the shell says nothing in the time.
    before: Status,
    /// What the shell said of the computer since, the last of it: it is what the row says when the time is over, and what the row says in the time too when it is that the
    /// computer is being reached (the number of the try is the shell's).
    said: Option<Status>,
}

/// What the chip of a computer that does not answer says, and what its button is called.
pub const NO_ANSWER_CHIP: &str = tr_const!("No answer");
pub const RETRY_NOW: &str = tr_const!("Retry now");

impl Machines {
    pub fn new(this_mac: String, known: Vec<Known>) -> Self {
        Machines {
            chips: vec![Chip {
                name: SharedString::from(this_mac),
                host: None,
                status: Status::Ready,
                attention: 0,
            }],
            active: 0,
            known,
            quiet: Vec::new(),
            tabs: HashMap::new(),
            folded: Vec::new(),
            by_hand: Vec::new(),
            retrying: Vec::new(),
            asking: Vec::new(),
            told: Vec::new(),
        }
    }

    /// The rows of the tabs of the computer called `name` as its window last told them: none for the computer in front (its window draws its own) and
    /// for one with no window.
    pub fn tabs_of(&self, name: &str) -> Arc<Vec<Row>> {
        self.tabs.get(name).cloned().unwrap_or_default()
    }

    /// The window of the computer called `name` tells its rows. The list is drawn again only when they are not what was told before.
    pub fn set_tabs(&mut self, name: &str, rows: Vec<Row>, cx: &mut Context<Self>) {
        let same = match self.tabs.get(name) {
            Some(held) => **held == rows,
            None => rows.is_empty(),
        };
        if same {
            return;
        }
        if rows.is_empty() {
            self.tabs.remove(name);
        } else {
            self.tabs.insert(name.to_string(), Arc::new(rows));
        }
        cx.notify();
    }

    /// Whether the heading of the computer called `name` is folded in the list of tabs.
    pub fn is_folded(&self, name: &str) -> bool {
        self.folded.iter().any(|folded| folded.as_ref() == name)
    }

    /// A press on the fold of the heading of the computer at `ix`: its rows are put away but what waits, or, pressed again, are all listed.
    pub fn toggle_fold(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(name) = self.chips.get(ix).map(|chip| chip.name.clone()) else { return };
        if self.is_folded(name.as_ref()) {
            self.folded.retain(|folded| *folded != name);
        } else {
            self.folded.push(name);
        }
        cx.notify();
    }

    /// The computers whose heading is folded, by name and in the order they were folded, for the layout (`State::computers_folded`). A computer that has no heading to fold any more, named by no
    /// `[[machine]]` of the config and not open, is left out: its fold leaves no row in the file.
    pub fn folded_names(&self) -> Vec<String> {
        self.folded.iter().filter(|name| self.has_a_heading(name.as_ref())).map(|name| name.to_string()).collect()
    }

    /// The folds that the layout kept come back, for the names that are computers' now: a name that the config has taken out since is let go, and a heading that is folded already stays so. The list is
    /// drawn again only when a fold was added.
    pub fn restore_folds(&mut self, names: &[String], cx: &mut Context<Self>) {
        let before = self.folded.len();
        for name in names {
            if self.has_a_heading(name) && !self.is_folded(name) {
                self.folded.push(SharedString::from(name.clone()));
            }
        }
        if self.folded.len() != before {
            cx.notify();
        }
    }

    /// Whether the list has a heading for a computer called `name`: this Mac, a computer that is open, or one that the config names (its heading is there before it is reached).
    fn has_a_heading(&self, name: &str) -> bool {
        self.chips.iter().any(|chip| chip.name.as_ref() == name) || self.known.iter().any(|known| known.name.as_ref() == name)
    }

    /// A row of the computer at `ix` was pressed: the shell brings that computer to the front and goes to the tab with this number.
    pub fn open_tab(&mut self, ix: usize, tab: u64, cx: &mut Context<Self>) {
        if ix < self.chips.len() {
            cx.emit(MachinesEvent::OpenTab { machine: ix, tab });
        }
    }

    /// Whether the computer called `name` is up and has not answered for a few seconds.
    pub fn is_quiet(&self, name: &str) -> bool {
        self.quiet.iter().any(|quiet| quiet.as_ref() == name)
    }

    /// The computer called `name` has not answered for a few seconds, or has answered again.
    pub fn set_quiet(&mut self, name: &str, quiet: bool, cx: &mut Context<Self>) {
        if self.is_quiet(name) == quiet {
            return;
        }
        if quiet {
            self.quiet.push(SharedString::from(name.to_string()));
        } else {
            self.quiet.retain(|held| held.as_ref() != name);
        }
        cx.notify();
    }

    /// Whether the computer called `name` could not be reached because ssh has to ask a person something (a login, a host key never trusted).
    pub fn is_by_hand(&self, name: &str) -> bool {
        self.by_hand.iter().any(|held| held.as_ref() == name)
    }

    /// The shell says why the computer called `name` could not be reached, or that it was reached.
    pub fn set_by_hand(&mut self, name: &str, by_hand: bool, cx: &mut Context<Self>) {
        if self.is_by_hand(name) == by_hand {
            return;
        }
        if by_hand {
            self.by_hand.push(SharedString::from(name.to_string()));
        } else {
            self.by_hand.retain(|held| held.as_ref() != name);
        }
        cx.notify();
    }

    /// What ssh said when the computer called `name` could not be reached, for as long as it stays so.
    pub fn told_of(&self, name: &str) -> Option<SharedString> {
        self.told.iter().find(|(held, _)| held.as_ref() == name).map(|(_, said)| said.clone())
    }

    /// The shell says what ssh said when the computer called `name` could not be reached, or (`None`) that it was reached. The list is drawn again only when it is not what was said before.
    pub fn set_told(&mut self, name: &str, said: Option<String>, cx: &mut Context<Self>) {
        let same = match (&said, self.told_of(name)) {
            (None, None) => true,
            (Some(new), Some(old)) => new.as_str() == old.as_ref(),
            _ => false,
        };
        if same {
            return;
        }
        self.told.retain(|(held, _)| held.as_ref() != name);
        if let Some(said) = said {
            self.told.push((SharedString::from(name.to_string()), SharedString::from(said)));
        }
        cx.notify();
    }

    /// Whether ssh is waiting for a person's answer while the computer called `name` is reached.
    pub fn is_asking(&self, name: &str) -> bool {
        self.asking.iter().any(|held| held.as_ref() == name)
    }

    /// The shell says which computers have a question that waits for an answer: the others have none.
    pub fn set_asking(&mut self, names: &[String], cx: &mut Context<Self>) {
        if self.asking.len() == names.len() && names.iter().all(|name| self.is_asking(name)) {
            return;
        }
        self.asking = names.iter().map(|name| SharedString::from(name.clone())).collect();
        cx.notify();
    }

    /// The card of the question that waits at the computer at `ix` is to be shown: the shell brings it back.
    pub fn answer(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.chips[ix].is_remote() {
            cx.emit(MachinesEvent::Answer(ix));
        }
    }

    /// The computer at `ix` is to be logged in to by hand, in a Terminal tab: the shell types the line there.
    pub fn set_up(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.chips[ix].is_remote() {
            cx.emit(MachinesEvent::SetUp(ix));
        }
    }

    /// The computer at `ix` is to be logged in to by hand, in a Terminal tab, for the one forward of it that listens on `local` here and goes to `remote` there: the shell types the line there and
    /// asks that forward, and no other, to try when the command ends.
    pub fn set_up_forward(&mut self, ix: usize, local: u16, remote: u16, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.chips[ix].is_remote() {
            cx.emit(MachinesEvent::SetUpForward { ix, local, remote });
        }
    }

    pub fn position(&self, name: &str) -> Option<usize> {
        self.chips.iter().position(|chip| chip.name.as_ref() == name)
    }

    /// The config names other machines than it did.
    pub fn set_known(&mut self, known: Vec<Known>, cx: &mut Context<Self>) {
        self.known = known;
        cx.notify();
    }

    /// The machines that could be opened and are not.
    pub fn unopened(&self) -> impl Iterator<Item = &Known> {
        self.known
            .iter()
            .filter(|known| self.position(known.name.as_ref()).is_none())
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() {
            cx.emit(MachinesEvent::Selected(ix));
        }
    }

    pub fn close(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.chips[ix].is_remote() {
            cx.emit(MachinesEvent::Closed(ix));
        }
    }

    pub fn browse(&mut self, cx: &mut Context<Self>) {
        cx.emit(MachinesEvent::Browse);
    }

    pub fn reconnect(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.chips[ix].is_remote() {
            cx.emit(MachinesEvent::Reconnect(ix));
            self.show_a_retry(ix, cx);
        }
    }

    /// The button of a new try was pressed somewhere else than on the chip (the banner over the computer's panes): the row says so as it does when its own button is pressed.
    pub fn show_a_retry_of(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(ix) = self.chips.iter().position(|chip| chip.is_remote() && chip.name.as_ref() == name) {
            self.show_a_retry(ix, cx);
        }
    }

    /// The number of the try that the row of `name` says it is making because a button of a new try was pressed a moment ago, for as long as it says so (`RETRY_SHOWN`); nothing
    /// otherwise. The banner over the computer's panes says the same for that time, so that the two do not tell a person two things.
    pub fn retry_shown(&self, name: &str) -> Option<u32> {
        self.retrying.iter().find(|retry| retry.name.as_ref() == name)?;
        match self.chips.iter().find(|chip| chip.name.as_ref() == name)?.status {
            Status::Reconnecting(tries) => Some(tries),
            _ => None,
        }
    }

    /// The button of a new try of the computer at `ix` was pressed: its row says that it is being reached for `RETRY_SHOWN`, and what the shell says of it in that time is kept
    /// for the end of it (`set_status`), so that a try that fails at once is seen to have been made. A computer that the shell already says is being reached is left to say it.
    fn show_a_retry(&mut self, ix: usize, cx: &mut Context<Self>) {
        let name = self.chips[ix].name.clone();
        if self.retrying.iter().any(|retry| retry.name == name) {
            return;
        }
        let before = self.chips[ix].status;
        if !matches!(before, Status::Connecting | Status::Reconnecting(_)) {
            self.chips[ix].status = Status::Reconnecting(1);
        }
        self.retrying.push(Retry { name: name.clone(), before, said: None });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RETRY_SHOWN).await;
            let _ = this.update(cx, |machines, cx| machines.end_a_retry(&name, cx));
        })
        .detach();
    }

    /// The time of a press is over: the row says what the shell said last, or what it said before the press when it said nothing.
    fn end_a_retry(&mut self, name: &SharedString, cx: &mut Context<Self>) {
        let Some(at) = self.retrying.iter().position(|retry| retry.name == *name) else { return };
        let retry = self.retrying.remove(at);
        if let Some(chip) = self.chips.iter_mut().find(|chip| chip.name == retry.name) {
            chip.status = retry.said.unwrap_or(retry.before);
        }
        cx.notify();
    }

    pub fn set_status(&mut self, name: &str, status: Status, cx: &mut Context<Self>) {
        if let Some(retry) = self.retrying.iter_mut().find(|retry| retry.name.as_ref() == name) {
            retry.said = Some(status);
            // That it is being reached is what the row is saying already, and the number of the try is the shell's.
            if !matches!(status, Status::Connecting | Status::Reconnecting(_)) {
                return;
            }
        }
        if let Some(chip) = self.chips.iter_mut().find(|chip| chip.name.as_ref() == name)
            && chip.status != status {
                chip.status = status;
                cx.notify();
            }
    }

    pub fn set_attention(&mut self, name: &str, attention: usize, cx: &mut Context<Self>) {
        if let Some(chip) = self.chips.iter_mut().find(|chip| chip.name.as_ref() == name)
            && chip.attention != attention {
                chip.attention = attention;
                cx.notify();
            }
    }

    /// How many panes, on every machine, are asking for a look.
    pub fn waiting(&self) -> usize {
        self.chips.iter().map(|chip| chip.attention).sum()
    }

    pub fn push(&mut self, chip: Chip, cx: &mut Context<Self>) -> usize {
        self.chips.push(chip);
        cx.notify();
        self.chips.len() - 1
    }

    pub fn remove(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix == 0 || ix >= self.chips.len() {
            return;
        }
        let removed = self.chips.remove(ix);
        // What happens to the port forwards of the computer is the window's to say (`Shell::drop_machine_keeping`): one that is opened again at once keeps them.
        self.tabs.remove(removed.name.as_ref());
        self.folded.retain(|folded| *folded != removed.name);
        self.by_hand.retain(|held| *held != removed.name);
        self.retrying.retain(|retry| retry.name != removed.name);
        self.asking.retain(|held| *held != removed.name);
        self.told.retain(|(held, _)| *held != removed.name);
        if self.active > ix {
            self.active -= 1;
        } else if self.active == ix {
            self.active = 0;
        }
        cx.notify();
    }

    pub fn set_active(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.chips.len() && self.active != ix {
            self.active = ix;
            cx.notify();
        }
    }

    /// One line per machine, for tests.
    pub fn describe(&self) -> String {
        let mut out = String::new();
        for (ix, chip) in self.chips.iter().enumerate() {
            out.push_str(&format!(
                "{} machine {}{}{}{}{}\n",
                if ix == self.active { ">" } else { " " },
                chip.name,
                match chip.status {
                    Status::Ready if self.is_quiet(chip.name.as_ref()) => " [no answer]".to_string(),
                    Status::Ready => String::new(),
                    Status::Connecting => " [connecting]".to_string(),
                    Status::Failed => " [failed]".to_string(),
                    Status::Reconnecting(tries) => format!(" [reconnecting, try {tries}]"),
                    Status::Stuck(short) => format!(" [stuck: {short}]"),
                },
                if chip.attention > 0 { " [attention]" } else { "" },
                if self.is_asking(chip.name.as_ref()) { " asking" } else { "" },
                chip.host
                    .as_ref()
                    .map(|host| format!(" ({host})"))
                    .unwrap_or_default(),
            ));
        }
        out
    }
}

// ---- the computers that the person's ssh already knows ---------------------------------------------------------

/// Where a name of a computer was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// A `Host` line of `~/.ssh/config` (or of a file it includes).
    Config,
    /// `~/.ssh/known_hosts`: ssh has been there, and nobody gave it a name.
    KnownHosts,
}

/// A computer that ssh knows by a name. Cursio only ever runs `ssh NAME`, so that the person's own config does the work;
/// what is read here is for showing the choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SshHost {
    /// The word that `ssh` is given.
    pub name: String,
    pub host_name: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
    /// Kept as the name of the computer to go through: ssh resolves it.
    pub proxy_jump: Option<String>,
    pub found: Found,
}

impl SshHost {
    fn named(name: &str, found: Found) -> SshHost {
        SshHost { name: name.to_string(), host_name: None, user: None, port: None, proxy_jump: None, found }
    }

    /// Where it goes, as far as the config said, in a line: `me@10.0.0.2:2222 through jump`. Nothing when it said nothing.
    pub fn detail(&self) -> Option<String> {
        if self.host_name.is_none() && self.user.is_none() && self.port.is_none() && self.proxy_jump.is_none() {
            return None;
        }
        let mut text = String::new();
        if let Some(user) = &self.user {
            text.push_str(user);
            text.push('@');
        }
        text.push_str(self.host_name.as_deref().unwrap_or(&self.name));
        if let Some(port) = self.port {
            text.push_str(&format!(":{port}"));
        }
        // The whole line is one sentence with two holes, so that a language can put the jump where it says it.
        match &self.proxy_jump {
            Some(jump) => Some(tr_f!("{text} through {jump}", text = text, jump = jump)),
            None => Some(text),
        }
    }

    /// Whether Cursio's own list of computers has it already, by the name it gives or by where it goes.
    pub fn is_used(&self, used: &[(String, String)]) -> bool {
        used.iter().any(|(name, host)| {
            [name.trim(), host.trim()].iter().any(|word| word.eq_ignore_ascii_case(&self.name))
        })
    }
}

/// How deep `Include` goes, and how many computers are taken from a config: a file that includes itself, or a config
/// that is a mistake, is not followed for ever.
const MOST_DEPTH: u32 = 8;
const MOST_HOSTS: usize = 400;
/// What one call of `ssh_hosts` may spend on `Include`: each `Include` argument and each file that one names counts one. A
/// config whose files include one another (a folder of them, each with `Include conf.d/*`) is otherwise read as a tree, each
/// file as many times as there are levels (`MOST_DEPTH` of them: the number of files to the eighth power); a few hundred is
/// more than any real config has, and what is past it is left unread.
const MOST_READS: usize = 300;

/// The words of a line of an ssh config. They are split at spaces and tabs; a word in double quotes is one (with `\"` and
/// `\\` in it); a `#` that begins a word ends the line; and the keyword may be joined to its first argument by `=`, with
/// space round it.
fn words_of(line: &str) -> Vec<String> {
    let line = line.trim_start();
    let mut words: Vec<String> = Vec::new();
    if line.starts_with('#') {
        return words;
    }
    // The keyword ends at white space or `=`; one `=` (and the space round it) is only a joint.
    let keyword_end = line.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(line.len());
    if keyword_end == 0 {
        return words;
    }
    words.push(line[..keyword_end].to_string());
    let mut rest = line[keyword_end..].trim_start();
    if let Some(after) = rest.strip_prefix('=') {
        rest = after.trim_start();
    }
    let mut chars = rest.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        let Some(&first) = chars.peek() else { break };
        if first == '#' {
            break;
        }
        let mut word = String::new();
        let mut quoted = false;
        while let Some(&c) = chars.peek() {
            if !quoted && c.is_whitespace() {
                break;
            }
            chars.next();
            match c {
                '"' => quoted = !quoted,
                '\\' if quoted && matches!(chars.peek(), Some('"' | '\\')) => word.extend(chars.next()),
                _ => word.push(c),
            }
        }
        words.push(word);
    }
    words
}

/// Reads the computers out of an ssh config. `include` gives the text of each file that an `Include` argument names (the
/// caller has made the path, and the glob, mean files). `Host` names with a `*`, a `?` or a `!` are rules for many and
/// not computers; `Match` blocks are skipped whole, so what is set in one is not taken for what a `Host` says.
pub fn parse_ssh_config(text: &str, include: &dyn Fn(&str) -> Vec<String>) -> Vec<SshHost> {
    let mut hosts: Vec<SshHost> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    read_ssh_config(text, include, 0, &mut hosts, &mut current);
    hosts
}

fn read_ssh_config(
    text: &str,
    include: &dyn Fn(&str) -> Vec<String>,
    depth: u32,
    hosts: &mut Vec<SshHost>,
    current: &mut Vec<usize>,
) {
    for line in text.lines() {
        let words = words_of(line);
        let Some(keyword) = words.first() else { continue };
        let args = &words[1..];
        match keyword.to_ascii_lowercase().as_str() {
            "host" => {
                current.clear();
                for word in args {
                    if word.contains(['*', '?', '!']) || !crate::remote::is_place(word) {
                        continue;
                    }
                    let at = match hosts.iter().position(|host| host.name == *word) {
                        Some(at) => at,
                        None if hosts.len() >= MOST_HOSTS => continue,
                        None => {
                            hosts.push(SshHost::named(word, Found::Config));
                            hosts.len() - 1
                        }
                    };
                    current.push(at);
                }
            }
            // What follows is for the computers it matches, which are not named here.
            "match" => current.clear(),
            "include" if depth < MOST_DEPTH => {
                for arg in args {
                    for file in include(arg) {
                        read_ssh_config(&file, include, depth + 1, hosts, current);
                    }
                }
            }
            option @ ("hostname" | "user" | "port" | "proxyjump") => {
                let Some(value) = args.first().filter(|value| !value.is_empty()) else { continue };
                for &at in current.iter() {
                    let host = &mut hosts[at];
                    // ssh takes the first value that it is given.
                    match option {
                        "hostname" => host.host_name = host.host_name.take().or_else(|| Some(value.clone())),
                        "user" => host.user = host.user.take().or_else(|| Some(value.clone())),
                        "port" => host.port = host.port.or_else(|| value.parse().ok()),
                        _ => {
                            if !value.eq_ignore_ascii_case("none") {
                                host.proxy_jump = host.proxy_jump.take().or_else(|| Some(value.clone()));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The names in the text of `~/.ssh/known_hosts` that are not hashed (a hashed one cannot be read, and is not guessed at),
/// not patterns, not marked (`@cert-authority`), and on the usual port (one on another is `[host]:port`, which a name alone
/// does not go to). The ones that came last in the file come first: they are the ones that ssh was at lately.
pub fn parse_known_hosts(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in text.lines().rev() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('@') || line.starts_with('|') {
            continue;
        }
        let Some(field) = line.split_whitespace().next() else { continue };
        for name in field.split(',') {
            if name.contains(['*', '?', '!', '[', ']']) || !crate::remote::is_place(name) {
                continue;
            }
            if !names.iter().any(|seen| seen == name) {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// The ssh doors of the git forges. `known_hosts` has them from every `git clone` over ssh, but nobody works on a forge, so one is
/// not a computer that ssh "has been to" in the sense that the list of them is for. A name is a forge's in whatever case it is written.
fn is_git_forge(host: &str) -> bool {
    const FORGES: [&str; 9] = [
        "github.com", "ssh.github.com", "gist.github.com", "gitlab.com", "bitbucket.org", "ssh.dev.azure.com",
        "vs-ssh.visualstudio.com", "codeberg.org", "git.sr.ht",
    ];
    FORGES.iter().any(|forge| host.eq_ignore_ascii_case(forge))
}

/// Whether a line of `known_hosts` is a forge's. The names of a line are one computer (`github.com,140.82.121.4`: its name and its
/// address), so when one of them is a forge's door the others are too, and the address is not offered in the place of the name.
fn is_forge_line(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|names| names.split(',').any(is_git_forge))
}

/// One thing that a glob asks of a name.
#[derive(Debug, PartialEq, Eq)]
enum Glob {
    /// `*`: any run of characters, none too.
    Run,
    /// `?`: any one character.
    One,
    /// A character that is itself.
    Is(char),
    /// `[abc]`, `[a-c]`, `[!a]` or `[^a]`: the set as it is written, without the brackets and the `!` or `^`.
    Set { negated: bool, set: Vec<char> },
}

impl Glob {
    /// Whether one character of the name is what this asks for (not for `Run`, which is the matcher's to handle).
    fn takes(&self, c: char) -> bool {
        match self {
            Glob::Run | Glob::One => true,
            Glob::Is(is) => *is == c,
            Glob::Set { negated, set } => {
                let mut hit = false;
                let mut at = 0;
                while at < set.len() {
                    if at + 2 < set.len() && set[at + 1] == '-' {
                        hit |= (set[at]..=set[at + 2]).contains(&c);
                        at += 3;
                    } else {
                        hit |= set[at] == c;
                        at += 1;
                    }
                }
                hit != *negated
            }
        }
    }
}

/// A pattern as what it asks, in order. A `[` that has no `]` after it is itself.
fn globs_of(pattern: &[char]) -> Vec<Glob> {
    let mut globs = Vec::new();
    let mut at = 0;
    while at < pattern.len() {
        match pattern[at] {
            '*' => globs.push(Glob::Run),
            '?' => globs.push(Glob::One),
            '[' => {
                let rest = &pattern[at + 1..];
                let Some(close) = rest.iter().skip(1).position(|c| *c == ']').map(|found| found + 1) else {
                    globs.push(Glob::Is('['));
                    at += 1;
                    continue;
                };
                let (negated, set) = match rest[..close].split_first() {
                    Some(('!' | '^', set)) => (true, set),
                    _ => (false, &rest[..close]),
                };
                globs.push(Glob::Set { negated, set: set.to_vec() });
                at += close + 1;
            }
            c => globs.push(Glob::Is(c)),
        }
        at += 1;
    }
    globs
}

/// Whether `name` fits `pattern`, where `*` is any run, `?` any one character and `[abc]`, `[a-c]` or `[!a]` one of a set.
/// A mismatch goes back to the last `*` only, and lets it take one character more: the work is the length of the pattern times
/// that of the name. (Going back to every `*` makes it the name's length to the power of the number of stars: a pattern from a
/// config with six of them against a name of two hundred letters would not end.)
fn wild(pattern: &[char], name: &[char]) -> bool {
    let globs = globs_of(pattern);
    let (mut at, mut on) = (0, 0);
    // Where the last `*` was: the glob after it, and the place in the name that it has taken the name up to.
    let mut last_run: Option<(usize, usize)> = None;
    while on < name.len() {
        match globs.get(at) {
            Some(Glob::Run) => {
                last_run = Some((at + 1, on));
                at += 1;
            }
            Some(glob) if glob.takes(name[on]) => {
                at += 1;
                on += 1;
            }
            _ => match last_run {
                Some((after, from)) => {
                    last_run = Some((after, from + 1));
                    (at, on) = (after, from + 1);
                }
                None => return false,
            },
        }
    }
    globs[at..].iter().all(|glob| *glob == Glob::Run)
}

/// The files that an `Include` argument names: `~` is the home, a path that is not absolute is from `base` (the folder
/// the user's config is in, `~/.ssh`), and each part of it may be a glob. In the order a glob gives: by name.
fn include_paths(arg: &str, base: &std::path::Path, home: Option<&std::path::Path>) -> Vec<std::path::PathBuf> {
    use std::path::{Path, PathBuf};
    let expanded = match (crate::os_paths::tilde_below(arg), home) {
        (Some(rest), Some(home)) => crate::os_paths::below(home, rest),
        _ => PathBuf::from(arg),
    };
    let full = if expanded.is_absolute() { expanded } else { base.join(expanded) };
    let mut found: Vec<PathBuf> = vec![PathBuf::new()];
    for part in full.components() {
        let part = part.as_os_str().to_string_lossy().into_owned();
        let mut next: Vec<PathBuf> = Vec::new();
        for dir in &found {
            if part.contains(['*', '?', '[']) {
                let pattern: Vec<char> = part.chars().collect();
                let mut names: Vec<String> = std::fs::read_dir(if dir.as_os_str().is_empty() { Path::new("/") } else { dir })
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    // A name that starts with a dot is not found by a glob that does not say so.
                    .filter(|name| (!name.starts_with('.') || part.starts_with('.')) && wild(&pattern, &name.chars().collect::<Vec<_>>()))
                    .collect();
                names.sort();
                next.extend(names.into_iter().map(|name| dir.join(name)));
            } else {
                next.push(dir.join(&part));
            }
        }
        found = next;
    }
    found
}

/// A file's text, for an include or a config: nothing when it cannot be read, and no more than a megabyte of it. A Windows editor puts a
/// mark in front of the first word, which `os_fs::read_text_up_to` reads past as the ssh of Windows does.
fn text_of_file(path: &std::path::Path) -> Option<String> {
    crate::os_fs::read_text_up_to(path, 1 << 20)
}

/// The computers that the person's ssh names: `~/.ssh/config` and what it includes (or the file that `CURSIO_SSH_CONFIG` says:
/// tests use their own, and then `CURSIO_SSH_KNOWN_HOSTS` is the only known_hosts there is), and then the ones that
/// `~/.ssh/known_hosts` has and the config does not. Nothing in `~/.ssh` is ever written.
pub fn ssh_hosts() -> Vec<SshHost> {
    // The home is `procinfo::home`: the process's own, and in a test the one that the test pinned (a window test pins an empty one, b644).
    // Read from `HOME` itself, the names on the Mac that ran the gate came into the Computers page of every settings window test (b839).
    let home = crate::procinfo::home();
    let overridden = std::env::var_os("CURSIO_SSH_CONFIG").map(std::path::PathBuf::from);
    let config = overridden.clone().or_else(|| home.as_ref().map(|home| home.join(".ssh").join("config")));
    let known = match (&overridden, std::env::var_os("CURSIO_SSH_KNOWN_HOSTS")) {
        (_, Some(path)) => Some(std::path::PathBuf::from(path)),
        (Some(_), None) => None,
        (None, None) => home.as_ref().map(|home| home.join(".ssh").join("known_hosts")),
    };
    hosts_from(config.as_deref(), known.as_deref(), home.as_deref(), &text_of_file)
}

/// What `ssh_hosts` found the last time it was read, kept. The files are in `~/.ssh`, and a home on a network volume that has
/// stopped answering would hold the window for as long as it takes to read them, so the window never reads them where it draws:
/// it asks for what was kept (`get`, which reads nothing), and a thread that is not the window's reads them again (`refresh_with`).
pub struct KeptHosts {
    hosts: std::sync::Mutex<Vec<SshHost>>,
    /// A read is on its way: another is not started beside it.
    reading: std::sync::atomic::AtomicBool,
}

impl KeptHosts {
    pub const fn new() -> KeptHosts {
        KeptHosts { hosts: std::sync::Mutex::new(Vec::new()), reading: std::sync::atomic::AtomicBool::new(false) }
    }

    /// What was read last: nothing before the first read is done.
    pub fn get(&self) -> Vec<SshHost> {
        self.hosts.lock().map(|hosts| hosts.clone()).unwrap_or_default()
    }

    /// Reads them with `read` and keeps what it found; not when another read is on its way.
    pub fn refresh_with(&self, read: impl FnOnce() -> Vec<SshHost>) {
        use std::sync::atomic::Ordering;
        if self.reading.swap(true, Ordering::AcqRel) {
            return;
        }
        let found = read();
        if let Ok(mut hosts) = self.hosts.lock() {
            *hosts = found;
        }
        self.reading.store(false, Ordering::Release);
    }
}

static KEPT_HOSTS: KeptHosts = KeptHosts::new();

/// The computers that ssh names, as they were last read (see `KeptHosts`): for the window to ask where it draws. A test is given none unless it says
/// some (`set_test_ssh_hosts`): the names are in `~/.ssh` of the Mac that runs it, and the process keeps what the last window that read them found, so
/// a page or a list that is laid out by them came out another way on one Mac than on another, and in one run of a gate than in the next. Two places ask:
/// the Settings page "Add a computer", where a row of chips is 36 points for its first line and 32 for each line after it (the page is 388.5 points long
/// with no names, a body of 476 at 640 has 87.5 to spare, and the 16.5 that the gate of b877 said was 104 points of names, made with stand-in files:
/// one name in the config and two long ones in known_hosts), and the palette, which has a row for each name once the line says `ssh`.
pub fn ssh_hosts_kept() -> Vec<SshHost> {
    #[cfg(test)]
    if let Some(hosts) = test_ssh_hosts() {
        return hosts;
    }
    KEPT_HOSTS.get()
}

#[cfg(test)]
thread_local! {
    static TEST_SSH_HOSTS: std::cell::RefCell<Option<Vec<SshHost>>> = const { std::cell::RefCell::new(Some(Vec::new())) };
}

/// What `ssh_hosts_kept` says for the test that is running, in place of what the Mac says: no names at first. `None` asks the Mac, as a person's window does.
#[cfg(test)]
pub fn set_test_ssh_hosts(hosts: Option<Vec<SshHost>>) {
    TEST_SSH_HOSTS.with(|slot| *slot.borrow_mut() = hosts);
}

/// The names that the test that is running is given, if it is given any: then the window reads no file of ssh's at all.
#[cfg(test)]
pub fn test_ssh_hosts() -> Option<Vec<SshHost>> {
    TEST_SSH_HOSTS.with(|slot| slot.borrow().clone())
}

#[cfg(test)]
mod ssh_seam_tests;

#[cfg(test)]
mod language_tests;

/// Whether the window holds a computer over ssh, and what `Disconnect` and `Connect` do to one (`computers_disconnected`, b4147).
pub mod presence;

#[cfg(test)]
mod presence_tests;

/// Reads the files of ssh again, and gives what is kept after it. For a thread that is not the window's.
pub fn read_ssh_hosts() -> Vec<SshHost> {
    KEPT_HOSTS.refresh_with(ssh_hosts);
    KEPT_HOSTS.get()
}

/// Lets go of what was kept, as in a process that has read nothing. What is kept is ONE list for the whole process, so a test that read the
/// names of its own home left them for the window test that came after it (b839): `probe::lock_window` calls this before a window test begins.
#[cfg(all(test, feature = "offscreen"))]
pub fn forget_kept_hosts() {
    if let Ok(mut hosts) = KEPT_HOSTS.hosts.lock() {
        hosts.clear();
    }
}

/// `ssh_hosts` for the files it is given and the way it reads them, which a test counts. At most `MOST_READS` of `Include`s
/// and the files they name are spent in one call: the rest of a config that is a mesh of them is not read.
fn hosts_from(
    config: Option<&std::path::Path>,
    known: Option<&std::path::Path>,
    home: Option<&std::path::Path>,
    read: &dyn Fn(&std::path::Path) -> Option<String>,
) -> Vec<SshHost> {
    let base = config.and_then(|path| path.parent().map(std::path::Path::to_path_buf)).unwrap_or_default();
    let spent = std::cell::Cell::new(0_usize);
    let within = || {
        spent.set(spent.get() + 1);
        spent.get() <= MOST_READS
    };
    let mut hosts = config
        .and_then(read)
        .map(|text| {
            parse_ssh_config(&text, &|arg| {
                if !within() {
                    return Vec::new();
                }
                include_paths(arg, &base, home).iter().filter_map(|path| if within() { read(path) } else { None }).collect()
            })
        })
        .unwrap_or_default();
    if let Some(text) = known.and_then(read) {
        // The forges go before the first forty are taken, so that they do not use up the places of the computers. What the config
        // names stays, a forge or not: that is the person's own list.
        let text = text.lines().filter(|line| !is_forge_line(line)).collect::<Vec<_>>().join("\n");
        for name in parse_known_hosts(&text).into_iter().take(40) {
            // The config knows it, by this name or by where it goes.
            if hosts.iter().any(|host| host.name == name || host.host_name.as_deref() == Some(name.as_str())) {
                continue;
            }
            hosts.push(SshHost::named(&name, Found::KnownHosts));
        }
    }
    hosts
}

/// What this Mac calls itself.
pub fn this_mac() -> String {
    crate::osc::this_mac()
}

fn glyph(path: &'static str, size: f32, color: Hsla) -> gpui_kit::Svg {
    svg().path(path).size(px(size)).flex_none().text_color(color)
}

fn dot(color: Hsla) -> gpui_kit::Div {
    div().size(px(7.0)).flex_none().shaped(Form::Round).bg(color)
}

/// A small quiet button that asks for another try, with its word in the colour of what is wrong, as the chip in the header of a
/// pane says what is wrong. What it does is the caller's (`on_click`).
pub fn again_button(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<gpui_kit::SharedString>,
    color: Hsla,
    height: f32,
    theme: Theme,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let quiet = design::quiet(&theme);
    div()
        .id(id)
        .flex_none()
        .h(px(height))
        .px(px(9.0))
        .flex()
        .items_center()
        .shaped(Form::Control)
        .bg(quiet.fill)
        .text_size(px(11.0))
        .font_weight(crate::theme::medium())
        .text_color(color)
        .cursor_pointer()
        .lit_shaped(&theme, Lit::Button)
        .child(label.into())
}

/// The width of the window from which the chip of a computer that is not well says so in words (`No answer` and `Retry now`,
/// `Reconnecting (try 3)` and `Reconnect now`, what a lost one needs). The bar has its left side, the chips, the least of the strip of
/// tabs and its right side to lay out in one row, and `bar_keeps` takes the right side's buttons away by the room without counting the
/// chips, so the words are the part that gives way (the way the pane's head gives its chip way): under this width the chip keeps its dot
/// (`warn` while a computer does not answer or is being reached again, `danger` for one that is lost), and the words are in the head of its
/// pane and on the Computers page. The clock of the Sessions stands at the left of the strip again (a button and its gap, 36 points of the same row), so the width moved by as much,
/// from 940: at 940 the right side ended 7 points past the window's edge while a computer was being reached again.
pub const WORDS_FROM: f32 = 976.0;

/// The machines as chips, each with its words (`chips_in`): what the shell's own bar draws, which has the room.
pub fn chips(machines: &Entity<Machines>, theme: Theme, this_mac: &str, cx: &App) -> impl IntoElement + use<> {
    chips_in(machines, theme, true, this_mac, cx)
}

/// The machines as chips. With only this Mac there is one, which says whose
/// shells these are; with more, they are what to click to go from one to
/// another. `words` is whether there is room for what a chip says of a computer that is not well (`WORDS_FROM`). `this_mac` is what this Mac is
/// called (`Chip::shown`).
pub fn chips_in(machines: &Entity<Machines>, theme: Theme, words: bool, this_mac: &str, cx: &App) -> impl IntoElement + use<> {
    // The button of a computer that is back is not where it was, and a chip that is gone leaves no box behind.
    crate::probe::forget_named("machine-reconnect-");
    crate::probe::forget_named("bar-computer-");
    let model = machines.read(cx);
    let single = model.chips.len() == 1;
    // Whether there is somewhere else to go to.
    let browsable = model.unopened().next().is_some();
    let rows: Vec<_> = model
        .chips
        .iter()
        .enumerate()
        .map(|(ix, chip)| {
            let active = ix == model.active;
            let remote = chip.is_remote();
            let group = SharedString::from(format!("machine-{ix}"));
            let marker = match (chip.status, chip.attention > 0 && !active) {
                (Status::Connecting, _) => Some(widgets::breathing(dot(theme.working()), ("machine-connecting", ix))),
                (Status::Reconnecting(_), _) => Some(widgets::breathing(dot(theme.warn), ("machine-reconnecting", ix))),
                (Status::Failed | Status::Stuck(_), _) => Some(dot(theme.danger).into_any_element()),
                (Status::Ready, true) => Some(dot(theme.waiting).into_any_element()),
                // With no room for its words a computer that does not answer is still told by a dot.
                (Status::Ready, false) if !words && model.is_quiet(chip.name.as_ref()) => Some(dot(theme.warn).into_any_element()),
                _ => None,
            };
            // What is wrong, in words, and what can be done about it. A computer that is up and does not answer says so in a word and
            // offers to cut the link and try again at once: nothing is cut for it, it may only be slow.
            let (said, again) = match chip.status {
                Status::Reconnecting(tries) => (Some((tr_f!("Reconnecting (try {tries})", tries = tries), theme.warn)), Some(tr!("Reconnect now"))),
                Status::Stuck(short) => (Some((short.to_string(), theme.danger)), Some(tr!("Try again"))),
                Status::Ready if model.is_quiet(chip.name.as_ref()) => (Some((tr!(NO_ANSWER_CHIP).to_string(), theme.warn)), Some(tr!(RETRY_NOW))),
                _ => (None, None),
            };
            let (said, again) = if words { (said, again) } else { (None, None) };
            let mut row = div()
                .id(("machine", ix))
                .group(group.clone())
                .h(px(crate::controls::ICON_BUTTON))
                .px(px(crate::controls::SM))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(crate::controls::XS))
                .shaped(Form::Chip)
                .when(active, |this| this.selected_tone(&theme, Tone::Ground))
                .child(glyph(
                    if remote { assets::SERVER } else { crate::this_computer::picture() },
                    crate::controls::ICON,
                    theme.text_dim,
                ))
                .child(crate::probe::named(
                    div()
                        .min_w_0()
                        .max_w(px(180.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .text_color(theme.text_dim)
                        .child(chip.shown(this_mac)),
                    move || format!("bar-computer-name-{ix}"),
                ))
                .children(marker)
                .when_some(said, |this, (said, color)| {
                    this.child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .text_color(color)
                            .child(SharedString::from(said)),
                    )
                })
                .when_some(again.filter(|_| remote), |this, label| {
                    let machines = machines.clone();
                    let color = if matches!(chip.status, Status::Stuck(_)) { theme.danger } else { theme.warn };
                    this.child(crate::probe::named(
                        again_button(("machine-reconnect", ix), label, color, 17.0, theme).on_click(
                            move |_: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                machines.update(cx, |machines, cx| machines.reconnect(ix, cx));
                            },
                        ),
                        move || format!("machine-reconnect-{ix}"),
                    ))
                });
            if !single {
                let machines = machines.clone();
                row = row
                    .cursor_pointer()
                    .when(!active, |this| {
                        crate::controls::fade_fill_with_press(this, crate::controls::hover_fill(&theme))
                            .active(|style| style.bg(crate::controls::pressed_fill(&theme)))
                    })
                    .on_click(move |_: &ClickEvent, _, cx| {
                        machines.update(cx, |machines, cx| machines.select(ix, cx));
                    });
            } else if browsable {
                // The only chip, with other machines to go to: it is the way
                // to the list.
                let machines = machines.clone();
                row = row
                    .cursor_pointer()
                    .map(|row| crate::controls::fade_fill_with_press(row, crate::controls::hover_fill(&theme)))
                    .active(|style| style.bg(crate::controls::pressed_fill(&theme)))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        machines.update(cx, |machines, cx| machines.browse(cx));
                    })
                    .child(glyph(assets::CHEVRON_DOWN, crate::controls::ICON_SMALL, theme.text_faint));
            }
            if remote {
                let machines = machines.clone();
                // The way out stands in a box that has the room of a small button, 16 points, of its own. The button's own box is 24 with
                // margins of -4, and in a row whose width comes from what is in it, as this one, that made the row measure as its padding
                // alone: the name and the words stood under the strip of tabs, which starts where the row was said to end (found by the
                // pictures of r82; the window test `a_computers_chip_in_the_bar_is_as_wide_as_what_is_in_it`).
                row = row.child(
                    div().flex_none().size(px(crate::controls::ICON_BUTTON_SMALL)).child(
                        crate::controls::small_button(("machine-close", ix), assets::CLOSE, theme)
                            // The way out shows on the machine in front, and on another while it is pointed at.
                            .when(!active, |this| this.shown_with(group))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                machines.update(cx, |machines, cx| machines.close(ix, cx));
                            }),
                    ),
                );
            }
            crate::probe::named(row, move || format!("bar-computer-{ix}"))
        })
        .collect();

    let mut strip = div().flex_none().flex().items_center().gap(px(2.0)).children(rows);
    if !single && browsable {
        let machines = machines.clone();
        strip = strip.child(
            crate::controls::icon_button("machine-add", assets::PLUS, theme).on_click(move |_: &ClickEvent, _, cx| {
                machines.update(cx, |machines, cx| machines.browse(cx));
            }),
        );
    }
    strip
}

#[cfg(test)]
mod home_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn known(name: &str) -> Known {
        Known {
            name: name.to_string().into(),
            host: format!("{name}.example.org").into(),
        }
    }

    fn remote(name: &str, status: Status) -> Chip {
        Chip {
            name: name.to_string().into(),
            host: Some(format!("{name}.example.org").into()),
            status,
            attention: 0,
        }
    }

    #[test]
    fn a_new_list_has_only_this_mac_in_front() {
        let machines = Machines::new("laptop".into(), vec![known("devbox")]);
        assert_eq!(machines.chips.len(), 1);
        assert_eq!(machines.active, 0);
        assert!(!machines.chips[0].is_remote());
        assert_eq!(machines.unopened().count(), 1);
    }

    #[test]
    fn the_names_ssh_knows_are_kept_and_asking_for_them_reads_nothing() {
        let kept = KeptHosts::new();
        let reads = std::cell::Cell::new(0);
        let read = |names: &[&str]| {
            reads.set(reads.get() + 1);
            names.iter().map(|name| SshHost::named(name, Found::KnownHosts)).collect::<Vec<_>>()
        };
        // Before the first read there is nothing, and asking again and again reads nothing.
        for _ in 0..50 {
            assert!(kept.get().is_empty());
        }
        assert_eq!(reads.get(), 0);
        kept.refresh_with(|| read(&["macmini", "devbox"]));
        assert_eq!(reads.get(), 1);
        for _ in 0..50 {
            assert_eq!(names(&kept.get()), ["macmini", "devbox"]);
        }
        assert_eq!(reads.get(), 1, "asking is not reading");
        // A read that is asked for while another is on its way is not made.
        kept.refresh_with(|| {
            kept.refresh_with(|| read(&["inner"]));
            read(&["outer"])
        });
        assert_eq!(reads.get(), 2, "of the two, one was made");
        assert_eq!(names(&kept.get()), ["outer"]);
        // And the one after it is made, for the first has ended.
        kept.refresh_with(|| read(&["again"]));
        assert_eq!(names(&kept.get()), ["again"]);
    }

    #[test]
    fn what_is_open_is_not_offered_again() {
        let mut machines = Machines::new("laptop".into(), vec![known("devbox"), known("build")]);
        machines.chips.push(remote("devbox", Status::Ready));
        let left: Vec<_> = machines.unopened().map(|known| known.name.to_string()).collect();
        assert_eq!(left, ["build"]);
        assert_eq!(machines.position("devbox"), Some(1));
        assert_eq!(machines.position("elsewhere"), None);
    }

    #[test]
    fn a_computer_that_is_down_has_the_alert_sign_where_its_icon_would_be() {
        // The five states, with a first and a ninth try of the one that is being picked up again.
        let table = [
            (Status::Connecting, Lead::Own),
            (Status::Ready, Lead::Own),
            (Status::Failed, Lead::Alert(Severity::Danger)),
            (Status::Reconnecting(1), Lead::Alert(Severity::Warn)),
            (Status::Reconnecting(9), Lead::Alert(Severity::Warn)),
            (Status::Stuck("needs a login"), Lead::Alert(Severity::Danger)),
        ];
        for (status, lead) in table {
            assert_eq!(lead_of(status, true), lead, "a computer over ssh that is {status:?}");
            assert_eq!(lead_of(status, false), Lead::Own, "this Mac keeps its laptop whatever it is told ({status:?})");
        }
        // And as the window gets them: from how the conversation with the computer stands.
        use crate::session::Condition;
        let links = [
            (Condition::Up, Lead::Own),
            (Condition::Mending { tries: 3 }, Lead::Alert(Severity::Warn)),
            (Condition::Stuck { short: "needs a login", said: String::new() }, Lead::Alert(Severity::Danger)),
        ];
        for (link, lead) in links {
            assert_eq!(lead_of(status_of(&link), true), lead, "{link:?}");
        }
    }

    #[test]
    fn the_sign_is_in_danger_or_warn_and_is_seen_on_the_sidebar_in_every_scheme() {
        use crate::theme::{contrast, schemes};
        // What a mark is seen at (WCAG 1.4.11), where the row stands: the sidebar, and the row pointed at and pressed (a row that is not in front).
        const MARK: f32 = 3.0;
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let name = scheme.name;
            assert_eq!(Severity::Danger.ink(&theme), theme.danger, "{name}: what needs a person is in `danger`");
            assert_eq!(Severity::Warn.ink(&theme), theme.warn, "{name}: what is being mended is in `warn`");
            assert_ne!(Severity::Warn.ink(&theme), theme.waiting, "{name}: `waiting` is the colour of a dot, and the sign is not a dot");
            let grounds = [
                ("the sidebar", Hsla { a: 1.0, ..theme.sidebar }),
                ("a row pointed at", design::hover(&theme, Tone::Ground)),
                ("a row pressed", design::pressed(&theme, Tone::Ground)),
            ];
            for (ground_name, ground) in grounds {
                for severity in [Severity::Danger, Severity::Warn] {
                    let seen = contrast(severity.ink(&theme), ground);
                    assert!(seen >= MARK, "{name}: the {severity:?} sign on {ground_name} reads {seen:.2} to 1 and a mark needs {MARK}");
                }
            }
        }
    }

    fn nothing_included(_: &str) -> Vec<String> {
        Vec::new()
    }

    fn names(hosts: &[SshHost]) -> Vec<&str> {
        hosts.iter().map(|host| host.name.as_str()).collect()
    }

    #[test]
    fn the_computers_of_an_ssh_config_are_its_names_and_not_its_patterns() {
        let config = "\
# my machines
Host macmini mini
    HostName 192.168.1.20
    User me

Host *
    ServerAliveInterval 30

host=devbox   # the one at work
  Hostname dev.example.com

Host *.internal !prod build-?
Host \"quoted\" -bad
Match host nothing
Hostname-looking-line
";
        assert_eq!(names(&parse_ssh_config(config, &nothing_included)), ["macmini", "mini", "devbox", "quoted"]);
        assert!(parse_ssh_config("", &nothing_included).is_empty());
        // The same name twice is one.
        assert_eq!(names(&parse_ssh_config("Host a\nHost a b", &nothing_included)), ["a", "b"]);
    }

    #[test]
    fn what_a_host_says_of_where_it_goes_is_read_and_the_first_word_stands() {
        let config = "\
Host work
    HostName 10.1.2.3
    User sergey
    Port 2222
    ProxyJump bastion
    IdentityFile ~/.ssh/work
    HostName ignored.example.com
    User ignored

Host plain
Host nojump
    ProxyJump none
    Port not-a-number
";
        let hosts = parse_ssh_config(config, &nothing_included);
        assert_eq!(hosts.len(), 3);
        let work = &hosts[0];
        assert_eq!(work.host_name.as_deref(), Some("10.1.2.3"));
        assert_eq!((work.user.as_deref(), work.port, work.proxy_jump.as_deref()), (Some("sergey"), Some(2222), Some("bastion")));
        assert_eq!(work.detail().as_deref(), Some("sergey@10.1.2.3:2222 through bastion"));
        // A host that says nothing goes where its name says.
        assert_eq!(hosts[1].detail(), None);
        assert_eq!((hosts[2].proxy_jump.as_deref(), hosts[2].port), (None, None), "none is no jump, and a port is a number");
        // One line for several names gives each of them the same.
        let both = parse_ssh_config("Host a b\n  User me\n  Port 22", &nothing_included);
        assert_eq!(both.iter().map(|host| host.user.as_deref()).collect::<Vec<_>>(), [Some("me"), Some("me")]);
    }

    #[test]
    fn a_match_block_is_skipped_whole_and_does_not_give_its_lines_to_the_host_before_it() {
        let config = "\
Host before
    User one
Match host before exec \"true\"
    User two
    HostName hijacked.example.com
Host after
    User three
";
        let hosts = parse_ssh_config(config, &nothing_included);
        assert_eq!(names(&hosts), ["before", "after"]);
        assert_eq!(hosts[0].user.as_deref(), Some("one"));
        assert_eq!(hosts[0].host_name, None, "what a Match block sets is not what the Host says");
        assert_eq!(hosts[1].user.as_deref(), Some("three"));
        // The lines of `Host *` are no computer's either.
        let star = parse_ssh_config("Host real\n  User a\nHost *\n  User b\n  HostName c\n", &nothing_included);
        assert_eq!((star[0].user.as_deref(), star[0].host_name.as_deref()), (Some("a"), None));
    }

    #[test]
    fn tabs_crlf_quotes_comments_and_an_equals_sign_are_all_read_as_ssh_reads_them() {
        let config = "Host\tdev\tbox#2 # comment\r\n\tUser=me\r\n\tPort = 2200\r\nHost=\"spaced out\" ok # more\r\n  HostName\t=host.example.com\r\n#Host hidden\r\n  # Host hidden-too\r\n";
        let hosts = parse_ssh_config(config, &nothing_included);
        // A `#` inside a word stays in it, and one that begins a word ends the line; a name with a space is not a place.
        assert_eq!(names(&hosts), ["dev", "box#2", "ok"]);
        assert_eq!((hosts[0].user.as_deref(), hosts[0].port), (Some("me"), Some(2200)));
        assert_eq!(hosts[2].host_name.as_deref(), Some("host.example.com"));
        assert_eq!(words_of("  Keyword = \"a \\\"b\\\" c\"  d"), ["Keyword", "a \"b\" c", "d"]);
        assert!(words_of("# only a comment").is_empty() && words_of("   ").is_empty() && words_of("=").is_empty());
    }

    #[test]
    fn an_include_is_read_where_it_stands_and_a_loop_of_them_ends() {
        let files = |arg: &str| match arg {
            "conf.d/*.conf" => vec!["Host from-included\n  User inc\n".to_string(), "Host second\n".to_string()],
            "again" => vec!["Include again\nHost looped\n".to_string()],
            _ => Vec::new(),
        };
        let config = "Host first\nInclude conf.d/*.conf\nHost last\n  User last\nInclude missing-file\n";
        let hosts = parse_ssh_config(config, &files);
        assert_eq!(names(&hosts), ["first", "from-included", "second", "last"]);
        assert_eq!(hosts[1].user.as_deref(), Some("inc"));
        assert_eq!(hosts[3].user.as_deref(), Some("last"));
        // A file that includes itself is read a few times and no more.
        let looped = parse_ssh_config("Include again\n", &files);
        assert_eq!(names(&looped), ["looped"]);
    }

    #[test]
    fn a_name_in_known_hosts_is_offered_when_it_is_readable_and_goes_by_a_name() {
        let known = "\
# a comment
devbox.example.com,10.0.0.7 ssh-ed25519 AAAAC3Nz...
|1|abcd=|efgh= ssh-ed25519 AAAAC3Nz...
@cert-authority *.corp ssh-rsa AAAA
*.wild.example.com ssh-rsa AAAA
[nonstandard.example.com]:2222 ssh-rsa AAAA
mini.local ecdsa-sha2-nistp256 AAAA comment words
devbox.example.com ssh-rsa AAAA

!negated,ok.example.com ssh-ed25519 AAAA
";
        // The last of the file first, and none twice.
        assert_eq!(parse_known_hosts(known), ["ok.example.com", "devbox.example.com", "mini.local", "10.0.0.7"]);
        assert!(parse_known_hosts("").is_empty());
    }

    #[test]
    fn the_door_of_a_git_forge_is_not_a_computer_that_ssh_has_been_to() {
        for forge in [
            "github.com", "ssh.github.com", "gist.github.com", "gitlab.com", "bitbucket.org", "ssh.dev.azure.com", "vs-ssh.visualstudio.com",
            "codeberg.org", "git.sr.ht", "GitHub.com",
        ] {
            assert!(is_git_forge(forge), "{forge}");
        }
        // What is near a forge's name is not it: a company's own server, an address, nothing.
        for other in ["devbox.example.com", "github.example.com", "mygithub.com", "github.com.example.org", "10.0.0.7", ""] {
            assert!(!is_git_forge(other), "{other:?}");
        }
        // A `known_hosts` as a few clones and a few logins leave it: a forge with the address that came with its name, one without,
        // a computer under a name and an address, and a bare address.
        let known = "\
devbox.example.com,10.0.0.7 ssh-ed25519 AAAA
github.com,140.82.121.4 ssh-rsa AAAA
gitlab.com ssh-ed25519 AAAA
65.108.1.2 ssh-ed25519 AAAA
bitbucket.org ecdsa-sha2-nistp256 AAAA
GITHUB.COM ssh-ed25519 AAAA
mini.local ssh-ed25519 AAAA
";
        let read = |path: &std::path::Path| match path.to_str() {
            Some("/known") => Some(known.to_string()),
            Some("/config") => Some("Host github.com\n  User git\nHost box\n".to_string()),
            _ => None,
        };
        let hosts = hosts_from(None, Some(std::path::Path::new("/known")), None, &read);
        // The last of the file first, as ever; neither the forges nor the address of one.
        assert_eq!(names(&hosts), ["mini.local", "65.108.1.2", "devbox.example.com", "10.0.0.7"]);
        assert!(hosts.iter().all(|host| host.found == Found::KnownHosts));
        // The reader of the file is as it was: it is the list that is made from it that leaves a forge out.
        assert!(parse_known_hosts(known).contains(&"github.com".to_string()));
        // What the person wrote in the config is theirs, a forge's name or not.
        let both = hosts_from(Some(std::path::Path::new("/config")), Some(std::path::Path::new("/known")), None, &read);
        assert_eq!(names(&both)[..2], ["github.com", "box"]);
        assert!(both[..2].iter().all(|host| host.found == Found::Config));
        assert_eq!(both.len(), 6, "{:?}", names(&both));
    }

    #[test]
    fn a_host_cursio_has_is_marked_by_its_name_or_by_where_it_goes() {
        let host = SshHost::named("macmini", Found::Config);
        assert!(host.is_used(&[("mini".into(), "macmini".into())]));
        assert!(host.is_used(&[("MacMini".into(), "me@somewhere".into())]));
        assert!(!host.is_used(&[("other".into(), "me@other".into())]));
        assert!(!host.is_used(&[]));
    }

    #[test]
    fn globs_mean_what_they_mean_to_a_shell() {
        let hit = |pattern: &str, name: &str| {
            wild(&pattern.chars().collect::<Vec<_>>(), &name.chars().collect::<Vec<_>>())
        };
        assert!(hit("*.conf", "work.conf") && hit("*", "") && hit("a?c", "abc") && hit("[a-c]x", "bx"));
        assert!(!hit("*.conf", "work.confx") && !hit("a?c", "ac") && !hit("[!a-c]x", "bx") && hit("[!a-c]x", "dx"));
        assert!(hit("[abc]", "c") && !hit("[abc]", "d") && hit("a[", "a[") && hit("*a*b*", "xxaxxbxx"));
    }

    /// The matcher that was here before: it tries every `*` every way.
    fn slow_wild(pattern: &[char], name: &[char]) -> bool {
        match pattern.split_first() {
            None => name.is_empty(),
            Some(('*', rest)) => (0..=name.len()).any(|skip| slow_wild(rest, &name[skip..])),
            Some(('?', rest)) => !name.is_empty() && slow_wild(rest, &name[1..]),
            Some(('[', rest)) => {
                let Some(close) = rest.iter().skip(1).position(|c| *c == ']').map(|at| at + 1) else {
                    return name.first() == Some(&'[') && slow_wild(rest, &name[1..]);
                };
                let Some(&c) = name.first() else { return false };
                let (negated, set) = match rest[..close].split_first() {
                    Some(('!' | '^', set)) => (true, set),
                    _ => (false, &rest[..close]),
                };
                let mut hit = false;
                let mut at = 0;
                while at < set.len() {
                    if at + 2 < set.len() && set[at + 1] == '-' {
                        hit |= (set[at]..=set[at + 2]).contains(&c);
                        at += 3;
                    } else {
                        hit |= set[at] == c;
                        at += 1;
                    }
                }
                hit != negated && slow_wild(&rest[close + 1..], &name[1..])
            }
            Some((c, rest)) => name.first() == Some(c) && slow_wild(rest, &name[1..]),
        }
    }

    #[test]
    fn a_glob_with_many_stars_costs_the_pattern_times_the_name_and_not_a_power_of_it() {
        let chars = |text: &str| text.chars().collect::<Vec<_>>();
        // The same answers as the matcher that tried every star every way, on patterns and names drawn at random from a few
        // characters that all mean something (a star, a mark, a set, a range, a `!`, a `^`, a dash).
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut draw = |most: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % most as u64) as usize
        };
        let (in_patterns, in_names) = (chars("ab*?[]!^-"), chars("ab[]!^-"));
        for _ in 0..40_000 {
            let pattern: Vec<char> = (0..draw(8)).map(|_| in_patterns[draw(in_patterns.len())]).collect();
            let name: Vec<char> = (0..draw(8)).map(|_| in_names[draw(in_names.len())]).collect();
            assert_eq!(wild(&pattern, &name), slow_wild(&pattern, &name), "{pattern:?} against {name:?}");
        }
        // Six stars against two hundred letters that do not fit: going back to every star tries about 200^6 / 720 ways.
        let name = chars(&"a".repeat(200));
        let began = std::time::Instant::now();
        assert!(!wild(&chars("*a*a*a*a*a*a*b"), &name));
        assert!(!wild(&chars("*a*a*a*a*a*a*b*"), &name));
        assert!(wild(&chars("*a*a*a*a*a*a*"), &name));
        assert!(wild(&chars("*a*a*a*a*a*a*a?"), &name));
        let took = began.elapsed();
        assert!(took < crate::testkit::slack_for(std::time::Duration::from_secs(1)), "{took:?}");
        // For the record: five stars and sixty letters, which the old matcher could still do.
        let (pattern, small) = (chars("*a*a*a*a*b"), chars(&"a".repeat(60)));
        let began = std::time::Instant::now();
        let old = slow_wild(&pattern, &small);
        let old_took = began.elapsed();
        let began = std::time::Instant::now();
        assert_eq!(wild(&pattern, &small), old);
        eprintln!("glob, five stars and sixty letters: old {old_took:?}, new {:?}; six stars and 200 letters, new {took:?}", began.elapsed());
    }

    #[test]
    fn a_config_whose_files_include_each_other_is_read_a_bounded_number_of_times() {
        let root = std::env::temp_dir().join(format!("cursio-sshmesh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ssh = root.join(".ssh");
        std::fs::create_dir_all(ssh.join("conf.d")).unwrap();
        // Four files that each include all four (and themselves), and a config that includes them.
        for n in 0..4 {
            std::fs::write(ssh.join(format!("conf.d/m{n}.conf")), format!("Include conf.d/m*.conf\nHost mesh{n}\n")).unwrap();
        }
        std::fs::write(ssh.join("config"), "Include conf.d/m*.conf\nHost mine\n").unwrap();
        let reads = std::cell::Cell::new(0_usize);
        let read = |path: &std::path::Path| {
            reads.set(reads.get() + 1);
            text_of_file(path)
        };
        let began = std::time::Instant::now();
        let hosts = hosts_from(Some(&ssh.join("config")), None, Some(&root), &read);
        let took = began.elapsed();
        eprintln!("a mesh of four files: {} reads, {took:?}", reads.get());
        assert!(reads.get() <= MOST_READS + 1, "{} files were read: the work is not bounded", reads.get());
        assert!(took < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{took:?}");
        // What the files that were read say is there.
        let found = names(&hosts);
        for name in ["mine", "mesh0", "mesh1", "mesh2", "mesh3"] {
            assert!(found.contains(&name), "{found:?}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn include_paths_are_from_the_ssh_folder_and_a_glob_lists_by_name() {
        let root = std::env::temp_dir().join(format!("cursio-sshconf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let ssh = root.join(".ssh");
        std::fs::create_dir_all(ssh.join("conf.d")).unwrap();
        std::fs::create_dir_all(root.join("elsewhere")).unwrap();
        for file in ["conf.d/b.conf", "conf.d/a.conf", "conf.d/c.txt", "conf.d/.hidden.conf"] {
            std::fs::write(ssh.join(file), "Host x\n").unwrap();
        }
        std::fs::write(root.join("elsewhere/one"), "Host y\n").unwrap();
        let found = |arg: &str| include_paths(arg, &ssh, Some(&root));
        assert_eq!(found("conf.d/*.conf"), [ssh.join("conf.d/a.conf"), ssh.join("conf.d/b.conf")]);
        assert_eq!(found("~/elsewhere/*"), [root.join("elsewhere/one")]);
        assert_eq!(found(root.join("elsewhere/one").to_str().unwrap()), [root.join("elsewhere/one")]);
        assert!(found("nothing/*").is_empty());
        // The real thing, read from files.
        std::fs::write(ssh.join("config"), "Include conf.d/*.conf\nHost mine\n  Port 2200\n").unwrap();
        let hosts = parse_ssh_config(&std::fs::read_to_string(ssh.join("config")).unwrap(), &|arg| {
            include_paths(arg, &ssh, Some(&root)).iter().filter_map(|path| text_of_file(path)).collect()
        });
        assert_eq!(names(&hosts), ["x", "mine"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_description_says_which_is_in_front_and_what_is_wrong() {
        let mut machines = Machines::new("laptop".into(), vec![]);
        let mut chip = remote("devbox", Status::Failed);
        chip.host = Some("me@devbox".into());
        chip.attention = 1;
        machines.chips.push(chip);
        machines.active = 1;
        assert_eq!(
            machines.describe(),
            "  machine laptop\n> machine devbox [failed] [attention] (me@devbox)\n"
        );
    }

    #[test]
    fn a_computer_that_does_not_answer_says_so_in_its_line_only_while_it_is_up() {
        let mut machines = Machines::new("laptop".into(), vec![]);
        machines.chips.push(remote("box", Status::Ready));
        assert!(!machines.is_quiet("box"));
        machines.quiet.push("box".into());
        assert!(machines.is_quiet("box") && !machines.is_quiet("laptop"));
        assert_eq!(machines.describe(), "> machine laptop\n  machine box [no answer] (box.example.org)\n");
        // A computer that is being picked up again says that, and not the other: its own banner is the one to read.
        machines.chips[1].status = Status::Reconnecting(2);
        assert!(machines.describe().contains("machine box [reconnecting, try 2]") && !machines.describe().contains("no answer"));
        // And what asks for a computer that is ready still finds it so: a quiet link is an up link.
        machines.chips[1].status = Status::Ready;
        assert_eq!(machines.chips[1].status, Status::Ready);
        assert_eq!((NO_ANSWER_CHIP, RETRY_NOW), ("No answer", "Retry now"));
    }
}

/// What the row of a computer says in the moments after the button of a new try was pressed (`RETRY_SHOWN`).
#[cfg(test)]
#[path = "machines_retry_tests.rs"]
mod retry_tests;
