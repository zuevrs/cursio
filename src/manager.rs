//! What a manager sees of the agents it started.
//!
//! An agent that the person marks as a manager is an ordinary agent pane: what it started are its panes (`parent_pane`, see
//! `wire::subtree_panes`), and this module is how a window and the server say what they did:
//! - The feed: `Ring` is what the server keeps in memory of the last `FEED_KEPT` things that happened to the panes of one pane,
//!   `Told`, `take_told`, `Count`, `lines` and `Feed` are what a window makes of it for the row of the manager in the Sessions panel and the
//!   strip over its chat, with what a pane did again and again folded into one line that counts it (`fold`).
//! - What "Brief This Manager" says to a manager (`brief_words`) points at `cursio --skill`.

use crate::wire::{AgentState, FeedEvent, FeedKind};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

// ---- The feed -----------------------------------------------------------------------------------

/// How many lines the server keeps of what the panes that a pane started did, for each pane that started any. They are kept in
/// memory only: nothing of them is written down here, and a server that is started again has none (what the helpers of a Manager did is also
/// written to the notes of its Project, `manager_notes`, which a Manager that comes back reads). More are kept than are shown
/// (`FEED_SHOWN`): a pane that goes round asking and finishing is two lines of the feed however many times it did, so the lines that
/// are shown are made of more things that happened than there are lines.
pub const FEED_KEPT: usize = 200;

/// How many lines of a feed a person is shown, once the runs of one thing that a pane did again and again are folded (`fold`).
pub const FEED_SHOWN: usize = 50;

/// How many characters of what a pane asked, or why it failed, go into a line.
const FEED_SAID: usize = 160;

/// One line of a ring, as the server keeps it.
#[derive(Clone, Debug)]
struct Entry {
    n: u64,
    at: Instant,
    pane: u32,
    name: String,
    kind: FeedKind,
    took: Option<Duration>,
    said: Option<String>,
}

impl Entry {
    /// The line as it is told: how long ago it was by the clock the caller has now.
    fn event(&self, now: Instant) -> FeedEvent {
        FeedEvent {
            n: self.n,
            pane: self.pane,
            name: self.name.clone(),
            kind: self.kind,
            ago: now.saturating_duration_since(self.at).as_secs(),
            took: self.took.map(|took| took.as_secs()),
            said: self.said.clone(),
        }
    }
}

/// What the server remembers of the panes that one pane started: the last `FEED_KEPT` things that happened to them, and what each of
/// them did last, so that the same thing twice is told once. It does not read a clock: the moments are the caller's (`at`, `now`).
#[derive(Debug, Default)]
pub struct Ring {
    /// Oldest first.
    kept: VecDeque<Entry>,
    /// What each pane did last, as far as it was told. A pane that is at work has nothing standing.
    standing: HashMap<u32, FeedKind>,
    /// How many lines were ever kept: the number of the newest.
    count: u64,
}

impl Ring {
    /// A pane is at work. There is nothing to tell of that, but it is no longer what it last was, so that its next question, failure or
    /// finish is news again.
    pub fn working(&mut self, pane: u32) {
        self.standing.remove(&pane);
    }

    /// Keeps what happened to a pane, and says it as a line; none when the pane was in that state already (it asked twice in a row, or
    /// the same end was told twice: a failure that comes AFTER a finish is not the same end, b919). What it asked or why it failed is
    /// redacted and cut to one line.
    pub fn note(&mut self, at: Instant, pane: u32, name: &str, kind: FeedKind, took: Option<Duration>, said: Option<&str>) -> Option<FeedEvent> {
        let one_line = said.map(one_line_of).filter(|said| !said.is_empty());
        // The rail's one-end rule (`Server::apply_said`, b919): the same end told twice is one end, and a milder word never covers a worse one (a finish
        // after a failure). A failure told AFTER a finish with no work between is not one end: a program says `done` and then reports what failed, and the
        // rail shows the failure, so the feed says it too and does not stand at "Done" over it.
        let same_end = matches!(
            (self.standing.get(&pane), kind),
            (Some(FeedKind::Finished), FeedKind::Finished) | (Some(FeedKind::Failed), FeedKind::Finished | FeedKind::Failed)
        );
        if self.standing.get(&pane) == Some(&kind) || same_end {
            if same_end
                && let Some(entry) = self.kept.iter_mut().rev().find(|e| e.pane == pane)
                && crate::server::better_end_message(entry.said.as_deref(), one_line.as_deref())
            {
                entry.said = one_line;
            }
            return None;
        }
        self.count += 1;
        let entry = Entry {
            n: self.count,
            at,
            pane,
            name: name.trim().to_string(),
            kind,
            took,
            said: one_line,
        };
        let told = entry.event(at);
        self.kept.push_back(entry);
        while self.kept.len() > FEED_KEPT {
            self.kept.pop_front();
        }
        self.standing.insert(pane, kind);
        // The ring forgets panes as it forgets their lines: what stands for a pane that has none left is of no use.
        if self.standing.len() > 2 * FEED_KEPT {
            let kept = &self.kept;
            self.standing.retain(|pane, _| kept.iter().any(|entry| entry.pane == *pane));
        }
        Some(told)
    }

    /// A pane that is not one of the panes this ring is about any more (the person put it under another manager): its lines go, and what
    /// stood for it, so that what it says if it ever comes back is news. What the feed said of it was true then, but it would stand here
    /// as the last word on a pane that is somebody else's now (a "Needs you" that nobody in this feed can answer).
    pub fn forget(&mut self, pane: u32) {
        self.kept.retain(|entry| entry.pane != pane);
        self.standing.remove(&pane);
    }

    /// What is kept, newest first, with how long ago each line was at `now`.
    pub fn events(&self, now: Instant) -> Vec<FeedEvent> {
        self.kept.iter().rev().map(|entry| entry.event(now)).collect()
    }
}

/// What a pane said, in one line: the first with something in it, with the secrets taken out, cut to `FEED_SAID` characters.
fn one_line_of(said: &str) -> String {
    let redacted = crate::report::redact(said.trim());
    let line = redacted.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if line.chars().count() <= FEED_SAID {
        return line.to_string();
    }
    let mut cut = crate::graphemes::head(line, FEED_SAID - 1).to_string();
    cut.push('\u{2026}');
    cut
}

/// What a line says happened, in the words every list of agents says how one stands (`activity::state_word`: `Needs you`, `Failed`,
/// `Done`): `Started`, `Done in 4m`, `Needs you`, `Failed`, `Ended`. A person reads the same word in the feed, in the rows under it, in the
/// bar over the Thread's field and on the Board, and the model's own report of the same events is elsewhere (`server::format_child_clause`).
pub fn line_words(kind: FeedKind, took: Option<u64>) -> String {
    let state = |state: AgentState| crate::activity::state_word(Some(state));
    match (kind, took) {
        (FeedKind::Started, _) => tr!("Started").to_string(),
        (FeedKind::Finished, Some(secs)) if secs > 0 => tr_f!("{state} in {span}", state = state(AgentState::Done), span = crate::elapsed::span(secs)),
        (FeedKind::Finished, _) => state(AgentState::Done).to_string(),
        (FeedKind::Waiting, _) => state(AgentState::Waiting).to_string(),
        (FeedKind::Failed, _) => state(AgentState::Error).to_string(),
        (FeedKind::Ended, _) => tr!("Ended").to_string(),
    }
}

/// A line of a feed as a window keeps it: what the server told, and the moment it happened by this computer's clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub event: FeedEvent,
    pub at: Instant,
}

/// Takes lines that the server told into what a window keeps of one feed: a line that is there already (told as news, and again in the
/// ring that was asked for) stays as it was, the newest is first, and no more than `FEED_KEPT` are kept.
pub fn take_told(kept: &mut Vec<Told>, arrived: Vec<FeedEvent>, now: Instant) {
    for event in arrived {
        if kept.iter().any(|told| told.event.n == event.n) {
            continue;
        }
        let at = now.checked_sub(Duration::from_secs(event.ago)).unwrap_or(now);
        kept.push(Told { event, at });
    }
    kept.sort_by_key(|told| std::cmp::Reverse(told.event.n));
    kept.truncate(FEED_KEPT);
}

/// How the panes that a manager started stand now (from the family, not from the ring): the numbers that the line over the feed says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub working: usize,
    /// Waiting for the person.
    pub asking: usize,
    pub failed: usize,
    pub done: usize,
}

/// How many panes want the person, in the one way every count says it (`Count::words`, `family::with_standing`): `1 needs you`, `2 need you`.
pub fn needs_you_words(count: usize) -> String {
    tr_n!(count, "{n} needs you", "{n} need you")
}

impl Count {
    /// How many panes are counted.
    pub fn panes(self) -> usize {
        self.working + self.asking + self.failed + self.done
    }

    /// `2 working, 1 needs you`: what works first, then what wants the person, what failed, and what is done.
    pub fn words(self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.working > 0 {
            parts.push(tr_f!("{count} working", count = self.working));
        }
        if self.asking > 0 {
            parts.push(needs_you_words(self.asking));
        }
        if self.failed > 0 {
            parts.push(tr_f!("{count} failed", count = self.failed));
        }
        if self.done > 0 {
            parts.push(tr_f!("{count} done", count = self.done));
        }
        if parts.is_empty() { tr!("nothing running").to_string() } else { parts.join(", ") }
    }
}

/// A line of the feed as it is shown: who, what happened, how many times, how long ago.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub n: u64,
    pub pane: u32,
    /// What the pane is called now when the window has it, else what it was called then, else its number.
    pub name: String,
    pub kind: FeedKind,
    /// What happened: `Done in 4m`.
    pub words: String,
    /// How long ago: `just now`, `4m ago`.
    pub ago: String,
    /// What the pane asked or why it failed, for the line's tooltip.
    pub said: Option<String>,
    /// Whether the window has the pane, so that the line can open it.
    pub there: bool,
    /// How many times the pane did it, in a run that was folded into this line (`fold`): one for a line that stands alone. What the line
    /// says (`n`, `words`, `ago`, `said`) is what the newest of them said.
    pub times: usize,
}

impl Line {
    /// The line as one row of words for a script (`describe`): the name, what happened, how many times when it was more than once, how
    /// long ago, `gone` when the window has not the pane any more, and what the pane said when there is something.
    pub fn describe(&self) -> String {
        let said = self.said.as_ref().map(|said| format!(" | said: {said}")).unwrap_or_default();
        let times = times_words(self.times).map(|times| format!(" | {times}")).unwrap_or_default();
        format!("{} | {}{times} | {}{}{said}", self.name, self.words, self.ago, if self.there { "" } else { " | gone" })
    }

    /// How many times the pane did it, in words (`3 times`): what a sentence of the line says where the sign of `times_words` is not wanted.
    fn times_said(&self) -> String {
        tr_n!(self.times, "{n} time", "{n} times")
    }

    /// The whole of the line in one sentence, for a line that has to leave a part of itself out: `reviewer: Needs you, 3 times, 4m ago`.
    pub fn whole(&self) -> String {
        let times = if self.times > 1 { format!(", {}", self.times_said()) } else { String::new() };
        format!("{}: {}{times}, {}", self.name, self.words, self.ago)
    }

    /// What the tooltip of the line says, as a title and what the pane said under it, when there is more to say than the line shows: its
    /// name was cut (`name_cut`), its age did not fit (`age_left_out`), it counts a run with a sign (`×30` is `30 times` here), or the
    /// pane said what it asked or why it failed. A line that is all there says nothing more. The title is the whole line when a part of
    /// it is left out, and what happened (`Needs you, 30 times`) otherwise.
    pub fn hover(&self, name_cut: bool, age_left_out: bool) -> Option<(String, Option<String>)> {
        let title = if name_cut || age_left_out {
            self.whole()
        } else if self.times > 1 {
            format!("{}, {}", self.words, self.times_said())
        } else if self.said.is_some() {
            self.words.clone()
        } else {
            return None;
        };
        Some((title, self.said.clone()))
    }
}

/// How a line says that the pane did it more than once: the multiplication sign (U+00D7) and the count; nothing for a line of one.
pub fn times_words(times: usize) -> Option<String> {
    (times > 1).then(|| format!("\u{d7}{times}"))
}

/// The lines of a feed, newest first, as they are shown at `now`: what a pane did again and again is one line (`fold`), and no more than
/// `FEED_SHOWN` lines. `name_of` is what the window calls a pane that it has; `is_there` says whether it has it.
pub fn lines(told: &[Told], now: Instant, name_of: impl Fn(u32) -> Option<String>, is_there: impl Fn(u32) -> bool) -> Vec<Line> {
    let each = told
        .iter()
        .map(|told| {
            let event = &told.event;
            let name = name_of(event.pane)
                .filter(|name| !name.trim().is_empty())
                .or_else(|| Some(event.name.clone()).filter(|name| !name.is_empty()))
                .unwrap_or_else(|| tr_f!("pane {pane}", pane = event.pane));
            Line {
                n: event.n,
                pane: event.pane,
                name,
                kind: event.kind,
                words: line_words(event.kind, event.took),
                ago: crate::elapsed::ago(now.saturating_duration_since(told.at).as_secs()),
                said: event.said.clone(),
                there: is_there(event.pane),
                times: 1,
            }
        })
        .collect();
    let mut shown = fold(each);
    shown.truncate(FEED_SHOWN);
    shown
}

/// Folds the lines of a feed, newest first, so that what a pane did again and again is one line that counts it. Of the lines of one pane
/// that follow each other, those that say the same kind of thing are one: it stands where the newest of them stood, says what that one
/// said and how long ago, and counts them all. A pane that goes round (asks, finishes, asks, finishes) is two lines however many rounds
/// it went; a line of another pane between two lines of one keeps them apart, so that the feed is still what happened in the order it did.
pub fn fold(lines: Vec<Line>) -> Vec<Line> {
    let mut folded: Vec<Line> = Vec::new();
    // Where in `folded` the lines of the run of the pane that is being read stand.
    let mut run: Vec<usize> = Vec::new();
    for line in lines {
        if folded.last().is_none_or(|last| last.pane != line.pane) {
            run.clear();
        }
        match run.iter().copied().find(|&at| folded[at].kind == line.kind) {
            Some(at) => folded[at].times += line.times,
            None => {
                run.push(folded.len());
                folded.push(line);
            }
        }
    }
    folded
}

/// What the lines of a feed say in a run that takes pictures to keep (`widgets::deterministic_clock`): each is `just now`, the word of the
/// newest bucket, and a pane that finished took no time, so that two pictures of one scene read the same. What the clock of the
/// machine would change from one picture to the next is how long ago each line was and how long a quick pane took (`Done in 1s`).
pub fn steady(lines: Vec<Line>) -> Vec<Line> {
    lines.into_iter().map(|line| Line { ago: crate::elapsed::ago(0), words: line_words(line.kind, None), ..line }).collect()
}

/// The one plain line the Thread of a pane keeps when an agent that the pane started stops for the person, is done or fails: `reviewer
/// needs you: Run the tests?`, `builder is done: “Wrote the schema”`, `fixer failed: exit 1`. A state is said in the word every list of
/// agents has for it (`Needs you`, `Done`, `Failed`), in a sentence; what the agent said follows after a colon, and nothing follows when it
/// said nothing, so that a pane that only stopped is `reviewer needs you` and not `reviewer needs you: Needs you`. A helper that the person
/// stopped is `builder was stopped` (`activity::is_stop_words`), whatever words it ended with: it did not finish, and nothing it said is quoted
/// as its answer. None for an agent at work: there is nothing to tell. The report that the pane's own model reads of the same event is another line (`server::format_child_clause`).
/// It is one line, whatever the agent said: the lines of its words run together (`in_one_line`), and a cut ends inside the quotation, as
/// `“Wrote the schema…”`. Left in lines, the row of the Thread showed the first of them and the mark that closes the quotation stood at the end
/// of the last, behind `Details`.
pub fn wake_note(who: &str, state: AgentState, said: Option<&str>) -> Option<String> {
    let who = crate::graphemes::head(who, WAKE_WHO_MOST);
    Some(format!("{who}{}", wake_after_name(state, said)?))
}

/// What a report of a helper says after the helper's name, with the space that follows the name: ` needs you: Run the tests?`, ` is done: “Wrote the
/// schema”`, ` failed: exit 1`. It is what `wake_note` puts after the name: one line, cut at a word (`in_one_line`). None for an agent at work.
pub fn wake_after_name(state: AgentState, said: Option<&str>) -> Option<String> {
    sentence_after_name(state, said.map(|said| in_one_line(said, WAKE_SAID_MOST)))
}

/// The same sentence for the row of a report (`chat::Item::Report`), which draws it after the name that is a button of its own, with what the helper
/// said as it said it: whole, and in its own lines. The row cuts the first line of it by the room it has and a chevron unfolds all of it, so the
/// one line of a note, cut at `WAKE_SAID_MOST` letters, would lose there what the chevron is for. A message of one short line is the note's words,
/// letter for letter. None for an agent at work.
pub fn report_after_name(state: AgentState, said: Option<&str>) -> Option<String> {
    // The row is the window's: it says the sentence in the window's language. The note (`wake_note`) is kept, dumped and told to the engine in English, so that what waits for its words finds
    // them in every language; the keys here are the English with the space that stands before it, so that the bare `failed` (the state of a call, said in another way) is not the one of this row.
    let said = said.map(str::trim).filter(|said| !said.is_empty());
    Some(match (state, said) {
        (AgentState::Waiting, Some(ask)) => tr_f!(" needs you: {ask}", ask = ask),
        (AgentState::Waiting, None) => tr!(" needs you").to_string(),
        // A helper that was stopped did not finish: what it ended with is no answer to quote.
        (AgentState::Done, Some(msg)) if crate::activity::is_stop_words(msg) => match crate::activity::stop_reason(msg) {
            Some(why) => tr_f!(" was stopped: {why}", why = why),
            None => tr!(" was stopped").to_string(),
        },
        (AgentState::Done, Some(msg)) => tr_f!(" is done: \u{201c}{msg}\u{201d}", msg = msg),
        (AgentState::Done, None) => tr!(" is done").to_string(),
        (AgentState::Error, Some(msg)) => tr_f!(" failed: {msg}", msg = msg),
        (AgentState::Error, None) => tr!(" failed").to_string(),
        (AgentState::Working, _) => return None,
    })
}

/// The sentence that a state makes with the words that were said, after the name: what `wake_after_name` and `report_after_name` share.
fn sentence_after_name(state: AgentState, said: Option<String>) -> Option<String> {
    let said = said.filter(|said| !said.is_empty());
    Some(match (state, said) {
        (AgentState::Waiting, Some(ask)) => format!(" needs you: {ask}"),
        (AgentState::Waiting, None) => " needs you".to_string(),
        (AgentState::Done, Some(msg)) if crate::activity::is_stop_words(&msg) => match crate::activity::stop_reason(&msg) {
            Some(why) => format!(" was stopped: {why}"),
            None => " was stopped".to_string(),
        },
        (AgentState::Done, Some(msg)) => format!(" is done: \u{201c}{msg}\u{201d}"),
        (AgentState::Done, None) => " is done".to_string(),
        (AgentState::Error, Some(msg)) => format!(" failed: {msg}"),
        (AgentState::Error, None) => " failed".to_string(),
        (AgentState::Working, _) => return None,
    })
}

/// The most letters of what an agent said that a wake note carries. The note is one line in the Thread: a pane that is narrower than this shows
/// the first words of it and keeps the rest behind `Details`, and a message that is longer than this is cut here, at a word, inside its quotation.
const WAKE_SAID_MOST: usize = 240;
/// The most letters of a helper's name in a wake note, so that the note as a whole stays under what the Thread keeps of a note (300).
const WAKE_WHO_MOST: usize = 40;

/// What an agent said, as the words of one line: every run of white space in it (a line break, a blank line, the room of an indent) is one
/// space, and what is longer than `most` letters is cut at the last whole word that fits and ends in `…`, so that the mark that closes a
/// quotation round it comes after the cut and not after the whole message. A word that is longer than the room is cut where the room ends.
fn in_one_line(said: &str, most: usize) -> String {
    let words = said.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= most {
        return words;
    }
    let head = crate::graphemes::head(&words, most.saturating_sub(1));
    // A cut that falls on the space after a word keeps that word; one that falls inside a word drops the half.
    let ends_a_word = words[head.len()..].starts_with(' ');
    let kept = match head.rfind(' ') {
        Some(at) if at > 0 && !ends_a_word => &head[..at],
        _ => head,
    };
    format!("{}\u{2026}", kept.trim_end_matches([',', ';', ':', '-']))
}

/// What a wake of a child says in the child's own words, when it said any: the server puts `Needs input`, `Done` and `Failed` where
/// nothing was said, and those are no words to repeat after what the sentence already says (`reviewer needs you`, `builder is done`).
pub fn wake_said(wake: &crate::wire::SubagentWake) -> Option<&str> {
    match wake.state {
        AgentState::Waiting => wake.ask.as_deref().or(wake.message.as_deref()).filter(|ask| *ask != "Needs input"),
        AgentState::Done | AgentState::Error => wake.message.as_deref().filter(|msg| !crate::server::is_generic_end_message(msg)),
        AgentState::Working => None,
    }
}

/// The sentence a person reads of a wake wherever the Thread's own note is not the place: the system's notification and the message of the
/// Manager's row while a helper asks. It is `wake_note`, and `builder is working` for a helper at work.
pub fn wake_text(wake: &crate::wire::SubagentWake) -> String {
    let who = wake.child_name.as_deref().unwrap_or("subagent");
    if wake.state == AgentState::Done && wake.background > 0 {
        return background_note(who, wake.background);
    }
    wake_note(who, wake.state, wake_said(wake)).unwrap_or_else(|| format!("{who} is working"))
}

/// What the Thread says of a helper that is done for now (`SubagentWake::background`): its turn ended, and background tasks of its own still run and
/// will wake it, so it has not finished. The Manager's model is told the same in English (`server::background_clause`). The name is inside the
/// sentence and the sentence is one text, so that a language can put the words in the order it likes.
pub fn background_note(who: &str, tasks: u32) -> String {
    let who = crate::graphemes::head(who, WAKE_WHO_MOST);
    tr_n!(
        tasks,
        "{who} is done for now, {n} background task still runs and will wake it",
        "{who} is done for now, {n} background tasks still run and will wake it",
        who = who
    )
}

/// What the window tells a manager's two views of its feed (the Sessions row, the strip over its chat): how its panes stand, and what
/// they did lately.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    pub count: Count,
    pub lines: Vec<Line>,
}

impl Feed {
    /// Whether there is nothing to show: no pane under the manager, and nothing that any did.
    pub fn is_empty(&self) -> bool {
        self.count.panes() == 0 && self.lines.is_empty()
    }

    /// How a view of the feed says itself to a script (`describe`): the words over it, a row for each of the first `shown` lines, and how
    /// many more there are. `label` is the view's own (`sessions feed pane 1`, `chat feed`). Nothing when there is nothing to show.
    pub fn describe(&self, label: &str, shown: usize) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut out = vec![format!("{label}: {}", self.count.words())];
        out.extend(self.lines.iter().take(shown).map(|line| format!("{label} line: {}", line.describe())));
        let more = self.lines.len().saturating_sub(shown);
        if more > 0 {
            out.push(format!("{label} more: {more}"));
        }
        out
    }
}

/// What a manager is told when the person asks for it ("Brief This Manager"): where to read how an agent starts, waits for and hears from
/// other agents, where the notes of its Project are (`manager_notes`: what was done here before, which a Manager that comes back reads first),
/// and that it starts an agent only when it is asked to. One line, so that any program takes it as one piece, and it does not end with
/// Enter: the person reads it first.
pub fn brief_words() -> String {
    "You lead the agents you start from this pane. Read how with `cursio --skill` and your notes with `cursio project notes`. A worker you start that may write files gets a Worktree of its own (a Task on the Board; `--same-folder` keeps it in this Folder); one that only reads shares it. To wait for a pull request's checks, call `checks` with `wait`. Start an agent only when I ask you to.".to_string()
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brief_points_at_the_skill_says_nothing_of_teams_and_is_one_line_that_is_not_sent() {
        let words = brief_words();
        // The words themselves are no longer pinned letter for letter (a word of the window: the notes sentence is new, and the Task's `with its own
        // diff` went to make room for it under the 400 characters below); what the brief must still do is asserted by its parts.
        // One piece for any program, which asks for the person's Enter, and says that nothing starts by itself.
        assert!(!words.contains('\n') && !words.ends_with('\n'), "{words}");
        assert!(words.contains("only when I ask you to"), "{words}");
        // build44_helpers_apart mended this pin to the NEW fact: Cursio gives a helper that may write a Worktree of its own, so the brief says
        // that and no longer tells the Manager to make one.
        assert!(words.contains("gets a Worktree of its own") && words.contains("one that only reads shares it"), "{words}");
        // Where a Manager that comes back finds what was done before, and the line that waits for a pull request's checks (build63 p2).
        assert!(words.contains("`cursio --skill`") && words.contains("`cursio project notes`"), "{words}");
        assert!(words.contains("call `checks` with `wait`"), "{words}");
        assert!(words.chars().count() < 400, "short enough to read before sending: {}", words.chars().count());
    }

    /// The clock of a test: `secs` after the moment the test began.
    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    #[test]
    fn a_ring_keeps_the_last_two_hundred_lines_newest_first_and_counts_how_long_ago_by_the_clock_it_is_given() {
        let base = Instant::now();
        let mut ring = Ring::default();
        // Each line is of a pane of its own, so that none is the same word twice.
        for step in 0..260u64 {
            ring.note(at(base, step), step as u32, "", FeedKind::Started, None, None).expect("news");
        }
        let events = ring.events(at(base, 300));
        assert_eq!(events.len(), FEED_KEPT);
        assert_eq!(events[0].pane, 259, "newest first");
        assert_eq!(events[0].ago, 41);
        assert_eq!(events.last().map(|event| (event.pane, event.ago)), Some((60, 240)), "the sixty oldest are gone");
        assert!(events.windows(2).all(|pair| pair[0].n > pair[1].n));
        // The ring reads no clock: the age moves when the caller says so, and a clock that is behind says none.
        assert_eq!(ring.events(at(base, 259))[0].ago, 0);
        assert_eq!(ring.events(base)[0].ago, 0);
    }

    #[test]
    fn the_same_word_twice_is_told_once_and_a_pane_that_worked_in_between_is_news_again() {
        let base = Instant::now();
        let mut ring = Ring::default();
        let note = |ring: &mut Ring, secs: u64, kind: FeedKind, took: Option<u64>| {
            ring.note(at(base, secs), 7, "builder", kind, took.map(Duration::from_secs), None)
        };
        assert!(note(&mut ring, 0, FeedKind::Started, None).is_some());
        ring.working(7);
        assert!(note(&mut ring, 10, FeedKind::Waiting, None).is_some());
        assert!(note(&mut ring, 11, FeedKind::Waiting, None).is_none(), "asked twice in a row");
        ring.working(7);
        let finished = note(&mut ring, 250, FeedKind::Finished, Some(252)).expect("finished");
        assert_eq!((finished.kind, finished.took), (FeedKind::Finished, Some(252)));
        assert!(note(&mut ring, 251, FeedKind::Finished, None).is_none());
        ring.working(7);
        assert!(note(&mut ring, 400, FeedKind::Finished, Some(20)).is_some(), "a second turn that ends is a second line");
        // Two ways of ending, the program and then the pane, are one line.
        assert!(note(&mut ring, 500, FeedKind::Ended, None).is_some());
        assert!(note(&mut ring, 501, FeedKind::Ended, None).is_none());
        let kinds: Vec<FeedKind> = ring.events(at(base, 501)).iter().map(|event| event.kind).collect();
        assert_eq!(kinds, [FeedKind::Ended, FeedKind::Finished, FeedKind::Finished, FeedKind::Waiting, FeedKind::Started]);
        assert_eq!(ring.events(at(base, 501))[0].name, "builder");
    }

    /// b919: a failure that a program reports after its `done` (no work between) is a line of its own, as it is a new fact on the rail
    /// (`server_late_error_tests`); it used to be folded into the finish, and the feed stood at "Done" over a rail that said it failed.
    #[test]
    fn a_failure_told_after_a_finish_is_a_line_of_its_own_and_a_finish_after_a_failure_is_not() {
        let base = Instant::now();
        let mut ring = Ring::default();
        let note = |ring: &mut Ring, secs: u64, pane: u32, kind: FeedKind, said: Option<&str>| ring.note(at(base, secs), pane, "builder", kind, None, said);
        assert!(note(&mut ring, 0, 7, FeedKind::Finished, None).is_some());
        let failed = note(&mut ring, 1, 7, FeedKind::Failed, Some("API Error: 529 overloaded")).expect("a failure that came after the finish is news");
        assert_eq!((failed.kind, failed.said.as_deref()), (FeedKind::Failed, Some("API Error: 529 overloaded")));
        // Told again it is the same word twice, and a finish after it never covers it: a milder word does not take the place of a worse one.
        assert!(note(&mut ring, 2, 7, FeedKind::Failed, None).is_none());
        assert!(note(&mut ring, 3, 7, FeedKind::Finished, None).is_none());
        assert_eq!(ring.events(at(base, 4)).iter().map(|event| event.kind).collect::<Vec<_>>(), [FeedKind::Failed, FeedKind::Finished]);
        // The same end told twice is still one line.
        assert!(note(&mut ring, 10, 8, FeedKind::Finished, None).is_some());
        assert!(note(&mut ring, 11, 8, FeedKind::Finished, None).is_none());
    }

    #[test]
    fn a_pane_that_goes_to_another_manager_leaves_no_word_in_the_ring_and_is_news_if_it_comes_back() {
        let base = Instant::now();
        let mut ring = Ring::default();
        ring.note(at(base, 0), 7, "builder", FeedKind::Started, None, None).expect("started");
        ring.note(at(base, 1), 8, "reviewer", FeedKind::Started, None, None).expect("started");
        ring.note(at(base, 10), 7, "builder", FeedKind::Waiting, None, Some("Run the tests?")).expect("asked");
        ring.forget(7);
        // Nothing of the pane stays, and what is of the others does, in its order.
        let left = ring.events(at(base, 20));
        assert_eq!(left.iter().map(|event| (event.pane, event.kind)).collect::<Vec<_>>(), [(8, FeedKind::Started)]);
        // It went on waiting over there; when it is back it asks the same thing, and that is a line, not "the same word twice".
        assert!(ring.note(at(base, 30), 7, "builder", FeedKind::Waiting, None, Some("Run the tests?")).is_some());
        // A pane that was never in it is no matter, and the numbers go on.
        ring.forget(99);
        assert_eq!(ring.events(at(base, 31)).iter().map(|event| event.n).collect::<Vec<_>>(), [4, 2]);
    }

    #[test]
    fn a_ring_does_not_remember_every_pane_there_ever_was() {
        let base = Instant::now();
        let mut ring = Ring::default();
        for pane in 0..500u32 {
            ring.note(at(base, u64::from(pane)), pane, "", FeedKind::Ended, None, None);
            assert!(ring.standing.len() <= 2 * FEED_KEPT, "{} panes stand after {pane}", ring.standing.len());
        }
        // A pane that is long forgotten is news when it speaks again, which is what a number that a window gave once more is.
        assert!(ring.note(at(base, 1000), 0, "", FeedKind::Ended, None, None).is_some());
        // One that is still in the ring is not.
        assert!(ring.note(at(base, 1001), 499, "", FeedKind::Ended, None, None).is_none());
    }

    #[test]
    fn what_a_pane_asked_is_one_line_with_the_secrets_taken_out_and_cut_short() {
        let base = Instant::now();
        let mut ring = Ring::default();
        let asked = "\n  Fetch https://me:hunter2@example.test/x now?\nsecond line";
        let said = ring.note(at(base, 0), 3, "", FeedKind::Waiting, None, Some(asked)).and_then(|event| event.said).expect("it said something");
        assert!(!said.contains("hunter2") && said.contains("Fetch https://me:"), "{said}");
        assert!(!said.contains('\n') && !said.contains("second line"), "{said}");
        let long = ring.note(at(base, 1), 4, "", FeedKind::Failed, None, Some(&"x".repeat(500))).and_then(|event| event.said).expect("long");
        assert_eq!(long.chars().count(), FEED_SAID);
        assert!(long.ends_with('\u{2026}'));
        // Nothing but white space is nothing said.
        assert_eq!(ring.note(at(base, 2), 5, "", FeedKind::Failed, None, Some("   \n ")).expect("failed").said, None);
    }

    #[test]
    fn a_line_says_what_happened_in_the_words_of_the_feed_and_how_long_ago() {
        assert_eq!(line_words(FeedKind::Started, None), "Started");
        assert_eq!(line_words(FeedKind::Finished, Some(252)), "Done in 4m");
        assert_eq!(line_words(FeedKind::Finished, Some(45)), "Done in 45s");
        assert_eq!(line_words(FeedKind::Finished, Some(7200)), "Done in 2h");
        assert_eq!(line_words(FeedKind::Finished, Some(0)), "Done");
        assert_eq!(line_words(FeedKind::Finished, None), "Done");
        assert_eq!(line_words(FeedKind::Waiting, None), "Needs you");
        assert_eq!(line_words(FeedKind::Failed, Some(30)), "Failed");
        assert_eq!(line_words(FeedKind::Ended, None), "Ended");
    }

    #[test]
    fn a_line_of_the_feed_says_a_state_in_the_word_that_every_list_of_agents_says_it_in() {
        // The feed read `waiting for you`, `finished in 4m` and `failed` while the rows under it, the Board and the bar over the Thread said
        // `Needs you`, `Done` and `Failed`: one word for one state, taken from the one table (`activity::state_word`).
        let said = |state| crate::activity::state_word(Some(state));
        assert_eq!(line_words(FeedKind::Waiting, None), said(AgentState::Waiting));
        assert_eq!(line_words(FeedKind::Failed, None), said(AgentState::Error));
        assert_eq!(line_words(FeedKind::Finished, None), said(AgentState::Done));
        assert!(line_words(FeedKind::Finished, Some(252)).starts_with(said(AgentState::Done)));
        // Every line begins with a capital: a state or an event is a word of its own, and nothing is left in the lower case of a sentence.
        for kind in [FeedKind::Started, FeedKind::Finished, FeedKind::Waiting, FeedKind::Failed, FeedKind::Ended] {
            let words = line_words(kind, Some(252));
            assert!(words.chars().next().is_some_and(char::is_uppercase), "{words}");
        }
    }

    #[test]
    fn the_count_says_what_works_what_needs_the_person_what_failed_and_what_is_done() {
        let count = |working, asking, failed, done| Count { working, asking, failed, done }.words();
        assert_eq!(count(2, 1, 0, 0), "2 working, 1 needs you");
        assert_eq!(count(1, 2, 0, 0), "1 working, 2 need you");
        assert_eq!(count(0, 0, 1, 0), "1 failed");
        assert_eq!(count(3, 1, 2, 4), "3 working, 1 needs you, 2 failed, 4 done");
        assert_eq!(count(0, 0, 0, 3), "3 done");
        assert_eq!(count(0, 0, 0, 0), "nothing running");
        assert_eq!(Count { working: 2, asking: 1, failed: 0, done: 1 }.panes(), 4);
        assert!(Feed::default().is_empty());
        assert!(!Feed { count: Count { done: 1, ..Count::default() }, lines: Vec::new() }.is_empty());
    }

    #[test]
    fn the_lines_of_a_feed_are_named_by_the_window_when_it_has_the_pane_and_by_the_line_when_it_has_not() {
        let base = Instant::now();
        let event = |n: u64, pane: u32, name: &str, kind: FeedKind, ago: u64, took: Option<u64>| FeedEvent {
            n,
            pane,
            name: name.to_string(),
            kind,
            ago,
            took,
            said: (kind == FeedKind::Waiting).then(|| "Run the tests?".to_string()),
        };
        let mut told = Vec::new();
        // Told as they happened, the ring asked for after, and the oldest of it twice: each line is kept once, newest first.
        take_told(&mut told, vec![event(3, 9, "", FeedKind::Waiting, 0, None)], at(base, 1000));
        take_told(
            &mut told,
            vec![event(3, 9, "", FeedKind::Waiting, 30, None), event(2, 9, "builder", FeedKind::Finished, 330, Some(252)), event(1, 4, "", FeedKind::Ended, 900, None)],
            at(base, 1030),
        );
        assert_eq!(told.iter().map(|told| told.event.n).collect::<Vec<_>>(), [3, 2, 1]);
        let shown = lines(&told, at(base, 1060), |pane| (pane == 9).then(|| "reviewer".to_string()), |pane| pane == 9);
        assert_eq!(shown.len(), 3);
        // The first was told as news at 1000; the second telling of it did not move it.
        assert_eq!((shown[0].name.as_str(), shown[0].words.as_str(), shown[0].ago.as_str()), ("reviewer", "Needs you", "1m ago"));
        assert_eq!(shown[0].said.as_deref(), Some("Run the tests?"));
        assert!(shown[0].there);
        assert_eq!((shown[1].name.as_str(), shown[1].words.as_str(), shown[1].ago.as_str()), ("reviewer", "Done in 4m", "6m ago"));
        // A pane that the window has not (it was closed) is called what the line says, or by its number, and cannot be opened. By its number it is a
        // "pane" now (it was an "agent" before the calls between agents were said in one voice).
        assert_eq!((shown[2].name.as_str(), shown[2].words.as_str(), shown[2].there), ("pane 4", "Ended", false));
        let remembered = lines(&told[1..2], at(base, 1060), |_| None, |_| false);
        assert_eq!(remembered[0].name, "builder");
        // The ring that was told was cut at what a ring keeps: so is what a window keeps.
        let many: Vec<FeedEvent> = (10..280).map(|n| event(n, n as u32, "", FeedKind::Started, 0, None)).collect();
        take_told(&mut told, many, at(base, 1100));
        assert_eq!(told.len(), FEED_KEPT);
        assert_eq!(told[0].event.n, 279);
    }

    #[test]
    fn a_feed_says_itself_to_a_script_with_its_head_the_lines_it_shows_and_how_many_more_there_are() {
        let line = |n: u64, name: &str, words: &str, ago: &str, said: Option<&str>, there: bool| Line {
            n,
            pane: n as u32,
            name: name.to_string(),
            kind: FeedKind::Waiting,
            words: words.to_string(),
            ago: ago.to_string(),
            said: said.map(str::to_string),
            there,
            times: 1,
        };
        let mut feed = Feed {
            count: Count { working: 1, asking: 1, ..Count::default() },
            lines: vec![
                line(3, "reviewer", "Needs you", "just now", Some("Run the tests?"), true),
                line(2, "builder", "Done in 4m", "6m ago", None, true),
                line(1, "agent 4", "Ended", "15m ago", None, false),
            ],
        };
        assert_eq!(
            feed.describe("chat feed", 2),
            [
                "chat feed: 1 working, 1 needs you",
                "chat feed line: reviewer | Needs you | just now | said: Run the tests?",
                "chat feed line: builder | Done in 4m | 6m ago",
                "chat feed more: 1",
            ]
        );
        assert_eq!(feed.describe("sessions feed pane 1", 9)[3], "sessions feed pane 1 line: agent 4 | Ended | 15m ago | gone");
        // A line that stands for a run says how many it counts, between what happened and how long ago.
        feed.lines[0].times = 25;
        assert_eq!(feed.describe("chat feed", 1)[1], "chat feed line: reviewer | Needs you | \u{d7}25 | just now | said: Run the tests?");
        assert!(Feed::default().describe("chat feed", 5).is_empty(), "a strip that is not drawn says nothing");
    }

    #[test]
    fn the_row_of_a_report_says_its_sentence_in_the_language_of_the_window_and_the_note_that_is_kept_stays_in_english() {
        let cases = [
            (AgentState::Waiting, Some("Run the tests?")),
            (AgentState::Waiting, None),
            (AgentState::Done, Some("Wrote the schema")),
            (AgentState::Done, None),
            (AgentState::Error, Some("exit 1")),
            (AgentState::Error, None),
        ];
        // English is the note's sentence, letter for letter: the row and what waits for the words of the note are one text.
        for (state, said) in cases {
            assert_eq!(report_after_name(state, said), wake_after_name(state, said), "{state:?} {said:?}");
        }
        assert_eq!(report_after_name(AgentState::Working, Some("x")), None, "an agent at work is nothing to tell");
        let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
        for (state, said) in cases {
            let row = report_after_name(state, said).expect("a row");
            let note = wake_after_name(state, said).expect("a note");
            assert_ne!(row, note, "the window's language is not the note's: {state:?} {said:?}");
            assert!(row.starts_with(' ') && !row.contains("needs you") && !row.contains("is done") && !row.contains("failed"), "{row}");
            if let Some(words) = said {
                assert!(row.contains(words), "what the worker said is said as it was: {row}");
            }
            assert!(note.contains("needs you") || note.contains("is done") || note.contains("failed"), "the note is English in every language: {note}");
        }
    }

    #[test]
    fn the_note_of_a_thread_says_what_became_of_an_agent_it_started_in_the_words_of_the_lists_of_agents() {
        // These said `needs input`, `finished` and, with nothing said, `failed: Failed` and `needs input: Needs input`.
        assert_eq!(wake_note("reviewer", AgentState::Waiting, Some("Run the tests?")).as_deref(), Some("reviewer needs you: Run the tests?"));
        assert_eq!(wake_note("reviewer", AgentState::Waiting, None).as_deref(), Some("reviewer needs you"));
        assert_eq!(wake_note("builder", AgentState::Done, Some("Wrote the schema")).as_deref(), Some("builder is done: \u{201c}Wrote the schema\u{201d}"));
        assert_eq!(wake_note("builder", AgentState::Done, None).as_deref(), Some("builder is done"));
        assert_eq!(wake_note("fixer", AgentState::Error, Some("exit 1")).as_deref(), Some("fixer failed: exit 1"));
        assert_eq!(wake_note("fixer", AgentState::Error, Some("  ")).as_deref(), Some("fixer failed"));
        assert_eq!(wake_note("fixer", AgentState::Working, Some("x")), None, "an agent at work is nothing to tell");
        // The state is the word of the lists of agents, in a sentence: the one table says it.
        let word = |state| crate::activity::state_word(Some(state)).to_lowercase();
        assert!(wake_note("a", AgentState::Waiting, None).unwrap().ends_with(&word(AgentState::Waiting)));
        assert!(wake_note("a", AgentState::Done, None).unwrap().ends_with(&word(AgentState::Done)));
        assert!(wake_note("a", AgentState::Error, None).unwrap().ends_with(&word(AgentState::Error)));
    }

    #[test]
    fn a_wake_note_is_one_line_and_the_quotation_closes_where_the_message_is_cut() {
        let note = |said: &str| wake_note("omp", AgentState::Done, Some(said)).expect("a note");
        // The lines of a message run together: it is the line that the Thread's row shows, and the mark that closes the quotation is in it.
        assert_eq!(note("Who I am.\nI am omp, a coding agent."), "omp is done: \u{201c}Who I am. I am omp, a coding agent.\u{201d}");
        assert_eq!(note("  one\n\n\ttwo \u{a0} three\r\n"), "omp is done: \u{201c}one two three\u{201d}", "a blank line, a tab, a no-break space and a return are one space each");
        // A message that is longer than a note carries is cut at a word, with the mark of the cut inside the quotation.
        let long = "Who I am. I am omp, a coding agent. ".repeat(30);
        let cut = note(&long);
        assert!(!cut.contains('\n') && cut.starts_with("omp is done: \u{201c}Who I am."), "{cut}");
        let inside = cut.strip_suffix("\u{2026}\u{201d}").unwrap_or_else(|| panic!("the cut's mark, then the closing quote, end the note: {cut}"));
        let last = inside.rsplit(' ').next().unwrap_or_default();
        assert!(["Who", "I", "am.", "am", "omp", "a", "coding", "agent."].contains(&last), "the cut falls after a whole word, not inside one: {last:?}");
        assert!(cut.chars().count() <= 300, "what the Thread keeps of a note ({}) holds it whole", cut.chars().count());
        assert_eq!(cut.matches('\u{201c}').count(), cut.matches('\u{201d}').count(), "every quotation is closed: {cut}");
        // A cut that falls on the space after a word keeps that word (the one before it is not the last that fits), where one inside a word drops the half of it.
        let (room, kept) = (WAKE_SAID_MOST - 1, "a".repeat(WAKE_SAID_MOST - 3));
        assert_eq!(note(&format!("x {kept} {}", "b".repeat(50))), format!("omp is done: \u{201c}x {kept}\u{2026}\u{201d}"), "the word that the cut ends is kept, at {room} letters");
        // A word that is longer than the room is cut where the room ends, and a cluster is never cut in two.
        let word = format!("{}\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "x".repeat(400));
        let cut = note(&word);
        assert!(cut.ends_with("\u{2026}\u{201d}") && cut.chars().count() <= 300, "{} chars", cut.chars().count());
        // A name that is longer than a name is cut too, and the note still closes its quotation inside the 300.
        let named = wake_note(&"n".repeat(500), AgentState::Done, Some(&long)).expect("a note");
        assert!(named.chars().count() <= 300 && named.ends_with("\u{2026}\u{201d}"), "{} chars", named.chars().count());
        // The other two states carry no quotation and are one line as well.
        assert_eq!(wake_note("reviewer", AgentState::Waiting, Some("Run the tests?\n- yes\n- no")).as_deref(), Some("reviewer needs you: Run the tests? - yes - no"));
        assert_eq!(wake_note("fixer", AgentState::Error, Some("exit 1\n  at main.rs:4")).as_deref(), Some("fixer failed: exit 1 at main.rs:4"));
        // What was said whole, and short, is not touched.
        assert_eq!(note("Wrote the schema"), "omp is done: \u{201c}Wrote the schema\u{201d}");
        let exact = "w".repeat(WAKE_SAID_MOST);
        assert_eq!(note(&exact), format!("omp is done: \u{201c}{exact}\u{201d}"), "a message of exactly the most is whole");
        let over = "w".repeat(WAKE_SAID_MOST + 1);
        assert_eq!(note(&over).chars().filter(|&ch| ch == 'w').count(), WAKE_SAID_MOST - 1, "one more is cut, with room for the mark of the cut");
    }

    #[test]
    fn the_notification_of_a_wake_and_the_row_of_the_manager_say_the_note_and_not_subagent_pane_needs_input() {
        let wake = |state, message: Option<&str>, ask: Option<&str>| crate::wire::SubagentWake {
            background: 0,
            parent_pane: 1,
            child_pane: 2,
            child_name: Some("reviewer".to_string()),
            state,
            message: message.map(str::to_string),
            ask: ask.map(str::to_string),
            report: None,
            waited: false,
        };
        // A child that asks: what it asked, or nothing but the sentence when the server could only say `Needs input`.
        assert_eq!(wake_text(&wake(AgentState::Waiting, None, Some("Run the tests?"))), "reviewer needs you: Run the tests?");
        assert_eq!(wake_text(&wake(AgentState::Waiting, Some("Needs input"), Some("Needs input"))), "reviewer needs you");
        // A child that ends: what it said last, and not `Done` or `Failed` again after the word that says it.
        assert_eq!(wake_text(&wake(AgentState::Done, Some("Wrote the schema"), None)), "reviewer is done: \u{201c}Wrote the schema\u{201d}");
        assert_eq!(wake_text(&wake(AgentState::Done, Some("Done"), None)), "reviewer is done");
        assert_eq!(wake_text(&wake(AgentState::Error, Some("Failed"), None)), "reviewer failed");
        assert_eq!(wake_text(&wake(AgentState::Error, Some("exit 1"), None)), "reviewer failed: exit 1");
        assert_eq!(wake_text(&wake(AgentState::Working, None, None)), "reviewer is working");
        for state in [AgentState::Waiting, AgentState::Done, AgentState::Error, AgentState::Working] {
            let text = wake_text(&wake(state, None, None));
            assert!(!text.contains("Subagent") && !text.contains("needs input") && !text.contains("finished"), "{text}");
        }
    }

    #[test]
    fn a_line_that_leaves_something_out_says_all_of_it_when_it_is_rested_on() {
        let line = Line {
            n: 3,
            pane: 9,
            name: "reviewer".to_string(),
            kind: FeedKind::Waiting,
            words: "Needs you".to_string(),
            ago: "4m ago".to_string(),
            said: None,
            there: true,
            times: 1,
        };
        // A line that is all there has nothing to add.
        assert_eq!(line.hover(false, false), None);
        // A run is `×30` on the line and `30 times` in words, and the pane's own words come under it.
        let run = Line { times: 30, said: Some("Run the tests?".to_string()), ..line.clone() };
        assert_eq!(run.hover(false, false), Some(("Needs you, 30 times".to_string(), Some("Run the tests?".to_string()))));
        assert_eq!(Line { times: 30, ..line.clone() }.hover(false, false), Some(("Needs you, 30 times".to_string(), None)));
        // What the pane said is the second line, and what happened stays the title.
        assert_eq!(Line { said: Some("Run the tests?".to_string()), ..line.clone() }.hover(false, false).map(|hover| hover.0), Some("Needs you".to_string()));
        // A name that was cut or an age that did not fit: the title is the whole line, with the name and the age the row could not say.
        assert_eq!(line.hover(true, false), Some(("reviewer: Needs you, 4m ago".to_string(), None)));
        assert_eq!(line.hover(false, true), Some(("reviewer: Needs you, 4m ago".to_string(), None)));
        assert_eq!(run.hover(true, true), Some(("reviewer: Needs you, 30 times, 4m ago".to_string(), Some("Run the tests?".to_string()))));
    }

    /// A line of a feed as the tests of `fold` want it: of `pane`, of one kind, the `n`th that happened.
    fn happened(n: u64, pane: u32, kind: FeedKind) -> Line {
        Line {
            n,
            pane,
            name: format!("pane {pane}"),
            kind,
            words: line_words(kind, None),
            ago: crate::elapsed::ago(60 - n),
            said: None,
            there: true,
            times: 1,
        }
    }

    /// What a folded feed is, to read in a test: the pane, the kind and how many, newest first.
    fn folded_as(lines: Vec<Line>) -> Vec<(u32, FeedKind, usize)> {
        fold(lines).into_iter().map(|line| (line.pane, line.kind, line.times)).collect()
    }

    #[test]
    fn what_one_pane_did_again_and_again_is_one_line_that_counts_it_and_says_what_the_newest_said() {
        let ask = |n: u64, said: &str| Line { said: Some(said.to_string()), ..happened(n, 7, FeedKind::Waiting) };
        let folded = fold(vec![ask(25, "Run the tests?"), ask(24, "Run the linter?"), ask(23, "Push?")]);
        assert_eq!(folded.len(), 1);
        let line = &folded[0];
        assert_eq!((line.times, line.n, line.words.as_str(), line.ago.as_str()), (3, 25, "Needs you", "just now"), "the newest said it");
        assert_eq!(line.said.as_deref(), Some("Run the tests?"));
        assert_eq!(times_words(line.times).as_deref(), Some("\u{d7}3"));
        assert_eq!(times_words(1), None, "a line of one has no count");
        assert_eq!(times_words(0), None);
        assert_eq!(line.describe(), "pane 7 | Needs you | \u{d7}3 | just now | said: Run the tests?");
    }

    #[test]
    fn a_pane_that_goes_round_is_two_lines_however_many_rounds_it_went_and_two_panes_that_take_turns_are_not_folded() {
        // Twelve times it finished and asked again, newest first: it asked last and it finished first.
        let rounds: Vec<Line> = (1..=24u64).rev().map(|n| happened(n, 3, if n % 2 == 0 { FeedKind::Waiting } else { FeedKind::Finished })).collect();
        assert_eq!(folded_as(rounds), [(3, FeedKind::Waiting, 12), (3, FeedKind::Finished, 12)]);
        // Two panes that take turns: no line follows a line of its own pane, so none is a run.
        let turns: Vec<Line> = (1..=6u64).rev().map(|n| happened(n, (n % 2) as u32, FeedKind::Waiting)).collect();
        assert_eq!(folded_as(turns), [(0, FeedKind::Waiting, 1), (1, FeedKind::Waiting, 1), (0, FeedKind::Waiting, 1), (1, FeedKind::Waiting, 1), (0, FeedKind::Waiting, 1), (1, FeedKind::Waiting, 1)]);
    }

    #[test]
    fn a_run_ends_where_another_pane_speaks_and_the_order_is_the_order_it_happened_in() {
        let feed = vec![
            happened(7, 1, FeedKind::Waiting),
            happened(6, 1, FeedKind::Waiting),
            happened(5, 2, FeedKind::Finished),
            happened(4, 1, FeedKind::Waiting),
            happened(3, 1, FeedKind::Failed),
            happened(2, 1, FeedKind::Waiting),
            happened(1, 3, FeedKind::Ended),
        ];
        assert_eq!(
            folded_as(feed),
            [(1, FeedKind::Waiting, 2), (2, FeedKind::Finished, 1), (1, FeedKind::Waiting, 2), (1, FeedKind::Failed, 1), (3, FeedKind::Ended, 1)],
            "the second run of pane 1 counts its own two, and its failure stays a line of its own"
        );
        // A run that is folded stands where its newest line stood, so a folded feed is still newest first.
        let newest: Vec<u64> = fold(vec![happened(9, 1, FeedKind::Waiting), happened(8, 1, FeedKind::Waiting), happened(7, 2, FeedKind::Ended)]).iter().map(|line| line.n).collect();
        assert_eq!(newest, [9, 7]);
    }

    #[test]
    fn nothing_is_folded_in_a_feed_that_is_empty_or_has_each_line_of_its_own_and_a_fold_of_a_fold_is_the_same_fold() {
        assert!(fold(Vec::new()).is_empty());
        let single = vec![happened(3, 1, FeedKind::Waiting), happened(2, 2, FeedKind::Waiting), happened(1, 3, FeedKind::Waiting)];
        assert_eq!(fold(single.clone()), single);
        let run = vec![happened(4, 1, FeedKind::Waiting), happened(3, 1, FeedKind::Waiting), happened(2, 1, FeedKind::Finished), happened(1, 1, FeedKind::Waiting)];
        let once = fold(run);
        assert_eq!(fold(once.clone()), once);
        assert_eq!(once.iter().map(|line| line.times).sum::<usize>(), 4, "what was folded is all still counted");
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn a_steady_feed_says_just_now_for_every_line_and_finished_for_a_pane_that_took_a_while_and_keeps_all_else() {
        let slow = Line { words: line_words(FeedKind::Finished, Some(75)), ..happened(5, 1, FeedKind::Finished) };
        let ask = Line { said: Some("Run the tests?".to_string()), times: 12, ..happened(4, 2, FeedKind::Waiting) };
        assert_eq!((slow.words.as_str(), slow.ago.as_str()), ("Done in 1m", "just now"), "the clock moves the words of a line that took a while");
        let shown = steady(vec![slow.clone(), ask.clone()]);
        assert_eq!((shown[0].words.as_str(), shown[0].ago.as_str()), ("Done", "just now"));
        assert_eq!((shown[1].words.as_str(), shown[1].ago.as_str()), ("Needs you", "just now"));
        assert_eq!(shown[1].describe(), "pane 2 | Needs you | \u{d7}12 | just now | said: Run the tests?");
        assert_eq!((shown[0].n, shown[0].pane, shown[0].kind, shown[0].times), (slow.n, slow.pane, slow.kind, slow.times));
        assert_eq!((shown[1].said.clone(), shown[1].times), (ask.said.clone(), 12), "what the pane said and how many it did stay");
    }

    #[test]
    fn a_feed_shows_fifty_lines_of_what_it_kept_after_the_runs_are_folded() {
        let base = Instant::now();
        let event = |n: u64, pane: u32, kind: FeedKind| FeedEvent { n, pane, name: String::new(), kind, ago: 0, took: None, said: None };
        // One pane that went round seventy times is two lines, and sixty panes that said one thing each are sixty lines.
        let mut told = Vec::new();
        let mut events: Vec<FeedEvent> = (1..=60u64).map(|n| event(300 + n, 100 + n as u32, FeedKind::Ended)).collect();
        events.extend((1..=140u64).map(|n| event(n, 7, if n % 2 == 0 { FeedKind::Waiting } else { FeedKind::Finished })));
        take_told(&mut told, events, base);
        assert_eq!(told.len(), 200);
        let shown = lines(&told, base, |_| None, |_| true);
        assert_eq!(shown.len(), FEED_SHOWN, "no more than fifty lines are shown, and the sixty panes that ended are more");
        assert!(shown.iter().all(|line| line.pane > 100), "the newest are the panes that ended");
        let round = lines(&told[60..], base, |_| None, |_| true);
        assert_eq!(round.iter().map(|line| (line.kind, line.times)).collect::<Vec<_>>(), [(FeedKind::Waiting, 70), (FeedKind::Finished, 70)]);
    }
}
#[cfg(test)]
mod stopped_notes_tests;
