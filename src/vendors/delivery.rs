//! How the briefing (`briefing`) reaches an agent on each surface, or that it cannot: the slice of the card that says it, kept at the END of the list as r38 did.
//!
//! An agent that runs inside Cursio is told about it in two places that are not alike. In a Thread, Cursio is the client of the conversation and puts the words
//! in the request that makes the session or in the first message. On the agent's own screen, Cursio is not in the conversation at all: all it has is what the
//! agent itself reads at its start, which differs from agent to agent (a hook of its own that hands words to the model, a skill that its list shows, nothing).
//! The facts the briefing carries are the same for every agent; what differs is the CHANNEL, and a difference between agents is data in the card, never a
//! branch of the words. A test (`vendors::delivery_tests`) holds each card to what it says here, so that a card that gains a hook or a skills folder and
//! forgets this slice fails.

/// The two channels of one agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delivery {
    /// How the briefing reaches the agent in a Thread.
    pub thread: ThreadWay,
    /// How it reaches the agent on its own screen.
    pub screen: ScreenWay,
}

/// How a Thread tells the agent (`acp::system_paragraph`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadWay {
    /// In the `systemPrompt` field of the requests that make a session or go back to one, for an agent that says in `initialize` that it takes the field; the
    /// agent's adapter was tried with it. An agent of this kind that does not say it takes the field is told the way of `FirstTurn`.
    SystemPrompt,
    /// As a note before the person's first words, once: the agent's adapter was not tried with the field, or has none. The note is no message of the person,
    /// and the window never shows it.
    FirstTurn,
}

/// How the agent's own screen is told (`hooks`, `library`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenWay {
    /// The hook of the agent's start (`SessionStart`) prints the briefing and the agent hands what it prints to its model (`VendorSpec::can_take_session_start_hint`,
    /// `VendorHooks::session_start_reply`), while the person's `tell_agents` is on.
    StartHook,
    /// No start note, but the skill that `Set up` links into the agent's skills folder (`VendorSpec::skills_subdir`): the agent's list of skills shows the skill's
    /// description from the start, which says that Cursio is the place the agent may be in and when to read the skill, and the skill holds the briefing and the manual.
    Skill,
    /// Nothing of its own at the start: its card has no start hook that carries words and no skills folder. The words say what was seen and what was not. Where
    /// the agent has Cursio's tools on its list, the `instructions` of the tool server are what is left, and whether the agent shows them to its model is for a
    /// real agent to say.
    Nothing(&'static str),
}

impl Delivery {
    /// The agent takes the briefing in the system prompt of a Thread and from a start hook of its screen.
    pub const SYSTEM_PROMPT_AND_HOOK: Delivery = Delivery { thread: ThreadWay::SystemPrompt, screen: ScreenWay::StartHook };

    /// The agent is told at the first message of a Thread and by a start hook of its screen.
    pub const FIRST_TURN_AND_HOOK: Delivery = Delivery { thread: ThreadWay::FirstTurn, screen: ScreenWay::StartHook };

    /// The agent is told at the first message of a Thread and by the skill on its screen.
    pub const FIRST_TURN_AND_SKILL: Delivery = Delivery { thread: ThreadWay::FirstTurn, screen: ScreenWay::Skill };

    /// The agent is told at the first message of a Thread and has no way of its own on its screen, for the reason given.
    pub const fn first_turn_and_nothing(reason: &'static str) -> Delivery {
        Delivery { thread: ThreadWay::FirstTurn, screen: ScreenWay::Nothing(reason) }
    }

    /// Whether the system prompt of a Thread is how this agent is told.
    pub fn takes_the_field(&self) -> bool {
        self.thread == ThreadWay::SystemPrompt
    }
}
