//! What the rail's card says of the runs of the schedules: the entry on the pill that stands for the runs of a computer,
//! and a row for each run that is news. The card is drawn in `rail_ui`; what its words are, and how tall it is, is
//! decided here, without a window.

use crate::rail::{self, Agent, Look};
use crate::runs::{self, Item, Run, Seat, Status};
use crate::elapsed::{ago, took_secs};

/// The number the entry has where an agent's pane number would be. No pane has it, and it is below the entry of a
/// computer that cannot be reached (`rail::UNREACHABLE`).
pub const ENTRY: u32 = rail::UNREACHABLE - 1;

/// How many runs the card lists: the rest are said in a line, and go with "Mark all read".
pub const MOST_ROWS: usize = 5;
/// How tall a row is, and the gap between two.
pub const ROW: f64 = 60.0;
pub const ROW_GAP: f64 = 8.0;
/// The line that says how many runs are not listed.
pub const MORE: f64 = 18.0;

/// A run that is news, as the card shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The computer whose history it is in (`None` for this Mac).
    pub machine: Option<String>,
    pub run: u64,
    /// What the schedule is called.
    pub title: String,
    pub status: Status,
    /// The reason, in a line: what the run said, else what the status means.
    pub reason: String,
    /// When it became news and how long it took, in a line: `3m ago, took 1m`.
    pub when: String,
    /// Its panes, for opening the run.
    pub seats: Vec<Seat>,
}

/// The line of what the run said, or what it comes to when it said nothing.
fn reason_of(status: Status, note: Option<&str>) -> String {
    if let Some(line) = note.and_then(|note| note.lines().map(str::trim).find(|line| !line.is_empty())) {
        return line.to_string();
    }
    match status {
        Status::Done => tr!("It finished"),
        Status::Failed => tr!("It did not finish"),
        Status::TimedOut => tr!("It was still going at its time limit"),
        Status::NeedsYou => tr!("It waits for your answer"),
        Status::Running | Status::Skipped | Status::Quiet => "",
    }
    .to_string()
}

impl Row {
    pub fn of(machine: Option<&str>, item: &Item, now: i64) -> Row {
        let when = match item.finished {
            // The end of a run that a start of the server ended is when the server was found stopped: it says when that was, and no time that the run took.
            Some(end) if item.end_unknown() => ago(now - end),
            Some(end) => tr_f!("{ago}, took {took}", ago = ago(now - end), took = took_secs(end - item.started)),
            None => tr_f!("asked {ago}", ago = ago(now - item.started)),
        };
        Row {
            machine: machine.map(str::to_string),
            run: item.run,
            title: item.schedule.clone(),
            status: item.status,
            reason: reason_of(item.status, item.note.as_deref()),
            when,
            seats: item.seats.clone(),
        }
    }

    /// What the chip of the row says: the one word of the run (`schedule_words::ending_word`). A run that is news was not skipped for being missed, so the word is never `Missed`.
    pub fn chip(&self) -> &'static str {
        crate::schedule_words::ending_word(self.status.ending(false))
    }

    /// How the rail shows it: a question is the most pressing, then what did not end well, then what did.
    pub fn look(&self) -> Look {
        match self.status {
            Status::NeedsYou => Look::Waiting,
            Status::Failed | Status::TimedOut => Look::Error,
            Status::Done => Look::Done,
            Status::Running | Status::Skipped => Look::Working,
            Status::Quiet => Look::Idle,
        }
    }

    /// A run that waits on an answer is news until it is answered: it is opened, and not marked read.
    pub fn can_be_read(&self) -> bool {
        self.status != Status::NeedsYou
    }
}

/// The rows of the runs that are news on one computer, the newest first.
pub fn rows(machine: Option<&str>, news: &[Run], now: i64) -> Vec<Row> {
    runs::inbox(news).iter().map(|item| Row::of(machine, item, now)).collect()
}

/// What the rows come to, in a few words: `1 needs you, 2 failed, 3 done`.
pub fn summary(rows: &[Row]) -> String {
    let count = |look: Look| rows.iter().filter(|row| row.look() == look).count();
    let mut parts = Vec::new();
    // Each is a whole phrase with the count in it, so that a language can word the number and what it says together.
    for look in [Look::Waiting, Look::Error, Look::Done] {
        match count(look) {
            0 => {}
            // What wants the person is counted by the one function that every count of it uses (`manager::needs_you_words`), so that two
            // of them are `2 need you` here as in the Manager's feed. The Automations' line asks `failed` as a counted noun, and the table
            // keeps a text as a plain one or as a counted one, never both: so it is counted here too, with the same English in both forms.
            n => parts.push(match look {
                Look::Waiting => crate::manager::needs_you_words(n),
                Look::Error => tr_n!(n, "{n} failed", "{n} failed"),
                _ => tr_f!("{n} done", n = n),
            }),
        }
    }
    parts.join(", ")
}

/// The entry that stands for the runs of a computer on the rail, when there are any. It is no agent and has no pane:
/// its card lists the runs, and what is done there is done to them.
pub fn entry(machine: Option<&str>, rows: &[Row], now: i64, newest: i64) -> Option<Agent> {
    let look = rows.iter().map(Row::look).min_by_key(|look| look.urgency())?;
    Some(Agent {
        key: (machine.map(str::to_string), ENTRY),
        name: tr!("Automations").to_string(),
        seat: None,
        place: machine.map(str::to_string),
        look,
        message: Some(summary(rows)),
        task: None,
        activity: None,
        for_secs: (now - newest).max(0) as u64,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    })
}

/// How tall the card is: the head, the rows it lists, a line for the ones it does not, the footer.
pub fn card_height(rows: &[Row]) -> f64 {
    let shown = rows.len().min(MOST_ROWS);
    let hidden = rows.len() - shown;
    let list = shown as f64 * ROW + shown.saturating_sub(1) as f64 * ROW_GAP + if hidden > 0 { ROW_GAP + MORE } else { 0.0 };
    // A few points over what is counted, as the card of an agent has: the layout rounds.
    let height = rail::PAD * 2.0 + rail::INSET * 2.0 + rail::HEADER + rail::SECTION + list + 4.0 + rail::SECTION + rail::FOOTER;
    height.clamp(200.0, 640.0)
}

/// The words for a run whose panes are not there any more.
pub fn gone_words(title: &str) -> String {
    tr_f!("The panes of {title} are gone", title = title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64, status: Status, started: i64, note: Option<&str>) -> Run {
        Run {
            id,
            schedule: format!("job{id}"),
            started,
            finished: status.over().then_some(started + 64),
            status,
            why: "schedule".into(),
            seats: vec![Seat { pane: 1 << 20, name: format!("job{id}-{id}/run"), machine: None, watch: true }],
            note: note.map(str::to_string),
            read: false,
            finding: None,
            spent: None,
        }
    }

    #[test]
    fn a_row_says_what_ended_how_long_ago_and_how_long_it_took() {
        let rows = rows(None, &[run(1, Status::Failed, 1000, Some("ended with code 3\nsecond line"))], 1064 + 190);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!((row.chip(), row.reason.as_str()), ("Failed", "ended with code 3"), "the reason is the first line of the note");
        assert_eq!(row.when, "3m ago, took 1m 4s");
        assert!(row.can_be_read());
        assert_eq!(row.seats[0].name, "job1-1/run");
    }

    #[test]
    fn a_run_that_a_start_of_the_server_ended_says_when_it_was_found_and_no_time_that_it_took() {
        // Its line was written at 1000 and the server was found stopped seven hours later: that end is when it became news, and no time that the run took.
        let found = 1000 + 7 * 3600;
        let hours = took_secs(found - 1000);
        for note in [runs::STOPPED_BEFORE_SEAT, runs::STOPPED_WHILE_RAN] {
            let one = Run { finished: Some(found), ..run(3, Status::Failed, 1000, Some(note)) };
            let listed = rows(None, &[one], found + 190);
            assert!(!listed[0].when.contains(&hours), "{}", listed[0].when);
            assert_eq!(listed[0].reason, note, "what the run said is still its reason");
        }
        // Any other run that failed keeps the time that it took, so the check above can fail.
        let other = Run { finished: Some(found), ..run(5, Status::Failed, 1000, Some("ended with code 3")) };
        let listed = rows(None, &[other], found + 190);
        assert!(listed[0].when.contains(&hours), "{}", listed[0].when);
    }

    #[test]
    fn a_run_without_a_note_says_what_its_status_comes_to() {
        let words = |status| reason_of(status, None);
        assert_eq!(words(Status::Done), "It finished");
        assert_eq!(words(Status::Failed), "It did not finish");
        assert_eq!(reason_of(Status::Done, Some("  \n ")), "It finished", "a note of blanks is none");
    }

    #[test]
    fn a_question_is_asked_not_ended_and_is_not_read_away() {
        let rows = rows(None, &[run(2, Status::NeedsYou, 5000, Some("Allow edits to src/lib.rs?"))], 5090);
        assert_eq!(rows[0].when, "asked 1m ago");
        assert_eq!((rows[0].chip(), rows[0].look()), ("Needs you", Look::Waiting));
        assert!(!rows[0].can_be_read(), "it is answered in its panes");
    }

    #[test]
    fn the_entry_is_as_urgent_as_its_most_urgent_run_and_counts_them() {
        let news = [run(1, Status::Done, 100, None), run(2, Status::Failed, 200, None), run(3, Status::Done, 300, None)];
        let list = rows(Some("devbox"), &news, 1000);
        let agent = entry(Some("devbox"), &list, 1000, 364).unwrap();
        assert_eq!(agent.look, Look::Error);
        assert_eq!(agent.key, (Some("devbox".to_string()), ENTRY));
        assert_eq!(agent.message.as_deref(), Some("1 failed, 2 done"));
        assert_eq!(agent.for_secs, 636);
        assert!(!agent.is_gone() && agent.outside.is_none(), "it is neither of the other entries that have no pane");
        assert!(entry(None, &[], 1000, 0).is_none(), "no runs, no entry");
        let asks = rows(None, &[run(4, Status::NeedsYou, 10, None), run(5, Status::Failed, 20, None)], 100);
        assert_eq!(entry(None, &asks, 100, 20).unwrap().look, Look::Waiting, "a question comes before a failure");
    }

    #[test]
    fn the_runs_that_ask_are_counted_by_the_function_that_every_count_of_them_uses() {
        let asking: Vec<Run> = (1..=2).map(|id| run(id, Status::NeedsYou, id as i64 * 10, None)).collect();
        for count in 1..=2 {
            let list = rows(None, &asking[..count], 100);
            assert_eq!(summary(&list), crate::manager::needs_you_words(count), "{count} asking");
            assert_eq!(entry(None, &list, 100, 20).unwrap().message.as_deref(), Some(crate::manager::needs_you_words(count).as_str()), "the row of the rail says what the card says");
        }
    }

    #[test]
    fn the_newest_news_is_first_and_the_card_lists_five_and_says_how_many_more() {
        let news: Vec<Run> = (1..=8).map(|id| run(id, Status::Done, id as i64 * 100, None)).collect();
        let list = rows(None, &news, 10_000);
        assert_eq!(list[0].run, 8);
        assert_eq!(list.len(), 8);
        let few = card_height(&list[..2]);
        let five = card_height(&list[..5]);
        let eight = card_height(&list);
        assert!(few < five, "{few} {five}");
        assert!(eight > five && eight - five < ROW, "the rows that are not listed add a line, not a row: {five} {eight}");
        assert!(card_height(&list) <= 640.0);
        assert_eq!(summary(&list), "8 done");
    }

    #[test]
    fn the_entry_has_a_number_that_no_pane_and_no_other_entry_has() {
        const { assert!(ENTRY < rail::UNREACHABLE) };
        assert!(!crate::workspace::elsewhere::is_elsewhere(ENTRY));
        const { assert!(ENTRY >= crate::wire::LAUNCHED_FROM) };
    }
}
