//! What a person has had written down that may go along when work is handed to another agent, and which of it goes along THIS time.
//!
//! Nothing is kept or written here. Whoever keeps what was decided (the person's rules, an assistant's memory) answers one read-only question through `Keeper`: which records apply to this Project and this
//! account. A build with no keeper has `Silent`, which has nothing to say, and then a hand-off is what it always was. Two kinds are told apart all the way from the keeper to the words that the next agent
//! reads: a CONSTRAINT is mandatory (it goes along with every hand-off that it applies to, and nothing that is pressed on the card can leave it out) and a MEMORY is optional (the person may leave it out of the
//! one hand-off that is being made, and of no other: what was left out is forgotten when that card goes).
//!
//! `pick` is the one place that chooses. The card and the switch both ask it, with what the keeper said and what the person left out, so what is shown is what is sent. A record that is not for this Project and
//! this account is never in its answer, whatever the keeper handed over: the keeper is asked and then not trusted. A record that is left out is in no word that the next agent reads, in the first try or in
//! any later one. Where the keeper cannot be read, or says something that is no record, nothing is carried and the hand-off is not made: a constraint that cannot be told is no constraint that holds.
//!
//! Whose records they are is not guessed either. A hand-off says which Thread its work comes from (`Ask::thread`); a keeper that keeps the records of more than one assistant of a Project binds them to the
//! assistant whose Thread that is (`Keeper::read_whose`), and the card says whose they are (`Picked::helper`). Work that is not the work of just one of them is told the records of none, and where that would
//! leave a rule untold the keeper says why instead of an empty list, and the hand-off is not made.
//!
//! Nothing here asks a model, a clock, a disk or a window.

use crate::assistants::id::{AssistantId, ProjectId};
use std::collections::BTreeSet;

/// The most records that go along with one hand-off, constraints and memories together. A keeper that has more that apply has said too much: nothing is dropped to make it fit, for what is dropped is
/// a record that the person was not shown to be dropped.
pub const MOST_RECORDS: usize = 8;

/// The most letters of one record, as the next agent reads it. A longer one is not cut (a cut rule is no rule); it is a fault of the keeper.
pub const MOST_LETTERS: usize = 400;

/// The most letters of the id of a record.
const MOST_ID: usize = 120;

/// An empty selection says nothing about whether records exist. Keep the same line when the person left every note out.
pub const NONE_RECORDED: &str = "No decisions are included in this hand-off. Do not infer any.\n";

/// How a record binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// Mandatory: told to every agent that is given the work where it applies, and not to be left out of one hand-off.
    Constraint,
    /// Optional: carried unless the person leaves it out of the hand-off that is being made.
    Memory,
}

impl Kind {
    /// The word of it that names controls and fills the fingerprint.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Constraint => "constraint",
            Kind::Memory => "memory",
        }
    }
}

/// Where a record applies: to one Project or to every one of the person's, to one account or to any. A record with neither is for everywhere, and that is for the keeper to mean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    pub project: Option<ProjectId>,
    /// The NAME of the account's folder, as `assistants::binding::Identity::account` says it; empty for the agent's own default account.
    pub account: Option<String>,
}

/// Where a hand-off is going: the Project of the folder that the work goes on in, the account that the next agent starts with, and the Thread that the work comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    /// None where the Project is not known: only a record of no Project applies then, and a Project is never guessed.
    pub project: Option<ProjectId>,
    /// The NAME of the account's folder, empty for the agent's own default account.
    pub account: String,
    /// The conversation that the work comes from, by the id that its agent knows it by, where the Thread has said it: what says whose work this is where a Project has more than one assistant of its own, for
    /// an assistant is tied to its conversations. None where the Thread has not said it yet, and then no assistant is guessed.
    pub thread: Option<String>,
}

impl Reach {
    fn applies(&self, ask: &Ask) -> bool {
        let project = self.project.as_ref().is_none_or(|own| ask.project.as_ref() == Some(own));
        let account = self.account.as_deref().is_none_or(|own| own == ask.account);
        project && account
    }
}

/// Where in a Thread a record was said, by what is there and not by a number that a later reading may count another way: the same four things as `chat_ui::thread_refs::passages::Anchor`, which the window
/// turns this into. The engine does not name the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub marks: Vec<u64>,
    pub nth: usize,
    pub of: usize,
    pub before: u64,
}

/// Whether the place a record came from could be found when the keeper last looked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Exact,
    /// The Thread or the passage is not there as it was said. The link is not offered; a press would open nothing and nobody else's Thread.
    Stale,
}

/// The Thread and the passage that a record came from: the agent by the key of its card and the session by the id that the agent knows it by, which is what the window finds a Thread by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub agent: String,
    pub session: String,
    /// What the Thread was called when the record was kept: words for the card, never for the brief.
    pub title: String,
    pub spot: Spot,
    pub link: Link,
}

/// One thing that was written down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// What names it in the keeper, for as long as it is there.
    pub id: String,
    /// A number that is another one whenever the record is changed: a card that was made from an older one is not what is sent.
    pub revision: u64,
    pub kind: Kind,
    pub text: String,
    pub reach: Reach,
    /// None where nobody said where it came from (written by hand).
    pub origin: Option<Origin>,
}

/// Why what a keeper keeps could not be used: said to the person on the card, in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub why: String,
}

/// The assistant that the records were bound to where a keeper bound them to one, because the Project has more than one of its own and the Thread that the work comes from is this one's: what the card says of
/// whose they are. It is only plain words, so that the card and the fingerprint hold nothing but what a person can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Helper {
    pub name: String,
    /// What it is for, in the few words that its person gave it; empty where they gave none.
    pub role: String,
}

/// Whoever keeps records, asked and never written to from here.
pub trait Keeper: Send + Sync {
    /// The records that apply to `ask`. A keeper that has none, or none for this place, says an empty list; one that cannot say, says why.
    fn read(&self, ask: &Ask) -> Result<Vec<Record>, Unread>;

    /// The same read, and the assistant that the records were bound to where the keeper bound them to one: the two are said together, so that the records and whose they are are of one moment. A keeper
    /// that binds nothing to an assistant says none, and that is what every keeper does that has not said otherwise.
    fn read_whose(&self, ask: &Ask) -> (Result<Vec<Record>, Unread>, Option<Helper>) {
        (self.read(ask), None)
    }

    /// What `owner`, an assistant, may offer to hand over with a task that it gives to another agent, for the Project of `ask`: its own records and no other assistant's, whoever else the Project has. It
    /// is what a person may CHOOSE from for that one task and is never told without a choice; where nothing was chosen no record goes. A keeper that keeps nothing of an assistant's own, or has not
    /// said otherwise, offers none, and that is what every keeper does that has not said otherwise.
    fn read_of(&self, _owner: &AssistantId, _ask: &Ask) -> Result<Vec<Record>, Unread> {
        Ok(Vec::new())
    }
}

/// The keeper of a build that has none: nothing was written down, and nothing is guessed.
pub struct Silent;

impl Keeper for Silent {
    fn read(&self, _: &Ask) -> Result<Vec<Record>, Unread> {
        Ok(Vec::new())
    }
}

/// A record as the card lists it and the brief carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The record as it will be read: its words are redacted, whole and on one line.
    pub record: Record,
    /// Whether it goes along: always for a constraint, and for a memory unless the person left it out of this hand-off.
    pub carried: bool,
}

/// What `pick` chose: every record that applies, constraints first and each kind by id, and which of them go along; or why none can.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    rows: Vec<Row>,
    unread: Option<Unread>,
    /// The assistant that the records were bound to, where the keeper bound them to one: the card says whose they are, and says that none is written down for it where no row stands.
    helper: Option<Helper>,
}

/// Why no rule and no note goes along, where none does and the keeper could be read. The card says it in words of its own, for a card with nothing under the parts would not say whether the records were
/// looked at; the brief says it by carrying none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Absent {
    /// Nothing that applies to this work was written down.
    NotWritten,
    /// Notes were written down and the person left every one of them out of this hand-off. There is no rule among them: a rule is never left out.
    LeftOut,
}

/// The words of a record on one line: control characters are not words, and a line break is a space, so that a record can never begin a heading of the brief or end the list that it stands in.
fn one_line(text: &str) -> String {
    let clean = crate::report::redact(text);
    clean.split_whitespace().map(|word| word.chars().filter(|ch| !ch.is_control()).collect::<String>()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Whether `text` is carried whole: on the one line that it is told on it is no longer than `MOST_LETTERS` letters. A keeper that takes words in asks this before it keeps them, so that what it keeps
/// is never what `pick` refuses, and never what it must leave out to keep a hand-off going.
pub fn fits(text: &str) -> bool {
    one_line(text).chars().count() <= MOST_LETTERS
}

/// What is wrong with the records that apply, in words, where something is: the keeper is held to what it promised, and nothing is mended in its place.
fn fault_of(applying: &[Record]) -> Option<String> {
    if applying.len() > MOST_RECORDS {
        return Some(format!("{} records apply and at most {MOST_RECORDS} can go along", applying.len()));
    }
    let mut seen = BTreeSet::new();
    for record in applying {
        let id = record.id.trim();
        if id.is_empty() || id.chars().count() > MOST_ID {
            return Some("a record has no usable name".to_string());
        }
        if !seen.insert(id) {
            return Some("two records have the same name".to_string());
        }
        if record.text.is_empty() {
            return Some("a record has no words".to_string());
        }
        if record.text.chars().count() > MOST_LETTERS {
            return Some(format!("a record is longer than {MOST_LETTERS} letters, and it is not cut"));
        }
    }
    None
}

/// The records of `read` that apply to `ask`, and which of them go along when the person has left out the memories named in `left`. A constraint named in `left` is not left out: what is in `left` is a
/// choice about optional records, and a mandatory one cannot be among them (a stale choice, or a press on a row that has none to press).
pub fn pick(read: Result<Vec<Record>, Unread>, ask: &Ask, left: &BTreeSet<String>) -> Picked {
    let records = match read {
        Ok(records) => records,
        Err(unread) => return Picked { rows: Vec::new(), unread: Some(unread), helper: None },
    };
    let mut applying: Vec<Record> = records
        .into_iter()
        .filter(|record| record.reach.applies(ask))
        .map(|record| Record { text: one_line(&record.text), ..record })
        .collect();
    if let Some(why) = fault_of(&applying) {
        return Picked { rows: Vec::new(), unread: Some(Unread { why }), helper: None };
    }
    applying.sort_by(|one, other| (one.kind, &one.id).cmp(&(other.kind, &other.id)));
    let rows = applying
        .into_iter()
        .map(|record| {
            let carried = record.kind == Kind::Constraint || !left.contains(&record.id);
            Row { record, carried }
        })
        .collect();
    Picked { rows, unread: None, helper: None }
}

/// What `pick` chooses from what `keeper` says of `ask` now, with the assistant that the records were bound to (`Keeper::read_whose`). The card, the switch and a file that is made again later all ask this and
/// not `pick` with a read of their own, so that whose the records are is told the same way at the look and at the go, and a different one is a different card.
pub fn pick_from(keeper: &dyn Keeper, ask: &Ask, left: &BTreeSet<String>) -> Picked {
    let (read, helper) = keeper.read_whose(ask);
    let picked = pick(read, ask, left);
    if picked.unread.is_some() { picked } else { Picked { helper, ..picked } }
}

/// Every record that applies to `ask`, all of them going along: for a hand-off that shows no card, where nothing can be left out and nobody is asked, as a switch in place that was not looked at first
/// carries them (`pick_from` with nothing left out). Err where the keeper cannot be read or breaks its promise: such a hand-off is held back then, as the card holds a switch back, for it is not known which
/// rule is among what cannot be read.
pub fn everything(keeper: &dyn Keeper, ask: &Ask) -> Result<Picked, Unread> {
    let picked = pick_from(keeper, ask, &BTreeSet::new());
    match picked.unread() {
        Some(unread) => Err(unread.clone()),
        None => Ok(picked),
    }
}

impl Picked {
    /// Every record that applies, in the order that the card lists them.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Why nothing can be carried, where the keeper could not be read.
    pub fn unread(&self) -> Option<&Unread> {
        self.unread.as_ref()
    }

    /// The assistant that the records are for, where the keeper bound them to one (a Project with more than one assistant of its own, and a Thread that is one's).
    pub fn helper(&self) -> Option<&Helper> {
        self.helper.as_ref()
    }

    /// Why nothing that was written down goes along, where nothing does: none where a rule or a note goes along, and none where the keeper could not be read (the card holds the switch back and says why).
    /// Where this says something, no brief carries a record: the full brief says `NONE_RECORDED` in the place of its decisions, and the leaner ones have no place for them.
    pub fn absent(&self) -> Option<Absent> {
        if self.unread.is_some() || self.rows.iter().any(|row| row.carried) {
            return None;
        }
        Some(if self.rows.is_empty() { Absent::NotWritten } else { Absent::LeftOut })
    }

    /// The words that go into the brief: constraints and memories apart, each a line, and nothing of where they came from. None where nothing goes along.
    pub fn section(&self) -> Option<String> {
        let carried = |kind: Kind| self.rows.iter().filter(move |row| row.carried && row.record.kind == kind).map(|row| row.record.text.as_str()).collect::<Vec<_>>();
        let (rules, notes) = (carried(Kind::Constraint), carried(Kind::Memory));
        if rules.is_empty() && notes.is_empty() {
            return None;
        }
        let mut out = String::new();
        if !rules.is_empty() {
            out.push_str("Rules that must be kept:\n\n");
            for text in &rules {
                out.push_str(&format!("- {text}\n"));
            }
        }
        if !notes.is_empty() {
            if !rules.is_empty() {
                out.push('\n');
            }
            out.push_str("Decisions that were written down for this work:\n\n");
            for text in &notes {
                out.push_str(&format!("- {text}\n"));
            }
        }
        Some(out)
    }

    /// What of this goes along when the keeper says `now`: each record that went along and still does, as it is now (its words, its kind), and none that went along no longer. A record that is new
    /// is not among them: what a person was shown go along is the most that is said, however much was written down since.
    pub(super) fn kept_in(&self, now: &Picked) -> Picked {
        let mut rows: Vec<Row> = self.rows.iter().filter(|row| row.carried).filter_map(|row| now.rows.iter().find(|one| one.carried && one.record.id == row.record.id)).cloned().collect();
        rows.sort_by(|one, other| (one.record.kind, &one.record.id).cmp(&(other.record.kind, &other.record.id)));
        Picked { rows, unread: None, helper: self.helper.clone() }
    }

    /// What a later look at the records is held against: which, at which revision, of which kind, whether they go along and whether their source can be followed, and, where they were bound to an assistant,
    /// whose they are (a card made for one assistant is not the card of another). The words are in the brief, which the fingerprint covers as well.
    pub fn key(&self) -> String {
        if let Some(unread) = &self.unread {
            return format!("unread:{}", unread.why);
        }
        let link = |record: &Record| match record.origin.as_ref().map(|origin| origin.link) {
            None => "none",
            Some(Link::Exact) => "exact",
            Some(Link::Stale) => "stale",
        };
        let rows = self
            .rows
            .iter()
            .map(|row| format!("{}@{}:{}:{}:{}", row.record.id, row.record.revision, row.record.kind.key(), if row.carried { "in" } else { "out" }, link(&row.record)))
            .collect::<Vec<_>>()
            .join(",");
        match &self.helper {
            Some(helper) => format!("for:{}/{}|{rows}", helper.name, helper.role),
            None => rows,
        }
    }
}

/// What a returning agent is told, with `section` added: the words that it already had, or where it has none the line that says nothing else happened. A returning agent keeps what it saw when it left, so a
/// rule that was written down since is told to it again here, and the preview says that it is.
pub fn add_to_delta(delta: Option<String>, section: Option<&str>) -> Option<String> {
    match (delta, section) {
        (delta, None) => delta,
        (Some(delta), Some(section)) => Some(format!("{}\n\n## Decisions\n\n{section}", delta.trim_end())),
        (None, Some(section)) => Some(format!(
            "# Handoff brief: since you were last here\n\nNothing else happened in the work after you left it. What was written down for it is below.\n\n## Decisions\n\n{section}"
        )),
    }
}
