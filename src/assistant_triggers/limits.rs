//! How much may run in the background, so that a trigger that is right, one that is wrong and ten that are many never cost more than a person said.
//!
//! Three levels, each a count of runs in the last 24 hours and of runs at once: the TRIGGER's own (`Quota`, which a person lowers), the ASSISTANT's over all of its triggers, and the PERSON's over all
//! of them. What counts is every run that may have asked a model (`Receipt::invoked`): one that was skipped, or that waits for a yes, asked none. What goes on at once is counted from the task layer as
//! well as from the receipts: an assistant's helpers and the Threads that its tasks started are tasks, and they take a place whoever asked for them.
//!
//! The day is a window that moves back from now (not a calendar day, which a clock that is put forward or into another zone would reset), and a receipt that is stamped later than now (the clock was put
//! back) counts as made now, so that a clock that jumps cannot hand out a new day's runs. All of it is asked inside the change that takes the place (`claim`), on the file as it is under the turn, so
//! that two workers at one moment cannot both take the last place.

use super::DAY;
use super::book::Book;
use super::record::{Receipt, Skip, Stage, Trigger, MOST_AT_ONCE};

/// The caps over all of an assistant's triggers and over all of a person's. A trigger's own are in its `Quota`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub assistant_per_day: u32,
    pub assistant_at_once: u32,
    pub person_per_day: u32,
    pub person_at_once: u32,
}

impl Default for Caps {
    fn default() -> Caps {
        Caps { assistant_per_day: 48, assistant_at_once: 3, person_per_day: 96, person_at_once: 6 }
    }
}

/// The tasks that are using a place now, from the task layer: the ones that this trigger made, the ones of its assistant (whoever asked for them), and all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Active {
    pub trigger: u32,
    pub assistant: u32,
    pub all: u32,
}

/// Why a wake is held back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// The last run of the trigger waits for a person's yes: what comes meanwhile is left, not piled up behind it.
    WaitsForYes,
    /// The trigger has as many runs going as it may.
    AtOnce { most: u32 },
    TriggerDay { most: u32 },
    AssistantDay { most: u32 },
    AssistantAtOnce { most: u32 },
    PersonDay { most: u32 },
    PersonAtOnce { most: u32 },
}

impl Held {
    /// What is written of the skip: the runs that are going are `Busy`, the counts that are used are a `Limit`.
    pub fn skip(self) -> Skip {
        match self {
            Held::WaitsForYes | Held::AtOnce { .. } => Skip::Busy,
            _ => Skip::Limit,
        }
    }

    pub fn words(self) -> String {
        match self {
            Held::WaitsForYes => "the last run is waiting for your yes".to_string(),
            Held::AtOnce { most } => format!("the last run is not over (this trigger runs {most} at a time)"),
            Held::TriggerDay { most } => format!("this trigger's {most} runs for the day are used"),
            Held::AssistantDay { most } => format!("this assistant's {most} background runs for the day are used"),
            Held::AssistantAtOnce { most } => format!("this assistant already has {most} background runs going"),
            Held::PersonDay { most } => format!("the {most} background runs for the day are used"),
            Held::PersonAtOnce { most } => format!("{most} background runs are going already"),
        }
    }

    /// Whether the wake is held back for a time that passes by itself (a run that ends, a day that moves on) and not by a person's answer.
    pub fn passes(self) -> bool {
        self != Held::WaitsForYes
    }
}

/// Whether a receipt counts in the last day: it may have asked a model, and it is not older than a day. One from the future (a clock that was put back) is as new as now.
fn recent(receipt: &&Receipt, now: i64) -> bool {
    receipt.invoked() && now.saturating_sub(receipt.at) < DAY
}

/// How many runs a trigger has made in the last day, for a screen as for a check.
pub fn runs_today(book: &Book, trigger: &Trigger, now: i64) -> u32 {
    book.receipts_of(&trigger.id).filter(|receipt| recent(receipt, now)).count() as u32
}

/// A task snapshot can predate another worker landing its claim. Running receipts
/// put a floor under that snapshot. Claims still in flight reserve additional places.
fn occupied(stages: impl Iterator<Item = Stage>, active: u32) -> u32 {
    let mut running = 0;
    let mut claimed = 0;
    for stage in stages {
        match stage {
            Stage::Claimed => claimed += 1,
            Stage::Running | Stage::NeedsYou => running += 1,
            _ => {}
        }
    }
    active.max(running).saturating_add(claimed)
}

/// How much of one limit is used: the runs of the last day and the most there may be, the runs that are going and the most at once. This counts RUNS; what the agents said a run cost is another number
/// (`status::Cost`), and the two are never told as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Used {
    pub today: u32,
    pub per_day: u32,
    pub going: u32,
    pub at_once: u32,
}

/// The three levels at once, as a person reads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub trigger: Used,
    pub assistant: Used,
    pub person: Used,
}

/// How much of each level is used, counted as `check` counts it, so that what a person reads is what holds a run back.
pub fn usage(book: &Book, trigger: &Trigger, active: &Active, caps: &Caps, now: i64) -> Usage {
    let mine: Vec<&Receipt> = book.receipts_of(&trigger.id).collect();
    let of_assistant = || book.receipts().iter().filter(|receipt| receipt.assistant == trigger.assistant);
    let going = mine.iter().filter(|receipt| matches!(receipt.stage, Stage::Claimed | Stage::Running | Stage::NeedsYou)).count() as u32;
    Usage {
        trigger: Used {
            today: mine.iter().filter(|receipt| recent(receipt, now)).count() as u32,
            per_day: trigger.quota.per_day.min(super::record::MOST_PER_DAY),
            going: going.max(active.trigger),
            at_once: trigger.quota.at_once.min(MOST_AT_ONCE),
        },
        assistant: Used {
            today: of_assistant().filter(|receipt| recent(receipt, now)).count() as u32,
            per_day: caps.assistant_per_day,
            going: occupied(of_assistant().map(|line| line.stage), active.assistant),
            at_once: caps.assistant_at_once,
        },
        person: Used {
            today: book.receipts().iter().filter(|receipt| recent(receipt, now)).count() as u32,
            per_day: caps.person_per_day,
            going: occupied(book.receipts().iter().map(|line| line.stage), active.all),
            at_once: caps.person_at_once,
        },
    }
}

/// Whether one more run of `trigger` may take a place now, on the book as it stands.
pub fn check(book: &Book, trigger: &Trigger, active: &Active, caps: &Caps, now: i64) -> Result<(), Held> {
    let mine: Vec<&Receipt> = book.receipts_of(&trigger.id).collect();
    if mine.iter().any(|receipt| matches!(receipt.stage, Stage::Waiting | Stage::NeedsYou)) {
        return Err(Held::WaitsForYes);
    }
    let going = mine.iter().filter(|receipt| matches!(receipt.stage, Stage::Claimed | Stage::Running | Stage::NeedsYou)).count() as u32;
    let at_once = trigger.quota.at_once.min(MOST_AT_ONCE);
    if going.max(active.trigger) >= at_once {
        return Err(Held::AtOnce { most: at_once });
    }
    let per_day = trigger.quota.per_day.min(super::record::MOST_PER_DAY);
    if mine.iter().filter(|receipt| recent(receipt, now)).count() as u32 >= per_day {
        return Err(Held::TriggerDay { most: per_day });
    }
    let of_assistant = || book.receipts().iter().filter(|receipt| receipt.assistant == trigger.assistant);
    if occupied(of_assistant().map(|line| line.stage), active.assistant) >= caps.assistant_at_once {
        return Err(Held::AssistantAtOnce { most: caps.assistant_at_once });
    }
    if of_assistant().filter(|receipt| recent(receipt, now)).count() as u32 >= caps.assistant_per_day {
        return Err(Held::AssistantDay { most: caps.assistant_per_day });
    }
    if occupied(book.receipts().iter().map(|line| line.stage), active.all) >= caps.person_at_once {
        return Err(Held::PersonAtOnce { most: caps.person_at_once });
    }
    if book.receipts().iter().filter(|receipt| recent(receipt, now)).count() as u32 >= caps.person_per_day {
        return Err(Held::PersonDay { most: caps.person_per_day });
    }
    Ok(())
}

#[test]
fn active_tasks_and_receipts_overlap_but_a_new_claim_takes_another_place() {
    let stages = [Stage::Running, Stage::NeedsYou, Stage::Waiting, Stage::Finished, Stage::Claimed];
    assert_eq!(occupied(stages.into_iter(), 0), 3);
    assert_eq!(occupied(stages.into_iter(), 2), 3);
    assert_eq!(occupied(stages.into_iter(), 4), 5);
}
