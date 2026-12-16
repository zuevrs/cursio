//! The rule of `notify::helpers` as a table (which ends are one notice, and what is never merged), and what the notifier tells of a Manager's helpers and of a pane that is closed
//! (`Notifier::group`, `Notifier::forget_pane`). Nothing here touches the system: a recorder takes the place of it (`Poster`).

use super::helpers::{BURST, Event, Happened, Notice, Voice, notices, of};
use super::{Kind, Note, Notifier, Poster, SystemNotification, untag};
use std::time::Duration;

/// The pane that began the helpers.
const MANAGER: u32 = 1;

fn at(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Events in a few characters each: `e2@0` is pane 2 ending at 0 ms, `a3@1000` is pane 3 asking at one second, `f4@2000` is pane 4 failing.
fn events(spec: &str) -> Vec<Event> {
    spec.split_whitespace()
        .map(|word| {
            let (head, time) = word.split_once('@').expect("an event has a time");
            let (letter, pane) = head.split_at(1);
            let what = match letter {
                "e" => Happened::Ended,
                "a" => Happened::Asked,
                "f" => Happened::Failed,
                other => panic!("no event is written `{other}`"),
            };
            Event { pane: pane.parse().expect("a pane number"), what, at: at(time.parse().expect("milliseconds")) }
        })
        .collect()
}

/// What the notices say, one line each: whose voice (`M1` is the Manager's, `P4` the pane's own), what happened, and the panes it speaks for.
fn show(told: &[Notice]) -> Vec<String> {
    told.iter()
        .map(|notice| {
            let voice = match notice.voice {
                Voice::Manager(pane) => format!("M{pane}"),
                Voice::Pane(pane) => format!("P{pane}"),
            };
            let what = match notice.what {
                Happened::Ended => "ended",
                Happened::Asked => "asked",
                Happened::Failed => "failed",
            };
            let panes: Vec<String> = notice.panes.iter().map(u32::to_string).collect();
            format!("{voice} {what} [{}]", panes.join(" "))
        })
        .collect()
}

type Row = (&'static str, Option<u32>, &'static str, u64, &'static [&'static str]);

/// What a Manager's family does, as rows: what the row is about, the Manager the family has, the events (see `events`), the time of the look in milliseconds, and the notices that stand then.
/// The ends that are "together" are written 20 seconds apart at most and the ones that are "apart" 100 seconds at least, so that no row depends on the exact bound (the next test does).
const TABLE: &[Row] = &[
    ("one helper ends: its own line, as it always was", Some(MANAGER), "e2@0", 0, &["P2 ended [2]"]),
    ("two helpers end five seconds apart: one notice, the Manager's", Some(MANAGER), "e2@0 e3@5000", 5_000, &["M1 ended [2 3]"]),
    ("three helpers, five seconds apart", Some(MANAGER), "e2@0 e3@5000 e4@10000", 10_000, &["M1 ended [2 3 4]"]),
    ("the bound slides: ends 20 seconds apart go on for a minute", Some(MANAGER), "e2@0 e3@20000 e4@40000 e5@60000", 60_000, &["M1 ended [2 3 4 5]"]),
    ("a burst that is over is not news", Some(MANAGER), "e2@0 e3@1000", 130_000, &[]),
    ("a new burst after a quiet time is a notice of its own", Some(MANAGER), "e2@0 e3@1000 e7@130000", 130_000, &["P7 ended [7]"]),
    ("the same events as they stood before the new burst came", Some(MANAGER), "e2@0 e3@1000 e7@130000", 1_000, &["M1 ended [2 3]"]),
    ("a helper that asks keeps its own notice, and the ends round it are still one", Some(MANAGER), "e2@0 a3@1000 e4@2000", 2_000, &["M1 ended [2 4]", "P3 asked [3]"]),
    ("a helper that failed keeps its own notice", Some(MANAGER), "e2@0 f3@1000 e4@2000 e5@3000", 3_000, &["M1 ended [2 4 5]", "P3 failed [3]"]),
    ("an ask alone", Some(MANAGER), "a3@0", 0, &["P3 asked [3]"]),
    ("two asks are two notices", Some(MANAGER), "a3@0 a4@1000", 1_000, &["P3 asked [3]", "P4 asked [4]"]),
    ("an ask that is over and an end that is new: only the end is news", Some(MANAGER), "a3@0 e2@100000", 100_000, &["P2 ended [2]"]),
    ("no Manager here: every end keeps today's notice", None, "e2@0 e3@1000 e4@2000", 2_000, &["P2 ended [2]", "P3 ended [3]", "P4 ended [4]"]),
    ("the Manager's own end is no helper's", Some(MANAGER), "e2@0 e1@1000 e3@2000", 2_000, &["M1 ended [2 3]", "P1 ended [1]"]),
    ("a helper that ends twice is counted once", Some(MANAGER), "e2@0 e2@1000", 1_000, &["P2 ended [2]"]),
    ("a helper that ends twice beside another is counted once", Some(MANAGER), "e2@0 e3@500 e2@1000", 1_000, &["M1 ended [2 3]"]),
    ("what has not happened yet is not read", Some(MANAGER), "e2@0 e3@5000", 1_000, &["P2 ended [2]"]),
    ("events may come in any order", Some(MANAGER), "e4@10000 e2@0 e3@5000", 10_000, &["M1 ended [2 3 4]"]),
    ("no events, no notices", Some(MANAGER), "", 0, &[]),
];

#[test]
fn the_ends_of_a_managers_helpers_make_one_notice_and_what_needs_the_person_is_never_merged() {
    assert!(Duration::from_secs(20) <= BURST && BURST < Duration::from_secs(100), "the rows are written for a bound between 20 and 100 seconds");
    for (name, manager, spec, now, expected) in TABLE {
        let told = notices(*manager, &events(spec), at(*now));
        assert_eq!(show(&told), *expected, "{name}");
    }
}

#[test]
fn ten_helpers_that_end_in_one_second_are_one_notice() {
    let ends: Vec<Event> = (0..10).map(|n| Event { pane: 2 + n, what: Happened::Ended, at: at(u64::from(n) * 100) }).collect();
    let told = notices(Some(MANAGER), &ends, at(900));
    assert_eq!(told.len(), 1, "{:?}", show(&told));
    assert_eq!(told[0].voice, Voice::Manager(MANAGER));
    assert_eq!(told[0].panes, (2..12).collect::<Vec<u32>>(), "every helper is in it, in the order that they came");
}

#[test]
fn ten_helpers_five_seconds_apart_are_one_notice_for_the_whole_of_their_forty_five_seconds() {
    let ends: Vec<Event> = (0..10).map(|n| Event { pane: 2 + n, what: Happened::Ended, at: at(u64::from(n) * 5_000) }).collect();
    let told = notices(Some(MANAGER), &ends, at(45_000));
    assert_eq!(told.len(), 1, "{:?}", show(&told));
    assert_eq!(told[0].panes.len(), 10);
}

#[test]
fn an_end_exactly_at_the_bound_joins_and_one_a_moment_past_it_begins_another() {
    let first = Event { pane: 2, what: Happened::Ended, at: Duration::ZERO };
    let on_time = Event { pane: 3, what: Happened::Ended, at: BURST };
    assert_eq!(show(&notices(Some(MANAGER), &[first, on_time], BURST)), ["M1 ended [2 3]"]);
    let late = Event { pane: 3, what: Happened::Ended, at: BURST + at(1) };
    assert_eq!(show(&notices(Some(MANAGER), &[first, late], BURST + at(1))), ["P3 ended [3]"], "the first was told long ago, and the late one is a notice of its own");
    assert_eq!(show(&notices(Some(MANAGER), &[first, late], BURST)), ["P2 ended [2]"], "the late one has not happened yet at the look before it");
}

#[test]
fn a_notice_says_when_it_began_and_when_it_last_grew() {
    let told = notices(Some(MANAGER), &events("e2@1000 e3@4000 e4@9000"), at(9_000));
    assert_eq!((told[0].since, told[0].last), (at(1_000), at(9_000)));
}

#[test]
fn the_notice_of_an_event_is_found_by_its_pane_and_by_what_happened() {
    let told = notices(Some(MANAGER), &events("e2@0 a3@1000 e4@2000"), at(2_000));
    assert_eq!(of(&told, 4, Happened::Ended).map(|notice| notice.panes.clone()), Some(vec![2, 4]));
    assert_eq!(of(&told, 3, Happened::Asked).map(|notice| notice.voice), Some(Voice::Pane(3)));
    assert!(of(&told, 3, Happened::Ended).is_none(), "pane 3 asked and did not end");
    assert!(of(&told, 9, Happened::Ended).is_none(), "a pane that did nothing is in no notice");
}

/// What the system would have been told, in order.
#[derive(Default)]
struct Recorder {
    posted: Vec<SystemNotification>,
    dismissed: Vec<String>,
}

impl Poster for Recorder {
    fn post(&mut self, notification: SystemNotification) {
        self.posted.push(notification);
    }

    fn dismiss(&mut self, name: &str) {
        self.dismissed.push(name.to_string());
    }
}

fn finished(pane: u32, body: &str) -> Note {
    Note { machine: None, pane, kind: Kind::Finished, title: "api".to_string(), body: body.to_string(), anchor: None }
}

fn asking(pane: u32, body: &str) -> Note {
    Note { machine: None, pane, kind: Kind::Waiting, title: "api".to_string(), body: body.to_string(), anchor: None }
}

#[test]
fn the_notice_of_a_managers_helpers_is_one_banner_that_is_told_again_under_its_name() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    // The first end was told as it always was, under its own pane.
    assert!(notifier.deliver(finished(2, "Done"), &mut recorder));
    let single = recorder.posted[0].tag.to_string();
    // The second end is the Manager's notice, and the line of the first is taken away: one line says both.
    assert!(notifier.group(finished(MANAGER, "2 ended"), &[2, 3], &mut recorder));
    assert_eq!(recorder.dismissed, [single]);
    let name = recorder.posted[1].tag.to_string();
    assert_eq!(untag(&name), Some((None, MANAGER)), "a press on it comes to the Manager");
    // The third is the same notice told again, which the system shows as an update: no new name, nothing taken away.
    assert!(notifier.group(finished(MANAGER, "3 ended"), &[2, 3, 4], &mut recorder));
    assert_eq!(recorder.posted[2].tag.to_string(), name);
    assert_eq!(recorder.posted[2].body.to_string(), "3 ended");
    assert_eq!(recorder.dismissed.len(), 1, "an update takes nothing away");
    assert_eq!(notifier.count(), 2, "the first helper's line and the Manager's notice: an update is no new banner");
}

#[test]
fn a_managers_ask_on_show_is_not_taken_away_by_the_notice_of_its_helpers() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    assert!(notifier.ask(":1#5", asking(MANAGER, "Run ls?"), true, None, &mut recorder));
    assert!(notifier.group(finished(MANAGER, "2 ended"), &[2, 3], &mut recorder));
    assert!(recorder.dismissed.is_empty(), "the ask stays on show: {:?}", recorder.dismissed);
    // The ask is still the one on show for the Manager's pane: answering it takes it away, and the helpers' notice stays.
    notifier.withdraw_ask(":1#5", &mut recorder);
    assert_eq!(recorder.dismissed, ["cursio::1#5"]);
}

#[test]
fn the_ask_of_a_helper_is_never_taken_away_by_the_notice_that_speaks_for_its_end() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    assert!(notifier.ask(":2#6", asking(2, "Run ls?"), true, None, &mut recorder));
    assert!(notifier.group(finished(MANAGER, "2 ended"), &[2, 3], &mut recorder));
    assert!(recorder.dismissed.is_empty(), "a banner that asks something of the person stays: {:?}", recorder.dismissed);
}

#[test]
fn when_the_person_is_back_the_notice_goes_and_the_next_one_is_a_banner_again() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    assert!(notifier.group(finished(MANAGER, "2 ended"), &[2, 3], &mut recorder));
    let first = recorder.posted[0].tag.to_string();
    notifier.retract(&mut recorder);
    assert_eq!(recorder.dismissed, std::slice::from_ref(&first));
    assert!(notifier.group(finished(MANAGER, "2 ended"), &[5, 6], &mut recorder));
    assert_ne!(recorder.posted[1].tag.to_string(), first, "a notice that was put away is not told again under its old name");
    assert_eq!(notifier.count(), 2);
}

#[test]
fn a_pane_that_is_closed_takes_its_banners_with_it() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    assert!(notifier.deliver(finished(MANAGER, "Done"), &mut recorder));
    assert!(notifier.group(finished(MANAGER, "2 ended"), &[2, 3], &mut recorder));
    assert!(notifier.deliver(finished(7, "Done"), &mut recorder));
    // The Manager's own banner and the notice of its helpers both go; what is on show for another pane stays.
    assert_eq!(notifier.forget_pane(None, MANAGER, &mut recorder), 2);
    assert_eq!(recorder.dismissed.len(), 2);
    assert_eq!(notifier.forget_pane(None, MANAGER, &mut recorder), 0, "there is nothing left to take back");
    assert_eq!(notifier.forget_pane(None, 99, &mut recorder), 0, "a pane that was never told of has nothing on show");
    assert_eq!(recorder.dismissed.len(), 2);
    assert_eq!(notifier.withdrawn(), 2);
    assert_eq!(notifier.forget_pane(None, 7, &mut recorder), 1);
}

#[test]
fn a_pane_that_is_closed_takes_back_the_ask_that_is_on_show_for_it_too() {
    let mut recorder = Recorder::default();
    let mut notifier = Notifier::new(true);
    assert!(notifier.ask(":4#7", asking(4, "Run ls?"), true, None, &mut recorder));
    assert_eq!(notifier.forget_pane(None, 4, &mut recorder), 1);
    assert_eq!(recorder.dismissed, ["cursio::4#7"]);
    // The queue withdraws the ask once the pane's tab is gone: that finds nothing on show and takes nothing twice.
    notifier.withdraw_ask(":4#7", &mut recorder);
    assert_eq!(recorder.dismissed.len(), 1);
}
