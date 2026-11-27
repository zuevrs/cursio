//! Whether the window holds a computer over ssh: the person's word, `Disconnect`, beside how its link stands. A computer that was disconnected keeps its entry in the file and holds
//! nothing: its panes are let go of as removing it lets them go (what runs there carries on), nothing opens it by itself when the window starts, nothing asks it what its agents do, and
//! the list of the tabs has it in the closed section `Disconnected` with a `Connect` button. The file keeps the names as one key, `computers_disconnected`; this is the table of what each
//! of the two verbs does to a computer by how it is held, and the few functions that read and write that key's list the way the order of the computers does (`machine_order`).

use super::Status;
use crate::config::MachineConfig;

/// How a computer of the list is held now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// The person disconnected it: the entry is kept and nothing is held, asked or opened by itself.
    Disconnected,
    /// In the list, not open, and not disconnected: nothing has asked for a connection to it in this run.
    Idle,
    /// ssh is asked to reach it, or its link dropped and is picked up again.
    Connecting,
    /// Open, and its link is up.
    Connected,
    /// It could not be reached, or no waiting mends its link: a person has to do something first.
    Failed,
}

/// What a person asks of a computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// Let its panes go and keep its entry.
    Disconnect,
    /// Take it off the list of the disconnected and reach it: also what opening it, or trying it again, comes to.
    Connect,
}

impl Presence {
    /// How a computer is held, from how its link stands when it is open (`status`, none when it is not) and from the file's list (`disconnected`). The list is the person's word, so it comes
    /// first: a link that is still up for the moment the file says so is on its way to being let go of.
    pub fn of(status: Option<Status>, disconnected: bool) -> Presence {
        if disconnected {
            return Presence::Disconnected;
        }
        match status {
            None => Presence::Idle,
            Some(Status::Ready) => Presence::Connected,
            Some(Status::Connecting | Status::Reconnecting(_)) => Presence::Connecting,
            Some(Status::Failed | Status::Stuck(_)) => Presence::Failed,
        }
    }

    /// How it is held after the person's `verb`, or none when the verb changes nothing for a computer that is held so: one that is disconnected cannot be disconnected again, and one
    /// that is connected, or being reached, has nothing to connect. An idle one and one that could not be reached are connected by the try, and any of the others is let go of.
    pub fn after(self, verb: Verb) -> Option<Presence> {
        match (self, verb) {
            (Presence::Disconnected, Verb::Disconnect) => None,
            (_, Verb::Disconnect) => Some(Presence::Disconnected),
            (Presence::Disconnected | Presence::Idle | Presence::Failed, Verb::Connect) => Some(Presence::Connecting),
            (Presence::Connecting | Presence::Connected, Verb::Connect) => None,
        }
    }

    /// Whether the verb does anything to a computer that is held so.
    pub fn can(self, verb: Verb) -> bool {
        self.after(verb).is_some()
    }
}

/// Whether the list of the disconnected names the computer called `name`: found as the order of the computers finds one, so that the blanks and the capitals round a name do not tell two apart.
pub fn is_in(list: &[String], name: &str) -> bool {
    crate::machine_order::place(list, name).is_some()
}

/// The list with `name` after the others; a computer that it names already stays where it stood.
pub fn with(list: &[String], name: &str) -> Vec<String> {
    let mut now = list.to_vec();
    if !name.trim().is_empty() && !is_in(&now, name) {
        now.push(name.trim().to_string());
    }
    now
}

/// The list without the computer called `name`.
pub fn without(list: &[String], name: &str) -> Vec<String> {
    list.iter().filter(|named| !named.trim().eq_ignore_ascii_case(name.trim())).cloned().collect()
}

/// The list the file should have after the person's `verb` for the computer called `name`: `Disconnect` puts the name on it, `Connect` takes it off.
pub fn list_after(list: &[String], name: &str, verb: Verb) -> Vec<String> {
    match verb {
        Verb::Disconnect => with(list, name),
        Verb::Connect => without(list, name),
    }
}

/// The computers of the file that the list names, in the order the file has them (the person's order of the computers). A name that no computer has is passed over, as the order of the
/// computers passes it.
pub fn listed<'a>(list: &[String], machines: &'a [MachineConfig]) -> Vec<&'a MachineConfig> {
    machines.iter().filter(|machine| is_in(list, machine.name.trim())).collect()
}
