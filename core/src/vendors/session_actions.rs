//! One typed read of what the session that a Thread is in can do, so that a button, a key, a spoken turn and an assistant ask the same question and get the same answer.
//!
//! Before this the facts were in five places that did not know of each other: the card's table (`thread_caps`), what the agent answered to `initialize` (the engine keeps booleans of its
//! own and tells a window one event at a time: `Forkable`, `TakesInTurn`, `Takes`, `Wakeable`), what the card says of its sessions (`session_facts`), the NAME of the agent (`steers_in_turn(who)`
//! guesses by it) and the state of the line. Each reader joined what it needed and got it a little differently, and a fact that was true of the agent before a restart, a switch of
//! account or a switch of agent stayed true in the window until something said otherwise.
//!
//! ## What an answer is
//!
//! An `Ability` is one of four things and never a bare yes or no:
//! - `Confirmed(evidence)`: the agent said so in this run, or did it, or the card records it for this agent (a capture or a test) and the agent said nothing against it, or Cursio does it
//!   itself whatever the agent is;
//! - `Unsupported(evidence)`: the agent said that it does not, or refused it in this run, or the card records that it cannot;
//! - `Unknown`: nothing says either. A control that PROMISES something is drawn only for a `Confirmed`; one that only tries, and says once if it fails, may be drawn for an `Unknown` too
//!   (the rule that `thread_caps::Cap::draws` has always had);
//! - `Blocked(reason, evidence)`: it exists, and something stops it now (the line is down, a question waits, a stop is on its way). `evidence` is what made it `Confirmed`, so that
//!   `confirmed_in_principle` says what the agent confirmed whatever stops it at this moment.
//!
//! Evidence is kept apart from the answer, because the same `Confirmed` is worth different things: the agent's own word in THIS run (`Said`) is stronger than a card's record
//! (`Recorded`), and a bridge that answers `initialize` in the agent's place (omp's RPC) has no word of the agent's to give, only Cursio's audit of its surface (`Recorded`).
//!
//! ## Where it is made and read
//!
//! The engine reads the agent's answer once (`acp::negotiated`), tells a window ONE `Said` (`chat::Event::Declared`) beside the events it always told, and a window makes the view
//! when it is asked (`chat::ChatLog::session_actions`): from the `Said`, the card, and what the Thread is doing now (`Live`). Nothing here asks the agent anything, starts anything, or
//! runs on a timer: the view is a pure function of data in hand, so it costs nothing to ask at the moment of sending and again at the moment of dispatch.
//!
//! ## The three things kept apart
//!
//! Whether an action EXISTS (`Ability`), how a message would TRAVEL if sent now (`Way`), and what BECAME of a message that was sent (the ledger of `session_sends`, which this module does
//! not repeat) are three answers. The voice kinds are kept apart too: words dictated into the field, a conversation that is typed text underneath, and a native call that no word of an
//! agent confirms today (`voice`).
//!
//! ## For the pack that owns branching and return
//!
//! A menu of forking and returning asks `fork`, `fork_at_message`, `brief` and `resume` of the view of the session that is in front. `fork` is the agent's own word in this run and is
//! `Unknown` until it speaks (a Thread forks only where the agent says it can, as `handoff::fork_route_on` has it), `brief` is Cursio's own and is there for every agent, and `resume`
//! is the card's record overridden by the agent's word. A new session begins with a new `Said` (the engine tells it at every start), and the view of the old one is gone with it: a view is
//! made from the `Said` in hand and is never kept, so a late answer of an old session has nothing to land in.

mod said;
mod target;
mod voice;
/// How a message would travel if it were sent now (`Way`), asked for by what the sender wants (`Want`).
pub mod ways;

#[cfg(test)]
mod tests;

use super::thread_caps::{Cap, Run, Stands, Which};
use super::{StoppedTurn, VendorId};
use serde::{Deserialize, Serialize};

pub use said::{Fork, Route, Said};
pub use target::Target;
#[cfg(any(test, test_support))]
pub use voice::tells_its_reply_apart;

/// Everything that a person, a spoken turn or an assistant may ask of a session, one name each. The names are written into events and files: they never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Go back to the session after its program ended.
    Resume,
    /// Begin another session from this one (`session/fork`).
    Fork,
    /// The same, from one message of it.
    ForkAtMessage,
    /// Begin a session of another agent that carries a brief of this one (Cursio writes the brief, whatever the agent is).
    Brief,
    /// Send words.
    Text,
    /// Send a picture in a message.
    Pictures,
    /// Send files (as links, or as their path in words, or embedded: `FileWays`).
    Files,
    /// Take words into the turn that is at work.
    Steer,
    /// Take the whole message, files with it, into the turn that is at work.
    SteerFiles,
    /// Keep a message to go when the turn ends.
    Queue,
    /// Stop the turn and make a message the next one.
    StopAndSend,
    /// Stop the turn.
    Cancel,
    /// Answer a permission: allow this once.
    AllowOnce,
    /// Answer a permission: allow it from now on.
    AllowAlways,
    /// Answer a permission: refuse.
    Deny,
    /// The agent's own questions reach the Thread as a card.
    Questions,
    /// Words dictated into the field: local, and nothing is sent until the person sends them.
    Dictation,
    /// A spoken conversation held as typed messages.
    Conversation,
    /// A native call in which the agent itself listens and speaks.
    NativeCall,
}

impl Action {
    /// Every action, in the order of the view.
    #[cfg(any(test, test_support))]
    pub const ALL: [Action; 19] = [
        Action::Resume,
        Action::Fork,
        Action::ForkAtMessage,
        Action::Brief,
        Action::Text,
        Action::Pictures,
        Action::Files,
        Action::Steer,
        Action::SteerFiles,
        Action::Queue,
        Action::StopAndSend,
        Action::Cancel,
        Action::AllowOnce,
        Action::AllowAlways,
        Action::Deny,
        Action::Questions,
        Action::Dictation,
        Action::Conversation,
        Action::NativeCall,
    ];

    /// The column of the card's table that this action is one of, where it is one (`thread_caps`): what the engine's own `Run` already holds for it.
    const fn column(self) -> Option<Which> {
        match self {
            Action::Resume => Some(Which::Resume),
            Action::Pictures => Some(Which::Images),
            Action::Cancel => Some(Which::Cancel),
            Action::AllowOnce => Some(Which::AllowOnce),
            Action::AllowAlways => Some(Which::AllowAlways),
            Action::Deny => Some(Which::Deny),
            Action::Questions => Some(Which::Questions),
            _ => None,
        }
    }
}

/// What shows that an action is there, or is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    /// The agent said so in this run, in its answer to `initialize` or in the ask it made.
    Said,
    /// The agent did it, or refused it, in this run.
    Seen,
    /// The card records it for this agent (a capture or a test), and the agent said nothing against it in this run; or, for a bridge that answered in the agent's place, what Cursio
    /// audited of its surface.
    Recorded,
    /// Cursio does it itself, whatever the agent is: the queue, a brief, dictation.
    Ours,
}

/// Why an action that exists cannot be done now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// The Thread has no agent yet.
    NoAgent,
    /// The program ended.
    Over,
    /// The line to the agent does not take words now: a computer that cannot be reached, a pane that has not begun, a sign-in at the terminal. Nothing is sent, and nothing is kept to
    /// be sent later.
    Line,
    /// The agent is not up yet: it starts, it is woken from its sleep.
    Starting,
    /// A stop is on its way.
    Stopping,
    /// A question of the agent waits for the person.
    Asked,
    /// No permission waits to be answered.
    NoPermissionAsked,
    /// The account in use is no longer the one the run began with: the next message would begin the agent again, in a new session.
    AccountMoved,
}

/// What one action comes to for the session (see the module's words).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    Confirmed(Evidence),
    Unsupported(Evidence),
    Unknown,
    /// It exists (confirmed by this evidence) and the reason stops it now.
    Blocked(Block, Evidence),
}

impl Ability {
    /// It was confirmed, whatever stops it at this moment: what a control may promise.
    pub const fn confirmed_in_principle(self) -> bool {
        matches!(self, Ability::Confirmed(_) | Ability::Blocked(..))
    }

    // The reads below are what the tests of the view ask. A reader that needs one in the window takes the gate off it.

    /// It is there and nothing stops it.
    #[cfg(any(test, test_support))]
    pub const fn is_confirmed(self) -> bool {
        matches!(self, Ability::Confirmed(_))
    }

    /// It is known not to be there.
    #[cfg(any(test, test_support))]
    pub const fn is_unsupported(self) -> bool {
        matches!(self, Ability::Unsupported(_))
    }

    /// Nothing says either.
    #[cfg(any(test, test_support))]
    pub const fn is_unknown(self) -> bool {
        matches!(self, Ability::Unknown)
    }

    /// What stops it now, where something does.
    #[cfg(any(test, test_support))]
    pub const fn blocked_by(self) -> Option<Block> {
        match self {
            Ability::Blocked(block, _) => Some(block),
            _ => None,
        }
    }

    /// Whether a control that only TRIES is drawn: for everything but a known `Unsupported`, as `Cap::draws` has it.
    #[cfg(any(test, test_support))]
    pub const fn draws(self) -> bool {
        !matches!(self, Ability::Unsupported(_))
    }

    /// What confirmed it, or what showed that it is not there. None for an `Unknown`.
    #[cfg(any(test, test_support))]
    pub const fn evidence(self) -> Option<Evidence> {
        match self {
            Ability::Confirmed(evidence) | Ability::Unsupported(evidence) | Ability::Blocked(_, evidence) => Some(evidence),
            Ability::Unknown => None,
        }
    }

    /// It is confirmed by the agent's own word, or by what it did, in THIS run: stronger than a card's record, and the only ground for anything that must not be assumed.
    #[cfg(any(test, test_support))]
    pub const fn from_this_run(self) -> bool {
        matches!(self.evidence(), Some(Evidence::Said | Evidence::Seen))
    }
}

/// What waits for an answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pending {
    #[default]
    Nothing,
    /// The agent asks to be let do something, and offers these answers.
    Permission(Offers),
    /// The agent asks the person to choose.
    Question,
    /// The agent shows a plan and asks whether that is what is to be done.
    Plan,
}

impl Pending {
    /// Something waits for the person.
    pub const fn waits(self) -> bool {
        !matches!(self, Pending::Nothing)
    }
}

/// What a permission that waits offers (`Shape::ways`): a request may offer no `Always allow` (reduced permissions), and that is the request's word, whatever the agent usually does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offers {
    pub allow_once: bool,
    pub allow_always: bool,
    pub reject: bool,
}

impl Offers {
    /// What an ask that names none of its ways offers: the card draws one Allow and one Reject for it, and no Always allow.
    pub const UNSAID: Offers = Offers { allow_once: true, allow_always: false, reject: true };
}

/// What the Thread is doing now: the part of the view that changes by the moment, which is why it is an input of the view and not kept in it. Every field is read from data that the window
/// has already (`ChatLog`, `Terminal`), never asked of the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live {
    /// The Thread has no agent yet (`ChatLog::agentless`).
    pub agentless: bool,
    /// A line typed now would go to the agent at once (`Terminal::takes_a_line_now`): the program has not ended, the link is up, nothing is being signed in.
    pub line: bool,
    /// The agent is up and can be talked to (`ChatLog::ready`).
    pub ready: bool,
    /// The program ended.
    pub over: bool,
    /// The agent was let go of while the Thread was quiet, and the next message brings it back.
    pub asleep: bool,
    /// The agent is being brought back from its sleep.
    pub waking: bool,
    /// A turn is at work.
    pub working: bool,
    /// The turn is being stopped.
    pub stopping: bool,
    pub pending: Pending,
    /// The account in use for the agent is no longer the one this run began with: the engine begins the agent again, in a new session, at the next turn (`acp::engine::account`).
    pub account_moved: bool,
}

impl Live {
    /// An agent that is up, a line that takes words, nothing at work and nothing asked.
    pub const fn idle() -> Live {
        Live {
            agentless: false,
            line: true,
            ready: true,
            over: false,
            asleep: false,
            waking: false,
            working: false,
            stopping: false,
            pending: Pending::Nothing,
            account_moved: false,
        }
    }

    /// The same, with a turn at work.
    #[cfg(any(test, test_support))]
    pub const fn at_work() -> Live {
        Live { working: true, ..Live::idle() }
    }
}

impl Default for Live {
    fn default() -> Live {
        Live::idle()
    }
}

/// How a file goes along with a message for this agent (`dialect::shape_of`), which the agent says in part and in part the card knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileWays {
    /// The agent takes the text of a file embedded in the message (`promptCapabilities.embeddedContext`).
    pub embeds_text: bool,
    /// A link that it is given loses its address, so a file goes along as its path in words.
    pub link_loses_address: bool,
}

/// What a Stop of this agent leaves behind, as its card knows it. Stop ends the turn for every agent; these two are what some leave running.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StopEffect {
    /// The helpers that the turn began go on (`stop_leaves_helpers`).
    pub leaves_helpers: bool,
    /// A command that the turn started goes on, whenever one ran (Codex's note says so unconditionally; a card that has to read the command's own result says it only then, and is not counted).
    pub leaves_commands: bool,
}

/// What a Stop of the agent that `said` came from leaves behind: what its card knows, and over a bridge of Cursio's own what the road has. Over dsh's SDK a Stop ends the process and every helper with
/// it, as the engine has it (`Engine::stop_leaves_helpers`), so what the card says of dsh over ACP is not said of it there.
pub fn stop_effect(said: &Said) -> StopEffect {
    let Some(card) = crate::vendors::by_key(&said.agent) else { return StopEffect::default() };
    let quirks = &card.spec().acp_quirks;
    StopEffect {
        leaves_helpers: quirks.stop_leaves_helpers() && said.route != Route::Bridge,
        leaves_commands: quirks.stop_leaves_commands_note(&StoppedTurn { command_ran: true, command_results: Vec::new() }).is_some(),
    }
}

/// The view: what the session of one target can do, for the Thread as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionActions {
    /// Who this is the view of. A reader that acts on it later asks for the view again and compares: a view is never kept past the start it was made in.
    pub target: Target,
    /// What the agent said and refused in this run, which the view was made from.
    pub said: Said,
    /// What the Thread was doing when the view was made.
    pub live: Live,
    pub resume: Ability,
    pub fork: Ability,
    pub fork_at_message: Ability,
    pub brief: Ability,
    pub text: Ability,
    pub pictures: Ability,
    pub files: Ability,
    pub steer: Ability,
    pub steer_files: Ability,
    pub queue: Ability,
    pub stop_and_send: Ability,
    pub cancel: Ability,
    pub allow_once: Ability,
    pub allow_always: Ability,
    pub deny: Ability,
    pub questions: Ability,
    pub dictation: Ability,
    pub conversation: Ability,
    pub native_call: Ability,
    pub file_ways: FileWays,
    pub stop: StopEffect,
}

/// `base` with the reason that stops it now, where it is confirmed: what is not there, or not known to be, is not made a block.
fn gate(base: Ability, block: Option<Block>) -> Ability {
    match (base, block) {
        (Ability::Confirmed(evidence), Some(block)) => Ability::Blocked(block, evidence),
        (other, _) => other,
    }
}

/// What stops an action that needs the agent itself to be reached now (the turn, a request to it, a native call).
fn agent_block(live: &Live) -> Option<Block> {
    if live.agentless {
        Some(Block::NoAgent)
    } else if live.over {
        Some(Block::Over)
    } else if live.account_moved {
        Some(Block::AccountMoved)
    } else if !live.line && !live.asleep && !live.waking {
        Some(Block::Line)
    } else if !live.ready {
        Some(Block::Starting)
    } else {
        None
    }
}

/// What stops words from being taken at all. An agent that is starting or asleep takes them: the engine keeps them and sends them when it is up (`Way::WhenUp`).
fn words_block(live: &Live) -> Option<Block> {
    if live.agentless {
        Some(Block::NoAgent)
    } else if live.over {
        Some(Block::Over)
    } else if !live.line && !live.asleep && !live.waking && live.ready {
        Some(Block::Line)
    } else {
        None
    }
}

impl SessionActions {
    /// The view of the session of `target`, from what its agent said in this run (`said`) and what the Thread is doing (`live`). Pure: nothing is asked of the agent, sent to it or started.
    pub fn of(target: Target, said: &Said, live: &Live) -> SessionActions {
        let card = crate::vendors::by_key(&said.agent);
        let spec = card.map(VendorId::spec);
        // The words of an agent that speaks the protocol itself are its own; a bridge that answered in its place gave Cursio's audit of the agent's surface.
        let declared = if said.declared_by_agent() { Evidence::Said } else { Evidence::Recorded };
        let refused: Vec<Which> = said.refused.iter().filter_map(|action| action.column()).collect();
        let run = Run::told(card, said.spoke.then_some((said.load || said.resume, said.image)), &refused);
        let cell = |which: Which| -> Ability {
            let evidence = match run.stands_on(which) {
                Stands::Card => Evidence::Recorded,
                Stands::Said => declared,
                Stands::Refused => Evidence::Seen,
            };
            match run.get(which) {
                Cap::Yes(_) => Ability::Confirmed(evidence),
                Cap::No(_) => Ability::Unsupported(evidence),
                Cap::Unknown => Ability::Unknown,
            }
        };
        let agent_block = agent_block(live);
        let words_block = words_block(live);
        let moved = live.account_moved.then_some(Block::AccountMoved);

        let resume = gate(cell(Which::Resume), moved);
        let fork_base = if said.refuses(Action::Fork) {
            Ability::Unsupported(Evidence::Seen)
        } else if !said.spoke {
            Ability::Unknown
        } else if said.fork == Fork::None {
            Ability::Unsupported(declared)
        } else {
            Ability::Confirmed(declared)
        };
        // A fork is asked of the agent that runs the session, so it waits for that agent to be up and on the account that the session began with.
        let fork = gate(fork_base, agent_block);
        let fork_at_message = gate(
            match (fork_base, spec.map(|spec| spec.session.fork_at_a_message)) {
                (Ability::Confirmed(_), Some(true)) => Ability::Confirmed(Evidence::Recorded),
                (Ability::Confirmed(_), Some(false)) => Ability::Unsupported(Evidence::Recorded),
                (Ability::Confirmed(_), None) => Ability::Unknown,
                (other, _) => other,
            },
            agent_block,
        );
        let brief = Ability::Confirmed(Evidence::Ours);

        let text = gate(Ability::Confirmed(Evidence::Ours), words_block);
        let queue = text;
        let pictures = gate(cell(Which::Images), words_block);
        let files = text;

        let (steer_words, steer_whole) = steering(said, card, declared);
        let into_turn_block = agent_block.or_else(|| live.stopping.then_some(Block::Stopping)).or_else(|| live.pending.waits().then_some(Block::Asked));
        let steer = gate(steer_words, into_turn_block);
        let steer_files = gate(steer_whole, into_turn_block);
        let cancel_base = cell(Which::Cancel);
        let stop_block = agent_block.or_else(|| live.stopping.then_some(Block::Stopping));
        let cancel = gate(cancel_base, stop_block);
        // Stop and send is Cursio's own way (the Stop, then the message as the next turn), so it stands on whether Stop reaches the agent.
        let stop_and_send = gate(
            match cancel_base {
                Ability::Confirmed(_) => Ability::Confirmed(Evidence::Ours),
                other => other,
            },
            stop_block,
        );

        let (allow_once, allow_always, deny) = approvals(live.pending, [cell(Which::AllowOnce), cell(Which::AllowAlways), cell(Which::Deny)]);
        let questions = cell(Which::Questions);

        let dictation = gate(Ability::Confirmed(Evidence::Ours), if live.agentless { Some(Block::NoAgent) } else if live.over { Some(Block::Over) } else { None });
        let conversation = voice::text_conversation(card, words_block.or_else(|| (!live.ready).then_some(Block::Starting)));
        let native_call = gate(voice::native_call(card), agent_block);

        SessionActions {
            target,
            said: said.clone(),
            live: *live,
            resume,
            fork,
            fork_at_message,
            brief,
            text,
            pictures,
            files,
            steer,
            steer_files,
            queue,
            stop_and_send,
            cancel,
            allow_once,
            allow_always,
            deny,
            questions,
            dictation,
            conversation,
            native_call,
            file_ways: FileWays { embeds_text: said.embedded, link_loses_address: said.link_loses_address },
            stop: stop_effect(said),
        }
    }

    /// The answer for one action by its name.
    #[cfg(any(test, test_support))]
    pub fn get(&self, action: Action) -> Ability {
        match action {
            Action::Resume => self.resume,
            Action::Fork => self.fork,
            Action::ForkAtMessage => self.fork_at_message,
            Action::Brief => self.brief,
            Action::Text => self.text,
            Action::Pictures => self.pictures,
            Action::Files => self.files,
            Action::Steer => self.steer,
            Action::SteerFiles => self.steer_files,
            Action::Queue => self.queue,
            Action::StopAndSend => self.stop_and_send,
            Action::Cancel => self.cancel,
            Action::AllowOnce => self.allow_once,
            Action::AllowAlways => self.allow_always,
            Action::Deny => self.deny,
            Action::Questions => self.questions,
            Action::Dictation => self.dictation,
            Action::Conversation => self.conversation,
            Action::NativeCall => self.native_call,
        }
    }

    /// Every action with its answer, in the order of `Action::ALL`.
    #[cfg(any(test, test_support))]
    pub fn all(&self) -> [(Action, Ability); 19] {
        Action::ALL.map(|action| (action, self.get(action)))
    }
}

/// How a message is taken into a turn that is at work: words, and the whole message with its files. The agent's own word that it takes the whole message wins over everything else
/// (`Said::whole_in_turn`, which the engine makes of what the agent said and what its card has); after it the card, for the agents that are steered in a way that they do not
/// announce (Codex's `turn/steer`, omp's follow-up); a refusal in this run wins over all of it.
pub fn steering_of(said: &Said) -> (Ability, Ability) {
    let declared = if said.declared_by_agent() { Evidence::Said } else { Evidence::Recorded };
    steering(said, crate::vendors::by_key(&said.agent), declared)
}

/// `steering_of` with the card and the evidence of the agent's word given.
fn steering(said: &Said, card: Option<VendorId>, declared: Evidence) -> (Ability, Ability) {
    if said.refuses(Action::Steer) {
        return (Ability::Unsupported(Evidence::Seen), Ability::Unsupported(Evidence::Seen));
    }
    if said.whole_in_turn {
        return (Ability::Confirmed(declared), Ability::Confirmed(declared));
    }
    let Some(spec) = card.map(VendorId::spec) else {
        return (Ability::Unknown, Ability::Unknown);
    };
    match spec.send_now() {
        // Words only. Codex's `turn/steer` goes over a side channel that the relay of a session that is gone back to listens on, and whether that relay is in front of the adapter is decided by a
        // program that starts after the engine and tells it nothing, so the card's record is what stands; an adapter that has no carrier for it refuses the request, and the refusal (`refused`)
        // is what turns this into `Unsupported`.
        crate::vendors::SendNow::IntoTurn => (Ability::Confirmed(Evidence::Recorded), Ability::Unsupported(Evidence::Recorded)),
        // The card has the request, and the agent takes it only where it said so: said so, it is `whole_in_turn` above; silence after it spoke is its answer, and before it spoke is not one.
        crate::vendors::SendNow::IntoTurnWhenAgentSays if said.spoke => (Ability::Unsupported(declared), Ability::Unsupported(declared)),
        crate::vendors::SendNow::IntoTurnWhenAgentSays => (Ability::Unknown, Ability::Unknown),
        crate::vendors::SendNow::StopsAndSends => (Ability::Unsupported(Evidence::Recorded), Ability::Unsupported(Evidence::Recorded)),
    }
}

/// The three answers to a permission. With none waiting they stand on the card and are blocked ("nothing is asked"); with one waiting, what that request offers is the answer: a
/// request that offers no `Always allow` has none, whatever the card says of the agent.
fn approvals(pending: Pending, table: [Ability; 3]) -> (Ability, Ability, Ability) {
    let [once, always, deny] = match pending {
        Pending::Permission(offers) => {
            let word = |offered: bool| if offered { Ability::Confirmed(Evidence::Said) } else { Ability::Unsupported(Evidence::Said) };
            [word(offers.allow_once), word(offers.allow_always), word(offers.reject)]
        }
        Pending::Nothing | Pending::Question | Pending::Plan => table.map(|ability| gate(ability, Some(Block::NoPermissionAsked))),
    };
    (once, always, deny)
}
