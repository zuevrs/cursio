//! Whether the agent that an assistant was set up with can be used now, answered from what is already known: nothing is started, run or asked of the network here.
//!
//! An assistant names two seats (`Seat`): the agent and model that it talks with, and the ones that do its work where those are others. A seat is looked at against three things that the app
//! already holds:
//!
//! - what the computer says of the agent (`agents_health::Health`: is it installed, is it signed in, did its adapter start), made from files by whoever has them (the Agents page, `judge`);
//! - what the agent's session can do (`vendors::session_actions`, the one read of a card's table and of what the agent said in a run): a conversation has to be gone back to, and the work has
//!   to be stopped when the person asks;
//! - the models that the agent offers, where a list is known (a kept list, or what a run said).
//!
//! The agent that was configured is the only one that is asked about. When something is missing the answer says WHAT and offers ONE thing to do (`Next`); it never takes another agent, another model
//! or another account in the place of the one that was set up, and a person is the one who picks again. What is not known is said as not confirmed (`Unconfirmed`) and is no refusal: a computer that
//! does not say whether an agent is signed in (it may be in a keychain) has not said that it is not.

use super::record::{Assistant, Seat};
use crate::agents_health::{Fix, Grade, Health, Kind};
use crate::vendors::session_actions::{Ability, Action, Live, Said, SessionActions, Target};
use crate::vendors::{self, VendorSpec};
use serde::{Deserialize, Serialize};

/// Which of an assistant's two seats is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// The agent that the assistant talks with. A conversation is kept and gone back to, so the agent has to be able to go back to a session.
    Talks,
    /// The agent that does the work, which is the one it talks with unless another was named. A task can be stopped, so the agent has to take a stop.
    Works,
}

impl Part {
    /// What this part needs of the agent beyond words (which Cursio sends itself), and what the session's view says of it.
    fn asks(self, view: &SessionActions) -> (Action, Ability) {
        match self {
            Part::Talks => (Action::Resume, view.resume),
            Part::Works => (Action::Cancel, view.cancel),
        }
    }
}

/// What is in hand about one agent, given by whoever has it. Every field may be left out; what is left out is not confirmed and nothing is guessed for it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts<'a> {
    /// What the computer says of the agent (`agents_health::judge`). Facts that are of another agent are not used.
    pub health: Option<&'a Health>,
    /// The person switched the agent off: it is not started for anyone, an assistant included.
    pub switched_off: bool,
    /// The models that the agent offers, by the names that it gives them. An empty list is no list: a read that found none says nothing.
    pub models: Option<&'a [String]>,
    /// What the agent said in a run of it (`Said`), where one is in hand; the card's record stands where it is not, or where it is of another agent.
    pub said: Option<&'a Said>,
}

/// Something that was not confirmed and did not need to be: the agent may still be used, and a start finds out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unconfirmed {
    /// Nothing was looked at: no facts of this agent on this computer were given.
    Health,
    /// Whether it is signed in: nothing says it, and nothing says it is not.
    SignIn,
    /// Whether the agent can do what this part needs of it.
    Capability(Action),
    /// Whether the agent offers the model that was set up: no list of its models is known.
    Model,
}

/// The agent can be used for this part, as far as what is in hand goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// The key of the agent's card: the agent that was set up.
    pub key: &'static str,
    /// The model that was set up, none for the agent's own choice.
    pub model: Option<String>,
    pub unconfirmed: Vec<Unconfirmed>,
}

/// What is the matter, for a screen or a caller to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// This build has no card for the agent's key.
    UnknownAgent { key: String },
    /// The person switched the agent off.
    SwitchedOff,
    /// Its program is not on this computer.
    NotInstalled,
    /// It said, or its files say, that it is signed out.
    SignedOut,
    /// Something it needs is there and does not work: its program does not start (`Kind::Installed`), or its adapter did not (`Kind::Adapter`). `why` is the computer's own words.
    Faulty { kind: Kind, why: String },
    /// The agent says, or its card records, that it cannot do what this part needs.
    Cannot(Action),
    /// The agent lists its models and the one that was set up is not among them.
    ModelNotOffered { model: String },
}

/// The one thing that a person can do about it. Cursio does none of them on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Choose the agent for this assistant again.
    PickAgent,
    /// Switch the agent on.
    TurnOn,
    /// Put the agent's program on this computer.
    Install,
    /// Sign in with the agent's own sign-in.
    SignIn,
    /// Mend what does not start: the program or the adapter.
    Repair,
    /// Choose a model that the agent offers.
    PickModel,
}

/// A refusal with what is the matter, what to do, and the same in plain words (they name the agent and, where the card has it, the line that does it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub why: Why,
    pub next: Next,
    pub words: String,
}

/// What an agent comes to for one part of an assistant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Ready(Ready),
    Blocked(Blocked),
}

impl Standing {
    /// The reason, where the agent cannot be used.
    pub fn blocked(&self) -> Option<&Blocked> {
        match self {
            Standing::Blocked(blocked) => Some(blocked),
            Standing::Ready(_) => None,
        }
    }
}

impl Assistant {
    /// The seat that does `part`: the work is done by the agent that it talks with unless another was named for it.
    pub fn seat_for(&self, part: Part) -> &Seat {
        match part {
            Part::Talks => &self.talks,
            Part::Works => self.works.as_ref().unwrap_or(&self.talks),
        }
    }

    /// What the agent that is set up for `part` comes to, from `facts` about THAT agent.
    pub fn standing(&self, part: Part, facts: &Facts) -> Standing {
        resolve(self.seat_for(part), part, facts)
    }
}

fn blocked(why: Why, next: Next, words: String) -> Standing {
    Standing::Blocked(Blocked { why, next, words })
}

/// What an action is, in the words that follow "cannot".
fn doing(action: Action) -> &'static str {
    match action {
        Action::Resume => "go back to a conversation",
        Action::Cancel => "stop a task that is running",
        _ => "do what this needs",
    }
}

/// What `seat` comes to for `part`: the agent that it names, its model, and what is known of both. The agent is found by the key of its card and by nothing looser, so that a word that
/// only resembles a key is never taken for another agent's.
pub fn resolve(seat: &Seat, part: Part, facts: &Facts) -> Standing {
    let Some(id) = vendors::by_key(&seat.agent).filter(|id| id.spec().key == seat.agent) else {
        let words = format!("This build has no agent called {}: choose the agent for this assistant again", seat.agent);
        return blocked(Why::UnknownAgent { key: seat.agent.clone() }, Next::PickAgent, words);
    };
    let card = id.spec();
    let name = card.display_name;
    if facts.switched_off {
        return blocked(Why::SwitchedOff, Next::TurnOn, format!("{name} is switched off: switch it on, or choose another agent for this assistant"));
    }
    let mut unconfirmed = Vec::new();
    match facts.health.filter(|health| health.vendor == id) {
        Some(health) => {
            if let Some(stop) = health_stops(card, health, &mut unconfirmed) {
                return Standing::Blocked(stop);
            }
        }
        None => unconfirmed.push(Unconfirmed::Health),
    }

    // What the session can do is read as the Thread reads it, from what the agent said in a run of it where that is in hand and from its card where it is not.
    let own;
    let said = match facts.said.filter(|said| said.agent == card.key) {
        Some(said) => said,
        None => {
            own = Said { agent: card.key.to_string(), ..Said::default() };
            &own
        }
    };
    let view = SessionActions::of(Target { agent: card.key.to_string(), ..Target::default() }, said, &Live::idle());
    let (action, ability) = part.asks(&view);
    match ability {
        Ability::Unsupported(_) => {
            let words = format!("{name} cannot {}: choose another agent for this assistant", doing(action));
            return blocked(Why::Cannot(action), Next::PickAgent, words);
        }
        Ability::Unknown => unconfirmed.push(Unconfirmed::Capability(action)),
        Ability::Confirmed(_) | Ability::Blocked(..) => {}
    }

    if let Some(model) = seat.model.as_deref() {
        match facts.models.filter(|list| !list.is_empty()) {
            Some(list) if !list.iter().any(|offered| offered == model) => {
                let words = format!("{name} does not offer the model {model}: choose one that it offers");
                return blocked(Why::ModelNotOffered { model: model.to_string() }, Next::PickModel, words);
            }
            Some(_) => {}
            None => unconfirmed.push(Unconfirmed::Model),
        }
    }
    Standing::Ready(Ready { key: card.key, model: seat.model.clone(), unconfirmed })
}

/// What the computer's facts of the agent stop, if anything: a program that is not there or does not start, a sign-in that is missing, an adapter that did not start. Hooks, the sessions it
/// keeps and newer versions are not needed to use it. What the facts leave unsaid is put into `unconfirmed`.
fn health_stops(card: &VendorSpec, health: &Health, unconfirmed: &mut Vec<Unconfirmed>) -> Option<Blocked> {
    let name = card.display_name;
    let faulty = |kind: Kind, why: &str| Blocked { why: Why::Faulty { kind, why: why.to_string() }, next: Next::Repair, words: format!("{name}: {why}") };
    match &health.fact(Kind::Installed).grade {
        Grade::Missing(_) => {
            return Some(Blocked { why: Why::NotInstalled, next: Next::Install, words: format!("{name} is not installed on this computer") });
        }
        Grade::Attention(why) => return Some(faulty(Kind::Installed, why.as_str())),
        Grade::Ok | Grade::Unknown => {}
    }
    match &health.fact(Kind::SignedIn).grade {
        Grade::Missing(_) => {
            let words = if card.sign_in.is_empty() { format!("{name} is signed out") } else { format!("{name} is signed out: {}", Fix::SignIn.says(card)) };
            return Some(Blocked { why: Why::SignedOut, next: Next::SignIn, words });
        }
        Grade::Unknown => unconfirmed.push(Unconfirmed::SignIn),
        Grade::Ok | Grade::Attention(_) => {}
    }
    // An adapter of another version than this Cursio uses is moved to the pinned one in the background and works until then; one that did not start is a fault.
    let adapter = health.fact(Kind::Adapter);
    if let Grade::Missing(why) | Grade::Attention(why) = &adapter.grade
        && adapter.fix != Some(Fix::MoveAdapter)
    {
        return Some(faulty(Kind::Adapter, why.as_str()));
    }
    None
}
