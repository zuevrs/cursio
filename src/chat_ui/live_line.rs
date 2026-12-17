//! The one line at the end of a Thread that is at work, which says what the agent does now (`design18_thread_alive`: from the Thread alone a
//! person could not tell whether the agent works, and in Cursor the end of the conversation says what it is doing).
//!
//! It is no row. It hangs under the last row of the list, in the room that the list keeps there (`rest`), so that `Spans`, the find and the
//! selection do not know of it, and it is drawn from the same log as the fold line, so that it goes in the very frame in which the turn ends
//! and the fold line comes. It says a verb that shimmers as the pill's does and what the verb is done to (`Reading src/main.rs`); where no call goes
//! on it says what the turn knows (`Thinking` after a thought, the one word and no title beside it;
//! `Planning next moves` before the agent's first word and after the result of a call, nothing at all under the agent's own text (b2493: the text is the sign that the agent works, as in Cursor, and the line keeps its room), `Helper: reviewer` where
//! helpers of the chat are at work and the agent itself says nothing) and `Working` only where none of these is so; from ten seconds on it says how long the turn has gone on, and where
//! the agent has said nothing at all for a
//! minute it adds that, after the time (`no word from Claude Code for 1m 5s`), until the agent says or does anything. The pill keeps its own
//! words: the line is a second place for them, in the flow where the eye already is. A run that takes pictures to keep
//! (`widgets::deterministic_clock`, and not stepped by hand) has the line from its first frame with the words of that frame (`Facts::steady`):
//! it draws only where a script looks, so a wait that is counted on the frames that are drawn would make a picture depend on how long the
//! script took, and such a run says no quiet words either.
//!
//! What it says is decided in three small steps, each one plain data so that a test needs no window: `words` (what a state of the agent says),
//! `Standing::stands` (whether anything else in the window already says it, or asks) and `Live` (when the line comes, when it changes its
//! words and how much room it keeps), which is told the time and reads no clock of its own.
//!
//! The same line says that the agent is on its way up (build81, `b3`: `Starting Claude Code...`, or `Getting Claude Code ready (first time only)...`
//! while its adapter is put on the computer). It is the ONE place of those words while a Thread opens ready: the field's grey words are the ordinary
//! ones, and the pill on the field's edge no longer says them over a conversation. It comes after its own `START_AFTER`, six seconds from the beginning
//! of the start (an agent that is up in less than that shows nothing at all; build240, and six seconds since fix478; one second for a card that names a long first start, `Facts::start_after`), it is told the time and reads no clock, it is no row, a run of pictures has it from its first frame
//! (`Facts::steady`), and it goes in the very frame in which the agent is up (`Standing::starts` is false from `Hello { ready: true }` on). Where the
//! person has said something before the agent is up, which stands in the Thread as a row that waits (`Facts::words_wait`), the line is what that row waits
//! for, and it comes `COME_AFTER` after those words and not `START_AFTER` after the start. It does not
//! stand over the rows of a PREVIEW that the agent's own record gave (a session read from its file or its database while the agent comes up, build225): they are the
//! Thread already, and the line would move them twice, up when it came and down when it went. It DOES stand over the Thread's own old words, the ones that a Thread of an
//! agent with no record to read shows when its pane comes back from the agent's screen (fix471): what the person did there is not in them, they are stale, and the line says
//! so in the words `Reading what OpenCode did on its screen` until the replay takes their place, in the frame that the line goes.
//!
//! Two more things make it say what a person is waiting on. A turn that waits on helpers and on nothing else says so (`Waiting on 2 subagents`, and what each was sent
//! to do), where it used to say the call of the last of them (b2059). And from the frame of a Stop on it says `Stopping the agent` in the place of what the agent did,
//! with the seconds counted from the press and not from the beginning of the turn that is ending (b2055): the agent is on its way out, and the old verb and the old time
//! were words about work that the person had just ended.
//!
//! Its look is Cursor's (his A987a, b2490 to b2493): it is silent where a row that is drawn says the work already (`Facts::carried`) and under the agent's own text
//! (`Facts::writes`), and keeps its room all the same; it stands `ROOM` (38 points) under the top of the last row's box, in `THREAD_ROW` (15 points) and the quietest ink of a line of work
//! (`rows::LineInks::details`), its words at the text edge where the words of the rows over it begin, with no mark before them (Cursor's live row is the one dim word, and the creature that
//! stood in front of ours until the Thread was set beside it moved its words 17 points in); and each word stays `HOLD` (1200 ms) before the next replaces it, rolling in
//! over `ROLL` (300 ms). The seconds are no word that rolls: they change where they stand, once a second, in digits of one width.

use super::*;
use super::door::{Door, FirstLine};
use crate::chat::reconnect::Reconnecting;
use crate::wait_ladder::{Wait, Way, wait_ladder};

/// The room that the line takes under the last row: the air over it and its own box. The line stands `ROOM` points under the top of the box of the row over it (b2492, his A987a): the list
/// keeps 24 for a row of work, and the air is the rest. Cursor's pitch is the same 38 (the line of its Glass is 24 high and its gap 14; the owner's picture of its work lines has them 38
/// points from the top of one to the top of the next). It was 36 (a line of 22), and 28 before that, with 4 of air.
pub(super) const ROOM: f32 = 38.0;
/// The air between the bottom of the last row and the line: the room between rows (`list_slots::STEP`, Cursor's row gap), so that the line stands where the next row of the
/// Thread would, and cannot drift from it.
pub(super) const AIR: f32 = super::list_slots::STEP;
/// The seconds of a turn from which the line says how long it has gone on (the pill says it from the first second).
const TIME_FROM: u64 = 10;
/// The seconds that an agent at work may say and do nothing before the line says so (`quiet_words`). A provider that refuses the requests
/// leaves the agent alive and silent (its heartbeat goes on), and for the person the Thread then looks like any other long think.
pub(super) const QUIET_FROM: u64 = 60;
/// The seconds of silence from which the line says that the connection stalled, where only the agent's own stream is at work (`stalled_words`, `Facts::stream`): the three minutes after
/// which Cursor's detector of a stalled stream gives up on one. Only the word is given here, and nothing is stopped for the person: the Stop is beside it.
pub(super) const STALL_FROM: u64 = 180;
/// The seconds that an agent whose last word is a thought that says it waits for the person may tell nothing more before the line says that it
/// may be waiting for an answer (`waits_words`). The real wire of Codex tells such a thought and then nothing for about a minute, and a person who
/// reads the line for the first time should not have to wait for the minute of `QUIET_FROM`.
pub(super) const WAITS_FROM: u64 = 20;
/// What the line says of a turn that knows none of the words below: no call goes on, no thought is the last word, and the last row is none of the
/// three that `between_steps` has words for.
const WORKING: &str = tr_const!("Working");
/// What the line says of a turn in which nothing has come since the message that began it, or whose last row is the result of a call that ended and
/// none goes on after it: the agent is working out what to do next (his A937c: Cursor and the others say what a turn is at, and `Working` was all of it).
/// Like the next one it is asked for through `tr!` where it is said, so that a table of a language may give it other words.
const PLANNING: &str = tr_const!("Planning next moves");
/// How long a turn must be at work before the line comes: a call that is over in less than that does not make the line blink.
pub(super) const COME_AFTER: Duration = Duration::from_millis(300);
/// How long a word of the line stays before the next replaces it (Cursor's `minHoldMs`, his A987a, b2491): 1200 ms from the frame in which the word came in. What the line says
/// when the time is up is what the agent does THEN, and never what it did when it began something that may be over by now, so that calls that each last a third of a second make
/// the words change once in a while and not at each one. It was 300 ms, counted from the frame that first saw the next words, which let the words change four times a second.
pub(super) const HOLD: Duration = widgets::Dur::HOLD;
/// How long a change of words takes (Cursor's `TextRoll`, 300 ms, the token `Tempo::ROLL`): the old words go up and out as the new ones come up from below, over the same time.
pub(super) const ROLL: Duration = widgets::Tempo::ROLL.time;
/// How far the new words of a changed verb rise to their place, in points: a word in one dim line moves a little, not the 8 that a card does.
const ENTRY_RISE: f32 = 3.0;
/// How much harder than the box of the doors the words of the line shrink when the pane is too narrow: flex shrinks the parts in proportion to `shrink * width`, so a factor this large takes
/// the whole of what is short from the words while they have any width to give, and leaves the doors less than a millionth of a point short of their own width, which is none to the eye
/// and none to the wrap that leaves a door out (a door is left out only where the words are gone and it still does not fit, never to make a few more letters of the words).
const WORDS_GIVE_WAY: f32 = 1.0e9;
/// How long a START is quiet (build240, his A709: «может тогда не показывать что они грузятся при открытии?», and his answer after the study of ten
/// apps, which show nothing at the open of a Thread): the line of the start comes this long after the start began, and the room and the pill that need
/// that line to have come come with it. It was two seconds, and the starts of his own window take 3.6 to 4.7 s (omp, Claude Code, Codex), so `Starting omp…`
/// stood for one or two seconds of each of them and was taken back (fix478, his A998d, the second time he asked): six seconds is longer than any of those, and is
/// where the line begins to count its seconds (`cards::COUNT_FROM`), so it comes as `Starting omp… 6s` and only says what is not usual. The turn's own line
/// keeps its `COME_AFTER`, for a call that is over in a third of a second is not a thing to hide. The cards that name a long first start (`VendorSpec::initialize_within_secs`: dsh and Hermes Agent, about
/// a minute) are the exception that his word allowed (b5701): their line comes with the first second of its count (`cards::count_from_of`, `Facts::start_after`), so a person who will wait a minute
/// is told from the start that it is being counted. This is the quiet of every other card. It is the one second that every surface of a start counts from (`wait_ladder::COUNT_AT`).
pub(super) const START_AFTER: Duration = crate::wait_ladder::COUNT_AT;
/// From how long into a start the line says what the start waits for, where the card of the agent knows it (`VendorAcpQuirks::start_waits_for`): before it the line says that the agent starts and counts, as it does for
/// every agent, and a start that is over in a few seconds is not told what it was waiting for.
pub(super) const START_SAYS_FROM: Duration = Duration::from_secs(5);
/// The most that the verb and what it is done to may be, in chars cut at a whole cluster (the box cuts a long path with an ellipsis).
const VERB_MOST: usize = 24;
const REST_MOST: usize = 200;
/// The most that the name of a helper is, in the words of a wait on helpers, in chars cut at a whole cluster.
const NAME_MOST: usize = 40;

/// What the line says: the verb (which shimmers), what it is done to, and how long the turn has gone on once it is long. Where a turn that failed
/// is sent again by itself (`build53_retry_after_failure`) it also says which try of how many, and while it waits how long is left and a Stop that
/// ends the wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LiveLine {
    pub verb: String,
    pub rest: String,
    pub time: Option<String>,
    /// How long is left of the wait (`in 8s`). It changes every second, so it is told as it is and never held for `HOLD` as the words are.
    pub count: Option<String>,
    /// Which try of how many it is (`Retry 1 of 3`), for the wait and for the try that went after it, until the agent goes on.
    pub tries: Option<String>,
    /// The line has a door that ends it: the Stop of the wait for a failed turn to be sent again and the one beside the notice of a quiet agent, and, for a start that has gone on long, the door that gives
    /// the start up (`Way::StopWaiting`). `stop_word` says what it is called.
    pub stop: bool,
    /// That the agent has said and done nothing for a minute, in plain words (`quiet_words`). It counts as the time does, so it is never held.
    pub quiet: Option<String>,
    /// That the agent's last word says that it waits for the person and it has told nothing since (`waits_words`). It counts as the time does, so it
    /// is never held.
    pub waits: Option<String>,
    /// That a Stop of this window has gone unheard for `StopWait`'s ten seconds and the turn goes on (`not_stopped_words`). It counts as the time does, so
    /// it is never held, and it is the only thing the line adds to the verb while it stands.
    pub not_stopped: Option<String>,
    /// The ways out of a wait that has gone on long (`wait_ladder`): a silent agent that the engine said so of (`Event::Silent`; `quiet` has the words) has `Keep waiting` and `Open in Terminal`
    /// beside the Stop, and a start that has gone on for `wait_ladder::DOOR_AT` has `Stop waiting` and `Open in Terminal`. Empty for every other line.
    pub ways: &'static [crate::wait_ladder::Way],
    /// `Stop and send again` stands beside the Stop (`stall_for`): the stream has told nothing for the three minutes of a stall, no call is open and nothing in the turn changed anything on the disk. One press
    /// stops the turn and says the same message once more.
    pub again: bool,
    /// Why that press is not there where the stream has stalled (`a tool is still running`, `this turn has changed files`): said after today's words, with the Stop alone beside them. It counts as the time does, so
    /// it is never held.
    pub why: Option<String>,
}

/// What the line says of an agent that has been at work and has told nothing for `quiet_secs`: none before `QUIET_FROM`. It does not name the agent: the
/// Thread is one agent's and its tab says whose.
pub(super) fn quiet_words(quiet_secs: u64) -> Option<String> {
    (quiet_secs >= QUIET_FROM).then(|| tr_f!("no word for {took}", took = crate::elapsed::took_secs(quiet_secs)))
}

/// Whether the notice of a silence of `said` seconds (`quiet_words`, `stalled_words`, `silent_words`) says the number that the time of a turn of `turn` seconds says: the agent has said nothing since the turn began,
/// give or take the frame that first saw it. The notice stays, for it says what to do, and the time is left out.
pub(super) fn says_the_same_time(turn: u64, said: Option<u64>) -> bool {
    said.is_some_and(|said| said.abs_diff(turn) <= SAME_TIME_WITHIN)
}

/// How many seconds apart the time of a turn and the seconds of a silence may be and still be the same number to a person: the frame in which the line first saw the agent silent comes up to a second after
/// its turn began.
const SAME_TIME_WITHIN: u64 = 2;

/// What the line says of an agent whose stream has told nothing for `quiet_secs` while no call, helper or wait of the engine's is at work (`Facts::stream`): none before
/// `STALL_FROM`. These words take the place of the notice of a quiet agent (`quiet_words`) and have the same Stop beside them, for a long think and a stream that went dead look
/// alike from outside and a tool that runs for minutes is neither (it has a call, which is not this). The turn is never stopped by itself: the Stop beside the words is the
/// person's to press.
pub(super) fn stalled_words(quiet_secs: u64) -> Option<String> {
    (quiet_secs >= STALL_FROM).then(|| tr_f!("the connection stalled for {took}", took = crate::elapsed::took_secs(quiet_secs)))
}

/// Why a stalled turn is not offered `Stop and send again` while a tool is still running: a build or a test run may take ten minutes and is no hang, and what it is doing is in its own row. Asked for through
/// `tr!` where it is said. It is said as a person would say it (a tool that runs), and not in the engine's word for it (a call that is open).
const TOOL_RUNNING: &str = tr_const!("a tool is still running");
/// Why a stalled turn is not offered `Stop and send again` once the turn has changed files: the same message sent again would meet what the first one left on the disk, and the person decides that.
const CHANGED_FILES: &str = tr_const!("this turn has changed files");

/// What the line says and offers where the stream of a turn has told nothing for `STALL_FROM` or more (`stall_for`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stall {
    /// The notice of the stall (`stalled_words`), in the place of the notice of a quiet agent. None where a tool is still running: its row says what it does, and the line does not call a long build a stall.
    pub words: Option<String>,
    /// `Stop and send again` stands beside the Stop: one press stops the turn and says the same message once more.
    pub offer: bool,
    /// Why the press is not offered (`TOOL_RUNNING`, `CHANGED_FILES`), where it is not: the Stop alone stands beside today's words and this.
    pub why: Option<String>,
}

/// The seconds of silence from which a stalled turn is offered `Stop and send again`, for the agent that the card names (as `Facts::agent` has it): the stall (`STALL_FROM`), and never sooner than the
/// silence that the card says its agent may keep without being stuck (`VendorAcpQuirks::silent_within_secs`, which no card names today). An agent that has no card has the stall.
fn offer_from(agent: &str) -> u64 {
    crate::vendors::by_name(agent).and_then(|id| id.spec().acp_quirks.silent_within_secs()).map_or(STALL_FROM, |within| within.max(STALL_FROM))
}

/// Whether a turn that ran tools of these kinds (`activity::turn_kinds`) may have changed anything on the disk: any kind that is not one that only looks (a read, a search, a fetch, a thought). A
/// command that does more than look, a helper, a tool of a kind that is not known and one that told no kind all count as having: the press is offered only where nothing could be lost by it.
fn changes_files(kinds: &[&str]) -> bool {
    use crate::activity::Verb;
    kinds.iter().any(|kind| !matches!(Verb::of_kind(kind), Verb::Think | Verb::Read | Verb::Search | Verb::Fetch))
}

/// What the line says and offers of a turn whose stream has told nothing for `quiet_secs`, with no call, helper or wait of the engine's at work or with a call that is (`call_open`), by the kinds of the
/// tools that the turn ran (`kinds`) and the agent (`agent`, as its card names it): none before `STALL_FROM`. From it a stream with no call open and nothing in the turn that changed anything on the disk
/// has the words of the stall and ONE press, `Stop and send again`; a call that is open (however long it takes) and a turn that changed files have today's words and the Stop alone, and the reason that
/// the press is not there. A pure function of what the line knows: nothing is stopped or sent by it, the press is the person's.
pub(super) fn stall_for(quiet_secs: u64, call_open: bool, kinds: &[&str], agent: &str) -> Option<Stall> {
    if quiet_secs < STALL_FROM {
        return None;
    }
    let due = quiet_secs >= offer_from(agent);
    if call_open {
        return due.then(|| Stall { words: None, offer: false, why: Some(tr!(TOOL_RUNNING).to_string()) });
    }
    let changed = changes_files(kinds);
    Some(Stall { words: stalled_words(quiet_secs), offer: due && !changed, why: (due && changed).then(|| tr!(CHANGED_FILES).to_string()) })
}

/// The seconds after the computer came back, with nothing told by the agent, for which the line says only that the computer is back: a model may think for that long before its first word.
pub(super) const RETURNED_FOR: u64 = 30;

/// What the line says and offers of a turn that was at work when the computer came back and has been told nothing by the agent for `quiet_secs` since (`Facts::returned`). For `RETURNED_FOR` it says
/// that the computer is back and offers nothing. After that it says that no word has come since, and a stream with no call open and nothing in the turn that changed anything on the disk has the one press
/// that `stall_for` offers, `Stop and send again`, which is the person's: a call that is open (however long it takes) is left alone and the line says why there is no press, and so does a turn that changed
/// files. A pure function of what the line knows: nothing is stopped, sent or asked of the agent by it.
pub(super) fn return_stall(quiet_secs: u64, call_open: bool, kinds: &[&str]) -> Option<Stall> {
    if quiet_secs < RETURNED_FOR {
        return Some(Stall { words: Some(returned_words()), offer: false, why: None });
    }
    if call_open {
        return Some(Stall { words: None, offer: false, why: Some(tr!(TOOL_RUNNING).to_string()) });
    }
    let changed = changes_files(kinds);
    Some(Stall { words: Some(no_word_since_return_words()), offer: !changed, why: changed.then(|| tr!(CHANGED_FILES).to_string()) })
}

/// What the line says while the computer has just come back and the agent has not yet told anything.
pub(super) fn returned_words() -> String {
    tr!("The computer is back. Waiting to hear from the agent").to_string()
}

/// What the line says when the agent has told nothing for a while after the computer came back.
pub(super) fn no_word_since_return_words() -> String {
    tr!("No word from the agent since the computer came back").to_string()
}

/// What the line says of an agent that the engine says has been silent for `secs` (`Facts::silent`, `Event::Silent`): the engine keeps the clock and the card's own time, the window says it, and the
/// Stop, `Keep waiting` and `Open in Terminal` stand beside the words. These words take the place of the notices above (`quiet_words`, `stalled_words`), which are the window's own count of the same silence.
/// They do not name the agent: the Thread is one agent's and its tab says whose.
pub(super) fn silent_words(secs: u64) -> String {
    tr_f!("the agent has been silent for {took}", took = crate::elapsed::took_secs(secs))
}

/// What the line says of an agent whose last word is a thought that says it waits for the person (`Facts::waits`). The question that it asked in
/// its own words never reached the Thread (Codex's adapter sends none), and what the field does while the turn is at work is that a message waits
/// under it until the turn ends, which it does not: it is the Stop that ends the turn, and after it the words go as a new message (the engine's
/// test `acp::tests::codex_waits` pins both). So the line says Stop first, and does not say that the words go as they are written.
pub(super) fn waits_words() -> String {
    tr!("Waiting for your answer? Press Stop, then reply").to_string()
}

/// What the line says of an agent that has not stopped ten seconds after a Stop of this window (`Facts::not_stopped`): the button at the field is
/// Force stop then, and the line says why.
pub(super) fn not_stopped_words() -> String {
    tr!("Not stopped yet").to_string()
}

/// The seconds after a Stop of this window from which the line counts them (`Stopped::Pressed`): a stop that the agent hears at once is over before a number could be read.
pub(super) const STOP_TIME_FROM: u64 = 3;

/// What the line says from the frame of a Stop on, in the place of what the agent did (b2055): the agent is on its way out, so the old verb and the seconds of the turn were
/// words about work that a person had just ended, and the line said nothing of the stop for ten seconds. `helpers` is how many helpers of the turn are at work: the Stop ends
/// them with the agent, and the line says so.
pub(super) fn stopping_words(helpers: usize) -> String {
    if helpers == 0 { tr!("Stopping the agent").to_string() } else { tr_n!(helpers, "Stopping the agent and {n} subagent", "Stopping the agent and {n} subagents") }
}

/// What the line says of a turn that waits on helpers and does nothing else (b2059): `Waiting on 2 subagents`, and after a dot what each was sent to do, in the order that
/// they were started (`Read the parser, Write the tests`); a helper whose call says nothing of that is counted and not named. None for fewer than two: one helper keeps the
/// words of its own call, which already say it.
pub(super) fn waiting_words(names: &[String]) -> Option<String> {
    if names.len() < 2 {
        return None;
    }
    let head = tr_n!(names.len(), "Waiting on {n} subagent", "Waiting on {n} subagents");
    let named: Vec<&str> = names.iter().map(String::as_str).filter(|name| !name.is_empty()).collect();
    Some(if named.is_empty() { head } else { format!("{head} \u{b7} {}", named.join(", ")) })
}

/// The helpers of this turn that are at work, each named by what it was sent to do (an empty word where its call says nothing: `Task`), in the order that they were
/// started, and whether they are all that the agent has at work, with no call of its own beside them. A turn is what follows the last message of the person; what a helper
/// does under its call is a step of it (`Tool::parent`) and is never counted here, and a stage that an adapter tells of a helper that began already is neither a helper
/// nor a call of the agent's own.
pub(super) fn helpers_at_work(items: &[Item]) -> (Vec<String>, bool) {
    let (mut names, mut only) = (Vec::new(), true);
    for item in items.iter().rev().take_while(|item| !matches!(item, Item::User { queued: false, .. })) {
        let Item::Tool(tool) = item else { continue };
        if tool.parent.is_some() || tool.state != ToolState::Running {
            continue;
        }
        if super::rich::begins_a_helper(tool) {
            let title = super::rich::delegated_title(&tool.title).unwrap_or_default();
            let first = title.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
            names.push(crate::graphemes::head(first, NAME_MOST).to_string());
        } else if !tool.starts_child() {
            only = false;
        }
    }
    names.reverse();
    (names, only)
}

/// The title of the last paragraph of a thought that is only a bold phrase (`**Waiting for your response**`): an agent that tells its reasoning in
/// summaries heads each of them so. A paragraph that is not a title (the words under one) is passed over, and none where there is no title.
pub(super) fn last_title(thought: &str) -> Option<&str> {
    thought.lines().rev().map(str::trim).find_map(|line| {
        let inner = line.strip_prefix("**")?.strip_suffix("**")?;
        (!inner.trim().is_empty() && !inner.contains("**")).then_some(inner.trim())
    })
}

/// Whether the agent's last word is a thought whose last title says that it waits for the person, by the rule that its card has for that
/// (`VendorAcpQuirks::waits_for_person`): a thought that is followed by anything else, a word, a call or a question, is not the last word.
pub(super) fn waits_in(items: &[Item], waits: impl Fn(&str) -> bool) -> bool {
    let Some(Item::Thought(thought)) = items.last() else { return false };
    last_title(thought).is_some_and(waits)
}

/// The line for an agent that is at work (`working`) and does `doing` (the words of `activity`, `Reading src/main.rs`; none where it says
/// nothing) for `secs` seconds. None where it is not at work.
pub(super) fn words(working: bool, doing: Option<&str>, secs: u64) -> Option<LiveLine> {
    if !working {
        return None;
    }
    let (verb, rest) = doing.map(doing_parts).filter(|(verb, _)| !verb.is_empty()).unwrap_or((tr!(WORKING), ""));
    Some(LiveLine {
        verb: crate::graphemes::head(verb, VERB_MOST).to_string(),
        rest: crate::graphemes::head(rest, REST_MOST).to_string(),
        time: (secs >= TIME_FROM).then(|| crate::elapsed::took_secs(secs)),
        count: None,
        tries: None,
        stop: false,
        quiet: None,
        waits: None,
        not_stopped: None,
        ways: &[],
        again: false,
        why: None,
    })
}

/// The line for an agent that is at work, where its turn is sent again by itself (`tries`): while it waits the line says `Retrying in 8s`,
/// which try it is of how many, and has the Stop of the wait; the try that goes after the wait says what the agent does as always, and
/// which try it is, until the agent goes on. No time of the turn is said in the wait: the pill says it, and what the agent did is nothing.
pub(super) fn words_with(working: bool, doing: Option<&str>, secs: u64, tries: Option<crate::chat::Retrying>) -> Option<LiveLine> {
    let mut line = words(working, doing, secs)?;
    let Some(tries) = tries else { return Some(line) };
    line.tries = Some(tr_f!("Retry {} of {}", tries.attempt, tries.of));
    if let Some(left) = tries.left {
        // The verb is `Retrying`, so the number of the try follows it bare: `Retrying in 8s · 1 of 3`.
        line.tries = Some(tr_f!("{} of {}", tries.attempt, tries.of));
        line.verb = tr!("Retrying").to_string();
        line.rest.clear();
        line.time = None;
        line.count = Some(tr_f!("in {span}", span = crate::elapsed::span_fine(left.max(1))));
        line.stop = true;
    }
    Some(line)
}

/// What a Thread says about itself that decides whether the line may stand.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Standing {
    pub working: bool,
    pub ready: bool,
    pub over: bool,
    /// A question or a permission waits for the person: the card over the field says it, and nothing else does.
    pub asked: bool,
    /// The pill says that the provider is limiting requests and when the agent tries again.
    pub retrying: bool,
    /// The pane's computer is gone or on its way back: the pane is veiled and says so.
    pub link_down: bool,
    /// The agent is on its way up and the field takes words for it (`chat_states::takes_words_while_starting`).
    pub starting: bool,
    /// The agent that was let go of is being brought back: the Thread has its own note of that (`waking Claude Code...`), so the line does not say it twice.
    pub waking: bool,
    /// A session that was read from its record stands as rows while the agent comes up (`ChatLog::previewing`), and the adapter of the agent is not being put
    /// on the computer for the first time (`ChatLog::preparing`: those seconds are the line's own to say, there is nothing else that says them). The Thread's OWN old words
    /// (`ChatLog::preview_is_old`: what it said before its pane went to the agent's screen) are not these: what the person did on that screen is not among them, and the
    /// line that says the agent is reading it is the one thing that tells that they are not the whole.
    pub previewing: bool,
}

impl Standing {
    pub(super) fn of(log: &crate::chat::ChatLog, link_down: bool) -> Standing {
        Standing {
            working: log.working.is_some(),
            ready: log.ready,
            over: log.over,
            asked: log.asked().is_some(),
            retrying: log.retry.is_some(),
            link_down,
            starting: crate::chat_states::takes_words_while_starting(log),
            waking: log.waking,
            previewing: log.previewing() && !log.preview_is_old() && log.preparing.is_none(),
        }
    }

    /// Whether the agent is on its way up and nothing else in the window says so, or asks, or has gone: the line says `Starting`. Not over the rows of a
    /// preview (build225): they are the Thread already, the field takes words for the agent, and a line that came 300 ms in would lift the end of a pane
    /// by its room and let it down again in the frame in which the agent is up, so the Thread of a session that comes back from the agent's own screen
    /// would move twice for words that nobody waits for.
    pub(super) fn starts(self) -> bool {
        self.starting && !self.ready && !self.over && !self.asked && !self.link_down && !self.waking && !self.previewing
    }

    /// Whether the agent is at work and nothing else in the window says so, or asks, or has gone.
    pub(super) fn stands(self) -> bool {
        self.working && self.ready && !self.over && !self.asked && !self.retrying && !self.link_down
    }
}

/// Whether the Thread of `log` has its live line up (`Standing::stands`), for what stands outside the Thread and would move for the same work: the marks of its tab
/// and of its head stand still while this is so (`work_motion`, A829).
pub(crate) fn line_stands(log: &crate::chat::ChatLog, link_down: bool) -> bool {
    Standing::of(log, link_down).stands()
}

/// What the agent does now, from the items of the conversation alone: the call that goes on (in the words of the cards of the tabs), `Thinking` when its
/// last word is a thought, and otherwise what the turn knows between its calls (`between_steps`); none where it knows none of these, which the line
/// says as `Working`. The line asks `doing_in`, which adds what only the log knows; the tests of the items ask this one.
#[cfg(test)]
pub(super) fn doing_of(items: &[Item]) -> Option<String> {
    doing_in(items, None)
}

/// `doing_of`, and what only the log knows: what a command that goes on says it is for (`call_words_in`), and the call that updates the to-do list, which the log keeps out of
/// the items (`ChatLog::hushes`): where no call of the items goes on, the line says Cursor's `Updating todos`, before the thought, the text and the wait between steps that
/// come before that call in the items, for the agent has gone on from them to it. `facts` asks this one; the pill over the field asks `call_words_in` for the call's words, which are the same.
pub(super) fn doing_in(items: &[Item], log: Option<&crate::chat::ChatLog>) -> Option<String> {
    call_words_in(items, log)
        .or_else(|| log.filter(|log| log.updating_todos()).map(|_| crate::chat_tools::updating_todos().to_string()))
        .or_else(|| thinking_words(items))
        .or_else(|| between_steps(items).map(str::to_string))
}

/// What the line says while the agent's last word is a thought: `Thinking` alone, the one word that Cursor's live row says. The title that the thought gives itself is not
/// said while it grows (it was, after a dot, until Cursor's live row was read: its live branch is the action with no details): the row of the thought says it once the thought is over
/// (`rows::thought_words`). They are the very words of the thought's own row while it grows, so a Thread whose row says it and a Thread that has no row to (thoughts that are not shown)
/// read one line.
fn thinking_words(items: &[Item]) -> Option<String> {
    let Some(Item::Thought(_)) = items.last() else { return None };
    Some(super::rows::thought_words(true, None, None))
}

/// The first word of what the line says while the agent thinks, as the row of a thought says it too (`rows::thought_words`).
const THINKING: &str = tr_const!("Thinking");

/// What the line says while the agent waits for the person: a thought that waits has the title `Waiting for your response`, which the notice that comes after `WAITS_FROM` says in
/// full words and with what to do, so the title is not said beside `Thinking` too and a narrow pane keeps its room for the notice. The words are those of the window, so the
/// first of them is found as the window says it (`i18n::text`), not as the code spells it.
pub(super) fn untitled_while_waiting(words: String, waits: bool) -> String {
    let thinking = crate::i18n::text(THINKING);
    if waits && words.starts_with(thinking) { thinking.to_string() } else { words }
}

/// What a turn knows while no call goes on and no thought is its last word: `Planning next moves` where nothing has come since the message that began
/// the turn or the last row is the result of a call that ended. None for the rest (a plan, a note, an answered question), which the line says as `Working`, and for the
/// agent's own text, which it says as nothing (`writing`; it said `Writing` until b2493). A message that waits to be sent is no part of the turn (the log keeps it at the end
/// of the list until the turn is over, `ChatLog::tail`), so what came before it is the last word; and a call that goes on is never planning: where one
/// does and the words of the call were not read (they are not, with a message that waits under it), the line says `Working` as it did.
fn between_steps(items: &[Item]) -> Option<&'static str> {
    let told = told_of(items);
    if running_call_at(told).is_some() {
        return None;
    }
    match told.last()? {
        Item::User { .. } => Some(tr!(PLANNING)),
        Item::Tool(tool) if tool.state != ToolState::Running => Some(tr!(PLANNING)),
        _ => None,
    }
}

/// The items of the turn as the line tells them: a message that waits to be sent is no part of it (`ChatLog::tail`), so what came before that message is the last word.
fn told_of(items: &[Item]) -> &[Item] {
    &items[..items.iter().rposition(|item| !matches!(item, Item::User { queued: true, .. })).map_or(0, |last| last + 1)]
}

/// Whether the agent's own text is the last word of the turn and no call goes on (b2493, his A987a «Writing нет»): the answer streams, the text is the sign that the agent
/// works as Cursor has it (no status is drawn then), and the line says nothing and keeps its room (`Facts::writes`). The line said `Writing` there until now, a word of the
/// desk's recommendation of A937c and not Cursor's. A thought that is the last word is `Thinking`, and a call that ended is `Planning next moves`: those stay.
pub(super) fn writing(items: &[Item]) -> bool {
    let told = told_of(items);
    running_call_at(told).is_none() && matches!(told.last(), Some(Item::Said(_)))
}

/// Whether `doing` is the word that `between_steps` gives a turn, in the language of the window.
fn is_between_steps(doing: &str) -> bool {
    doing == tr!(PLANNING)
}

/// Whether the engine has told words of its own for the turn that are no call's title (`Working.doing`): a stop that is on its way, the compaction of
/// the context (`Compacting context...`, or the same with the reason after it) and an agent that reaches for its server again (`chat::reconnect`). The pill says them, and the line does not call that planning or writing.
fn engine_speaks(told: Option<&str>) -> bool {
    told.is_some_and(|words| words == crate::chat::CANCELLING || words.starts_with("Compacting context") || Reconnecting::read(words).is_some())
}

/// The call that goes on, in the words of its row (`Running python3 report.py`, `Reading src/main.rs`, and the agent's own verb where its title
/// begins with one), or in the words of the cards of the tabs where several go on at once (`Reading 2 files`); none where no call is at work.
/// The row of the Thread, the pill over the field and this line said one call three ways, and a script that began with an assignment was
/// `Ran rounds='/Users/...'` in one and its raw title in another (b720): they now ask the row's own words. Where it is given the log it adds what the line says for a command that goes on: what the agent
/// said it is for (`Tool::purpose`), which is said in the place of a command line that says too little or too much (`chat_tools::described_words`, b2311). The row of the command says those words whenever
/// it has them (`chat_tools::purposed`), and the line and the pill over the field say them too (b3194; the pill was the one place that still said the command line): the line is quiet while that row
/// is in sight (`Facts::carried`), and where the row is not in sight these are the words of the line. Without the log there is no purpose to say (`doing_of`, for the tests of the items).
fn call_words_in(items: &[Item], log: Option<&crate::chat::ChatLog>) -> Option<String> {
    let now = doing_at_work(items, log);
    let Some(crate::activity::Now::At { same, .. }) = *now else { return None };
    if same == 1
        && let Some(tool) = running_call(items)
    {
        // A call that had no words of its own says what Cursor's line says of that step (`chat_tools::step_words`), and a helper's call that says nothing of
        // what it was sent to do says what helper it is (`helper_call_words`); the rows of the Thread keep `said` as it was.
        if let Some(words) = helper_call_words(tool).or_else(|| crate::chat_tools::step_words(tool)) {
            return Some(words);
        }
        if let Some(words) = crate::chat_tools::described_words(tool, log.and(tool.purpose.as_deref())) {
            return Some(on_one_line(&words));
        }
        let (verb, said) = crate::chat_tools::words(tool, tool.state);
        return Some(if said.is_empty() { verb } else { format!("{verb} {}", on_one_line(&said)) });
    }
    crate::activity::act_words_of((*now).as_ref())
}

/// Where the rows keep what the turn is doing with the agent at work (`doing_at_work`) and the kinds of tools it has run (`facts`).
const DOING_AT_WORK: &str = "doing_at_work";
const TURN_KINDS: &str = "turn_kinds";

/// What the last turn is doing with the agent at work (`activity::now_of_items`), read from the end of the turn: the line, the pill over the field and the chips each ask it in every frame. Where `items`
/// are the rows of `log` the rows keep the answer until one of them changes, so a long turn is read once for each change and not once for each ask; the items of a test, which no log holds, are read each time.
fn doing_at_work(items: &[Item], log: Option<&crate::chat::ChatLog>) -> std::sync::Arc<Option<crate::activity::Now>> {
    match log {
        Some(log) if std::ptr::eq(items.as_ptr(), log.items.as_ptr()) && items.len() == log.items.len() => {
            log.items.memo_for(DOING_AT_WORK, (), |rows| crate::activity::now_of_items(rows, true))
        }
        _ => std::sync::Arc::new(crate::activity::now_of_items(items, true)),
    }
}

/// What a command says in the line, on ONE line, as its row says it (`Ran python3 - <<'EOF' \u{2026}`): its first line and a mark that more follow. A script that goes on is many lines, and
/// text that has a break in it is laid out as lines even in a box that is told not to wrap, so the line grew to the height of the script and was drawn over the rows above it and the
/// chips under it, faded while it came in (the owner's recording of a real run, f05).
fn on_one_line(said: &str) -> String {
    let (line, more) = super::rich::first(said);
    if more { format!("{line} \u{2026}") } else { line }
}

/// What the line says of the call of a sub-agent of the agent's own that says nothing of what it was sent to do (its title is only the name of the tool that starts one:
/// `Task`, `tool call`): which one it is, `Subagent: Explore`, where the adapter told the kind of it, and `Subagent` where it did not. It is the agent's own sub-agent, so it is
/// a subagent and never a worker (the agents that a Manager starts through Cursio are `helper_words`). The call of one whose title says what it is for keeps those words
/// (`Waiting on 2 subagents` names them by the same title, b2059).
fn helper_call_words(tool: &Tool) -> Option<String> {
    if !super::rich::begins_a_helper(tool) || super::rich::delegated_title(&tool.title).is_some() {
        return None;
    }
    // The kind that the adapter told, else the name that Codex's adapter puts in the title of a sub-agent's start (`Start subagent Ada`).
    let kind = tool.agent.as_deref().map(str::trim).filter(|kind| !kind.is_empty()).or_else(|| crate::acp::stage_of(&tool.title).map(|(_, name)| name));
    let kind = kind.map(|kind| crate::graphemes::head(kind.trim(), NAME_MOST)).filter(|kind| !kind.is_empty());
    Some(match kind {
        Some(kind) => format!("{} {kind}", tr!("Subagent:")),
        None => tr!("Subagent").to_string(),
    })
}

/// What the line says where it would only say `Working` and workers of this chat are at work (`Facts::helped_by`): `Worker: reviewer`, and `Workers: reviewer,
/// fixer` for more than one, each as its pane and its tab call it. None where no worker has a name to say. The word is `worker_word`'s.
pub(super) fn helper_words(names: &[String]) -> Option<String> {
    let named: Vec<&str> = names.iter().map(|name| crate::graphemes::head(name.trim(), NAME_MOST)).filter(|name| !name.is_empty()).collect();
    if named.is_empty() {
        return None;
    }
    Some(format!("{}: {}", crate::worker_word::label(named.len() != 1), named.join(", ")))
}

/// Where in the items the call of this turn that is at work stands (`running_call`'s, as an index): the Thread knows from it whether that call has a row in sight.
pub(super) fn running_call_at(items: &[Item]) -> Option<usize> {
    items.iter().enumerate().rev().take_while(|(_, item)| !matches!(item, Item::User { .. })).find_map(|(at, item)| match item {
        Item::Tool(tool) if tool.parent.is_none() && tool.state == ToolState::Running => Some(at),
        _ => None,
    })
}

/// The call of this turn that is at work, the last one, not counting what a helper does under it.
fn running_call(items: &[Item]) -> Option<&Tool> {
    items
        .iter()
        .rev()
        .take_while(|item| !matches!(item, Item::User { .. }))
        .find_map(|item| match item {
            Item::Tool(tool) if tool.parent.is_none() && tool.state == ToolState::Running => Some(tool),
            _ => None,
        })
}

/// What the pill over the field says of what the agent does: the live line's words for the call that goes on, else what the agent or the engine
/// told (`Working.doing`: `Compacting context`, the title of what it began). A stop that is on its way is said as the engine told it, whatever
/// call is still going.
pub(super) fn pill_words(log: &crate::chat::ChatLog) -> Option<String> {
    let told = log.working.as_ref()?.doing.clone();
    if told.as_deref() == Some(crate::chat::CANCELLING) {
        return told;
    }
    // An agent that reaches for its server again is said so in the words of this window, whatever call is still going, as the line says it (`facts`).
    if let Some(reconnecting) = told.as_deref().and_then(Reconnecting::read) {
        return Some(reconnecting.said());
    }
    call_words_in(&log.items, Some(log)).or(told)
}

/// Whether the words of the pill (`pill_words`) count the helpers that are at work, `Running 2 subagents`: the strip that counts them in a place of its own (`chat-subagents`, `2 subagents
/// running`) would say the number a second time (b3983). A stop that is on its way is said in the place of the call, so no helpers are counted then.
pub(super) fn pill_counts_helpers(log: &crate::chat::ChatLog) -> bool {
    let stopping = log.working.as_ref().is_some_and(|working| working.doing.as_deref() == Some(crate::chat::CANCELLING));
    !stopping && matches!(*doing_at_work(&log.items, Some(log)), Some(crate::activity::Now::At { ref act, same }) if same > 1 && act.verb == crate::activity::Verb::Agent)
}

/// What a frame knows when the line may stand: what the agent does and for how long.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    pub doing: Option<String>,
    pub secs: u64,
    /// A run that takes pictures to keep (and does not step the clock by hand): the line is there from the first frame and says what the agent does
    /// in that frame. Such a run draws only where a script looks, so a wait counted on the frames that are drawn would make a picture depend on how
    /// long the script took between two looks (the Dark one without the line and the Light one, a moment later, with it). The line of the START has it
    /// in any run that a script drives and does not step (`start_steady`).
    pub steady: bool,
    /// The clock is stepped by hand (`CURSIO_MOTION=step`): the seconds of the turn are then counted on that clock, as the waits are, and not
    /// read from the real one that a script does not move.
    pub stepped: bool,
    /// How many things the agent has told (`ChatLog::news`): the line is quiet for as long as this stands still, and the clock of the quiet
    /// words begins again with the frame that sees it change.
    pub news: u64,
    /// The agent's last word is a thought that says that it waits for the person (`waits_in`, in the words of its card): the line says that it may
    /// be waiting for an answer once the agent has told nothing for `WAITS_FROM`, and for as long as that thought is its last word.
    pub waits: bool,
    /// The line is the line of a START (`start_facts`): it comes `start_after` after the start began, and not `COME_AFTER` after its first frame.
    pub start: bool,
    /// How long into the start its line comes (only of a start): `START_AFTER` for every card but those that name a long first start, whose line comes with the first second of the count
    /// (`cards::count_from_of`), so that the line and its count meet as they do at six seconds. Zero (what `Default` gives) stands for `START_AFTER`: read it by `start_wait`.
    pub start_after: Duration,
    /// What the start waits for, in the few words that the card of the agent gives (`VendorAcpQuirks::start_waits_for`), none for an agent whose card does not know and for a start whose line says something else (the install
    /// of its adapter, the reading of a Thread's own words). It is put after the words of the line once the start has gone on for `START_SAYS_FROM` (`began_ago`).
    pub start_waits: Option<String>,
    /// The line counts the seconds of this start, in the place and the digits of a turn's (`Facts::start_time`): the card of the agent names a long first start (`cards::names_a_long_start`: dsh and Hermes Agent, about a
    /// minute) and the line says the plain `Starting X…`, so that a person who switches to it with the rows of the old Thread above, where the card of an empty Thread does not stand, is shown as that card shows it that the
    /// start goes on. False for every other card, for the install of an adapter (its words count their own seconds) and for the reading of a Thread's own old words.
    pub start_counts: bool,
    /// A Stop of this window has gone unheard for `STOP_WAIT` and the turn goes on (`ChatView::stop_look` is Force stop): the line says that the agent
    /// has not stopped, in the warning ink, and has no other words to add to the verb. Never of a start, which has no Stop.
    pub not_stopped: bool,
    /// How long the start had gone on when the frame was drawn (`began_ago`, from `Terminal::start_age`): a Thread whose first frame comes late (a tab that was
    /// not in front when it opened) has been starting for that long, and its line must not wait for the quiet once more. Zero for a turn.
    pub began_ago: Duration,
    /// A row of the Thread that is drawn is at work and says so itself (`ChatView::row_tells_the_work`: the newest thought, or the call that goes on,
    /// with its own shimmer): the line then says nothing of the verb and what it is done to, and keeps its room. It still speaks where no row can, which
    /// is a wait for an answer, a Stop (from its press on, and the one that was not heard), a quiet agent and a turn that is sent again. Never of a start.
    pub carried: bool,
    /// The agent's own text is the last word of the turn and no call goes on (`writing`, b2493, his A987a): the answer streams, the text is the sign that the agent works (Cursor
    /// draws no status then), and the line says nothing and keeps its room, as it does where a row says the work (`carried`). It speaks again where no text can, which is the
    /// same list: a Stop, a quiet agent and a turn that is sent again. Set by `facts` from the log; never of a start.
    pub writes: bool,
    /// The person has said something before the agent is up, and it stands in the Thread as a row that waits (`ChatLog::early_row`): the line of the start
    /// comes `COME_AFTER` after the first frame that saw those words wait, and not `START_AFTER` after the start, for the person is waiting on it now. Only
    /// of a start.
    pub words_wait: bool,
    /// What a Stop did to the turn (`Stopped`): from the frame of the press the line says `Stopping`, in the place of what the agent did.
    pub stopped: Stopped,
    /// How many helpers of the turn are at work (`helpers_at_work`): a Stop ends them with the agent, and the words of the stop say so.
    pub helpers: usize,
    /// Only the agent's own stream is at work (b3384): no call goes on (a tool may take minutes and tells what it does), no helper is at work, the engine says nothing of its own
    /// (a stop on its way, a compaction, the to-do list that is updated) and the agent does not wait for the person. Its silence is then the stream's, and past `STALL_FROM`
    /// of it the line says that the connection stalled (`stalled_words`). Set by `facts` from the log; never of a start.
    pub stream: bool,
    /// The engine says that the agent has said nothing for this many seconds, more than it may while nothing else is waited for (`ChatLog::silent`, `Event::Silent`): the line says so in place of its own
    /// notice of a quiet agent and has `Keep waiting` and `Open in Terminal` beside the Stop. Never of a start.
    pub silent: Option<u64>,
    /// The engine says that the agent reaches for its server again (`chat::reconnect`), and `doing` has the words of that: the line says them even where a row says the work, as it says a retry, for no
    /// row can tell the person that the agent has lost its connection. Never of a start.
    pub reconnects: bool,
    /// A call of the turn is open (`running_call_at`): a build that takes ten minutes is no hang, so a stall over a call is never offered `Stop and send again`, and the line says why (`stall_for`). Set by
    /// `facts` from the log; never of a start.
    pub call_open: bool,
    /// The kinds of the tools that the turn has run so far (`activity::turn_kinds`), each once: what the turn could have changed on the disk, for `stall_for`. Never of a start.
    pub kinds: Vec<String>,
    /// The agent of the Thread as its card names it (`agent_of`), for the silence that its card allows (`offer_from`); empty where it has no card.
    pub agent: &'static str,
    /// The turn began with a message of the person's, so that there is one to say again (`ChatLog::turn_message`). Never of a start.
    pub said: bool,
    /// The computer came back while this turn was at work (`returns`, `returned`): how many things the agent had told when it did. While the agent has told nothing since, the wait is counted from the
    /// return, and the line says that the computer is back (`return_stall`). Never of a start.
    pub returned: Option<u64>,
}

/// What a Stop did to the turn that the line is of (b2055).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Stopped {
    /// No stop is on its way.
    #[default]
    No,
    /// This window pressed Stop that many seconds ago: the line counts them from the press, as the field's button has said `Stopping` since.
    Pressed(u64),
    /// The agent says that it is stopping what it does, and this window has no press to count from (another window asked, or the key did).
    Told,
}

impl Facts {
    /// How long into the start its line comes: the card's own moment (`start_after`), and the common `START_AFTER` for facts that name none (a set of facts that was built from `Default`).
    pub(super) fn start_wait(&self) -> Duration {
        if self.start_after.is_zero() { START_AFTER } else { self.start_after }
    }

    /// How long the start has gone on, told as the seconds of a turn are (`elapsed::took_secs`), where the line of this start counts (`start_counts`) and has come (`start_wait`): none for a start of any other card, for a run of
    /// pictures (a count there would make a picture depend on how long a script took) and before the line's own moment. `framed` is how long the frames of this stretch have been drawn, for a Thread whose first
    /// frame came after its start (`began_ago`).
    pub(super) fn start_time(&self, framed: Duration) -> Option<String> {
        if !self.start || !self.start_counts || self.steady {
            return None;
        }
        let age = self.began_ago.max(framed);
        (age >= self.start_wait()).then(|| crate::elapsed::took_secs(age.as_secs()))
    }

    /// These facts of a start that has gone on for `age` when the frame is drawn; the facts of a turn are what they were.
    pub(super) fn began_ago(mut self, age: Duration) -> Facts {
        if self.start {
            self.began_ago = age;
            if age >= START_SAYS_FROM && let (Some(words), Some(doing)) = (self.start_waits.take(), self.doing.as_mut()) {
                doing.push(' ');
                doing.push_str(&words);
            }
        }
        self
    }

    /// These facts of a turn whose Stop of this window has gone unheard (`yes`); a start has no Stop to say it of.
    pub(super) fn not_stopped(mut self, yes: bool) -> Facts {
        self.not_stopped = yes && !self.start;
        self
    }

    /// These facts of a turn that the computer came back in (`returned`: the count of the agent's news at the return); a start has no turn to be in.
    pub(super) fn returned(mut self, at: Option<u64>) -> Facts {
        self.returned = at.filter(|_| !self.start);
        self
    }

    /// These facts of a turn in which a row that is drawn says the work already (`yes`); a start has no row to say it.
    pub(super) fn carried(mut self, yes: bool) -> Facts {
        self.carried = yes && !self.start;
        self
    }

    /// These facts of a turn that a Stop has been asked of (`how`); a start has no Stop.
    pub(super) fn stopped(mut self, how: Stopped) -> Facts {
        self.stopped = if self.start { Stopped::No } else { how };
        self
    }

    /// These facts of a turn that knows nothing to say, where helpers of this chat are at work: the line names them (`helper_words`) in the place of `Working`, and of
    /// `Planning next moves`, which is no more than that nothing has come since a result (a turn that waits for its helper has not planned anything: Cursor's line names the
    /// helper there too, and the line of a helper's call in the Thread already does, `waiting_words`). `names` is the panes that the chat started and that are at work, each as its
    /// row calls it, and is asked only where the line would say one of those two (the window makes that list). What the agent does has words of its own, which stay, and so has
    /// its writing (the line says nothing then, `writes`, and no helper is named over the text); a start has no helper to name.
    pub(super) fn helped_by(mut self, names: impl FnOnce() -> Vec<String>) -> Facts {
        if self.start || self.writes || !self.doing.as_deref().is_none_or(|doing| doing == tr!(PLANNING)) {
            return self;
        }
        if let Some(words) = helper_words(&names()) {
            self.doing = Some(words);
            // A turn that waits on panes that the chat started is at work in them: its silence is no stream's.
            self.stream = false;
        }
        self
    }

    /// What the line says in the place of its verb and what it is done to: the words of the stop from the frame of its press on (what the agent did is no longer what the
    /// person waits for), else what the agent does now.
    pub(super) fn said(&self) -> Option<String> {
        if self.stopped == Stopped::No { self.doing.clone() } else { Some(stopping_words(self.helpers)) }
    }
}

/// What the agent of a Thread is called in a sentence: the name of its card (`Claude Code`), found as the field's start line finds it, by the
/// agent's own program in the line that began the Thread and then by the name the agent said; none where it has no card.
fn agent_of(log: &crate::chat::ChatLog, command: Option<&str>) -> &'static str {
    card_of(log, command).map_or("", |card| card.display_name)
}

/// The card of the agent of a Thread, found the same way.
pub(super) fn card_of(log: &crate::chat::ChatLog, command: Option<&str>) -> Option<&'static crate::vendors::VendorSpec> {
    let program: Vec<String> =
        command.and_then(crate::agents::acp_command_of).map(|own| own.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    crate::vendors::acp_vendor(&program, &log.who, false)
}

/// The facts of a conversation, none where the line may not stand. Nothing is read of the items where it may not. `command` is the line that
/// began the Thread, which tells the agent's program where the agent has not said who it is.
pub(super) fn facts(log: &crate::chat::ChatLog, link_down: bool, command: Option<&str>) -> Option<Facts> {
    if !Standing::of(log, link_down).stands() {
        return None;
    }
    let secs = log.working.as_ref().map_or(0, |working| working.for_how_long().as_secs());
    // A run that takes pictures says no seconds (as the pill does): what time went by is not in a picture.
    #[cfg(feature = "offscreen")]
    let secs = if widgets::deterministic_clock() { 0 } else { secs };
    let (steady, stepped) = clock_modes();
    let card = card_of(log, command);
    let waits = card.is_some_and(|card| waits_in(&log.items, |title| card.acp_quirks.waits_for_person(title)));
    // A turn that waits on helpers and on nothing else says what it waits on (b2059), where it used to say the call of the last of them.
    let (helpers, only_helpers) = helpers_at_work(&log.items);
    // The words of a turn between its calls give way to what the engine itself says of it (`engine_speaks`): the pill says that, and the line says `Working`.
    let told = log.working.as_ref().and_then(|working| working.doing.as_deref());
    // The agent reaches for its server again (`chat::reconnect`): the line says so in the words of this window, in the place of what the agent did before it lost its connection.
    let reconnecting = told.and_then(Reconnecting::read);
    let doing = match reconnecting {
        Some(reconnecting) => Some(reconnecting.said()),
        None => waiting_words(&helpers)
            .filter(|_| only_helpers)
            .or_else(|| doing_in(&log.items, Some(log)).filter(|words| !(is_between_steps(words) && engine_speaks(told))))
            // A thought that says it waits for the person is titled with that wait (`Waiting for your response`), which the notice that comes after `WAITS_FROM` says in full words
            // and with what to do: its title is not said beside `Thinking` too, so that a narrow pane keeps its room for the notice.
            .map(|words| untitled_while_waiting(words, waits)),
    };
    // The agent's own text is the last word and nothing else has words: the line is silent and keeps its room (`Facts::writes`, b2493). The engine's own words (a stop that is on its
    // way, a compaction) are the pill's, and the line then says `Working` as it did.
    let writes = doing.is_none() && writing(&log.items) && !engine_speaks(told);
    // Only the agent's own stream is at work (`Facts::stream`, b3384). A message that waits to be sent is no part of the turn, so the call that goes on is looked for as `between_steps` does.
    let open = running_call_at(told_of(&log.items)).is_some();
    let stream = !waits && helpers.is_empty() && !open && !log.updating_todos() && !engine_speaks(told);
    // A call is open and nothing else keeps the silence from being the stream's own: not the wait for the person, the to-do list or the engine's own words, which have words of their own.
    let call_open = open && !waits && !log.updating_todos() && !engine_speaks(told);
    Some(Facts {
        doing,
        writes,
        secs,
        steady,
        stepped,
        news: log.news,
        waits,
        start: false,
        start_after: START_AFTER,
        start_waits: None,
        start_counts: false,
        not_stopped: false,
        began_ago: Duration::ZERO,
        carried: false,
        words_wait: false,
        stopped: Stopped::No,
        helpers: helpers.len(),
        stream,
        // How long the engine says the agent has been silent, counted on from what the Thread was told; a run of pictures keeps the number it was told.
        silent: log.silent.map(|silent| {
            #[cfg(feature = "offscreen")]
            if widgets::deterministic_clock() {
                return silent.told();
            }
            silent.for_how_long().as_secs()
        }),
        reconnects: reconnecting.is_some(),
        call_open,
        kinds: log.items.memo(TURN_KINDS, crate::activity::turn_kinds),
        agent: agent_of(log, command),
        said: log.turn_message().is_some(),
        returned: None,
    })
}

/// How the clock of this run is read: `steady` where pictures are taken and the clock is not stepped (the line is there from the first frame),
/// `stepped` where a script moves it by hand (`CURSIO_MOTION=step`: the waits are counted on that clock, which is exact). Only a run of pictures
/// that is not stepped has no clock to count on.
fn clock_modes() -> (bool, bool) {
    #[cfg(feature = "offscreen")]
    {
        (widgets::deterministic_clock() && !widgets::step_mode(), widgets::deterministic_clock() && widgets::step_mode())
    }
    #[cfg(not(feature = "offscreen"))]
    {
        (false, false)
    }
}

/// What the start of this Thread's agent waits for, in the words of its card (`VendorAcpQuirks::start_waits_for`): only where the line says that the agent starts, and not where it says that the adapter is put on the computer
/// (`preparing`, which counts its own seconds) or what the agent does for the Thread's own old words.
fn start_waits(log: &crate::chat::ChatLog, command: Option<&str>, preparing: Option<u32>) -> Option<String> {
    if preparing.is_some() || log.preview_is_old() {
        return None;
    }
    card_of(log, command).and_then(|card| card.acp_quirks.start_waits_for()).map(|words| tr!(words).to_string())
}

/// Whether this Thread's agent is on its way up and its card names a long first start (`cards::names_a_long_start`), so that the seconds of the start are counted on the screen: by the line over the rows
/// (`Facts::start_counts`) and, to draw them again each second, by the beat of the Thread (`ChatView::keep_time`). `command` finds the card as `card_of` does.
pub(super) fn start_is_counted(log: &crate::chat::ChatLog, command: Option<&str>) -> bool {
    log.is_starting() && card_of(log, command).is_some_and(super::cards::names_a_long_start)
}

/// The facts of a conversation whose agent is on its way up, none where the line may not stand (`Standing::starts`). The words are the ones that the
/// start has always had (`starting_words_for`: `Starting X`, and the first install of the adapter named while it goes on); they are the line's verb
/// and the rest, with no time of their own, since the install counts its seconds in its words. `command` names the agent before it has said who it
/// is, and `covered` is whether a card of the room says what is going on already (a session that is asked for, a program that could not start).
pub(super) fn start_facts(log: &crate::chat::ChatLog, link_down: bool, covered: bool, command: Option<&str>) -> Option<Facts> {
    if covered || !Standing::of(log, link_down).starts() {
        return None;
    }
    let preparing = log.preparing.as_ref().map(|(_, secs)| *secs);
    let agent = agent_of(log, command);
    let who = if log.who.trim().is_empty() { agent } else { log.who.as_str() };
    let (steady, stepped) = clock_modes();
    let steady = start_steady(steady, stepped, scripted());
    Some(Facts {
        // Over the Thread's own old words the line says what the agent is doing for them (`Reading what OpenCode did on its screen`); everywhere else it says that the agent starts.
        doing: Some(if log.preview_is_old() && preparing.is_none() { super::cards::screen_words_for(who) } else { super::cards::starting_words_for(who, preparing) }),
        secs: 0,
        steady,
        stepped,
        news: log.news,
        waits: false,
        start: true,
        start_after: super::cards::count_from_of(card_of(log, command)),
        start_waits: start_waits(log, command, preparing),
        start_counts: start_is_counted(log, command) && preparing.is_none() && !log.preview_is_old(),
        not_stopped: false,
        began_ago: Duration::ZERO,
        carried: false,
        writes: false,
        words_wait: log.early_row().is_some(),
        stopped: Stopped::No,
        helpers: 0,
        stream: false,
        silent: None,
        reconnects: false,
        call_open: false,
        kinds: Vec::new(),
        agent: "",
        said: false,
        returned: None,
    })
}

/// Whether a script drives this window (`CURSIO_SCRIPT`). Such a run draws only where a step looks, so nothing is drawn because time went by: a wait
/// that is counted on the frames that are drawn comes late by as long as the script waited without a step (found by `adapter_install_gui` and
/// `silent_agent_gui`, which look once after one long wait and found no line). A window that nobody drives draws every frame and counts them.
fn scripted() -> bool {
    static SCRIPTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SCRIPTED.get_or_init(|| std::env::var_os("CURSIO_SCRIPT").is_some())
}

/// Whether the line of the start is there from the first frame that sees the agent starting (`Facts::steady`): in a run of pictures that is not
/// stepped (`steady`, from `clock_modes`) and in a run that a script drives and does not step. The wait of the line (`COME_AFTER`) is for a person's
/// eye, and a script looks only where it says; a run that moves the clock by hand (`stepped`) counts the wait on that clock, which is exact.
pub(super) fn start_steady(steady: bool, stepped: bool, scripted: bool) -> bool {
    steady || (scripted && !stepped)
}

/// What a frame has to say: the agent at work, or the agent on its way up (`start_facts`), and none of the two where the line may not stand.
pub(super) fn facts_for_frame(log: &crate::chat::ChatLog, link_down: bool, covered: bool, command: Option<&str>) -> Option<Facts> {
    facts(log, link_down, command).or_else(|| start_facts(log, link_down, covered, command))
}

/// The words that the line stands on: what is compared to know that it changed, and held for `HOLD` before it does.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    verb: String,
    rest: String,
}

/// What the line shows now, and how far it has come in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shown {
    pub line: LiveLine,
    /// 0 to 1: how far the line has come in, as the curve of its arrival says (`design::motion::TRAY_IN`): it clears by it and rises by what is left of it. Always 1 where motion is
    /// not wanted.
    pub alpha: f32,
    /// The line changed its VERB a moment ago and the new words are coming in while the old ones go out. None for a line at rest, for new words under the
    /// same verb (another file, another command: those take the place of the old in one frame), and where motion is not wanted.
    pub entry: Option<Entry>,
}

/// A change of verb in the line (`Reading` to `Running`): the new words come in over `ROLL`, rising `ENTRY_RISE` points to their place, and the old ones go up and out over
/// the same time, a little above where they stood (b2491: they were 150 ms for the new and 100 for the old). Both are told as how far they have come, 0 to 1, and the drawing
/// eases them by `Tempo::ROLL`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    /// The verb and what it was done to, as the line said them before.
    pub old_verb: String,
    pub old_rest: String,
    /// How far the new words have come in.
    pub came: f32,
    /// How far the old words have gone out.
    pub went: f32,
}

/// What a frame is given: the line (none where there is none), the room that it keeps under the last row, and whether the frame has to
/// ask for the next one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Laid {
    pub line: Option<Shown>,
    pub room: f32,
    pub frames: bool,
    /// The line is up but says nothing, because a row of the Thread that is at work says it (`Facts::carried`): nothing is drawn, and the room is kept, so
    /// that the Thread does not move each time the work changes hands between a row and the line.
    pub quiet: bool,
}

/// The room under the last row that the line keeps, and the move it makes between none and `ROOM`: where the Thread itself leaves room under its end (a short Thread in a tall
/// pane) the line costs nothing, and in every pane that the Thread fills the end rises once by `ROOM`, in the first frame of a turn at work (`Reserve::set`: the frame in which the
/// message that began it is drawn, whose own arrival moves the end already), and falls once when the turn ends, over `Tempo::LEAVE`: when the last words of an answer are still waiting
/// to be let into view, after them (`Live::hold_room_for_words`), and in the frame in which a card that asks comes on the curve that the card grows on (`Live::card_asks`). It does not wait for the
/// line, which comes `COME_AFTER` later: the end would rise a second time, under a reader's eyes, for a line that is not drawn yet.
#[derive(Default)]
struct Reserve {
    to: f32,
    from: f32,
    began: Option<Instant>,
    /// The curve that the frame which began the move on gave it (`Live::card_asks`): none lets the direction of the move say how it goes.
    curve: Option<widgets::Curve>,
}

/// How the room under the last row goes when the turn ends: in the time of `Tempo::LEAVE`, slow at both ends.
const FALL: widgets::Tempo = widgets::Tempo { time: widgets::Tempo::LEAVE.time, curve: widgets::Curve::EASE_IN_OUT };

impl Reserve {
    /// The room is `to` from this frame, with no move: the first frame of a turn at work.
    fn set(&mut self, to: f32) {
        (self.to, self.from, self.began, self.curve) = (to, to, None, None);
    }

    fn at(&self, now: Instant) -> f32 {
        let Some(began) = self.began else { return self.to };
        let done = now.saturating_duration_since(began).as_secs_f32() / widgets::Tempo::LEAVE.time.as_secs_f32();
        if done >= 1.0 {
            return self.to;
        }
        // The room falls when the turn ends, while the rows that it takes down are still going up with the last words of the answer: a fall that begins quick turned them in one frame, by
        // a third of the room (a row went up by 3 points and down by 9 in the next), so it begins slow and is quick in the middle.
        let curve = self.curve.unwrap_or(if self.to < self.from { FALL.curve } else { widgets::Tempo::LEAVE.curve });
        self.from + (self.to - self.from) * curve.at(done)
    }

    /// The room is to be `to`. A move that begins here goes on the `curve` that the frame gave it, or on the curve that its direction has.
    fn aim(&mut self, to: f32, now: Instant, moves: bool, curve: Option<widgets::Curve>) {
        if (to - self.to).abs() > f32::EPSILON {
            self.from = self.at(now);
            self.to = to;
            self.began = moves.then_some(now);
            self.curve = curve;
        }
    }

    fn moving(&self, now: Instant) -> bool {
        self.began.is_some() && self.at(now) != self.to
    }
}

/// What the line stands on across frames: when this stretch of work began, what the line shows and since when, when its words came in (they stay for
/// `HOLD`), since when the agent has told nothing, and the room it keeps.
#[derive(Default)]
pub(super) struct Live {
    since: Option<Instant>,
    /// The frame's time when it first saw words of the person wait for the agent (`Facts::words_wait`): the line of the start comes `COME_AFTER` after it.
    words: Option<Instant>,
    up: Option<(Said, Instant)>,
    /// The frame's time in which the words that stand (`up`) came in, and again in which they were replaced: they stay for `HOLD` from it before the next replace them.
    words_at: Option<Instant>,
    /// The count of the agent's news (`Facts::news`) that the last frame saw, and the frame's time when it first saw that count: the agent has
    /// said and done nothing since then.
    heard: Option<(u64, Instant)>,
    /// That the line has said that the agent may be waiting for an answer, and the agent's last word has said it since: it is kept while that stands,
    /// across the agent's later thoughts and counts, which come about every minute and are no answer.
    waiting: bool,
    /// The words that the line said before its verb changed, and when the new ones began to come in (`Entry`): none once both moves are over.
    changed: Option<(Said, Instant)>,
    /// When the line last had to come (`COME_AFTER`): the first frame of the stretch of work, and again the first frame in which no row says the work
    /// (`Facts::carried`).
    gap: Option<Instant>,
    /// That the line has had its room in this stretch of work: it is kept while a row says the work in its place.
    kept: bool,
    /// Whether the last frame was a turn at work (a start is not one: `Facts::start`): the first frame of it has the room at once (`Reserve::set`).
    worked: bool,
    /// That words of an answer are still waiting to be let into view (`hold_room_for_words`): the room stays while they come, and goes after them.
    holds: bool,
    /// That a card asked over the field in the last frame (`card_asks`), and the frame's time in which it first did.
    asking: bool,
    card_came: Option<Instant>,
    reserve: Reserve,
}

impl Live {
    /// Tells the line that a card asks over the field (`ChatLog::asked`) in the frame of `now`. The card grows in from no height over `Tempo::LEAVE` (`ask_dock::room_comes`) and the
    /// agent that asks is not at work (`Standing::stands`), so the room that the line kept falls in the frame in which the card comes. It falls on the card's own curve then: the rows go
    /// up by what the card takes and down by what the room gives back, and on two curves that turns to a fall in the frames where the room goes faster than the card grows (the rows of a tall pane
    /// sank by a point or two, three frames in a row).
    pub(super) fn card_asks(&mut self, asks: bool, now: Instant) {
        if asks && !self.asking {
            self.card_came = Some(now);
        }
        self.asking = asks;
    }

    /// The computer came back (`returns`) while the turn was at work: the silence of the agent is counted from now, in the line's own clock, which stood still in the sleep and has no word for the
    /// network that went. The words that stand stay and the line does not come again; only the count of the silence begins anew.
    pub(super) fn forget_silence(&mut self) {
        self.heard = None;
    }

    /// Says whether words of an answer are still waiting to be let into view at the pace (`Reveal::is_idle`): the room under the last row that the line keeps stays up while they are, also
    /// after the line is gone, so that the end of the Thread does not go down by the room in the frames that the last words come into view in and up by them again.
    pub(super) fn hold_room_for_words(&mut self, waiting: bool) {
        self.holds = waiting;
    }

    /// The line in the frame of `now`, from the facts of the Thread (none where the line may not stand). It comes `COME_AFTER` after the
    /// first frame of a stretch of work (`START_AFTER` after the beginning of a start) and fades in; after that the words that stand are replaced only once they have stood for
    /// `HOLD` (by what the agent does then, rolling in over `ROLL`); and it goes in the frame in which the Thread says that it may not stand. `moves` is whether motion is wanted.
    #[cfg(test)]
    pub(super) fn lay(&mut self, facts: Option<&Facts>, now: Instant, moves: bool) -> Laid {
        self.lay_with(facts, None, now, moves)
    }

    /// The same where a turn that failed is sent again by itself (`tries`): the words of that are a change that a person asked for with a
    /// Stop in reach and not one of what a call is doing, so they come and change in the frame that they are told in, and what is counted down
    /// is the line's own current value, as the time is.
    pub(super) fn lay_with(&mut self, facts: Option<&Facts>, tries: Option<crate::chat::Retrying>, now: Instant, moves: bool) -> Laid {
        let mut frames = false;
        let mut by_row = false;
        let line = match facts {
            None => {
                (self.since, self.words, self.up, self.words_at, self.heard) = (None, None, None, None, None);
                (self.changed, self.gap, self.kept) = (None, None, false);
                self.waiting = false;
                None
            }
            Some(facts) => {
                let since = *self.since.get_or_insert(now);
                // Where the clock is stepped by hand the turn's seconds are counted on it; the real clock is not moved by a script.
                let stopping = facts.stopped != Stopped::No;
                let secs = match facts.stopped {
                    // The seconds of a stop are counted from its press, never from the beginning of the turn that it ends; a run of pictures says none.
                    Stopped::Pressed(since_press) if !facts.steady => since_press,
                    Stopped::Pressed(_) | Stopped::Told => 0,
                    Stopped::No if facts.stepped => now.saturating_duration_since(since).as_secs(),
                    Stopped::No => facts.secs,
                };
                let mut line = words_with(true, facts.said().as_deref(), secs, tries).expect("the agent is at work");
                if stopping {
                    line.time = (secs >= STOP_TIME_FROM).then(|| crate::elapsed::took_secs(secs));
                }
                // A start that is long as its agent's usual one counts its seconds from the moment its line comes, as the card of an empty Thread does (`start_time`).
                if let Some(time) = facts.start_time(now.saturating_duration_since(since)) {
                    line.time = Some(time);
                }
                let said = Said { verb: line.verb.clone(), rest: line.rest.clone() };
                // A stop is told in the frame that it is asked in: the words of a call wait for `HOLD` so that a call that is over in a moment does not make the line
                // blink, and a stop is no such call.
                let at_once = facts.steady || tries.is_some() || stopping;
                // The words of the person that wait for the agent are remembered only while every frame goes on seeing them wait (`Facts::words_wait`, of a
                // start): any other frame, a row's work included, lets them go, so that a later start counts its wait from its own words.
                if !(facts.start && facts.words_wait) {
                    self.words = None;
                }
                let heard_at = match self.heard {
                    Some((news, at)) if news == facts.news => at,
                    _ => {
                        self.heard = Some((facts.news, now));
                        now
                    }
                };
                // The agent has said and done nothing (no call goes on, no wait is on, and the line says no more than that it is at work: `Working`, or the
                // words of a turn between its calls, `Planning next moves`; the agent's own text is `Working` here too, for the line is silent under it and the notice
                // of a silent minute is the one thing that it may say, `Facts::writes`) since the frame that saw the count of its news as it is now. The whole words
                // are compared and not the verb. A run of pictures that is not stepped has no time to count it on.
                let silent = now.saturating_duration_since(heard_at).as_secs();
                let plain = line.verb == tr!(WORKING) || facts.doing.as_deref().is_some_and(is_between_steps);
                let quiet = (!facts.steady && tries.is_none() && plain).then(|| quiet_words(silent)).flatten();
                // Where only the agent's own stream is at work (`Facts::stream`: no call, helper or wait of the engine's, and no wait for the person) and it has told nothing for
                // `STALL_FROM`, the line says that the connection stalled, in the place of the notice of a quiet agent, whatever the verb is (`Thinking` as well as `Working`). Only
                // the word is given (b3384): the Stop beside it is the person's, and so is the press that stops the turn and says its message again (`stall_for`: only where no call is open and the turn changed
                // nothing on the disk; over a tool that is still running, or a turn that changed files, the line says why there is none).
                // The computer came back while the turn was at work and the agent has told nothing since (`Facts::returned`): the silence is counted from the return (`Live::forget_silence`), and the
                // wait is shorter before the press is offered than for a stream that has only gone quiet (`return_stall`). Nothing is stopped or sent by the line.
                let back = facts.returned.is_some_and(|at| at == facts.news);
                let stall = ((facts.stream || facts.call_open) && !facts.steady && tries.is_none())
                    .then(|| {
                        let kinds = facts.kinds.iter().map(String::as_str).collect::<Vec<_>>();
                        if back { return_stall(silent, facts.call_open, &kinds) } else { stall_for(silent, facts.call_open, &kinds, facts.agent) }
                    })
                    .flatten();
                let quiet = stall.as_ref().and_then(|stall| stall.words.clone()).or(quiet);
                // Where the engine spoke of the silence (`Event::Silent`: it keeps the clock, and the card's own time) its words take the place of the window's own, and the ways out stand beside them. Never said over a
                // Stop that is on its way or a turn that is sent again by itself: those have words of their own.
                let told_silent = facts.silent.filter(|_| tries.is_none() && !stopping && !facts.not_stopped);
                let quiet = told_silent.map(silent_words).or(quiet);
                // The ways out of the wait that has gone on long, as `wait_ladder` has them: the silence that the engine told, and the start that goes on (a run of pictures has none: its clock tells nothing).
                let ways: &'static [Way] = match told_silent {
                    Some(secs) => wait_ladder(Wait::Silent, Duration::from_secs(secs)).ways,
                    None if facts.start && !facts.steady && tries.is_none() && !stopping => wait_ladder(Wait::Starting, now.saturating_duration_since(since).max(facts.began_ago)).ways,
                    None => &[],
                };
                // The agent's last word says that it waits for the person: after `WAITS_FROM` without another word the line says that it may be waiting
                // for an answer, and it goes on saying so for as long as that thought is the agent's last word, whatever the agent tells and counts
                // meanwhile. A run of pictures that is not stepped has no time to count it on, and a wait that is sent again has words of its own.
                self.waiting = facts.waits && !facts.steady && tries.is_none() && (self.waiting || silent >= WAITS_FROM);
                let waits = self.waiting.then(waits_words);
                // A Stop of this window that the agent has not heard for ten seconds: the line says so, as the time is said (told as it is, never held), and
                // while it stands the notice of a quiet agent and the words of a wait for an answer have nothing to add to it.
                let not_stopped = facts.not_stopped.then(not_stopped_words);
                let (quiet, waits) = if not_stopped.is_some() || stopping { (None, None) } else { (quiet, waits) };
                // The seconds that the notice of a silence says (what the engine told, or the window's own count). A turn in which the agent has said nothing at all has the same number as its own time,
                // and a number said twice is noise: the notice says it, with what to do about it, and the time stands only where it tells something else.
                let said_silent = quiet.as_ref().map(|_| told_silent.unwrap_or(silent));
                // The press and the reason are of a turn that goes on as it was: a Stop that is on its way, or has not been heard, has the words and the button of its own. A turn that began with no message of the
                // person's has none to say again.
                let (again, why) = match stall.filter(|_| not_stopped.is_none() && !stopping) {
                    Some(stall) => (stall.offer && facts.said, stall.why),
                    None => (false, None),
                };
                // A row of the Thread that is at work says the work by its own shimmer (`Facts::carried`), and the agent's own text says it by streaming
                // (`Facts::writes`, b2493): the line keeps quiet, and speaks only where no row can: the first moments of the work, the gap between two calls, and
                // a wait, a Stop (just pressed, or not heard), a silence, a retry or a reconnect, which are no row's words. The row of a call still goes on while a Stop is on its
                // way, and it says the work that the person has just ended.
                by_row = (facts.carried || facts.writes)
                    && !facts.start
                    && !stopping
                    && tries.is_none()
                    && !facts.reconnects
                    && quiet.is_none()
                    && waits.is_none()
                    && not_stopped.is_none()
                    && why.is_none()
                    && !again;
                // A notice that no row can say, when it is due in a stretch of work that the line has kept quiet in, is told in its frame and fades in as it comes: it waits
                // for no 300 ms, which are there to keep a line from flashing at the first moments of a turn.
                let at_once = at_once || (self.kept && (quiet.is_some() || waits.is_some() || not_stopped.is_some() || why.is_some() || again));
                if by_row {
                    // It begins again, after `COME_AFTER`, in the first frame in which no row says the work; its room stays once it has had it.
                    (self.up, self.words_at, self.changed, self.gap) = (None, None, None, None);
                    self.kept |= at_once || now.saturating_duration_since(since) >= COME_AFTER;
                    frames |= !self.kept;
                    None
                } else {
                    let gap = *self.gap.get_or_insert(now);
                    // A turn's line comes `COME_AFTER` after the first frame of the turn. The line of a start comes `facts.start_after` after the START (`START_AFTER`, or the first second for a card that
                    // names a long first start), which is older than the first frame where the Thread was not in front when it opened (`began_ago`).
                    // Where the person has said something and waits for the agent, the wait is the words' own: `COME_AFTER` after the frame that first saw
                    // them, never later than the start's own `start_after`.
                    let (waited, come) = if facts.start {
                        let by_start = now.saturating_duration_since(since).max(facts.began_ago);
                        if facts.words_wait && by_start < facts.start_wait() {
                            (now.saturating_duration_since(*self.words.get_or_insert(now)), COME_AFTER)
                        } else {
                            (by_start, facts.start_wait())
                        }
                    } else {
                        (now.saturating_duration_since(gap), COME_AFTER)
                    };
                    match self.up.as_mut() {
                        None if at_once || waited >= come => {
                            self.up = Some((said, now));
                            self.words_at = Some(now);
                        }
                        None => frames = true,
                        Some((up, _)) if *up != said => {
                            // The words that stand stay for `HOLD` from the frame in which they came in (b2491, Cursor's `minHoldMs`); when it is up, what the agent does NOW
                            // takes their place, and what it did in between, however many calls that was, is not said at all.
                            let held_until = self.words_at.map_or(now, |at| at + HOLD);
                            if at_once || now >= held_until {
                                // A new VERB rolls in (the new words rise into place and the old ones go up and out); a new file or command under the same verb takes
                                // the place of the old in one frame.
                                if moves && !at_once && up.verb != said.verb {
                                    self.changed = Some((up.clone(), now));
                                } else {
                                    self.changed = None;
                                }
                                *up = said;
                                self.words_at = Some(now);
                            } else {
                                frames = true;
                            }
                        }
                        Some(_) => {}
                    }
                    let entry = self.changed.as_ref().and_then(|(old, began)| {
                        let gone = now.saturating_duration_since(*began);
                        let done = (gone.as_secs_f32() / ROLL.as_secs_f32()).min(1.0);
                        (moves && gone < ROLL).then(|| Entry { old_verb: old.verb.clone(), old_rest: old.rest.clone(), came: done, went: done })
                    });
                    if entry.is_none() {
                        self.changed = None;
                    }
                    frames |= entry.is_some();
                    let shown = self.up.as_ref().map(|(up, came)| {
                        let arrival = crate::design::motion::TRAY_IN;
                        let alpha = if moves { arrival.at((now.saturating_duration_since(*came).as_secs_f32() / arrival.motion.time.as_secs_f32()).min(1.0)).0 } else { 1.0 };
                        // The notice of a quiet agent has the Stop too, for every agent (`fix182`, b721): a person who reads `no word from OpenCode for 1m`
                        // should not have to look for the button that ends it.
                        // The reason that the press is not there has the Stop beside it too, over a tool that is still running as over a turn that changed files: the Stop alone is what the person has.
                        let time = line.time.clone().filter(|_| !says_the_same_time(secs, said_silent));
                        let door = ways.contains(&Way::Stop) || ways.contains(&Way::StopWaiting);
                        let (count, tried, stop) = (line.count.clone(), line.tries.clone(), line.stop || quiet.is_some() || door || why.is_some() || again);
                        Shown {
                            line: LiveLine { verb: up.verb.clone(), rest: up.rest.clone(), time, count, tries: tried, stop, quiet, waits, not_stopped, ways, again, why },
                            alpha,
                            entry,
                        }
                    });
                    self.kept |= shown.is_some();
                    shown
                }
            }
        };
        // The room of a turn at work is there from its first frame and does not come with the line, `COME_AFTER` later: the end of a Thread that fills the pane moves in that frame for the
        // message that was sent, and the room moves with it, so it never rises again when the line first shows. The line of a start keeps its own wait: the room comes with it.
        let at_work = facts.is_some_and(|facts| !facts.start);
        if at_work && !self.worked {
            self.reserve.set(ROOM);
        }
        self.worked = at_work;
        // A room that was up stays while the last words of the answer are let into view: a room that never was is not made for them.
        let held = self.holds && self.reserve.to > 0.0;
        let aim = if at_work || line.is_some() || self.kept || held { ROOM } else { 0.0 };
        // A room that falls in the frame in which a card came falls with the card; one that falls later (the words of the answer were still waiting) falls as the room of a turn that ends does.
        let with_the_card = (aim < self.reserve.to && self.card_came == Some(now)).then_some(widgets::Tempo::LEAVE.curve);
        self.reserve.aim(aim, now, moves, with_the_card);
        frames |= line.as_ref().is_some_and(|shown| shown.alpha < 1.0) || self.reserve.moving(now);
        Laid { room: self.reserve.at(now), line, frames, quiet: by_row }
    }
}

/// The clock of the line: the window's own, which a script steps by hand and a test pins.
pub(super) fn clock() -> Instant {
    widgets::now()
}

/// The words after the verb: a file is cut at its folder where there is no room (its name stays, as in the rows of tools), anything else
/// is one run that is cut at its end. A side's card says the same words with it (`side::live`).
pub(super) fn rest_el(verb: &str, rest: &str) -> Div {
    let is_file = matches!(verb, "Reading" | "Editing") && !rest.contains(char::is_whitespace);
    let (folder, name) = if is_file { crate::chat_tools::split_path(rest) } else { ("", rest) };
    if is_file && !folder.is_empty() {
        div()
            .min_w_0()
            .flex()
            .overflow_hidden()
            .child(div().min_w_0().truncate().child(SharedString::from(folder.to_string())))
            .child(div().flex_none().child(SharedString::from(name.to_string())))
    } else {
        div().min_w_0().truncate().child(SharedString::from(rest.to_string()))
    }
}

/// What the door that ends the line says. Over a start that has gone on long (`Way::StopWaiting`) it gives the start up and says `Stop waiting`, the one word that every door of a start has
/// (`chat_states::words::STOP_WAITING`: the room, the pill and the page of a session that opens say it too). Everywhere else the line's door ends a turn, the one that is at work, the one of a silent
/// agent and the one that is sent again, and says `Stop`.
pub(super) fn stop_word(line: &LiveLine) -> &'static str {
    if line.ways.contains(&Way::StopWaiting) { tr!(chat_states::words::STOP_WAITING) } else { tr!("Stop") }
}

/// The door that ends the line, in the word that `stop_word` says: the Stop of a wait that is for a failed turn to be sent again (it ends the wait, and the turn ends as it would have without it, with
/// its card and `Try again`; it is the button that Stop is, `press_stop`, in the line where the wait is said), and over a start that has gone on long the door that gives the start up (`press_line_stop`).
fn stop_button(word: &'static str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    named(
        super::cards::error_button(Button::new("chat-live-stop").label(word), theme, cx)
            .key_context(crate::controls::stop_context("chat-live-stop"))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.press_line_stop(cx)).ok();
            }),
        || "chat-live-stop".to_string(),
    )
    .into_any_element()
}

/// The Force stop of a Stop that the agent has not heard: the words before it say that the agent has not stopped, and this is what ends it, in words and in the line where they
/// are said (the stop at the field is the same press, `press_stop`, which is the second stop once ten seconds have gone by).
fn force_stop_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    named(
        super::cards::error_button(Button::new("chat-live-force-stop").label(tr!(super::view_draft::FORCE_STOP)), theme, cx)
            .key_context(crate::controls::stop_context("chat-live-force-stop"))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.press_stop(cx)).ok();
            }),
        || "chat-live-force-stop".to_string(),
    )
    .into_any_element()
}

/// `Keep waiting` beside the words of a silent agent: the engine takes the notice back and says it again after twice the time (`ChatView::keep_waiting`). The pill that the card of a failure has.
fn keep_waiting_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    named(
        super::cards::error_button(Button::new("chat-live-keep-waiting").label(tr!("Keep waiting")), theme, cx).on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| this.keep_waiting(cx)).ok();
        }),
        || "chat-live-keep-waiting".to_string(),
    )
    .into_any_element()
}

/// `Stop and send again` beside the Stop of a stalled stream (`stall_for`): ONE press that stops the turn, as the Stop does, and says the same message once more when the stop is over
/// (`ChatView::stop_and_send_again`). Nothing is stopped or sent without it.
fn send_again_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    named(
        super::cards::error_button(Button::new("chat-live-send-again").label(tr!("Stop and send again")), theme, cx).on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| this.stop_and_send_again(cx)).ok();
        }),
        || "chat-live-send-again".to_string(),
    )
    .into_any_element()
}

/// `Open in Terminal` beside the words of a silent agent: the same session in the agent's own screen, where what it is doing can be seen. The pill that the card of a failure has.
fn terminal_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    named(
        super::cards::error_button(Button::new("chat-live-open-terminal").label(tr!("Open in Terminal")), theme, cx).on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |_, cx| cx.emit(ChatEvent::OpenTerminal)).ok();
        }),
        || "chat-live-open-terminal".to_string(),
    )
    .into_any_element()
}

/// The words of the line that went when its verb changed, going up and out over the new ones (`Entry`): a ghost that hangs over the line where the words begin (at the text
/// edge) and takes no room, so nothing beside it moves.
fn ghost(entry: &Entry, details: gpui_kit::Hsla) -> AnyElement {
    let way = widgets::Tempo::ROLL.curve.at(entry.went);
    let old = div()
        .absolute()
        .left(px(super::user_box::TEXT_IN))
        .right_0()
        .top(px(-ENTRY_RISE * way))
        .h_full()
        .flex()
        .items_center()
        .gap(px(S1))
        .overflow_hidden()
        .opacity(1.0 - way)
        .child(div().flex_none().child(SharedString::from(entry.old_verb.clone())))
        .when(!entry.old_rest.is_empty(), |this| this.child(div().min_w_0().truncate().text_color(details).child(SharedString::from(entry.old_rest.clone()))));
    named(old, || "chat-live-ghost".to_string()).into_any_element()
}

/// The ways out that stand at the end of the line, in the order of the table (`Wait::ways`): the Stop (`Stop waiting` over a start, as in every door of a start; the Force stop where a stop was not
/// heard, which is the one Stop of the line in the word that says what it does now), then go on waiting, then the agent's own screen, then `Stop and send again`, the one press that ends a stalled turn and says its message once more. They are one box that the words
/// give way to (`WORDS_GIVE_WAY`) and that wraps once the words are gone: a door that does not fit whole beside the ones before it falls to a second line that the box has no height for, so it is left out
/// and never cut by the pane's edge (`Stop and send again` in Russian was cut at its sixth letter in a Thread of 400 points, and so was the screen's door of a start). A door that is left out is not drawn at
/// all (`Door`): it is not under a click and it takes no key, as it is not seen.
fn ways_out(line: &LiveLine, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let mut doors: Vec<AnyElement> = Vec::new();
    if line.not_stopped.is_some() {
        doors.push(force_stop_button(theme, view, cx));
    } else if line.stop {
        doors.push(stop_button(stop_word(line), theme, view, cx));
    }
    if line.ways.contains(&Way::KeepWaiting) {
        doors.push(keep_waiting_button(theme, view, cx));
    }
    if line.ways.contains(&Way::OpenInTerminal) {
        doors.push(terminal_button(theme, view, cx));
    }
    if line.again {
        doors.push(send_again_button(theme, view, cx));
    }
    if doors.is_empty() {
        return None;
    }
    let first_line = FirstLine::default();
    // The box that is a part of the line may not be narrower than its widest door (its own `min-width` is the widest part that it holds, which an `overflow_hidden` of its own would take away), and the
    // one inside it, one line high, is where a door that does not fit falls out of sight.
    Some(
        div()
            .child(
                div()
                    .h(px(ROOM - AIR))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .overflow_hidden()
                    .children(doors.into_iter().map(|door| div().flex_none().ml(px(S1)).child(Door::new(&first_line, door)))),
            )
            .into_any_element(),
    )
}

/// A part of the line whose words are cut with an ellipsis in a narrow pane: it shrinks before the doors at the end of the line do (`WORDS_GIVE_WAY`).
fn gives_way(mut words: Div) -> Div {
    words.style().flex_shrink = Some(WORDS_GIVE_WAY);
    words
}

fn line_el(shown: &Shown, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let line = &shown.line;
    // The new words of a verb that changed rise into place as they clear (`Entry`); a line at rest is drawn as it always was.
    let entering = shown.entry.is_some();
    let (rise, ink) = shown.entry.as_ref().map_or((0.0, 1.0), |entry| {
        let way = widgets::Tempo::ROLL.curve.at(entry.came);
        (ENTRY_RISE * (1.0 - way), way)
    });
    // The line is the one place in the window that moves for the work of its Thread (`work_motion`, A829): where it is drawn the work is told by it.
    let verb: AnyElement = if widgets::moves() && crate::work_motion::moves_for(crate::work_motion::Place::Line, true) {
        widgets::Shimmer::new(line.verb.clone()).id("chat-live-shimmer").into_any_element()
    } else {
        SharedString::from(line.verb.clone()).into_any_element()
    };
    // What the line says is in the name of a second probe, so that a script reads the words from the boxes (`chat-live-says-reading-src-main-rs`).
    let says = crate::graphemes::head(&crate::probe::slug(&format!("{} {}", crate::i18n::source(&line.verb), line.rest), || "words".to_string()), 64).to_string();
    let verb = named(named(div().flex_none().child(verb), || "chat-live-verb".to_string()), move || format!("chat-live-says-{says}"));
    let verb = if entering {
        crate::probe::with_opacity(ink, (0.0, rise), div().flex_none().relative().top(px(rise)).opacity(ink).child(verb))
    } else {
        verb.into_any_element()
    };
    // The line is quieter than the lines of work above it (`rows::line_inks`): its words are all in the quietest ink, the details', as Cursor's live row is one dim word (the sweep of the
    // verb lights it where it passes), and it has no mark before it.
    let inks = super::rows::line_inks(theme);
    // What counts in the line is set in digits of one width (`motion::tabular`), so that a second that goes by moves nothing beside it.
    let counts = |element: Div| element.font_features(motion::tabular()).text_color(inks.details);
    let inner = div()
        .relative()
        .h(px(ROOM - AIR))
        .flex()
        .items_center()
        .gap(px(S1))
        // At the text edge, where the words of the rows over it begin; in the size of the rows over it (14, Cursor's `lg`) and the quiet inks of a line of work (b2492).
        .pl(px(super::user_box::TEXT_IN))
        .text_size(px(THREAD_ROW))
        .text_color(inks.details)
        .child(verb)
        .when(!line.rest.is_empty(), |this| {
            this.child(gives_way(rest_el(&line.verb, &line.rest)).text_color(inks.details).when(entering, |rest| rest.relative().top(px(rise)).opacity(ink)))
        })
        .when_some(line.count.clone(), |this, count| this.child(named(counts(div().flex_none()).child(SharedString::from(count)), || "chat-live-count".to_string())))
        .when_some(line.tries.clone(), |this, tries| {
            this.child(named(counts(div().flex_none()).child(SharedString::from(format!("\u{b7} {tries}"))), || "chat-live-tries".to_string()))
        })
        // How long the turn has gone on is plain words in digits of one width, which change where they stand once a second and roll no more: a time that rolled each second asked
        // for a look at the line all the time (`motion::Rolling` stays for the counts of rows). Its box is also named by its words, so that a script reads how long a stop has been
        // counted (`chat-live-time-4s`).
        .when_some(line.time.clone(), |this, time| {
            let says = crate::probe::slug(&time, || "time".to_string());
            let words = counts(div().flex_none()).child(SharedString::from(format!("\u{b7} {time}")));
            this.child(named(named(words, || "chat-live-time".to_string()), move || format!("chat-live-time-{says}")))
        })
        // A narrow pane cuts these words with an ellipsis and never wraps them: the line is one line.
        .when_some(line.quiet.clone(), |this, quiet| {
            let says = crate::graphemes::head(&crate::probe::slug(&quiet, || "quiet".to_string()), 64).to_string();
            let words = counts(gives_way(div().min_w_0().truncate())).child(SharedString::from(format!("\u{b7} {quiet}")));
            this.child(named(named(words, || "chat-live-quiet".to_string()), move || format!("chat-live-quiet-says-{says}")))
        })
        // Why the press that stops the turn and says its message again is not offered: after today's words, in the same ink, with the Stop alone beside them.
        .when_some(line.why.clone(), |this, why| {
            let says = crate::graphemes::head(&crate::probe::slug(&why, || "why".to_string()), 64).to_string();
            let words = counts(gives_way(div().min_w_0().truncate())).child(SharedString::from(format!("\u{b7} {why}")));
            this.child(named(named(words, || "chat-live-why".to_string()), move || format!("chat-live-why-says-{says}")))
        })
        .when_some(line.waits.clone(), |this, waits| {
            let says = crate::graphemes::head(&crate::probe::slug(&waits, || "waits".to_string()), 64).to_string();
            let words = counts(gives_way(div().min_w_0().truncate())).child(SharedString::from(format!("\u{b7} {waits}")));
            this.child(named(named(words, || "chat-live-waits".to_string()), move || format!("chat-live-waits-says-{says}")))
        })
        // A Stop that the agent has not heard: in the warning ink, which reads as text (`legible`), cut by an ellipsis in a narrow pane as the others are.
        .when_some(line.not_stopped.clone(), |this, not_stopped| {
            let says = crate::graphemes::head(&crate::probe::slug(&not_stopped, || "not-stopped".to_string()), 64).to_string();
            let words = counts(gives_way(div().min_w_0().truncate())).text_color(legible(theme.warn, theme)).child(SharedString::from(format!("\u{b7} {not_stopped}")));
            this.child(named(named(words, || "chat-live-not-stopped".to_string()), move || format!("chat-live-not-stopped-says-{says}")))
        })
        .when_some(ways_out(line, theme, view, cx), |this, doors| this.child(doors))
        .when_some(shown.entry.as_ref().filter(|entry| entry.went < 1.0), |this, entry| this.child(ghost(entry, inks.details)));
    let below = crate::design::motion::TRAY_IN.rise * (1.0 - shown.alpha);
    let line = named(in_column(inner), || "chat-live-line".to_string()).when(shown.alpha < 1.0, |this| this.opacity(shown.alpha).relative().top(px(below)));
    // To a screen reader the line is the status of the Thread: it is announced when it comes and when what it says changes in kind, never for a second of the clock.
    let line = super::screen_reader::status(line, &shown.line);
    // The opacity and the rise are also told to the probe, as the other arrivals of the Thread tell theirs, so that a script's `track` reads them from the boxes.
    crate::probe::with_opacity(shown.alpha, (0.0, below), line)
}

/// The row with the line hung under its own bottom edge, in the room that the list keeps there, when it is the last row that is drawn
/// (`last`: a message that waits at the end of the items has no row, `list_slots::last_drawn`) and there is a line. The caller puts this whole in the box that the end of the list glides in (`glide::tail`), and not the row
/// alone: that box is as tall as the row only when the glide is over, and while a row comes or grows the row inside it is laid out whole and
/// drawn at once, below the bottom of the box. A line hung under the BOX stood still while the row's text was drawn over it, about 20 points
/// for four frames, when a row came (`fix83_live_line_overlap`), and while an answer grew its last words came within 3 points of the line
/// (`ROOM` at rest) and went back; hung under the row's own bottom the line goes with the row, a whole line, at the same distance all the way. Its paint also tells where the line stands
/// (`FootHold::line_at`), so that a tray over the pills stands over the line where the two would meet and keeps its own air where they do not (`foot_chips::clear_over`).
pub(super) fn hang(row: AnyElement, last: bool, shown: Option<&Shown>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let Some(shown) = shown.filter(|_| last) else { return row };
    let at = view.read_with(cx, |this, _| this.pills.foot.line_at.clone()).ok();
    let line = div()
        .relative()
        .child(line_el(shown, theme, view, cx))
        .children(at.map(|at| gpui_kit::canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()));
    div().relative().w_full().child(row).child(div().absolute().top(relative(1.0)).left_0().right_0().pt(px(AIR)).child(line)).into_any_element()
}
