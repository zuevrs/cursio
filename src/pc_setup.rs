//! What the page `Set up this PC` of the settings stands on: the facts about this PC that decide whether a Mac can open tabs and agents on it, and the four steps that those facts make.
//!
//! A Mac reaches a Windows PC the way it reaches any computer (`remote`): over ssh, and, since the PC has no `sh`, with the place of Cursio there given as the Computer's `command` (`remote_windows`). So four
//! things have to be right, and the page looks at each while it is open: where Cursio is on this PC (that place is the command), that OpenSSH Server runs and port 22 is let in on a network that Windows calls
//! Private, that the Mac's key is in the file sshd reads and that the file is closed to everyone else, and the two things a person types on the Mac.
//!
//! Nothing here changes the PC, and nothing asks for the rights of an administrator. A look only reads (`probe`); what has to be changed is a text for the person to paste into a PowerShell that they opened as an
//! administrator themselves (`texts`), which the page shows before it is copied. Reading and verdicts are apart: a look gives `Facts`, which are also a text of `key=value` lines (`Facts::parse`, the form that the
//! one script of the look prints and that a scripted run is given), and `steps` makes the four steps of them and says nothing in words, so the verdicts are tested on any system and the page puts the words round them.

use crate::term_images::decode_base64;

mod probe;
mod texts;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod look_tests;

// What the page asks of this module: the look, whether the page is listed at all, and the placeholder. A headless build compiles the module for its tests only and has no page that asks.
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use probe::{gather, stood_in};
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use texts::KEY_PLACEHOLDER;

/// What kind of account Cursio runs as, which decides the file sshd reads the keys from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Account {
    /// A member of Administrators, also when this window is not elevated (a member of the group usually is not): sshd reads the one file that the administrators share.
    Administrator,
    /// Anyone else: sshd reads the file in the person's own `.ssh` folder.
    Standard,
    #[default]
    Unknown,
}

/// How a service starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Automatic,
    Manual,
    Disabled,
    Unknown,
}

/// How OpenSSH Server stands as a service of Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sshd {
    #[default]
    Unknown,
    Absent,
    Stopped,
    Running(Start),
}

/// What answers on port 22 of this PC, asked from this PC itself: the firewall is not in the way of a program that asks from inside, so this says that something listens and that it speaks ssh, and
/// not that a Mac gets through.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Port {
    #[default]
    Unknown,
    /// ssh: its first line, as it says it.
    Ssh(String),
    /// Something answers that is not ssh.
    Other,
    Silent,
}

/// What Windows calls a network, which decides whether the firewall lets OpenSSH in on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Public,
    Private,
    /// A network of a domain that this PC has joined: where a rule names the kinds it holds for, this is a kind of its own.
    Domain,
}

impl Kind {
    /// The number that a rule's list of kinds gives each kind: Domain 1, Private 2, Public 4 (a rule that is for all of them says 0).
    fn bit(self) -> u8 {
        match self {
            Kind::Domain => 1,
            Kind::Private => 2,
            Kind::Public => 4,
        }
    }

    /// The number that `Get-NetConnectionProfile` gives a network's category: Public 0, Private 1, DomainAuthenticated 2.
    fn of_number(number: u32) -> Option<Kind> {
        match number {
            0 => Some(Kind::Public),
            1 => Some(Kind::Private),
            2 => Some(Kind::Domain),
            _ => None,
        }
    }
}

/// A network that this PC knows: its place in the list of adapters (what `Set-NetConnectionProfile` takes), its kind, whether it is connected now, and the name Windows shows for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub index: u32,
    pub kind: Kind,
    pub up: bool,
    pub name: String,
}

impl Network {
    /// Whether the firewall's rule for OpenSSH may be open on it: a Private network or one of a domain.
    fn lets_ssh_in(&self) -> bool {
        matches!(self.kind, Kind::Private | Kind::Domain)
    }
}

/// The rule of the firewall that Windows makes when it adds OpenSSH Server (`OpenSSH-Server-In-TCP`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    #[default]
    Unknown,
    Absent,
    /// There: whether it is on, and the kinds of network it holds for (`Kind::bit`, 0 for all of them).
    Present { enabled: bool, profiles: u8 },
}

impl Rule {
    /// Whether the rule is on and holds for networks of this kind.
    fn covers(self, kind: Kind) -> bool {
        matches!(self, Rule::Present { enabled: true, profiles } if profiles == 0 || profiles & kind.bit() != 0)
    }
}

/// How the file that sshd reads the keys from stands, as far as this window can tell without the rights of an administrator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keys {
    #[default]
    Unknown,
    Missing,
    /// There, and this window may not open it: its size when the folder says it.
    Closed { len: Option<u64> },
    /// There, and read: how many lines of it are a public key.
    Readable { keys: usize },
}

/// A group that can open the key file and should not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Everyone,
    Users,
    AuthenticatedUsers,
    /// Anyone else that the list names.
    Other,
}

impl Who {
    /// The group a security identifier names, for the few that a default Windows puts on a file that should have been closed.
    fn of_sid(sid: &str) -> Who {
        match sid.trim() {
            "S-1-1-0" => Who::Everyone,
            "S-1-5-32-545" => Who::Users,
            "S-1-5-11" => Who::AuthenticatedUsers,
            _ => Who::Other,
        }
    }
}

/// The access list of the key file, where it could be read: nobody but the administrators, SYSTEM and (for a person's own file) the person, or the others that it names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Acl {
    #[default]
    Unknown,
    Closed,
    Open(Vec<Who>),
}

/// Where a Mac finds Cursio on this PC: the path, and whether it is the launcher that follows updates (which a `command` should point at) and not a program of one build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: String,
    pub launcher: bool,
}

/// Everything a look at this PC found. What a look could not tell stays `Unknown` (or none): a page never takes the absence of a fact for a fact.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The name of this PC and of the account, as a Mac writes them in `user@pc`.
    pub pc: String,
    pub user: String,
    /// The security identifier of the account, which the access list of its own key file may name.
    pub sid: Option<String>,
    pub account: Account,
    /// Whether this window runs with the full rights of an administrator (it started from a PowerShell that was run as one).
    pub elevated: bool,
    pub cursio: Option<Place>,
    pub sshd: Sshd,
    pub port: Port,
    pub rule: Rule,
    /// The networks that this PC knows: none when the list could not be read, and an empty list when it was and no network is there.
    pub networks: Option<Vec<Network>>,
    /// The key file that sshd reads for this account, and whether it is the one that administrators share.
    pub key_path: String,
    pub key_shared: bool,
    pub keys: Keys,
    pub acl: Acl,
    /// The IPv4 addresses of this PC, each with the place of its adapter in the list (the `index` of a network), which a Mac may use where the name of the PC is not known to it.
    pub addresses: Vec<Address>,
}

/// An address of this PC and the adapter that has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub ip: String,
    pub index: u32,
}

impl Facts {
    /// The address that a Mac may use for this PC: one of an adapter that is connected, and of one that lets ssh in before any other. A PC has more adapters than the one a Mac is on (the one of WSL and of a
    /// virtual machine are there as long as they run), so an address of an adapter that is not a network that is up is not offered.
    pub fn address(&self) -> Option<&str> {
        let networks = self.networks.as_deref().unwrap_or_default();
        let on = |wanted: fn(&Network) -> bool| {
            self.addresses.iter().find(|address| networks.iter().any(|network| network.index == address.index && network.up && wanted(network)))
        };
        on(Network::lets_ssh_in).or_else(|| on(|_| true)).map(|address| address.ip.as_str())
    }

    /// The facts of a text of `key=value` lines, which is what the script of a look prints and what a scripted run is given in a file. A line that is not understood, a key that is not known and a value that is
    /// not a value of its key are passed over, and what is not said stays unknown: a text that was cut off (a look that was stopped) gives the facts that came before the cut.
    pub fn parse(text: &str) -> Facts {
        let mut facts = Facts::default();
        let (mut service, mut status, mut start) = (None::<&str>, None::<u32>, Start::Unknown);
        let (mut rule, mut enabled, mut profiles) = (None::<&str>, None::<bool>, 0_u8);
        let mut listed = false;
        let mut networks = Vec::new();
        let (mut key, mut len, mut count) = (None::<&str>, None::<u64>, 0_usize);
        let (mut cursio, mut launcher) = (None::<&str>, false);
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let (name, value) = (name.trim(), value.trim());
            let number = value.parse::<u32>().ok();
            match name {
                "pc" => facts.pc = value.to_string(),
                "user" => facts.user = value.to_string(),
                "sid" if value.starts_with("S-1-") => facts.sid = Some(value.to_string()),
                "account" => {
                    facts.account = match value {
                        "administrator" => Account::Administrator,
                        "standard" => Account::Standard,
                        _ => Account::Unknown,
                    }
                }
                "elevated" => facts.elevated = value == "1",
                "cursio" if !value.is_empty() => cursio = Some(value),
                "cursio_launcher" => launcher = value == "1",
                "sshd" => match number {
                    Some(number) => status = Some(number),
                    None => service = Some(value),
                },
                "sshd_start" => {
                    start = match number {
                        Some(0..=2) => Start::Automatic,
                        Some(3) => Start::Manual,
                        Some(4) => Start::Disabled,
                        _ => Start::Unknown,
                    }
                }
                "port" => {
                    facts.port = match value {
                        "other" => Port::Other,
                        "silent" => Port::Silent,
                        _ => match value.strip_prefix("ssh:") {
                            Some(banner) => Port::Ssh(banner.to_string()),
                            None => Port::Unknown,
                        },
                    }
                }
                "rule" => rule = Some(value),
                "rule_enabled" => enabled = Some(value == "1"),
                "rule_profile" => profiles = number.and_then(|number| u8::try_from(number).ok()).unwrap_or(0),
                "net" => networks.extend(network_of(value)),
                "nets" => listed = value == "done",
                "key_path" => facts.key_path = value.to_string(),
                "key_shared" => facts.key_shared = value == "1",
                "key" => key = Some(value),
                "key_len" => len = value.parse().ok(),
                "key_count" => count = value.parse().unwrap_or(0),
                "acl" => {
                    facts.acl = if value.is_empty() {
                        Acl::Closed
                    } else {
                        Acl::Open(value.split(',').map(Who::of_sid).collect())
                    }
                }
                "addr" => {
                    let mut parts = value.split('|');
                    let ip = parts.next().unwrap_or_default().trim();
                    let index = parts.next().and_then(|index| index.trim().parse().ok());
                    if let Some(index) = index.filter(|_| !ip.is_empty() && !facts.addresses.iter().any(|known| known.ip == ip)) {
                        facts.addresses.push(Address { ip: ip.to_string(), index });
                    }
                }
                _ => {}
            }
        }
        facts.cursio = cursio.map(|path| Place { path: path.to_string(), launcher });
        facts.sshd = match (service, status) {
            (_, Some(1 | 3 | 6 | 7)) => Sshd::Stopped,
            (_, Some(_)) => Sshd::Running(start),
            (Some("absent"), None) => Sshd::Absent,
            _ => Sshd::Unknown,
        };
        facts.rule = match rule {
            Some("absent") => Rule::Absent,
            Some("present") => Rule::Present { enabled: enabled.unwrap_or(true), profiles },
            _ => Rule::Unknown,
        };
        facts.networks = listed.then_some(networks);
        facts.keys = match key {
            Some("missing") => Keys::Missing,
            Some("closed") => Keys::Closed { len },
            Some("readable") => Keys::Readable { keys: count },
            _ => Keys::Unknown,
        };
        facts
    }
}

/// A network of a `net=` line: `index|category|up|name`, the name as it is or as `b64:` and the base64 of its UTF-8 (the script writes the second, so that no letter of a language is lost to the code page of
/// the console).
fn network_of(value: &str) -> Option<Network> {
    let mut parts = value.splitn(4, '|');
    let index = parts.next()?.trim().parse().ok()?;
    let kind = Kind::of_number(parts.next()?.trim().parse().ok()?)?;
    let up = parts.next()?.trim() == "1";
    let name = parts.next()?.trim();
    let name = match name.strip_prefix("b64:") {
        Some(coded) => String::from_utf8(decode_base64(coded.as_bytes())?).ok()?,
        None => name.to_string(),
    };
    Some(Network { index, kind, up, name })
}

/// The four steps, in the order the page has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// Where Cursio is on this PC: the command that a Mac runs.
    Cursio,
    /// OpenSSH Server runs, and port 22 is let in on a Private network.
    OpenSsh,
    /// The Mac's key is in the file sshd reads, and the file is closed to everyone else.
    Key,
    /// The two things a person types on the Mac.
    Mac,
}

impl Which {
    pub const ALL: [Which; 4] = [Which::Cursio, Which::OpenSsh, Which::Key, Which::Mac];

    /// The name that a script and a test know the step by.
    pub fn name(self) -> &'static str {
        match self {
            Which::Cursio => "cursio",
            Which::OpenSsh => "openssh",
            Which::Key => "key",
            Which::Mac => "mac",
        }
    }
}

/// How a step stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The look is not in yet.
    Looking,
    Ready,
    /// Something has to be done, and the step says what.
    Todo,
    /// The look could not tell.
    Unsure,
    /// Not before the steps above it are ready (the step of the Mac).
    Waits,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Looking => "looking",
            State::Ready => "ready",
            State::Todo => "todo",
            State::Unsure => "unsure",
            State::Waits => "waits",
        }
    }
}

/// What a line of a step judges: right, wrong, not known, or a plain fact that is neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Good,
    Care,
    Unsure,
    Quiet,
}

/// What a line of a step says, by its facts and not by words: the page has the words, so that a verdict is tested without them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Say {
    CursioAt { path: String, launcher: bool },
    CursioUnknown,
    SshdAbsent,
    SshdStopped,
    SshdNotAutomatic(Start),
    SshdRuns,
    SshdUnknown,
    PortAnswers(String),
    PortNotSsh,
    PortSilent,
    PortUnknown,
    NetworkPrivate(String),
    NetworkDomain(String),
    NetworkPublic(String),
    NetworkPublicOpen(String),
    NoNetwork,
    NetworkUnknown,
    RuleOpen,
    RuleUnknown,
    RuleAbsent,
    RuleOff,
    RuleNotFor(Kind),
    KeyPlace { path: String, shared: bool },
    KeyMissing,
    KeyEmpty,
    KeyHolds(usize),
    KeyThere,
    KeyUnknown,
    AccessClosed { inferred: bool },
    AccessOpen(Vec<Who>),
    AccessUnknown,
}

impl Say {
    /// A short name that does not change with the language, for a script that reads what the page says.
    pub fn code(&self) -> String {
        match self {
            Say::CursioAt { launcher: true, .. } => "cursio-launcher".to_string(),
            Say::CursioAt { launcher: false, .. } => "cursio-program".to_string(),
            Say::CursioUnknown => "cursio-unknown".to_string(),
            Say::SshdAbsent => "sshd-absent".to_string(),
            Say::SshdStopped => "sshd-stopped".to_string(),
            Say::SshdNotAutomatic(_) => "sshd-not-automatic".to_string(),
            Say::SshdRuns => "sshd-runs".to_string(),
            Say::SshdUnknown => "sshd-unknown".to_string(),
            Say::PortAnswers(_) => "port-answers".to_string(),
            Say::PortNotSsh => "port-not-ssh".to_string(),
            Say::PortSilent => "port-silent".to_string(),
            Say::PortUnknown => "port-unknown".to_string(),
            Say::NetworkPrivate(_) => "network-private".to_string(),
            Say::NetworkDomain(_) => "network-domain".to_string(),
            Say::NetworkPublic(_) => "network-public".to_string(),
            Say::NetworkPublicOpen(_) => "network-public-open".to_string(),
            Say::NoNetwork => "network-none".to_string(),
            Say::NetworkUnknown => "network-unknown".to_string(),
            Say::RuleOpen => "rule-open".to_string(),
            Say::RuleUnknown => "rule-unknown".to_string(),
            Say::RuleAbsent => "rule-absent".to_string(),
            Say::RuleOff => "rule-off".to_string(),
            Say::RuleNotFor(_) => "rule-not-for".to_string(),
            Say::KeyPlace { shared: true, .. } => "key-place-shared".to_string(),
            Say::KeyPlace { shared: false, .. } => "key-place-own".to_string(),
            Say::KeyMissing => "key-missing".to_string(),
            Say::KeyEmpty => "key-empty".to_string(),
            Say::KeyHolds(_) => "key-holds".to_string(),
            Say::KeyThere => "key-there".to_string(),
            Say::KeyUnknown => "key-unknown".to_string(),
            Say::AccessClosed { inferred: true } => "access-closed-inferred".to_string(),
            Say::AccessClosed { inferred: false } => "access-closed".to_string(),
            Say::AccessOpen(_) => "access-open".to_string(),
            Say::AccessUnknown => "access-unknown".to_string(),
        }
    }
}

/// One line of a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub mark: Mark,
    pub say: Say,
}

fn line(mark: Mark, say: Say) -> Line {
    Line { mark, say }
}

/// The two things that a person types on the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typing {
    /// The box of `Add a computer`: `user@pc`.
    Host,
    /// The line of the Computer's entry in the settings file that says where Cursio is there.
    Command,
}

/// A thing to type on the Mac, as it is typed (and as it is copied), and for the host the same by the address of this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    pub what: Typing,
    pub text: String,
    pub address: Option<String>,
}

/// One of the four steps with what the look found for it and what is to be pasted into PowerShell (as an administrator) when something is to be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub which: Which,
    pub state: State,
    pub lines: Vec<Line>,
    /// The commands that make the step right, one to a line, for the person to paste: none when nothing is to be done.
    pub commands: Option<String>,
    pub typed: Vec<Typed>,
}

/// The four steps before the first look is in.
pub fn looking() -> Vec<Step> {
    Which::ALL.iter().map(|&which| Step { which, state: State::Looking, lines: Vec::new(), commands: None, typed: Vec::new() }).collect()
}

/// The four steps of the facts of a look.
pub fn steps(facts: &Facts) -> Vec<Step> {
    let cursio = cursio_step(facts);
    let ssh = ssh_step(facts);
    let key = key_step(facts);
    let mac = mac_step(facts, [cursio.state, ssh.state, key.state]);
    vec![cursio, ssh, key, mac]
}

/// How a step stands by its lines: ready when every line that judges says it is right, to do when one says it is not, and not sure otherwise.
fn state_of(lines: &[Line]) -> State {
    let judged = || lines.iter().filter(|line| line.mark != Mark::Quiet);
    if lines.iter().any(|line| line.mark == Mark::Care) {
        State::Todo
    } else if judged().count() > 0 && judged().all(|line| line.mark == Mark::Good) {
        State::Ready
    } else {
        State::Unsure
    }
}

fn cursio_step(facts: &Facts) -> Step {
    let lines = vec![match &facts.cursio {
        Some(place) => line(Mark::Good, Say::CursioAt { path: place.path.clone(), launcher: place.launcher }),
        None => line(Mark::Unsure, Say::CursioUnknown),
    }];
    Step { which: Which::Cursio, state: state_of(&lines), lines, commands: None, typed: Vec::new() }
}

/// What the commands of the second step have to do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SshNeeds {
    pub install: bool,
    pub start: bool,
    pub automatic: bool,
    pub make_rule: bool,
    pub enable_rule: bool,
    pub widen_rule: bool,
    pub private: Vec<u32>,
}

impl SshNeeds {
    fn any(&self) -> bool {
        *self != SshNeeds::default()
    }
}

fn ssh_step(facts: &Facts) -> Step {
    let mut lines = Vec::new();
    let mut needs = SshNeeds::default();
    match facts.sshd {
        Sshd::Absent => {
            lines.push(line(Mark::Care, Say::SshdAbsent));
            needs.install = true;
            needs.start = true;
        }
        Sshd::Stopped => {
            lines.push(line(Mark::Care, Say::SshdStopped));
            needs.start = true;
        }
        Sshd::Running(start @ (Start::Manual | Start::Disabled)) => {
            lines.push(line(Mark::Care, Say::SshdNotAutomatic(start)));
            needs.automatic = true;
        }
        Sshd::Running(_) => lines.push(line(Mark::Good, Say::SshdRuns)),
        Sshd::Unknown => {
            lines.push(line(Mark::Unsure, Say::SshdUnknown));
            needs.install = true;
            needs.start = true;
        }
    }
    // A service that does not run answers nothing, and the line above has said so.
    if matches!(facts.sshd, Sshd::Running(_)) {
        lines.push(match &facts.port {
            Port::Ssh(banner) => line(Mark::Good, Say::PortAnswers(banner.clone())),
            Port::Other => line(Mark::Care, Say::PortNotSsh),
            Port::Silent => line(Mark::Care, Say::PortSilent),
            Port::Unknown => line(Mark::Unsure, Say::PortUnknown),
        });
    }
    // The rule has to hold for the kind of network that a Mac reaches this PC on: the one that is open to ssh now (a Public one too, where the rule holds for it), or, where none is, a Private one, which is what a Public one is made.
    let mut wanted = Kind::Private;
    match &facts.networks {
        None => lines.push(line(Mark::Unsure, Say::NetworkUnknown)),
        Some(networks) => {
            let up: Vec<&Network> = networks.iter().filter(|network| network.up).collect();
            if up.is_empty() {
                lines.push(line(Mark::Care, Say::NoNetwork));
            } else if let Some(open) = up.iter().find(|network| network.lets_ssh_in()) {
                let name = open.name.clone();
                lines.push(line(Mark::Good, if open.kind == Kind::Domain { Say::NetworkDomain(name) } else { Say::NetworkPrivate(name) }));
                wanted = open.kind;
            } else if facts.rule.covers(Kind::Public) {
                // A rule that is on and holds for Public networks lets ssh in on this PC's, whatever Windows calls it: nothing is asked to change.
                for network in &up {
                    lines.push(line(Mark::Good, Say::NetworkPublicOpen(network.name.clone())));
                }
                wanted = Kind::Public;
            } else {
                for network in &up {
                    lines.push(line(Mark::Care, Say::NetworkPublic(network.name.clone())));
                    needs.private.push(network.index);
                }
            }
        }
    }
    match facts.rule {
        Rule::Unknown => lines.push(line(Mark::Unsure, Say::RuleUnknown)),
        Rule::Absent => {
            lines.push(line(Mark::Care, Say::RuleAbsent));
            needs.make_rule = true;
        }
        Rule::Present { enabled: false, .. } => {
            lines.push(line(Mark::Care, Say::RuleOff));
            needs.enable_rule = true;
        }
        rule @ Rule::Present { .. } if !rule.covers(wanted) => {
            lines.push(line(Mark::Care, Say::RuleNotFor(wanted)));
            needs.widen_rule = true;
        }
        Rule::Present { .. } => lines.push(line(Mark::Good, Say::RuleOpen)),
    }
    let commands = needs.any().then(|| texts::ssh_commands(&needs));
    Step { which: Which::OpenSsh, state: state_of(&lines), lines, commands, typed: Vec::new() }
}

/// What the commands of the third step have to do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyNeeds {
    pub add_key: bool,
    pub close_access: bool,
}

/// How the access list of the key file stands, from what was read of it or, where it could not be read, from what a window that is not run as an administrator can do with the file.
enum Access {
    Closed { inferred: bool },
    Open(Vec<Who>),
    Unknown,
}

fn access(facts: &Facts) -> Access {
    match &facts.acl {
        Acl::Closed => Access::Closed { inferred: false },
        Acl::Open(who) => Access::Open(who.clone()),
        Acl::Unknown => {
            // The file that the administrators share is closed to every program that is not run as an administrator, and a window that is not elevated is one: that it could not be opened is the list at work, and
            // that it could be is the list being too open. A person's own file is always open to that person, so it tells nothing.
            let blind = facts.key_shared && facts.account == Account::Administrator && !facts.elevated;
            match (&facts.keys, blind) {
                (Keys::Closed { .. }, true) => Access::Closed { inferred: true },
                (Keys::Readable { .. }, true) => Access::Open(Vec::new()),
                _ => Access::Unknown,
            }
        }
    }
}

fn key_step(facts: &Facts) -> Step {
    let mut lines = Vec::new();
    let mut needs = KeyNeeds::default();
    if !facts.key_path.is_empty() {
        lines.push(line(Mark::Quiet, Say::KeyPlace { path: facts.key_path.clone(), shared: facts.key_shared }));
    }
    match facts.keys {
        Keys::Missing => {
            lines.push(line(Mark::Care, Say::KeyMissing));
            needs.add_key = true;
        }
        Keys::Readable { keys: 0 } | Keys::Closed { len: Some(0) } => {
            lines.push(line(Mark::Care, Say::KeyEmpty));
            needs.add_key = true;
        }
        Keys::Readable { keys } => lines.push(line(Mark::Good, Say::KeyHolds(keys))),
        Keys::Closed { .. } => lines.push(line(Mark::Good, Say::KeyThere)),
        Keys::Unknown => lines.push(line(Mark::Unsure, Say::KeyUnknown)),
    }
    // The access list is the file's, so a file that is not there has none to tell of; the commands that make the file close it.
    if !matches!(facts.keys, Keys::Missing | Keys::Unknown) {
        match access(facts) {
            Access::Closed { inferred } => lines.push(line(Mark::Good, Say::AccessClosed { inferred })),
            Access::Open(who) => {
                lines.push(line(Mark::Care, Say::AccessOpen(who)));
                needs.close_access = true;
            }
            Access::Unknown => lines.push(line(Mark::Unsure, Say::AccessUnknown)),
        }
    }
    let commands = (needs.add_key || needs.close_access).then(|| texts::key_commands(facts, &needs));
    Step { which: Which::Key, state: state_of(&lines), lines, commands, typed: Vec::new() }
}

fn mac_step(facts: &Facts, above: [State; 3]) -> Step {
    let mut typed = Vec::new();
    if !facts.user.is_empty() && !facts.pc.is_empty() {
        typed.push(Typed { what: Typing::Host, text: texts::host(&facts.user, &facts.pc), address: facts.address().map(|address| texts::host(&facts.user, address)) });
    }
    if let Some(place) = &facts.cursio {
        typed.push(Typed { what: Typing::Command, text: texts::command_line(&place.path), address: None });
    }
    let state = if typed.len() < 2 {
        State::Unsure
    } else if above.iter().all(|state| *state == State::Ready) {
        State::Ready
    } else {
        State::Waits
    };
    Step { which: Which::Mac, state, lines: Vec::new(), commands: None, typed }
}
