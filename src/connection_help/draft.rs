//! The report that a help Thread is begun with: built from a fixed list of fields, shown to the person, and cut down by them before anything is made of it.
//!
//! What may be in it is the ALLOWLIST `Field::ALL` and nothing else: the version of Cursio, the kind of system, the name of the agent, what went wrong and how it was seen, whether the program
//! and the sign-in were found, which kind of account, which kind of computer, the exit code and how long a wait went on. Every value is made from an enum, a number or the agent's name, never from
//! a line that a program printed: no key, no environment, no log, no prompt, no file and no path can reach the report because nothing in it is read from one. The name of the agent, the one
//! piece of free text, and every value after it, still pass through `scrub`, which takes out what has the shape of a key, a home folder or a path, so a name that somebody wrote into the
//! configuration cannot carry one in.
//!
//! The person sees every field with the reason it is there and removes any of them; the text is made again from what is left (`Snapshot::text`), and what they see is exactly what the new Thread
//! gets in its field, where they may still edit it before sending it.

use super::case::{Account, Case, Machine};
use super::steps::Standing;
use super::trouble::{Phase, Seen, Trouble};
use crate::adapters::Reason;
use crate::thread_states::ended::Why;
use crate::thread_states::errors_form::Cause;

/// What may be in a report. A field that is not in this list cannot be added: `Snapshot::of` builds the items from it and `set_included` knows no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// The version of Cursio.
    Cursio,
    /// The kind of system and chip: `macos aarch64`.
    System,
    /// The name of the agent.
    Agent,
    /// What is wrong, in the help's own words.
    Problem,
    /// How it was seen: which program ended, which cause the failure had, which wait.
    Seen,
    /// Whether the agent's program was found.
    Program,
    /// Whether the agent is signed in, where it can say.
    SignedIn,
    /// Whether an account of Cursio's is named, and no name.
    Account,
    /// Whether the Thread is on this computer or on another.
    Computer,
    /// The code the program ended with.
    ExitCode,
    /// How long a wait went on, to the ten seconds.
    Waited,
}

impl Field {
    /// Every field there can be, in the order of the report.
    pub const ALL: [Field; 11] = [
        Field::Cursio,
        Field::System,
        Field::Agent,
        Field::Problem,
        Field::Seen,
        Field::Program,
        Field::SignedIn,
        Field::Account,
        Field::Computer,
        Field::ExitCode,
        Field::Waited,
    ];

    /// The name of the field in the report and in the sheet.
    pub fn label(self) -> &'static str {
        match self {
            Field::Cursio => tr!("Cursio"),
            Field::System => tr!("System"),
            Field::Agent => tr!("Agent"),
            Field::Problem => tr!("Problem"),
            Field::Seen => tr!("What happened"),
            Field::Program => tr!("Program found"),
            Field::SignedIn => tr!("Signed in"),
            Field::Account => tr!("Account"),
            Field::Computer => tr!("Computer"),
            Field::ExitCode => tr!("Exit code"),
            Field::Waited => tr!("Waited"),
        }
    }

    /// Why the field is in the list, said beside it in the sheet.
    pub fn why(self) -> &'static str {
        match self {
            Field::Cursio => tr!("So the answer fits this version"),
            Field::System => tr!("Steps differ between systems"),
            Field::Agent => tr!("Which agent this is about"),
            Field::Problem => tr!("What Cursio thinks is wrong"),
            Field::Seen => tr!("What Cursio saw, in a few words"),
            Field::Program => tr!("Whether the agent is installed"),
            Field::SignedIn => tr!("Whether the agent says it is signed in"),
            Field::Account => tr!("Only whether one is named, never its name"),
            Field::Computer => tr!("This computer or another, never its name"),
            Field::ExitCode => tr!("A number, nothing the program printed"),
            Field::Waited => tr!("How long nothing answered"),
        }
    }
}

/// What a report is built with that is not about the case: the version of Cursio and the kind of system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Environment {
    pub cursio: String,
    pub system: String,
}

impl Environment {
    /// This build, on this system.
    pub fn here() -> Environment {
        Environment { cursio: env!("CARGO_PKG_VERSION").to_string(), system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH) }
    }
}

/// One field of the report as it stands: its value, and whether the person has it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub field: Field,
    pub value: String,
    pub included: bool,
}

/// The report: a list of items from the allowlist, each with its value and whether it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    items: Vec<Item>,
    /// Remember the choice alone when a check temporarily has no value for an excluded field.
    absent_exclusions: Vec<Field>,
}

/// The most that the name of an agent may be: a name of a card is a few words, and a longer one is somebody's text.
const MOST_NAME: usize = 48;

impl Snapshot {
    /// The report of a case, with every field in. Fields that have nothing to say (no exit code, no wait) are not in the list at all.
    pub fn of(case: &Case, trouble: Trouble, env: &Environment) -> Snapshot {
        let mut items = Vec::new();
        let mut add = |field: Field, value: String| items.push(Item { field, value: scrub(&value), included: true });
        add(Field::Cursio, env.cursio.clone());
        add(Field::System, env.system.clone());
        // The name is taken clean before it is cut, so that the cut cannot leave the front of a key or a path that it split.
        add(Field::Agent, crate::graphemes::head(&scrub(&case.agent.name), MOST_NAME).to_string());
        add(Field::Problem, trouble.name().to_string());
        add(Field::Seen, seen_words(&case.seen));
        add_standing(&case.standing, &mut add);
        add(Field::Account, account_words(&case.account).to_string());
        add(Field::Computer, machine_words(&case.machine).to_string());
        if let Some(code) = case.exit_code.filter(|code| *code != 0) {
            add(Field::ExitCode, code.to_string());
        }
        if let Seen::Quiet(quiet) = &case.seen {
            add(Field::Waited, tr_f!("{secs} s", secs = quiet.for_how_long.as_secs() / 10 * 10));
        }
        // The list is in the order of `Field::ALL`, whatever order the code above ran in.
        items.sort_by_key(|item| Field::ALL.iter().position(|field| *field == item.field));
        Snapshot { items, absent_exclusions: Vec::new() }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn is_included(&self, field: Field) -> bool {
        self.items.iter().any(|item| item.field == field && item.included)
    }

    /// Takes a field out of the report, or puts it back. A field that is not in the list (it had nothing to say) stays out.
    pub fn set_included(&mut self, field: Field, included: bool) {
        if let Some(item) = self.items.iter_mut().find(|item| item.field == field) {
            item.included = included;
        }
    }

    /// A report made again from what is true now keeps what the person took out of the one they looked at: a field that was out there is out here, so that a change of the facts never puts back
    /// what they removed.
    pub fn carry_choices(&mut self, from: &Snapshot) {
        let removed = from.items.iter().filter(|item| !item.included).map(|item| item.field);
        for field in removed.chain(from.absent_exclusions.iter().copied()) {
            if let Some(item) = self.items.iter_mut().find(|item| item.field == field) {
                item.included = false;
            } else if !self.absent_exclusions.contains(&field) {
                self.absent_exclusions.push(field);
            }
        }
    }

    /// What the report comes to now: the fields that are in, and nothing of the ones that are out.
    pub fn included(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| item.included)
    }

    /// The text that the new Thread's field is given: one sentence that asks, the fields that are in, and one that says nothing was run. The sentence names the agent only where the field of
    /// its name is in.
    pub fn text(&self) -> String {
        let name = self.included().find(|item| item.field == Field::Agent).map(|item| item.value.clone());
        let ask = match name {
            Some(name) => tr_f!("{agent} does not work in Cursio. Please help me find out what is wrong and what to do next.", agent = name),
            None => tr!("An agent does not work in Cursio. Please help me find out what is wrong and what to do next.").to_string(),
        };
        let mut text = ask;
        let lines: Vec<String> = self.included().map(|item| format!("{}: {}", item.field.label(), item.value)).collect();
        if !lines.is_empty() {
            text.push_str("\n\n");
            text.push_str(&lines.join("\n"));
        }
        text.push_str("\n\n");
        text.push_str(tr!("Tell me what to try on my own computer, and what each step does. I have not run anything yet."));
        text
    }

    /// A number that is the same for the same report and another when a field, a value or a choice differs: what says that a report that was looked at is not the one that would be made now.
    pub fn digest(&self) -> u64 {
        // FNV-1a over what the text is made of; the number only has to differ when the report does.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |bytes: &[u8]| {
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            hash ^= 0xff;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for item in &self.items {
            feed(&[item.field as u8, u8::from(item.included)]);
            feed(item.value.as_bytes());
        }
        hash
    }
}

fn add_standing(standing: &Standing, add: &mut impl FnMut(Field, String)) {
    let word = |found: Option<bool>| match found {
        Some(true) => tr!("yes"),
        Some(false) => tr!("no"),
        None => tr!("not known"),
    };
    if standing.program_here.is_some() {
        add(Field::Program, word(standing.program_here).to_string());
    }
    if standing.signed_in.is_some() {
        add(Field::SignedIn, word(standing.signed_in).to_string());
    }
}

fn account_words(account: &Account) -> &'static str {
    match account {
        Account::InUse => tr!("the agent's own sign-in"),
        Account::Named(_) => tr!("a key that is set for it"),
    }
}

fn machine_words(machine: &Machine) -> &'static str {
    match machine {
        Machine::ThisComputer => tr!("this computer"),
        Machine::Computer(_) => tr!("another computer, over ssh"),
    }
}

/// How the window saw it, in a few words and no text of anybody's.
fn seen_words(seen: &Seen) -> String {
    match seen {
        Seen::Ended(why) => ended_words(*why),
        Seen::SessionFailed(Some(cause)) => tr_f!("The session could not be opened: {why}", why = cause_words(*cause)),
        Seen::SessionFailed(None) => tr!("The session could not be opened").to_string(),
        Seen::TurnFailed(cause) => tr_f!("A request failed: {why}", why = cause_words(*cause)),
        Seen::Quiet(quiet) => match quiet.phase {
            Phase::Starting => tr!("Nothing answered while the agent was starting").to_string(),
            Phase::Opening => tr!("Nothing answered while the session was opening").to_string(),
            Phase::Reconnecting => tr!("Nothing answered while the link was made again").to_string(),
            Phase::Turn => tr!("Nothing answered while a request was at work").to_string(),
        },
        Seen::NoAgent => tr!("No agent is ready on this computer").to_string(),
        Seen::Nothing => tr!("Nothing wrong was seen").to_string(),
    }
}

fn ended_words(why: Why) -> String {
    match why {
        Why::Stopped => tr!("The agent's program ended").to_string(),
        Why::NotInstalled => tr!("The agent's program was not found").to_string(),
        Why::TimedOut => tr!("The agent did not start in time").to_string(),
        Why::NotReady(reason) => tr_f!("The agent's adapter could not be fetched: {why}", why = reason_words(reason)),
        Why::Refused => tr!("The agent refused to begin a session").to_string(),
        Why::NotStarted => tr!("The agent's program could not be run").to_string(),
    }
}

fn reason_words(reason: Reason) -> &'static str {
    match reason {
        Reason::Certificate => tr!("the certificate of the network was not accepted"),
        Reason::Offline => tr!("there is no way to the package registry"),
        Reason::ProxyLogin => tr!("a proxy wants a sign-in"),
        Reason::Registry => tr!("the registry refused or did not have the package"),
        Reason::DiskFull => tr!("the disk is full"),
        Reason::NoRight => tr!("Cursio may not write to its own folder"),
        Reason::TooSlow => tr!("the install took too long"),
        Reason::Busy => tr!("another start was installing it"),
        Reason::Stopped => tr!("the install was stopped"),
        Reason::NoProgram => tr!("the agent's own program did not come with it"),
        Reason::OldProgram => tr!("the agent's own program is too old"),
    }
}

/// A cause of a failure in a few words of the help's own. The causes that the help is about have words of their own, and every other is `the cause is not known`: the words that the agent
/// said are never repeated.
fn cause_words(cause: Cause) -> &'static str {
    match cause {
        Cause::SignedOut | Cause::SigningInFailed | Cause::NoAllowedModel => tr!("not signed in"),
        Cause::NoAccess | Cause::AccountRefused => tr!("the account may not use it"),
        Cause::Region => tr!("the service is not offered here"),
        Cause::NoAddress => tr!("the name of the service has no address"),
        Cause::NotVerified => tr!("the certificate was not accepted"),
        Cause::Lost => tr!("the connection was lost"),
        Cause::ProxyBlocked => tr!("a proxy blocked the connection"),
        Cause::ProxySignIn => tr!("a proxy wants a sign-in"),
        Cause::TimedOut | Cause::NoAnswer | Cause::DidNotStart => tr!("no answer in time"),
        Cause::InUse => tr!("another program has the session open"),
        Cause::SessionGone => tr!("the agent no longer has the session"),
        Cause::NotLoaded => tr!("the agent could not load the session"),
        _ => tr!("the cause is not known"),
    }
}

/// Takes out of a text what must not leave: the shapes of keys and the names of secrets (`report::redact`), the person's home folder (`report::shareable`), and any word that is a path of
/// any system (`/Users/anna/x`, `C:\Users\Anna\x`, `\\server\share`, `~/x`, `file:///x`), which is put as `<removed>`.
pub fn scrub(text: &str) -> String {
    mask_paths(&crate::report::shareable(text))
}

/// The marks that end a word for the reading of paths: a blank and what quotes or brackets a path in a sentence.
fn ends_word(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';' | '|')
}

fn mask_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        if looks_like_a_path(word) || crate::report::is_key_shape(word) {
            out.push_str(crate::report::GONE);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for ch in text.chars() {
        if ends_word(ch) {
            flush(&mut word, &mut out);
            out.push(ch);
        } else {
            word.push(ch);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Whether a word is a path of a Mac, a Linux, a Windows or a network share, or a folder that begins with the home mark. A word that only has a slash inside it (`and/or`) is none; one
/// that has a backslash in it is, so that the rest of a Windows path that a space cut in two goes too.
fn looks_like_a_path(word: &str) -> bool {
    let word = word.trim_matches(|ch: char| matches!(ch, '.' | ':' | '!' | '?' | '=' | '-'));
    let bytes = word.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/');
    let rooted = word.starts_with('/') && word.len() > 1 && word[1..].chars().any(char::is_alphanumeric);
    drive || rooted || word.starts_with("~/") || word.starts_with("file:") || word.contains('\\') || word.contains("/Users/") || word.contains("/home/")
}

#[cfg(test)]
mod tests;
