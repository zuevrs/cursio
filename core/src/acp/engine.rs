mod asks;
// What a window is told of an ask is cut to what it takes, and the cut is said (`night_ask_cards_all_agents`).
mod ask_fit;
mod session;
mod turns;
mod audio;
mod updates;
mod keep;
mod swap;
mod account;
mod folder;
mod retry;
mod asleep;
mod door;
mod tool_ask;
mod compaction;
mod goal;
mod instructions;
mod own_log;
mod plan_hold;
mod failed;
mod withdrawn;
mod client_terminal;
mod text_only;
mod own_files;
mod change_hold;
mod change_waits;
mod tray;
mod model_wait;
mod model_words;
// What runs under the agent, looked at when a turn begins and after a Stop of it: the program of the pane asks, the engine never does (build230).
pub(super) mod tree;
// What an agent's commands run in when each is a group of its own, which the agent's own end does not reach: read while the agent is there and ended with it.
pub mod command_groups;
mod command_end;
mod paragraph;
mod login;
// The side questions of omp (`/btw`): what a window asks, what is sent to omp for it and what omp's records and frames are told as.
mod btw;
// Signing out of omp from the Thread: the accounts it has a login for, and how a sign-out that the window began went (`/logout`, b2394).
mod logout;
mod navigate;
mod air_updates;
mod air_later;
mod subagent_update;
// How many Threads work at once: a turn that finds every place held waits for room, in the Thread's own queue (`places.rs`).
mod room;
// A turn that the agent begins by itself, which nothing says began and nothing says ended (`own_turn.rs`).
mod own_turn;
mod provider_retry;
mod secret_ask;
mod helper_record;
mod helper_chunks;
mod helper_stop;
mod held_helpers;
// The answer of Claude Code's `/list-agents` with the folders of the other sessions left out.
mod list_agents;
// The window that Claude Code says in its answer to `/context`, which the usage ring takes in place of the adapter's size.
mod context_window;
// What the context is made of, as the answer to `/context` says it, told to the Thread as a snapshot (`chat::parts`).
mod context_parts;
// The usage ring of an agent that says no `usage_update` but the count of tokens with every update and the window of each model (Grok Build).
mod total_tokens;
// What the agent asked of itself to be woken for (`ScheduleWakeup`, `CronCreate`): a Thread that has one to come is not let go of.
mod wakeups;
// Where an MCP server is signed in to, said when a Codex or Claude Code Thread was asked to do it and cannot.
mod mcp_sign_in;
// That Devin signed itself out, and how to sign in again, said when its `/logout` ran in a Thread and the turn ended.
mod logout_note;
// The plan that an agent saves as a file and asks nothing about (Antigravity's `plan` mode): the end of the turn asks the person to go on with it.
mod plan_file;
// A command that the agent put in the background, kept in the roster after its call, its turn and a Stop: what the tray lists with no program of ours to name.
mod background;
// The commands that omp runs in the background, read from its own `/jobs` by the bridge: a row of the tray for each, with the Stop where omp takes one.
mod omp_jobs;
// How often the program asks for a tick: quickly while the engine counts something, once for each beat while it waits for the person.
pub(super) mod ticks;
// An update of a kind that nothing here has a name for: counted by name and said in the window's own log, where it was dropped with no sign.
mod unheard;
// The second start of dsh over its SDK after a Stop: said when it begins, and said again when it takes longer than a first start is waited for.
mod second_start;
// The lines that a mode that is an option has only in the agent's older list of modes: given to the option's rows.
mod mode_notes;
// What a close of a Thread with a turn at work says to an agent whose own Stop is what ends its commands (Hermes Agent), before the agent is ended (`acp::close_cancel`).
mod close_cancel;
// A permission that the agent went on without (its call ended while the question stood): the card goes.
mod overtaken;
// What the agent is told of files that were attached and are gone by the time the message is sent: one block of words that names them.
mod gone_files;
// The waits that have a clock and a way out: an agent at work that says nothing, and a Stop that the agent does not answer (`watches_waits`).
mod waits;
// What the live line says while an agent reaches for its server again, and what it goes back to.
mod reconnect;
// A list of commands or options that has nothing in it, said over a whole one, is believed when it is said twice in a row (`judge`).
mod list_holds;
mod mode_asks;
// What the agent is told when the person takes a turn back, with its next message (`chat::Input::Undone`).
mod undone;
// `Restart agent`: the agent is begun again in the same conversation, with the tool servers that are current (`chat::Input::RestartAgent`).
mod restart;
// A command that dsh answered with nothing and whose effect it tells a moment later (`/goal`, `/permission`): the note that it answered nothing waits for the effect.
mod late_state;
// What this run of the agent said of itself, kept as one `Said` and told to a window beside the single facts (`vendors::session_actions`).
mod said;
// Messages that wait, combined into one before they are sent and split again, by name (`chat::Input::QueueJoin`, `QueueSplit`).
mod joined;
// What a Thread may do as its agent last said it, judged again when a session is made again for it (`vendors::power`): a wider access waits for the person's word.
mod scope;
// The messages that waited in a session that the agent would not open again, brought back in the new session that takes its place (`restore_queue`).
mod refused;
// What the agent says of its models in this Thread, kept for the Computer that is asked whether work that names a model fits here (`models_said`).
mod models_kept;
#[cfg(unix)]
pub(super) use self::client_terminal::end_all_from_signal;

#[cfg(any(test, test_support))]
pub use self::session::learned_settings;
#[cfg(test)]
pub(super) use self::asks::MOST_WAITING_ASKS;
#[cfg(test)]
pub(super) use self::retry::Pace;
#[cfg(test)]
pub(super) use self::keep::{END_WITHIN, gate};
#[cfg(test)]
pub(super) use self::late_state::GRACE;
#[cfg(test)]
pub(super) use self::instructions::{Watch, instruction_words};
#[cfg(test)]
pub(super) use self::own_log::{failure_in_line, failure_in_text, failure_since, folders_of};
// Only the hostile tests of the Unix side (`done_within` over a pipe) read the end of a log by itself, so only they read this name.
#[cfg(all(test, unix))]
pub(super) use self::own_log::tail_of;
pub use self::own_log::{folders_here, lines_seen};
// What the agent of a Thread last said its access was, which the window that gives a Thread that goes on from another no more than that asks for (`workspace::fork_carry`); the session server, which has no window, does not.
#[allow(unused_imports)]
pub use self::scope::kept_access;
// What the Thread had is kept for its session under the folder that a Thread goes on in, which is where the program begun there reads it (`workspace::thread_attach`); the session server, which has no window, does not.
#[allow(unused_imports)]
pub use self::scope::carry_access;
#[cfg(test)]
pub(super) use self::scope::{carry_access_in, kept_access_in};
// The holder of an adapter that is held ahead of a Thread and the Thread that takes it (`acp::warm`) say the same first line, and read it by this name.
pub use self::session::first_request;
// The words that a Thread was started with, for the program that takes its place before its agent is started (`cli::launch_place`).
pub use self::session::first_words;
#[cfg(all(test, unix))]
pub(super) use self::own_files::use_folder;

use super::*;

// ---- the conversation -------------------------------------------------------------------

/// What happens, for the engine to answer.
#[derive(Debug)]
pub enum Ev {
    Start,
    Agent(Message),
    /// The agent wrote something that is no message.
    Noise(String),
    /// A line of what the agent says on its error output.
    Log(String),
    /// The agent ended, with this code if it had one.
    Gone(Option<i32>),
    Key(Key),
    /// A line of input, where there is no keyboard to type on.
    Said(String),
    InputEnd,
    Tick,
    Resize(usize),
    /// The sign-in that was run at the terminal (`Out::Login`) ended: well, or with the words of how it did not. Where it
    /// went well, the connection to the agent is a new one, which has to be begun.
    LoginDone(Result<(), String>),
    /// A line that the engine said to the agent was not written, for the agent does not read (so much of what was said to it waits
    /// already, see `cli::Outbox`): the line, given back. A request in it is answered as a failure, and the pane says it once.
    NotRead(String),
    /// The agent that was asked to be begun again (`Out::Restart`) is begun: the folder of the account that its environment was given,
    /// when it was given one; or the words of why it could not be run, in which case the one that was is still there and is let go of
    /// with the end of the conversation.
    Restarted(Result<Option<PathBuf>, String>),
    /// A call of Cursio's tool that asks the person (`ask_user_question`, at the Thread's door) came with its questions (build88 h4).
    ToolAsk(tool_ask::ToolAsk),
    /// The call with this id was taken back by its client: its card is taken away, or, for a question that was held before, only the call is
    /// let go and the question stays held.
    ToolAskGone(u64),
    /// The call with this id has waited for the door's hold (build90 q1): it is ended with the answer if the person gave it first, and with
    /// `Said::Pending` if not, and the question stays on the screen, held for the call that the agent was asked to make again.
    ToolAskHold(u64),
    /// A snapshot of the project that a turn waits for (`keep.rs`) is made on its thread: the engine looks at it, and goes on with what waited.
    /// It is a wake and no more; a snapshot that is not made in time is let go of by the clock, at the next tick or event.
    Kept,
    /// The command of a terminal that the agent asked for (`client_terminal.rs`) is over, and what it printed last is in: the calls of `wait_for_exit`
    /// that were held for it are answered. It is a wake and no more: the next tick answers them too, where nobody listens for it.
    TerminalExited,
    /// A look at the processes under the agent (`running::scan`, made from a thread of the program's own): what the system says is there, and the
    /// system's clock in whole seconds since 1970 at the moment, so that when each began can be told from the engine's own time. What the agent's
    /// commands left behind is told to the window from it (`tray.rs`).
    Procs { unix: u64, seen: Vec<crate::running::Seen> },
    /// The signal of a Stop (`Out::Stop`) could not be sent: the number, and why in a person's words.
    StopFailed { pid: i32, why: String },
    /// The program of the pane ended what a Stop left under the agent (`Out::EndCommands`, `command_end.rs`): how many shells and what they started it
    /// asked to end, none where there was nothing new or it could not look. The Thread says what became of the command under the Stop.
    CommandsEnded { found: usize },
    /// A call of Cursio's tool that asks the person for a secret (`request_secret`, at the Thread's door) came with the names that it needs (b2752): a card for each, and an answer that is
    /// the call's and never a line to the agent. What the person types is written to the project's dotenv file by the engine and is in no event, row or answer. `ToolAskGone` and
    /// `ToolAskHold` name its id as they name that of a question.
    ToolSecret(secret_ask::ToolSecret),
}

/// What the engine would have done.
#[derive(Debug)]
pub enum Out {
    /// Write this on the screen.
    Screen(String),
    /// Send this line to the agent.
    Agent(String),
    /// Tell the pane how this is.
    Told(Told),
    /// Tell a window that shows the conversation in its own way (see `chat`).
    Chat(chat::Event),
    /// End, with this code.
    Exit(i32),
    /// Run the agent's own program at this terminal, for the person to sign in with, and tell how it ended (`Ev::LoginDone`):
    /// the program it is run with, and these arguments after them, and these variables set. Nothing is written to the
    /// terminal, and no key is read from it, while it goes on. Where `program` is some, that one word is the program and the line the
    /// agent is run with is not part of it (a way that names a line of its own: `auth::Login::Terminal`).
    Login { args: Vec<String>, env: Vec<(String, String)>, program: Option<String> },
    /// Run the agent's program again, with an environment that is read anew (the account in use is the one that is put in it), let go of
    /// the one that runs, and tell how it went (`Ev::Restarted`). What is said to the agent after this goes to the new one.
    Restart,
    /// Let the agent's program go (the Thread is asleep: `asleep.rs`): it is asked to end and made to, and what it says after is not heard.
    /// The engine says nothing to it until `Out::Wake`.
    Sleep,
    /// Run the agent's program again, for the Thread that was asleep, which is to go back to this session (the Codex adapter is run through
    /// its bridge for a session that is gone back to, and the bridge wants the session's id): what the engine says to the agent after this,
    /// in the same list, is said to the new one.
    Wake { session: String },
    /// Signal the program that the agent left running: this one and no other, if it is still the one that was listed (`running::end`). The engine
    /// does not touch the system; the program of the pane does, and says if it could not (`Ev::StopFailed`).
    Stop(crate::running::Do),
    /// A turn begins, for an agent whose card ends the commands of a stopped turn (`stop_ends_commands`): the program of the pane records what runs under
    /// the agent now (`tree::snapshot`), so that a Stop of this turn can tell what the turn added. It replaces the record of the turn before.
    TurnBegins,
    /// The wait after a Stop is over (`command_end.rs`): the program of the pane ends the commands that are new under the agent since the record of the turn
    /// that was stopped, and what they started (`tree::end_new_since`): a shell, or a program on a terminal that is not its parent's (as Codex runs a single
    /// program, with no shell above it), but not a helper of the agent's own, which keeps its parent's terminal. It is told once for each Stop.
    EndCommands,
    /// The end of a call of Cursio's own tool at the Thread's address (a question that the person answered, or that a Stop gave up): the program gives it
    /// to the call when it comes to this item, after the lines that stand before it were written to the agent. A Stop tells the agent to stop first and its
    /// call ends after that, as the protocol has it for the agent's own requests (`cancel_turn`): an agent that reads the end of its call before the cancel
    /// may end its turn as one that went well, and the Stop was told as `fine`.
    Answer { reply: std::sync::mpsc::Sender<Result<crate::mcp::ask::Said, String>>, said: Result<crate::mcp::ask::Said, String> },
}

/// What a window is told of the conversation, and what is kept of it, to tell
/// it again to a window that comes later.
#[derive(Default)]
pub(super) struct Telling {
    on: bool,
    hello: Option<chat::Event>,
    /// What can be changed in the session, as it is now (no part of the conversation).
    settings: Option<chat::Event>,
    /// The commands of its own that the agent has, as they are now (no part of the conversation either).
    commands: Option<chat::Event>,
    /// How many models the agent listed and how many of them the window is told, while the list is cut to what a window takes (`ask_fit::models_cut`; no part of the conversation).
    models_cut: Option<chat::Event>,
    /// How much of its context the session uses, and what it cost, as it is now (nor is this): the last good reading of what the agent said (`readout`), which is what a window that comes
    /// later is told.
    usage: Option<chat::Event>,
    /// What lets `usage` hold a reading still against the reports that are none, by the same rule as a window's log (`chat::readout`).
    readout: chat::Readout,
    /// The models that served the answers and the edits that omp refused, as it said last (`Event::Stats`; nor is this part of the conversation, and the
    /// session that is gone to has none of the one that was left).
    stats: Option<chat::Event>,
    /// omp's todo list in its phases, as it is now (nor is this).
    todos: Option<chat::Event>,
    /// Whether the agent says it can fork a session (nor is this part of the conversation: a window that comes later is told it too).
    forkable: Option<chat::Event>,
    /// Whether the agent supports in-place session DAG rewinding (`omp --mode rpc` `branch` command).
    rewindable: Option<chat::Event>,
    /// The goal the agent works towards across turns (`omp --mode rpc`: `Event::Goal`).
    goal: Option<chat::Event>,
    /// Whether the agent takes pictures in a prompt (nor is this part of the conversation).
    takes: Option<chat::Event>,
    /// The session title reported by the agent (`Event::Titled`).
    titled: Option<chat::Event>,
    /// Total items expected during a session replay, when the agent reported it.
    pub(super) loading: Option<chat::Event>,
    /// The subagents that omp runs, as the agent's updates told of them: what a window is told is all of them, each time.
    pub(super) roster: plan::Roster,
    pub(super) kept: VecDeque<chat::Event>,
    /// The numbers of the questions that were told and are not answered yet. What is kept is cut from its oldest end when it is more than the budget, and a question that stands is not
    /// old: it is what the agent waits for, and a window that comes later has to be asked it (`keep_one`).
    standing: Vec<u64>,
    /// About how much is kept, in bytes.
    pub(super) size: usize,
    /// What it is doing now, if it is at work.
    working: Option<chat::Event>,
    /// That the turn that is at work is sent again by itself, as it is now (`Event::Retrying`): told again to a window that comes late, until
    /// the agent does something or the turn ends.
    pub(super) retrying: Option<chat::Event>,
    /// When a beat was last told.
    beat: Duration,
    /// Whether the agent takes the window's steering and cancelling of a subagent (`omp --mode rpc`).
    steerable: Option<chat::Event>,
    /// What the Thread has off, as it is now, one `Event::Quiet` for each key (no part of the conversation either: a window that comes
    /// later is told them again, and the footer says them once).
    pub(super) quiet: Vec<(chat::QuietKey, chat::Event)>,
    /// What the agent says of its models, in the groups that were told (`Event::ModelFacts`): told again as they are.
    pub(super) models: Vec<chat::Event>,
    /// Whether the agent is let go of, and whether it can come back (`asleep.rs`): states of the Thread, told again to a window that comes later.
    asleep: Option<chat::Event>,
    wakeable: Option<chat::Event>,
    /// Whether the Thread is idle until the next run of what its agent set going (`Event::NextRun`, `wakeups.rs`): told again to a window that comes later.
    next_run: Option<chat::Event>,
    /// Whether the agent takes a message into the turn that is at work (`Event::TakesInTurn`): told again to a window that comes later.
    takes_in_turn: Option<chat::Event>,
    /// What this run of the agent said of itself, as one piece (`Event::Declared`, `said.rs`): told again to a window that comes later. A connection that is begun again takes it back
    /// and says its own.
    declared: Option<chat::Event>,
    audio: Option<audio::Upload>,
    /// Whether the agent keeps its helpers' words in a file that this program reads (`Event::ReadsHelpers`, `helper_record.rs`): told again to a window that comes later.
    reads_helpers: Option<chat::Event>,
    /// What the agent left running, as it was last told (`tray.rs`): a state of the Thread, told again to a window that comes later.
    running: Option<chat::Event>,
    /// What the agent keeps running for itself, as it was last told (`tray.rs`, `Event::OwnRunning`): told again to a window that comes later, after the
    /// programs that a command left.
    own_running: Option<chat::Event>,
    /// What the agent says that the person writes next (`Event::Suggestion`), and the values it recommends for its settings (`Event::Recommended`): states of the
    /// Thread and no part of the conversation, told again to a window that comes later.
    suggestion: Option<chat::Event>,
    recommended: Option<chat::Event>,
    /// The levels of effort that each of the agent's models says it has (`Event::Efforts`): a state of the Thread, told again to a window that comes later.
    efforts: Option<chat::Event>,
    /// What the last turn used of the prompt cache, as the agent said it at the end of that turn (`Event::Cache`; no part of the conversation): told again to a window that asks for the
    /// Thread, so that the window that was there when it was said does not lose it to the asking of another, which begins the telling with `Reset` for every window, and a window that
    /// comes later shows what the first one does. A session that takes the place of this one has none (`open_session`), nor has a program that is begun again.
    cache: Option<chat::Event>,
    /// The words of how the agent starts, as they were told last while it does (`Event::Preparing`, `Fetching`, `Printing`): told again, after the `Hello`, to a window that asks while the
    /// start goes on, for the same reason. What takes them away in a window takes them away here: a `Hello` (all three) and the agent's answer to `initialize` (`Takes`, the first two).
    preparing: Option<chat::Event>,
    fetching: Option<chat::Event>,
    printing: Option<chat::Event>,
    /// That the Thread is being woken from its sleep and the agent has not said that it is up (`Event::Asleep { on: false }` until the next `Hello { ready: true }`): a window's log keeps the quiet notes of
    /// a Thread that is woken, for they are of the conversation and no words of a start (`ChatLog::apply`), and what is kept here is kept the same way.
    waking: bool,
}

/// How often a window is told that the program is there, which is how a window that comes later knows that it
/// may ask it for all that was said.
const BEAT: Duration = Duration::from_secs(1);

/// How often the same is told, and the program is ticked, while the Thread sleeps: its agent was let go of to save what it holds, and the program that is left counts nothing and waits for
/// nobody, so it need not wake each second to say that it is there. What comes with the beat comes up to this much later for a Thread that sleeps: the first word that a window which comes
/// later hears (and so the rows that it asks for), and the notice of a bridge that died under it.
const BEAT_ASLEEP: Duration = Duration::from_secs(5);

/// The most that is kept to be told again: a long conversation replay can have
/// tens of thousands of events before the window subscribes.
pub(super) const MOST_KEPT: usize = 5 << 20;
pub(super) const MOST_KEPT_EVENTS: usize = 16000;
/// A message that is kept in one piece is at most so long, so that what is told
/// again is never an event too long for a window to take.
pub(super) const MOST_PIECE: usize = 16 * 1024;
/// How long a piece of words is at most once it is the string of a JSON event: a window takes an event of at most `osc::REPORT_LIMIT`
/// bytes and drops a longer one, and the rest of the event is a few dozen.
const MOST_JSON: usize = crate::osc::REPORT_LIMIT * 3 / 4;
/// How many characters of a line of the agent's talk (what is not a message, and its error output) are kept.
const MOST_LOG_LINE: usize = 2000;
/// How many of the first lines it printed are kept apart from the last ones (see `Engine::first_printed`).
const FIRST_PRINTED: usize = 3;
/// How many of the events that were kept last are looked through for the telling of the last lines of a command that is told again (`Telling::keep_one`).
const MOST_LOOKED_BACK: usize = 256;

impl Telling {
    pub(super) fn weight(event: &chat::Event) -> usize {
        64 + match event {
            chat::Event::Said { text, .. }
            | chat::Event::Thought { text }
            | chat::Event::User { text, .. }
            | chat::Event::SteerGivenBack { text, .. }
            | chat::Event::Mandate { text } => text.len(),
            chat::Event::ToolEnded { details, .. } => details.len() * 80,
            chat::Event::Ask { details, shape, .. } => details.len() * 80 + shape.plan.as_ref().map_or(0, String::len),
            chat::Event::Plan { steps } => steps.len() * 80,
            chat::Event::Output { lines, .. } => lines.len() * 80,
            chat::Event::Assigned { text, .. } => text.len(),
            chat::Event::Made { path, .. } => path.len(),
            chat::Event::QueueReplaced { with, .. } => with.iter().map(|words| words.text.len()).sum(),
            chat::Event::Ink { lines, .. } => lines.iter().map(|line| line.text.len() + line.runs.len() * 24).sum(),
            chat::Event::Report { name, said, .. } => name.len() + said.len(),
            _ => 0,
        }
    }

    /// What a window is told of an event, and what is kept of it to be told again to one that comes late, when it is more than a piece:
    /// words that come in one piece that is longer are told as several (the end of them is what a window that comes late wants most;
    /// the first is as they were said, the others go on from it), and a message of the user that long is cut. None for an event that
    /// is told as it is.
    fn in_pieces(event: &chat::Event) -> Option<Vec<chat::Event>> {
        match event {
            chat::Event::Said { text, fresh } if too_long(text) => {
                Some(pieces(text).enumerate().map(|(n, piece)| chat::Event::Said { text: piece.to_string(), fresh: *fresh && n == 0 }).collect())
            }
            chat::Event::Thought { text } if too_long(text) => Some(pieces(text).map(|piece| chat::Event::Thought { text: piece.to_string() }).collect()),
            chat::Event::User { text, queued, files } if too_long(text) => {
                Some(vec![chat::Event::User { text: format!("{}\u{2026}", &text[..piece_at(text)]), queued: *queued, files: files.clone() }])
            }
            // A message that a steer gave back is cut as it was when it was told as sent, so that it names the same row.
            chat::Event::SteerGivenBack { text, files } if too_long(text) => {
                Some(vec![chat::Event::SteerGivenBack { text: format!("{}\u{2026}", &text[..piece_at(text)]), files: files.clone() }])
            }
            // What a Stop gives back of the messages that waited is one event for all of them, and a few long messages are more than a window takes
            // together: it drops such an event whole and the words are lost, so they come in as many events as they need, in their order.
            chat::Event::QueueDropped { texts, files, part: None } if dropped_weight(texts, files) > MOST_JSON => Some(dropped_in_pieces(texts, files)),
            _ => None,
        }
    }

    /// Keeps an event to be told again. What is said in pieces is kept as one, up to a size; what comes in one piece that is longer
    /// is kept as several, and a message of the user that long is cut: what is told live is the same (see `in_pieces`).
    fn keep(&mut self, event: &chat::Event) {
        match Self::in_pieces(event) {
            Some(pieces) => pieces.iter().for_each(|piece| self.keep_one(piece)),
            None => self.keep_one(event),
        }
    }

    /// The notes of a start that a window's log takes away when the agent comes up (`ChatLog::apply`, `Hello`) are no longer kept: a window that is told the Thread later would show them under
    /// the `Hello` that was told before them, and the window that was there shows none.
    fn forget_start_notes(&mut self) {
        let mut freed = 0;
        self.kept.retain(|kept| {
            let start_note = matches!(kept, chat::Event::Note { text, bad: false } if chat::plain_note_makes_a_row(text));
            if start_note {
                freed += Self::weight(kept);
            }
            !start_note
        });
        self.size = self.size.saturating_sub(freed);
    }

    fn keep_one(&mut self, event: &chat::Event) {
        match event {
            chat::Event::Ask { id, .. } if !self.standing.contains(id) => self.standing.push(*id),
            chat::Event::Answered { id, .. } => self.standing.retain(|standing| standing != id),
            _ => {}
        }
        // An ask told again (it has more or fewer behind it) is the same ask: what a window that comes late is told is the latest of it.
        if let chat::Event::Ask { id, .. } = event
            && let Some(kept) = self.kept.iter_mut().rev().find(|kept| matches!(kept, chat::Event::Ask { id: was, .. } if was == id))
        {
            *kept = event.clone();
            return;
        }
        // What a command at work has printed is told again with each change of its last lines, and the window sets the lines of the call to what it was told last: one telling is kept
        // for the call, so that a build that prints for an hour does not push the conversation out of what a window that comes late is told.
        if let chat::Event::Output { id, .. } = event {
            let back = self.kept.iter().rev().take(MOST_LOOKED_BACK).position(|kept| {
                matches!(kept, chat::Event::Output { id: of, .. } | chat::Event::ToolBegan { id: of, .. } | chat::Event::ToolEnded { id: of, .. } if of == id)
            });
            if let Some(at) = back.map(|back| self.kept.len() - 1 - back).filter(|at| matches!(self.kept[*at], chat::Event::Output { .. })) {
                let old = std::mem::replace(&mut self.kept[at], event.clone());
                self.size = (self.size + Self::weight(event)).saturating_sub(Self::weight(&old));
                return;
            }
        }
        match (self.kept.back_mut(), event) {
            (Some(chat::Event::Said { text: kept, .. }), chat::Event::Said { text, fresh: false }) if merges(kept, text) => {
                kept.push_str(text);
                self.size += text.len();
            }
            (Some(chat::Event::Thought { text: kept }), chat::Event::Thought { text }) if merges(kept, text) => {
                kept.push_str(text);
                self.size += text.len();
            }
            _ => {
                self.size += Self::weight(event);
                self.kept.push_back(event.clone());
            }
        }
        // The oldest go first, and the newest never does: one update that was heavier than all that is kept would take every other
        // with it, and itself, and leave a window that comes late with a conversation that has nothing in it (an agent that tells
        // an old session of 4,000 turns, all at once, does as much).
        // A question that stands is kept past that: it goes when it is answered, with the rest that is as old.
        while (self.size > MOST_KEPT || self.kept.len() > MOST_KEPT_EVENTS) && self.kept.len() > 1 {
            let oldest = self.kept.iter().position(|kept| !matches!(kept, chat::Event::Ask { id, .. } if self.standing.contains(id)));
            let Some(old) = oldest.filter(|at| at + 1 < self.kept.len()).and_then(|at| self.kept.remove(at)) else {
                break;
            };
            self.size = self.size.saturating_sub(Self::weight(&old));
        }
    }
}

/// The longest length, up to `most` bytes, at which a text can be cut: where a character ends.
fn cut_at(text: &str, most: usize) -> usize {
    let mut at = most.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// A text in pieces of at most `MOST_PIECE` bytes (and `MOST_JSON` as JSON), each of which ends where a character does.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let (piece, tail) = rest.split_at(piece_at(rest));
        rest = tail;
        Some(piece)
    })
}

/// How many bytes a text is as the string of a JSON event: a quote, a backslash and the common escapes take two, any other control
/// character six, the rest as they are.
fn json_len(text: &str) -> usize {
    text.chars()
        .map(|ch| match ch {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            ch if u32::from(ch) < 0x20 => 6,
            ch => ch.len_utf8(),
        })
        .sum()
}

/// Whether a text is more than one piece: longer than `MOST_PIECE`, or more than `MOST_JSON` as JSON (words that are mostly control
/// characters are six times as long there).
fn too_long(text: &str) -> bool {
    text.len() > MOST_PIECE || json_len(text) > MOST_JSON
}

/// Where the first piece of a text ends: at most `MOST_PIECE` bytes in, at most `MOST_JSON` bytes as JSON, and where a character ends.
fn piece_at(text: &str) -> usize {
    let mut at = cut_at(text, MOST_PIECE);
    while json_len(&text[..at]) > MOST_JSON {
        at = cut_at(text, at / 2);
    }
    at
}

/// How much room the messages that a Stop gives back take in the event that says them, as JSON: their words and the paths of their files, and what stands
/// between them.
fn dropped_weight(texts: &[String], files: &[Vec<String>]) -> usize {
    texts.iter().map(|text| json_len(text) + 4).sum::<usize>() + files.iter().flatten().map(|path| json_len(path) + 4).sum::<usize>()
}

/// What a Stop gives back of the messages that waited, in events of at most `MOST_JSON` bytes: the messages go in their order, each event takes as many as it
/// holds, and a message that is more than an event by itself goes in several texts, its files with the first. The window puts what it is told in the field
/// one event after another, so nothing that waited is lost on the way.
fn dropped_in_pieces(texts: &[String], files: &[Vec<String>]) -> Vec<chat::Event> {
    let mut events = Vec::new();
    let (mut here_texts, mut here_files): (Vec<String>, Vec<Vec<String>>) = (Vec::new(), Vec::new());
    for (n, text) in texts.iter().enumerate() {
        let with = files.get(n).cloned().unwrap_or_default();
        if json_len(text) > MOST_JSON {
            if !here_texts.is_empty() {
                events.push(dropped_event(std::mem::take(&mut here_texts), std::mem::take(&mut here_files)));
            }
            // One message, not paragraphs. An older window can still read texts and files as before.
            let mut offset = 0;
            for piece in pieces(text) {
                let files = if offset == 0 && !with.is_empty() { vec![with.clone()] } else { Vec::new() };
                events.push(chat::Event::QueueDropped { texts: vec![piece.to_string()], files, part: Some((offset, text.len())) });
                offset += piece.len();
            }
            continue;
        }
        let words = text.clone();
        let weight = dropped_weight(std::slice::from_ref(&words), std::slice::from_ref(&with));
        if !here_texts.is_empty() && dropped_weight(&here_texts, &here_files) + weight > MOST_JSON {
            events.push(dropped_event(std::mem::take(&mut here_texts), std::mem::take(&mut here_files)));
        }
        here_texts.push(words);
        here_files.push(with);
    }
    if !here_texts.is_empty() {
        events.push(dropped_event(here_texts, here_files));
    }
    events
}

/// One event of what a Stop gives back: with no list of files when none of the messages had one, as it was told before there were any.
fn dropped_event(texts: Vec<String>, files: Vec<Vec<String>>) -> chat::Event {
    let files = if files.iter().all(Vec::is_empty) { Vec::new() } else { files };
    chat::Event::QueueDropped { texts, files, part: None }
}

/// Whether words that go on from the last that is kept are put on the end of it: while the two are one piece still.
fn merges(kept: &str, more: &str) -> bool {
    kept.len() < MOST_PIECE && json_len(kept) + json_len(more) <= MOST_JSON
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// `initialize` was sent, and is waited for.
    Init(u64),
    Auth(u64),
    Session(u64),
    Idle,
    /// A prompt, with this id, is being worked on.
    Turn(u64),
    /// The agent's own sign-in is run at the terminal, and its end is waited for.
    Login,
    /// The agent was let go of while the Thread was quiet: there is no program behind it, its session's id is kept, and a message or a
    /// press on the chip begins it again (`asleep.rs`).
    Asleep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    Nothing,
    Prompt,
    Words,
    Tool,
    Plan,
    Footer,
}

/// Where the writing is, so that what follows can start on a line of its own.
struct Page {
    fresh: bool,
    last: Block,
}

/// What the user says to the agent: words, and files that go along.
#[derive(Clone, Debug, Default, PartialEq)]
struct Saying {
    audio: Option<String>,
    text: String,
    files: Vec<String>,
    wake: bool,
    /// The person's own instructions, as the note that goes before the words at the FIRST turn of an agent that was not told them in its system prompt
    /// (`Engine::with_instructions_note`, b2751), or what a turn that the person took back says (`Engine::with_undone_note`) for the next turn that can
    /// carry it. Empty for every other turn. It is no part of what the person said: no window is shown it.
    note: String,
    /// The name that the queue gave the message when it came in (`joined.rs`): 0 for what no window can pick, such as a wake or the words that the agent's own queue gave.
    id: u64,
    /// The messages that this one was made of where it is a combination, in their order; empty for any other.
    parts: Vec<joined::Part>,
    /// The agent keeps a copy of the words in a queue of its own (omp's follow-up): it is not this queue's alone, and cannot be combined with others.
    owned: bool,
    /// omp has named these words in a list of what it holds (`queue_update`), so the copy is there, and a list that comes later without them says it was taken up. Before that no list says anything of
    /// the message: one can be older than the hand-over, and a message that omp cannot queue (a command of its own) is named by none.
    listed: bool,
    /// Written after a different profile was selected, before its session opened.
    for_replacement: bool,
}

impl Saying {
    fn queued_line(&self) -> crate::scrollsave::QueuedLine {
        crate::scrollsave::QueuedLine {
            text: self.text.clone(),
            files: self.files.clone(),
            parts: self.parts.iter().map(|part| crate::scrollsave::QueuedLine { text: part.text.clone(), files: part.files.clone(), parts: Vec::new() }).collect(),
        }
    }

    fn words(text: String) -> Saying {
        Saying { text, ..Saying::default() }
    }

    fn wake(text: String) -> Saying {
        Saying { text, wake: true, ..Saying::default() }
    }
}

pub(super) struct Pending {
    id: Value,
    ask: Ask,
    choice: Choice,
    what: What,
    /// What a window knows the question by.
    chat_id: u64,
    /// What a window is told of the offers when it is not what the list says (the list has a row for words of the
    /// user's own, which a window has its own way to take), and how the answer may be given.
    window: Option<(Vec<String>, chat::Shape)>,
}

impl Pending {
    /// What the agent is answered when the user gives the question up.
    fn given_up(&self) -> Value {
        match &self.what {
            // A form that a card read from a request of its own is let go of in that card's words.
            What::Form { form, .. } => form.let_go(),
            What::Link { .. } => elicit::cancelled(),
            _ => cancelled(),
        }
    }

    /// The question of a set, or the field of a form, that this ask is at now: what an input that says its place (`Input::Placed`) is read against.
    /// None for an ask that has no places.
    fn place(&self) -> Option<usize> {
        match self.what {
            What::Questions { at, .. } | What::Form { at, .. } => Some(at),
            _ => None,
        }
    }
}

/// What an answer of the user is for.
enum What {
    /// A permission: the answer is one of the agent's offers.
    Permission,
    /// Questions of Cursor's (`cursor/ask_question`), put one after the
    /// other: the one that is asked, and what was given to each (nothing yet, or what the person gave when they were at it): kept
    /// until the last is given, so that they can go back to one and change it (`Input::Step`).
    Questions { queries: Vec<Query>, at: usize, kept: Vec<Option<Kept>> },
    /// A plan of Cursor's (`cursor/create_plan`) to be accepted or not.
    Plan,
    /// A form that the agent asks to have filled in (`elicitation/create`), a field after the other: the field that
    /// is asked, and what was filled in of those before.
    Form { form: elicit::Form, at: usize, content: serde_json::Map<String, Value>, stage: Stage },
    /// The way to sign in to an agent that wants it, of those it offers; and what is said if none is chosen.
    SignIn { methods: Vec<AuthMethod>, words: String },
    /// A link that the agent asks to have opened (`elicitation/create` of `mode: "url"`): opened if the user says yes, and never
    /// otherwise.
    Link { url: String },
}

/// How far the user is in filling in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The list, or the line of text, that the field is.
    Field,
    /// Words of their own, where none of the list is what they mean.
    Own,
}

/// What the user gave to the field that is asked.
#[derive(Debug)]
enum Given {
    /// A row of the list.
    Row(usize),
    /// Words that were written.
    Words(String),
    /// Some of the rows, and perhaps words of their own with them (what a window says).
    Several { rows: Vec<usize>, words: Option<String> },
    /// Nothing: it was let go of.
    Nothing,
}

impl From<Picked> for Given {
    fn from(picked: Picked) -> Given {
        match picked {
            Picked::Option(row) => Given::Row(row),
            Picked::Text(words) => Given::Words(words),
            Picked::Dismissed => Given::Nothing,
        }
    }
}

pub(super) use crate::vendors::cursor::{Kept, Query};
#[cfg(test)]
pub(super) use crate::vendors::cursor::queries_of;

/// The most values that one setting offers a window. The window looks at each of them in every frame (the bar at rest asks which of them name a window of
/// context) and again for each key typed in the model menu, which draws a row for each of them (2,000 rows were 273 MiB in the window test), and a list of a
/// hundred thousand models did not open the menu in thirteen minutes in that test program (not optimised: a copy of the look at the list took 110 ms for
/// 2,040 values there and 68 microseconds optimised, so how long it takes in the shipped build is not measured). No person reads so many: what is wanted is
/// found by the search among these. The
/// value that the session holds is always one of them.
pub(super) const MOST_CHOICES: usize = 2_000;
/// The most settings that a session offers a window, for the same reason.
const MOST_SETTINGS: usize = 100;
/// The longest name or note that a setting or one of its values has as the window shows it (`graphemes::head`). The value itself, which goes back to the
/// agent as it is, is never cut.
const MOST_CHOICE_NAME: usize = 200;
const MOST_CHOICE_NOTE: usize = 2_000;

/// A value that a setting may have, as the agent says it: by which of its fields.
fn choose_of(value: &Value, id: &str, name: &str) -> Option<chat::Choose> {
    let own = text(value, id)?;
    Some(chat::Choose {
        value: own.to_string(),
        name: crate::graphemes::head(text(value, name).unwrap_or(own), MOST_CHOICE_NAME).to_string(),
        note: crate::graphemes::head(text(value, "description").unwrap_or_default(), MOST_CHOICE_NOTE).to_string(),
        group: String::new(),
    })
}

/// The values of a setting, no more than `MOST_CHOICES` of them: the first that the agent listed, and the one that the session holds where it was listed
/// later (it takes the place of the last).
pub(super) fn few_choices(choices: Vec<chat::Choose>, current: &str) -> Vec<chat::Choose> {
    fewer_choices(choices, current, MOST_CHOICES)
}

/// `few_choices` for `most` values (one at least): what a window takes of a list that it is told whole in one event (`ask_fit::fit_list`).
pub(super) fn fewer_choices(mut choices: Vec<chat::Choose>, current: &str, most: usize) -> Vec<chat::Choose> {
    // A value that the agent lists twice (one model from two sources, one mode in two groups) is one row: picking either does the same, and a menu that said it twice looked like a fault.
    let mut listed = std::collections::HashSet::new();
    choices.retain(|choice| listed.insert(choice.value.clone()));
    let most = most.max(1);
    if choices.len() <= most {
        return choices;
    }
    let held = choices.iter().skip(most).position(|choice| choice.value == current).map(|at| at + most);
    let held = held.map(|at| choices.swap_remove(at));
    choices.truncate(most - usize::from(held.is_some()));
    choices.extend(held);
    choices
}

/// The options of the configuration of a session that are a choice among values (a select), with the values in
/// groups made one list.
pub(super) fn settings_of(options: Option<&Value>) -> Vec<chat::Setting> {
    let Some(options) = options.and_then(Value::as_array) else {
        return Vec::new();
    };
    options
        .iter()
        .filter_map(|option| {
            let id = text(option, "id")?;
            if text(option, "type") == Some("boolean") {
                let current = match option.get("currentValue") {
                    Some(Value::Bool(true)) => "true".to_string(),
                    Some(Value::Bool(false)) => "false".to_string(),
                    Some(Value::String(s)) if s == "true" || s == "on" => "true".to_string(),
                    _ => "false".to_string(),
                };
                // What the option is for is the option's, said once: an On and an Off that each carried the same words made a menu that
                // said it twice.
                let choices = vec![
                    chat::Choose { value: "true".to_string(), name: "On".to_string(), note: String::new(), group: String::new() },
                    chat::Choose { value: "false".to_string(), name: "Off".to_string(), note: String::new(), group: String::new() },
                ];
                return Some(chat::Setting {
                    id: id.to_string(),
                    name: crate::graphemes::head(text(option, "name").unwrap_or(id), MOST_CHOICE_NAME).to_string(),
                    category: text(option, "category").unwrap_or("boolean").to_string(),
                    current,
                    choices,
                    note: crate::graphemes::head(text(option, "description").unwrap_or_default(), MOST_CHOICE_NOTE).to_string(),
                });
            }
            if text(option, "type").is_some_and(|kind| kind != "select") {
                return None;
            }
            let mut choices = Vec::new();
            let mut take = |list: &Vec<Value>| {
                for value in list {
                    if let Some(inner) = value.get("options").and_then(Value::as_array) {
                        let group = crate::graphemes::head(text(value, "name").or_else(|| text(value, "group")).unwrap_or_default(), MOST_CHOICE_NAME);
                        choices.extend(inner.iter().filter_map(|value| {
                            let mut choice = choose_of(value, "value", "name")?;
                            choice.group = group.to_string();
                            Some(choice)
                        }));
                    } else if let Some(choice) = choose_of(value, "value", "name") {
                        choices.push(choice);
                    }
                }
            };
            take(option.get("options")?.as_array()?);
            let current = text(option, "currentValue").unwrap_or_default();
            let choices = few_choices(choices, current);
            (!choices.is_empty()).then(|| chat::Setting {
                id: id.to_string(),
                name: crate::graphemes::head(text(option, "name").unwrap_or(id), MOST_CHOICE_NAME).to_string(),
                category: text(option, "category").unwrap_or_default().to_string(),
                current: current.to_string(),
                choices,
                note: crate::graphemes::head(text(option, "description").unwrap_or_default(), MOST_CHOICE_NOTE).to_string(),
            })
        })
        .take(MOST_SETTINGS)
        .collect()
}

/// `settings_of` for a Thread: besides the choices among values, the model that an agent says it is on and lists no other of (Devin's `model` has a `currentValue` and an empty list) is its one
/// model, so the chip says its name, as it does for an agent that has a single model. The read of the models for a pane (`models_read`) wants a list and takes `settings_of`.
pub(super) fn thread_settings_of(options: Option<&Value>) -> Vec<chat::Setting> {
    let mut settings = settings_of(options);
    for option in options.and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = text(option, "id") else { continue };
        let current = text(option, "currentValue").unwrap_or_default();
        let lists_none = option.get("options").and_then(Value::as_array).is_some_and(Vec::is_empty);
        let is_model = text(option, "category") == Some("model") && text(option, "type").is_none_or(|kind| kind == "select");
        if is_model && lists_none && !current.is_empty() && settings.len() < MOST_SETTINGS && !settings.iter().any(|setting| setting.id == id) {
            settings.push(chat::Setting {
                id: id.to_string(),
                name: crate::graphemes::head(text(option, "name").unwrap_or(id), MOST_CHOICE_NAME).to_string(),
                category: "model".to_string(),
                current: current.to_string(),
                choices: vec![chat::Choose { value: current.to_string(), name: current.to_string(), note: String::new(), group: String::new() }],
                note: crate::graphemes::head(text(option, "description").unwrap_or_default(), MOST_CHOICE_NOTE).to_string(),
            });
        }
    }
    settings
}

/// What stands in for a permission, for what is asked by other means: the
/// pane is told of it as of one.
fn standing_in(call: &str, title: &str) -> Ask {
    Ask {
        call: call.to_string(),
        title: title.to_string(),
        kind: "other".to_string(),
        details: Vec::new(),
        offers: Vec::new(),
        pictures: Vec::new(),
        path: None,
        plan: None,
    }
}

pub(super) struct Look {
    pub(super) color: bool,
}

impl Look {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_string() }
    }
    fn dim(&self, text: &str) -> String {
        self.paint("2", text)
    }
    fn bold(&self, text: &str) -> String {
        self.paint("1", text)
    }
    fn red(&self, text: &str) -> String {
        self.paint("31", text)
    }
    fn green(&self, text: &str) -> String {
        self.paint("32", text)
    }
    fn yellow(&self, text: &str) -> String {
        self.paint("33", text)
    }
    fn cyan(&self, text: &str) -> String {
        self.paint("36", text)
    }

    /// A line of what an agent wrote in Markdown, as a terminal can say it: a
    /// heading in bold, a bullet as a dot, `code` in colour, **bold** in bold.
    /// Where there is no colour it is left as it was written, which is also
    /// what reads best in a file.
    pub(super) fn markdown(&self, line: &str) -> String {
        if !self.color {
            return line.to_string();
        }
        let indent = line.len() - line.trim_start().len();
        let (space, body) = line.split_at(indent);
        if let Some(heading) = body.trim_start_matches('#').strip_prefix(' ').filter(|_| body.starts_with('#')) {
            return format!("{space}{}", self.bold(&self.inline(heading)));
        }
        for bullet in ["- ", "* ", "+ "] {
            if let Some(rest) = body.strip_prefix(bullet) {
                return format!("{space}\u{2022} {}", self.inline(rest));
            }
        }
        format!("{space}{}", self.inline(body))
    }

    /// `code` in colour and **bold** in bold, inside a line. A mark that is not
    /// closed is left as it is.
    fn inline(&self, text: &str) -> String {
        let mut shown = String::new();
        let mut rest = text;
        while !rest.is_empty() {
            let code = rest.find('`');
            let bold = rest.find("**");
            let (at, mark) = match (code, bold) {
                (Some(code), Some(bold)) if code < bold => (code, "`"),
                (Some(code), None) => (code, "`"),
                (_, Some(bold)) => (bold, "**"),
                (None, None) => break,
            };
            let after = &rest[at + mark.len()..];
            match after.find(mark) {
                // Nothing between the marks is no mark at all.
                Some(end) if end > 0 => {
                    shown.push_str(&rest[..at]);
                    let inside = &after[..end];
                    shown.push_str(&if mark == "`" { self.cyan(inside) } else { self.bold(inside) });
                    rest = &after[end + mark.len()..];
                }
                _ => {
                    shown.push_str(&rest[..at + mark.len()]);
                    rest = after;
                }
            }
        }
        shown.push_str(rest);
        shown
    }
}

const SPIN: [&str; 10] = [
    "\u{280b}", "\u{2819}", "\u{2839}", "\u{2838}", "\u{283c}", "\u{2834}", "\u{2826}", "\u{2827}", "\u{2807}",
    "\u{280f}",
];

/// How long an agent has to answer `initialize`.
const START_WITHIN: Duration = Duration::from_secs(30);
/// How long an agent that a launcher starts (`npx -y`, `bunx`, `pnpx`, `uvx`, `pipx`: `asked::fetches`) has to answer `initialize`. The
/// launcher asks the registry when it starts and downloads a new release before it runs it, and the agent speaks only after. Measured on one
/// machine at a load of about 20, with an `initialize` sent to the real adapter: the cached program run directly answered in 2.3 s, `npx -y`
/// in 5.2 s, and the first start after a release had replaced the cached one took 15.5 s on a fast link, so 30 s is about twice the worst of
/// those and a link at half that speed was past it. On 2026-10-24 the registry's requests timed out twice (`ETIMEDOUT`) inside the 30 s that
/// a Thread gave it, and it was ended with a question about the protocol. The window is as long as a session is given (`SESSION_WITHIN`) and
/// kept apart from it: that one is for an agent that has already answered. Settings' Check of such an agent is given the same one
/// (`catalogue::Launch::within`), so there is one number for it.
pub const FETCHING_START_WITHIN: Duration = Duration::from_secs(120);
/// How long an adapter that a card knows and that `npx` has to fetch (`adapters::adapter_for`: Claude Code's, Codex's, pi's) has to answer `initialize`: as long as an install of
/// Cursio's own is let to go on (`adapters::INSTALL_MOST`, a quarter of an hour, which brings a package of 130 MB at 150 KB/s). The Thread's card says what is fetched and has a Stop
/// (`chat_ui::start_card`), so a wait that is a live download is no failure and the person ends it when they want to; a program that exits ends the wait at once, as it always did. On
/// 2026-10-24 a Claude Thread that was still fetching was ended after 30 s with a question about the protocol.
pub const FETCHING_ADAPTER_START_WITHIN: Duration = Duration::from_secs(15 * 60);
/// How long the start of an agent whose card says that it is long (`VendorSpec::initialize_within_secs`) may go on past the number of that card while it shows a sign of life (`Engine::start_goes_on`): a quarter of
/// an hour, as long as the fetch of an adapter is let to go on, and no more. The launcher of Hermes Agent syncs the dependencies of a data root that has none, which took 10.5 minutes of wall time at a load of 5 to 9.
const LONG_START_MOST: Duration = Duration::from_secs(15 * 60);
/// How long ago the agent's last line may be, for a start that goes on past its number, to be a sign of life (`Engine::start_goes_on`).
const START_SIGN_OF_LIFE: Duration = Duration::from_secs(60);
/// How many characters of the agent's last line the words of a start that goes on, or was given up on, carry (`Engine::last_printed_line`).
const START_LINE_MOST: usize = 120;
/// How long the wait of a start goes on before the Thread's line of it is told the last line that the agent printed (`Engine::printing_tick`): the line of the start counts its seconds from the sixth, and a start that is
/// quicker than that has no use for it.
const PRINTING_FROM: Duration = Duration::from_secs(6);
/// How long an agent that is asked for a session (`session/new`, `session/load`, `session/resume`) may say nothing before it is
/// given up on: Ctrl-C leaves at any time, but a chat that waits for ever on one that never answers says nothing of why.
pub(super) const SESSION_WITHIN: Duration = Duration::from_secs(120);
/// How long a sign-in may show no sign of life before it is given up on. One that the agent does itself (`authenticate`) may be
/// gone through in a browser, and one at the terminal by a person who reads, goes to a browser and comes back with a code: they take
/// as long as a person takes, so this is long, and it is the silence that is counted, from the last sign of life: what the agent
/// says, a key that is pressed, and, at the terminal, what the person types there (`cli::typed_ago`). A person who walked away is
/// not waited for for ever, which is all it is for; Ctrl-C leaves at any time.
pub(super) const SIGN_IN_WITHIN: Duration = Duration::from_secs(15 * 60);
/// How long a change of a setting (`session/set_config_option`, `set_mode`, `set_model`) may go unanswered before it is taken back. The chip
/// shows the new value at once, so an agent that never answers would leave it showing a value that nobody agreed to, for the whole of a
/// session. An agent that answers does it in moments (one that looks a model up at its provider takes seconds): 30 s is far past that, and
/// the same wait that `initialize` is given (`START_WITHIN`).
pub(super) const CHANGE_WITHIN: Duration = Duration::from_secs(30);
/// How long after text was pasted a Return is not an answer.
const PASTE_THEN_RETURN: Duration = Duration::from_millis(1500);
/// How long a cancelled turn may take to end before it is said.
const CANCEL_TAKES: Duration = Duration::from_secs(10);
/// How long what a person said waits for an agent that compacts its context by itself, counted from the last time the agent said it does
/// (`self_compacting`). The model reads a whole context and writes its summary, which takes it a minute or two; an agent that never says the
/// compaction is over must not keep a person's message for ever, and "Send now" ends the wait at any time.
const SELF_COMPACTION_WITHIN: Duration = Duration::from_secs(300);
/// A session that another program still holds is asked for again after this long, and so many times: long enough for a
/// closing holder (`cli::end_group`, < 2 s) to let go on a form switch or restart, while a live holder reaches the
/// failed card in about ten seconds instead of eighty.
pub(super) const HELD_RETRY_AFTER: Duration = Duration::from_secs(2);
pub(super) const HELD_RETRIES: u32 = 5;
/// A new session that the agent could not start for want of its own services (its card says so: `start_failed_for_services`) is asked for again ONCE, in silence, after this long
/// (b888). A real Cursor Agent said it once at a machine load of about forty and started the same session a minute later, so the first failure was the
/// machine's and not the agent's; nothing of the session was made, so the same request cannot do a thing twice. Two seconds are what a closing program is
/// given to let go of a session (`HELD_RETRY_AFTER`), and enough for the services that a session asks for to settle, while a person who sees nothing of it
/// waits for no more than a slow start would take anyway.
pub(super) const SERVICES_RETRY_AFTER: Duration = Duration::from_secs(2);
/// How many times that is: the second failure is the start's own, said as it always was, so a start that cannot work is as quick to say so as before.
pub(super) const SERVICES_RETRIES: u32 = 1;

pub struct Engine {
    opts: Options,
    look: Look,
    phase: Phase,
    ids: u64,
    now: Duration,
    since: Duration,
    session: Option<String>,
    who: String,
    /// The ways to sign in that the agent offers, by id and name: what is said of the others when one that the agent signs
    /// itself in by fails.
    methods: Vec<(String, String)>,
    /// The same ways, with all that the agent says of each: what the person is offered, and what is run for a terminal one.
    ways: Vec<AuthMethod>,
    transcript: Transcript,
    /// What the turn has told of its plan, and the plan that is held back while it works (`plan_hold`).
    plan_hold: plan_hold::PlanHold,
    /// The card that asks to go on with a plan that the agent saved as a file, and the mode that the Thread was in before `plan` (`plan_file`).
    plan_file: plan_file::Held,
    line: Line,
    pub(super) asks: VecDeque<Pending>,
    page: Page,
    /// What was said while it was busy, to be said when it is not.
    queue: VecDeque<Saying>,
    /// The queue's own names and what it told a window of them last, and the combinations that were taken back to be changed (`joined.rs`).
    names: joined::Names,
    /// Which of those that wait were asked to go first ("Send now"), and whether the turn is being stopped for them.
    hurry: turns::Hurry,
    input_ended: bool,
    log: VecDeque<String>,
    told: Option<Told>,
    /// The first message of a Thread, as it was told from the start (`tell_first_prompt`): the turn that says that message begins with the same words and does
    /// not tell them again (`tell`).
    told_from_start: Option<String>,
    cancelling: Option<Duration>,
    /// The calls whose permission the person turned down (`settle`). The agent ends such a call `failed`, and the Thread tells it as stopped, not as
    /// broken (`window_draws`): the command never ran because the person said no.
    turned_down: Vec<String>,
    /// The Stop that is ending this turn met a shell command that was running, and the agent's card says its Stop leaves such a command running
    /// (`stop_leaves_commands`): the line that ends the turn says that the command may still be running. Set where the Stop is pressed, before
    /// the call is ended, and put back as each turn begins and ends.
    stop_left_command: bool,
    /// The Stop that is ending this turn answered a request that waited for the person (a permission, a question) with `cancelled`: an agent that then ends its turn as one that went well
    /// has been stopped all the same, and what it said after the cancelled request is no answer. Set where the Stop is pressed, and put back as each turn begins and ends.
    stop_cancelled_ask: bool,
    /// The wait after a Stop for the end of the commands that the turn started, for a card that ends them (`command_end.rs`).
    command_end: command_end::CommandEnd,
    cancel_said: bool,
    turn_began: Duration,
    thought_of: bool,
    /// What it is doing, for the line that shows it is at work.
    doing: Option<String>,
    spinner: bool,
    no_return_until: Option<Duration>,
    /// How long nothing has been counted, for the beat of a Thread that has waited for its person for a minute (`ticks::Rest`).
    rest: ticks::Rest,
    width: usize,
    /// Whether the agent's thoughts were being shown, in a line of their own.
    in_thought: bool,
    /// What a window that shows the conversation is told.
    pub(super) chat: Telling,
    ask_ids: u64,
    /// The files that the person attached to the answer of the question that waits (`Input::Attach`): the ask's number, and their paths.
    /// They are taken into what the question keeps once (`settle_questions_pick` when it is answered, `step_questions` when it is left for
    /// another of its set) and are put in the answer once; the number says whose they are, so that the files of a question that was let go
    /// of are never given to the next.
    answer_files: Option<(u64, Vec<String>)>,
    /// What can be changed in the session, as the agent said.
    settings: Vec<chat::Setting>,
    /// The commands of its own that the agent has.
    commands: Vec<chat::Command>,
    /// Which of them the agent has a method of its own for (the older way to say modes and models), by id.
    older: Vec<(String, &'static str)>,
    /// The build of the program that said them, as its `initialize` named it (`agentInfo`): another build, met when the program is begun again, has its own list (`forget_older_build`).
    built_as: Option<String>,
    /// The modes of the older list that the session's answer had, for the lines under the rows of a mode that is an option (`mode_notes`): the option comes again with every change, the older list does not.
    mode_lines: Vec<mode_notes::Line>,
    /// What was asked of the agent to change, by the id of the request: which setting, what it was before, what it is to be, and since
    /// when (an answer that does not come is taken back, see `CHANGE_WITHIN`). An entry goes when its answer comes, so there are never
    /// more of them than the changes the agent has not answered.
    pub(super) changes: HashMap<u64, Change>,
    /// The settings that a card's agent answered a change of with the old value, held at what the person chose for its own update (`change_hold.rs`).
    change_holds: Vec<change_hold::ChangeHold>,
    /// What the agent can do with a session of an earlier time, and with a picture, as it said.
    can_load: bool,
    can_resume: bool,
    /// The agent takes more folders for a session than the one it works in (`sessionCapabilities.additionalDirectories`): the git folders of
    /// a Worktree are told to it that way (`session.rs`, `extra_dirs`).
    can_extra_dirs: bool,
    /// The folders that the line that began this Thread gave besides the one it works in (`--add-dir`, `options::take_parsed_dirs`): told to an agent that takes more folders, with the git
    /// folders of a Worktree, in the requests that begin a session or go back to one (`session.rs`, `with_extra_dirs`).
    added_dirs: Vec<PathBuf>,
    /// The ids of the folders that a Project keeps, which the line that began this Thread asked for (`--project-folder`, `options::take_parsed_project_folders`): resolved against the file and the disk each time
    /// a session is begun or gone back to and never taken as places, so that a folder that is gone, replaced or let go of is not given (`engine/said.rs`, `project_dirs_now`).
    project_ids: Vec<String>,
    /// Where the folders of the Projects are kept: the file of this person on this computer, and another in a test.
    pub(super) folders_store: crate::project_folders::Store,
    /// What the request that began the session carried of them, until the agent has taken the session and it is told (`tell_folders`); and what was told last, which is looked at again before each turn.
    folders_asked: Option<crate::project_folders::reach::Told>,
    folders_told: Option<crate::project_folders::reach::Told>,
    /// For an agent that is given its folders on the line that starts its program (omp): what that start gave and held back, for the first run of this Thread's program only (`cli::command_with_project_flags`).
    folders_flagged: Option<crate::project_folders::reach::Told>,
    /// The agent takes a system prompt in the request that begins a session or goes back to one (`sessionCapabilities.systemPrompt`): the paragraph
    /// that tells it where it runs is given that way (`system_paragraph`).
    can_system_prompt: bool,
    /// Whether this Thread tells its agent where it runs (the config's `client_prompt`), asked at each request that begins a session or goes back to
    /// one. `cursio acp` sets it (`tells_where_by`); an engine that nobody set it for tells nothing.
    tells_where: fn() -> bool,
    /// Where the person's own instructions are read from (the config's `custom_instructions`, b2751), asked ONCE, at the first request that needs them, and
    /// kept in `custom`: Codex refuses a changed text for a thread that is at work and Claude Code keeps the first one, so an engine says one text for as
    /// long as it runs. `cursio acp` sets it (`custom_instructions_by`); an engine that nobody set it for has none.
    custom_by: fn() -> String,
    custom: std::sync::OnceLock<String>,
    /// The first turn of this engine has been looked at for the note of the person's instructions (`with_instructions_note`): it carried the note, or
    /// the session was gone back to or the field carried the text, so no turn after it does. A first turn that is a command of the agent leaves it unset.
    note_spent: bool,
    /// The session that had the turn which the person took back, and the note that tells the agent which files were put back, for the next message that can carry it (`undone.rs`). None where
    /// there is none; a note whose session is not the one that is at work now is dropped when it would be told.
    undone: Option<(String, String)>,
    /// `Restart agent` was pressed while a turn was at work: the turn is being stopped, and the agent is begun again when it is over (`restart.rs`, `next`).
    restart_after_stop: bool,
    /// The agent is being begun again at the person's word and not woken from a rest: what the Thread says of the start is a restart's (`restart.rs`).
    begun_again: bool,
    /// Where the tool servers are read anew when the agent is restarted, so that it is given the ones that are current and not the list the Thread began with. `cursio acp` sets it
    /// (`reads_servers_by`); an engine that nobody set it for goes back with the list it has.
    servers_by: Option<fn(crate::config::ChatTools) -> Vec<super::tools::McpServerSpec>>,
    /// A bot binds its identity to this engine. Its policy can change during any disconnection.
    assistant_servers: Option<Box<dyn Fn(crate::config::ChatTools) -> Vec<McpServerSpec> + Send + Sync>>,
    /// A message of the person was told while a session that was gone back to was being told again: that session has had a turn (`with_instructions_note`).
    replay_told_person: bool,
    /// The session was gone back to by a load that told no message of the person and did not fail to tell: it was made and never spoken to, so the note of the first turn is still owed to it (`with_instructions_note`).
    resumed_unprompted: bool,
    /// The window holds every row of the session that `--resume` goes back to (`--held`, `options::take_parsed_held`): a Thread that returns to an agent that was in it. What the agent tells of the
    /// session is not told again, the quietest way back that it has is the one that is asked for, and a session that it will not open is no end of the Thread: a new one is begun in its place, silently,
    /// and the window says so from the session that it is told it has (`session.rs`).
    rows_held: bool,
    /// Whether the paragraph also says what a reply may draw (the config's `draw_visuals`), asked at the same requests. `cursio acp` sets it (`tells_visuals_by`); an engine that nobody set it for says nothing of it.
    tells_visuals: fn() -> bool,
    /// Whether the requests that begin a session of Claude Code ask for summaries of its thoughts (the config's `thinking_summaries`, `thinking_summaries.rs`), asked at the same requests. `cursio acp`
    /// sets it (`asks_thinking_summaries_by`); an engine that nobody set it for asks for none.
    thinking_summaries: fn() -> bool,
    /// Whether a request of the agent to go into a mode that lets it do no more than it may now is answered for the person (the config's `agents_may_switch_mode`, `mode_switch.rs`), asked at each request. `cursio acp`
    /// sets it (`switches_modes_by`); an engine that nobody set it for answers none.
    mode_switch: fn() -> bool,
    can_image: bool,
    /// The agent takes the text of a file in the message itself (`promptCapabilities.embeddedContext`), as an embedded resource.
    can_embed: bool,
    /// What a session that was gone back to said is being told again: it is not the agent at work.
    replaying: bool,
    /// How many things of it were told again (see `chat::Event::Resumed`).
    replayed: u64,
    /// The words of the bridge when the agent could not tell the session that it went back to (`omp_replay_failed`): the preview stands and the
    /// Thread says why, once the agent is up (`session_ready`).
    replay_failed: Option<String>,
    /// The preview of the session that was asked for, as `cursio acp` told it before the agent started (`preview`): the engine takes it back at
    /// once when the agent can only go on from the session and will not replay it.
    preview: Option<std::sync::Arc<super::preview::Gate>>,
    /// The first lines the agent printed besides its messages, which say why it did not come up better than the last ones do: a
    /// stack trace ends in its frames and begins with what went wrong.
    first_printed: Vec<String>,
    /// The session that omp said it opened in place of the one it was asked for, because the conversation went on in another file (`omp_redirect`):
    /// kept apart from the lines above, which are cut to a few and would lose it behind others. The session that omp then answers with is the Thread's own.
    omp_went_to: Option<String>,
    /// A session that was asked for could not be gone back to, and a window shows why: the program stays, for the window to
    /// let go of it (see `fatal`).
    stays: bool,
    /// When a session that another program held is asked for again, and how many times it was.
    retry_at: Option<Duration>,
    retries: u32,
    /// Whether the agent said no to the list of tool servers (it takes none): they are left out of what is asked of it after.
    servers_refused: bool,
    /// Whether the agent took a way of signing in that was given to it: one that is wanted again after it was is
    /// not asked for again, but said.
    signed_in: bool,
    /// Whether the person has just come back from the agent's own first screen (`login_over`) and nothing has shown yet whether they are signed in: the card that comes back, where the agent still
    /// wants it, is the one they left, so it says so over it (`still_signed_out`) and does not look like a button that did nothing. Cleared when a session is up.
    back_from_screen: bool,
    /// The title the agent gave the session, that the pane was called by (see `learn_title`).
    titled: Option<String>,
    /// Whether the agent has shown that it names an exchange from Cursio's own note (it gave the start of the note as a name, live) and its summary of the exchange has not come yet: the next name it gives is a summary
    /// of the note and names no work (`learn_title`). A turn that ended stopped or failed gets no summary (`note_summary_after_turn`).
    note_summary: updates::NoteSummary,
    /// How the last turn that ended in this session ended for that summary: `None` while no turn has ended, `Some(true)` for one that was stopped or failed and so gets none (`note_summary_after_turn`). The
    /// start of the note that is given while no turn is at work is held or let through by it (`note_hold_for_a_name`).
    last_turn_stopped: Option<bool>,
    /// The names of the commands (`mcp`, `goal`, without the slash) that the person began a turn with in this Thread, the last few: a title that is only the text of one of
    /// them is the agent's name for a first message that was a command, and not a name (`learn_title`).
    typed_commands: Vec<String>,
    /// The name of the command that the turn at work (or the last one) began with, none when it began with words (`context_window.rs`, `list_agents.rs`).
    turn_command: Option<String>,
    /// Which pieces of the current answer are from one /context request.
    context_reply: Option<context_parts::Reply>,
    /// The window that Claude Code said in its answer to `/context`, with the model that answered, for the usage ring (`context_window.rs`).
    own_window: Option<(Option<String>, u64)>,
    /// The window of each model that the card read from what the agent said when it made the session, as the model's id and its tokens (`VendorAcpQuirks::model_windows`), for the card that shows
    /// the context from the answer of a turn (`learn_context`).
    model_windows: Vec<(String, u64)>,
    /// The windows that the agent said for its models, and whether it has said its usage in its own words, for the ring of an agent that says only the count of tokens (`total_tokens.rs`).
    totals: total_tokens::Totals,
    /// What stood after the command's name in the text that the turn at work began with (`login scratch` for `/mcp login scratch`), empty when it began with words (`mcp_sign_in.rs`).
    turn_args: String,
    /// The line to say at the end of the turn about signing in, when what the agent said called for it: where an MCP server is signed in to (`mcp_sign_in.rs`), or that the agent signed
    /// itself out and how to sign in again (`logout_note.rs`).
    sign_in_line: Option<String>,
    /// The way that is gone through at the terminal, while it is.
    signing: Option<Signing>,
    /// Whether it was said that the agent does not read, for the connection that is (it is said once, and not at every line).
    not_read_said: bool,
    /// What is kept of the files of the project at the edges of the turns (see `keep`).
    keeping: keep::Keeping,
    /// Whether the agent says it can fork a session (`sessionCapabilities.fork` or `unstable_forkSession`).
    can_fork: bool,
    /// Whether the agent said in `initialize` that it takes a message into the turn that runs (`_meta.steering.supported`, at the top of its
    /// answer): read at every `initialize`, so a connection that is begun again asks again. What its card does with it is `steer_into_turn_request`.
    steering: bool,
    /// Whether the agent said in `initialize`, where its card says to look (`VendorAcpQuirks::prompt_in_turn_flag`), that it takes a second `session/prompt` into the turn that runs: such a message is sent
    /// at once as a prompt of its own (`SteerWay::Prompt`). Read at every `initialize`, as `steering` is.
    prompt_in_turn: bool,
    /// How many connections this engine has begun (`initialize`): the number that a `Said` carries as its `run`.
    runs: u32,
    /// Whether this agent begins turns by itself, as its card says of what it answered to `initialize` (`VendorAcpQuirks::starts_own_turns`; omp over rpc always does: it hands the words of a
    /// helper that ended back as a run of its own), and the turn of that kind that is at work now (`own_turn.rs`). Read at every `initialize`, as `steering` is.
    starts_own_turns: bool,
    own: Option<own_turn::Own>,
    /// The helpers that run apart and that a turn has already ended over, for an agent whose card holds them by turn (`VendorAcpQuirks::holds_helpers_by_turn`, `held_helpers.rs`): the ids that the next end closes.
    held_apart: Vec<String>,
    /// The commands that an agent said went to the background in a process of this number, for an agent that says it (`vendors::background::BackgroundCommand::pid`): the id of the command's row, the number and
    /// the engine's time when the row was made. A look at the processes that has not the number is the end of the command (`background.rs`).
    background_pids: Vec<(String, i32, Duration)>,
    /// Whether this agent asks its own questions in a way that the Thread shows, as its card says of what it answered to `initialize` (`VendorAcpQuirks::asks_by_itself`): it is then given none of
    /// Cursio's question tool. Read at every `initialize`.
    asks_itself: bool,
    /// Which JSON-RPC method the agent uses to fork (`"session/fork"` or `"unstable_forkSession"`).
    fork_method: Option<&'static str>,
    /// The session that `session/fork` or `unstable_forkSession` made, from the time it was told until the chat is up in it (see `fork_made`).
    forked: Option<String>,
    /// What the agent said with that session (its settings, models and modes), kept for a chat that is brought up in the fork when going back to it fails.
    forked_answer: Option<Value>,
    /// A note about a fork fallback or load failure to emit once `Hello { ready: true }` has been sent.
    fork_fallback_note: Option<String>,
    /// What this agent can do in a Thread: the table's row for it (`vendors::thread_caps`), over it what the agent said when it began, and over both what it refused since.
    caps: crate::vendors::thread_caps::Run,
    /// Quiet notes about MCP servers that could not start and were left out, emitted once `Hello { ready: true }` has been sent.
    skipped_mcp_notes: Vec<String>,
    /// The one line that says that the effort a start asked for is not one the agent offers and that it began at its own level (`apply_initial_choice`), emitted once
    /// `Hello { ready: true }` has been sent: a chat takes back what it was told while it started.
    effort_note: Option<String>,
    /// The files that the agent reads when a session begins, as they were then, for the note that says one changed (`instructions.rs`).
    instructions: instructions::Watch,
    /// Messages that were promoted (`steer` / `promote_queued_message`) during the current turn in `omp_rpc` or `turn/steer` mode.
    pub(super) steered: Vec<String>,
    /// What omp's last `queue_update` listed in its steering queue: the messages that were moved into the turn (`steered`) and that omp has not taken in yet. A Stop takes
    /// the ones that are still listed out of omp's queue (`withdraw_held_steers`), for omp's `abort` leaves a steer where it is.
    pub(super) omp_steering: Vec<String>,
    /// The agent's own identifier for the active turn when it reports one (`turnId` in session updates or `turn/steer` replies).
    pub(super) agent_turn_id: Option<String>,
    /// In-flight `turn/steer` requests awaiting the agent's answer.
    pub(super) pending_steers: Vec<turns::PendingSteer>,
    /// What the agent said of its AIR extensions in its `initialize` answer (`acp::air`), and the `_session/goal` requests that wait for an answer, by id and action.
    pub(super) air: air::Said,
    pub(super) air_goal_calls: Vec<(u64, String)>,
    /// The `_session/async_task/stop` requests that wait for an answer, by id and the task they are for.
    pub(super) air_stop_calls: Vec<(u64, String)>,
    /// The helpers that a Stop was sent for (`helper_stop.rs`) and the time by which the agent has to say their end: the agent answers a `session/cancel` with nothing, so its silence is what gives the Stop back.
    pub(super) helper_stops: Vec<(String, Duration)>,
    /// Questions that the agent asked and does not wait for (`air_later`): held until the person opens the capsule that stands for them, or the agent takes them back.
    pub(super) later: Vec<Pending>,
    /// Whether `self.queue` was restored from disk on `session/load` and is waiting for the person to press send before starting a turn.
    queue_paused: bool,
    /// Whether `restore_queue` has looked for the list that the session kept: until it has, a Thread that goes back to a session writes none (`queue_unread`).
    queue_read: bool,
    /// The session that the Thread went back to and the agent would not open, and what became of the messages that waited in it (`refused.rs`).
    refused: refused::Refused,
    /// The access that the agent last said (`scope.rs`), and the change of it that waits for the person's word.
    scope: scope::Guard,
    /// Where the queue files of this Thread are kept, when a test gives it a folder of its own: the Threads of the tests that run side by side in one
    /// process are all in `/work/project` with the session `s1`, and the state folder of the process is one for all of them. None is the state folder.
    #[cfg(any(test, test_support))]
    pub(super) queue_folder: Option<PathBuf>,
    /// Child `[cursio]` reports held while an Ask is open (`!self.asks.is_empty()`), flushed when the last Ask is answered.
    pub(super) held_wakes: VecDeque<String>,
    /// How many of those were let go because the box was full (`INBOX_CAPACITY`) while the Ask stood open: said with the ones that stay (fix92, t3).
    pub(super) held_wakes_dropped: usize,
    /// Whether the active turn was started by a `/compact` prompt.
    pub(super) compacting: bool,
    /// Whether the active turn is the agent's own compaction command, for an agent that says nothing of it (`VendorAcpQuirks::compaction_without_frames`): the Thread put the live line itself and ends it with a note
    /// (`own_compaction_end`). Always with `compacting`.
    pub(super) compacts_alone: bool,
    /// Whether the folder of the Thread was on the disk as the engine began: only then can it be removed from under it (`folder.rs`).
    pub(super) folder_was_there: bool,
    /// Whether the words of a closed folder were said after the agent's own words (`say_closed_after`): once is enough for a Thread.
    pub(super) closed_folder_said: bool,
    /// Since when the agent compacts its context by itself (the time of its last `compaction_update` that is in progress, said when the Thread
    /// was idle or in a turn that is not the person's `/compact`: the agent may say it a moment before it ends its turn, b481). What is said in
    /// that time waits in the queue and goes when the compaction ends, because an agent may refuse a prompt that comes then (`compaction.rs`).
    /// A turn that begins takes it away (`enter`), and the end of a turn does not.
    self_compacting: Option<Duration>,
    /// Whether the note of a failed compaction was already told, with its reason, by a notice that came before the frame that says the compaction ended
    /// (omp says `Compaction failed: <why>` and then ends it): the end then says nothing more. A compaction that begins takes it away.
    compaction_failure_told: bool,
    /// The terminal frame wins over a second report in the command reply.
    compaction_result: Option<compaction::Stage>,
    /// What the Thread was told of such a compaction as work (`VendorAcpQuirks::idle_compaction_is_work`: Claude Code's adapter, which compacts an idle
    /// session by itself): the live line and the pill stand from its beginning to its end, and a Stop gives it up. A turn that begins takes it away (`enter`;
    /// the turn's own work is then what the Thread shows), and so does the end of the compaction (`compaction.rs`).
    compaction_shown: compaction::Shown,
    /// Last `Done`/`Error` message seen per child pane since that child last worked, used to coalesce duplicate end wakes.
    pub(super) ended_children: HashMap<u32, Option<String>>,
    /// Last cumulative `(usage, cost_nanos)` reported by `usage_update` in this session, for computing the delta.
    pub(super) last_usage: Option<(crate::sessions::Usage, u64)>,
    /// Whether the terminal's own screen was told, in this start of the agent, that a character typed at it was dropped (see `still_starting`).
    still_starting_said: bool,
    /// Whether the terminal's own screen was told that a launcher is still at work, past the window of a program on the disk (see `tick`): once.
    fetching_said: bool,
    /// The whole second of the wait for `initialize` that the Thread was last told of, for an agent that a launcher fetches and that has no card
    /// (`fetching_tick`), with the clock that second was counted from: a start that is begun again counts from its own.
    fetching_told: Option<(Duration, u32)>,
    /// The start (`since`) in which `npx` was found to have the package that it is asked for already (`adapters::npx_has_it`, looked at once with the first count): nothing is fetched in it,
    /// so `fetching_tick` says nothing of a fetch for the rest of it.
    npx_had_it: Option<Duration>,
    /// When the agent first said, on its error output in this start, that it is getting itself ready (`VendorAcpQuirks::says_it_is_preparing`: Hermes Agent
    /// syncing the dependencies of a new data root), with the whole second of that wait that the Thread was last told of (`preparing_tick`). `initialize` clears it.
    preparing: Option<(Duration, Option<u32>)>,
    /// When the agent last printed a line (`Ev::Noise`, `Ev::Log`) since `initialize` was sent: the start of an agent whose card says that it is long goes on past its number for as long as the last line is
    /// within `START_SIGN_OF_LIFE` (`start_goes_on`). `initialize` clears it.
    printed_at: Option<Duration>,
    /// The last line of the agent that the Thread's line of the start was told (`printing_tick`, `chat::Event::Printing`), so that a line is told once. `initialize` clears it.
    printing_told: Option<String>,
    /// The whole minute of the wait for `initialize` that the terminal's own screen was last told of (`start_minute_tick`), with the clock that wait began at: a start that is begun again counts from its own.
    start_told: Option<(Duration, u64)>,
    /// Whether the adapter of a card is started through `npx` as it was given, which fetches it when it is not on the computer yet
    /// (`direct::Prepared::by_npx`): its first start is then a wait of its own that `fetching_tick` says, where one that Cursio put on the
    /// computer itself has said its seconds before the agent began (`direct::prepare`).
    by_npx: bool,
    /// A session that is being opened in this Thread (`Input::OpenSession`): what the Thread was, to be put back when it cannot be opened. While
    /// it is held the window is told nothing (`window`).
    swap: Option<swap::Swap>,
    /// The place in the session's tree that a move of the Thread asks to stand at (`Input::GoToTurn`), as the id of an entry: told in the request that opens the session
    /// (`new_session`), and forgotten when that session is open or cannot be.
    leaf: Option<String>,
    /// What the account of the agent's process is looked at by, for an agent that has profiles (`account::Watch`); none looks at none.
    account: Option<account::Watch>,
    /// The turn that waits for the agent to be begun again on the account that is in use (`account::Held`).
    held: Option<account::Held>,
    /// The place that the turn at work holds under the limit on how many Threads work at once, and the turn that waits for one (`room.rs`).
    work: room::Work,
    /// The exact profile requested and the keys holding its waiting turn until the new session is up.
    switching: Option<account::Switch>,
    transfer: Option<account::Transfer>,
    /// What the chips of the Thread showed when its agent was let go of and is brought back, or is begun again on another account, with what was chosen on them since: the choices that are asked
    /// of the new session once it has answered (`woke`, `session_ready`). The chips cannot be read then, for the new session says its options as it likes, and some agents say them before
    /// they answer the request for it (`asleep.rs`).
    carried: Option<Vec<(String, String)>>,
    /// What the models that this Thread's agent said were last kept as (`models_kept.rs`), so that a list that is said again is not written again: forgotten when the agent is begun again, whose new session
    /// says its list once more.
    models_kept: Option<models_kept::Kept>,
    /// A side (`Options::side`) is waiting for the agent to take its read-only setting: nothing that is said is sent before it has (see `hold_for_side`).
    side_wait: bool,
    /// The approval preset of a delegated edit must be confirmed by this exact request on this session before the brief can leave the window.
    task_edit_wait: Option<(u64, String)>,
    /// Whether omp's bridge said, when it opened the session, that omp has not listed its models yet, until the update that brings the list (see
    /// `model_wait`).
    models_pending: bool,
    /// A model that was asked for at the start (`--model`) and that the list does not hold yet: nothing that is said is sent before it is chosen (see `model_wait`).
    model_wait: Option<model_wait::ModelWait>,
    /// A turn that failed in a way that may pass is sent again by itself, with a wait before each try (see `retry`).
    again: retry::Again,
    /// The agent is being brought back from sleep (`asleep.rs`): it is asked for the session that the Thread has, and what it tells of it is not
    /// shown, for the window has every row.
    waking: bool,
    recovery: asleep::Recovery,
    /// How the tools are given to the agent of this process, and the door of the Thread where they are given as an address (`door`).
    doorway: door::Doorway,
    /// Where the calls of the tool that asks the person arrive (`listen_for_tools`): the engine's own event channel; none in a test that has none.
    events: Option<std::sync::mpsc::Sender<Ev>>,
    /// The questions of the tool that wait for the person, by the id they were shown under, with the way back to the call that waits.
    tool_asks: std::collections::HashMap<String, tool_ask::Waiting>,
    /// What the person answered to a question of the tool while no call waited for it, for the call that comes back (`tool_ask`).
    kept_asks: Vec<tool_ask::Kept>,
    /// What was said of each tool that the agent answered `unknown tool` for (`unknown_tool`), so that a model that tries one again and again is told once.
    missing_told: Vec<String>,
    /// What the agent's own log is looked at by while a turn is quiet, for an agent whose card names one (`own_log.rs`).
    own_log: own_log::Own,
    /// What an adapter said in the agent's voice that is the adapter's own and not the agent's (`failed.rs`: pi-acp's retries).
    adapter: failed::Adapter,
    /// The commands that the agent asked this program to run (`client_terminal.rs`): none unless the Thread told the agent that it runs them.
    terminals: client_terminal::Terminals,
    /// The models that answered a picture as readers of text only, and the send that carried one (`text_only.rs`, b797).
    text_only: text_only::TextOnly,
    /// What the agent's commands left running (`tray.rs`, b869).
    tray: tray::Tray,
    /// The rows that the words of the helpers of an agent that keeps them in a file of its own were given, as they are numbered from one read to the next (`helper_record.rs`).
    helper_words: super::omp_helper::Words,
    /// What the agent asked of itself to be woken for, and has not had yet (`wakeups.rs`): a Thread that has something to come is not let go of.
    wakeups: wakeups::Wakeups,
    /// omp said that something could still wake its session (a background job, a queued message) and has not said since that it is quiet (`omp_settle`, b4798): the end of a turn is done for now.
    omp_unsettled: bool,
    /// The adapter of Claude Code runs the `claude` that Cursio found for it (`cli::own_program_env`), so the requests that begin a session say that the
    /// program is given its MCP servers and its settings as flags (`session.rs`, `with_argv_delivery`).
    argv_delivery: bool,
    /// The kinds of update that nothing here reads, counted by name (`unheard.rs`).
    unheard: unheard::Unheard,
    /// Since when the process that a Stop of a Thread of dsh over its SDK began has been starting (`second_start.rs`).
    restarting: Option<Duration>,
    /// The watch of the waits of a Thread that a window shows: the silence of an agent at work, and a Stop that is not answered (`waits.rs`).
    guard: waits::Guard,
    /// The words of a reconnect that the live line says now, and what it said before them (`reconnect.rs`).
    reconnect: reconnect::Reconnect,
    /// Whether the last list of commands, and the last list of options, that the agent said had nothing in it and was held (`list_holds.rs`).
    list_doubts: list_holds::Doubts,
    /// A command that the agent answered with nothing and whose effect it tells after its answer, and the wait for it (`late_state.rs`).
    late_state: Option<late_state::Late>,
}

/// A sign-in that is run at the terminal: what it is called, and what the engine was at when it began (which is what it is
/// at again if the sign-in ends badly and the ways are asked again).
struct Signing {
    name: String,
    before: Phase,
    /// The line that is run is the agent's own first screen (`VendorSpec::sign_in_is_first_screen`): it goes on after the person is signed in and they quit it, so its end says
    /// nothing of whether they were (`login_over`). Only a line that a card's route or the escape of the Thread runs is one.
    first_screen: bool,
    /// The line was run in place of the agent's own attempt (`authenticate`) that the Thread gave up (`sign_in_escape`): that attempt still waits in the agent, so when the line fails the
    /// agent is begun again (`login_over`) and is not asked a second time while it is busy with the first.
    gave_up_agent: bool,
}

/// A change of a setting that was asked of the agent and is not answered yet (see `Engine::changes`).
pub(super) struct Change {
    /// The setting's id (`model`, `mode`, ...).
    pub(super) id: String,
    /// What the setting was before, which is what the chip goes back to when the change is refused or not answered.
    pub(super) before: String,
    /// What it was asked to be.
    pub(super) value: String,
    /// When it was asked, by the engine's clock.
    pub(super) asked: Duration,
    /// It was not answered in `CHANGE_WITHIN` and was taken back; an answer that comes after is the agent's truth about the setting, and
    /// is not told as a second note (`Engine::changed_late`).
    pub(super) taken_back: bool,
}

impl Engine {
    pub fn new(opts: Options) -> Engine {
        let width = opts.width;
        let chat = Telling { on: opts.chat, ..Telling::default() };
        let look = Look { color: opts.color };
        let who = opts
            .name
            .clone()
            .or_else(|| opts.command.first().map(|program| base_name(program)))
            .unwrap_or_default();
        let folder_was_there = opts.cwd.is_dir();
        // A restored window may still deliver a click on the previous
        // process's first card. RPC ids and session ids can both repeat.
        let ask_ids = if let Some(session) = &opts.resume {
            use std::hash::{BuildHasher, RandomState};
            RandomState::new().hash_one(session) >> 12
        } else {
            0
        };
        let mut engine = Engine {
            opts,
            look,
            phase: Phase::Idle,
            ids: 0,
            now: Duration::ZERO,
            since: Duration::ZERO,
            session: None,
            who,
            methods: Vec::new(),
            ways: Vec::new(),
            transcript: Transcript::default(),
            plan_hold: plan_hold::PlanHold::default(),
            plan_file: plan_file::Held::default(),
            line: Line::default(),
            asks: VecDeque::new(),
            page: Page { fresh: true, last: Block::Nothing },
            queue: VecDeque::new(),
            names: joined::Names::default(),
            hurry: turns::Hurry::default(),
            input_ended: false,
            log: VecDeque::new(),
            told: None,
            told_from_start: None,
            cancelling: None,
            turned_down: Vec::new(),
            stop_left_command: false,
            stop_cancelled_ask: false,
            command_end: command_end::CommandEnd::default(),
            cancel_said: false,
            turn_began: Duration::ZERO,
            thought_of: false,
            doing: None,
            spinner: false,
            no_return_until: None,
            rest: ticks::Rest::default(),
            width,
            in_thought: false,
            chat,
            ask_ids,
            answer_files: None,
            settings: Vec::new(),
            commands: Vec::new(),
            older: Vec::new(),
            built_as: None,
            mode_lines: Vec::new(),
            changes: HashMap::new(),
            change_holds: Vec::new(),
            can_load: false,
            can_resume: false,
            can_extra_dirs: false,
            added_dirs: super::options::take_parsed_dirs(),
            project_ids: super::options::take_parsed_project_folders(),
            folders_store: crate::project_folders::Store::here(),
            folders_asked: None,
            folders_told: None,
            folders_flagged: super::options::take_flagged_project_folders(),
            can_system_prompt: false,
            tells_where: super::system_paragraph::never,
            custom_by: super::system_paragraph::no_custom,
            custom: std::sync::OnceLock::new(),
            note_spent: false,
            undone: None,
            restart_after_stop: false,
            begun_again: false,
            servers_by: None,
            assistant_servers: None,
            replay_told_person: false,
            resumed_unprompted: false,
            rows_held: super::options::take_parsed_held(),
            tells_visuals: super::system_paragraph::never,
            thinking_summaries: super::system_paragraph::never,
            mode_switch: super::system_paragraph::never,
            can_image: false,
            can_embed: false,
            replaying: false,
            replayed: 0,
            replay_failed: None,
            preview: None,
            first_printed: Vec::new(),
            omp_went_to: None,
            stays: false,
            retry_at: None,
            retries: 0,
            servers_refused: false,
            signed_in: false,
            back_from_screen: false,
            titled: None,
            note_summary: updates::NoteSummary::NotDue,
            last_turn_stopped: None,
            typed_commands: Vec::new(),
            turn_command: None,
            context_reply: None,
            turn_args: String::new(),
            sign_in_line: None,
            own_window: None,
            model_windows: Vec::new(),
            totals: total_tokens::Totals::default(),
            signing: None,
            not_read_said: false,
            keeping: keep::Keeping::default(),
            can_fork: false,
            steering: false,
            prompt_in_turn: false,
            runs: 0,
            starts_own_turns: false,
            own: None,
            held_apart: Vec::new(),
            background_pids: Vec::new(),
            asks_itself: false,
            fork_method: None,
            forked: None,
            forked_answer: None,
            fork_fallback_note: None,
            caps: crate::vendors::thread_caps::Run::default(),
            skipped_mcp_notes: tools::take_skipped_mcp_notes(),
            effort_note: None,
            instructions: instructions::Watch::default(),
            steered: Vec::new(),
            omp_steering: Vec::new(),
            agent_turn_id: None,
            pending_steers: Vec::new(),
            air: air::Said::default(),
            air_goal_calls: Vec::new(),
            air_stop_calls: Vec::new(),
            helper_stops: Vec::new(),
            later: Vec::new(),
            queue_paused: false,
            queue_read: false,
            refused: refused::Refused::default(),
            scope: scope::Guard::default(),
            #[cfg(any(test, test_support))]
            queue_folder: None,
            held_wakes: VecDeque::new(),
            held_wakes_dropped: 0,
            compacting: false,
            compacts_alone: false,
            folder_was_there,
            closed_folder_said: false,
            self_compacting: None,
            compaction_failure_told: false,
            compaction_result: None,
            compaction_shown: compaction::Shown::Nothing,
            ended_children: HashMap::new(),
            last_usage: None,
            still_starting_said: false,
            fetching_said: false,
            fetching_told: None,
            npx_had_it: None,
            preparing: None,
            printed_at: None,
            printing_told: None,
            start_told: None,
            by_npx: false,
            swap: None,
            leaf: None,
            account: None,
            held: None,
            work: room::Work::default(),
            switching: None,
            transfer: None,
            carried: None,
            models_kept: None,
            side_wait: false,
            task_edit_wait: None,
            models_pending: false,
            model_wait: None,
            again: retry::Again::default(),
            waking: false,
            recovery: asleep::Recovery::default(),
            doorway: door::Doorway::default(),
            events: None,
            tool_asks: std::collections::HashMap::new(),
            kept_asks: Vec::new(),
            missing_told: Vec::new(),
            own_log: own_log::Own::default(),
            adapter: failed::Adapter::default(),
            terminals: client_terminal::Terminals::default(),
            text_only: text_only::TextOnly::default(),
            tray: tray::Tray::default(),
            helper_words: super::omp_helper::Words::default(),
            wakeups: wakeups::Wakeups::default(),
            omp_unsettled: false,
            argv_delivery: false,
            unheard: unheard::Unheard::default(),
            restarting: None,
            guard: waits::Guard::default(),
            reconnect: reconnect::Reconnect::default(),
            list_doubts: list_holds::Doubts::default(),
            late_state: None,
        };
        // The card of the agent says which words stand in front of a title and name no kind (`kindless_title_words`, b782).
        let kindless = engine.vendor().map_or(&[][..], |card| card.acp_quirks.kindless_title_words());
        engine.transcript.kindless = kindless;
        // And how it tells a saved session again, where it writes words that nobody typed (`is_replay_preamble`, `is_replay_tool_answer`, b4736).
        engine.transcript.quirks = engine.vendor().map(|card| card.acp_quirks);
        engine.transcript.folder = engine.opts.cwd.clone();
        engine
    }

    /// The adapter of this Thread's agent is started through `npx` as given (`direct::prepare` found no folder of its own to start it from), so its
    /// first start fetches it and the Thread says so while it waits (`fetching_tick`).
    pub fn starts_by_npx(&mut self) {
        self.by_npx = true;
    }

    /// The adapter of this Thread's agent was given the program of the person's own `claude` by Cursio (`cli::own_program_env`): the requests that begin
    /// a session ask it to give that program its MCP servers and its settings as flags, which is what every version of `claude` takes.
    pub fn delivers_by_argv(&mut self) {
        self.argv_delivery = true;
    }

    pub fn on(&mut self, ev: Ev, now: Duration) -> Vec<Out> {
        self.now = now;
        // Whether the program had been told to tick quickly when this event came: a clock that this very event runs out was counted (`ticks.rs`).
        #[cfg(test)]
        let counted = self.tick_rate() == ticks::Rate::Quick;
        let mut out = Vec::new();
        // The agent was let go of: what is still on its way from it is nothing of the Thread (`asleep.rs`).
        if self.deaf(&ev) {
            return out;
        }
        // A snapshot that a turn waited for is made, or its time is up: what waited goes first, before what this event brings (`keep.rs`).
        self.keep_poll(&mut out);
        // A sign of life: the agent's own sign-in is waited for for as long as there are any (see `SIGN_IN_WITHIN`).
        if matches!(self.phase, Phase::Auth(_)) && matches!(ev, Ev::Agent(_) | Ev::Noise(_) | Ev::Log(_) | Ev::Key(_) | Ev::Said(_)) {
            self.since = now;
        }
        // A message of omp that is longer than the bound is no frame, and reaches the engine as talk (`cli.rs` reads it whole, up to
        // `MOST_MESSAGE`): the Thread is told that one was left out, which is all that the line can be known by without reading it.
        if let Ev::Noise(line) = &ev
            && self.opts.omp_rpc
            && line.len() > omp_rpc::MAX_RPC_LINE_BYTES
        {
            self.frame_left_out(&mut out);
        }
        // A line of the history that the agent printed broken while it replays the session is counted, and said once when the replay is over (`waits.rs`).
        if let Ev::Noise(line) = &ev {
            self.again.unread(line);
            self.unread_in_replay(line);
        }
        match ev {
            Ev::Start => self.start(&mut out),
            Ev::Agent(message) => {
                // An agent that goes on saying things while it opens a session is not silent: `since` is when it last did.
                if matches!(self.phase, Phase::Session(_)) {
                    self.since = now;
                }
                // A message of the agent's, of any kind, is a sign of life for the clock of its silence at work (`waits.rs`); a line that it prints or that makes no sense is none.
                self.silence_heard(&mut out);
                self.agent(message, &mut out)
            }
            Ev::Noise(line) | Ev::Log(line) => {
                if !line.trim().is_empty() && !self.is_unworded_event(&line) {
                    // Kept for the words of an end nobody expected (and shown, for they are the agent's own): the last few lines,
                    // and the head of each, inert, and with the keys taken out (b437): the card of a failure shows them and the Thread
                    // saves them, and an agent that fails on its key often prints it. What is looked at is a little more than what is
                    // kept, so that a key that stands at the bound is whole to the redaction before the line is cut.
                    let plain = inert(&line);
                    // A line is a sign of life of a start that is long (`start_goes_on`).
                    self.printed_at = Some(now);
                    // An agent that says it is getting itself ready before it answers is not silent: the Thread counts those seconds from its first such line (`preparing_tick`).
                    if self.preparing.is_none() && self.initializing() && self.vendor().is_some_and(|card| card.acp_quirks.says_it_is_preparing(&plain)) {
                        self.preparing = Some((now, None));
                    }
                    // omp that opened another file than the one it was asked for says which, before it answers (`omp_redirect`): read from the line as it
                    // came, for the redaction below may take an id for a key.
                    if self.opts.omp_rpc
                        && self.before_session()
                        && let Some(target) = omp_redirect::resumed_in(&plain)
                    {
                        self.omp_went_to = Some(target.to_string());
                    }
                    let looked_at = crate::graphemes::head(&plain, MOST_LOG_LINE * 4);
                    let line = crate::graphemes::head(&crate::report::redact(looked_at), MOST_LOG_LINE).to_string();
                    if self.first_printed.len() < FIRST_PRINTED {
                        self.first_printed.push(line.clone());
                    }
                    self.log.push_back(line);
                    while self.log.len() > 8 {
                        self.log.pop_front();
                    }
                }
            }
            Ev::Gone(code) => self.gone(code, &mut out),
            Ev::Key(key) => self.key(key, &mut out),
            Ev::Said(line) => self.said(line, Vec::new(), &mut out),
            Ev::InputEnd => {
                self.input_ended = true;
                if matches!(self.phase, Phase::Idle | Phase::Asleep) && self.queue.is_empty() {
                    self.leave(0, &mut out);
                }
            }
            Ev::Tick => {
                // Before the rest of the tick, which may end the run: what is told of a change is told before that.
                self.take_back_unanswered(&mut out);
                self.helper_stops_due(&mut out);
                self.release_change_holds(&mut out);
                self.scope_wait_tick(&mut out);
                self.model_wait_tick(&mut out);
                self.command_end_tick(&mut out);
                self.expire_tool_asks(&mut out);
                self.answer_terminal_waiters(&mut out);
                self.tick(&mut out);
                // The program ticks an engine that counts nothing once for each beat (`ticks.rs`): what such a tick tells is the beat or it is a clock that `counts_time` forgot.
                #[cfg(test)]
                assert!(counted || out.iter().all(|told| matches!(told, Out::Chat(chat::Event::Beat))), "a tick of an engine that counts nothing told {out:?}");
            }
            Ev::Resize(width) => self.width = width,
            Ev::LoginDone(result) => self.login_over(result, &mut out),
            Ev::NotRead(line) => self.not_read(&line, &mut out),
            Ev::Restarted(result) => self.restarted(result, &mut out),
            Ev::ToolAsk(ask) => self.tool_ask(ask, &mut out),
            Ev::ToolAskGone(id) => self.tool_ask_gone(id, &mut out),
            Ev::ToolAskHold(id) => self.tool_ask_hold(id),
            // `keep_poll` above is all that there is to do for it.
            Ev::Kept => {}
            Ev::TerminalExited => self.answer_terminal_waiters(&mut out),
            Ev::Procs { unix, seen } => self.procs(unix, seen, &mut out),
            Ev::StopFailed { pid, why } => self.stop_failed(pid, why, &mut out),
            Ev::CommandsEnded { found } => self.command_end_ended(found, &mut out),
            Ev::ToolSecret(secret) => self.tool_secret(secret, &mut out),
        }
        self.tell_next_run(&mut out);
        self.route_tool_replies(&mut out);
        self.route_plan_replies(&mut out);
        self.note_rest();
        // After everything that changed the queue, and so after the events that say how: a window that has them has the rows that the names are of.
        self.tell_queue_facts(&mut out);
        out
    }

    /// Ends: with the line that was being written finished.
    fn leave(&mut self, code: i32, out: &mut Vec<Out>) {
        // What is held for a snapshot is not answered to an agent that is no more, and the row of the turn that was just over is waited for
        // here, where nobody waits for the program (`keep.rs`).
        self.keep_settle(out);
        if self.spinner {
            self.spinner = false;
            out.push(Out::Screen("\r\x1b[K".to_string()));
        }
        if !self.page.fresh {
            out.push(Out::Screen("\n".to_string()));
            self.page.fresh = true;
        }
        self.window(out, chat::Event::Over);
        // Nothing is sent again once the program ends, and nothing is told of a silence: the turn that was at work is over with it.
        self.again.waiting = None;
        self.retry_at = None;
        self.silence_ends();
        // Nothing works here any more: the place that the Thread held (for its first message, or for the turn that was at work) is free for the next that asks, and not only when the
        // program is gone, which is later for the one that stays (see `fatal`) and for one whose agent is let go of first (`room.rs`).
        self.lets_go_of_place();
        // Not for the one that stays (see `fatal`): it is let go of by the window, or by the keys.
        if !self.stays {
            out.push(Out::Exit(code));
        }
    }

    fn next_id(&mut self) -> u64 {
        self.ids += 1;
        self.ids
    }

    /// What a window knows a question by.
    fn next_ask(&mut self) -> u64 {
        self.again.question();
        self.ask_ids += 1;
        self.ask_ids
    }

    pub(super) fn reads_assistant_servers_by(&mut self, read: impl Fn(crate::config::ChatTools) -> Vec<McpServerSpec> + Send + Sync + 'static) {
        self.assistant_servers = Some(Box::new(read));
    }

    fn enter(&mut self, phase: Phase) {
        // The HTTP key, scope and catalog belong to the process we are retiring.
        if phase == Phase::Asleep {
            self.doorway.shut();
        }
        // The agent is begun again (after a sign-in at the terminal, or the fall back of omp): that is another start, and what was said of
        // the characters that it drops is said once more (`still_starting`).
        if matches!(phase, Phase::Init(_)) {
            // Every new connection passes here, including wake and sign-in retries.
            if self.runs > 0 && let Some(read) = &self.assistant_servers {
                self.opts.mcp_servers = read(self.opts.tools);
                self.skipped_mcp_notes.extend(tools::take_skipped_mcp_notes());
            }
            self.still_starting_said = false;
            self.models_kept = None;
        }
        // Until the agent has answered the request for its session, what it says of its options is of a session that is not up (`scope.rs`).
        if matches!(phase, Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) | Phase::Login) {
            self.scope_asked();
        }
        // The wait for a compaction is of a Thread at rest: a turn, a restart or a sleep that begins ends it (one that is said inside the turn
        // is said after the turn began, and the turn's end leaves it alone).
        if phase != Phase::Idle {
            self.self_compacting = None;
            self.compaction_shown = compaction::Shown::Nothing;
        }
        // What a turn waits for the disk for is of that turn: a session that is gone to, the agent begun again or let go of takes it with it.
        if !matches!(phase, Phase::Idle | Phase::Turn(_)) {
            self.keep_forgets();
        }
        // A turn that is left, by whatever way (it ended, failed, was stopped, the agent was begun again), gives its place back (`room.rs`).
        if matches!(self.phase, Phase::Turn(_)) && !matches!(phase, Phase::Turn(_)) {
            self.lets_go_of_place();
        }
        // A turn that the agent began by itself is over with the turn (`own_turn.rs`).
        if !matches!(phase, Phase::Turn(_)) {
            self.own = None;
        }
        self.phase = phase;
        self.since = self.now;
        // The silence of the agent is counted for each turn from its first moment, and is gone with it (`waits.rs`).
        self.silence_phase();
        // The words of a reconnect are of the turn that they were said in (`reconnect.rs`).
        self.reconnect_forgets();
    }

    // ---- writing

    /// Writes, taking away the line that says the agent is at work first.
    fn put(&mut self, out: &mut Vec<Out>, text: &str) {
        if text.is_empty() {
            return;
        }
        let mut written = String::new();
        if self.spinner {
            written.push_str("\r\x1b[K");
            self.spinner = false;
        }
        written.push_str(text);
        self.page.fresh = text.ends_with('\n');
        out.push(Out::Screen(written));
    }

    /// Starts a block on a line of its own, an empty line after one of
    /// another kind.
    fn begin(&mut self, out: &mut Vec<Out>, block: Block, apart: bool) {
        let mut gap = String::new();
        if !self.page.fresh {
            gap.push('\n');
        }
        if self.page.last != Block::Nothing && (self.page.last != block || apart) {
            gap.push('\n');
        }
        self.page.last = block;
        self.in_thought = false;
        self.put(out, &gap);
    }

    /// A line of a block that goes on from the one before.
    fn line(&mut self, out: &mut Vec<Out>, block: Block, text: &str) {
        self.begin(out, block, false);
        self.put(out, &format!("{text}\n"));
    }

    /// A line that is about what just happened, and goes with it.
    fn note(&mut self, out: &mut Vec<Out>, text: &str) {
        if !self.page.fresh {
            self.put(out, "\n");
        }
        self.put(out, &format!("{text}\n"));
    }

    fn room(&self) -> usize {
        self.width.saturating_sub(6).max(20)
    }

    fn tell(&mut self, mut told: Told, out: &mut Vec<Out>) {
        told.agent = Some(self.who.clone());
        // At work, a step said again is not news; a new task always is, except the words that a Thread told from its start as the first thing to do
        // (`tell_first_prompt`): the turn that says them begins with the same words, and a window is not told them twice.
        let from_start = told.task.is_some() && self.told_from_start.take() == told.task;
        if self.told.as_ref() == Some(&told) && (told.task.is_none() || from_start) {
            return;
        }
        self.told = Some(told.clone());
        out.push(Out::Told(told));
    }

    // ---- what a window is told

    /// A test says to the window one of the things that the program tells of its own accord (the words of a start, what a turn used of the cache), as its ways of telling do: kept as they
    /// are kept and told as they are told. What it tells is given back, to be taken in like the rest.
    #[cfg(test)]
    pub(super) fn told_by_program(&mut self, event: chat::Event) -> Vec<Out> {
        let mut out = Vec::new();
        self.window(&mut out, event);
        out
    }

    /// Tells a window what happened, and keeps it to tell again to one that
    /// comes later.
    fn window(&mut self, out: &mut Vec<Out>, event: chat::Event) {
        if !self.chat.on {
            return;
        }
        // A list that the agent gives whole is told, and kept for a window that comes later, as the part of it that a window takes; how many models the agent listed is told beside it,
        // where the list was cut, so that the menu of models can say so (`ask_fit::models_cut`).
        let listed = ask_fit::models_in(&event);
        let event = ask_fit::fit_list(event);
        let cut = ask_fit::models_cut(listed, &event, self.chat.models_cut.is_some());
        // What puts a row in the conversation waits while the row of the turn that was just over is kept (`keep.rs`).
        let Some(event) = self.keep_holds_back(event) else {
            return;
        };
        let previous = matches!(&event, chat::Event::Settings { .. } | chat::Event::Hello { .. }).then(|| self.chat.readout.basis());
        self.chat.readout.watch(&event);
        if matches!(&event, chat::Event::Reset) || previous.is_some_and(|basis| basis != self.chat.readout.basis()) {
            self.own_window = None;
            self.context_reply = None;
        }
        // A clear, another session or a new start takes the reading away, and what a window that comes later is told of the context goes with it (`chat::readout`).
        if matches!(&event, chat::Event::Hello { .. } | chat::Event::User { .. } | chat::Event::Settings { .. } | chat::Event::Reset | chat::Event::Note { .. }) {
            self.chat.usage = self.chat.readout.told();
        }
        let emit_rewindable = self.opts.omp_rpc
            && self.chat.rewindable.is_none()
            && matches!(&event, chat::Event::Hello { .. } | chat::Event::Forkable { .. });
        match &event {
            chat::Event::Working { .. } => self.chat.working = Some(event.clone()),
            chat::Event::Retrying { .. } => self.chat.retrying = Some(event.clone()),
            chat::Event::Hello { ready, .. } => {
                if *ready {
                    self.chat.loading = None;
                }
                // What was said about how the start goes is no part of the conversation once the agent is up, and a window's log takes it away at that `Hello` (`ChatLog::apply`), but for an agent that was
                // only woken. It is taken out of what is told again, as well: a window that comes later would put the notes back, under a `Hello` that has no use for them.
                if *ready && !self.chat.waking && !matches!(self.chat.hello, Some(chat::Event::Hello { ready: true, .. })) {
                    self.chat.forget_start_notes();
                }
                if *ready {
                    // A later window replays the current Hello first. Sending
                    // the old wake request after it would start a second wake
                    // on that window with no matching ready event.
                    if matches!(self.chat.asleep, Some(chat::Event::Asleep { on: false })) {
                        self.chat.asleep = None;
                    }
                    self.chat.waking = false;
                }
                self.chat.hello = Some(event.clone());
                // The first `Hello` ends the words of a start in a window (`ChatLog::apply`), and so it does here.
                self.chat.preparing = None;
                self.chat.fetching = None;
                self.chat.printing = None;
            }
            chat::Event::Loading { .. } => self.chat.loading = Some(event.clone()),
            chat::Event::Settings { .. } => self.chat.settings = Some(event.clone()),
            chat::Event::Commands { .. } => self.chat.commands = Some(event.clone()),
            // Kept while the list is cut; a list that is whole again says it once and is forgotten.
            chat::Event::ModelsCut { offered, held } => self.chat.models_cut = (offered > held).then(|| event.clone()),
            chat::Event::Usage { .. } => self.chat.usage = self.chat.readout.told(),
            // What the context is made of is kept by the reading, as the usage is, and told again after the conversation (`window_resend`): it is no part of the conversation that is replayed.
            chat::Event::ContextParts { .. } => {}
            chat::Event::Stats { .. } => self.chat.stats = Some(event.clone()),
            chat::Event::Todos { .. } => self.chat.todos = Some(event.clone()),
            chat::Event::Forkable { .. } => self.chat.forkable = Some(event.clone()),
            chat::Event::Rewindable { .. } => self.chat.rewindable = Some(event.clone()),
            chat::Event::Steerable { .. } => self.chat.steerable = Some(event.clone()),
            chat::Event::Goal { .. } => self.chat.goal = Some(event.clone()),
            chat::Event::Suggestion { .. } => self.chat.suggestion = Some(event.clone()),
            chat::Event::Recommended { .. } => self.chat.recommended = Some(event.clone()),
            chat::Event::Efforts { .. } => self.chat.efforts = Some(event.clone()),
            chat::Event::Takes { .. } => {
                self.chat.takes = Some(event.clone());
                // The agent has answered `initialize`: the seconds of its first start and what was fetched for it are over, as the window's log takes them away.
                self.chat.preparing = None;
                self.chat.fetching = None;
            }
            chat::Event::Wakeable { .. } => self.chat.wakeable = Some(event.clone()),
            chat::Event::TakesInTurn { .. } => self.chat.takes_in_turn = Some(event.clone()),
            chat::Event::Declared { .. } => self.chat.declared = Some(event.clone()),
            chat::Event::ReadsHelpers { .. } => self.chat.reads_helpers = Some(event.clone()),
            chat::Event::Asleep { on } => {
                self.chat.asleep = Some(event.clone());
                self.chat.waking = !*on;
            }
            chat::Event::NextRun { .. } => self.chat.next_run = Some(event.clone()),
            chat::Event::Running { .. } => self.chat.running = Some(event.clone()),
            chat::Event::OwnRunning { .. } => self.chat.own_running = Some(event.clone()),
            chat::Event::Titled { .. } => self.chat.titled = Some(event.clone()),
            chat::Event::Quiet { key, quiet } => {
                self.chat.quiet.retain(|(held, _)| held != key);
                if quiet.is_some() {
                    self.chat.quiet.push((*key, event.clone()));
                }
            }
            // What it says is kept as the roster (`Telling::roster`), and is no part of the conversation.
            chat::Event::Subagents { .. } => {}
            // The tree is read when a window asks and is told to it that asked: a window that comes later asks for itself, and is not
            // told a tree that the session has moved on from.
            chat::Event::Tree { .. } => {}
            // The providers are read when a window asks and are told to it that asked, as the tree is.
            chat::Event::LoginProviders { .. } => {}
            // The side questions of omp are the panel's and no part of the conversation: omp keeps the topics, and a window that comes later asks for them (`Input::ReadBtw`).
            chat::Event::BtwTurn { .. } | chat::Event::BtwDelta { .. } | chat::Event::BtwHistory { .. } | chat::Event::BtwRefused { .. } => {}
            // So are the accounts that omp can sign out of.
            chat::Event::LogoutAccounts { .. } => {}
            // What a turn used of the prompt cache is no part of the conversation: it is kept as the usage is, for the window that asks for the Thread (`window_resend`), and the next turn says it again.
            chat::Event::Cache { .. } => self.chat.cache = Some(event.clone()),
            // How many Threads work while a message waits for room is of the moment: a window that comes later is told it by `room_told`, and the replay of the
            // Thread has no row for it.
            chat::Event::WorkWait { .. } => {}
            // The silence of an agent at work is of the moment: a window that comes later is told it again by `silence_told`, and the replay of the Thread has no row for it.
            chat::Event::Silent { .. } => {}
            chat::Event::ModelFacts { append, .. } => {
                if !*append {
                    self.chat.models.clear();
                }
                self.chat.models.push(event.clone());
            }
            // A link is opened once, by the windows that are there when the user says yes: not by one that catches up later.
            // The preview is told once, to the window that is there, by `cursio acp` before the engine has begun: a window that comes later is told the session.
            // The first message that a helper was started with is told once, to the window that is there, as a waiting row: a window that comes later is told the turn that says it.
            chat::Event::Reset | chat::Event::Login { .. } | chat::Event::OpenUrl { .. } | chat::Event::Preview { .. } | chat::Event::PreviewKept | chat::Event::Early { .. } => {}
            // Where the agent is signing itself in is told to the window that is there, as a sign-in at the terminal is: a window that comes later is not told of one that is over.
            chat::Event::SignInByAgent { .. } => {}
            // The seconds of a launcher that fetches the agent, what it fetches and the line the agent printed last while it starts are of the wait and no part of the conversation
            // (`fetching_tick`, `printing_tick`): they are kept while the start goes on, so that a window that asks for the Thread is told them again with it, and a window that was there
            // does not lose them to its asking.
            chat::Event::Preparing { .. } => self.chat.preparing = Some(event.clone()),
            chat::Event::Fetching { .. } => self.chat.fetching = Some(event.clone()),
            chat::Event::Printing { line } => self.chat.printing = line.as_ref().filter(|line| !line.trim().is_empty()).map(|_| event.clone()),
            // The work of a compaction that no turn holds is over: what a window that comes later is told of it goes too, and it is no row of the Thread.
            chat::Event::WorkOver => self.chat.working = None,
            // What a Stop gives back of the messages that waited goes into the field of the window that is there, once, and the field keeps it with the rest of the draft. A window that
            // comes later, or this one told the whole Thread again after its link was cut and mended, has the words in its draft already: told them again it would put them in twice.
            chat::Event::QueueDropped { .. } => {}
            // The names of what waits are told again after the Thread (`window_resend`), and a refusal to combine is told once, to the window that is there.
            chat::Event::QueueFacts { .. } | chat::Event::QueueRefused { .. } => {}
            // The words that an extension puts in the field (`set_editor_text`) are set once, in the window that is there. Told again they would take the place of whatever the
            // person has written since, so a window that comes later, or this one after its link was cut and mended, is not told them.
            chat::Event::EditorText { .. } => {}
            chat::Event::Done { .. } | chat::Event::Over => {
                self.chat.working = None;
                self.chat.retrying = None;
                self.chat.keep(&event);
            }
            _ => self.chat.keep(&event),
        }
        // The cut of the models goes where the settings it comes of go: told with them, kept with them, and put in one piece with them where a session is being opened.
        if let Some(cut) = cut {
            self.window(out, cut);
        }
        // A session that is being opened in place of this one is kept for the window, and is told to it in one piece when it is open
        // (`swap_done`): the Thread that is shown stays as it is until then.
        if self.swap.is_some() {
            return;
        }
        // A window is told what is kept for the next one: a message that is more than a piece comes in pieces, as the window drops an
        // event of more than `osc::REPORT_LIMIT` bytes whole, and tells nobody.
        match Telling::in_pieces(&event) {
            Some(pieces) => out.extend(pieces.into_iter().map(Out::Chat)),
            None => out.push(Out::Chat(event)),
        }
        if emit_rewindable {
            let rev = chat::Event::Rewindable { can: true };
            self.chat.rewindable = Some(rev.clone());
            out.push(Out::Chat(rev));
            // The bridge that rewinds is the one that takes `steer_subagent` and `cancel_subagent`: a plain ACP agent has neither, and
            // its window offers no Steer or Cancel for a subagent.
            let steer = chat::Event::Steerable { can: true };
            self.chat.steerable = Some(steer.clone());
            out.push(Out::Chat(steer));
        }
    }

    /// Sets or takes away one of the quiet words of the Thread's footer (`chat::Quiet`), and tells a window only when it changed: a word
    /// that is said again, as at each turn, is no news.
    pub(super) fn set_quiet(&mut self, out: &mut Vec<Out>, key: chat::QuietKey, quiet: Option<chat::Quiet>) {
        let held = self.chat.quiet.iter().find(|(held, _)| *held == key).map(|(_, event)| event);
        let same = match (held, &quiet) {
            (Some(chat::Event::Quiet { quiet: Some(held), .. }), Some(now)) => held == now,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.window(out, chat::Event::Quiet { key, quiet });
        }
    }

    /// What the agent is doing, and for how long it has been at work.
    fn window_works(&mut self, out: &mut Vec<Out>, doing: Option<String>) {
        let secs = self.now.saturating_sub(self.turn_began).as_secs();
        self.window(out, chat::Event::Working { doing, secs });
    }

    /// Whether what the agent begins is work to tell of: a turn is open, or omp's goal goes on between turns. A call that comes when
    /// neither is the case (the turn was over, and the agent goes on) is shown as it is, but is not told as work: only the end of a
    /// turn takes `Working` away, so the Thread would say Working for good, with a Stop that has no turn to stop. The work told for the
    /// goal has no turn to end either: the end of the goal takes it away, in the Thread (`ChatLog::apply`, `Event::Goal`).
    fn at_work(&self) -> bool {
        matches!(self.phase, Phase::Turn(_))
            || matches!(&self.chat.goal, Some(chat::Event::Goal { goal: Some(goal) }) if goal.goes_on())
    }

    /// What there is to show of what the agent said or did.
    fn window_draws(&mut self, draw: &Draw, stopped: bool, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        // The agent said or did something, so what it said of reaching for its server is over (`reconnect.rs`).
        self.reconnect_over(out);
        if self.replaying {
            self.replayed += 1;
        }
        self.tray_draw(draw);
        let event = match draw {
            Draw::Said { text, fresh } => chat::Event::Said { text: text.clone(), fresh: *fresh },
            Draw::Thought(text) => chat::Event::Thought { text: text.clone() },
            // What is told again of a call that began is the same to a window, which takes it for what the call is now.
            Draw::Began { id, title, kind, parent, agent, args } | Draw::Info { id, title, kind, parent, agent, args } => chat::Event::ToolBegan {
                id: id.clone(),
                title: title.clone(),
                kind: kind.clone(),
                parent: parent.clone(),
                agent: agent.clone(),
                args: args.clone(),
            },
            Draw::Ended { id, title, ok, details, .. } => chat::Event::ToolEnded {
                id: id.clone(),
                title: title.clone(),
                ok: *ok,
                details: details.clone(),
                stopped: stopped || (!*ok && (self.cancelling.is_some() || dialect::is_aborted_details(details) || self.turned_down.contains(id) || self.transcript.was_stopped(id))),
            },
            // The plan that the person has seen is kept while the agent works, and a smaller one is told at the end of the turn (`plan_hold`).
            Draw::Plan(steps) => match self.plan_hold.told(steps, matches!(self.phase, Phase::Turn(_))) {
                Some(steps) => chat::Event::Plan { steps },
                None => return,
            },
            Draw::Asked(text, files) => chat::Event::User { text: text.clone(), queued: false, files: files.clone() },
            Draw::Output { id, lines } => chat::Event::Output { id: id.clone(), lines: lines.clone() },
            Draw::Assigned { id, text } => chat::Event::Assigned { id: id.clone(), text: text.clone() },
            Draw::Made { id, path } => chat::Event::Made { id: id.clone(), path: path.clone() },
            Draw::Ink { id, lines } => chat::Event::Ink { id: id.clone(), lines: lines.clone() },
            Draw::Filed { id, name, lines } => chat::Event::Filed { id: id.clone(), name: name.clone(), lines: *lines },
        };
        self.window(out, event);
        // A call of a tool that the agent has not got says only `unknown tool`, in a row that is folded: one quiet line under it says which tool it was
        // and that the agent does not have it now, once for each tool. What is replayed from before is left as it was: it ended so then.
        if let Draw::Ended { title, details, .. } = draw
            && !self.is_replaying()
            && let Some(words) = unknown_tool::not_a_tool_now(details, title)
            && self.missing_told.len() < unknown_tool::MOST_TOLD
            && !self.missing_told.contains(&words)
        {
            self.missing_told.push(words.clone());
            self.window(out, chat::Event::Note { text: words, bad: false });
        }
        // What it began is what it is doing: unless that was long ago, and is only told again.
        if let Draw::Began { title, .. } = draw
            && !self.is_replaying()
            && self.at_work()
        {
            self.window_works(out, Some(title.clone()));
        }
    }

    /// Says it all again, to a window that has none of it: from the beginning
    /// to where the conversation is.
    fn window_resend(&mut self, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        out.push(Out::Chat(chat::Event::Reset));
        // The queue is told by name again once the Thread is told: the rows that its names are of come with the Thread.
        self.forget_told_facts();
        if let Some(hello) = self.chat.hello.clone() {
            out.push(Out::Chat(hello));
        }
        if let Some(loading) = self.chat.loading.clone() {
            out.push(Out::Chat(loading));
        }
        // After the `Hello`, which takes the words of a start away: a start that goes on is told again to every window, the one that asks and the ones that were there.
        for start in [self.chat.preparing.clone(), self.chat.fetching.clone(), self.chat.printing.clone()].into_iter().flatten() {
            out.push(Out::Chat(start));
        }
        if let Some(settings) = self.chat.settings.clone() {
            out.push(Out::Chat(settings));
        }
        if let Some(cut) = self.chat.models_cut.clone() {
            out.push(Out::Chat(cut));
        }
        for facts in self.chat.models.clone() {
            out.push(Out::Chat(facts));
        }
        if let Some(commands) = self.chat.commands.clone() {
            out.push(Out::Chat(commands));
        }
        if let Some(cache) = self.chat.cache.clone() {
            out.push(Out::Chat(cache));
        }
        if let Some(stats) = self.chat.stats.clone() {
            out.push(Out::Chat(stats));
        }
        if let Some(todos) = self.chat.todos.clone() {
            out.push(Out::Chat(todos));
        }
        if let Some(forkable) = self.chat.forkable.clone() {
            out.push(Out::Chat(forkable));
        }
        if let Some(rewindable) = self.chat.rewindable.clone() {
            out.push(Out::Chat(rewindable));
        }
        if let Some(steerable) = self.chat.steerable.clone() {
            out.push(Out::Chat(steerable));
        }
        if let Some(goal) = self.chat.goal.clone() {
            out.push(Out::Chat(goal));
        }
        if let Some(suggestion) = self.chat.suggestion.clone() {
            out.push(Out::Chat(suggestion));
        }
        if let Some(recommended) = self.chat.recommended.clone() {
            out.push(Out::Chat(recommended));
        }
        if let Some(efforts) = self.chat.efforts.clone() {
            out.push(Out::Chat(efforts));
        }
        if let Some(takes) = self.chat.takes.clone() {
            out.push(Out::Chat(takes));
        }
        if let Some(wakeable) = self.chat.wakeable.clone() {
            out.push(Out::Chat(wakeable));
        }
        if let Some(takes_in_turn) = self.chat.takes_in_turn.clone() {
            out.push(Out::Chat(takes_in_turn));
        }
        if let Some(declared) = self.chat.declared.clone() {
            out.push(Out::Chat(declared));
        }
        if let Some(reads_helpers) = self.chat.reads_helpers.clone() {
            out.push(Out::Chat(reads_helpers));
        }
        if let Some(asleep) = self.chat.asleep.clone() {
            out.push(Out::Chat(asleep));
        }
        if let Some(next_run) = self.chat.next_run.clone() {
            out.push(Out::Chat(next_run));
        }
        if let Some(running) = self.chat.running.clone() {
            out.push(Out::Chat(running));
        }
        if let Some(own) = self.chat.own_running.clone() {
            out.push(Out::Chat(own));
        }
        if let Some(titled) = self.chat.titled.clone() {
            out.push(Out::Chat(titled));
        }
        for (_, quiet) in self.chat.quiet.iter().cloned() {
            out.push(Out::Chat(quiet));
        }
        if !self.chat.roster.is_empty() {
            out.push(Out::Chat(chat::Event::Subagents { items: self.chat.roster.agents().to_vec() }));
        }
        for event in self.chat.kept.iter().cloned() {
            out.push(Out::Chat(event));
        }
        // After the conversation, in which a `/clear` takes the reading away from a window that learns of it (`chat::readout`): the reading is of the session as it stands now.
        if let Some(usage) = self.chat.usage.clone() {
            out.push(Out::Chat(usage));
        }
        // Where the agent said that it compacts by itself goes with the reading, for the model it was said under (`chat::auto_compact`).
        if let Some(limit) = self.chat.readout.told_limit() {
            out.push(Out::Chat(limit));
        }
        // What the agent said the context is made of goes with it, for the session, the agent and the model it was said for, with whether a turn has begun since (`chat::parts`).
        if let Some(parts) = self.chat.readout.told_parts() {
            out.push(Out::Chat(parts));
        }
        // A sign-in that the agent runs itself and that goes on: the `Reset` above took it from every window, the one that asked and those that were there.
        if let Some(signing) = self.sign_in_by_agent_told() {
            out.push(Out::Chat(signing));
        }
        // The work of a compaction that no turn holds is told too (`compaction.rs`): a window that comes while the adapter compacts says Working, and takes it
        // away at the end as the window that was there does.
        let at_work = matches!(self.phase, Phase::Turn(_)) || self.compaction_shown != compaction::Shown::Nothing;
        if let (true, Some(chat::Event::Working { doing, .. })) = (at_work, self.chat.working.clone()) {
            let secs = self.now.saturating_sub(self.turn_began).as_secs();
            out.push(Out::Chat(chat::Event::Working { doing, secs }));
        }
        // After the work, which a window that has none of it takes for the turn that is at work: it says that the turn is sent again.
        if let (Phase::Turn(_), Some(retrying)) = (self.phase, self.chat.retrying.clone()) {
            out.push(Out::Chat(retrying));
        }
        // And a silence of the agent that was said and stands (`waits.rs`).
        if let Some(silent) = self.silence_told() {
            out.push(Out::Chat(silent));
        }
        // A message that waits for room: what it waits for, for a window that has not been told (`room.rs`).
        if let Some(wait) = self.room_told() {
            out.push(Out::Chat(wait));
        }
    }

    /// What the window says: the program takes it as it takes what is typed.
    fn window_says(&mut self, json: &str, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        let Some(input) = chat::input_of(json) else {
            return;
        };
        // What a window says for a question of a set (or a field of a form) that is not the one asked now is no answer to the one that is: another window gave
        // the first answer to that question and the set has gone on. Nothing is told of it, as of any second answer.
        let input = match input {
            chat::Input::Placed { at, input } => {
                if self.asks.front().and_then(Pending::place).is_some_and(|now| now != at) {
                    return;
                }
                *input
            }
            input => input,
        };
        match input {
            chat::Input::Say { text, files } => self.said(text, files, out),
            chat::Input::AudioPart { owner, offset, data } => self.audio_part(owner, offset, data),
            chat::Input::SayAudio { owner, length, text, files } => self.say_audio(owner, length, text, files, out),
            chat::Input::OpenLater { ask } => self.later_open(ask, out),
            chat::Input::Answer { ask, choice } => {
                let Some(pending) = self.asks.front() else {
                    return;
                };
                // An answer to what is no longer asked is not an answer to what is.
                if pending.chat_id != ask {
                    return;
                }
                match choice {
                    Some(at) if at < pending.choice.options.len() => self.settle(Picked::Option(at), out),
                    // What is not one of the offers is no answer, and not a no.
                    Some(_) => {}
                    None => self.settle(Picked::Dismissed, out),
                }
            }
            chat::Input::Pick { ask, chosen, text } => {
                if self.asks.front().is_some_and(|pending| pending.chat_id == ask && matches!(pending.what, What::Form { .. })) {
                    let Some(pending) = self.asks.pop_front() else {
                        return;
                    };
                    self.settle_form(pending, Given::Several { rows: chosen, words: text }, out);
                } else if self.asks.front().is_some_and(|pending| pending.chat_id == ask && matches!(pending.what, What::Questions { .. })) {
                    let Some(pending) = self.asks.pop_front() else {
                        return;
                    };
                    self.settle_questions_pick(pending, &chosen, text.as_deref(), out);
                }
            }
            chat::Input::Reply { ask, text } => {
                if self.asks.front().is_some_and(|pending| pending.chat_id == ask && matches!(pending.what, What::Form { .. })) {
                    let Some(pending) = self.asks.pop_front() else {
                        return;
                    };
                    self.settle_form(pending, Given::Words(text), out);
                } else if self.asks.front().is_some_and(|pending| pending.chat_id == ask && matches!(pending.what, What::Questions { .. })) {
                    let Some(pending) = self.asks.pop_front() else {
                        return;
                    };
                    self.settle_questions_pick(pending, &[], Some(&text), out);
                }
            }
            chat::Input::Set { id, value } => {
                // An access that the person picks is their word for what the Thread has (`scope.rs`): what waited for it goes when the agent has it, which is now where nothing had to be asked.
                self.scope_chosen(&id, &value);
                // A choice that waits for the answer to the model is not asked over what the person picks now (`model_wait.rs`), and it is judged by the chips as they are before the pick.
                self.drop_overtaken_words(&id, &value);
                self.change(&id, &value, out);
                self.scope_followed(out);
            }
            // A Stop on the card of a start that `npx` is fetching for ends that wait (`stop_the_fetch`): only where the card was told, for a key that is pressed in the first seconds
            // of a start has no Stop in front of it and ends nothing. Anywhere else it is the turn's.
            chat::Input::Cancel if self.by_npx && matches!(self.phase, Phase::Init(_)) && self.fetching_told.is_some_and(|(since, _)| since == self.since) => {
                self.stop_the_fetch(out)
            }
            // A Stop on the line of a start that has gone on long gives the start up, where a window asked the engine to watch its waits (`stop_the_start`).
            chat::Input::Cancel if self.start_may_be_stopped() => self.stop_the_start(out),
            chat::Input::Cancel => self.cancel(out),
            chat::Input::StopWaiting => self.stop_waiting_for_start(out),
            chat::Input::Resend => self.window_resend(out),
            chat::Input::Unqueue { at, text } => self.unqueue(at, &text, out),
            chat::Input::QueueJoin { ids } => self.join_queued(&ids, out),
            chat::Input::QueueSplit { id, discard } => self.split_queued(id, discard, out),
            chat::Input::SayAgain { text, files, was } => self.said_again(text, files, was, out),
            // A line that the window wants kept with the conversation (what it did with it: handed it to another agent).
            chat::Input::Note { text } => {
                let text = cut(text.trim(), 300);
                if !text.is_empty() {
                    self.window(out, chat::Event::Note { text, bad: false });
                }
            }
            chat::Input::Truncate { keep } => {
                if self.opts.omp_rpc {
                    let user_turn_index = self.user_turns_before(keep);
                    out.push(Out::Agent(notice("omp/branch", json!({"userTurnIndex": user_turn_index}))));
                }
                self.window(out, chat::Event::Truncated { keep });
            }
            chat::Input::QueueMove { from, to, text } => {
                if from == 0 && to == 0 && self.phase == Phase::Idle && self.queue_paused {
                    self.queue_paused = false;
                    self.next(out);
                } else if let Some((from, to)) = self.swap_places(from, to, text.as_deref()) {
                    // The window is told the rows of the two, which are not their places where a report of a helper stands in front of them or between.
                    let (from_row, to_row) = (self.row_of(from), self.row_of(to));
                    self.queue.swap(from, to);
                    self.save_queue();
                    self.window(out, chat::Event::QueueMoved { from: from_row, to: to_row });
                }
            }
            chat::Input::SubagentWake(wake) => self.on_subagent_wake(wake, out),
            // A goal that the agent keeps as the state of its session (AIR) is acted on by the request the agent advertised, and only by the actions it listed.
            chat::Input::Goal { op, .. } if self.air_goal_is_session_state() => self.air_goal_op(&op, out),
            chat::Input::Goal { op, objective } => {
                out.push(Out::Agent(notice("omp/goal", json!({"op": op, "objective": objective}))));
                match op.as_str() {
                    "pause" => {
                        if let Some(chat::Event::Goal { goal: Some(mut g) }) = self.chat.goal.clone() {
                            g.status = "paused".to_string();
                            self.window(out, chat::Event::Goal { goal: Some(g) });
                        }
                    }
                    "resume" => {
                        if let Some(chat::Event::Goal { goal: Some(mut g) }) = self.chat.goal.clone() {
                            g.status = "active".to_string();
                            self.window(out, chat::Event::Goal { goal: Some(g) });
                        }
                    }
                    "drop" | "clear" | "stop" => {
                        self.window(out, chat::Event::Goal { goal: None });
                    }
                    "create" => {
                        if let Some(obj) = objective.filter(|s| !s.trim().is_empty()) {
                            self.window(
                                out,
                                chat::Event::Goal {
                                    goal: Some(chat::Goal {
                                        id: "goal".to_string(),
                                        objective: obj,
                                        status: "active".to_string(),
                                        ..chat::Goal::default()
                                    }),
                                },
                            );
                        }
                    }
                    _ => {}
                }
            }
            chat::Input::CancelSubagent { id } => {
                if !id.trim().is_empty() {
                    out.push(Out::Agent(notice("omp/cancel_subagent", json!({"subagentId": id}))));
                }
            }
            chat::Input::SteerSubagent { id, message } => {
                if !id.trim().is_empty() && !message.trim().is_empty() {
                    out.push(Out::Agent(notice("omp/steer_subagent", json!({"subagentId": id, "message": message}))));
                }
            }
            chat::Input::StopTask { id } => {
                if !self.helper_stop(&id, out) && !self.omp_job_stop(&id, out) {
                    self.air_task_stop(&id, out);
                }
            }
            chat::Input::SendNow { at, text } => self.send_now(at, &text, out),
            chat::Input::SendNowStopping { at, text } => self.send_now_stopping(at, &text, out),
            chat::Input::Step { ask, to, chosen, text } => self.step_questions(ask, to, &chosen, text.as_deref(), out),
            chat::Input::OpenSession { session } => self.open_session(session, out),
            // omp's model window opened: the list is asked for again, and it comes back as the facts of the models (`omp_model_facts`).
            chat::Input::ReadCodexThread { request } => {
                if request.len() == 32 && request.bytes().all(|b| b.is_ascii_hexdigit())
                    && let Some(chat::Event::Declared { said }) = &self.chat.declared
                    && said.agent == "codex" && said.spoke && said.account_watched
                {
                    // Ask only the program of this pane. Never cache or replay a reply to this particular window.
                    let mut said = said.clone();
                    said.codex_thread = Some((request, None));
                    out.push(Out::Chat(chat::Event::Declared { said }));
                }
            }
            chat::Input::ReadModels => {
                if self.opts.omp_rpc {
                    out.push(Out::Agent(notice("omp/models", json!({}))));
                }
            }
            chat::Input::ReadTree => {
                if self.opts.omp_rpc {
                    out.push(Out::Agent(notice("omp/tree", json!({}))));
                }
            }
            // The chip of a helper's card: omp's bridge reads the helper's file (`get_subagent_messages`); an agent whose card says that it keeps its helpers' words
            // in a file of its own has it read here (`helper_record.rs`); any other agent has no such file.
            chat::Input::ReadHelper { id, card } => {
                if self.opts.omp_rpc {
                    if !id.trim().is_empty() && !card.trim().is_empty() {
                        out.push(Out::Agent(notice("omp/read_helper", json!({"subagentId": id, "card": card}))));
                    }
                } else {
                    self.read_helper_record(&id, &card, out);
                }
            }
            chat::Input::ReadLoginProviders => self.read_login_providers(out),
            chat::Input::SignIn { provider, name } => self.sign_in_to_provider(provider, name, out),
            chat::Input::ReadLogoutAccounts => self.read_logout_accounts(out),
            chat::Input::SignOut { provider, credential, label, name } => self.sign_out_of_account(provider, credential, label, name, out),
            chat::Input::GoToTurn { id } => self.go_to_turn(id, out),
            chat::Input::Attach { ask, files } => self.keep_answer_files(ask, &files, out),
            chat::Input::Sleep => self.sleep(out),
            chat::Input::Wake => self.wake(out),
            chat::Input::KeepWaiting => self.keep_waiting(out),
            chat::Input::StopRun { pid } => self.stop_run(pid, out),
            chat::Input::SignInAtTerminal => self.sign_in_escape(out),
            // A place that holds another place says nothing more (a window makes none).
            chat::Input::Placed { .. } => {}
            chat::Input::Btw { question, topic } => self.ask_btw(question, topic, out),
            chat::Input::BtwCancel { topic } => self.cancel_btw(topic, out),
            chat::Input::ReadBtw => self.read_btw(out),
            chat::Input::Undone { files, more } => self.told_undone(&files, more),
            chat::Input::RestartAgent => self.restart_agent(out),
            chat::Input::Approval { value, name, picked } => self.told_approval(value, name, picked, out),
        }
    }

    /// Counts how many committed user messages (`chat::Item::User { queued: false, .. }`) precede `keep`
    /// in the current `ChatLog`, which is the 0-based index into `omp`'s `get_branch_messages` list
    /// for the user turn being truncated/edited.
    fn user_turns_before(&self, keep: usize) -> usize {
        let mut log = chat::ChatLog::default();
        if let Some(hello) = self.chat.hello.clone() {
            log.apply(hello);
        }
        for event in self.chat.kept.iter().cloned() {
            log.apply(event);
        }
        let end = keep.min(log.items.len());
        log.items[..end]
            .iter()
            .filter(|item| matches!(item, chat::Item::User { queued: false, .. }))
            .count()
    }

    /// What waits for its turn is taken back, as the user asked: the message at this place, or, if it is not the one with these
    /// words any more (the hand was on its way while the one before it was taken up), the first that waits with them. A window
    /// is told, to drop the row; one that came later is told of it too, in its place.
    fn unqueue(&mut self, at: usize, text: &str, out: &mut Vec<Out>) {
        let Some(place) = self.queued_at(at, text) else { return };
        // The window is told the row that the message had, which is not its place in the queue where a report of a helper waits before it.
        let row = self.row_of(place);
        if let Some(removed) = self.queue.remove(place) {
            // A combination that is taken back to be changed keeps what it was made of, for the message that comes back (`SayAgain`).
            if !removed.parts.is_empty() {
                self.names.keep_taken(removed.id, removed.parts.clone());
            }
            if removed.owned && self.switching.is_none() && self.opts.omp_rpc && !removed.text.trim().is_empty() {
                out.push(Out::Agent(notice("omp/remove_queued_message", json!({"message": removed.text}))));
            }
        }
        self.hurry.taken_back(place);
        if self.queue.is_empty() {
            self.queue_paused = false;
        }
        self.save_queue();
        self.window(out, chat::Event::Unqueued { at: row });
    }

    /// The words of the messages that wait, in the order they will be said.
    #[cfg(test)]
    pub(super) fn waiting(&self) -> Vec<String> {
        self.queue.iter().map(|waiting| waiting.text.clone()).collect()
    }

    /// The row that a window names, as it names it (`chat::Input::Unqueue`: the place among the messages that wait, the oldest is 0): the one at this place, if it has these words, or, if it has not any more (the
    /// hand was on its way while the one before it was taken up), the first that has them. A report of a helper that waits has no row (`Saying::wake`) and is never named, by a place or by words.
    fn row_named(&self, at: usize, text: &str) -> Option<usize> {
        let rows: Vec<&Saying> = self.queue.iter().filter(|waiting| !waiting.wake).collect();
        let matches = |waiting: &&Saying| crate::chat_restart::matches_shared_turn(&waiting.text, text);
        if rows.get(at).is_some_and(matches) { Some(at) } else { rows.iter().position(matches) }
    }

    /// Where the message that waits is in the queue, as a window names it (`row_named`). With a report of a helper in front of it or between, the row is not the place in the queue: two messages
    /// with the same words and other files are told apart by it, and a report is not taken for a message.
    fn queued_at(&self, at: usize, text: &str) -> Option<usize> {
        self.place_of_row(self.row_named(at, text)?)
    }

    /// The place in the queue of the message that has this row among the ones that wait; none where no message has it.
    fn place_of_row(&self, row: usize) -> Option<usize> {
        self.queue.iter().enumerate().filter(|(_, waiting)| !waiting.wake).nth(row).map(|(place, _)| place)
    }

    /// The row that the message at `place` of the queue has among the ones that wait: a report of a helper has none (`Saying::wake`), so it is not counted.
    fn row_of(&self, place: usize) -> usize {
        self.queue.iter().take(place).filter(|waiting| !waiting.wake).count()
    }

    /// The message at `place` goes up to `to` (`to` is not after it), swapped with each one before it, and a window is told each swap of two rows: a report of a helper that waits has no row, so passing one
    /// tells the window nothing, and the row that moves is counted without it.
    fn lift(&mut self, place: usize, to: usize, out: &mut Vec<Out>) {
        let mut row = self.row_of(place);
        for at in (to + 1..=place).rev() {
            let passes_row = !self.queue[at - 1].wake;
            self.queue.swap(at, at - 1);
            if passes_row {
                self.window(out, chat::Event::QueueMoved { from: row, to: row - 1 });
                row -= 1;
            }
        }
    }

    /// The two places of the queue that a move swaps, as a window names them by rows (b4841): the message at row `from`, which is the one with the words `text` (the first that waits with
    /// them where it is not: the hand was on its way while the one before it was taken up), and the one at row `to`, which has moved as far as that message did. Where no words are told the rows
    /// are as they were named. None where a message is not waiting, where the row is no message's (a report of a helper has none), or where the two are one.
    fn swap_places(&self, from: usize, to: usize, text: Option<&str>) -> Option<(usize, usize)> {
        let row = match text {
            Some(text) => self.row_named(from, text)?,
            None => from,
        };
        let to_row = if row >= from { to.checked_add(row - from)? } else { to.checked_sub(from - row)? };
        let (place, to_place) = (self.place_of_row(row)?, self.place_of_row(to_row)?);
        (place != to_place).then_some((place, to_place))
    }

    /// What waits for its turn is given up, the oldest first, as a window is told: Stop is to stop, and not to go on to the
    /// next message at once. How many were given up.
    fn drop_queue(&mut self, out: &mut Vec<Out>) -> usize {
        let mut dropped = 0;
        while let Some(removed) = self.queue.pop_front() {
            if removed.owned && self.switching.is_none() && self.opts.omp_rpc && !removed.text.trim().is_empty() {
                out.push(Out::Agent(notice("omp/remove_queued_message", json!({"message": removed.text}))));
            }
            if !removed.wake {
                self.window(out, chat::Event::Unqueued { at: 0 });
                dropped += 1;
            }
        }
        self.hurry.emptied();
        self.queue_paused = false;
        self.save_queue();
        dropped
    }

    /// Two agents can give a session in the same folder the same name. Only panes of the same
    /// agent and managed profile share a queue. The spelling of the folder is significant, even
    /// on Windows. The key stays local and only its checksum goes into a file name.
    pub(super) fn queue_key(&self, session: &str) -> String {
        self.queue_key_on(session, self.account_folder().as_deref())
    }

    fn queue_key_on(&self, session: &str, profile: Option<&Path>) -> String {
        let agent = match self.vendor() {
            Some(card) => card.key.to_string(),
            None => format!("custom:{}:{}:{}", self.who.len(), self.who, self.opts.command.first().map_or("", String::as_str)),
        };
        Self::queue_key_for(&self.opts.cwd, session, &agent, profile)
    }

    pub(super) fn queue_key_for(cwd: &Path, session: &str, agent: &str, profile: Option<&Path>) -> String {
        fn part(path: &Path) -> String {
            match path.to_str() {
                Some(text) => format!("{}:{text}", text.len()),
                None => {
                    let bytes = path.as_os_str().as_encoded_bytes();
                    format!("x{}:{:02x?}", bytes.len(), bytes)
                }
            }
        }
        let profile = profile.map(part).unwrap_or_default();
        format!("queue-agent:{}:{agent}:{profile}:{}:{session}", agent.len(), part(cwd))
    }

    /// The old name proves neither agent nor account. Do not read the file or move it to the first
    /// Thread that asks. Give the window only the file number for a local reveal at the person's request.
    fn show_earlier_queue(&mut self, out: &mut Vec<Out>) {
        let Some(session) = self.opts.resume.as_deref().or_else(|| self.refused_unread_session()) else { return };
        let key = format!("queue-session:{}:{session}", self.opts.cwd.display());
        if crate::scrollsave::queue_path(&self.queue_home(), &key).is_file() {
            let text = chat::queue_join::earlier_note(crate::scrollsave::checksum(key.as_bytes()));
            self.window(out, chat::Event::Note { text, bad: false });
        }
    }

    pub(super) fn queue_keys(&self) -> Vec<String> {
        if let Some(switch) = &self.switching {
            return switch.waiting.clone();
        }
        let mut keys = Vec::new();
        if let Some(session) = self.session.as_deref().or(self.opts.resume.as_deref()).filter(|s| !s.is_empty()) {
            keys.push(self.queue_key(session));
        }
        // The messages that came back from a session that the agent would not open are kept under its name as well, while any wait (`refused.rs`).
        if let Some(key) = self.refused_kept_key()
            && !keys.contains(&key)
        {
            keys.push(key);
        }
        keys
    }

    /// Whether the file of the queue still holds a list that this Thread has not read: a Thread that goes back to a session finds the messages that waited in it there (`restore_queue`), and
    /// whatever it wrote before that (a report of a helper that came while the session loaded, a message said then) would take them away, a list of no message that is written removing the file.
    fn queue_unread(&self) -> bool {
        // On a refused return the old id has left resume, but its messages must still survive until the replacement session opens.
        !self.queue_read && !self.rows_held && (self.opts.resume.is_some() || self.refused_unread_key().is_some())
    }

    /// The file keeps the oldest lines only. Never accept a change that would drop later messages at restart.
    /// A message said during session/load waits behind the lines on disk even before the window has seen them.
    fn queue_fits<'a>(&self, waiting: impl Iterator<Item = &'a Saying>) -> bool {
        if !self.chat.on {
            return true;
        }
        let mut items = if self.queue_unread() {
            let keys = self.refused_unread_key().map(|key| vec![key]).unwrap_or_else(|| self.queue_keys());
            crate::scrollsave::read_queue_in(&self.queue_home(), &keys)
        } else {
            Vec::new()
        };
        items.extend(waiting.filter(|item| !item.wake).map(Saying::queued_line));
        crate::scrollsave::queue_lines_that_fit(&items).ok() == Some(items.len())
    }

    pub(super) fn save_queue(&mut self) {
        let _ = self.write_waiting(self.queue.iter());
        if self.transfer.is_some() && !self.queue.iter().any(|message| message.for_replacement) {
            self.transfer = None;
        }
    }

    /// The active session's file decides whether an append succeeded. A refused session's spare
    /// copy is written afterwards: failing that copy must never return an already saved message.
    fn write_waiting<'a>(&self, waiting: impl Iterator<Item = &'a Saying>) -> std::io::Result<()> {
        if !self.chat.on || self.queue_unread() {
            return Ok(());
        }
        let keys = self.queue_keys();
        let Some((current, old)) = keys.split_first() else { return Ok(()) };
        let mut items = Vec::new();
        let mut transferring = Vec::new();
        for item in waiting.filter(|item| !item.wake) {
            if item.for_replacement {
                transferring.push(item.queued_line());
            } else {
                items.push(item.queued_line());
            }
        }
        let home = self.queue_home();
        crate::scrollsave::write_queue_in(&home, std::slice::from_ref(current), &items)?;
        if let Some(transfer) = &self.transfer {
            crate::scrollsave::write_queue_in(&home, std::slice::from_ref(&transfer.key), &transferring)?;
        }
        if !old.is_empty() {
            let _ = crate::scrollsave::write_queue_in(&home, old, &items);
        }
        self.refused_written(items.is_empty());
        Ok(())
    }

    /// The folder that the queue files are in: the state folder, and in a test the one that the test gave this Thread (`queue_folder`).
    fn queue_home(&self) -> PathBuf {
        #[cfg(any(test, test_support))]
        if let Some(folder) = &self.queue_folder {
            return folder.clone();
        }
        crate::config::data_dir()
    }

    /// The messages that waited in the session that the Thread went back to are shown waiting again, and wait for the person's word (`queue_paused`). A Thread that was given a new session in the place
    /// of one that the agent would not open reads, once, the list of that one: the exact session that it asked for, in its own folder, and no other (`refused.rs`).
    ///
    /// A return to an agent that was in the Thread, of which the window holds every row (`rows_held`), reads none, whether the agent opens the session or turns it down: what waited when the
    /// Thread was let go of is in the field of the Thread that took its place, and the list on disk is the one that the old agent left, not what waits now. Read again it would show the messages
    /// waiting a second time, and the first words that tell the agent what was said before would let them go before the person pressed anything. The list is left as it is.
    ///
    /// What waits already when the list is read first (a report of a helper that came while the session loaded, a message said then) was not written (`queue_unread`), and does not keep the list from being
    /// read: what the session kept was said before it, so it stands in front, once, and the file holds the whole of it from then on. A second look is made only for a queue that is empty, as it was.
    pub(super) fn restore_queue(&mut self, out: &mut Vec<Out>) {
        let first = !std::mem::replace(&mut self.queue_read, true);
        if self.rows_held {
            return;
        }
        let refused = if self.opts.resume.is_none() { self.refused_unread_key() } else { None };
        if !self.chat.on || (self.opts.resume.is_none() && refused.is_none()) || (!first && !self.queue.is_empty()) {
            return;
        }
        if first {
            self.show_earlier_queue(out);
        }
        let keys = match &refused {
            Some(key) => vec![key.clone()],
            None => self.queue_keys(),
        };
        let saved = crate::scrollsave::read_queue_in(&self.queue_home(), &keys);
        if refused.is_some() {
            self.refused_read(!saved.is_empty());
        }
        // How many rows of waiting messages the Thread has been told already: what was said while the session loaded (a report of a helper has no row).
        let newer = self.queue.iter().filter(|waiting| !waiting.wake).count();
        let waited = !self.queue.is_empty();
        if saved.is_empty() {
            if waited {
                self.save_queue();
            }
            return;
        }
        self.queue_paused = true;
        let mut restored = 0;
        for item in saved {
            self.window(
                out,
                chat::Event::User {
                    text: item.text.clone(),
                    queued: true,
                    files: item.files.clone(),
                },
            );
            // A combination comes back as one, with the messages it was made of, each under a name of this run (`joined.rs`); a line that says it is made of fewer than two is a message.
            let parts: Vec<joined::Part> = if item.parts.len() >= 2 {
                item.parts.into_iter().map(|part| joined::Part { id: self.names.give(), text: part.text, files: part.files }).collect()
            } else {
                Vec::new()
            };
            let message = self.named(Saying { text: item.text, files: item.files, parts, ..Saying::default() });
            // What the session kept was said before whatever waits now: it stands in front of it, in its own order.
            self.queue.insert(restored, message);
            restored += 1;
        }
        // The rows of what was said while the session loaded were told before these, and stand behind them as the messages do.
        for done in 1..=restored {
            for row in (done..done + newer).rev() {
                self.window(out, chat::Event::QueueMoved { from: row, to: row - 1 });
            }
        }
        // What came back is the list of the session that the Thread is in now, from this moment: a Thread that is closed before anything changes finds it there.
        if refused.is_some() || waited {
            self.save_queue();
        }
    }
}

/// Substrings in a lower-cased session error that mean another program has the session open for writing.
/// Shared by `acp::engine::held_by_another` and, through `HELD_SESSION_PHRASES`, `thread_states::is_in_use` so the engine and the window agree on what a held session is.
#[macro_export]
macro_rules! held_session_phrases {
    () => {
        [
            "session is in use",
            "already in use",
            "in use by another",
            "active writer",
            "is locked by",
            "locked by another",
            "another process is using",
            // dsh's own refusal: `session "<id>" is already owned by an active write handle` (its lease on a session lasts as long as one write handle lives).
            "active write handle",
        ]
    };
}

pub const HELD_SESSION_PHRASES: &[&str] = &held_session_phrases!();

/// Whether an agent says that the session it was asked for is held by another program that has it open for writing.
pub(super) fn held_by_another(failure: &Failure) -> bool {
    let said = failure.said().to_lowercase();
    HELD_SESSION_PHRASES.iter().any(|words| said.contains(words))
}

fn base_name(program: &str) -> String {
    std::path::Path::new(program)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| program.to_string())
}

/// What a launcher that had its whole window (`FETCHING_START_WITHIN`) and printed nothing is told by: its name and what usually holds it up.
/// `press` goes after it, where the place has a button for trying again (a Thread's card or band: `Engine::launcher_words`); Settings' Check,
/// a terminal and a fork say no more. It is the one place for the words, for a Thread that ends with them and for the Check that is given the
/// same wait.
pub fn launcher_silent_words(program: &str, press: &str) -> String {
    launcher_silent_words_within(program, press, FETCHING_START_WITHIN)
}

/// `launcher_silent_words` for a launcher that was given `within` and not the usual wait: an adapter that a card knows is waited for longer (`FETCHING_ADAPTER_START_WITHIN`), and the
/// words say the time that it really had.
pub fn launcher_silent_words_within(program: &str, press: &str, within: Duration) -> String {
    let name = base_name(program);
    let registry = if matches!(name.as_str(), "uvx" | "pipx") { "PyPI" } else { "the npm registry" };
    let within = crate::elapsed::span(within.as_secs());
    format!(
        "`{name}` did not start the agent in {within}: a slow or missing network is the usual cause. It asks {registry} when it starts and downloads a new release first.{press}"
    )
}

fn tidy_home(path: &std::path::Path) -> String {
    let shown = path.display().to_string();
    match crate::os_paths::home_var().and_then(|home| home.into_string().ok()).ok_or(()) {
        Ok(home) => tidy_home_in(&shown, &home),
        _ => shown,
    }
}

/// `shown` with the home folder written as `~`: the folder itself is `~` and what is under it is `~/rest`. The home counts only as a whole name of a folder: with the home
/// `/Users/me` the folder `/Users/me2/x` is another person's, and `~2/x` (what the text prefix made of it) is a word that no place turns back into a folder, since they know `~`
/// and `~/rest` and a whole path (`fix186` t5, b760). A home that ends in a slash is the same home, and the root of the disk is no home to write as `~`.
pub(super) fn tidy_home_in(shown: &str, home: &str) -> String {
    let home = home.trim_end_matches(crate::os_paths::separators());
    match shown.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with(crate::os_paths::separators())) => format!("~{}", crate::os_paths::with_slashes(rest)),
        _ => shown.to_string(),
    }
}

fn first_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

