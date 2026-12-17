//! The facts that help with a connection is made from: which agent, where, under which account, what was seen and what a look at the agent found.
//!
//! Plain data and no text that a program or an agent printed. The window builds a `Case` from the pane it was asked in; a test builds one by hand, which is how every rule of the help is tried
//! with no window, no agent and no account.

use super::steps::Standing;
use super::trouble::Seen;

/// An agent, by the key of its card (what scripts and the config know it by) and the name its card gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRef {
    pub key: String,
    pub name: String,
}

/// The computer that a Thread runs on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Machine {
    ThisComputer,
    /// Another computer, by the name the person gave it in Settings.
    Computer(String),
}

impl Machine {
    pub fn is_another(&self) -> bool {
        matches!(self, Machine::Computer(_))
    }

    /// What the sheet calls it, to the person who named it.
    pub fn words(&self) -> String {
        match self {
            Machine::ThisComputer => tr!("This computer").to_string(),
            Machine::Computer(name) => name.clone(),
        }
    }
}

/// The account that an agent runs under, as far as the person told Cursio of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Account {
    /// The agent signs in by itself: no account of Cursio's is named.
    InUse,
    /// A key that is set for the agent outside Cursio (the variable that holds it is named, its value never read): a request is made under that key's account.
    Named(String),
}

impl Account {
    /// What the sheet says of the account, to the person whose account it is.
    pub fn words(&self) -> String {
        match self {
            Account::InUse => tr!("The account the agent is signed in with").to_string(),
            Account::Named(name) => tr_f!("The key in {name}", name = name),
        }
    }
}

/// Everything that is known when help with a connection is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub seen: Seen,
    pub agent: AgentRef,
    /// Where the Thread runs.
    pub machine: Machine,
    /// The account that the Thread's agent runs under.
    pub account: Account,
    pub standing: Standing,
    /// The code that the program ended with, where it is known.
    pub exit_code: Option<i32>,
    /// The Thread is a help Thread: one that this help made, to ask another agent about a connection.
    pub help_thread: bool,
}

impl Case {
    /// A case of an agent on this computer in the account it signs in with, as most are.
    pub fn new(seen: Seen, key: &str, name: &str) -> Case {
        Case {
            seen,
            agent: AgentRef { key: key.to_string(), name: name.to_string() },
            machine: Machine::ThisComputer,
            account: Account::InUse,
            standing: Standing::default(),
            exit_code: None,
            help_thread: false,
        }
    }
}
