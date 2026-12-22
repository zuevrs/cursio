//! What a switch of agent or a hand-off sends, made ONCE, so that what the person is shown before they decide is what is delivered after.
//!
//! `prepare` is the one place where the words of the brief, the way the next agent is begun (a new session with the brief, or its own earlier session opened again) and the list of what is
//! in it are made. The window asks it for the preview of what another agent receives, and asks it again, with the same inputs, to switch: the two cannot say different things, and the
//! fingerprint of the payload (`Payload::fingerprint`) is what a later look at the inputs is held against before the approved words are sent (`Payload::is_the_same_as`).
//!
//! What the person can do is small and explicit: pin a part (it is made whole at every level of detail and is never cut) or leave it out (it is not in the brief, and the foot of the brief says
//! so, apart from what did not fit). A pin that does not fit blocks the payload (`Blocked::PinsTooBig`): nothing is dropped in its place and nothing is sent. Sizes are counted in letters,
//! which is exact for the words, and in tokens, which is an estimate and is called one (`Estimate`).
//!
//! Nothing here asks a model, a clock, a disk or a window.

use super::back::{self, Start, Why};
use super::{Brief, Extras, HandoffMode, LEVELS, MOST_DIFF, clip_lines, cut, level_for, recall};
use std::collections::BTreeSet;

/// The version of the shape of a payload and of the words that `prepare` makes of it: what a fingerprint covers, so that a payload made by another build is never taken for this one's.
pub const VERSION: u32 = 1;

/// How many letters one token is taken to be: an estimate, which no number of letters can be exact about, and the window says so (`Estimate`).
const LETTERS_A_TOKEN: usize = 4;

/// How many lines a part shows of what it carries, under its name.
const MOST_LINES: usize = 3;

/// How long one of those lines is, in letters.
const LINE: usize = 100;

// ---- what the person can choose ------------------------------------------------------------------------------------

/// A part of a brief that the person can pin or leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// The first thing the person asked.
    Goal,
    /// What was asked after it: the last few messages.
    Asked,
    /// What the agent said last.
    Last,
    /// The names of the files that were changed.
    Files,
    /// The steps of the plan.
    Plan,
    /// The agent's to-do list.
    Todos,
    /// The uncommitted changes themselves, as a git diff.
    Diff,
}

impl Part {
    /// All of them, in the order that the preview lists them.
    pub const ALL: [Part; 7] = [Part::Goal, Part::Asked, Part::Last, Part::Files, Part::Plan, Part::Todos, Part::Diff];

    /// The word that names the part in the names of controls (`chat-handoff-pin-goal`) and in the fingerprint.
    pub fn key(self) -> &'static str {
        match self {
            Part::Goal => "goal",
            Part::Asked => "asked",
            Part::Last => "last",
            Part::Files => "files",
            Part::Plan => "plan",
            Part::Todos => "todos",
            Part::Diff => "diff",
        }
    }

    pub fn from_key(key: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|part| part.key() == key)
    }

    /// What the window calls the part (it says it by `tr!(part.label())`).
    pub fn label(self) -> &'static str {
        match self {
            Part::Goal => tr_const!("The first message"),
            Part::Asked => tr_const!("What was asked after"),
            Part::Last => tr_const!("Where it stopped"),
            Part::Files => tr_const!("Files touched"),
            Part::Plan => tr_const!("The plan"),
            Part::Todos => tr_const!("The to-dos"),
            Part::Diff => tr_const!("The changes"),
        }
    }

    /// What the brief calls it where it says that the person left it out: plain English, as the rest of the brief is.
    pub fn brief_name(self) -> &'static str {
        match self {
            Part::Goal => "the first message",
            Part::Asked => "the messages that were asked after it",
            Part::Last => "where it stopped",
            Part::Files => "the files that were touched",
            Part::Plan => "the plan",
            Part::Todos => "the to-dos",
            Part::Diff => "the changes (git diff)",
        }
    }
}

/// Whether a brief of this `mode` has `part` at all: the three levels of what goes along are what the person chose first, and the parts are chosen inside it.
pub fn carries(mode: HandoffMode, part: Part) -> bool {
    match mode {
        HandoffMode::Full => matches!(part, Part::Goal | Part::Asked | Part::Last | Part::Files | Part::Plan),
        HandoffMode::SummaryAndDiff => matches!(part, Part::Goal | Part::Last | Part::Files | Part::Plan | Part::Todos | Part::Diff),
        HandoffMode::PlanOnly => matches!(part, Part::Goal | Part::Plan | Part::Todos),
    }
}

/// What the person decided about the parts. A part is pinned or left out, never both. All of it is for the one request that a card is: a card that is put away, a switch that was made and an approval that
/// was dropped end it, and a card that is only pointed at another agent does not (`for_another_switch`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    pub pinned: BTreeSet<Part>,
    pub removed: BTreeSet<Part>,
    /// The optional records, by the name that their keeper gives them, that are left out of THIS hand-off (`recall`). It goes with the rest of the choices, so that nothing that was left out once is left out
    /// again, and nothing is left out that was not asked for. Where a rule is named among them it is no choice that holds: a rule is always carried (`recall::pick`).
    pub left: BTreeSet<String>,
}

impl Choices {
    /// A press on the pin of a part: it is pinned, or no longer pinned. A part that was left out comes back, pinned.
    pub fn toggle_pin(&mut self, part: Part) {
        self.removed.remove(&part);
        if !self.pinned.remove(&part) {
            self.pinned.insert(part);
        }
    }

    /// A press on the other control of a part: it is left out, or comes back. A part that was pinned is no longer.
    pub fn toggle_removal(&mut self, part: Part) {
        self.pinned.remove(&part);
        if !self.removed.remove(&part) {
            self.removed.insert(part);
        }
    }

    /// A press on the leave-out of an optional record: it is left out of this hand-off, or comes back.
    pub fn toggle_record(&mut self, id: &str) {
        if !self.left.remove(id) {
            self.left.insert(id.to_string());
        }
    }

    /// What is still chosen when the card that stands is pointed at another agent, or at another model of the same one, and has not been put away: all of it, the parts that were pinned or left out and the notes
    /// that were left out, for it is the same request for the same work and only who receives it changed. The parts are of the Thread and not of whoever receives it, and the notes are asked of the keeper again
    /// for the agent that the card is now for, so none of this moves a record to where it does not apply; a rule is carried as always (`recall::pick`). A card that is asked for anew has none of it.
    pub fn for_another_switch(&self) -> Choices {
        self.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.pinned.is_empty() && self.removed.is_empty() && self.left.is_empty()
    }

    /// The choices as one line of words, for the fingerprint and for a script: `pin:goal,last out:files`, and ` drop:NAME,NAME` after them where records were left out.
    pub fn key(&self) -> String {
        let join = |set: &BTreeSet<Part>| set.iter().map(|part| part.key()).collect::<Vec<_>>().join(",");
        let mut key = format!("pin:{} out:{}", join(&self.pinned), join(&self.removed));
        if !self.left.is_empty() {
            key.push_str(&format!(" drop:{}", self.left.iter().map(String::as_str).collect::<Vec<_>>().join(",")));
        }
        key
    }
}

/// The parts that the person left out which the brief of this `mode` would have had: what its foot says was left out at their request.
pub fn left_by_person(mode: HandoffMode, choices: &Choices) -> Vec<Part> {
    Part::ALL.into_iter().filter(|part| carries(mode, *part) && choices.removed.contains(part)).collect()
}

// ---- what a payload says of itself ---------------------------------------------------------------------------------

/// What a count in a row counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Letters,
    Items,
    Lines,
}

/// What of a part the next agent is given: its words, the names of files and no more (a reference: the agent has to open them), or the contents themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Words,
    Names,
    Contents,
}

/// How a part stands in the brief.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// All of it is in the brief.
    Whole,
    /// Some of it: `kept` of `of`.
    Cut { kept: usize, of: usize, unit: Unit },
    /// The person left it out.
    Removed,
    /// It could not be had (the changes of a folder that git could not be asked about).
    Unavailable,
    /// There was nothing of it to carry.
    Nothing,
    /// The level of what goes along that was chosen has no such part.
    NotCarried,
}

/// One part of a brief, as the preview lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub part: Part,
    pub gives: Gives,
    pub standing: Standing,
    pub pinned: bool,
    /// What it says, as the next agent reads it: a few lines of it, each cut to a short length. Empty where it has nothing in the brief.
    pub lines: Vec<String>,
}

/// The first line of a text that has any, at most `LINE` letters.
fn line_of(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    cut(first, LINE).0
}

fn gives_of(part: Part) -> Gives {
    match part {
        Part::Files => Gives::Names,
        Part::Diff => Gives::Contents,
        _ => Gives::Words,
    }
}

/// How a list of `total` things stands where `shown` of them are in the brief.
fn of_items(shown: usize, total: usize) -> Standing {
    if shown >= total { Standing::Whole } else { Standing::Cut { kept: shown, of: total, unit: Unit::Items } }
}

impl Brief {
    /// The parts of the brief, as the level of detail `level` (the place in `LEVELS` that the brief was fitted at) made them: what is whole, what is cut and by how much, what the person left out,
    /// what could not be had and what the chosen level of what goes along does not carry. A pinned part is whole, whatever the level.
    pub(crate) fn rows(&self, mode: HandoffMode, extras: &Extras, level: usize) -> Vec<Row> {
        let level = &LEVELS[level.min(LEVELS.len() - 1)];
        let choices = &extras.choices;
        Part::ALL
            .into_iter()
            .map(|part| {
                let carried = carries(mode, part);
                let (gives, standing, lines) = if !carried {
                    (gives_of(part), Standing::NotCarried, Vec::new())
                } else if choices.removed.contains(&part) {
                    (gives_of(part), Standing::Removed, Vec::new())
                } else {
                    self.part_row(part, level_for(level, part, choices), extras)
                };
                Row { part, gives, standing, pinned: carried && choices.pinned.contains(&part), lines }
            })
            .collect()
    }

    /// What one part carries at `level`, as `render` and its `push_*` make it.
    fn part_row(&self, part: Part, level: &super::Level, extras: &Extras) -> (Gives, Standing, Vec<String>) {
        let gives = gives_of(part);
        match part {
            Part::Goal if self.goal.is_empty() => (gives, Standing::Nothing, Vec::new()),
            Part::Goal => {
                let (shown, was_cut) = cut(&self.goal, level.goal);
                let standing = if was_cut { Standing::Cut { kept: level.goal, of: self.goal.chars().count(), unit: Unit::Letters } } else { Standing::Whole };
                (gives, standing, vec![line_of(&shown)])
            }
            Part::Asked if self.asks <= 1 => (gives, Standing::Nothing, Vec::new()),
            Part::Asked => {
                let later: Vec<&String> = self.asked.iter().skip(1).collect();
                let shown = later.len().min(level.tail);
                let (mut cut_any, mut longest, mut lines) = (false, 0, Vec::new());
                for (at, ask) in later.iter().skip(later.len() - shown).enumerate() {
                    let (words, was_cut) = cut(ask, level.ask);
                    cut_any |= was_cut;
                    longest = longest.max(ask.chars().count());
                    lines.push(format!("{}. {}", self.asks - shown + at + 1, line_of(&words)));
                }
                let between = self.asks - 1 - shown;
                let standing = if between > 0 {
                    Standing::Cut { kept: shown, of: self.asks - 1, unit: Unit::Items }
                } else if cut_any {
                    Standing::Cut { kept: level.ask, of: longest, unit: Unit::Letters }
                } else {
                    Standing::Whole
                };
                (gives, standing, lines)
            }
            Part::Last if self.last.is_empty() => (gives, Standing::Nothing, Vec::new()),
            Part::Last => {
                let (shown, was_cut) = cut(&self.last, level.last);
                let held = self.last.chars().count();
                let standing = if was_cut || self.last_len > held {
                    Standing::Cut { kept: shown.chars().count().min(level.last), of: self.last_len.max(held), unit: Unit::Letters }
                } else {
                    Standing::Whole
                };
                (gives, standing, vec![line_of(&shown)])
            }
            Part::Files if self.touched.is_empty() => (gives, Standing::Nothing, Vec::new()),
            Part::Files => {
                let shown = self.touched.len().min(level.files);
                (gives, of_items(shown, self.touched.len()), self.touched.iter().take(shown.min(MOST_LINES)).map(|name| line_of(name)).collect())
            }
            Part::Plan if self.plan.is_empty() => (gives, Standing::Nothing, Vec::new()),
            Part::Plan => {
                let shown = self.plan.len().min(level.steps);
                (gives, of_items(shown, self.plan.len()), self.plan.iter().take(shown.min(MOST_LINES)).map(|step| line_of(&step.what)).collect())
            }
            Part::Todos => {
                let total: usize = extras.todos.iter().map(|phase| phase.tasks.len()).sum();
                if total == 0 {
                    return (gives, Standing::Nothing, Vec::new());
                }
                let shown = level.steps.max(1).min(total);
                let lines = extras.todos.iter().flat_map(|phase| phase.tasks.iter()).take(shown.min(MOST_LINES)).map(|task| line_of(&task.content)).collect();
                (gives, of_items(shown, total), lines)
            }
            Part::Diff => match extras.diff.as_deref() {
                None => (gives, Standing::Unavailable, Vec::new()),
                Some(patch) if patch.trim().is_empty() => (gives, Standing::Nothing, Vec::new()),
                Some(patch) => {
                    let patch = crate::report::redact(patch);
                    let total = patch.lines().count();
                    let (_, more) = clip_lines(&patch, MOST_DIFF);
                    let standing = if more == 0 { Standing::Whole } else { Standing::Cut { kept: total - more, of: total, unit: Unit::Lines } };
                    (gives, standing, vec![diff_stat(&patch)])
                }
            },
        }
    }
}

/// What a patch changes, in a line: how many files, how many lines added and taken away.
fn diff_stat(patch: &str) -> String {
    let files = patch.lines().filter(|line| line.starts_with("diff --git ")).count();
    let added = patch.lines().filter(|line| line.starts_with('+') && !line.starts_with("+++")).count();
    let removed = patch.lines().filter(|line| line.starts_with('-') && !line.starts_with("---")).count();
    format!("{files} files, +{added} \u{2212}{removed}")
}

// ---- the payload ---------------------------------------------------------------------------------------------------

/// How the next agent is begun.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// A new session of the agent, which is given the brief.
    Brief,
    /// A new session with the brief, where the agent had a session in this Thread before and the program cannot open it again, for this reason.
    BriefInstead(Why),
    /// The agent's own earlier session in this Thread is opened again by its program (what the agent offers as resume), so that it keeps everything it saw then; it is told only what it has not seen. The
    /// whole brief is kept for the case that the session does not open.
    Resume { session: Option<String>, at: i64 },
}

/// How big something is: its letters, exactly, and the tokens that they are about, which is an estimate and is called one wherever it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub letters: usize,
    pub tokens: usize,
}

impl Estimate {
    pub fn of(text: &str) -> Estimate {
        let letters = text.chars().count();
        Estimate { letters, tokens: letters.div_ceil(LETTERS_A_TOKEN) }
    }
}

/// Why a payload is not to be sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// The parts that were pinned, with the least of everything else, are `need` letters, and the brief has room for `room`. Nothing was dropped to make it fit: a pin is unpinned, or something else is left out, by the person.
    PinsTooBig { need: usize, room: usize, pinned: Vec<Part> },
    /// Everything that the level of what goes along carries was left out.
    NothingLeft,
    /// What was written down for this work (`recall`) could not be read, so it is not known what must be kept: nothing is sent, and nothing is sent without it.
    RecordsUnread { why: String },
    /// What was written down for this work does not fit whole in the brief, even at its least. A rule that is cut is no rule: nothing is dropped in its place and nothing is sent.
    RecordsCut,
}

/// What a switch sends, as `prepare` made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payload {
    pub version: u32,
    pub route: Route,
    pub mode: HandoffMode,
    /// The agent that is given it.
    pub to: String,
    /// How many letters the brief was fitted to.
    pub limit: usize,
    /// The brief, exactly as it is written for the next agent: these words are what is saved and pointed at.
    pub markdown: String,
    /// What the agent is told when it goes back to its own session: what it has not seen. None where it is not that route, or where nothing happened since it left.
    pub delta: Option<String>,
    pub rows: Vec<Row>,
    /// What was written down for this work and which of it goes along (`recall`): the rows that the card lists under the parts, from the very choice that the words were made from.
    pub recall: recall::Picked,
    /// How big the words are that the agent is given on this route: the brief of a new session, and what a returning agent is told.
    pub estimate: Estimate,
    /// Even the least level of detail was cut at its end: the brief did not fit in its limit.
    pub cut: bool,
    pub blocked: Option<Blocked>,
    pub fingerprint: u64,
}

impl Payload {
    /// Whether it may be sent: nothing blocks it.
    pub fn is_sendable(&self) -> bool {
        self.blocked.is_none()
    }

    /// Whether another payload is the same one, word for word and way for way (the window holds what was approved against what is made now by the fingerprint alone).
    #[cfg(test)]
    pub fn is_the_same_as(&self, other: &Payload) -> bool {
        self.fingerprint == other.fingerprint
    }

    /// The words that the next agent is given first, on this route: what a returning agent has not seen, or the brief.
    #[cfg(test)]
    pub fn told(&self) -> &str {
        match (&self.route, &self.delta) {
            (Route::Resume { .. }, Some(delta)) => delta.as_str(),
            (Route::Resume { .. }, None) => "",
            _ => self.markdown.as_str(),
        }
    }
}

/// What a payload is made of.
pub struct Basis<'a> {
    pub brief: &'a Brief,
    pub mode: HandoffMode,
    /// The changes of the folder, the to-dos and what the person chose (`Extras::choices`).
    pub extras: &'a Extras,
    /// How many letters the brief may have.
    pub limit: usize,
    /// The agent that is given it.
    pub to: &'a str,
    /// How the agent is begun, and what it is told where it goes back to its own session (`back::plan_for`).
    pub trip: &'a back::Plan,
    /// What else must be the same between the look and the go, said by the window one line at a time: the folder, the account the agent starts with, its permission, the line that starts it.
    pub context: &'a [String],
}

/// The payload of a switch: the same inputs make the same one.
pub fn prepare(basis: &Basis) -> Payload {
    let Basis { brief, mode, extras, limit, to, trip, context } = *basis;
    let fitted = brief.fitted(mode, extras, limit);
    let rows = brief.rows(mode, extras, fitted.level);
    let route = match &trip.start {
        Start::First => Route::Brief,
        Start::Fresh(why) => Route::BriefInstead(*why),
        Start::Back(visit) => Route::Resume { session: visit.session.clone(), at: visit.at },
    };
    // What was written down for this work is in the brief, and a returning agent is told it again: it keeps what it saw when it left, and a rule that was written since is not in that.
    let section = extras.recall.section();
    let delta = match route {
        Route::Resume { .. } => recall::add_to_delta(trip.delta.clone(), section.as_deref()),
        _ => None,
    };
    let choices = &extras.choices;
    let pinned: Vec<Part> = Part::ALL.into_iter().filter(|part| carries(mode, *part) && choices.pinned.contains(part)).collect();
    let nothing_left = rows.iter().all(|row| matches!(row.standing, Standing::Removed | Standing::Nothing | Standing::NotCarried));
    let blocked = if let Some(unread) = extras.recall.unread() {
        Some(Blocked::RecordsUnread { why: unread.why.clone() })
    } else if section.as_deref().is_some_and(|section| !fitted.text.contains(section)) {
        Some(Blocked::RecordsCut)
    } else if fitted.cut && !pinned.is_empty() {
        Some(Blocked::PinsTooBig { need: fitted.least, room: limit, pinned })
    } else if nothing_left && rows.iter().any(|row| row.standing == Standing::Removed) {
        Some(Blocked::NothingLeft)
    } else {
        None
    };
    let estimate = Estimate::of(match (&route, &delta) {
        (Route::Resume { .. }, Some(delta)) => delta.as_str(),
        (Route::Resume { .. }, None) => "",
        _ => fitted.text.as_str(),
    });
    let route_key = match &route {
        Route::Brief => "brief".to_string(),
        Route::BriefInstead(why) => format!("brief-instead:{why:?}"),
        Route::Resume { session, .. } => format!("resume:{}", session.as_deref().unwrap_or_default()),
    };
    let fingerprint = fingerprint_of(&[
        &VERSION.to_string(),
        &route_key,
        mode.key(),
        &limit.to_string(),
        to,
        &fitted.text,
        delta.as_deref().unwrap_or_default(),
        &choices.key(),
        &extras.recall.key(),
        &context.join("\u{1f}"),
    ]);
    Payload { version: VERSION, route, mode, to: to.to_string(), limit, markdown: fitted.text, delta, rows, recall: extras.recall.clone(), estimate, cut: fitted.cut, blocked, fingerprint }
}

/// A brief that was made without a card, with what it carried of what was written down. The file that holds its words is kept against that (`waiting::Waiting`), so that a record that is taken back
/// after the brief was written, and before the agent has read it, is not what the agent reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub markdown: String,
    pub recall: recall::Picked,
}

/// The brief of a hand-off that is made without a card, a new tab that begins from a session. What was written down for the work goes along as it does on a switch in place that nobody looked at first:
/// every rule and every note that applies (`recall::everything`), for nobody is asked and nothing can be left out. The two things that hold a card back hold this back too, and nothing is made in
/// their place: the records cannot be read (`RecordsUnread`), or do not fit whole (`RecordsCut`), for a rule that cannot be told, or is cut, is no rule. The words are the first try's of `prepare`.
pub fn brief_without_a_card(brief: &Brief, mode: HandoffMode, extras: Extras, keeper: &dyn recall::Keeper, ask: &recall::Ask, limit: usize) -> Result<Made, Blocked> {
    let written = recall::everything(keeper, ask).map_err(|unread| Blocked::RecordsUnread { why: unread.why })?;
    let extras = Extras { recall: written, ..extras };
    let fitted = brief.fitted(mode, &extras, limit);
    if extras.recall.section().is_some_and(|section| !fitted.text.contains(&section)) {
        return Err(Blocked::RecordsCut);
    }
    Ok(Made { markdown: fitted.text, recall: extras.recall })
}

/// FNV-1a of the fields, each followed by a byte that no text of ours has, so that where one field ends and the next begins is part of what is hashed.
fn fingerprint_of(fields: &[&str]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for field in fields {
        for byte in field.bytes().chain(std::iter::once(0xff)) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}
