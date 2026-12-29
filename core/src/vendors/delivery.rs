//! How the briefing (`briefing`) reaches an agent on each surface, or that it cannot: the slice of the card that says it, kept at the END of the list as r38 did.
//!
//! An agent that runs inside Cursio is told about it in two places that are not alike. In a Thread, Cursio is the client of the conversation and puts the words
//! in the request that makes the session or in the first message. On the agent's own screen, Cursio is not in the conversation at all: all it has is what the
//! agent itself reads at its start, which differs from agent to agent (a hook of its own that hands words to the model, a skill that its list shows, nothing).
//! Two more channels are named here for the agents that offer them: a flag on the start line that Cursio makes for the agent's own screen (`FlagWay`: the line is
//! Cursio's, so the one start that a person types by hand has none of it) and the extension that Cursio installs in the agent (`ExtensionWay`: it runs in a start made by
//! hand as well). Where no page of the agent shows such a channel the card says so in a sentence, and nothing is built for it.
//! The facts the briefing carries are the same for every agent; what differs is the CHANNEL, and a difference between agents is data in the card, never a
//! branch of the words. A test (`vendors::delivery_tests`) holds each card to what it says here, so that a card that gains a hook or a skills folder and
//! forgets this slice fails.

/// The channels of one agent: the two that every agent has, and the two that only some of them offer (a flag on the start line that Cursio makes, and what the
/// extension that Cursio installs in the agent can do). A channel that no page of the agent shows is written as unknown, with the sentence that says what was seen,
/// and nothing is built for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delivery {
    /// How the briefing reaches the agent in a Thread.
    pub thread: ThreadWay,
    /// How it reaches the agent on its own screen.
    pub screen: ScreenWay,
    /// What a start of the agent's own screen that Cursio makes carries on its line (`vendors::briefing_flag`).
    pub flag: FlagWay,
    /// What the extension that Cursio installs in the agent does about the briefing (`extensions/`).
    pub extension: ExtensionWay,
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

/// What the start line of the agent's own screen carries, when Cursio makes the line (a new tab, Continue, a Task, an Automation, `agent start`; `vendors::briefing_flag` is
/// the one place that adds it). A start that the person types by hand never has it: Cursio does not see that line, and nothing of the person's own files or settings is
/// edited to give it one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagWay {
    /// The line carries nothing for the briefing: the agent is told by its start hook or its skill, or no flag of its own was looked for.
    None,
    /// The agent's own pages list `flag` as the one that adds text, or the contents of a file, to what it says of itself, and the line takes the briefing as a FILE of
    /// Cursio's own on that flag, while `tell_agents` is on. `by_hand` is the one sentence that says what a start typed by hand has instead.
    AppendsFile { flag: &'static str, by_hand: &'static str },
    /// A flag was looked for and no page shows one that the line of the agent's own screen takes: the sentence says what was seen. Nothing is built for it.
    Unknown(&'static str),
}

impl FlagWay {
    /// The flag that the line carries, where the card says it does.
    pub fn flag(&self) -> Option<&'static str> {
        match self {
            FlagWay::AppendsFile { flag, .. } => Some(flag),
            FlagWay::None | FlagWay::Unknown(_) => None,
        }
    }
}

/// What the extension that Cursio installs in the agent (`vendors::extension`) does about the briefing, so that a start the person made by hand in a Cursio pane is told too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtensionWay {
    /// The agent has no extension of Cursio's, or the extension carries no words of the briefing.
    None,
    /// The extension adds the briefing to what the agent tells its model at the start of a run, from the words that `cursio hint --start` prints (the same bytes as the
    /// hook's note and the flag's file), and leaves a prompt that already holds them as it is.
    Appends,
    /// The agent's own pages show no hook of its extensions that adds words to a session's prompt or first message: the sentence says what was seen. Nothing is built for it.
    Unknown(&'static str),
}

impl Delivery {
    /// The agent takes the briefing in the system prompt of a Thread and from a start hook of its screen.
    pub const SYSTEM_PROMPT_AND_HOOK: Delivery =
        Delivery { thread: ThreadWay::SystemPrompt, screen: ScreenWay::StartHook, flag: FlagWay::None, extension: ExtensionWay::None };

    /// The agent is told at the first message of a Thread and by a start hook of its screen.
    pub const FIRST_TURN_AND_HOOK: Delivery =
        Delivery { thread: ThreadWay::FirstTurn, screen: ScreenWay::StartHook, flag: FlagWay::None, extension: ExtensionWay::None };

    /// The agent is told at the first message of a Thread and by the skill on its screen.
    pub const FIRST_TURN_AND_SKILL: Delivery =
        Delivery { thread: ThreadWay::FirstTurn, screen: ScreenWay::Skill, flag: FlagWay::None, extension: ExtensionWay::None };

    /// The agent is told at the first message of a Thread and has no way of its own on its screen, for the reason given.
    pub const fn first_turn_and_nothing(reason: &'static str) -> Delivery {
        Delivery { thread: ThreadWay::FirstTurn, screen: ScreenWay::Nothing(reason), flag: FlagWay::None, extension: ExtensionWay::None }
    }

    /// This delivery, and the start line that Cursio makes takes the briefing as a file on `flag`; `by_hand` says what a start typed by hand has instead.
    pub const fn with_flag(self, flag: &'static str, by_hand: &'static str) -> Delivery {
        Delivery { thread: self.thread, screen: self.screen, flag: FlagWay::AppendsFile { flag, by_hand }, extension: self.extension }
    }

    /// This delivery, with a flag that was looked for and not found: `seen` says what the pages show.
    pub const fn flag_unknown(self, seen: &'static str) -> Delivery {
        Delivery { thread: self.thread, screen: self.screen, flag: FlagWay::Unknown(seen), extension: self.extension }
    }

    /// This delivery, and the extension of the agent adds the briefing to what the agent tells its model.
    pub const fn with_extension(self) -> Delivery {
        Delivery { thread: self.thread, screen: self.screen, flag: self.flag, extension: ExtensionWay::Appends }
    }

    /// This delivery, with an extension whose pages show no hook that takes words: `seen` says what the pages show.
    pub const fn extension_unknown(self, seen: &'static str) -> Delivery {
        Delivery { thread: self.thread, screen: self.screen, flag: self.flag, extension: ExtensionWay::Unknown(seen) }
    }

    /// Whether the system prompt of a Thread is how this agent is told.
    pub fn takes_the_field(&self) -> bool {
        self.thread == ThreadWay::SystemPrompt
    }
}
