//! One terminal: the screen of a program that runs in the session server.
//! The parsing and the screen are `alacritty_terminal`; this is the glue that
//! runs it inside GPUI and talks to the server about it.

use crate::chat::{self, ChatLog};
use crate::chat_states::Ended;
use crate::cmdblocks::long_fold::{self, Shown};
use crate::cmdblocks::{Blocks, Part};
use crate::config::ClipboardOsc52;
use crate::marks;
use crate::notify::{self, Activity};
use crate::osc::{Finished, Notice};
use crate::picture_cache::RetiredTextures;
use crate::procinfo::{home, is_shell};
use crate::session::{Attempt, GridSize, Incoming, Proxy, Session, Sink};
use crate::theme::TermPalette;
use crate::wire::{AgentState, PaneStatus, Request, Spawn};
use alacritty_terminal::event::Event as PtyEvent;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Osc52, Term, TermMode};
use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;
use gpui_kit::{ClipboardItem, Context, EventEmitter, Task};
use log::info;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

mod across;
mod early;
mod excerpt;
mod kind;
mod link_word;
mod reset;
mod sends;
mod thread_session;
mod voice_tap;
pub(crate) use sends::{Sent, Trace};
pub use early::PREVIEW_HOLD;
pub use link_word::LinkWord;

/// How a quiet carry-on note tells the person where to find another session: in the one search (`⌘⇧S` on a Mac, `Command::GotoSessions`, and the keys that the
/// window binds for it on a PC, or none where a person took them away) or in the Sessions panel at the left of the window.
pub(crate) fn open_sessions_hint() -> String {
    match crate::keymap::live::keys_or("go-to-session", "\u{2318}\u{21e7}S") {
        Some(keys) => tr_f!("open Sessions in the search ({keys}) or in the Sessions panel", keys = keys),
        None => tr!("open Sessions in the search or in the Sessions panel").to_string(),
    }
}

/// How long the window's thread is held at a time by what one pane heard (`Terminal::flush_incoming_within`): a quarter of a frame of 60 Hz, so that the next frame and the keys wait for
/// a few milliseconds and not for a whole replay.
const INBOX_SLICE: Duration = Duration::from_millis(4);
/// How long the window's thread is left alone between two slices of what a pane heard: long enough for a frame to be drawn and a key to be taken.
const INBOX_REST: Duration = Duration::from_millis(1);
/// How many events are applied between two looks at the clock: one look costs less than any one of them.
const INBOX_CHUNK: usize = 32;
/// How many bytes of chat text are applied between two looks at the clock, whatever the number of events: a Thread told again holds events of tens of kilobytes (a long answer, the text of a
/// command), and `INBOX_CHUNK` of those are megabytes to read and apply before the clock is looked at, far past the slice.
const INBOX_CHUNK_BYTES: usize = 256 * 1024;
/// How often a pane that is out of sight asks to be drawn again for what its program prints (`Terminal::set_in_front`). The window reads of such a pane only what is told in whole
/// seconds (how long it has been quiet, and the order of a list by that), so a second is as often as anything that it shows can change; a program that fills the line asked a hundred
/// times a second, and the window drew itself for each.
const OUT_OF_SIGHT_NOTICE: Duration = Duration::from_secs(1);
/// How long the pump of a pane waits for more of what its program prints before it takes a look at it: a burst of output arrives as many small reads, and a moment folds them into one redraw.
const PUMP_FOLD: Duration = Duration::from_millis(3);
/// The same for a pane in a window that can be seen but has not the keyboard (`Terminal::set_aside`). Nobody types there, and the toolkit itself draws the animations of such a window at no more than
/// about thirty a second; a program that fills the line is taken in thirty looks a second at most, so the window is asked to draw for it no more often. What the pane hears besides is told this much later at most.
const PUMP_ASIDE_FOLD: Duration = Duration::from_millis(33);

/// What an event of the inbox weighs against `INBOX_CHUNK_BYTES`: the text of a chat event, which is what a told Thread is made of. Nothing else counts: a title, a bell or a size is small.
fn inbox_weight(event: &Incoming) -> usize {
    match event {
        Incoming::Chat(json) => json.len(),
        _ => 0,
    }
}

/// How many of the events at the front of the inbox, with these weights, are applied before the clock is looked at again: at most `INBOX_CHUNK` of them and at most `INBOX_CHUNK_BYTES` of
/// text. The first is always taken, however large it is, so that the pump never stops at an event that no chunk could hold; none is cut. Nothing for no events.
fn chunk_length(weights: impl IntoIterator<Item = usize>) -> usize {
    let mut taken = 0;
    let mut bytes = 0usize;
    for weight in weights.into_iter().take(INBOX_CHUNK) {
        if taken > 0 && bytes.saturating_add(weight) > INBOX_CHUNK_BYTES {
            break;
        }
        bytes = bytes.saturating_add(weight);
        taken += 1;
    }
    taken
}

/// What a pane says when the session that its agent was started to go back to is not there: what happened and the one thing to do, and the cause on a line of its own below
/// (`carry_on::missing_session_note` says the same where the agent is not started at all).
pub(crate) fn session_gone_note(label: &str, session: &str) -> String {
    let line = tr_f!("{label} could not resume that session. To pick another, {hint}.", label = label, hint = open_sessions_hint());
    format!("{line}\n{}", tr_f!("The session {session} is gone.", session = session))
}

pub enum TerminalEvent {
    /// The title or the foreground program changed.
    Title,
    Bell,
    /// The program asked for a notification of its own.
    Notice(Notice),
    /// The program that was in the foreground has ended, and the shell is
    /// back: how long it ran.
    Finished { program: String, took: Duration },
    /// The shell ended, with its exit code.
    Exited(i32),
    /// An agent in the pane said how it is (or has stopped saying): what it
    /// said before is `was`; the new word is in `Terminal::status`.
    Status { was: Option<AgentState> },
    /// What the agent said is as it was, but for the helpers it has at work
    /// (its subagents): that is something to show, and not news to tell.
    Subagents,
    /// The conversation of an agent that speaks ACP in the pane has begun,
    /// changed, or ended: a window that knows how can show it as one.
    Chat,
    /// A command that ran long is over, and the person asked to be told: what to say, and whether it ended badly.
    CommandDone { failed: bool, text: String },
    /// The Ask dialog that the program describes (Tern Surface Protocol) opened, changed or closed: the queue of what waits for
    /// the user (`waiting::Queue`) is looked at again, and the rail with it.
    Asked,
    /// The program opened its first surface, or closed its last: the pane shows the document the window draws, or its screen.
    Surface,
    /// How far the program says it has got (`OSC 9;4`, `progress.rs`) is another, or is no more: the bar of the pane's head and the rows that
    /// say how a tab stands are drawn again.
    Progress,
    /// The program began to wait for a password (its echo is off while the line is read), or does not any more
    /// (`Terminal::waits_for_password`): Secure Keyboard Entry is asked again.
    Password,
    /// The shell said that a command it ran is over (`OSC 133;D`), long or short: `CommandDone` is only the long ones, and the
    /// foreground program is seen to change only when it lived longer than the server's look at it. A window that follows a line it typed
    /// into a tab (`workspace/agent_update.rs`) ends its wait with this, since a line that fails at once is over before anything else says so.
    CommandEnded,
    /// The agent said of its tool servers what the window keeps as a notice and the Thread does not show (`chat::asides`, build240): the servers that are
    /// there, or one that was left out.
    Aside(chat::asides::Aside),
    /// A turn ended in the existing Thread. Its identity and readiness usually stay the same.
    TurnEnded,
}

/// How long a command has to run to be news when it is over, until the window says otherwise (it gives the number of the
/// Notifications page: `told_after`).
const COMMAND_TOLD_AFTER: Duration = Duration::from_secs(10);

/// The most that is kept of what is typed into a pane whose shell is not asked for yet (`Terminal::held_input`). What a person types in the
/// moments before a restored shell is up is a few words; a longer paste is not kept (it is dropped whole, never cut in the middle of a key).
const MOST_HELD: usize = 16 * 1024;

/// How long before a program came in front of the shell a Return may have been sent into the shell for the line to be what a person typed to start it (`typed_start`): the shell
/// takes a moment to run it, and an agent that starts through `npx` or a slow profile takes seconds more.
const TYPED_BEFORE: Duration = Duration::from_secs(20);

/// How long a pane of another Computer is blank, waiting for the server's picture of it, before it says that it is loading (`loading_from`): a
/// picture that comes in less is a blink that a line of words would only disturb, and one that takes longer is a pane that looks dead.
pub const LOADING_AFTER: Duration = Duration::from_millis(400);

/// The time a command has to run to be told of, from the seconds of the config (`notifications.finished_after`): none when it is Off.
pub fn told_after_of(seconds: u64) -> Option<Duration> {
    (seconds > 0).then(|| Duration::from_secs(seconds))
}

/// Whether a command that took `took` is news when it is over: the person asked to be told of the long ones, and this one ran
/// as long as `told_after` says (which is nothing at all while the number is Off).
fn is_news(took: Duration, told_after: Option<Duration>, asked: bool) -> bool {
    asked && told_after.is_some_and(|after| took >= after)
}

/// What the window's saves and looks ask of the rows of every Thread (`chat::filed_rows::SEAM`: `workspace::carry_on`, `LAST_KEPT`: `workspace::card::turn_group`, and `SIGN_IN`:
/// `workspace::sign_in_memory`), asked once more while the rows are still in memory, just before they go to their file (`chat::Rows::look_asking`): a Thread that lies in its file then
/// answers from what it kept and is not read back.
fn ask_what_the_saves_ask(rows: &chat::Rows) {
    rows.memo(chat::filed_rows::SEAM, crate::chat_ui::carried::seam_of);
    rows.memo(chat::filed_rows::LAST_KEPT, crate::chat_checkpoint::last_kept);
    rows.memo(chat::filed_rows::SIGN_IN, chat::sign_in_signs::of_rows);
    rows.memo(chat::filed_rows::TAIL, chat::rows_end);
}

impl EventEmitter<TerminalEvent> for Terminal {}

#[cfg(test)]
thread_local! {
    /// How many times a test's own thread read the whole screen of a pane as text (`screen_text`): what the pane's answers that the window asks every second are counted by.
    pub(crate) static SCREEN_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// Whether a window test counts the link to the session server as up for what a Thread says (`send_chat`). No server is there, so a word that a
    /// Thread says is not sent, and the tests that are about that say so; one that is about what happens once the word went out says otherwise.
    static LINK_PRETENDED_UP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Makes `Terminal::send_chat` say that what a Thread says went out, until the guard is dropped (a window test; the flag is that thread's own).
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn pretend_link_up() -> impl Drop {
    struct Down;
    impl Drop for Down {
        fn drop(&mut self) {
            LINK_PRETENDED_UP.with(|up| up.set(false));
        }
    }
    LINK_PRETENDED_UP.with(|up| up.set(true));
    Down
}

/// How many lines of its history a terminal keeps while it is in a tab that
/// nobody is looking at. The server keeps all of it either way, and sends it
/// again when the tab is come back to.
pub const LIGHT_LINES: usize = 400;

/// What the emulator is set to, for a terminal that keeps `scrollback` lines.
fn emulator(scrollback: usize) -> Config {
    crate::osc::emulator(scrollback, Osc52::OnlyCopy)
}

/// What copying the selection puts on the clipboard, or nothing when nothing is selected. Rows that a program coloured
/// by filling them with blanks end without them, and a line that only wrapped is not broken in two (the emulator joins
/// those: a soft wrap is not a newline).
fn selected_text<T: alacritty_terminal::event::EventListener>(term: &Term<T>) -> Option<String> {
    // The library reads a column past the last of a row for a block that begins in the right half of the last column and ends below it in the left half of
    // that column (a drag with Alt held along the edge makes one), and panics in the window's own thread: such a block holds nothing.
    let text = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| term.selection_to_string())).ok()??;
    Some(without_trailing_blanks(&text)).filter(|text| !text.is_empty())
}

/// How many rows a selection may take up for `selected_rows` to read its text.
const GLANCE_ROWS: usize = 40;

/// How many blocks stay folded at once (`Terminal::folds`). A person folds the one in front of him and not a hundred, and each fold is
/// looked for in the history on every frame that has one.
const MOST_FOLDS: usize = 32;

/// What a pane keeps of where it was when a fold made everything fit (`Terminal::set_folded`): the pane is then at the foot, offset 0, which
/// does not say that it was at the head of the block a moment ago, so the grid line its first row showed is kept with the block and the state of
/// the grid, and the unfold of the same block gives the pane that first row back while nothing was written to the grid in between (fix104 g3,
/// mended at r112: the only long block of a pane, folded and shown again, took the pane to the end of its 3,000 lines).
#[derive(Clone, Copy, Debug)]
struct FoldReturn {
    key: u64,
    top: i32,
    version: u64,
}

/// How many rows the selection takes up, or nothing when none is selected or it holds only blanks. The window asks it with every
/// frame to put the buttons over a selection, and the text of a selection that is the whole history is megabytes, built while
/// the terminal is held against its own output: so the text is read only for a few rows, where a selection of blanks is told
/// from one of words, and a longer one is taken to have words in it.
fn selected_rows<T: alacritty_terminal::event::EventListener>(term: &Term<T>) -> Option<usize> {
    let range = term.selection.as_ref()?.to_range(term)?;
    let rows = usize::try_from(range.end.line.0 - range.start.line.0).unwrap_or(0) + 1;
    if rows > GLANCE_ROWS {
        return Some(rows);
    }
    let text = selected_text(term)?;
    (!text.trim().is_empty()).then(|| text.lines().count().max(1))
}

/// The text with the blanks at the end of each line that is followed by another one taken off. The last line is as it
/// is: what ends there was selected to its end by the person.
fn without_trailing_blanks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut lines = text.split('\n').peekable();
    while let Some(line) = lines.next() {
        if lines.peek().is_some() {
            out.push_str(line.trim_end_matches([' ', '\t']));
            out.push('\n');
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Whether bytes that a person typed send a line to the program: a Return that is not inside a paste with brackets (`ESC [ 200 ~` to `ESC [ 201 ~`, where a
/// new line is part of the text and the program takes the paste as one thing). The legacy keyboard sends it as `\r` (and a paste with no brackets as the `\r` of each
/// of its lines); the kitty keyboard sends a plain Return as `ESC [ 13 u`. A Return with Shift, Alt or Ctrl in kitty's form is another key (a new line in the
/// box, not a send) and so is a Return that is let go. A Return that only looks like one is taken as one (`ESC \r`): the screen then keeps the line that a switch
/// says, which is the side of the two mistakes where nothing is hidden.
pub(crate) fn sends_a_line(bytes: &[u8]) -> bool {
    const START: &[u8] = b"\x1b[200~";
    const END: &[u8] = b"\x1b[201~";
    let mut rest = bytes;
    while let Some(&first) = rest.first() {
        if let Some(inside) = rest.strip_prefix(START) {
            // The paste ends where its end mark is; one that has none yet takes all that is left.
            match inside.windows(END.len()).position(|window| window == END) {
                Some(at) => rest = &inside[at + END.len()..],
                None => return false,
            }
        } else if first == b'\r' || first == b'\n' || rest.starts_with(b"\x1b[13u") || rest.starts_with(b"\x1b[13;1u") {
            return true;
        } else {
            rest = &rest[1..];
        }
    }
    false
}

/// What a paste is typed as. The control characters that a terminal takes for keys are left out, with brackets or without (`paste_safe::make_safe`): Ctrl-C would interrupt the program, Ctrl-D end
/// its input, Ctrl-Z stop it, and an Escape begin a key of its own. A program that asked for brackets (mode 2004) is told where the paste begins and ends, and what is pasted cannot end it
/// early: the Escape that could close the brackets and go on typing commands (leaving out `ESC [ 201 ~` once is not enough: one inside another is whole again) is one of those left out.
fn paste_bytes(mode: TermMode, text: &str) -> Vec<u8> {
    let text = crate::paste_safe::make_safe(text);
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if mode.contains(TermMode::BRACKETED_PASTE) {
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.into_bytes()
    }
}

/// What a program that asked to hear of focus (mode 1004) is told when the pane gains it or loses it.
fn focus_report(mode: TermMode, focused: bool) -> Option<&'static [u8]> {
    if !mode.contains(TermMode::FOCUS_IN_OUT) {
        return None;
    }
    Some(if focused { &b"\x1b[I"[..] } else { &b"\x1b[O"[..] })
}

/// What a screen holds, as one number: its visible characters taken in order, with no space or line end among them, so that where the words
/// stand does not matter and only that there are others does. Zero for a screen with nothing on it.
fn ink_of(screen: &str) -> u64 {
    let mut seen = false;
    let hash = screen.chars().filter(|ch| !ch.is_whitespace()).fold(0xcbf2_9ce4_8422_2325_u64, |hash, ch| {
        seen = true;
        (hash ^ u64::from(ch)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    if seen { hash.max(1) } else { 0 }
}

/// What goes on the clipboard when a program writes to it (OSC 52), if the setting lets it and the pane is the one the person is in: a
/// program in a pane behind that one (a build left running, an agent at work) would replace what was copied whenever it liked.
fn clipboard_write(setting: ClipboardOsc52, focused: bool, text: String) -> Option<ClipboardItem> {
    (setting == ClipboardOsc52::Write && focused).then(|| ClipboardItem::new_string(text))
}

/// When `clipboard_osc52` was last read, and what it said.
static CLIPBOARD_SEEN: std::sync::Mutex<Option<(Instant, ClipboardOsc52)>> = std::sync::Mutex::new(None);

/// What `clipboard_osc52` says now. The config is read again when it was read more than a few seconds ago: seldom enough
/// for a program that writes the clipboard in a loop, and soon enough for a change to be felt.
fn clipboard_setting() -> ClipboardOsc52 {
    let mut last = CLIPBOARD_SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match *last {
        Some((at, setting)) if at.elapsed() < Duration::from_secs(3) => setting,
        _ => {
            let setting = crate::config::Config::load().0.clipboard_osc52;
            *last = Some((Instant::now(), setting));
            setting
        }
    }
}

/// The window read the config again and `clipboard_osc52` is not what it was: that is what a program is let do from now on, with no
/// wait for the next read of the file (the row of the Terminal page says so).
pub(crate) fn clipboard_setting_is_now(setting: ClipboardOsc52) {
    *CLIPBOARD_SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((Instant::now(), setting));
}

/// Whether the program is running yet.
enum Link {
    /// Waiting to be told how big the pane is, so that the shell starts at
    /// the right size and never sees a resize.
    Waiting { cwd: Option<PathBuf>, input: Option<String> },
    Live,
}

pub(crate) struct ClosedThread {
    pub(crate) log: ChatLog,
    identity: thread_session::Identity,
    cwd: Option<PathBuf>,
    across: across::Across,
}

pub struct Terminal {
    pub term: Arc<FairMutex<Term<Proxy>>>,
    pub images: Arc<std::sync::Mutex<crate::term_images::ImageStore>>,
    session: Session,
    id: u32,
    sink: Arc<Sink>,
    inbox: Arc<std::sync::Mutex<Vec<Incoming>>>,
    /// What was taken from the inbox and is not applied yet: the rest of a burst, in the order that it came, with what came after it behind (`flush_incoming_within`).
    rest: VecDeque<Incoming>,
    /// The vector that the inbox was swapped for when it was taken: empty, with the room it had, so that the reader fills the inbox again without asking for that room again.
    spare: Vec<Incoming>,
    link: Link,
    wake_pending: Arc<AtomicBool>,
    scrollback: usize,
    /// Most of the history is let go of, for the time that the tab is in the
    /// background (see `lighten`).
    light: bool,
    /// A press on a quote that waits for the pane to settle before the lines are shown: for the picture that the server sends of a pane that is shown again after it let go of its older lines,
    /// and for the first frame that draws a pane that was out of sight (`show_excerpt_when_settled`).
    excerpt_wait: Option<excerpt::Wait>,
    /// The quote whose lines were shown last, looked after for a few seconds: a width or a picture that comes after the lines were selected takes the selection away, and they are shown again
    /// (`keep_excerpt_shown`).
    excerpt_shown: Option<excerpt::Shown>,
    /// Whether the pane stands where a person looks at it: in the tab in front, or in a float of it that is shown, of a window that can be seen. The window tells it at each change of tab, when it
    /// is covered or comes back, and at its own look (`set_in_front`); a pane that was told nothing is in front.
    in_front: bool,
    /// Whether the pane is in front in a window that can be seen but has not the keyboard: the window tells it as it tells `in_front` (`set_aside`), and its pump takes a longer look at what the
    /// program prints (`PUMP_ASIDE_FOLD`).
    aside: bool,
    /// When a pane out of sight last asked to be drawn again for what its program printed (`OUT_OF_SIGHT_NOTICE`).
    told_output_at: Option<Instant>,
    /// Whether the program printed since the pane last asked to be drawn again, and was not asked for (`output_is_due`): the pane asks when it comes to the front, and a pane that has
    /// told all there was has nothing to ask.
    output_withheld: bool,
    /// Whether zsh is told to write each command to its history file as it is
    /// run, when this pane's shell is started.
    pub history_at_once: bool,
    /// Whether the shell is started so that it says where its prompts and commands are (see `shellint`).
    pub shell_integration: bool,
    /// Whether the pane shows what a shell that says where its commands are makes of them: a strip with a tick at each
    /// block and its chips (`command_blocks` of the config). The jumps and the selections of a block work either way.
    pub command_blocks: bool,
    /// Whether historical multi-line prompts are collapsed into a compact single-line header (`transient_prompts` of the config).
    pub transient_prompts: bool,
    /// Whether a command that ran long and is over is news (`notify_commands` of the config).
    pub notify_commands: bool,
    /// How long it has to have run: the number of the Notifications page (`finished_after`), which is the one number for a command that
    /// ends; none while that is Off.
    pub told_after: Option<Duration>,
    /// The shell has said a command was over: what it said is then the word on how long a command took, and the foreground
    /// program's change that says the same is not told again.
    commands_heard: bool,
    /// How many command lines of its own the shell has said are over (`command_done`), each once: a mark that closes a line that began, before the program in front came in front of the shell
    /// (`began_inside_the_program`). A program that the next line begins again has the name of the first and need never be seen leaving the shell at a look of the server, so `in_front_since` cannot tell
    /// the two runs apart; this can. It counts only what the shell said, and never what a program prints, titles or says of its state, nor the lines of a shell that the program runs inside itself, so it
    /// stands still for as long as one program runs.
    commands_ended: u32,
    /// When the last line that `commands_ended` counted ended, by the clock of the marks (`marks::now`); zero before the first.
    line_ended_at: u64,
    /// The blocks that are folded to their first and last rows (`cmdblocks::OutputLens::Long`), each as `Block::started`, which
    /// outlasts a scroll, a reflow and the history being let go of. Only what the person asked to fold is in it, and the oldest goes
    /// when there are more than `MOST_FOLDS`. The grid keeps every row of a folded block: a fold changes which rows the pane shows.
    folds: Vec<u64>,
    /// Where the pane was when the last fold took it to the foot (`FoldReturn`), for the unfold that gives it back.
    fold_return: Option<FoldReturn>,
    /// Whether the program is started as a terminal that speaks the Tern Surface Protocol (see `tsp`), which the server
    /// answers for it.
    pub tsp: bool,
    /// Whether native TSP node cards (`TaskRun`, `Subtask`, `ToolRun`, `Thinking`, `Plan`, `Compact`) are drawn on the pane's
    /// terminal view when the pane has active TSP nodes.
    pub tsp_cards: bool,
    /// Structured Tern Surface Protocol session state (`OSC 7770` nodes, active ask, cancel step).
    tsp_session: crate::tsp::Session,
    /// The pane this one takes the place of, whose saved lines the server shows above the shell (see `scrollsave`).
    pub revive: Option<u32>,
    /// The Ask dialog the program has open over that protocol, for the view to draw.
    pub ask: Option<crate::tsp::Ask>,
    /// The document the program describes over that protocol, as the server told it (`Incoming::Surface`), for the view that
    /// draws it. Empty when the program has none open, and for a window that did not ask for it (`tsp_native`).
    pub tsp_doc: crate::tsp::Doc,
    /// How far the program says it has got (`OSC 9;4`, `progress.rs`): its last word, until it takes it back, it ends, or it has said nothing
    /// for `progress::STALE`. Nothing for a program that never says it.
    progress: crate::progress::Held,
    /// What looks at the pane again while something is held, though the program says nothing (`keep_progress_time`).
    progress_time: Option<Task<()>>,
    pub palette: TermPalette,

    /// Set by the program with an escape sequence.
    pub title: Option<String>,
    /// Name of the program in the foreground, and where it is.
    pub process: Option<String>,
    pub cwd: Option<PathBuf>,
    /// The folder this pane was asked to start in (`spawn`), as it was asked. `cwd` follows where the pane's shell is seen to stand, and a pane whose folder is no folder is started
    /// where the server is (`pty::spawn` leaves such a folder out), so this alone still says which folder a Thread was meant to work in when its program ends before it says a word
    /// (`chat_states::asked_folder_gone`).
    pub asked_in: Option<PathBuf>,
    pub exited: Option<i32>,
    /// The session server went away.
    pub lost: bool,
    /// The connection to the session server broke, and is being picked up
    /// again.
    pub reconnecting: bool,
    /// When the break that is being picked up began, on the clock of the window's waits (`widgets::now`): the seconds that the Thread says it has been reconnecting (`reconnecting_for`).
    reconnect_began: Option<Instant>,
    /// The break that was mended last, as the window's clock saw it: when it began and when the link came back. Its word stays a moment after the link is back (`link_pill`,
    /// `wait_ladder::word_stands`), so that a link that is back at once is no word that flashes.
    reconnect_mended: Option<(Instant, Instant)>,
    /// What draws the pane again when the word of a break is due and when its hold is over: the pane is not told of the clock by anything else.
    _link_timer: Option<Task<()>>,
    pub bell: Option<Instant>,
    /// What an agent in the pane last said about itself.
    pub status: Option<PaneStatus>,
    /// The TCP ports that the programs in the pane listen on, sorted: what the session server found (see `facts`).
    pub ports: Vec<u16>,
    /// What `cursio acp` in the pane says of its conversation, as it is told
    /// (see `chat`): `None` when no such program runs there.
    chat: Option<ChatLog>,
    closed_switch: bool,
    /// The note of a switch of agent that this Thread was saved with (`SavedAgent.seam`), until its log is made: the log is made when the
    /// agent first speaks, and takes the note then (`ChatLog::seam`). It is set where a pane is made for a Thread that went on with another agent: a
    /// window that is opened again, a tab that is brought back (`ClosedTab::seam`) and the switch between the Thread and the agent's own screen,
    /// whose pane keeps it for the Thread that comes back (`carry_on::seam_of_terminal`). Nothing else sets it.
    pub pending_seam: Option<String>,
    /// The messages that waited in the strip of the Thread that this pane takes the place of, for an agent that did not come up (the words of each
    /// and its files), until this pane's Thread is made: the view takes them when it has been made (`ChatView::adopt_pending_words`) and they go when
    /// its agent is up. They are set where a Thread is begun again in the place of one: `Try again`, `Resume Thread` and `Continue in a copy`
    /// (build81_thread_ready_start, `b7`). Nothing else sets it.
    pub pending_words: Vec<crate::chat_ui::held::Held>,
    /// This pane's Thread is the Thread of an agent whose turn was cut: an omp that died in the middle of one and was opened again with `Resume Thread`, or any agent whose
    /// Thread was in a turn when a restart cut it and was carried on (`restart_cut`, `SavedAgent::in_turn`). The Thread offers `Continue where it stopped`
    /// (`chat_ui/continue_where.rs`) until something is said in it, and the press sends plain words (omp: `Continue where you stopped.`, `build156_when_things_go_away`, D5; not
    /// its `/retry`, which runs again a failed turn only; every other agent: `continue`). Set by `Workspace::resume_thread_here` and by the carry-on of a restart, and by nothing
    /// else; `ChatView::sync` puts it down when a turn runs.
    pub continue_offer: bool,
    /// The offer stands because a restart cut the turn (`carry_on`), and not because the agent's program died: the strip says so, in the words of the cause, and it is made for
    /// every agent, one that does not tell its earlier rows as well.
    pub restart_cut: bool,
    /// The window's own first message to the agent of this pane (the pointer to the brief of a switch of agent, `Workspace::replace_chat_in_pane`) has
    /// not gone yet. What a person said while the agent started waits for it, so that the agent reads the brief before the words that follow it
    /// (`ChatView::flush_held`). It is set where that message is waited for and cleared where it went or was given up (`say_files_when_up`).
    pub pointer_waits: bool,
    /// The options that the person had picked (the model, the level of effort, the mode) are still to be asked of this Thread's agent, which came back from its own screen or
    /// is a fork (`Workspace::carry_options_into`). What a person says meanwhile waits for them, so that the first turn runs as the person set it up and not at the agent's own
    /// defaults (`ChatView::flush_held`). It is set where the asking begins and cleared where nothing is left to ask, the Thread is over or the asking was given up.
    pub picks_wait: bool,
    /// What the Thread keeps of itself when it goes on with another agent: its one title, the rows above the agent's own session, the pointer that
    /// waits for the person's first words (`across`, `fix176_thread_across_agents`).
    across: across::Across,
    /// The messages that were said to the agent and that the line has not yet told the server read, and the ones that it told went wrong (`sends`).
    sends: sends::Sends,
    /// What a spoken conversation takes from this pane (`voice_tap`).
    tap: voice_tap::Tap,
    /// What this window knows of who tells it the conversation: whether
    /// the program speaks, and whether what was heard is all of it (the
    /// program keeps it, and says it again when it is asked).
    chat_hearing: chat::Hearing,
    thread_identity: thread_session::Identity,
    /// Since when it has been so.
    status_since: Option<Instant>,
    /// The agent was already as it is when this window took the pane up (Cursio was started again, or the computer was found again) and no change of its state has been heard since:
    /// `status_since` is then only the moment the window came to know it, and no time that is counted from it is the agent's (`status_found`).
    status_found: bool,
    /// When the agent last said anything that changed what is shown of it (a step that began or ended counts), for the words
    /// that are only true for a while (`activity::LAPSE`).
    status_heard: Option<Instant>,
    /// How many times the agent said something that changed what is shown of it: a number that is another when it did.
    status_told: u64,
    /// The last word the user has moved on from, by answering in the pane.
    settled: u64,
    /// The session the agent in the pane says it is in (see `PaneStatus`). It is kept when the user moves on from
    /// what the agent said, and gone when the agent says it has no session, or is not there.
    agent_session: Option<String>,
    /// The name the agent in the pane gave itself in its hooks (see `PaneStatus.agent`), kept when the user moves on from
    /// what the agent said, and gone when the agent says it has ended.
    agent_name: Option<String>,
    /// What the agent in the pane says its last turn ran at, with the pick that the Thread had when it said so (`hear_ran`).
    ran: Option<crate::chat_options::Ran>,
    /// The session that the agent in the pane was started to go back to: known before the agent has said anything (its
    /// hooks speak with the first thing that is asked). Gone with the program.
    resumed_from: Option<String>,
    /// Whose work the pane is, where the window knows it before the Thread is made (an assistant and the Project it works in): the Thread keeps its words under keys that carry it
    /// (`ChatView::current_draft_keys`), so that a pane that is given the number of this one after a restart does not find them.
    draft_scope: Option<String>,
    /// Set only by delegation. A native session id alone cannot establish task ownership.
    pub(crate) assistant_worker: Option<crate::assistant_tasks::id::OperationId>,
    /// Session ids known to assistants when this Thread opened, including retired bindings.
    /// The provider may announce its id after the first frame.
    assistant_sessions: std::collections::HashSet<String>,
    assistant_store_unavailable: bool,
    /// The command that starts a fresh conversation of the agent in this pane, when the pane was started as a chat.
    chat_command: Option<String>,
    /// Same-server attachment only. Never use a layout line to spawn a process.
    pub(crate) attached_thread: Option<(String, String, String)>,
    /// The command line that was given to `spawn` when the pane was made, before it is sent to the server.
    initial_command: Option<String>,
    /// Held back from starting on the server until its stagger turn comes (`workspace/carry_on`).
    hold_launch: bool,
    /// The shell of a pane that no one is looking at, made again after the server was replaced: it is started when the pane is drawn, when its tab comes to the front, or when its turn comes in the slow line
    /// that starts the rest (`workspace/lazy_shells`), and not with the window, where two hundred of them at once were the first seconds of the app.
    lazy_launch: bool,
    /// The hold is the wait for an agent to say which conversation the screen it came from was in (`finds_the_conversation`): the Thread says that it looks while it lasts.
    finding: bool,
    /// The agent was asked which conversation the screen was in and did not say (it ended, or the time ran out): see `lookup_unanswered`.
    unanswered: bool,
    /// Until when the initial `"Resuming"` status is kept while the agent starts up and before its first hook or `Hello`.
    resuming_until: Option<Instant>,
    /// When something a person does (a key, a paste, a click, the wheel) last went from this window into the program, as the server takes it
    /// (`server::window_write`, which is what begins its `HUMAN_TYPING_COOLDOWN`); none until one did. The loop of a pull request asks it
    /// (`typed_since`) before it types a line into an agent's own screen.
    typed_at: std::cell::Cell<Option<Instant>>,
    /// The window shows the pane as it was and not as it is (`replay`): what a person types is not sent, for it would answer a screen that is not the live one.
    replaying: std::cell::Cell<bool>,
    /// When a Return last went from this window into the program (`sends_a_line`: a line was sent, which words typed into its box, a click and the wheel do not do); none
    /// until one did. A Thread that finds no earlier session for a screen says so only for a screen that sent a line (`sent_into_program`).
    sent_at: std::cell::Cell<Option<Instant>>,
    /// When a screen agent was started to resume `(agent_label, session)` after a restart, kept until the agent reports its
    /// session or exits so that a session the agent says is gone leaves a quiet selectable line in the shell.
    carry_on_pending: Option<(String, String)>,
    /// The record that a Thread, which a restart is bringing back, was made from, kept until the Thread says it is up or its program is gone. A layout written meanwhile names the Thread
    /// by it: before its program has spoken the pane looks like any screen with an agent in it, and saved as one it came back as a plain shell (or as the agent's own screen) from a window
    /// that was cut short in those seconds (`carry_on::saved_agent_held_in`).
    starting_record: Option<crate::config::SavedAgent>,
    /// The line that the agent of this pane was started with before a restart brought it back with some of its words left out (`restart_words::Rule`), whole. The layout that is written
    /// next keeps this line and not the shorter one that the pane was started with, so that the words that this restart left out are still there for the next, under whatever rule
    /// the person has by then (`carry_on::saved_agent_held_in`).
    record_line: Option<String>,
    /// A quiet selectable line to keep in the terminal screen after `revive` replays saved scrollback.
    quiet_note: Option<String>,
    /// The conversation here began anew where the one it was switched from could not be found (see `begins_anew`). Gone with the
    /// program.
    began_anew: bool,
    /// Why the earlier messages did not come along where this conversation began anew, as the switch found it out (`Why`): said where `began_anew` is (`says_why_anew`), and read by
    /// `why_anew` for the line that the Thread says (`chat_states::anew_because`). Gone with the program.
    anew_why: Option<crate::switch_timeline::Why>,
    /// The session whose kept title was last looked for (`thread_titles`): a Thread asks once for each session it comes to, and what the agent
    /// says after that is the agent's.
    title_tried: Option<String>,
    /// When the program that is in the foreground started, if it is not the
    /// shell.
    running_since: Option<Instant>,
    /// When the program in the foreground came in front, if it is not the shell: the moment it came in front of the shell, and for a program that came in front of another with no prompt between
    /// (`a; b`, `a && b`) the moment that the server first said its name, since no shell was in front to begin it and `running_since` stays as the first program began it. What a start is told by
    /// (`program_started`).
    in_front_since: Option<Instant>,
    /// The number that the server last said the program in front of the pane is (`Reply::Info::front`): another each time another program takes the front, though it has the name of the one before it and no
    /// shell was seen between. Zero until the server says one, and for as long as it says none (a server from before does not).
    front_run: u32,
    /// How many times that number was heard to become another one after the first was heard (`hear_front`): the first is only what the next is compared with. A program that is begun again at once under the
    /// same name, with no shell seen between and no mark of its line, leaves `in_front_since` and `commands_ended` as they were, and this is what tells it from the run before it.
    front_swaps: u32,
    /// Whether a person in this window typed the line that began the program in front: a Return went from here into the shell within `TYPED_BEFORE` before the program came in front of it
    /// (`apply_process`). A program that the window started with its own line (`Spawn::input`), that another agent started, or that was in front before this window took the pane was
    /// typed by nobody here. Gone with the program. The Terminal pane offers the agent's Thread only for a start that a person typed (`Workspace::thread_offered`).
    typed_start: bool,
    /// When the program in the foreground is KNOWN to have begun, where that is earlier than the window found it: the layout that a window is closed with says when its screen
    /// began (`SavedAgent::began_at`), and the window that opens it again attaches to the program, or starts it again at the same session, and would take its own finding of it for
    /// its start, so that what the person picked on the screen before the close was older than it and was never read. `program_began` is the earlier of the two.
    began_known: Option<std::time::SystemTime>,
    /// The ink of the screen at the moment a program that is no shell came in front (`ink_of`): the shell's prompt and the line that was typed
    /// to start it. A program has drawn when the screen holds other ink than that (`drew_since_program_began`).
    screen_at_program: Option<u64>,
    /// When the window began to read the last of the session this Thread goes back to from the agent's file, until it has the rows or has found
    /// there are none (`expect_preview`, `show_preview`): the wait of the Thread is not drawn for the first moments of it (`preview_pending`).
    preview_wait: Option<Instant>,
    /// Display only, for a replacement whose adapter cannot replay the conversation.
    pub(crate) return_history: Option<(String, Vec<chat::PreviewRow>)>,
    /// When the program printed, to tell that it has stopped.
    activity: Activity,
    /// When this terminal began to be watched.
    born: Instant,
    /// When the start of the agent began, on the clock the window's animations and waits are counted on (`widgets::now`, which a script can move): the pane's
    /// making, and again each time the Thread is begun anew in it (`hear_chat` reads `ChatLog::is_starting` flip on). It is the age of a start while the agent is
    /// not up (`start_age`, `quiet_start`). `born` is the real clock's and is for the silence of a program.
    start_began: Instant,
    /// The shell that starts the agent of this pane was still starting when the wait for it ended, which the server notes (`Stage::ShellSlow`) and the window reads
    /// while the start goes on (`slow_shell`): the card of the start says why the agent takes long. Each start of the agent begins without it.
    slow_shell: bool,
    /// What the start of the agent of this pane waits for now, by the last stage that the programs of the pane noted (`Stage::awaiting`, read by the window while the start goes on):
    /// the line of the start names it once its count has begun. None where nothing is known of it (a pane of another computer, whose notes are not on this one) and once the agent is up.
    awaiting: Option<crate::switch_timeline::Awaiting>,

    cols: u16,
    rows: u16,
    cell_w: f32,
    cell_h: f32,
    /// The size the server was last told.
    sent: Option<(u16, u16, u16, u16)>,
    /// A size that the pane has taken and the server has not been told, while the setting holds it back (`smooth_resize`, b3500).
    settle: crate::resize_settle::Settle,
    /// Whether the server is told only a size that stood still for a moment (`terminal.smooth_resize`): the copy of the screen that the window shows follows every frame either way.
    smooth_resize: bool,
    /// Whether the window holds the size back from the program while the pane's edge is on a move that the window makes itself (`hold_size`): the copy of the screen follows every frame, nothing is told.
    size_held: bool,
    sync_until: Option<Instant>,
    _sync_timer: Option<Task<()>>,
    /// Starts the shell of a pane nobody has looked at yet.
    _grace: Option<Task<()>>,
    _pump: Task<()>,
    /// How the program behind the conversation ended, when it did and the pane went on (see `thread_ended`): the conversation stays, and
    /// says so. A Thread that is started again is a new pane in this one's place, with a new conversation of its own.
    ended: Option<Ended>,
    /// What the shell said of the command whose end `ended` is, kept for the end to be judged again (`set_programs_there`).
    ended_shell_exit: Option<i32>,
    /// Whether `ended` was judged before the window had heard where the program of the Thread is: the end is then judged again each time it is asked for (`ended`) until it has.
    ended_unsure: bool,
    /// Which programs the Computer that this pane is on said it has (`set_programs_there`): the program of a Thread that ends is looked for among them, as it is there that it ran. None where
    /// the pane is on this Mac, and where the Computer has not said: this Mac's programs judge, as they did before.
    programs_there: Option<std::collections::HashSet<String>>,
    /// Whether a program in this pane has told a conversation at all: a pane that was started to run one and never heard of it has none
    /// to keep, and one that dropped its conversation on purpose (a session that is gone) is not given a new one.
    heard_chat: bool,
    /// The last thing the server said of this pane's own trouble (`Incoming::Problem`: `cannot start /bin/zsh: ...`), kept for a Thread whose pane ends before its program speaks, which says
    /// why it could not be started (`thread_not_started`).
    last_problem: Option<String>,
    /// Whether the program in the pane waits for a password: the server says the line is read with the echo off (`Reply::Info`'s
    /// `password`), which is what `sudo`, `ssh` and `read -s` do. It is what Secure Keyboard Entry follows (`secure_input.rs`).
    pub waits_for_password: bool,
    /// What was typed on a pane of another computer that its host has not printed yet, shown at once (`echo_ahead`, the setting
    /// `remote_echo`). It is the pane's own guess: nothing in it is sent, kept or believed against the screen.
    ahead: std::cell::RefCell<crate::echo_ahead::Ahead>,
    /// What was typed into a pane whose login shell has not been asked for yet (`Link::Waiting`: a restored pane, or a new one that is not laid
    /// out yet), kept to be sent once with the start (`launch`) and then gone (`b510`). Only a pane that will run the login shell keeps anything
    /// (`holds_typing`): a pane that starts an agent or another program is sent nothing, as it always was.
    held_input: std::cell::RefCell<Vec<u8>>,
    /// What is typed into a pane whose agent was let go of (`hold_typing_for_wake`), kept in order for the agent's prompt, and the mark that the pane is in that state: the first key of
    /// a person who comes back to it wakes the agent, and the keys go in behind the line that brings it back, not into the shell it left. None: typing goes out as it always did.
    wake_hold: std::cell::RefCell<Option<Vec<u8>>>,
    /// What `launch` handed to the session out of `held_input`, one entry for each start (a test reads it: a pane starts once).
    #[cfg(test)]
    handed_on: std::cell::RefCell<Vec<Vec<u8>>>,
    /// What the pane was asked to send, one entry for each call of `write` (a test reads it: a window's session is a closed stand-in that keeps nothing).
    #[cfg(test)]
    written: std::cell::RefCell<Vec<Vec<u8>>>,
    /// The layout says that this pane was a Thread whose program had spoken: when the server tells that the conversation is on and the program is in front, the program is asked to say
    /// all of it again at once, and not at its next beat (`early::asks_again_now`).
    asks_when_told: bool,
    /// The wait for the server's picture of a pane of another Computer has lasted `LOADING_AFTER` (`attach` starts the clock): the pane says that it
    /// is loading until the picture comes (`loading_from`, `t5` of `build97_p3_threads_browser_computers`). It is the timer that says it, so that a
    /// window that is driven by a test clock sees what a person sees.
    loading_due: bool,
    _loading_timer: Option<Task<()>>,
    /// What this window knows of the pane being held by another window at another size (`cede`, build108 t4).
    cede: crate::cede::Cede,
    /// The program and its words that this pane is asked to run in place of the login shell (`terminal_command`, build104 t5): none is the login
    /// shell. It is sent once, with the request that starts the pane, and kept to be read.
    pub program: Option<Vec<String>>,
    /// The folders that the line which started this pane gave it besides its own (`--add-dir`, written by `Add folder…`): read back from that line when the pane is made, so that the head and the tip of the
    /// Thread's path can name them (`given_folders.rs`). They are the pane's own and no other's: a Thread that begins after it is given none unless the person adds more.
    pub given_folders: Vec<PathBuf>,
    /// The ids of the folders of its Project that the Thread in this pane was asked to work in besides its own (`--project-folder` on the line that started it, `project_folders::start`): none for a Thread that
    /// was begun without any. What the agent was GIVEN is what its engine told (`project_folders_told`), never this.
    pub project_folders: Vec<String>,
    /// Whether the title that the program set names the pane (`shell`, the usual) or the running program and its folder do (`generated`):
    /// the config's `tab_title`, handed to the pane when it is made and again when the settings change.
    pub tab_title: crate::config::TabTitle,
}

impl Terminal {
    /// A new shell, to be started as soon as the pane knows its size.
    pub fn spawn(
        session: &Session,
        id: u32,
        cwd: Option<PathBuf>,
        input: Option<String>,
        scrollback: usize,
        palette: TermPalette,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial = cwd.clone();
        let mut this = Terminal::build(session, id, 80, 24, scrollback, palette, cx);
        this.cwd = initial;
        this.asked_in = cwd.clone();
        this.chat_command = input.as_deref().and_then(crate::agents::fresh_chat_command);
        this.initial_command = input.clone();
        this.link = Link::Waiting { cwd, input };
        // A pane on screen learns its size within a frame. One that is never
        // painted (a tab in the background, a window that is hidden) must not
        // stay dead for it: it starts at a default size, and grows into its
        // place when it is first seen.
        this._grace = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = this.update(cx, |this, _| this.launch());
        }));
        this
    }

    /// A pane the server is already running: its screen is sent over.
    pub fn attach(
        session: &Session,
        info: &crate::wire::PaneInfo,
        palette: TermPalette,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Terminal::build(
            session,
            info.id,
            info.cols,
            info.rows,
            info.scrollback,
            palette,
            cx,
        );
        this.process = Some(info.process.clone());
        this.status = info.status.clone();
        this.ports = info.ports.clone();
        this.agent_session = info.status.as_ref().and_then(|status| status.session.clone());
        this.agent_name = info.status.as_ref().and_then(|status| status.agent.clone());
        this.status_since = info.status.is_some().then(Instant::now);
        this.status_found = info.status.is_some();
        this.status_heard = this.status_since;
        this.running_since = (!is_shell(&info.process)).then(Instant::now);
        this.in_front_since = this.running_since;
        this.screen_at_program = this.running_since.map(|_| this.screen_ink());
        this.cwd = info.cwd.clone().map(PathBuf::from);
        session.request(&Request::Attach {
            pane: info.id,
            cols: 0,
            rows: 0,
            cell_w: 0,
            cell_h: 0,
        });
        this.link = Link::Live;
        crate::start_log::note("pane_attach", info.id);
        // The server's picture of a pane of another Computer can be long in coming (a history over a slow line is one frame), and the pane is blank
        // until it is whole: after `LOADING_AFTER` it says where it is waiting for. A pane of this Mac has nothing to say (`machine_name`).
        if session.machine_name().is_some() {
            this._loading_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LOADING_AFTER).await;
                let _ = this.update(cx, |this, cx| {
                    this.loading_due = true;
                    cx.notify();
                });
            }));
        }
        this
    }

    /// The name of the Computer that this pane's first screen is being fetched from, when the wait has gone on for `LOADING_AFTER` and the
    /// picture has not come (`Sink::has_first_screen`): `Loading from NAME` is what the pane says (`TerminalView::loading_line`). Nothing for a pane
    /// of this Mac, for a pane that was started here and not attached, while the line is down or being picked up again (the pane's own banner
    /// says that), for a program that has ended, and for good once the first screen is in.
    pub fn loading_from(&self) -> Option<String> {
        if !self.loading_due || self.sink.has_first_screen() || self.lost || self.reconnecting || self.exited.is_some() {
            return None;
        }
        self.session.machine_name()
    }

    /// The Computer whose session server holds this pane, when it is not this Mac. A pane's number is its server's: every server numbers its panes from 1, so pane 7 of one Computer
    /// and pane 7 of this Mac are two panes, and whatever the window keeps under a pane's number (the words of a Thread's field, the bar of a shell, the place that a pane's history was scrolled
    /// to when it was let go of) is kept under the Computer's name as well. This is what the pane was made on, so it is known before the window has said anything of the pane.
    pub fn computer(&self) -> Option<String> {
        self.session.machine_name()
    }

    /// The server's picture of the pane comes, as a test says it: `bytes` are what the screen holds (`Sink::restore_for_test`).
    #[cfg(test)]
    pub fn first_screen_for_test(&self, bytes: &[u8]) {
        self.sink.restore_for_test(self.cols, self.rows, bytes);
    }

    fn build(
        session: &Session,
        id: u32,
        cols: u16,
        rows: u16,
        scrollback: usize,
        palette: TermPalette,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tx, mut rx) = unbounded();
        let inbox = Arc::new(std::sync::Mutex::new(Vec::new()));
        let wake_pending = Arc::new(AtomicBool::new(false));
        let proxy = Proxy::buffered(tx, inbox.clone(), wake_pending.clone());
        let term = Term::new(
            emulator(crate::osc::rows_kept(scrollback, cols as usize)),
            &GridSize {
                cols: cols as usize,
                rows: rows as usize,
            },
            proxy.clone(),
        );
        let term = Arc::new(FairMutex::new(term));
        let sink = Sink::new(term.clone(), proxy);
        sink.keeps(scrollback);
        let images = sink.images.clone();
        session.register(id, sink.clone());

        let pump = cx.spawn(async move |this, cx| {
            'pump: while rx.next().await.is_some() {
                // A burst of output arrives as many small reads. Waiting a
                // moment folds them into one redraw.
                let Ok(fold) = this.update(cx, |this, _| this.pump_fold()) else { break 'pump };
                cx.background_executor().timer(fold).await;
                while rx.try_recv().is_ok() {}
                // What came is taken in slices of a few milliseconds, with the window's own work (a frame, a key, what another pane heard) between them: a
                // saved Thread told again from its first row comes as one burst, and was applied in one go.
                loop {
                    match this.update(cx, |this, cx| this.flush_incoming_within(INBOX_SLICE, cx)) {
                        Ok(true) => cx.background_executor().timer(INBOX_REST).await,
                        Ok(false) => break,
                        Err(_) => break 'pump,
                    }
                }
            }
        });

        // The pictures that the pane drew are in the window's atlas until they are let go of (`App::drop_image`), and the store that holds them goes with the pane: every one of them is given
        // back when the pane is closed, as the ones that left the store were (`ImageStore::retire`). The window may be in the middle of an update that took it out of the app's list, where
        // its atlas cannot be reached, so they are let go of when that update has ended.
        let drawn = images.clone();
        cx.on_release(move |_: &mut Terminal, cx| {
            let given_back = {
                let mut store = drawn.lock().unwrap_or_else(|e| e.into_inner());
                store.clear();
                store.take_retired()
            };
            cx.defer(move |cx| {
                for image in given_back {
                    cx.drop_image(image, None);
                }
            });
        })
        .detach();

        Terminal {
            term,
            images,
            session: session.clone(),
            id,
            sink,
            inbox,
            rest: VecDeque::new(),
            spare: Vec::new(),
            link: Link::Live,
            wake_pending,
            scrollback,
            light: false,
            excerpt_wait: None,
            excerpt_shown: None,
            in_front: true,
            aside: false,
            told_output_at: None,
            output_withheld: false,
            history_at_once: true,
            shell_integration: true,
            command_blocks: true,
            transient_prompts: crate::config::Config::load().0.terminal.transient_prompts,
            notify_commands: false,
            told_after: Some(COMMAND_TOLD_AFTER),
            commands_heard: false,
            commands_ended: 0,
            line_ended_at: 0,
            folds: Vec::new(),
            fold_return: None,
            tsp: false,
            tsp_cards: true,
            tsp_session: crate::tsp::Session::default(),
            revive: None,
            ask: None,
            tsp_doc: crate::tsp::Doc::default(),
            progress: crate::progress::Held::default(),
            progress_time: None,
            palette,
            title: None,
            process: None,
            cwd: None,
            exited: None,
            lost: false,
            reconnecting: false,
            reconnect_began: None,
            reconnect_mended: None,
            _link_timer: None,
            bell: None,
            status: None,
            ports: Vec::new(),
            chat: None,
            closed_switch: false,
            pending_seam: None,
            pending_words: Vec::new(),
            continue_offer: false,
            restart_cut: false,
            pointer_waits: false,
            picks_wait: false,
            across: across::Across::default(),
            sends: sends::Sends::default(),
            tap: voice_tap::Tap::default(),
            chat_hearing: chat::Hearing::default(),
            thread_identity: thread_session::Identity::default(),
            status_since: None,
            status_found: false,
            status_heard: None,
            status_told: 0,
            settled: 0,
            agent_session: None,
            agent_name: None,
            ran: None,
            resumed_from: None,
            draft_scope: None,
            assistant_worker: None,
            assistant_sessions: Default::default(),
            assistant_store_unavailable: false,
            chat_command: None,
            attached_thread: None,
            initial_command: None,
            hold_launch: false,
            lazy_launch: false,
            finding: false,
            unanswered: false,
            resuming_until: None,
            typed_at: std::cell::Cell::new(None),
            replaying: std::cell::Cell::new(false),
            sent_at: std::cell::Cell::new(None),
            carry_on_pending: None,
            starting_record: None,
            record_line: None,
            quiet_note: None,
            began_anew: false,
            anew_why: None,
            title_tried: None,
            running_since: None,
            in_front_since: None,
            front_run: 0,
            front_swaps: 0,
            typed_start: false,
            began_known: None,
            screen_at_program: None,
            preview_wait: None,
            return_history: None,
            activity: Activity::default(),
            born: Instant::now(),
            start_began: crate::widgets::now(),
            slow_shell: false,
            awaiting: None,
            cols,
            rows,
            cell_w: 8.0,
            cell_h: 16.0,
            sent: None,
            settle: Default::default(),
            smooth_resize: false,
            size_held: false,
            sync_until: None,
            _sync_timer: None,
            _grace: None,
            _pump: pump,
            ended: None,
            ended_shell_exit: None,
            ended_unsure: false,
            programs_there: None,
            heard_chat: false,
            last_problem: None,
            asked_in: None,
            waits_for_password: false,
            ahead: Default::default(),
            held_input: Default::default(),
            wake_hold: Default::default(),
            #[cfg(test)]
            handed_on: Default::default(),
            #[cfg(test)]
            written: Default::default(),
            asks_when_told: false,
            loading_due: false,
            _loading_timer: None,
            cede: Default::default(),
            program: None,
            given_folders: Vec::new(),
            project_folders: Vec::new(),
            tab_title: crate::config::TabTitle::default(),
        }
    }

    /// Ends the program for good. Dropping the terminal only lets go of it.
    pub fn close(&self) {
        self.session.request(&Request::Close { pane: self.id });
    }

    /// What this window knows of the pane as it holds it, said as a server says a pane: its number, the size it is laid out at, how much history it keeps, the program in front
    /// and the folder. None of what was said in it. A tab that is closed keeps it (`ClosedTab::kept`) for the window to hold the same pane again (`attach_pane`, `workspace::closed_kept`).
    pub fn held(&self) -> crate::wire::PaneInfo {
        crate::wire::PaneInfo {
            cols: self.cols,
            rows: self.rows,
            scrollback: self.scrollback,
            process: self.process.clone().unwrap_or_default(),
            cwd: self.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()),
            ..crate::wire::PaneInfo::bare(self.id)
        }
    }

    /// The pane's identifier on the session server.
    pub fn pane_id(&self) -> u32 {
        self.id
    }

    fn handle_events(&mut self, events: Vec<Incoming>, cx: &mut Context<Self>) {
        // A batch of nothing but titles that the pane had already (a shell says its title at every prompt, an agent at every turn) is no news: the window has nothing to
        // read and nothing to draw for it, so it is not told (`TerminalEvent::Title`) and the pane is not asked to be drawn again.
        let titles_only = !events.is_empty() && events.iter().all(|event| matches!(event, Incoming::Pty(PtyEvent::Title(_) | PtyEvent::ResetTitle)));
        let mut title_news = false;
        let mut belled = false;
        // A batch of nothing but what the program of a Thread says of its conversation, all of which `hear_chat` let go of, is no news either: the heartbeat that it tells once a second whatever it does (`Event::Beat`)
        // and a line that is no event of ours change nothing that the window reads or draws. A Thread at rest hears nothing else, so it was asked to be drawn again, and its state was made again, a second after a
        // second for each Thread there is: forty Threads were forty tellings a second of a window that was left alone.
        let mut chat_news = events.is_empty() || events.iter().any(|event| !matches!(event, Incoming::Chat(_)));
        // A batch of nothing but what the program printed, for a pane that nobody looks at: its screen is whole and in order whatever the window is told, and everything that is more than
        // the screen (a title, a bell, a notice, a question, a folder, a command that is over) comes in a batch of its own kind, which is told as ever. The window is told of the printing itself
        // once a second (`output_is_due`).
        let output_only = !self.in_front && !events.is_empty() && events.iter().all(|event| matches!(event, Incoming::Pty(PtyEvent::Wakeup)));
        for event in events {
            match event {
                Incoming::Pty(PtyEvent::Wakeup) => {
                    self.wake_pending.store(false, Ordering::Release);
                    self.activity.output(Instant::now());
                }
                Incoming::Pty(PtyEvent::Title(title)) => {
                    // A program sets the title, and it reaches the tab strip, the pane's head, the palette and the window's title: cleaned
                    // as a name a person types for a tab is (one line, nothing unseen, not a megabyte), and no title at all when nothing is left.
                    // A Thread that went on with another agent keeps the title it has (`across`): the new agent names the session after the pointer.
                    // The path of the shell itself, which a Windows console says until the shell says a title of its own, is no word that the program said. On Windows it is
                    // kept as it came, for `heading` calls the pane by the name that people know its program by and `program_path` is what resting on that name shows
                    // (`os_shell::profile`); on any other system nothing says such a title and, if one came, it is no title and the pane goes by its folder.
                    let title = crate::tabs::clean_title(&title);
                    #[cfg(not(windows))]
                    let title = title.filter(|title| !crate::tabs::is_program_path(title));
                    if self.takes_title(title.as_deref()) && self.title != title {
                        self.title = title;
                        self.settle_worn();
                        cx.emit(TerminalEvent::Title);
                        title_news = true;
                    }
                }
                Incoming::Pty(PtyEvent::ResetTitle) => {
                    if self.takes_title(None) && self.title.is_some() {
                        self.title = None;
                        cx.emit(TerminalEvent::Title);
                        title_news = true;
                    }
                }
                Incoming::Pty(PtyEvent::Bell) => {
                    // The rings of one stretch of output are one bell: the window looks at the pane once for the batch, and a second tell of it changes nothing it shows.
                    if !std::mem::replace(&mut belled, true) {
                        self.bell = Some(Instant::now());
                        self.activity.said();
                        cx.emit(TerminalEvent::Bell);
                    }
                }
                Incoming::Notice(notice) => {
                    self.activity.said();
                    cx.emit(TerminalEvent::Notice(notice));
                }
                Incoming::Chat(json) => chat_news |= self.hear_chat(&json, cx),
                Incoming::CommandDone(done) => self.command_done(done, cx),
                Incoming::Pty(PtyEvent::ClipboardStore(_, text)) => {
                    let focused = self.term.lock().is_focused;
                    if let Some(item) = clipboard_write(clipboard_setting(), focused, text) {
                        cx.write_to_clipboard(item);
                    }
                }
                // What a program asks of the terminal (its size, its colours,
                // the clipboard) is answered by the server, which is always
                // there; answering here too would answer twice.
                Incoming::Pty(_) => {}
                Incoming::Info { process, cwd, status, ports, password } => self.apply_info(process, cwd, status, ports, password, cx),
                Incoming::Ask(ask) => {
                    self.ask = ask;
                    cx.emit(TerminalEvent::Asked);
                }
                Incoming::TspEvent { line, event } => {
                    self.tsp_session.set_trusted(self.tsp);
                    if !self.allows_tsp_event(&event) {
                        continue;
                    }
                    let is_ask = matches!(event, crate::tsp::Event::Ask { .. } | crate::tsp::Event::AskClear { .. });
                    self.tsp_session.apply_at(event, line);
                    if is_ask {
                        self.ask = self.tsp_session.ask().cloned();
                        cx.emit(TerminalEvent::Asked);
                    }
                    cx.emit(TerminalEvent::Title);
                }
                Incoming::Surface(news) => {
                    let was = self.tsp_doc.is_open();
                    self.tsp_doc.apply_native(&news);
                    if was != self.tsp_doc.is_open() {
                        cx.emit(TerminalEvent::Surface);
                    }
                }
                Incoming::Exited(code) => {
                    self.exited = Some(code);
                    self.ask = None;
                    self.end_progress(cx);
                    let was = self.tsp_doc.is_open();
                    self.tsp_doc.clear();
                    self.tsp_session.clear();
                    if was {
                        cx.emit(TerminalEvent::Surface);
                    }
                    self.thread_not_started(code, cx);
                    cx.emit(TerminalEvent::Exited(code));
                }
                Incoming::Problem(message) => {
                    self.last_problem = Some(message.clone());
                    self.sink
                        .feed(format!("\r\n\x1b[31m{message}\x1b[0m\r\n").as_bytes());
                }
                Incoming::Reconnecting => {
                    let first = self.reconnect_began.is_none();
                    self.reconnecting = true;
                    // A try that fails and is made again is one break: the clock is of the first.
                    self.reconnect_began.get_or_insert_with(crate::widgets::now);
                    if first {
                        self.break_began(cx);
                    }
                }
                Incoming::Reconnected => {
                    self.reconnecting = false;
                    self.break_mended(cx);
                    self.reconnect_began = None;
                    self.lost = false;
                    // What the server was told about the size may have been
                    // said to nobody: say it again at the next paint.
                    self.sent = None;
                    // And what was known of another window holding the pane may be over.
                    self.cede.reset(self.sink.restores());
                    // So may what the conversation said: it is asked for again, if there is one.
                    if self.chat.as_ref().is_none_or(|log| !log.over) && self.chat_hearing.reconnected() {
                        if self.signing_in() {
                            // What reads the keys now is the sign-in, not the conversation's program: it is asked when it
                            // next speaks, which is when the sign-in is over.
                            self.chat_hearing.ask_when_it_speaks();
                        } else {
                            self.write(chat::input_command(&chat::Input::Resend).into_bytes());
                        }
                    }
                }
                Incoming::Lost => {
                    self.reconnecting = false;
                    self.reconnect_began = None;
                    self.lost = true;
                }
                Incoming::SyncUntil(until) => self.hold_until(until, cx),
                Incoming::Progress(said) => self.hear_progress(said, cx),
                Incoming::Ran(level) => self.hear_ran(level),
                Incoming::Attempt(attempt, outcome) => self.hear_attempt(attempt, outcome, cx),
                Incoming::Front(run) => self.hear_front(run),
            }
        }
        if (!titles_only || title_news) && chat_news {
            if !output_only || self.output_is_due() {
                self.output_withheld = false;
                cx.notify();
            } else {
                self.output_withheld = true;
            }
        }
    }

    /// Whether a pane out of sight, whose batch held nothing but what its program printed, is to ask to be drawn again for it now: the first time, and then once for each `OUT_OF_SIGHT_NOTICE`.
    fn output_is_due(&mut self) -> bool {
        let now = crate::widgets::now();
        if self.told_output_at.is_some_and(|at| now.saturating_duration_since(at) < OUT_OF_SIGHT_NOTICE) {
            return false;
        }
        self.told_output_at = Some(now);
        true
    }

    /// How long the pump waits for more of what the program prints before it takes a look: longer where the pane is in a window that has not the keyboard (`set_aside`).
    fn pump_fold(&self) -> Duration {
        if self.aside { PUMP_ASIDE_FOLD } else { PUMP_FOLD }
    }

    /// Tells the pane that it is in front in a window that can be seen but has not the keyboard, or that it is not: the window tells it with the standing of `set_in_front`. Such a pane takes in
    /// what its program prints as ever, but its pump looks at it at most thirty times a second (`PUMP_ASIDE_FOLD`), so it asks its window to draw for it no more often, and what it was last
    /// told is on its screen a fold later. A pane told that it is not aside goes back to the short fold at its next look.
    pub(crate) fn set_aside(&mut self, aside: bool) {
        self.aside = aside;
    }

    /// Tells the pane where it stands: in front, where a person looks at it, or out of sight, in a tab behind the one in front or in a window that cannot be seen (covered, minimised, on another
    /// Space, on a display that sleeps). A pane out of sight takes in what its program prints as ever, and
    /// asks to be drawn again for it once a second and not for each look (`handle_events`); the pane that comes to the front asks at once where something was printed after its last asking, for
    /// the views that read it were not told of each piece. One that printed nothing since asks for nothing: a Thread that was a shell behind is told that it stands in front without a draw.
    pub(crate) fn set_in_front(&mut self, in_front: bool, cx: &mut Context<Self>) {
        if self.in_front == in_front {
            return;
        }
        self.in_front = in_front;
        self.told_output_at = None;
        if in_front && std::mem::take(&mut self.output_withheld) {
            cx.notify();
        }
    }

    /// What the agent in the pane says its last turn ran at (`Reply::Ran`), kept with the pick that the Thread has now: a report belongs to its turn, and `chat_options::footer_ran`
    /// holds it against the pick that it was made under. None takes the report back (the turn said no level).
    pub(crate) fn hear_ran(&mut self, level: Option<String>) {
        let settings: &[crate::chat::Setting] = self.chat.as_ref().map_or(&[][..], |log| &log.settings[..]);
        self.ran = level.map(|level| crate::chat_options::Ran::heard(level, settings));
    }

    /// What the agent says its last turn ran at, with the pick that the Thread had when it said so (`hear_ran`).
    pub fn ran(&self) -> Option<&crate::chat_options::Ran> {
        self.ran.as_ref()
    }

    /// What `cursio acp` said of its conversation. What a newer program says
    /// that this does not know is let go of. It says whether there is news for the window: false for a line that is no event of ours and for one that the
    /// hearing lets go of (the heartbeat), which change nothing; true for all else, the first word of a Thread that was here before the window included.
    fn hear_chat(&mut self, json: &str, cx: &mut Context<Self>) -> bool {
        if self.closed_switch || self.chat.as_ref().is_some_and(|log| log.over) {
            return false;
        }
        let Ok(event) = serde_json::from_str::<chat::Event>(json) else {
            return false;
        };
        // A heartbeat is the program printing, as it was when it woke the pane (`Sink::feed` no longer wakes it for a heartbeat that comes alone, and the wake is what told the
        // clock of the program's output): a Thread whose agent is at work is not forgotten as interrupted while its program beats (`forget_stale`).
        if matches!(event, chat::Event::Beat) {
            self.activity.output(Instant::now());
        }
        let awake = self.chat.as_ref().is_some_and(|log| log.ready && !log.asleep && !log.waking);
        match thread_session::receive(&mut self.chat_hearing, &event, awake) {
            chat::Next::Skip => return false,
            // It was here before this window: it is asked to say all of it again. It has spoken all the same, and if it ends before it answers the pane is no start that
            // did not happen (`thread_not_started`).
            chat::Next::Ask => {
                self.heard_chat = true;
                self.starting_record = None;
                self.write(chat::input_command(&chat::Input::Resend).into_bytes());
                return true;
            }
            chat::Next::Take => {}
        }
        // Over clears the working clock. A later layout save must still
        // distinguish a broken turn from a Thread nobody spoke in.
        if matches!(event, chat::Event::Over) {
            self.thread_identity.interrupted = self.chat.as_ref().is_some_and(|log| log.working.is_some());
        }
        let current = self.chat.as_ref().filter(|log| match &event {
            chat::Event::Hello { who, cwd, .. } => log.who == *who && log.cwd == *cwd,
            _ => true,
        });
        self.thread_identity.hear(&event, current.and_then(|log| log.session.as_deref()));
        self.tap.hear(&event);
        // A Thread that rests and is told something that is not its beat is the one whose agent is never let go of for being quiet (`workspace::asleep_watch`): the log says what it was told, by the
        // kind of the telling and nothing of what it said.
        if log::log_enabled!(log::Level::Info) && self.chat.as_ref().is_some_and(|log| log.ready && !log.over && log.working.is_none()) && !matches!(event, chat::Event::Beat) {
            let kind = kind::of(&event);
            info!("thread of {}: told {kind} while it rested", self.chat.as_ref().map_or("", |log| log.who.as_str()));
        }
        self.heard_chat = true;
        // The Thread has spoken: what it is, is its own now, and the record that it was made from is no longer the one to save it by. This holds for a pane that made the log of its Thread
        // at once (`begin_thread_view`) as much as for one that makes it with its first word.
        self.starting_record = None;
        // A title that the agent says is kept with the session, and a new conversation has asked for no title yet.
        let titled = match &event {
            chat::Event::Titled { title } => title.clone(),
            _ => None,
        };
        if matches!(event, chat::Event::Reset) {
            self.title_tried = None;
        }
        let begins = self.chat.is_none();
        let was_signing_in = self.signing_in();
        // The person is back from the agent's own screen, where it was signed in: what that screen printed is read once, before the Thread is shown over it (`sign_in_refused`).
        if was_signing_in && matches!(event, chat::Event::Login { on: false }) {
            self.look_for_refusal();
        }
        let changes_identity = matches!(&event, chat::Event::Hello { .. } | chat::Event::Reset);
        let old_session = changes_identity
            .then(|| self.chat.as_ref().and_then(|chat| chat.session.clone()))
            .flatten();
        let old_who = changes_identity
            .then(|| self.chat.as_ref().map(|chat| chat.who.clone()))
            .flatten();
        let old_ready = self.chat.as_ref().is_some_and(|chat| chat.ready);
        // A replay can announce a ready session before the account declaration.
        // Notify the pane once when the missing owner becomes known, even if the session id stays put.
        let owner_arrived = old_ready && matches!(&event, chat::Event::Declared { .. })
            && self.chat.as_ref().is_some_and(|chat| chat.awaiting_declaration && !chat.over);
        let old_over = self.chat.as_ref().is_some_and(|chat| chat.over);
        let old_asleep = self.chat.as_ref().is_some_and(|chat| chat.asleep);
        let old_next_run = self.chat.as_ref().is_some_and(|chat| chat.next_run);
        let (reset, ready_in) = (
            matches!(event, chat::Event::Reset),
            match &event {
                chat::Event::Hello { ready: true, session: Some(session), .. } => Some(session.clone()),
                _ => None,
            },
        );
        let said_pointer = matches!(&event, chat::Event::User { text, queued: false, .. } if crate::handoff::split_pointer(text).is_some());
        // The Thread's own first message, for a Thread whose file does not say which sessions it carries (`Across::carried_unknown`).
        let first_words = match &event {
            chat::Event::User { text, queued: false, .. } if self.across.carried_unknown => Some(text.clone()),
            _ => None,
        };
        // A refusal takes back the quiet line of the change it refused, a cut of the rows takes the lines that stood after the cut, and the settings that the agent says can change the
        // words of the line at the end (`ChatLog::hold_run_note`): the file follows them (`b987`).
        let may_take_notes = matches!(&event, chat::Event::Note { bad: true, .. } | chat::Event::Truncated { .. } | chat::Event::Settings { .. });
        if self.chat.is_none() {
            let log = self.across.make_log(self.pending_seam.take());
            self.chat = Some(log);
            // The first thing a pane hears of a Thread begins its start, whatever the pane was before.
            self.start_began = crate::widgets::now();
            self.slow_shell = false;
            self.awaiting = None;
        }
        // A Thread that a window attached to is told `Reset`, `Hello` and only then its rows: the window's own notes of the session that a file holds wait for
        // them before the first one comes (`b987`).
        if let Some(session) = &ready_in {
            self.notes_for_hello(session);
            // A session that a Thread is in is said, whoever made it (a side's and a fork's too): the guess of a screen's session is for one that nobody said.
            crate::sessions::said(session);
        }
        // A replay owns the rows when present. A resume with no replay, or
        // a refusal, leaves the local transcript readable even after Reset.
        if self.return_history.is_some()
            && matches!(&event, chat::Event::Hello { ready: true, .. } | chat::Event::Note { bad: true, .. } | chat::Event::Over)
            && let Some((expected, rows)) = self.return_history.take()
            && let Some(log) = self.chat.as_mut()
            && log.session.as_ref() == Some(&expected)
            && !matches!(&event, chat::Event::Hello { session, .. } if session.as_ref() != Some(&expected))
            && !log.items.iter().any(|row| matches!(row, chat::Item::User { .. } | chat::Item::Said(_)))
        {
            log.apply(chat::Event::Preview { rows });
            log.apply(chat::Event::PreviewKept);
        }
        let was_starting = self.chat.as_ref().is_some_and(|chat| chat.is_starting());
        // What the agent says of its tool servers is the window's notice and no row of the Thread (`chat::asides`, build240, his A710).
        if let Some(aside) = chat::asides::of(&event) {
            // The names of omp's servers are also what its machinery is called in the lists of programs (b2652): the log keeps them and the note stays the window's.
            if let (chat::asides::Aside::Mounted(tools), Some(log)) = (&aside, self.chat.as_mut()) {
                log.hear_servers(tools);
                log.mounts.toolbox_mounted(tools);
                if let chat::Event::Note { text, .. } | chat::Event::Thought { text } = &event {
                    log.mounts.toolbox_removed(text);
                }
            }
            cx.emit(TerminalEvent::Aside(aside));
        } else if let Some(log) = self.chat.as_mut() {
            #[cfg(test)]
            let _in = crate::testkit::alloc::phase(crate::testkit::alloc::Phase::Apply);
            let ended = matches!(event, chat::Event::Done { .. });
            log.apply(event);
            if ended {
                cx.emit(TerminalEvent::TurnEnded);
            }
        }
        // A start that begins again (a sign-in that was gone through, a switch of the agent, a Thread begun anew in the pane) is a start with a quiet of its own.
        if !was_starting && self.chat.as_ref().is_some_and(|chat| chat.is_starting()) {
            self.start_began = crate::widgets::now();
            self.slow_shell = false;
            self.awaiting = None;
        }
        self.keep_thread_title(titled, cx);
        // The session is told from its beginning again: the rows above it are put in the log that was made new, and filed once the session is known.
        if reset {
            self.put_above_again();
        }
        if let Some(session) = ready_in {
            self.file_above(&session);
            self.keep_notes();
        }
        if may_take_notes {
            self.keep_notes();
        }
        if said_pointer {
            self.pointer_said();
        }
        if let Some(text) = first_words {
            self.carried_by_first_message(&text);
        }
        let new_session = changes_identity
            .then(|| self.chat.as_ref().and_then(|chat| chat.session.clone()))
            .flatten();
        let new_who = changes_identity
            .then(|| self.chat.as_ref().map(|chat| chat.who.clone()))
            .flatten();
        let new_ready = self.chat.as_ref().is_some_and(|chat| chat.ready);
        let new_over = self.chat.as_ref().is_some_and(|chat| chat.over);
        let new_asleep = self.chat.as_ref().is_some_and(|chat| chat.asleep);
        let new_next_run = self.chat.as_ref().is_some_and(|chat| chat.next_run);
        // A Thread of the agent came up signed in: what its screen refused earlier is no longer so.
        if new_ready
            && !old_ready
            && let Some(card) = self.agent_card()
        {
            crate::sign_in_refused::forget(card.id);
        }
        // A start that ended in the provider's refusal of the account (`Engine::account_refused`) is kept as the refusal of the agent's own screen is: no card that asks to sign in comes to say it.
        if new_over && !new_ready {
            self.look_for_refusal_in_words();
        }
        // A Thread that a restart went back to a session for, and that ended before it was up, is a Thread that did not open: it stays, with the words the agent gave and the
        // ways out of its card (`chat_states::did_not_open`). It is no longer thrown away for a bare shell and a line that says the session is gone, which the agent did not
        // say: a program that is not on the network, or an adapter that is being installed, ends a start as well.
        if new_over && !new_ready {
            self.carry_on_pending = None;
        }
        if new_ready || new_over {
            self.resuming_until = None;
            if new_ready {
                self.carry_on_pending = None;
            }
            if self.status.as_ref().is_some_and(|s| s.serial == 0) {
                self.status = None;
            }
        }
        if begins
            || was_signing_in != self.signing_in()
            || old_session != new_session
            || old_who != new_who
            || old_ready != new_ready
            || owner_arrived
            || old_over != new_over
            || old_asleep != new_asleep
            || old_next_run != new_next_run
        {
            cx.emit(TerminalEvent::Chat);
        }
        true
    }

    /// Keeps the title that the agent has said with its session, and where the agent has said none for the session that this Thread is of,
    /// puts back the one that was kept: an agent that loads a session again does not always say its name again, and a Thread that went to
    /// the agent's own screen and back, or a window that was opened again, would be called by the agent's name. What the agent says afterwards
    /// is the agent's, and replaces what was put back. `told` is the title the event that was just heard says; a title that was said before
    /// the session was known (a load that tells it ahead of its `Hello`) is kept when the session is.
    fn keep_thread_title(&mut self, told: Option<String>, cx: &mut Context<Self>) {
        // A Thread that went on with another agent has ONE title, the one it carries, and it is kept with the rows of the switch: what the new agent names
        // its own session after the pointer (`Continue ... handoff`) is not written down here, and nothing is put back over the carried title (b700).
        if self.carries_a_title() {
            return;
        }
        // Every event of the conversation comes through here, and almost every one has nothing to do with a title: those leave at the first look.
        let Some(chat) = self.chat.as_ref() else {
            return;
        };
        let Some(session) = chat.session.as_deref() else {
            return;
        };
        if told.is_none() && (chat.who.is_empty() || self.title_tried.as_deref() == Some(session)) {
            return;
        }
        let (who, session) = (chat.who.clone(), session.to_string());
        let said = told.or_else(|| chat.title.clone());
        self.title_tried = Some(session.clone());
        if let Some(title) = said {
            // What an agent made of the pointer of a switch (its first letters, as the name of the session) is the session's name for nobody (b715).
            if !self.cuts_the_pointer(&title) {
                crate::thread_titles::remember(&who, &session, &title);
            }
            return;
        }
        let Some(kept) = crate::thread_titles::recall(&who, &session) else {
            return;
        };
        // A cut of the pointer that an older Cursio kept for the session is not put back (b715).
        if self.cuts_the_pointer(&kept) {
            return;
        }
        if let Some(chat) = self.chat.as_mut() {
            chat.title = Some(kept.clone());
        }
        // What a title said through the screen does (`PtyEvent::Title`): the head, the tab and the window take it, and so it asks `takes_title` as
        // that does (mended at the merge of r164, where `thread_titles` and `across` met): a Thread that went on with another agent keeps the title it
        // carries, and what the new agent named its own session after the pointer (`Continue Codex handoff`, kept for that session) is not the Thread's.
        let title = crate::tabs::clean_title(&kept);
        if self.takes_title(title.as_deref()) && self.title != title {
            self.title = title;
            self.settle_worn();
            cx.emit(TerminalEvent::Title);
        }
    }

    /// Whether the agent's own sign-in goes on at the screen of the pane (see `chat::Event::Login`): what the keys type
    /// is then for it, and the screen is what is to be shown.
    pub fn signing_in(&self) -> bool {
        self.chat.as_ref().is_some_and(|chat| chat.login)
    }

    pub(crate) fn take_switch_history(&mut self) -> Option<ClosedThread> {
        self.chat.take().map(|log| ClosedThread {
            log,
            identity: std::mem::take(&mut self.thread_identity),
            cwd: self.cwd.clone(),
            across: std::mem::take(&mut self.across),
        })
    }

    pub(crate) fn restore_closed_thread(&mut self, original: ClosedThread, cx: &mut Context<Self>) {
        // This pane id still belongs to the failed process. Late frames
        // must never be applied to the conversation displayed in its place.
        self.closed_switch = true;
        self.cwd = original.cwd;
        self.chat = Some(original.log);
        self.thread_identity = original.identity;
        self.across = original.across;
        self.attached_thread = None;
        self.chat_command = None;
        self.initial_command = None;
        self.agent_session = None;
        self.resumed_from = None;
        self.pointer_waits = false;
        self.picks_wait = false;
        self.pending_seam = None;
        self.ended = None;
        self.ended_unsure = false;
        cx.emit(TerminalEvent::Chat);
        cx.notify();
    }

    /// The conversation, when a program in the pane tells it.
    pub fn chat(&self) -> Option<&ChatLog> {
        self.chat.as_ref()
    }

    /// What the engine of the Thread in this pane told of the folders that it was asked to work in: which the agent has, which it was held back from and why (`project_folders::reach`). None until it has said, and
    /// for a Thread that was asked for none.
    pub fn project_folders_told(&self) -> Option<&crate::project_folders::reach::Told> {
        self.chat.as_ref()?.declared.as_ref()?.folders_told.as_ref()
    }

    /// The folders that the Thread of this pane works in besides its own, as the head names them: the ones that `Add folder…` gave it, then the ones of its Project that the agent has (`project_folders::words::head_places`).
    pub fn also_in(&self) -> Vec<PathBuf> {
        let mut places = self.given_folders.clone();
        for place in crate::project_folders::words::head_places(self.project_folders_told()) {
            if !places.contains(&place) {
                places.push(place);
            }
        }
        places
    }

    /// What the tip of the Thread's path says of the folders of its Project: a sentence for each kind of thing that is true of them, and that they are not confirmed yet while the Thread asked for some and its engine
    /// has not said.
    pub fn project_folder_words(&self) -> Vec<String> {
        match self.project_folders_told() {
            Some(told) => crate::project_folders::words::tip_sentences(told),
            None if !self.project_folders.is_empty() => vec![crate::project_folders::words::not_told_yet()],
            None => Vec::new(),
        }
    }

    /// The card of the agent that the conversation in this pane is with, as the card of its sign-in finds it: by the name it said, or by the program its line runs. None where no card knows it.
    pub fn agent_card(&self) -> Option<&'static crate::vendors::VendorSpec> {
        let log = self.chat.as_ref()?;
        let program: Vec<String> = self.chat_command().and_then(crate::agents::acp_command_of).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
        crate::vendors::acp_vendor(&program, &log.who, false)
    }

    /// Reads the screen that a sign-in at this pane went through for the refusal of the account that the agent may have printed on it (`sign_in_refused`).
    fn look_for_refusal(&self) {
        if let Some(card) = self.agent_card() {
            crate::sign_in_refused::look(card.id, &self.screen_text());
        }
    }

    /// Reads the words that the Thread ended its start with for the same refusal: Google's sentence that the engine told under its own (`Engine::account_refused`), which a person is told at the card of the
    /// Thread that did not open, and which the page of the agent in Settings and the window's memory of the agents that cannot be started (`workspace::sign_in_memory`) must know too.
    fn look_for_refusal_in_words(&self) {
        if let (Some(card), Some(log)) = (self.agent_card(), self.chat.as_ref()) {
            crate::sign_in_refused::look(card.id, &crate::thread_states::failure_of(log).0);
        }
    }

    /// How the program behind the conversation ended, when it has: what `thread_ended` found, or else what the program said itself
    /// (`Event::Over`, with the exit code that the engine gave of the agent). The conversation stays either way.
    pub fn ended(&self) -> Option<Ended> {
        if self.ended_unsure
            && let Some(log) = self.chat.as_ref()
        {
            return Some(crate::chat_states::ended_again(log, self.ended_shell_exit, self.heard_chat, self.chat_command.as_deref()));
        }
        self.ended.clone().or_else(|| {
            self.chat.as_ref().filter(|log| log.over).map(|log| match self.programs_there.as_ref() {
                Some(told) => crate::chat_states::ended_from_log_among(log, self.chat_command.as_deref(), told),
                None => crate::chat_states::ended_from_log(log, self.chat_command.as_deref()),
            })
        })
    }

    /// Which programs the Computer that this pane is on has, as it said (`None`: it is this Mac, or the Computer has not said, and this Mac's programs judge). The program of a Thread that ends is
    /// looked for there, as it is there that it ran: a Thread of a Computer is not "not installed" for what this Mac lacks, and its way into the agent's own screen is not withheld for it. A Thread
    /// that ended before the Computer said is judged again by what it said.
    pub fn set_programs_there(&mut self, there: Option<&std::collections::HashSet<String>>, cx: &mut Context<Self>) {
        if self.programs_there.as_ref() == there {
            return;
        }
        self.programs_there = there.cloned();
        if self.ended.is_some() && self.chat.is_some() {
            self.thread_ended_with(self.ended_shell_exit, None, cx);
        }
        cx.notify();
    }

    /// Whether the agent's own screen cannot be opened for a Thread that was started with `command`, its program being missing where the Thread runs (`chat_states::screen_program_missing`).
    pub fn screen_program_missing(&self, who: &str, command: &str) -> bool {
        match self.programs_there.as_ref() {
            Some(told) => crate::chat_states::screen_program_missing_among(who, command, told),
            None => crate::chat_states::screen_program_missing(who, command),
        }
    }

    /// The program behind the conversation is gone, and the pane goes on: the shell is back in front, or says that its command is over.
    /// The conversation is not thrown away with it. It stays where it is, read-only, with what it said, and `ended` says how it ended (a
    /// band in the place of the field, see `chat_states`). `shell_exit` is the exit code that the shell gave the command, when it said one:
    /// the engine's word for the agent's own code is the better one, and the shell's is what is left where the engine said nothing
    /// (it was killed, or it was never there). It answers whether a conversation is kept: false where the pane never had one and was not
    /// started with a command for one.
    fn thread_ended(&mut self, shell_exit: Option<i32>, cx: &mut Context<Self>) -> bool {
        self.thread_ended_with(shell_exit, None, cx)
    }

    /// `thread_ended` for a pane that could not be started: `refusal` is what the server said of it (`Some("")` where it said nothing), and the Thread says so (`Why::NotStarted`) and not
    /// that its program was not found, which is what the shell's 127 says of every pane that ended with it.
    fn thread_ended_with(&mut self, shell_exit: Option<i32>, refusal: Option<&str>, cx: &mut Context<Self>) -> bool {
        let heard = self.heard_chat;
        let command = self.chat_command.clone();
        let begins = self.chat.is_none();
        if begins {
            // A conversation that never said a word (its program was not there, or died at once) is made from what the pane was
            // started with, so that there is something to say it of. One that was dropped on purpose is not.
            let Some(command) = command.as_deref().filter(|_| !heard) else {
                return false;
            };
            self.chat = Some(ChatLog {
                who: crate::chat_states::who_of_command(command).unwrap_or_default(),
                cwd: self.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default(),
                ..ChatLog::default()
            });
        }
        let Some(log) = self.chat.as_mut() else {
            return false;
        };
        if let Some(refusal) = refusal {
            crate::chat_states::tell_not_started(log, refusal);
        }
        let (ended, sure) = match self.programs_there.as_ref() {
            Some(told) => (crate::chat_states::end_thread_among(log, shell_exit, heard, command.as_deref(), told), true),
            None => crate::chat_states::end_thread_kept(log, shell_exit, heard, command.as_deref()),
        };
        self.ended_shell_exit = shell_exit;
        self.ended_unsure = !sure;
        if self.ended.as_ref() != Some(&ended) {
            self.ended = Some(ended);
            if begins {
                cx.emit(TerminalEvent::Chat);
            }
            cx.notify();
        }
        true
    }

    /// A pane that ends before the program of its Thread has said a word is a Thread that could not be started: the server could not run the shell at all (a program that is not there, the
    /// limit of programs that the person may run spent) and told the pane why, or the shell died at once. Nothing else ends such a Thread: no command of a shell is over, for no shell ran
    /// one, so the Thread said `Starting` for ever with no cause and no way out. It ends now, saying what the server said. A shell that ended well (code 0) leaves no Thread to speak of: its
    /// pane closes.
    fn thread_not_started(&mut self, code: i32, cx: &mut Context<Self>) {
        if code == 0 || self.heard_chat || self.ended.is_some() || self.chat_command.is_none() {
            return;
        }
        let said = self.last_problem.take().unwrap_or_default();
        self.thread_ended_with(Some(code), Some(said.as_str()), cx);
    }

    /// Whether the program behind this pane's Thread ever said a word of its conversation (`heard_chat`): one that never did has said no folder, and its pane's own folder is what there is
    /// to go by (`asked_in`).
    pub fn program_spoke(&self) -> bool {
        self.heard_chat
    }

    /// Whether a Thread whose program ended, or whose server was lost, may be started again in this pane's place (`Resume thread`, `Restart agent`), and where it may not, the words
    /// that say why (`chat_states::NOT_RESUMED_*`). The pane is replaced by a new one, and the old shell with it, so a shell that has
    /// something else in front (a program that the person started after the agent ended) is not ended for it, and a pane that cannot be
    /// reached for the moment is no place to begin from (the same two that the Thread | Terminal switch does not work for). A pane
    /// whose shell has exited has nothing left to lose. A Thread that never opened is the exception to the first: its own program stays in
    /// front after it said so (`chat_states::did_not_open`), it is what `Try again` replaces, and nothing of the person's is in it. So is the
    /// program of a Thread that said it is over while it is still named in front: the engine's word comes before the shell's prompt does (the
    /// server looks at what is in front once a tick, and later on a busy machine), and the band that offers the press is already up.
    pub fn resume_refusal(&self) -> Option<&'static str> {
        // A server that is gone for good has nothing left in this pane to lose, and the pane that takes its place is begun on a new server (`Session::spawn`): it is the way back, and no reason to refuse. A link that
        // is picked up again is another thing, and is refused below: the pane is still there, and the press would end it.
        if self.lost {
            return None;
        }
        if self.reconnecting {
            return Some(tr!(crate::chat_states::NOT_RESUMED_RECONNECTING));
        }
        let replaceable = self
            .chat
            .as_ref()
            .is_some_and(|log| crate::chat_states::did_not_open(log) || crate::chat_states::waiting_for_holder(log));
        // Cursio's own `cursio acp`, which ran the Thread, on its way out: what is in front is no program of the person's, whatever the look of the server has found so far.
        let leaving = self.chat.as_ref().is_some_and(|log| log.over) && self.process.as_deref().is_some_and(crate::remote_update::is_cursio_program);
        let busy = !replaceable && !leaving && self.exited.is_none() && self.process.as_deref().is_some_and(|process| !is_shell(process));
        busy.then_some(tr!(crate::chat_states::NOT_RESUMED_BUSY))
    }

    /// An ask of the conversation is being answered from somewhere else than the chat (see `ChatLog::answered_elsewhere`).
    pub fn note_answered_from(&mut self, ask: u64, from: &str, cx: &mut Context<Self>) {
        if let Some(chat) = self.chat.as_mut() {
            chat.answered_elsewhere(ask, from);
            cx.notify();
        }
    }

    /// The command that starts a fresh conversation of the agent in this pane, when the pane was started as a chat.
    pub fn chat_command(&self) -> Option<&str> {
        self.chat_command.as_deref()
    }

    /// Keeps the command that started a conversation on a pane that replaced it in its other form, so that switching back returns
    /// to the same command.
    pub fn remember_chat_command(&mut self, command: Option<String>) {
        if self.chat_command.is_none() {
            self.chat_command = command.and_then(|cmd| crate::agents::fresh_chat_command(&cmd));
        }
    }

    /// The grid and cell dimensions of the terminal, to carry them over when a pane is replaced in place.
    pub fn dimensions(&self) -> (u16, u16, f32, f32) {
        (self.cols, self.rows, self.cell_w, self.cell_h)
    }

    pub fn copy_dimensions(&mut self, (cols, rows, cell_w, cell_h): (u16, u16, f32, f32)) {
        self.cols = cols;
        self.rows = rows;
        self.cell_w = cell_w;
        self.cell_h = cell_h;
    }

    /// Seeds the agent name and folder on a conversation that is being replaced in place, before the new `cursio acp` process has
    /// said its first `Hello`.
    pub fn seed_chat_meta(&mut self, who: String, cwd: String, cx: &mut Context<Self>) {
        let begins = self.chat.is_none();
        let log = self.chat.get_or_insert_with(ChatLog::default);
        if log.who.is_empty() {
            log.who = who;
        }
        if log.cwd.is_empty() {
            log.cwd = cwd;
        }
        if begins {
            self.launch();
            cx.emit(TerminalEvent::Chat);
        }
        cx.notify();
    }

    /// A conversation of the window's own with no agent in it: the Thread that a new tab opens where no agent was found (`ChatLog::agentless`).
    /// The pane's shell runs behind it as it does behind any Thread; nothing tells the conversation, so it stays as it is until an agent is
    /// chosen and the pane's program is replaced.
    pub fn seed_agentless(&mut self, cwd: String, cx: &mut Context<Self>) {
        self.seed_chat_meta(String::new(), cwd, cx);
        if let Some(log) = self.chat.as_mut() {
            log.agentless = true;
        }
        cx.notify();
    }

    /// A row that the window makes for the conversation (what an undo of a turn did), which the program that tells it knows nothing of.
    pub fn chat_put(&mut self, item: chat::Item, cx: &mut Context<Self>) {
        // The note of a switch of agent is a row above the agent's own session, and is put again where the session is told from its beginning.
        if matches!(&item, chat::Item::Note { text, bad: false } if crate::handoff::is_seam(text)) {
            self.keep_above(&item, "");
        }
        let begins = self.chat.is_none();
        self.chat.get_or_insert_with(ChatLog::default).put(item);
        self.keep_notes();
        if begins {
            self.launch();
            cx.emit(TerminalEvent::Chat);
        }
        cx.notify();
    }

    /// The line that a spoken call leaves when it ends (`chat::call_note`), put as any row of the window's own is, and the row that the call's words begin at (`first`, a row of this Thread) kept
    /// by its name beside it, so that the line finds it again for as long as the Thread is told as it is.
    pub fn chat_put_call_end(&mut self, text: String, first: Option<usize>, cx: &mut Context<Self>) {
        let at = self.chat.as_ref().map_or(0, |log| chat::rows_end(&log.items).0);
        self.chat_put(chat::Item::Note { text, bad: false }, cx);
        if let (Some(first), Some(log)) = (first, self.chat.as_mut()) {
            log.remember_call_start(at, first);
        }
    }

    /// The first message that a person said before the agent was up, as a row of the conversation with the mark of a message that waits
    /// (`ChatLog::put_early`). Nothing is done where the pane has no conversation to put it in.
    pub fn chat_put_early(&mut self, text: String, files: Vec<String>, cx: &mut Context<Self>) {
        let Some(log) = self.chat.as_mut() else { return };
        log.put_early(text, files);
        cx.notify();
    }

    /// The card of what a turn did in git, under the end of its turn (`ChatLog::put_under_turn`). True where it was put.
    pub fn chat_put_under_turn(&mut self, footer: usize, row: chat::GitRow, cx: &mut Context<Self>) -> bool {
        let Some(log) = self.chat.as_mut() else { return false };
        if !log.put_under_turn(footer, row) {
            return false;
        }
        cx.notify();
        true
    }

    /// The cards of what turns did in git are brought up to date (`ChatLog::git_cards_edit`); nothing is notified where none changed.
    pub fn chat_git_edit(&mut self, change: impl FnMut(&mut chat::GitCard, bool) -> bool, cx: &mut Context<Self>) {
        if self.chat.as_mut().is_some_and(|log| log.git_cards_edit(change)) {
            cx.notify();
        }
    }

    /// What was read for a press of the way to the lines that the card of the call `id` leaves out, put into the card (`ChatLog::middle_given`). True where the card changed; nothing is
    /// notified where the Thread has changed since the press and the read is let go of.
    pub fn chat_middle(&mut self, id: &str, ask: &chat::filed_output::Ask, read: Option<Vec<chat::Detail>>, cx: &mut Context<Self>) -> bool {
        if !self.chat.as_mut().is_some_and(|log| log.middle_given(id, ask, read)) {
            return false;
        }
        cx.notify();
        true
    }

    /// The line of how the checks of a pull request ended (`ChatLog::put_ci`), where what is new goes. Nothing is notified where the Thread says it already.
    pub fn chat_put_ci(&mut self, line: chat::CiLine, cx: &mut Context<Self>) {
        if self.chat.as_mut().is_some_and(|log| log.put_ci(line)) {
            cx.notify();
        }
    }

    /// The lines of how checks ended are hidden, or shown again (`ChatLog::hide_ci`, the setting `thread_ci_lines`).
    pub fn chat_hide_ci(&mut self, hidden: bool, cx: &mut Context<Self>) {
        if self.chat.as_mut().is_some_and(|log| log.hide_ci(hidden)) {
            cx.notify();
        }
    }

    /// `chat_put`, for a row that `author` said before the conversation went on with the agent it is with now (`ChatLog::put_by`).
    pub fn chat_put_by(&mut self, item: chat::Item, author: &str, cx: &mut Context<Self>) {
        self.keep_above(&item, author);
        let begins = self.chat.is_none();
        self.chat.get_or_insert_with(ChatLog::default).put_by(item, author);
        self.keep_notes();
        if begins {
            self.launch();
            cx.emit(TerminalEvent::Chat);
        }
        cx.notify();
    }

    /// `chat_put`, for a row that the Thread of a fork carries (`Workspace::fork_pane_from`) and that `author` said where it was not the agent the Thread is with: the log keeps whose it was (`ChatLog::put_by`), so
    /// that what another agent said before the Thread went on with this one is not taken for words that this agent's session holds (`fork_at::is_own_history`), and no head tells it in the window (`carried_by_fork`).
    /// A row of no author is the agent's own, as it is wherever the Thread keeps no voice for it. It is no row that is kept above the session (`chat_put_by`): nothing of it is filed or put again.
    pub fn chat_put_said_by(&mut self, item: chat::Item, author: &str, cx: &mut Context<Self>) {
        let begins = self.chat.is_none();
        let log = self.chat.get_or_insert_with(ChatLog::default);
        log.put_by(item, author);
        if !author.trim().is_empty() {
            log.carried_by_fork = true;
        }
        self.keep_notes();
        if begins {
            self.launch();
            cx.emit(TerminalEvent::Chat);
        }
        cx.notify();
    }

    /// The rows that stand in the Thread now are the ones that a fork from a summary put here (`Workspace::fork_pane_from`) and that its agent is told in a brief: its session holds none of them word for word, so no fork
    /// of it is made at one of them (`ChatLog::brief_rows`). Nothing is drawn or told differently, and nothing is kept of it: a Thread that its agent tells again from its beginning has none.
    pub fn chat_told_in_a_brief(&mut self) {
        if let Some(log) = self.chat.as_mut() {
            log.brief_rows = log.items.len();
        }
    }

    /// The window changed a setting of the conversation and told the agent: the quiet line that says it, as the conversation keeps it (`ChatLog::note_setting`).
    /// What was done is told back, and nothing is notified where nothing was: a press on a Thread in which nobody has written leaves no line (the chip says the value).
    pub fn chat_note_setting(
        &mut self,
        id: &str,
        value: &str,
        called: &chat::setting_notes::Called,
        before: Option<&str>,
        answers: bool,
        cx: &mut Context<Self>,
    ) -> chat::setting_notes::Noted {
        let Some(log) = self.chat.as_mut() else { return chat::setting_notes::Noted::Nothing };
        let noted = log.note_setting(id, value, called, before, answers);
        if noted != chat::setting_notes::Noted::Nothing {
            self.keep_notes();
            cx.notify();
        }
        noted
    }

    /// The way back that the row at `at` of what an undo did had is taken: it has none now.
    pub fn chat_spent(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(log) = self.chat.as_mut() {
            log.spent(at);
            cx.notify();
        }
    }

    /// The session of the agent in the pane, as the agent knows it by: told by its hooks (the agent in the pane's
    /// own screen), or by the program that tells the conversation. What it can be gone back to by, in either
    /// form (see `sessions::Product`). None until the agent has said so: a session begins with the first thing
    /// the user asks.
    pub fn session(&self) -> Option<&str> {
        self.thread_identity.session(
            self.chat.is_some(),
            self.chat.as_ref().and_then(|log| log.session.as_deref()),
            self.agent_session.as_deref(),
            self.resumed_from.as_deref(),
        )
    }

    /// The adapter opened this exact session. Its history may live on another
    /// computer or may still be waiting for the interrupted turn to finish.
    pub(crate) fn confirmed_return(&self, id: &str) -> bool {
        self.chat.as_ref().is_some_and(|log| self.thread_identity.confirmed(log.ready, log.session.as_deref(), id))
    }

    pub(crate) fn interrupted_return(&self) -> bool {
        self.thread_identity.interrupted && self.session().is_some_and(|id| self.confirmed_return(id))
    }

    /// The name that the agent in the pane reported through its hooks (`PaneStatus.agent`).
    pub fn agent_name(&self) -> Option<&str> {
        self.agent_name.as_deref()
    }

    /// The session that the pane was started to go back to (`--resume`).
    pub fn resumed_from(&self) -> Option<&str> {
        self.resumed_from.as_deref().filter(|id| !self.thread_identity.announced || self.session() == Some(*id))
    }

    /// Whose work the pane is, as the window said it when the Thread was made: none for every pane that is no assistant's.
    pub fn draft_scope(&self) -> Option<&str> {
        self.draft_scope_for(self.session())
    }

    /// The old shared session key carries no proof of who wrote its draft or
    /// scheduled a send. Even one assistant could share this id with an ordinary Thread.
    pub(crate) fn draft_scope_for(&self, session: Option<&str>) -> Option<&str> {
        self.draft_scope.as_deref().or_else(|| {
            let session = session?;
            if !self.assistant_store_unavailable && !self.assistant_sessions.contains(session) {
                return None;
            }
            Some(self.chat().and_then(|log| crate::vendors::by_name(&log.who)).map_or("unknown", |vendor| vendor.spec().key))
        })
    }

    pub(crate) fn awaiting_assistant_scope(&self) -> bool {
        self.draft_scope.is_none() && self.draft_scope().is_some()
    }

    pub(crate) fn defer_assistant_scope(&mut self) {
        self.assistant_store_unavailable = true;
    }

    pub(crate) fn reserve_assistant_sessions(&mut self, sessions: std::collections::HashSet<String>) {
        self.assistant_sessions = sessions;
    }

    /// The window says whose work the pane is (`Workspace::chat_changed_with`), before the Thread that is made over it reads its words.
    pub fn set_draft_scope(&mut self, scope: Option<String>) {
        self.draft_scope = scope;
    }

    /// The command line that the pane was started with, if any.
    pub fn initial_command(&self) -> Option<&str> {
        self.initial_command.as_deref()
    }

    /// The lines of scrollback that the pane was made with, for a test of what the window asked for.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn scrollback_lines(&self) -> usize {
        self.scrollback
    }

    /// Whether the pane's launch is held back waiting for its stagger slot (`workspace/carry_on`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn is_held_for_stagger(&self) -> bool {
        self.hold_launch
    }

    /// Marks the pane as `"Resuming"` in the tab and rail activity states (`PaneStatus` with `serial: 0`), and optionally holds
    /// its launch until `release_stagger` is called.
    pub fn mark_resuming(&mut self, agent_label: &str, session: Option<String>, hold: bool, cx: &mut Context<Self>) {
        self.hold_launch = hold;
        self.resuming_until = Some(Instant::now() + Duration::from_secs(4));
        if let Some(id) = session.as_ref() {
            self.resumed_from = Some(id.clone());
            self.load_above(id);
        }
        self.status = Some(PaneStatus {
            state: AgentState::Working,
            message: Some(tr!("Resuming").to_string()),
            serial: 0,
            task: None,
            activity: Some(tr!("Resuming").to_string()),
            agent: Some(agent_label.to_string()),
            subagents: Vec::new(),
            session,
            doing: None,
        });
        self.status_since = Some(Instant::now());
        self.status_found = false;
        self.status_heard = self.status_since;
        cx.emit(TerminalEvent::Status { was: None });
        cx.notify();
    }

    /// Holds the start of a plain shell that waits to be asked for, until it is wanted (`lazy_launch`). True where it is held now: a pane that is an agent's (a line to run, a Thread, a hold of its own),
    /// or that is started already, is never held here.
    pub fn hold_until_wanted(&mut self) -> bool {
        if self.hold_launch || self.chat.is_some() || self.initial_command.is_some() || self.chat_command.is_some() || self.program.is_some() || !matches!(self.link, Link::Waiting { .. }) {
            return false;
        }
        self.lazy_launch = true;
        true
    }

    /// Whether the start of the shell is held until it is wanted.
    pub fn is_held_until_wanted(&self) -> bool {
        self.lazy_launch
    }

    /// Asks for the shell of a pane that was held until it is wanted. Nothing is done for any other pane.
    pub fn start_when_wanted(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.lazy_launch) {
            return;
        }
        self.launch();
        cx.notify();
    }

    /// Releases a staggered pane to start on the session server (`workspace/carry_on`).
    pub fn release_stagger(&mut self, cx: &mut Context<Self>) {
        if !self.hold_launch {
            return;
        }
        self.hold_launch = false;
        self.resuming_until = Some(Instant::now() + Duration::from_secs(4));
        self.launch();
        cx.notify();
    }

    /// Remembers that a screen agent was started to resume `(agent_label, session)`, so that if the agent exits saying the
    /// session is gone, the shell shows a quiet selectable line explaining why.
    pub fn set_carry_on_pending(&mut self, agent_label: String, session: String) {
        self.carry_on_pending = Some((agent_label, session));
    }

    /// Keeps `saved`, the record that the Thread of this pane is being made again from, until the Thread is up (`starting_record`).
    pub fn keep_record_until_up(&mut self, saved: crate::config::SavedAgent) {
        self.starting_record = Some(saved);
    }

    /// The record of the Thread that this pane is bringing back, while the Thread has not said that it is up.
    pub fn starting_record(&self) -> Option<&crate::config::SavedAgent> {
        self.starting_record.as_ref()
    }

    /// Keeps `line`, the whole line that the agent of this pane was started with before a restart left some of its words out of the line the pane was started with (`record_line`).
    pub fn keep_record_line(&mut self, line: String) {
        self.record_line = Some(line);
    }

    /// The line that the record of this pane's agent is made from: the whole line of before a restart that left words out, else the line that the pane was started with.
    pub fn record_line(&self) -> Option<&str> {
        self.record_line.as_deref().or(self.initial_command.as_deref())
    }

    /// A Thread that a restart could not bring back: no program is started for it (one that is known to fail is not run), the pane's shell stays under it, and the Thread is told
    /// what the agent's own start would have told (`chat_states::not_brought_back_events`), so that it stands as the Thread of an agent that could not be opened does, with its
    /// card and the ways out of it, and not as a bare shell with one line. `command` is the line the Thread was started with, kept for `Try again`. A pane that has a Thread
    /// already is left as it is.
    pub fn fail_to_open(&mut self, events: &[chat::Event], command: Option<&str>, cx: &mut Context<Self>) {
        if self.chat.is_some() {
            return;
        }
        self.remember_chat_command(command.map(str::to_string));
        for event in events {
            if let Ok(json) = serde_json::to_string(event) {
                self.hear_chat(&json, cx);
            }
        }
        // `hear_chat` tells nobody: a batch of the pane's pump ends with the one `notify` (`handle_events`), and this is no batch of it. The card is drawn when it is made and not when something
        // else happens to ask the window for a frame, as the quiet line of the same place is (`note_quiet_line`).
        cx.notify();
    }

    /// Feeds one quiet selectable note into the terminal screen and keeps it across initial scrollback replay. A note of two lines (what happened, then the cause) has each on a line of its own.
    pub fn note_quiet_line(&mut self, note: &str, cx: &mut Context<Self>) {
        let note = note.trim();
        if note.is_empty() {
            return;
        }
        self.quiet_note = Some(note.to_string());
        let formatted = format!("\x1b[0m\r\n\x1b[2;3m{}\x1b[0m\r\n", note.replace('\n', "\r\n"));
        self.sink.feed(formatted.as_bytes());
        cx.notify();
    }

    /// The agent that is about to run in the pane goes back to a session: it is the pane's until the agent says
    /// another, or the program ends.
    pub fn resumes(&mut self, session: String) {
        // A Thread that went on with another agent has the rows above the session filed with it (`across::load_above`).
        self.load_above(&session);
        self.resumed_from = Some(session);
    }

    /// The conversation that is about to be told here is a new one where an earlier was meant: the pane was switched to a chat, and
    /// the session it came from could not be found. The chat says so.
    pub fn begins_anew(&mut self) {
        self.began_anew = true;
    }

    /// The session that the pane was to go back to is let go of: it could not be brought to the form that opens, and the pane begins a
    /// conversation of its own, which says so in the words of the window (`cursor_bridge`).
    pub fn lets_go_of_session(&mut self) {
        self.resumed_from = None;
    }

    /// Whether it says so (see `begins_anew`).
    pub fn began_anew(&self) -> bool {
        self.began_anew
    }

    /// Holds the pane's initial server spawn until [`Self::finish_switch_lookup`] is called (`workspace/forms`).
    pub fn hold_for_switch_lookup(&mut self) {
        self.hold_launch = true;
    }

    /// The hold of [`Self::hold_for_switch_lookup`] is the agent being asked which conversation the screen was in: the Thread says that it looks while the wait goes on
    /// (`finding_the_conversation`), and not while a pane is held for another reason (the stagger of a restart, the copy of a conversation to the other store of Cursor Agent).
    pub fn finds_the_conversation(&mut self) {
        self.finding = true;
    }

    /// Whether the Thread is held while the agent says which conversation the screen was in.
    pub fn finding_the_conversation(&self) -> bool {
        self.finding && self.hold_launch
    }

    /// The agent was asked which conversation the screen was in and did not say: it ended, or the time ran out. The Thread that begins anew for want of one says that, and not
    /// that the agent has no earlier messages, which an agent that answered and named none does say (`was_unanswered`).
    pub fn lookup_unanswered(&mut self) {
        self.unanswered = true;
    }

    /// Whether a Thread that began anew did so because the agent did not say which conversation the screen was in (see `lookup_unanswered`). A Thread that is not new, or that found
    /// its conversation (`finish_switch_lookup` clears `began_anew`), has no such reason.
    pub fn was_unanswered(&self) -> bool {
        self.unanswered && self.began_anew
    }

    /// Says why the earlier messages did not come along where this conversation begins anew (`Why`): the reason that the switch found, which the Thread's line says in its own sentence for it
    /// (`chat_states::anew_because`). It is said where `begins_anew` is; one said of a Thread that did not begin anew is read as none (`why_anew`).
    pub fn says_why_anew(&mut self, why: crate::switch_timeline::Why) {
        self.anew_why = Some(why);
    }

    /// Why a Thread that began anew did: that the agent did not say in time wherever it is so (`was_unanswered`: an agent that said nothing has said nothing of the screen, whatever else was
    /// found), else the reason that was said (`says_why_anew`), and none where no road said one. None for a Thread that did not begin anew.
    pub fn why_anew(&self) -> Option<crate::switch_timeline::Why> {
        if self.was_unanswered() {
            return Some(crate::switch_timeline::Why::NoAnswerInTime);
        }
        if self.began_anew { self.anew_why } else { None }
    }

    /// Releases a pane held by [`Self::hold_for_switch_lookup`], optionally replacing its initial command with a resume
    /// command and clearing `began_anew` when a live session was found.
    pub fn finish_switch_lookup(&mut self, input: Option<String>, session: Option<String>, cx: &mut Context<Self>) {
        if !self.hold_launch {
            return;
        }
        self.hold_launch = false;
        if std::mem::take(&mut self.finding) {
            // The agent starts now: the quiet of its start is counted from this moment and not from the press that began the wait for the answer (`start_age`).
            self.start_began = crate::widgets::now();
        }
        if let Some(input) = input {
            self.chat_command = crate::agents::fresh_chat_command(&input);
            self.initial_command = Some(input.clone());
            if let Link::Waiting { input: waiting_input, .. } = &mut self.link {
                *waiting_input = Some(input);
            }
        }
        if let Some(session) = session {
            self.began_anew = false;
            self.load_above(&session);
            self.resumed_from = Some(session);
        }
        self.launch();
        cx.notify();
    }

    /// When the program that is in front began, as a time of the clock (the pane's own beginning, for a shell): what an
    /// agent that never says which session it is in is looked for by, among the files it wrote since.
    pub fn program_began(&self) -> std::time::SystemTime {
        let ago = self.running_since.unwrap_or(self.born).elapsed();
        let found = std::time::SystemTime::now().checked_sub(ago).unwrap_or(std::time::UNIX_EPOCH);
        self.began_known.map_or(found, |known| known.min(found))
    }

    /// The program in front is known to have begun at `at` (`began_known`).
    pub fn began_at(&mut self, at: std::time::SystemTime) {
        self.began_known = Some(at);
    }

    /// Says something to the program that tells the conversation: a message
    /// for the agent, the answer to what it asked, that it is to stop. Whether it was sent: not while the agent's
    /// sign-in goes on, nor while the link to the session server is down or being mended (see `Session::input`), so
    /// whoever meant to say it keeps what it had, and says so.
    pub fn send_chat(&self, input: &chat::Input) -> bool {
        self.send_chat_as(input, None)
    }

    /// `send_chat` for a message of the person's that the window follows to the server (`Session::input_marked`, `sends`): when it was sent, `attempt` is what the line tells
    /// of it, once.
    pub(crate) fn send_chat_marked(&self, input: &chat::Input, attempt: Attempt) -> bool {
        self.send_chat_as(input, Some(attempt))
    }

    fn send_chat_as(&self, input: &chat::Input, attempt: Option<Attempt>) -> bool {
        if self.closed_switch {
            return false;
        }
        // While the agent's sign-in goes on, what reads the keys is the sign-in: it is not to be typed into it.
        if self.signing_in() {
            return false;
        }
        let sent = self.write_as(chat::input_command(input).into_bytes(), attempt);
        #[cfg(all(test, feature = "offscreen"))]
        let sent = sent || LINK_PRETENDED_UP.with(std::cell::Cell::get);
        sent
    }

    /// The conversation as a program in the pane would tell it, for the tests of the chat window (they run in the offscreen shape) and for the step `procs`
    /// of a scripted run, which tells a Thread the programs it runs as its engine would (`Workspace::seed_procs`).
    #[cfg(feature = "offscreen")]
    pub(crate) fn hears(&mut self, events: &[chat::Event], cx: &mut Context<Self>) {
        for event in events {
            self.hear_chat(&serde_json::to_string(event).expect("an event is JSON"), cx);
        }
    }

    /// What the pane's pump does with a batch of the conversation as the wire tells it (`handle_events`): each event is decoded and applied, and the one notice that ends the batch sets the list
    /// and what follows (the observer of the Thread), as it does for a person's window. For the tools that count what a big message costs.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn hears_batch(&mut self, frames: Vec<String>, cx: &mut Context<Self>) {
        self.handle_events(frames.into_iter().map(Incoming::Chat).collect(), cx);
    }

    /// What the server says is in the front of the pane now, for the tests of what the window does when the program of a conversation ends.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn process_is(&mut self, process: &str, cx: &mut Context<Self>) {
        self.apply_process(process.to_string(), None, cx);
    }

    /// The shell says that its command is over, with this exit code (for the same tests).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn command_over(&mut self, exit: Option<i32>, cx: &mut Context<Self>) {
        self.command_done(Finished { exit, started: Some(1), ended: 2 }, cx);
    }

    /// The shell says that a line is over that began `began_ago` before now and ends now (for the same tests): a line that was typed to something that runs inside the program in front began after
    /// that program came in front, and the line that began the program before it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn command_over_that_began_ago(&mut self, began_ago: Duration, cx: &mut Context<Self>) {
        let now = crate::marks::now();
        let began = now.saturating_sub(began_ago.as_millis() as u64);
        self.command_done(Finished { exit: Some(0), started: Some(began), ended: now }, cx);
    }

    /// The server says which program is in front of the pane, as a number (`Reply::Info::front`), for the tests of the last look of a restart.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn front_is(&mut self, run: u32) {
        self.hear_front(run);
    }

    /// The agent said, by its hooks, the session it is in (what `apply_info` keeps of a status that has one): a screen that was begun fresh knows it
    /// after the first message.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn agent_says_session(&mut self, session: &str) {
        self.agent_session = Some(session.to_string());
    }

    /// The pane was started to run a conversation with this command (for the same tests: the pane is attached, which has none).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn started_as(&mut self, command: &str) {
        self.chat_command = crate::agents::fresh_chat_command(command);
    }

    /// Something that the window itself has to say in the conversation (a message that was not sent): a note that stays.
    pub fn note(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(chat) = self.chat.as_mut() {
            chat.say_here(text);
            cx.notify();
        }
    }

    /// Something that happened, which the window says in the conversation as a plain note and not as a failure (`note` is red).
    pub fn note_plainly(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(chat) = self.chat.as_mut() {
            chat.say_plainly(text);
            self.keep_notes();
            cx.notify();
        }
    }

    /// The red note at `at` is replaced by a plain one that says what the window did about it (`ChatLog::replace_red_note`). It says whether it did.
    pub fn replace_red_note(&mut self, at: usize, text: &str, cx: &mut Context<Self>) -> bool {
        let done = self.chat.as_mut().is_some_and(|chat| chat.replace_red_note(at, text));
        if done {
            self.keep_notes();
            cx.notify();
        }
        done
    }

    /// The red note that `note` put in the Thread with these words is taken out of it again, where only notes stand after it (`ChatLog::take_back_red_note`): a refusal of the window that is none now. A red note is
    /// kept nowhere (`note` does not keep it), so nothing is kept of this either. It says whether one went.
    pub fn take_back_note(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let done = self.chat.as_mut().is_some_and(|chat| chat.take_back_red_note(text));
        if done {
            cx.notify();
        }
        done
    }

    /// Output inside a synchronized update waits for its end; this makes sure
    /// that an end that never comes does not freeze the screen.
    fn hold_until(&mut self, until: Instant, cx: &mut Context<Self>) {
        if self.sync_until.is_some_and(|current| current >= until) {
            return;
        }
        self.sync_until = Some(until);
        let sink = self.sink.clone();
        self._sync_timer = Some(cx.spawn(async move |this, cx| {
            let wait = until.saturating_duration_since(Instant::now());
            cx.background_executor()
                .timer(wait + Duration::from_millis(5))
                .await;
            sink.expire_sync();
            let _ = this.update(cx, |this, _| this.sync_until = None);
        }));
    }

    /// The server's word on whether the program waits for a password (its echo is off while the line is read): what Secure Keyboard
    /// Entry follows. The window is told (`TerminalEvent::Password`) only when the word is another than it was.
    pub(crate) fn hears_password(&mut self, waits: bool, cx: &mut Context<Self>) {
        if self.waits_for_password != waits {
            self.waits_for_password = waits;
            cx.emit(TerminalEvent::Password);
            cx.notify();
        }
    }

    /// The server's word on what is in the foreground, and where.
    fn apply_info(
        &mut self,
        process: String,
        cwd: Option<String>,
        status: Option<PaneStatus>,
        ports: Vec<u16>,
        password: bool,
        cx: &mut Context<Self>,
    ) {
        self.apply_process(process, cwd, cx);
        if self.ports != ports {
            self.ports = ports;
            cx.notify();
        }
        self.hears_password(password, cx);
        if self.asks_when_told {
            self.ask_thread_again_if_told();
        }
        // What the agent says of the session it is in is so, whatever the user has moved on from.
        let prev_session = self.agent_session.clone();
        let prev_agent = self.agent_name.clone();
        self.agent_session = status.as_ref().and_then(|status| status.session.clone());
        // Once a screen reports its own session, clearing that report must
        // not expose a launch target from an earlier program in this pane.
        if self.chat.is_none() && self.agent_session.is_some() {
            self.resumed_from = None;
        }
        if self.agent_session.is_some() {
            self.resuming_until = None;
            self.carry_on_pending = None;
        }
        self.agent_name = status.as_ref().and_then(|status| status.agent.clone());
        if self.agent_session != prev_session || self.agent_name != prev_agent {
            // The hooks of an agent's own screen said its session: said for the guess of another screen's (`sessions::said`).
            if let Some(session) = self.agent_session.as_deref().filter(|_| self.agent_session != prev_session) {
                crate::sessions::said(session);
            }
            cx.emit(TerminalEvent::Title);
        }
        // While a pane waits for its stagger slot or is in the first moments of resuming before any hook has spoken,
        // keep its local `"Resuming"` status (`serial: 0`).
        if status.is_none()
            && self.status.as_ref().is_some_and(|s| s.serial == 0)
            && (self.hold_launch
                || self
                    .resuming_until
                    .is_some_and(|until| Instant::now() < until && self.chat.is_none() && self.exited.is_none()))
        {
            return;
        }
        if status.is_some() {
            if self.quiet_note.is_some()
                && status
                    .as_ref()
                    .is_some_and(|s| s.state == AgentState::Error && s.session.is_none())
            {
                return;
            }
            self.resuming_until = None;
        }
        // What the user has already moved on from is not news again.
        let status = status.filter(|status| status.serial > self.settled);
        // The naming of a session is not the agent's last words (`across::unnamed`), unless the person asked for it (`note_asked`).
        self.note_asked(status.as_ref());
        let status = self.unnamed(status);
        if self.status != status {
            // Only its helpers, or what it does (a call that began or ended), are different: the same agent in the same
            // state, which is not to be told of again.
            let bare = |status: &Option<PaneStatus>| {
                status.clone().map(|status| PaneStatus { subagents: Vec::new(), doing: None, ..status })
            };
            self.status_heard = status.is_some().then(Instant::now);
            self.status_told += 1;
            if self.status.is_some() && bare(&self.status) == bare(&status) {
                self.status = status;
                cx.emit(TerminalEvent::Subagents);
                cx.notify();
                return;
            }
            let was = self.status.as_ref().map(|status| status.state);
            // A word that only adds a step to the same state does not start
            // the clock again.
            if was != status.as_ref().map(|status| status.state) {
                self.status_since = status.is_some().then(Instant::now);
                // The state was heard to change here: the clock is the state's own now, whatever it was when the pane was taken up.
                self.status_found = false;
            }
            self.status = status;
            cx.emit(TerminalEvent::Status { was });
            cx.notify();
        } else if self.agent_session != prev_session || self.agent_name != prev_agent {
            let was = self.status.as_ref().map(|status| status.state);
            cx.emit(TerminalEvent::Status { was });
        }
    }

    /// The user typed in the pane: an agent that was waiting has its
    /// answer, one that was done has a new turn, one that failed has been
    /// looked at. What it said is no longer so; its next word is. (Agents
    /// that say only that they are done never say they are at work again.)
    pub fn acknowledge(&mut self, cx: &mut Context<Self>) {
        if self
            .status
            .as_ref()
            .is_some_and(|status| status.state != AgentState::Working)
        {
            self.settle(cx);
        }
    }

    /// An agent said it was at work, and nothing has been printed since for
    /// longer than any work goes quiet: it was interrupted, which agents do
    /// not report. Forgets the word, and lets the guessing take over.
    pub fn forget_stale(&mut self, quiet: Duration, cx: &mut Context<Self>) {
        let at_work = self
            .status
            .as_ref()
            .is_some_and(|status| status.state == AgentState::Working);
        if at_work && self.silent_for() >= quiet {
            self.settle(cx);
        }
    }

    /// What the agent said is not so any more; only a newer word is.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let Some(status) = self.status.take() else {
            return;
        };
        self.settled = status.serial;
        self.status_since = None;
        self.status_found = false;
        cx.emit(TerminalEvent::Status { was: Some(status.state) });
        cx.notify();
    }

    /// How long the agent has been as it said it is.
    pub fn status_age(&self) -> Option<Duration> {
        self.status_since.map(|since| since.elapsed())
    }

    /// Whether the agent was as it is when this window took the pane up, and has not been heard to change its state since: `status_age` is then how long the window has known it and not how long it has
    /// been so, so a time that the agent worded as a span from the moment it said it (`try again in 2h`) is not to be counted from it (`limit_mark::words_of`).
    pub fn status_found(&self) -> bool {
        self.status_found
    }

    /// A number that is another each time the agent said something that changed what is shown of it, a step that began or ended
    /// included.
    pub fn status_told(&self) -> u64 {
        self.status_told
    }

    /// How long it has been since the agent said anything that changed what is shown of it: what it does now is only known
    /// for a while after that (`activity::View`).
    pub fn status_quiet(&self) -> Duration {
        self.status_heard.map_or(Duration::ZERO, |heard| heard.elapsed())
    }

    /// How long the program in front has run, when it is not the shell.
    pub fn running_for(&self) -> Option<Duration> {
        self.running_since.map(|since| since.elapsed())
    }

    /// When the program in front came in front, when it is not the shell: of the shell, or of the program that was in front before it with no prompt between (`in_front_since`). What a start is told by
    /// (`Pane::offer_closed` is the start that its cross was pressed for, and the last look of a restart tells the program that runs now from the one that the person was shown by it).
    pub fn program_started(&self) -> Option<Instant> {
        self.in_front_since
    }

    /// How many command lines of the pane's shell have been said to be over (`commands_ended`). With `program_started` it tells one run of a program from the next run of a program of the same name that the
    /// next line began before any look of the server found the shell in front: only the shell's own word that the first line was over can say so, and nothing that the program prints or says of its state does,
    /// nor does a line that was typed to a shell that the program runs inside itself (`began_inside_the_program`).
    pub fn commands_ended(&self) -> u32 {
        self.commands_ended
    }

    /// How many times another program was heard to take the front since the window first heard which one is there (`front_swaps`). With `program_started` and `commands_ended` it tells a program that was begun
    /// again at once under the same name, with no shell seen between and no mark of its line, from the one that runs on: the server sees it in a group of its own, and a name does not say so. It stands still
    /// for as long as one program stays in front, and it never moves for a server that does not say which program is in front.
    pub fn front_swaps(&self) -> u32 {
        self.front_swaps
    }

    /// What the server says of which program is in front of the pane, by what a name cannot say (`Reply::Info::front`). The first number is what the next is compared with, and no change: a window that was not
    /// told what was in front before cannot know that it was another. A number that is another from then on is a program that took the front, and is counted (`front_swaps`).
    fn hear_front(&mut self, run: u32) {
        if run == 0 {
            return;
        }
        if self.front_run != 0 && self.front_run != run {
            self.front_swaps = self.front_swaps.saturating_add(1);
        }
        self.front_run = run;
    }

    /// Whether a person in this window typed the line that began the program in front (`typed_start`).
    pub fn typed_start(&self) -> bool {
        self.typed_start
    }

    /// Whether the program in front, which is no shell, has drawn something: the screen holds ink that it did not when the program came in
    /// front, which is the shell's prompt and the line that started it, and holds some (a screen the program has only cleared has not been
    /// drawn yet). It is what says that an agent's own screen is up when the agent neither takes the alternate screen nor puts the cursor
    /// away, and no length of time says it: an agent that takes four seconds to boot is a bare shell for four seconds.
    pub fn drew_since_program_began(&self) -> bool {
        // With no program in front there is nothing to compare the screen with, and the window asks every pane about once a second: the screen of a shell is not read for it.
        if self.running_since.is_none() {
            return false;
        }
        let ink = self.screen_ink();
        ink != 0 && self.screen_at_program != Some(ink)
    }

    /// The ink of the screen as it is now (`ink_of`).
    fn screen_ink(&self) -> u64 {
        ink_of(&self.screen_text())
    }

    /// How long the program has printed nothing.
    pub fn silent_for(&self) -> Duration {
        self.activity.silent_for(Instant::now(), self.born)
    }

    /// Whether the program has printed anything since `at`. A screen that has printed nothing since it was read shows what it showed: a look at it that was made once is not made again for
    /// every second that it is quiet (only a resize or a scroll through its history changes it without a print, and a look that is made again every few seconds catches those).
    pub fn printed_since(&self, at: Instant) -> bool {
        self.activity.printed_since(at)
    }

    /// A test makes a pane that nothing was printed in older than it is, so that its screen has been quiet for as long as a rule asks (the time is a real one, and no
    /// window test waits for it).
    #[cfg(test)]
    pub(crate) fn age(&mut self, by: Duration) {
        self.born = self.born.checked_sub(by).unwrap_or(self.born);
    }

    /// A test says that the program printed something just now, as the wake-up of a screen that changed does.
    #[cfg(test)]
    pub(crate) fn print_now(&mut self) {
        self.activity.output(Instant::now());
    }

    /// A test makes a pane whose program began `ago`, as the one in a pane that was left alone for a while is (the time is a real one, and no window test waits for it).
    #[cfg(test)]
    pub(crate) fn began_running_ago(&mut self, ago: Duration) {
        self.running_since = Instant::now().checked_sub(ago);
        self.in_front_since = self.running_since;
    }

    /// A test makes an agent that has been as its status says it is for `ago`, as one is that asked a while back (the time is a real one, and no window test waits for it).
    #[cfg(test)]
    pub(crate) fn status_began_ago(&mut self, ago: Duration) {
        self.status_since = Instant::now().checked_sub(ago);
        self.status_found = false;
    }

    /// A test makes a pane that the window found at its stop when it took it up, as `attach` does after a restart of Cursio: the clock of the state begins now, and it is the window's and not the state's.
    #[cfg(test)]
    pub(crate) fn status_found_now(&mut self) {
        self.status_since = Some(Instant::now());
        self.status_found = true;
    }

    fn apply_process(&mut self, process: String, cwd: Option<String>, cx: &mut Context<Self>) {
        // An agent that moves its own process has said where its session is filed, and nothing of where the pane is (`across::folder_while_agent`).
        let cwd = self.folder_while_agent(&process, cwd.map(PathBuf::from));
        self.hears_program(&process);
        // A look that could not tell where the program works (`project::cwd_of` has none for a process that is gone or is not ours) says nothing of where
        // the pane is: the folder it had stays, and a look that says another folder still wins (`fix179` b699; the chip of the head and every switch read it).
        let cwd = cwd.or_else(|| self.cwd.clone());
        if self.process.as_deref() != Some(process.as_str()) || self.cwd != cwd {
            let finished = notify::program_finished(self.process.as_deref(), &process, is_shell)
                .map(str::to_string);
            if !is_shell(&process) && self.process.as_deref().is_none_or(is_shell) {
                self.running_since = Some(Instant::now());
                self.in_front_since = self.running_since;
                self.screen_at_program = Some(self.screen_ink());
                self.typed_start = self.sent_at.get().is_some_and(|at| at.elapsed() <= TYPED_BEFORE);
            } else if is_shell(&process) {
                self.in_front_since = None;
            } else if self.process.as_deref() != Some(process.as_str()) {
                // Another program is in front of the one that was, and the shell never was between them (`a; b`, `a && b`): nothing says that it began but its name, which is another. It is a start of its own
                // for whatever is told by one (a restart that was confirmed for the first program asks again), while the clock of the first program, its screen and the line that was typed for it stay as they were.
                self.in_front_since = Some(Instant::now());
            }
            // A title belongs to the program that set it; once the shell is
            // back in front, whatever it said is out of date. So is a
            // conversation that was shown for it.
            if finished.is_some() {
                // What the program said of how far it had got ended with it.
                self.end_progress(cx);
                if self.agent_session.is_none()
                    && let Some((agent_label, session)) = self.carry_on_pending.take()
                    // A Thread that did not come up has its card and what the agent said (`thread_ended`, below): that its session is gone is a guess, and a screen's.
                    && self.chat_command.is_none()
                {
                    self.note_quiet_line(&session_gone_note(&agent_label, &session), cx);
                }
                self.resuming_until = None;
                // The program that was bringing a Thread back is gone and the shell is in front: the pane is no Thread to be saved as one.
                self.starting_record = None;
                if self.status.as_ref().is_some_and(|s| s.serial == 0) {
                    self.status = None;
                }
                self.title = None;
                self.began_anew = false;
                self.chat_hearing = chat::Hearing::default();
                // The conversation that was shown for the program stays, read-only, and says that it ended (it is not thrown away with
                // the program, and the person is not left in a bare shell). Where it stays, the session it was in stays known too.
                if !self.thread_ended(None, cx) {
                    self.thread_identity = thread_session::Identity::default();
                    self.resumed_from = None;
                }
                if !self.tsp {
                    self.tsp_session.finish_shell_command();
                    if self.ask.as_ref().is_some_and(|a| a.id.is_some()) {
                        self.ask = None;
                        cx.emit(TerminalEvent::Asked);
                    }
                }
            }
            self.process = Some(process);
            self.cwd = cwd;
            cx.emit(TerminalEvent::Title);
            if let Some(program) = finished {
                self.typed_start = false;
                let took = self
                    .running_since
                    .take()
                    .map_or(Duration::ZERO, |since| since.elapsed());
                // A shell that says when its commands are over has said it already, with the status.
                if !(self.notify_commands && self.commands_heard) {
                    cx.emit(TerminalEvent::Finished { program, took });
                }
            }
            cx.notify();
        }
    }

    /// How far the program in the pane says it has got (`OSC 9;4`, `progress.rs`) as it is shown now, and for how long it has stood in that
    /// state: nothing for a program that says nothing, that took it back, that ended, or that has not said it again for thirty seconds (a
    /// killed program leaves no bar). The head of the pane and the rows that say how a tab stands read it each time they are drawn.
    pub fn progress(&self) -> Option<(crate::progress::Shown, Duration)> {
        self.progress.look(crate::widgets::now())
    }

    /// The program said how far it has got. The window is told when what is shown is another (a program that says the same ten times a
    /// second costs it nothing), and a look is kept for the time when nothing is said.
    fn hear_progress(&mut self, said: crate::progress::Progress, cx: &mut Context<Self>) {
        let now = crate::widgets::now();
        let state_of = |held: &crate::progress::Held| held.look(now).map(|(shown, _)| shown.state);
        let before = state_of(&self.progress);
        if self.progress.hear(said, now) {
            cx.emit(TerminalEvent::Progress);
        }
        match state_of(&self.progress) {
            None => self.progress_time = None,
            // The look that waits reads what is held each time it wakes: a new one is for another state (the bar that goes round steps, a
            // bar with a number only waits for its end), or for when there is none.
            state if state != before || self.progress_time.is_none() => self.keep_progress_time(cx),
            Some(_) => {}
        }
    }

    /// The program ended, or the shell said its command is over: what it said of its progress goes with it.
    fn end_progress(&mut self, cx: &mut Context<Self>) {
        if self.progress.clear() {
            cx.emit(TerminalEvent::Progress);
        }
        self.progress_time = None;
    }

    /// Looks at the pane again when it has to be while something is held, though the program says nothing: when what is held goes stale
    /// (and is let go of), and at each step of the bar that goes round. A word said again in between only moves the time of the end.
    fn keep_progress_time(&mut self, cx: &mut Context<Self>) {
        self.progress_time = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |this, _| this.progress.wake_in(crate::widgets::now(), crate::widgets::moves())) else { break };
                let Some(wait) = wait else { break };
                cx.background_executor().timer(wait).await;
                let Ok(more) = this.update(cx, |this, cx| {
                    let now = crate::widgets::now();
                    let stale = this.progress.look(now).is_none();
                    if stale {
                        this.progress.clear();
                    }
                    // The end of what was held, and a step of the bar that goes round, are news for the window; the time that passes for a
                    // bar with a number that has not run out is not.
                    let steps = crate::widgets::moves()
                        && this.progress.look(now).is_some_and(|(shown, _)| shown.state == crate::progress::State::Indeterminate);
                    if stale || steps {
                        cx.emit(TerminalEvent::Progress);
                    }
                    !stale
                }) else {
                    break;
                };
                if !more {
                    break;
                }
            }
        }));
    }

    /// The shell said a command is over. A command that ran longer than `told_after` is news when the person
    /// asked for that, once: the shell says each command's end once, and `osc` lets only the first of two through.
    fn command_done(&mut self, done: Finished, cx: &mut Context<Self>) {
        self.end_progress(cx);
        // The pane is this tall as the output ends, which is what "longer than two screens" is said of (`OutputLens::Long`), whatever
        // the pane is made later.
        crate::cmdblocks::note_block_ended(done.started, done.ended, done.exit, usize::from(self.rows));
        if !self.tsp {
            self.tsp_session.finish_shell_command();
            if self.ask.as_ref().is_some_and(|a| a.id.is_some()) {
                self.ask = None;
                cx.emit(TerminalEvent::Asked);
            }
        }
        // The line that brought a Thread back failed: the shell is in front, and the pane is no Thread to be saved as one.
        if matches!(done.exit, Some(code) if code != 0) {
            self.starting_record = None;
        }
        if matches!(done.exit, Some(code) if code != 0)
            && self.agent_session.is_none()
            && let Some((agent_label, session)) = self.carry_on_pending.take()
        {
            self.resuming_until = None;
            if self.status.as_ref().is_some_and(|s| s.serial == 0) {
                self.status = None;
            }
            // A Thread that did not come up has its card and what the agent said (`thread_ended`, below): that its session is gone is a guess, and a screen's.
            if self.chat_command.is_none() {
                self.note_quiet_line(&session_gone_note(&agent_label, &session), cx);
            }
        }
        // A shell that says its command is over has said that the program behind the conversation is gone, also where the pane's
        // foreground was never seen to change (a program that is not found is over before it could be looked at).
        if done.started.is_some() && (self.chat.is_some() || (!self.heard_chat && self.chat_command.is_some())) {
            self.thread_ended(done.exit, cx);
        }
        let Some(began) = done.started else {
            return;
        };
        self.commands_heard = true;
        // A mark that closes no line that began (the first prompt of a shell says one) has returned above. This one closes a line that ran, so what the next line runs is another run, however it is named; unless the line
        // was typed to something that runs inside the program in front, which says nothing of whether that program is over.
        if !self.began_inside_the_program(began) {
            self.commands_ended = self.commands_ended.saturating_add(1);
            self.line_ended_at = self.line_ended_at.max(done.ended);
        }
        cx.emit(TerminalEvent::CommandEnded);
        let took = Duration::from_millis(done.ended.saturating_sub(began));
        if !is_news(took, self.told_after, self.notify_commands) {
            return;
        }
        let failed = matches!(done.exit, Some(code) if code != 0);
        let text = match done.exit {
            Some(code) => tr_f!("Command finished: exit {code}", code = code),
            None => tr!("Command finished").to_string(),
        };
        cx.emit(TerminalEvent::CommandDone { failed, text });
    }

    /// Whether the line that began at `began` (by the clock of the marks) began after the program that is in front now came in front, so that it was typed to something that runs inside the program and is no
    /// line of the shell that began it: a shell that the program runs for the person (`sudo -s`, `script`, a login to a computer whose shell says the same marks), or a program that says marks of its own. Its
    /// end says nothing of whether that program is over, and only the end of the line that began the program does. Where no program is in front, or the one that is was last told to be in front before a line
    /// that was counted ended (that line was its line, and the same name that is in front now is a run that began after it, with no look of the server between), every line is the shell's own.
    fn began_inside_the_program(&self, began: u64) -> bool {
        let Some(since) = self.in_front_since else {
            return false;
        };
        let came = crate::marks::now().saturating_sub(since.elapsed().as_millis() as u64);
        came > self.line_ended_at && began > came
    }

    /// Whether the program worked for a while, and has stopped printing.
    pub fn went_quiet(&mut self, quiet: Duration, work: Duration) -> bool {
        self.activity.went_quiet(Instant::now(), quiet, work)
    }

    pub fn size(&self) -> (u16, u16) {
        (self.cols, self.rows)
    }

    /// Gives the screen its size, which comes from the space the pane has.
    /// Whether the text had to be laid out again is the answer.
    pub fn set_size(&mut self, cols: u16, rows: u16, cell_w: f32, cell_h: f32) -> bool {
        self.set_size_at(cols, rows, cell_w, cell_h, crate::widgets::now())
    }

    /// `set_size` at a time that is given, on the clock of the window's animations and waits (`widgets::now`), which a script can move; the time is what the setting `smooth_resize`
    /// counts the stillness of a size on, so that a test walks it with no sleep.
    pub(crate) fn set_size_at(&mut self, cols: u16, rows: u16, cell_w: f32, cell_h: f32, now: Instant) -> bool {
        let cols = cols.max(2);
        let rows = rows.max(1);
        let wanted = (cols, rows, cell_w as u16, cell_h as u16);
        let unchanged = !matches!(self.link, Link::Waiting { .. })
            && self.cols == cols
            && self.rows == rows
            && self.cell_w == cell_w
            && self.cell_h == cell_h
            && self.sent == Some(wanted);
        if self.cell_w != cell_w || self.cell_h != cell_h {
            // The sink that parses the pane's output moves the cursor past a picture by the rows and columns that the window draws it over.
            self.sink.set_cell(cell_w, cell_h);
        }
        self.cols = cols;
        self.rows = rows;
        self.cell_w = cell_w;
        self.cell_h = cell_h;
        let mut resized = false;
        if unchanged {
            let Some(mut term) = self.term.try_lock_unfair() else {
                return false;
            };
            let grid = (term.columns(), term.screen_lines());
            let pictures = self.sink.restores();
            if grid == (cols as usize, rows as usize) {
                // The pane is the size this window asked for: nothing is held by another window any more.
                self.cede.fits(pictures);
                return false;
            }
            // The grid is not the size that was asked for (`cede`). With no picture to explain it, it is put back at once, as it always was. A
            // picture of another size that put it there is not undone: the size is said again with a request for a picture beside it, and the
            // grid stays as the pane has it until the answer, so that the widths of the program do not flicker between two windows.
            match self.cede.differs(pictures, grid) {
                crate::cede::Step::Follow | crate::cede::Step::Wait => return false,
                crate::cede::Step::Ask => {
                    drop(term);
                    self.session.request(&Request::Resize {
                        pane: self.id,
                        cols: wanted.0,
                        rows: wanted.1,
                        cell_w: wanted.2,
                        cell_h: wanted.3,
                    });
                    self.session.request(&Request::Attach { pane: self.id, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
                    return false;
                }
                crate::cede::Step::Flip => {}
            }
            let was = term.columns();
            crate::osc::fit_history(&mut term, self.history_wanted(), cols as usize);
            #[cfg(windows)]
            crate::os_pty::resize_grid(&mut term, cols as usize, rows as usize);
            #[cfg(not(windows))]
            term.resize(GridSize {
                cols: cols as usize,
                rows: rows as usize,
            });
            crate::marks::resized(&mut term, was);
            self.sink.found.changed();
            resized = true;
            self.sent = None;
        } else {
            // This window's own space changed, or the server is to be told it again: what was known of another window holding the pane is over.
            self.cede.reset(self.sink.restores());
            let mut term = self.term.lock();
            if term.columns() != cols as usize || term.screen_lines() != rows as usize {
                let was = term.columns();
                crate::osc::fit_history(&mut term, self.history_wanted(), cols as usize);
                #[cfg(windows)]
                crate::os_pty::resize_grid(&mut term, cols as usize, rows as usize);
                #[cfg(not(windows))]
                term.resize(GridSize {
                    cols: cols as usize,
                    rows: rows as usize,
                });
                crate::marks::resized(&mut term, was);
                self.sink.found.changed();
                resized = true;
            }
        }
        if matches!(self.link, Link::Waiting { .. }) {
            // A pane that is drawn is looked at: its shell is asked for now.
            self.lazy_launch = false;
            self.launch();
        } else if self.size_held && self.sent.is_some() {
            // The window holds the size back for a move of the pane's edge (`hold_size`): the text above has it, and the program is told when the hold is let go. A program that was told no size is not held:
            // it is not drawing yet.
        } else if self.settle.frame(wanted, self.sent, self.smooth_resize, now) == crate::resize_settle::Say::Now {
            // The text above has the size at this frame whatever the setting says; the setting is only whether the program is told it now or when it has stood still (b3500).
            self.session.request(&Request::Resize {
                pane: self.id,
                cols: wanted.0,
                rows: wanted.1,
                cell_w: wanted.2,
                cell_h: wanted.3,
            });
            self.sent = Some(wanted);
        }
        resized
    }

    /// The program is told only a size that stood still for a moment (`terminal.smooth_resize`), or every size as the pane takes it. A size that was held back when it is turned off is
    /// told at the next frame.
    pub fn set_smooth_resize(&mut self, on: bool) {
        self.smooth_resize = on;
    }

    /// Holds the size of the pane back from the program (`true`) while the window moves the pane's edge itself, as the tab list does when it comes or goes, or lets it go (`false`). Unlike
    /// `smooth_resize` this is not a stillness that is waited for (a pane whose grid takes a new width every 140 ms would be told in between): nothing is told until the hold is let go, and the
    /// frame after it tells the program the size the pane has then, once. The copy of the screen that the window shows follows the pane at every frame either way.
    pub fn hold_size(&mut self, held: bool) {
        self.size_held = held;
    }

    /// The columns and rows that the program was last told (a window test of a move that must tell it once reads it).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn told_size(&self) -> Option<(u16, u16)> {
        self.sent.map(|(cols, rows, ..)| (cols, rows))
    }

    /// Whether the pane holds a size back until it has stood still (a test of the way the setting reaches the panes reads it).
    #[cfg(test)]
    pub(crate) fn smooth_resize(&self) -> bool {
        self.smooth_resize
    }

    /// How long until the size that the program was not told yet has stood still long enough to be told, while the setting holds one back: the window draws the pane again then, because
    /// a pane that is not drawn lays nothing out and tells nobody anything.
    pub fn size_wait(&self) -> Option<Duration> {
        self.settle.due(crate::widgets::now())
    }

    /// The server's picture of the pane at this size, put in by hand (what the other window's size looks like to this one in a test).
    #[cfg(test)]
    pub(crate) fn picture_for_test(&self, cols: u16, rows: u16, text: &str) {
        self.sink.put_in_picture(cols, rows, text.as_bytes());
    }

    /// The size that another window holds this window's pane at (columns, rows), while one does: the view says so in a note.
    pub fn ceded(&self) -> Option<(u16, u16)> {
        self.cede.held().map(|(cols, rows)| (cols as u16, rows as u16))
    }

    /// The click on that note: this window asks for the size of its own space as an ask that is new though it is the same words (an `Attach` that
    /// says a size), so the pane has it and the other windows are shown the pane at it. The grid is put at that size in the next frame, and the
    /// size is said again as an ordinary ask, which the server takes: the pane is this window's now.
    pub fn take_size(&mut self) {
        if self.cede.held().is_none() {
            return;
        }
        self.cede.reset(self.sink.restores());
        self.session.request(&Request::Attach { pane: self.id, cols: self.cols, rows: self.rows, cell_w: self.cell_w as u16, cell_h: self.cell_h as u16 });
        self.sent = None;
    }

    /// Asks the server to start the shell, at the size the pane has now.
    fn launch(&mut self) {
        if self.hold_launch || self.lazy_launch {
            return;
        }
        let Link::Waiting { cwd, input } = &mut self.link else {
            return;
        };
        let wanted = (self.cols, self.rows, self.cell_w as u16, self.cell_h as u16);
        self.session.spawn(Spawn {
            pane: self.id,
            cols: wanted.0,
            rows: wanted.1,
            cell_w: wanted.2,
            cell_h: wanted.3,
            cwd: cwd.take().map(|dir| dir.to_string_lossy().into_owned()),
            input: input.take(),
            scrollback: self.scrollback,
            history_at_once: self.history_at_once,
            shell_integration: self.shell_integration,
            tsp: self.tsp,
            revive: self.revive,
            parent_pane: None,
            program: self.program.clone(),
        });
        self.link = Link::Live;
        self.sent = Some(wanted);
        self._grace = None;
        crate::start_log::note("pane_spawn", self.id);
        // What was typed while the shell waited to be asked for goes out once, behind the request that starts it (the server takes the two in
        // the order they were sent): nothing of it is kept, so a pane that is started again is never sent it a second time (`b510`).
        let held = std::mem::take(&mut *self.held_input.borrow_mut());
        if !held.is_empty() {
            self.session.input(self.id, &held);
            #[cfg(test)]
            self.handed_on.borrow_mut().push(held);
        }
    }

    pub fn mode(&self) -> TermMode {
        *self.term.lock().mode()
    }

    /// Structured Tern Surface Protocol state (`OSC 7770` nodes and active ask) for this pane.
    pub fn tsp(&self) -> &crate::tsp::Session {
        &self.tsp_session
    }

    /// Mutable access to the pane's Tern Surface Protocol state (for collapsing/expanding node cards).
    pub fn tsp_mut(&mut self) -> &mut crate::tsp::Session {
        &mut self.tsp_session
    }

    /// True when `process` is a passive log/stream viewer (`cat`, `curl`, `git`, `less`, etc.) whose stdout
    /// must not spoof `OSC 7770` TSP agent state or asks.
    pub fn is_passive_viewer_process(process: Option<&str>) -> bool {
        let Some(raw) = process else { return false };
        let name = crate::os_paths::last_part(raw.split_whitespace().next().unwrap_or(raw));
        matches!(
            name,
            "cat"
                | "bat"
                | "less"
                | "more"
                | "head"
                | "tail"
                | "curl"
                | "wget"
                | "git"
                | "grep"
                | "rg"
                | "sed"
                | "awk"
                | "jq"
                | "strings"
                | "xxd"
                | "hexdump"
        )
    }

    /// Whether an incoming `OSC 7770` [`crate::tsp::Event`] should be accepted on this pane.
    pub fn allows_tsp_event(&self, event: &crate::tsp::Event) -> bool {
        if self.tsp {
            return true;
        }
        if Self::is_passive_viewer_process(self.process.as_deref()) {
            return false;
        }
        if matches!(event, crate::tsp::Event::Ask { .. }) && !self.tsp_session.has_running_task() {
            return false;
        }
        true
    }

    /// Returns the output text for a TSP node by `id`: prefers the structured output carried on the node, and falls back
    /// to the terminal rows between the node's start and end lines.
    pub fn tsp_node_output(&self, id: &str) -> Option<String> {
        let node = self.tsp_session.node(id)?;
        if let Some(output) = node.output().filter(|s| !s.is_empty()) {
            return Some(output.to_string());
        }
        let term = self.term.lock();
        let history = term.history_size() as i32;
        let start = node.line() - history;
        let end = node.end_line().unwrap_or(node.line()).max(node.line()) - history;
        let top = -(term.history_size() as i32);
        let bottom = term.screen_lines() as i32 - 1;
        let mut lines = Vec::new();
        for row in start.max(top)..=end.min(bottom) {
            // A row as the pane shows it, with the marks that go on the letters (`snapshot::row_text_of`).
            let text = crate::snapshot::row_text_of(term.grid(), row);
            if !text.is_empty() {
                lines.push(text);
            }
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Whether this terminal pane is TSP-active (started with TSP enabled or has received `OSC 7770` / APC TSP state).
    pub fn is_tsp_active(&self) -> bool {
        self.tsp || self.tsp_session.is_active() || self.ask.is_some()
    }

    /// What bytes a Stop / cancel action should write to the terminal next: on a TSP-active pane, the first Stop sends
    /// `tsp::Command::Cancel` (`OSC 7770 ; cmd ; {"type":"cancel"} ST`) before a subsequent Stop falls back to `SIGINT`.
    pub fn stop_bytes(&mut self) -> Vec<u8> {
        if self.is_tsp_active() {
            self.tsp_session.next_stop_bytes()
        } else {
            b"\x03".to_vec()
        }
    }

    /// Stops / cancels the active turn in this terminal pane, writing `tsp::Command::Cancel` first on a TSP-active pane
    /// before falling back to `SIGINT` (`\x03`). Returns the bytes written.
    pub fn stop(&mut self, cx: &mut Context<Self>) -> Vec<u8> {
        let bytes = self.stop_bytes();
        self.write(bytes.clone());
        if self.ask.as_ref().is_some_and(|ask| ask.id.is_some()) {
            self.tsp_session.clear_ask();
            self.ask = None;
            cx.emit(TerminalEvent::Asked);
        }
        cx.notify();
        bytes
    }

    /// Answers an active `OSC 7770` ask with `value`, writing `tsp::Command::Answer { id, value }` to the pty and clearing
    /// the ask. Returns `true` when an `OSC 7770` ask was answered.
    pub fn reply_tsp_ask(&mut self, value: &str, cx: &mut Context<Self>) -> bool {
        let Some(ask) = self.ask.as_ref().filter(|ask| ask.id.is_some()) else {
            return false;
        };
        let application = self.mode().contains(TermMode::APP_CURSOR);
        for press in ask.reply_press(value) {
            self.write(press.bytes(application));
        }
        self.tsp_session.clear_ask();
        self.ask = None;
        cx.emit(TerminalEvent::Asked);
        cx.notify();
        true
    }

    /// Clears the active `OSC 7770` ask after its answer was sent via `Press::Text`.
    pub fn clear_tsp_ask(&mut self, cx: &mut Context<Self>) {
        if self.ask.as_ref().is_some_and(|ask| ask.id.is_some()) {
            self.tsp_session.clear_ask();
            self.ask = None;
            cx.emit(TerminalEvent::Asked);
            cx.notify();
        }
    }

    /// How long before `now` something a person does went from this window into the program: what the server counts as a person typing, so that
    /// the two agree about one pane. None where nothing did since the pane was made, and focus reports, which nobody typed, are not counted.
    /// The moment is given, so that this and another length of time are taken at one instant and not a few milliseconds apart.
    pub fn typed_since(&self, now: Instant) -> Option<Duration> {
        self.typed_at.get().map(|at| now.saturating_duration_since(at))
    }

    /// Whether a line was sent into the program in front since it began: a Return reached it outside a paste that is bracketed (`sends_a_line`). What was
    /// typed before the program was in front went to the shell, and the line that starts an agent travels with the start (`Spawn::input`), not through `write`,
    /// so an agent that was only started has sent nothing. Words typed into its box, a click and the wheel send no message, and a Thread that finds no earlier
    /// session for a screen like that has lost nothing (`Workspace::screen_is_untouched`).
    pub fn sent_into_program(&self) -> bool {
        self.sent_at.get().is_some_and(|at| self.running_since.is_none_or(|began| at >= began))
    }

    /// When a Return last went from this window into the program (`sent_at`), none until one did: what the ask ahead of a press (`workspace::switch_ahead`) counts a line by, so that a screen is
    /// asked once for each line sent into it.
    pub fn last_line_sent(&self) -> Option<Instant> {
        self.sent_at.get()
    }

    /// Whether the program is running and is not being brought back: it was asked for, it is not held for its slot in a line of agents that
    /// start one after another, and it is not in the first moments of resuming a session.
    pub fn is_up(&self) -> bool {
        matches!(self.link, Link::Live) && !self.hold_launch && self.resuming_until.is_none_or(|until| Instant::now() >= until)
    }

    /// Whether the server was asked to start the pane's shell: a pane that is new, or brought back, is not the server's until its first frame (or the slot it is held for), and a word about
    /// it that comes sooner is one the server answers with `no such pane`.
    pub fn has_started(&self) -> bool {
        !matches!(self.link, Link::Waiting { .. })
    }

    /// Says that a person typed into this pane `ago` ago, as a test has it (the clock of a test is not one that a key is waited for with).
    #[cfg(test)]
    pub(crate) fn typed_for_test(&self, ago: Duration) {
        self.typed_at.set(Instant::now().checked_sub(ago));
    }

    /// Says that a person typed a line into this pane and sent it with a Return `ago` ago, as a test has it.
    #[cfg(test)]
    pub(crate) fn sent_for_test(&self, ago: Duration) {
        self.typed_for_test(ago);
        self.sent_at.set(Instant::now().checked_sub(ago));
    }

    /// Sends bytes to the program as if they were typed. Whether they were sent (see `Session::input`): bytes that are typed while the pane's
    /// login shell is not asked for yet are kept and go out with its start (`held_input`), and say that they were not sent now.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) -> bool {
        self.write_as(bytes, None)
    }

    /// `write`, with the line asked to tell what became of the bytes (`attempt`, `Session::input_marked`): a Thread's message of the person's goes this way and nothing else does.
    fn write_as(&self, bytes: impl Into<Cow<'static, [u8]>>, attempt: Option<Attempt>) -> bool {
        let bytes = bytes.into();
        if bytes.is_empty() || (self.replaying.get() && crate::server::window_write(&bytes).is_typing()) {
            return false;
        }
        #[cfg(test)]
        self.written.borrow_mut().push(bytes.to_vec());
        if crate::server::window_write(&bytes).is_typing() {
            let now = Instant::now();
            self.typed_at.set(Some(now));
            if sends_a_line(&bytes) {
                self.sent_at.set(Some(now));
            }
            // The agent in this pane is asleep (`hold_typing_for_wake`): a key is for the agent that is coming back, so it waits for the agent's prompt, whole and in order.
            if let Some(held) = self.wake_hold.borrow_mut().as_mut() {
                if held.len() + bytes.len() <= MOST_HELD {
                    held.extend_from_slice(&bytes);
                }
                return false;
            }
        }
        if matches!(self.link, Link::Waiting { .. }) {
            self.hold(&bytes);
            return false;
        }
        match attempt {
            Some(attempt) => self.session.input_marked(self.id, &bytes, attempt),
            None => self.session.input(self.id, &bytes),
        }
    }

    /// From now on what a person types into this pane is kept, in order, and not sent: the agent that was in it was let go of (`workspace::asleep_watch`), and the first key brings
    /// it back, with the keys behind the line that does (`type_behind_wake`, `release_wake_hold`). What is not typing (a report of the window's focus, of the mouse) goes out as before.
    pub fn hold_typing_for_wake(&self) {
        self.wake_hold.borrow_mut().get_or_insert_with(Vec::new);
    }

    /// Whether a person has typed since typing was held for a wake (`hold_typing_for_wake`): the first key of one who came back to a pane whose agent sleeps.
    pub fn typing_waits_for_wake(&self) -> bool {
        self.wake_hold.borrow().as_ref().is_some_and(|held| !held.is_empty())
    }

    /// Whether typing is held for a wake at all (`hold_typing_for_wake`), with keys kept or none yet.
    pub fn is_holding_for_wake(&self) -> bool {
        self.wake_hold.borrow().is_some()
    }

    /// Types `line` and a Return into the pane's shell, as a restart types the line of an agent (`Link::Waiting` aside), and keeps holding what is typed behind it, for the agent's
    /// prompt (`release_wake_hold`). Whether the line was sent.
    pub fn type_behind_wake(&self, line: &str) -> bool {
        let mut typed = line.as_bytes().to_vec();
        typed.push(b'\r');
        #[cfg(test)]
        self.written.borrow_mut().push(typed.clone());
        self.session.input(self.id, &typed)
    }

    /// Sends what was kept for the wake, in order, and ends the hold: the agent's prompt is up, or the wake was given up and the shell has the keys. Whether anything was sent.
    pub fn release_wake_hold(&self) -> bool {
        let Some(held) = self.wake_hold.borrow_mut().take() else {
            return false;
        };
        !held.is_empty() && self.write(held)
    }

    /// What typing is kept for a wake, and whether the pane holds it at all, for a test.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn kept_for_wake(&self) -> Option<Vec<u8>> {
        self.wake_hold.borrow().clone()
    }

    /// Puts typing into the pane off while the window shows it as it was (`replay`), and on again at Now.
    pub fn set_replaying(&self, on: bool) {
        self.replaying.set(on);
    }

    /// Whether what is typed now into this pane is kept for its start and not lost: the pane has not been started, and what will start in it is
    /// the login shell, with no command typed into it, no program in its place and no agent to bring back (`b510`: a pane whose program is not a
    /// shell is sent nothing, as before).
    fn holds_typing(&self) -> bool {
        let Link::Waiting { input: None, .. } = &self.link else {
            return false;
        };
        self.program.is_none()
            && self.chat_command.is_none()
            && self.resumed_from.is_none()
            && self.status.is_none()
            && self.resuming_until.is_none()
            && !self.hold_launch
    }

    /// Keeps `bytes` for the start of the pane's shell when the pane holds typing (`holds_typing`): at most `MOST_HELD` in all, and what does not
    /// fit is dropped whole.
    fn hold(&self, bytes: &[u8]) {
        if !self.holds_typing() {
            return;
        }
        let mut held = self.held_input.borrow_mut();
        if held.len() + bytes.len() <= MOST_HELD {
            held.extend_from_slice(bytes);
        }
    }

    /// What is kept for the start of the pane's shell, for a test.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn held_typing(&self) -> Vec<u8> {
        self.held_input.borrow().clone()
    }

    /// What the start of the pane handed to the session out of what was kept, one entry for each time it did, for a test.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn handed_on_at_start(&self) -> Vec<Vec<u8>> {
        self.handed_on.borrow().clone()
    }

    /// What the pane was asked to send since it was made, one entry for each call of `write`, for a test.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn written_bytes(&self) -> Vec<Vec<u8>> {
        self.written.borrow().clone()
    }

    /// Text that comes from somewhere else than one plain key (a paste, a drop, the text of an input method, what a menu or a hint
    /// puts in): the same as `input_typed`, and what stood ahead of the host (`echo_ahead`) goes, for it is not known where the next
    /// letter goes until the host has printed this.
    pub fn input(&self, bytes: impl Into<Cow<'static, [u8]>>) -> bool {
        self.ahead.borrow_mut().pressed(false, self.session.round_trip(), Instant::now());
        self.input_typed(bytes)
    }

    /// Typing: the same, and the view jumps back to the live screen. Says whether it was sent. A key's bytes come here, so that what
    /// the pane shows at once for a letter (`echo_ahead`) is not undone by the send that it belongs to.
    pub fn input_typed(&self, bytes: impl Into<Cow<'static, [u8]>>) -> bool {
        // A pane whose line is cut is sent nothing and keeps nothing (`Session::input`), so a key that is typed there changes nothing: the history that is being read and the lines that are
        // selected stay as they are, until the line is back.
        if !(self.lost || self.reconnecting) {
            let mut term = self.term.lock();
            if term.grid().display_offset() != 0 {
                term.scroll_display(Scroll::Bottom);
            }
            // What was selected is about to change under the highlight.
            term.selection = None;
        }
        self.write(bytes)
    }

    /// How long the computer this pane is on takes to answer, as the window last measured it: none for a pane on this Mac, and for a
    /// measure that is old (`Session::round_trip`).
    pub fn link_round_trip(&self) -> Option<Duration> {
        self.session.round_trip()
    }

    /// What stands ahead of the host on this pane (`echo_ahead`). It is borrowed for as short a time as the caller can: a frame and a
    /// key both go through it, one after the other and never inside each other.
    pub fn ahead(&self) -> std::cell::RefMut<'_, crate::echo_ahead::Ahead> {
        self.ahead.borrow_mut()
    }

    pub fn paste(&self, text: &str) {
        self.input(paste_bytes(self.mode(), text));
    }

    pub fn focus_changed(&self, focused: bool) {
        let mut term = self.term.lock();
        term.is_focused = focused;
        let mode = *term.mode();
        drop(term);
        if let Some(report) = focus_report(mode, focused) {
            self.write(report);
        }
    }

    pub fn scroll(&self, scroll: Scroll) {
        self.term.lock().scroll_display(scroll);
    }

    pub fn clear_scrollback(&self) {
        take_light_offset(self.computer().as_deref(), self.id);
        let mut term = self.term.lock();
        term.grid_mut().clear_history();
        self.sink.found.changed();
    }

    /// Lets go of all but the last few lines of the history, for a terminal
    /// in a tab that is in the background: each line of a wide terminal is
    /// kilobytes, and ten thousand of them are tens of megabytes, twice over
    /// (the server has its own). What is let go of is not lost: the server
    /// has it, and `restore` brings it back. Whether anything was let go of.
    pub fn lighten(&mut self) -> bool {
        if self.light || self.scrollback <= LIGHT_LINES {
            return false;
        }
        self.light = true;
        self.sink.keeps(LIGHT_LINES);
        let offset = {
            let mut term = self.term.lock();
            let offset = self.without_title_news(|| lighten_term(&mut term));
            self.sink.found.changed();
            offset
        };
        remember_light_offset(self.computer().as_deref(), self.id, offset);
        true
    }

    /// The look at the rows of a conversation that is out of sight, once a second: they go to a file when nothing has read them for a while, or at once for a system that is
    /// short of memory, and the first read after that brings them back (`chat::Rows::look`). `may_write` says whether this look may spend the time of a write. Whether rows went, so that
    /// the allocator is asked for what they held.
    pub fn let_go_of_rows(&mut self, eager: bool, may_write: bool) -> bool {
        self.chat.as_mut().is_some_and(|chat| chat.items.look_asking(eager, may_write, ask_what_the_saves_ask))
    }

    /// Takes the history back, from the server, for a tab that is come back
    /// to: the screen is asked for again, with all that is behind it.
    pub fn restore(&mut self) {
        if !self.light {
            return;
        }
        self.light = false;
        self.sink.keeps(self.scrollback);
        // Nothing is behind what is held while it is less than all that was kept: only a history that
        // came up to it may have lost lines (and the server has them).
        let cut = {
            let mut term = self.term.lock();
            let cut = self.without_title_news(|| prepare_restore_term(&mut term, self.scrollback));
            self.sink.found.changed();
            cut
        };
        let ask_server = self.restore_asks(cut);
        if !ask_server {
            take_light_offset(self.computer().as_deref(), self.id);
        }
        // A terminal that is not up (still to start, or its server gone) has
        // nothing to be asked; one that is being reconnected asks for itself.
        if ask_server {
            self.session.request(&Request::Attach {
                pane: self.id,
                cols: 0,
                rows: 0,
                cell_w: 0,
                cell_h: 0,
            });
        }
    }

    /// Whether giving the history back asks the server for it, as `restore` does where `cut` says that lines may have been let go of: a terminal that is not up (still to start, or its server
    /// gone) has nothing to be asked, and one that is being reconnected asks for itself.
    fn restore_asks(&self, cut: bool) -> bool {
        cut && matches!(self.link, Link::Live) && !self.lost && !self.reconnecting
    }

    /// Whether most of the history is let go of at the moment.
    pub fn is_light(&self) -> bool {
        self.light
    }

    /// Runs `set`, which changes the options of the emulator while the screen is locked (`lighten_term`, `prepare_restore_term`), and takes back the news
    /// about the title that the change made. The emulator says its title again whenever its options change, and says that it has none (`ResetTitle`) when it
    /// holds none: that is no word of the program. A Thread's title that was put back from the file (`keep_thread_title`) is the pane's and the emulator never
    /// heard it, so the reset took it away once the tab had waited behind another for `LIGHT_AFTER`, and the tab and the head said the agent's name (`fix256b`).
    /// What a program says is in the inbox before the change or comes after it: nothing can say a title while the screen is locked.
    fn without_title_news<R>(&self, set: impl FnOnce() -> R) -> R {
        let before = self.inbox.lock().map_or(0, |inbox| inbox.len());
        let done = set();
        if let Ok(mut inbox) = self.inbox.lock() {
            let mut at = 0;
            inbox.retain(|news| {
                at += 1;
                at <= before || !matches!(news, Incoming::Pty(PtyEvent::Title(_) | PtyEvent::ResetTitle))
            });
        }
        done
    }

    /// How many lines of history are held here.
    pub fn history(&self) -> usize {
        self.term.lock().history_size()
    }

    /// The rows of history that this terminal is meant to keep before the width of the pane cuts them (`osc::rows_kept`): the person's rows, or the few that it holds while it is out of sight.
    fn history_wanted(&self) -> usize {
        if self.light { LIGHT_LINES } else { self.scrollback }
    }

    /// Forgets the history and has the shell redraw its prompt at the top.
    pub fn clear_screen(&self) {
        self.clear_scrollback();
        // Ctrl-L.
        self.input(&b"\x0c"[..]);
    }

    pub fn begin_selection(&self, kind: SelectionType, point: Point, side: Side) {
        self.term.lock().selection = Some(Selection::new(kind, point, side));
    }

    pub fn update_selection(&self, point: Point, side: Side) {
        if let Some(selection) = self.term.lock().selection.as_mut() {
            selection.update(point, side);
        }
    }

    /// Takes the selection on to `point`, as a click with Shift does, and says whether there was a selection to take.
    pub fn extend_selection(&self, point: Point, side: Side) -> bool {
        match self.term.lock().selection.as_mut() {
            Some(selection) => {
                selection.update(point, side);
                true
            }
            None => false,
        }
    }

    pub fn selection_text(&self) -> Option<String> {
        selected_text(&self.term.lock())
    }

    /// How many rows the selection takes up, nothing when none is selected (or only blanks are): what the buttons over a
    /// selection need, asked with every frame, without building the text of it.
    pub fn selection_rows(&self) -> Option<usize> {
        selected_rows(&self.term.lock())
    }

    /// Brings a pane that was scrolled back down to the live screen, as typing does.
    pub fn show_live_screen(&self) {
        let mut term = self.term.lock();
        if term.grid().display_offset() != 0 {
            term.scroll_display(Scroll::Bottom);
        }
    }

    pub fn select_all(&self) {
        let mut term = self.term.lock();
        let top = term.grid().topmost_line();
        let bottom = term.grid().bottommost_line();
        let last = term.grid().last_column();
        let mut selection = Selection::new(SelectionType::Simple, Point::new(top, Column(0)), Side::Left);
        selection.update(Point::new(bottom, last), Side::Right);
        term.selection = Some(selection);
    }

    /// Scrolls to the prompt before the one at the top of the view, or after it, and says whether there was one to go to.
    /// Past the last prompt the way on is to the end, where the shell is typed at (for a shell that has marked any).
    pub fn jump_to_prompt(&self, previous: bool) -> bool {
        let mut term = self.term.lock();
        let top = Line(-(term.grid().display_offset() as i32));
        let blocks = Blocks::of(&term);
        let wanted = if previous { blocks.previous_prompt(top) } else { blocks.next_prompt(top) };
        match wanted {
            Some(line) => marks::show_at_top(&mut term, line),
            None if !previous && blocks.has_prompts() && term.grid().display_offset() > 0 => {
                term.scroll_display(Scroll::Bottom);
                true
            }
            None => false,
        }
    }

    /// Selects what the last command that printed anything printed, and says whether the shell has told enough to find it.
    pub fn select_last_output(&self) -> bool {
        let mut term = self.term.lock();
        let last = term.grid().last_column();
        let Some(selection) = Blocks::of(&term).last_with_output().and_then(|block| block.output_selection(last)) else {
            return false;
        };
        term.selection = Some(selection);
        true
    }

    /// Whether the shell in this pane has said where any prompt is: what a block command that found nothing says depends on it (a pane
    /// whose shell marks nothing is told what turns the marks on, one that marks them is told what is missing).
    pub fn marks_prompts(&self) -> bool {
        Blocks::of(&self.term.lock()).has_prompts()
    }

    /// The last line that the last command printed, when it failed (`Blocks::last_failed_line`): what a program that would not start said at the
    /// end, which the card of a start that did not come up names as its reason. None where the shell marks nothing or the command printed nothing.
    pub fn last_failed_line(&self) -> Option<String> {
        let term = self.term.lock();
        self.blocks(&term).last_failed_line(&term)
    }

    /// Selects the output, or the command, of the block that has this row in it, with the selection the terminal has for
    /// anything else (so it is copied, extended and cleared as any is), and says whether there was something to select.
    pub fn select_block(&self, line: Line, part: Part) -> bool {
        let mut term = self.term.lock();
        let last = term.grid().last_column();
        let blocks = Blocks::of(&term);
        let selection = blocks.block_at(line).and_then(|block| match part {
            Part::Output => block.output_selection(last),
            Part::Command => Some(block.command_selection(last)),
        });
        let Some(selection) = selection else {
            return false;
        };
        term.selection = Some(selection);
        true
    }

    /// Packages a failed command block (`exit_code != 0`) at `line` with its command, exit code, working directory,
    /// and last 50 lines of output for sending to a Chat pane.
    pub fn package_block_error(&self, line: Line) -> Option<String> {
        let term = self.term.lock();
        let blocks = Blocks::of(&term);
        let block = blocks.block_at(line)?;
        let fallback_cwd = self.cwd.as_ref().map(|p| p.to_string_lossy().into_owned());
        block.package_error(&term, fallback_cwd.as_deref())
    }

    /// Formats the output of the command block at `line` through `lens` (`OutputLens::Json` or `OutputLens::Stacktrace`).
    pub fn block_lens_text(&self, line: Line, lens: crate::blocks::OutputLens) -> Option<String> {
        let term = self.term.lock();
        let blocks = Blocks::of(&term);
        let block = blocks.block_at(line)?;
        let output = block.output_text(&term)?;
        Some(crate::blocks::apply_lens(&output, lens))
    }

    /// The text of what the block at `line` printed, as the rows hold it: what the lenses of a program (a tree, a table) read when they are asked
    /// for. Nothing is run again.
    pub fn block_output_text(&self, line: Line) -> Option<String> {
        let term = self.term.lock();
        let blocks = Blocks::of(&term);
        blocks.block_at(line)?.output_text(&term)
    }

    /// Whether the block that began at `key` is folded to its first and last rows (`OutputLens::Long`).
    pub fn is_folded(&self, key: u64) -> bool {
        self.folds.contains(&key)
    }

    /// Folds the block that began at `key`, or shows it whole again. The grid is not touched: the pane shows other rows. A pane that is
    /// scrolled back keeps its first row where it is (`keep_top`): the pane is counted up from its last row, which is the live prompt's
    /// at the foot, and a pane that is up in the history would otherwise see the rows above the block, its first row among them, jump down by
    /// the rows that the fold took out.
    pub fn set_folded(&mut self, key: u64, folded: bool) {
        let top = self.top_line_when_scrolled_back();
        // A pane that is at the foot because a fold of this very block made everything fit gives its first row back when the block is shown whole
        // again, if no byte was written to the grid since (the pane is then in the same state as the fold left it, and the person has not scrolled
        // to anywhere that the foot does not hold). Any other change of a fold forgets it.
        let version = self.sink.found.version();
        let back = match (folded, top, self.fold_return.take()) {
            (false, None, Some(back)) if back.key == key && back.version == version => Some(back.top),
            _ => None,
        };
        self.folds.retain(|&at| at != key);
        if folded {
            self.folds.push(key);
            if self.folds.len() > MOST_FOLDS {
                self.folds.remove(0);
            }
        }
        if let Some(top) = top.or(back) {
            self.keep_top(top);
        }
        if folded && let Some(top) = top && self.term.lock().grid().display_offset() == 0 {
            self.fold_return = Some(FoldReturn { key, top, version });
        }
    }

    /// The grid line that the first row of the pane shows (the first line a fold's row stands for, when that is what the first row is), when
    /// the pane is scrolled back; none at the foot, where the pane is held by its last row.
    fn top_line_when_scrolled_back(&self) -> Option<i32> {
        let term = self.term.lock();
        let offset = term.grid().display_offset();
        if offset == 0 {
            return None;
        }
        let shown = self.screen_in(&term, self.shown_folds());
        Some(shown.and_then(|screen| screen.lines()).map_or(-(offset as i32), |(first, _)| first))
    }

    /// Scrolls the pane, as the folds are now, so that its first row is the one that shows the grid line `top` (`long_fold::offset_keeping_top`).
    fn keep_top(&self, top: i32) {
        let keys = self.shown_folds();
        let mut term = self.term.lock();
        let hidden = long_fold::hidden_with(&term, keys, || self.blocks(&term));
        let grid = term.grid();
        let (first, last, rows) = (grid.topmost_line().0, grid.bottommost_line().0, term.screen_lines());
        let wanted = if hidden.is_empty() { usize::try_from(-top).unwrap_or(0) } else { long_fold::offset_keeping_top(&hidden, first, last, rows, top) };
        let now = term.grid().display_offset();
        if wanted != now {
            term.scroll_display(Scroll::Delta(wanted as i32 - now as i32));
        }
    }

    /// The blocks of the grid as it is now, which `term` (this terminal's own, locked by the caller) is: read from its rows again only when the
    /// rows have been written into since they were last asked for (`cmdblocks::Found`).
    pub fn blocks(&self, term: &Term<Proxy>) -> Arc<Blocks> {
        self.sink.found.of(term)
    }

    /// What the pane shows of `term` when the blocks of these `keys` are folded (`long_fold::screen_with`), with the blocks that are kept.
    pub fn screen_in(&self, term: &Term<Proxy>, keys: &[u64]) -> Option<long_fold::Screen> {
        long_fold::screen_with(term, keys, || self.blocks(term))
    }

    /// The rows of the terminal were written into by someone who is not the sink or this terminal's own resize: a test that prints into
    /// `term` itself says so, as the sink does.
    #[cfg(test)]
    pub(crate) fn grid_changed(&self) {
        self.sink.found.changed();
    }

    /// The state the grid is in, for a test that says which writes move it.
    #[cfg(test)]
    pub(crate) fn grid_version(&self) -> u64 {
        self.sink.found.version()
    }

    /// The folds that the pane draws: none while a picture stands in it, whose place is told in lines of the grid and which a fold would
    /// leave in the wrong row. The folds are kept, and are drawn again when the pictures are gone.
    pub fn shown_folds(&self) -> &[u64] {
        if self.folds.is_empty() || self.images.lock().is_ok_and(|store| !store.placements().is_empty()) {
            return &[];
        }
        &self.folds
    }

    /// What the pane shows when some blocks are folded: which row of the grid is on each row of the pane, and which rows stand for
    /// the ones that are left out. Nothing when no block is folded, or the program has a screen of its own.
    pub fn fold_screen(&self) -> Option<long_fold::Screen> {
        let keys = self.shown_folds();
        if keys.is_empty() {
            return None;
        }
        self.screen_in(&self.term.lock(), keys)
    }

    /// Scrolls the pane by `rows` of what it shows (up into the history when positive): a row that stands for a fold is one row, however
    /// many lines of the grid it leaves out, so that the pane goes past it as past any other. A pane whose first row is the first of the
    /// history goes no further up, one row at a time as it is asked: the grid's own limit counts the left-out lines too, so a pane that
    /// went by it would have to be turned back by as many rows again before it moved.
    pub fn scroll_rows(&self, rows: i32) {
        let keys = self.shown_folds();
        let mut term = self.term.lock();
        let lines = match self.screen_in(&term, keys) {
            Some(screen) => {
                let grid = term.grid();
                let (top, bottom, pane) = (grid.topmost_line().0, grid.bottommost_line().0, term.screen_lines());
                let mut anchor = pane as i32 - 1 - grid.display_offset() as i32;
                let mut moved = 0;
                for _ in 0..rows.unsigned_abs() {
                    let at_the_top = long_fold::Screen::new(screen.hidden.clone(), top, bottom, anchor, pane).lines().is_some_and(|(first, _)| first <= top);
                    if rows > 0 && at_the_top {
                        break;
                    }
                    let step = long_fold::lines_for(&screen.hidden, top, bottom, anchor, rows.signum());
                    anchor -= step;
                    moved += step;
                }
                moved
            }
            None => rows,
        };
        term.scroll_display(Scroll::Delta(lines));
    }

    ///Builds a collapsed single-line `TransientPrompt` header for `tick` when `transient_prompts` is enabled
    /// and the prompt is a collapsible historical prompt.
    pub fn transient_prompt_for_tick(&self, tick: &crate::cmdblocks::Tick) -> Option<crate::cmdblocks::TransientPrompt> {
        if !self.transient_prompts {
            return None;
        }
        let term = self.term.lock();
        let ranges = crate::marks::prompt_ranges(&term);
        if ranges
            .iter()
            .find(|r| r.end_line == tick.command_line)
            .is_some_and(|r| !r.is_collapsible())
        {
            return None;
        }
        let fallback_cwd = self.cwd.as_ref().map(|p| p.to_string_lossy().into_owned());
        Some(crate::cmdblocks::transient_tick_header(&term, tick, fallback_cwd.as_deref()))
    }

    /// The visible screen as plain text, for tests and for "copy screen". A folded block is what the pane shows of it: its first and
    /// last rows and the row that says how many are left out.
    pub fn screen_text(&self) -> String {
        #[cfg(test)]
        SCREEN_READS.with(|reads| reads.set(reads.get() + 1));
        let term = self.term.lock();
        let grid = term.grid();
        let offset = grid.display_offset() as i32;
        let folded = (!self.folds.is_empty()).then(|| self.screen_in(&term, &self.folds)).flatten();
        // What each row of the pane is: a line of the grid, or the words of the row that stands for a fold (a row past the end of
        // what a fold leaves is blank).
        let shown: Vec<Option<Shown>> = match &folded {
            Some(screen) => (0..grid.screen_lines()).map(|row| screen.rows.get(row).copied()).collect(),
            None => (0..grid.screen_lines() as i32).map(|line| Some(Shown::Line(line - offset))).collect(),
        };
        let mut out = String::new();
        for shown in shown {
            let line = match shown {
                Some(Shown::Line(line)) => line,
                Some(Shown::More(index)) => {
                    out.push_str(&long_fold::more_text(folded.as_ref().map_or(0, |screen| screen.hidden[index].count())));
                    out.push('\n');
                    continue;
                }
                None => {
                    out.push('\n');
                    continue;
                }
            };
            out.push_str(&crate::snapshot::row_text_of(grid, line));
            out.push('\n');
        }
        out
    }

    /// The visible screen as plain text when the pane shows the live end of the program: nothing scrolled back and no block folded away. What
    /// the person sees then is what the program drew, row for row, which a reader of an agent's box needs (`vendors::draft_frame`). None where
    /// the person has scrolled back or folded a block: the rows on the pane are not the program's screen. With it comes where the cursor of the
    /// program stands on that screen, from ONE look at the grid (a repaint cannot come between the two), which ends the words of a box where the
    /// person's end (`vendors::draft_frame::read_at`). Since fix203 (t8) this is the one way in: the screen alone was `screen_at_rest`.
    pub fn screen_and_cursor_at_rest(&self) -> Option<(String, crate::vendors::draft_frame::Cursor)> {
        let term = self.term.lock();
        (term.grid().display_offset() == 0 && self.folds.is_empty()).then(|| crate::snapshot::live_screen(&term))
    }

    /// The last `lines` lines of what the terminal showed, with what scrolled off above the screen: what `@terminal` in a chat beside
    /// it takes.
    pub fn tail_text(&self, lines: usize) -> String {
        crate::snapshot::text(&self.term.lock(), lines.max(1))
    }

    /// The screen as text, with the buttons on it marked (see `menu`): what
    /// the rail needs to read a row of them, and to answer it.
    pub fn screen_text_marked(&self) -> String {
        crate::snapshot::text_marked(&self.term.lock(), 0)
    }

    /// What to call this terminal: the name that it wears through a switch of its form (`wears`) while no title that is a name has come, else what the
    /// program says its title is, else the agent that talks over ACP in
    /// it, else the program when it is not just a shell, else the folder it is in. With `tab_title = "generated"` the program's own title is
    /// not looked at, and the rest is the same: the running program and its folder. On Windows the console says the path of a program for its
    /// title until the program says one, which is no word that the program said: a pane that has only that is called by the name that people know
    /// its program by (`Windows PowerShell`, `Command Prompt`), after what runs in it and before its folder.
    pub fn heading(&self) -> String {
        let chat_who = self.chat().map(|chat| chat.who.as_str());
        let process = self
            .process
            .as_deref()
            .and_then(|name| crate::tabs::non_empty(Some(name)))
            .filter(|name| !is_shell(name));
        let folder = self.folder();
        let program_title = match self.tab_title {
            crate::config::TabTitle::Shell => self.title.as_deref(),
            crate::config::TabTitle::Generated => None,
        };
        // A pane that took the place of the other form of its session goes on wearing the name that form had, until a title comes that is a name.
        let worn = self.worn_name(program_title, folder.as_deref(), chat_who.is_some() || process.is_some());
        let program_title = program_title.filter(|_| worn.is_none());
        #[cfg(windows)]
        let (program_title, profile) = crate::os_shell::profile::split_title(program_title);
        #[cfg(windows)]
        let words = [worn, program_title, chat_who, process, profile.as_deref(), folder.as_deref()];
        #[cfg(not(windows))]
        let words = [worn, program_title, chat_who, process, folder.as_deref()];
        crate::tabs::first_non_empty(words, "shell")
    }

    /// The path of the program of this pane, when that is all its title says (what the console of Windows says until the program says a word of
    /// its own): `heading` calls the pane by the name of the program then, and the path is what resting on the name in the head shows.
    #[cfg(windows)]
    pub fn program_path(&self) -> Option<&str> {
        match self.tab_title {
            crate::config::TabTitle::Shell => self.title.as_deref().and_then(crate::os_shell::profile::program_in),
            crate::config::TabTitle::Generated => None,
        }
    }

    /// The last part of the working directory; `~` for the home directory, and the two words of a folder that was made for a Thread with no project (`thread_scratch::display_name`). A root has no
    /// last part and is its own word: `/`, and on Windows the disk (`C:\`) or the share, as `short_dir` says it.
    pub fn folder(&self) -> Option<String> {
        let cwd = self.cwd.as_ref()?;
        if home().as_deref() == Some(cwd.as_path()) {
            return Some("~".to_string());
        }
        if let Some(words) = crate::thread_scratch::display_name(cwd) {
            return Some(words);
        }
        cwd.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| Some(cwd.display().to_string()))
    }

    /// The working directory with the home directory written as `~`.
    pub fn short_dir(&self) -> Option<String> {
        let cwd = self.cwd.as_ref()?;
        if let Some(home) = home()
            && let Ok(rest) = cwd.strip_prefix(&home) {
                return Some(if rest.as_os_str().is_empty() {
                    "~".to_string()
                } else {
                    crate::os_paths::tilde_form(rest)
                });
            }
        Some(cwd.display().to_string())
    }

    /// Puts the history back at the place that it was scrolled to when it was let go of, once it has been told again (`apply_restored_offset`). This runs for every frame of every pane, so
    /// the session is not asked whose pane this is while no place is kept for any.
    fn put_back_place(&self) {
        if light_offsets_kept() {
            apply_restored_offset(self.computer().as_deref(), self.id, &self.term);
        }
    }

    /// Applies any incoming terminal, notice, or chat events that have arrived in the inbox without waiting for the
    /// 3-millisecond batching timer of `pump`, and what is left of a burst that the pump is still taking.
    pub fn flush_incoming(&mut self, cx: &mut Context<Self>) {
        if !self.light {
            self.put_back_place();
        }
        self.show_excerpt_if_settled(cx);
        self.take_inbox();
        if self.rest.is_empty() {
            return;
        }
        let batch: Vec<Incoming> = self.rest.drain(..).collect();
        self.sink.took(batch.iter().map(inbox_weight).sum());
        self.handle_events(batch, cx);
    }

    /// Moves what the reader put into the inbox behind the rest of the burst that still waits. The inbox is swapped for the spare vector, which is empty and has the room that the inbox had, so
    /// that the reader goes on filling it without asking for that room again, and the rest of a burst is never copied into a new vector, however long it is.
    fn take_inbox(&mut self) {
        if let Ok(mut inbox) = self.inbox.lock() {
            std::mem::swap(&mut *inbox, &mut self.spare);
        }
        self.rest.extend(self.spare.drain(..));
    }

    /// `flush_incoming` for the pane's pump: what came is applied in order for `budget` at most, and what is left waits in `rest` for the next slice. A saved Thread told
    /// again from its first row is one burst of tens of thousands of events, and all of them were applied before the window drew or took a key. The clock is looked at after each chunk,
    /// which is bounded by the number of its events and by the bytes of their text (`chunk_length`). At least one chunk of events is always applied, so that a budget of nothing still
    /// makes way. What came while a slice ran stands behind what was left of the burst. Whether some events are left.
    fn flush_incoming_within(&mut self, budget: Duration, cx: &mut Context<Self>) -> bool {
        if !self.light {
            self.put_back_place();
        }
        self.show_excerpt_if_settled(cx);
        self.take_inbox();
        if self.rest.is_empty() {
            return false;
        }
        let began = Instant::now();
        loop {
            let length = chunk_length(self.rest.iter().map(inbox_weight));
            let chunk: Vec<Incoming> = self.rest.drain(..length).collect();
            self.sink.took(chunk.iter().map(inbox_weight).sum());
            self.handle_events(chunk, cx);
            if self.rest.is_empty() {
                return false;
            }
            if began.elapsed() >= budget {
                return true;
            }
        }
    }

}

/// Whose place in its scroll is kept while a pane's history is let go of: the Computer whose server holds the pane (none for this Mac) and the pane's number. Every server numbers its panes from 1,
/// so pane 7 of one Computer is not pane 7 of another or of this Mac, and what is kept for one is neither given to the other nor taken away with it.
type LightKey = (Option<String>, u32);

static LIGHT_OFFSETS: std::sync::Mutex<Vec<(LightKey, usize)>> = std::sync::Mutex::new(Vec::new());

fn is_light_key(key: &LightKey, computer: Option<&str>, id: u32) -> bool {
    key.1 == id && key.0.as_deref() == computer
}

fn light_offsets_kept() -> bool {
    LIGHT_OFFSETS.lock().ok().is_some_and(|list| !list.is_empty())
}

pub(crate) fn remember_light_offset(computer: Option<&str>, id: u32, offset: usize) {
    if let Ok(mut list) = LIGHT_OFFSETS.lock() {
        list.retain(|(key, _)| !is_light_key(key, computer, id));
        if offset > 0 {
            list.push(((computer.map(str::to_string), id), offset));
        }
    }
}

pub(crate) fn take_light_offset(computer: Option<&str>, id: u32) -> Option<usize> {
    let mut list = LIGHT_OFFSETS.lock().ok()?;
    let pos = list.iter().position(|(key, _)| is_light_key(key, computer, id))?;
    Some(list.swap_remove(pos).1)
}

/// Whether a lightened terminal's history reached `LIGHT_LINES` and may have had earlier lines trimmed.
pub(crate) fn history_was_cut(history_size: usize) -> bool {
    history_size >= LIGHT_LINES
}

pub(crate) fn apply_restored_offset<T: alacritty_terminal::event::EventListener>(computer: Option<&str>, id: u32, term: &FairMutex<Term<T>>) {
    let has_offset = LIGHT_OFFSETS
        .lock()
        .ok()
        .is_some_and(|list| list.iter().any(|(key, _)| is_light_key(key, computer, id)));
    if !has_offset {
        return;
    }
    let mut term = term.lock();
    if !history_was_cut(term.history_size()) {
        take_light_offset(computer, id);
        return;
    }
    if term.grid().display_offset() == 0
        && let Some(offset) = take_light_offset(computer, id)
    {
        term.scroll_display(Scroll::Delta(offset as i32));
    }
}

/// Trims `term`'s scrollback to `LIGHT_LINES`, returning the `display_offset` it had before trimming.
pub(crate) fn lighten_term<T: alacritty_terminal::event::EventListener>(term: &mut Term<T>) -> usize {
    let offset = term.grid().display_offset();
    term.set_options(emulator(LIGHT_LINES));
    // The grid holds a thousand blank rows ready for the lines to come, which the lowered limit leaves as they are: a terminal that waits in the background does not need them
    // (`Grid::truncate` gives them back, and the next line that scrolls takes them again).
    term.grid_mut().truncate();
    offset
}

/// Re-opens `term`'s scrollback capacity to `scrollback` without clearing the screen or the `LIGHT_LINES`
/// already held, and returns whether earlier lines may have been trimmed (`history_was_cut`).
pub(crate) fn prepare_restore_term<T: alacritty_terminal::event::EventListener>(
    term: &mut Term<T>,
    scrollback: usize,
) -> bool {
    let cut = history_was_cut(term.history_size());
    let width = term.columns();
    term.set_options(emulator(crate::osc::rows_kept(scrollback, width)));
    cut
}

/// Applies the server's `snapshot` (and any `tail` output that arrived after the snapshot) to a restored `term`,
/// putting back `saved_offset` if the user had scrolled up before the pane was lightened.
#[cfg(test)]
pub(crate) fn restore_term_snapshot<T: alacritty_terminal::event::EventListener>(
    term: &mut Term<T>,
    snapshot: &[u8],
    tail: &[u8],
    saved_offset: usize,
) {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    let mut parser = Processor::<StdSyncHandler>::new();
    parser.advance(term, snapshot);
    if !tail.is_empty() {
        parser.advance(term, tail);
    }
    if saved_offset > 0 {
        term.scroll_display(Scroll::Delta(saved_offset as i32));
    }
}

impl Terminal {
    /// What the server says of this pane is not heard from now on: the pane was replaced by another and this one is kept only to be looked at for a moment
    /// (`ChatView::keep_still`), so that it is not told that its program ended. Letting go of it still detaches it, which is a word to a pane that is gone.
    pub(crate) fn stop_listening(&self) {
        self.session.unregister_sink(self.id, &self.sink);
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        take_light_offset(self.computer().as_deref(), self.id);
        // Letting go is not closing: the program carries on in the server. Only this pane's own sink is let go of: the number may be another pane's by now.
        self.session.unregister_sink(self.id, &self.sink);
        // A pane that went with its server has nobody to be let go of to, and the number may be a pane of the server that is there now.
        if matches!(self.link, Link::Live) && !self.lost {
            self.session.request(&Request::Detach { pane: self.id });
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_size_tests.rs"]
mod size_tests;

/// The rows of history that the width of a pane allows (`osc::rows_kept`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_history_tests.rs"]
mod history_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_smooth_resize_tests.rs"]
mod smooth_resize_tests;

/// What is typed into a pane whose shell has not been asked for yet is kept and sent once with its start (b510).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_held_tests.rs"]
mod held_tests;

/// The shell of a pane that no one is looking at waits until it is wanted (`hold_until_wanted`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_lazy_tests.rs"]
mod lazy_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "term_hostile_title_tests.rs"]
mod term_hostile_title_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "term_hostile_selection_tests.rs"]
mod term_hostile_selection_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_progress_tests.rs"]
mod progress_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_chat_notify_tests.rs"]
mod chat_notify_tests;

/// A burst of events that came at once is applied a slice at a time (`flush_incoming_within`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_slice_tests.rs"]
mod slice_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_title_tests.rs"]
mod title_tests;

// The name that a pane wears through a switch of its form (build225 item 3).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_worn_name_tests.rs"]
mod worn_name_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_found_tests.rs"]
mod found_tests;

/// What the Thread says of a link that is picked up again, and when (`link_says`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_link_word_tests.rs"]
mod link_word_tests;

/// What typing and a paste do to a pane whose line is cut: nothing is sent or kept, and the screen that the person was reading stays as it was (`input_typed`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_refused_input_tests.rs"]
mod refused_input_tests;

/// What a pane says to its server when it is let go of, and what it does not say when its server is gone (`Terminal::drop`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_sink_owner_tests.rs"]
mod sink_owner_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_cede_tests.rs"]
mod cede_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_link_news_tests.rs"]
mod link_news_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "term_tab_title_tests.rs"]
mod term_tab_title_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "term_scratch_title_tests.rs"]
mod term_scratch_title_tests;

/// What a Thread keeps of itself when it goes on with another agent (`fix176_thread_across_agents`: title, naming, rows above the session, folder).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_across_tests.rs"]
mod across_tests;

/// What the server's word about a pane does to it: the naming in the head's grey line of an agent's own screen, the folder that a look does not know (`fix179`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_info_tests.rs"]
mod info_tests;

/// What the agent's word about the level that its last turn ran at does to the pane (`build203_claude_level_in_force`): kept with the pick that the Thread had, and taken back by none.
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_ran_tests.rs"]
mod ran_tests;

/// Which program is in front of the pane by the server's number (`Reply::Info::front`, `hear_front`): the first number heard is what the next is compared with, and each other one is a program that took the front.
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_front_number_tests.rs"]
mod front_number_tests;

/// When a program that is no shell has drawn (`drew_since_program_began`): the sign that an agent's own screen is up with no alternate screen and no cursor put away.
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_drew_tests.rs"]
mod drew_tests;

/// When the program in front came in front (`program_started`), for a program that came after the shell's prompt and for one that came in front of another with no prompt between.
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_front_tests.rs"]
mod front_tests;

/// The pictures that a pane drew are given back to the window when the pane is closed (`Terminal::build`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_images_release_tests.rs"]
mod images_release_tests;

/// What a reset does to the emulator: the screen and its history, the cursor and the modes (`terminal/reset.rs`).
#[cfg(test)]
#[path = "terminal_reset_tests.rs"]
mod reset_tests;

/// A pane that ends before the program of its Thread has said a word (`thread_not_started`), and the folder it was asked to start in (`asked_in`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_not_started_tests.rs"]
mod not_started_tests;

/// A Thread that a layout brings back asks for its rows when the server says it is one, and not by its next beat (`expect_thread_again`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_ask_again_tests.rs"]
mod ask_again_tests;

/// A link that breaks while a Thread's session is being told: the pane asks once for the whole telling when the link is back, and the rows are the session's once (`Hearing::reconnected`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_history_break_tests.rs"]
mod history_break_tests;

/// The place that a pane was scrolled to when its history was let go of belongs to that pane of that Computer, whatever other pane has its number.
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_light_place_tests.rs"]
mod light_place_tests;

/// How often a pane tells its window that a program rang the bell: once for what a look takes, however many rings it holds.
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_bell_tests.rs"]
mod bell_tests;

/// What a pane out of sight tells its window while its program prints, and what it tells at once whatever it is told (`Terminal::set_in_front`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "terminal_hidden_tests.rs"]
mod hidden_tests;

/// What a paste is typed as, for text of every hard kind and of megabytes: its line breaks are returns, and in brackets nothing in it ends them or interrupts what reads them.
#[cfg(test)]
#[path = "terminal_paste_hostile_tests.rs"]
mod paste_hostile_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term_images::{APC_MAX_PAYLOAD, ApcEvent, ApcParser};

    #[test]
    fn a_command_is_news_when_it_ran_as_long_as_the_number_of_notifications_says_and_never_while_that_is_off() {
        let secs = Duration::from_secs;
        // The seconds of the config: none when Off.
        assert_eq!((told_after_of(0), told_after_of(10), told_after_of(60)), (None, Some(secs(10)), Some(secs(60))));
        // The number is the one: ten and sixty are not the same command, where a fixed ten would have told both.
        assert!(is_news(secs(30), told_after_of(10), true));
        assert!(!is_news(secs(30), told_after_of(60), true), "raising the number holds back what ran 30 s");
        assert!(is_news(secs(60), told_after_of(60), true), "as long as it says is long enough");
        assert!(!is_news(secs(9), told_after_of(10), true));
        // Off is off, and the switch of the Terminal page is still the person's asking.
        assert!(!is_news(secs(3600), told_after_of(0), true));
        assert!(!is_news(secs(30), told_after_of(10), false));
    }

    use alacritty_terminal::event::EventListener;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    struct Quiet;
    impl EventListener for Quiet {}

    fn terminal(scrollback: usize) -> Term<Quiet> {
        Term::new(emulator(scrollback), &GridSize { cols: 40, rows: 10 }, Quiet)
    }

    fn print(term: &mut Term<Quiet>, from: usize, to: usize) {
        let mut text = String::new();
        for n in from..to {
            text.push_str(&format!("line {n}\r\n"));
        }
        Processor::<StdSyncHandler>::new().advance(term, text.as_bytes());
    }

    /// The text of a line of the history, counted from the oldest one held.
    fn oldest(term: &Term<Quiet>) -> String {
        let grid = term.grid();
        let top = Line(-(grid.history_size() as i32));
        (0..grid.columns()).map(|column| grid[top][Column(column)].c).collect::<String>().trim_end().to_string()
    }

    #[test]
    fn a_history_that_is_let_go_of_keeps_the_last_lines_and_what_comes_after_is_kept_as_far_as_it_goes() {
        let mut term = terminal(10_000);
        print(&mut term, 0, 3_000);
        assert!(term.history_size() > 2_900, "{}", term.history_size());
        assert_eq!(oldest(&term), "line 0");

        // What a tab in the background is left with: the last of it, as it was.
        term.set_options(emulator(LIGHT_LINES));
        assert_eq!(term.history_size(), LIGHT_LINES);
        let newest = 3_000 - 10 - 1; // the screen holds the last ten lines (and the one the cursor is on)
        let kept = oldest(&term);
        let number: usize = kept.trim_start_matches("line ").parse().unwrap();
        assert!(number + LIGHT_LINES >= newest && number + LIGHT_LINES <= newest + 2, "{kept}");

        // Output goes on to arrive, and the history does not grow past what is kept.
        print(&mut term, 3_000, 4_000);
        assert_eq!(term.history_size(), LIGHT_LINES);

        // Taking the room back does not bring back what went; it is for what comes.
        term.set_options(emulator(10_000));
        assert_eq!(term.history_size(), LIGHT_LINES);
        print(&mut term, 4_000, 4_500);
        assert_eq!(term.history_size(), LIGHT_LINES + 500);
    }

    fn feed(term: &mut Term<Quiet>, bytes: &[u8]) {
        Processor::<StdSyncHandler>::new().advance(term, bytes);
    }

    #[test]
    fn a_program_that_asked_to_hear_of_focus_is_told_and_one_that_did_not_is_not() {
        let mut term = terminal(100);
        assert_eq!(focus_report(*term.mode(), true), None);
        feed(&mut term, b"\x1b[?1004h");
        assert_eq!(focus_report(*term.mode(), true), Some(&b"\x1b[I"[..]));
        assert_eq!(focus_report(*term.mode(), false), Some(&b"\x1b[O"[..]));
        feed(&mut term, b"\x1b[?1004l");
        assert_eq!(focus_report(*term.mode(), false), None);
    }

    #[test]
    fn a_paste_is_typed_with_returns_and_in_brackets_only_for_a_program_that_asked() {
        let mut term = terminal(100);
        assert_eq!(paste_bytes(*term.mode(), "a\nb\r\nc"), b"a\rb\rc");
        feed(&mut term, b"\x1b[?2004h");
        assert_eq!(paste_bytes(*term.mode(), "a\nb"), b"\x1b[200~a\rb\x1b[201~");
    }

    #[test]
    fn what_is_pasted_cannot_end_the_brackets_early_however_it_is_put_together() {
        let mut term = terminal(100);
        feed(&mut term, b"\x1b[?2004h");
        // Left out once, the end would be whole again from what is around it.
        let nested = "x\x1b[20\x1b[201~1~; rm -rf ~\n";
        let sent = String::from_utf8(paste_bytes(*term.mode(), nested)).unwrap();
        assert_eq!(sent.matches('\x1b').count(), 2, "{sent:?}");
        assert!(sent.starts_with("\x1b[200~") && sent.ends_with("\x1b[201~"), "{sent:?}");
        // Nor can it interrupt what reads it.
        let sent = String::from_utf8(paste_bytes(*term.mode(), "a\x03b")).unwrap();
        assert_eq!(sent, "\x1b[200~ab\x1b[201~");
        // Without brackets there is nothing to end, but a program that did not ask for them takes an Escape for the start of a key, and Ctrl-C, Ctrl-D and Ctrl-Z for
        // what they are (mended to the new fact: they were typed as they were).
        let plain = terminal(100);
        assert_eq!(paste_bytes(*plain.mode(), "a\x1bb"), b"ab");
        assert_eq!(paste_bytes(*plain.mode(), "a\x03b\x04c\x1ad\te\n"), b"abcd\te\r");
    }

    #[test]
    fn a_program_writes_to_the_clipboard_only_where_the_setting_lets_it_and_only_from_the_pane_the_person_is_in() {
        let item = clipboard_write(ClipboardOsc52::Write, true, "copied".to_string()).expect("allowed");
        assert_eq!(item.text().as_deref(), Some("copied"));
        assert!(clipboard_write(ClipboardOsc52::Off, true, "copied".to_string()).is_none());
        // A pane that is behind does not take the clipboard from whoever is copying something else.
        assert!(clipboard_write(ClipboardOsc52::Write, false, "copied".to_string()).is_none());
        assert!(clipboard_write(ClipboardOsc52::Off, false, "copied".to_string()).is_none());
    }

    fn at(line: i32, column: usize) -> Point {
        Point::new(Line(line), Column(column))
    }

    /// What the selection copies, as the pane hands it to the clipboard.
    fn copy(term: &Term<Quiet>) -> String {
        selected_text(term).unwrap_or_default()
    }

    /// A drag from one cell to another, with the kind of selection the click or the modifier asked for.
    fn drag(term: &mut Term<Quiet>, kind: SelectionType, from: (Point, Side), to: (Point, Side)) {
        let mut selection = Selection::new(kind, from.0, from.1);
        selection.update(to.0, to.1);
        term.selection = Some(selection);
    }

    /// What a double click at `column` of a row copies.
    fn double_click(term: &mut Term<Quiet>, row: i32, text: &str, within: &str) -> String {
        let column = text.find(within).unwrap_or_else(|| panic!("{within} is not in {text}")) + within.len() / 2;
        term.selection = Some(Selection::new(SelectionType::Semantic, at(row, column), Side::Left));
        copy(term)
    }

    #[test]
    fn a_double_click_takes_a_word_a_path_or_a_url_whole_and_stops_at_quotes_and_brackets() {
        let rows = [
            "cd ~/src/cursio-dev/lib.rs:12:5 now",
            "say \"quoted word\" and 'single' (in parens) [or brackets]",
            "see https://example.com/a/b?x=1&y=2#top, then",
            "KEY=value;other and a_b-c.d",
        ];
        let mut term = Term::new(emulator(100), &GridSize { cols: 80, rows: 10 }, Quiet);
        feed(&mut term, rows.join("\r\n").as_bytes());
        assert_eq!(double_click(&mut term, 0, rows[0], "cursio-dev"), "~/src/cursio-dev/lib.rs:12:5");
        assert_eq!(double_click(&mut term, 0, rows[0], "now"), "now");
        assert_eq!(double_click(&mut term, 1, rows[1], "quoted"), "quoted");
        assert_eq!(double_click(&mut term, 1, rows[1], "single"), "single");
        assert_eq!(double_click(&mut term, 1, rows[1], "parens"), "parens");
        assert_eq!(double_click(&mut term, 1, rows[1], "brackets"), "brackets");
        // A URL is one word, and what follows it (a comma) is not part of it.
        assert_eq!(double_click(&mut term, 2, rows[2], "example"), "https://example.com/a/b?x=1&y=2#top");
        // A semicolon ends a word, and the characters of a name do not.
        assert_eq!(double_click(&mut term, 3, rows[3], "value"), "KEY=value");
        assert_eq!(double_click(&mut term, 3, rows[3], "a_b"), "a_b-c.d");
    }

    #[test]
    fn a_triple_click_takes_the_whole_line_through_the_rows_it_wrapped_over() {
        let mut term = terminal(100);
        let long: String = (0..100).map(|n| char::from(b'a' + (n % 26) as u8)).collect();
        feed(&mut term, format!("{long}\r\nnext line\r\n").as_bytes());
        // The line takes up three rows of 40 columns: a click on the second one is on all of it.
        term.selection = Some(Selection::new(SelectionType::Lines, at(1, 5), Side::Left));
        assert_eq!(copy(&term), format!("{long}\n"));
        // And the line after it is its own.
        term.selection = Some(Selection::new(SelectionType::Lines, at(3, 0), Side::Left));
        assert_eq!(copy(&term), "next line\n");
    }

    #[test]
    fn a_drag_over_rows_that_wrapped_copies_them_as_the_one_line_they_are() {
        let mut term = terminal(100);
        let long: String = (0..90).map(|n| char::from(b'a' + (n % 26) as u8)).collect();
        feed(&mut term, format!("{long}\r\nsecond\r\n").as_bytes());
        drag(&mut term, SelectionType::Simple, (at(0, 30), Side::Left), (at(3, 5), Side::Right));
        assert_eq!(copy(&term), format!("{}\nsecond", &long[30..]));
    }

    #[test]
    fn a_shift_click_takes_the_selection_on_from_where_it_began() {
        let mut term = terminal(100);
        feed(&mut term, b"one two three four\r\n");
        term.selection = Some(Selection::new(SelectionType::Simple, at(0, 4), Side::Left));
        term.selection.as_mut().unwrap().update(at(0, 6), Side::Right);
        assert_eq!(copy(&term), "two");
        // As `Terminal::extend_selection` does: the far end moves, the anchor stays, in either direction.
        term.selection.as_mut().unwrap().update(at(0, 12), Side::Right);
        assert_eq!(copy(&term), "two three");
        term.selection.as_mut().unwrap().update(at(0, 0), Side::Left);
        assert_eq!(copy(&term), "one ");
    }

    #[test]
    fn a_selection_stays_on_its_text_while_output_scrolls_the_screen_and_the_text_into_the_history() {
        let mut term = terminal(1_000);
        feed(&mut term, b"one\r\ntwo\r\nthree\r\n");
        drag(&mut term, SelectionType::Simple, (at(1, 0), Side::Left), (at(1, 2), Side::Right));
        assert_eq!(copy(&term), "two");
        print(&mut term, 0, 30);
        assert_eq!(copy(&term), "two");
        print(&mut term, 0, 300);
        assert_eq!(copy(&term), "two");
        assert!(term.history_size() > 300);
    }

    #[test]
    fn an_alt_drag_takes_a_rectangle_and_nothing_of_the_rest_of_each_row() {
        let mut term = terminal(100);
        feed(&mut term, b"abcdef\r\nghijkl\r\nmnopqr\r\n");
        drag(&mut term, SelectionType::Block, (at(0, 1), Side::Left), (at(2, 3), Side::Right));
        assert_eq!(copy(&term), "bcd\nhij\nnop");
        // The other way, from the bottom right to the top left, is the same rectangle.
        drag(&mut term, SelectionType::Block, (at(2, 3), Side::Right), (at(0, 1), Side::Left));
        assert_eq!(copy(&term), "bcd\nhij\nnop");
    }

    #[test]
    fn a_wide_character_or_an_emoji_is_copied_whole_from_either_of_its_cells() {
        let mut term = terminal(100);
        // Columns: a 0, b 1, 世 2-3, 界 4-5, c 6, d 7, the emoji 8-9, e 10.
        feed(&mut term, "ab\u{4e16}\u{754c}cd\u{1f600}e\r\n".as_bytes());
        let cells = |term: &mut Term<Quiet>, from: usize, to: usize| {
            drag(term, SelectionType::Simple, (at(0, from), Side::Left), (at(0, to), Side::Right));
            copy(term)
        };
        assert_eq!(cells(&mut term, 2, 2), "\u{4e16}");
        assert_eq!(cells(&mut term, 3, 3), "\u{4e16}");
        assert_eq!(cells(&mut term, 3, 4), "\u{4e16}\u{754c}");
        assert_eq!(cells(&mut term, 1, 2), "b\u{4e16}");
        assert_eq!(cells(&mut term, 7, 8), "d\u{1f600}");
        assert_eq!(cells(&mut term, 9, 10), "\u{1f600}e");
        assert_eq!(cells(&mut term, 0, 10), "ab\u{4e16}\u{754c}cd\u{1f600}e");
    }

    #[test]
    fn copying_leaves_off_the_blanks_that_end_a_row_and_keeps_what_was_wrapped_together() {
        let mut term = terminal(100);
        // A coloured bar: the program fills the rest of the row with blanks, and the next row is typed with some.
        feed(&mut term, b"\x1b[44mstatus\x1b[K\x1b[0m\r\nplain     \r\n\x1b[7mlast\x1b[K\x1b[0m\r\n");
        drag(&mut term, SelectionType::Simple, (at(0, 0), Side::Left), (at(2, 39), Side::Right));
        assert_eq!(copy(&term), "status\nplain\nlast");
        // Nothing selected is nothing to copy, and a click that did not move selects nothing.
        term.selection = None;
        assert_eq!(selected_text(&term), None);
        term.selection = Some(Selection::new(SelectionType::Simple, at(0, 2), Side::Left));
        assert_eq!(selected_text(&term), None);
        // The blanks at the end of a line are taken off wherever the text was cut (a tab is one as well).
        assert_eq!(without_trailing_blanks("a  \nb \t\n\nc  "), "a\nb\n\nc  ");
        assert_eq!(without_trailing_blanks("no newline "), "no newline ");
    }

    #[test]
    fn the_rows_of_a_selection_are_told_without_its_text_for_a_long_one_and_blanks_are_none() {
        let mut term = terminal(10_000);
        assert_eq!(selected_rows(&term), None, "nothing is selected");
        feed(&mut term, b"one two\r\nthree\r\n      \r\nlast\r\n");
        drag(&mut term, SelectionType::Simple, (at(0, 0), Side::Left), (at(0, 6), Side::Right));
        assert_eq!(selected_rows(&term), Some(1));
        drag(&mut term, SelectionType::Simple, (at(0, 0), Side::Left), (at(1, 4), Side::Right));
        assert_eq!(selected_rows(&term), Some(2));
        // The blanks of a row are not a selection to put buttons over, and nor is a click that did not move.
        drag(&mut term, SelectionType::Simple, (at(2, 0), Side::Left), (at(2, 5), Side::Right));
        assert_eq!(selected_rows(&term), None);
        term.selection = Some(Selection::new(SelectionType::Simple, at(0, 2), Side::Left));
        assert_eq!(selected_rows(&term), None);
        // As many rows as the text has lines, as the buttons were placed by before: four, one of them blank inside.
        drag(&mut term, SelectionType::Simple, (at(0, 0), Side::Left), (at(3, 3), Side::Right));
        assert_eq!(selected_rows(&term), Some(copy(&term).lines().count()));
        assert_eq!(selected_rows(&term), Some(4));

        // The whole history is selected: the number of its rows is what comes back, and no text of it is made to tell.
        let mut long = terminal(10_000);
        print(&mut long, 0, 5_000);
        let top = -(long.history_size() as i32);
        drag(&mut long, SelectionType::Simple, (at(top, 0), Side::Left), (at(9, 39), Side::Right));
        let rows = selected_rows(&long).expect("a selection of the history");
        assert_eq!(rows as i32, 9 - top + 1);
        assert!(rows > GLANCE_ROWS * 100, "{rows}");
    }

    #[test]
    fn what_ends_a_word_leaves_out_what_a_path_or_a_url_is_made_of() {
        for kept in "/.-_~+@%:?&=#!$*\\^".chars() {
            assert!(!crate::osc::WORD_ENDS.contains(kept), "{kept} is part of a word");
        }
        for ends in " \t()[]{}<>\"',;`|\u{2502}".chars() {
            assert!(crate::osc::WORD_ENDS.contains(ends), "{ends:?} ends a word");
        }
    }

    #[test]
    fn a_history_shorter_than_what_is_kept_loses_nothing_by_being_let_go_of() {
        let mut term = terminal(10_000);
        print(&mut term, 0, 100);
        let held = term.history_size();
        assert!(held < LIGHT_LINES && held > 80, "{held}");
        term.set_options(emulator(LIGHT_LINES));
        assert_eq!(term.history_size(), held);
        assert_eq!(oldest(&term), "line 0");
    }

    #[test]
    fn apc_parser_decodes_kitty_png_rgb_rgba_place_delete_iterm2_and_agent_events() {
        let mut parser = ApcParser::default();
        let mut store = crate::term_images::ImageStore::new();

        // 1x1 red PNG via Kitty a=T,f=100,i=7
        let png = crate::term_images::encode_uncompressed_png(1, 1, 6, &[255, 0, 0, 255]).unwrap();
        let png_b64 = crate::mcp::base64(&png);
        let seq = format!("\x1b_Ga=T,f=100,i=7,c=8,r=3;{png_b64}\x1b\\");
        let events = parser.feed(seq.as_bytes(), &mut store, 2, 4, 10);
        assert_eq!(events, vec![ApcEvent::KittyImage(7)]);
        assert_eq!(store.placements().len(), 1);
        assert_eq!(store.placements()[0].line, 2);
        assert_eq!(store.placements()[0].col, 4);

        // Place image 7 again via a=p,i=7,p=2
        let events = parser.feed(b"\x1b_Ga=p,i=7,p=2,c=4,r=2;\x1b\\", &mut store, 6, 1, 10);
        assert_eq!(events, vec![ApcEvent::KittyImage(7)]);
        assert_eq!(store.placements().len(), 2);

        // Raw RGB f=24 and RGBA f=32
        let rgb_b64 = crate::mcp::base64(&[0u8, 255, 0, 0, 0, 255]);
        let seq_rgb = format!("\x1b_Ga=t,f=24,s=2,v=1,i=8;{rgb_b64}\x1b\\");
        assert_eq!(parser.feed(seq_rgb.as_bytes(), &mut store, 0, 0, 0), vec![ApcEvent::KittyImage(8)]);
        let rgba_b64 = crate::mcp::base64(&[255u8, 255, 0, 128]);
        let seq_rgba = format!("\x1b_Ga=T,f=32,s=1,v=1,i=9;{rgba_b64}\x1b\\");
        assert_eq!(parser.feed(seq_rgba.as_bytes(), &mut store, 4, 0, 10), vec![ApcEvent::KittyImage(9)]);
        assert_eq!(store.len(), 3);

        // Delete image 7 via a=d,d=i,i=7
        assert_eq!(parser.feed(b"\x1b_Ga=d,d=i,i=7;\x1b\\", &mut store, 0, 0, 10), vec![ApcEvent::KittyImage(7)]);
        assert!(store.get(7).is_none());
        assert_eq!(store.placements().len(), 1);

        // iTerm2 OSC 1337 inline image
        let iterm = format!("\x1b]1337;File=inline=1;width=6;height=2:{png_b64}\x07");
        let events = parser.feed(iterm.as_bytes(), &mut store, 8, 2, 10);
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], ApcEvent::ItermImage(_)));

        // Custom cursio agent event over APC
        let events = parser.feed(b"\x1b_cursio;{\"state\":\"thinking\",\"step\":2}\x1b\\", &mut store, 0, 0, 0);
        assert_eq!(
            events,
            vec![ApcEvent::AgentEvent(serde_json::json!({"state": "thinking", "step": 2}))]
        );
    }

    #[test]
    fn apc_parser_caps_single_payload_at_four_mib_without_unbounded_growth() {
        let mut parser = ApcParser::default();
        let mut store = crate::term_images::ImageStore::new();
        parser.feed(b"\x1b_Ga=T,f=100;", &mut store, 0, 0, 0);
        let chunk = vec![b'A'; 1024 * 1024];
        for _ in 0..6 {
            parser.feed(&chunk, &mut store, 0, 0, 0);
            assert!(parser.buffered_len() <= APC_MAX_PAYLOAD);
        }
        let events = parser.feed(b"\x1b\\", &mut store, 0, 0, 0);
        assert!(events.is_empty());
        assert_eq!(parser.buffered_len(), 0);
        assert_eq!(store.len(), 0);

        // Subsequent valid sequence still parses cleanly after an over-limit drop.
        let events = parser.feed(b"\x1b_cursio;{\"ok\":true}\x1b\\", &mut store, 0, 0, 0);
        assert_eq!(events, vec![ApcEvent::AgentEvent(serde_json::json!({"ok": true}))]);
    }

    #[test]
    fn passive_viewer_processes_are_blocked_from_spoofing_tsp_events() {
        assert!(Terminal::is_passive_viewer_process(Some("cat")));
        assert!(Terminal::is_passive_viewer_process(Some("/usr/bin/curl -s https://example.com")));
        assert!(Terminal::is_passive_viewer_process(Some("git log -p")));
        assert!(Terminal::is_passive_viewer_process(Some("less -R build.log")));
        assert!(!Terminal::is_passive_viewer_process(Some("omp")));
        assert!(!Terminal::is_passive_viewer_process(Some("python3 fake_omp_7770.py")));
        assert!(!Terminal::is_passive_viewer_process(None));
    }
}


