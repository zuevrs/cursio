//! The rail: a slim glass pill at the edge of the screen, with a tile for
//! every agent, and a card for the one that was picked. This is what it
//! shows and where it goes, without a window in sight; the windows are in
//! `rail_ui` and `panel`.
//!
//! Cursio began as that pill (a small thing that tells you an agent needs you),
//! and it is back as part of the terminal: the agents are the panes that run
//! one, wherever they are, and the card answers them without a trip to the
//! window.

use crate::menu::Menu;
use crate::summon::Frame;
use crate::wire::{AgentState, Subagent};
use unicode_segmentation::UnicodeSegmentation;

// What stands behind the row of details of a card: the model, what the session cost and what the turn did.
pub mod details;
// The reply a person has begun in a card and not sent, kept apart from the card's field (`rail_ui::replies` holds the store).
pub mod draft;
pub mod hand_over;
pub mod peek;
pub mod plate;
pub mod pull;
// What words typed on a card are to the agent: a message, the answer it asks in words, or no answer at all to a choice.
pub mod words;

/// How an agent is, as the rail shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Working,
    /// It asks the user for something.
    Waiting,
    Done,
    Error,
    /// It runs, and has said nothing.
    Idle,
}

impl Look {
    pub fn of(state: AgentState) -> Look {
        match state {
            AgentState::Working => Look::Working,
            AgentState::Waiting => Look::Waiting,
            AgentState::Done => Look::Done,
            AgentState::Error => Look::Error,
        }
    }

    /// How the agent says it is, as the model (`activity`) takes it: none is an agent that runs and has said nothing.
    pub fn state(self) -> Option<AgentState> {
        match self {
            Look::Working => Some(AgentState::Working),
            Look::Waiting => Some(AgentState::Waiting),
            Look::Done => Some(AgentState::Done),
            Look::Error => Some(AgentState::Error),
            Look::Idle => None,
        }
    }

    /// The word for how it stands, which every place says it with (`activity::state_word`).
    pub fn word(self) -> &'static str {
        crate::activity::state_word(self.state())
    }

    /// Lower is more pressing: what asks, then what failed, then what finished (the rail keeps what finished until it is seen, so it is
    /// unread), and then what carries on. It is the one order of every list of agents (`activity::rank`): the Board, the dots of the
    /// tabs, the Sessions panel, the notifications and the jump key say it the same way.
    pub fn urgency(self) -> u8 {
        crate::activity::rank(self.state(), self == Look::Done)
    }
}

/// Whether the failure that an agent stands at is a limit of its plan (`accounts::is_rate_limit_error` of what it said): it will end by itself, or
/// another agent gets round it, so it is no broken thing. It stays a failure for every count, order and notice (its look is still `Error`);
/// only how it is DRAWN says wait (`mark::Status::Limit`, the amber dot and ring, and the head's `Limit`), not broken.
pub fn stopped_at_limit(look: Look, message: Option<&str>) -> bool {
    look == Look::Error && message.is_some_and(crate::accounts::is_rate_limit_error)
}

/// What a place that SAYS how an agent failed says of it: the sentence that the table of causes has for what it knows (`The service is busy`), which is the one the foot of the agent's Thread says,
/// and the agent's own words as it said them where the table has none. `Agent::message` keeps the words as they were said (the amber of a limit and the time it lifts at are read from them), so
/// this is for what is shown, and one failure is told in one voice by the foot, the head's card, the Board and the rail.
pub fn failure_words(look: Look, said: &str) -> std::borrow::Cow<'_, str> {
    if look != Look::Error {
        return std::borrow::Cow::Borrowed(said);
    }
    crate::chat_states::known_failure_line(said).map_or(std::borrow::Cow::Borrowed(said), std::borrow::Cow::Owned)
}

/// How an agent shows where the queue of asks (`waiting::Queue`) has a say: the dot of its tab. An ask in the queue is the "needs you"
/// look, whatever word the agent has for itself (a chat's ask and omp's dialog are not the hook's word), and an ask that was answered a
/// moment ago is not shown as one while the agent still says "waiting": it is at work. The rule of what needs the person is
/// `waiting::Standing::needs_you`; this only says what it looks like.
pub fn look_by_queue(says: Look, standing: Option<&crate::waiting::Standing>) -> Look {
    match standing {
        Some(standing) if standing.needs_you() => Look::Waiting,
        Some(_) if says == Look::Waiting => Look::Working,
        _ => says,
    }
}

/// Why Cursio cannot tell how an agent is from what the agent says: it says
/// nothing, and the look is made out from its screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    /// Nothing of Cursio's is in its settings: a click puts it there.
    SetUp(crate::welcome::Agent),
    /// It is set up, and this one began before it was: it says how it is
    /// from its next start.
    Restart(crate::welcome::Agent),
}

impl Silence {
    pub fn agent(self) -> crate::welcome::Agent {
        match self {
            Silence::SetUp(agent) | Silence::Restart(agent) => agent,
        }
    }
}

/// Why an agent that has said nothing is silent, when that is for the user to
/// put right: nothing of Cursio's is in its settings, or it is and the agent
/// is at work without saying so, which is how one that began before them is.
pub fn silence_of(agent: crate::welcome::Agent, standing: &crate::welcome::Standing, seen: bool) -> Option<Silence> {
    if standing.can_set_up() {
        Some(Silence::SetUp(agent))
    } else if *standing == crate::welcome::Standing::Done && seen {
        Some(Silence::Restart(agent))
    } else {
        None
    }
}

/// Which agent: the machine it is on (`None` for this Mac) and its pane.
pub type Key = (Option<String>, u32);

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub key: Key,
    /// What it is: Claude Code, Codex.
    pub name: String,
    /// The seat it has in a rig of the config (`builder`, of `review`): what
    /// it is there for, which tells it from the others of its kind.
    pub seat: Option<String>,
    /// Where it works: the name the user gave the tab, or the folder; for a
    /// seat, the rig.
    pub place: Option<String>,
    pub look: Look,
    /// What it said with its state: what it asks, what it did, what failed.
    pub message: Option<String>,
    /// What it was asked to do.
    pub task: Option<String>,
    /// The steps it took last.
    pub activity: Option<String>,
    /// How long it has been this way.
    pub for_secs: u64,
    /// The look was made out from the screen; the agent did not say it.
    pub guessed: bool,
    /// Why the agent says nothing, when that is a thing to be put right.
    pub silence: Option<Silence>,
    /// The helpers it started (subagents), those at work and those that are
    /// done with this turn.
    pub subagents: Vec<Subagent>,
    /// What the user marked its pane with.
    pub mark: crate::mark::Mark,
    /// Set for an agent that was not started in a pane of Cursio: where it is, and how it can be gone back to. It has
    /// no pane to answer in, so it has no reply, no Stop and no Open.
    pub outside: Option<Outside>,
    /// Set for the one entry that stands for a computer that cannot be reached: it is no agent, and has no pane.
    pub gone: Option<Gone>,
    /// What its Thread runs on, in the agent's own words (`Sonnet 5.5 \u{b7} high`), where the Thread knows it (`family::how_words`). Nothing is made up for an
    /// agent in a terminal, whose screen says what it says and no more.
    pub how: Option<String>,
    /// How far the plan of the turn that goes on has come, as (steps done, steps in all), where the agent's Thread has one at work
    /// (`ChatLog::progress`). An agent in a terminal has no Thread and says none: its screen says what it says.
    pub plan: Option<(usize, usize)>,
}

/// The pane number of the entry of a computer that cannot be reached: no pane has it (the panes a window asked for are
/// counted up from nothing, the ones a server started from 2^20), and it is below the numbers of the agents that run
/// outside Cursio, which are not to be clicked as panes are.
pub const UNREACHABLE: u32 = 0x7fff_ffff;

/// Whether a pane number on the rail is the entry of a list and not of an agent: the runs of the schedules (`runs_inbox::ENTRY`) and what happened while away
/// (`while_away::AWAY`). Their cards list rows (`Card::runs`), have no reply to write and no pane to answer in.
pub fn is_list(pane: u32) -> bool {
    pane == crate::runs_inbox::ENTRY || pane == crate::while_away::AWAY
}

/// What the rail says of a computer that cannot be reached, in place of the agents it had (which may have finished,
/// may have asked for something, may be where they were: nobody here knows, and a row that says "Needs you" for what
/// may have been answered an hour ago is worse than none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    /// How long ago it last answered, in seconds; none when it never has since Cursio started.
    pub last_seen_secs: Option<u64>,
    /// How many agents it had then, and how many of them waited for the user.
    pub agents: usize,
    pub waiting: usize,
    /// Why, in a line, when ssh said.
    pub why: Option<String>,
    /// No waiting mends it: a person has to do something, and Cursio does not try again until it is told to.
    pub stuck: bool,
}

impl Gone {
    /// `last seen 4m ago` (`just now` inside a minute), or that it has not been reached.
    pub fn seen_words(&self) -> String {
        match self.last_seen_secs {
            Some(secs) => tr_f!("last seen {}", crate::elapsed::ago(secs)),
            None => tr!("not reached yet").to_string(),
        }
    }

    /// What the card says: what it had, why it is not heard from, and what Cursio does about it. The line of why is cut in its words to what
    /// the card's `SAID_LINES` lines have room for, so that its end, the exit of the command that failed, is on the card: the card's own
    /// ellipsis would take the end of it.
    pub fn words(&self) -> String {
        let had = match (self.agents, self.waiting) {
            (0, _) => tr!("It had no agents then").to_string(),
            (many, 0) => tr_n!(many, "It had {n} agent then", "It had {n} agents then"),
            (1, _) => tr!("It had 1 agent then, and it waited for you").to_string(),
            (many, waiting) => tr_n!(many, "It had {n} agent then, {waiting} of them waiting for you", "It had {n} agents then, {waiting} of them waiting for you", waiting = waiting),
        };
        let seen = if self.last_seen_secs.is_some() { had } else { tr!("Nothing is known of it yet").to_string() };
        let then = if self.stuck { tr!("Cursio waits for you to put that right") } else { tr!("Cursio asks again by itself") };
        match &self.why {
            Some(why) => {
                // A Computer that waits for a person gives the `short` of its need as the why: it is said as the chip says it, with a capital and in the window's language.
                let why = match crate::remote::Needs::of_short(why) {
                    Some(needs) => needs.title(),
                    None => why.as_str(),
                };
                let said = |why: &str| format!("{seen}. {why}. {then}.");
                // What is left of the room after the words round the line of why.
                let room = SAID_ROOM.saturating_sub(said("").chars().count());
                said(&why_on_the_card(why, room))
            }
            None => format!("{seen}. {then}."),
        }
    }
}

/// What a line of why ends in when the command that failed ended with a code (`shell::watching::why_of` puts it there): ` (exit 255)`.
const EXIT_OPENS: &str = " (exit ";

/// The exit that ends a line of why, with the blank before it; none when the line does not end in one.
fn exit_of(why: &str) -> Option<&str> {
    let exit = &why[why.rfind(EXIT_OPENS)?..];
    let code = exit.strip_prefix(EXIT_OPENS)?.strip_suffix(')')?;
    code.parse::<i32>().ok().map(|_| exit)
}

/// A line of why for the card, which has `room` letters for it. A line that is longer and ends in an exit loses words from before the exit
/// (cut where a whole cluster ends, and marked), and the exit stays: it is the one thing in the line that a person looks for. Any other
/// line is as it was.
fn why_on_the_card(why: &str, room: usize) -> String {
    let Some(exit) = exit_of(why) else { return why.to_string() };
    let kept = exit.chars().count();
    if why.chars().count() <= room || room <= kept {
        return why.to_string();
    }
    // One letter of the room is the mark of the cut.
    let words = crate::graphemes::head(&why[..why.len() - exit.len()], room - kept - 1);
    format!("{}\u{2026}{exit}", words.trim_end())
}

/// What an agent that runs outside Cursio has that one in a pane has not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outside {
    /// The app that holds its terminal: `iTerm`, `Cursor`, `ssh`.
    pub host: String,
    /// The folder it works in, whole.
    pub cwd: Option<String>,
    /// The command that goes back to its session in a tab of Cursio, when the session is known and the agent is one
    /// that can be gone back to.
    pub resume: Option<String>,
    /// At work, and without a word for this long (in seconds): it is shown as quiet, and dimmed.
    pub quiet_secs: Option<u64>,
}

impl Agent {
    /// The helpers it reported for itself, which the card lists with the panes under it in its one list (`kin_of`). The server notes a pane that it
    /// began as a helper too (`pane-N`), and that pane has its row among the panes under the slot: it is there once, not twice.
    pub fn helpers(&self) -> Vec<&Subagent> {
        self.subagents.iter().filter(|sub| !is_kid_note(&self.key, sub)).collect()
    }

    /// How many helpers it has at work, the number on the foot of its tile: the subagents it told of that have not ended and the panes it began that
    /// are at work. A pane that is under it is counted as the pane it is, once (its note is not a helper, see `helpers`): a tile that has one dot
    /// has no other sign of what works under it.
    pub fn helpers_at_work(&self) -> usize {
        let panes = SLOTS.with(|slots| slots.borrow().kids.get(&self.key).map_or(0, |rows| rows.iter().filter(|row| row.look == Look::Working).count()));
        self.helpers().iter().filter(|sub| !sub.done).count() + panes
    }

    pub fn machine(&self) -> Option<&str> {
        self.key.0.as_deref()
    }

    /// The entry that stands for a computer that cannot be reached.
    pub fn is_gone(&self) -> bool {
        self.gone.is_some()
    }

    /// How it stands, as the one mark of its tile. What finished or failed stays on the rail until it is seen, so it is news; an agent that is muted does not pull the rail open, and carries none.
    pub fn mark(&self) -> Option<crate::mark::Status> {
        if self.is_muted() { None } else { crate::notify::marks::status_of(self.look, true) }
    }

    /// Whether the agent's pane sleeps or is being brought back (`tab_rest.rs`), where how it stands says nothing that asks for the person: an agent that finished and was let go of stands at `Done` or
    /// `Idle`, and that is not what it is now. A list of tabs asks this and decides for itself whether a result of the pane is still unseen (`mark::Sleep::unless_unseen`); the rail asks `sleeping`.
    pub fn rests(&self) -> Option<crate::mark::Sleep> {
        sleep_of(&self.key).filter(|_| self.gone.is_none() && matches!(self.look, Look::Done | Look::Idle))
    }

    /// `rests`, as the rail says it. A result that nobody has seen is news and is said instead of the sleep (`mark::Sleep::unless_unseen`), on the tile, in the head of the card and in the rows under it
    /// alike: the crescent comes back when the person has seen it, or when the result is one that does not pull the rail open (muted). What finished stays on the rail until it is seen, so every `Done` here is unseen.
    pub fn sleeping(&self) -> Option<crate::mark::Sleep> {
        crate::mark::Sleep::unless_unseen(self.rests(), self.mark())
    }

    /// What the tile's state says in words: an entry for a computer that is away is not "Idle", and an agent that sleeps is not "Done".
    pub fn word(&self) -> &'static str {
        if self.gone.is_some() {
            tr!("Unreachable")
        } else if let Some(sleep) = self.sleeping() {
            sleep.word()
        } else {
            self.look.word()
        }
    }

    /// `word()`, and when it is the bare `Needs you` and the window knows why the pane waits for the person (`reason.rs`), the why after it, within
    /// `most` characters: `Needs you: a password`. The head of the card says the word and has the why as its tip (`rail_ui::worded_in_head`), so only the
    /// tests that ask whether the window knows the why read the whole phrase.
    #[cfg(test)]
    pub fn told_word(&self, most: usize) -> String {
        crate::reason::told(self.word(), reason_of(&self.key), most)
    }

    /// What it is called in the rail: its seat, else what it is.
    pub fn title(&self) -> &str {
        crate::tabs::non_empty(self.seat.as_deref())
            .or_else(|| crate::tabs::non_empty(Some(self.name.as_str())))
            .unwrap_or(tr!("Agent"))
    }

    pub fn monogram(&self) -> String {
        monogram(self.title())
    }

    /// The colour it is told by: the one that was chosen, else its kind's own; and whether anything was chosen for its pane, which
    /// is a filled tile however the agent icons are set.
    pub fn tint(&self) -> crate::widgets::Tint {
        crate::widgets::Tint {
            rgb: self.mark.tint_rgb().unwrap_or_else(|| crate::mark::auto_rgb(&self.name)),
            chosen: !self.mark.is_empty(),
        }
    }

    /// The logo of the program it is, when it is one that is known.
    pub fn logo(&self) -> Option<&'static str> {
        crate::mark::auto_logo(&self.name)
    }

    /// Whether this agent slot is pinned to the top of the rail.
    pub fn is_pinned(&self) -> bool {
        is_pinned(&self.key)
    }

    /// Whether this agent slot is muted (suppressing attention pulse/auto-popup and sorting last).
    pub fn is_muted(&self) -> bool {
        is_muted(&self.key)
    }

    /// Builder helper to mark this agent slot as pinned or unpinned.
    #[cfg(test)]
    pub fn pinned(self, pinned: bool) -> Self {
        set_pinned(&self.key, pinned);
        self
    }

    /// Builder helper to mark this agent slot as muted or unmuted.
    #[cfg(test)]
    pub fn muted(self, muted: bool) -> Self {
        set_muted(&self.key, muted);
        self
    }

    /// Session cost in USD reported for this slot, when known.
    pub fn cost_usd(&self) -> Option<f64> {
        cost_usd(&self.key)
    }

    /// Formatted session cost badge text (e.g. `$0.04`), when known.
    pub fn cost_words(&self) -> Option<String> {
        self.cost_usd().and_then(format_cost_usd)
    }

    /// Builder helper to attach a session cost in USD to this slot.
    #[cfg(test)]
    pub fn with_cost_usd(self, amount: f64) -> Self {
        set_cost_usd(&self.key, Some(amount));
        self
    }

    /// Latest reply or activity text recorded for this slot.
    pub fn last_reply(&self) -> Option<String> {
        last_reply(&self.key)
    }

    /// Up to 2 clean lines of the slot's latest reply or activity snippet.
    pub fn last_reply_lines(&self) -> Vec<String> {
        self.last_reply().map(|text| last_reply_snippet(&text)).unwrap_or_default()
    }

    /// Builder helper to attach a latest reply or activity snippet to this slot.
    #[cfg(test)]
    pub fn with_last_reply(self, text: impl Into<String>) -> Self {
        set_last_reply(&self.key, Some(text.into()));
        self
    }

    /// What the agent does and how it stands, in the model's words (`activity::View`): the one place the rail, the Board, the
    /// tabs, the Sessions panel and the notifications get their words for it. `look` and `message` are what the caller takes
    /// the agent to be and to have said (a tab's dot has the queue of asks say the last word on whether it asks). A failure is worded as the
    /// Thread's own table of causes words it (`failure_words`), so that the head's card and the foot of the Thread tell it the same way.
    pub fn say_with<R>(&self, look: Look, message: Option<&str>, say: impl FnOnce(&crate::activity::View) -> R) -> R {
        let held = doing_of(&self.key);
        let told = message.map(|said| failure_words(look, said));
        let view = crate::activity::View {
            state: look.state(),
            doing: held.as_ref().map(|(doing, _)| doing),
            message: told.as_deref(),
            quiet: std::time::Duration::from_secs(held.as_ref().map_or(0, |(_, quiet)| *quiet)),
        };
        say(&view)
    }

    /// The same, with the agent's own look and what it said.
    pub fn say<R>(&self, say: impl FnOnce(&crate::activity::View) -> R) -> R {
        self.say_with(self.look, self.message.as_deref(), say)
    }

    /// Builder helper to attach what the agent does to this slot.
    #[cfg(test)]
    pub fn with_doing(self, doing: crate::activity::Doing, quiet: u64) -> Self {
        set_doing(&self.key, Some((doing, quiet)));
        self
    }
}

/// What the window knows of the limit that a pane's agent stands at when it took the pane up with the agent at that stop already (Cursio was started again, or the computer was found again): how long
/// the agent has stood there is not known (`Terminal::status_found`), so a row never counts the wait down from the moment the window found it (`limit_mark::words_of`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LimitFound {
    /// When the limit resets (Unix seconds), as the window's table of waits kept it for the Thread of this pane and for no other Thread (`LimitWait::resets_at`); none where the table has none for it
    /// (it was never noted, or its reset came while the window was closed): the row says no time then.
    pub resets_at: Option<i64>,
}

#[derive(Default)]
struct SlotControls {
    pinned: std::collections::HashSet<Key>,
    muted: std::collections::HashSet<Key>,
    cost_usd: std::collections::HashMap<Key, f64>,
    last_reply: std::collections::HashMap<Key, String>,
    /// What each agent does, as the window last found out, and how many seconds it was since the agent said a word.
    doing: std::collections::HashMap<Key, (crate::activity::Doing, u64)>,
    /// A number that is another when what an agent does, or whether that is still known (`activity::Doing::lapse`), changed: the rail
    /// is drawn again for it, since it is in no `Agent`.
    doings: u64,
    /// How far the program in each pane says it has got, in whole percent, where it says a number (`progress.rs`): a number that is
    /// another counts in `doings` as well.
    progress: std::collections::HashMap<Key, u8>,
    /// How the slots are put in order: the person's to choose, in the head of a card.
    sort: SortMode,
    /// The pane that began each pane, where one did: the window says so whenever it looks at its panes.
    parents: std::collections::HashMap<Key, Key>,
    /// The slots whose card lists the panes that stand under them.
    open: std::collections::HashSet<Key>,
    /// The panes that stand under each slot, as the last `set_family` found them: the card lists them, and the tile
    /// shows a dot for each.
    kids: std::collections::HashMap<Key, Vec<Agent>>,
    /// Why each pane waits for the person, where the window knows (`reason.rs`, `set_reason`): a reason that is another counts in `doings` as well.
    reason: std::collections::HashMap<Key, crate::reason::Reason>,
    /// Which panes sleep or are being brought back (`tab_rest.rs`, `set_sleep`): the tile wears a crescent and the head of the card says it. A change counts in `doings` as well.
    sleep: std::collections::HashMap<Key, crate::mark::Sleep>,
    /// The panes that the window found at the stop of a limit when it took them up, and what it kept of when that limit ends (`set_limit_found`). A change counts in `doings` as well.
    limit_found: std::collections::HashMap<Key, LimitFound>,
    /// The Thread each pane is in, as the session its agent has told (`Terminal::session`), where it has told one: what a reply that is written in the card is kept for, besides the
    /// pane (`draft::Target`). It is in no `Agent`, as the cost is not.
    thread: std::collections::HashMap<Key, String>,
    /// The slots whose card has its details open (`toggle_details`): the model, what the session cost and what the turn did, which the card keeps behind a row of their own.
    details: std::collections::HashSet<Key>,
}

thread_local! {
    static SLOTS: std::cell::RefCell<SlotControls> = std::cell::RefCell::new(SlotControls::default());
}

/// Whether the slot at `key` is pinned.
pub fn is_pinned(key: &Key) -> bool {
    SLOTS.with(|slots| slots.borrow().pinned.contains(key))
}

/// Whether the slot at `key` is muted.
pub fn is_muted(key: &Key) -> bool {
    SLOTS.with(|slots| slots.borrow().muted.contains(key))
}

/// Sets whether the slot at `key` is pinned.
pub fn set_pinned(key: &Key, pinned: bool) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        if pinned {
            slots.pinned.insert(key.clone());
        } else {
            slots.pinned.remove(key);
        }
    });
}

/// Sets whether the slot at `key` is muted.
pub fn set_muted(key: &Key, muted: bool) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        if muted {
            slots.muted.insert(key.clone());
        } else {
            slots.muted.remove(key);
        }
    });
}

/// Toggles the pinned state for `key` and returns the new state.
pub fn toggle_pin(key: &Key) -> bool {
    let next = !is_pinned(key);
    set_pinned(key, next);
    next
}

/// Toggles the muted state for `key` and returns the new state.
pub fn toggle_mute(key: &Key) -> bool {
    let next = !is_muted(key);
    set_muted(key, next);
    next
}

/// Session cost in USD for `key`, when known.
pub fn cost_usd(key: &Key) -> Option<f64> {
    SLOTS.with(|slots| slots.borrow().cost_usd.get(key).copied())
}

/// What a session's `chat::Cost` is in US dollars: its amount when it is a positive number and its currency is `USD` (in any
/// case) or not given, and `None` for any other currency.
pub fn dollars_of(cost: &crate::chat::Cost) -> Option<f64> {
    let currency = cost.currency.trim();
    (cost.amount.is_finite() && cost.amount > 0.0 && (currency.is_empty() || currency.eq_ignore_ascii_case("USD"))).then_some(cost.amount)
}

/// Sets the session cost in USD for `key`.
pub fn set_cost_usd(key: &Key, amount: Option<f64>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        match amount.filter(|v| v.is_finite() && *v > 0.0) {
            Some(v) => {
                slots.cost_usd.insert(key.clone(), v);
            }
            None => {
                slots.cost_usd.remove(key);
            }
        }
    });
}

/// Formats a session cost in USD as a compact badge string (`$0.04`, `<$0.01`).
pub fn format_cost_usd(amount: f64) -> Option<String> {
    crate::chat::Cost::dollars(amount)
}

/// Latest reply or activity snippet recorded for `key`.
pub fn last_reply(key: &Key) -> Option<String> {
    SLOTS.with(|slots| slots.borrow().last_reply.get(key).cloned())
}

/// Sets the latest reply or activity snippet for `key`.
pub fn set_last_reply(key: &Key, text: Option<String>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let snippet = text.as_deref().map(last_reply_snippet).unwrap_or_default();
        if snippet.is_empty() {
            slots.last_reply.remove(key);
        } else {
            slots.last_reply.insert(key.clone(), snippet.join("\n"));
        }
    });
}

/// What the agent at `key` does, as the window last found out (see `Agent::say`), and how long it was since it said a word.
pub fn doing_of(key: &Key) -> Option<(crate::activity::Doing, u64)> {
    SLOTS.with(|slots| slots.borrow().doing.get(key).cloned())
}

/// Sets what the agent at `key` does, and how many seconds it was since it said a word; none forgets it.
pub fn set_doing(key: &Key, doing: Option<(crate::activity::Doing, u64)>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        match doing {
            Some(new) => {
                // What was said only in the seconds that have passed is not news; that it is no longer known (the lapse) is.
                let known = |(doing, quiet): &(crate::activity::Doing, u64)| doing.lapse.is_none_or(|lapse| *quiet < u64::from(lapse));
                let news = slots.doing.get(key).is_none_or(|old| old.0 != new.0 || known(old) != known(&new));
                slots.doings += u64::from(news);
                slots.doing.insert(key.clone(), new);
            }
            None => {
                let removed = slots.doing.remove(key).is_some();
                slots.doings += u64::from(removed);
            }
        }
    });
}

/// A number that is another when what any agent does changed (see `set_doing`), or how far its program says it has got (`set_progress`).
pub fn doings_version() -> u64 {
    SLOTS.with(|slots| slots.borrow().doings)
}

/// How far the program of the pane at `key` says it has got (`OSC 9;4`), in whole percent: none for a program that says no number.
pub fn progress_of(key: &Key) -> Option<u8> {
    SLOTS.with(|slots| slots.borrow().progress.get(key).copied())
}

/// Sets how far the program of the pane at `key` says it has got; none forgets it. A number that is another is news: the rail is drawn again.
pub fn set_progress(key: &Key, percent: Option<u8>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let before = match percent {
            Some(percent) => slots.progress.insert(key.clone(), percent),
            None => slots.progress.remove(key),
        };
        slots.doings += u64::from(before != percent);
    });
}

/// Why the pane at `key` waits for the person, where the window knows (`reason::pick`): none for a pane that waits for nobody and for one whose
/// reason is not known.
pub fn reason_of(key: &Key) -> Option<crate::reason::Reason> {
    SLOTS.with(|slots| slots.borrow().reason.get(key).copied())
}

/// Sets why the pane at `key` waits for the person; none forgets it. A reason that is another is news: the rail and the rows of the tabs are
/// drawn again for it, since it is in no `Agent`.
pub fn set_reason(key: &Key, reason: Option<crate::reason::Reason>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let before = match reason {
            Some(reason) => slots.reason.insert(key.clone(), reason),
            None => slots.reason.remove(key),
        };
        slots.doings += u64::from(before != reason);
    });
}

/// Whether the pane at `key` sleeps or is being brought back (`tab_rest.rs`): none for one that is up and for one the window knows nothing of.
pub fn sleep_of(key: &Key) -> Option<crate::mark::Sleep> {
    SLOTS.with(|slots| slots.borrow().sleep.get(key).copied())
}

/// Sets whether the pane at `key` sleeps; none forgets it. A change is news: the rail is drawn again for it, since it is in no `Agent`.
pub fn set_sleep(key: &Key, sleep: Option<crate::mark::Sleep>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let before = match sleep {
            Some(sleep) => slots.sleep.insert(key.clone(), sleep),
            None => slots.sleep.remove(key),
        };
        slots.doings += u64::from(before != sleep);
    });
}

/// What the window knows of the limit that the pane at `key` was found at when it was taken up (`set_limit_found`): none for a pane that was not found at one, which is counted from its stop as it was.
pub fn limit_found(key: &Key) -> Option<LimitFound> {
    SLOTS.with(|slots| slots.borrow().limit_found.get(key).copied())
}

/// Sets what the window knows of the limit that the pane at `key` was found at; none forgets it. A change is news: the rail is drawn again for it, since it is in no `Agent`.
pub fn set_limit_found(key: &Key, found: Option<LimitFound>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let before = match found {
            Some(found) => slots.limit_found.insert(key.clone(), found),
            None => slots.limit_found.remove(key),
        };
        slots.doings += u64::from(before != found);
    });
}

/// Extracts up to 2 clean, non-empty lines from the end of an agent's latest reply or output tail.
pub fn last_reply_snippet(text: &str) -> Vec<String> {
    let mut tail: Vec<String> = text
        .lines()
        .rev()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(2)
        .map(|line| {
            // A line of up to 96 letters is shown whole (one more than the cut, which the ellipsis would only take the place of); a longer one ends at the last whole
            // cluster within 95 letters, never inside a flag, a family of emoji or a letter with its accents.
            if line.chars().nth(96).is_none() { line.to_string() } else { format!("{}\u{2026}", crate::graphemes::head(line, 95)) }
        })
        .collect();
    tail.reverse();
    tail
}

/// Clears all per-slot pin, mute, cost, and reply metadata on the current thread.
#[cfg(test)]
pub fn clear_slot_controls() {
    SLOTS.with(|slots| *slots.borrow_mut() = SlotControls::default());
}

/// Clears per-slot metadata for a single `key`.
#[cfg(test)]
pub fn reset_slot(key: &Key) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        slots.pinned.remove(key);
        slots.muted.remove(key);
        slots.cost_usd.remove(key);
        slots.last_reply.remove(key);
        slots.doing.remove(key);
        slots.progress.remove(key);
        slots.sleep.remove(key);
        slots.limit_found.remove(key);
        slots.parents.remove(key);
        slots.open.remove(key);
        slots.thread.remove(key);
        slots.details.remove(key);
    });
}

/// Retains only slot metadata for panes in `live` on `machine`, pruning closed panes.
pub fn retain_machine_slots(machine: Option<&str>, live: &std::collections::HashSet<u32>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let keep = |key: &Key| key.0.as_deref() != machine || live.contains(&key.1);
        slots.pinned.retain(keep);
        slots.muted.retain(keep);
        slots.cost_usd.retain(|key, _| keep(key));
        slots.last_reply.retain(|key, _| keep(key));
        slots.doing.retain(|key, _| keep(key));
        slots.progress.retain(|key, _| keep(key));
        slots.reason.retain(|key, _| keep(key));
        slots.sleep.retain(|key, _| keep(key));
        slots.limit_found.retain(|key, _| keep(key));
        slots.thread.retain(|key, _| keep(key));
        slots.details.retain(keep);
        // A pane that began another and is closed leaves the other without a parent: it is a slot of its own again.
        slots.parents.retain(|child, parent| keep(child) && keep(parent));
        slots.open.retain(keep);
        slots.kids.retain(|head, _| keep(head));
    });
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod slot_prune_tests {
    use super::*;

    #[test]
    fn retain_machine_slots_prunes_closed_panes_and_set_last_reply_bounds_stored_text() {
        clear_slot_controls();
        let live_key: Key = (None, 1);
        let dead_key: Key = (None, 2);
        let remote_key: Key = (Some("remote".to_string()), 2);

        set_pinned(&live_key, true);
        set_pinned(&dead_key, true);
        set_muted(&dead_key, true);
        set_cost_usd(&dead_key, Some(1.25));
        let huge = format!("prelude\n{}\n{}", "a".repeat(200), "b".repeat(200));
        set_last_reply(&live_key, Some(huge));
        set_last_reply(&dead_key, Some("gone soon".to_string()));
        set_last_reply(&remote_key, Some("still on remote".to_string()));

        let stored = last_reply(&live_key).expect("stored reply");
        assert!(stored.chars().count() <= 200, "stored reply must be bounded: {}", stored.len());

        let live: std::collections::HashSet<u32> = [1u32].into_iter().collect();
        retain_machine_slots(None, &live);

        assert!(is_pinned(&live_key));
        assert!(last_reply(&live_key).is_some());
        assert!(!is_pinned(&dead_key));
        assert!(!is_muted(&dead_key));
        assert_eq!(cost_usd(&dead_key), None);
        assert_eq!(last_reply(&dead_key), None);
        assert_eq!(last_reply(&remote_key).as_deref(), Some("still on remote"));
        clear_slot_controls();
    }

    #[test]
    fn what_was_found_at_a_limit_goes_with_its_pane_and_never_to_the_same_number_on_another_computer() {
        clear_slot_controls();
        let (gone, kept, remote): (Key, Key, Key) = ((None, 2), (None, 1), (Some("remote".to_string()), 2));
        let found = LimitFound { resets_at: Some(1_800_003_000) };
        for key in [&gone, &kept, &remote] {
            set_limit_found(key, Some(found));
        }
        assert_eq!(limit_found(&kept), Some(found));

        let live: std::collections::HashSet<u32> = [1u32].into_iter().collect();
        retain_machine_slots(None, &live);
        assert_eq!(limit_found(&gone), None, "a closed pane leaves nothing for the pane that is given its number");
        assert_eq!(limit_found(&kept), Some(found));
        assert_eq!(limit_found(&remote), Some(found), "pane 2 of another computer is not this computer's pane 2");

        // A pane that is no longer at a limit is told none, and the window forgets it was found.
        set_limit_found(&kept, None);
        assert_eq!(limit_found(&kept), None);
        clear_slot_controls();
    }
}

/// The first `count` letters of `text` as a person counts them: each is a whole cluster, so that a family of emoji, a flag or a letter
/// with its accents is never left with a part of itself. `graphemes::head` counts `char`s and leaves nothing of a cluster that is longer
/// than its count, which an initial must not do: a name that begins with one is told by it.
pub(crate) fn letters(text: &str, count: usize) -> &str {
    match text.grapheme_indices(true).nth(count) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

/// `letters` in capitals: the first `char` of each as a capital (the first one of what its capital is made of, as ß is S), and what joins
/// it (an accent, a joiner, a skin tone) as it was.
fn capitals(letters: &str) -> String {
    letters
        .graphemes(true)
        .flat_map(|letter| {
            let mut chars = letter.chars();
            let first = chars.next().and_then(|ch| ch.to_uppercase().next());
            first.into_iter().chain(chars)
        })
        .collect()
}

/// Two letters to tell an agent by in a small tile: the initials of two
/// words, else the first two letters. Always capitals (a small lower-case letter is a smudge in the tile of a
/// tab) and never more than two (a letter that capitals make several of, as ß is SS, still counts as one). A letter is a whole
/// cluster: a name that begins with a flag or a family of emoji is told by all of it.
pub fn monogram(name: &str) -> String {
    let mut words = name.split_whitespace();
    match (words.next(), words.next()) {
        (None, _) => "?".to_string(),
        (Some(first), Some(second)) => capitals(letters(first, 1)) + &capitals(letters(second, 1)),
        (Some(one), None) => capitals(letters(one, 2)),
    }
}

/// The short words that tell computers apart on the tiles of the rail, one for each of `machines` in the order given:
/// two letters where they are enough (the initials of two words, else the first two letters), more of the name when two
/// computers would be called the same, and a number after the first three letters when even that is not enough. Always
/// capitals, as a monogram is, and never more than four letters (a letter is a whole cluster, as the monogram's is).
pub fn host_labels(machines: &[&str]) -> Vec<String> {
    fn label(name: &str, level: usize) -> String {
        let parts: Vec<&str> = name.split(|ch: char| !ch.is_alphanumeric()).filter(|part| !part.is_empty()).collect();
        let short: String = if level == 0 && parts.len() >= 2 {
            parts.iter().take(2).map(|part| letters(part, 1)).collect()
        } else {
            letters(&parts.concat(), level + 2).to_string()
        };
        match short.to_uppercase() {
            capitals if capitals.is_empty() => "?".to_string(),
            capitals => capitals,
        }
    }
    let unique = |labels: &[String]| labels.iter().enumerate().all(|(at, one)| !labels[..at].contains(one));
    for level in 0..=2 {
        let labels: Vec<String> = machines.iter().map(|name| label(name, level)).collect();
        if unique(&labels) {
            return labels;
        }
    }
    // The same four letters at the start: told apart by their place in the list.
    machines
        .iter()
        .enumerate()
        .map(|(at, name)| {
            format!("{}{}", letters(&label(name, 1), 3), at + 1)
        })
        .collect()
}

/// For each agent, the chip that says which computer it is on: none for one on this Mac, and none for the entry of a
/// computer that cannot be reached (it is the computer itself, and its tile says the name).
pub fn host_chips(agents: &[Agent]) -> Vec<Option<String>> {
    let mut machines: Vec<&str> = Vec::new();
    for agent in agents.iter().filter(|agent| !agent.is_gone()) {
        if let Some(machine) = agent.machine()
            && !machines.contains(&machine)
        {
            machines.push(machine);
        }
    }
    let labels = host_labels(&machines);
    agents
        .iter()
        .map(|agent| {
            let machine = agent.machine().filter(|_| !agent.is_gone())?;
            machines.iter().position(|one| *one == machine).map(|at| labels[at].clone())
        })
        .collect()
}

/// How full a limit is, as the colour of its figure says: from three in four it warns (and earlier, when it is being used
/// faster than its time passes), and from nine in ten it is in danger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Danger,
}

impl Level {
    pub fn of(part: &crate::limits::Part) -> Level {
        if part.percent >= 90 {
            Level::Danger
        } else if part.percent >= 75 || part.pace == crate::limits::Pace::Over {
            Level::Warn
        } else {
            Level::Ok
        }
    }
}

/// What a line of the bubble is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipTone {
    /// The first line of a tile that cannot be reached: the sentence in the ink of a title, with no dot before it (its tile has none at the corner).
    Plain,
    /// What it was asked, and where it is.
    Quiet,
    /// The first line, the one sentence of who it is and how the agent stands: the words are in the ink of a title and a dot before them is in the colour
    /// that the tile's own dot has for that (build161 item 4, as the landing's tip is `● Cursio needs you`).
    State(Look),
    /// How full its limit is, in the colour of the limit's bar.
    Limit(Level),
}

/// A line of the bubble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TipLine {
    pub words: String,
    pub tone: TipTone,
}

/// What the bubble says, and whose tile it is beside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tip {
    pub key: Key,
    pub lines: Vec<TipLine>,
    /// The key that opens the tile's card (`⌃⌥1`), as a small cap at the end of the first line; none where the tile has no key that works.
    pub chip: Option<String>,
}

/// The limit that is told of an agent first, with its name: the 5 hours' window, else the week's, else the month's (Codex on Free and Go tells one in the week's place).
fn told_first(said: &crate::limits::Said) -> Option<(&'static str, &crate::limits::Part)> {
    said.five
        .as_ref()
        .map(|part| ("5 h", part))
        .or_else(|| said.week.as_ref().map(|part| (tr!("Week"), part)))
        .or_else(|| said.month.as_ref().map(|part| (tr!("Month"), part)))
}

/// The most letters of a name that the sentence at the head of the bubble holds. What a person called a seat or a pane can be anything, and the end of
/// the sentence (`needs you`) is what is read, so the name is cut whole at this (an ellipsis in the last of its places) and the words after it stay.
const TIP_NAME_MOST: usize = 24;

/// The sentence at the head of the bubble: who it is and how it stands, in words that read on from the name (`Codex needs you`, `Claude Code is
/// working`, `Gemini CLI is done`, `omp is idle`, `Codex failed`, and `is unreachable` for the entry of a computer that cannot be reached). It is
/// the landing's `Cursio needs you` and it replaced `Codex · Needs you 2m` (build161 item 4, his A586 and A614); how long it has stood so is on the
/// line of where it is.
pub fn tip_sentence(agent: &Agent) -> String {
    let name = agent.title();
    let name = if name.chars().count() > TIP_NAME_MOST {
        format!("{}\u{2026}", crate::graphemes::head(name, TIP_NAME_MOST - 1))
    } else {
        name.to_string()
    };
    if agent.gone.is_some() {
        return tr_f!("{name} is unreachable", name = name);
    }
    match agent.look {
        Look::Waiting => tr_f!("{name} needs you", name = name),
        Look::Working => tr_f!("{name} is working", name = name),
        Look::Done => tr_f!("{name} is done", name = name),
        Look::Idle => tr_f!("{name} is idle", name = name),
        Look::Error => tr_f!("{name} failed", name = name),
    }
}

/// How the rail says where an agent is: the home folder, which a pane's folder is written `~` for, is `Home` here, where a bare tilde told nothing
/// to someone who looks at the card for what it is about (the owner's A613: the folder line shows the Project, or `Home`). The pane's head and the card
/// of a tab keep the `~`. Only a part that is the tilde alone is changed: a folder under it, `~/api`, is a folder. The parts of a place that has a
/// machine or `Parked` before it are looked at one by one.
pub fn folder_words(place: &str) -> String {
    place.split(" \u{b7} ").map(|part| if part.trim() == "~" { tr!("Home") } else { part }).collect::<Vec<_>>().join(" \u{b7} ")
}

/// What the bubble beside a tile says of it, a line each: ONE sentence first, who it is and how it stands (`tip_sentence`: `Codex needs you`, with the
/// dot of how it stands before it in the window), then what it was asked to do as one quiet line, where it is (the Project, or `Home` for the home
/// folder: `folder_words`; the head of a pane and the card of a tab keep the `~`) with how long it has stood so once that is a minute (`api · 2m`),
/// and how much of its limit is used when it has told. A tile has no caption of its own: this is what resting the pointer on it is for.
pub fn tip_lines(agent: &Agent, said: Option<&crate::limits::Said>) -> Vec<TipLine> {
    let line = |words: String, tone| TipLine { words, tone };
    // The dot before the sentence is the one the tile has for how the agent stands (the grey of `Idle` too), and the sentence is in the ink of a title in
    // every case: the colour is the dot's. An agent that cannot be reached has no dot, as its tile has none.
    let tone = if agent.gone.is_some() { TipTone::Plain } else { TipTone::State(agent.look) };
    let mut lines = vec![line(tip_sentence(agent), tone)];
    if let Some(task) = crate::tabs::non_empty(agent.task.as_deref()) {
        lines.push(line(task.split_whitespace().collect::<Vec<_>>().join(" "), TipTone::Quiet));
    }
    // Where it is (the Project, or `Home` for the home folder: `folder_words`), and for how long it has stood so from a minute on: the line of
    // its state and age that stood here is gone, the sentence says the state.
    let place = crate::tabs::non_empty(agent.place.as_deref()).map(folder_words);
    let age = (agent.for_secs >= 60).then(|| crate::elapsed::span(agent.for_secs));
    let whereabouts = match (place, age) {
        (Some(place), Some(age)) => Some(format!("{place} \u{b7} {age}")),
        (place, age) => place.or(age),
    };
    if let Some(words) = whereabouts {
        lines.push(line(words, TipTone::Quiet));
    }
    if let Some((which, part)) = said.and_then(told_first) {
        let words = if crate::limits::showing_left() {
            tr_f!("{which} limit {percent}% left", which = which, percent = part.shown_percent())
        } else {
            tr_f!("{which} limit {}%", part.percent, which = which)
        };
        lines.push(line(words, TipTone::Limit(Level::of(part))));
    }
    lines
}

/// How long the pointer rests on a tile before its bubble comes, in milliseconds: a hand that crosses the tiles on its
/// way somewhere shows nothing.
pub const REST: u64 = 400;
/// How long the pointer may be on no tile before the bubble goes: the glass between two tiles, and a hand that slips,
/// are not leaving.
pub const LEAVE: u64 = 180;

/// Where the pointer is among the tiles, from one look to the next, and the tile whose bubble is up. The caller keeps the
/// clock (milliseconds from any start) and tells it with every look, so nothing here waits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rest {
    /// The tile the pointer is on, and since when.
    on: Option<(usize, u64)>,
    /// The tile whose bubble is up.
    shown: Option<usize>,
    /// Since when the pointer has been on no tile, while a bubble is up.
    off: Option<u64>,
}

impl Rest {
    /// The pointer is on the tile `slot` (counted from the top), or on none, at `now`; and the tile whose bubble is up
    /// from now. A bubble that is up goes along to the next tile at once, so that moving from one to the next shows one
    /// bubble and no gap; one that is not up comes when the pointer has rested on the tile for `REST`; and one that is up
    /// goes when the pointer has been on no tile for `LEAVE`.
    pub fn over(&mut self, slot: Option<usize>, now: u64) -> Option<usize> {
        match slot {
            Some(slot) => {
                self.off = None;
                if self.on.map(|(at, _)| at) != Some(slot) {
                    self.on = Some((slot, now));
                }
                let since = self.on.map_or(now, |(_, since)| since);
                if self.shown.is_some() || now.saturating_sub(since) >= REST {
                    self.shown = Some(slot);
                }
            }
            None => {
                self.on = None;
                if self.shown.is_some() {
                    let since = *self.off.get_or_insert(now);
                    if now.saturating_sub(since) >= LEAVE {
                        self.shown = None;
                        self.off = None;
                    }
                }
            }
        }
        self.shown
    }

    /// A tile's own hover said the pointer came onto it (`on`) or went off it. A tile that is left says nothing of the
    /// tile the pointer went on to, and the toolkit may tell the new one first: only the tile the pointer is on is left.
    pub fn hover(&mut self, slot: usize, on: bool, now: u64) -> Option<usize> {
        if on {
            self.over(Some(slot), now)
        } else if self.on.map(|(at, _)| at) == Some(slot) {
            self.over(None, now)
        } else {
            self.shown
        }
    }

    /// Time has passed with the pointer where it was.
    pub fn tick(&mut self, now: u64) -> Option<usize> {
        self.over(self.on.map(|(at, _)| at), now)
    }

    /// The tile whose bubble is up.
    pub fn shown(&self) -> Option<usize> {
        self.shown
    }

    /// How long until `tick` changes anything, when nothing is said before: what is left of a rest on a tile that has no
    /// bubble yet, or of the pointer's being on none while one is up. Nothing when nothing is under way.
    pub fn wait(&self, now: u64) -> Option<u64> {
        match (self.on, self.shown, self.off) {
            (Some((_, since)), None, _) => Some((since + REST).saturating_sub(now)),
            (None, Some(_), Some(off)) => Some((off + LEAVE).saturating_sub(now)),
            _ => None,
        }
    }

    /// A click, or a card that opens: the bubble is gone at once, and the pointer has to rest again.
    pub fn forget(&mut self) {
        *self = Rest::default();
    }
}

/// Priority key for sorting rail slots:
/// `Asking` (unmuted) first -> `Pinned` -> `Working` -> `Idle/Done` -> `Muted` last.
pub fn slot_rank(agent: &Agent) -> (u8, u8) {
    if agent.is_muted() {
        return (5, agent.look.urgency());
    }
    if agent.look == Look::Waiting {
        return (0, u8::from(!agent.is_pinned()));
    }
    if agent.is_pinned() {
        return (1, agent.look.urgency());
    }
    (2, agent.look.urgency())
}

/// How the rail puts its slots in order. The person picks it in the head of a card (`rail-sort-mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortMode {
    /// What wants the user first, as `activity::rank` says: what asks, what failed, what is ready to be looked at, what is
    /// at work, and what rests.
    #[default]
    Priority,
    /// The order of the panes in the window: a slot stays where it is while its agent goes from one state to another.
    Order,
}

impl SortMode {
    /// What the toggle calls it.
    pub fn word(self) -> &'static str {
        match self {
            SortMode::Priority => tr!("Priority"),
            SortMode::Order => tr!("Order"),
        }
    }

    /// The other one: what a click on the toggle goes to.
    pub fn other(self) -> SortMode {
        match self {
            SortMode::Priority => SortMode::Order,
            SortMode::Order => SortMode::Priority,
        }
    }

    /// What the tooltip of the toggle says: how the rail is ordered now, and what a click does.
    pub fn about(self) -> &'static str {
        match self {
            SortMode::Priority => tr!("Keep the order of the panes"),
            SortMode::Order => tr!("Put what needs you first"),
        }
    }

    /// What the layout keeps of it, so that the rail is ordered the same way after a restart: nothing for `Priority`, which is
    /// what a layout that says nothing has. A word, for `State` is built in every shape and the rail only in the window's.
    pub fn saved(self) -> Option<&'static str> {
        match self {
            SortMode::Priority => None,
            SortMode::Order => Some("order"),
        }
    }

    /// The mode a layout kept (`saved`). A layout with none, and one with a word that this build does not know (a later one
    /// wrote it), has the default: a rail that is ordered some way is better than a window that does not open.
    pub fn from_saved(saved: Option<&str>) -> SortMode {
        match saved {
            Some("order") => SortMode::Order,
            _ => SortMode::default(),
        }
    }
}

/// How the rail is ordered now.
pub fn sort_mode() -> SortMode {
    SLOTS.with(|slots| slots.borrow().sort)
}

/// Orders the rail by `mode`; it takes effect the next time the slots are put in order (`arrange`).
pub fn set_sort_mode(mode: SortMode) {
    SLOTS.with(|slots| slots.borrow_mut().sort = mode);
}

/// Goes to the other order, and says which it is now.
pub fn toggle_sort_mode() -> SortMode {
    let next = sort_mode().other();
    set_sort_mode(next);
    next
}

/// Where an agent stands in the order `mode` asks for, the lower the nearer the top. By `Order` only what the person did
/// with the slot counts (pinned first, muted last): the rest keeps the place it had.
fn rank_by(mode: SortMode, agent: &Agent) -> (u8, u8) {
    match mode {
        SortMode::Priority => slot_rank(agent),
        SortMode::Order => (if agent.is_muted() { 2 } else { u8::from(!agent.is_pinned()) }, 0),
    }
}

/// The agents in the order the rail shows them. By `Priority`: what wants the user first, then pinned slots, working,
/// done/idle, and muted slots last. By `Order`: as they came (the order of the window), pinned slots first and muted
/// ones last.
///
/// A pane that another one began stands under it, with the panes of that family, wherever its own rank would have put
/// it: the family goes where its most pressing member would, so that a pane that asks is not hidden by the one above it.
pub fn arrange(agents: &mut [Agent]) {
    let mode = sort_mode();
    agents.sort_by_key(|agent| rank_by(mode, agent));
    nest(agents, mode);
}

/// Puts each pane that stands under another one right after it (see `arrange`), the rest as they were.
fn nest(agents: &mut [Agent], mode: SortMode) {
    let len = agents.len();
    let heads: Vec<usize> = (0..len).map(|at| head_index(agents, at)).collect();
    if heads.iter().enumerate().all(|(at, head)| at == *head) {
        return;
    }
    let rank: Vec<(u8, u8)> = agents.iter().map(|agent| rank_by(mode, agent)).collect();
    let family_rank = |head: usize| match mode {
        SortMode::Priority => (0..len).filter(|&at| heads[at] == head).map(|at| rank[at]).min().unwrap_or(rank[head]),
        // What the person put in order by hand is the head's own: a pane under it does not move it.
        SortMode::Order => rank[head],
    };
    // The sort is stable: families of the same rank keep the order their heads had.
    let mut order: Vec<usize> = (0..len).filter(|&at| heads[at] == at).collect();
    order.sort_by_key(|&head| family_rank(head));
    let heads = &heads;
    let order: Vec<usize> = order
        .into_iter()
        .flat_map(|head| std::iter::once(head).chain((0..len).filter(move |&at| at != head && heads[at] == head)))
        .collect();
    let mut taken: Vec<Option<Agent>> = agents.iter().cloned().map(Some).collect();
    for (slot, from) in agents.iter_mut().zip(order) {
        if let Some(agent) = taken[from].take() {
            *slot = agent;
        }
    }
}

/// Which pane began `child`: it stands under that one while both are on the rail. The window says so each time it looks
/// at its panes (`Workspace::agents`, from what the session was told of who began whom, which is when a pane that was begun
/// by another first asks or ends: until then it is a slot of its own); `None` takes it back.
pub fn set_parent(child: &Key, parent: Option<Key>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        match parent.filter(|parent| parent != child) {
            Some(parent) => {
                slots.parents.insert(child.clone(), parent);
            }
            None => {
                slots.parents.remove(child);
            }
        }
    });
}

/// The pane that began `child`, when the window said so.
pub fn parent_of(child: &Key) -> Option<Key> {
    SLOTS.with(|slots| slots.borrow().parents.get(child).cloned())
}

/// Whether the card of the slot at `head` lists the panes that stand under it. They are folded until it is asked.
pub fn is_expanded(head: &Key) -> bool {
    SLOTS.with(|slots| slots.borrow().open.contains(head))
}

/// Opens or folds that list, and says whether it is open now.
pub fn toggle_expanded(head: &Key) -> bool {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        if slots.open.remove(head) {
            false
        } else {
            slots.open.insert(head.clone());
            true
        }
    })
}

/// Whether the card of the slot at `key` shows its details: what it runs on, what the session cost and what the turn did. They are folded until they are asked for.
pub fn details_open(key: &Key) -> bool {
    SLOTS.with(|slots| slots.borrow().details.contains(key))
}

/// Opens or folds the details of the card of the slot at `key`, and says whether they are open now.
pub fn toggle_details(key: &Key) -> bool {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        if slots.details.remove(key) {
            false
        } else {
            slots.details.insert(key.clone());
            true
        }
    })
}

/// The Thread the pane at `key` is in, as its agent has told the session; none until it has (a session begins with the first thing the person asks).
pub fn thread_of(key: &Key) -> Option<String> {
    SLOTS.with(|slots| slots.borrow().thread.get(key).cloned())
}

/// Sets the Thread the pane at `key` is in; none (or an empty word) forgets it.
pub fn set_thread(key: &Key, session: Option<&str>) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        match session.filter(|session| !session.is_empty()) {
            Some(session) => {
                if slots.thread.get(key).map(String::as_str) != Some(session) {
                    slots.thread.insert(key.clone(), session.to_string());
                }
            }
            None => {
                slots.thread.remove(key);
            }
        }
    });
}

/// Where in `agents` the slot is that the pane at `at` stands in: its own, unless the pane that began it is on the rail
/// too, and then that pane's (or the one above that, for the head of the line is what has the slot). A line that goes
/// round has no head: nothing stands under anything in it.
fn head_index(agents: &[Agent], at: usize) -> usize {
    let mut here = at;
    for _ in 0..agents.len() {
        let above = parent_of(&agents[here].key).and_then(|parent| agents.iter().position(|agent| agent.key == parent));
        match above {
            Some(above) if above != here => here = above,
            _ => return here,
        }
    }
    at
}

/// The key of the slot that `key` stands in on the pill: its own, or the one of the pane that began it.
pub fn head_of(agents: &[Agent], key: &Key) -> Key {
    match agents.iter().position(|agent| &agent.key == key) {
        Some(at) => agents[head_index(agents, at)].key.clone(),
        None => key.clone(),
    }
}

/// The agents that have a slot of their own on the pill, in order: those that no other pane's slot holds.
pub fn heads(agents: &[Agent]) -> Vec<Agent> {
    (0..agents.len()).filter(|&at| head_index(agents, at) == at).map(|at| agents[at].clone()).collect()
}

/// How many slots the pill has. The pill is as tall as that, and not as the number of agents.
pub fn slot_count(agents: &[Agent]) -> usize {
    (0..agents.len()).filter(|&at| head_index(agents, at) == at).count()
}

/// Which slot of the pill (counting from 0) `key` stands in: its own, or the one of the pane that began it.
pub fn slot_of(agents: &[Agent], key: &Key) -> Option<usize> {
    let at = agents.iter().position(|agent| &agent.key == key)?;
    let head = head_index(agents, at);
    Some((0..head).filter(|&before| head_index(agents, before) == before).count())
}

/// Notes which panes stand under which slot, from the agents as they are now (under the head of each, in the order of
/// `agents`): the card lists them. The tile has no dot for them. The rail's window calls it whenever it is given the agents.
pub fn set_family(agents: &[Agent]) {
    let mut kids: std::collections::HashMap<Key, Vec<Agent>> = std::collections::HashMap::new();
    for (at, agent) in agents.iter().enumerate() {
        let head = head_index(agents, at);
        if head != at {
            kids.entry(agents[head].key.clone()).or_default().push(agent.clone());
        }
    }
    SLOTS.with(|slots| slots.borrow_mut().kids = kids);
}

/// The panes under the slot at `head`, as the last `set_family` found them.
pub fn kid_rows(head: &Key) -> Vec<Agent> {
    SLOTS.with(|slots| slots.borrow().kids.get(head).cloned().unwrap_or_default())
}

/// Whether `note` is what the server wrote for a pane that stands in a row under a slot (a helper called `pane-N`, for the pane N that
/// the agent at `parent` began on the same computer): that row says it, and the helpers of the card are to say what the agent reported
/// for itself. A pane that is not on the rail has no row, and its note is the only word of it.
fn is_kid_note(parent: &Key, note: &Subagent) -> bool {
    let Some(pane) = note.id.strip_prefix("pane-").and_then(|number| number.parse::<u32>().ok()) else {
        return false;
    };
    let key = (parent.0.clone(), pane);
    SLOTS.with(|slots| slots.borrow().kids.values().any(|rows| rows.iter().any(|row| row.key == key)))
}

/// How many panes stand under the slot at `head`.
pub fn kid_count(head: &Key) -> usize {
    SLOTS.with(|slots| slots.borrow().kids.get(head).map_or(0, Vec::len))
}

/// A row of the list of what stands under a slot: the height of a row of a list in a card, which is `anatomy::ROW` (28; `agent_row::draw` is that high at the least), the
/// same for a helper, a pane and a row of the stack of asks. And how many of them the card lists when it is open.
pub const KID_ROW: f64 = 28.0;
pub const KIDS_SHOWN: usize = 5;

/// One of the things that stand under an agent on its card: a helper that it told of (a subagent, which has no pane of its own) or a pane that it began (a row
/// under its slot, `kid_rows`). The card says them as ONE row that opens ONE list, because a person asks how many helpers there are and how they stand, and
/// not what kind of thing each is (his A991g: it was three places that said them, a line, a block and a line).
#[derive(Clone, Debug, PartialEq)]
pub enum Kin {
    Helper(Subagent),
    /// A pane is boxed: an agent's row is several times the size of a helper's note.
    Pane(Box<Agent>),
}

impl Kin {
    /// How it stands: a helper is at work or done (it has no other state to tell), a pane is as the window found it.
    pub fn look(&self) -> Look {
        match self {
            Kin::Helper(sub) if sub.done => Look::Done,
            Kin::Helper(_) => Look::Working,
            Kin::Pane(pane) => pane.look,
        }
    }

    /// The word for how it stands, which its row says: the state's own word (`Done`, `Working`, `Needs you`), and for a pane what its tile says of it.
    pub fn word(&self) -> &'static str {
        match self {
            Kin::Helper(_) => self.look().word(),
            Kin::Pane(pane) => pane.word(),
        }
    }

    /// What its row is called: the name the agent gave a helper, or what the pane is called on the rail.
    pub fn title(&self) -> &str {
        match self {
            Kin::Helper(sub) => sub.name.as_str(),
            Kin::Pane(pane) => pane.title(),
        }
    }
}

/// Everything that stands under `agent`: the helpers it told of, then the panes it began, each in the order it began them. A note that the server wrote of
/// a pane that is on the rail is no helper (`Agent::helpers`), so nothing is there twice.
pub fn kin_of(agent: &Agent) -> Vec<Kin> {
    agent.helpers().into_iter().cloned().map(Kin::Helper).chain(kid_rows(&agent.key).into_iter().map(|pane| Kin::Pane(Box::new(pane)))).collect()
}

/// How many things stand under `agent` (`kin_of`), without making them.
pub fn kin_count(agent: &Agent) -> usize {
    agent.helpers().len() + kid_count(&agent.key)
}

/// What the open list shows of `kin`: at most `KIDS_SHOWN`, taking what asks first, then what failed, then what is at work and then the rest, and shown in the
/// order they began in, so that a line does not move when another ends; and how many there are that it does not list.
pub fn kin_listed(kin: &[Kin]) -> (Vec<&Kin>, usize) {
    let rank = |one: &Kin| match one.look() {
        Look::Waiting => 0,
        Look::Error => 1,
        Look::Working => 2,
        Look::Done | Look::Idle => 3,
    };
    let mut order: Vec<usize> = (0..kin.len()).collect();
    order.sort_by_key(|&ix| (rank(&kin[ix]), ix));
    order.truncate(KIDS_SHOWN);
    order.sort_unstable();
    let shown: Vec<&Kin> = order.into_iter().map(|ix| &kin[ix]).collect();
    let left = kin.len() - shown.len();
    (shown, left)
}

/// How tall what the card says of what stands under its agent is: ONE row (how many, and how they stand), which is the toggle and is a row of `ACTIVITY` high
/// like every row of the card that opens something, and when it is open a row for each it lists and one for the ones it does not.
pub fn kids_height(agent: &Agent) -> f64 {
    let all = kin_count(agent);
    if all == 0 {
        return 0.0;
    }
    if !is_expanded(&agent.key) {
        return ACTIVITY;
    }
    let shown = all.min(KIDS_SHOWN);
    ACTIVITY + KID_ROW * (shown + usize::from(all > shown)) as f64
}

/// What the one row over what stands under an agent says: how many workers there are (a subagent that it told of and a pane that it began are both one), and how
/// they stand, in the words the card has. What asks or failed is told after the count, as every line over panes tells it (`family::with_standing`: `3 workers · 1 needs
/// you`); else all of them done is `3 workers done`, all at work `3 workers working`, and some at work `3 workers · 2 working`. A pane that has said nothing is
/// counted and no word of how it stands is made up for it. The word is `worker_word`'s.
pub fn kids_words(kin: &[Kin]) -> String {
    let looks: Vec<Look> = kin.iter().map(Kin::look).collect();
    let count = crate::worker_word::counted(looks.len() as u64);
    let at = |wanted: Look| looks.iter().filter(|look| **look == wanted).count();
    let (working, done) = (at(Look::Working), at(Look::Done));
    if looks.is_empty() {
        count
    } else if looks.iter().any(|look| matches!(look, Look::Waiting | Look::Error)) {
        crate::family::with_standing(count, &looks)
    } else if done == looks.len() {
        format!("{count} {}", Look::Done.word().to_lowercase())
    } else if working == looks.len() {
        format!("{count} {}", Look::Working.word().to_lowercase())
    } else if working > 0 {
        format!("{count} \u{b7} {}", crate::words_running::AGENTS_WORKING.count(working))
    } else {
        count
    }
}

/// What the agents say all together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub waiting: usize,
    pub failed: usize,
    pub done: usize,
    pub working: usize,
    pub idle: usize,
}

impl Tally {
    pub fn of(agents: &[Agent]) -> Tally {
        let mut tally = Tally::default();
        for agent in agents {
            // The entry of the list of what happened while away stands for Threads that are counted on their own: it is counted as none of them.
            if agent.key.1 == crate::while_away::AWAY {
                continue;
            }
            if agent.is_muted() {
                tally.idle += 1;
                continue;
            }
            match agent.look {
                Look::Waiting => tally.waiting += 1,
                Look::Error => tally.failed += 1,
                Look::Done => tally.done += 1,
                Look::Working => tally.working += 1,
                Look::Idle => tally.idle += 1,
            }
        }
        tally
    }

    /// How many want the user.
    pub fn urgent(&self) -> usize {
        self.waiting + self.failed
    }
}

// ---- when it shows --------------------------------------------------------

pub use crate::config::RailShow as Show;

/// The user sent the rail away: it stays away until more agents want them
/// than did then, or until it is asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dismissal(Option<usize>);

impl Dismissal {
    pub fn at(urgent: usize) -> Dismissal {
        Dismissal(Some(urgent))
    }

    pub fn none() -> Dismissal {
        Dismissal(None)
    }

    pub fn is_set(&self) -> bool {
        self.0.is_some()
    }

    /// Whether it still holds, with `urgent` agents wanting the user now.
    pub fn holds(&mut self, urgent: usize) -> bool {
        match self.0 {
            None => false,
            Some(then) if urgent > then => {
                self.0 = None;
                false
            }
            Some(then) => {
                // What was asked for has been done: a lower count is the new
                // bar to rise above.
                self.0 = Some(then.min(urgent));
                true
            }
        }
    }
}

/// How many of the entries are worth the rail being on the screen for: the entry of a computer that cannot be reached
/// counts when it stands for agents that were there (the rail would go away with them, and say nothing), and not when
/// it stands for none (a computer that is off is no reason for a pill to come up; it is shown when something else is).
pub fn shown_count(agents: &[Agent]) -> usize {
    agents.iter().filter(|agent| agent.gone.as_ref().is_none_or(|gone| gone.agents > 0)).count()
}

/// Whether the rail is on the screen.
pub fn wanted(show: Show, agents: usize, window_in_front: bool, dismissed: bool) -> bool {
    if agents == 0 || dismissed {
        return false;
    }
    match show {
        Show::Never => false,
        Show::Always => true,
        Show::Auto => !window_in_front,
    }
}

// ---- what the card shows --------------------------------------------------

/// What the card says of the agent that was picked.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub agent: Agent,
    /// What it asks, when it asks the user to choose.
    pub menu: Option<Menu>,
    /// The last lines of its screen.
    pub tail: Vec<String>,
    /// An answer that was picked a moment ago and has not gone yet: it can
    /// still be taken back.
    pub pending: Option<Pending>,
    /// The rows of a list, for the entry that stands for it (`is_list`: the runs of the schedules that are news, or the Threads that were missed): its card lists
    /// them. Empty for an agent.
    pub runs: Vec<crate::runs_inbox::Row>,
    /// The other asks that wait for the user, in the order of the queue (`waiting::Queue`).
    pub stack: Stack,
}

/// One ask of the queue, as the card lists it under the one that is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Queued {
    /// The agent that asks: a click on the row opens its card.
    pub key: Key,
    pub kind: crate::waiting::Kind,
    /// Who asks and where: the agent, its tab, and the computer when it is not this one.
    pub who: String,
    pub title: String,
}

/// What the card says of the queue: the asks other than its own, and where its own stands among all of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    pub others: Vec<Queued>,
    /// The place of the card's own ask in the queue, and how many ask in all: `(2, 3)` is "2 of 3". None when it does not ask.
    pub place: Option<(usize, usize)>,
    /// The queue's name for the card's own ask (`waiting::Id`): what tells it from the next question of the same agent, which may be asked in the same words and with the same choices
    /// (or none, where it takes words only). Words that are written on the card are for the ask that stood then. None when it does not ask.
    /// The answer goes to a Thread question even if its agent has no model label.
    pub thread_question: bool,
    pub ask: Option<crate::waiting::Id>,
    /// For the card of an agent of a computer that is not open: how many times the agent had said anything when that computer was last asked (`farwatch::Row::said`), none for any other agent and for
    /// a computer that does not say it. The queue keeps its name for an ask while the agent still waits, so an agent that was answered at its keyboard and asks again in the very same words, between
    /// two looks at its computer, is the same ask by that name; its count is another, and words that were written for the one are not sent as the answer to the other (`rail_ui::Asked`).
    pub said: Option<u64>,
}

/// How many of the other asks the card lists, and how tall a line of them is: the one height of a row of a list in a card (`KID_ROW`, `anatomy::ROW`).
pub const STACK_SHOWN: usize = 4;
pub const STACK_ROW: f64 = KID_ROW;

/// What the card says of the queue, for the agent it is of.
pub fn stack_of(queue: &crate::waiting::Queue, own: &Key) -> Stack {
    let all = queue.ordered();
    let place = all.iter().position(|waiting| &waiting.key == own).map(|at| (at + 1, all.len()));
    let ask = all.iter().find(|waiting| &waiting.key == own).map(|waiting| waiting.id.clone());
    let others = all
        .iter()
        .filter(|waiting| &waiting.key != own)
        .map(|waiting| {
            let who = [waiting.machine().map(str::to_string), Some(waiting.agent.clone()).filter(|name| !name.is_empty()), waiting.place.clone()];
            let who: Vec<String> = who.into_iter().flatten().collect();
            Queued { key: waiting.key.clone(), kind: waiting.kind, who: who.join(" \u{b7} "), title: waiting.title.clone() }
        })
        .collect();
    let thread_question = queue.of_pane(own).is_some_and(|waiting| {
        waiting.kind == crate::waiting::Kind::Question && matches!(waiting.route, crate::waiting::Route::Acp { .. })
    });
    Stack { others, place, ask, thread_question, said: None }
}

/// How tall what the card says of the queue is: a title, and a line for each ask it lists and for the ones it does not.
pub fn stack_height(stack: &Stack) -> f64 {
    if stack.others.is_empty() {
        return 0.0;
    }
    let shown = stack.others.len().min(STACK_SHOWN);
    LABEL + LABEL_GAP + STACK_ROW * (shown + usize::from(stack.others.len() > shown)) as f64
}

/// The ask that a step of `by` from the one of `from` comes to, in the order of the queue; none past the ends, where the rail's own
/// order goes on.
pub fn step_queue(order: &[Key], from: &Key, by: i32) -> Option<Key> {
    let at = order.iter().position(|key| key == from)? as i64;
    let to = usize::try_from(at + i64::from(by)).ok()?;
    order.get(to).cloned()
}

/// How many lines of 14 points the pill of an answer that is on its way shows: two, in the capsule of the composer (`REPLY`, 38 points). What it says
/// holds the words of an option's label or of a refusal that a program wrote, so it may hold line breaks, which `line_clamp` does not count (fix159 t2).
pub const HELD_LINES: usize = 2;

/// An answer picked on the card, held back for a moment so that the user
/// can take it back, as in One: a key that was meant for another choice, or
/// for another agent, costs nothing for as long as it is held.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    /// Who it goes to, and what that one is called.
    pub key: Key,
    pub title: String,
    /// Which choice of the menu (counting from 0), and what it says.
    pub option: usize,
    pub label: String,
    /// How many seconds it is held for.
    pub hold: f32,
    /// Which answer it is: what moves while it is held starts again with a
    /// new one.
    pub serial: u64,
    /// How far it has come.
    pub stage: Stage,
}

/// How far an answer picked on the card has come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Held back, for the user to take it back.
    Held,
    /// Said to another computer over ssh, and not answered yet: it cannot be taken back.
    Sending,
    /// It did not get there, and it is not kept: the computer was reached and refused it (the question had changed, or was answered
    /// at the keyboard), and a "yes" that comes later to a permission that has changed is worse than one that never came.
    Failed(String),
    /// No reply reached us, and the ask is still the same one: the answer is kept with it, and goes once when the computer
    /// answers again, to that ask and to none other. It is the queue that keeps it (`waiting::Kept`); the card is drawn from that.
    Kept(String),
    /// A reply may have reached the agent. Only the person may decide to send the words again.
    Unconfirmed(String),
}

impl Pending {
    /// A lost acknowledgment is different from a refusal and from a reply kept for automatic retry.
    pub fn interrupted(&self) -> bool {
        self.key.0.is_some() && matches!(&self.stage, Stage::Unconfirmed(why) if crate::remote::connection_broke(&why.to_lowercase()))
    }

    /// What the footer says while the answer is held: what is being done, and to whom when that is not the agent the card
    /// is of (`here` says whether it is). A row that ticks something is marked, not sent, and the rows that end a form
    /// send what was ticked. On its way to another computer it says so, and when it did not get there it says that.
    pub fn words(&self, here: bool) -> String {
        // The computer is a phrase of its own that the sentences take after what they say (with the blank that parts it), as the line of a jump does.
        let on = self.key.0.as_deref().map(|machine| format!(" {}", tr_f!("on {machine}", machine = machine))).unwrap_or_default();
        let said = match &self.stage {
            Stage::Held => self.held_words(here),
            Stage::Sending => format!("{}{on}\u{2026}", self.held_words(here)),
            Stage::Failed(why) => tr_f!("Not sent to {}{on}: {why}", self.title, on = on, why = why),
            Stage::Unconfirmed(_) if self.interrupted() => {
                // The card already names its own recipient. Keep both the uncertainty and the reason in view without exposing ssh output.
                if here {
                    format!("{}\n{}", tr!("May not have arrived"), tr!("The connection was lost"))
                } else {
                    tr_f!("Delivery to {}{on} unconfirmed: {why}", self.title, on = on, why = tr!("the connection was lost"))
                }
            }
            Stage::Unconfirmed(why) => tr_f!("Delivery to {}{on} unconfirmed: {why}", self.title, on = on, why = why),
            Stage::Kept(why) => tr_f!("Delivery to {}{on} unconfirmed. Will retry: {why}", self.title, on = on, why = why),
        };
        // The label and the why are a program's words and may hold line breaks, which the pill's `line_clamp` does not count: they are cut at the pill's lines here.
        crate::graphemes::clamp_lines(&said, HELD_LINES).0.to_string()
    }

    /// Whether it can still be taken back.
    pub fn is_held(&self) -> bool {
        self.stage == Stage::Held
    }

    fn held_words(&self, here: bool) -> String {
        let label = self.label.trim();
        let title = &self.title;
        // One whole sentence for each case, with the agent's name in it when the card is of another agent; the labels `Send`, `Submit` and `Next` are
        // the words that the agent's own menu offers, and are compared as they are.
        match crate::menu::tick(label) {
            Some((true, rest)) if here => tr_f!("Unmarking \u{201c}{rest}\u{201d}", rest = rest),
            Some((true, rest)) => tr_f!("Unmarking \u{201c}{rest}\u{201d} for {title}", rest = rest, title = title),
            Some((false, rest)) if here => tr_f!("Marking \u{201c}{rest}\u{201d}", rest = rest),
            Some((false, rest)) => tr_f!("Marking \u{201c}{rest}\u{201d} for {title}", rest = rest, title = title),
            None => match label {
                "Send" | "Submit" if here => tr!("Sending the answers").to_string(),
                "Send" | "Submit" => tr_f!("Sending the answers to {title}", title = title),
                "Next" if here => tr!("Going on to the next question").to_string(),
                "Next" => tr_f!("Going on to the next question in {title}", title = title),
                _ if here => tr_f!("Sending \u{201c}{label}\u{201d}", label = label),
                _ => tr_f!("Sending \u{201c}{label}\u{201d} to {title}", label = label, title = title),
            },
        }
    }
}

/// The agent a step of `by` from `from` comes to, in the order the rail shows
/// them. It stops at the ends: the list is not a ring. With no agent to step
/// from, the first one (or the last, when stepping back) is the one.
pub fn step(agents: &[Agent], from: Option<&Key>, by: i32) -> Option<Key> {
    if agents.is_empty() {
        return None;
    }
    let last = agents.len() as i64 - 1;
    let at = from.and_then(|key| agents.iter().position(|agent| &agent.key == key));
    let to = match at {
        Some(at) => (at as i64 + i64::from(by)).clamp(0, last),
        None if by < 0 => last,
        None => 0,
    };
    Some(agents[to as usize].key.clone())
}

/// The agent that wants the user next, other than `not`: what asks comes
/// before what failed, as in the rail.
pub fn next_urgent(agents: &[Agent], not: &Key) -> Option<Key> {
    agents
        .iter()
        .find(|agent| &agent.key != not && matches!(agent.look, Look::Waiting | Look::Error))
        .map(|agent| agent.key.clone())
}

/// What an agent that waits for the user is waiting with, in the order the jump key takes them: what asks first (it
/// holds up the work of the agent that asks), then what finished and was not looked at, then what failed. (That is not
/// the order of every list of agents, `activity::rank`, which puts a failure before a finish: this key is for working
/// through what waits, longest first, and the person who asked for it chose the order. It is the one place where the
/// order is another one on purpose.) What is at work or idle waits for nobody.
fn waits(look: Look) -> Option<u8> {
    match look {
        Look::Waiting => Some(0),
        Look::Done => Some(1),
        Look::Error => Some(2),
        Look::Working | Look::Idle => None,
    }
}

/// The agents that wait for the user by what they say of themselves: the kind of wait first, and within a kind the one that has
/// waited longest. Agents that are level stay in the order they were listed in. One that runs outside Cursio has no pane to show, so it
/// is not a place to jump to. The jump key itself goes by the queue (`jump_order`); this is what it takes after the asks.
pub fn waiting_order(agents: &[Agent]) -> Vec<Key> {
    let mut waiting: Vec<(u8, &Agent)> = agents
        .iter()
        .filter(|agent| agent.outside.is_none())
        .filter_map(|agent| waits(agent.look).map(|kind| (kind, agent)))
        .collect();
    // The sort is stable: what is level keeps its place.
    waiting.sort_by_key(|(kind, agent)| (*kind, std::cmp::Reverse(agent.for_secs)));
    waiting.into_iter().map(|(_, agent)| agent.key.clone()).collect()
}

/// The order the jump key goes through what waits: what the queue of asks has, in the order it has it (the first is the one that the card
/// lists first), then what finished and was not looked at, then what failed (neither is an ask, so neither is in the queue). Not an agent
/// that runs outside Cursio, which has no pane to show, and not an ask whose agent is not on the rail.
pub fn jump_order(queue: &[Key], agents: &[Agent]) -> Vec<Key> {
    let here = |key: &Key| agents.iter().any(|agent| agent.key == *key && agent.outside.is_none());
    let mut order: Vec<Key> = queue.iter().filter(|key| here(key)).cloned().collect();
    for key in waiting_order(agents) {
        let over = agents.iter().any(|agent| agent.key == key && matches!(agent.look, Look::Done | Look::Error));
        if over && !order.contains(&key) {
            order.push(key);
        }
    }
    order
}

/// What is said on the pill when the jump key had nowhere to go: that no agent waits, or that all that waits is in the tab in front, so that a key that
/// did nothing is not taken for a broken one.
pub fn jump_nowhere_words(any_waiting: bool) -> &'static str {
    if any_waiting { tr!("What waits for you is in this tab") } else { tr!("No agent waits for you") }
}

/// How long the jump key remembers where it went, in seconds: a press after that starts again with the agent that has
/// waited longest, as it would for someone who came back to their desk.
pub const JUMP_MEMORY: u64 = 60;

/// Where the jump key went last. The order it was going through is kept with it, so that an agent that was answered
/// on the way, and no longer waits, does not make the key skip the one that comes after it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Jumped {
    order: Vec<Key>,
    at: usize,
    /// When, in seconds on the caller's clock.
    when: u64,
}

/// What a press of the jump key comes to: the agent, and its place among those that wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Jump {
    pub key: Key,
    /// From 1.
    pub nth: usize,
    pub of: usize,
}

impl Jumped {
    /// A press, `now` seconds on the caller's clock: where it goes, when anything waits. `order` is what waits, in the order the key goes
    /// through it (`jump_order`), and `here` the panes the person is at already (the tab in front), which the key does not go to: the
    /// first press goes to the first of the order that is somewhere else; the ones after it go on in the order, and round to the first
    /// again. Nothing when nothing waits, or when all of it is here.
    pub fn press(&mut self, order: Vec<Key>, here: &[Key], now: u64) -> Option<Jump> {
        if order.is_empty() {
            *self = Jumped::default();
            return None;
        }
        let remembered = self.at < self.order.len() && now >= self.when && now - self.when <= JUMP_MEMORY;
        let next = if !remembered {
            0
        } else if let Some(there) = order.iter().position(|key| *key == self.order[self.at]) {
            (there + 1) % order.len()
        } else {
            // The agent it went to was answered, or its tab was closed, or its computer is gone: the key goes on from
            // there in the order it had, to the first that still waits. Whoever came since is met in the next round.
            (1..=self.order.len())
                .find_map(|step| {
                    let key = &self.order[(self.at + step) % self.order.len()];
                    order.iter().position(|waiting| waiting == key)
                })
                .unwrap_or(0)
        };
        // Where the person is looking already is not where the key goes: on to the next that is somewhere else.
        let at = (0..order.len()).map(|step| (next + step) % order.len()).find(|at| !here.contains(&order[*at]))?;
        let jump = Jump { key: order[at].clone(), nth: at + 1, of: order.len() };
        *self = Jumped { order, at, when: now };
        Some(jump)
    }
}

/// What is said of a jump, on the pill: which agent it went to, and where it is in the order, as
/// `2 of 3 waiting: Claude Code in api`; one that finished or failed says so, and one on another computer says which.
pub fn jump_words(jump: &Jump, agent: &Agent) -> String {
    // Each part after the name is a phrase of its own, with the blank that parts it from what comes before it.
    let place = agent.place.as_deref().map(|place| format!(" {}", tr_f!("in {place}", place = folder_words(place)))).unwrap_or_default();
    let machine = agent.machine().map(|machine| format!(" {}", tr_f!("on {machine}", machine = machine))).unwrap_or_default();
    let kind = match agent.look {
        Look::Done => format!(" {}", tr!("(finished)")),
        Look::Error => format!(" {}", tr!("(failed)")),
        _ => String::new(),
    };
    tr_f!("{} of {} waiting: {}{place}{machine}{kind}", jump.nth, jump.of, agent.title(), place = place, machine = machine, kind = kind)
}

pub use crate::menu::choice_of;

/// How many lines of the screen the card shows.
pub const TAIL: usize = 6;

/// Whether a character belongs to the box a program draws round its words: all of the box-drawing block, corners and
/// tees as well as the straight lines.
fn is_box(ch: char) -> bool {
    ('\u{2500}'..='\u{257f}').contains(&ch)
}

/// Whether a line of a screen is the program talking about itself and not about its work: how to stop it or leave it,
/// which program it is and where (`omp · /private/tmp`), a prompt with nothing typed after it, or a rule.
fn is_chrome(line: &str) -> bool {
    // What a prompt is, alone on its line: a shell's, an agent's, a REPL's.
    const PROMPTS: [&str; 6] = [">", "$", "%", "#", "\u{276f}", "\u{203a}"];
    let lower = line.to_lowercase();
    if lower.contains("ctrl-c stops what it is doing") || lower.contains("ctrl-d leaves") {
        return true;
    }
    if PROMPTS.contains(&line) || line.chars().all(|ch| matches!(ch, '-' | '_' | '=')) {
        return true;
    }
    // The banner: the name of the program, a dot, and the folder it is in.
    line.split_once(" \u{b7} ").or_else(|| line.split_once(" \u{2022} ")).is_some_and(|(program, rest)| {
        !program.is_empty() && !program.contains(char::is_whitespace) && rest.starts_with(['/', '~'])
    })
}

/// The last lines of a screen that say something: not the empty ones, nor the rules and boxes that are drawn around
/// things, nor what a program says of itself (its banner, how to leave it, a prompt with nothing after it). What stands
/// inside a box is kept, without the box.
pub fn tail_of(screen: &str, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = screen
        .lines()
        .map(|line| line.trim_matches(|ch: char| ch.is_whitespace() || is_box(ch)))
        .filter(|line| !line.is_empty() && !is_chrome(line))
        .map(str::to_string)
        .collect();
    let drop = out.len().saturating_sub(lines);
    out.drain(..drop);
    out
}

// ---- where it goes --------------------------------------------------------

pub use crate::config::RailSide as Side;

/// Distance between the rail and the edge of the screen.
pub const EDGE: f64 = 12.0;
/// Distance between the rail and its card.
pub const APART: f64 = 8.0;
/// The transparent margin round each window, for a shadow to fall in.
pub const PAD: f64 = 10.0;

/// The width of the pill (52: the landing's rail is a 52 pill with a 40 tile, `build161_landing_rail` item 2, his A586 and A614; it was 48).
pub const PILL_WIDTH: f64 = 52.0;
/// A slot for an agent: a square this wide and high, with the agent's tile in its middle (the name `DOT` is from when it was a circle). It is the
/// plate that a tile pointed at or open is lit on; it was 36.
pub const DOT: f64 = 40.0;
/// The tile in a slot, and its size is what the eye reads the rail by: the slot is `DOT`, the tile is `TILE`, and `(DOT - TILE) / 2`, 4 points of
/// plate, are round it. It was 24 in a slot of 36 (6 points of plate), a tile the size of a chip; one size up it has the mark at 16 points
/// (`controls::in_tile`) and the corner of a control (`widgets::tile_corner`).
pub const TILE: f64 = 32.0;
/// From the bottom of one slot to the top of the next: clear glass, with nothing under a slot (what it is, is told
/// by the bubble that comes when the pointer rests on it).
pub const DOT_GAP: f64 = 6.0;
/// Above the first slot and under the last, inside the pill: the glass at each side of a slot is `(PILL_WIDTH - DOT) / 2`, 6, so the
/// ends are 6 too and the gap round a slot is the same on every side.
pub const PILL_PAD: f64 = 6.0;
/// The part of the pill under the agents (none: the pill is only its tiles).
pub const TOOLS: f64 = 0.0;
/// The most tiles in the pill.
pub const SEATS: usize = 7;

/// How many tiles show, and whether a chip says there are more.
pub fn seats(agents: usize) -> (usize, usize) {
    if agents <= SEATS {
        (agents, 0)
    } else {
        // The chip takes the room of a tile's worth.
        (SEATS - 1, agents - (SEATS - 1))
    }
}

/// How tall the pill is: the agents, and the padding around them.
pub fn pill_height(agents: usize) -> f64 {
    let (shown, more) = seats(agents);
    // The chip that says how many more is a slot of its own, the size of a tile.
    let slots = shown + usize::from(more > 0);
    let mut height = PILL_PAD * 2.0 + TOOLS;
    if slots > 0 {
        height += slots as f64 * DOT + (slots - 1) as f64 * DOT_GAP;
    }
    height
}

/// The rail's window: the pill, and a margin for the plate's shadow above it, under it and on its inner side. The plate stands against the
/// edge of the screen (`plate`), so the window has no margin there.
pub fn rail_size(agents: usize) -> (f64, f64) {
    (PILL_WIDTH + PAD, PAD * 2.0 + pill_height(agents))
}

/// The card's width, and the margins its window has.
pub const CARD_WIDTH: f64 = 368.0;

/// What the card is made of, in points. `CardView` draws with these, and the
/// window is as tall as they add up to: the window cannot ask its content
/// how tall it is, so the content is counted.
///
/// THE RHYTHM (`build_rail_card_inside_one_look`, his A992a): between the blocks of an agent's card ONE gap, `BLOCK`; inside a block one inner gap of the ladder (`HEAD_GAP`,
/// `LABEL_GAP`, `OPTION_GAP`: `design::XS` or `SM`), and a row of a list is `KID_ROW` high. Every number says what it is made of.
pub const INSET: f64 = 12.0;
/// Between the header, the body and the list that the Schedules card is: the one gap between blocks, `BLOCK`.
pub const SECTION: f64 = BLOCK;
/// Between the blocks of an agent's card: the head, each block of the body and the composer, and no line between them but the head's own rule (`head::rule`): ONE gap, the
/// ladder's 8 (`design::SM`, which is `anatomy::GAP`, "the room between the parts of a card"). It was 12 (`PART`) between the head, the body and the composer, and 8 between the
/// blocks of the body.
pub const BLOCK: f64 = 8.0;
/// The head of the Schedules card: a tile, a name and a line under it.
pub const HEADER: f64 = 38.0;
/// The head of an agent's card: ONE line, the mark, the name, how it stands and the way out.
pub const HEAD_ROW: f64 = 28.0;
/// Between that line and the line of facts under it: the ladder's 4 (`design::XS`, `anatomy::ROW_GAP`).
pub const HEAD_GAP: f64 = 4.0;
/// The field the reply is written in, with the send inside it: as tall as the Thread's field is at the card's scale, on the 4-point grid.
pub const REPLY: f64 = 36.0;
/// The row of buttons of a card that has no pane to answer in (an agent outside Cursio, a computer that cannot be
/// reached), and the one under the list of the Schedules card.
pub const FOOTER: f64 = 28.0;
/// A few points over what the body counts: the layout rounds, and what is cut off at the bottom of the body would show.
pub const BODY_SLACK: f64 = 2.0;
/// The least and the most a card is tall.
pub const CARD_MIN: f64 = 120.0;
pub const CARD_MAX: f64 = 640.0;
/// A line of the text the card is written in.
pub const LINE: f64 = 18.0;
/// The one label of the card, over the stack of asks: `anatomy::label` (11 points, the faint ink, a line of 14), the one quiet style; there is no bold label.
pub const LABEL: f64 = 14.0;
/// Between a title (`ASKED`) and what it is over: the ladder's 4 (`design::XS`).
pub const LABEL_GAP: f64 = 4.0;
/// The row that opens something (`Thought ›`, `3 helpers ›`): one line of the text the card is written in (`LINE`).
pub const ACTIVITY: f64 = 18.0;
/// The ONE line of facts under the head's line: where the agent is, for how long, what its Thread runs on and, last, what the session cost, in a line of `anatomy::SUB_LINE`
/// (16), the second line of a card (`rail_ui::chips`). It was a row of four chips, 20 high.
pub const FACTS: f64 = 16.0;
/// Between the head (its line, and the facts when it has them) and the rule that closes it: the one gap of the card (`BLOCK`), so that the rule has the same room above it as
/// below it. And the rule's thickness (`design::divider`).
pub const RULE_GAP: f64 = BLOCK;
pub const RULE: f64 = 1.0;
/// What is used of the limits of the agent (see `limits`), with its bars, when it has told.
pub const LIMITS: f64 = 26.0;
/// An answer the agent offers is a row as tall as the field the reply is written in (`REPLY`).
pub const OPTION: f64 = 36.0;
/// The room between the answers of an ask: the rows of a list in a card are `anatomy::ROW_GAP` apart (`design::XS`, 4; it was 6, which is on no ladder).
pub const OPTION_GAP: f64 = 4.0;
/// The note that says why an agent is not heard from, with its button.
pub const SILENCE: f64 = 58.0;
pub const TAIL_LINE: f64 = 14.0;
/// The padding of the box that shows the screen.
pub const TAIL_PAD: f64 = 16.0;
/// How many lines the card gives to what the agent said, to what it was asked, and to its question.
pub const SAID_LINES: usize = 3;
pub const TASK_LINES: usize = 1;
pub const QUESTION_LINES: usize = 2;
/// What one line of the card holds, about, in letters: the number that `lines_of` counts the lines of a text by.
const LETTERS_A_LINE: usize = 46;
/// What the lines the card gives to what the agent said hold, in letters. `lines_of` counts a text as `SAID_LINES` lines up to here, and
/// `Gone::words` cuts the line of why of a computer that cannot be reached to what is left of it, so that what the card's ellipsis eats is never
/// the exit that ends that line: one number for the count and for the cut.
pub const SAID_ROOM: usize = SAID_LINES * LETTERS_A_LINE;

/// How many lines a text takes in the card, up to `most`. A line holds cells, and a han takes two of them and a mark that goes on its letter none.
pub fn lines_of(text: &str, most: usize) -> usize {
    let lines: usize = text
        .lines()
        .map(|line| unicode_width::UnicodeWidthStr::width(line).div_ceil(LETTERS_A_LINE).max(1))
        .sum();
    lines.clamp(1, most)
}

/// What the card shows of an answer that has `most` lines, cut so that its end has ONE ellipsis. `last_reply_snippet` ends a line it cut with an
/// ellipsis, and the box that shows the answer ends what it drops with one of its own: a snippet of two lines whose first was cut drew
/// `\u{2026}\u{2026}` (the owner's picture of 2026-11-07). Here a line is cut by the same count `lines_of` uses, what is left out is ONE mark at the
/// end of what is kept, and the box has nothing left to cut. A text that fits is given back as it is, with a run of marks at its end made one.
pub fn one_mark(text: &str, most: usize) -> String {
    use unicode_segmentation::UnicodeSegmentation as _;
    use unicode_width::UnicodeWidthStr as _;
    const MARK: char = '\u{2026}';
    let most = most.max(1);
    let rows_of = |line: &str| line.width().div_ceil(LETTERS_A_LINE).max(1);
    // The line closed with one mark within `rows` rows: what is there stays, a mark it carried is not said twice, and when it is too long it is
    // cut at a whole cluster to leave one cell for the mark.
    let closed = |line: &str, rows: usize| -> String {
        let room = rows * LETTERS_A_LINE;
        let bare = line.trim_end().trim_end_matches(MARK).trim_end();
        let (mut head, mut cells) = (String::new(), 0);
        for cluster in bare.graphemes(true) {
            let wide = cluster.width();
            if cells + wide + 1 > room {
                break;
            }
            head.push_str(cluster);
            cells += wide;
        }
        format!("{}{MARK}", head.trim_end())
    };
    let mut kept: Vec<(&str, usize)> = Vec::new();
    let mut used = 0;
    for line in text.lines() {
        let rows = rows_of(line);
        if used + rows <= most {
            kept.push((line, rows));
            used += rows;
            continue;
        }
        // It does not fit whole. The rows that are left take its head and the mark; with none left, the last line that was kept takes the mark.
        let last = if used < most { closed(line, most - used) } else {
            match kept.pop() {
                Some((line, rows)) => closed(line, rows),
                None => String::new(),
            }
        };
        let mut said: Vec<&str> = kept.iter().map(|(line, _)| *line).collect();
        said.push(&last);
        return said.join("\n");
    }
    let said = kept.iter().map(|(line, _)| *line).collect::<Vec<_>>().join("\n");
    let bare = said.trim_end_matches(MARK);
    if said.len() - bare.len() > MARK.len_utf8() { format!("{bare}{MARK}") } else { said }
}

/// Whether the card has a line of limits to say: the first thing in its body. What the session cost is no part of it any more: it is the last fact of
/// the quiet line under the head (`facts_line`), and the black chip it had in the strip of the limits is gone (`build167_surfaces_strip_and_rail_card`).
pub fn limits_told(agent: &Agent) -> bool {
    crate::limits::line_for(&agent.name).is_some()
}

/// Where an agent is and for how long: the computer when it is not this one, the folder, the name of the seat it is, how long it has been in the
/// state it is in (not for an idle agent that has been so for under a minute), and that its state is a guess from its screen. It was the line under
/// the name in the head of the card (`tmp \u{b7} 4h 39m`); it is the first part of the line of facts now (`facts_line`). Each part says what it is, which is
/// how the chips of the card give way when it is narrow (`rail_ui::chips`).
pub fn about_of(agent: &Agent) -> Vec<(Fact, String)> {
    let mut parts: Vec<(Fact, String)> = Vec::new();
    if let Some(machine) = crate::tabs::non_empty(agent.machine()) {
        parts.push((Fact::Machine, machine.to_string()));
    }
    if let Some(place) = crate::tabs::non_empty(agent.place.as_deref()) {
        parts.push((Fact::Folder, folder_words(place)));
    }
    // A seat is what it is called; what it is goes in the line under.
    if crate::tabs::non_empty(agent.seat.as_deref()).is_some()
        && let Some(name) = crate::tabs::non_empty(Some(agent.name.as_str()))
    {
        parts.push((Fact::Seat, name.to_string()));
    }
    if agent.look != Look::Idle || agent.for_secs >= 60 {
        parts.push((Fact::Age, crate::elapsed::span(agent.for_secs)));
    }
    if agent.guessed {
        parts.push((Fact::Guess, "from its screen".to_string()));
    }
    parts
}

/// What a part of the line of facts is. It says how the part gives way when the card is narrow: the guess first, then the seat and the computer; the age never, and
/// the folder is cut by the line and never dropped. The model and the cost are parts of `facts_line` only: the card's own line (`place_line`) has neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    /// The computer the agent is on, when that is not this one.
    Machine,
    /// The folder it is in.
    Folder,
    /// The name of the seat it is.
    Seat,
    /// For how long it has been in the state it is in.
    Age,
    /// That its state is a guess from its screen.
    Guess,
    /// What its Thread runs on: the model, and its effort after a middle dot.
    Model,
    /// What the session cost.
    Cost,
}

/// The ONE quiet line under the head of an agent's card, as the parts of it in the order it is read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactsLine {
    /// Where the agent is, for how long, and what its Thread runs on (`~`, `39s`, `deepseek-official \u{b7} high`).
    pub parts: Vec<String>,
    /// What each of the `parts` is, one for one.
    pub facts: Vec<Fact>,
    /// What the session cost, when it is known: the last of the line. The card's own line under the head (`place_line`) has no cost: the details of the card show it (`details`).
    pub cost: Option<String>,
}

impl FactsLine {
    /// The line as one text: the parts, then the cost, a middle dot between each (`~ \u{b7} 39s \u{b7} deepseek-official \u{b7} $0.22`). The card draws the
    /// parts one by one (`place_line` has no model and no cost), so only the tests read the line whole.
    #[cfg(test)]
    pub fn text(&self) -> String {
        self.parts.iter().chain(self.cost.iter()).map(String::as_str).collect::<Vec<_>>().join(" \u{b7} ")
    }
}

/// The one line of facts under the head: `about_of`, what the Thread runs on (a Terminal says no model) and, last, what the session cost (a cost
/// that was not told in dollars is never written as dollars, `cost_words`). Nothing where there is none of them.
pub fn facts_line(agent: &Agent) -> Option<FactsLine> {
    let mut about = about_of(agent);
    about.extend(agent.how.as_deref().map(str::trim).filter(|how| !how.is_empty()).map(|how| (Fact::Model, how.to_string())));
    let cost = agent.cost_words();
    let (facts, parts): (Vec<Fact>, Vec<String>) = about.into_iter().unzip();
    (!parts.is_empty() || cost.is_some()).then_some(FactsLine { parts, facts, cost })
}

/// The ONE quiet line under the head's own line: where the agent is and for how long, as `facts_line` has it without what the Thread runs on and without what the session
/// cost. A card is about the project and the agent's answer; the model and the money are for the person who asks, and stand in the details of the card (`details::rows_of`).
pub fn place_line(agent: &Agent) -> Option<FactsLine> {
    let line = facts_line(agent)?;
    let (facts, parts): (Vec<Fact>, Vec<String>) = line.facts.into_iter().zip(line.parts).filter(|(fact, _)| *fact != Fact::Model).unzip();
    (!parts.is_empty()).then_some(FactsLine { parts, facts, cost: None })
}

/// How tall the head of an agent's card is: its ONE line (the mark, the name, where it is and for how long, how it stands, the overflow and the way out) and the rule that closes it.
pub fn head_height() -> f64 {
    HEAD_ROW + RULE_GAP + RULE
}

/// One thing the body of a card says. The card is drawn from these and is as tall as they add up to, so that what is
/// said and what is counted are one list: the window cannot ask its content how tall it is, and a block that was drawn
/// and not counted is cut off at the bottom of the card.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// How much of its limits it has used.
    Limits,
    /// Why Cursio does not know how the agent is.
    Silence,
    /// What it was asked to do: the person's line of the exchange, with a `You` before it (no title over it).
    Task(String),
    /// What it said last, as prose.
    Said(String),
    /// What it is doing now.
    Activity(String),
    /// The question it asks of the user.
    Question(String),
    /// The answers it offers.
    Options,
    /// The last lines of the screen of a program that says nothing of its own.
    Screen(Vec<String>),
    /// The other asks that wait for the user.
    Stack,
    /// What stands under the agent: the helpers it told of and the panes it began (under it on the rail), as one row that opens one list.
    Kids,
    /// The command an agent asks leave to run, in the lines of a box of its own under the words that lead to it (`command_of`). Last in the
    /// list: it is drawn after the lead (`blocks_of` puts it there), not at the end of the body.
    Command(Vec<String>),
    /// What the overflow of the head holds while it is open: what can be done with the card and, under it, the model, what the session cost and what the turn did (`details`). Last in the body,
    /// as what the card has to say comes first. A shut overflow is no block: the card has no row for it.
    Details(Vec<(details::Detail, String)>),
}

impl Block {
    /// What it is called in a report of the rail.
    pub fn name(&self) -> &'static str {
        match self {
            Block::Limits => "limits",
            Block::Silence => "silence",
            Block::Task(_) => "task",
            Block::Said(_) => "said",
            Block::Activity(_) => "activity",
            Block::Question(_) => "question",
            Block::Options => "options",
            Block::Screen(_) => "screen",
            Block::Stack => "stack",
            Block::Kids => "kids",
            Block::Command(_) => "command",
            Block::Details(_) => "details",
        }
    }

    /// How tall it is, in points.
    pub fn height(&self, card: &Card) -> f64 {
        match self {
            Block::Limits => LIMITS,
            Block::Silence => SILENCE,
            Block::Task(text) => LINE * lines_of(text, TASK_LINES) as f64,
            Block::Said(text) => LINE * lines_of(text, SAID_LINES) as f64,
            Block::Activity(_) => ACTIVITY,
            Block::Question(text) => LINE * lines_of(text, QUESTION_LINES) as f64,
            Block::Options => options_height(card.menu.as_ref().map_or(0, |menu| menu.options.len())),
            Block::Screen(lines) => TAIL_PAD + TAIL_LINE * lines.len() as f64,
            Block::Stack => stack_height(&card.stack),
            Block::Kids => kids_height(&card.agent),
            // The box of the screen's lines, which is the one that draws it too (`screen_view`): one count for both.
            Block::Command(lines) => TAIL_PAD + TAIL_LINE * lines.len() as f64,
            Block::Details(rows) => details::height(details::acts_of(&card.agent).len(), rows.len()),
        }
    }
}

/// How tall the answers of a menu are, a row for each.
pub fn options_height(options: usize) -> f64 {
    options as f64 * OPTION + options.saturating_sub(1) as f64 * OPTION_GAP
}

/// Words of the Thread (the end of a reply, the last words of a helper) as the card says them: the marks they were written in are off, the way Copy
/// takes them off (`chat_msgs::plain_of`: a pair of stars, a quote's `>`, a heading's `#`; a mark that nothing answers, a star in a sum and the
/// underscores of a name stay what they are), and what is left is the lines that have words. A text that was nothing but marks is nothing. It runs
/// ONCE, on the words as the agent said them, and before they are cut to rows: a pair torn across two rows is no pair, and the cut of a text
/// made of its words is made at its words.
pub fn plain_words(text: &str) -> String {
    let plain = crate::chat_msgs::plain_of(text);
    plain.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

/// What the agent's last reply says, in the words of `plain_words`: the lines the rail kept of it, marks off.
pub fn reply_words(agent: &Agent) -> String {
    plain_words(&agent.last_reply_lines().join("\n"))
}

/// What the agent said, as the card gives it: prose. The state's own words come first when they are what has to be read
/// (what it asks, what failed); else the end of its last reply; else the state's words. Nothing when it has said nothing,
/// or only what the question over the answers says already (it is shown once).
pub fn said_of(card: &Card) -> Option<String> {
    let agent = &card.agent;
    let question = card.menu.as_ref().and_then(|menu| menu.question.as_deref());
    let repeats = |words: &str| question.is_some_and(|question| crate::menu::says_the_question(words, question));
    let message = message_of(card);
    let reply = reply_words(agent);
    let reply = Some(reply).filter(|reply| !reply.is_empty() && !repeats(reply));
    match (message, reply) {
        // An ask to run a command is said by its lead (`Wants to run`): the command has the block under it (`command_of`).
        (Some(message), reply) if reply.is_none() || matches!(agent.look, Look::Waiting | Look::Error) => {
            Some(ask_split(card).map_or_else(|| failure_words(agent.look, message).into_owned(), |(lead, _)| lead))
        }
        (_, reply) => reply,
    }
}

/// What the agent said of itself, as the card takes it: nothing while it works (its state says it), and nothing when it only says what the
/// question over the answers says already.
fn message_of(card: &Card) -> Option<&str> {
    let agent = &card.agent;
    let question = card.menu.as_ref().and_then(|menu| menu.question.as_deref());
    let repeats = |words: &str| question.is_some_and(|question| crate::menu::says_the_question(words, question));
    agent.message.as_deref().map(str::trim).filter(|said| !said.is_empty() && agent.look != Look::Working && !repeats(said))
}

/// The most lines the card gives to a command, and how many of the last letters of a line it may break at a space in rather than at the width.
pub const COMMAND_LINES: usize = 4;
const COMMAND_BREAK: usize = 10;
/// The fewest letters of a command that a message cut by an ellipsis must still show, for the card to know the message is of that command.
const COMMAND_KNOWN: usize = 6;

/// The command that an agent asks leave to run, in the lines of the block the card gives it (`Block::Command`): lines of `LETTERS_A_LINE` cells that
/// break at a space in their last ten letters, else at the width, `COMMAND_LINES` of them at most, the last one ending with an ellipsis when the command
/// goes on. None for any ask that is not a command, and for an agent that words its ask another way (`ask_split`): its card is the sentence, as it was.
pub fn command_of(card: &Card) -> Option<Vec<String>> {
    ask_split(card).map(|(_, lines)| lines)
}

/// The ask of an agent that waits for leave to run a command, in two: the words that lead to it (`Wants to run`) and the command in lines. What the
/// command is comes from what the agent does (`Now::Approval("run ...")`, which its hooks tell), and the message must END with it, or with the start of it
/// that `hooks::shorten` left (it cuts a message at 48 letters and puts an ellipsis there): a message that says it another way (Codex says what the tool is
/// for, omp says that it wants to run bash) has no split, and its card stays what it was. An ask of another verb (`edit`, `read`, `fetch`) has no command.
fn ask_split(card: &Card) -> Option<(String, Vec<String>)> {
    let agent = &card.agent;
    if agent.look != Look::Waiting || agent.gone.is_some() {
        return None;
    }
    let (doing, _) = doing_of(&agent.key)?;
    let Some(crate::activity::Now::Approval(what)) = doing.now else {
        return None;
    };
    let command = what.strip_prefix("run ")?.trim();
    // The hooks say `run a command` when the agent did not say which one (`hooks::approval_of`): that is no command to show in a box.
    if command.is_empty() || command == "a command" {
        return None;
    }
    let lead = lead_before(message_of(card)?, command)?;
    Some((lead, command_lines(command)))
}

/// The words of `message` that come before `command`, when the message ends with it, or with a start of it that an ellipsis cut. Nothing when the
/// message is the command and no more: a sentence that is no sentence is left as it is.
fn lead_before(message: &str, command: &str) -> Option<String> {
    let whole = message.strip_suffix(command);
    let cut = || {
        let stem = message.strip_suffix('\u{2026}')?;
        // The longest start of the command that the message ends with.
        (COMMAND_KNOWN..command.len()).rev().filter(|&at| command.is_char_boundary(at)).find_map(|at| stem.strip_suffix(&command[..at]))
    };
    let lead = whole.or_else(cut)?.trim_end();
    Some(lead.to_string()).filter(|lead| !lead.is_empty())
}

/// A command in the lines of its block: each of `LETTERS_A_LINE` cells at most, broken at a space in the last `COMMAND_BREAK` letters of the line when
/// there is one, else at the width (a cluster of letters is never torn, `graphemes`); at most `COMMAND_LINES`, and when it goes on past them the last one
/// ends with an ellipsis in a cell that is kept for it.
pub fn command_lines(command: &str) -> Vec<String> {
    use unicode_width::UnicodeWidthStr as _;
    let clusters: Vec<&str> = crate::graphemes::clusters(command.trim()).map(|(_, cluster)| cluster).collect();
    let width = |from: usize, to: usize| clusters[from..to].iter().map(|cluster| cluster.width()).sum::<usize>();
    let mut lines: Vec<String> = Vec::new();
    let mut start = 0;
    while start < clusters.len() && lines.len() < COMMAND_LINES {
        // A line does not begin with the blank it was broken at.
        if clusters[start] == " " {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < clusters.len() && width(start, end + 1) <= LETTERS_A_LINE {
            end += 1;
        }
        // A cluster wider than a line is a line of its own.
        end = end.max(start + 1);
        if end == clusters.len() {
            lines.push(clusters[start..end].concat());
            break;
        }
        if lines.len() + 1 == COMMAND_LINES {
            // It goes on past the last line: the line ends with an ellipsis, in the cell kept for it.
            let mut cut = end;
            while cut > start + 1 && width(start, cut) > LETTERS_A_LINE - 1 {
                cut -= 1;
            }
            lines.push(format!("{}\u{2026}", clusters[start..cut].concat().trim_end()));
            break;
        }
        // A space where the line is full ends it there; else the last space of its last ten letters; else the width.
        let from = end.saturating_sub(COMMAND_BREAK).max(start + 1);
        if clusters[end] == " " {
            lines.push(clusters[start..end].concat());
            start = end + 1;
        } else if let Some(at) = (from..end).rev().find(|&at| clusters[at] == " ") {
            lines.push(clusters[start..at].concat());
            start = at + 1;
        } else {
            lines.push(clusters[start..end].concat());
            start = end;
        }
    }
    lines
}

/// What the body of the card says, in the order it says it. `limits` is whether it has a line of limits to say.
///
/// What the agent said, or its limits, are the card; the last lines of its screen are only for a program that says
/// nothing of its own (a shell), and never for one that asks (the answers are the card) or whose screen nobody sees
/// (a chat: the shell leaves `tail` empty for it).
pub fn blocks_of(card: &Card, limits: bool) -> Vec<Block> {
    let agent = &card.agent;
    let mut blocks = Vec::new();
    if limits {
        blocks.push(Block::Limits);
    }
    if agent.silence.is_some() {
        blocks.push(Block::Silence);
    }
    // What it was asked is ONE line of the card: the person's words with their line breaks run together, cut at its end by the line itself.
    if let Some(task) = agent.task.as_deref().map(|task| task.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|task| !task.is_empty()) {
        blocks.push(Block::Task(task));
    }
    let said = said_of(card);
    if let Some(said) = said.clone() {
        blocks.push(Block::Said(said));
    }
    // The command that it asks leave to run, in a box of its own right under the words that lead to it (build161 item 5).
    if let Some(command) = command_of(card) {
        blocks.push(Block::Command(command));
    }
    // What it does and what the turn has done, in the words every place has for it (`activity`), without the subagents the turn started when the card has its
    // one row over what stands under the agent: that row says them, and the card says a thing once. The trail of steps that its hooks
    // told is for an agent that the model knows nothing of: a server that does not say what an agent does.
    let kin = kin_count(agent);
    let activity = if doing_of(&agent.key).is_some() {
        work_words(agent, kin > 0)
    } else {
        agent.activity.as_deref().map(str::trim).filter(|activity| !activity.is_empty()).map(str::to_string)
    };
    let menu = card.menu.as_ref().filter(|menu| {
        !menu.options.is_empty() || menu.question.as_deref().map(str::trim).is_some_and(|question| !question.is_empty())
    });
    // It is the card's own line while the agent works (it has no answer yet, and this is what it is at) and where it is all the card has to say. Beside an answer or a question it is
    // a detail of them, and stands in the overflow of the head (`Block::Details`).
    let mut doing = None;
    if let Some(activity) = activity {
        if agent.look == Look::Working || (said.is_none() && menu.is_none()) {
            blocks.push(Block::Activity(activity));
        } else {
            doing = Some(activity);
        }
    }
    match menu {
        Some(menu) => {
            if let Some(question) = menu.question.as_deref().map(str::trim).filter(|question| !question.is_empty()) {
                blocks.push(Block::Question(question.to_string()));
            }
            if !menu.options.is_empty() {
                blocks.push(Block::Options);
            }
        }
        None if !limits && said.is_none() && !card.tail.is_empty() => {
            blocks.push(Block::Screen(card.tail.clone()));
        }
        None => {}
    }
    if !card.stack.others.is_empty() {
        blocks.push(Block::Stack);
    }
    if kin > 0 {
        blocks.push(Block::Kids);
    }
    if details_open(&agent.key) {
        blocks.push(Block::Details(details::rows_of(agent, doing)));
    }
    blocks
}

/// What the agent does and what its turn has done, in the words of `activity::View::work`. With `says_helpers` (the card has its one row over the helpers, which says
/// the subagents that the turn started) the tally is told without them, and a turn that did nothing else than think and start them is not made a line of its
/// thoughts in their place: the line is gone, and the row says the rest.
fn work_words(agent: &Agent, says_helpers: bool) -> Option<String> {
    if !says_helpers {
        return agent.say(|view| view.work());
    }
    let (mut doing, quiet) = doing_of(&agent.key)?;
    if doing.tally.agents > 0 {
        doing.tally.agents = 0;
        if doing.tally.only_thinking() {
            doing.tally.thoughts = 0;
        }
    }
    let view = crate::activity::View {
        state: agent.look.state(),
        doing: Some(&doing),
        message: agent.message.as_deref(),
        quiet: std::time::Duration::from_secs(quiet),
    };
    view.work()
}

/// How tall the body is for these blocks: the blocks, the gaps between them and a little over; nothing when it has none.
pub fn body_height(blocks: &[Block], card: &Card) -> f64 {
    if blocks.is_empty() {
        return 0.0;
    }
    blocks.iter().map(|block| block.height(card)).sum::<f64>() + BLOCK * (blocks.len() - 1) as f64 + BODY_SLACK
}

/// What stands inside the capsule the reply is written in, besides the field, from left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Shows the pane of the agent in the window.
    Open,
    /// Tells the agent to stop what it is doing.
    Stop,
    /// Takes what it did off the rail.
    Seen,
    /// Sends what was written.
    Send,
}

impl Tool {
    /// What it is called in a report of the rail.
    pub fn name(self) -> &'static str {
        match self {
            Tool::Open => "open",
            Tool::Stop => "stop",
            Tool::Seen => "seen",
            Tool::Send => "send",
        }
    }
}

/// What is in the capsule of an agent: to open its pane, to stop it while it works or waits, to mark what it did as seen
/// once it is over, and to send. An agent outside Cursio and the entry of a computer that cannot be reached have no
/// capsule: they have no pane to answer in.
pub fn tools_of(agent: &Agent) -> Vec<Tool> {
    if agent.outside.is_some() || agent.gone.is_some() {
        return Vec::new();
    }
    let mut tools = vec![Tool::Open];
    match agent.look {
        Look::Working | Look::Waiting => tools.push(Tool::Stop),
        Look::Done | Look::Error => tools.push(Tool::Seen),
        Look::Idle => {}
    }
    tools.push(Tool::Send);
    tools
}

/// What the arrow in the reply field says it opens, as its tip: the Thread, for an agent whose Thread says what it runs on (`how`: a Terminal has
/// no Thread and says nothing), and else Cursio's pane. The arrow stood among a check and a send with no word (the owner's A613).
pub fn open_words(agent: &Agent) -> &'static str {
    if agent.how.is_some() { tr!("Open in Thread") } else { tr!("Open in Cursio") }
}

/// How tall the part under the body is: the capsule the reply is written in, and nothing under it. An agent outside
/// Cursio has no pane to answer in, and nor has the entry of a computer that cannot be reached: a row of buttons instead.
pub fn composer_height(agent: &Agent) -> f64 {
    if agent.outside.is_some() || agent.gone.is_some() { FOOTER } else { REPLY }
}

/// How tall the card is, from what it has to say.
pub fn card_height(card: &Card) -> f64 {
    card_height_with(card, limits_told(&card.agent))
}

/// The same, told whether it has a line of limits to say (the first thing in its body).
///
/// The card is a column of sections with `BLOCK` between them and no line but the head's own rule: the head (its line and the line of facts), the body (when it has
/// anything to say) and the composer.
pub fn card_height_with(card: &Card, limits: bool) -> f64 {
    let agent = &card.agent;
    if is_list(agent.key.1) {
        return crate::runs_inbox::card_height(&card.runs);
    }
    let blocks = blocks_of(card, limits);
    let mut sections = vec![head_height()];
    if !blocks.is_empty() {
        sections.push(body_height(&blocks, card));
    }
    sections.push(composer_height(agent));
    let inside = sections.iter().sum::<f64>() + BLOCK * (sections.len() - 1) as f64;
    (PAD * 2.0 + INSET * 2.0 + inside).clamp(CARD_MIN, CARD_MAX)
}

fn fit(size: (f64, f64), area: Frame) -> (f64, f64) {
    (
        size.0.min(area.w - EDGE * 2.0).max(1.0),
        size.1.min(area.h - EDGE * 2.0).max(1.0),
    )
}

/// Where along the edge the rail is, from 0 at the top to 1 at the bottom of
/// the free part of the screen. The middle is where it begins, and where the
/// header's button puts it back.
pub const MIDDLE: f64 = 0.5;

/// What the rail's place counts from: the least a rail is tall, halved. A
/// place is where the middle of the rail is, so that the pill and the sliver it
/// shrinks to stay level with each other wherever they are.
const HALF: f64 = 30.0;

/// The place of the middle of a rail along the edge, in the system's
/// coordinates (which count upwards), for `at`.
pub fn middle_of(area: Frame, at: f64) -> f64 {
    let top = area.y + area.h - EDGE - HALF;
    let bottom = area.y + EDGE + HALF;
    top - (top - bottom).max(0.0) * at.clamp(0.0, 1.0)
}

/// How far down the free part of the screen a rail is whose middle is at
/// `middle`: the other way round from `middle_of`.
pub fn at_of(area: Frame, middle: f64) -> f64 {
    let top = area.y + area.h - EDGE - HALF;
    let bottom = area.y + EDGE + HALF;
    if top - bottom < 1.0 {
        return MIDDLE;
    }
    ((top - middle) / (top - bottom)).clamp(0.0, 1.0)
}

/// Where a window `h` tall goes along the edge for `at`: its middle is where
/// the rail's is, and it is kept within the screen.
fn along(area: Frame, h: f64, at: f64) -> f64 {
    // The window has a margin, which is not part of what is to be apart.
    let lowest = area.y + EDGE - PAD;
    let highest = (area.y + area.h - EDGE + PAD - h).max(lowest);
    (middle_of(area, at) - h / 2.0).clamp(lowest, highest)
}

/// The rail hugs the chosen edge, at `at` along it (the middle, unless the
/// user moved it), within `area`, the part of a screen that is not under the
/// menu bar nor the Dock (and so never under the notch). `size` is the rail's
/// window, margins and all: the pill stands against the edge of the screen,
/// with no air between (the window has no margin on that side, as the
/// sliver's has none), and is `PAD` inside the window on the other three.
pub fn rail_frame(area: Frame, size: (f64, f64), side: Side, at: f64) -> Frame {
    let (w, h) = fit(size, area);
    let x = match side {
        Side::Left => area.x,
        Side::Right => area.x + area.w - w,
    };
    Frame { x, y: along(area, h, at), w, h }
}

/// The bubble opens on the inner side of the rail, `APART` from it, level with the
/// tile that it is of (`level` is the height of its tile, in the system's
/// coordinates), and is kept inside `area`.
pub fn card_frame(area: Frame, rail: Frame, size: (f64, f64), side: Side, level: f64) -> Frame {
    card_frame_with(area, rail, size, side, level, APART)
}

/// The same with `apart` between the window's box and the rail's pill: the card that is part of the plate has none (`plate::plate`).
pub fn card_frame_with(area: Frame, rail: Frame, size: (f64, f64), side: Side, level: f64, apart: f64) -> Frame {
    let (w, h) = fit(size, area);
    // The windows have margins, which are not part of what is to be apart.
    let x = match side {
        Side::Left => rail.x + rail.w - PAD + apart - PAD,
        Side::Right => rail.x + PAD - apart + PAD - w,
    };
    let lowest = area.y + EDGE - PAD;
    let highest = (area.y + area.h - EDGE + PAD - h).max(lowest);
    Frame { x, y: (level - h / 2.0).clamp(lowest, highest), w, h }
}

// ---- the sliver -----------------------------------------------------------

/// How wide the sliver is that the rail rests as: a thin tab of glass against the edge of the screen. It is a place to aim at, and says nothing of the agents but
/// by its one dot; a hand has `NEAR` more.
pub const SLIVER_WIDTH: f64 = 8.0;
/// How tall it is, whatever the agents are: enough to be found at the edge, and no more.
pub const SLIVER_HEIGHT: f64 = 126.0;
/// The dot on it, while something waits for the person.
pub const SLIVER_DOT: f64 = 6.0;

/// How the one dot on the sliver looks, if it has one. An agent that asks is told first, because the person can answer it, and one that failed second. What is
/// done has no dot (it is a peek, `peek`), what works has none (nothing is asked of the person), and a slot that is muted counts as neither (`Tally::of`).
pub fn sliver_dot(tally: &Tally) -> Option<Look> {
    if tally.waiting > 0 {
        Some(Look::Waiting)
    } else if tally.failed > 0 {
        Some(Look::Error)
    } else {
        None
    }
}

/// Whether the rail is at rest, as the sliver: no card is open, the user did not ask for the rail with the key, the pointer is not on it, and it is not pinned out (a
/// pull let go of past the threshold keeps it as the pill, `pull`). What waits for the person does not open it: that is the dot on the sliver (`sliver_dot`) and a
/// plate that comes out for a few seconds (`peek`), as what is done is.
pub fn tucked(show: Show, card_open: bool, forced: bool, hovered: bool, pinned: bool) -> bool {
    show != Show::Never && !card_open && !forced && !hovered && !pinned
}

/// The sliver's window: a margin on the side that faces the screen, where its shadow falls, and none on the side at the edge, so that it does not reach into a
/// neighbouring display.
pub fn sliver_size() -> (f64, f64) {
    (PAD + SLIVER_WIDTH, PAD * 2.0 + SLIVER_HEIGHT)
}

/// Where the sliver's window goes: against the edge of `area`, at `at` along it, as the pill is.
pub fn sliver_frame(area: Frame, side: Side, at: f64) -> Frame {
    let (w, h) = sliver_size();
    let x = match side {
        Side::Left => area.x,
        Side::Right => area.x + area.w - w,
    };
    Frame { x, y: along(area, h, at), w, h }
}

/// How far from the plate the pointer is still taken to be on it. The sliver
/// is slim, and a hand does not aim at points.
const NEAR: f64 = 8.0;

/// Whether the pointer, at `at` (in the system's coordinates), is on the rail
/// whose window is `frame`: on the plate that stands against the edge (the
/// pill, the sliver it shrinks to, or the pill with its card), or within a
/// hand's reach of it. The window's margin on its inner side, above and below
/// is not the plate. Past the edge of the screen there is nothing to be on:
/// the plate is not reached from the display next to it.
pub fn on_the_rail(frame: Frame, side: Side, at: (f64, f64)) -> bool {
    let (left, right) = match side {
        Side::Left => (frame.x, frame.x + frame.w - PAD + NEAR),
        Side::Right => (frame.x + PAD - NEAR, frame.x + frame.w),
    };
    let (bottom, top) = (frame.y + PAD - NEAR, frame.y + frame.h - PAD + NEAR);
    at.0 >= left && at.0 <= right && at.1 >= bottom && at.1 <= top
}

/// Which edge the rail is dragged to: the one the pointer is nearer to.
pub fn side_near(area: Frame, pointer_x: f64) -> Side {
    if pointer_x < area.x + area.w / 2.0 { Side::Left } else { Side::Right }
}

/// Whether the pointer, at `at`, is within `margin` of the rail whose window is
/// `frame`: close enough that it may be on its way to it.
pub fn near_the_rail(frame: Frame, at: (f64, f64), margin: f64) -> bool {
    at.0 >= frame.x - margin
        && at.0 <= frame.x + frame.w + margin
        && at.1 >= frame.y - margin
        && at.1 <= frame.y + frame.h + margin
}

/// How often the pointer is looked for, in milliseconds.
pub const LOOK_EVERY: u64 = 90;
/// How often it is looked for when it is at rest far from the rail: a hand that
/// does not move is not going anywhere, and a computer that wakes eleven times
/// a second to see that is a computer that is not at rest.
pub const LOOK_AT_REST: u64 = 250;
/// How far from the rail the pointer is not on its way to it, in points.
pub const FAR_FROM_RAIL: f64 = 220.0;
/// How many looks in a row the pointer has to be where it was for it to be at rest.
const AT_REST: u32 = 8;

/// When to look for the pointer again, in milliseconds: soon while it is on the
/// rail, near it, or has just moved; later when it has been still for a while,
/// far from the rail.
pub fn look_again_in(on_the_rail: bool, near: bool, still: u32) -> u64 {
    if on_the_rail || near || still < AT_REST { LOOK_EVERY } else { LOOK_AT_REST }
}
/// How many looks in a row the pointer has to be on the rail for it to be
/// taken to have come: a hand that crosses the edge on its way somewhere
/// else does not open it.
const DWELL: u32 = 2;
/// How many looks in a row it has to be off the rail for it to be taken to
/// have gone: the rail changes size under the pointer when it opens, and a
/// hand slips.
const GRACE: u32 = 7;

/// Whether the pointer is taken to be on the rail, from one look to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    on: bool,
    near: u32,
    away: u32,
}

impl Pointer {
    /// What a look says (`inside`: the pointer is on the rail), and whether
    /// the pointer is taken to be on it now.
    pub fn seen(&mut self, inside: bool) -> bool {
        if inside {
            self.away = 0;
            if !self.on {
                self.near += 1;
                self.on = self.near >= DWELL;
            }
        } else {
            self.near = 0;
            if self.on {
                self.away += 1;
                if self.away >= GRACE {
                    self.on = false;
                    self.away = 0;
                }
            }
        }
        self.on
    }

    /// It is told: a test says where the pointer is.
    pub fn set(&mut self, on: bool) {
        *self = Pointer { on, near: 0, away: 0 };
    }
}

/// Where the tile of the agent at `at` (counting from the top) is, in the
/// system's coordinates, given the rail's frame and the number of agents.
pub fn dot_level(rail: Frame, at: usize) -> f64 {
    // From the top of the window: the margin, the padding of the pill, and
    // the tiles above.
    let from_top = PAD + PILL_PAD + at as f64 * (DOT + DOT_GAP) + DOT / 2.0;
    rail.y + rail.h - from_top
}

/// The tile the pointer, at `at` (in the system's coordinates), is on, counting from the top: given the rail's window and
/// how many slots the pill has. None on the glass between two tiles, off the pill, and on the chip that says how many more
/// there are, which has no bubble.
pub fn slot_at(rail: Frame, side: Side, slots: usize, at: (f64, f64)) -> Option<usize> {
    // The column of tiles is what stands against the edge; the rest of the window is the card's, or a margin.
    let (left, right) = match side {
        Side::Left => (rail.x, rail.x + PILL_WIDTH),
        Side::Right => (rail.x + rail.w - PILL_WIDTH, rail.x + rail.w),
    };
    if at.0 < left || at.0 > right {
        return None;
    }
    let (shown, _) = seats(slots);
    (0..shown).find(|&slot| (at.1 - dot_level(rail, slot)).abs() <= DOT / 2.0)
}

/// The hand the pointer wears over the rail. A press on the glass between and round the tiles takes the rail along the edge, and the open hand says
/// so; while it is being taken the hand is closed; a press on a tile picks it, and the tile keeps the pointing hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Open,
    Closed,
    Pointing,
}

/// The hand for a pointer that is on a tile (`on_a_tile`) or on the glass, while the rail is taken along the edge (`carried`) or is not. A press that
/// began on a tile and has moved is the rail's, so the closed hand is worn wherever the pointer is while it is carried.
pub fn hand(on_a_tile: bool, carried: bool) -> Hand {
    match (carried, on_a_tile) {
        (true, _) => Hand::Closed,
        (false, true) => Hand::Pointing,
        (false, false) => Hand::Open,
    }
}

thread_local! {
    /// Whether a hand is taking the rail along the edge now (`Shell::grab_rail` says it): the pill reads it for the hand it wears.
    static CARRIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a hand is taking the rail along the edge.
pub fn carried() -> bool {
    CARRIED.with(std::cell::Cell::get)
}

/// Says that a hand takes the rail along the edge, or lets go of it; whether that was news.
pub fn set_carried(on: bool) -> bool {
    CARRIED.with(|carried| carried.replace(on)) != on
}

// ---- a key for each tile ---------------------------------------------------

/// How many tiles have a key: Ctrl-Opt-1 to Ctrl-Opt-9, which open the card of the first nine tiles in the order they are drawn.
pub const TILE_KEYS: usize = 9;

/// The key of the `number`th tile (counting from 1), if it has one: Ctrl and Option held with the digit.
pub fn tile_hotkey(number: usize) -> Option<crate::hotkey::Hotkey> {
    if !(1..=TILE_KEYS).contains(&number) {
        return None;
    }
    crate::hotkey::parse(&format!("ctrl-alt-{number}")).ok()
}

/// How many tiles the pill draws for these agents (the chip that says how many more there are is no tile): what the keys of the tiles follow.
pub fn drawn_tiles(agents: &[Agent]) -> usize {
    seats(slot_count(agents)).0
}

/// What the key of the `number`th tile does (counting from 1, in the order the tiles are drawn): it opens that tile's card, or puts it away when that
/// is the card that a key brought and is open (the same key again, as the inbox key does), and does nothing for a number that has no tile drawn: the
/// key was pressed as the tiles changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileKey {
    Open(Key),
    Close,
    Nothing,
}

/// What the key of the `number`th tile does, given the agents the pill is drawn from and the card that a key brought, if one is open.
pub fn tile_key(agents: &[Agent], number: usize, brought: Option<&Key>) -> TileKey {
    let drawn = drawn_tiles(agents);
    let Some(head) = number.checked_sub(1).filter(|at| *at < drawn).and_then(|at| heads(agents).into_iter().nth(at)) else {
        return TileKey::Nothing;
    };
    if brought == Some(&head.key) { TileKey::Close } else { TileKey::Open(head.key) }
}

/// Brings the keys that are held for the tiles in line with the tiles that there are. `held[n - 1]` is what the key of the `n`th tile got: its
/// registration, or `None` where the system would not give it (another program has it). A tile that is gone gives its key back (the registration is
/// dropped), a tile that came asks for its key with `register` (which is given the tile's number, from 1), and a key that was refused is not asked
/// for again while its tile stands, and says nothing: that tile has no chip (`tile_key_chip`). With the keys off (`on` false) none is held.
#[cfg(any(target_os = "macos", test))]
pub fn keep_tile_keys<R>(held: &mut Vec<Option<R>>, on: bool, tiles: usize, mut register: impl FnMut(usize) -> Option<R>) {
    let wanted = if on { tiles.min(TILE_KEYS) } else { 0 };
    held.truncate(wanted);
    while held.len() < wanted {
        let number = held.len() + 1;
        held.push(register(number));
    }
}

thread_local! {
    /// Which tiles have a key that works, by place (`tile_keys_work`): the bubble of a tile shows the key only when it does.
    static TILE_KEYS_WORK: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Says which of the tiles have a key that works, from the first: `held` is what `keep_tile_keys` keeps.
#[cfg(any(target_os = "macos", test))]
pub fn tile_keys_work<R>(held: &[Option<R>]) {
    let work: Vec<bool> = held.iter().map(Option::is_some).collect();
    TILE_KEYS_WORK.with(|known| *known.borrow_mut() = work);
}

/// How the key of the tile at `slot` (counting from the top, from 0) is written for its bubble, `⌃⌥1`: none where the tile has no key that works.
pub fn tile_key_chip(slot: usize) -> Option<String> {
    TILE_KEYS_WORK.with(|known| known.borrow().get(slot).copied()).filter(|works| *works)?;
    Some(tile_hotkey(slot + 1)?.describe())
}

// ---- files let go on a tile ------------------------------------------------

/// What the bubble of a tile says while a file is dragged over it: what letting go does.
pub const DROP_WORDS: &str = tr_const!("Drop it in its reply");

/// Whether a file that is let go on the tile of `agent` has anywhere to go: its card has a reply to write the path in. An agent that runs outside Cursio and
/// the entry of a computer that cannot be reached have a row of buttons in place of one (`tools_of`), and the entry of the schedules' runs has none, so a drag
/// over their tiles lights nothing and says nothing, and a drop on them is no drop. The list of what happened while away has none either.
pub fn takes_a_drop(agent: &Agent) -> bool {
    !is_list(agent.key.1) && !tools_of(agent).is_empty()
}

/// The bubble of a tile that a file is dragged over: one line, what letting go does. The lit square says which tile it is.
pub fn drop_tip_lines() -> Vec<TipLine> {
    vec![TipLine { words: tr!(DROP_WORDS).to_string(), tone: TipTone::Plain }]
}

/// What the bubble of the tile at `slot` (counted from the top) says: while files are dragged over it (`dropping` is the place of that tile) what letting go
/// does, with no key on it; else what the pointer's rest says, and the key that opens the card where it has one that works.
pub fn tip_of(head: &Agent, slot: usize, dropping: Option<usize>, said: Option<&crate::limits::Said>) -> Tip {
    if dropping == Some(slot) {
        Tip { key: head.key.clone(), lines: drop_tip_lines(), chip: None }
    } else {
        Tip { key: head.key.clone(), lines: tip_lines(head, said), chip: tile_key_chip(slot) }
    }
}

/// A path as it stands in a line of words: as it is, and in double quotes where a name in it has a space or another blank, so that it reads as ONE path.
/// A path that has a double quote in it is put in single quotes instead, and one that has both is in double quotes with each of those marked by a backslash.
pub fn quoted_path(path: &std::path::Path) -> String {
    let name = path.to_string_lossy();
    if !name.chars().any(char::is_whitespace) {
        return name.into_owned();
    }
    match (name.contains('"'), name.contains('\'')) {
        (false, _) => format!("\"{name}\""),
        (true, false) => format!("'{name}'"),
        (true, true) => format!("\"{}\"", name.replace('"', "\\\"")),
    }
}

/// What the reply says after files were let go on a tile: each path (a folder is one too), quoted where its name has a blank, side by side as the one-line
/// reply holds them, and a space after the last so that what the person writes next is not run into it. None for no path.
pub fn drop_words(paths: &[std::path::PathBuf]) -> Option<String> {
    if paths.is_empty() {
        return None;
    }
    let words: Vec<String> = paths.iter().map(|path| quoted_path(path)).collect();
    Some(format!("{} ", words.join(" ")))
}

/// What is typed into a reply that holds `typed` already, for a drop of `paths`: the words of `drop_words`, with a space before them when the reply
/// has words that do not end in a blank (they are not run into the first path).
pub fn drop_text(typed: &str, paths: &[std::path::PathBuf]) -> Option<String> {
    let words = drop_words(paths)?;
    let join = if typed.is_empty() || typed.ends_with(char::is_whitespace) { "" } else { " " };
    Some(format!("{join}{words}"))
}

/// What the bubble is made of, in points. The window cannot ask its content how big it is, so, as the card's is, the bubble
/// is counted.
/// They are the room of step 1 (`design::POP`: 12 across and `HALF` above and below), where the bubble had 9 above and below (build168, s8).
pub const TIP_INSET_X: f64 = crate::design::POP.pad.across as f64;
pub const TIP_INSET_Y: f64 = crate::design::POP.pad.down as f64;
/// The first line (who the tile is and how it stands) and each of the others.
pub const TIP_TITLE_LINE: f64 = 18.0;
pub const TIP_LINE: f64 = 16.0;
pub const TIP_TITLE_SIZE: f64 = 12.5;
pub const TIP_TEXT_SIZE: f64 = 12.0;
/// The dot before the first line's sentence (the state's, 7 points: under the 8 of a round thing that is a shape and not a capsule), and the gap
/// between it and the sentence.
pub const TIP_DOT: f64 = 7.0;
pub const TIP_DOT_GAP: f64 = 8.0;
/// The key of a tile, in its bubble, is one cap at the end of the first line (`controls::key_cap`, 11 points, as high as the line): the gap before it, and
/// the room it takes, counted as the words are: its text at that size, the cap's room at both sides and a little over for the mark that is drawn in
/// the place of the Control sign.
pub const TIP_CHIP_SIZE: f64 = 11.0;
pub const TIP_CHIP_GAP: f64 = 8.0;
fn chip_width(chip: &str) -> f64 {
    words_width(chip, TIP_CHIP_SIZE) + 2.0 * 4.0 + 6.0
}
/// The least and the most wide the bubble is, without its margins; longer words are cut short with an ellipsis.
pub const TIP_LEAST: f64 = 96.0;
pub const TIP_MOST: f64 = 288.0;

/// How wide `words` are when set at `size`, about: counted by the kind of letter, since the window is made before anything is
/// drawn in it. A little over is better than a little under, which cuts the last letters off.
pub(crate) fn words_width(words: &str, size: f64) -> f64 {
    let ems: f64 = words
        .chars()
        .map(|ch| match ch {
            'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | ' ' | '\u{b7}' => 0.29,
            't' | 'f' | 'r' | '(' | ')' | '-' | '/' | '[' | ']' => 0.37,
            'm' | 'w' | '%' | '@' => 0.86,
            'M' | 'W' => 0.92,
            'A'..='Z' => 0.7,
            '0'..='9' => 0.6,
            ch if ch.is_ascii() => 0.58,
            ch if u32::from(ch) >= 0x2e80 => 1.05,
            _ => 0.64,
        })
        .sum();
    ems * size
}

/// The bubble's window, margins and all: as wide as its longest line (between `TIP_LEAST` and `TIP_MOST`), and as tall as
/// its lines. A first line that has the state's dot before it is that much longer (`TIP_DOT` and its gap). The window draws bubbles through
/// `tip_size_with_chip`; this is the same for a bubble with no key on it, which is what the tests of the sizes ask for.
#[cfg(test)]
pub fn tip_size(lines: &[TipLine]) -> (f64, f64) {
    tip_size_with_chip(lines, None)
}

/// `tip_size` for a bubble that has the key of its tile at the end of the first line: that line is the cap and the gap before it longer.
pub fn tip_size_with_chip(lines: &[TipLine], chip: Option<&str>) -> (f64, f64) {
    let longest = lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let dot = if at == 0 && matches!(line.tone, TipTone::State(_)) { TIP_DOT + TIP_DOT_GAP } else { 0.0 };
            let key = if at == 0 { chip.map_or(0.0, |chip| TIP_CHIP_GAP + chip_width(chip)) } else { 0.0 };
            dot + key + words_width(&line.words, if at == 0 { TIP_TITLE_SIZE } else { TIP_TEXT_SIZE })
        })
        .fold(0.0, f64::max);
    let wide = (longest + 6.0 + 2.0 * TIP_INSET_X).clamp(TIP_LEAST, TIP_MOST);
    let tall = 2.0 * TIP_INSET_Y + TIP_TITLE_LINE + TIP_LINE * lines.len().saturating_sub(1) as f64;
    (wide + 2.0 * PAD, tall + 2.0 * PAD)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(pane: u32, look: Look) -> Agent {
        reset_slot(&(None, pane));
        Agent {
            key: (None, pane),
            name: "Claude Code".to_string(),
            seat: None,
            place: Some("cursio".to_string()),
            look,
            message: None,
            task: None,
            activity: None,
            for_secs: 0,
            guessed: false,
            silence: None,
            subagents: Vec::new(),
            mark: crate::mark::Mark::default(),
            outside: None,
            how: None,
            plan: None,
            gone: None,
        }
    }

    fn helper(name: &str, done: bool) -> Subagent {
        Subagent { id: name.to_string(), name: name.to_string(), task: None, activity: None, done }
    }

    #[test]
    fn the_card_says_the_model_where_the_thread_knows_it() {
        let card = |agent: &Agent| Card { agent: agent.clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        let mut chat = agent(1, Look::Working);
        chat.task = Some("Fix the build".to_string());
        // An agent in a terminal says no model: its screen says what it says, and nothing is made up.
        let without = chat.clone();
        assert_eq!(names(&blocks_of(&card(&without), false)), ["task"]);
        // A Thread that knows what it runs on says it in the details of the card, which stand in the overflow of the head and are no block of the body while it is shut; the head's line is where the
        // agent is and for how long.
        // MENDED to the new fact (the one-line head): the details were a row that opens them, last in the body, and counted `ACTIVITY` whether they were open or not; the overflow is
        // the head's, so a shut one is nothing in the body and an open one is the acts and the lines (`details::height`).
        chat.how = Some("Sonnet 5.5 \u{b7} high".to_string());
        let (with, bare) = (card(&chat), card(&without));
        assert_eq!(names(&blocks_of(&with, false)), ["task"], "a shut overflow is no block");
        let shut = body_height(&blocks_of(&bare, false), &bare);
        assert_eq!(body_height(&blocks_of(&with, false), &with), shut);
        // The overflow is the agent's (its key), so it is open for both cards of it: what was read before is what the open one is measured against.
        toggle_details(&chat.key);
        assert_eq!(names(&blocks_of(&with, false)), ["task", "details"]);
        assert_eq!(body_height(&blocks_of(&with, false), &with), shut + BLOCK + details::height(details::acts_of(&chat).len(), 1));
        toggle_details(&chat.key);
        assert_eq!(facts_line(&chat).unwrap().parts.last().map(String::as_str), Some("Sonnet 5.5 \u{b7} high"));
        assert!(!place_line(&chat).is_some_and(|line| line.text().contains("Sonnet")), "the head's line says no model");
        assert_eq!(details::rows_of(&chat, None), [(details::Detail::Model, "Sonnet 5.5 \u{b7} high".to_string())]);
        // A line of blanks is no fact.
        chat.how = Some("   ".to_string());
        assert!(!facts_line(&chat).unwrap().text().contains("Sonnet"));
        assert!(details::rows_of(&chat, None).is_empty());
    }

    #[test]
    fn the_facts_are_the_place_the_time_the_model_then_the_cost_last_in_one_line_and_the_cost_is_no_part_of_the_limits() {
        // MENDED to the new fact (design21_rail_card_calm): `facts_of` said the model and the cost under what the agent said; `facts_line` is the line under the
        // head, which says where the agent is and for how long before them, and still the cost last.
        let mut chat = agent(1, Look::Idle);
        chat.place = None;
        assert_eq!(facts_line(&chat), None);
        // The model, with its level as the Thread words it, and the blanks round it taken off.
        chat.how = Some(" deepseek-official \u{b7} high ".to_string());
        assert_eq!(facts_line(&chat).unwrap().text(), "deepseek-official \u{b7} high");
        // What the session cost follows it, in the same quiet line, and is told apart from the rest (it has a tip of its own): it was a black chip in the strip of the limits.
        let priced = chat.clone().with_cost_usd(0.2);
        let line = facts_line(&priced).unwrap();
        assert_eq!((line.text().as_str(), line.cost.as_deref()), ("deepseek-official \u{b7} high \u{b7} $0.20", Some("$0.20")));
        // The place and the time come first, as the owner's picture says it; the home folder is `Home` there (`folder_words`), as in every line that says where.
        let mut done = priced.clone();
        (done.place, done.look, done.for_secs) = (Some("~".to_string()), Look::Done, 39);
        assert_eq!(facts_line(&done).unwrap().text(), "Home \u{b7} 39s \u{b7} deepseek-official \u{b7} high \u{b7} $0.20");
        // A cost with no model is the line alone, and a cost nobody told is no fact.
        let mut terminal = agent(2, Look::Idle).with_cost_usd(0.04);
        terminal.place = None;
        assert_eq!(facts_line(&terminal).unwrap().text(), "$0.04");
        let mut nobody = agent(3, Look::Idle);
        nobody.place = None;
        assert_eq!(facts_line(&nobody), None);
        // It is no limit: an agent with only a cost has no strip of limits.
        assert!(!limits_told(&terminal));
        // MENDED to the new fact (the one-line head): the facts were ONE line of `FACTS` under the head's line, counted with its gap; they are the head's own line after the name now, so the head
        // is its line and the rule under it, whatever the agent has to say of where it is. `place_line` is still where the agent is and for how long, and the model and the cost stand in
        // the details of the card.
        assert_eq!(place_line(&done).unwrap().text(), "Home \u{b7} 39s");
        assert_eq!(place_line(&priced), None);
        assert_eq!(place_line(&terminal), None);
        assert_eq!(head_height(), HEAD_ROW + RULE_GAP + RULE, "the line and the rule under it, with or without facts after the name");
        assert_eq!(details::rows_of(&terminal, None), [(details::Detail::Cost, "$0.04".to_string())]);
        assert_eq!(FACTS, crate::design::card::SUB_LINE as f64, "the line of facts is the second line of a card");
    }

    #[test]
    fn an_answer_that_is_cut_ends_in_one_ellipsis_whatever_cut_it() {
        let marks = |text: &str| text.matches('\u{2026}').count();
        // What fits is what was said, with nothing added.
        assert_eq!(one_mark("All green.", SAID_LINES), "All green.");
        assert_eq!(one_mark("Refactored the sort\nAll tests green", SAID_LINES), "Refactored the sort\nAll tests green");
        // A snippet whose first line was cut by `last_reply_snippet` (95 letters and its mark) takes the three lines, and the second line it had
        // is what the box used to cut with a mark of its own: `\u{2026}\u{2026}` in the owner's picture. Now it is one mark, and the same line.
        let first = format!("{}\u{2026}", "a".repeat(95));
        let cut = one_mark(&format!("{first}\nthe second line of the reply"), SAID_LINES);
        assert_eq!((cut.as_str(), marks(&cut)), (first.as_str(), 1));
        // A short line and a long one: the long one gives way to the rows that are left, and ends in one mark.
        let long = "word ".repeat(60);
        let cut = one_mark(&format!("Done:\n{long}"), SAID_LINES);
        assert_eq!(marks(&cut), 1, "{cut:?}");
        assert!(cut.ends_with('\u{2026}') && cut.starts_with("Done:\nword word"), "{cut:?}");
        assert_eq!(lines_of(&cut, SAID_LINES), SAID_LINES, "it takes the rows it was counted for, and no more: {cut:?}");
        assert!(unicode_width::UnicodeWidthStr::width(cut.lines().last().unwrap()) <= (SAID_LINES - 1) * LETTERS_A_LINE, "{cut:?}");
        // More lines than rows: the last that fits closes with the mark, and what is below it is not there.
        assert_eq!(one_mark("a\nb\nc\nd\ne", 3), "a\nb\nc\u{2026}");
        assert_eq!(one_mark("a\nb\nc\nd\ne", 2), "a\nb\u{2026}");
        // A run of marks at the end of what fits is one.
        assert_eq!(one_mark("so far\u{2026}\u{2026}", SAID_LINES), "so far\u{2026}");
        // One line longer than all its rows is cut to them, by cells (a han is two) and never in the middle of a cluster.
        let wide = "\u{6f22}".repeat(100);
        let cut = one_mark(&wide, SAID_LINES);
        assert_eq!(marks(&cut), 1);
        assert!(unicode_width::UnicodeWidthStr::width(cut.as_str()) <= SAID_ROOM, "{cut:?}");
        let family = format!("{}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}{}", "a".repeat(SAID_ROOM - 2), "b".repeat(20));
        let cut = one_mark(&family, SAID_LINES);
        assert!(!cut.contains('\u{1f468}') && !cut.contains('\u{200d}') && cut.ends_with('\u{2026}'), "a family is whole or not there: {cut:?}");
        // The count of rows that was made of the whole is the count of what is drawn.
        for text in ["x", long.as_str(), wide.as_str(), first.as_str(), "a\nb\nc\nd\ne"] {
            assert_eq!(lines_of(&one_mark(text, SAID_LINES), SAID_LINES), lines_of(text, SAID_LINES), "{text:?}");
        }
        // Nothing, and a row's worth of nothing.
        assert_eq!(one_mark("", SAID_LINES), "");
    }

    #[test]
    fn the_home_folder_is_home_on_the_rail_and_a_folder_under_it_is_a_folder() {
        assert_eq!(folder_words("~"), "Home");
        assert_eq!(folder_words("cursio"), "cursio");
        assert_eq!(folder_words("~/api"), "~/api");
        assert_eq!(folder_words("Parked \u{b7} ~"), "Parked \u{b7} Home");
        assert_eq!(folder_words("host \u{b7} ~"), "host \u{b7} Home");
        assert_eq!(folder_words("host \u{b7} ~/api"), "host \u{b7} ~/api");
        assert_eq!(folder_words(""), "");
    }

    #[test]
    fn the_list_has_what_is_at_work_first_and_says_how_many_it_leaves_out() {
        let _tidy = Tidy;
        clear_slot_controls();
        let mut busy = agent(1, Look::Working);
        assert_eq!(kin_of(&busy), vec![]);
        assert_eq!(busy.helpers_at_work(), 0);
        assert_eq!(kids_height(&busy), 0.0);
        let titles = |busy: &Agent| -> (Vec<String>, usize) {
            let kin = kin_of(busy);
            let (shown, left) = kin_listed(&kin);
            (shown.iter().map(|one| one.title().to_string()).collect(), left)
        };

        // Few of them: all, as they began.
        busy.subagents = vec![helper("a", true), helper("b", false), helper("c", false)];
        assert_eq!(titles(&busy), (vec!["a".to_string(), "b".to_string(), "c".to_string()], 0));
        assert_eq!(busy.helpers_at_work(), 2);

        // Many: those at work come first, and the order is the same. MENDED to the new fact (his A991g): the one list lists five, where the block of helpers listed four.
        busy.subagents = (0..7).map(|n| helper(&n.to_string(), n < 3)).collect();
        assert_eq!(titles(&busy), (vec!["0".to_string(), "3".to_string(), "4".to_string(), "5".to_string(), "6".to_string()], 2));
        assert_eq!(busy.helpers_at_work(), 4);
        // Folded it is the one row; opened, the line that says how many are left out is a line.
        assert_eq!(kids_height(&busy), ACTIVITY);
        assert!(toggle_expanded(&busy.key));
        assert_eq!(kids_height(&busy), ACTIVITY + KID_ROW * (KIDS_SHOWN + 1) as f64);
        busy.subagents.truncate(2);
        assert_eq!(kids_height(&busy), ACTIVITY + KID_ROW * 2.0);
    }

    #[test]
    fn a_pane_the_agent_began_is_a_row_under_it_and_not_a_helper_of_the_card_as_well() {
        let _tidy = Tidy;
        clear_slot_controls();
        // The server notes each pane that an agent began as a helper called `pane-N`; "Explore" is what the agent said itself.
        let mut parent = agent(1, Look::Working);
        parent.subagents = vec![helper("pane-2", false), helper("Explore", false), helper("pane-3", true), helper("pane-9", false)];
        let agents = vec![parent.clone(), agent(2, Look::Working), agent(3, Look::Done)];
        let ids = |agent: &Agent| agent.helpers().iter().map(|sub| sub.id.clone()).collect::<Vec<_>>();
        // Until the window says who began whom, nothing is a row, and every note is a helper.
        set_family(&agents);
        assert_eq!(ids(&parent), ["pane-2", "Explore", "pane-3", "pane-9"]);
        assert_eq!(parent.helpers_at_work(), 3);

        set_parent(&(None, 2), Some((None, 1)));
        set_parent(&(None, 3), Some((None, 1)));
        set_family(&agents);
        // Panes 2 and 3 are rows now. Pane 9 is on no row, so its note is all there is of it.
        assert_eq!(ids(&parent), ["Explore", "pane-9"]);
        // MENDED to the new fact (his A991g): the number on the tile counts what works under it, the panes it began too, now that their dots are gone from the tile.
        // `Explore` and `pane-9` are at work, and pane 2 is at work as the pane it is: once, and not as well by its note; pane 3 has finished and is not counted at all.
        assert_eq!(parent.helpers_at_work(), 3);
        assert_eq!(kid_count(&(None, 1)), 2);
        // MENDED to the new fact (his A991g): the list that the card says in its one row holds the two helpers and the two panes, each once.
        assert_eq!(kin_count(&parent), 4);
        assert_eq!(kin_of(&parent).iter().map(|one| matches!(one, Kin::Helper(_))).collect::<Vec<_>>(), [true, true, false, false]);

        // An agent whose only helpers are panes it began has no list of helpers: the panes under it are the list.
        let mut only = agent(1, Look::Working);
        only.subagents = vec![helper("pane-2", false), helper("pane-3", false)];
        assert_eq!(kin_count(&only), 2, "its two notes are the two panes under it, once each");
        assert_eq!(only.helpers_at_work(), 1, "the one pane at work under it, and its note is no second helper");
        let card = Card { agent: only, menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        assert_eq!(names(&blocks_of(&card, false)), ["kids"]);

        // The same number on another computer is another pane.
        let mut far = agent(1, Look::Working);
        far.key = (Some("far".to_string()), 1);
        far.subagents = vec![helper("pane-2", false)];
        assert_eq!(ids(&far), ["pane-2"]);
    }

    #[test]
    fn an_agent_is_silent_for_a_reason_only_when_it_is_for_the_user_to_put_right() {
        use crate::welcome::{Agent as Which, Standing};
        // Nothing of Cursio's in its settings, or some, or a part not trusted: a click.
        for standing in [Standing::Open, Standing::Some(2, 7), Standing::Untrusted, Standing::Old] {
            for seen in [false, true] {
                assert_eq!(silence_of(Which::Claude, &standing, seen), Some(Silence::SetUp(Which::Claude)), "{standing:?}");
            }
        }
        // Set up, and at work without saying so: it began before, and is to be started again.
        assert_eq!(silence_of(Which::Codex, &Standing::Done, true), Some(Silence::Restart(Which::Codex)));
        // Set up, and at rest: it has had nothing to say yet.
        assert_eq!(silence_of(Which::Codex, &Standing::Done, false), None);
        // Not Cursio's to put right.
        assert_eq!(silence_of(Which::Omp, &Standing::Itself, true), None);
        assert_eq!(silence_of(Which::Pi, &Standing::Trouble("x".to_string()), true), None);
        assert_eq!(silence_of(Which::Pi, &Standing::Absent, true), None);
    }

    #[test]
    fn a_card_that_says_why_the_agent_is_silent_is_taller_by_that_note() {
        let bare = Card { agent: agent(1, Look::Working), menu: None, tail: vec!["a line".to_string()], pending: None, runs: Vec::new(), stack: Stack::default() };
        let mut with = bare.clone();
        with.agent.silence = Some(Silence::SetUp(crate::welcome::Agent::Claude));
        let more = card_height(&with) - card_height(&bare);
        assert!((more - (SILENCE + BLOCK)).abs() < 0.01, "{more}");
        assert_eq!(with.agent.silence.map(Silence::agent), Some(crate::welcome::Agent::Claude));
    }

    #[test]
    fn a_seat_is_what_an_agent_is_called_and_what_it_is_stays_in_view() {
        let mut builder = agent(1, Look::Working);
        assert_eq!(builder.title(), "Claude Code");
        assert_eq!(builder.monogram(), "CC");
        builder.seat = Some("builder".to_string());
        assert_eq!(builder.title(), "builder");
        assert_eq!(builder.monogram(), "BU");
        assert_eq!(builder.name, "Claude Code");
        // Two of a kind are told apart by their seats.
        let mut reviewer = agent(2, Look::Working);
        reviewer.seat = Some("reviewer".to_string());
        assert_ne!(builder.monogram(), reviewer.monogram());
    }

    /// A 14" laptop: the menu bar (and the notch) above, the Dock below.
    fn laptop() -> Frame {
        Frame { x: 0.0, y: 70.0, w: 1512.0, h: 880.0 }
    }

    fn inside(outer: Frame, inner: Frame) -> bool {
        inner.x >= outer.x
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y >= outer.y
            && inner.y + inner.h <= outer.y + outer.h
    }

    #[test]
    fn what_wants_the_user_comes_first_and_the_rest_keeps_its_order() {
        let mut agents = vec![
            agent(1, Look::Working),
            agent(2, Look::Done),
            agent(3, Look::Waiting),
            agent(4, Look::Idle),
            agent(5, Look::Error),
            agent(6, Look::Working),
            agent(7, Look::Waiting),
        ];
        arrange(&mut agents);
        let order: Vec<u32> = agents.iter().map(|agent| agent.key.1).collect();
        assert_eq!(order, [3, 7, 5, 2, 1, 6, 4]);
    }

    /// Puts the order, the families and the pins of the slots back as a test found them, however it ends.
    struct Tidy;

    impl Drop for Tidy {
        fn drop(&mut self) {
            clear_slot_controls();
        }
    }

    fn numbers(agents: &[Agent]) -> Vec<u32> {
        agents.iter().map(|agent| agent.key.1).collect()
    }

    #[test]
    fn by_priority_what_asks_comes_first_then_what_failed_what_is_ready_what_works_and_what_rests() {
        let _tidy = Tidy;
        clear_slot_controls();
        let mut agents = vec![
            agent(1, Look::Idle),
            agent(2, Look::Working),
            agent(3, Look::Done),
            agent(4, Look::Error),
            agent(5, Look::Waiting),
        ];
        assert_eq!(sort_mode(), SortMode::Priority);
        arrange(&mut agents);
        assert_eq!(numbers(&agents), [5, 4, 3, 2, 1]);
    }

    #[test]
    fn by_order_the_slots_keep_their_places_while_pinned_ones_go_first_and_muted_ones_last() {
        let _tidy = Tidy;
        clear_slot_controls();
        set_sort_mode(SortMode::Order);
        let mut agents = vec![
            agent(1, Look::Idle),
            agent(2, Look::Waiting).muted(true),
            agent(3, Look::Working),
            agent(4, Look::Done).pinned(true),
            agent(5, Look::Waiting),
        ];
        arrange(&mut agents);
        // Nothing asks its way to the front: the pinned one goes first, the muted one last, and the rest is as it came.
        assert_eq!(numbers(&agents), [4, 1, 3, 5, 2]);
        // However often they are put in order, and whatever their states do, they stay.
        agents[1].look = Look::Waiting;
        agents[2].look = Look::Error;
        arrange(&mut agents);
        assert_eq!(numbers(&agents), [4, 1, 3, 5, 2]);
    }

    #[test]
    fn the_toggle_goes_from_one_order_to_the_other_and_back() {
        let _tidy = Tidy;
        clear_slot_controls();
        assert_eq!(sort_mode(), SortMode::Priority);
        assert_eq!(toggle_sort_mode(), SortMode::Order);
        assert_eq!(sort_mode(), SortMode::Order);
        assert_eq!(toggle_sort_mode(), SortMode::Priority);
        assert_eq!((SortMode::Priority.word(), SortMode::Order.word()), ("Priority", "Order"));
        assert_ne!(SortMode::Priority.about(), SortMode::Order.about());
    }

    #[test]
    fn the_order_of_the_rail_is_kept_by_a_word_and_comes_back_as_it_was_after_a_restart() {
        let _tidy = Tidy;
        clear_slot_controls();
        for mode in [SortMode::Priority, SortMode::Order] {
            assert_eq!(SortMode::from_saved(mode.saved()), mode, "{mode:?}");
        }
        // The order that every layout has is not written, so that the layout of someone who never chose stays as it was.
        assert_eq!(SortMode::Priority.saved(), None);
        assert_eq!(SortMode::Order.saved(), Some("order"));
        // A layout with none, an empty word, and a word that this build does not know all have the default.
        for saved in [None, Some(""), Some("by-age"), Some("ORDER")] {
            assert_eq!(SortMode::from_saved(saved), SortMode::Priority, "{saved:?}");
        }
        // A restart: what the toggle chose is what the rail is ordered by once the layout is read again.
        let kept = toggle_sort_mode().saved();
        set_sort_mode(SortMode::default());
        assert_eq!(sort_mode(), SortMode::Priority);
        set_sort_mode(SortMode::from_saved(kept));
        assert_eq!(sort_mode(), SortMode::Order);
        let mut agents = vec![agent(1, Look::Idle), agent(2, Look::Waiting)];
        arrange(&mut agents);
        assert_eq!(numbers(&agents), [1, 2], "by order, what asks does not go first");
    }

    #[test]
    fn a_pane_that_another_began_stands_right_under_it() {
        let _tidy = Tidy;
        clear_slot_controls();
        let mut agents = vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Working), agent(4, Look::Working)];
        set_parent(&(None, 3), Some((None, 1)));
        set_parent(&(None, 4), Some((None, 2)));
        arrange(&mut agents);
        // Both families are as pressing as each other, so they keep their order: each head with its pane after it.
        assert_eq!(numbers(&agents), [1, 3, 2, 4]);
        // Without parents the same panes are in the order of how they are.
        clear_slot_controls();
        let mut alone = vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Working), agent(4, Look::Working)];
        arrange(&mut alone);
        assert_eq!(numbers(&alone), [1, 3, 4, 2]);
    }

    #[test]
    fn a_family_goes_where_its_most_pressing_pane_would_by_priority_and_where_its_head_is_by_order() {
        let _tidy = Tidy;
        clear_slot_controls();
        let build = || vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Waiting)];
        // 3 asks and was begun by 2, which rests: the family of the two asks.
        let mut agents = build();
        set_parent(&(None, 3), Some((None, 2)));
        arrange(&mut agents);
        assert_eq!(numbers(&agents), [2, 3, 1]);
        // Put in order by hand, nothing under a pane moves it.
        set_sort_mode(SortMode::Order);
        let mut agents = build();
        set_parent(&(None, 3), Some((None, 2)));
        arrange(&mut agents);
        assert_eq!(numbers(&agents), [1, 2, 3]);
    }

    #[test]
    fn a_pane_whose_parent_is_not_on_the_rail_has_a_slot_of_its_own_and_a_line_that_goes_round_has_no_head() {
        let _tidy = Tidy;
        clear_slot_controls();
        let agents = vec![agent(1, Look::Idle), agent(2, Look::Idle), agent(3, Look::Idle)];
        // 9 is not on the rail (it was closed, or is on a computer that is not open).
        set_parent(&(None, 2), Some((None, 9)));
        assert_eq!(slot_count(&agents), 3);
        // 1 and 3 each began the other: neither stands under the other, and nothing is lost to the loop.
        set_parent(&(None, 1), Some((None, 3)));
        set_parent(&(None, 3), Some((None, 1)));
        assert_eq!(slot_count(&agents), 3);
        let mut arranged = agents.clone();
        arrange(&mut arranged);
        assert_eq!(numbers(&arranged), [1, 2, 3]);
        // A pane is not its own parent.
        set_parent(&(None, 2), Some((None, 2)));
        assert_eq!(parent_of(&(None, 2)), None);
        // A parent taken back is taken back.
        set_parent(&(None, 1), None);
        assert_eq!(parent_of(&(None, 1)), None);
    }

    #[test]
    fn the_slots_of_the_pill_are_the_panes_that_no_other_pane_holds_and_a_line_of_descent_is_one_family() {
        let _tidy = Tidy;
        clear_slot_controls();
        let mut agents = vec![agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Done), agent(4, Look::Waiting)];
        // 3 was begun by 1, and 4 by 3: both stand in the slot of 1.
        set_parent(&(None, 3), Some((None, 1)));
        set_parent(&(None, 4), Some((None, 3)));
        arrange(&mut agents);
        // The family asks (4 does), so it comes first; under its head the panes keep the order of how pressing they are.
        assert_eq!(numbers(&agents), [1, 4, 3, 2]);
        assert_eq!(slot_count(&agents), 2);
        assert_eq!(numbers(&heads(&agents)), [1, 2]);
        assert_eq!(slot_of(&agents, &(None, 1)), Some(0));
        assert_eq!(slot_of(&agents, &(None, 4)), Some(0));
        assert_eq!(slot_of(&agents, &(None, 3)), Some(0));
        assert_eq!(slot_of(&agents, &(None, 2)), Some(1));
        assert_eq!(slot_of(&agents, &(None, 99)), None);
        assert_eq!(head_of(&agents, &(None, 4)), (None, 1));
        assert_eq!(head_of(&agents, &(None, 2)), (None, 2));
        set_family(&agents);
        assert_eq!(numbers(&kid_rows(&(None, 1))), [4, 3]);
        assert!(kid_rows(&(None, 2)).is_empty());
        assert!(kid_rows(&(None, 3)).is_empty(), "what stands under a pane that is itself under another is the head's");
    }

    #[test]
    fn what_stands_under_a_slot_is_counted_in_its_card_and_the_list_is_one_line_until_it_is_opened() {
        let _tidy = Tidy;
        clear_slot_controls();
        let mut agents = vec![agent(1, Look::Working)];
        agents.extend((2..9).map(|pane| agent(pane, if pane == 3 { Look::Waiting } else { Look::Idle })));
        for pane in 2..9 {
            set_parent(&(None, pane), Some((None, 1)));
        }
        let card = |agent: &Agent| Card { agent: agent.clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        // Before the window has said which panes stand where, the card has nothing of the kind to say.
        let head = card(&agents[0]);
        assert!(!names(&blocks_of(&head, false)).contains(&"kids"));
        arrange(&mut agents);
        set_family(&agents);
        assert_eq!(kid_count(&(None, 1)), 7);
        assert_eq!(numbers(&kid_rows(&(None, 1))), [3, 2, 4, 5, 6, 7, 8], "the one that asks first, the rest as they were");
        assert_eq!(names(&blocks_of(&head, false)), ["kids"]);
        // Folded: one line. Opened: that line, and a line for each pane it lists and one for those it does not.
        let bare = Card { agent: agent(20, Look::Working), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        // MENDED to the new fact: the line that opens the list is a row of `ACTIVITY` high, as every row of the card that opens something is
        // (`Thought`, `Explored 2 files`); it was a `KID_ROW`, and the panes under it still are.
        assert_eq!(kids_height(&head.agent), ACTIVITY);
        // A body of its own: its block and the gap that parts it from the composer. MENDED to the new fact (build_rail_card_inside_one_look): a section brings one gap of `BLOCK`,
        // the one gap between blocks (it was `PART`, 12), and no hairline.
        let folded = card_height(&bare) + body_height(&[Block::Kids], &head) + BLOCK;
        assert_eq!(card_height(&head), folded);
        assert!(toggle_expanded(&(None, 1)));
        assert!(is_expanded(&(None, 1)));
        assert_eq!(kids_height(&head.agent), ACTIVITY + KID_ROW * (KIDS_SHOWN + 1) as f64);
        assert_eq!(card_height(&head), folded + KID_ROW * (KIDS_SHOWN + 1) as f64);
        assert!(!toggle_expanded(&(None, 1)));
        assert_eq!(kids_height(&head.agent), ACTIVITY);
        // A pane that is under another has no list of its own, and a slot that has nothing under it has no line.
        assert_eq!(kids_height(&agents[1]), 0.0);
        assert!(!names(&blocks_of(&card(&agents[1]), false)).contains(&"kids"));
    }

    #[test]
    fn the_row_over_the_panes_under_a_slot_counts_them_as_helpers_and_says_how_many_need_the_user() {
        // MENDED to the new fact (his A991g): the line said `2 panes`, `2 panes · 1 needs you`; the row counts what stands under the slot as helpers, a pane being one, and
        // says what works or is done where it said nothing. What asks or failed is told after the count as it was.
        let kin = |looks: &[Look]| -> Vec<Kin> { looks.iter().enumerate().map(|(at, look)| Kin::Pane(Box::new(agent(10 + at as u32, *look)))).collect() };
        assert_eq!(kids_words(&kin(&[Look::Working])), "1 worker working");
        assert_eq!(kids_words(&kin(&[Look::Working, Look::Idle])), "2 workers \u{b7} 1 working");
        assert_eq!(kids_words(&kin(&[Look::Working, Look::Waiting])), "2 workers \u{b7} 1 needs you");
        assert_eq!(kids_words(&kin(&[Look::Waiting, Look::Waiting, Look::Done])), "3 workers \u{b7} 2 need you");
        assert_eq!(kids_words(&kin(&[Look::Error, Look::Done])), "2 workers \u{b7} 1 failed");
        assert_eq!(kids_words(&kin(&[Look::Error, Look::Waiting])), "2 workers \u{b7} 1 needs you, 1 failed");
    }

    #[test]
    fn closing_the_pane_that_began_another_gives_the_other_a_slot_of_its_own() {
        let _tidy = Tidy;
        clear_slot_controls();
        set_parent(&(None, 2), Some((None, 1)));
        set_parent(&(Some("far".to_string()), 2), Some((Some("far".to_string()), 1)));
        toggle_expanded(&(None, 1));
        // Pane 1 of this Mac is closed (2 is still there): the link is gone, and so is the open list.
        let live: std::collections::HashSet<u32> = [2u32].into_iter().collect();
        retain_machine_slots(None, &live);
        assert_eq!(parent_of(&(None, 2)), None);
        assert!(!is_expanded(&(None, 1)));
        // What is on another computer is not for this one to say.
        assert_eq!(parent_of(&(Some("far".to_string()), 2)), Some((Some("far".to_string()), 1)));
    }

    #[test]
    fn the_agents_are_counted_by_how_they_are() {
        let agents = vec![
            agent(1, Look::Waiting),
            agent(2, Look::Error),
            agent(3, Look::Error),
            agent(4, Look::Done),
            agent(5, Look::Working),
            agent(6, Look::Idle),
        ];
        let tally = Tally::of(&agents);
        assert_eq!(
            tally,
            Tally { waiting: 1, failed: 2, done: 1, working: 1, idle: 1 }
        );
        assert_eq!(tally.urgent(), 3);
    }

    // Mended to the NEW fact (build276, his A807): the rail at rest is the sliver, and what waits for the person no longer opens the pill: `tucked` has no tally to look at
    // (an ask or a failure is the dot on the sliver, `sliver_dot`, and a plate that peeks, `peek`).
    #[test]
    fn the_rail_rests_as_the_sliver_whatever_the_agents_are_doing() {
        for show in [Show::Auto, Show::Always] {
            assert!(tucked(show, false, false, false, false), "{show:?}");
            // The pointer on it, a card open, or the inbox key: it is the pill.
            assert!(!tucked(show, false, false, true, false), "{show:?}");
            assert!(!tucked(show, true, false, false, false), "{show:?}");
            assert!(!tucked(show, false, true, false, false), "{show:?}");
        }
        // Turned off, there is no rail at all, and so nothing at rest.
        assert!(!tucked(Show::Never, false, false, false, false));
    }

    #[test]
    fn a_pinned_rail_stays_out_when_the_pointer_leaves_and_is_the_sliver_again_when_it_is_given_back() {
        for show in [Show::Auto, Show::Always] {
            assert!(tucked(show, false, false, false, false), "{show:?}: free, the pointer away: the sliver");
            assert!(!tucked(show, false, false, false, true), "{show:?}: pinned, the pointer away: the pill");
            assert!(!tucked(show, false, false, true, true), "{show:?}: pinned, the pointer on it: the pill");
        }
        // A rail that is turned off is not there to be pinned: no pill, and no sliver either.
        assert!(!tucked(Show::Never, false, false, false, true));
    }

    #[test]
    fn the_sliver_has_one_dot_while_something_waits_for_the_person_and_none_while_nothing_does() {
        let dot = |agents: &[Agent]| sliver_dot(&Tally::of(agents));
        assert_eq!(dot(&[]), None);
        // Work, rest and a finish say nothing on the sliver: a finish is a peek, and work and rest are not news.
        assert_eq!(dot(&[agent(1, Look::Working), agent(2, Look::Idle), agent(3, Look::Done)]), None);
        assert_eq!(dot(&[agent(1, Look::Working), agent(2, Look::Waiting)]), Some(Look::Waiting));
        assert_eq!(dot(&[agent(1, Look::Idle), agent(2, Look::Error)]), Some(Look::Error));
        // Many that wait are one dot, and the ask is told before the failure: it is the one that the person can answer.
        let many = [agent(1, Look::Error), agent(2, Look::Waiting), agent(3, Look::Error), agent(4, Look::Waiting)];
        assert_eq!(dot(&many), Some(Look::Waiting));
        // A muted slot is quiet: `Tally::of` counts it as idle, and so it is no dot.
        assert_eq!(dot(&[agent(1, Look::Waiting).muted(true), agent(2, Look::Error).muted(true)]), None);
        assert_eq!(dot(&[agent(1, Look::Waiting).muted(true), agent(2, Look::Error)]), Some(Look::Error));
    }

    #[test]
    fn the_sliver_lies_against_the_edge_in_the_middle_and_never_past_it_and_is_as_big_for_any_agents() {
        let area = laptop();
        let (w, h) = sliver_size();
        // The window is the glass, 8 points wide and 126 tall, with the margin on three sides and none at the edge.
        assert_eq!((w, h), (PAD + SLIVER_WIDTH, PAD * 2.0 + SLIVER_HEIGHT));
        assert_eq!((SLIVER_WIDTH, SLIVER_HEIGHT), (8.0, 126.0));
        assert!(w < rail_size(1).0 && SLIVER_WIDTH < PILL_WIDTH / 5.0);
        for side in [Side::Left, Side::Right] {
            let frame = sliver_frame(area, side, MIDDLE);
            assert!(inside(area, frame), "{side:?}");
            assert!((frame.y + frame.h / 2.0 - (area.y + area.h / 2.0)).abs() < 0.01, "{side:?}");
            assert_eq!((frame.w, frame.h), (w, h), "{side:?}");
            match side {
                Side::Left => assert_eq!(frame.x, area.x, "{side:?}"),
                Side::Right => assert_eq!(frame.x + frame.w, area.x + area.w, "{side:?}"),
            }
        }
    }

    #[test]
    fn the_pointer_is_on_the_sliver_at_the_edge_and_a_hands_reach_in_from_it_and_not_beyond() {
        let area = laptop();
        for side in [Side::Left, Side::Right] {
            let sliver = sliver_frame(area, side, MIDDLE);
            let middle = sliver.y + sliver.h / 2.0;
            let (edge, inward) = match side {
                Side::Left => (area.x, 1.0),
                Side::Right => (area.x + area.w, -1.0),
            };
            // At the very edge, and on the glass.
            assert!(on_the_rail(sliver, side, (edge + inward * 0.5, middle)), "{side:?}");
            assert!(on_the_rail(sliver, side, (edge + inward * (SLIVER_WIDTH - 1.0), middle)), "{side:?}");
            // `NEAR` points in from the glass is still on its way to it, and a few more are not.
            assert!(on_the_rail(sliver, side, (edge + inward * (SLIVER_WIDTH + NEAR - 1.0), middle)), "{side:?}");
            assert!(!on_the_rail(sliver, side, (edge + inward * (SLIVER_WIDTH + NEAR + 4.0), middle)), "{side:?}");
            assert!(!on_the_rail(sliver, side, (edge + inward * 200.0, middle)), "{side:?}");
            // Along the edge the glass is 126 tall, with `NEAR` more at each end.
            assert!(on_the_rail(sliver, side, (edge + inward * 2.0, middle + SLIVER_HEIGHT / 2.0 + NEAR - 1.0)), "{side:?}");
            assert!(!on_the_rail(sliver, side, (edge + inward * 2.0, middle + SLIVER_HEIGHT / 2.0 + NEAR + 4.0)), "{side:?}");
            assert!(!on_the_rail(sliver, side, (edge + inward * 2.0, middle - SLIVER_HEIGHT / 2.0 - NEAR - 4.0)), "{side:?}");
            // Past the edge there is another display, not the rail.
            assert!(!on_the_rail(sliver, side, (edge - inward * 3.0, middle)), "{side:?}");
        }
    }

    #[test]
    fn the_rail_goes_along_the_edge_with_the_middle_of_the_pill_and_the_sliver_together() {
        let area = laptop();
        for side in [Side::Left, Side::Right] {
            for at in [0.0, 0.1, 0.25, MIDDLE, 0.8, 1.0] {
                let pill = rail_frame(area, rail_size(3), side, at);
                let sliver = sliver_frame(area, side, at);
                assert!(inside(area, pill) && inside(area, sliver), "{side:?} {at}");
                // Level with each other, unless the pill has no more room.
                let (a, b) = (pill.y + pill.h / 2.0, sliver.y + sliver.h / 2.0);
                if at > 0.2 && at < 0.8 {
                    assert!((a - b).abs() < 0.01, "{side:?} {at}: {a} {b}");
                }
                // The place says the same thing back.
                if at > 0.2 && at < 0.8 {
                    assert!((at_of(area, b) - at).abs() < 0.001, "{side:?} {at}");
                }
            }
        }
        // Up is up: the nearer 0, the higher it is, and the system counts upwards.
        let (high, low) = (rail_frame(area, rail_size(2), Side::Right, 0.0), rail_frame(area, rail_size(2), Side::Right, 1.0));
        assert!(high.y > low.y);
        // Every place is a place: a drag that goes past the ends does not leave the screen.
        assert_eq!(at_of(area, area.y + area.h + 500.0), 0.0);
        assert_eq!(at_of(area, area.y - 500.0), 1.0);
        // A screen with no room to move on has only the middle.
        assert_eq!(at_of(Frame { x: 0.0, y: 0.0, w: 400.0, h: 40.0 }, 20.0), MIDDLE);
    }

    #[test]
    fn a_drag_ends_at_the_edge_that_is_nearer() {
        let area = laptop();
        assert_eq!(side_near(area, area.x + 10.0), Side::Left);
        assert_eq!(side_near(area, area.x + area.w * 0.49), Side::Left);
        assert_eq!(side_near(area, area.x + area.w * 0.51), Side::Right);
        assert_eq!(side_near(area, area.x + area.w - 3.0), Side::Right);
    }

    #[test]
    fn the_pointer_is_on_the_pill_where_its_plate_is() {
        let area = laptop();
        for side in [Side::Left, Side::Right] {
            let pill = rail_frame(area, rail_size(2), side, MIDDLE);
            let (cx, cy) = (pill.x + pill.w / 2.0, pill.y + pill.h / 2.0);
            assert!(on_the_rail(pill, side, (cx, cy)), "{side:?}");
            // Mended to the NEW fact (build275): the margin is on the inner side only (the plate touches the edge), so the point just beyond the plate and a hand's
            // reach further out are the two that were `PAD - 3` and `PAD - 30` from the window's left side, turned to the side that has the margin.
            let (beyond, far) = match side {
                Side::Left => (pill.x + pill.w - PAD + 3.0, pill.x + pill.w - PAD + 30.0),
                Side::Right => (pill.x + PAD - 3.0, pill.x + PAD - 30.0),
            };
            // The margin round the plate is not the pill, but near it is.
            assert!(on_the_rail(pill, side, (beyond, cy)), "{side:?}");
            assert!(!on_the_rail(pill, side, (far, cy)), "{side:?}");
            assert!(!on_the_rail(pill, side, (cx, pill.y + pill.h + 20.0)), "{side:?}");
        }
    }

    #[test]
    fn the_pointer_has_to_stay_a_moment_to_open_the_rail_and_to_leave_a_moment_to_close_it() {
        // Across the edge on its way somewhere else: it does not open it.
        let mut pointer = Pointer::default();
        assert!(!pointer.seen(true));
        assert!(!pointer.seen(false));
        assert!(!pointer.seen(true));
        // Staying does.
        assert!(pointer.seen(true));
        // Off it for a moment, and back: it is still on it.
        for _ in 0..GRACE - 1 {
            assert!(pointer.seen(false));
        }
        assert!(pointer.seen(true));
        // Off it for good: gone after the grace, not before.
        for _ in 0..GRACE - 1 {
            assert!(pointer.seen(false));
        }
        assert!(!pointer.seen(false));
        assert!(!pointer.seen(false));
        // Told by a test: at once, both ways.
        pointer.set(true);
        assert!(pointer.seen(true));
        pointer.set(false);
        assert!(!pointer.seen(false));
    }

    #[test]
    fn an_agent_has_a_monogram() {
        assert_eq!(monogram("Claude Code"), "CC");
        assert_eq!(monogram("Gemini CLI"), "GC");
        // The letters of a tile are capitals: a small lower-case letter cannot be read at the size of a tab's.
        assert_eq!(monogram("Codex"), "CO");
        assert_eq!(monogram("aider"), "AI");
        assert_eq!(monogram("x"), "X");
        assert_eq!(monogram("  "), "?");
        assert_eq!(monogram("Помощник"), "ПО");
        // Never more than two: of a long name, of many words, and of letters that capitals make several of.
        assert_eq!(monogram("one two three"), "OT");
        assert_eq!(monogram("ßeta"), "SE");
        assert_eq!(monogram("\u{fb03}x \u{fb01}y"), "FF");
        for name in ["Claude Code", "aider", "a b c d", "ßß ßß", "\u{fb03}\u{fb03}", "  spaced   out  "] {
            let letters = monogram(name);
            assert!((1..=2).contains(&letters.chars().count()), "{name}: {letters}");
            assert!(letters.chars().all(|ch| !ch.is_lowercase()), "{name}: {letters}");
        }
    }

    #[test]
    fn the_rail_is_there_when_there_is_something_to_show_and_nobody_looks() {
        // Automatic: only while Cursio's window is not in front.
        assert!(wanted(Show::Auto, 2, false, false));
        assert!(!wanted(Show::Auto, 2, true, false));
        assert!(!wanted(Show::Auto, 0, false, false));
        // Always: in front too, but not without agents.
        assert!(wanted(Show::Always, 1, true, false));
        assert!(!wanted(Show::Always, 0, true, false));
        assert!(!wanted(Show::Never, 3, false, false));
        // Sent away.
        assert!(!wanted(Show::Always, 3, false, true));
    }

    #[test]
    fn a_rail_that_was_sent_away_returns_when_more_want_the_user() {
        let mut gone = Dismissal::at(1);
        assert!(gone.holds(1));
        assert!(gone.holds(0));
        // The bar is now zero: one asking again is news.
        assert!(!gone.holds(1));
        // And once it is back it stays back.
        assert!(!gone.holds(0));
        let mut never = Dismissal::none();
        assert!(!never.holds(5));
        let mut rises = Dismissal::at(0);
        assert!(rises.holds(0));
        assert!(!rises.holds(1));
    }

    #[test]
    fn the_rail_changes_sides() {
        assert_eq!(Side::Right.flipped(), Side::Left);
        assert_eq!(Side::Left.flipped(), Side::Right);
    }

    #[test]
    fn the_screen_is_cut_down_to_what_says_something() {
        let screen = "\
╭────────────╮
│ Reading... │
│            │
╰────────────╯

   first
   second



   third
";
        assert_eq!(tail_of(screen, 6), ["Reading...", "first", "second", "third"]);
        assert_eq!(tail_of(screen, 2), ["second", "third"]);
        assert!(tail_of("\n\n   \n", 3).is_empty());
    }

    #[test]
    fn what_a_program_says_of_itself_is_not_the_screen_of_its_card() {
        // The screen of an idle chat of omp: its banner, how to leave it, and its prompt in a box. Nothing of it was said
        // by the agent.
        let idle = "\
omp \u{b7} /private/tmp
Ctrl-C stops what it is doing \u{b7} Ctrl-D leaves
╭──────────────────────────────╮
│ >                            │
╰──────────────────────────────╯
";
        assert!(tail_of(idle, 6).is_empty(), "{:?}", tail_of(idle, 6));
        // Each of the things on its own, in the words of another program too.
        for line in [
            "claude \u{b7} /Users/me/api",
            "claude \u{b7} /",
            "codex \u{2022} ~/work",
            "Ctrl-D leaves",
            "  Ctrl-C stops what it is doing  ",
            ">",
            "$",
            "%",
            "#",
            "\u{276f}",
            "\u{203a} ",
            "-----",
            "_____",
            "=====",
        ] {
            assert!(tail_of(line, 3).is_empty(), "{line:?} -> {:?}", tail_of(line, 3));
        }
        // What it said stays, with its box taken off; so do lines that only look like the banner or the prompt.
        let said = "\
╭─ Reading ─╮
│ cargo test: 3 passed │
╰───╯
omp \u{b7} running tests
> fix the build
The folder is /tmp \u{b7} not a banner
";
        assert_eq!(
            tail_of(said, 6),
            ["Reading", "cargo test: 3 passed", "omp \u{b7} running tests", "> fix the build", "The folder is /tmp \u{b7} not a banner"]
        );
        // It is still the last lines that are kept.
        assert_eq!(tail_of(said, 2), ["> fix the build", "The folder is /tmp \u{b7} not a banner"]);
    }

    #[test]
    fn the_pill_grows_with_its_agents_up_to_a_few() {
        let heights: Vec<f64> = (0..=SEATS + 3).map(pill_height).collect();
        // Every agent adds a tile, until the chip takes the place of the last.
        for pair in heights[..=SEATS].windows(2) {
            assert!(pair[1] > pair[0], "{heights:?}");
        }
        assert_eq!(pill_height(SEATS), pill_height(SEATS + 1));
        assert_eq!(seats(3), (3, 0));
        assert_eq!(seats(SEATS), (SEATS, 0));
        assert_eq!(seats(SEATS + 4), (SEATS - 1, 5));
        // Past the seats it stops growing.
        assert_eq!(pill_height(SEATS + 1), pill_height(SEATS + 40));
    }

    #[test]
    fn the_rail_hugs_the_edge_and_is_centred_in_what_is_free() {
        let area = laptop();
        let size = rail_size(3);
        let right = rail_frame(area, size, Side::Right, MIDDLE);
        // Mended to the NEW fact (build275, one plate on the edge): the plate stands against the edge of the screen with no air between, so its window has no
        // margin there (it had the margin and `EDGE` points of air beyond it), and keeps its margin on the inner side, above and below.
        assert_eq!(right.x + right.w, area.x + area.w);
        assert_eq!(right.y + right.h / 2.0, area.y + area.h / 2.0);
        let left = rail_frame(area, size, Side::Left, MIDDLE);
        assert_eq!(left.x, area.x);
        assert_eq!((left.w, left.h), (right.w, right.h));
    }

    #[test]
    fn nothing_is_put_above_the_free_part_of_the_screen() {
        let area = laptop();
        let rail = rail_frame(area, rail_size(30), Side::Right, MIDDLE);
        assert!(rail.y >= area.y && rail.y + rail.h <= area.y + area.h);
        // A card taller than the room is made to fit.
        let card = card_frame(area, rail, (CARD_WIDTH, 5000.0), Side::Right, rail.y + 10.0);
        assert!(card.y >= area.y && card.y + card.h <= area.y + area.h);
        assert!(inside(Frame { x: area.x - PAD, y: area.y - PAD, w: area.w + 2.0 * PAD, h: area.h + 2.0 * PAD }, card));
    }

    #[test]
    fn the_card_opens_towards_the_middle_of_the_screen_level_with_its_agent() {
        let area = laptop();
        let rail = rail_frame(area, rail_size(4), Side::Right, MIDDLE);
        let level = dot_level(rail, 1);
        let card = card_frame(area, rail, (CARD_WIDTH, 400.0), Side::Right, level);
        // The pill and the card are `APART`, margins aside.
        assert_eq!((rail.x + PAD) - (card.x + card.w - PAD), APART);
        assert!((card.y + card.h / 2.0 - level).abs() < 1.0);

        let rail = rail_frame(area, rail_size(4), Side::Left, MIDDLE);
        let card = card_frame(area, rail, (CARD_WIDTH, 400.0), Side::Left, dot_level(rail, 0));
        assert_eq!((card.x + PAD) - (rail.x + rail.w - PAD), APART);
    }

    #[test]
    fn a_card_is_kept_inside_when_its_agent_is_near_the_edge() {
        let area = laptop();
        let rail = rail_frame(area, rail_size(7), Side::Right, MIDDLE);
        let high = card_frame(area, rail, (CARD_WIDTH, 500.0), Side::Right, area.y + area.h - 5.0);
        assert!(high.y + high.h <= area.y + area.h + PAD - EDGE + 0.5);
        let low = card_frame(area, rail, (CARD_WIDTH, 500.0), Side::Right, area.y + 5.0);
        assert!(low.y >= area.y + EDGE - PAD - 0.5);
    }

    #[test]
    fn a_second_screen_to_the_left_keeps_its_place() {
        let area = Frame { x: -1920.0, y: 0.0, w: 1920.0, h: 1055.0 };
        let rail = rail_frame(area, rail_size(2), Side::Right, MIDDLE);
        assert!(rail.x >= area.x && rail.x + rail.w <= area.x + area.w + PAD);
        let card = card_frame(area, rail, (CARD_WIDTH, 420.0), Side::Right, dot_level(rail, 0));
        assert!(card.x >= area.x);
    }

    #[test]
    fn circles_are_where_the_layout_puts_them() {
        let rail = Frame { x: 0.0, y: 100.0, w: rail_size(3).0, h: rail_size(3).1 };
        // The first is some padding below the top margin: nothing is above the pill.
        let first = dot_level(rail, 0);
        assert_eq!(rail.y + rail.h - first, PAD + PILL_PAD + DOT / 2.0);
        assert_eq!(first - dot_level(rail, 1), DOT + DOT_GAP);
    }

    #[test]
    fn circles_are_a_gap_apart_and_nothing_stands_between_them() {
        assert_eq!(DOT_GAP, 6.0);
        let rail = Frame { x: 0.0, y: 0.0, w: rail_size(3).0, h: rail_size(3).1 };
        for at in 0..2 {
            // The system's coordinates go up: a thing under another has the smaller y.
            let ring_bottom = dot_level(rail, at) - DOT / 2.0;
            let next_ring_top = dot_level(rail, at + 1) + DOT / 2.0;
            assert_eq!(ring_bottom - next_ring_top, DOT_GAP, "{at}");
        }
        // Under the last tile there is the padding of the pill, and nothing before it.
        let last_bottom = dot_level(rail, 2) - DOT / 2.0;
        assert_eq!(last_bottom - (rail.y + PAD), PILL_PAD);
    }

    #[test]
    fn the_window_is_the_pill_and_its_margins_and_nothing_else() {
        for agents in [0, 1, 5, SEATS, SEATS + 1, 100] {
            let (w, h) = rail_size(agents);
            // Mended to the NEW fact (build275): the margins are on three sides, none at the edge (the sliver's window is the same).
            assert_eq!((w, h), (PILL_WIDTH + PAD, pill_height(agents) + 2.0 * PAD), "{agents}");
            // The pill is `PAD` in from every side of it: no button above, no room left for one.
            let rail = Frame { x: 40.0, y: 300.0, w, h };
            let top = rail.y + rail.h - PAD;
            let bottom = rail.y + PAD;
            assert_eq!(top - bottom, pill_height(agents), "{agents}");
            // The tiles sit symmetrically between the pill's top and bottom padding.
            let (shown, _) = seats(agents);
            if shown > 0 {
                let highest = dot_level(rail, 0) + DOT / 2.0;
                let lowest = dot_level(rail, shown - 1) - DOT / 2.0;
                assert_eq!(top - highest, PILL_PAD, "{agents}");
                // What is under the last tile: the padding (and the "+N" chip when there are more than SEATS).
                assert_eq!(
                    lowest - bottom,
                    TOOLS + PILL_PAD + if agents > SEATS { DOT + DOT_GAP } else { 0.0 },
                    "{agents}"
                );
            }
        }
    }

    #[test]
    fn a_circle_is_counted_from_the_top_of_the_window_however_tall_it_is() {
        let from_top = |agents: usize, at: usize| {
            let rail = Frame { x: 0.0, y: 0.0, w: rail_size(agents).0, h: rail_size(agents).1 };
            rail.y + rail.h - dot_level(rail, at)
        };
        // The margin, the padding of the pill and half a slot; then a slot and a gap for each one on. build161 item 2 mended this to the new fact:
        // 10 + 6 + 20 = 36, and a step of 40 + 6 = 46 (it was 34 and a step of 42 with the slot at 36).
        assert_eq!((from_top(3, 0), from_top(3, 1), from_top(3, 2)), (36.0, 82.0, 128.0));
        assert_eq!(from_top(1, 0), from_top(SEATS, 0));
    }

    #[test]
    fn what_the_card_has_to_say_makes_it_taller() {
        let plain = Card { agent: agent(1, Look::Idle), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        let mut busy = plain.clone();
        busy.agent.task = Some("fix the build".into());
        busy.agent.activity = Some("Ran cargo test".into());
        busy.tail = vec!["one".into(), "two".into(), "three".into()];
        assert!(card_height(&busy) > card_height(&plain));

        let mut asking = busy.clone();
        asking.agent.look = Look::Waiting;
        asking.agent.message = Some("needs a permission".into());
        asking.tail.clear();
        asking.menu = Some(Menu {
            kind: crate::menu::Kind::List,
            question: Some("Do you want to proceed?".into()),
            options: vec!["Yes".into(), "Yes, always".into(), "No".into()],
            cursor: Some(0),
            more: false,
        });
        assert!(card_height(&asking) > card_height(&plain));
        // Never absurd.
        let mut many = asking.clone();
        many.menu.as_mut().unwrap().options = vec!["x".to_string(); 40];
        assert_eq!(card_height(&many), 640.0);
        // An agent with nothing to say is only its head and its composer. MENDED to the new fact (the one-line head): the head is its line and the rule (`head_height`), the composer is
        // the capsule and nothing under it, and the two sections are `BLOCK` apart, the one gap between blocks, with no hairline between them.
        assert_eq!(card_height(&plain), PAD * 2.0 + INSET * 2.0 + head_height() + REPLY + BLOCK);
        assert!(card_height(&plain) >= CARD_MIN);
    }

    #[test]
    fn a_line_of_limits_is_a_block_of_the_body_and_the_card_is_taller_for_it() {
        let mut asked = Card { agent: agent(1, Look::Working), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        asked.agent.task = Some("fix the build".into());
        // Another block in the body: it is what the block is, and the gap that goes with it.
        let (bare, with) = (card_height_with(&asked, false), card_height_with(&asked, true));
        assert_eq!(with - bare, LIMITS + BLOCK);
        // Alone in the body, it is the block (and the few points over what is counted).
        let idle = Card { agent: agent(1, Look::Idle), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        assert!(card_height_with(&idle, true) >= card_height_with(&idle, false));
        // Nothing has been told in this test, so the card has no such line.
        assert_eq!(card_height(&asked), bare);
    }

    fn screen_card(agent: Agent, tail: &[&str]) -> Card {
        let tail = tail.iter().map(|line| line.to_string()).collect();
        Card { agent, menu: None, tail, pending: None, runs: Vec::new(), stack: Stack::default() }
    }

    fn names(blocks: &[Block]) -> Vec<&'static str> {
        blocks.iter().map(Block::name).collect()
    }

    #[test]
    fn the_card_is_as_tall_as_its_sections_and_the_gaps_between_them() {
        let frame = PAD * 2.0 + INSET * 2.0;
        // Nothing to say: the head and the composer, with a gap of `BLOCK` between them. MENDED to the new fact (the one-line head): the sections stand `BLOCK` apart, the one gap
        // between blocks, with no hairline, the head is its one line and the rule that closes it (the place and the time are in the line), and the composer is the capsule alone.
        let mut said = screen_card(agent(1, Look::Done), &[]);
        let head = head_height();
        assert_eq!(head, HEAD_ROW + RULE_GAP + RULE, "the place and the time stand in the head's line, and the rule closes the head");
        assert_eq!(card_height_with(&said, false), frame + head + REPLY + BLOCK);
        // Something to say: the body, and a gap more.
        said.agent.message = Some("All green.".into());
        let body = LINE + BODY_SLACK;
        assert_eq!(body_height(&blocks_of(&said, false), &said), body);
        assert_eq!(card_height_with(&said, false), frame + head + body + REPLY + BLOCK * 2.0);
        // Two blocks have the gap of the body between them.
        said.agent.task = Some("fix the build".into());
        let two = LINE + BLOCK + LINE + BODY_SLACK;
        assert_eq!(body_height(&blocks_of(&said, false), &said), two);
        // No pane to answer in: a row of buttons takes the place of the composer, and is shorter.
        let mut outside = screen_card(agent(2, Look::Idle), &[]);
        outside.agent.outside = Some(Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None });
        assert_eq!(card_height_with(&outside, false), (frame + head_height() + FOOTER + BLOCK).max(CARD_MIN), "and never less than the least a card is tall");
        // The composer is the capsule and nothing under it: what the foot held (to open, to stop, to mark as seen) is the head's press and the overflow. MENDED to the new fact (the
        // one-line head): the capsule, a gap and a foot of `FOOTER` made `COMPOSER`.
        assert_eq!(composer_height(&said.agent), REPLY);
        assert_eq!(composer_height(&outside.agent), FOOTER);
    }

    #[test]
    fn what_the_agent_said_is_the_card_and_the_screen_is_only_for_a_program_that_says_nothing() {
        // A shell has nothing but its screen.
        let mut card = screen_card(agent(1, Look::Idle), &["$ cargo test", "3 passed"]);
        assert_eq!(names(&blocks_of(&card, false)), ["screen"]);
        assert_eq!(Block::Screen(card.tail.clone()).height(&card), TAIL_PAD + TAIL_LINE * 2.0);
        // Limits, or something it said, are the card: the screen goes.
        assert_eq!(names(&blocks_of(&card, true)), ["limits"]);
        card.agent.message = Some("All green.".into());
        assert_eq!(blocks_of(&card, false), [Block::Said("All green.".into())]);
        // Its last reply is what it said, over the words of its state once it is over.
        card.agent.message = None;
        set_last_reply(&card.agent.key, Some("Refactored the sort\nAll tests green".into()));
        assert_eq!(blocks_of(&card, false), [Block::Said("Refactored the sort\nAll tests green".into())]);
        assert_eq!(Block::Said("Refactored the sort\nAll tests green".into()).height(&card), LINE * 2.0);
        // What failed is read before what it said last; at work it has no words of its own and the reply stays.
        card.agent.look = Look::Error;
        card.agent.message = Some("The build failed".into());
        assert_eq!(said_of(&card), Some("The build failed".to_string()));
        card.agent.look = Look::Working;
        assert_eq!(said_of(&card), Some("Refactored the sort\nAll tests green".to_string()));
        // A chat has no screen to show (the shell leaves its tail empty), and so its body can be empty altogether.
        let chat = screen_card(agent(2, Look::Idle), &[]);
        assert!(blocks_of(&chat, false).is_empty());
        assert_eq!(body_height(&[], &chat), 0.0);
    }

    #[test]
    fn a_question_is_shown_once_with_its_answers_under_it() {
        let mut asking = screen_card(agent(1, Look::Waiting), &["Do you want to proceed?", "1. Yes", "2. No"]);
        asking.agent.message = Some("Do you want to proceed?".into());
        asking.menu = Some(Menu {
            kind: crate::menu::Kind::List,
            question: Some("Do you want to proceed?".into()),
            options: vec!["Yes".into(), "No".into()],
            cursor: Some(0),
            more: false,
        });
        // The words of its state are the question: they are shown once, over the answers, and the screen is not the card.
        assert_eq!(names(&blocks_of(&asking, false)), ["question", "options"]);
        assert_eq!(Block::Options.height(&asking), OPTION * 2.0 + OPTION_GAP);
        // Other words of its state are read first.
        asking.agent.message = Some("needs a permission".into());
        assert_eq!(names(&blocks_of(&asking, false)), ["said", "question", "options"]);
    }

    #[test]
    fn the_capsule_holds_what_the_state_of_the_agent_asks_for() {
        let tools = |look: Look| tools_of(&agent(1, look));
        assert_eq!(tools(Look::Idle), [Tool::Open, Tool::Send]);
        assert_eq!(tools(Look::Working), [Tool::Open, Tool::Stop, Tool::Send]);
        assert_eq!(tools(Look::Waiting), [Tool::Open, Tool::Stop, Tool::Send]);
        assert_eq!(tools(Look::Done), [Tool::Open, Tool::Seen, Tool::Send]);
        assert_eq!(tools(Look::Error), [Tool::Open, Tool::Seen, Tool::Send]);
        // No pane to answer in, no capsule.
        let mut outside = agent(2, Look::Idle);
        outside.outside = Some(Outside { host: "iTerm".into(), cwd: None, resume: None, quiet_secs: None });
        assert!(tools_of(&outside).is_empty());
        let mut away = agent(3, Look::Idle);
        away.gone = Some(Gone { last_seen_secs: None, agents: 0, waiting: 0, why: None, stuck: false });
        assert!(tools_of(&away).is_empty());
        assert_eq!(Tool::Stop.name(), "stop");
    }

    /// What the bubble says, as plain words in order, for a test to compare.
    fn said(lines: &[TipLine]) -> Vec<&str> {
        lines.iter().map(|line| line.words.as_str()).collect()
    }

    fn told(five: Option<u32>, week: Option<u32>, pace: crate::limits::Pace) -> crate::limits::Said {
        let part = |percent: u32| crate::limits::Part {
            percent,
            fill: percent as f32 / 100.0,
            pace,
            resets_in: "2h".to_string(),
            at: "18:00".to_string(),
        };
        crate::limits::Said { pools: Vec::new(), five: five.map(part), week: week.map(part), month: None, resets: None, old: None }
    }

    #[test]
    fn the_bubble_says_what_the_agent_was_asked_where_it_is_and_how_it_stands() {
        let working = Agent {
            task: Some("Fix the build".to_string()),
            place: Some("api".to_string()),
            for_secs: 125,
            ..agent(1, Look::Working)
        };
        let lines = tip_lines(&working, None);
        // MENDED to the new fact (build161 item 4, the landing's `Cursio needs you`): ONE sentence leads (it said `Claude Code · Working 2m`), what it was
        // asked follows as a quiet line (it was in the plain ink), and where it is carries how long it has stood so (`api · 2m`, it was the end of the first line).
        assert_eq!(said(&lines), ["Claude Code is working", "Fix the build", "api \u{b7} 2m"]);
        assert_eq!(
            lines.iter().map(|line| line.tone).collect::<Vec<_>>(),
            [TipTone::State(Look::Working), TipTone::Quiet, TipTone::Quiet]
        );
        // A task that runs over several lines is one line.
        let long = Agent { task: Some("  Fix the build\n\n  and run the tests  ".to_string()), ..working.clone() };
        assert_eq!(tip_lines(&long, None)[1].words, "Fix the build and run the tests");
    }

    /// The first thing a person asks of a tile is who it is and how it stands (the landing's `Codex needs you`), and the bubble answered what it
    /// was asked and never named the agent when it had a task. So the first line is the name and how it stands; then what it was asked, as one
    /// line; then where it is; then the limit. (MENDED by build161 item 4: the first line is one sentence now, and the time is with the place.)
    #[test]
    fn tip_lines_lead_with_name_and_state() {
        let working = Agent {
            task: Some("  Fix the build\n\n  and run the tests  ".to_string()),
            place: Some("api".to_string()),
            for_secs: 125,
            ..agent(1, Look::Working)
        };
        let lines = tip_lines(&working, Some(&told(Some(39), None, crate::limits::Pace::On)));
        assert_eq!(said(&lines), ["Claude Code is working", "Fix the build and run the tests", "api \u{b7} 2m", "5 h limit 39%"]);
        assert_eq!(
            lines.iter().map(|line| line.tone).collect::<Vec<_>>(),
            [TipTone::State(Look::Working), TipTone::Quiet, TipTone::Quiet, TipTone::Limit(Level::Ok)]
        );
        // The seat is what it is called, as in the head of the card: it stands for the name in the sentence (it said `builder · Claude Code · Working 2m`).
        let seated = Agent { seat: Some("builder".to_string()), ..working.clone() };
        assert_eq!(tip_lines(&seated, None)[0].words, "builder is working");
        let seated_at_rest = Agent { seat: Some("builder".to_string()), place: None, ..agent(2, Look::Idle) };
        assert_eq!(said(&tip_lines(&seated_at_rest, None)), ["builder is idle"]);
        // A tile that asks for the person says so first, and the dot before it is the colour of waiting (the words are in the ink of a title); one at rest
        // has the dot of rest too (it was in the plain ink with none); one that cannot be reached has no dot (its tile has none), the plain tone.
        let waiting = Agent { for_secs: 90, ..agent(3, Look::Waiting) };
        let first = &tip_lines(&waiting, None)[0];
        assert_eq!((first.words.as_str(), first.tone), ("Claude Code needs you", TipTone::State(Look::Waiting)));
        let mut away = agent(4, Look::Working);
        away.gone = Some(Gone { last_seen_secs: Some(240), agents: 1, waiting: 0, why: None, stuck: false });
        let first = &tip_lines(&away, None)[0];
        assert_eq!((first.words.as_str(), first.tone), ("Claude Code is unreachable", TipTone::Plain));
        assert_eq!(tip_lines(&agent(5, Look::Idle), None)[0].tone, TipTone::State(Look::Idle));
    }

    #[test]
    fn with_no_task_the_bubble_names_the_seat_and_what_the_agent_is() {
        let plain = Agent { place: None, ..agent(1, Look::Idle) };
        // Nothing asked, nowhere told: its name and how it stands, and no time before it has been so for a minute.
        // MENDED to the new fact (build161 item 4): the name and how it stands are ONE sentence, `Claude Code is idle` (it was `Claude Code · Idle`), and a
        // seat is what it is called (it was `builder · Claude Code · Idle`).
        assert_eq!(said(&tip_lines(&plain, None)), ["Claude Code is idle"]);
        let seated = Agent { seat: Some("builder".to_string()), place: Some("review".to_string()), ..agent(2, Look::Idle) };
        assert_eq!(said(&tip_lines(&seated, None)), ["builder is idle", "review"]);
        // A task of only blanks is none.
        let blank = Agent { task: Some("  \n ".to_string()), ..plain };
        assert_eq!(said(&tip_lines(&blank, None)), ["Claude Code is idle"]);
    }

    #[test]
    fn the_home_folder_is_home_in_the_bubble_and_a_place_that_is_none_has_no_line() {
        let home = Agent { place: Some("~".to_string()), ..agent(1, Look::Idle) };
        // MENDED to the new fact (r205: fix212 item 7 made the bubble say `~`, as the card, the head of a pane and the card of a tab do; build167's s5, the owner's A613,
        // says `Home` where it would print a bare tilde, in the bubble and in the card (`folder_words`) and the pane's head and the tab's card keep the tilde; build161
        // item 4 made the first line the sentence `Claude Code is idle`).
        assert_eq!(said(&tip_lines(&home, None)), ["Claude Code is idle", "Home"]);
        // Only a place that is the home folder itself: a folder with a name that has a `~` in it is a folder.
        let under = Agent { place: Some("host \u{b7} ~/api".to_string()), ..agent(1, Look::Idle) };
        assert_eq!(tip_lines(&under, None)[1].words, "host \u{b7} ~/api");
        let nowhere = Agent { place: Some("  ".to_string()), ..agent(1, Look::Idle) };
        assert_eq!(said(&tip_lines(&nowhere, None)), ["Claude Code is idle"]);
    }

    #[test]
    fn how_it_stands_has_the_word_of_every_place_and_the_time_once_it_is_a_minute() {
        let at = |look: Look, secs: u64| Agent { for_secs: secs, ..agent(1, look) };
        // MENDED to the new fact (build161 item 4): how it stands is the end of the sentence at the head, after the name (`Claude Code is working`), and
        // the time is no longer in it: it is with the place, from a minute on (`cursio · 1m`; it was `Working 1m` at the end of the first line).
        let stands = |agent: &Agent| {
            let first = tip_lines(agent, None).remove(0);
            (first.words.strip_prefix("Claude Code ").expect("the name comes first").to_string(), first.tone)
        };
        let place = |agent: &Agent| tip_lines(agent, None).get(1).map(|line| line.words.clone());
        assert_eq!(stands(&at(Look::Working, 59)), ("is working".to_string(), TipTone::State(Look::Working)));
        assert_eq!(stands(&at(Look::Working, 60)).0, "is working");
        assert_eq!(place(&at(Look::Working, 59)).as_deref(), Some("cursio"));
        assert_eq!(place(&at(Look::Working, 60)).as_deref(), Some("cursio \u{b7} 1m"));
        assert_eq!(stands(&at(Look::Waiting, 90)), ("needs you".to_string(), TipTone::State(Look::Waiting)));
        assert_eq!(place(&at(Look::Waiting, 90)).as_deref(), Some("cursio \u{b7} 1m"));
        assert_eq!(stands(&at(Look::Done, 4000)).0, "is done");
        assert_eq!(place(&at(Look::Done, 4000)).as_deref(), Some("cursio \u{b7} 1h"));
        assert_eq!(stands(&at(Look::Error, 3)).0, "failed");
        // The word is the one the card and the lists say (the model's `activity::state_word`), in lower case at the end of the sentence.
        for look in [Look::Waiting, Look::Working, Look::Done, Look::Error, Look::Idle] {
            assert!(stands(&at(look, 0)).0.ends_with(&look.word().to_lowercase()), "{look:?}");
        }
        // An entry for a computer that cannot be reached says so, whatever look it has.
        let mut away = at(Look::Idle, 0);
        away.gone = Some(Gone { last_seen_secs: Some(240), agents: 2, waiting: 0, why: None, stuck: false });
        assert_eq!(stands(&away).0, "is unreachable");
        // With no place told the time is the line by itself, and with neither there is no line.
        let nowhere = |secs: u64| Agent { place: None, for_secs: secs, ..agent(1, Look::Working) };
        assert_eq!(place(&nowhere(120)).as_deref(), Some("2m"));
        assert_eq!(place(&nowhere(5)), None);
    }

    /// The first line of the bubble is ONE sentence (build161 item 4, the landing's `● Cursio needs you`): the name and how it stands in the words that read on
    /// from it, the dot of how it stands before it (the line's tone is the look), and a long name is cut whole so that the end of the sentence stays.
    #[test]
    fn tip_lines_say_who_needs_you() {
        let said_by = |look: Look| tip_lines(&Agent { name: "Codex".to_string(), place: None, ..agent(1, look) }, None).remove(0);
        for (look, words) in [
            (Look::Waiting, "Codex needs you"),
            (Look::Working, "Codex is working"),
            (Look::Done, "Codex is done"),
            (Look::Idle, "Codex is idle"),
            (Look::Error, "Codex failed"),
        ] {
            let first = said_by(look);
            assert_eq!((first.words.as_str(), first.tone), (words, TipTone::State(look)), "{look:?}");
        }
        // The dot is a part of the line's width, and only the first line of a tile that has one carries it.
        let plain = [TipLine { words: "Codex needs you".to_string(), tone: TipTone::Plain }];
        let dotted = [TipLine { words: "Codex needs you".to_string(), tone: TipTone::State(Look::Waiting) }];
        assert!((tip_size(&dotted).0 - tip_size(&plain).0 - (TIP_DOT + TIP_DOT_GAP)).abs() < 1e-9);
        // A name of 30 letters is cut at `TIP_NAME_MOST` with an ellipsis and the sentence still ends with what it says.
        let long = Agent { name: "n".repeat(30), place: None, ..agent(2, Look::Waiting) };
        let first = tip_lines(&long, None).remove(0);
        assert_eq!(first.words, format!("{}\u{2026} needs you", "n".repeat(TIP_NAME_MOST - 1)));
        assert_eq!(first.words.chars().count(), TIP_NAME_MOST + " needs you".chars().count());
        // Whole: a cluster that the cut would fall in the middle of (a family of four, seven `char`s) goes with its end, never half.
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        let named = Agent { name: format!("{}{family}{}", "a".repeat(20), "b".repeat(8)), place: None, ..agent(3, Look::Done) };
        let first = tip_lines(&named, None).remove(0);
        assert_eq!(first.words, format!("{}\u{2026} is done", "a".repeat(20)));
        // A name that fits is not touched.
        let exact = Agent { name: "x".repeat(TIP_NAME_MOST), place: None, ..agent(4, Look::Working) };
        assert_eq!(tip_lines(&exact, None)[0].words, format!("{} is working", "x".repeat(TIP_NAME_MOST)));
    }

    #[test]
    fn the_bubble_tells_how_much_of_the_limit_is_used_in_the_colour_of_the_limit() {
        let agent = Agent { place: None, ..agent(1, Look::Working) };
        let lines = tip_lines(&agent, Some(&told(Some(39), Some(70), crate::limits::Pace::On)));
        // MENDED to the new fact (build161 item 4): the name and how it stands are one sentence, one line, so the limit is the second.
        assert_eq!(said(&lines), ["Claude Code is working", "5 h limit 39%"]);
        assert_eq!(lines[1].tone, TipTone::Limit(Level::Ok));
        // The week's when the 5 hours' is not told.
        let week = tip_lines(&agent, Some(&told(None, Some(80), crate::limits::Pace::On)));
        assert_eq!(week.last().map(|line| (line.words.as_str(), line.tone)), Some(("Week limit 80%", TipTone::Limit(Level::Warn))));
        // Nothing told, nothing said.
        assert_eq!(said(&tip_lines(&agent, Some(&told(None, None, crate::limits::Pace::On)))), ["Claude Code is working"]);
        assert_eq!(said(&tip_lines(&agent, None)), ["Claude Code is working"]);
    }

    #[test]
    fn a_limit_warns_from_three_in_four_or_when_it_goes_too_fast_and_is_in_danger_from_nine_in_ten() {
        use crate::limits::Pace;
        let level = |percent: u32, pace: Pace| Level::of(told(Some(percent), None, pace).five.as_ref().unwrap());
        assert_eq!(level(0, Pace::Under), Level::Ok);
        assert_eq!(level(74, Pace::On), Level::Ok);
        assert_eq!(level(75, Pace::On), Level::Warn);
        assert_eq!(level(10, Pace::Over), Level::Warn);
        assert_eq!(level(89, Pace::Under), Level::Warn);
        assert_eq!(level(90, Pace::Under), Level::Danger);
        assert_eq!(level(100, Pace::Over), Level::Danger);
    }

    #[test]
    fn the_pointer_has_to_rest_on_a_circle_before_its_bubble_comes() {
        let mut rest = Rest::default();
        assert_eq!(rest.over(Some(1), 1000), None);
        assert_eq!(rest.wait(1000), Some(REST));
        assert_eq!(rest.over(Some(1), 1000 + REST - 1), None);
        assert_eq!(rest.wait(1000 + REST - 1), Some(1));
        assert_eq!(rest.over(Some(1), 1000 + REST), Some(1));
        // Once it is up nothing is pending.
        assert_eq!(rest.wait(1000 + REST), None);
        // A hand that crosses the tiles shows nothing: each has to be rested on.
        let mut across = Rest::default();
        for (ms, slot) in [(0, 0), (100, 1), (200, 2), (300, 3), (500, 3)] {
            assert_eq!(across.over(Some(slot), ms), None, "{ms}");
        }
    }

    #[test]
    fn the_bubble_goes_when_the_pointer_has_been_on_no_circle_for_a_moment() {
        let mut rest = Rest::default();
        rest.over(Some(0), 0);
        assert_eq!(rest.over(Some(0), REST), Some(0));
        // It leaves: the bubble stays through the moment of a slip and goes after it.
        assert_eq!(rest.over(None, 1000), Some(0));
        assert_eq!(rest.wait(1000), Some(LEAVE));
        assert_eq!(rest.over(None, 1000 + LEAVE - 1), Some(0));
        assert_eq!(rest.over(None, 1000 + LEAVE), None);
        assert_eq!(rest.wait(1000 + LEAVE), None);
        // The pointer comes back before that: it never went.
        let mut slip = Rest::default();
        slip.over(Some(0), 0);
        slip.over(Some(0), REST);
        slip.over(None, 600);
        assert_eq!(slip.over(Some(0), 600 + LEAVE - 1), Some(0));
        assert_eq!(slip.over(None, 700 + LEAVE), Some(0), "the moment begins again each time the pointer leaves");
    }

    #[test]
    fn moving_from_one_circle_to_the_next_shows_one_bubble_and_no_gap() {
        let mut rest = Rest::default();
        rest.over(Some(0), 0);
        assert_eq!(rest.over(Some(0), REST), Some(0));
        // Across the glass between two tiles, then onto the next: the bubble is the next tile's at once, and was never gone.
        assert_eq!(rest.over(None, 700), Some(0));
        assert_eq!(rest.over(Some(1), 740), Some(1));
        assert_eq!(rest.wait(740), None);
        assert_eq!(rest.over(Some(1), 5000), Some(1));
        // The toolkit's own hovers say it in either order: the tile that is left says nothing of the one that is on.
        let mut hovers = Rest::default();
        hovers.hover(0, true, 0);
        assert_eq!(hovers.tick(REST), Some(0));
        assert_eq!(hovers.hover(1, true, 1000), Some(1));
        assert_eq!(hovers.hover(0, false, 1001), Some(1), "leaving a tile the pointer is no longer on changes nothing");
        assert_eq!(hovers.over(Some(1), 1001 + LEAVE * 4), Some(1));
        assert_eq!(hovers.hover(1, false, 2000), Some(1));
        assert_eq!(hovers.tick(2000 + LEAVE), None);
    }

    #[test]
    fn a_click_puts_the_bubble_away_and_the_pointer_rests_again() {
        let mut rest = Rest::default();
        rest.over(Some(2), 0);
        assert_eq!(rest.over(Some(2), REST), Some(2));
        rest.forget();
        assert_eq!(rest.shown(), None);
        assert_eq!(rest.wait(REST), None);
        assert_eq!(rest.over(Some(2), REST + 10), None);
        assert_eq!(rest.over(Some(2), REST + 10 + REST), Some(2));
    }

    #[test]
    fn the_pointer_is_on_a_circle_where_the_circle_is() {
        let area = Frame { x: 0.0, y: 0.0, w: 1440.0, h: 876.0 };
        for side in [Side::Left, Side::Right] {
            let rail = rail_frame(area, rail_size(4), side, MIDDLE);
            // The column of tiles stands against the edge of the screen: its window has no margin there, and has one on the inner side.
            let (at_edge, inner) = match side {
                Side::Left => (rail.x, rail.x + PILL_WIDTH),
                Side::Right => (rail.x + rail.w, rail.x + rail.w - PILL_WIDTH),
            };
            let x = (at_edge + inner) / 2.0;
            for slot in 0..4 {
                let level = dot_level(rail, slot);
                assert_eq!(slot_at(rail, side, 4, (x, level)), Some(slot), "{side:?}");
                assert_eq!(slot_at(rail, side, 4, (x, level + DOT / 2.0 - 0.5)), Some(slot), "{side:?}");
                assert_eq!(slot_at(rail, side, 4, (x, level - DOT / 2.0 + 0.5)), Some(slot), "{side:?}");
            }
            // On the glass between two tiles, above the first and under the last, nothing is under the pointer.
            assert_eq!(slot_at(rail, side, 4, (x, dot_level(rail, 0) - DOT / 2.0 - DOT_GAP / 2.0)), None, "{side:?}");
            assert_eq!(slot_at(rail, side, 4, (x, dot_level(rail, 0) + DOT / 2.0 + 1.0)), None, "{side:?}");
            assert_eq!(slot_at(rail, side, 4, (x, dot_level(rail, 3) - DOT / 2.0 - 1.0)), None, "{side:?}");
            // Off the column: in the margin on its inner side, or past the edge of the screen.
            let toward = if side == Side::Left { 1.0 } else { -1.0 };
            assert_eq!(slot_at(rail, side, 4, (inner + toward, dot_level(rail, 1))), None, "{side:?}");
            assert_eq!(slot_at(rail, side, 4, (at_edge - toward, dot_level(rail, 1))), None, "{side:?}");
            // The chip of a pill that has more than there are seats for has no bubble.
            let crowded = rail_frame(area, rail_size(9), side, MIDDLE);
            assert_eq!(slot_at(crowded, side, 9, (x, dot_level(crowded, SEATS - 2))), Some(SEATS - 2), "{side:?}");
            assert_eq!(slot_at(crowded, side, 9, (x, dot_level(crowded, SEATS - 1))), None, "{side:?}");
        }
    }

    /// build168 s8: the bubble has the room of step 1 (`design::POP`: 12 across and `HALF` above and below, where it had 9) and its words are set in two of the four sizes of a
    /// floating thing (the first line was 13); the bubble is counted and not asked, so these numbers are what the window is made as big as.
    #[test]
    fn the_bubble_takes_the_room_of_step_one_and_the_sizes_of_the_four() {
        use crate::design::{POP, frame_check::SIZES};
        assert_eq!((TIP_INSET_X, TIP_INSET_Y), (f64::from(POP.pad.across), f64::from(POP.pad.down)));
        assert_eq!((TIP_INSET_X, TIP_INSET_Y), (12.0, 6.0));
        for (what, size) in [("first line", TIP_TITLE_SIZE), ("the others", TIP_TEXT_SIZE)] {
            assert!(SIZES.contains(&(size as f32)), "{what}: {size} is none of {SIZES:?}");
        }
    }

    #[test]
    fn the_bubble_is_as_wide_as_its_longest_line_and_as_tall_as_its_lines() {
        let line = |words: &str| TipLine { words: words.to_string(), tone: TipTone::Plain };
        let short = tip_size(&[line("Idle")]);
        let three = tip_size(&[line("Idle"), line("api"), line("Working 2m")]);
        let four = tip_size(&[line("Idle"), line("api"), line("Working 2m"), line("5 h limit 39%")]);
        // The margins of every panel are in it, and the room inside them.
        assert_eq!(short.1, 2.0 * PAD + 2.0 * TIP_INSET_Y + TIP_TITLE_LINE);
        assert_eq!(three.1 - short.1, 2.0 * TIP_LINE);
        assert_eq!(four.1 - three.1, TIP_LINE);
        // Short words do not make it narrower than the least; long ones do not make it wider than the most.
        assert_eq!(short.0, TIP_LEAST + 2.0 * PAD);
        let long = tip_size(&[line(&"Refactor the parser to use a precedence climbing loop. ".repeat(4))]);
        assert_eq!(long.0, TIP_MOST + 2.0 * PAD);
        // In between it follows the words.
        let some = tip_size(&[line("Refactor the parser to use a loop")]);
        assert!(some.0 > short.0 && some.0 < long.0, "{some:?}");
        // Wider letters take more room than narrow ones.
        assert!(words_width("MMMMMMMM", 12.0) > words_width("iiiiiiii", 12.0) * 2.0);
    }

    #[test]
    fn a_step_goes_to_the_next_agent_and_stops_at_the_ends() {
        let agents = vec![agent(1, Look::Waiting), agent(2, Look::Done), agent(3, Look::Working)];
        let key = |pane: u32| (None, pane);
        assert_eq!(step(&agents, Some(&key(1)), 1), Some(key(2)));
        assert_eq!(step(&agents, Some(&key(2)), 1), Some(key(3)));
        // The list is not a ring.
        assert_eq!(step(&agents, Some(&key(3)), 1), Some(key(3)));
        assert_eq!(step(&agents, Some(&key(1)), -1), Some(key(1)));
        assert_eq!(step(&agents, Some(&key(3)), -2), Some(key(1)));
        // From nowhere: the top, or the bottom when going up.
        assert_eq!(step(&agents, None, 1), Some(key(1)));
        assert_eq!(step(&agents, None, -1), Some(key(3)));
        assert_eq!(step(&agents, Some(&key(9)), 1), Some(key(1)));
        assert_eq!(step(&[], Some(&key(1)), 1), None);
    }

    #[test]
    fn the_next_agent_to_answer_is_one_that_wants_the_user_and_not_the_one_just_answered() {
        let agents = vec![
            agent(1, Look::Waiting),
            agent(2, Look::Waiting),
            agent(3, Look::Error),
            agent(4, Look::Done),
        ];
        assert_eq!(next_urgent(&agents, &(None, 1)), Some((None, 2)));
        assert_eq!(next_urgent(&agents, &(None, 2)), Some((None, 1)));
        let quiet = vec![agent(1, Look::Waiting), agent(2, Look::Done), agent(3, Look::Working)];
        assert_eq!(next_urgent(&quiet, &(None, 1)), None);
        assert_eq!(next_urgent(&[], &(None, 1)), None);
    }

    #[test]
    fn the_number_keys_pick_the_choices_and_y_and_n_answer_a_yes_or_no() {
        let list = Menu {
            kind: crate::menu::Kind::List,
            question: None,
            options: vec!["Yes".into(), "Yes, always".into(), "No".into()],
            cursor: Some(0),
            more: false,
        };
        assert_eq!(choice_of(&list, "1"), Some(0));
        assert_eq!(choice_of(&list, "3"), Some(2));
        // There is no fourth, and no zeroth.
        assert_eq!(choice_of(&list, "4"), None);
        assert_eq!(choice_of(&list, "0"), None);
        // `y` and `n` are for a question that wants them.
        assert_eq!(choice_of(&list, "y"), None);
        assert_eq!(choice_of(&list, "enter"), None);
        let yes_no = Menu {
            kind: crate::menu::Kind::YesNo,
            question: Some("Continue? [y/N]".into()),
            options: vec!["Yes".into(), "No".into()],
            cursor: None,
            more: false,
        };
        assert_eq!(choice_of(&yes_no, "y"), Some(0));
        assert_eq!(choice_of(&yes_no, "n"), Some(1));
        assert_eq!(choice_of(&yes_no, "2"), Some(1));
        assert_eq!(choice_of(&yes_no, "3"), None);
        assert_eq!(choice_of(&yes_no, "x"), None);
    }

    #[test]
    fn a_text_takes_as_many_lines_as_it_runs_to() {
        assert_eq!(lines_of("", 3), 1);
        assert_eq!(lines_of("fix the build", 3), 1);
        assert_eq!(lines_of(&"x".repeat(46), 3), 1);
        assert_eq!(lines_of(&"x".repeat(47), 3), 2);
        assert_eq!(lines_of(&"x".repeat(500), 3), 3);
        // A break is a line of its own.
        assert_eq!(lines_of("one\ntwo\nthree\nfour", 5), 4);
        assert_eq!(lines_of("one\ntwo\nthree\nfour", 3), 3);
    }

    #[test]
    fn a_longer_message_makes_the_card_taller() {
        let mut short = Card { agent: agent(1, Look::Done), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        short.agent.message = Some("All green.".into());
        let mut long = short.clone();
        long.agent.message = Some("x".repeat(120));
        assert!(card_height(&long) > card_height(&short));
        // A message is shown in three lines at most.
        let mut two = short.clone();
        two.agent.message = Some("x".repeat(60));
        assert_eq!(card_height(&two), card_height(&short) + LINE);
        let mut longer = short.clone();
        longer.agent.message = Some("x".repeat(1200));
        assert_eq!(card_height(&longer), card_height(&long));
    }

    #[test]
    fn the_pointer_is_looked_for_often_when_it_may_be_going_to_the_rail_and_seldom_when_it_is_not() {
        // On the rail, near it, or just moved: as often as ever.
        assert_eq!(look_again_in(true, false, 100), LOOK_EVERY);
        assert_eq!(look_again_in(false, true, 100), LOOK_EVERY);
        assert_eq!(look_again_in(false, false, 0), LOOK_EVERY);
        assert_eq!(look_again_in(false, false, 7), LOOK_EVERY);
        // At rest, far from it: seldom.
        assert_eq!(look_again_in(false, false, 8), LOOK_AT_REST);
        const { assert!(LOOK_AT_REST > 2 * LOOK_EVERY) };
        // What is near is the window and a margin of its own all round, and no more.
        let frame = Frame { x: 1000.0, y: 300.0, w: 60.0, h: 200.0 };
        assert!(near_the_rail(frame, (1030.0, 400.0), FAR_FROM_RAIL));
        assert!(near_the_rail(frame, (1000.0 - FAR_FROM_RAIL + 1.0, 400.0), FAR_FROM_RAIL));
        assert!(!near_the_rail(frame, (1000.0 - FAR_FROM_RAIL - 1.0, 400.0), FAR_FROM_RAIL));
        assert!(!near_the_rail(frame, (1030.0, 300.0 + 200.0 + FAR_FROM_RAIL + 1.0), FAR_FROM_RAIL));
    }

    #[test]
    fn computers_are_told_apart_by_the_fewest_letters_that_do() {
        assert_eq!(host_labels(&["devbox"]), ["DE"]);
        assert_eq!(host_labels(&["mini", "devbox"]), ["MI", "DE"]);
        // Two words: their initials.
        assert_eq!(host_labels(&["dev-a", "dev-b"]), ["DA", "DB"]);
        assert_eq!(host_labels(&["mac mini", "mac-studio"]), ["MM", "MS"]);
        // The same two letters: more of the name, in step, so that all are as long as the longest has to be.
        assert_eq!(host_labels(&["devbox", "devmini"]), ["DEVB", "DEVM"]);
        assert_eq!(host_labels(&["box1", "box2"]), ["BOX1", "BOX2"]);
        // The same four letters: the first three, and the place in the list.
        assert_eq!(host_labels(&["buildfarm1", "buildfarm2"]), ["BUI1", "BUI2"]);
        // What has no letters has a mark; what is not Latin is capitalised as it is.
        assert_eq!(host_labels(&["--"]), ["?"]);
        assert_eq!(host_labels(&["\u{43c}\u{438}\u{43d}\u{438}"]), ["\u{41c}\u{418}"]);
        assert!(host_labels(&[]).is_empty());
    }

    #[test]
    fn only_an_agent_of_another_computer_has_a_chip_and_the_same_name_is_told_apart() {
        let on = |machine: Option<&str>, pane| Agent { key: (machine.map(str::to_string), pane), ..agent(pane, Look::Working) };
        let agents = vec![on(None, 1), on(Some("devbox"), 1), on(Some("devmini"), 1), on(Some("devbox"), 2)];
        // Pane 1 of two computers is the same name, and the same tile: the chips tell them apart.
        assert_eq!(
            host_chips(&agents),
            [None, Some("DEVB".to_string()), Some("DEVM".to_string()), Some("DEVB".to_string())]
        );
        assert_ne!(agents[1].key, agents[2].key);
        // Alone, a computer is two letters.
        assert_eq!(host_chips(&agents[..2]), [None, Some("DE".to_string())]);
        // The entry of a computer that cannot be reached is the computer: no chip on it, and none for its sake.
        let away = Agent {
            key: (Some("other".to_string()), UNREACHABLE),
            how: None,
            gone: Some(Gone { last_seen_secs: None, agents: 0, waiting: 0, why: None, stuck: false }),
            ..agent(0, Look::Idle)
        };
        let all = [away, on(Some("devbox"), 1)];
        assert_eq!(host_chips(&all), [None, Some("DE".to_string())]);
    }

    #[test]
    fn what_the_card_says_of_a_computer_that_cannot_be_reached() {
        let gone = |secs, agents, waiting, why: Option<&str>, stuck| Gone {
            last_seen_secs: secs,
            agents,
            waiting,
            why: why.map(str::to_string),
            stuck,
        };
        assert_eq!(gone(Some(240), 3, 1, None, false).seen_words(), "last seen 4m ago");
        assert_eq!(gone(Some(45), 0, 0, None, false).seen_words(), "last seen just now");
        assert_eq!(gone(None, 0, 0, None, false).seen_words(), "not reached yet");
        assert_eq!(
            gone(Some(240), 3, 1, None, false).words(),
            "It had 3 agents then, 1 of them waiting for you. Cursio asks again by itself."
        );
        assert_eq!(gone(Some(10), 1, 1, None, false).words(), "It had 1 agent then, and it waited for you. Cursio asks again by itself.");
        assert_eq!(gone(Some(10), 1, 0, Some("Connection refused"), false).words(), "It had 1 agent then. Connection refused. Cursio asks again by itself.");
        // A login that is refused is not asked again until the user has seen to it.
        // Mended: the why of a Computer that waits for a person is said as its chip says it (`Needs a login`), not in the lower case of `Needs::short`.
        assert_eq!(
            gone(None, 0, 0, Some("needs a login"), true).words(),
            "Nothing is known of it yet. Needs a login. Cursio waits for you to put that right."
        );
        // It has no pane and says "Unreachable", not "Idle".
        let entry = Agent { gone: Some(gone(None, 0, 0, None, false)), ..agent(0, Look::Idle) };
        assert_eq!(entry.word(), "Unreachable");
        assert_eq!(agent(1, Look::Idle).word(), "Idle");
        // And its card has no field for a reply: it is as tall as a card of an agent that has no pane.
        let card = |agent: Agent| Card { agent, menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        assert_eq!(card_height(&card(entry)), card_height(&card(Agent { outside: Some(Outside { host: "ssh".into(), cwd: None, resume: None, quiet_secs: None }), ..agent(0, Look::Idle) })));
    }

    #[test]
    fn an_entry_that_says_a_computer_is_gone_is_not_a_place_to_jump_to_nor_something_that_waits() {
        let away = Agent {
            key: (Some("devbox".to_string()), UNREACHABLE),
            how: None,
            gone: Some(Gone { last_seen_secs: Some(5), agents: 2, waiting: 2, why: None, stuck: false }),
            ..agent(0, Look::Idle)
        };
        let agents = [away.clone(), waited(1, Look::Waiting, 30)];
        assert_eq!(waiting_order(&agents), vec![(None, 1)]);
        assert_eq!(next_urgent(&agents, &(None, 9)), Some((None, 1)));
        // Idle: it is no dot on the sliver and no ask.
        assert_eq!(Tally::of(std::slice::from_ref(&away)).urgent(), 0);
        assert_eq!(sliver_dot(&Tally::of(&[away])), None);
    }

    #[test]
    fn the_entry_of_the_list_of_what_was_missed_is_counted_as_none_of_the_agents() {
        let list = Agent { key: (None, crate::while_away::AWAY), ..agent(0, Look::Idle) };
        let working = agent(1, Look::Working);
        assert_eq!(Tally::of(&[list, working.clone()]), Tally::of(&[working]), "its Threads are counted, once, and it adds none of its own");
    }

    #[test]
    fn an_answer_on_its_way_to_another_computer_says_so_and_a_failed_one_says_why() {
        let sent = |stage: Stage| Pending {
            key: (Some("devbox".to_string()), 4),
            title: "Claude Code".into(),
            option: 0,
            label: "Yes".into(),
            hold: 2.0,
            serial: 3,
            stage,
        };
        assert!(sent(Stage::Held).is_held() && !sent(Stage::Sending).is_held());
        assert_eq!(sent(Stage::Held).words(true), "Sending \u{201c}Yes\u{201d}");
        assert_eq!(sent(Stage::Sending).words(true), "Sending \u{201c}Yes\u{201d} on devbox\u{2026}");
        assert_eq!(sent(Stage::Sending).words(false), "Sending \u{201c}Yes\u{201d} to Claude Code on devbox\u{2026}");
        assert_eq!(
            sent(Stage::Failed("could not reach devbox".into())).words(true),
            "Not sent to Claude Code on devbox: could not reach devbox"
        );
    }

    #[test]
    fn the_entry_of_a_computer_is_numbered_like_no_pane_and_like_no_agent_outside_cursio() {
        const { assert!(UNREACHABLE > crate::wire::LAUNCHED_FROM) };
        const { assert!(UNREACHABLE < crate::workspace::elsewhere::FIRST) };
        assert!(!crate::workspace::elsewhere::is_elsewhere(UNREACHABLE));
    }

    #[test]
    fn a_computer_that_is_off_is_no_reason_for_the_rail_to_come_up_unless_agents_went_with_it() {
        let gone = |agents| Agent {
            key: (Some("devbox".to_string()), UNREACHABLE),
            how: None,
            gone: Some(Gone { last_seen_secs: Some(5), agents, waiting: 0, why: None, stuck: false }),
            ..agent(0, Look::Idle)
        };
        assert_eq!(shown_count(&[]), 0);
        assert_eq!(shown_count(&[gone(0)]), 0);
        assert_eq!(shown_count(&[gone(2)]), 1);
        assert_eq!(shown_count(&[gone(0), agent(1, Look::Working)]), 1, "it is on the rail beside what is there, and is not counted");
        assert!(!wanted(Show::Always, shown_count(&[gone(0)]), false, false));
        assert!(wanted(Show::Always, shown_count(&[gone(3)]), false, false));
    }

    #[test]
    fn the_footer_says_what_is_held_and_for_whom() {
        let held = |label: &str| Pending { key: (None, 1), title: "omp".into(), option: 0, label: label.into(), hold: 2.0, serial: 1, stage: Stage::Held };
        assert_eq!(held("Yes").words(true), "Sending \u{201c}Yes\u{201d}");
        assert_eq!(held("Yes").words(false), "Sending \u{201c}Yes\u{201d} to omp");
        // A box is marked, or unmarked, and what ends a form sends what was ticked.
        assert_eq!(held("[ ] Tests").words(true), "Marking \u{201c}Tests\u{201d}");
        assert_eq!(held("[x] Tests").words(false), "Unmarking \u{201c}Tests\u{201d} for omp");
        assert_eq!(held("Send").words(true), "Sending the answers");
        assert_eq!(held("Submit").words(false), "Sending the answers to omp");
        assert_eq!(held("Next").words(false), "Going on to the next question in omp");
    }

    fn waited(pane: u32, look: Look, secs: u64) -> Agent {
        Agent { for_secs: secs, ..agent(pane, look) }
    }

    fn panes(keys: &[Key]) -> Vec<u32> {
        keys.iter().map(|key| key.1).collect()
    }

    /// The panes the jump key goes to in a row of presses, a second apart.
    fn presses(jumped: &mut Jumped, agents: &[Agent], times: usize, start: u64) -> Vec<(u32, usize, usize)> {
        (0..times)
            .map(|n| {
                let jump = jumped.press(waiting_order(agents), &[], start + n as u64).expect("something waits");
                (jump.key.1, jump.nth, jump.of)
            })
            .collect()
    }

    #[test]
    fn the_jump_key_takes_what_asks_then_what_finished_then_what_failed_each_with_the_longest_wait_first() {
        let agents = [
            waited(1, Look::Working, 500),
            waited(2, Look::Error, 900),
            waited(3, Look::Done, 100),
            waited(4, Look::Waiting, 30),
            waited(5, Look::Waiting, 300),
            waited(6, Look::Done, 700),
            waited(7, Look::Idle, 9000),
        ];
        assert_eq!(panes(&waiting_order(&agents)), [5, 4, 6, 3, 2]);
    }

    #[test]
    fn agents_that_have_waited_the_same_time_keep_the_order_they_were_listed_in() {
        let mut agents = vec![waited(3, Look::Waiting, 60), waited(1, Look::Waiting, 60), waited(2, Look::Waiting, 60)];
        assert_eq!(panes(&waiting_order(&agents)), [3, 1, 2]);
        // On two computers: this Mac's first, as the rail lists them, and the other's after.
        agents.push(Agent { key: (Some("devbox".to_string()), 1), ..waited(0, Look::Waiting, 60) });
        assert_eq!(waiting_order(&agents)[3], (Some("devbox".to_string()), 1));
    }

    #[test]
    fn an_agent_that_runs_outside_cursio_is_not_a_place_to_jump_to() {
        let outside = Outside { host: "iTerm".to_string(), cwd: None, resume: None, quiet_secs: None };
        let agents = [Agent { outside: Some(outside), ..waited(1, Look::Waiting, 900) }, waited(2, Look::Waiting, 5)];
        assert_eq!(panes(&waiting_order(&agents)), [2]);
    }

    #[test]
    fn the_first_press_goes_to_the_longest_wait_and_the_next_ones_go_on_and_round() {
        let agents = [waited(1, Look::Waiting, 10), waited(2, Look::Waiting, 90), waited(3, Look::Waiting, 50)];
        let mut jumped = Jumped::default();
        assert_eq!(
            presses(&mut jumped, &agents, 5, 0),
            [(2, 1, 3), (3, 2, 3), (1, 3, 3), (2, 1, 3), (3, 2, 3)]
        );
    }

    #[test]
    fn with_nothing_waiting_there_is_nowhere_to_go_and_nothing_is_remembered() {
        let mut jumped = Jumped::default();
        assert_eq!(jumped.press(waiting_order(&[]), &[], 0), None);
        let busy = [waited(1, Look::Working, 5), waited(2, Look::Idle, 5)];
        assert_eq!(jumped.press(waiting_order(&busy), &[], 1), None);
        assert_eq!(jumped, Jumped::default());
        // And then something asks: it is the first of one.
        let asks = [waited(1, Look::Working, 5), waited(2, Look::Waiting, 5)];
        assert_eq!(jumped.press(waiting_order(&asks), &[], 2), Some(Jump { key: (None, 2), nth: 1, of: 1 }));
    }

    #[test]
    fn one_agent_that_waits_is_where_every_press_goes() {
        let agents = [waited(4, Look::Done, 8)];
        let mut jumped = Jumped::default();
        assert_eq!(presses(&mut jumped, &agents, 3, 0), [(4, 1, 1), (4, 1, 1), (4, 1, 1)]);
    }

    #[test]
    fn an_agent_answered_on_the_way_does_not_make_the_key_skip_the_one_after_it() {
        let mut agents = vec![waited(1, Look::Waiting, 100), waited(2, Look::Waiting, 90), waited(3, Look::Waiting, 80)];
        let mut jumped = Jumped::default();
        assert_eq!(presses(&mut jumped, &agents, 1, 0), [(1, 1, 3)]);
        // The first is answered: it is at work again, and the key goes to the second, and not the third.
        agents[0] = waited(1, Look::Working, 0);
        assert_eq!(presses(&mut jumped, &agents, 3, 1), [(2, 1, 2), (3, 2, 2), (2, 1, 2)]);
    }

    #[test]
    fn a_tab_closed_on_the_way_is_the_same_and_the_one_at_the_end_goes_round_to_the_first() {
        let mut agents = vec![waited(1, Look::Waiting, 100), waited(2, Look::Waiting, 90), waited(3, Look::Waiting, 80)];
        let mut jumped = Jumped::default();
        assert_eq!(presses(&mut jumped, &agents, 3, 0), [(1, 1, 3), (2, 2, 3), (3, 3, 3)]);
        // The last it went to is closed: what comes after it is the first.
        agents.pop();
        assert_eq!(presses(&mut jumped, &agents, 2, 3), [(1, 1, 2), (2, 2, 2)]);
        // Both that are left are gone, and a new one asks: that one.
        let agents = [waited(9, Look::Waiting, 1)];
        assert_eq!(presses(&mut jumped, &agents, 1, 5), [(9, 1, 1)]);
    }

    #[test]
    fn an_agent_on_another_computer_is_gone_to_by_its_computer_and_pane() {
        let there = Agent { key: (Some("devbox".to_string()), 7), ..waited(0, Look::Waiting, 400) };
        let agents = [waited(1, Look::Waiting, 10), there];
        let mut jumped = Jumped::default();
        let first = jumped.press(waiting_order(&agents), &[], 0).unwrap();
        assert_eq!(first.key, (Some("devbox".to_string()), 7));
        assert_eq!(jump_words(&first, &agents[1]), "1 of 2 waiting: Claude Code in cursio on devbox");
        assert_eq!(jumped.press(waiting_order(&agents), &[], 1).unwrap().key, (None, 1));
        // The computer goes (it was gone to, and the key was pressed again): what is left is where the key goes.
        let mut jumped = Jumped::default();
        assert_eq!(jumped.press(waiting_order(&agents), &[], 0).unwrap().key, (Some("devbox".to_string()), 7));
        assert_eq!(jumped.press(waiting_order(&agents[..1]), &[], 1).unwrap().key, (None, 1));
    }

    #[test]
    fn someone_who_asks_while_the_key_is_going_round_is_met_where_the_order_puts_them() {
        let mut agents = vec![waited(1, Look::Waiting, 100), waited(2, Look::Waiting, 90)];
        let mut jumped = Jumped::default();
        assert_eq!(presses(&mut jumped, &agents, 1, 0), [(1, 1, 2)]);
        // Pane 3 has waited longer than pane 2: it comes between them.
        agents.push(waited(3, Look::Waiting, 95));
        assert_eq!(presses(&mut jumped, &agents, 3, 1), [(3, 2, 3), (2, 3, 3), (1, 1, 3)]);
    }

    #[test]
    fn the_key_starts_again_when_it_was_not_pressed_for_a_while() {
        let agents = [waited(1, Look::Waiting, 100), waited(2, Look::Waiting, 90)];
        let mut jumped = Jumped::default();
        assert_eq!(jumped.press(waiting_order(&agents), &[], 0).unwrap().key.1, 1);
        // Just in time: on to the second.
        assert_eq!(jumped.press(waiting_order(&agents), &[], JUMP_MEMORY).unwrap().key.1, 2);
        // Too late: the first again, as for a first press.
        assert_eq!(jumped.press(waiting_order(&agents), &[], JUMP_MEMORY * 2 + 1).unwrap().key.1, 1);
        // A clock that went back is not trusted either.
        assert_eq!(jumped.press(waiting_order(&agents), &[], 3).unwrap().key.1, 1);
    }

    #[test]
    fn fifty_that_wait_are_each_gone_to_once_and_then_the_round_begins_again() {
        let agents: Vec<Agent> = (1..=50).map(|pane| waited(pane, Look::Waiting, u64::from(pane) * 10)).collect();
        let mut jumped = Jumped::default();
        let gone = presses(&mut jumped, &agents, 51, 0);
        // The one that has waited longest is the one with the highest number.
        let order: Vec<u32> = gone[..50].iter().map(|(pane, ..)| *pane).collect();
        assert_eq!(order, (1..=50).rev().collect::<Vec<u32>>());
        assert!(gone.iter().all(|(_, _, of)| *of == 50));
        assert_eq!(gone.iter().take(50).map(|(_, nth, _)| *nth).collect::<Vec<_>>(), (1..=50).collect::<Vec<_>>());
        assert_eq!(gone[50], (50, 1, 50), "and round again");
    }

    #[test]
    fn what_is_said_of_a_jump_tells_which_agent_it_is_and_why_it_waits() {
        let asking = waited(1, Look::Waiting, 5);
        let jump = |nth, of| Jump { key: (None, 1), nth, of };
        assert_eq!(jump_words(&jump(2, 3), &asking), "2 of 3 waiting: Claude Code in cursio");
        let done = waited(1, Look::Done, 5);
        assert_eq!(jump_words(&jump(1, 1), &done), "1 of 1 waiting: Claude Code in cursio (finished)");
        let failed = Agent { place: None, seat: Some("builder".to_string()), ..waited(1, Look::Error, 5) };
        assert_eq!(jump_words(&jump(3, 4), &failed), "3 of 4 waiting: builder (failed)");
    }

    fn asks(pane: u32, kind: crate::waiting::Kind, title: &str, waited: u64) -> crate::waiting::Item {
        use crate::waiting::{Item, Route, Source};
        let key: Key = (None, pane);
        let mut item = Item::new(key.clone(), Source::Status, kind, title, Route::Keys { pane: key });
        item.agent = "Claude".to_string();
        item.place = Some(format!("tab {pane}"));
        item.waited = std::time::Duration::from_secs(waited);
        item
    }

    #[test]
    fn the_card_lists_the_other_asks_in_the_order_of_the_queue_and_steps_along_it() {
        use crate::waiting::{Kind, Queue};
        let now = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        let mut queue = Queue::default();
        queue.sync(vec![asks(1, Kind::Plan, "Tidy", 5), asks(2, Kind::Permission, "Run ls", 9), asks(3, Kind::Question, "Which?", 20)], now);
        // The permission and the question come before the plan, and the one that has waited longer comes first of them.
        let stack = stack_of(&queue, &(None, 2));
        assert_eq!(stack.place, Some((2, 3)));
        let rows: Vec<(&str, &str)> = stack.others.iter().map(|row| (row.title.as_str(), row.who.as_str())).collect();
        assert_eq!(rows, [("Which?", "Claude \u{b7} tab 3"), ("Tidy", "Claude \u{b7} tab 1")]);
        // The card of an agent that does not ask lists all of them, and is not in the queue.
        let outside = stack_of(&queue, &(None, 9));
        assert_eq!((outside.place, outside.others.len()), (None, 3));
        // The card knows its own ask by the queue's name for it, which is not another agent's; an agent that does not ask has none.
        let own = queue.of_pane(&(None, 2)).map(|waiting| waiting.id.clone());
        assert!(own.is_some() && stack.ask == own && stack_of(&queue, &(None, 3)).ask != own, "{:?}", stack.ask);
        assert_eq!(outside.ask, None);
        // A step goes along the queue, and stops at its ends, where the rail's own order goes on.
        let order: Vec<Key> = queue.ordered().iter().map(|waiting| waiting.key.clone()).collect();
        assert_eq!(step_queue(&order, &(None, 3), 1), Some((None, 2)));
        assert_eq!(step_queue(&order, &(None, 2), -1), Some((None, 3)));
        assert_eq!(step_queue(&order, &(None, 1), 1), None);
        assert_eq!(step_queue(&order, &(None, 3), -1), None);
        assert_eq!(step_queue(&order, &(None, 9), 1), None);
    }

    #[test]
    fn the_card_grows_with_the_asks_it_lists_and_says_how_many_more_there_are() {
        let plain = Card { agent: agent(1, Look::Waiting), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Stack::default() };
        let row = |n: u32| Queued { key: (None, n), kind: crate::waiting::Kind::Question, who: "Codex".into(), title: "Which?".into() };
        let mut listing = plain.clone();
        listing.stack.others = vec![row(2), row(3)];
        assert_eq!(stack_height(&Stack::default()), 0.0);
        assert_eq!(stack_height(&listing.stack), LABEL + 4.0 + STACK_ROW * 2.0);
        assert!(card_height_with(&listing, false) > card_height_with(&plain, false));
        // Past the ones it lists, a line says how many more.
        let mut many = plain.clone();
        many.stack.others = (2..12).map(row).collect();
        assert_eq!(stack_height(&many.stack), LABEL + 4.0 + STACK_ROW * (STACK_SHOWN + 1) as f64);
    }

    #[test]
    fn the_dot_of_a_tab_says_needs_you_when_the_queue_has_an_ask_and_goes_back_when_it_is_answered() {
        use crate::waiting::{Kind, Pick, Place, Queue, Standing};
        let now = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        let mut queue = Queue::default();
        // A chat that asks says nothing hook-like for itself (idle), and an agent that is at work has an ask in the queue all the same.
        queue.sync(vec![asks(1, Kind::Permission, "Run ls", 5), asks(2, Kind::Question, "Which?", 9)], now);
        let standings = queue.standings();
        let shown = |pane: u32, says: Look| look_by_queue(says, standings.get(&(None, pane)));
        assert_eq!(shown(1, Look::Idle), Look::Waiting);
        assert_eq!(shown(2, Look::Working), Look::Waiting);
        // What the queue knows nothing of keeps the word the agent has for itself, the one that says "waiting" included.
        assert_eq!(shown(3, Look::Working), Look::Working);
        assert_eq!(shown(3, Look::Done), Look::Done);
        assert_eq!(shown(3, Look::Waiting), Look::Waiting);
        // Answered: the dot goes back, though the agent goes on saying "waiting" until it says it is at work.
        let id = queue.of_pane(&(None, 1)).unwrap().id.clone();
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        let standings = queue.standings();
        assert_eq!(look_by_queue(Look::Waiting, standings.get(&(None, 1))), Look::Working);
        assert_eq!(look_by_queue(Look::Idle, standings.get(&(None, 1))), Look::Idle);
        assert_eq!(look_by_queue(Look::Waiting, standings.get(&(None, 2))), Look::Waiting);
        // The rule is the queue's, and is said once.
        assert!(Standing::Asks("Run ls".to_string()).needs_you() && !Standing::Answered.needs_you());
    }

    #[test]
    fn the_jump_key_goes_through_the_queue_in_its_own_order_then_what_finished_then_what_failed() {
        use crate::waiting::{Kind, Queue};
        let now = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        let agents = [
            waited(1, Look::Waiting, 900),
            waited(2, Look::Waiting, 30),
            waited(3, Look::Waiting, 60),
            waited(4, Look::Done, 500),
            waited(5, Look::Error, 700),
            waited(6, Look::Working, 5),
            // A chat's ask is in the queue and the chat says nothing hook-like: it is a place to go all the same.
            waited(7, Look::Idle, 10),
        ];
        let mut queue = Queue::default();
        queue.sync(
            vec![
                asks(1, Kind::Plan, "Tidy", 900),
                asks(2, Kind::Permission, "Run ls", 30),
                asks(3, Kind::Question, "Which?", 60),
                asks(7, Kind::Permission, "Run cargo", 10),
            ],
            now,
        );
        let in_queue: Vec<Key> = queue.ordered().iter().map(|waiting| waiting.key.clone()).collect();
        // What the card lists first comes first: questions and permissions, the one that waited longest first, and the plan after them,
        // however long it has waited. (The old order of the key was by the wait alone: 1, 3, 2.)
        assert_eq!(panes(&jump_order(&in_queue, &agents)), [3, 2, 7, 1, 4, 5]);
        assert_eq!(panes(&waiting_order(&agents)), [1, 3, 2, 4, 5]);
        // An agent outside Cursio has no pane to go to, and an ask of an agent that is not on the rail is no place either.
        let outside = Outside { host: "iTerm".to_string(), cwd: None, resume: None, quiet_secs: None };
        let some = [Agent { outside: Some(outside), ..waited(3, Look::Waiting, 60) }, waited(2, Look::Waiting, 30)];
        assert_eq!(panes(&jump_order(&in_queue, &some)), [2]);
        // With nothing in the queue and nothing over, there is no order.
        assert!(jump_order(&[], &[waited(1, Look::Working, 5), waited(2, Look::Idle, 5)]).is_empty());
        // An ask in the queue is not gone to twice because the agent also says "waiting".
        assert_eq!(jump_order(&in_queue[..1], &[waited(3, Look::Waiting, 60)]).len(), 1);
    }

    #[test]
    fn the_jump_key_does_not_go_where_the_person_is_already_and_goes_on_to_the_next() {
        let order: Vec<Key> = [3, 2, 1].iter().map(|pane| (None, *pane)).collect();
        let mut jumped = Jumped::default();
        // The first of the queue is in the tab in front: the key goes to the second, which is the 2nd of 3.
        let first = jumped.press(order.clone(), &[(None, 3)], 0).unwrap();
        assert_eq!((first.key.1, first.nth, first.of), (2, 2, 3));
        // From there (the tab in front is that one now) the next, and then round.
        let second = jumped.press(order.clone(), &[(None, 2)], 1).unwrap();
        assert_eq!((second.key.1, second.nth), (1, 3));
        let third = jumped.press(order.clone(), &[(None, 1)], 2).unwrap();
        assert_eq!((third.key.1, third.nth), (3, 1));
        // The person is at none of them: the first of the queue, as before.
        let mut jumped = Jumped::default();
        assert_eq!(jumped.press(order.clone(), &[(None, 9)], 0).unwrap().key.1, 3);
        // All of what waits is where the person is: the key does nothing, and nothing is remembered. Nor when nothing waits at all.
        let mut jumped = Jumped::default();
        assert_eq!(jumped.press(order.clone(), &order, 0), None);
        assert_eq!(jumped, Jumped::default());
        assert_eq!(jumped.press(Vec::new(), &[], 1), None);
    }

    #[test]
    fn tsp_osc_7770_asks_surface_in_onequeue_and_rail_card_with_options_yes_no_and_free_text() {
        use crate::menu::{Kind as MenuKind, Press};
        use crate::tsp::{AskChoice, AskKind, Command, Event};
        use crate::waiting::{self, Item, Kind as WaitKind, Pick, Place, Queue, Route, Source};
        let now = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        let key = (None, 11);

        // 1. Select ask -> 1..9 options -> sends Command::Answer { id, value }.
        let select_ev = Event::Ask {
            id: "ask-sel".into(),
            kind: AskKind::Select,
            title: "Choose target".into(),
            body: None,
            options: vec![
                AskChoice::Detailed { label: "Staging".into(), value: Some("stg".into()), description: None },
                AskChoice::Detailed { label: "Production".into(), value: Some("prod".into()), description: None },
            ],
            placeholder: None,
            other: false,
            multi: false,
        };
        let select_ask = select_ev.to_ask().unwrap();
        let select_menu = select_ask.menu().unwrap();
        assert_eq!(select_menu.kind, MenuKind::List);
        assert_eq!(choice_of(&select_menu, "1"), Some(0));
        assert_eq!(choice_of(&select_menu, "2"), Some(1));
        assert_eq!(
            select_ask.answer(1),
            vec![Press::Text(Command::Answer { id: "ask-sel".into(), value: "prod".into() }.to_osc())]
        );

        let mut item = Item::new(key.clone(), Source::Tsp, WaitKind::Question, "Choose target", Route::Tsp { pane: key.clone() });
        item.ident = "ask-sel".into();
        item.options = waiting::choices(&select_menu.options);
        item.free_text = select_ask.is_free_text();
        let mut queue = Queue::default();
        queue.sync(vec![item], now);
        assert_eq!(queue.count(), 1);
        let id = queue.of_pane(&key).unwrap().id.clone();
        let taken = queue.answer(&id, Place::Rail, Pick::Option(1), now).unwrap();
        assert_eq!(taken.carry.route, Route::Tsp { pane: key.clone() });

        // 2. Confirm ask -> y/n or 1/2 -> sends Command::Answer { id, value: "yes" | "no" }.
        let confirm_ev = Event::Ask {
            id: "ask-cfm".into(),
            kind: AskKind::Confirm,
            title: "Apply migration?".into(),
            body: None,
            options: Vec::new(),
            placeholder: None,
            other: false,
            multi: false,
        };
        let confirm_ask = confirm_ev.to_ask().unwrap();
        let confirm_menu = confirm_ask.menu().unwrap();
        assert_eq!(confirm_menu.kind, MenuKind::YesNo);
        assert_eq!(choice_of(&confirm_menu, "y"), Some(0));
        assert_eq!(choice_of(&confirm_menu, "n"), Some(1));
        assert_eq!(
            confirm_ask.answer(0),
            vec![Press::Text(Command::Answer { id: "ask-cfm".into(), value: "yes".into() }.to_osc())]
        );
        assert_eq!(
            confirm_ask.answer(1),
            vec![Press::Text(Command::Answer { id: "ask-cfm".into(), value: "no".into() }.to_osc())]
        );

        // 3. Input ask -> free-text reply -> sends Command::Answer { id, value }.
        let input_ev = Event::Ask {
            id: "ask-in".into(),
            kind: AskKind::Input,
            title: "Branch name".into(),
            body: None,
            options: Vec::new(),
            placeholder: Some("feat/...".into()),
            other: true,
            multi: false,
        };
        let input_ask = input_ev.to_ask().unwrap();
        let input_menu = input_ask.menu().unwrap();
        assert_eq!(input_menu.kind, MenuKind::Text);
        assert!(input_ask.is_free_text());
        assert_eq!(
            input_ask.reply_press("feat/omp-tsp"),
            vec![Press::Text(Command::Answer { id: "ask-in".into(), value: "feat/omp-tsp".into() }.to_osc())]
        );
    }

    #[test]
    fn arrange_sorts_asking_then_pinned_then_working_then_idle_then_muted() {
        clear_slot_controls();
        let muted_asking = agent(1, Look::Waiting).muted(true);
        let idle = agent(2, Look::Idle);
        let working = agent(4, Look::Working);
        let pinned_idle = agent(5, Look::Idle).pinned(true);
        let pinned_working = agent(6, Look::Working).pinned(true);
        let asking = agent(7, Look::Waiting);

        let mut slots = vec![muted_asking, idle, working, pinned_idle, asking, pinned_working];
        arrange(&mut slots);

        let order: Vec<u32> = slots.iter().map(|a| a.key.1).collect();
        // Asking (7) -> Pinned Working (6), Pinned Idle (5) -> Working (4) -> Idle (2) -> Muted (1)
        assert_eq!(order, vec![7, 6, 5, 4, 2, 1]);
        clear_slot_controls();
    }

    #[test]
    fn muted_slots_do_not_trigger_attention_or_auto_popup_and_pin_mute_toggle_cleanly() {
        clear_slot_controls();
        let key = (None, 42);
        assert!(!is_pinned(&key));
        assert!(!is_muted(&key));
        assert!(toggle_pin(&key));
        assert!(is_pinned(&key));
        assert!(!toggle_pin(&key));
        assert!(!is_pinned(&key));

        let noisy = agent(42, Look::Waiting).muted(true);
        let tally = Tally::of(std::slice::from_ref(&noisy));
        assert_eq!(tally.urgent(), 0, "muted waiting slot must not count as urgent");
        let mut dismissed = Dismissal::at(0);
        assert!(
            dismissed.holds(tally.urgent()),
            "muted slot alone must not break dismissal or auto-popup the rail"
        );
        clear_slot_controls();
    }

    #[test]
    fn cost_and_last_reply_snippet_format_cleanly_for_rail_card() {
        clear_slot_controls();
        let slot = agent(10, Look::Working)
            .with_cost_usd(0.042)
            .with_last_reply("First line\nSecond line\nThird line");
        assert_eq!(slot.cost_words().as_deref(), Some("$0.04"));
        assert_eq!(slot.last_reply_lines(), vec!["Second line".to_string(), "Third line".to_string()]);
        assert_eq!(format_cost_usd(0.003).as_deref(), Some("<$0.01"));
        assert_eq!(format_cost_usd(0.0), None);
        clear_slot_controls();
    }

    #[test]
    fn blocks_of_ignores_blank_activity_and_question_and_falls_back_to_screen_when_nothing_is_said() {
        clear_slot_controls();
        let mut card = Card {
            agent: Agent {
                activity: Some("   ".into()),
                message: Some("   ".into()),
                ..agent(1, Look::Idle)
            },
            menu: Some(Menu {
                kind: crate::menu::Kind::List,
                question: Some("  ".into()),
                options: Vec::new(),
                cursor: None,
                more: false,
            }),
            tail: vec!["$ cargo check".into()],
            pending: None,
            runs: Vec::new(),
            stack: Default::default(),
        };
        assert_eq!(blocks_of(&card, false), vec![Block::Screen(vec!["$ cargo check".into()])]);

        // While Working, `agent.message` is not shown as `Block::Said`, so `card.tail` still shows when there is no reply.
        card.agent.look = Look::Working;
        card.agent.message = Some("Thinking".into());
        card.menu = None;
        assert_eq!(blocks_of(&card, false), vec![Block::Screen(vec!["$ cargo check".into()])]);

        clear_slot_controls();
    }

    /// A card of an agent that waits for leave to run `command`, as the window finds it: what it does is the ask (`Now::Approval`, which its hooks
    /// tell), and what it said is `message`.
    fn asking_to_run(message: &str, command: &str) -> Card {
        clear_slot_controls();
        let doing = crate::activity::Doing { now: Some(crate::activity::Now::Approval(format!("run {command}"))), ..Default::default() };
        screen_card(Agent { message: Some(message.into()), ..agent(1, Look::Waiting) }.with_doing(doing, 0), &[])
    }

    #[test]
    fn a_command_ask_has_its_command_in_a_block_of_its_own() {
        // build161 item 5 (the landing's card says the sentence and then the command in a box): the card said `Wants to run cargo test --locked` as one
        // sentence that its ellipsis ate the end of. Now the sentence is the lead and the command is a block under it, counted as the screen's box is.
        let card = asking_to_run("Wants to run cargo test --locked", "cargo test --locked");
        assert_eq!(said_of(&card).as_deref(), Some("Wants to run"));
        assert_eq!(command_of(&card), Some(vec!["cargo test --locked".to_string()]));
        let blocks = blocks_of(&card, false);
        assert_eq!(names(&blocks), ["said", "command"]);
        assert_eq!(blocks[1], Block::Command(vec!["cargo test --locked".into()]));
        assert_eq!(blocks[1].height(&card), TAIL_PAD + TAIL_LINE);
        assert_eq!(body_height(&blocks, &card), LINE + BLOCK + TAIL_PAD + TAIL_LINE + BODY_SLACK);
        // What the hooks of Claude Code say is cut at 48 letters with an ellipsis (`hooks::shorten`): it is the same ask, the command is whole in its block
        // (that is what the block is for) and the lead is what came before it.
        let command = "cargo test --locked --release --features offscreen --all-targets";
        let message = crate::hooks::shorten(&format!("Wants to run {command}")).expect("words");
        assert!(message.ends_with('\u{2026}') && message.chars().count() == 48, "the hooks cut it at 48 letters: {message}");
        let cut = asking_to_run(&message, command);
        assert_eq!(said_of(&cut).as_deref(), Some("Wants to run"));
        assert_eq!(command_of(&cut), Some(command_lines(command)));
        assert_eq!(command_lines(command).len(), 2);
        clear_slot_controls();
    }

    #[test]
    fn a_long_command_is_cut_to_four_lines_and_ends_with_an_ellipsis() {
        // Words of eight letters: a line holds 46 cells and the last space within its last ten is the 45th, so each line breaks AT a space and no word is torn.
        let command = ["abcdefgh"; 30].join(" ");
        let lines = command_lines(&command);
        assert_eq!(lines.len(), COMMAND_LINES, "{lines:?}");
        for line in &lines[..3] {
            assert_eq!(line, "abcdefgh abcdefgh abcdefgh abcdefgh abcdefgh");
        }
        // It goes on past the last line and says so in the cell kept for it, so that no line is wider than the others.
        assert!(lines[3].ends_with('\u{2026}'), "{lines:?}");
        assert!(lines.iter().all(|line| unicode_width::UnicodeWidthStr::width(line.as_str()) <= LETTERS_A_LINE), "{lines:?}");
        // With no space to break at (a path) a line breaks at the width.
        assert_eq!(command_lines(&"x".repeat(100)), vec!["x".repeat(46), "x".repeat(46), "x".repeat(8)]);
        // Exactly four lines of letters is whole, with no ellipsis; one letter more and the last one has it.
        let four = "y".repeat(COMMAND_LINES * LETTERS_A_LINE);
        assert_eq!(command_lines(&four).concat(), four);
        assert!(command_lines(&format!("{four}z")).last().is_some_and(|last| last.ends_with('\u{2026}')));
        // A cluster is never torn: a family of emoji that would cross the width goes whole to the next line.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let torn = command_lines(&format!("{} {family} end", "z".repeat(44)));
        assert_eq!(torn, vec!["z".repeat(44), format!("{family} end")], "{torn:?}");
    }

    #[test]
    fn an_ask_that_is_not_a_command_has_no_command_block() {
        // It asks to edit a file: no command, and the sentence stays whole.
        clear_slot_controls();
        let doing = crate::activity::Doing { now: Some(crate::activity::Now::Approval("edit main.rs".into())), ..Default::default() };
        let edit = screen_card(Agent { message: Some("Wants to edit main.rs".into()), ..agent(1, Look::Waiting) }.with_doing(doing, 0), &[]);
        assert_eq!(command_of(&edit), None);
        assert_eq!(said_of(&edit).as_deref(), Some("Wants to edit main.rs"));
        assert!(!names(&blocks_of(&edit, false)).contains(&"command"));
        // It asks to run a command in words that do not end with it (Codex says what the tool is for): its card is the sentence it was.
        let why = asking_to_run("Run the tests of the crate", "cargo test --locked");
        assert_eq!(command_of(&why), None);
        assert_eq!(said_of(&why).as_deref(), Some("Run the tests of the crate"));
        assert_eq!(names(&blocks_of(&why, false)), ["said"]);
        // Words that are the command and nothing else have no lead to be: the sentence stays.
        let bare = asking_to_run("cargo test --locked", "cargo test --locked");
        assert_eq!(command_of(&bare), None);
        assert_eq!(said_of(&bare).as_deref(), Some("cargo test --locked"));
        // The hooks say `run a command` when the agent did not say which: that is no command to put in a box.
        let nameless = asking_to_run("Wants to run a command", "a command");
        assert_eq!(command_of(&nameless), None);
        assert_eq!(said_of(&nameless).as_deref(), Some("Wants to run a command"));
        // The ask is over once the agent does not wait: the words it said last are not split.
        let mut over = asking_to_run("Wants to run cargo test --locked", "cargo test --locked");
        over.agent.look = Look::Done;
        assert_eq!(command_of(&over), None);
        assert!(!names(&blocks_of(&over, false)).contains(&"command"));
        clear_slot_controls();
    }

    /// One turn of a tool-heavy agent: it read two files, searched, changed two files (+18 -3) and ran the tests.
    fn a_turn_of_work() -> Vec<crate::chat::Item> {
        use crate::chat::{Detail, Item, Tool, ToolState};
        let tool = |id: &str, title: &str, kind: &str| Tool {
            id: id.into(),
            title: title.into(),
            kind: kind.into(),
            state: ToolState::Done,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        };
        let edit = |id: &str, path: &str, added: usize, removed: usize| {
            let mut edit = tool(id, &format!("Edit {path}"), "edit");
            edit.details.push(Detail::File(path.into()));
            edit.details.extend((0..added).map(|n| Detail::Added(format!("new {n}"))));
            edit.details.extend((0..removed).map(|n| Detail::Removed(format!("old {n}"))));
            Item::Tool(edit)
        };
        vec![
            Item::User { text: "fix the lexer".into(), queued: false, files: Vec::new() },
            Item::Tool(tool("1", "Read src/lexer.rs", "read")),
            Item::Tool(tool("2", "Read src/token.rs", "read")),
            Item::Tool(tool("3", "grep TODO", "search")),
            edit("4", "src/lexer.rs", 15, 2),
            edit("5", "src/token.rs", 3, 1),
            Item::Tool(tool("6", "cargo test", "execute")),
            Item::Said("Fixed.".into()),
        ]
    }

    #[test]
    fn one_turn_is_said_in_the_same_words_by_the_card_the_line_of_a_tab_and_the_list_of_sessions() {
        clear_slot_controls();
        let doing = crate::activity::of_items(&a_turn_of_work(), false);
        let done = Agent { message: Some("Fixed.".into()), ..agent(7, Look::Done) }.with_doing(doing, 0);
        // Mended to the new fact (b2488, Cursor's words): the edit leads and its size is the stat at the end, with no `in 2 files`.
        let words = "edited 2 files, explored 2 files, 1 search, ran 1 command +18 -3";
        // The line of a list (the Sessions panel names its row so, the vertical tab says it under its title) and the chip of a header.
        let line = |agent: &Agent| agent.say(|view| view.line());
        assert_eq!(line(&done), "Done \u{b7} edited 2 files +18 -3");
        assert_eq!(done.say(|view| view.chip()), "Done");
        assert_eq!(crate::sidebar::second_line(Look::Done, &line(&done), None), line(&done));
        // The sentence the tile of a tab and a notification say, and the card the rail opens.
        assert_eq!(done.say(|view| view.sentence()), format!("Done \u{b7} {words}"));
        assert_eq!(done.say(|view| view.card().text()), format!("Done \u{b7} {words}\nFixed."));
        let card = Card { agent: done.clone(), menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() };
        // MENDED to the new fact (the one-line head): beside the answer that it said (`Fixed.`) what the turn did is a detail of it, a line of the overflow of the head once it is open, in the same
        // words; as the card's own line it stays for an agent that works or has said nothing (below, and `helpers_row_tests`). A shut overflow has no block to find it in.
        let blocks = blocks_of(&card, false);
        assert!(!blocks.iter().any(|block| matches!(block, Block::Activity(_) | Block::Details(_))), "{:?}", names(&blocks));
        toggle_details(&done.key);
        let blocks = blocks_of(&card, false);
        let behind = blocks.into_iter().find_map(|block| if let Block::Details(rows) = block { Some(rows) } else { None });
        toggle_details(&done.key);
        assert_eq!(
            behind,
            Some(vec![(details::Detail::Doing, "Edited 2 files, explored 2 files, 1 search, ran 1 command +18 -3".to_string())])
        );

        // The same agent at work says what it does, in all of them, and the rest of the turn in the card.
        let mut doing = crate::activity::of_items(&a_turn_of_work()[..6], true);
        doing.now = Some(crate::activity::Now::At {
            act: crate::activity::Act { verb: crate::activity::Verb::Run, what: "cargo test".into() },
            same: 1,
        });
        let working = Agent { message: Some("Refactoring the parser".into()), ..agent(8, Look::Working) }.with_doing(doing, 3);
        assert_eq!(line(&working), "Running cargo test");
        assert_eq!(working.say(|view| view.chip()), "Running cargo");
        let card = Card { agent: working, menu: None, tail: Vec::new(), pending: None, runs: Vec::new(), stack: Default::default() };
        let activity = blocks_of(&card, false).into_iter().find_map(|block| match block {
            Block::Activity(text) => Some(text),
            _ => None,
        });
        assert_eq!(activity.as_deref(), Some("Running cargo test \u{b7} Edited 2 files, explored 2 files, 1 search +18 -3"));
        clear_slot_controls();
    }

    #[test]
    fn the_three_stand_ins_of_the_scenes_say_the_same_words_in_every_size() {
        clear_slot_controls();
        // `claude working "Refactoring the parser"`, `codex waiting "Codex wants to run cargo test"`, `gemini done "Updated the docs"`:
        // agents that say how they stand and one thing they said, and nothing of their steps.
        let said = |look, message: &str| Agent { message: Some(message.into()), ..agent(20, look) };
        let all = |agent: &Agent| {
            agent.say(|view| {
                let card = view.card();
                (view.chip(), view.line(), view.sentence(), card.head, card.more)
            })
        };
        let at_work = all(&said(Look::Working, "Refactoring the parser"));
        assert_eq!(at_work, ("Working".into(), "Refactoring the parser".into(), "Refactoring the parser".into(), "Refactoring the parser".into(), None));
        let asking = all(&said(Look::Waiting, "Codex wants to run cargo test"));
        assert_eq!(asking.0, "Needs you");
        assert_eq!(asking.1, "Needs you: Codex wants to run cargo test");
        assert_eq!((asking.2.as_str(), asking.3.as_str(), asking.4), ("Needs you: Codex wants to run cargo test", "Needs you: Codex wants to run cargo test", None));
        let done = all(&said(Look::Done, "Updated the docs"));
        assert_eq!(done, ("Done".into(), "Done".into(), "Done".into(), "Done".into(), Some("Updated the docs".into())));
        // The tab's second line is the line, and where it has no more than the word it falls back to what was asked.
        assert_eq!(crate::sidebar::second_line(Look::Working, &at_work.1, None), "Refactoring the parser");
        assert_eq!(crate::sidebar::second_line(Look::Done, &done.1, Some("Fix the docs")), "Done");
        // A failure says what failed, in the same shape as a question.
        assert_eq!(all(&said(Look::Error, "cargo test: 2 failed")).2, "Failed: cargo test: 2 failed");
        clear_slot_controls();
    }

    #[test]
    fn what_an_agent_does_is_news_to_the_rail_when_it_changes_or_stops_being_known_and_not_as_the_seconds_pass() {
        use crate::activity::{Act, Doing, Now, Tally, Verb};
        clear_slot_controls();
        let key = (None, 31);
        let reading = Doing {
            now: Some(Now::At { act: Act { verb: Verb::Read, what: "a.rs".into() }, same: 1 }),
            tally: Tally::default(),
            lapse: Some(30),
        };
        let before = doings_version();
        set_doing(&key, Some((reading.clone(), 0)));
        assert_eq!(doings_version(), before + 1, "a first word");
        set_doing(&key, Some((reading.clone(), 12)));
        assert_eq!(doings_version(), before + 1, "seconds that pass are not news");
        set_doing(&key, Some((reading.clone(), 31)));
        assert_eq!(doings_version(), before + 2, "that it is no longer known is");
        set_doing(&key, Some((Doing::default(), 31)));
        assert_eq!(doings_version(), before + 3, "another step is");
        set_doing(&key, None);
        assert_eq!(doings_version(), before + 4, "and so is the end of it");
        set_doing(&key, None);
        assert_eq!(doings_version(), before + 4, "but nothing to forget is not");
        clear_slot_controls();
    }
}

#[cfg(test)]
#[path = "rail/currency_tests.rs"]
mod currency_tests;

#[cfg(test)]
mod cluster_cut_tests;
#[cfg(test)]
#[path = "rail/gone_tests.rs"]
mod gone_tests;
#[cfg(test)]
#[path = "rail/text_folding_tests.rs"]
mod text_folding_tests;
#[cfg(test)]
mod held_lines_tests;
#[cfg(test)]
mod hand_tests;
#[cfg(test)]
mod tile_keys_tests;
#[cfg(test)]
mod drop_tests;
#[cfg(test)]
mod plate_tests;
#[cfg(test)]
mod pull_tests;
#[cfg(test)]
mod peek_tests;
#[cfg(test)]
mod hand_over_tests;
#[cfg(test)]
mod card_marks_tests;
#[cfg(test)]
mod helpers_row_tests;
#[cfg(test)]
mod failure_voice_tests;
#[cfg(test)]
mod language_tests;
// The head of a pane for an agent whose card is silent, which the tests of `vendors` used to ask.
#[cfg(test)]
mod vendor_heads_tests;
// What the details of a card hold, and where what the agent did stands beside what it said.
#[cfg(test)]
mod details_tests;
// A result nobody has seen is said instead of the sleep.
#[cfg(test)]
mod sleep_news_tests;
