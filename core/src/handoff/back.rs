//! The return trip: a Thread that goes back to an agent that was in it before.
//!
//! A switch of agent used to begin a new session of the agent every time, as if it had never been in the Thread: an agent that came back read, as news, what it had done itself, and its own
//! session, which has all of it, was left unopened. The Thread now keeps a `Visit` of each stay of an agent in it: the session the agent had, how many rows of the Thread it had seen when it
//! left, the last of those rows (by which the rows are told to be where it left them), the files its stay changed, and when it left. When the Thread goes back to that agent, `start_for`
//! says whether its own session is opened again, and what it is then told is only the rows it has not seen (`delta_markdown`), with the files that the others changed meanwhile; or, with
//! the reason, a new session and the whole brief, which is what a switch always did. The notes that stand between the rows say which of the two it was (`back_note`, `fresh_note`).
//!
//! Nothing here reads a clock, a disk or a window: the window hands in what it knows (the card, the files, the time) and begins what this says.

use super::{Brief, Level, Origin, View, Where, carried_from, cut, files_of_standing_turns, fit, numbered, push_left, split_pointer};
use crate::chat::Item;
use serde::{Deserialize, Serialize};

/// How many stays a Thread keeps in all: the oldest go first. A Thread that went back and forth that many times was not made by hand.
pub const MOST_VISITS: usize = 24;
/// How many files one stay keeps: what a brief names at most (`MOST_TOUCHED`).
const MOST_FILES: usize = 200;
/// How many letters of a row are kept to tell it again (`tail_of`).
const TAIL_LETTERS: usize = 48;

// ---- what the Thread keeps of a stay -------------------------------------------------------------------------------------

/// One stay of an agent in a Thread: what it takes to open its session again and to tell it what it has not seen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    /// The agent, as its card names it (`Claude Code`).
    pub agent: String,
    /// The session it had, by the id it knows it by. None where it never said one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// How many rows of the Thread stood before its stay began.
    #[serde(default)]
    pub from: usize,
    /// How many rows of the Thread it had seen when it left: the rows from there on are what it has not seen.
    #[serde(default)]
    pub seen: usize,
    /// The last row it had seen (`tail_of`): rows that moved, or that a cap of the file cut, no longer say it where `seen` is.
    #[serde(default)]
    pub tail: String,
    /// The files that its stay changed, as a brief names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touched: Vec<String>,
    /// When it left, in seconds since the Unix epoch.
    #[serde(default)]
    pub at: i64,
    /// Its agent was asked to open this session and did not: it is not asked again, and the record keeps the id all the same.
    #[serde(default, skip_serializing_if = "is_false")]
    pub refused: bool,
}

fn is_false(flag: &bool) -> bool {
    !*flag
}

/// The stays of a Thread, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Visits(Vec<Visit>);

impl Visits {
    /// A record read back from a file, or from another pane: a stay that no agent can be told by (no agent, no row seen, an id that is none) is left out, and the caps hold.
    pub fn from_saved(list: Vec<Visit>) -> Visits {
        let mut kept: Vec<Visit> = Vec::new();
        for mut visit in list {
            visit.agent = visit.agent.trim().to_string();
            if visit.agent.is_empty() || visit.seen == 0 || visit.from > visit.seen {
                continue;
            }
            visit.session = visit.session.filter(|id| crate::sessions::valid_session_id(id) && id.len() <= 200);
            visit.touched.truncate(MOST_FILES);
            kept.push(visit);
        }
        let over = kept.len().saturating_sub(MOST_VISITS);
        kept.drain(..over);
        Visits(kept)
    }

    pub fn as_slice(&self) -> &[Visit] {
        &self.0
    }

    /// A stay ends: it is put at the end of the record. An agent that was in the Thread before keeps its earlier stays, so that the id of an older session stays on the record
    /// when a newer one is made.
    pub fn leave(&mut self, visit: Visit) {
        self.0.retain(|held| !(held.agent == visit.agent && held.session == visit.session && held.seen == visit.seen));
        self.0.push(visit);
        let over = self.0.len().saturating_sub(MOST_VISITS);
        self.0.drain(..over);
    }

    /// The stays of `agent`, the latest first, one for each session.
    pub fn of(&self, agent: &str) -> Vec<&Visit> {
        let mut stays: Vec<&Visit> = Vec::new();
        for visit in self.0.iter().rev().filter(|visit| visit.agent == agent) {
            if visit.session.is_some() && stays.iter().any(|held| held.session == visit.session) {
                continue;
            }
            stays.push(visit);
        }
        stays
    }

    /// The session of `agent` did not open when it was asked for: it is not asked for again.
    pub fn refuse(&mut self, agent: &str, session: &str) {
        for visit in self.0.iter_mut().filter(|visit| visit.agent == agent && visit.session.as_deref() == Some(session)) {
            visit.refused = true;
        }
    }

    /// The files that the stays after the first `seen` rows changed, in the order they were first changed, each once: what the other agents did to the folder while the one that
    /// saw the Thread up to `seen` was away.
    pub fn touched_since(&self, seen: usize) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for visit in self.0.iter().filter(|visit| visit.from >= seen) {
            for file in &visit.touched {
                if !files.contains(file) {
                    files.push(file.clone());
                }
            }
        }
        files
    }
}

/// A row of the Thread in a few words, to tell later that it is the row that stood there: its kind and its first letters.
pub fn tail_of(item: &Item) -> String {
    let (kind, text) = match item {
        Item::User { text, .. } => ("u", text.as_str()),
        Item::Said(text) => ("s", text.as_str()),
        Item::Note { text, .. } => ("n", text.as_str()),
        Item::Footer { words, .. } => ("f", words.as_str()),
        Item::Undone { words, .. } => ("x", words.as_str()),
        Item::Checkpoint { .. } => ("c", ""),
        _ => ("?", ""),
    };
    format!("{kind}:{}", text.chars().take(TAIL_LETTERS).collect::<String>())
}

/// Whether the rows are still as `visit` left them: the row that stands last among the ones it saw is the one it saw last.
pub fn rows_match(items: &[Item], visit: &Visit) -> bool {
    visit.seen >= 1 && items.get(visit.seen - 1).is_some_and(|row| tail_of(row) == visit.tail)
}

/// The stay of the agent that the rows of the Thread end with, as it leaves: `items` are all the rows of its pane, and `kept_from` says which of them go on to the next one
/// (`chat_restart::Seed::from`: the place that each kept row had). None where the agent said nothing in its stay (it has no session worth going back to), or nothing goes on.
pub fn departure(agent: &str, session: Option<&str>, items: &[Item], kept_from: &[usize], now: i64) -> Option<Visit> {
    let last = *kept_from.last()?;
    // The stay began after the last note of a switch: a Thread that never switched is one stay from its first row.
    let stay_at = items.iter().rposition(|item| matches!(item, Item::Note { text, bad: false } if super::is_seam(text))).map_or(0, |at| at + 1);
    let stay = items.get(stay_at..)?;
    if !stay.iter().any(|row| matches!(row, Item::Footer { .. } | Item::Said(_))) {
        return None;
    }
    let mut touched = files_of_standing_turns(stay);
    touched.truncate(MOST_FILES);
    Some(Visit {
        agent: agent.trim().to_string(),
        session: session.map(str::trim).filter(|id| crate::sessions::valid_session_id(id) && id.len() <= 200).map(str::to_string),
        from: kept_from.iter().take_while(|&&at| at < stay_at).count(),
        seen: kept_from.len(),
        tail: tail_of(items.get(last)?),
        touched,
        at: now,
        refused: false,
    })
}

// ---- what to start ------------------------------------------------------------------------------------------------------

/// Why the session of a stay is not opened again, in the order that the Thread looks at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The card of the agent says that its adapter cannot open a session that it had.
    CannotLoad,
    /// The agent never said which session it had.
    NoSession,
    /// It was asked to open it and did not.
    Refused,
    /// The file that holds the session is not there any more.
    FileGone,
    /// The rows of the Thread are not where the agent left them: what it has not seen cannot be told from them.
    RowsMoved,
}

impl Why {
    /// The words of a note that a new session is begun for this reason, as the Thread keeps them (`fresh_note`).
    pub fn words(self) -> &'static str {
        match self {
            Why::CannotLoad => "it cannot open an old one",
            Why::NoSession | Why::Refused | Why::FileGone | Why::RowsMoved => "the old one could not be opened",
        }
    }

    /// Every set of words that `words` says: the notes that `read_note` knows.
    const ALL_WORDS: [&'static str; 2] = ["it cannot open an old one", "the old one could not be opened"];
}

/// Whether the session of a stay is opened again, and if not, why: the one question, over what the Thread knows, with nothing looked up (a table can hold it).
pub fn why_not(can_load: bool, id_known: bool, refused: bool, file_there: bool, rows_there: bool) -> Option<Why> {
    if !can_load {
        Some(Why::CannotLoad)
    } else if !id_known {
        Some(Why::NoSession)
    } else if refused {
        Some(Why::Refused)
    } else if !file_there {
        Some(Why::FileGone)
    } else if !rows_there {
        Some(Why::RowsMoved)
    } else {
        None
    }
}

/// How a switch to an agent begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// The agent was never in this Thread: a new session and the whole brief, as a switch always did, with the note that it always had.
    First,
    /// The agent's own session of this stay is opened again, and it is told what it has not seen.
    Back(Visit),
    /// The agent was in this Thread and its session cannot be opened again: a new session and the whole brief, with a note that says why.
    Fresh(Why),
}

impl Start {
    /// The quiet note that the switch puts in the Thread, where it says more than `Continued with`: none for an agent that was never there.
    pub fn note(&self, agent: &str, now: i64, offset: i64) -> Option<String> {
        match self {
            Start::First => None,
            Start::Back(visit) => Some(back_note(agent, &clock_words(visit.at, now, offset))),
            Start::Fresh(why) => Some(fresh_note(agent, *why)),
        }
    }
}

/// What to start for `agent`: the latest of its stays whose session can be opened again, else the new session, with the reason that the latest stay gives. `file_there` says whether
/// the file of a session is on the disk, and `rows_there` whether the rows are as a stay left them.
pub fn start_for(agent: &str, visits: &Visits, can_load: bool, file_there: impl Fn(&str) -> bool, rows_there: impl Fn(&Visit) -> bool) -> Start {
    let mut first_why = None;
    for visit in visits.of(agent) {
        let session = visit.session.as_deref();
        let why = why_not(can_load, session.is_some(), visit.refused, session.is_none_or(&file_there), rows_there(visit));
        match why {
            None => return Start::Back(visit.clone()),
            Some(why) => {
                first_why.get_or_insert(why);
            }
        }
    }
    first_why.map_or(Start::First, Start::Fresh)
}

/// What a switch to an agent begins with, and what the agent is told when it begins in its own session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub start: Start,
    /// The brief of what the agent has not seen (`delta_markdown`), where it goes back to its own session and something happened in the work since it left. None where nothing did, which needs no word to the agent.
    pub delta: Option<String>,
}

/// The whole of what the Thread decides for a switch to `agent`: the start (`start_for`), and where that is the agent's own session, the brief of the rows that it has not seen with the files that the
/// stays in between changed (`brief_of`, which the window gives the origin and the limit of: it is asked only for a return). `rows` are the rows of the Thread as the switch carries them.
pub fn plan_for(
    agent: &str,
    visits: &Visits,
    rows: &[Item],
    can_load: bool,
    file_there: impl Fn(&str) -> bool,
    brief_of: impl FnOnce(&[Item], &[String]) -> Option<String>,
) -> Plan {
    let start = start_for(agent, visits, can_load, file_there, |visit| rows_match(rows, visit));
    let delta = match &start {
        Start::Back(visit) => brief_of(&unseen(rows, visit.seen), &visits.touched_since(visit.seen)),
        Start::First | Start::Fresh(_) => None,
    };
    Plan { start, delta }
}

/// Whether the agent that was asked to begin in the session `asked` began in it: it said the same session in its first words. A session that is another, or none, is a new one, and the old
/// one was not opened.
pub fn came_back(asked: &str, said: Option<&str>) -> bool {
    said.is_some_and(|said| said == asked)
}

/// Whether the line that starts an agent drives it by the agent's own rpc words (omp's `--mode rpc`, `--omp-rpc`): such an agent has no session to go back to by an id of ours.
pub fn speaks_own_rpc(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().map(|word| word.trim_matches('"')).collect();
    words.contains(&"--omp-rpc") || words.windows(2).any(|pair| pair[0] == "--mode" && pair[1].starts_with("rpc"))
}

// ---- the notes ----------------------------------------------------------------------------------------------------------

/// How the note of a return begins and goes on: `Back in Claude Code's session of 14:10`.
const BACK_IN: &str = "Back in ";
const SESSION_OF: &str = "'s session of ";
/// How the note of a new session begins: `A new session of Claude Code: the old one could not be opened`.
const NEW_SESSION_OF: &str = "A new session of ";

/// The note of a switch that opens the agent's own session again, with the time that the session was left at (`clock_words`).
pub fn back_note(agent: &str, clock: &str) -> String {
    format!("{BACK_IN}{agent}{SESSION_OF}{clock}")
}

/// The note of a switch that began a new session of an agent that was in the Thread, with why.
pub fn fresh_note(agent: &str, why: Why) -> String {
    format!("{NEW_SESSION_OF}{agent}: {}", why.words())
}

/// A note of a switch that went back to an agent, read back out of its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note<'a> {
    Back { agent: &'a str, clock: &'a str },
    Fresh { agent: &'a str, why: &'a str },
}

/// What a note says, when it is one that `back_note` or `fresh_note` made: every word of the form has to be there, in order, or it is none.
pub fn read_note(text: &str) -> Option<Note<'_>> {
    if let Some(rest) = text.strip_prefix(BACK_IN) {
        let (agent, clock) = rest.rsplit_once(SESSION_OF)?;
        return (!agent.trim().is_empty() && !agent.contains('\n') && is_clock(clock)).then_some(Note::Back { agent, clock });
    }
    let rest = text.strip_prefix(NEW_SESSION_OF)?;
    let (agent, why) = rest.split_once(": ")?;
    (!agent.trim().is_empty() && !agent.contains('\n') && Why::ALL_WORDS.contains(&why)).then_some(Note::Fresh { agent, why })
}

/// Whether a note is one of a return.
pub fn is_note(text: &str) -> bool {
    read_note(text).is_some()
}

/// Whether `text` is a time as `clock_words` writes it: `14:10`, or `2026-12-12 14:10` for another day.
fn is_clock(text: &str) -> bool {
    let digits = |part: &str, len: usize| part.len() == len && part.bytes().all(|byte| byte.is_ascii_digit());
    let time = |part: &str| part.split_once(':').is_some_and(|(hours, minutes)| digits(hours, 2) && digits(minutes, 2));
    match text.split_once(' ') {
        None => time(text),
        Some((date, hour)) => {
            let mut parts = date.split('-');
            matches!((parts.next(), parts.next(), parts.next(), parts.next()), (Some(year), Some(month), Some(day), None) if digits(year, 4) && digits(month, 2) && digits(day, 2)) && time(hour)
        }
    }
}

/// The time of day at `at` (seconds since the Unix epoch) on a clock that is `offset` seconds ahead of UTC: `14:10` for a time of the day of `now`, `2026-12-12 14:10` for any other
/// day, so that a session of last week is not taken for one of this morning.
pub fn clock_words(at: i64, now: i64, offset: i64) -> String {
    const DAY: i64 = 86_400;
    let (day, second) = ((at + offset).div_euclid(DAY), (at + offset).rem_euclid(DAY));
    let time = format!("{:02}:{:02}", second / 3600, second % 3600 / 60);
    if day == (now + offset).div_euclid(DAY) {
        return time;
    }
    // The civil date of a day number: the days are counted from 1970-01-01, and the years from the first of March so that the leap day is the last of one.
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day_of_month = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day_of_month:02} {time}")
}

// ---- what the agent is told ---------------------------------------------------------------------------------------------

/// The rows that an agent that left after `seen` of them has not seen: what was said and done since, without what only marks a hand-over (the notes of a switch, and the pointer
/// that began a stay, which says what the agent that went on was told). The words that went with a pointer are the person's own and stay.
pub fn unseen(items: &[Item], seen: usize) -> Vec<Item> {
    let Some(rows) = items.get(seen..) else { return Vec::new() };
    rows.iter()
        .filter_map(|row| match row {
            Item::Note { text, bad: false } if super::is_seam(text) => None,
            Item::User { text, queued: false, files } => {
                // The pointer that went with the person's first words is cut off and the words stay; a pointer that went alone is no news at all.
                let words = match split_pointer(text) {
                    Some((_, words)) => words,
                    None if carried_from(text).is_some() => return None,
                    None => crate::chat_restart::displayed_user_text(text),
                };
                Some(Item::User { text: words.to_string(), queued: false, files: files.clone() })
            }
            other => Some(other.clone()),
        })
        .collect()
}

/// The brief of what an agent that is gone back to has not seen, in at most `limit` characters: what was asked since, the files that were changed (`touched` are the ones that the stays
/// in between named, and the calls among the rows add their own), the plan and where it stopped. None where nothing at all happened since, which needs no word to the agent.
/// `origin` is the agent that had the Thread last.
pub fn delta_markdown(origin: Origin, unseen: &[Item], touched: &[String], reads_threads: bool, limit: usize) -> Option<String> {
    let brief = Brief::from(&View { origin, items: unseen, changed: touched });
    if brief.asks == 0 && brief.last.is_empty() && brief.touched.is_empty() && brief.plan.is_empty() {
        return None;
    }
    Some(fit(limit, |level| render(&brief, level, reads_threads)))
}

fn render(brief: &Brief, level: &Level, reads_threads: bool) -> String {
    let mut left: Vec<String> = Vec::new();
    let mut out = String::from("# Handoff brief: since you were last here\n\n");
    out.push_str(&format!(
        "You are going on with work that you had a session in before. That session is open again, so what you did in it is yours, and this says only what happened in the work after you left it, while {} had it. It is a brief and not a transcript: look at the files yourself before you rely on it.\n\n",
        brief.origin.product
    ));
    out.push_str(&format!("- Folder: {}\n", brief.origin.folder));
    if let Some(branch) = &brief.origin.branch {
        out.push_str(&format!("- Branch: {branch}\n"));
    }
    match &brief.origin.session {
        Some(session) => out.push_str(&format!("- Came from: {}, session {session}\n", brief.origin.product)),
        None => out.push_str(&format!("- Came from: {}\n", brief.origin.product)),
    }
    out.push_str("\n## What was asked since\n\n");
    if brief.asked.is_empty() {
        out.push_str("Nothing was asked.\n");
    } else {
        let later: Vec<&String> = brief.asked.iter().skip(1).collect();
        let shown = later.len().min(level.tail);
        let between = brief.asks - 1 - shown;
        let (first, first_cut) = cut(&brief.asked[0], level.goal);
        out.push_str(&numbered(1, &first));
        out.push('\n');
        if first_cut {
            left.push("the first message since was cut".to_string());
        }
        if between > 0 {
            out.push_str(&format!("({} in between left out)\n", super::count(between, "message", "messages")));
            left.push(format!("{between} of the person's {} messages since", brief.asks));
        }
        let mut cut_any = false;
        for (at, ask) in later.iter().skip(later.len() - shown).enumerate() {
            let (words, was_cut) = cut(ask, level.ask);
            cut_any |= was_cut;
            out.push_str(&numbered(brief.asks - shown + at + 1, &words));
            out.push('\n');
        }
        if cut_any {
            left.push("some messages were cut".to_string());
        }
    }
    brief.push_files(&mut out, level, &mut left);
    if !brief.plan.is_empty() {
        brief.push_plan(&mut out, level, &mut left);
    }
    brief.push_last(&mut out, level, &mut left);
    push_left(&mut out, &left, &[], &brief.origin, reads_threads);
    out
}

/// The first message of an agent that is gone back to: the words of the pointer of a switch (`first_prompt`, which `carried_from` reads back, so that the Thread shows it as the small
/// card that a hop is), with what the brief is: only what happened since the agent was last in the work.
pub fn first_prompt_back(from: &str, folder: &str, brief: Where) -> String {
    let lead = format!("You are continuing work that was started in {from}, in {folder}.");
    let care = "It is a brief and not a transcript, so look at the files yourself before you rely on it. Then carry on from where it stopped.";
    match brief {
        Where::File(path) => format!(
            "{lead} Read the handoff brief at {} first: it says what was asked, what was done in the work since you were last in it, which files were touched, the plan and where it stopped. {care}",
            path.display()
        ),
        Where::Inline(text) => format!(
            "{lead} The handoff brief follows: it says what was asked and what was done in the work since you were last in it, which files were touched, the plan and where it stopped. {care}\n\n{text}"
        ),
    }
}
