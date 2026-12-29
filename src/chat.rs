//! The conversation with an agent that speaks the Agent Client Protocol, as
//! a window can show it: messages, what the agent did, what it asks, instead
//! of a screen of text.
//!
//! `cursio acp` runs in a pane like any program, and keeps writing its
//! conversation on the screen of the pane, so that whatever shows a terminal
//! shows it. Beside that it says what happens in words that a program can
//! read: an operating system command, `ESC ] 7700 ; {json} BEL`, for each
//! thing that happens (`Event`). A window that knows of them shows the
//! conversation in its own way, and answers with `ESC ] 7701 ; {json} BEL`
//! (`Input`), which `cursio acp` reads where it reads keys. A terminal that
//! does not know of them ignores them, and nothing is lost.
//!
//! What `cursio acp` has said is kept by it, so that a window that comes
//! later (the first one was closed, the pane is on another computer) can ask
//! for it again with `Input::Resend`.

pub use crate::acp::{Detail, Step, StepStatus};
use crate::checkpoint::Checkpoint;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// What the environment of a pane that was started to run `cursio acp` has: the key of that pane (see `Token`).
/// `cursio acp` says its conversation in these words only where it holds a key, and a window takes what it hears
/// only when it carries the key of the pane it came from, so that output that merely looks like a conversation
/// (a file, a page, a banner) is none. A pane that was not started to run it has no such variable.
pub const PANE_VARIABLE: &str = "CURSIO_CHAT";

/// The key of one pane: 16 random bytes in hex, made by the session server that starts the pane, put in the pane's
/// environment (`PANE_VARIABLE`) and told to the windows that look at it over the connection they have with the
/// server. A program that was not given it (and nothing that is only printed has it) cannot say a conversation.
///
/// It is never shown: its `Debug` says nothing of it, and nothing here formats it for a person.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Token(String);

impl Token {
    /// How many digits a key has.
    const DIGITS: usize = 32;

    /// A new key from the system's random numbers. None where the system gives none: the pane is then started with
    /// no key, which is a pane that is never heard as a chat, and not one whose key could be guessed.
    pub fn make() -> Option<Token> {
        let mut bytes = [0_u8; Token::DIGITS / 2];
        crate::os_fs::random_bytes(&mut bytes)?;
        Some(Token(bytes.iter().map(|byte| format!("{byte:02x}")).collect()))
    }

    /// The key that a word is, when it is one: 32 hex digits and nothing else. What an older Cursio put in the same
    /// variable (`1`) is not.
    pub fn parse(word: &str) -> Option<Token> {
        let digits = word.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        (word.len() == Token::DIGITS && digits).then(|| Token(word.to_string()))
    }

    /// Whether it is a key. What a server says in a reply is read as it is, and may be anything.
    pub fn is_whole(&self) -> bool {
        Token::parse(&self.0).is_some()
    }

    /// The words of the key, for the two places that need them: the environment of the pane, and the frame that
    /// `cursio acp` writes.
    pub fn reveal(&self) -> &str {
        &self.0
    }

    /// Whether a word is this key, in the same time for any word of the same length.
    fn is(&self, word: &str) -> bool {
        let (key, word) = (self.0.as_bytes(), word.as_bytes());
        key.len() == word.len() && key.iter().zip(word).fold(0_u8, |diff, (a, b)| diff | (a ^ b)) == 0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Token(..)")
    }
}

/// The key that the environment of this program holds, when it holds one: the program runs in a pane that was started to run
/// it. `env` is how a variable is looked up.
pub fn token_in(env: impl Fn(&str) -> Option<String>) -> Option<Token> {
    env(PANE_VARIABLE).and_then(|word| Token::parse(&word))
}

/// The key of the pane this program runs in, when it has one. A program that has none says nothing of a conversation, however
/// it was started, and keeps its own screen: the pane of a person who typed `cursio acp` by hand is such a pane.
pub fn token_here() -> Option<Token> {
    token_in(|name| std::env::var(name).ok())
}

/// What an event is, when it carries `token`: the JSON that follows the key. `rest` is what follows the code in the command
/// (`KEY;json`). What carries another key, or none, is nothing: a window does not take a word for what its sender says of itself.
pub fn open<'a>(rest: &'a str, token: &Token) -> Option<&'a str> {
    let (said, json) = rest.split_once(';')?;
    token.is(said).then_some(json)
}

/// What is said if `Event::Over` is not JSON, which it always is.
pub(crate) const OVER_IS_JSON: &str = "Event::Over is JSON (kogatif)";

/// Whether the JSON of a frame is `Event::Over`, without parsing every frame that comes by.
pub fn is_over(json: &str) -> bool {
    static OVER: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(|| serde_json::to_string(&Event::Over).expect(OVER_IS_JSON));
    json.len() == OVER.len() && json == OVER.as_str()
}

/// What is said if `Event::Beat` is not JSON, which it always is.
pub(crate) const BEAT_IS_JSON: &str = "Event::Beat is JSON (hevaruk)";

/// Whether the JSON of a frame is `Event::Beat`, without parsing every frame that comes by: the heartbeat that a Thread at rest tells once a second (`Sink::feed`).
pub fn is_beat(json: &str) -> bool {
    static BEAT: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(|| serde_json::to_string(&Event::Beat).expect(BEAT_IS_JSON));
    json.len() == BEAT.len() && json == BEAT.as_str()
}

/// The operating system command that carries an `Event`.
pub const EVENT_CODE: &str = "7700";
/// The one that carries an `Input`.
pub const INPUT_CODE: &str = "7701";

/// What the answer to a question of the agent is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskKind {
    /// It wants to do something, and asks to be let.
    Permission,
    /// It asks the user to choose.
    Question,
    /// It shows a plan, and asks if that is what is to be done.
    Plan,
}

/// A picture that goes with what an agent asks, to be shown in the card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskPicture {
    #[serde(default)]
    pub alt: String,
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_uri: Option<String>,
}

/// The most offers of one ask that a window is told of, and the most rows that its card holds: an agent may offer as many choices as a message can
/// hold, and a window drops an event of more than `osc::REPORT_LIMIT` bytes whole. What is past the bound is left out of what is told, and said once
/// in the Thread (`acp::engine::ask_fit`), so that the card never cuts a list that the program told it whole.
pub const MOST_OFFERS: usize = 400;

/// What a way of a sign-in does when the card of its agent runs it as its own line at the terminal of the pane (`Shape::ways` of the card that asks to sign in): the page of such a way ends
/// in a code that a Thread has no place for.
pub const WAY_AT_TERMINAL: &str = "at_terminal";

/// What a way of a sign-in does when the agent is asked to go through it (`authenticate`), in a card that has a way of the other kind: it is told only where some way goes to the terminal.
pub const WAY_AUTHENTICATE: &str = "authenticate";

/// How a question is answered, beyond choosing one of what it offers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    /// More words about the question: a heading, or what it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// Words that go with each of the offers, in step with them (empty where there are none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The offer that the agent recommends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<usize>,
    /// Any number of the offers may be chosen, and are sent together.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multi: bool,
    /// The answer may be written instead of chosen: the words that say so ("Other (type your own)").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free: Option<String>,
    /// Which of how many questions of one set this is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<(usize, usize)>,
    /// What each offer of a permission does, as the protocol says it (`allow_once`, `allow_always`, `reject_once`, `reject_always`),
    /// in step with the offers: the card has one `Allow`, one `Reject` and at most one `Always allow`, whatever the agent calls
    /// them. Empty where the agent does not say. On the card that asks to sign in (`sign_in`) it says what each way does instead, in the same step: `WAY_AT_TERMINAL` for a way that the
    /// card of the agent runs as its own line at the terminal of the pane, `WAY_AUTHENTICATE` for one that the agent is asked to go through; empty where no way goes to the terminal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ways: Vec<String>,
    /// How many more asks wait behind this one: the card says `N pending` once.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub behind: usize,
    /// Pictures that go with what is asked: in the question's words, or in the tool call that asks to be allowed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<AskPicture>,
    /// The program keeps the answer of this question (a question of `cursor/ask_question`, alone or in a set) until the whole is given:
    /// a pick may carry words of the user's own, and the questions of a set of more than one are paged through, the person going back to
    /// one to change it (`Input::Step`). One id stands for the whole set. The fields of a form are not kept: each has a value of its own
    /// that is a row or words, and the ones that are paged through say so in `paged`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// The fields of a form that the agent asked as one set (`elicitation/create` with more than one field, where a window is): one id
    /// stands for all of them, and the card pages through them (`Input::Step`) while the program holds what was given until the last field
    /// is answered, so that the person can go back to a field and change it. A field has one value, so, unlike `kept`, a row and words stand
    /// in each other's place, and no files go with the answers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paged: bool,
    /// The offers that stand picked when the card is shown: the ones that the person chose of this question when it was answered before and is shown again (a step that was
    /// gone back to), and, for a choice of many (`multi`) that the agent asks as a form, the ones that the agent ticked beforehand (the protocol's `default`, a list of values:
    /// a value that is no offer, and one said twice, pick nothing more). A card that is sent as it stands sends the agent's own ticks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<usize>,
    /// The words of the user's own that went with that answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed: Option<String>,
    /// The paths of the files that were attached to that question when it was left for another of the set (`Input::Attach`, said before
    /// `Input::Step`): the card shows them again and says them again with the answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// The id of the `Tool` call this permission is about, when the agent's protocol names it (`toolCall.toolCallId`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    /// The file that the call is on, for a permission whose question and lines do not name it: the card says it in one dim line under the
    /// question (b628). On the card of a secret that Cursio itself writes to a file of the project's folder (`request_secret`,
    /// `elicit::Form::secret_to`) it is the name of that file, and the card says that the line is written there and not shown to the agent, in the
    /// place of the words of any other secret card, which would not be true of this one. It is carried here and not in a field of its own: a new field
    /// makes every `Shape`, and with it `Event::Ask`, larger, and the lists of the hostile matrix (`acp::tests::hostile_second`) held 1.5 MiB more for
    /// a list of 40,000 offers when one was added. A window that does not know the field reads none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The plan that a permission to leave planning is asked for (Markdown, as the agent wrote it): the card sets it as the Thread sets an
    /// answer, cut to its first screenful until it is asked for whole, in the place of the raw lines of `Event::Ask::details`, which a
    /// window that does not know the field draws as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// What is asked is a secret (a token, a password, a code to sign in with: the agent's own flag, or the words of the question, `elicit::says_secret`).
    /// The card hides what is typed and says that it goes to the agent and is kept nowhere else, and the answer is told as `KEPT_PRIVATE`, never as
    /// the words (`build151`, t2). A window that does not know the field draws the card as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// What is asked is whether to sign in to the agent (`ask_to_sign_in`): its offers are the ways to do it, and the card says so in plain
    /// words (the agent is not signed in; one way is one button `Sign in`, and Escape leaves) and keeps what the agent said of why
    /// behind `Details`. A window that does not know the field draws the question and its list as before (`build240`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sign_in: bool,
    /// The agent asked this and does not wait for the answer (`Event::Later`, opened with `Input::OpenLater`): the card says that the agent can keep working, and the rail is
    /// not told that the agent waits. A window that does not know the field draws the card as any other.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub later: bool,
    /// How many of the offers of a choice of several (`multi`) must be ticked before it can be sent: the agent's `minItems` of the field of its form (`elicit::Kind::Many`). The button that sends and every
    /// key that sends stay off until that many are ticked (`ask_card::Draft::can_send`); a number that is more than the card has rows to tick is held to the rows it has. 0 is none: where the agent says
    /// none, nothing ticked is sent as the empty list. It is a `u16`, for a card has no use for more and every `Shape` carries it. A window that does not know the field reads none.
    #[serde(default, skip_serializing_if = "no_count")]
    pub fewest: u16,
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

fn no_count(count: &u16) -> bool {
    *count == 0
}

impl Shape {
    fn is_plain(&self) -> bool {
        *self == Shape::default()
    }
}

/// One of the things of a session that the user may change: the model, the mode, how hard it thinks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    /// What the agent calls it.
    pub id: String,
    pub name: String,
    /// What it is for, when the agent says: `mode`, `model`, `thought_level`.
    #[serde(default)]
    pub category: String,
    /// The value that is chosen now.
    pub current: String,
    pub choices: Vec<Choose>,
    /// What the option is for, in the agent's words (its `description`): its menu says it once, at its head. The values of an
    /// option that is a plain on/off carry no note of their own.
    #[serde(default)]
    pub note: String,
}

impl Setting {
    /// The words of the value that is chosen now.
    pub fn current_name(&self) -> &str {
        self.choices.iter().find(|choice| choice.value == self.current).map_or(self.current.as_str(), |choice| choice.name.as_str())
    }
}

/// One value that a setting may have.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choose {
    pub value: String,
    pub name: String,
    /// What it means, when the agent says.
    #[serde(default)]
    pub note: String,
    /// The section title when the agent groups its options.
    #[serde(default)]
    pub group: String,
}

/// The levels of effort that the agent says one of its models has, before that model is the one in use (`_meta.jetbrains.air.reasoningEfforts` on the model's own entry in its option,
/// `acp::air::reasoning_efforts_of`): `Event::Efforts` tells one of these for each model that says any, and the model's menu says them after its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelEfforts {
    /// The model's own value in the agent's list of models.
    pub model: String,
    /// The agent's ids of the levels, the lowest first: at least one, each named once.
    pub values: Vec<String>,
    /// The level that the agent recommends for this model: one of `values`.
    pub recommended: String,
}

/// A command that the agent has of its own, which a message that begins with `/` runs: `/compact`, `/review`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Command {
    pub name: String,
    /// What it does, in the agent's words.
    #[serde(default)]
    pub about: String,
    /// What it wants after its name, when it wants something (the hint that the agent gives).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// How a turn ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// As it should: the agent said all it had to.
    Fine,
    /// It was stopped, or stopped by itself (out of room, out of steps).
    Stopped,
    /// It failed, or refused.
    Failed,
}

fn yes() -> bool {
    true
}

/// What happens in a conversation, told in the order it happens. An `Ask` carries the whole shape of its card (since fix120, d3, also the
/// files that were kept for a question of a set), and an event is told once and let go of, so the size of the largest is not worth a box at
/// every place that builds or reads one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Event {
    /// What came before is not to be kept: what follows is all of it, told
    /// again.
    Reset,
    /// The agent: who it is and where it works. It is not ready to be talked
    /// to until it says so.
    Hello {
        who: String,
        cwd: String,
        #[serde(default = "yes")]
        ready: bool,
        /// The session the conversation is of, as the agent knows it by: what it can be gone back to by, in
        /// the agent's own screen as well. Known once the agent has begun a session, or gone back to one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
    },
    /// What the user said. `queued` when the agent was busy, and it waits. `files` are what went along with it
    /// (their paths, on the computer the agent is on).
    User {
        text: String,
        #[serde(default)]
        queued: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
    },
    /// A piece of what the agent says, in Markdown; `fresh` when a new
    /// message begins with it.
    Said { text: String, fresh: bool },
    /// A piece of what it thinks.
    Thought { text: String },
    /// It began something. `parent` is the call that it is a step of, when it is one of a child agent's; `agent` is the kind of child agent
    /// it starts, when it starts one (its `kind` is then `subagent`); `args` is what it was given, in a line, for a call of a tool of a
    /// server. It is told again, with the same id, when more of this is known than was at its beginning.
    ToolBegan {
        id: String,
        title: String,
        kind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        args: Option<String>,
    },
    /// It ended something.
    ToolEnded {
        id: String,
        title: String,
        ok: bool,
        #[serde(default)]
        details: Vec<Detail>,
        /// It was cut short because the user stopped the turn: that is not a failure of its own.
        #[serde(default)]
        stopped: bool,
    },
    /// What it means to do, as it is now.
    Plan { steps: Vec<Step> },
    /// It asks something of the user, and waits.
    Ask {
        id: u64,
        what: AskKind,
        title: String,
        #[serde(default)]
        details: Vec<Detail>,
        offers: Vec<String>,
        #[serde(default, skip_serializing_if = "Shape::is_plain")]
        shape: Shape,
    },
    /// What was asked is answered, by someone: with this (nothing, when it
    /// was let go of).
    Answered {
        id: u64,
        #[serde(default)]
        label: Option<String>,
        ok: bool,
    },
    /// It took up what it was asked: the oldest of what waited, if some did.
    Started,
    /// It is at work on what it was asked, at this, and has been for so long.
    Working {
        #[serde(default)]
        doing: Option<String>,
        #[serde(default)]
        secs: u64,
    },
    /// What it was asked is done, well or not, in so long.
    Done { how: How, words: String, secs: u64 },
    /// Something to be said that is neither: what went wrong (`bad`, which stays), or how it goes with starting (which
    /// is gone once the agent is up).
    Note {
        text: String,
        #[serde(default)]
        bad: bool,
    },
    /// What can be changed in the session, and what it is now: the whole of it, each time. It is no part of the
    /// conversation, and what is told last is what is.
    Settings { items: Vec<Setting> },
    /// The commands of its own that the agent has, which a message can begin with: the whole of them, each time. It is no
    /// part of the conversation, and what is told last is what is.
    Commands { items: Vec<Command> },
    /// How many models the agent listed and how many of them the window is told, where its list is more than a window takes (`Event::Settings` is told in the part that fits):
    /// the menu of models says so once, so that a person who finds a model missing knows that the list is cut and not that the agent has none such. Told after the settings, each
    /// time they are told while it is so and once more when it is not (`offered` no more than `held`), and told again with them to a window that comes later. No part of the
    /// conversation.
    ModelsCut { offered: usize, held: usize },
    /// The program has ended: nothing more will be said.
    Over,
    /// The program is there, and speaks these words: said now and then, even when there is nothing to tell, so that
    /// a window that comes later knows whom it may ask (what is written to a program that does not speak them is
    /// taken for what the user typed). It is no part of the conversation.
    Beat,
    /// What a tool printed, as much of it as the program keeps, told after the tool ended when its `details` leave some of
    /// it out (`Detail::Left`): it is what the card is opened to show. It is an event of its own, so that one that is too
    /// long for a window to take costs the card its way to more lines and not its end. What does not fit one event is filed (`Filed`).
    Output { id: String, lines: Vec<Detail> },
    /// How many tokens the context of the session holds, how many it can hold, and what the session cost so far, when the
    /// agent says: the whole of it, each time. It is no part of the conversation. What a Thread says of it is the last GOOD reading of what was told (`readout`), not the last report: a
    /// count of nothing, a count under the one before, a window other than the one before and a report with no cost are held, as the engine's copy for a window that comes later is.
    Usage {
        used: u64,
        size: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<Cost>,
    },
    /// What waited for its turn was taken back, by the user or by Stop: the message that waits at this place of those that
    /// wait (the oldest is 0) is not in the conversation any more.
    Unqueued { at: usize },
    /// The agent's own sign-in is run on the screen of the pane, for the person to go through (`on`), or it is over: a
    /// window shows the screen while it goes on, and the conversation again when it ends. The program says nothing else
    /// while it goes on, and hears nothing. It is no part of the conversation.
    Login { on: bool },
    /// The conversation went back to a session of an earlier time, and this is how it went: whether the agent tells what was
    /// said in it (`loaded`; else it only goes on from it, and what was said is not shown), and how many things it told. It is
    /// no part of the conversation.
    Resumed {
        loaded: bool,
        #[serde(default)]
        told: u64,
    },
    /// Whether the agent says that it can fork a session (`session/fork`), which is what lets a message have a Fork button. It is a
    /// thing about the agent and no part of the conversation: the program says it once, after `initialize`, and what is told
    /// last is what is.
    Forkable { can: bool },
    /// The agent's todo list as it is now, in its phases (omp keeps one, and tells it whole with the result of its `todo` tool): the
    /// whole of it, each time, and no phases when it was cleared. It is no part of the conversation, and what is told last is what is.
    Todos { phases: Vec<crate::acp::plan::Phase> },
    /// The subagents that the agent runs, and ran in this session, as they are now: the whole of them, each time, in the order they
    /// began, the ones that ended with how they ended. It is no part of the conversation either.
    Subagents { items: Vec<crate::acp::plan::Subagent> },
    /// The files of the project were kept as they stood when the turn that has just ended began and when it ended (see
    /// `checkpoint`), so that the turn can be taken back: the turn's number in its scope (which is not its place among the
    /// messages), the scope and the folder of the project that `checkpoint` is asked for them by, and how many files the turn
    /// changed. Told once, after the end of the turn, and only where the checkpoints are on.
    Checkpoint { turn: u32, scope: String, root: String, files: usize },
    /// Roll the conversation transcript back so only the first `keep` items remain (`Go back to here`).
    Truncated { keep: usize },
    /// Swap two queued messages (`from` and `to` among the waiting messages).
    QueueMoved { from: usize, to: usize },
    /// The goal the agent works towards across turns (`omp --mode rpc`: `goal`, `goal_updated`, `get_state.goal`).
    Goal {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        goal: Option<Goal>,
    },
    /// Prefills the chat composer with `text` (`omp --mode rpc`: `extension_ui_request: set_editor_text`).
    EditorText {
        text: String,
    },
    /// Whether the agent says that it takes pictures in a prompt (`promptCapabilities.image`): a picture that is pasted or dropped on
    /// a chat whose agent does not is not sent, and the window says so. It is a thing about the agent and no part of the conversation:
    /// told once, after `initialize`, and what is told last is what is.
    Takes { image: bool },
    /// How many items a session replay will load in total, when the agent tells us.
    Loading {
        total: u64,
    },
    /// The session title reported by the agent (`session_info_update.title`), or `None` when cleared.
    Titled {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    /// The person said yes to a link that the agent asked to have opened (`elicitation/create` of `mode: "url"`), or began a sign-in whose page omp opens
    /// (`Input::SignIn`): the window opens it in the browser. It is told to the windows that are there and kept for none that comes later, as a window that only
    /// catches up is not to open a link again.
    OpenUrl {
        url: String,
    },
    /// Whether the agent supports rewinding its session DAG in place (`omp --mode rpc` `branch` command).
    Rewindable {
        can: bool,
    },
    /// Waiting messages that were dropped when the user stopped the turn, in the order they were sent, so the window can
    /// return their words to the composer, and the files that went along with them. `files` is one list for each message of
    /// `texts`, and is left out when no message had a file: what an older server tells has none (a window reads it as words
    /// alone), and an older window reads what is told now by its words.
    QueueDropped {
        #[serde(default)]
        texts: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<Vec<String>>,
        /// Byte offset and total of one message that needed several events. Absent for whole messages and older servers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<(usize, usize)>,
    },
    /// Whether the agent takes the steering and the cancelling of one of its subagents that a window sends (`omp --mode rpc`:
    /// `steer_subagent`, `cancel_subagent`). An agent that does not say so is taken not to: no button is offered that would do nothing.
    Steerable {
        can: bool,
    },
    /// Something the Thread has off, said once and quietly in its footer and not as a row of the conversation: the word, why, and
    /// what a person can do about it (`Quiet`). `None` takes the word away, as when Undo works again. It is no part of the
    /// conversation, and what is told last is what is.
    Quiet {
        key: QuietKey,
        #[serde(default)]
        quiet: Option<Quiet>,
    },
    /// What the agent says of its models beside their names (`ModelFact`: omp's catalog gives each model a score, a speed, a window and a price): in
    /// groups that each fit in one event, the first group replacing what was told and the others adding to it (`append`). No part of the conversation:
    /// a window that comes later is told them again, and a model that is not in the list has no figures.
    ModelFacts {
        models: Vec<ModelFact>,
        #[serde(default)]
        append: bool,
    },
    /// What the person asked in the session, as omp keeps it in a tree (`get_tree`: omp's `/tree` and `/branch`), each turn with the one it
    /// follows and whether it is on the way to where the session is now. In groups that each fit in one event, the first replacing what was told
    /// and the others adding to it (`append`). `complete` is false for the first reading, which is only the turns of the way (omp's answer to the
    /// whole tree can be long, and is waited for), and `error` is why the tree could not be read. No part of the conversation, and not kept for a
    /// window that comes later: a window asks for it (`Input::ReadTree`) when it wants it.
    Tree {
        turns: Vec<TreeTurn>,
        #[serde(default)]
        append: bool,
        #[serde(default)]
        complete: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// The agent's adapter is being put on this computer, once (`adapters`, fix105): who, and the seconds that have gone by. The line of the start
    /// says it (`Getting Codex ready (first time only)`) and the first `Hello` takes it away. No part of the conversation, and not kept for a
    /// window that comes later.
    Preparing {
        who: String,
        secs: u32,
    },
    /// The turn that is at work failed in a way that may pass (the service was overloaded, the connection dropped) before the agent
    /// said or did anything, and it is sent again by itself (`acp::engine::retry`): which try of how many this is, and how many whole
    /// seconds are left before it goes, or `None` once it has gone and is at work. It is no row of the conversation: the working line
    /// says it (`chat_ui::live_line`), the next thing the agent says or does and the end of the turn take it away, and a window that
    /// comes late is told it again.
    Retrying {
        attempt: u32,
        of: u32,
        #[serde(default)]
        left: Option<u64>,
    },
    /// The Thread's agent was let go of because it was quiet (`on: true`: its rows stay, and so does the session's id), or is being brought
    /// back (`on: false`: the program asks the agent for the session again, and tells `Hello { ready: false }` until it is up). It is a
    /// state of the Thread and no part of the conversation: a window that comes later is told it again.
    Asleep { on: bool },
    /// Whether this agent can be let go of and come back from its session (`session/load` or `session/resume`, which it said when it
    /// started): without this word a window never asks it to sleep. Like `Forkable`, it is said once for each connection and again to
    /// a window that comes later.
    Wakeable { can: bool },
    /// What the agent left running (`build151`, t1): the programs that its commands started and that are still there, all of them each time (an
    /// empty list says none). It is a state of the Thread and no part of the conversation: a window that comes later is told it again, and
    /// `Reset` takes it away. See `running`.
    Running { items: Vec<crate::running::Left> },
    /// The last things that were said in the session this Thread goes back to, read from the agent's own file by the program before the agent
    /// has started (`sessions::tail`, build89): the Thread shows them as rows at once, instead of the card that says it loads. They stand IN
    /// PLACE of the session's replay until the agent is up: what it tells of the session meanwhile is kept apart, and at `Hello { ready: true }`
    /// it takes their place whole (`ChatLog::end_preview`). An empty list takes the preview away: the program learned that the agent will not
    /// replay the session (it can only go on from it), and the Thread is the card again. It is told once, to the window that is there, and is
    /// kept for no window that comes later: a later window is told the session itself.
    Preview { rows: Vec<PreviewRow> },
    /// Whether the agent says that it takes a message into the turn that is at work (Claude Code's adapter says so in `initialize`, and has
    /// the request for it), which is what Send now does for it in place of stopping the turn: a Send now of such an agent has no tip that says
    /// it starts the message as a new turn. It is a thing about the agent and no part of the conversation: the program says it once for each
    /// connection, and again to a window that comes later.
    TakesInTurn { can: bool },
    /// What a call that started a child agent was sent to do, whole and as the agent wrote it (`ChatLog::assigned`): the card that rests on the
    /// child's row reads it (`chat_ui::assign_card`). Told after the call that began the child, and again when the words change. For a call of
    /// the `execute` kind it is what the agent said the command is for, one line (`Tool::purpose`): the call keeps it in whatever state it is in, so a
    /// Thread that is told again from a session has the same words as one that was at work.
    Assigned { id: String, text: String },
    /// A file that the call made, by the path that its diff says (b2595): it was not there when the call was first told with the diff (`acp::Transcript`), so that undoing the turn from its
    /// diffs takes it away and does not leave it empty. A file that is not told so was there, or is not known to be new, and its diffs do not say what it was: it is left as it is.
    Made { id: String, path: String },
    /// The agent could not tell the session that it went back to (omp's protocol sends no answer over 1 MiB, and a long session is one), so the
    /// rows of the preview are all that there is of it and they STAND: `Hello { ready: true }` does not take them away for a replay that told
    /// nothing (`ChatLog::keep_preview`). Told once, before that `Hello`, to the window that is there; a window that comes later is told the
    /// session itself, and the note that says why comes after the `Hello`, as a note that stays.
    PreviewKept,
    /// What omp's session statistics say that a window cannot count itself: the models that served the answers (a router or a fallback chain put a model
    /// in place of the one that was asked for) and the edits that omp refused, by why (its `errorKind`), each as `(name, how many)`, the most first. The
    /// whole of each, each time. It is no part of the conversation, and what is told last is what is (`ChatLog::served`, `ChatLog::refused`).
    Stats {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        served: Vec<(String, u64)>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        refused: Vec<(String, u64)>,
    },
    /// An agent that this Thread's agent started has stopped for the person, is done or has failed (`Waiting`, `Done` or `Error`): the row
    /// of its report, which is the one line the plain note of the same words was (`manager::wake_note`), with its pane so that the name opens
    /// it. `said` is what the helper said, whole (secrets taken out, at most `server::REPORT_MAX_CHARS` letters), and empty when it said
    /// nothing. A window that reads an older server is told the note and no report.
    Report {
        pane: u32,
        name: String,
        state: crate::wire::AgentState,
        #[serde(default)]
        said: String,
    },
    /// The work that was told with no turn open is over: the live line and the pill go, as the end of a turn takes them away, and no row of the
    /// conversation says so (build224: the compaction that Claude Code's adapter does by itself in an idle session, `engine/compaction.rs`). What a turn
    /// began is the turn's, and stays until the turn ends.
    WorkOver,
    /// The lines of what a call printed that had colours in them, as the words of each and the runs of them that are not plain (`escapes::Inked`): the card of a command
    /// draws those lines in those colours (`chat_ui::ink`). Told once after the end of the call; the words of the call's own lines are plain, as they always were.
    Ink { id: String, lines: Vec<crate::escapes::Inked> },
    /// The providers that omp can sign in to, as it answered `Input::ReadLoginProviders` (`get_login_providers`), or `error`: why it could not say (an omp that has
    /// no such command answers so). No part of the conversation, and not kept for a window that comes later: a window asks for it when it wants it.
    LoginProviders {
        providers: Vec<LoginProvider>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// The accounts that omp has a login for, as it answered `Input::ReadLogoutAccounts` (`get_logout_accounts` for each provider that `get_login_providers` says it has a key for), or
    /// `error`: why it could not say. No part of the conversation, and not kept for a window that comes later: a window asks for it when it wants it.
    LogoutAccounts {
        accounts: Vec<LogoutAccount>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// What the agent says that the person will write next (AIR `promptSuggestions`, `acp::air::suggestion_of`): the first words that are not blank, shown grey in the field
    /// while it is empty, and taken with Tab; `None` takes it away (the agent said none, or a new message was sent). It is no part of the conversation, and what is told last is what is.
    Suggestion {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// The agent's own record of something that went wrong with the session (AIR `sessionFailure`): ONE row of the conversation for each `Failure::id`, which a record of the same
    /// id and a higher revision takes the place of without moving it (`ChatLog::apply`); the same revision or a lower one is let go of.
    Failure { failure: Failure },
    /// The value that the agent recommends for each of its settings that has one (AIR `recommendedValue`, `acp::air::recommended_of`), as `(setting id, value)`: the whole of them,
    /// each time. The `Recommended` stop of the effort slider and the model's recommended row stand where the agent says. It is no part of the conversation, and what is told last is what is.
    Recommended {
        #[serde(default)]
        values: Vec<(String, String)>,
    },
    /// A question that the agent asked and does not wait for (Codex's `request_user_input_async`, `acp::engine::air_later`): a quiet capsule at the end of the working line,
    /// `? 2 questions`, which opens into the card of an ask when it is pressed (`Input::OpenLater`). `id` is the id that the card will have, `count` how many questions it holds and
    /// `title` the first of them. It is no ask that waits: the field is free, the live line does not say that the agent waits and `ChatLog::asked` does not see it.
    Later {
        id: u64,
        count: usize,
        #[serde(default)]
        title: String,
    },
    /// The capsule `id` is gone: it was opened, or the agent took the question back.
    LaterGone { id: u64 },
    /// What the agent said, in the answer that ended a turn, of the prompt cache that the turn used (`CacheUsed`): told once for each turn of an agent whose card says it (Claude Code's),
    /// before the turn's end, and with nothing in it where the answer said none, so that the numbers of the turn before are not read as this one's. It is no part of the conversation and is
    /// not kept for a window that comes later: the hint over the field reads it for a turn that the window watched end (`chat_ui::cache_hint`).
    Cache {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        read: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        written: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept_secs: Option<u64>,
    },
    /// The first message that a Thread was started with (`--prompt`, `--prompt-file`: what a Manager's `agent start --prompt` gives a helper), told with the start, before the agent is up: it
    /// stands in the conversation at once as the row of a message that waits (`ChatLog::put_early`, `early_mark`), and what the agent tells of it when its turn begins (`User`), or as a message that
    /// waits when the program holds it back (`User` with `queued`), is this row and makes no second. Told once, to the window that is there, and kept for no window that comes later: a later window is told the turn itself (b1798).
    Early { text: String },
    /// The Thread's message waits for room under the limit on how many Threads work at once (`wait`), or it does not any more (none): the note over the first
    /// line of the Queue says what it waits for. It is told again when the numbers move, and to a window that comes later; it is no row of the Thread.
    WorkWait {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wait: Option<WorkWait>,
    },
    /// What the agent keeps running for itself (b2648): the processes under it that no command of its began and that stay (its runner of scripts, the servers of its
    /// plugins), as the engine tells them apart from what its commands left (`Running`). All of them each time; an empty list says none. A name and a time for each,
    /// and no more: nothing here has a Stop, and nothing here keeps the agent awake. A state of the Thread and no part of the conversation, told again to a window that
    /// comes later (after `Running`), and `Reset` takes it away. A window that does not know it lets it go, and shows the programs that a command left as before.
    OwnRunning { items: Vec<crate::running::Left> },
    /// Whether this agent keeps what each of its helpers said in a file that its program can read, so that the card of a helper that is over can offer the chip `Transcript`
    /// where the helper's own session is not told to the card (Claude Code's: the card is its `Task` call). It is a fact about the agent, not part of the conversation, and is
    /// kept for a window that comes later; a window takes it as no until it hears. omp's own cards have the chip by `Steerable`, which this does not touch.
    ReadsHelpers { can: bool },
    /// The agent signs itself in (`authenticate`: it opens a page in the browser and waits for the person there) while `on`, and no longer when it is not. `escape` is whether the
    /// Thread has the card's own line to offer in its place, for a page that ends in a code that a Thread has no place for (`Input::SignInAtTerminal`). A state of the Thread and no part
    /// of the conversation: it is not kept for a window that comes later, as `Login` is not.
    SignInByAgent {
        on: bool,
        #[serde(default)]
        escape: bool,
    },
    /// The levels of effort that each of the agent's models says it has (AIR `reasoningEfforts` on the entries of the option of the model, `acp::air::efforts_in`): one `ModelEfforts` for
    /// each model that says any, the whole of them each time, so a model that says none is not in it. The menu of the model says each model's own levels before it is picked
    /// (`chat_options::Footer::efforts`). A state of the Thread and no part of the conversation, told again to a window that comes later. A window that does not know it lets it go.
    Efforts {
        #[serde(default)]
        table: Vec<ModelEfforts>,
    },
    /// One question of a side topic of omp (`/btw`, `btw::Log`), as omp's record of the topic says it: the topic's id, which question of it this is (0 is the opening one), what was
    /// asked and what has been answered so far, and how far it has come. Told again with every change of the record (started, ended, stopped, failed), and the question that
    /// is told for a number the window has takes its place. `at` is when the topic began, in milliseconds since 1970, where omp said. No part of the conversation: the Thread has
    /// neither the question nor the answer, and none of it is kept for a window that comes later (omp keeps the topics, and `Input::ReadBtw` asks for them).
    BtwTurn {
        topic: String,
        turn: usize,
        question: String,
        answer: String,
        status: btw::Status,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u64>,
    },
    /// Words that omp wrote to the answer that is being written, for the topic: they go to the end of its newest answer. Not kept for a window that comes later.
    BtwDelta { topic: String, text: String },
    /// The topics that omp keeps for this session, as `Input::ReadBtw` asked: their ids, the newest first (each was told in a `BtwTurn` before this), or why omp could not
    /// list them (an omp that has no `get_btw_history` answers so). `lasting` says that this Thread has no side questions at all (it runs omp's ACP, not its own protocol), whatever is asked of
    /// it again: a window that lost the refusal of a question reads the word, and never the sentence of `why`, which is worded in the language of the program that told it. A window that does
    /// not know the word reads it as false. Not kept for a window that comes later.
    BtwHistory {
        order: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        lasting: bool,
    },
    /// A question that omp did not take (`Input::Btw`), and why: an omp that is older than 18.6.3 has no side questions, the topic may be gone, or the model could not be
    /// reached. `topic` is the topic that the question went on from, none for one that began a topic. `lasting` says that asking this program again cannot change the answer: it has no
    /// side questions at all (an omp before 18.6.3 answers `btw` as it does a command it does not know, and a Thread that runs omp's ACP has none), so the panel offers no `Try again` and
    /// says what does help (an update of omp and a new Thread: a Thread of omp cannot be begun again in its place). A window that does not know the word reads it as false. Not kept for a window that comes later.
    BtwRefused {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
        why: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        lasting: bool,
    },
    /// What the first start of this agent's Thread is about to fetch, said once before the first `Preparing` (`adapters::fetch_plan`): about how many megabytes come over the line, and
    /// whether the agent's own program is among them (`whole`: nothing of the person's stands in its place) or only the adapter and its libraries are (the person's own program is used).
    /// The card of a first Thread (`chat_ui::start_card`) says it before the fetch has gone far; a size of 0 is none that anybody knows. No part of the conversation, and not kept for a window that comes later; the first `Hello` takes it away.
    Fetching { mb: u32, whole: bool },
    /// What a superagent asked a worker to do, the first words of the worker's session (dsh's mandate): not a message of the person's own, so the Thread says it as one quiet
    /// note, which stays when the agent comes up (`ChatLog::mandate`). Kept for a window that comes later, as the rows are.
    Mandate { text: String },
    /// Whether the Thread is idle until the next run of something its agent set going (a wakeup it asked for, or a loop or a cron job that repeats, `acp::engine::wakeups`): no turn
    /// is at work and none waits, and the agent will begin one by itself. A state of the Thread and no part of the conversation: told when it changes, and again to a window that
    /// comes later. A window that does not know it lets it go, and the Thread looks as it did before.
    NextRun { on: bool },
    /// The line that the agent's program printed last while it starts: the first start of Hermes Agent, dsh or Antigravity is quiet for ten to sixty seconds, and what the program prints
    /// is the one sign that it is going on. Told once the start has gone on for a few seconds, and again only when the line changes; the line of the start shows it under the seconds
    /// (`ChatLog::printing`), and the first `Hello` takes it away. The line is the program's own, with its control codes and keys taken out and cut short. No part of the conversation, and
    /// not kept for a window that comes later. A window that does not know it lets it go (an event it cannot read is dropped), and the line of the start is what it was.
    Printing {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line: Option<String>,
    },
    /// The agent is at work and has said nothing for `secs` whole seconds, more than it may (`wait_ladder::Silence`: two minutes, or what its card says,
    /// `VendorAcpQuirks::silent_within_secs`) while no call, question or wait of the engine's excuses it: the line over the rows says so, with `Stop`, `Keep waiting` and `Open in Terminal` beside it.
    /// `None` takes it back: the agent said or did something, `Keep waiting` doubled the time, or the turn ended. A state of the Thread and no part of the conversation: a window that comes
    /// later is told it again while it stands. A window that does not know it lets it go (an event it cannot read is dropped), and the line is what it was.
    Silent {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secs: Option<u64>,
    },
    /// All that a call printed is in a file of Cursio's own folder on the computer of the program (`chat::filed_output`): `name` is the file and `lines` how many lines it holds. Told
    /// after the call's `Output`, whose lines are the part that one event holds. A window that finds the file reads the rows that a card can set from it and keeps them as the
    /// call's `whole`, so that the way to all of the lines opens to them (`ChatLog::apply`); one that does not (it is on another computer) keeps what `Output` told, and one that does
    /// not know this event lets it go.
    Filed { id: String, name: String, lines: usize },
    /// Where the agent says that it compacts the context by itself, for the model and the window it works with now, or none: it says there is no such point (it is off), or what it said
    /// could not be read. The `Readout` keeps it with the settings it was said under and takes it away with the reading (`auto_compact`); a window that comes later is told it again while it
    /// stands. A window that does not know it lets it go (an event it cannot read is dropped), and the tray says nothing of the point.
    AutoCompact {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<Limit>,
    },
    /// What the context of the agent is made of, where the agent's own answer to an explicit `/context` says it (`parts`): the breakdown behind the ring. It is of one Thread, one agent and
    /// one model (`parts.basis`) and of the moment it was made (`parts.at`); the `Readout` keeps it with the reading, takes it away with the session, the agent or the model, drops one that
    /// comes late and one that is of another Thread, and ages it when a new turn begins (`parts::Fresh`). `older` is set where it was told again to a window that comes later, after the turn
    /// that outdated it, which that window cannot know from the events it is told. A window that does not know it lets it go (an event it cannot read is dropped): the ring and the tray say
    /// the totals only.
    ContextParts {
        parts: parts::Snapshot,
        #[serde(default)]
        older: bool,
    },
    /// What this run of the agent said of itself, as one piece (`vendors::session_actions::Said`): told at the beginning of every connection with nothing of the agent's own in it, again
    /// with what the agent answered to `initialize`, and again when the agent refuses a method that it was asked for. A window keeps the last thing it was told, which is of the start that
    /// is in front, and makes what the Thread can do of it (`ChatLog::session_actions`); one that is older than the program does not know it and goes on with the single facts that
    /// are told beside it (`ChatLog::said_now`).
    Declared { said: crate::vendors::session_actions::Said },
    /// The first lines of the queue by name (`queue_join::QueueFact`), told after each change of the queue, and `total`, how many messages wait in all. It is what a window picks lines by, where it
    /// offers to combine some of them, and it counts only if it is the facts of the rows that the window has (`ChatLog::queue_facts_by_row`). No part of the conversation: a window that comes later
    /// is told it after the Thread. A window that does not know it lets it go (an event it cannot read is dropped), and offers no combining.
    QueueFacts {
        #[serde(default)]
        lines: Vec<queue_join::QueueFact>,
        #[serde(default)]
        total: usize,
    },
    /// The program combined waiting messages into one, or split a combination into the messages it was made of: `count` rows that wait, from place `at` among them (the oldest is 0),
    /// are the rows `with`, in their place, and wait as they did. It is a change of the conversation, so it is told again to a window that comes later, in its order among the rows.
    QueueReplaced {
        at: usize,
        count: usize,
        #[serde(default)]
        with: Vec<queue_join::Words>,
    },
    /// The program did not combine the lines it was asked to (`split` false), or did not split the one, and why. Nothing was changed. It is of the moment and is told once, to the window that is there.
    QueueRefused {
        #[serde(default)]
        split: bool,
        why: queue_join::Why,
        /// The name of the combination that was to be split, where it was a split: 0 for a combining.
        #[serde(default)]
        id: u64,
    },
    /// A steer that the agent did not take (it refused the message, did not answer in time, or said that no turn was at work): the message that was moved into the turn (`Started` while the turn went on) is
    /// first in the queue again, in these words and with these files. It is the one way that a row of the turn becomes a row that waits again, and it is the program that says so: a `User` that waits is always
    /// a message of its own, whatever words it has. It is a change of the conversation, so it is told again to a window that comes later, in its order among the rows. A window that does not know it lets it go
    /// (an event it cannot read is dropped), and keeps the message as a row of the turn.
    SteerGivenBack {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
    },
}

/// One thing of a preview (`Event::Preview`): what the person asked (`user`), or what the agent said, as text and nothing else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewRow {
    pub user: bool,
    pub text: String,
    /// When the session's own file says it was said, in milliseconds since 1970: none where the line has no time that reads. A window that is
    /// told it keeps it for the row (`ChatLog::told_at`), and never puts the moment that it loaded the session in its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

/// One thing that the person asked, in the tree of a session (`Event::Tree`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TreeTurn {
    /// omp's name for the entry: what `branch` is given to go back to it.
    pub id: String,
    /// The turn of the person that this one follows, none for the first of a branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// What was asked, cut to what a row can show.
    #[serde(default)]
    pub text: String,
    /// When it was asked, in milliseconds since 1970, where the entry says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    /// It is on the way from the start of the session to where the session is now: the Thread is made of these.
    #[serde(default)]
    pub on_path: bool,
}

/// One provider that omp can sign in to (`Event::LoginProviders`; omp's `get_login_providers`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginProvider {
    /// What `login` is given to sign in to it.
    pub id: String,
    /// Its name as omp words it; empty where omp gave none.
    #[serde(default)]
    pub name: String,
    /// omp's own flag: whether it lists the provider as one that can be signed in to.
    #[serde(default)]
    pub available: bool,
    /// omp has a login for it already.
    #[serde(default)]
    pub authenticated: bool,
}

/// What a window has been told of the providers that omp can sign in to (`Event::LoginProviders`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoginProviders {
    /// How many times it was told: a window that lists the providers reads them again when this moves.
    pub seq: u64,
    pub providers: Vec<LoginProvider>,
    pub error: Option<String>,
}

/// One account that omp has a login for (`Event::LogoutAccounts`; omp's `get_logout_accounts`, which lists the accounts of one provider).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogoutAccount {
    /// The provider's id, as `get_login_providers` names it: what `logout` is given with the number.
    pub provider: String,
    /// The provider's name as omp words it; empty where omp gave none.
    #[serde(default)]
    pub provider_name: String,
    /// omp's number of the credential: what `logout` signs out.
    pub id: u64,
    /// The account as omp words it (an address or a name); empty where omp gave none.
    #[serde(default)]
    pub label: String,
}

/// What a window has been told of the accounts that omp has a login for (`Event::LogoutAccounts`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LogoutAccounts {
    /// How many times it was told: a window that lists the accounts reads them again when this moves.
    pub seq: u64,
    pub accounts: Vec<LogoutAccount>,
    pub error: Option<String>,
}

/// What a window has been told of the tree of the session (`Event::Tree`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    /// How many groups have been told: a window that shows the tree reads it again when this moves.
    pub seq: u64,
    pub turns: Vec<TreeTurn>,
    /// The whole tree is here, and not only the way.
    pub complete: bool,
    pub error: Option<String>,
}

/// What an agent says of one of its models beside its name (`Event::ModelFacts`; `acp::omp_facts` reads omp's catalog into it). A figure that was not
/// said is none, and is shown as a dash: never as a zero.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelFact {
    /// The name of the model's option, `provider/id`: what `Input::Set { id: "model", .. }` says to choose it.
    #[serde(default)]
    pub value: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The catalog's score of how clever it is (omp's `int`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intelligence: Option<f64>,
    /// The catalog's estimate of how fast it answers, in tokens a second (omp's `tps`; omp's own measure is in a cache that its RPC does not give).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    /// How many tokens its window holds, and how many it may answer with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_out: Option<u64>,
    /// What a million tokens cost, in dollars: what goes in, what comes out, what is read from its cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_in: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_out: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_cache: Option<f64>,
    /// The state of its price where it is not the ordinary one: `free`, `included`, `variable`, `unknown`; empty for a price that is fixed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pricing: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reasoning: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vision: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beta: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recommended: bool,
    /// The provider's line about it, as one line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub blurb: String,
}

/// What a Thread says of a turn that is sent again by itself (`Event::Retrying`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retrying {
    /// Which try this is, from 1.
    pub attempt: u32,
    /// How many tries a message gets.
    pub of: u32,
    /// Whole seconds before the try goes; `None` once it has gone.
    pub left: Option<u64>,
}

/// What a Thread says of an agent that has said nothing for longer than it may (`Event::Silent`): how long it had been when the window was told, and when that was, so that the line can count on.
#[derive(Clone, Copy, Debug)]
pub struct Silent {
    told: u64,
    at: Instant,
}

impl Silent {
    /// How long the agent has said nothing, counted on from what the Thread was told.
    pub fn for_how_long(&self) -> Duration {
        Duration::from_secs(self.told()) + self.at.elapsed()
    }

    /// The seconds that the Thread was told, without counting on: what a run of pictures says, for a picture does not depend on how long the script took.
    pub fn told(&self) -> u64 {
        self.told
    }

    /// Silence that the Thread was told of `told` seconds into it, at the time of asking.
    pub fn told_at(told: u64) -> Silent {
        Silent { told, at: Instant::now() }
    }
}

/// What a Thread can have off that is a state and no event: each has one word in the footer (see `Event::Quiet`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuietKey {
    /// Undo cannot keep the files of the folder (`checkpoint::Error`).
    Undo,
    /// The agent takes none of Cursio's tools.
    Tools,
    /// The agent takes Cursio's tools over HTTP, through a door of the Thread (`mcp_http`): said because it is not the way of every agent
    /// (where tools are on in the ordinary way nothing is said), and so that the Thread is known to have them.
    ToolsHttp,
}

/// What the engine says it is doing while it stops a turn (`Working.doing`): a window shows its Stop as `Stopping` for as long as the agent
/// says so, whichever window or key asked.
pub const CANCELLING: &str = "cancelling\u{2026}";

/// The words of the line that ends a turn which a Stop cut short while a shell command ran, for an agent whose Stop leaves the command running
/// (`VendorAcpQuirks::stop_leaves_commands`, `fix192` t4, b816). The engine says them as the turn's `Done` words and the window shows them whole
/// (`chat_states::stopped_line_words`), where a Stop that the agent answered with `cancelled` shows `You stopped this`.
pub const STOPPED_MAY_RUN: &str = "Stopped, may still be running";

/// The note under a Stop whose end found a command that the turn had started and ended it (`build230`, `engine/command_end.rs`; for the cards that
/// say `stop_ends_commands`). The first sentence is short, as the first sentence of the note it replaces is (`chat_ui/window_tests/stop_note_narrow.rs`):
/// a narrow pane shows it alone and keeps the rest behind `Details`. Where the end found nothing the card's own note stands instead.
pub const COMMAND_ENDED: &str = "Stopped. The command it started was ended.";

/// The words of one quiet state: the footer shows `word`, its tooltip is `reason` and the card that a press opens has `reason`, then
/// `what_to_do`, then `details` under a line of their own. Plain words, no code: a person reads them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quiet {
    /// One or two words (`Undo off`).
    pub word: String,
    /// Why, in one sentence.
    pub reason: String,
    /// What a person can do about it, in one sentence (or that nothing is needed).
    pub what_to_do: String,
    /// What the program said in its own words, where there is something to say: it is shown under `Details` and nowhere else.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub details: String,
}

/// What kind of trouble the agent's own record of a failure names (AIR `sessionFailure.category`). It chooses the quiet sign of the row and nothing else: never its words,
/// never its buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    Connection,
    Limit,
    Request,
    Service,
    #[default]
    Unknown,
}

/// A way out that the agent recommends in its record of a failure and that the window can run (`retry`: the message is said again; `login`: the sign-in, at the agent's own
/// screen; `new_session`: a new Thread). A word that the window cannot run, or that comes twice, is not kept: a button is never made up from the category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureAction {
    Retry,
    Login,
    NewSession,
}

/// One incident that the agent put in the conversation as a record of its own (`Event::Failure`, `Item::Failure`): the words are the agent's (`title` whole, `details` behind a
/// press), and an incident is told again under the same `id` with a higher `revision` when it changes (a retry that goes on, then the end of it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    pub id: String,
    pub revision: u64,
    #[serde(default)]
    pub kind: FailureKind,
    /// An error. Where it is not, it is a warning: the operation can still succeed and the turn goes on.
    #[serde(default)]
    pub error: bool,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub details: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<FailureAction>,
}

/// A goal that the agent works towards across turns (`omp --mode rpc`: `goal` command, `goal_updated`, `get_state.goal`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub objective: String,
    #[serde(default)]
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_used: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_budget: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_used_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_budget_seconds: Option<u64>,
    /// A goal of the session that an agent publishes as its state (AIR `_meta.jetbrains.air.goal`: Claude Code, Codex) and no work that goes on between its turns:
    /// the actions of `_session/goal` that the agent says it takes (`set`, `pause`, `resume`, `clear`), and none where it said none. A button of the goal's line is
    /// drawn only for an action that is listed; `None` is every other goal (omp's), which has the three buttons it always had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<String>>,
}

impl Goal {
    pub fn is_paused(&self) -> bool {
        self.status.eq_ignore_ascii_case("paused")
    }

    /// Whether omp stopped it because the budget it was given is spent (`budget-limited`): it waits for the person, as a paused one does, and is not at work until it is resumed.
    pub fn is_budget_limited(&self) -> bool {
        self.status.eq_ignore_ascii_case("budget-limited")
    }

    pub fn is_done(&self) -> bool {
        matches!(self.status.to_ascii_lowercase().as_str(), "completed" | "complete" | "done" | "aborted" | "failed" | "stopped")
    }

    /// Whether the agent keeps it as the state of the session (`actions`): the live line, the pill and the Stop do not follow such a goal, which is no turn.
    pub fn is_session_state(&self) -> bool {
        self.actions.is_some()
    }

    /// Whether the agent says that it takes `action` of this goal (`pause`, `resume`, `clear`): a goal that is no session state takes all of them.
    pub fn takes(&self, action: &str) -> bool {
        self.actions.as_ref().is_none_or(|listed| listed.iter().any(|said| said == action))
    }

    /// Whether the agent still works towards it: what it begins between turns is work only while this is so (`Engine::at_work`), and the
    /// Thread's work of that kind ends when it is not (`ChatLog::apply`): one word for both, so that they do not part. A goal that the agent keeps as the
    /// state of the session is not work of that kind: the agent runs its turns as turns, and the Thread says Working for those (AIR: goal activity and prompt
    /// activity are independent).
    pub fn goes_on(&self) -> bool {
        !self.is_session_state() && !self.is_done() && !self.is_paused() && !self.is_budget_limited()
    }

    /// Formats spent tokens, token budget, and elapsed time into one quiet summary (`12.4k / 50k · 1m 20s`).
    pub fn budget_words(&self) -> Option<String> {
        let mut parts = Vec::new();
        match (self.tokens_used, self.token_budget.filter(|&b| b > 0)) {
            (Some(used), Some(budget)) => parts.push(format!("{} / {}", compact(used), compact(budget))),
            (Some(used), None) if used > 0 => parts.push(compact(used)),
            // What was spent is not known, which is not none: the dash is what the tray says for a count that the agent did not say.
            (None, Some(budget)) => parts.push(format!("\u{2014} / {}", compact(budget))),
            _ => {}
        }
        if let Some(secs) = self.time_used_seconds.filter(|&s| s > 0) {
            parts.push(crate::elapsed::took_secs(secs));
        }
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    }

    /// How the rail names the active or paused goal on the agent's card.
    pub fn rail_words(&self) -> String {
        let state = if self.status.is_empty() { "active" } else { self.status.as_str() };
        match self.budget_words() {
            Some(budget) => format!("Goal ({state} \u{b7} {budget}): {}", self.objective),
            None => format!("Goal ({state}): {}", self.objective),
        }
    }
}

/// What a session cost so far, as the agent says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    pub amount: f64,
    /// An ISO 4217 code: `USD`.
    pub currency: String,
}

/// How full the context of a session is, and what it cost.
#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    pub used: u64,
    pub size: u64,
    pub cost: Option<Cost>,
}

/// What a message that waits for room waits for (`Event::WorkWait`): the person limits how many Threads work at once on a computer, and that many do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkWait {
    /// How many Threads of the computer are at work.
    pub working: u32,
    /// How many the limit lets work at once.
    pub limit: u32,
}

/// What the agent said, in the answer that ended its last turn, of the prompt cache that the turn used (`Event::Cache`). An agent tallies the requests of a turn together, so each count
/// is the turn's and not one request's; each is none where the answer did not say it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheUsed {
    /// What the turn read from the cache.
    pub read: Option<u64>,
    /// What the turn wrote to the cache.
    pub written: Option<u64>,
    /// What went in outside the cache.
    pub input: Option<u64>,
    /// How long what was written is kept, in seconds, where the answer said how it was asked to be kept: an hour or five minutes.
    pub kept_secs: Option<u64>,
}

impl CacheUsed {
    /// The prompt cache that the answer to a prompt reports. The adapter of Claude Code (`claude-agent-acp` 0.102.0) ends a turn with `usage`: `inputTokens`, `cachedReadTokens` and
    /// `cachedWriteTokens` (and `outputTokens`, `totalTokens`), tallied over the requests of the turn; the names of the SDK's own record (`cache_read_input_tokens`,
    /// `cache_creation_input_tokens`, and the camel-case forms of them) are read as well, from `usage` or from `_meta.usage`. A count that is not a whole number of the size of a counter
    /// (a negative, a text, `NaN`) is not said. How long a write is kept is said by a record that splits the write by it (`cache_creation.ephemeral_1h_input_tokens` and
    /// `ephemeral_5m_input_tokens`, which the adapter reads itself for its idle compaction and does not pass on): an hour where any of the turn was written for an hour, as the adapter reads
    /// it, else five minutes where any was written for five, else not said. The names are the wire's and no text of the window: they are read here and not in `acp/engine/session.rs`,
    /// whose literals `words_test` counts as the window's English.
    pub(crate) fn of_answer(result: &serde_json::Value) -> CacheUsed {
        use serde_json::Value;
        let Some(usage) = result.get("usage").or_else(|| result.get("_meta").and_then(|meta| meta.get("usage"))).and_then(Value::as_object) else {
            return CacheUsed::default();
        };
        let count = |from: &serde_json::Map<String, Value>, names: &[&str]| -> Option<u64> {
            names.iter().find_map(|name| {
                let said = from.get(*name)?;
                said.as_u64().or_else(|| said.as_f64().filter(|number| number.is_finite() && *number >= 0.0).map(|number| number as u64))
            })
        };
        let split = usage.get("cache_creation").or_else(|| usage.get("cacheCreation")).and_then(Value::as_object);
        let wrote = |hour: bool| -> u64 {
            let names: &[&str] = if hour { &["ephemeral_1h_input_tokens", "ephemeral1hInputTokens"] } else { &["ephemeral_5m_input_tokens", "ephemeral5mInputTokens"] };
            split.and_then(|split| count(split, names)).unwrap_or(0)
        };
        let kept_secs = if wrote(true) > 0 {
            Some(60 * 60)
        } else if wrote(false) > 0 {
            Some(5 * 60)
        } else {
            None
        };
        CacheUsed {
            read: count(usage, &["cachedReadTokens", "cacheReadInputTokens", "cache_read_input_tokens", "cacheReadTokens", "cache_read_tokens", "cacheRead"]),
            written: count(usage, &["cachedWriteTokens", "cacheCreationInputTokens", "cache_creation_input_tokens", "cacheWriteTokens", "cache_write_tokens", "cacheWrite"]),
            input: count(usage, &["inputTokens", "input_tokens"]),
            kept_secs,
        }
    }
}

/// A count of tokens in few characters, the one way the window writes one (the Thread, the Usage page, the list of models): `8.2k`, `200k`, `1M`. A tenth under a hundred of a unit and
/// whole units from there, so that a count is never wider than five characters until it is a billion; a count that rounds up to the next unit is said in it (`999_500` is `1M`).
pub(crate) fn compact(count: u64) -> String {
    let trimmed = |value: f64, unit: &str| {
        let text = format!("{value:.1}");
        format!("{}{unit}", text.trim_end_matches('0').trim_end_matches('.'))
    };
    match count {
        0..=999 => count.to_string(),
        1000..=99_999 => trimmed(count as f64 / 1000.0, "k"),
        100_000..=999_499 => format!("{}k", (count + 500) / 1000),
        999_500..=99_999_999 => trimmed(count as f64 / 1_000_000.0, "M"),
        _ => format!("{}M", (u128::from(count) + 500_000) / 1_000_000),
    }
}

/// What is left of a window, written as `compact` writes a count, and none where it would read as the whole window: `1M` left of a window of `1M` (fourteen thousand tokens used) says that nothing is
/// used. The count and the window are said beside it, so a rest that rounds to the window says less than they do.
pub(crate) fn left_of_window(left: u64, window: u64) -> Option<String> {
    let said = compact(left);
    (said != compact(window)).then_some(said)
}

impl Cost {
    /// `$0.31`, or `1.50 CAD` where the sign of the currency is not known, and `$1,284` from a hundred on, as the Usage page says it (`figures::money_words`); nothing where there was no cost to speak of.
    pub fn words(&self) -> Option<String> {
        let sign = match self.currency.to_ascii_uppercase().as_str() {
            "USD" => Some("$"),
            "EUR" => Some("\u{20ac}"),
            "GBP" => Some("\u{a3}"),
            _ => None,
        };
        Self::said(self.amount, sign, &self.currency)
    }

    /// An amount in dollars as the badge of a card in the rail says it (`$0.04`, `<$0.01`): the same spelling as `words`, for a sum that is held without its currency.
    pub fn dollars(amount: f64) -> Option<String> {
        Self::said(amount, Some("$"), "")
    }

    fn said(amount: f64, sign: Option<&str>, currency: &str) -> Option<String> {
        (amount.is_finite() && amount > 0.0).then(|| crate::figures::money_words(amount, sign, currency))
    }
}

impl Usage {
    /// Whether the agent has said how many tokens its context holds: a count of nothing is no count (`readout::hold`), and a window with no count in it has no ring to draw (`ring_words`).
    pub fn counted(&self) -> bool {
        self.used > 0
    }

    /// How much of the context is used, in whole percent and cut down, so that a window with room in it is never `100%` (`figures::share`): not known where the agent has not said how much it
    /// holds. A count that the agent got wrong by the size of a word of memory is a share far past full and never one that wrapped round to nothing.
    pub fn percent(&self) -> Option<u64> {
        crate::figures::share(self.used, self.size)
    }

    /// `21% of 200k`, and `<1% of 200k` for a count that is something and less than one in a hundred of the window.
    pub fn context_words(&self) -> Option<String> {
        self.percent().map(|percent| format!("{} of {}", crate::figures::percent_words(percent, self.counted()), compact(self.size)))
    }

    /// What a chip says: the context, and the cost after it, or whichever of them there is. Nothing when there is neither.
    pub fn words(&self) -> Option<String> {
        let parts: Vec<String> = [self.context_words(), self.cost.as_ref().and_then(Cost::words)].into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    }

    /// How far the ring of the context is drawn, to the fraction of a percent that `ring_percent` cuts off: `0.4` for a context that holds something and is less than a percent of its window, which is a sliver
    /// of a ring and not an empty one, and `99.6` for one that has room, which is not a full ring (`figures::ring_step`).
    pub fn ring_share(&self) -> Option<f64> {
        (self.counted() && self.size > 0).then(|| self.used as f64 * 100.0 / self.size as f64)
    }

    /// The share of the window that the ring of the context draws: only where the agent has counted what its context holds. A window that was named and never counted (Gemini CLI says `used: 0`
    /// all the while) is an empty ring at nothing, and an empty readout is not drawn; the card says what the agent has said of it (`percent`).
    pub fn ring_percent(&self) -> Option<u64> {
        self.percent().filter(|_| self.counted())
    }

    /// What the chip of the ring says: the counted share of the context, and the cost after it, or whichever of them there is. Nothing for a window that was not counted and has no cost to speak of
    /// either: there is no ring then.
    pub fn ring_words(&self) -> Option<String> {
        let share = self.ring_percent().and_then(|_| self.context_words());
        let parts: Vec<String> = [share, self.cost.as_ref().and_then(Cost::words)].into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    }
}

/// What the window says to the program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Input {
    /// Something for the agent: as if it was typed and ended with Return. `files` go along with it: their paths,
    /// on the computer that the agent is on.
    Say {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
    },
    /// The answer to what was asked (`Event::Ask::id`): one of the offers, or
    /// none, which is saying no.
    Answer {
        ask: u64,
        #[serde(default)]
        choice: Option<usize>,
    },
    /// The answer to a question in which any of the offers may be chosen (`Shape::multi`): which are chosen, and
    /// words of the user's own besides, where the question lets them.
    Pick {
        ask: u64,
        chosen: Vec<usize>,
        #[serde(default)]
        text: Option<String>,
    },
    /// The answer to what was asked (`Event::Ask::id`), written: where the question lets it be (`Shape::free`),
    /// or asks for words and no choice.
    Reply { ask: u64, text: String },
    /// Change a setting of the session (`Setting::id`) to one of its values.
    Set { id: String, value: String },
    /// Stop what it is doing.
    Cancel,
    /// Tell all of it again.
    Resend,
    /// Take back what waits for its turn: the message that waits at this place of those that wait (the oldest is 0), if it
    /// still has these words. It may have been taken up while the hand was on its way: then the first that waits with these
    /// words is taken back, and when there is none, nothing is.
    Unqueue { at: usize, text: String },
    /// A line for the conversation to keep, which is no message of anyone's: "Handed off to Codex". The program keeps it with the rest
    /// and tells it again to a window that comes later, as it tells what it said itself.
    Note { text: String },
    /// Roll the conversation transcript back so only the first `keep` items remain (`Go back to here`).
    Truncate { keep: usize },
    /// Swap two of the messages that wait, the one at place `from` and the one at place `to` (the oldest is 0), as the arrows and the drag of the strip say. `text` is the words of the
    /// message that moves, as `Unqueue` has them: the queue may have moved while the hand was on its way (the one before it was taken up), and the message that was meant is then the
    /// first that waits with these words, and the place that it swaps with has moved as far as it did. None, from a window that does not say, is by the places alone.
    QueueMove {
        from: usize,
        to: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// A child pane spawned under this parent pane transitioned to `Needs Input` (`Waiting`) or finished (`Done` / `Error`).
    SubagentWake(crate::wire::SubagentWake),
    /// Act on the session's goal (`create`, `pause`, `resume`, `drop`, `get`).
    Goal {
        op: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        objective: Option<String>,
    },
    /// Cancel a running subagent (`omp --mode rpc`: `cancel_subagent`).
    CancelSubagent { id: String },
    /// Steer a running subagent (`omp --mode rpc`: `steer_subagent`).
    SteerSubagent { id: String, message: String },
    /// "Send now": the message that waits at this place (or, if the queue has moved, the first that waits with these words) goes
    /// before the others, and the turn that goes on is asked to stop for it. The others stay queued, in their order.
    SendNow { at: usize, text: String },
    /// The person goes to another question of the set that is asked (`Shape::kept`, or the fields of a form that is `Shape::paged`): what
    /// is picked and written in the one they leave is kept (what is kept of it before is replaced), and the program tells the question `to`
    /// again, with what was kept of it. Nothing goes to the agent before the last question is answered.
    Step { ask: u64, to: usize, chosen: Vec<usize>, text: Option<String> },
    /// Open the session in this file, in this Thread (omp's `/resume` window, `build66_omp_overlays` o3): the agent is asked for it at once, and when it
    /// is open the window is told the Thread of it from the beginning. When the agent cannot open it, the Thread is as it was and says why. Only omp's
    /// bridge takes it (`switch_session`): any other agent says that it cannot, once.
    OpenSession { session: String },
    /// Read the agent's list of models again (omp's model window asks when it opens: a sign-in made since the Thread began adds models). The
    /// list comes back as the facts of the models do (`Event::ModelFacts`); only omp's bridge takes it, any other agent has nothing to read.
    ReadModels,
    /// Read the tree of the session (omp's `/tree` and `/branch` windows ask when they open): the turns of the way come first and the whole tree
    /// after them, as `Event::Tree`. Only omp's bridge takes it, any other agent has no tree to read.
    ReadTree,
    /// Files that go with the answer to the question that waits (`Event::Ask::id`): all of them each time, so what was said before is replaced.
    /// The program keeps them for the answer and puts their paths in its words once (`answer_files::fold`); only a question that is asked
    /// alone and keeps its answer takes any, and a file that is gone, too large or one too many is left out with a note that says why.
    Attach { ask: u64, files: Vec<String> },
    /// Let the agent go: the Thread has been quiet and the agent can come back from its session (`Event::Wakeable`). The program does it only
    /// where nothing is going on (no turn, no ask, nothing queued, no tool, no helper) and says nothing where it does not: the window asks
    /// again no sooner than a minute later (`workspace::asleep::ASK_AGAIN`).
    Sleep,
    /// Bring the agent back from its session now, as a message does (a press on the chip that says it is asleep).
    Wake,
    /// Stop the program with this number that the agent left running (`Event::Running`). The first press asks it to end; a press after the wait, when
    /// it is still there, ends it with no asking; a number that is not in the list is not touched, and the window never says which signal
    /// (`running::Watch::stop`).
    StopRun { pid: i32 },
    /// Read the words of a helper that is over out of the file of it (the chip `Transcript` of its card, `card` being the call that holds that card): they
    /// stand in the card, in the order of the file, and where the file cannot be read the card says why. omp's bridge takes it (`get_subagent_messages`) and so does
    /// an agent that keeps its helpers' words in a file that this program reads (`Event::ReadsHelpers`, Claude Code); any other agent has no such file.
    ReadHelper { id: String, card: String },
    /// The window of the providers that omp can sign in to opened (`/login`): omp is asked which they are, and they come back as `Event::LoginProviders`. Only omp's
    /// bridge takes it, any other agent has no such list.
    ReadLoginProviders,
    /// A provider was picked in that window: omp signs in to it (`login`; it takes no other command until the person is done at the browser). `name` is what the window
    /// calls it, for the notes of the Thread. Only omp's bridge takes it.
    SignIn { provider: String, name: String },
    /// The window of the accounts that omp has a login for opened (`/logout`): omp is asked which they are (`get_logout_accounts` for each provider it has a key for), and they come back as
    /// `Event::LogoutAccounts`. Only omp's bridge takes it, any other agent has no such list.
    ReadLogoutAccounts,
    /// An account was picked in that window: omp signs it out (`logout`, which takes the provider's id and omp's number of the credential). `name` is what the window calls the provider and
    /// `label` the account, for the note of the Thread that says how it went. Only omp's bridge takes it.
    SignOut { provider: String, credential: u64, label: String, name: String },
    /// A turn of another branch of the session was picked in the Tree window: omp is asked to stand there (`navigate_tree`, inside the one session file) and the Thread is told
    /// again as it is on that branch, with the words of that turn for the field. `id` is the turn's own name in omp's tree. Only omp's bridge takes it.
    GoToTurn { id: String },
    /// The capsule of a question that the agent does not wait for was pressed (`Event::Later::id`): the question is asked as a card, in front of whatever waits.
    OpenLater { ask: u64 },
    /// `Sign in at the terminal` was pressed while the agent signed itself in (`Event::SignInByAgent`): the attempt in the browser is given up and the card's own line is run at the
    /// terminal of this pane, as `Sign in` runs it for an agent whose page ends in a code. An agent whose card has no such line ignores it, and so does a Thread that is not signing in.
    SignInAtTerminal,
    /// "Send now" that stops the turn (`queue_send_now = "interrupt"`): as `SendNow`, with the one difference that an agent that could take the message into the turn is not
    /// asked to, so the turn that goes on is asked to stop for it and the message goes first, as a turn of its own, whichever agent it is. A program that does not know this
    /// word does nothing with it.
    SendNowStopping { at: usize, text: String },
    /// An answer, a pick, a reply or a step that says WHICH question of a set (`Shape::kept`), or which field of a form that is paged through (`Shape::paged`), it
    /// is for: the one the window was looking at when the person gave it (`Shape::step`). A set or a form has ONE number for all its questions, and two
    /// windows on it may be at different ones for a moment (one answered, the other has not heard yet), so what is said for a question that is not the one
    /// asked now is no answer to the one that is, and no step from it either (it would keep a pick in the wrong question and move the set from where it
    /// is not): the first answer to a question is the answer, and the second goes nowhere. It is no word of its own on
    /// the wire: the place is one more field, `at`, of the input that it goes with (`input_json`, `input_of`), so a window that says none is read as it
    /// always was, and a program that does not know the field reads the input without it.
    #[serde(skip)]
    Placed { at: usize, input: Box<Input> },
    /// A side question of omp (`/btw`): omp answers it from the session as it stands, with no tool run and nothing added to the session, and the answer comes back as
    /// `Event::BtwTurn` and `Event::BtwDelta`. `topic` is the topic that the question goes on from (omp's id of it), none for one that begins a topic. Only omp's bridge takes it;
    /// any other Thread is told `Event::BtwRefused` at once.
    Btw {
        question: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
    },
    /// Stop the answer of a side question that is being written (`btw_cancel`): the one of this topic, or the one that is at work where none is named. What was written stays.
    BtwCancel {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        topic: Option<String>,
    },
    /// The panel of the side questions opened: omp lists the topics it keeps for the session (`get_btw_history`), and they come back as `Event::BtwTurn` for each and then
    /// `Event::BtwHistory`. Only omp's bridge takes it.
    ReadBtw,
    /// The Stop of a background task of the agent in the tray (`async_task_spawned`, the roster's rows that run apart from the turn) was pressed: the agent is asked to end it with its own request
    /// (`_session/async_task/stop`), and only if the agent said in the task's frame that it can (`canStop`). The row ends by the agent's own word, never by this one.
    StopTask { id: String },
    /// `Keep waiting` on the notice of an agent that has said nothing for too long (`Event::Silent`): the notice goes, and the engine says it again after twice the time, up to an hour. A program that does not
    /// know this word does nothing with it.
    KeepWaiting,
    /// `Stop waiting` on the line of a start that has gone on past ten seconds (`chat_ui::cards::STOP_WAITING_FROM`): the first start of the agent is given up now, as it is when its own time runs out,
    /// and the Thread says so (`Phase::Init` and the wait for the first session). A program that does not know this word, or whose agent is up, does nothing with it.
    StopWaiting,
    /// The person took a turn back (`Undo`) and these files are back as they were before it: the agent is told once, with the words of its NEXT message, so that the message does not build on edits
    /// that are gone. `files` are the first few names of the files that were put back (the ones that the turn made, and that were taken away, among them) and `more` how many others there were. A
    /// telling with no name and no count takes the telling before it back. It is a note for the agent alone, for the session that has the Thread now: no window shows it, and it is no message of the
    /// person's.
    Undone {
        files: Vec<String>,
        #[serde(default)]
        more: usize,
    },
    /// `Restart agent` (a command of the Thread, the palette, and the pill of a Thread that lost its server): the agent of this Thread is begun again in the same conversation, so that it sees what changed since it
    /// began (its tool servers, skills, plugins, its sign-in). A turn that is at work is stopped first, as a Stop stops it; an agent that cannot go back to its conversation says so, and nothing is let go of.
    /// A program that does not know this word does nothing with it.
    RestartAgent,
    /// Combine the messages that wait, with these names (`queue_join::QueueFact::id`), into one that waits in the place of the first: their words one after the other with an empty line between
    /// them, and their files in their order, each message's own where it was said. All or nothing: the program answers with `Event::QueueReplaced`, or with `Event::QueueRefused` and the
    /// queue as it was. The lines must be next to each other, in the order of the queue, and every one of them a plain message that waits (`queue_join::Why`). A program that does not know this word does nothing.
    QueueJoin { ids: Vec<u64> },
    /// Split the combination with this name into the messages it was made of, in its place. A combination whose words were changed after it was made is not split unless `discard` says that
    /// the change is let go. A program that does not know this word does nothing with it.
    QueueSplit {
        id: u64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        discard: bool,
    },
    /// What `Say` is, for a combination that was taken back to be changed (`Unqueue`) and comes back: `was` is the name that it had, and the program puts what it was made of back with it, so
    /// that it can be split still, however its words were changed. A program that does not know this word does nothing with it, and the message is not said: a window says `Say` where it has no name.
    SayAgain {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
        was: u64,
    },
    /// What the window read of how freely omp acts, from omp's own config (`tools.approvalMode`): a Thread of omp on its own protocol tells no access as an option of its session, so this is what the
    /// Thread has, and the program keeps it for the session as it keeps any access. A Thread that comes back to omp wider than it was, or with no word of it, holds what waits until the person says so.
    /// `value` is omp's word for it, none where the read did not come; `name` is what the person reads for it; `picked` says the person chose it and omp's config took it, which is their word for the Thread
    /// and not only a reading. A program that does not know this word does nothing with it.
    Approval {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        picked: bool,
    },
    /// A one-time check on the owner's existing connection. Older programs ignore unknown input.
    ReadCodexThread { request: String },
    /// A recording is larger than a terminal command. Only the final message can start a turn.
    AudioPart { owner: AudioOwner, offset: usize, data: String },
    SayAudio { owner: AudioOwner, length: usize, text: String, files: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioOwner {
    pub upload: (u32, u64),
    pub session: String,
    pub run: u32,
    pub agent: String,
    pub account: String,
}

pub const AUDIO_PART: usize = 64 * 1024;

impl AudioOwner {
    pub fn accepts(&self, session: Option<&str>, said: &crate::vendors::session_actions::Said) -> bool {
        said.spoke && said.audio && said.route == crate::vendors::session_actions::Route::Acp
            && self.run == said.run && self.agent == said.agent && self.account == said.account
            && !self.session.is_empty() && session == Some(self.session.as_str())
    }
}

/// An event as it is written on the screen, where only a window that knows of
/// it will read it, and takes it only with the key of the pane: `ESC ] 7700 ; KEY ; json BEL`. The key has no `;`, so
/// the JSON begins after the first one that follows it.
pub fn event_command(token: &Token, event: &Event) -> String {
    format!("\x1b]{EVENT_CODE};{};{}\x07", token.reveal(), serde_json::to_string(event).unwrap_or_default())
}

/// Where what an `@` mention read for a message (the changes, the terminal, a page) is kept for it, among the temporary files: the
/// window writes it there, and the program that tells the agent knows by the place that it is Cursio's own text and not a file of
/// the person's.
pub fn context_dir() -> std::path::PathBuf {
    // A test build keeps it with the other folders of the test process, which go when it ends (the name is the same).
    #[cfg(test)]
    return crate::testkit::scratch::process_dir("cursio-context");
    #[cfg(not(test))]
    std::env::temp_dir().join("cursio-context")
}

/// The most that a file may weigh to go along with a message at all. A larger one is refused with a line, where it is attached and
/// again where the message is made.
pub const MOST_FILE: u64 = 50 << 20;

/// The most files that go along with one message: the window refuses a ninth where it is attached, and the program refuses a combination of messages that would carry more.
pub const MOST_FILES_WITH_A_MESSAGE: usize = 8;

/// An input as it is written to the program.
pub fn input_command(input: &Input) -> String {
    command(INPUT_CODE, &input_json(input))
}

/// An input as the JSON that the program reads. One that says its place (`Input::Placed`) is the input it goes with and one field more, `at`.
pub fn input_json(input: &Input) -> String {
    let Input::Placed { at, input } = input else {
        return serde_json::to_string(input).unwrap_or_default();
    };
    match serde_json::to_value(input) {
        Ok(serde_json::Value::Object(mut fields)) => {
            fields.insert("at".to_string(), serde_json::Value::from(*at));
            serde_json::Value::Object(fields).to_string()
        }
        _ => String::new(),
    }
}

/// What a window said, as the program reads it. An answer, a pick, a reply or a step that has an `at` that is a number says its place (`Input::Placed`); an
/// `at` that is not one is no place, and the input is read as a window that says none is (the `at` of the inputs that have one of their own is theirs).
pub fn input_of(json: &str) -> Option<Input> {
    #[derive(Deserialize)]
    struct Place {
        #[serde(default)]
        at: Option<usize>,
    }
    let input: Input = serde_json::from_str(json).ok()?;
    if !matches!(input, Input::Answer { .. } | Input::Pick { .. } | Input::Reply { .. } | Input::Step { .. }) {
        return Some(input);
    }
    match serde_json::from_str::<Place>(json) {
        Ok(Place { at: Some(at) }) => Some(Input::Placed { at, input: Box::new(input) }),
        _ => Some(input),
    }
}

/// Whether what a window says is too long for the program to take: its command is more than half of the most that the program's
/// decoder holds (`ttyio::MOST_SAID`), which drops what is longer and tells nobody. Half, for the bytes that come with it.
pub fn too_long_to_say(input: &Input) -> bool {
    input_command(input).len() > crate::ttyio::MOST_SAID / 2
}

fn command(code: &str, json: &str) -> String {
    format!("\x1b]{code};{json}\x07")
}

// ---- what a window knows of who tells it ---------------------------------------------

/// What a window is to do with what it hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Take it into the conversation.
    Take,
    /// It is no part of it, or it is not the time for it.
    Skip,
    /// Ask the program to say all of it again, and take nothing until it does.
    Ask,
}

/// What a window knows of the program that tells it a conversation: whether it speaks at all, and whether what
/// the window has of it is all of it. A window that is there from the start hears all of it. A window that comes
/// later (or finds the connection again) has not: it is told so by the first thing it hears, and asks for the
/// rest, once. It asks only a program that has spoken, so that nothing is written to one that does not know what
/// it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hearing {
    /// The program has said something in these words.
    speaks: bool,
    /// What the window has is all of what it said (or it was asked to say it again).
    whole: bool,
    /// It was asked, and has not begun again: what comes first is not part of what is asked for.
    waits: bool,
}

impl Hearing {
    /// What to do with an event that came.
    pub fn hear(&mut self, event: &Event) -> Next {
        self.speaks = true;
        // The seconds of a first install of the agent's adapter (fix105) are told before the conversation begins, and are no part of it: a
        // window takes them, and they neither make it ask for the rest nor stand in the place of the beginning that comes after. One that
        // waits for the program to begin again (it asked, and the program is busy with the install) takes nothing, as it takes nothing else.
        // The preview of a session (`Event::Preview`, build89) is told before the agent has started, and may come after its first word: it is
        // a part of no conversation either, and what it does when it is late is the log's to say (`ChatLog::preview_with`).
        if matches!(event, Event::Preparing { .. } | Event::Fetching { .. } | Event::Printing { .. } | Event::Preview { .. } | Event::PreviewKept) && !self.waits {
            return Next::Take;
        }
        if self.waits {
            if *event == Event::Reset {
                self.waits = false;
                self.whole = true;
                return Next::Take;
            }
            return Next::Skip;
        }
        if !self.whole {
            self.whole = true;
            // What begins at the beginning is all of it; anything else is a part.
            if !matches!(event, Event::Reset | Event::Hello { ready: false, .. }) {
                self.waits = true;
                return Next::Ask;
            }
        }
        if *event == Event::Beat { Next::Skip } else { Next::Take }
    }

    /// The connection to the program was lost and is back: what was said in between is not known. Whether to ask
    /// for it now: only a program that has spoken is asked.
    pub fn reconnected(&mut self) -> bool {
        self.waits = self.speaks;
        self.whole = self.speaks;
        self.speaks
    }

    /// For a program that cannot be asked just now (it is not reading what is written to it): it is asked when it next
    /// says something, which is the first thing it says that this window does not already know to be part of all of it.
    pub fn ask_when_it_speaks(&mut self) {
        self.waits = false;
        self.whole = false;
    }

    /// For a window that knows before it hears a word that the program has spoken and is there (a layout that it was brought back by says so): it asks at once, and not at the first
    /// thing it hears, which for a Thread at rest is its beat (a second apart, three once it has rested for a minute, five while it sleeps). What comes before the program begins
    /// again is not taken, as after any other ask. Whether it asks: not a window that has heard the program already, or has asked.
    pub fn ask_now(&mut self) -> bool {
        if self.whole || self.waits {
            return false;
        }
        self.speaks = true;
        self.whole = true;
        self.waits = true;
        true
    }
}

// ---- what a window keeps -------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolState {
    Running,
    Done,
    Failed,
    /// The user stopped it.
    Stopped,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub state: ToolState,
    pub details: Vec<Detail>,
    /// What it printed, as far as that was told, when `details` have only a part of it (see `Event::Output`).
    pub whole: Vec<Detail>,
    /// The call that this is a step of, when a child agent made it: the id of the call that started the child (see `Event::ToolBegan`).
    pub parent: Option<String>,
    /// The kind of child agent that it starts (an empty word where the agent does not say), when it starts one.
    pub agent: Option<String>,
    /// What it was given, in a line, for a call of a tool of a server.
    pub args: Option<String>,
    /// What the agent said this command is for, in its own words and one line (the `description` that Claude Code's `Bash` and OpenCode's `bash` are given beside the
    /// command, `Event::Assigned`): the row of the command says it (`Ran <purpose>`) and the card that the row opens holds the command itself, whole. None for a call that
    /// is no command and for one whose agent said nothing; it is never made of the command line or of the name of the tool, which are no words of the agent's about the work.
    pub purpose: Option<String>,
}

/// How far the plan of the turn that goes on has come: where it is among the items, how many of its steps are done, how
/// many there are, and the step that is at work.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub item: usize,
    pub done: usize,
    pub of: usize,
    pub doing: Option<String>,
}

impl Progress {
    /// What a chip says of it: `Plan 1/2`.
    pub fn words(&self) -> String {
        format!("Plan {}/{}", self.done, self.of)
    }

    /// What it says of the step that is at work, after that: `· Change it`.
    pub fn step(&self) -> Option<String> {
        self.doing.as_ref().map(|doing| format!("\u{b7} {doing}"))
    }
}

/// A turn of the Thread as its rows say it: the ONE rule of which turn a row is of, for everything that has to name it (the card of a plan, the
/// strip and the chip over the field, the list of to-dos, and the message of the person that sticks to the top), so that no two of them can name
/// different turns. A turn is what lies between two footers: a message that the person sends into it and the agent takes in is a part of it, not
/// the beginning of another, and the agent can go on with a turn of its own, with no message at all. What was told again from a session
/// (`ChatLog::history`) has no footers, so there each message of the person begins a turn and the last of them is over where the replay ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// Its first row.
    pub start: usize,
    /// Its last row: the footer that ends it, or the end of a replay. None while it goes on.
    pub end: Option<usize>,
}

/// Where the turn that goes on begins: after the last footer, and after what was told again from a session. Whatever is told now belongs to
/// the turn from here on, whoever has spoken in it.
pub fn run_start(items: &[Item], history: usize) -> usize {
    items.iter().rposition(|item| matches!(item, Item::Footer { .. })).map_or(0, |at| at + 1).max(history.min(items.len()))
}

/// The turn that the row `at` is of (see `Run`); none for a row that is not there.
pub fn run_of(items: &[Item], history: usize, at: usize) -> Option<Run> {
    if at >= items.len() {
        return None;
    }
    let is_message = |item: &Item| matches!(item, Item::User { queued: false, .. });
    let history = history.min(items.len());
    if at < history {
        let start = items[..=at].iter().rposition(is_message).unwrap_or(0);
        return Some(Run { start, end: Some(told_run_end(items, history, at)) });
    }
    let start = items[..at].iter().rposition(|item| matches!(item, Item::Footer { .. })).map_or(0, |footer| footer + 1).max(history);
    let end = items[at..].iter().position(|item| matches!(item, Item::Footer { .. })).map(|footer| at + footer);
    Some(Run { start, end })
}

/// The last row of the turn that the row `at`, told again from a session, is of (`run_of`'s end for it, without the cost of its beginning): the row
/// before the next message of the person's, or the last row that was told. `at` is within the first `history` items.
pub fn told_run_end(items: &[Item], history: usize, at: usize) -> usize {
    let history = history.min(items.len());
    items[at + 1..history].iter().position(|item| matches!(item, Item::User { queued: false, .. })).map_or(history - 1, |next| at + next)
}

/// The plan of the turn that goes on, if it has told one: the last plan from where the turn began. A plan of a turn that has ended is not at
/// work, and it is not this.
pub fn plan_at_work_in(items: &[Item], history: usize) -> Option<usize> {
    let from = run_start(items, history);
    items[from..].iter().rposition(|item| matches!(item, Item::Plan(_))).map(|at| from + at)
}

/// Whether the roster of subagents is up over the field: while a turn goes on it says how they came out, and after it only while one of them is at
/// work (a job that the agent says runs on its own). A roster of subagents that all ended is a list of what is over, and a turn that is over has no
/// use for it (b631: it stayed for ever, with the pill that says `Subagents 2/2 running`, when the agent never said that they ended). The window asks
/// the same of the entries of its list (`subagent_list::stands`); this is the rule said over the log's own subagents, which the tests of how a turn
/// ends hold their log to, so it is built for them only.
#[cfg(test)]
pub fn roster_shown(subagents: &[crate::acp::plan::Subagent], working: bool) -> bool {
    use crate::acp::plan::AgentStatus::{Pending, Running};
    (working && !subagents.is_empty()) || subagents.iter().any(|sub| matches!(sub.status, Pending | Running))
}

impl Tool {
    /// What `describe` says of the child agents beside a call: the call it is a step of (` in t1`), the kind of child it starts (` as
    /// Explore`) and what it was given (` (query: x)`). Nothing for a call that has none of them.
    fn family(&self) -> String {
        let mut said = String::new();
        if let Some(parent) = &self.parent {
            said += &format!(" in {parent}");
        }
        if let Some(agent) = &self.agent {
            said += &if agent.is_empty() { " as agent".to_string() } else { format!(" as {agent}") };
        }
        if let Some(args) = &self.args {
            said += &format!(" ({args})");
        }
        said
    }

    /// How many lines the whole of what it printed holds, and how many more were printed than it holds: (0, 0) when
    /// its card has all of what it printed.
    pub fn whole_lines(&self) -> (usize, usize) {
        count_lines(&self.whole)
    }

    /// Whether the call starts a child agent: of the kind that says so (see `acp::child`), or naming the agent that it starts. The rule is the log's own, since
    /// the end of a turn asks it (`ChatLog::settle_children`) in a build that has no window; the rows of the window ask it through `chat_tools::starts_child`.
    pub fn starts_child(&self) -> bool {
        self.kind == crate::activity::SUBAGENT || self.agent.is_some()
    }
}

/// How many of the details are lines that were printed, and how many lines were left out between them.
pub fn count_lines(details: &[Detail]) -> (usize, usize) {
    details.iter().fold((0, 0), |(kept, left), detail| match detail {
        Detail::Left(count) => (kept, left + count),
        // The place of a change in its file is no line of it.
        Detail::Skip(_) | Detail::More(_) | Detail::Cut { .. } | Detail::At(_) => (kept, left),
        _ => (kept + 1, left),
    })
}

// ---- what a helper says in its card -----------------------------------------------------------------------------------------
// These belong to the log, as `Tool::starts_child` does: the program that tells the words of a helper and the log that bounds them are both in a build that
// has no window, and the window asks for them through `chat_tools`.

/// The kinds of the rows that hold the words of a helper (a child agent of omp) in its card: what it said, what it thought, and a note about it (an IRC
/// card that came to it, that its words are being read, that they could not be). The program tells each as a call that began and ended with the words as what
/// it printed, so that all that keeps a call keeps them: in the order they came, in the card that they belong to.
pub const HELPER_TEXT: &str = "helper_text";
pub const HELPER_THOUGHT: &str = "helper_thought";
pub const HELPER_NOTE: &str = "helper_note";
/// A line about the reading of the helper's own file (`Input::ReadHelper`): that it goes on (a call that has not ended), that it did not go (a call that
/// failed, with the words of why) or that there was nothing in it. It is the only one of the four that the window may draw no more when something comes
/// after it.
pub const HELPER_READ: &str = "helper_read";

/// The marks at the end of a line of such a row, which say that the line goes on in the next: `CONTINUES` where a space would stand between the two,
/// `CONTINUES_IN_WORD` where a word was cut. They are of the private use area, which no text of a model is made of, and the window takes them out
/// when it joins the lines (`chat_tools::paragraphs`).
pub const CONTINUES: char = '\u{e000}';
pub const CONTINUES_IN_WORD: char = '\u{e001}';

/// Whether a row holds the words of a helper (`HELPER_TEXT`, `HELPER_THOUGHT`, `HELPER_NOTE`, `HELPER_READ`) and is no call of it.
pub fn is_words(kind: &str) -> bool {
    matches!(kind, HELPER_TEXT | HELPER_THOUGHT | HELPER_NOTE | HELPER_READ)
}

/// The paragraphs that the printed lines of a row of words are: the lines that go on (`CONTINUES`, `CONTINUES_IN_WORD`) are joined to the line after
/// them, and a line that does not ends a paragraph. A row that stops where a line goes on ends its paragraph there.
pub fn paragraphs(details: &[Detail]) -> Vec<String> {
    let mut out = Vec::new();
    let mut open = String::new();
    for detail in details {
        let Detail::Output(line) = detail else { continue };
        if let Some(head) = line.strip_suffix(CONTINUES) {
            open.push_str(head);
            open.push(' ');
        } else if let Some(head) = line.strip_suffix(CONTINUES_IN_WORD) {
            open.push_str(head);
        } else {
            open.push_str(line);
            out.push(std::mem::take(&mut open));
        }
    }
    if !open.trim().is_empty() {
        out.push(open.trim_end().to_string());
    }
    out
}

/// How many lines of what a command that is at work has printed its shut row shows, and how many letters of them at most: Cursor's own
/// row shows five lines or two thousand characters, whichever is less (`fix186` t3, b765).
pub const TAIL_LINES: usize = 5;
pub const TAIL_CHARS: usize = 2000;

/// How many of the last lines of what a command at work has printed are told to a window while it goes on, and how many letters of them at most: what its open box holds, which
/// a reader follows to the end and scrolls back through (`live_of`). The shut row shows the last `TAIL_LINES` of them.
pub const LIVE_LINES: usize = 100;
pub const LIVE_CHARS: usize = 12_000;

/// The address of the picture that a line of what a tool printed is, when that is all the line is: `![image](file:///...)`, which is how a picture that a tool
/// sent comes into its card (`acp::transcript::picture_text` writes it, the path percent-encoded). Words round it, any other kind of address, a title, and an
/// address that has a space or a bracket in it are not a picture: the card draws those lines as the words they are. This is the ONE rule of which line of a tool
/// is a picture, for the card that draws it (`chat_ui::pictures::picture_line`) and for the tail that leaves it out (`tail_of`) (`fix197`, b825).
pub fn picture_address(line: &str) -> Option<&str> {
    let (alt, rest) = line.trim().strip_prefix("![")?.split_once("](")?;
    let url = rest.strip_suffix(')')?;
    let whole = !alt.contains(['[', ']']) && !url.contains(|c: char| c.is_whitespace() || c == '(' || c == ')');
    let is_file = url.get(.."file:".len()).is_some_and(|head| head.eq_ignore_ascii_case("file:"));
    (whole && is_file).then_some(url)
}

/// The last lines of what was printed, as `TAIL_LINES` and `TAIL_CHARS` bound them (`end_of`): what the shut row of a command at work shows under its line, out of what was told
/// of it (`live_of`).
pub fn tail_of(printed: &[Detail]) -> Vec<Detail> {
    end_of(printed, TAIL_LINES, TAIL_CHARS)
}

/// The last lines of what was printed, as `LIVE_LINES` and `LIVE_CHARS` bound them (`end_of`): what the engine tells of a command that is at work
/// (`acp::transcript::Tool::tail_to_tell`, `Event::Output` of a call that is not over), the window keeps as `Tool::whole`, and the open box of the command is set
/// from. A call whose permission is open and that has told nothing else has NO row of its own, the card says it (`PermissionPairs::tool_hidden`: its
/// `details` and `whole` are empty): the link of a picture was what made `golden_ask_pictures_perm` show a `Running` row, and a print that is only a picture leaves none.
pub fn live_of(printed: &[Detail]) -> Vec<Detail> {
    end_of(printed, LIVE_LINES, LIVE_CHARS)
}

/// What the engine tells of a command that is at work: the lines of `live_of`, and before them, where more were printed than the box holds, how many were left out
/// (`Detail::Left`), so that the box can say what it holds of what was printed (`Show 100 of 135 lines`) and can keep a reader's place while the end moves on and the first lines go.
/// Every reader of `Tool::whole` that wants the lines asks for `Output` and passes the mark by (`live_of`, `end_of`).
pub fn live_told(printed: &[Detail]) -> Vec<Detail> {
    let mut told = live_of(printed);
    let lines = printed.iter().filter(|detail| matches!(detail, Detail::Output(line) if picture_address(line).is_none())).count();
    if lines > told.len() {
        told.insert(0, Detail::Left(lines - told.len()));
    }
    told
}

/// How many lines of what a command at work printed are not in what its box holds, as `live_told` said: none for one that said nothing of it.
pub fn live_left_out(whole: &[Detail]) -> usize {
    whole.iter().map(|detail| if let Detail::Left(count) = detail { *count } else { 0 }).sum()
}

/// The end of what was printed, `lines` of them and `letters` at most: the end is kept, and a line that does not fit is left out whole where others are kept (a line that
/// stands alone is kept: the card cuts it). What is not a line of the print (a gap, a file's name, a code) is not among them, and neither is a line that is only a
/// picture (`picture_address`): a picture is drawn by a card (the permission's, or the call's own when it ends), and in the tail it was the link as text, a line of the
/// five and its letters taken from the words.
fn end_of(printed: &[Detail], lines: usize, letters: usize) -> Vec<Detail> {
    let mut kept: Vec<Detail> = Vec::new();
    let mut counted = 0;
    for detail in printed.iter().rev() {
        let Detail::Output(line) = detail else { continue };
        if picture_address(line).is_some() {
            continue;
        }
        let width = line.chars().count();
        if kept.len() == lines || (!kept.is_empty() && counted + width > letters) {
            break;
        }
        counted += width;
        kept.push(detail.clone());
    }
    kept.reverse();
    kept
}

/// What an answer says when the user let go of the ask on purpose (`Skip`, Escape, a message sent instead): an ask that nobody answered
/// (the turn ended, it was stopped, the agent went) has no words at all.
pub const SKIPPED: &str = "Skipped";

/// What the line of an ask says when the answer was a secret: that it was given, and nothing of it. It is the label of `Event::Answered`, so a
/// row, a saved Thread, a hand-off and a picture all carry these words and never the value (`Shape::secret`).
pub const KEPT_PRIVATE: &str = "Answered (kept private)";

/// How a question was answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub label: Option<String>,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub what: AskKind,
    pub title: String,
    pub details: Vec<Detail>,
    pub offers: Vec<String>,
    pub shape: Shape,
    pub answer: Option<Answer>,
}

impl Ask {
    /// The id of the `Tool` call this permission is about, when known.
    pub fn call(&self) -> Option<&str> {
        self.shape.call.as_deref().filter(|id| !id.is_empty())
    }

    /// Whether what the program says of an ask with this number is THIS ask told again, and no other ask that has its number. A set of questions is told again at each of
    /// its questions (other words, other offers), so it is read by what stays the same of it: that it is a set, how many questions it has, how it is kept and its heading.
    fn is_told_again(&self, what: AskKind, title: &str, details: &[Detail], offers: &[String], shape: &Shape) -> bool {
        if self.what != what {
            return false;
        }
        match (self.shape.step, shape.step) {
            (Some((_, of)), Some((_, told_of))) => of == told_of && self.shape.head == shape.head && self.shape.kept == shape.kept && self.shape.paged == shape.paged,
            (None, None) => self.title == title && self.details == details && self.offers == offers,
            _ => false,
        }
    }
}

fn clean_shell_for_pair(text: &str) -> &str {
    let text = text.trim();
    let first = text.split_whitespace().next().map(|w| w.trim_end_matches(':').to_ascii_lowercase());
    let rest = match first.as_deref() {
        Some("run" | "running" | "ran" | "bash" | "shell" | "execute" | "$") => {
            text[text.find(char::is_whitespace).unwrap_or(text.len())..].trim()
        }
        _ => text,
    };
    let rest = crate::activity::without_wrapping_ticks(rest).trim();
    if rest.is_empty() { text } else { rest }
}

/// What the row of a message that was said before the agent was up (`ChatLog::put_early`) tells of itself besides its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Early {
    /// The agent is on its way and will be told the message when it is up.
    Waits,
    /// The program ended before it was up: the message was not told to anyone.
    NotSent,
}

/// One thing in the conversation, as it is shown. Every row of the list takes the room of the largest variant, and an `Ask` carries the whole shape of its card, as in `Event`
/// (400 bytes and more, where a said line is 24), so it is held through a box: a Thread keeps its rows for as long as its pane lives, and each row that is no card was taking the
/// card's room. `Tool` is the next in size (224 bytes) and stays as it is: a box makes a call dearer, and a count of how many of a Thread's rows are calls is what would say
/// whether it pays (`item_size_tests`).
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    User { text: String, queued: bool, files: Vec<String> },
    /// What the agent says, in Markdown.
    Said(String),
    Thought(String),
    Tool(Tool),
    Plan(Vec<Step>),
    Ask(Box<Ask>),
    /// How a turn ended.
    Footer { how: How, words: String, secs: u64 },
    Note { text: String, bad: bool },
    /// The turn above was checkpointed, and changed this many files (see `Event::Checkpoint`): the line under its footer.
    Checkpoint { turn: u32, scope: String, root: String, files: usize },
    /// What an undo of a turn did, in words, made by the window and not told by the program (see `ChatLog::put`): the turn is its number
    /// in its `scope` (the numbers of two sessions of one Thread, which a switch of agent makes, are each their own, so a turn is only
    /// itself under both), with the checkpoints around the undo, from which it can be taken back (none once it was), and the folder they
    /// are of. `again`: it was the taking back of an undo, which brought the turn's changes back.
    Undone { turn: u32, scope: String, again: bool, words: String, root: String, around: Option<Box<(Checkpoint, Checkpoint)>> },
    /// What an agent that this Thread's agent started said when it stopped for the person, finished or failed (`Event::Report`): one row with the
    /// helper's pane (the number it had when it was told: a Thread that is read again later may have no such pane), its name, how it stands and
    /// what it said, whole. It is no part of the agent's own session, so a Thread that is loaded from the agent's file has none.
    /// Only locally delivered tasks carry a report key (the operation and round). An agent cannot supply one.
    Report { pane: u32, name: String, state: crate::wire::AgentState, said: String, task_key: Option<String> },
    /// The agent's own record of a failure (`Event::Failure`): one row for each id of an incident, whose words are the agent's.
    Failure(Failure),
    /// What the commits of a turn did in git, or how the checks of a pull request ended: a row that the window makes from git's own log and what GitHub says (`chat::git_card`,
    /// `Workspace::git_card_*`), under the end of its turn. It is no part of the agent's own session, so a Thread that is loaded from the agent's file has none, and it is not kept.
    Git(Box<GitRow>),
    /// The commands of this Thread, as `/help` lists them (b2401): a card that the window makes from the rows of the `/` menu, at the end of the Thread. It is no part of the agent's own session,
    /// so a Thread that is loaded from the agent's file has none, and it is not kept.
    Help(Box<HelpCard>),
}

/// What a turn that did not end well is said again with.
#[derive(Clone, Debug, PartialEq)]
pub struct Retry {
    /// The row of the turn's footer, which is where the way to do it is.
    pub row: usize,
    /// What the user said that began the turn, and what went along with it.
    pub text: String,
    pub files: Vec<String>,
}

/// What a message of the person carries: its words and the files that went along with it (their paths, on the computer the agent is on).
/// It is what the arrow up brings back to the field (`chat_ui::Recall`) and what a Stop gives back of the messages that waited
/// (`Event::QueueDropped`): the words alone left the files behind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub files: Vec<String>,
}

/// A message of words alone is equal to those words, which is what a test of the arrow up says of what it kept.
#[cfg(test)]
impl PartialEq<&str> for Message {
    fn eq(&self, words: &&str) -> bool {
        self.files.is_empty() && self.text == *words
    }
}

/// What the agent is busy with.
#[derive(Clone, Debug)]
pub struct Working {
    pub doing: Option<String>,
    began: Instant,
    /// Told as work with no `Started` before it: what omp's goal begins between turns. The end of a turn takes `Working` away (`Done`) and
    /// this has no turn to end, so the end of the goal does (`Goal`). A window that comes late to a turn whose `Started` is no longer kept
    /// is told the same way and is taken for this one: the end of a goal then puts the Thread at rest until the agent's next call.
    between_turns: bool,
}

impl Working {
    pub fn for_how_long(&self) -> Duration {
        self.began.elapsed()
    }
}

/// What the Thread says when a steer came back (`Event::Note`, in the words of `fail_pending_steer`): the first line of the note, which the card of the queue says too, in the same words.
pub const STEER_BACK: &str = "Your message is back in the queue.";

/// How many messages that were taken into a turn a Thread remembers (`ChatLog::was_steered`): the newest of them; an older one has no mark.
const MOST_STEERED: usize = 64;

/// The conversation as a window has been told of it.
#[derive(Default)]
pub struct ChatLog {
    pub who: String,
    /// Whose words the first items are, when they are not those of the agent the Thread is with now (`who`): a Thread that went on in its
    /// own pane with another agent keeps what the first one said (`workspace::agent_switch`), and an agent that came up under another name
    /// in a log that had things in it (`Event::Hello`) left them under its own. One entry for each run of items of one voice, from the first
    /// item on: `(end, name)` says that the items from the end of the run before to `end` were said by `name`. What comes after the last run
    /// is `who`'s, so a Thread that never went on with another agent has none; see `author_of`. A run of `who`'s own words can stand in the
    /// table too (a Thread that went back to its first agent), and a head is wanted only where the voice changes (`voice_starts`).
    pub voices: Vec<(usize, String)>,
    /// The first rows were carried here by a fork and keep whose words they were (`Terminal::chat_put_said_by`), so that what another agent said is not taken for words of this Thread's own session
    /// (`fork_at`). A fork is one agent's Thread: no head tells those rows apart (`chat_ui::heads`).
    pub carried_by_fork: bool,
    /// How many of the first rows a fork from a summary put here (`Terminal::chat_told_in_a_brief`): the agent of the Thread was told them in a brief, whoever said them, so its session holds none of them word for word
    /// and no choice under them is made in it (`fork_at`). What the agent says itself comes after them, and a Thread that its agent tells has none.
    pub brief_rows: usize,
    /// The Thread has no agent yet: it was opened (the plus, New Tab) where no agent was found, or none was chosen, and the room says so
    /// and offers the list of agents (`workspace::agent_switch`). The window made this log; no program tells it, and a pick of an agent
    /// replaces the pane's program in place and gives the pane a log of its own.
    pub agentless: bool,
    pub cwd: String,
    /// The session it is of, once the agent has said (see `Event::Hello`).
    pub session: Option<String>,
    /// The agent can be talked to.
    pub ready: bool,
    /// The rows, from the first that was told. A window keeps all of them for as long as its pane lives, and a long Thread's rows are the one thing that grows without end here. What the program
    /// keeps to tell again is cut at `MOST_KEPT` bytes and `MOST_KEPT_EVENTS` events of `acp::engine`, the oldest first, so the window's rows are the only copy of what is older than that; and a
    /// row's number is the program's number too (`Input::Truncate { keep }`, `Event::Truncated`, `ChatEvent::RestartFrom` and `ForkFrom`), so a window that let go of the front of its rows would
    /// name other rows than the program does. They are therefore given back whole and under the same numbers: a Thread that is out of sight and unread for a while has its rows in a file,
    /// and the first read after that brings them back (`filed_rows`).
    pub items: Rows,
    /// The words of the first message that the person said before the agent was up, which stand in the conversation as a row already
    /// (`put_early`) with the quiet mark of a message that waits. The agent's telling of that message (`Event::User`) is that row and makes no
    /// second one; the first message that it tells ends the wait whatever it says, and so does the start of its turn.
    pub early_words: Option<String>,
    /// The names of the rows of the messages of the person's that were said into a call (`spoken_rows.rs`), so that what a Thread was asked for in speech is known after the call is over.
    pub(crate) spoken: Vec<filed_rows::RowId>,
    /// Of those rows, the ones whose call is known, each with the number of the call that said it (`spoken_rows.rs`). A call that is going looks only at these for its own first words,
    /// because the telling of a message from an earlier call may come after the new one began. Nothing else keeps a number: a telling again of the session, a file and a new log have none.
    pub(crate) spoken_in: Vec<(filed_rows::RowId, u64)>,
    /// What a telling again of the session takes through it: where the spoken rows stood and the agent and session they were said to, until the session has told its rows (`Event::Resumed`).
    pub(crate) spoken_again: Option<spoken_rows::Through>,
    pub working: Option<Working>,
    /// The program ended: nothing more is said, and nothing can be asked.
    pub over: bool,
    /// What can be changed in the session.
    pub settings: Vec<Setting>,
    /// The commands of its own that the agent has.
    pub commands: Vec<Command>,
    /// How many models the agent listed and how many of them the window was told, when the list was cut to what a window takes (`Event::ModelsCut`); none for a list that is whole.
    pub models_cut: Option<(usize, usize)>,
    /// How full the context of the session is, and what it cost, when the agent says: the last good reading of what it said, which `readout` holds still.
    pub usage: Option<Usage>,
    /// What `usage` is made of: the reading held and the doubts about the next reports. Open like the rest, for a log is built with `..ChatLog::default()` outside this file.
    pub readout: Readout,
    /// The models that served the answers and the edits that the agent refused, by why, as `(name, how many)` with the most first, when it says
    /// (`Event::Stats`): the Session window lists them.
    pub served: Vec<(String, u64)>,
    pub refused: Vec<(String, u64)>,
    /// What the agent said of the prompt cache at the end of the turn that ended last, when it says (`Event::Cache`).
    pub cache: Option<CacheUsed>,
    /// What the message that waits waits for, while it waits for room (`Event::WorkWait`).
    pub work_wait: Option<WorkWait>,
    /// The agent's sign-in goes on, on the screen of the pane (see `Event::Login`).
    pub login: bool,
    /// The agent signs itself in, in the browser, and whether the Thread can offer the terminal in its place (see `Event::SignInByAgent`): none while it does not.
    pub agent_signing: Option<bool>,
    /// How going back to a session went, when the conversation did (see `Event::Resumed`): whether the agent tells what was said
    /// in it, and how many things it told.
    pub resumed: Option<(bool, u64)>,
    /// How many of the first items were told again from a session that was gone back to (see `Event::Resumed`, `loaded`): the turns in
    /// them are over, though no `Item::Footer` ends any of them, because only a turn that is lived here is given one (the agent's
    /// replay says what was said and done, and not how a turn ended). What comes after them was lived here, and is read as it always was.
    pub history: usize,
    /// When the session's own file says each of the things it told again was said, by item, in milliseconds since 1970: only an item that has a
    /// time of that kind is in the table. A preview brings them (`PreviewRow::at`), and the replay that takes the rows' place gets them for the rows
    /// that say the same (`end_preview`); a session that is told again from its start has none (`Event::Reset`), and a replay that no file was read
    /// for has none. What a Thread shows as the time of a thing that was said before this window looked is this, or nothing: never the moment
    /// that the session was loaded (`ChatLog::told_time`).
    pub told_at: std::collections::HashMap<usize, u64>,
    /// The agent's todo list in its phases, when it keeps one (see `Event::Todos`); `acp::plan::tally` says how far it has come.
    pub todos: Vec<crate::acp::plan::Phase>,
    /// The row where the turn began in which the list of to-dos was told last (`run_start` at that time): the list is that turn's, and the
    /// drawer of it is shown where that turn is and not under the message of an older one.
    pub todos_from: usize,
    /// The subagents that the agent runs and ran (see `Event::Subagents`).
    pub subagents: Vec<crate::acp::plan::Subagent>,
    /// The subagents that the window stopped because nobody said their end (`stop_subagents`), as the agent last told each of them: a roster that is told
    /// again with one of them as it was is not a word that it goes on, and it stays stopped; a roster that says more of it is taken.
    pub stopped_subagents: Vec<crate::acp::plan::Subagent>,
    /// The calls that began a helper and are still at work though the turn that began them ended well (`ChatLog::goes_on`): an agent whose helper answers in a turn of its own
    /// (`vendors::helper_answers_in_own_turn`) ends the turn with the call open, and so does one whose roster says that the helper runs apart. Each ends by its own word, or is settled at the end of
    /// the next turn, by a Stop or with the program, whichever comes first (`settle_carried`); a window reads the list to show what goes on as at work in a turn that is over (`ChatLog::tree`).
    pub going_on: Vec<String>,
    /// The goal the agent works towards across turns (`omp --mode rpc`: `Event::Goal`).
    pub goal: Option<Goal>,
    /// Latest composer prefill `(seq, text)` requested by an extension (`Event::EditorText`).
    pub editor_prefill: Option<(u64, String)>,
    /// What the agent says that the person writes next, `(seq, text)` (`Event::Suggestion`): the seq says which one a window has put away (Escape, a typed letter).
    pub suggestion: Option<(u64, String)>,
    /// The values that the agent recommends for its settings, `(setting id, value)` (`Event::Recommended`).
    pub recommended: Vec<(String, String)>,
    /// The levels of effort that each of the agent's models says it has, for the models that say any (`Event::Efforts`).
    pub efforts: Vec<ModelEfforts>,
    /// The questions that the agent asked and does not wait for, `(id, how many questions, the first)` (`Event::Later`): one capsule in the working line stands for them until they are
    /// opened, taken back, the turn ends or the program begins again (its numbers are its own). No part of what waits for the person: `asked` never says them.
    pub later: Vec<(u64, usize, String)>,
    /// The last link that was to be opened `(seq, url)` (`Event::OpenUrl`); the window opens a link whose `seq` it has not seen.
    pub open_url: Option<(u64, String)>,
    /// Counts what was told, to know that something changed.
    pub told: u64,
    /// Counts only what is news of the agent's work: a word, a thought, a tool that began or ended, and the usage of the context. A heartbeat, the
    /// clock of the turn, a setting and a note are none, so a count that stands still is an agent that said nothing (the live line says so when
    /// it has been quiet for a minute, `live_line::QUIET_FROM`). It is kept across `Reset`, so that a session told again never counts back.
    pub news: u64,
    /// How many times the session was told again from its beginning (`Event::Reset`), counted by the log that each telling made new. Every telling takes the rows that the window made for the
    /// Thread (`ChatLog::put`) out with the agent's own, so a count that went up is a Thread that has to be looked at for what it showed (`Workspace::delegate_restore_results`). It is kept
    /// across `Reset`, as `news` is, and begins again from nothing with a Thread that is made anew.
    pub replays: u32,
    /// What `doing` found out at the count `told` was at, so that every frame does not read the last turn again.
    pub(crate) doing_memo: std::cell::RefCell<Option<(u64, crate::activity::Doing)>>,
    /// The two lists of item numbers that the strip at the side of a Thread keeps, as they were last made, and how far they are right (see `listed`).
    pub(crate) listed: std::cell::RefCell<Lists>,
    /// The agent says that it can fork a session: a message then has a button that begins another session from it (see
    /// `Event::Forkable`). It stays false for an agent that does not say so.
    pub can_fork: bool,
    /// The agent supports in-place session DAG rewinding (`omp --mode rpc` `branch` command) without restarting the process.
    pub can_rewind: bool,
    /// The agent says that it takes no pictures in a prompt (see `Event::Takes`): a picture is then not offered to it. Until it says
    /// anything it is taken to take them, so that nothing is refused for what is not known.
    pub no_images: bool,
    /// Where an ask was answered from when it was not here, by the ask's number (see `answered_elsewhere`): the line of its answer says so.
    pub answered_from: Vec<(u64, String)>,
    /// The places, as the program counts them, of the messages that the window took back itself (`spent`) and that the program has not said it took back
    /// (`Event::Unqueued`) yet: the row is gone already, so the word that names such a place is used up and not made twice. A word that names another place is the
    /// program's own (it took up the first that waits, or gave all up) and is made. A place for which no word comes (the program refused: the message was not
    /// there for it any more) goes when a word comes that names it or one that the program says of a later one: it never makes a word of another place be dropped.
    pub optimistic_unqueues: Vec<usize>,
    /// The same for the swaps of two that wait (`Event::QueueMoved { from, to }`): only the word that names these two places is the answer to the window's own swap.
    pub optimistic_swaps: Vec<(usize, usize)>,
    /// The first lines of the program's queue by name, as it told them last (`Event::QueueFacts`), and how many messages wait in all: what a window picks lines to combine by, where they
    /// are the facts of the rows it has (`queue_facts_by_row`).
    pub queue_facts: Vec<queue_join::QueueFact>,
    pub queue_total: usize,
    /// What the program told last that it would not combine or split, with the number of the telling and whether it was a split (`queue_refusal`).
    pub queue_refused: Option<(u64, bool, queue_join::Why, u64)>,
    /// Total items expected during a session replay, when the agent reported it.
    pub loading_total: Option<u64>,
    /// Quiet notes that the window put into the conversation itself (`ChatLog::put`), which stay when the agent comes up (`Hello { ready: true }`).
    pub put_notes: Vec<String>,
    /// The words that a superagent gave the worker this Thread is of (`Event::Mandate`): the quiet note that says them is of the conversation and stays when the agent comes up,
    /// where a note that was told before it is taken away. The session tells it again each time it is told from its beginning, so it is not kept across `Reset`.
    pub mandate: Option<String>,
    /// The ids of the calls that update the to-do list (`activity::is_todo_update`), which the plan card draws and which are no row and no tool used:
    /// the call that begins is told of and not kept (`hushes`), and what comes of it is dropped by its id. At most `MOST_HUSHED`.
    pub(crate) hushed: std::collections::HashSet<String>,
    /// The ids of those calls that are at work (`hushes`): a call that updates the to-do list is no item, so the live line cannot find it among them, and asks the log
    /// (`updating_todos`) to say Cursor's `Updating todos` while one goes on. An id goes with its call's end, and all of them with the end of the turn.
    pub(crate) hushed_running: std::collections::HashSet<String>,
    /// The ids of the calls that were stopped because nobody told how they ended (their turn failed, the program ended, a replay stopped short, or a good end of the turn came with the
    /// call still at work): they are not calls that a person stopped, and their row says that how they ended is not known (`outcome_unknown`). An id goes if the agent tells the end after all.
    pub(crate) unknown_ends: std::collections::HashSet<String>,
    /// Whether a call that is no row (`hushes`) began since the last words or thought: what the agent says next is a message of its own, as it was when a row
    /// of that call stood between the two. An agent that does not name its messages says that the words after a call go on, and with no row they were glued to the
    /// end of the words before it.
    pub(crate) after_hushed: bool,
    /// The notes of `put_notes` that a replay from the beginning (`Event::Reset`) took out with the rows and that have not come back yet, each with how many messages
    /// of the person stood before it: they are put back where the replay has said as many (`carried_notes`, `b968`).
    pub(crate) carried: carried_notes::Carried,
    /// The note that each call that ended in this Thread left, with the message that its words begin at, both by the names of rows (`call_note`, `Rows::id_of`): kept for as long as the Thread
    /// is told as it is, and none after a replay from the beginning, which has other names. A note that has none finds its place by what it holds.
    pub(crate) call_starts: Vec<(filed_rows::RowId, filed_rows::RowId)>,
    /// What omp said of the tools that its servers mounted (`xd://: mounted mcp__...`): the servers and their tools, which the Thread says once as one
    /// quiet note, and where that note stands (`mounts`, build225 item 2).
    pub(crate) mounts: mounts::Mounts,
    /// What an agent said to its own program (machine speech) and no row shows: kept in a file of the session (`quiet`).
    pub(crate) machine: quiet::Kept,
    /// The note that begins a Thread which went on with another agent in its own pane (`Continued with Codex · Summary`, `handoff::CONTINUED`): the
    /// window's own, which the agent's session has not (it begins with the pointer to the brief). It is kept across `Reset` and put above the pointer
    /// each time the session is told from its beginning, so that the pointer is a card and not a long box of words after the window was closed
    /// and opened again (`Terminal::pending_seam` gives it back from the saved Thread, and a note that `put` is given sets it).
    pub seam: Option<String>,
    /// The session title reported by the agent (`Event::Titled`), kept distinct from the agent's product identity (`who`).
    pub title: Option<String>,
    /// Waiting messages dropped by Stop (`(seq, messages)` from `Event::QueueDropped`), words and files, to be returned to the composer: one entry for each event,
    /// with a number of its own, for a Stop that gives back more than one event holds tells it in several, and the field takes each once, in order.
    pub dropped_queue: Vec<(u64, Vec<Message>)>,
    /// An incomplete message returned in consecutive QueueDropped events, and its total length.
    pub(crate) drop_part: Option<(usize, Message)>,
    /// The agent takes the window's steering and cancelling of a subagent (`Event::Steerable`): the roster has Steer and Cancel for a
    /// subagent that runs only when it does. It stays false for an agent that does not say so.
    pub can_steer_subagents: bool,
    /// The agent says that it takes a message into the turn that is at work (`Event::TakesInTurn`), so Send now does not stop the turn for
    /// it. It stays false for an agent that does not say so (Codex and omp are known by their cards: `ChatLog::steering`).
    pub takes_in_turn: bool,
    /// What the agent said of itself in this run, as one piece (`Event::Declared`): none until the program tells it, which a program of an older build never does (`ChatLog::said_now`
    /// makes the best of the single facts then).
    pub declared: Option<crate::vendors::session_actions::Said>,
    /// A replay keeps the advertised capabilities. At a new start their old
    /// account is not proof of the identity of the next connection.
    pub(crate) awaiting_declaration: bool,
    /// The agent says that it keeps what its helpers said in a file that its program can read (`Event::ReadsHelpers`): the card of a helper that is over has the
    /// chip `Transcript` though no roster says that the helper is over. It stays false for an agent that does not say so.
    pub reads_helpers: bool,
    /// The messages that were taken INTO the turn that was at work (a steer: `Event::Started` came while the turn went on and the message that waited was begun), each as
    /// the place of its row and the words it said: the row says `Steered` (`was_steered`). A row that has moved or says other words has no mark.
    pub steered: Vec<(usize, String)>,
    /// The message that a steer gave back to the queue (the agent did not take it), and the note that the Thread says of it (`STEER_BACK` and the line after it): the card of
    /// the queue says it too while that message is still the first that waits (`steer_back_for`).
    pub steer_back: Option<(String, String)>,
    /// What the Thread has off, one word each in its footer, in the order of `QuietKey` (see `Event::Quiet`).
    pub quiet: Vec<(QuietKey, Quiet)>,
    /// What the agent says of each of its models (`Event::ModelFacts`), in the order it gave them; none for an agent that says nothing.
    pub model_facts: Vec<ModelFact>,
    /// What the agent said of the tree of the session the last time it was asked (`Event::Tree`); none before it is asked.
    pub tree: Option<Tree>,
    /// What omp said of the providers it can sign in to the last time it was asked (`Event::LoginProviders`); none before it is asked.
    pub login_providers: Option<LoginProviders>,
    /// What omp has told of the side questions of the session (`Event::BtwTurn` and the others); nothing before the panel is opened.
    pub btw: btw::Log,
    /// What omp said of the accounts it has a login for the last time it was asked (`Event::LogoutAccounts`); none before it is asked.
    pub logout_accounts: Option<LogoutAccounts>,
    /// The provider made a request fail and omp waits to ask again (`omp_rpc::RetryNotice`): the working line says so while this is some.
    /// The notice itself comes as a thought (or as a note) and is never kept as one; the next thing the agent says or does clears it.
    pub retry: Option<crate::acp::omp_rpc::RetryNotice>,
    /// The agent's adapter is being put on this computer for the first time (`Event::Preparing`): who, and the seconds so far. The first `Hello` ends it.
    pub preparing: Option<(String, u32)>,
    /// What that first start is about to fetch (`Event::Fetching`): about how many megabytes, and whether the agent's own program is among them. The first `Hello` ends it too.
    pub fetching: Option<(u32, bool)>,
    /// The line that the agent's program printed last while it starts (`Event::Printing`), for the line of the start to show under its seconds. The first `Hello` ends it.
    pub printing: Option<String>,
    /// The turn that is at work failed in a way that may pass and is sent again by itself (`Event::Retrying`): the working line says which
    /// try of how many and how long is left. The next thing the agent says or does clears it, as it does omp's notice above.
    pub retrying: Option<Retrying>,
    /// The agent has said nothing for longer than it may (`Event::Silent`): the line says so and has `Stop`, `Keep waiting` and `Open in Terminal` beside it. The next thing the agent says or does, and the end of the turn, clear it.
    pub silent: Option<Silent>,
    /// The agent was let go of while the Thread was quiet (`Event::Asleep`): the rows stay, the session's id is kept, and the next message
    /// brings it back.
    pub asleep: bool,
    /// The Thread is idle until the next run of something its agent set going (`Event::NextRun`): the lists of tabs wear the quiet moon for it, as for a Thread that sleeps.
    pub next_run: bool,
    /// What the agent left running, as the program last told it (`Event::Running`): the chip over the field counts it and its card lists it.
    pub running: Vec<crate::running::Left>,
    /// What the agent keeps running for itself, as the program last told it (`Event::OwnRunning`): the one line of the tray that opens, and no Stop for any of it.
    pub own_running: Vec<crate::running::Left>,
    /// What the window was told of the Thread's programs and of the names of omp's servers, which the two lists above are made from: a program that is one of
    /// the servers is the agent's own, whichever the window heard first (`programs`, b2652). Nothing reads it but `programs`; it is crate-wide only because a
    /// `..ChatLog::default()` of another module wants every field in sight.
    pub(crate) programs: programs::Heard,
    /// The agent is being brought back from sleep: `ready` is false until it is up, and what it tells again of the session is not shown
    /// (the rows are here). `Hello { ready: true }` ends it.
    pub waking: bool,
    /// The agent said, when it started, that it can come back from its session (`Event::Wakeable`); false until it says so.
    pub can_wake: bool,
    /// The first rows are a preview of the session (`Event::Preview`): what it says, until the agent is up and tells the session itself.
    pub preview: Option<Preview>,
    /// How many times the first rows were replaced whole (the preview, by the session's own replay, or taken away). A window that has
    /// drawn the rows builds its list again from the top when this is not what it saw last (`ChatView::sync`).
    pub swaps: u64,
    /// Where each row that the last replacement took away (the preview's, and what stood after them) stands now among the rows that came in
    /// its place: the preview's by what they say, found from the end (`align_rows`), the rest where they went. The window keeps the rows that
    /// both lists have as they are (`ChatView::rebuild_after_swap`), so that a person who had scrolled up is shown the same place after it.
    pub swapped: Vec<Option<usize>>,
    /// The same for the rows that a `Reset` took away with a preview, when the session took the place of the preview that came after it before a window looked again: that window drew the rows
    /// that went with the reset, and `swapped` is of the ones that came after it (`swapped_since`). Empty where no reset took a preview away.
    pub swapped_older: Vec<Option<usize>>,
    /// The rows that a `Reset` took away with a preview, until the session takes the place of the preview that comes after it (`end_preview`) or that one is kept: what `swapped_older` is found from.
    pub(crate) gone: Rows,
    /// What `tool_mut` has looked through (see `Scans`).
    pub(crate) scans: Scans,
    /// The numbers of the asks that were among the items when the program began again (an `Event::Hello` that is not ready: what a program says first): it counts its asks from 1 on, so an
    /// ask that comes with one of these numbers is a NEW ask, whatever its words are, and takes the number out of this set when it is put among the items (b4022).
    pub(crate) ended_asks: std::collections::HashSet<u64>,
    /// What each call that started a child agent was sent to do, whole, by the call's id (`Event::Assigned`): the card that rests on its row.
    /// It is no part of the rows, so a preview that stands (`Preview`) does not hold it back: the ids are the same behind it. It is gone when the
    /// conversation is told again from its beginning, and it keeps at most `MOST_ASSIGNED` calls.
    pub assigned: std::collections::HashMap<String, String>,
    /// The lines that each call printed in colour, by the call's id (`Event::Ink`): the card of a command draws them in those colours. As `assigned`, it is no part of the
    /// rows, so a preview that stands does not hold it back; it is gone when the conversation is told again from its beginning, and it keeps at most `MOST_INKED_CALLS`
    /// calls.
    pub inks: std::collections::HashMap<String, Vec<crate::escapes::Inked>>,
    /// Where the lines that the card of each call leaves out are, by the call's id (`Event::Filed`): the file that holds them and how far the card has been given them (`filed_output::Place`), which is
    /// what the way to them in the card reads (`middle_ask`). As `inks`, it is no part of the rows, so a preview that stands does not hold it back; a call that is told again (its end or its
    /// output) has none until it is filed again, it is gone when the conversation is told again from its beginning, and it keeps at most `MOST_FILED_CALLS` calls, the latest.
    pub(crate) filed: std::collections::HashMap<String, filed_output::Place>,
    /// The files that each call made, by the call's id and the path that its diff says (`Event::Made`, b2595): undoing a turn from its diffs takes them away. As `assigned`, it is no
    /// part of the rows, so a preview that stands does not hold it back; it is gone when the conversation is told again from its beginning (the files are all there then, and a file
    /// that is there is not told as made), and it keeps at most `MOST_MADE_CALLS` calls and `MOST_MADE_FILES` files of each.
    pub made: std::collections::HashMap<String, Vec<String>>,
    /// The run of changes of one setting that the quiet note at the end of the Thread says, while that note is the end (`setting_notes`): a change of the same
    /// setting says its words in place of it. It is gone when the conversation is told again from its beginning, as the note itself is.
    /// Only `setting_notes` reads it; it is `pub(crate)` and not private because `terminal` and `terminal::across` build a log with `..ChatLog::default()`.
    pub(crate) setting_run: Option<setting_notes::Run>,
}

/// How many calls of child agents keep what they were sent to do (`ChatLog::assigned`): a Thread that started more keeps the first of them.
const MOST_ASSIGNED: usize = 400;
/// How many calls keep the files that they made (`ChatLog::made`), and how many files each: a Thread that made more keeps the first of them, and the rest are left as they are when it is undone.
const MOST_MADE_CALLS: usize = 400;
const MOST_MADE_FILES: usize = 64;
/// How many calls keep the lines that they printed in colour (`ChatLog::inks`): a Thread that ran more keeps the first of them.
pub(crate) const MOST_INKED_CALLS: usize = 200;
/// How many calls keep the way to the lines that their cards leave out (`ChatLog::filed`): a Thread that ran more keeps the latest of them.
const MOST_FILED_CALLS: usize = 400;
/// The most calls that update the to-do list that a log tells apart (`ChatLog::hushes`): a Thread of more of them shows the rest as the calls they are.
const MOST_HUSHED: usize = 4096;

/// A message of the person that a preview says: where the passages that this computer sent are the block of words that the agent was given, they stand as the chips of the message and the words
/// are the person's own, as the replay that takes the row's place tells them (`cited::sent`), so that the row is the same one when the agent is up.
fn preview_user(text: String, context: &std::path::Path) -> Item {
    match crate::cited::sent::restore(&text, context) {
        Some(back) => Item::User { text: back.words, queued: false, files: back.files },
        None => Item::User { text, queued: false, files: Vec::new() },
    }
}

/// Where each of the rows `shown` stands among the rows `now`, by what it says (the words of a message of the person, the words of the agent),
/// found from the END: the nearest row of `now` before the place of the row that follows it that says the same. A row that says what no row of
/// `now` does, and a row that is no words, has none.
fn align_rows(shown: &[Item], now: &[Item]) -> Vec<Option<usize>> {
    let mut found = vec![None; shown.len()];
    let mut before = now.len();
    for (at, item) in shown.iter().enumerate().rev() {
        let (user, words) = match item {
            Item::User { text, .. } => (true, text.trim()),
            Item::Said(text) => (false, text.trim()),
            _ => continue,
        };
        let hit = (0..before).rev().find(|&row| match &now[row] {
            Item::User { text, .. } => user && text.trim() == words,
            Item::Said(text) => !user && text.trim() == words,
            _ => false,
        });
        if let Some(row) = hit {
            found[at] = Some(row);
            before = row;
        }
    }
    found
}

/// Where a reader who was at the row `at` of the rows that `map` is of is shown among the new ones: where the row has its place, or else the next row after it that has one (the nearest before it
/// where none after has).
fn place_after(map: &[Option<usize>], at: usize) -> Option<usize> {
    map.iter().skip(at).find_map(|row| *row).or_else(|| map.iter().take(at).rev().find_map(|row| *row))
}

/// A preview that stands as the first rows of a log (`ChatLog::preview`). What the agent tells of the session while it stands is kept here,
/// out of sight, as a log of its own that begins empty, and takes the place of the rows when the agent is up (`ChatLog::end_preview`).
pub struct Preview {
    /// How many of the first items are the preview's: what came after them (a note that the window put) is not.
    pub rows: usize,
    /// The session as the agent tells it.
    behind: Box<ChatLog>,
    /// The rows are what the Thread itself said before its pane went to the agent's own screen (`ChatLog::mark_preview_old`), and not what the agent's own record says: what a person
    /// did on that screen is not among them, so the Thread says that the agent is reading it (`live_line`), which it does not say over the rows of a record.
    old: bool,
}

/// What `tool_mut` has looked through, so that a conversation that is told again from its beginning (a session that was gone back to has no
/// `Footer` in it and tens of thousands of items) is not read from its top for every tool it tells of. Both are right only as far as `touch`
/// says that the items are as they were.
#[derive(Default)]
pub(crate) struct Scans {
    /// The items before this one were looked through for a `Footer`, and `after_footer` is the place after the last of them (0 when none).
    footers_to: usize,
    after_footer: usize,
    /// None of the items before this one is a tool that is at work.
    calm_to: usize,
    /// The items before `users_to` were looked through for a message of the person that does not wait, and `after_user` is the place after the
    /// last of them (0 when none): where the turn that goes on begins. They are cells because `turn_start` is asked of a log that is only read.
    users_to: std::cell::Cell<usize>,
    after_user: std::cell::Cell<usize>,
    /// Where the tools of each id stand among the items before `tools_to`, every one of them and in the order of the items, so that the last of
    /// them is the one `tool_at` is asked for: the one thing a tool of a turn of thousands asks of the items is not read through them all.
    /// `placed` is the same places in the order of the items, for `forget`: what it takes out of the items takes its places out too, and an
    /// earlier tool of the same id is the last one again.
    tool_places: std::collections::HashMap<std::sync::Arc<str>, Vec<usize>>,
    placed: Vec<(usize, std::sync::Arc<str>)>,
    tools_to: usize,
    /// The ids of the questions that were among the items before `asks_to`, and the calls that one of them says it is for. What went from the
    /// items is left in, so these are hints that there MAY be a question: a question of an id that is not here (every new one) is not looked
    /// for through thousands of items, and a call that none names is not looked for among the questions of the turn.
    ask_ids: std::collections::HashSet<u64>,
    ask_calls: std::collections::HashSet<String>,
    asks_to: usize,
    /// How many items were looked at, for a test to count (the work is not done again for every tool).
    #[cfg(test)]
    looked: std::cell::Cell<u64>,
}

impl Scans {
    /// The items from `from` on may not be what was looked through. Of the footers only the place of the last one is kept, so what is known of
    /// the items before `from` is known only while that footer is before them (and the same of the last message of the person).
    fn forget(&mut self, from: usize) {
        if from < self.footers_to {
            if self.after_footer > from {
                self.footers_to = 0;
                self.after_footer = 0;
            } else {
                self.footers_to = from;
            }
        }
        if from < self.users_to.get() {
            if self.after_user.get() > from {
                self.users_to.set(0);
                self.after_user.set(0);
            } else {
                self.users_to.set(from);
            }
        }
        while self.placed.last().is_some_and(|(place, _)| *place >= from) {
            let Some((_, id)) = self.placed.pop() else { break };
            if let Some(places) = self.tool_places.get_mut(&*id) {
                places.pop();
                if places.is_empty() {
                    self.tool_places.remove(&*id);
                }
            }
        }
        self.tools_to = self.tools_to.min(from);
        self.asks_to = self.asks_to.min(from);
        self.calm_to = self.calm_to.min(from);
    }
}

/// Two lists of item numbers that a reader of the whole Thread makes of its items (the strip: the messages of the person and the answers of
/// the agent), as the log keeps them for it. A list is dear to make (it reads every answer) and cheap to keep, and the log is what knows when
/// its items change, so it keeps them with what says that they are still right: the count `told` was at and how many items there were when
/// they were made, and `held`, how many of the first items are as they were then. Whoever changes an item that a list can have a number of,
/// or puts one before it, says so through `touch`; what is added at the end needs no word, as `len` says it.
#[derive(Default)]
pub(crate) struct Lists {
    told: u64,
    len: usize,
    held: usize,
    marks: std::rc::Rc<Vec<usize>>,
    says: std::rc::Rc<Vec<usize>>,
}

/// `kept` as far as the item `from`, and `after` (the numbers of the items from `from` on) after it: the very list that `kept` is where that
/// is what it comes to, so that a reader can tell by its address that nothing moved.
fn spliced(kept: &std::rc::Rc<Vec<usize>>, from: usize, after: Vec<usize>) -> std::rc::Rc<Vec<usize>> {
    let cut = kept.partition_point(|&ix| ix < from);
    if kept[cut..] == after[..] {
        return kept.clone();
    }
    std::rc::Rc::new(kept[..cut].iter().copied().chain(after).collect())
}

impl ChatLog {
    /// The two lists that `make` makes of the items, made again only when something was told since the last time, and then only from the
    /// first item that can have changed: `make(items, from)` is asked for the numbers of the items from `from` on, and what comes before
    /// stays as it was. A frame at rest reads no item at all, and one that follows an answer as it grows reads that answer.
    pub(crate) fn listed(&self, make: impl FnOnce(&[Item], usize) -> (Vec<usize>, Vec<usize>)) -> (std::rc::Rc<Vec<usize>>, std::rc::Rc<Vec<usize>>) {
        let mut lists = self.listed.borrow_mut();
        let len = self.items.len();
        if lists.told != self.told || lists.len != len {
            let from = lists.held.min(lists.len).min(len);
            let (marks, says) = make(&self.items, from);
            lists.marks = spliced(&lists.marks, from, marks);
            lists.says = spliced(&lists.says, from, says);
            (lists.told, lists.len, lists.held) = (self.told, len, len);
        }
        (lists.marks.clone(), lists.says.clone())
    }

    /// The items from the one at `from` on may not be what `listed` last saw: one is changed in place, taken out, or something came in
    /// before it.
    fn touch(&mut self, from: usize) {
        let lists = self.listed.get_mut();
        lists.held = lists.held.min(from);
        self.scans.forget(from);
    }

    /// An item that is being looked at, counted for a test (see `Scans::looked`).
    fn seen<'a>(&self, item: &'a Item) -> &'a Item {
        #[cfg(test)]
        self.scans.looked.set(self.scans.looked.get() + 1);
        item
    }

    /// The quiet state of `key`, when the Thread has it.
    pub fn quiet_of(&self, key: QuietKey) -> Option<&Quiet> {
        self.quiet.iter().find(|(held, _)| *held == key).map(|(_, quiet)| quiet)
    }

    /// What the conversation is doing and what its last turn has done, in the model's words (`activity::of_items`): read from the
    /// items again only when something was told since.
    pub fn doing(&self) -> crate::activity::Doing {
        let mut memo = self.doing_memo.borrow_mut();
        match &*memo {
            Some((told, doing)) if *told == self.told => doing.clone(),
            _ => {
                let doing = crate::activity::of_items(&self.items, self.working.is_some());
                *memo = Some((self.told, doing.clone()));
                doing
            }
        }
    }

    /// Notes that the ask with this number was answered from somewhere else than the chat (the rail), before the program says that it
    /// was answered: the item that it becomes says where from. Noted once.
    pub fn answered_elsewhere(&mut self, ask: u64, from: &str) {
        if !self.answered_from.iter().any(|(id, _)| *id == ask) {
            self.answered_from.push((ask, from.to_string()));
        }
    }

    /// Where the ask with this number was answered from, when it was not here.
    pub fn answered_from_of(&self, ask: u64) -> Option<&str> {
        self.answered_from.iter().find(|(id, _)| *id == ask).map(|(_, from)| from.as_str())
    }

    /// What the tip of Send now says for this Thread's agent: nothing where it takes the message into the turn that is at work (what it
    /// said in this run, or what its card records of it where it said nothing against it: `ChatLog::steering`), and the honest new-turn line where Send now
    /// stops the turn and starts the message as a new one.
    pub fn send_now_tip(&self) -> Option<&'static str> {
        if self.steering().0.confirmed_in_principle() {
            None
        } else {
            Some(crate::vendors::SEND_NOW_NEW_TURN_TIP)
        }
    }

    /// Whether the row `ix` is a message that was taken into the turn that was at work: its box says `Steered`, quietly.
    pub fn was_steered(&self, ix: usize) -> bool {
        self.steered.iter().any(|(at, said)| *at == ix && matches!(self.items.get(ix), Some(Item::User { text, queued: false, .. }) if text == said))
    }

    /// The note of a steer that came back, for the message that waits first with these `text` words (the two lines of the note, as the Thread says them): none for any
    /// other message, so the card of the queue says it only over the line it is about.
    pub fn steer_back_for(&self, text: &str) -> Option<&str> {
        self.steer_back.as_ref().filter(|(back, _)| back == text).map(|(_, note)| note.as_str())
    }

    /// The one place that says whether the agent can fork a session: what the program told (`Event::Forkable`) lands here.
    pub fn set_can_fork(&mut self, can: bool) {
        self.can_fork = can;
    }

    /// Records whether the agent supports rewinding its session DAG in place (`Event::Rewindable`).
    pub fn set_can_rewind(&mut self, can: bool) {
        self.can_rewind = can;
    }

    /// A note of the window's own (the program did not tell it), that stays: what could not be done and why. Said again
    /// straight after itself it is one note, so that a click that is tried three times says it once.
    pub fn say_here(&mut self, text: &str) {
        if matches!(self.items.last(), Some(Item::Note { text: last, bad: true }) if last == text) {
            return;
        }
        self.apply(Event::Note { text: text.to_string(), bad: true });
    }

    /// What the window says of something that happened and that is no failure (a subagent that was stopped when it was asked to): a plain
    /// note that stays, grey (`say_here` is red). Said again straight after itself it is one note.
    pub fn say_plainly(&mut self, text: &str) {
        if matches!(self.items.last(), Some(Item::Note { text: last, bad: false }) if last == text) {
            return;
        }
        self.put(Item::Note { text: text.to_string(), bad: false });
    }

    /// Puts `text` in the place of the red note at `at`, as a plain note that the window made and that stays (`fix198` t2: the line that says a session could not be
    /// opened here is replaced by the one that says where the window opened it). A place that is no red note is left as it is, and nothing else moves. It says whether
    /// it did.
    pub fn replace_red_note(&mut self, at: usize, text: &str) -> bool {
        if !matches!(self.items.get(at), Some(Item::Note { bad: true, .. })) {
            return false;
        }
        self.touch(at);
        self.items[at] = Item::Note { text: text.to_string(), bad: false };
        self.put_notes.push(text.to_string());
        self.told += 1;
        true
    }

    /// Takes the last red note that says `text` out of the Thread, where only notes stand after it (the messages that wait are not rows of what happened: they stay at the very end, and a note is written
    /// before them, `tail`). It is for the refusal of a press of the window that is no refusal any more because what it refused has been put right (`draft_missing`): the other notes, quiet or red, say what happened
    /// and stay, and so does a note that anything but a note came after (the agent's words, a turn, a tool), whose words the Thread has gone on from. It says whether it took one.
    pub fn take_back_red_note(&mut self, text: &str) -> bool {
        let mut at = self.tail();
        while at > 0 && matches!(self.items[at - 1], Item::Note { .. }) {
            at -= 1;
            if matches!(&self.items[at], Item::Note { text: said, bad: true } if said == text) {
                self.cut_note(at);
                self.told += 1;
                return true;
            }
        }
        false
    }

    /// Takes in what happened.
    pub fn apply(&mut self, event: Event) {
        if event == Event::Beat {
            return;
        }
        let event = read_from_the_left(event);
        if matches!(&event, Event::Hello { .. } | Event::Reset | Event::Over | Event::Login { .. } | Event::Asleep { .. } | Event::NextRun { .. })
            && let Some(said) = self.declared.as_mut()
        {
            said.codex_thread = None;
        }
        // What the agent tells of the session while a preview stands is kept behind it, and is no news to the rows that are shown: all of it
        // takes their place at once when the agent is up (`end_preview`).
        if let Some(preview) = &mut self.preview
            && matches!(
                event,
                Event::User { queued: false, .. }
                    | Event::Said { .. }
                    | Event::Thought { .. }
                    | Event::ToolBegan { .. }
                    | Event::ToolEnded { .. }
                    | Event::Output { .. }
                    | Event::Filed { .. }
                    | Event::Plan { .. }
            )
        {
            preview.behind.apply(event);
            return;
        }
        // The ring of the context says the last good reading and not the last report, and learns from what a Thread is told that a context was cut or a model changed (`readout`).
        self.readout.watch(&event);
        // A clear or another session takes the reading away; a report is told to `usage` by its own arm below.
        if matches!(event, Event::Hello { .. } | Event::User { .. } | Event::Settings { .. } | Event::Note { .. }) {
            self.usage = self.readout.shown().cloned();
        }
        self.told += 1;
        if matches!(event, Event::Said { .. } | Event::Thought { .. } | Event::ToolBegan { .. } | Event::ToolEnded { .. } | Event::Usage { .. }) {
            self.news += 1;
        }
        if self.preview.is_some() && self.ends_the_preview(&event) {
            self.end_preview();
        }
        // The wait that the provider asked for is over when the agent goes on, by a word, a tool, a question or the end of the turn; a
        // notice of another wait sets it again below. What only says how things are (a count of tokens, the clock, a setting) is no news of it.
        if self.retry.is_some()
            && matches!(
                event,
                Event::User { queued: false, .. }
                    | Event::Said { .. }
                    | Event::Thought { .. }
                    | Event::ToolBegan { .. }
                    | Event::ToolEnded { .. }
                    | Event::Plan { .. }
                    | Event::Ask { .. }
                    | Event::Started
                    | Event::Done { .. }
                    | Event::Note { .. }
                    | Event::Over
                    | Event::Output { .. }
                    | Event::Checkpoint { .. }
                    | Event::Truncated { .. }
            )
        {
            self.retry = None;
        }
        // The tries of a turn that is sent again are over when the agent goes on, by a word, a tool, a question or the end of the turn. A note
        // is no sign that it went on, and what only says how things are is none either.
        if self.retrying.is_some()
            && matches!(
                event,
                Event::User { queued: false, .. }
                    | Event::Said { .. }
                    | Event::Thought { .. }
                    | Event::ToolBegan { .. }
                    | Event::ToolEnded { .. }
                    | Event::Plan { .. }
                    | Event::Ask { .. }
                    | Event::Started
                    | Event::Done { .. }
                    | Event::Over
                    | Event::Output { .. }
                    | Event::Checkpoint { .. }
                    | Event::Truncated { .. }
            )
        {
            self.retrying = None;
        }
        // The silence of the agent is over when it says or does something and when the turn ends: the engine takes it back itself at a sign of life, and this is for a window that missed that word.
        if self.silent.is_some()
            && matches!(
                event,
                Event::Said { .. }
                    | Event::Thought { .. }
                    | Event::ToolBegan { .. }
                    | Event::ToolEnded { .. }
                    | Event::Plan { .. }
                    | Event::Ask { .. }
                    | Event::Started
                    | Event::Done { .. }
                    | Event::Over
                    | Event::Output { .. }
                    | Event::Checkpoint { .. }
                    | Event::Truncated { .. }
            )
        {
            self.silent = None;
        }
        if self.hushes(&event) {
            return;
        }
        match event {
            Event::Retrying { attempt, of, left } => self.retrying = Some(Retrying { attempt, of, left }),
            Event::Silent { secs } => self.silent = secs.map(Silent::told_at),
            Event::Reset => {
                // What the agent can do is not part of what was said, and is not told again with it. The seam of a Thread that went on with
                // another agent is not told by the session at all: it stays, to be put above the pointer when that is told again. The lines that the
                // window wrote itself are not in the session either, and are put back where the replay comes to their place (`put_carried_back`).
                let carried = self.notes_to_carry();
                // What the person said before the agent was up is no part of the session either: its row stands again after the reset, as the
                // window put it, for as long as the agent has not told it. A program that ended has no more to wait for it, and the words are
                // held by the window, which makes the row again where a Thread begins (`ChatView::show_first_words`).
                let early = self.early_row().filter(|_| !self.over).and_then(|at| match &self.items[at] {
                    Item::User { text, files, .. } => Some((text.clone(), files.clone())),
                    _ => None,
                });
                // The rows are made again, and the ones that were said into a call are named again where the session has told its rows (`spoken_rows.rs`).
                let spoken_again = self.spoken_through_reset();
                // The rows of a preview that this takes away may stand in a window that has not looked since: they are kept, to find a reader's place among the rows of the session that takes the place of the
                // preview that comes after this. Where this takes no preview away, the rows that an earlier reset took away stay.
                let gone = if self.preview.is_some() { std::mem::take(&mut self.items) } else { std::mem::take(&mut self.gone) };
                *self = ChatLog {
                    carried,
                    spoken_again,
                    gone,
                    told: self.told,
                    news: self.news,
                    replays: self.replays.wrapping_add(1),
                    // The rows that were shown are gone, and the list that was built of them is built again.
                    swaps: self.swaps + u64::from(self.preview.is_some()),
                    can_fork: self.can_fork,
                    can_rewind: self.can_rewind,
                    can_steer_subagents: self.can_steer_subagents,
                    takes_in_turn: self.takes_in_turn,
                    declared: self.declared.take(),
                    awaiting_declaration: self.awaiting_declaration,
                    reads_helpers: self.reads_helpers,
                    no_images: self.no_images,
                    can_wake: self.can_wake,
                    seam: self.seam.take(),
                    // The lists that omp's sign-in and sign-out windows are made of are told to the window that asked and to no window that comes later, so the telling again that a window
                    // opened beside this one asks for (it begins with this `Reset`) must not empty a window that has one of them open: nothing would tell it the list again.
                    login_providers: self.login_providers.take(),
                    logout_accounts: self.logout_accounts.take(),
                    // The same goes for the tree of the session and for omp's side questions (`/tree`, `/btw`): told to the window that asked for them (`Input::ReadTree`, `Input::ReadBtw`) and to none
                    // that comes later, and the telling again is of the same session. The answer of a side question that is being written goes on arriving into the topic that the window has,
                    // and a card that is open asks omp for the topics once more, for the ones it has may be older than omp's after a link that was down (`btw::Log::told_again`).
                    tree: self.tree.take(),
                    btw: self.btw.told_again(),
                    ..ChatLog::default()
                };
                if let Some((text, files)) = early {
                    self.put_early(text, files);
                }
            }
            Event::Forkable { can } => self.set_can_fork(can),
            Event::Rewindable { can } => self.set_can_rewind(can),
            Event::Steerable { can } => self.can_steer_subagents = can,
            Event::TakesInTurn { can } => self.takes_in_turn = can,
            Event::Declared { said } => {
                self.declared = Some(said);
                self.awaiting_declaration = false;
            }
            Event::ReadsHelpers { can } => self.reads_helpers = can,
            Event::Assigned { id, text } => {
                // What a command is for goes on the call itself, in whatever state the call is in (a call that comes already over, as one of a session that is told again does, says
                // it too): the row says it. A call that is not here, or that is of another kind, is what a child was sent to do, as it was.
                if !self.give_purpose(&id, &text) && (self.assigned.len() < MOST_ASSIGNED || self.assigned.contains_key(&id)) {
                    self.assigned.insert(id, text);
                }
            }
            Event::Ink { id, lines } => {
                if self.inks.len() < MOST_INKED_CALLS || self.inks.contains_key(&id) {
                    self.inks.insert(id, lines);
                }
            }
            Event::Made { id, path } => {
                if self.made.len() < MOST_MADE_CALLS || self.made.contains_key(&id) {
                    let files = self.made.entry(id).or_default();
                    if files.len() < MOST_MADE_FILES && !files.contains(&path) {
                        files.push(path);
                    }
                }
            }
            Event::Preparing { who, secs } => {
                // It comes before the agent has said who it is (the first `Hello`): its name is what the line of the start says till then.
                if self.who.is_empty() {
                    self.who = who.clone();
                }
                self.preparing = Some((who, secs));
            }
            Event::Fetching { mb, whole } => self.fetching = Some((mb, whole)),
            Event::Printing { line } => self.printing = line.filter(|line| !line.trim().is_empty()),
            Event::Quiet { key, quiet } => {
                self.quiet.retain(|(held, _)| *held != key);
                if let Some(quiet) = quiet {
                    self.quiet.push((key, quiet));
                    self.quiet.sort_by_key(|(held, _)| *held);
                }
            }
            // What the engine tells the moment `initialize` is answered: the agent that a launcher was fetching is up, and the line that counted
            // its seconds ends (`Engine::fetching_tick`; the `Hello` that ends the first install of an adapter came before them, not after).
            Event::Takes { image } => {
                self.no_images = !image;
                self.preparing = None;
                self.fetching = None;
            }
            Event::ModelFacts { models, append } => {
                if append {
                    self.model_facts.extend(models);
                } else {
                    self.model_facts = models;
                }
            }
            Event::Tree { turns, append, complete, error } => {
                let seq = self.tree.as_ref().map_or(0, |tree| tree.seq) + 1;
                let mut all = if append { self.tree.take().map(|tree| tree.turns).unwrap_or_default() } else { Vec::new() };
                all.extend(turns);
                self.tree = Some(Tree { seq, turns: all, complete, error });
            }
            Event::LoginProviders { providers, error } => {
                let seq = self.login_providers.as_ref().map_or(0, |told| told.seq) + 1;
                self.login_providers = Some(LoginProviders { seq, providers, error });
            }
            Event::LogoutAccounts { accounts, error } => {
                let seq = self.logout_accounts.as_ref().map_or(0, |told| told.seq) + 1;
                self.logout_accounts = Some(LogoutAccounts { seq, accounts, error });
            }
            Event::Wakeable { can } => self.can_wake = can,
            Event::Running { items } => self.hear_running(items),
            Event::OwnRunning { items } => self.hear_own_running(items),
            Event::Preview { rows } => self.preview_with(rows),
            Event::PreviewKept => self.keep_preview(),
            // The words that a helper was started with stand as a waiting row until its turn says them (`Event::Early`): not where a person's own words wait already, or a message has been said.
            Event::Early { text } => {
                if self.early_words.is_none() && !self.items.iter().any(|item| matches!(item, Item::User { .. })) {
                    self.put_early(text, Vec::new());
                }
            }
            Event::Asleep { on } => {
                self.asleep = on;
                // A wake begins: the window is told `Hello { ready: false }` next, and keeps every row it has.
                self.waking = !on;
            }
            Event::NextRun { on } => self.next_run = on,
            Event::Hello { who, cwd, ready, session } => {
                // The program began again: what it asks from now on is asked of it afresh, and an ask of a number that was asked before is another ask, though it says the same words.
                if !ready {
                    if self.ready || self.waking || self.over {
                        self.mounts.clear_toolbox();
                    }
                    self.awaiting_declaration = true;
                    self.ended_asks.extend(self.items.iter().filter_map(|item| if let Item::Ask(ask) = item { Some(ask.id) } else { None }));
                    // The questions that the old program did not wait for went with it. The new one numbers its own from 1, and a capsule of an old number that stayed would stand in front of
                    // the new ones, where a press opens the first: the program holds nothing under that number, and the question that it does hold could not be opened.
                    self.later.clear();
                }
                // What was said about how it goes with starting (that it waits for a session to be let go of) is not of
                // the conversation once the agent is up; what went wrong (`bad`) and what the window put itself stay. An agent that was
                // woken from sleep has no start to forget: every quiet note of the Thread is of the conversation, and stays.
                if ready && !self.ready && !self.waking {
                    let put_notes = &self.put_notes;
                    // The note of a mandate is of the session, which tells it with the rest: it is no quiet word of the start, and stays (`Event::Mandate`).
                    let mandate = self.mandate.as_deref();
                    let stays = |text: &String| put_notes.contains(text) || mandate == Some(text.as_str());
                    let before = self.items.len();
                    // Where the notes stand that go: a run of an earlier voice that was over them is that much shorter.
                    let gone: Vec<usize> = if self.voices.is_empty() {
                        Vec::new()
                    } else {
                        self.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Note { text, bad: false } if !stays(text))).map(|(at, _)| at).collect()
                    };
                    self.items.retain(|item| match item {
                        Item::Note { text, bad: false } => stays(text),
                        _ => true,
                    });
                    if self.items.len() != before {
                        self.touch(0);
                    }
                    for (end, _) in &mut self.voices {
                        *end -= gone.iter().filter(|at| **at < *end).count();
                    }
                    self.clip_voices();
                }
                // An agent that comes up under another name over what the one before said leaves that under the name of the one before. The
                // rows of a preview are no one's words yet: they are replaced by the session's own, which the agent that is up says.
                if !who.trim().is_empty()
                    && !self.who.trim().is_empty()
                    && self.who.trim() != who.trim()
                    && !self.items.is_empty()
                    && self.preview.is_none()
                {
                    self.close_voice();
                }
                self.who = who;
                self.cwd = cwd;
                self.ready = ready;
                self.preparing = None;
                self.fetching = None;
                self.printing = None;
                if ready {
                    self.loading_total = None;
                    self.waking = false;
                }
                self.carried_for(session.as_deref());
                self.spoken_session_named(session.as_deref());
                self.session = session;
                self.file_quiet();
                // The notes that stood before every message of the person come back before the first one that the replay tells.
                if ready {
                    self.put_carried_back();
                    // What omp said of its servers before it was up is put at the top again: the notes of a start went out with the first `Hello` (`mounts`).
                    self.show_mounts(false);
                }
            }
            Event::Settings { items } => {
                self.settings = items;
                // What the agent holds may not be what the line at the end of the Thread says was asked for (`setting_notes`).
                self.hold_run_note();
            }
            Event::Commands { items } => self.commands = items,
            Event::ModelsCut { offered, held } => self.models_cut = (offered > held).then_some((offered, held)),
            Event::User { text, queued: true, files } => {
                // It waits at the end, behind what the agent is still saying, and it is a message of its own whatever words it has: the same words said again while an earlier message of them was taken
                // into the turn (a steer, or the agent took it up) are two messages. A message that a steer gave back is told by its own event (`SteerGivenBack`), and the words and the files of the
                // rows never say that one message is another.
                let text = crate::chat_restart::displayed_user_text(&text).to_string();
                // A first message that the program holds back (no room under the limit, the access, another account) is told as one that waits: it is the row that stood for it since before
                // the agent was up, and it makes no second.
                if self.queues_early(&text, &files) {
                    return;
                }
                self.items.push(Item::User { text, queued: true, files });
            }
            Event::User { text, queued: false, files } => {
                self.dropped_queue.clear();
                self.drop_part = None;
                // A turn begins: a call that updated the to-do list and never said its end (a session that was replayed from a file that stops there) is not at work in it.
                self.hushed_running.clear();
                // A replay that comes to a message of the person has the notes that stood before it first.
                self.put_carried_back();
                let text = crate::chat_restart::displayed_user_text(&text).to_string();
                // The row that the window put for what was said before the agent was up is the message that the agent tells, when it says the same
                // words; the first message that it tells ends that wait either way.
                let early = self.early_row();
                self.early_words = None;
                match crate::handoff::split_pointer(&text) {
                    // A message that went with the pointer of a quiet switch is two rows, the card of the pointer and the person's own words. The
                    // Thread has the card already where the switch made it, and a card that is there is not made twice (a session told again from
                    // its beginning has the rows above it put first: `Terminal::put_above_again`).
                    Some((pointer, words)) => {
                        let (pointer, words) = (pointer.to_string(), words.to_string());
                        self.put_seam_above(&pointer);
                        if !self.card_stands(&pointer) {
                            self.add(Item::User { text: pointer, queued: false, files: Vec::new() });
                        }
                        if !self.takes_early(early, &words, &files) {
                            self.add(Item::User { text: words, queued: false, files });
                        }
                    }
                    None => {
                        self.put_seam_above(&text);
                        if !self.takes_early(early, &text, &files) {
                            self.add(Item::User { text, queued: false, files });
                        }
                    }
                }
            }
            Event::Said { text, fresh } => {
                let told_fresh = fresh;
                // The first words after a call that is no row begin a message of their own whether or not the agent marks them as new, and the mark of the call is spent by those first words:
                // left unspent by words that came marked, it parted the next piece of the same message from them (one answer, two rows).
                let after_hush = std::mem::take(&mut self.after_hushed);
                let fresh = fresh || after_hush;
                match self.last_mut() {
                    Some(Item::Said(said)) if !fresh => said.push_str(&text),
                    // Codex tells the finding of `/review` and `/review-branch` twice: as the message that holds it and again as the last message of the turn, the same words as a
                    // message of their own (a real run). Words that the agent marks as new but that are the very words of the message just above them, with no row between, are
                    // that message told again, and the person would read the finding twice.
                    Some(Item::Said(said)) if told_fresh && !text.trim().is_empty() && said.as_str() == text => {}
                    _ => self.add(Item::Said(text)),
                }
            }
            // What omp says of the tools that its servers mounted, worded as a thought (a status of an extension), is the Thread's one quiet note and no thought (`mounts`).
            Event::Thought { text } if mounts::read(&text).is_some() => self.mounted_by(&text),
            // What an agent's program says to itself, worded as a thought in brackets, is kept and no row (`quiet`).
            Event::Thought { text } if self.is_quiet_thought(&text) => self.keep_quiet(&text),
            // omp's notice that it waits to ask the provider again is not a thought of the agent: the working line says it (`retry`).
            Event::Thought { text } => match crate::acp::omp_rpc::retry_notice(&text) {
                Some(notice) => self.retry = Some(notice),
                None => {
                    let apart = std::mem::take(&mut self.after_hushed);
                    match self.last_mut() {
                        Some(Item::Thought(thought)) if !apart => thought.push_str(&text),
                        _ => self.add(Item::Thought(text)),
                    }
                }
            },
            Event::ToolBegan { id, title, kind, parent, agent, args } => {
                match self.tool_mut(&id) {
                    Some(tool) => {
                        tool.title = title;
                        tool.kind = kind;
                        // What was known stays when it is told again without it.
                        tool.parent = parent.or(tool.parent.take());
                        tool.agent = agent.or(tool.agent.take());
                        tool.args = args.or(tool.args.take());
                    }
                    None => {
                        // A call that begins is a call of its own: what an earlier turn's call of the same number was stopped for is no more known by that number (`unknown_ends`).
                        self.unknown_ends.remove(&id);
                        self.add(Item::Tool(Tool { id, title, kind, state: ToolState::Running, details: Vec::new(), whole: Vec::new(), parent, agent, args, purpose: None }))
                    }
                }
            }
            Event::ToolEnded { id, title, ok, details, stopped } => {
                let stopped = stopped || (!ok && crate::acp::omp_rpc::is_aborted_details(&details));
                let state = match (ok, stopped) {
                    (true, _) => ToolState::Done,
                    (false, true) => ToolState::Stopped,
                    (false, false) => ToolState::Failed,
                };
                let mut words_of = None;
                // The end that was not told is told after all: how the call ended is known.
                self.unknown_ends.remove(&id);
                // What it printed is told again after its end, and its lines are filed again with it (`Event::Filed`).
                self.filed.remove(&id);
                match self.tool_ending_mut(&id) {
                    Some(tool) => {
                        if !title.trim().is_empty()
                            && (tool.title.trim().is_empty()
                                || !crate::acp::omp_rpc::is_bare_tool_title(&title, None)
                                || crate::acp::omp_rpc::is_bare_tool_title(&tool.title, None))
                        {
                            tool.title = title;
                        }
                        tool.state = state;
                        tool.details = details;
                        // What it printed comes after, and is not what an earlier ending of it said.
                        tool.whole.clear();
                        if is_words(&tool.kind) {
                            words_of = tool.parent.clone();
                        }
                    }
                    None => self.add(Item::Tool(Tool { id, title, kind: "other".to_string(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })),
                }
                // A helper holds a bounded amount of its own words: the oldest rows are emptied when it passes that.
                if let Some(card) = words_of {
                    self.bound_helper_words(&card);
                }
            }
            Event::Output { id, lines } => {
                // The rows that the card holds are what was told, and not what a file gave: the way to the lines of a file is made again where it is filed again.
                self.filed.remove(&id);
                if let Some(tool) = self.tool_mut(&id) {
                    if tool.state == ToolState::Failed && crate::acp::omp_rpc::is_aborted_details(&lines) {
                        tool.state = ToolState::Stopped;
                    }
                    tool.whole = lines;
                }
            }
            Event::Filed { id, name, lines } => {
                // The rows that a card can open to, from the file where the call's lines are all of them: where the file is not on this computer, cannot be read, or does not hold what
                // was told (it is cut, or has fewer lines or more), the part that `Output` told stays, and so do the lines that the card already has.
                let item = self.tool_at(&id);
                if let Some(tool) = self.tool_mut(&id)
                    && let Some(whole) = filed_output::whole_of_file(&name, lines)
                    && filed_output::keeps_the_lines(&tool.whole, &whole)
                {
                    let place = item.and_then(|item| filed_output::Place::of(item, &name, lines, &whole));
                    tool.whole = whole;
                    self.keep_place(id, place);
                }
            }
            Event::Usage { .. } => self.usage = self.readout.shown().cloned(),
            // Where the agent compacts by itself is kept with the reading (`readout`) and read against the usage (`compacts_at`): it is no row of the Thread.
            Event::AutoCompact { .. } => {}
            // What the context is made of is kept with the reading too (`readout`) and is no row of the Thread.
            Event::ContextParts { .. } => {}
            Event::Stats { served, refused } => {
                self.served = served;
                self.refused = refused;
            }
            Event::Cache { read, written, input, kept_secs } => self.cache = Some(CacheUsed { read, written, input, kept_secs }),
            Event::WorkWait { wait } => self.work_wait = wait,
            Event::Plan { steps } => {
                // A plan that is told again as it changes is the same plan: it is the one of the turn that goes on, which begins after the last
                // footer (`run_start`), and not after the last message of the person: one that the agent took into the turn is no new turn, and
                // a turn that it went on with by itself is not the one that the footer ended.
                let turn = self.run_start();
                match self.items[turn..].iter().rposition(|item| matches!(item, Item::Plan(_))) {
                    Some(at) => self.items[turn + at] = Item::Plan(steps),
                    None => self.add(Item::Plan(steps)),
                }
            }
            Event::Ask { id, what, title, details, offers, mut shape } => {
                if what == AskKind::Permission && shape.call.is_none() {
                    let turn = self.turn_start();
                    self.note_asks();
                    // The calls that the other questions of the turn stand for, read from the turn only when the call looked at is one that some
                    // question names: the call that a question is paired with is, as a rule, one that none names yet, and then a turn of thousands
                    // of calls is not read once for every question that is asked in it.
                    let claimed = std::cell::OnceCell::new();
                    let is_claimed = |tool_id: &str| {
                        self.scans.ask_calls.contains(tool_id)
                            && claimed
                                .get_or_init(|| {
                                    self.items[turn..]
                                        .iter()
                                        .filter_map(|item| match item {
                                            Item::Ask(other) if other.id != id => other.call(),
                                            _ => None,
                                        })
                                        .collect::<std::collections::HashSet<&str>>()
                                })
                                .contains(tool_id)
                    };
                    let ask_clean = clean_shell_for_pair(title.trim().trim_end_matches('?'));
                    let ask_cmd = details
                        .iter()
                        .find_map(|d| match d {
                            Detail::Output(line) => line.strip_prefix("$ "),
                            _ => None,
                        })
                        .map(clean_shell_for_pair)
                        .unwrap_or("");
                    if let Some(tool_id) = self.items[turn..].iter().rev().find_map(|item| match item {
                        Item::Tool(tool) if !tool.id.is_empty() && !is_claimed(tool.id.as_str()) => {
                            let tool_clean = clean_shell_for_pair(tool.title.trim());
                            let same_title = !title.is_empty() && tool.title == title;
                            let same_clean = (!ask_clean.is_empty()
                                && (tool_clean == ask_clean || tool.args.as_deref().map(clean_shell_for_pair) == Some(ask_clean)))
                                || (!ask_cmd.is_empty()
                                    && (tool_clean == ask_cmd || tool.args.as_deref().map(clean_shell_for_pair) == Some(ask_cmd)));
                            (same_title || same_clean).then(|| tool.id.clone())
                        }
                        _ => None,
                    }) {
                        shape.call = Some(tool_id);
                    }
                }
                // What a question that is told again says it is for can be new, in the item that it takes the place of, which `note_asks` does not see.
                if let Some(call) = shape.call.as_deref().filter(|call| !call.is_empty()) {
                    self.scans.ask_calls.insert(call.to_string());
                }
                // An ask of a number that the program before this run of it asked is a new ask whatever its words are: the number is this run's from here on.
                let of_an_earlier_run = self.ended_asks.remove(&id);
                match self.ask_mut(id) {
                    None => self.add(Item::Ask(Box::new(Ask { id, what, title, details, offers, shape, answer: None }))),
                    // Told again while it waits, it is the same ask: it has more or fewer behind it, or (a set of questions that the person
                    // pages through) it is at another question, with the words of that one.
                    Some(ask) if ask.answer.is_none() => {
                        if shape.call.is_none() {
                            shape.call = ask.shape.call.take();
                        }
                        *ask = Ask { id, what, title, details, offers, shape, answer: None };
                    }
                    // Told again after it was answered, it is the same ask and stays answered.
                    Some(ask) if !of_an_earlier_run && ask.is_told_again(what, &title, &details, &offers, &shape) => {}
                    // One that is not the same ask and has the number of an answered one is a NEW ask: the program that tells it was run again and counts from 1, and this window heard
                    // neither `Over` nor `Reset` (the link was cut), so it still holds what the old program asked. It is asked, and what was answered stays as it was.
                    Some(_) => self.add(Item::Ask(Box::new(Ask { id, what, title, details, offers, shape, answer: None }))),
                }
            }
            Event::Answered { id, label, ok } => {
                if let Some(ask) = self.ask_mut(id) {
                    ask.answer = Some(Answer { label, ok });
                }
            }
            Event::Started => {
                // What waited its turn is no longer waiting. What waits is the last of the items (`tail` is where it begins), so the first of it
                // is looked for there and not from the top of a Thread of thousands of turns, at every turn.
                let at = self.tail();
                // A message that is begun while a turn goes on was taken INTO that turn (a steer: the agent is given it and the turn is not stopped), and its row says so
                // (`was_steered`); one that is begun when no turn is at work is the next turn, which is the queue's ordinary way.
                let into_turn = self.working.as_ref().is_some_and(|working| !working.between_turns);
                let mut steered = None;
                if let Some(Item::User { queued, text, .. }) = self.items.get_mut(at)
                    && *queued
                {
                    *queued = false;
                    steered = into_turn.then(|| text.clone());
                    self.touch(at);
                }
                if let Some(text) = steered {
                    self.steered.retain(|(row, _)| *row != at);
                    self.steered.push((at, text));
                    let over = self.steered.len().saturating_sub(MOST_STEERED);
                    self.steered.drain(..over);
                }
                // A turn that begins has taken what was said before the agent was up, whether or not it told it as a message (a command of its own).
                self.early_words = None;
                // A turn that begins waits for nothing.
                self.work_wait = None;
                self.working = Some(Working { doing: None, began: Instant::now(), between_turns: false });
            }
            Event::Working { doing, secs } => {
                let began = Instant::now().checked_sub(Duration::from_secs(secs)).unwrap_or_else(Instant::now);
                match &mut self.working {
                    Some(working) => {
                        working.doing = doing;
                        // What it was told of is the better clock, as far as it is ahead of the one that counts. Every word puts the start of the turn
                        // no earlier than it was (it was said at some time and is heard after it), so the earliest of them is the nearest: one that
                        // waited in a stalled link says the turn was younger than it is, and the seconds of the pill and of the live line went back.
                        working.began = working.began.min(began);
                    }
                    None => self.working = Some(Working { doing, began, between_turns: true }),
                }
            }
            Event::Done { how, words, secs } => {
                self.working = None;
                self.hushed_running.clear();
                // The bridge takes the questions that it did not wait for back when the turn ends: the capsule goes with it.
                self.later.clear();
                self.early_words = None;
                let (from, apart) = (self.after_footer(), self.jobs_apart());
                // What went on through the turn before is settled with this one, whatever it was: the turn after the one that began a helper is the bound of the wait for its word.
                let before = std::mem::take(&mut self.going_on);
                // A turn that ended well leaves the call that began a helper at work where the helper's word is still to come (`goes_on`); a turn that failed leaves nothing. One that was stopped leaves nothing
                // either, but for an agent whose Stop does not end its helpers (`stop_leaves_helpers`): the call whose helper the roster still says runs apart goes on with it.
                let going = match how {
                    How::Fine => self.goes_on(from),
                    How::Stopped if self.stop_leaves_helpers() => self.goes_on_by_roster(from),
                    How::Stopped | How::Failed => Vec::new(),
                };
                if how != How::Fine {
                    self.give_up_asks();
                    // A turn that was cut ends what it had at work, but for the rows of the jobs that run apart and the calls that go on (`going`) with the steps under them.
                    let keep: Vec<String> = apart.iter().cloned().chain(going.iter().cloned()).chain(self.steps_under(from, &going)).collect();
                    // A turn that a person stopped says how its calls ended: they were stopped. One that failed does not.
                    self.settle_tools(from, &keep, how == How::Failed);
                } else {
                    self.settle_plain_calls(from);
                }
                // A child of the turn that nobody said the end of is not at work when the turn is over, whichever way it ended: the agent that says a
                // roster says its end when it has one, and the call that began a child is all that another agent says (b631).
                self.stop_subagents(false);
                self.settle_children(from, &apart, &going);
                self.settle_carried(&before, &apart);
                self.going_on = going;
                self.add(Item::Footer { how, words, secs });
                // The notes that stood after this turn come back after its footer: a replay of the last turn has no message after it to come before.
                self.put_carried_back();
            }
            // The words of omp's device, told as a note, are no row (`mounts`).
            Event::Note { text, bad: false } if mounts::read(&text).is_some() => self.mounted_by(&text),
            // A note that is machine speech (the form of the line decides, `quiet`) is kept and no row; what the agent flagged as an error is never read.
            Event::Note { text, bad: false } if self.is_quiet_note(&text) => self.keep_quiet(&text),
            // The same notice, as `translate_event_to_chat` words it (a note with no brackets), reads the same.
            Event::Note { text, bad } => match crate::acp::omp_rpc::retry_words(&text).filter(|_| !bad) {
                Some(notice) => self.retry = Some(notice),
                None => {
                    // The agent refused a change that the quiet note at the end says was set: the red note stands in its place.
                    if bad {
                        self.take_back_refused(&text);
                        self.supersede_refusals(&text);
                        // A steer that came back: the card of the queue says it over the first line that waits, in these words (`steer_back_for`).
                        if text.starts_with(STEER_BACK)
                            && let Some(Item::User { text: back, queued: true, .. }) = self.items.get(self.tail())
                        {
                            self.steer_back = Some((back.clone(), text.clone()));
                        }
                    }
                    // The second report of a compaction that a note told already is no row of its own (`compaction_words`).
                    if bad || !self.joins_a_compaction(&text) {
                        self.add(Item::Note { text, bad })
                    }
                }
            },
            Event::Mandate { text } => {
                // Told once: a session that tells it again without beginning again (`Reset`) leaves the one note that says it.
                let said = self.mandate.as_deref() == Some(text.as_str()) && self.items.iter().any(|item| matches!(item, Item::Note { text: told, bad: false } if *told == text));
                if !said {
                    self.mandate = Some(text.clone());
                    self.add(Item::Note { text, bad: false });
                }
            }
            Event::Checkpoint { turn, scope, root, files } => self.add_under_footer(Item::Checkpoint { turn, scope, root, files }),
            Event::Report { pane, name, state, said } => self.add(Item::Report { pane, name, state, said, task_key: None }),
            Event::Over => {
                // The program's end cuts the turn that was at work, if one was (work told between turns is no turn of the Thread's), and the turn ends as a stop ends it: with its footer,
                // so that whatever asks where a turn ends has an answer in a Thread that nothing more can be said to (`run_of`; b5041).
                let cut = self.working.as_ref().filter(|working| !working.between_turns).map(|working| working.for_how_long().as_secs());
                self.over = true;
                self.working = None;
                self.hushed_running.clear();
                self.login = false;
                self.agent_signing = None;
                self.waking = false;
                // No turn will begin in a Thread that has ended, so what waited for room waits for nothing: the note of the wait is not drawn over it.
                self.work_wait = None;
                // A question that waits when the program ends has nobody left to hear the answer: it stays as a stopped turn leaves it, and no
                // card, banner or Stop is made for it.
                self.give_up_asks();
                // Nothing more is told of what was at work, not even of a command that the agent kept after a good end of its turn.
                self.settle_tools(0, &[], true);
                self.stop_subagents(true);
                self.going_on.clear();
                if let Some(secs) = cut {
                    self.add(Item::Footer { how: How::Stopped, words: String::new(), secs });
                }
            }
            Event::Login { on } => self.login = on,
            Event::SignInByAgent { on, escape } => self.agent_signing = on.then_some(escape),
            Event::Resumed { loaded, told } => {
                self.resumed = Some((loaded, told));
                // What was said into a call is named again among the rows that the session has told, if it has told any (`spoken_rows.rs`).
                // What was told until now is the session's own history; what waits for its turn at the end is not told, it was typed here.
                if loaded {
                    self.history = self.tail();
                    self.spoken_told_again(true);
                    // What an agent replays of a session says its subagents as they were when they began: none of them runs in this program.
                    self.stop_subagents(true);
                    // The same is true of every call that the replay told as begun and never as ended, a child's or the agent's own: the turn that was cut
                    // inside it (an Escape on the agent's own screen, a program that was killed) has no footer, because the replay has none, and nothing
                    // would say that it ended. Left at work it is a wheel that turns for good in a Thread that stands idle, and the step that the tab list
                    // says the agent is at. A word that comes later (`ToolEnded`) is still taken, and the calls of a turn that is lived here are after this.
                    self.settle_tools(0, &[], true);
                    self.going_on.clear();
                    // A list of to-dos that the replay told is of the last turn it replayed: the agent does not say in which it told it, and the
                    // replay has no footers to say where one turn ends and the next begins (`run_of`).
                    if !self.todos.is_empty() {
                        self.todos_from = self.tail().checked_sub(1).and_then(|last| self.run_of(last)).map_or_else(|| self.run_start(), |run| run.start);
                    }
                } else {
                    self.spoken_told_again(false);
                }
            }
            Event::Todos { phases } => {
                // The list is the one that the agent keeps, but it is told in a turn, and it is shown with that turn: in the one that goes on, or,
                // when none does, in the one that ended last (a word that comes after the footer, or a list that the agent says on attach).
                self.todos_from = if self.working.is_some() {
                    self.run_start()
                } else {
                    self.tail().checked_sub(1).and_then(|last| self.run_of(last)).map_or_else(|| self.run_start(), |run| run.start)
                };
                self.todos = phases;
            }
            Event::Subagents { mut items } => {
                // A subagent that was stopped because nobody said its end, and that the agent tells again exactly as it told it, is not alive for that: it
                // stays stopped. One that says more (a step, its end) is taken for what it says.
                for sub in &mut items {
                    if let Some(at) = self.stopped_subagents.iter().position(|was| was.id == sub.id) {
                        if self.stopped_subagents[at] == *sub {
                            sub.status = crate::acp::plan::AgentStatus::Aborted;
                        } else {
                            self.stopped_subagents.remove(at);
                        }
                    }
                }
                // A helper that its agent sets to work again after its end (Codex: `running` after `idle`, its parent sent it more to do) is at work in its
                // card, which the end had closed: a told card is never begun again (`Event::ToolBegan` leaves its state alone), so the roster is what opens it.
                // The card of a helper that no call began is the id of the helper's own session (the cards of the calls that began one are `call:id`, below).
                let reopened: Vec<String> = items
                    .iter()
                    .filter(|sub| matches!(sub.status, crate::acp::plan::AgentStatus::Pending | crate::acp::plan::AgentStatus::Running))
                    .filter(|sub| self.subagents.iter().any(|was| was.id == sub.id && was.status.is_over()))
                    .map(|sub| sub.id.clone())
                    .collect();
                for id in reopened {
                    if let Some(tool) = self.tool_mut(&id)
                        && tool.starts_child()
                    {
                        tool.state = ToolState::Running;
                    }
                }
                for sub in &items {
                    if let Some(parent_id) = sub.parent_call.as_deref() {
                        let child_id = format!("{parent_id}:{}", sub.id);
                        if let Some(tool) = self.tool_mut(&child_id) {
                            tool.state = match sub.status {
                                crate::acp::plan::AgentStatus::Pending | crate::acp::plan::AgentStatus::Running => ToolState::Running,
                                crate::acp::plan::AgentStatus::Completed => ToolState::Done,
                                crate::acp::plan::AgentStatus::Failed => ToolState::Failed,
                                crate::acp::plan::AgentStatus::Aborted => ToolState::Stopped,
                            };
                            if let Some(args) = crate::acp::subagent_args_of(sub) {
                                tool.args = Some(args);
                            }
                        }
                    }
                }
                // A call that went on because its helper ran apart goes with the helper: once the roster says that all of its helpers are over, the call is not at work either.
                self.settle_calls_of_jobs(&items);
                self.subagents = items;
            }
            Event::Beat => {}
            Event::Unqueued { at } => {
                if let Some(own) = self.optimistic_unqueues.iter().position(|&place| place == at) {
                    // The word of the window's own take-back: the row went with it, and what the program said nothing of before it (it refused) it never will.
                    self.optimistic_unqueues.drain(..=own);
                } else {
                    let row = self.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: true, .. })).map(|(row, _)| row).nth(at);
                    if let Some(row) = row {
                        self.touch(row);
                        self.items.remove(row);
                    }
                    // What the window told the program meanwhile is counted from where the places stand with this one gone.
                    for place in self.optimistic_unqueues.iter_mut().filter(|place| **place > at) {
                        *place -= 1;
                    }
                    for (from, to) in &mut self.optimistic_swaps {
                        *from -= usize::from(*from > at);
                        *to -= usize::from(*to > at);
                    }
                }
            }
            Event::Truncated { keep } => {
                let keep = keep.min(self.items.len());
                self.touch(keep);
                self.items.truncate(keep);
                self.clip_voices();
                self.history = self.history.min(keep);
                self.told_at.retain(|&row, _| row < keep);
                // A list of to-dos that was told in a turn that the cut took away goes with it; one told in a turn that is left stays with it.
                if self.todos_from >= keep {
                    self.todos.clear();
                    self.todos_from = 0;
                }
            }
            Event::QueueMoved { from, to } => {
                if let Some(own) = self.optimistic_swaps.iter().position(|&swap| swap == (from, to)) {
                    // The word of the window's own swap, as with a take-back (`Unqueued`).
                    self.optimistic_swaps.drain(..=own);
                } else {
                    let queued_rows: Vec<usize> = self
                        .items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| matches!(item, Item::User { queued: true, .. }))
                        .map(|(row, _)| row)
                        .collect();
                    if let (Some(&r1), Some(&r2)) = (queued_rows.get(from), queued_rows.get(to))
                        && r1 != r2
                    {
                        self.touch(r1.min(r2));
                        self.items.swap(r1, r2);
                    }
                }
            }
            Event::Goal { goal } => {
                // The work that was told between turns was the goal's: with the goal over (done, paused, none) there is nothing at work, and
                // the Thread would show Stop for good, with no turn to stop. What a turn began is the turn's, and its end takes it away.
                if goal.as_ref().is_none_or(|goal| !goal.goes_on()) && self.working.as_ref().is_some_and(|working| working.between_turns) {
                    self.working = None;
                }
                self.goal = goal;
            }
            Event::WorkOver => {
                // Only the work that was told between turns: a turn that began meanwhile has its own (`Started`), and its end takes it away.
                if self.working.as_ref().is_some_and(|working| working.between_turns) {
                    self.working = None;
                }
            }
            Event::EditorText { text } => self.editor_prefill = Some((self.told, text)),
            Event::Suggestion { text } => self.suggestion = text.map(|text| (self.told, text)),
            Event::Failure { failure } => self.record_failure(failure),
            Event::Recommended { values } => self.recommended = values,
            Event::Efforts { table } => self.efforts = table,
            // The side questions of omp are the panel's, and no row of the Thread (`btw::Log`).
            Event::BtwTurn { topic, turn, question, answer, status, why, at } => self.btw.turn(&topic, btw::Turn { n: turn, question, answer, status, why }, at),
            Event::BtwDelta { topic, text } => self.btw.delta(&topic, &text),
            Event::BtwHistory { order, why, lasting } => self.btw.listed(order, why, lasting),
            Event::BtwRefused { topic, why, lasting } => self.btw.refuse_with(topic, why, lasting),
            Event::Later { id, count, title } => match self.later.iter_mut().find(|(known, ..)| *known == id) {
                Some(held) => *held = (id, count, title),
                None => self.later.push((id, count, title)),
            },
            Event::LaterGone { id } => self.later.retain(|(known, ..)| *known != id),
            Event::Loading { total } => self.loading_total = (total > 0).then_some(total),
            Event::Titled { title } => self.title = title,
            Event::OpenUrl { url } => self.open_url = Some((self.told, url)),
            Event::QueueFacts { lines, total } => self.told_queue_facts(lines, total),
            Event::QueueReplaced { at, count, with } => self.replaced_in_queue(at, count, with),
            Event::QueueRefused { split, why, id } => self.told_queue_refusal(split, why, id),
            Event::QueueDropped { texts, files, part } => {
                let mut files = files.into_iter();
                let mut messages: Vec<_> = texts.into_iter().map(|text| Message { text, files: files.next().unwrap_or_default() }).collect();
                let mut previous = self.drop_part.take();
                // Only adjacent fragments of the same original can touch. Keep individual messages separate
                // even if a fragment was lost in transit or a server never says anything about fragments.
                if let Some((at, total)) = part
                    && total <= crate::ttyio::MOST_SAID
                    && let [piece] = messages.as_mut_slice()
                    && at.checked_add(piece.text.len()).is_some_and(|end| end <= total)
                    && (at == 0 || piece.files.is_empty() && previous.as_ref().is_some_and(|(len, first)| *len == total && first.text.len() == at))
                {
                    if at != 0 && let Some((_, mut first)) = previous.take() {
                        first.text.push_str(&piece.text);
                        *piece = first;
                    }
                    if piece.text.len() < total {
                        self.drop_part = messages.pop().map(|first| (total, first));
                    }
                }
                if let Some((_, earlier)) = previous {
                    messages.insert(0, earlier);
                }
                for message in &mut messages {
                    message.text = crate::chat_restart::displayed_user_text(&message.text).to_string();
                }
                messages.retain(|message| !message.text.is_empty() || !message.files.is_empty());
                if !messages.is_empty() {
                    self.told += 1;
                    self.dropped_queue.push((self.told, messages));
                }
            }
            Event::SteerGivenBack { text, files } => self.steer_given_back(text, files),
        }
    }

    /// Rolls the conversation transcript back so only the first `keep` items remain.
    pub fn truncate_to(&mut self, keep: usize) {
        self.apply(Event::Truncated { keep });
    }

    /// Which of the messages that wait the row at `row` is, the oldest being 0: what `Input::Unqueue` is told it by.
    pub fn queue_place(&self, row: usize) -> usize {
        self.items.iter().take(row).filter(|item| matches!(item, Item::User { queued: true, .. })).count()
    }

    /// The turn that can be tried again: the last one, when it did not end well (it failed, or was stopped), and the
    /// agent has nothing to do, nothing is asked of the user and nothing waits. Only the last: a message sent after it is
    /// what the conversation is about now, and the one before is not said again out of its place.
    pub fn retry(&self) -> Option<Retry> {
        if !self.ready || self.over || self.working.is_some() || self.asked().is_some() {
            return None;
        }
        if self.items.queued_users() > 0 {
            return None;
        }
        let turn = self.turn_start();
        let Item::User { text, files, .. } = self.items[..turn].last()? else {
            return None;
        };
        let row = turn + self.items[turn..].iter().rposition(|item| matches!(item, Item::Footer { .. }))?;
        match &self.items[row] {
            Item::Footer { how: How::Failed | How::Stopped, .. } => Some(Retry { row, text: text.clone(), files: files.clone() }),
            _ => None,
        }
    }

    /// What the person said that began the turn that is last, and the files that went along with it: the message that `Stop and send again` says once more. None where the turn began
    /// with no message of the person's (the agent began it by itself).
    pub fn turn_message(&self) -> Option<(String, Vec<String>)> {
        let turn = self.turn_start();
        match self.items[..turn].last()? {
            Item::User { text, files, .. } => Some((text.clone(), files.clone())),
            _ => None,
        }
    }

    /// The agent's record of a failure (`Event::Failure`) is ONE row for its id: a record of an id that has a row takes the row's place, where it stands, when its revision is higher,
    /// and is let go of when it is the same or lower; a record of an id that has none is a new row at the end. The row stays when the incident is over: the agent says no end of it.
    fn record_failure(&mut self, failure: Failure) {
        let Some(at) = self.items.iter().position(|item| matches!(item, Item::Failure(old) if old.id == failure.id)) else {
            self.add(Item::Failure(failure));
            return;
        };
        if matches!(&self.items[at], Item::Failure(old) if failure.revision > old.revision) {
            self.touch(at);
            self.items[at] = Item::Failure(failure);
        }
    }

    /// Whether the row `at`, which is a record of the agent's, owns the buttons of its ways out: it is the newest of them, and the person has said nothing since (an older
    /// record keeps its words and has no button, as an older error line has none). Not while the agent works or asks something, or a message waits: a way out that began
    /// a second turn in the middle of one would lose it.
    pub fn failure_owns_buttons(&self, at: usize) -> bool {
        if !self.ready || self.over || self.working.is_some() || self.asked().is_some() {
            return false;
        }
        if !matches!(self.items.get(at), Some(Item::Failure(_))) {
            return false;
        }
        !self.items[at + 1..].iter().any(|item| matches!(item, Item::Failure(_) | Item::User { .. }))
    }

    /// Whether the agent is in plan mode: its `mode` (Claude Code, Cursor Agent, OpenCode, omp) or Codex's `collaboration_mode` is `plan`. What an agent predicts that the
    /// person writes next is not shown in plan mode: the next word there is the plan's.
    pub fn in_plan_mode(&self) -> bool {
        self.settings.iter().any(|setting| matches!(setting.id.as_str(), "mode" | "collaboration_mode") && setting.current.eq_ignore_ascii_case("plan"))
    }

    /// Whether the turn that was over last did not end well and the person has said nothing since: its footer says it failed, or the agent put a record of an error in the Thread
    /// after the last message (it may say the turn itself ended well: it is the agent's own record that something went wrong).
    pub fn failed_last(&self) -> bool {
        let since = self.items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
        self.items[since..].iter().any(|item| matches!(item, Item::Footer { how: How::Failed, .. } | Item::Failure(Failure { error: true, .. })))
    }

    /// What the `retry` of the record at `at` says again: the words and files of the last message of the person before it. The agent ended that turn as it says it does
    /// (its prompt came back as done), so `retry` has no failed footer to read it from.
    pub fn failure_retry(&self, at: usize) -> Option<(String, Vec<String>)> {
        if !self.failure_owns_buttons(at) {
            return None;
        }
        self.items[..at].iter().rev().find_map(|item| match item {
            Item::User { text, files, queued: false } => Some((text.clone(), files.clone())),
            _ => None,
        })
    }

    /// Where what is new goes: at the end, but before what waits its turn, which stays the last until it is taken
    /// up.
    fn tail(&self) -> usize {
        rows_end(&self.items).0
    }

    /// The item whose words are being said now: the last of the items that do not wait for their turn (`tail`) when it is the agent's words and a turn is at work. A message that
    /// waits stands after it and is no end of what is being said: the words were taken for a finished answer while it did (nothing of the mending of an answer that is being written
    /// reached them, and they were not paced), which is the case of the person who writes the next message while the agent answers.
    pub fn writing_item(&self) -> Option<usize> {
        // Asked of the rows as one answer (`rows_end`): the view of a Thread that lies in its file asks this when it is made, and it is not read back for it.
        let (tail, said) = self.items.memo(filed_rows::TAIL, rows_end);
        let at = tail.checked_sub(1)?;
        (said && self.working.is_some() && !self.over).then_some(at)
    }

    fn add(&mut self, item: Item) {
        let at = self.tail();
        self.touch(at);
        self.items.insert(at, item);
    }

    /// Whether the first rows are a preview of the session (`Event::Preview`), which the agent's own replay takes the place of.
    pub fn previewing(&self) -> bool {
        self.preview.is_some()
    }

    /// How many of the first rows are the preview's: none when there is no preview.
    pub fn preview_rows(&self) -> usize {
        self.preview.as_ref().map_or(0, |preview| preview.rows)
    }

    /// Whether this ends the preview before the agent has told the session: the agent is up (its replay takes the rows' place), it failed or
    /// is over, it asks to be signed in, or it says the session holds fewer things than the preview shows (the file that was read is not it).
    fn ends_the_preview(&self, event: &Event) -> bool {
        match event {
            Event::Hello { ready: true, .. } | Event::Over | Event::Login { on: true } | Event::Note { bad: true, .. } => true,
            Event::Loading { total } => *total < self.preview_rows() as u64,
            _ => false,
        }
    }

    /// The rows that a preview says, as the first rows of a Thread that has nothing yet and whose agent is not up. A Thread that has rows (the
    /// agent was quicker than the file), is up or asleep, or carries the seam of a switch of agent is left as it is: a preview comes first, or not
    /// at all. An empty list takes a preview away.
    fn preview_with(&mut self, rows: Vec<PreviewRow>) {
        if rows.is_empty() {
            self.end_preview();
            return;
        }
        let nothing_yet = self.items.is_empty() && self.voices.is_empty() && self.seam.is_none() && self.history == 0;
        if self.preview.is_some() || self.ready || self.over || self.waking || self.asleep || !nothing_yet {
            return;
        }
        let told_at = rows.iter().enumerate().filter_map(|(ix, row)| row.at.map(|at| (ix, at))).collect();
        let context = context_dir();
        self.items = rows.into_iter().map(|row| if row.user { preview_user(row.text, &context) } else { Item::Said(row.text) }).collect();
        self.told_at = told_at;
        // What was said before is the session's own history, and a turn that stands open at its end is not the one that goes on.
        self.history = self.items.len();
        self.touch(0);
        // The notes that wait to come back (`carried_notes`) go with the replay, which is put together behind the preview: they are put where its messages are told.
        let behind = ChatLog { carried: std::mem::take(&mut self.carried), ..ChatLog::default() };
        self.preview = Some(Preview { rows: self.items.len(), behind: Box::new(behind), old: false });
    }

    /// The rows of the preview that stands are the words that this session's Thread said before its pane went to the agent's own screen, and not what the agent's record says
    /// (`Preview::old`): the window calls it right after it told them as a preview, where the record had no rows to give, and only when its own words are what stands.
    pub fn mark_preview_old(&mut self) {
        if let Some(preview) = self.preview.as_mut() {
            preview.old = true;
        }
    }

    /// Whether the rows of the preview are old words (`mark_preview_old`): the Thread's own, from before its pane went to the agent's screen.
    pub fn preview_is_old(&self) -> bool {
        self.preview.as_ref().is_some_and(|preview| preview.old)
    }

    /// The agent could not tell the session (`Event::PreviewKept`): where it told nothing the rows of the preview stay as the session's own rows, and
    /// are no preview any more, so that the `Hello` that follows takes nothing away and a Thread that went back to a long session is not left empty.
    /// Where it did tell something that is the session, and takes their place as it always does.
    ///
    /// The notes that wait (`carried`) cannot be put among the rows that stay: they were told by no program, so no message of theirs is a place a note comes back at
    /// (`put_carried_back`), and `put` adds at the end, where a note put among them would also move the numbers that the rows are kept by (`told_at`, `history`). So the
    /// notes that are due by the count of the messages that the rows hold (`told_messages` counts them) come after the rows, at the `Hello`, and the rest wait for the
    /// message of the person that each stood before, as in any replay; nothing is lost, and a note that stood among these rows stands after them (b998, pinned by
    /// `kept_notes_tests`).
    fn keep_preview(&mut self) {
        if self.preview.as_ref().is_some_and(|preview| !preview.behind.items.is_empty()) {
            self.end_preview();
        } else if let Some(Preview { behind, .. }) = self.preview.take() {
            // Nothing was told of the session: the notes that waited for its messages wait on, for the `Hello` that comes (`carried_notes`). The rows stay, so no replacement is coming for a window to find a place in.
            self.carried = behind.carried;
            self.gone = Default::default();
        }
    }

    /// The preview is over: the session as the agent told it takes the place of the preview's rows, whole and at once, and what stood after
    /// them (a note that the window put) stays after. Where the agent told nothing of it (it can only go on from the session) the rows are
    /// gone. `swapped` says where each of the rows that went stands among the new ones, found by what it says from the end, so that a person who
    /// had scrolled up is shown the same place after it, and `swaps` is counted for the window to build its list again.
    fn end_preview(&mut self) {
        let Some(Preview { rows, behind, .. }) = self.preview.take() else { return };
        let behind = *behind;
        let shown_rows = rows.min(self.items.len());
        let after = self.items.split_off(shown_rows);
        let shown = std::mem::take(&mut self.items);
        self.swapped = align_rows(&shown, &behind.items);
        // The rows that a reset took away before this are found among the new ones too: a window that drew them and has not looked since has no other place to put a reader at.
        self.swapped_older = align_rows(&std::mem::take(&mut self.gone), &behind.items);
        // What stood after the rows (the window's own notes) stands after the new ones, each where it was.
        let told = behind.items.len();
        self.swapped.extend((0..after.len()).map(|at| Some(told + at)));
        self.items = behind.items;
        self.items.extend(after);
        // The notes that the replay put back where they stood are the window's own (`put_notes`, which the `Hello` that follows keeps), and the ones whose place it
        // did not reach wait on.
        let own: Vec<String> = behind.put_notes.into_iter().filter(|text| !self.put_notes.contains(text)).collect();
        self.put_notes.extend(own);
        self.carried = behind.carried;
        self.hushed.extend(behind.hushed);
        // What omp said of its servers while the replay was told is said once for the Thread, with what the window knew: the place of its note is the replay's.
        let mut mounts = behind.mounts;
        mounts.merge(std::mem::take(&mut self.mounts));
        self.mounts = mounts;
        self.take_in_quiet(behind.machine);
        // The times that the file gave the rows go to the rows of the replay that say the same; a row that no row of the replay says again has
        // none to give.
        let given = std::mem::take(&mut self.told_at);
        self.told_at = given.into_iter().filter_map(|(row, at)| Some((self.swapped.get(row).copied().flatten()?, at))).collect();
        self.history = 0;
        self.swaps += 1;
        self.touch(0);
        self.show_mounts(true);
    }

    /// When the session's own file says the item `ix` was said, if it does (`told_at`): a time that no clock holds (a file that was written
    /// by hand or damaged) is none, for the sum of it and 1970 panics on Windows.
    pub fn told_time(&self, ix: usize) -> Option<std::time::SystemTime> {
        self.told_at.get(&ix).and_then(|millis| crate::asked::time_of_millis(*millis))
    }

    /// Where the row `at` of the rows that the last replacement took away stands now: the row of the new list that says the same, or, where
    /// none does, the next one after it that has its place (the nearest before it when none after has). Of the last replacement alone: a window asks `after_swap_since`.
    #[cfg(test)]
    pub fn after_swap(&self, at: usize) -> Option<usize> {
        place_after(&self.swapped, at)
    }

    /// Where each row that a window drew when it last looked stands now, `seen` being what `swaps` was then. The map of the last replacement is the one for a window that is behind by that one alone
    /// (and for one that is not behind: what it asks is what it always was). A window that is behind by two, a reset that took the preview away and the session that took the place of the one that came
    /// after it, drew the rows that went with the reset. For any other number there is no map, and the reader is shown the end.
    pub fn swapped_since(&self, seen: u64) -> &[Option<usize>] {
        match self.swaps.saturating_sub(seen) {
            0 | 1 => self.swapped.as_slice(),
            2 => self.swapped_older.as_slice(),
            _ => &[],
        }
    }

    /// `after_swap` for a window that last looked when `swaps` was `seen`: the place of the row `at` of the rows that it drew.
    pub fn after_swap_since(&self, seen: u64, at: usize) -> Option<usize> {
        place_after(self.swapped_since(seen), at)
    }

    /// A row that the window makes itself (what an undo did), which the program that tells the conversation knows nothing of: it goes
    /// where what is new goes, and is gone when the conversation is told again from its beginning.
    pub fn put(&mut self, item: Item) {
        self.told += 1;
        if let Item::Note { text, bad: false } = &item {
            self.put_notes.push(text.clone());
            // The note of a switch of agent is what this session was begun by: the log knows it for as long as it is the same Thread.
            if crate::handoff::is_seam(text) {
                self.seam = Some(text.clone());
            }
        }
        self.add(item);
    }

    /// `put`, for the first message that a person said before the agent was up: it stands in the conversation at once, with the quiet mark that
    /// says it waits (`early_mark`), and what the agent tells of it when it has it (`Event::User`) is this row and makes no second.
    pub fn put_early(&mut self, text: String, files: Vec<String>) {
        self.early_words = Some(text.clone());
        self.put(Item::User { text, queued: false, files });
    }

    /// Where the row of the message that was said before the agent was up stands: the last message of the person's side, when it says those words.
    /// None where no message waits that way, or its row is gone.
    pub fn early_row(&self) -> Option<usize> {
        let words = self.early_words.as_deref()?;
        let at = self.items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. }))?;
        matches!(&self.items[at], Item::User { text, .. } if text == words).then_some(at)
    }

    /// What the row at `at` tells of itself besides its words: that it waits for the agent, or that the agent never came up to be told it.
    pub fn early_mark(&self, at: usize) -> Option<Early> {
        (self.early_row()? == at).then_some(if self.over { Early::NotSent } else { Early::Waits })
    }

    /// Whether the message that the agent tells is the one whose row the window put before it was up (`early`, from `early_row`): the row stays,
    /// with the files that the agent took of those that went along, and no second row is made.
    fn takes_early(&mut self, early: Option<usize>, words: &str, files: &[String]) -> bool {
        let Some(at) = early else { return false };
        let Some(Item::User { text, files: held, .. }) = self.items.get_mut(at) else { return false };
        if text.trim() != words.trim() {
            return false;
        }
        if held.as_slice() != files {
            *held = files.to_vec();
        }
        self.touch(at);
        true
    }

    /// Whether the message that the program tells as one that waits is the one whose row the window put before the agent was up (`early_row`): a first message that is held back (no
    /// room under the limit, the access waits for the person, another account) is told as waiting, and it is that row and no second. The row goes to the front of what waits, where the
    /// program puts a message that it holds back, with the files that the program took, and the wait for the agent is over, as it is for a message that the agent tells as begun
    /// (`takes_early`). A message that says other words, or that comes when no row waits so, is a message of its own.
    fn queues_early(&mut self, words: &str, files: &[String]) -> bool {
        let Some(at) = self.early_row() else { return false };
        if !matches!(self.items.get(at), Some(Item::User { text, .. }) if text.trim() == words.trim()) {
            return false;
        }
        // The row is made again as a message that waits, and keeps what it was said by.
        let spoken = self.is_spoken_row(at);
        self.early_words = None;
        self.touch(at);
        self.items.remove(at);
        let first_queued = self.items.iter().position(|item| matches!(item, Item::User { queued: true, .. })).unwrap_or(self.items.len());
        self.items.insert(first_queued, Item::User { text: words.to_string(), queued: true, files: files.to_vec() });
        if spoken {
            self.mark_spoken_row(first_queued);
        }
        self.clip_voices();
        true
    }

    /// Whether the card of `pointer` stands already: it is the last message of the person's side in the Thread, whatever stands after it. A quiet
    /// switch puts the card when it is made, and what an agent says once it is up (a note of the engine: it takes no tools at an address, a tool server
    /// was left out) comes AFTER it and before the person's first words, so the card is looked for among the messages and not as the last row of the
    /// log (the last row was the test until `fix202_carry_shown_twice`, and a hop with a note in it had its card twice, and the second card went on into
    /// the next hop with the rows that are kept). The pointer of a hop names its own brief, so another hop's card is another pointer.
    fn card_stands(&self, pointer: &str) -> bool {
        let last_message = self.items.iter().rev().find_map(|item| match item {
            Item::User { text, queued: false, .. } => Some(text.as_str()),
            _ => None,
        });
        last_message == Some(pointer)
    }

    /// The note of the switch, above `text` when that is the pointer that began this session (`handoff::carried_from`) and the session is told
    /// with nothing above it: a window that was closed and opened again is told only what the new agent's session holds, which begins with the
    /// pointer, and the note that makes it a card was the window's own. Nothing is put where a note of a switch stands already (a pane that
    /// went on has it, with the old messages above it), where anything was said before, or where no seam is kept: the same words in a Thread of
    /// another kind are a person's own message.
    fn put_seam_above(&mut self, text: &str) {
        let Some(seam) = self.seam.clone() else { return };
        if crate::handoff::carried_from(text).is_none() {
            return;
        }
        let said_before = self.items.iter().any(|item| match item {
            Item::User { .. } => true,
            Item::Note { text, bad: false } => crate::handoff::is_seam(text),
            _ => false,
        });
        if said_before {
            return;
        }
        // The notes of the start that go when the agent is up (`Hello`) are not this one: it stays with the others that the window put.
        self.put_notes.push(seam.clone());
        self.add(Item::Note { text: seam, bad: false });
    }

    /// `put`, for a row that `author` said before this Thread went on with the agent it is with (`who`): the log keeps whose it was. The table
    /// of voices (`voices`) is a prefix of the items, so a row has a place in it only where it stands right after the last run (or first of all).
    /// The Thread's own agent has runs too: a Thread that went back to its first agent (Alpha, then Beta, then Alpha) is given Alpha's first turn
    /// and Beta's, and Beta's must be told from the rows after them.
    pub fn put_by(&mut self, item: Item, author: &str) {
        let at = self.tail();
        self.put(item);
        let author = author.trim();
        if author.is_empty() || at != self.voices.last().map_or(0, |(end, _)| *end) {
            return;
        }
        self.note_run(at + 1, author);
    }

    /// The agent that said the item at `ix`: the one of its run in `voices`, or the agent the Thread is with, whose is everything after them.
    pub fn author_of(&self, ix: usize) -> &str {
        self.voices.iter().find(|(end, _)| ix < *end).map_or(self.who.as_str(), |(_, who)| who.as_str())
    }

    /// The facts that the agent told of the helper whose card is `card` (the call `PARENT:HELPER`), as the one line that the card draws under its
    /// name (`Glance::facts_words`); `over` is whether the card is at an end, and a helper that was told of in no roster has none.
    pub fn helper_facts(&self, card: &Tool, over: bool) -> Option<String> {
        let (_, helper) = card.id.rsplit_once(':')?;
        let sub = self.subagents.iter().find(|sub| sub.id == helper)?;
        sub.glance.as_ref()?.facts_words(over || sub.status.is_over())
    }

    /// The places from which the head of an agent's turn is wanted: the first item, and each place from which another agent speaks (the end of
    /// each run of `voices` that the voice after it is not the same as; the voice after the last run is the Thread's own agent's). None for a
    /// log with nothing in it.
    pub fn voice_starts(&self) -> Vec<usize> {
        if self.items.is_empty() {
            return Vec::new();
        }
        let own = self.who.trim();
        let mut starts = vec![0];
        for (at, (end, name)) in self.voices.iter().enumerate() {
            let next = self.voices.get(at + 1).map_or(own, |(_, next)| next.as_str());
            if next != name {
                starts.push(*end);
            }
        }
        starts
    }

    /// The items up to `end` were said by `name`, from where the last run ends: a run of the same voice goes on, any other begins.
    fn note_run(&mut self, end: usize, name: &str) {
        match self.voices.last_mut() {
            Some((last_end, last)) if last == name => *last_end = end,
            _ => self.voices.push((end, name.to_string())),
        }
    }

    /// The Thread's own agent is another one now: what is in the log so far, but for the messages that wait at its end, was said by the one that
    /// was here. Called before `who` is given the new name.
    fn close_voice(&mut self) {
        let end = self.tail();
        if end > self.voices.last().map_or(0, |(end, _)| *end) {
            let name = self.who.trim().to_string();
            self.note_run(end, &name);
        }
    }

    /// The runs of `voices` fit the items again after some were cut away or taken out: no run is over more than there is, and a run that is
    /// all gone is gone.
    fn clip_voices(&mut self) {
        let len = self.items.len();
        let mut start = 0;
        self.voices.retain_mut(|(end, _)| {
            *end = (*end).min(len);
            let there = *end > start;
            start = *end;
            there
        });
    }

    /// The way back that the row at `at` of what an undo did had is gone: it was taken.
    /// When `at` encodes a rollback (`at >= Self::TRUNCATE_TAG`), truncates `self.items` to `at - Self::TRUNCATE_TAG`.
    /// When `at` encodes a queue swap (`Self::QUEUE_SWAP_TAG..Self::TRUNCATE_TAG`), swaps queued items `(from, to)`.
    /// When `at` encodes a local unqueue (`Self::UNQUEUE_TAG..Self::QUEUE_SWAP_TAG`), removes queued item `at - Self::UNQUEUE_TAG`.
    pub const UNQUEUE_TAG: usize = 1 << 28;
    pub const QUEUE_SWAP_TAG: usize = 1 << 29;
    pub const TRUNCATE_TAG: usize = 1 << 30;

    pub fn spent(&mut self, at: usize) {
        if at >= Self::TRUNCATE_TAG {
            self.truncate_to(at - Self::TRUNCATE_TAG);
            self.told += 1;
            return;
        }
        if at >= Self::QUEUE_SWAP_TAG {
            let packed = at - Self::QUEUE_SWAP_TAG;
            let from = packed >> 12;
            let to = packed & 0xfff;
            let queued_rows: Vec<usize> = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| matches!(item, Item::User { queued: true, .. }))
                .map(|(row, _)| row)
                .collect();
            // Only a swap that was made is waited for in the program's word of it (`QueueMoved`): one that was not made is not done by the window, and its word, if it comes, is.
            if let (Some(&r1), Some(&r2)) = (queued_rows.get(from), queued_rows.get(to))
                && r1 != r2
            {
                self.touch(r1.min(r2));
                self.items.swap(r1, r2);
                // Only a swap that was made is one that the program's word of it is the echo of (b4841): its places are kept, and the word that names them is the echo (b5328).
                self.optimistic_swaps.push((from, to));
            }
            self.told += 1;
            return;
        }
        if at >= Self::UNQUEUE_TAG {
            let place = at - Self::UNQUEUE_TAG;
            let row = self.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: true, .. })).map(|(row, _)| row).nth(place);
            if let Some(row) = row {
                self.touch(row);
                self.items.remove(row);
                // Kept only when a row was taken out: the program's word that names the place is the echo of that, and of nothing that was not done here (b4841, b5328).
                self.optimistic_unqueues.push(place);
            }
            self.told += 1;
            return;
        }
        if let Some(Item::Undone { around, .. }) = self.items.get_mut(at) {
            *around = None;
            self.told += 1;
        }
    }

    /// What was told last, not counting what waits.
    fn last_mut(&mut self) -> Option<&mut Item> {
        let last = self.tail().checked_sub(1)?;
        self.touch(last);
        Some(&mut self.items[last])
    }

    /// Where the turn that is going on began: after what the user said that it answers. What was said while it
    /// goes on (and waits) is not what it answers.
    pub(crate) fn turn_start(&self) -> usize {
        // Read forward from where it was read to, and not back from the end to the last message of the person: in a turn of thousands of calls
        // that is the whole turn for every call. What was looked through before is not looked through again (`Scans::forget` says what to).
        let len = self.items.len();
        let (mut to, mut after) = (self.scans.users_to.get(), self.scans.after_user.get());
        if to > len {
            (to, after) = (0, 0);
        }
        for at in to..len {
            if matches!(self.seen(&self.items[at]), Item::User { queued: false, .. }) {
                after = at + 1;
            }
        }
        self.scans.users_to.set(len);
        self.scans.after_user.set(after);
        after
    }

    /// Where the turn that goes on begins as far as the footers and a replayed session say (`run_start`). It does not move past a message that
    /// was taken into the turn while it went on, as `turn_start` does: a plan, a list of to-dos and a strip are of the whole turn.
    pub(crate) fn run_start(&self) -> usize {
        run_start(&self.items, self.history)
    }

    /// The turn that the row `at` is of (see `Run`).
    pub(crate) fn run_of(&self, at: usize) -> Option<Run> {
        run_of(&self.items, self.history, at)
    }

    /// The row of the plan of the turn that goes on, if it has told one (`plan_at_work_in`).
    pub fn plan_at_work(&self) -> Option<usize> {
        plan_at_work_in(&self.items, self.history)
    }

    /// The steps of the plan that was told in the turn in which the list of to-dos was told (`todos_from`), if that turn has one: the plan that
    /// the list can be the same list as. A plan of another turn is not, whatever it says.
    pub fn plan_of_todos(&self) -> Option<&[Step]> {
        let run = self.run_of(self.todos_from)?;
        let end = run.end.map_or(self.items.len(), |end| end + 1);
        self.items[run.start..end].iter().rev().find_map(|item| match item {
            Item::Plan(steps) => Some(steps.as_slice()),
            _ => None,
        })
    }

    /// What the user said at the row `at`, and what went along with it, to be said again as a turn of its own: nothing for a row that is no
    /// message of the user's, or one that waits for its turn (it is not yet said, and has its own way to be taken back).
    pub fn said_at(&self, at: usize) -> Option<(String, Vec<String>)> {
        match self.items.get(at)? {
            Item::User { text, files, queued: false } => Some((text.clone(), files.clone())),
            _ => None,
        }
    }

    /// Whether `event` is of a call that updates the to-do list, which is no row (`activity::is_todo_update`): the plan card draws the list, and a row
    /// that said `Update todos` stood in every fold and was counted as an other tool. The call that begins is told of and not kept; what comes of it
    /// (its end, what it printed, its words told again) is dropped by its id. A call that is already a row stays one, and so does every call past
    /// `MOST_HUSHED` of them.
    fn hushes(&mut self, event: &Event) -> bool {
        match event {
            Event::ToolBegan { id, title, kind, .. } => {
                if self.hushed.contains(id) {
                    return true;
                }
                if crate::activity::is_todo_update(title, kind) && self.hushed.len() < MOST_HUSHED && self.tool_at(id).is_none() {
                    self.hushed.insert(id.clone());
                    // It is at work until its end: the live line says so (`updating_todos`), as no row can. A telling again is dropped above and is no new work.
                    self.hushed_running.insert(id.clone());
                    // The call is where the message before it ended (told again, it is not: only the first telling is the place).
                    self.after_hushed = true;
                    return true;
                }
                false
            }
            Event::ToolEnded { id, .. } => {
                self.hushed_running.remove(id);
                self.hushed.contains(id)
            }
            Event::Output { id, .. } | Event::Filed { id, .. } => self.hushed.contains(id),
            _ => false,
        }
    }

    /// Whether a call that updates the to-do list is at work (`hushes` keeps it out of the items, so the items cannot say it): the live line says `Updating todos`.
    pub fn updating_todos(&self) -> bool {
        !self.hushed_running.is_empty()
    }

    /// Puts what a command is for on its call, where the call is: among the rows of this turn, or behind a preview that stands (the agent's replay is told there, and its
    /// calls with it, so the words that are told between them are put there too). False for a call that is not here and for one that is no command: its words are what a
    /// child was sent to do, which are not on the call.
    fn give_purpose(&mut self, id: &str, text: &str) -> bool {
        let at = self.tool_at(id).filter(|at| matches!(&self.items[*at], Item::Tool(tool) if tool.kind == "execute"));
        match (at, self.preview.as_mut()) {
            (Some(at), _) => {
                if let Item::Tool(tool) = &mut self.items[at] {
                    tool.purpose = Some(text.to_string());
                }
                true
            }
            (None, Some(preview)) => preview.behind.give_purpose(id, text),
            (None, None) => false,
        }
    }

    /// The place of the lines that the card of the call `id` leaves out, where it has some (an output that fits the card has none, and keeps no way to a file). A Thread that has more calls with
    /// such a place than `MOST_FILED_CALLS` keeps the latest of them: the oldest gives its place up, and a call older than all of those kept has none.
    fn keep_place(&mut self, id: String, place: Option<filed_output::Place>) {
        let Some(place) = place else {
            self.filed.remove(&id);
            return;
        };
        if self.filed.len() >= MOST_FILED_CALLS && !self.filed.contains_key(&id) {
            let oldest = self.filed.iter().min_by_key(|(_, held)| held.item()).map(|(id, held)| (id.clone(), held.item()));
            match oldest {
                Some((oldest, item)) if item < place.item() => {
                    self.filed.remove(&oldest);
                }
                _ => return,
            }
        }
        self.filed.insert(id, place);
    }

    /// What a press of the way to the lines that the card of the call `id` leaves out reads, where it has some to read (`filed_output::Place::ask`).
    pub(crate) fn middle_ask(&self, id: &str) -> Option<filed_output::Ask> {
        self.filed.get(id)?.ask()
    }

    /// What was read for `ask`, put into the card of the call `id` in the place of the row of the lines left out (`filed_output::Place::spread`). True where the card changed (it was given lines, or its
    /// lines are lost and it says so); false where the Thread has changed since the press, and the read is let go of.
    pub(crate) fn middle_given(&mut self, id: &str, ask: &filed_output::Ask, read: Option<Vec<Detail>>) -> bool {
        let Some(place) = self.filed.get_mut(id) else { return false };
        // The card is looked for where the place was made, and is the call of that id or none: a call of another turn that has the same number is not the one that was asked about.
        let Some(Item::Tool(tool)) = self.items.get_mut(place.item()) else { return false };
        tool.id == id && place.spread(ask, &mut tool.whole, read)
    }

    /// A tool of this turn: what an agent numbers its tools by is its own, and may begin again with the next
    /// turn, which is not the same tool. When a follow-up message was steered into the turn while a tool was still
    /// running, `turn_start()` moves past that steered message, so a running tool after the last turn footer is also
    /// part of the live turn.
    fn tool_mut(&mut self, id: &str) -> Option<&mut Tool> {
        let idx = self.tool_at(id);
        // A tool that is given out may be set to work again (`Event::Subagents`), and what was found calm before it is calm no more.
        if let Some(at) = idx {
            self.scans.calm_to = self.scans.calm_to.min(at);
        }
        match idx.and_then(|at| self.items.get_mut(at)) {
            Some(Item::Tool(tool)) => Some(tool),
            _ => None,
        }
    }

    /// The tool that the end of a call is told of: the one of `tool_mut`, and failing that the card of a helper from a turn before, whose end its call tells in a later turn when the helper ran apart. The roster
    /// may have closed that card already (`settle_calls_of_jobs`), and an end that found no row of its own turn would draw the helper's card a second time.
    fn tool_ending_mut(&mut self, id: &str) -> Option<&mut Tool> {
        let idx = match self.tool_at(id) {
            Some(at) => Some(at),
            // A row of a turn that is over is changed, so what was kept of the rows from it on is looked at again.
            None => self.helper_card_before(id).inspect(|&at| self.touch(at)),
        };
        if let Some(at) = idx {
            self.scans.calm_to = self.scans.calm_to.min(at);
        }
        match idx.and_then(|at| self.items.get_mut(at)) {
            Some(Item::Tool(tool)) => Some(tool),
            _ => None,
        }
    }

    /// The place of the last card that bears this id and is a helper's, in a turn before: one that starts a child, or that the roster names as the call of a helper. The places that `tool_at` kept are up to date once it has looked.
    fn helper_card_before(&self, id: &str) -> Option<usize> {
        let at = self.scans.tool_places.get(id)?.last().copied()?;
        let named = || self.subagents.iter().any(|sub| sub.parent_call.as_deref() == Some(id));
        matches!(self.items.get(at), Some(Item::Tool(tool)) if tool.id == id && (tool.starts_child() || named())).then_some(at)
    }

    /// The most bytes of its own words that the card of one helper keeps (the lines of the rows of `HELPER_TEXT`, `HELPER_THOUGHT`, `HELPER_NOTE` and
    /// `HELPER_READ`): a helper that talks for ever must not be what the Thread's memory goes to.
    const MOST_HELPER_WORDS: usize = 64 << 10;

    /// Keeps the words of the card `card` within `MOST_HELPER_WORDS`: the newest rows are kept whole and the oldest are emptied whole, never cut in the middle
    /// of a row. An emptied row stays where it was (the places of the items are what the Thread's caches are keyed by) and has nothing to show.
    fn bound_helper_words(&mut self, card: &str) {
        let (mut kept, mut over) = (0usize, false);
        let mut emptied: Vec<usize> = Vec::new();
        for at in (0..self.items.len()).rev() {
            let Item::Tool(tool) = &self.items[at] else { continue };
            if tool.id == card && tool.starts_child() {
                break;
            }
            if tool.parent.as_deref() != Some(card) || !is_words(&tool.kind) || tool.state == ToolState::Running {
                continue;
            }
            let size: usize = tool.details.iter().map(|detail| if let Detail::Output(line) = detail { line.len() } else { 0 }).sum();
            over = over || kept + size > Self::MOST_HELPER_WORDS;
            if !over {
                kept += size;
            } else if size > 0 {
                emptied.push(at);
            }
        }
        if let Some(&oldest) = emptied.last() {
            self.touch(oldest);
            for at in emptied {
                if let Item::Tool(tool) = &mut self.items[at] {
                    tool.details.clear();
                    tool.whole.clear();
                }
            }
        }
    }

    /// The place of the tool that `tool_mut` gives out.
    fn tool_at(&mut self, id: &str) -> Option<usize> {
        let turn = self.turn_start();
        // The last tool of this id, as the places that were kept say, if it is in the turn. A tool that is told of for the first time is not
        // looked for through the whole turn, which is what a turn of thousands of calls cannot afford.
        let len = self.items.len();
        if self.scans.tools_to > len {
            self.scans.tools_to = 0;
            self.scans.tool_places.clear();
            self.scans.placed.clear();
        }
        for at in self.scans.tools_to..len {
            if let Item::Tool(tool) = self.seen(&self.items[at]) {
                let id: std::sync::Arc<str> = tool.id.as_str().into();
                self.scans.placed.push((at, id.clone()));
                self.scans.tool_places.entry(id).or_default().push(at);
            }
        }
        self.scans.tools_to = len;
        self.scans
            .tool_places
            .get(id)
            .and_then(|places| places.last().copied())
            .filter(|at| *at >= turn && matches!(self.items.get(*at), Some(Item::Tool(tool)) if tool.id == id))
            .or_else(|| self.running_before(turn, id))
            .or_else(|| self.carried_helper(id))
    }

    /// The card of a helper that its agent announced itself and that the roster says runs apart from its turn (`jobs_apart`): the helper's own id names the card, and the card stays at work through the turns that
    /// follow, so what is said of it later, its end above all, is said of that card and not of a new one in whichever turn is then at work.
    fn carried_helper(&self, id: &str) -> Option<usize> {
        if !self.subagents.iter().any(|sub| sub.detached && sub.id == id && sub.parent_call.as_deref() == Some(id)) {
            return None;
        }
        self.items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id && tool.state == ToolState::Running))
    }

    /// The last tool called `id` that is still at work and began before `turn` (a message was steered into the turn after it) and after the last
    /// footer. Where the items hold no tool at work, nothing is looked through: a replay has none in all its length.
    fn running_before(&mut self, turn: usize, id: &str) -> Option<usize> {
        let after_footer = self.after_footer();
        if after_footer >= turn || self.scans.calm_to >= turn {
            return None;
        }
        let mut calm = self.scans.calm_to;
        while calm < turn && !matches!(self.seen(&self.items[calm]), Item::Tool(tool) if tool.state == ToolState::Running) {
            calm += 1;
        }
        self.scans.calm_to = calm;
        let from = calm.max(after_footer);
        self.items[from..turn]
            .iter()
            .rposition(|item| matches!(self.seen(item), Item::Tool(tool) if tool.id == id && tool.state == ToolState::Running))
            .map(|pos| from + pos)
    }

    /// The place after the last `Footer`: where the turn that goes on begins as far as the footers say (0 when no turn has ended). What
    /// was looked through before is not looked through again.
    fn after_footer(&mut self) -> usize {
        let len = self.items.len();
        if self.scans.footers_to > len {
            self.scans.footers_to = 0;
            self.scans.after_footer = 0;
        }
        for at in self.scans.footers_to..len {
            if matches!(self.seen(&self.items[at]), Item::Footer { .. }) {
                self.scans.after_footer = at + 1;
            }
        }
        self.scans.footers_to = len;
        self.scans.after_footer
    }

    /// The rows of the subagents that the agent says run as jobs of their own, apart from the call that began them, and are still at work (what
    /// omp's roster says is `detached`): the one thing the log has to go by for work that goes on after its turn was cut. The ids are the rows'.
    fn jobs_apart(&self) -> Vec<String> {
        use crate::acp::plan::AgentStatus;
        let mut rows = Vec::new();
        for sub in self.subagents.iter().filter(|sub| sub.detached && matches!(sub.status, AgentStatus::Pending | AgentStatus::Running)) {
            let Some(call) = sub.parent_call.as_deref() else { continue };
            rows.push(format!("{call}:{}", sub.id));
            // A helper that the agent announced itself (`subagent_update`) has a card that its own id names and is the call that began it, so that card is the row of the job.
            if call == sub.id {
                rows.push(sub.id.clone());
            }
        }
        rows
    }

    /// The ids of the steps among the items from `from` on that name one of `calls` as the call they are a step of.
    fn steps_under(&self, from: usize, calls: &[String]) -> Vec<String> {
        self.items
            .iter()
            .skip(from)
            .filter_map(|item| match item {
                Item::Tool(tool) if tool.parent.as_ref().is_some_and(|call| calls.contains(call)) => Some(tool.id.clone()),
                _ => None,
            })
            .collect()
    }

    /// A tool of the items from `from` on that was told as begun and never as ended is not at work once nothing more can be said of it: its turn was
    /// stopped or failed, or the program that would say that it ended is gone. It is stopped, as `chat_tools::Tree::state` already shows a call of a
    /// turn that has a footer; a word of the agent that comes later (`ToolEnded`) is still taken. The ones named in `keep` are left at work. The
    /// lists and the scans hold no state of a tool, so nothing is touched (the same as `ToolEnded` does). `lost` says that how they ended is not known (a turn that failed, a program that
    /// ended, a replay that stopped short), and not that a person stopped them: the calls are then kept in `unknown_ends`.
    fn settle_tools(&mut self, from: usize, keep: &[String], lost: bool) {
        for item in self.items.iter_mut().skip(from) {
            if let Item::Tool(tool) = item
                && tool.state == ToolState::Running
                && !keep.contains(&tool.id)
            {
                tool.state = ToolState::Stopped;
                if lost {
                    self.unknown_ends.insert(tool.id.clone());
                }
            }
        }
    }

    /// Whether the call `id` was stopped because nobody told how it ended, and not because a person stopped it: what its row says is that its outcome is not known.
    pub fn outcome_unknown(&self, id: &str) -> bool {
        self.unknown_ends.contains(id)
    }

    /// The calls of the items from `from` on that were told as begun and never as ended, when their turn ends well, but for those that began a child and the steps of one (`settle_children`
    /// and `goes_on` have those): the end of a turn is the agent's word that nothing of it is at work, and the word that ended a call may have been lost (a line that the agent said badly, or
    /// not at all). A row that says Running for good is a wheel that turns in a Thread that stands idle, the step that a tab says its agent is at, and a Thread that is never let go of. Each is
    /// stopped, as a call of a turn that was cut is; a word of the agent that comes later (`ToolEnded`) is still taken. The call that a question waits on stays at work, for the person's answer
    /// is still to come.
    fn settle_plain_calls(&mut self, from: usize) {
        let waiting: Vec<String> = self
            .items
            .iter()
            .skip(from)
            .filter_map(|item| match item {
                Item::Ask(ask) if ask.answer.is_none() => ask.call().map(str::to_string),
                _ => None,
            })
            .collect();
        for item in self.items.iter_mut().skip(from) {
            if let Item::Tool(tool) = item
                && tool.state == ToolState::Running
                && tool.parent.is_none()
                && !tool.starts_child()
                && !waiting.contains(&tool.id)
            {
                tool.state = ToolState::Stopped;
                // Nobody said how it ended: it is not one that a person stopped.
                self.unknown_ends.insert(tool.id.clone());
            }
        }
    }

    /// The subagents that the roster says are at work, when nothing more can be said of them: the turn that began them is over (`all` is false: a job
    /// that the agent says runs on its own goes on), or the program that would say their end is gone or the session was only read (`all`). Each is
    /// marked as stopped, never as completed: nobody said that it was. What the agent last told of it is kept (`stopped_subagents`), so that a roster
    /// told again with it unchanged does not start it again.
    fn stop_subagents(&mut self, all: bool) {
        use crate::acp::plan::AgentStatus::{Aborted, Pending, Running};
        for sub in &mut self.subagents {
            if matches!(sub.status, Pending | Running) && (all || !sub.detached) {
                self.stopped_subagents.push(sub.clone());
                sub.status = Aborted;
            }
        }
    }

    /// The calls of the items from `from` on that began a child, and the steps that a child made, and were never told as ended, are not at work once
    /// their turn is over, however it ended: it is the one thing that an agent with no roster says of a child, and a call that is at work for ever is a
    /// wheel that turns for ever in the rail and keeps the agent awake. The ones named in `keep` (the rows of jobs that run on) and the steps of the
    /// call that began a job are left at work; a word that comes later (`ToolEnded`) is still taken. The calls in `going` are the ones that go on (`goes_on`), and what is under them goes on with them.
    fn settle_children(&mut self, from: usize, keep: &[String], going: &[String]) {
        // The calls that began a job: the steps that name one of them as their call are the job's, and go on with it.
        let of_jobs: Vec<String> = self
            .subagents
            .iter()
            .filter(|sub| sub.detached && matches!(sub.status, crate::acp::plan::AgentStatus::Pending | crate::acp::plan::AgentStatus::Running))
            .filter_map(|sub| sub.parent_call.clone())
            .collect();
        for item in self.items.iter_mut().skip(from) {
            if let Item::Tool(tool) = item
                && tool.state == ToolState::Running
                && !keep.contains(&tool.id)
                && !going.contains(&tool.id)
                && !tool.parent.as_ref().is_some_and(|call| going.contains(call))
                && (tool.starts_child() || tool.parent.as_ref().is_some_and(|call| !of_jobs.contains(call)))
            {
                tool.state = ToolState::Stopped;
            }
        }
    }

    /// The calls of the items from `from` on that began a helper and are still at work when their turn ends well, and that go on: for an agent whose helper answers in a turn of its own
    /// (`vendors::helper_answers_in_own_turn`) the call stays open, for the helper's word comes in the turn that follows; and the call whose helper the roster says runs apart is open for as long as the
    /// roster says so. A step that a helper made is no call that began one. What goes on ends by its own word, or is settled at the end of the next turn (`settle_carried`), whichever comes first.
    fn goes_on(&self, from: usize) -> Vec<String> {
        self.calls_going_on(from, crate::vendors::helper_answers_in_own_turn(&self.who))
    }

    /// The calls of `goes_on` that the roster alone says go on: the ones whose helper it says runs apart and is at work, whatever the agent says of how its helpers answer. What a Stop leaves at work.
    fn goes_on_by_roster(&self, from: usize) -> Vec<String> {
        self.calls_going_on(from, false)
    }

    fn calls_going_on(&self, from: usize, own_turn: bool) -> Vec<String> {
        let jobs: Vec<&str> = self
            .subagents
            .iter()
            .filter(|sub| sub.detached && matches!(sub.status, crate::acp::plan::AgentStatus::Pending | crate::acp::plan::AgentStatus::Running))
            .filter_map(|sub| sub.parent_call.as_deref())
            .collect();
        self.items
            .iter()
            .skip(from)
            .filter_map(|item| match item {
                Item::Tool(tool) if tool.state == ToolState::Running && tool.starts_child() && (jobs.contains(&tool.id.as_str()) || (own_turn && tool.parent.is_none())) => Some(tool.id.clone()),
                _ => None,
            })
            .collect()
    }

    /// The calls that went on through the turn that has ended, and the steps under them, are not at work now: the turn after the one that began them was all that the wait for their word was
    /// given, and nobody said it. Each is marked as stopped, never as done, as every call that nobody ended is; one whose own word came meanwhile is as it said. The rows named in `keep` (the
    /// rows of the jobs that the roster says still run) are left at work, as `settle_children` leaves them.
    fn settle_carried(&mut self, ids: &[String], keep: &[String]) {
        for id in ids {
            let Some(at) = self.items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == *id)) else { continue };
            let mut family = vec![id.clone()];
            for item in self.items.iter_mut().skip(at) {
                let Item::Tool(tool) = item else { continue };
                if !(family.contains(&tool.id) || tool.parent.as_ref().is_some_and(|call| family.contains(call))) {
                    continue;
                }
                if !family.contains(&tool.id) {
                    family.push(tool.id.clone());
                }
                if tool.state == ToolState::Running && !keep.contains(&tool.id) {
                    tool.state = ToolState::Stopped;
                }
            }
        }
    }

    /// The calls in `going_on` whose helpers the roster says are all over go on no more: each takes the word of its helpers (a helper that failed is a call that failed, one that was stopped is a stopped call,
    /// else done), and the steps under it that nobody ended are stopped. A call that no helper of the roster names is left, for nothing says what became of it.
    fn settle_calls_of_jobs(&mut self, roster: &[crate::acp::plan::Subagent]) {
        use crate::acp::plan::AgentStatus;
        let mut over: Vec<(String, ToolState)> = Vec::new();
        for id in &self.going_on {
            let mine: Vec<&crate::acp::plan::Subagent> = roster.iter().filter(|sub| sub.parent_call.as_deref() == Some(id.as_str())).collect();
            if mine.is_empty() || mine.iter().any(|sub| !sub.status.is_over()) {
                continue;
            }
            let state = if mine.iter().any(|sub| sub.status == AgentStatus::Failed) {
                ToolState::Failed
            } else if mine.iter().any(|sub| sub.status == AgentStatus::Aborted) {
                ToolState::Stopped
            } else {
                ToolState::Done
            };
            over.push((id.clone(), state));
        }
        for (id, state) in over {
            self.going_on.retain(|held| *held != id);
            let Some(at) = self.items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id)) else { continue };
            let was_at_work = matches!(&self.items[at], Item::Tool(tool) if tool.state == ToolState::Running);
            self.settle_carried(std::slice::from_ref(&id), &[]);
            if was_at_work && let Item::Tool(tool) = &mut self.items[at] {
                tool.state = state;
            }
        }
    }

    /// Brings what `Scans` keeps of the questions up to the items: each item is looked at once, and what `forget` gave back is looked at again.
    fn note_asks(&mut self) {
        let len = self.items.len();
        if self.scans.asks_to > len {
            self.scans.asks_to = 0;
        }
        for at in self.scans.asks_to..len {
            if let Item::Ask(ask) = self.seen(&self.items[at]) {
                self.scans.ask_ids.insert(ask.id);
                if let Some(call) = ask.call() {
                    self.scans.ask_calls.insert(call.to_string());
                }
            }
        }
        self.scans.asks_to = len;
    }

    fn ask_mut(&mut self, id: u64) -> Option<&mut Ask> {
        // A question of an id that is none of those among the items is new, and is not looked for through all of them.
        self.note_asks();
        if !self.scans.ask_ids.contains(&id) {
            return None;
        }
        self.items.iter_mut().rev().find_map(|item| match item {
            Item::Ask(ask) if ask.id == id => Some(&mut **ask),
            _ => None,
        })
    }

    /// The plan of the turn that goes on, while some of its steps are not done. A plan of a turn that is over is not at work
    /// any more, and one that is all done has nothing to say: neither is a chip above the field.
    pub fn progress(&self) -> Option<Progress> {
        self.working.as_ref()?;
        let turn = self.run_start();
        let (item, steps) = self.items.iter().enumerate().skip(turn).rev().find_map(|(at, item)| match item {
            Item::Plan(steps) => Some((at, steps)),
            _ => None,
        })?;
        let done = steps.iter().filter(|step| step.status == crate::acp::StepStatus::Done).count();
        (done < steps.len()).then(|| Progress {
            item,
            done,
            of: steps.len(),
            doing: steps.iter().find(|step| step.status == crate::acp::StepStatus::Doing).map(|step| step.what.clone()),
        })
    }

    /// Every question that waits is left with no answer and no words, as one that nobody answered (`SKIPPED`): the turn ended badly, or the
    /// program went, so that nothing waits for a person who can no longer be heard.
    fn give_up_asks(&mut self) {
        for item in &mut self.items {
            if let Item::Ask(ask) = item
                && ask.answer.is_none()
            {
                ask.answer = Some(Answer { label: None, ok: false });
            }
        }
    }

    /// Whether the agent is on its way up: it is not ready, the Thread is not over, no sign-in is to be gone through first (that card is the person's own to
    /// answer, `login`) and it is a Thread that has an agent at all (`agentless` is the room that offers the list of agents). A person is never refused for the time
    /// that it takes (`chat_states::takes_words_while_starting`), a start that has gone on for `live_line::START_AFTER` is told by a line, and the flip of this
    /// from false to true is where a start begins (`Terminal::hear_chat` reads it).
    pub fn is_starting(&self) -> bool {
        !self.ready && !self.over && !self.login && !self.agentless
    }

    /// The question that waits for an answer, if there is one.
    pub fn asked(&self) -> Option<&Ask> {
        self.items.asked()
    }

    /// Whether the user is waited for: the agent asks, or it has nothing to do.
    #[cfg(test)]
    pub fn waits_for_the_user(&self) -> bool {
        self.ready && !self.over && (self.asked().is_some() || self.working.is_none())
    }

    /// What the conversation is, a line to each thing, for a test to read. A question that says again the one before it (`Try again`) is
    /// told as `again:` and not as `user:`, so that a test counts the questions that a person reads; the end of a try that was tried
    /// again is marked as `Fold` says (`[earlier]`, `[failed 2x]`).
    pub fn describe(&self) -> Vec<String> {
        let mut lines = Vec::new();
        let set = folds(&self.items);
        for (ix, item) in self.items.iter().enumerate() {
            lines.push(match item {
                Item::User { text, queued, files } => format!(
                    "{}{}: {}{}",
                    if set[ix] == Fold::Again { "again" } else { "user" },
                    if *queued { " (queued)" } else { "" },
                    one_line(text),
                    if files.is_empty() { String::new() } else { format!(" [{}]", files.join(", ")) },
                ),
                Item::Said(said) => format!("said: {}", one_line(said)),
                Item::Thought(thought) => format!("thought: {}", one_line(thought)),
                Item::Tool(tool) => format!(
                    "tool {}: {} [{}]{}{}{}",
                    match tool.state {
                        ToolState::Running => "running",
                        ToolState::Done => "done",
                        ToolState::Failed => "failed",
                        ToolState::Stopped => "stopped",
                    },
                    tool.title,
                    tool.kind,
                    if tool.details.is_empty() { String::new() } else { format!(" +{} lines", tool.details.len()) },
                    match tool.whole_lines() {
                        (0, 0) => String::new(),
                        (kept, 0) => format!(", {kept} to open"),
                        (kept, left) => format!(", {kept} to open of {}", kept + left),
                    },
                    tool.family(),
                ),
                Item::Plan(steps) => format!(
                    "plan {}/{}",
                    steps.iter().filter(|step| step.status == crate::acp::StepStatus::Done).count(),
                    steps.len()
                ),
                Item::Ask(ask) => format!(
                    "ask {} {}: {} [{}]{}",
                    ask.id,
                    match ask.what {
                        AskKind::Permission => "permission",
                        AskKind::Question => "question",
                        AskKind::Plan => "plan",
                    },
                    ask.title,
                    {
                        let mut offers = ask.offers.join(" | ");
                        if ask.shape.multi {
                            offers.push_str(" (any)");
                        }
                        if let Some(free) = &ask.shape.free {
                            offers.push_str(&format!(" +writes: {free}"));
                        }
                        if let Some((at, of)) = ask.shape.step {
                            offers.push_str(&format!(" ({}/{of})", at + 1));
                        }
                        if ask.shape.behind > 0 {
                            offers.push_str(&format!(" +{} waiting", ask.shape.behind));
                        }
                        offers
                    },
                    match &ask.answer {
                        None => String::new(),
                        Some(answer) => format!(
                            " => {}{}",
                            answer.label.as_deref().unwrap_or("(none)"),
                            self.answered_from_of(ask.id).map(|from| format!(" (from {from})")).unwrap_or_default()
                        ),
                    }
                ),
                Item::Footer { how, words, secs } => format!(
                    "footer {}: {words} {secs}s{}",
                    match how {
                        How::Fine => "fine",
                        How::Stopped => "stopped",
                        How::Failed => "failed",
                    },
                    match set[ix] {
                        Fold::Earlier => " [earlier]".to_string(),
                        Fold::Failures(times) => format!(" [failed {times}x]"),
                        Fold::Plain | Fold::Again => String::new(),
                    }
                ),
                Item::Note { text, bad } => format!("note{}: {}", if *bad { " (bad)" } else { "" }, one_line(call_note::shown(text))),
                // A report is said as the note it replaced was, word for word: the scripts and the checks that read what a Manager was told of its helpers
                // wait for these words. That the name is a button is told by the controls of the frame (`chat-report-name-N`), not by this line.
                Item::Report { name, state, said, .. } => {
                    let words = crate::manager::wake_note(name, *state, Some(said)).unwrap_or_default();
                    format!("note{}: {}", if *state == crate::wire::AgentState::Error { " (bad)" } else { "" }, one_line(&words))
                }
                Item::Checkpoint { turn, files, .. } => format!("checkpoint {turn}: {files} {}", if *files == 1 { "file" } else { "files" }),
                Item::Undone { turn, words, around, .. } => format!("undone {turn}: {words}{}", if around.is_some() { " [can be taken back]" } else { "" }),
                // The agent's own record, in its own words: what a script reads is the title, which kind it is, the revision it stands at and the ways out it offers.
                Item::Failure(failure) => format!(
                    "failure {} r{}: {} ({:?}{}){}{}",
                    failure.id,
                    failure.revision,
                    one_line(&failure.title),
                    failure.kind,
                    if failure.error { ", error" } else { ", warning" },
                    if failure.details.is_empty() { "" } else { " [details]" },
                    if failure.actions.is_empty() { String::new() } else { format!(" => {}", failure.actions.iter().map(|action| format!("{action:?}")).collect::<Vec<_>>().join(" | ")) },
                ),
                Item::Git(row) => row.dump(),
                Item::Help(card) => card.line(),
            });
        }
        for setting in &self.settings {
            lines.push(format!("setting {}={} of {}", setting.id, setting.current, setting.choices.len()));
        }
        // What the chips above the field say, so that a script can read them.
        if let Some(usage) = &self.usage {
            lines.push(format!(
                "usage {}/{}{}{}",
                usage.used,
                usage.size,
                usage.cost.as_ref().map_or(String::new(), |cost| format!(" cost {} {}", cost.amount, cost.currency)),
                usage.words().map_or(String::new(), |words| format!(" => {words}")),
            ));
        }
        if let Some(progress) = self.progress() {
            lines.push(format!("plan chip: {}{}", progress.words(), progress.step().map_or(String::new(), |step| format!(" {step}"))));
        }
        for (key, quiet) in &self.quiet {
            lines.push(format!("quiet {}: {}", format!("{key:?}").to_lowercase(), quiet.word));
        }
        lines.extend(crate::acp::plan::describe_todos(&self.todos));
        lines.extend(crate::acp::plan::describe_agents(&self.subagents));
        if let Some(goal) = &self.goal {
            lines.push(format!(
                "goal [{}]: {}{}",
                goal.status,
                goal.objective,
                goal.budget_words().map_or(String::new(), |b| format!(" ({b})"))
            ));
        }
        if let Some(working) = &self.working {
            lines.push(format!("working: {}", working.doing.as_deref().unwrap_or("-")));
        }
        if let Some(notice) = &self.retry {
            lines.push(format!("retry: {}", notice.line()));
        }
        if let Some(tries) = &self.retrying {
            let when = tries.left.map_or("sent".to_string(), |left| format!("in {left} s"));
            lines.push(format!("retrying: {} of {} {when}", tries.attempt, tries.of));
        }
        if self.login {
            lines.push("signing in at the terminal".to_string());
        }
        if let Some(escape) = self.agent_signing {
            lines.push(if escape { "signing in by the agent (the terminal is offered)" } else { "signing in by the agent" }.to_string());
        }
        if self.asleep {
            lines.push("asleep".to_string());
        }
        if self.next_run {
            lines.push("idle until its next run".to_string());
        }
        if self.waking {
            lines.push("waking".to_string());
        }
        if self.over {
            lines.push("over".to_string());
        }
        lines
    }
}

fn one_line(text: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 90 {
        return flat;
    }
    let mut short = crate::graphemes::head(&flat, 89).to_string();
    short.push('\u{2026}');
    short
}

/// The words of the note that says an instruction file changed after the session began (`acp/engine/instructions.rs`): the names of at most three files,
/// and how many more. They are the one place that says them, so that the window can know the note by its words and give it its button
/// (`chat_ui/notes/instruction.rs`).
pub fn instruction_note(names: &[String], more: usize) -> String {
    let which = match (names, more) {
        ([], 0) => "An instruction file".to_string(),
        ([], more) => format!("{more} instruction files"),
        ([one], 0) => one.clone(),
        (many, 0) => format!("{} and {}", many[..many.len() - 1].join(", "), many[many.len() - 1]),
        (many, more) => format!("{} and {more} more", many.join(", ")),
    };
    let several = names.len() + more > 1;
    format!(
        "{which} changed after this session began; the agent reads {} only when a session begins",
        if several { "them" } else { "it" }
    )
}

/// Whether a quiet note is the one that `instruction_note` makes.
pub fn is_instruction_note(text: &str) -> bool {
    text.contains(" changed after this session began; the agent reads ") && text.ends_with(" only when a session begins")
}

/// Whether a failure note says that a session cannot be opened in this Thread and that a new tab opens it (`omp_rpc::SESSION_OF_ANOTHER_FOLDER` and
/// `SESSION_BY_ITS_ID` end that way): the window gives the note the button of that tab (`chat_ui/notes/new_tab.rs`).
pub fn is_new_tab_note(text: &str) -> bool {
    is_open_failure(text) && text.contains("; New tab opens it ")
}

/// Whether a failure note says that a session could not be opened in this Thread, for whatever reason (`acp::engine::swap`, `swap_failed`): what the window said while it waited
/// for the agent does not stay under it (`chat_ui/notes/new_tab.rs`, `fix200` t2).
pub fn is_open_failure(text: &str) -> bool {
    text.starts_with("Could not open that session: ")
}

/// Whether a note that is no complaint is a row of the Thread when it is told on its own, as `ChatLog::apply` makes it: not the facts of omp's device (`mounts`), not machine speech (`quiet`) and not
/// a notice of a turn that is sent again. The rows of such notes that stand when the agent comes up are taken away with it (`Hello`), so what the program keeps to tell again to a window that comes
/// later leaves them out too (`Telling::forget_start_notes`).
pub(crate) fn plain_note_makes_a_row(text: &str) -> bool {
    mounts::read(text).is_none() && !quiet::is_machine_speech(text) && crate::acp::omp_rpc::retry_words(text).is_none()
}

/// `event` with what an agent wrote for a person to read (its answer, its thoughts, the title and the arguments of a call, and what it says a command is for) free of the
/// characters that turn a line round (`wire::is_turning`, CVE-2021-42574): one of them in the middle of `invoice\u{202e}fdp.exe` draws the end of it backwards, and a row then
/// shows a file or a command in another order than the one that was sent. Words that have none are the same words, not a copy. What a tool printed is not touched: it is
/// shown as the program wrote it.
fn read_from_the_left(event: Event) -> Event {
    use crate::wire::{has_turning, without_turning};
    let clean = |text: String| if has_turning(&text) { without_turning(&text).into_owned() } else { text };
    match event {
        Event::Said { text, fresh } => Event::Said { text: clean(text), fresh },
        Event::Thought { text } => Event::Thought { text: clean(text) },
        Event::ToolBegan { id, title, kind, parent, agent, args } => Event::ToolBegan { id, title: clean(title), kind, parent, agent, args: args.map(clean) },
        Event::ToolEnded { id, title, ok, details, stopped } => Event::ToolEnded { id, title: clean(title), ok, details, stopped },
        Event::Assigned { id, text } => Event::Assigned { id, text: clean(text) },
        event => event,
    }
}

/// Where the Thread works as a path of the disk, from the words its agent said it with (`ChatLog::folder`, b713).
mod folder;

/// The lint over the sources: a Thread's words for its folder are never made into a path but by `ChatLog::folder` (b713).
#[cfg(test)]
mod folder_rules_tests;

#[cfg(test)]
mod hostile_tests;

/// What an agent says, thinks and calls its tools is kept without the characters that turn a line round (`read_from_the_left`).
#[cfg(test)]
mod turning_words_tests;

// A call that began a helper, when the turn is stopped and the roster says that the helper goes on (`goes_on_by_roster`).
#[cfg(test)]
mod stopped_helper_tests;

#[cfg(test)]
mod replay_tests;

#[cfg(test)]
mod retry_tests;

#[cfg(test)]
mod settle_tests;

#[cfg(test)]
mod carried_calls_tests;

#[cfg(test)]
mod queue_dropped_tests;

#[cfg(test)]
mod voices_tests;
#[cfg(test)]
mod retrying_tests;

#[cfg(test)]
mod seam_tests;
#[cfg(test)]
mod card_stands_tests;
#[cfg(test)]
mod preview_tests;

/// The times that a preview's rows carry go to the rows of the replay that says the same, and to no other (b570).
#[cfg(test)]
mod preview_times_tests;

/// A time that the file gave and no clock holds is no time (the audit `night_hostile_sessions`, second pass).
#[cfg(test)]
mod preview_hostile_times_tests;

#[cfg(test)]
mod interactions_tests;

// The capsule of a question that the agent does not wait for: what it is known by, the ways it goes and what they leave alone.
#[cfg(test)]
mod later_capsule_tests;

#[cfg(test)]
mod scans_tests;

#[cfg(test)]
mod news_tests;
// These two read what the window builds (`chat_tools`: the strip, the tree of the calls), so a build with no window has no use for them.
#[cfg(all(test, feature = "gui"))]
mod turn_rule_tests;
#[cfg(all(test, feature = "gui"))]
mod subagent_end_tests;
#[cfg(test)]
mod replayed_calls_tests;
#[cfg(test)]
mod replay_cost_tests;
#[cfg(test)]
mod helper_end_in_a_later_turn_tests;
#[cfg(test)]
mod instruction_note_tests;
#[cfg(test)]
mod new_tab_note_tests;
#[cfg(test)]
mod queue_move_tests;
#[cfg(test)]
mod queue_twins_tests;

/// A steer that the agent did not take: the message that was moved into the turn waits again (`Event::SteerGivenBack`), and no message is ever taken for another by what it says.
mod steered_back;

/// Waiting messages combined into one and split again: what the program tells of its queue, why it would not, and what a window does with it (`queue_join`).
pub mod queue_join;
#[cfg(test)]
mod queue_join_tests;

/// Which messages of the person's in a Thread were said into a call, kept by the names of their rows, and whether the turn that goes on began from one.
pub(crate) mod spoken_rows;
#[cfg(test)]
mod spoken_rows_tests;
#[cfg(test)]
mod spoken_first_row_tests;

/// The words of a spoken call that the list leaves out while a line stands for them: the messages that the call said and the agent's short answer to each, and nothing of what was done, asked or typed.
mod call_talk;
#[cfg(test)]
mod call_talk_tests;

/// The texts that name a Thread's folder, and a path said from it (the rows of the calls, b777).
pub mod folder_forms;

/// The quiet note that a change of a setting leaves in the Thread, and the rule that keeps a run of changes of one setting as one line (`build142` t4, t5).
pub mod setting_notes;
#[cfg(test)]
mod setting_notes_tests;
// The red note of a refused change, drawn by the names that the menu of the setting shows.
#[cfg(test)]
mod refusal_drawn_tests;
// The refusal of a press on the first screen: the page stays where it was and says it once.
#[cfg(test)]
mod first_screen_refusal_tests;
// A red note of the window's own that is taken back once what it refused is put right: only that note, and only where nothing but notes came after it.
#[cfg(test)]
mod taken_back_note_tests;
// The words of the context's share at the edges of the number.
#[cfg(test)]
mod usage_words_tests;
// What a goal and a Thread say of what they spent, at the edges of the number.
#[cfg(test)]
mod spend_words_tests;
// A count of tokens, said one way wherever the window says one.
#[cfg(test)]
mod token_words_tests;

/// A Thread's rows, which lie in a file while the Thread is out of sight and unread, and come back whole at the first read.
pub(crate) mod filed_rows;
pub use filed_rows::Rows;
#[allow(unused_imports)]
pub use filed_rows::{remove_home_folder, Mark as RowsMark};
#[cfg(test)]
mod filed_rows_tests;
// The name of a row stays with it while rows come and go around it.
#[cfg(test)]
mod filed_rows_ids_tests;
/// A run of messages that is picked to be copied as Markdown, by the names of its two ends.
pub(crate) mod range_copy;
#[cfg(test)]
mod range_copy_tests;
// Where the rows were changed, for the readers that keep what they made of them.
#[cfg(test)]
mod filed_rows_marks_tests;
// What the window's saves ask of the rows is asked before they are filed.
#[cfg(test)]
mod filed_rows_asked_tests;
// The question that waits and the counts of messages are kept for as long as the rows are as they were.
#[cfg(test)]
mod filed_rows_scan_tests;
// What the window's looks at every Thread ask of the rows is kept the same way.
#[cfg(test)]
mod filed_rows_facts_tests;
// A long Thread's rows are written and read back by several threads and come out as one pass makes them.
#[cfg(test)]
mod filed_rows_long_tests;
/// What the rows say of their agent's sign-in, asked of the rows alone so that a filed Thread answers without being read back.
pub(crate) mod sign_in_signs;
#[cfg(test)]
mod sign_in_signs_tests;

#[cfg(test)]
mod rows_end_tests;

/// Where what is new goes in `rows` (at the end, before the messages of the person that wait for their turn) and whether the item just before that place is the agent's words. One answer
/// for `ChatLog::tail` and `ChatLog::writing_item`, so that a Thread whose rows lie in a file says what is being written without reading them back (`filed_rows::TAIL`).
pub(crate) fn rows_end(rows: &[Item]) -> (usize, bool) {
    let mut at = rows.len();
    while at > 0 && matches!(rows[at - 1], Item::User { queued: true, .. }) {
        at -= 1;
    }
    (at, at > 0 && matches!(rows[at - 1], Item::Said(_)))
}

/// The window's own quiet notes across a replay from the beginning: kept with the messages before them and put back where the replay has said as many (`b968`).
mod carried_notes;
#[cfg(test)]
mod carried_notes_tests;

/// The same notes in a file of the Thread's session, so that a window that is opened again gives them back where they stood (`b987`).
pub(crate) mod kept_notes;
#[cfg(test)]
mod kept_notes_tests;
#[cfg(test)]
mod report_item_tests;

/// The notes of a compaction that was done, read by their words, and the one note that the two reports of one compaction make.
pub mod compaction_words;

/// The line that a spoken call leaves in its Thread when it ends: how long it went, and the way back to what was said in it.
pub mod call_note;

/// What omp says of the tools that its servers mounted, as the one quiet note that it is (`build225`, item 2).
mod mounts;
#[path = "workspace/assistant_toolbox/roster.rs"]
mod toolbox_roster;
#[cfg(test)]
mod mounts_tests;

/// The side questions of omp (`/btw`): what a window is told of them and what a Thread's log keeps, as data (`Event::BtwTurn`, `Input::Btw`).
pub mod btw;
#[cfg(test)]
mod btw_tests;

/// What an agent's program says to its own runtime (the facts of a device, the echo of a hook, a body of JSON, an id) is no row of a Thread: kept, by the form of the line.
pub mod quiet;
#[cfg(test)]
mod quiet_tests;

/// What an agent says of the tool servers it was given at its start: the window keeps it as a notice and the Thread does not show it (`build240`, item 4).
pub(crate) mod asides;

/// What a turn did in git, as a row of the Thread that the window makes from git's own log, and what became of it (`b2072`, N17).
mod git_card;
#[allow(unused_imports)]
pub use git_card::{CiLine, Company, GitCard, GitRow, Pull, PullState};
#[cfg(test)]
mod git_card_tests;
#[cfg(test)]
mod company_tests;
#[cfg(test)]
mod git_ci_tests;

/// What `/help` lists, as a row of the Thread that the window makes from the rows of the `/` menu (b2401).
mod help_card;
#[allow(unused_imports)]
pub use help_card::{HelpCard, HelpRow};

/// A Thread as one Markdown document, for the line `Copy Thread as Markdown` of a pane's head menu.
pub mod export;
#[cfg(all(test, feature = "gui"))]
mod export_tests;

/// Which programs of a Thread are the agent's own machinery by the names that omp gives its servers, and the two lists that the window reads (b2652).
mod programs;
#[cfg(test)]
mod programs_tests;

#[cfg(test)]
mod work_wait_tests;

#[cfg(test)]
mod work_wait_over_tests;

/// A Thread as a file that a person keeps and opens again, for the lines `Import Thread` and `Export Thread` of the palette.
pub mod thread_file;
#[cfg(all(test, feature = "gui"))]
mod thread_file_tests;
#[cfg(all(test, feature = "gui"))]
mod thread_file_export_tests;
#[cfg(all(test, feature = "gui"))]
mod thread_file_hostile_tests;
// What a row of a Thread takes: the card of a question is held through a box (b4999).
#[cfg(test)]
mod item_size_tests;

#[cfg(test)]
mod mandate_note_tests;

/// The end of the program is the end of the turn that it cut (b5041).
#[cfg(test)]
mod over_footer_tests;

/// The finding of Codex's review told twice is read once.
#[cfg(test)]
mod said_twice_tests;

/// The words after a call that updates the to-do list are one message, whatever the pieces they come in.
#[cfg(test)]
mod said_after_todo_tests;

/// The line that the agent printed last while it starts is held for the line of the start.
#[cfg(test)]
mod printing_tests;

/// The lists of omp's sign-in and sign-out windows are not taken from an open window by another window's telling again.
#[cfg(test)]
mod reset_keeps_omp_lists_tests;

/// The tree of a session and omp's side questions are not taken from an open window by another window's telling again either.
#[cfg(test)]
mod reset_keeps_omp_panels_tests;

/// A prompt that another agent sent is read without its mark where its words name a saved Thread and head its part of an exported one.
#[cfg(test)]
mod sender_words_tests;

/// What a command printed, whole, in a file of Cursio's own folder, so that a card opened to all of its lines has them and not only what one event holds.
pub(crate) mod filed_output;
#[cfg(test)]
mod filed_output_tests;
/// What a Thread that is told again does to those files: which it makes, which it asks for again, and how often it looks through the folder.
#[cfg(test)]
mod filed_output_files_tests;
/// A file that holds less or more than the event said, is cut or cannot be opened is not read, and the lines that a card has are kept.
#[cfg(test)]
mod filed_output_short_tests;
/// The lines that a card leaves out between its first lines and its last: read a page at a time by their numbers, and put into the card in their places.
#[cfg(test)]
mod filed_output_middle_tests;

/// The words of the note of a folder that macOS keeps from the app: said by the engine, known again by the window, which gives the note its button.
pub mod closed_folder;
#[cfg(test)]
mod closed_folder_tests;
#[cfg(test)]
mod unknown_end_tests;

/// The words of an agent that reaches for its server again: what the engine tells with `Working`, read back by a window, which says it in its own language.
pub mod reconnect;

/// What the ring of the context says: the last good reading of what the agent said, held still against the reports that are no reading.
pub mod readout;
pub use readout::Readout;

/// Where an agent says that it compacts the context by itself, and the room that is left before that: said by the agent, kept with the reading, and never made up.
pub mod auto_compact;
pub use auto_compact::Limit;

/// What the context of an agent is made of, where something says: the optional breakdown behind the ring, kept with the reading, and the shapes it is drawn in.
pub mod parts;

/// What the session of a Thread can do, made from what its log was told (`vendors::session_actions`).
mod session_actions;

/// The piece that the program tells of the agent's run, kept by the log, and the view that a window makes of it when it asks.
#[cfg(test)]
mod session_actions_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::StepStatus;

    fn said(text: &str, fresh: bool) -> Event {
        Event::Said { text: text.to_string(), fresh }
    }

    fn log(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    #[test]
    fn what_is_said_in_pieces_is_one_message_until_a_new_one_begins() {
        let log = log(vec![said("Hel", true), said("lo ", false), said("there", false), said("Second", true)]);
        assert_eq!(log.items, vec![Item::Said("Hello there".to_string()), Item::Said("Second".to_string())]);
    }

    #[test]
    fn what_is_said_after_something_was_done_is_a_message_of_its_own() {
        let log = log(vec![
            said("Looking", true),
            Event::ToolBegan { id: "1".into(), title: "Read a file".into(), kind: "read".into(), parent: None, agent: None, args: None },
            said("Found it", false),
        ]);
        assert_eq!(log.items.len(), 3, "{:?}", log.items);
        assert_eq!(log.items[2], Item::Said("Found it".to_string()));
    }

    #[test]
    fn a_tool_that_ends_is_the_one_that_began() {
        let log = log(vec![
            Event::ToolBegan { id: "7".into(), title: "Edit it".into(), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: "7".into(), title: "Edit src/main.rs".into(), ok: true, details: vec![Detail::File("src/main.rs".into())], stopped: false },
        ]);
        assert_eq!(log.items.len(), 1);
        let Item::Tool(tool) = &log.items[0] else { panic!("{:?}", log.items) };
        assert_eq!((tool.state, tool.title.as_str(), tool.kind.as_str()), (ToolState::Done, "Edit src/main.rs", "edit"));
        assert_eq!(tool.details.len(), 1);
    }

    #[test]
    fn a_call_told_again_is_what_it_is_now_and_keeps_its_family_when_it_is_told_without_it() {
        let began = |id: &str, title: &str, kind: &str, parent: Option<&str>, agent: Option<&str>, args: Option<&str>| Event::ToolBegan {
            id: id.into(),
            title: title.into(),
            kind: kind.into(),
            parent: parent.map(Into::into),
            agent: agent.map(Into::into),
            args: args.map(Into::into),
        };
        let log = log(vec![
            began("t1", "Task", "subagent", None, None, None),
            began("t1", "Explore it", "subagent", None, Some("Explore"), None),
            began("k1", "Read a.rs", "read", Some("t1"), None, None),
            began("k1", "Read a.rs", "read", None, None, None),
            began("m1", "mcp__github__search", "other", None, None, None),
            began("m1", "mcp__github__search", "other", None, None, Some("query: bug")),
        ]);
        assert_eq!(
            log.describe(),
            vec![
                "tool running: Explore it [subagent] as Explore",
                "tool running: Read a.rs [read] in t1",
                "tool running: mcp__github__search [other] (query: bug)",
            ]
        );
        // And it is the same item told of again, not another.
        assert_eq!(log.items.len(), 3);
        // What is told of a call of a window that is not told of a family has none: the JSON has no keys for them.
        let plain = serde_json::to_string(&began("p", "Run it", "execute", None, None, None)).unwrap();
        assert!(!plain.contains("parent") && !plain.contains("agent") && !plain.contains("args"), "{plain}");
        let old: Event = serde_json::from_str(r#"{"t":"tool_began","id":"p","title":"Run it","kind":"execute"}"#).unwrap();
        assert_eq!(old, began("p", "Run it", "execute", None, None, None));
    }

    #[test]
    fn what_a_tool_printed_is_kept_for_its_card_to_be_opened_to_and_said_to_be_there() {
        let out = |text: &str| Detail::Output(text.into());
        let ended = |details| Event::ToolEnded { id: "7".into(), title: "Run it".into(), ok: false, details, stopped: false };
        let mut log = log(vec![
            Event::ToolBegan { id: "7".into(), title: "Run it".into(), kind: "execute".into(), parent: None, agent: None, args: None },
            ended(vec![out("a"), Detail::Left(40), out("z")]),
            // What is told of a tool that is not there, or is of another turn, is nobody's.
            Event::Output { id: "8".into(), lines: vec![out("x")] },
        ]);
        let Item::Tool(tool) = &log.items[0] else { panic!("{:?}", log.items) };
        assert!(tool.whole.is_empty() && tool.whole_lines() == (0, 0));
        assert_eq!(log.describe(), vec!["tool failed: Run it [execute] +3 lines"]);
        log.apply(Event::Output { id: "7".into(), lines: vec![out("a"), out("b"), Detail::Left(3), out("y"), out("z")] });
        // Four lines are there to be opened to, of the seven that it printed.
        assert_eq!(log.describe(), vec!["tool failed: Run it [execute] +3 lines, 4 to open of 7"]);
        log.apply(Event::Output { id: "7".into(), lines: vec![out("a"), out("b")] });
        assert_eq!(log.describe(), vec!["tool failed: Run it [execute] +3 lines, 2 to open"]);
        // Ended again, it is what that says, and what was kept of it before is not kept.
        log.apply(ended(vec![out("a")]));
        assert_eq!(log.describe(), vec!["tool failed: Run it [execute] +1 lines"]);
        // Only the lines that were printed are counted, and the notes that stand for others are not.
        assert_eq!(count_lines(&[out("a"), Detail::Left(5), Detail::More(2), Detail::Skip(1), Detail::Added("b".into())]), (2, 5));
    }

    #[test]
    fn the_plan_that_is_at_work_says_how_far_it_has_come_and_only_while_it_has_steps_to_take() {
        let plan = |steps: Vec<(&str, StepStatus)>| Event::Plan {
            steps: steps.into_iter().map(|(what, status)| Step { what: what.to_string(), status }).collect(),
        };
        let user = |text: &str| Event::User { text: text.into(), queued: false, files: vec![] };
        let mut log = log(vec![user("go"), Event::Started]);
        // No plan, nothing to say.
        assert_eq!(log.progress(), None);
        log.apply(Event::Said { text: "Looking".into(), fresh: true });
        log.apply(plan(vec![("Look at the code", StepStatus::Doing), ("Change it", StepStatus::Pending)]));
        let first = log.progress().expect("a plan at work");
        // The plan is the third of what there is; none of it is done and one step is at it.
        assert_eq!((first.item, first.done, first.of, first.doing.as_deref()), (2, 0, 2, Some("Look at the code")));
        assert_eq!((first.words().as_str(), first.step().as_deref()), ("Plan 0/2", Some("\u{b7} Look at the code")));
        // A script reads what the chip says in what the conversation is.
        assert_eq!(log.describe().iter().filter(|line| line.starts_with("plan chip: ")).collect::<Vec<_>>(), ["plan chip: Plan 0/2 \u{b7} Look at the code"]);
        // The same plan told again as it goes on is the one plan, and the step that is at work is the one that is now.
        log.apply(plan(vec![("Look at the code", StepStatus::Done), ("Change it", StepStatus::Doing)]));
        let second = log.progress().expect("a plan at work");
        assert_eq!((second.item, second.done, second.doing.as_deref(), second.words().as_str()), (2, 1, Some("Change it"), "Plan 1/2"));
        // A plan that has no step that is at work says only how far it is.
        log.apply(plan(vec![("Look at the code", StepStatus::Done), ("Change it", StepStatus::Pending)]));
        assert_eq!(log.progress().map(|progress| progress.doing), Some(None));
        // All done is no news; and a plan of a turn that is over is not at work, whatever it was left at.
        log.apply(plan(vec![("Look at the code", StepStatus::Done), ("Change it", StepStatus::Done)]));
        assert_eq!(log.progress(), None);
        log.apply(plan(vec![("Look at the code", StepStatus::Done), ("Change it", StepStatus::Doing)]));
        assert!(log.progress().is_some());
        log.apply(Event::Done { how: How::Stopped, words: "stopped".into(), secs: 3 });
        assert_eq!(log.progress(), None);
        // The next turn is not the turn of the plan before it, until it makes one.
        log.apply(user("and then?"));
        log.apply(Event::Started);
        assert_eq!(log.progress(), None);
        log.apply(plan(vec![("Test it", StepStatus::Pending)]));
        assert_eq!(log.progress().map(|progress| (progress.of, progress.item)), Some((1, 5)));
    }

    #[test]
    fn the_context_and_the_cost_are_said_in_few_words() {
        let usage = |used, size, cost: Option<(f64, &str)>| Usage {
            used,
            size,
            cost: cost.map(|(amount, currency)| Cost { amount, currency: currency.into() }),
        };
        assert_eq!(usage(42_000, 200_000, Some((0.31, "USD"))).words().as_deref(), Some("21% of 200k \u{b7} $0.31"));
        assert_eq!(usage(0, 200_000, None).words().as_deref(), Some("0% of 200k"));
        assert_eq!(usage(1000, 8192, None).words().as_deref(), Some("12% of 8.2k"));
        assert_eq!(usage(500_000, 1_000_000, None).words().as_deref(), Some("50% of 1M"));
        assert_eq!(usage(210_000, 200_000, None).percent(), Some(105));
        // Where the agent does not say how much the context holds, what it cost is all there is to say; where it says
        // neither, there is nothing.
        assert_eq!(usage(5, 0, Some((12.5, "EUR"))).words().as_deref(), Some("\u{20ac}12.50"));
        assert_eq!((usage(5, 0, None).words(), usage(5, 0, None).percent()), (None, None));
        // A cost of nothing is none; one that is less than the least that is said is said to be less; a currency that has
        // no sign is named.
        assert_eq!(usage(1, 10, Some((0.0, "USD"))).words().as_deref(), Some("10% of 10"));
        assert_eq!(usage(1, 10, Some((f64::NAN, "USD"))).words().as_deref(), Some("10% of 10"));
        assert_eq!(usage(1, 10, Some((0.004, "USD"))).words().as_deref(), Some("10% of 10 \u{b7} <$0.01"));
        assert_eq!(usage(1, 10, Some((1.5, "cad"))).words().as_deref(), Some("10% of 10 \u{b7} 1.50 cad"));
        assert_eq!(
            [0, 999, 1000, 8192, 99_999, 100_000, 131_072, 200_000, 999_499, 999_500, 1_048_576, 1_500_000, 2_000_000].map(compact),
            ["0", "999", "1k", "8.2k", "100k", "100k", "131k", "200k", "999k", "1M", "1M", "1.5M", "2M"]
        );
    }

    #[test]
    fn what_the_agent_says_of_its_context_is_what_the_window_has_until_it_says_again_or_begins_again() {
        let mut log = ChatLog::default();
        assert!(log.usage.is_none());
        log.apply(Event::Usage { used: 42_000, size: 200_000, cost: Some(Cost { amount: 0.31, currency: "USD".into() }) });
        assert_eq!(log.describe(), vec!["usage 42000/200000 cost 0.31 USD => 21% of 200k \u{b7} $0.31"]);
        log.apply(Event::Usage { used: 50_000, size: 200_000, cost: None });
        // Mended to the new fact: a report that says no cost leaves the one that was said, for an agent says the cost with the update that ends a turn and not with the ones in it (`readout`).
        assert_eq!(log.describe(), vec!["usage 50000/200000 cost 0.31 USD => 25% of 200k \u{b7} $0.31"]);
        // It is said in words that a program and a window of the same make can read; without a cost it is as short as it can be.
        assert_eq!(serde_json::to_string(&Event::Usage { used: 1, size: 2, cost: None }).unwrap(), r#"{"t":"usage","used":1,"size":2}"#);
        assert_eq!(
            serde_json::from_str::<Event>(r#"{"t":"usage","used":1,"size":2,"cost":{"amount":0.5,"currency":"USD"}}"#).unwrap(),
            Event::Usage { used: 1, size: 2, cost: Some(Cost { amount: 0.5, currency: "USD".into() }) }
        );
        // Beginning again leaves none of it, until it is told again.
        log.apply(Event::Reset);
        assert!(log.usage.is_none());
    }

    #[test]
    fn the_todo_list_and_the_subagents_of_the_agent_are_what_the_window_has_until_it_is_told_again_or_begins_again() {
        use crate::acp::plan::{AgentStatus, Phase, Subagent, Todo, TodoStatus};
        let todo = |content: &str, status| Todo { content: content.into(), status, blocker: None, notes: Vec::new(), details: None };
        let list = vec![Phase { name: "Setup".into(), tasks: vec![todo("Read", TodoStatus::Completed), todo("Write", TodoStatus::InProgress)] }];
        let mut log = ChatLog::default();
        assert!(log.todos.is_empty() && log.subagents.is_empty());
        assert_eq!(log.describe(), Vec::<String>::new());
        log.apply(Event::Todos { phases: list.clone() });
        assert_eq!(log.describe(), vec!["todos 1/2", "todo at: Write", "phase Setup 1/2", "  [x] Read", "  [>] Write"]);
        // The whole of it each time: what is told next is what there is, and an empty list is the list that was cleared.
        log.apply(Event::Todos { phases: Vec::new() });
        assert_eq!(log.describe(), Vec::<String>::new());
        let agent = Subagent { id: "Find".into(), agent: "explore".into(), description: "Find it".into(), status: AgentStatus::Running, ..Subagent::default() };
        log.apply(Event::Subagents { items: vec![agent.clone()] });
        assert_eq!(log.describe(), vec!["subagents 1/1 running", "subagent running explore#0: Find it"]);
        // Said in words that a program and a window of the same make can read: the tag is the name of the event.
        let said = serde_json::to_string(&Event::Todos { phases: list.clone() }).unwrap();
        assert_eq!(said, r#"{"t":"todos","phases":[{"name":"Setup","tasks":[{"content":"Read","status":"completed"},{"content":"Write","status":"in_progress"}]}]}"#);
        assert_eq!(serde_json::from_str::<Event>(&said).unwrap(), Event::Todos { phases: list.clone() });
        let said = serde_json::to_string(&Event::Subagents { items: vec![agent.clone()] }).unwrap();
        assert_eq!(said, r#"{"t":"subagents","items":[{"id":"Find","index":0,"agent":"explore","description":"Find it","status":"running"}]}"#);
        assert_eq!(serde_json::from_str::<Event>(&said).unwrap(), Event::Subagents { items: vec![agent] });
        // They are no part of the conversation: nothing was added to it, and beginning again leaves none of them.
        assert!(log.items.is_empty());
        log.apply(Event::Todos { phases: list });
        log.apply(Event::Reset);
        assert!(log.todos.is_empty() && log.subagents.is_empty());
    }

    #[test]
    fn a_tool_that_was_not_told_of_beginning_is_shown_when_it_ends() {
        let log = log(vec![Event::ToolEnded { id: "9".into(), title: "Ran it".into(), ok: false, details: vec![], stopped: false }]);
        let Item::Tool(tool) = &log.items[0] else { panic!("{:?}", log.items) };
        assert_eq!(tool.state, ToolState::Failed);
    }

    #[test]
    fn a_tool_of_the_same_name_in_the_next_turn_is_another_tool() {
        let log = log(vec![
            Event::User { text: "one".into(), queued: false, files: vec![] },
            Event::ToolBegan { id: "s1".into(), title: "Think hard".into(), kind: "think".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: "s1".into(), title: "Think hard".into(), ok: true, details: vec![], stopped: false },
            Event::User { text: "two".into(), queued: false, files: vec![] },
            Event::ToolBegan { id: "s1".into(), title: "Think harder".into(), kind: "think".into(), parent: None, agent: None, args: None },
        ]);
        let tools: Vec<_> = log.items.iter().filter_map(|item| if let Item::Tool(tool) = item { Some(tool) } else { None }).collect();
        assert_eq!(tools.len(), 2, "{:?}", log.items);
        assert_eq!((tools[0].state, tools[1].state), (ToolState::Done, ToolState::Running));
    }

    #[test]
    fn what_is_said_while_the_agent_works_does_not_begin_a_turn_before_it_is_taken_up() {
        let log = log(vec![
            Event::User { text: "one".into(), queued: false, files: vec![] },
            Event::ToolBegan { id: "t".into(), title: "Run it".into(), kind: "execute".into(), parent: None, agent: None, args: None },
            Event::User { text: "two".into(), queued: true, files: vec![] },
            Event::ToolEnded { id: "t".into(), title: "Run it".into(), ok: true, details: vec![], stopped: false },
        ]);
        let tools = log.items.iter().filter(|item| matches!(item, Item::Tool(_))).count();
        assert_eq!(tools, 1, "{:?}", log.items);
    }

    #[test]
    fn what_waits_for_its_turn_stays_at_the_end_while_the_turn_goes_on() {
        let log = log(vec![
            Event::User { text: "one".into(), queued: false, files: vec![] },
            Event::Said { text: "a ".into(), fresh: true },
            Event::User { text: "two".into(), queued: true, files: vec![] },
            Event::Said { text: "b".into(), fresh: false },
            Event::ToolBegan { id: "t".into(), title: "Run it".into(), kind: "execute".into(), parent: None, agent: None, args: None },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::Started,
            Event::Said { text: "c".into(), fresh: true },
        ]);
        let lines = log.describe();
        // The call that nobody said the end of is stopped by the end of its turn, as a good end settles it too.
        assert_eq!(lines, vec!["user: one", "said: a b", "tool stopped: Run it [execute]", "footer fine: done 1s", "user: two", "said: c", "working: -"], "{lines:?}");
    }

    #[test]
    fn a_window_that_was_there_from_the_start_takes_it_all_and_one_that_came_later_asks_once() {
        let hello = |ready| Event::Hello { who: "A".into(), cwd: "/".into(), ready, session: None };
        let mut early = Hearing::default();
        assert_eq!(early.hear(&hello(false)), Next::Take);
        assert_eq!(early.hear(&Event::Said { text: "x".into(), fresh: true }), Next::Take);
        assert_eq!(early.hear(&Event::Beat), Next::Skip);
        // One that came in the middle of it hears a part of it first: it asks, and takes nothing until the program
        // begins again.
        let mut late = Hearing::default();
        assert_eq!(late.hear(&Event::Beat), Next::Ask);
        assert_eq!(late.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Skip);
        assert_eq!(late.hear(&Event::Beat), Next::Skip);
        assert_eq!(late.hear(&Event::Reset), Next::Take);
        assert_eq!(late.hear(&hello(true)), Next::Take);
        assert_eq!(late.hear(&Event::Beat), Next::Skip);
        assert_eq!(late.hear(&Event::Said { text: "y".into(), fresh: true }), Next::Take);
    }

    #[test]
    fn a_program_that_has_not_spoken_is_not_asked_when_the_connection_comes_back() {
        let mut quiet = Hearing::default();
        assert!(!quiet.reconnected());
        let mut spoke = Hearing::default();
        spoke.hear(&Event::Hello { who: "A".into(), cwd: "/".into(), ready: false, session: None });
        assert!(spoke.reconnected());
        // What comes before the program begins again is not taken.
        assert_eq!(spoke.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Skip);
        assert_eq!(spoke.hear(&Event::Reset), Next::Take);
    }

    #[test]
    fn a_program_that_cannot_be_asked_just_now_is_asked_when_it_next_speaks() {
        let mut spoke = Hearing::default();
        spoke.hear(&Event::Hello { who: "A".into(), cwd: "/".into(), ready: false, session: None });
        assert!(spoke.reconnected());
        spoke.ask_when_it_speaks();
        // The first thing it says is the time: it is asked then, once, and takes nothing until it begins again.
        assert_eq!(spoke.hear(&Event::Login { on: false }), Next::Ask);
        assert_eq!(spoke.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Skip);
        assert_eq!(spoke.hear(&Event::Reset), Next::Take);
    }

    /// fix105: the first thing a Thread says while the adapter of its agent is put on this computer is the seconds that go by. A window that
    /// was there from the start must take them (the card says what is waited for) and must still find the beginning in what comes after; it
    /// used to take them for a part, ask the program (which was busy with the install) to say it all again, and show nothing for the wait.
    #[test]
    fn the_seconds_of_a_first_install_are_taken_before_the_beginning_and_do_not_take_its_place() {
        let preparing = |secs| Event::Preparing { who: "Claude Code".into(), secs };
        let hello = |ready| Event::Hello { who: "A".into(), cwd: "/".into(), ready, session: None };
        let mut early = Hearing::default();
        assert_eq!(early.hear(&preparing(0)), Next::Take);
        assert_eq!(early.hear(&preparing(1)), Next::Take);
        assert_eq!(early.hear(&hello(false)), Next::Take, "the beginning is still the beginning, and nothing was asked");
        assert_eq!(early.hear(&Event::Said { text: "x".into(), fresh: true }), Next::Take);
        // One that came in the middle of the conversation and hears the seconds of an install first still asks for the rest at what comes
        // after them if that is no beginning; and while it waits for the program to begin again it takes nothing, the seconds included.
        let mut late = Hearing::default();
        assert_eq!(late.hear(&preparing(0)), Next::Take);
        assert_eq!(late.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Ask);
        assert_eq!(late.hear(&preparing(2)), Next::Skip);
        assert_eq!(late.hear(&Event::Reset), Next::Take);
        // A program that has said only these seconds has spoken: it is asked when the connection comes back.
        let mut said_so = Hearing::default();
        said_so.hear(&preparing(0));
        assert!(said_so.reconnected());
    }

    #[test]
    fn the_install_names_the_agent_till_it_says_who_it_is_and_the_first_hello_ends_it() {
        let mut log = ChatLog::default();
        log.apply(Event::Preparing { who: "Claude Code".into(), secs: 0 });
        assert_eq!((log.who.as_str(), log.preparing.clone()), ("Claude Code", Some(("Claude Code".to_string(), 0))));
        log.apply(Event::Preparing { who: "Claude Code".into(), secs: 4 });
        assert_eq!(log.preparing, Some(("Claude Code".to_string(), 4)));
        // A name that the window already had (it started the Thread of that agent itself) is not taken from it.
        let mut named = ChatLog { who: "claude".into(), ..ChatLog::default() };
        named.apply(Event::Preparing { who: "Claude Code".into(), secs: 1 });
        assert_eq!(named.who, "claude");
        log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/".into(), ready: false, session: None });
        assert_eq!(log.preparing, None, "the first Hello ends the install");
    }

    /// build154, B1: the seconds of a launcher that fetches an agent with no card are told by the engine AFTER the `Hello` that began the Thread, so
    /// that `Hello` cannot end them. The answer to `initialize` does, by the `Takes` that is the first thing the engine tells after it: without it
    /// the line would stand at its last second, a count that no one updates, until the session is up.
    #[test]
    fn the_answer_to_initialize_ends_the_seconds_of_a_launcher_that_were_told_after_the_hello() {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: "Alpha Agent".into(), cwd: "/".into(), ready: false, session: None });
        log.apply(Event::Preparing { who: "Alpha Agent".into(), secs: 5 });
        assert_eq!(log.preparing, Some(("Alpha Agent".to_string(), 5)));
        log.apply(Event::Takes { image: true });
        assert_eq!(log.preparing, None);
    }

    #[test]
    fn a_sign_in_at_the_terminal_is_shown_while_it_goes_on_and_is_nothing_that_is_kept() {
        let mut log = log(vec![Event::Hello { who: "A".into(), cwd: "/".into(), ready: false, session: None }]);
        assert!(!log.login);
        log.apply(Event::Login { on: true });
        assert!(log.login);
        assert_eq!(log.describe().last().map(String::as_str), Some("signing in at the terminal"));
        log.apply(Event::Login { on: false });
        assert!(!log.login);
        assert!(log.describe().iter().all(|line| !line.contains("signing in")), "{:?}", log.describe());
        // The program ending, or beginning again, is the end of it too.
        log.apply(Event::Login { on: true });
        log.apply(Event::Over);
        assert!(!log.login);
        log.apply(Event::Login { on: true });
        log.apply(Event::Reset);
        assert!(!log.login);
    }

    #[test]
    fn a_sign_in_by_the_agent_is_shown_while_it_goes_on_with_whether_the_terminal_is_offered_and_is_nothing_that_is_kept() {
        let mut log = log(vec![Event::Hello { who: "A".into(), cwd: "/".into(), ready: false, session: None }]);
        assert_eq!(log.agent_signing, None);
        log.apply(Event::SignInByAgent { on: true, escape: true });
        assert_eq!(log.agent_signing, Some(true));
        assert_eq!(log.describe().last().map(String::as_str), Some("signing in by the agent (the terminal is offered)"));
        // Told again with no line of its own to offer, it is the same sign-in with no way out.
        log.apply(Event::SignInByAgent { on: true, escape: false });
        assert_eq!(log.agent_signing, Some(false));
        assert_eq!(log.describe().last().map(String::as_str), Some("signing in by the agent"));
        log.apply(Event::SignInByAgent { on: false, escape: false });
        assert_eq!(log.agent_signing, None);
        assert!(log.describe().iter().all(|line| !line.contains("signing in")), "{:?}", log.describe());
        // The program ending, or beginning again, is the end of it too.
        log.apply(Event::SignInByAgent { on: true, escape: true });
        log.apply(Event::Over);
        assert_eq!(log.agent_signing, None);
        log.apply(Event::SignInByAgent { on: true, escape: true });
        log.apply(Event::Reset);
        assert_eq!(log.agent_signing, None);
        // A program that tells it with no `escape` (the field has a default) is a sign-in with no way out, and it goes through the wire as JSON as every event does.
        let told = serde_json::to_value(Event::SignInByAgent { on: true, escape: true }).expect("an event is JSON");
        let mut bare = told.clone();
        bare.as_object_mut().expect("an object").remove("escape");
        let (full, bare): (Event, Event) = (serde_json::from_value(told).expect("it reads back"), serde_json::from_value(bare).expect("it reads with no escape"));
        assert!(matches!(full, Event::SignInByAgent { on: true, escape: true }), "{full:?}");
        assert!(matches!(bare, Event::SignInByAgent { on: true, escape: false }), "{bare:?}");
        // The press that answers it is a word of the window to the engine, and reads back as it was said.
        let wire = serde_json::to_string(&Input::SignInAtTerminal).expect("an input is JSON");
        assert_eq!(serde_json::from_str::<Input>(&wire).expect("it reads back"), Input::SignInAtTerminal, "{wire}");
    }

    #[test]
    fn a_beat_is_no_part_of_the_conversation() {
        let mut log = ChatLog::default();
        log.apply(Event::Beat);
        assert_eq!(log.told, 0);
        assert!(log.items.is_empty());
        let old: Event = serde_json::from_str(r#"{"t":"beat"}"#).unwrap();
        assert_eq!(old, Event::Beat);
    }

    #[test]
    fn a_tool_that_the_user_stopped_did_not_fail() {
        let log = log(vec![
            Event::ToolBegan { id: "3".into(), title: "Think hard".into(), kind: "think".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: "3".into(), title: "Think hard".into(), ok: false, details: vec![], stopped: true },
        ]);
        let Item::Tool(tool) = &log.items[0] else { panic!("{:?}", log.items) };
        assert_eq!(tool.state, ToolState::Stopped);
        assert!(log.describe()[0].starts_with("tool stopped:"), "{:?}", log.describe());
        // A window of an older kind says nothing of it, and the tool is what it was: failed.
        let old: Event = serde_json::from_str(r#"{"t":"tool_ended","id":"3","title":"x","ok":false}"#).unwrap();
        assert!(matches!(old, Event::ToolEnded { stopped: false, ok: false, .. }));
    }

    #[test]
    fn a_plan_that_is_told_again_is_one_plan_in_its_turn_and_the_next_turn_has_its_own() {
        let step = |what: &str, status| Step { what: what.to_string(), status };
        let log = log(vec![
            Event::User { text: "do it".into(), queued: false, files: vec![] },
            Event::Plan { steps: vec![step("a", StepStatus::Doing), step("b", StepStatus::Pending)] },
            said("working", true),
            Event::Plan { steps: vec![step("a", StepStatus::Done), step("b", StepStatus::Doing)] },
            // A turn ends with its footer, as every turn does (b630, `fix171`): what a plan is of is the turn between two footers, no longer
            // whatever follows the last message of the person (a message taken into a turn that goes on does not make a second card of its plan:
            // `turn_rule_tests`).
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            Event::User { text: "again".into(), queued: false, files: vec![] },
            Event::Plan { steps: vec![step("c", StepStatus::Pending)] },
        ]);
        let plans: Vec<&Item> = log.items.iter().filter(|item| matches!(item, Item::Plan(_))).collect();
        assert_eq!(plans.len(), 2, "{:?}", log.items);
        let Item::Plan(first) = plans[0] else { unreachable!() };
        assert_eq!(first[0].status, StepStatus::Done);
        assert!(log.describe().contains(&"plan 1/2".to_string()), "{:?}", log.describe());
    }

    #[test]
    fn a_question_is_waited_for_until_it_is_answered() {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
        log.apply(Event::Started);
        log.apply(Event::Working { doing: Some("Edit it".into()), secs: 0 });
        log.apply(Event::Ask {
            id: 4,
            what: AskKind::Permission,
            title: "Edit src/main.rs".into(),
            details: vec![],
            offers: vec!["Allow once".into(), "Reject".into()],
            shape: Shape::default(),
        });
        assert_eq!(log.asked().map(|ask| ask.id), Some(4));
        assert!(log.waits_for_the_user());
        log.apply(Event::Answered { id: 4, label: Some("Allow once".into()), ok: true });
        assert!(log.asked().is_none());
        assert!(!log.waits_for_the_user(), "it is at work again");
        assert!(log.describe().iter().any(|line| line.ends_with("=> Allow once")), "{:?}", log.describe());
        // An answer to what was never asked is nothing.
        log.apply(Event::Answered { id: 99, label: None, ok: false });
        assert_eq!(log.items.len(), 1);
    }

    #[test]
    fn what_waited_is_taken_up_in_the_order_it_was_said() {
        let mut log = ChatLog::default();
        log.apply(Event::User { text: "first".into(), queued: false, files: vec![] });
        log.apply(Event::Started);
        log.apply(Event::User { text: "second".into(), queued: true, files: vec![] });
        log.apply(Event::User { text: "third".into(), queued: true, files: vec![] });
        assert_eq!(log.describe()[1], "user (queued): second");
        log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        log.apply(Event::Started);
        let described = log.describe();
        assert!(described.contains(&"user: second".to_string()), "{described:?}");
        assert!(described.contains(&"user (queued): third".to_string()), "{described:?}");
    }

    #[test]
    fn a_question_told_again_is_not_asked_twice() {
        let ask = Event::Ask { id: 1, what: AskKind::Plan, title: "p".into(), details: vec![], offers: vec!["Accept".into()], shape: Shape::default() };
        let log = log(vec![ask.clone(), ask]);
        assert_eq!(log.items.len(), 1);
    }

    #[test]
    fn done_ends_the_work_and_over_ends_the_conversation() {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
        log.apply(Event::Working { doing: None, secs: 3 });
        assert!(log.working.as_ref().is_some_and(|working| working.for_how_long() >= Duration::from_secs(3)));
        log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 5 });
        assert!(log.working.is_none());
        assert!(log.waits_for_the_user());
        log.apply(Event::Over);
        assert!(log.over && !log.waits_for_the_user());
    }

    #[test]
    fn what_was_said_about_starting_is_gone_when_the_agent_is_up_and_what_went_wrong_is_not() {
        let mut log = log(vec![
            Event::Hello { who: "A".into(), cwd: "/a".into(), ready: false, session: None },
            Event::Note { text: "waiting for it".into(), bad: false },
            Event::Note { text: "it said no".into(), bad: true },
        ]);
        assert_eq!(log.describe().iter().filter(|line| line.starts_with("note")).count(), 2);
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
        let lines = log.describe();
        assert!(!lines.iter().any(|line| line.contains("waiting for it")), "{lines:?}");
        assert!(lines.iter().any(|line| line.contains("it said no")), "{lines:?}");
        // A note after that is of the conversation, and stays.
        log.apply(Event::Note { text: "later".into(), bad: false });
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
        assert!(log.describe().iter().any(|line| line.contains("later")), "{:?}", log.describe());
    }

    #[test]
    fn what_is_told_again_after_a_reset_is_all_there_is() {
        let mut log = log(vec![Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None }, said("old", true)]);
        let before = log.told;
        log.apply(Event::Reset);
        log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
        log.apply(said("new", true));
        assert_eq!(log.items, vec![Item::Said("new".to_string())]);
        assert_eq!(log.who, "A");
        assert!(log.told > before, "what changed is counted");
    }

    #[test]
    fn events_and_inputs_go_through_the_command_and_back() {
        let events = vec![
            Event::Said { text: "a \"quoted\"\nline with \u{1b} and \u{7} and Привет".into(), fresh: true },
            Event::Ask { id: 2, what: AskKind::Question, title: "t".into(), details: vec![Detail::Added("+".into()), Detail::More(3)], offers: vec!["x".into()], shape: Shape::default() },
            Event::Plan { steps: vec![Step { what: "w".into(), status: StepStatus::Doing }] },
            Event::Done { how: How::Stopped, words: "cancelled".into(), secs: 2 },
            Event::Hello { who: "A".into(), cwd: "/a".into(), ready: false, session: None },
            Event::Started,
            Event::Commands {
                items: vec![
                    Command { name: "compact".into(), about: "Free up room".into(), hint: None },
                    Command { name: "review".into(), about: String::new(), hint: Some("a branch or a commit".into()) },
                ],
            },
            Event::Settings {
                items: vec![Setting {
                    id: "model".into(),
                    name: "Model".into(),
                    category: "model".into(),
                    current: "a".into(),
                    choices: vec![Choose { value: "a".into(), name: "A".into(), note: String::new(), group: String::new() }],
                    note: String::new(),
                }],
            },
            Event::Ask {
                id: 5,
                what: AskKind::Question,
                title: "Which?".into(),
                details: vec![],
                offers: vec!["Docs".into(), "Tests".into()],
                shape: Shape {
                    head: Some("About it".into()),
                    notes: vec!["the words".into(), String::new()],
                    pick: Some(1),
                    multi: true,
                    free: Some("Other (type your own)".into()),
                    step: Some((1, 2)),
                    ways: vec!["allow_once".into(), "reject_once".into()],
                    behind: 2,
                    pictures: vec![],
                    kept: true,
                    paged: true,
                    picked: vec![1],
                    typed: Some("and more".into()),
                    files: vec!["/w/a.png".into(), "/w/b.log".into()],
                    call: None,
                    path: Some("/w/src/a.rs".into()),
                    plan: Some("# Plan\n\n1. Look\n2. Change".into()),
                    secret: true,
                    sign_in: true,
                    later: true,
                    fewest: 2,
                },
            },
            Event::Over,
            Event::Login { on: true },
            Event::Login { on: false },
            Event::Suggestion { text: Some("Now add a test for the empty case".into()) },
            Event::Suggestion { text: None },
            Event::Failure {
                failure: Failure {
                    id: "inc-1".into(),
                    revision: 2,
                    kind: FailureKind::Limit,
                    error: true,
                    title: "Rate limit reached for this hour".into(),
                    details: "429 Too Many Requests\nresets at 17:00".into(),
                    actions: vec![FailureAction::Retry, FailureAction::NewSession],
                },
            },
            Event::Recommended { values: vec![("model".into(), "sonnet".into())] },
            Event::Efforts { table: vec![ModelEfforts { model: "opus".into(), values: vec!["low".into(), "high".into(), "max".into()], recommended: "high".into() }] },
            Event::Later { id: 7, count: 2, title: "Which environment?".into() },
            Event::LaterGone { id: 7 },
        ];
        let key = test_key();
        for event in events {
            let written = event_command(&key, &event);
            assert!(written.starts_with("\x1b]7700;") && written.ends_with('\x07'));
            // Nothing in it can end the command early, or start another.
            let inside = &written[2..written.len() - 1];
            assert!(!inside.contains('\x1b') && !inside.contains('\x07') && !inside.contains('\n'), "{written:?}");
            // What a window takes out of it, with the key of the pane, is the event.
            let json = open(inside.strip_prefix("7700;").unwrap(), &key).expect("the key of the pane opens it");
            assert_eq!(serde_json::from_str::<Event>(json).unwrap(), event);
        }
        for input in [
            Input::Say { text: "hello\nthere".into(), files: vec![] },
            Input::Answer { ask: 3, choice: Some(1) },
            Input::Answer { ask: 3, choice: None },
            Input::Pick { ask: 3, chosen: vec![0, 2], text: Some("and more".into()) },
            Input::Reply { ask: 3, text: "mine".into() },
            Input::Set { id: "model".into(), value: "a".into() },
            Input::Cancel,
            Input::Resend,
            Input::Note { text: "Handed off to Codex".into() },
            Input::Step { ask: 3, to: 1, chosen: vec![0, 2], text: Some("and more".into()) },
            Input::Step { ask: 3, to: 0, chosen: vec![], text: None },
            Input::Attach { ask: 3, files: vec!["/p/a b.txt".into(), "/p/\u{e9}.png".into()] },
            Input::Attach { ask: 3, files: vec![] },
            Input::OpenLater { ask: 7 },
            Input::SendNowStopping { at: 1, text: "go first".into() },
            Input::StopWaiting,
            Input::Undone { files: vec!["a.rs".into(), "b/c.rs".into()], more: 4 },
            Input::Undone { files: Vec::new(), more: 0 },
            Input::RestartAgent,
            Input::Approval { value: Some("always-ask".into()), name: "Supervised".into(), picked: false },
            Input::Approval { value: Some("yolo".into()), name: "Full access".into(), picked: true },
            Input::Approval { value: None, name: String::new(), picked: false },
        ] {
            let written = input_command(&input);
            let json = written.strip_prefix("\x1b]7701;").and_then(|rest| rest.strip_suffix('\x07')).unwrap();
            assert_eq!(serde_json::from_str::<Input>(json).unwrap(), input);
        }
    }

    #[test]
    fn a_plain_question_is_told_as_it_was_before_there_were_shapes() {
        let plain = Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "t".into(),
            details: vec![],
            offers: vec!["Allow".into()],
            shape: Shape::default(),
        };
        let written = serde_json::to_string(&plain).unwrap();
        assert!(!written.contains("shape"), "{written}");
        assert_eq!(serde_json::from_str::<Event>(&written).unwrap(), plain);
    }

    #[test]
    fn what_a_newer_program_adds_is_not_a_reason_to_fail() {
        // Fields that are not there are what they were before they existed.
        let user: Event = serde_json::from_str(r#"{"t":"user","text":"hi"}"#).unwrap();
        assert_eq!(user, Event::User { text: "hi".into(), queued: false, files: vec![] });
        // An agent that says nothing of being ready is ready.
        let hello: Event = serde_json::from_str(r#"{"t":"hello","who":"A","cwd":"/"}"#).unwrap();
        assert_eq!(hello, Event::Hello { who: "A".into(), cwd: "/".into(), ready: true, session: None });
        assert!(serde_json::from_str::<Event>(r#"{"t":"something_new"}"#).is_err());
    }

    #[test]
    fn what_waits_can_be_taken_back_by_its_place() {
        let queued = |text: &str| Event::User { text: text.into(), queued: true, files: vec![] };
        let mut chat = log(vec![Event::User { text: "one".into(), queued: false, files: vec![] }, queued("two"), queued("three"), queued("four")]);
        assert_eq!((chat.queue_place(1), chat.queue_place(2), chat.queue_place(3)), (0, 1, 2));
        chat.apply(Event::Unqueued { at: 1 });
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): two", "user (queued): four"]);
        assert_eq!(chat.queue_place(2), 1, "what was behind it moves up");
        // A place where nothing waits is nothing, and what the agent took up is not what waits.
        chat.apply(Event::Unqueued { at: 5 });
        assert_eq!(chat.items.len(), 3);
        chat.apply(Event::Unqueued { at: 0 });
        chat.apply(Event::Unqueued { at: 0 });
        chat.apply(Event::Unqueued { at: 0 });
        assert_eq!(chat.describe(), vec!["user: one"]);
        assert_eq!(chat.told, 9, "each of them is something that was told");
    }

    /// The places of a swap as the window packs them for `spent`.
    fn swap_of(from: usize, to: usize) -> usize {
        ChatLog::QUEUE_SWAP_TAG + ((from << 12) | to)
    }

    fn waiting_four() -> ChatLog {
        let queued = |text: &str| Event::User { text: text.into(), queued: true, files: vec![] };
        log(vec![Event::User { text: "one".into(), queued: false, files: vec![] }, queued("two"), queued("three"), queued("four")])
    }

    #[test]
    fn the_word_of_a_swap_that_the_program_refused_is_not_the_next_word_of_its_own_that_is_dropped() {
        let mut chat = waiting_four();
        // The window swaps the first two that wait, and the program, which does the same, says so: the rows are as the window left them, and the word is used up.
        chat.spent(swap_of(0, 1));
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): three", "user (queued): two", "user (queued): four"]);
        chat.apply(Event::QueueMoved { from: 0, to: 1 });
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): three", "user (queued): two", "user (queued): four"], "told twice, made once");
        // It swaps the last two, and the program refuses (one of them is not there for it): no word comes. What it says next is its own, and is made.
        chat.spent(swap_of(1, 2));
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): three", "user (queued): four", "user (queued): two"]);
        chat.apply(Event::QueueMoved { from: 1, to: 0 });
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): four", "user (queued): three", "user (queued): two"], "the program's own word is made");
    }

    #[test]
    fn a_swap_that_the_window_could_not_make_is_not_counted_as_made_and_the_word_of_the_program_is() {
        let mut chat = waiting_four();
        // Three wait; there is no fifth to swap with. Nothing was done, so the word that the program says of it, if it says one, is what does it.
        chat.spent(swap_of(0, 5));
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): two", "user (queued): three", "user (queued): four"]);
        chat.apply(Event::QueueMoved { from: 0, to: 2 });
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): four", "user (queued): three", "user (queued): two"]);
    }

    #[test]
    fn the_word_of_a_take_back_that_the_program_refused_is_not_the_next_word_of_its_own_that_is_dropped() {
        let mut chat = waiting_four();
        // The window takes back the one at place 1, and the program says so: the row is gone already, and the word is used up.
        chat.spent(ChatLog::UNQUEUE_TAG + 1);
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): two", "user (queued): four"]);
        chat.apply(Event::Unqueued { at: 1 });
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): two", "user (queued): four"], "told twice, made once");
        // It takes back the one at place 1 again, and the program refuses (that one is not there for it): no word comes. What it says next is its
        // own (it took up the first that waits), and is made.
        chat.spent(ChatLog::UNQUEUE_TAG + 1);
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): two"]);
        chat.apply(Event::Unqueued { at: 0 });
        assert_eq!(chat.describe(), vec!["user: one"], "the program's own word is made");
    }

    #[test]
    fn the_word_of_a_take_back_names_the_place_that_the_message_had_in_the_programs_queue_by_then() {
        let mut chat = waiting_four();
        // The window takes back the last of three. Before the program heard it, it took up the first (its own word, which is made) and so the last
        // stood at place 1 of its queue when it took it back: that word is the window's own, and is used up.
        chat.spent(ChatLog::UNQUEUE_TAG + 2);
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): two", "user (queued): three"]);
        chat.apply(Event::Unqueued { at: 0 });
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): three"], "the program's own word is made");
        chat.apply(Event::Unqueued { at: 1 });
        assert_eq!(chat.describe(), vec!["user: one", "user (queued): three"], "and the word of the window's own is not made twice");
    }

    #[test]
    fn only_the_last_turn_that_did_not_end_well_can_be_tried_again() {
        let ready = Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None };
        let user = |text: &str| Event::User { text: text.into(), queued: false, files: vec!["/a/b.png".into()] };
        let done = |how| Event::Done { how, words: "x".into(), secs: 1 };
        let mut chat = log(vec![ready.clone(), user("fix it"), Event::Started, said("working", true), done(How::Failed)]);
        assert_eq!(chat.retry(), Some(Retry { row: 2, text: "fix it".into(), files: vec!["/a/b.png".into()] }));
        // It is tried again by saying it again, which is a turn of its own: the one that failed is not the last now.
        chat.apply(user("fix it"));
        chat.apply(Event::Started);
        assert_eq!(chat.retry(), None, "it is at work");
        chat.apply(done(How::Fine));
        assert_eq!(chat.retry(), None, "it went well");
        chat.apply(user("and more"));
        chat.apply(Event::Started);
        chat.apply(done(How::Stopped));
        assert_eq!(chat.retry().map(|retry| (retry.row, retry.text)), Some((6, "and more".to_string())), "{:?}", chat.describe());
        // A message that waits for its turn means it was not the end of it.
        chat.apply(Event::User { text: "next".into(), queued: true, files: vec![] });
        assert_eq!(chat.retry(), None, "something waits");
        chat.apply(Event::Unqueued { at: 0 });
        assert!(chat.retry().is_some());
        chat.apply(Event::Over);
        assert_eq!(chat.retry(), None, "nothing can be said to it now");
        // A footer with no message of the user before it (a conversation that was gone back to) has nothing to say again.
        assert_eq!(log(vec![ready, done(How::Failed)]).retry(), None);
    }

    /// A key as a server makes them, for the tests that need one that is known.
    fn test_key() -> Token {
        Token::parse("00112233445566778899aabbccddeeff").expect("a key")
    }

    #[test]
    fn a_frame_is_heard_only_with_the_key_of_the_pane_it_came_from() {
        let (mine, other) = (test_key(), Token::parse("ffeeddccbbaa99887766554433221100").unwrap());
        let json = r#"{"t":"hello","who":"Claude","cwd":"~","ready":true}"#;
        let frame = |key: &str| format!("{key};{json}");
        // The right key opens it, and what is opened is the JSON, whole, even where it holds a semicolon.
        assert_eq!(open(&frame(mine.reveal()), &mine), Some(json));
        assert_eq!(open(&format!("{};a;b", mine.reveal()), &mine), Some("a;b"));
        // No key (what a file that holds a conversation says, and what an older `cursio acp` wrote), a wrong one, the key of
        // another pane, one that is only a part of the key or goes on after it, and nothing after it: none of them is a frame.
        for forged in [
            json.to_string(),
            frame(""),
            frame("1"),
            frame("0000000000000000000000000000000"),
            frame("00112233445566778899aabbccddeeff00"),
            frame(other.reveal()),
            frame(&mine.reveal().to_uppercase()),
            mine.reveal().to_string(),
            format!(";{json}"),
        ] {
            assert_eq!(open(&forged, &mine), None, "{forged}");
        }
        assert_eq!(open(&frame(mine.reveal()), &other), None, "the key of one pane does not open another's");
    }

    #[test]
    fn a_key_is_32_hex_digits_that_nobody_can_guess_and_that_is_never_shown() {
        let (first, second) = (Token::make().expect("random numbers"), Token::make().expect("random numbers"));
        assert!(first.is_whole() && second.is_whole());
        assert_ne!(first, second, "each pane has a key of its own");
        assert_eq!(Token::parse(first.reveal()), Some(first.clone()));
        // What an older Cursio put in the variable is no key, nor is anything else that is not made as a key is.
        for word in ["1", "", "true", "0011", "00112233445566778899AABBCCDDEEFF", "00112233445566778899aabbccddeeg0", "00112233445566778899aabbccddeeff "] {
            assert_eq!(Token::parse(word), None, "{word:?}");
        }
        // A reply that says a word that is not a key is read (the connection does not break for it), and is not a key.
        let said: Token = serde_json::from_str("\"1\"").unwrap();
        assert!(!said.is_whole());
        assert_eq!(serde_json::to_string(&test_key()).unwrap(), "\"00112233445566778899aabbccddeeff\"");
        // Whatever formats it, for a log, a report or an error, leaves the key out.
        let shown = format!("{:?} {:#?} {:?}", first, first, Some(&first));
        assert!(!shown.contains(first.reveal()) && !shown.contains(&first.reveal()[..8]), "{shown}");
    }

    #[test]
    fn a_program_has_a_key_only_where_its_pane_was_given_one() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(known, _)| *known == name).map(|(_, value)| value.to_string())
        };
        assert_eq!(token_in(env(&[("CURSIO_CHAT", "00112233445566778899aabbccddeeff")])), Some(test_key()));
        // A pane that is not one that was started to run `cursio acp` has no variable: it keeps its own screen, whatever else it has.
        assert_eq!(token_in(env(&[])), None);
        assert_eq!(token_in(env(&[("CURSIO_PANE", "3"), ("CURSIO_SOCK", "/tmp/c.sock")])), None);
        // The old word is no key on any path, so a pane that an older server started says nothing of a conversation.
        assert_eq!(token_in(env(&[("CURSIO_CHAT", "1")])), None);
        assert_eq!(token_in(env(&[("CURSIO_CHAT", ""), ("CURSIO_PANE", "3")])), None);
    }

    #[test]
    fn taking_back_what_waits_goes_through_the_command_and_back() {
        let event = Event::Unqueued { at: 2 };
        let written = event_command(&test_key(), &event);
        let json = written.strip_prefix("\x1b]7700;00112233445566778899aabbccddeeff;").and_then(|rest| rest.strip_suffix('\x07')).unwrap();
        assert_eq!(serde_json::from_str::<Event>(json).unwrap(), event);
        let input = Input::Unqueue { at: 1, text: "mine\nand more".into() };
        let written = input_command(&input);
        let json = written.strip_prefix("\x1b]7701;").and_then(|rest| rest.strip_suffix('\x07')).unwrap();
        assert!(!json.contains('\n') && !json.contains('\x1b') && !json.contains('\x07'), "{json:?}");
        assert_eq!(serde_json::from_str::<Input>(json).unwrap(), input);
    }

    #[test]
    fn over_is_recognised_without_parsing_every_frame() {
        let over = serde_json::to_string(&Event::Over).unwrap();
        assert_eq!(over, r#"{"t":"over"}"#);
        assert!(is_over(&over));
        for other in [
            "",
            r#"{"t":"beat"}"#,
            r#"{"t":"hello","who":"Claude","cwd":"~","ready":true}"#,
            r#"{"t":"said","text":"{\"t\":\"over\"}","fresh":true}"#,
            r#"{"t":"over","extra":1}"#,
            r#" {"t":"over"}"#,
            r#"{"t":"over"} "#,
        ] {
            assert!(!is_over(other), "{other}");
        }
    }

    #[test]
    fn put_notes_survive_hello_ready_and_user_event_strips_restart_prelude() {
        let mut log = ChatLog::default();
        log.put(Item::User { text: "turn one".into(), queued: false, files: Vec::new() });
        log.put(Item::Note { text: crate::chat_restart::RESTART_NOTE.into(), bad: false });
        log.apply(Event::Note { text: "waiting for the program".into(), bad: false });
        log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: Some("s2".into()) });
        assert_eq!(
            log.items,
            vec![
                Item::User { text: "turn one".into(), queued: false, files: Vec::new() },
                Item::Note { text: crate::chat_restart::RESTART_NOTE.into(), bad: false },
            ]
        );
        let prompt = crate::chat_restart::restart_prompt("# Handoff brief\n\n## Goal\n\n> turn one\n\n## Where it stopped\n\n> ok\n", Some("turn two"));
        log.apply(Event::User { text: prompt, queued: false, files: Vec::new() });
        assert_eq!(log.items.last(), Some(&Item::User { text: "turn two".into(), queued: false, files: Vec::new() }));
    }

    #[test]
    fn old_and_new_ask_frames_round_trip_with_and_without_pictures() {
        #[derive(Debug, Default, PartialEq, Deserialize)]
        struct OldShape {
            #[serde(default)]
            head: Option<String>,
            #[serde(default)]
            notes: Vec<String>,
        }
        #[derive(Debug, PartialEq, Deserialize)]
        #[serde(tag = "t", rename_all = "snake_case")]
        enum OldEvent {
            Ask {
                id: u32,
                what: AskKind,
                title: String,
                #[serde(default)]
                details: Vec<Detail>,
                offers: Vec<String>,
                #[serde(default)]
                shape: OldShape,
            },
        }

        let old_json = r#"{"t":"ask","id":7,"what":"question","title":"Pick one","offers":["A","B"],"shape":{"head":"UI"}}"#;
        let parsed: Event = serde_json::from_str(old_json).expect("old frame without pictures parses");
        match &parsed {
            Event::Ask { id, what, title, offers, shape, .. } => {
                assert_eq!((*id, *what, title.as_str()), (7, AskKind::Question, "Pick one"));
                assert_eq!(offers, &["A", "B"]);
                assert_eq!(shape.head.as_deref(), Some("UI"));
                assert!(shape.pictures.is_empty());
            }
            other => panic!("unexpected event: {other:?}"),
        }
        assert!(Shape::default().is_plain());

        let picture = AskPicture {
            alt: "Option A".into(),
            uri: "file:///tmp/a.png".into(),
            data_uri: Some("data:image/png;base64,iVBORw0KGgo=".into()),
        };
        let shaped = Shape { head: Some("UI".into()), pictures: vec![picture.clone()], ..Shape::default() };
        assert!(!shaped.is_plain());
        let new_event = Event::Ask {
            id: 9,
            what: AskKind::Question,
            title: "Pick one".into(),
            details: vec![],
            offers: vec!["A".into(), "B".into()],
            shape: shaped,
        };
        let new_json = serde_json::to_string(&new_event).expect("new frame serializes");
        assert_eq!(serde_json::from_str::<Event>(&new_json).expect("new frame round-trips"), new_event);
        let old_parsed: OldEvent = serde_json::from_str(&new_json).expect("old reader skips unknown pictures field");
        assert_eq!(
            old_parsed,
            OldEvent::Ask {
                id: 9,
                what: AskKind::Question,
                title: "Pick one".into(),
                details: vec![],
                offers: vec!["A".into(), "B".into()],
                shape: OldShape { head: Some("UI".into()), notes: vec![] },
            }
        );
    }

    /// The question `step` of a set of three, as the program tells it: the same ask (`id` 4), with the words of that question and what was
    /// kept of it.
    fn of_a_set(step: usize, title: &str, picked: Vec<usize>, typed: Option<&str>) -> Event {
        Event::Ask {
            id: 4,
            what: AskKind::Question,
            title: title.into(),
            details: vec![],
            offers: vec!["Yes".into(), "No".into()],
            shape: Shape { step: Some((step, 3)), kept: true, picked, typed: typed.map(str::to_string), ..Shape::default() },
        }
    }

    #[test]
    fn a_question_told_again_at_another_step_is_the_same_ask_with_the_words_of_that_step() {
        let mut log = log(vec![of_a_set(0, "One?", vec![], None), of_a_set(1, "Two?", vec![], None)]);
        assert_eq!(log.items.len(), 1, "one ask for the whole set");
        let ask = log.asked().expect("it waits");
        assert_eq!((ask.title.as_str(), ask.shape.step), ("Two?", Some((1, 3))));
        // Going back tells the first again, with what was kept of it.
        log.apply(of_a_set(0, "One?", vec![1], Some("and words")));
        assert_eq!(log.items.len(), 1);
        let ask = log.asked().expect("it still waits");
        assert_eq!((ask.title.as_str(), ask.shape.step, ask.shape.picked.as_slice(), ask.shape.typed.as_deref()), ("One?", Some((0, 3)), &[1][..], Some("and words")));
        // It is answered once, as a whole, and what is told of it after that changes nothing.
        log.apply(Event::Answered { id: 4, label: Some("Yes".into()), ok: true });
        assert!(log.asked().is_none());
        log.apply(of_a_set(2, "Three?", vec![], None));
        assert_eq!(log.items.len(), 1);
        assert!(matches!(&log.items[0], Item::Ask(ask) if ask.title == "One?" && ask.answer.is_some()));
    }

    #[test]
    fn what_is_told_again_of_the_same_step_changes_the_ones_behind_it_and_no_more() {
        let again = |behind: usize| match of_a_set(1, "Two?", vec![], None) {
            Event::Ask { id, what, title, details, offers, shape } => Event::Ask { id, what, title, details, offers, shape: Shape { behind, ..shape } },
            other => other,
        };
        let log = log(vec![of_a_set(1, "Two?", vec![], None), again(2)]);
        let ask = log.asked().expect("it waits");
        assert_eq!((ask.shape.behind, ask.shape.step, ask.shape.kept), (2, Some((1, 3)), true));
    }

    #[test]
    fn an_ask_from_before_the_pager_reads_as_it_did_and_says_nothing_of_it() {
        let old = r#"{"t":"ask","id":7,"what":"question","title":"Which?","offers":["A","B"],"shape":{"step":[1,2],"free":"Other"}}"#;
        let Event::Ask { shape, .. } = serde_json::from_str::<Event>(old).expect("a frame from before the pager parses") else { panic!("an ask") };
        assert_eq!((shape.step, shape.kept, shape.picked.is_empty(), shape.typed), (Some((1, 2)), false, true, None));
        // And a question that does not page says nothing of paging when it is told: an older window reads it as it always did.
        let told = serde_json::to_string(&Event::Ask { id: 7, what: AskKind::Question, title: "Which?".into(), details: vec![], offers: vec!["A".into()], shape: Shape { step: Some((0, 2)), ..Shape::default() } }).unwrap();
        assert!(!told.contains("kept") && !told.contains("picked") && !told.contains("typed"), "{told}");
        let paged = serde_json::to_string(&of_a_set(1, "Two?", vec![0], Some("words"))).unwrap();
        assert!(paged.contains("\"kept\":true") && paged.contains("\"picked\":[0]") && paged.contains("\"typed\":\"words\""), "{paged}");
    }
}

// ---- a turn that is tried again --------------------------------------------------------------------------------------------------

/// How an item of the log is shown where a turn that did not end well was tried again (`Try again`). Saying the message once more
/// is the agent's own turn, and it tells it as a message of its own, so the log has a question for each try (the transcript the agent
/// keeps has them too, and what counts the questions to rewind a Thread must find them where they are). What a person reads is one
/// question and what became of it: the log is as it was told, and this is how it is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Fold {
    /// A row of its own, as it is.
    #[default]
    Plain,
    /// The question of a try after the first: no row, and what comes of it goes under the question that was asked first.
    Again,
    /// The end of a try that failed and was tried again, when it is not the last of those: no line of its own, the last of them counts them.
    Earlier,
    /// The end of the last try that failed and was tried again: the one line that says how many tries failed (this many) before the one that
    /// goes on under it.
    Failures(usize),
}

/// Whether the question at `at` says again the one at `before`, which is the one before it that is not queued: the same words and the same
/// files, and the turn that `before` began did not end well (it failed or was stopped), with nothing between its end and `at` but what the
/// window adds (a note, a checkpoint, a card of what the turn did in git). The same words after an answer that was good, or after an undo, are a new question.
fn said_again(items: &[Item], before: usize, at: usize) -> bool {
    let (Some(Item::User { text, files, queued: false }), Some(Item::User { text: again, files: again_files, queued: false })) = (items.get(before), items.get(at)) else {
        return false;
    };
    if text != again || files != again_files {
        return false;
    }
    let between = &items[before + 1..at];
    let Some(end) = between.iter().rposition(|item| matches!(item, Item::Footer { .. })) else {
        return false;
    };
    matches!(between[end], Item::Footer { how: How::Failed | How::Stopped, .. })
        && between[end + 1..].iter().all(|item| matches!(item, Item::Note { .. } | Item::Report { .. } | Item::Checkpoint { .. } | Item::Failure(_) | Item::Git(_) | Item::Help(_)))
}

/// How each item of `items` is shown, as `Fold` says. A chain of tries is the questions that say again the one before them: its first
/// is a row, the others are `Again`, and the ends of the tries that failed and were tried again are folded into the last of them.
pub fn folds(items: &[Item]) -> Vec<Fold> {
    let mut folds = vec![Fold::Plain; items.len()];
    let asked: Vec<usize> = items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).map(|(at, _)| at).collect();
    // The ends of the tries of one question that failed and were tried again, in the order they came.
    let mut failed: Vec<usize> = Vec::new();
    for pair in asked.windows(2) {
        let (before, at) = (pair[0], pair[1]);
        if said_again(items, before, at) {
            folds[at] = Fold::Again;
            // The end of the turn that is tried again is the last footer before the question that tries it: a stop is no failure to count.
            let end = items[before + 1..at].iter().rposition(|item| matches!(item, Item::Footer { .. })).map(|end| before + 1 + end);
            if let Some(end) = end.filter(|&end| matches!(items[end], Item::Footer { how: How::Failed, .. })) {
                failed.push(end);
            }
        } else {
            seal(&mut folds, &mut failed);
        }
    }
    seal(&mut folds, &mut failed);
    folds
}

/// The ends of the tries that failed, of one question, are folded into the last of them.
fn seal(folds: &mut [Fold], failed: &mut Vec<usize>) {
    if let Some((&last, earlier)) = failed.split_last() {
        for &end in earlier {
            folds[end] = Fold::Earlier;
        }
        folds[last] = Fold::Failures(failed.len());
    }
    failed.clear();
}

/// The place of the question that began the tries of the one at `at` (a question that is not queued): `at` itself where it is no try after
/// the first. What is set from a question on (`chat_ui`) is set from here, so that the ends of the tries before it are folded again.
pub fn first_try(items: &[Item], mut at: usize) -> usize {
    while let Some(before) = items[..at.min(items.len())].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })) {
        if !said_again(items, before, at) {
            break;
        }
        at = before;
    }
    at
}

#[cfg(test)]
mod tries {
    use super::*;

    fn ask(text: &str) -> Event {
        Event::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn done(how: How) -> Event {
        Event::Done { how, words: "it failed: ECONNRESET".into(), secs: 1 }
    }

    fn up() -> Event {
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
    }

    fn log(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    /// How many rows of questions a person reads: those of the log that are not said again.
    fn questions(log: &ChatLog) -> usize {
        log.items.iter().zip(folds(&log.items)).filter(|(item, fold)| matches!(item, Item::User { .. }) && *fold != Fold::Again).count()
    }

    #[test]
    fn three_tries_of_one_question_are_one_question_row_and_the_failures_before_the_last_are_counted() {
        let log = log(vec![
            up(),
            ask("Fix the build"),
            done(How::Failed),
            ask("Fix the build"),
            done(How::Failed),
            ask("Fix the build"),
            done(How::Failed),
        ]);
        // The log is as it was told: a question for each try, which is what the agent counts.
        assert_eq!(log.items.iter().filter(|item| matches!(item, Item::User { .. })).count(), 3);
        // What is read is one question, the ends of the two tries that went before are one line, and the last try keeps its own error.
        assert_eq!(questions(&log), 1);
        assert_eq!(folds(&log.items), vec![Fold::Plain, Fold::Earlier, Fold::Again, Fold::Failures(2), Fold::Again, Fold::Plain]);
        assert_eq!(log.describe().iter().filter(|line| line.starts_with("user:")).count(), 1, "{:?}", log.describe());
        assert_eq!(log.describe().iter().filter(|line| line.starts_with("again:")).count(), 2, "{:?}", log.describe());
        assert_eq!(
            log.describe(),
            vec![
                "user: Fix the build",
                "footer failed: it failed: ECONNRESET 1s [earlier]",
                "again: Fix the build",
                "footer failed: it failed: ECONNRESET 1s [failed 2x]",
                "again: Fix the build",
                "footer failed: it failed: ECONNRESET 1s",
            ]
        );
        // The last try is still the one that Try again is for, and it is at the end of the log where it was.
        assert_eq!(log.retry().map(|retry| retry.row), Some(5));
    }

    #[test]
    fn a_try_that_went_well_ends_the_chain_and_the_one_failure_before_it_is_counted_once() {
        let log = log(vec![up(), ask("Fix the build"), done(How::Failed), ask("Fix the build"), Event::Said { text: "Done".into(), fresh: true }, done(How::Fine)]);
        assert_eq!(folds(&log.items), vec![Fold::Plain, Fold::Failures(1), Fold::Again, Fold::Plain, Fold::Plain]);
        assert_eq!(questions(&log), 1);
        // The same words after that answer are a new question, with a row of its own.
        let mut log = log;
        log.apply(ask("Fix the build"));
        log.apply(done(How::Fine));
        assert_eq!(questions(&log), 2);
        assert_eq!(folds(&log.items)[5..], [Fold::Plain, Fold::Plain]);
    }

    #[test]
    fn a_question_that_is_not_the_same_one_said_again_has_a_row_of_its_own() {
        // Other words.
        let other = log(vec![up(), ask("Fix the build"), done(How::Failed), ask("Fix the tests"), done(How::Failed)]);
        assert_eq!(questions(&other), 2);
        assert!(folds(&other.items).iter().all(|fold| *fold == Fold::Plain));
        // The same words with other files.
        let mut files = log(vec![up(), ask("Look at this"), done(How::Failed)]);
        files.apply(Event::User { text: "Look at this".into(), queued: false, files: vec!["a.png".into()] });
        files.apply(done(How::Fine));
        assert_eq!(questions(&files), 2);
        // The same words after an answer that was good.
        let good = log(vec![up(), ask("Fix the build"), done(How::Fine), ask("Fix the build"), done(How::Fine)]);
        assert_eq!(questions(&good), 2);
        // After a turn that never ended (it has no footer: the program went away), nobody knows that it failed.
        let cut = log(vec![up(), ask("Fix the build"), Event::Said { text: "Looking".into(), fresh: true }, ask("Fix the build")]);
        assert_eq!(questions(&cut), 2);
        // After an undo of what the failed turn changed: the person began again.
        let mut undone = log(vec![up(), ask("Fix the build"), done(How::Failed)]);
        undone.items.push(Item::Undone { turn: 1, scope: String::new(), again: false, words: "Undid it".into(), root: String::new(), around: None });
        undone.apply(ask("Fix the build"));
        assert_eq!(questions(&undone), 2);
    }

    #[test]
    fn a_turn_that_was_stopped_and_said_again_is_one_question_and_a_stop_is_no_failure_to_count() {
        let log = log(vec![up(), ask("Fix the build"), done(How::Stopped), ask("Fix the build"), done(How::Fine)]);
        assert_eq!(questions(&log), 1);
        assert_eq!(folds(&log.items), vec![Fold::Plain, Fold::Plain, Fold::Again, Fold::Plain]);
        // A stop between two failures is not counted, and the failures are.
        let mixed = log_of_tries(&[How::Failed, How::Stopped, How::Failed, How::Fine]);
        assert_eq!(folds(&mixed.items).iter().filter(|fold| matches!(fold, Fold::Earlier | Fold::Failures(_))).count(), 2);
        assert!(folds(&mixed.items).contains(&Fold::Failures(2)));
    }

    /// A question tried as many times as the ends say.
    fn log_of_tries(ends: &[How]) -> ChatLog {
        let mut events = vec![up()];
        for how in ends {
            events.push(ask("Fix the build"));
            events.push(done(*how));
        }
        log(events)
    }

    #[test]
    fn the_tries_of_a_question_are_found_from_any_of_them_back_to_the_first() {
        let log = log_of_tries(&[How::Failed, How::Failed, How::Failed]);
        assert_eq!(first_try(&log.items, 4), 0);
        assert_eq!(first_try(&log.items, 2), 0);
        assert_eq!(first_try(&log.items, 0), 0);
        // A question after a good answer begins its own tries.
        let after = log_of_tries(&[How::Fine, How::Failed, How::Failed]);
        assert_eq!(first_try(&after.items, 4), 2);
        assert_eq!(first_try(&after.items, 2), 2);
        // The list is set from the first try, so that the ends of the tries before are folded again when another comes.
        let before = folds(&log_of_tries(&[How::Failed, How::Failed]).items);
        let now = folds(&log.items);
        assert_eq!(before, vec![Fold::Plain, Fold::Failures(1), Fold::Again, Fold::Plain]);
        assert_eq!(now[..4], [Fold::Plain, Fold::Earlier, Fold::Again, Fold::Failures(2)], "the end of the second try was the newest error a moment ago");
    }

    #[test]
    fn what_the_window_adds_between_two_tries_does_not_make_them_two_questions() {
        let mut log = log(vec![up(), ask("Fix the build"), done(How::Failed)]);
        log.apply(Event::Note { text: "Not sent: reconnecting.".into(), bad: true });
        log.apply(Event::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files: 0 });
        log.apply(ask("Fix the build"));
        assert_eq!(questions(&log), 1);
    }
}
