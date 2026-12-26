//! Receipt details belong to the event, even after its Automation is changed or removed.
//! Only a current record may lead out of the journal.
use crate::assistant_memory::history::Row;
use crate::assistant_triggers::record::{Cause, Stage};
use crate::zone::Zone;

pub(in crate::workspace) fn timing(row: &Row, zone: &Zone) -> Option<String> {
    let (cause, _) = row.wake.as_ref()?;
    let time = |at: i64| {
        // A corrupt receipt must not overflow local time arithmetic.
        if !(-62_135_596_800..=253_402_300_799).contains(&at) {
            return tr!("Unknown time").to_owned();
        }
        crate::workspace::assistant_notes_background::precise_time(zone, at)
    };
    let at = time(row.at);
    let cause = match cause {
        Cause::Time { due } if *due != row.at => {
            return Some(tr_f!("Scheduled for {due} · Recorded at {at}", due = time(*due), at = at));
        }
        Cause::Time { .. } => tr!("Scheduled run").to_owned(),
        Cause::Files => tr!("File change").to_owned(),
        Cause::Github { number, .. } => format!("{} #{number}", tr!("Pull request")),
        Cause::Trial => tr!("Manual trial").to_owned(),
        Cause::Manual => tr!("Manual check").to_owned(),
    };
    Some(format!("{cause} · {at}"))
}

/// Several stages share one outcome for counting and sorting. Keep the distinction on the row.
pub(in crate::workspace) fn outcome(row: &Row) -> String {
    match row.wake.as_ref().map(|(_, stage)| *stage) {
        Some(Stage::Claimed) => tr!("Starting").to_owned(),
        Some(Stage::Waiting) => tr!("Needs approval").to_owned(),
        Some(Stage::NeedsYou) => tr!("Needs an answer").to_owned(),
        Some(Stage::Blocked) => tr!("Blocked").to_owned(),
        Some(Stage::Interrupted) => tr!("Interrupted").to_owned(),
        _ => crate::workspace::assistant_notes::outcome_words(row.outcome),
    }
}

/// A refresh can change spend or finish a run. It cannot change which conversation a press opens.
/// The caller reads the journal again for the owner captured by the button.
pub(in crate::workspace) fn current<'a>(seen: &Row, rows: &'a [Row]) -> Option<&'a Row> {
    let mut matching = rows.iter().filter(|row| row.id == seen.id);
    let row = matching.next()?;
    if matching.next().is_some() || row.at != seen.at || row.trigger != seen.trigger || row.wake.as_ref().map(|w| &w.0) != seen.wake.as_ref().map(|w| &w.0) {
        return None;
    }
    Some(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_memory::history::{Outcome, Spend};

    fn event(at: i64, cause: Cause) -> Row {
        Row {
            id: format!("event-{at}"),
            at,
            what: String::new(),
            outcome: Outcome::Running,
            wake: Some((cause, Stage::Running)),
            because: String::new(),
            repeats: 0,
            spend: Spend::Unknown,
            source: None,
            trigger: Some("rule".into()),
        }
    }

    #[test]
    fn refresh_tracks_the_event_across_completion_and_rejects_reuse_or_ambiguity() {
        let seen = event(817, Cause::Files);
        let mut finished = seen.clone();
        finished.wake = Some((Cause::Files, Stage::Finished));
        finished.outcome = Outcome::Finished;
        finished.spend = Spend::Reported { tokens: Some(87), micro_usd: None };
        let latest = [event(910, Cause::Manual), finished.clone()];
        for _ in 0..2 {
            assert_eq!(current(&seen, &latest), Some(&finished));
        }
        assert!(current(&seen, &[]).is_none());
        assert!(current(&seen, &[seen.clone(), finished.clone()]).is_none());
        let mut changed = finished.clone();
        changed.trigger = None;
        assert!(current(&seen, &[changed]).is_none());
        finished.wake = Some((Cause::Trial, Stage::Finished));
        assert!(current(&seen, &[finished]).is_none());
    }

    #[test]
    fn a_late_check_keeps_both_instants_and_a_task_has_no_invented_schedule() {
        let zone = Zone::fixed("offset", -16200);
        let mut row = event(1738231, Cause::Time { due: 1738210 });
        let both = timing(&row, &zone);
        row.at -= 21;
        assert_ne!(timing(&row, &zone), both);
        row.at = i64::MAX;
        assert!(timing(&row, &zone).is_some());
        row.wake = None;
        assert!(timing(&row, &zone).is_none());
    }
}
