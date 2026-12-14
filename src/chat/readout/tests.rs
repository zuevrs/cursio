use super::*;
use crate::chat::Cost;

const MILLION: u64 = 1_000_000;
const NONE: Doubt = Doubt { used: None, size: None };
const PLAIN: Moment = Moment { cut: false, moved: false };
const CUT: Moment = Moment { cut: true, moved: false };
const MOVED: Moment = Moment { cut: false, moved: true };

fn usage(used: u64, size: u64) -> Usage {
    Usage { used, size, cost: None }
}

fn spent(amount: f64) -> Cost {
    Cost { amount, currency: "USD".into() }
}

fn with_cost(used: u64, size: u64, amount: f64) -> Usage {
    Usage { used, size, cost: Some(spent(amount)) }
}

fn report(used: u64, size: u64) -> Event {
    Event::Usage { used, size, cost: None }
}

fn paid(used: u64, size: u64, amount: f64) -> Event {
    Event::Usage { used, size, cost: Some(spent(amount)) }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn session(id: &str) -> Event {
    Event::Hello { who: "agent".into(), cwd: "~".into(), ready: true, session: Some(id.into()) }
}

/// What the agent says it can be set to: its mode and its model, each as it is now.
fn settings(mode: &str, model: &str) -> Event {
    let setting = |id: &str, current: &str| Setting { id: id.into(), name: id.into(), category: id.into(), current: current.into(), choices: Vec::new(), note: String::new() };
    Event::Settings { items: vec![setting("mode", mode), setting("model", model)] }
}

/// What the ring says (the count and the window) after each of the events.
fn after_each(readout: &mut Readout, events: &[Event]) -> Vec<Option<(u64, u64)>> {
    events
        .iter()
        .map(|event| {
            readout.watch(event);
            readout.shown().map(|usage| (usage.used, usage.size))
        })
        .collect()
}

/// A count that is as large as a number can be (the agent's own mistake, which `acp::wire` reads as it is) is a share far past a full window, as a count of 210,000 in a window of 200,000 is
/// one past it, and not a share that wrapped round to nothing and drew an empty ring.
#[test]
fn a_count_as_large_as_a_number_can_be_is_a_share_far_past_full_and_not_nothing() {
    for size in [1, 200_000, MILLION, u64::MAX] {
        let wild = usage(u64::MAX, size);
        let percent = wild.percent().expect("a window that was named has a share");
        assert!(percent >= 100, "a count of {} in a window of {size} is {percent}%", wild.used);
        assert_eq!(wild.ring_percent(), Some(percent), "the ring says the share that the card says");
    }
}

#[test]
fn the_reading_is_the_last_good_one_by_this_table() {
    // (what is told of the case, what is held, what is doubted, what the agent says, what else is known) and what the ring says after it and what it doubts.
    type Case = (&'static str, Option<Usage>, Doubt, Usage, Moment, Option<Usage>, Doubt);
    let table: Vec<Case> = vec![
        ("the first count is believed", None, NONE, usage(5_000, 200_000), PLAIN, Some(usage(5_000, 200_000)), NONE),
        ("a window with no count in it stands as a window that waits for one", None, NONE, usage(0, MILLION), PLAIN, Some(usage(0, MILLION)), NONE),
        ("a request that begins says a count of nothing and the count held stands", Some(usage(74_000, MILLION)), NONE, usage(0, MILLION), PLAIN, Some(usage(74_000, MILLION)), NONE),
        (
            "a count of nothing ends the wait for a second count under the one held",
            Some(usage(74_000, MILLION)),
            Doubt { used: Some(30_000), size: None },
            usage(0, MILLION),
            PLAIN,
            Some(usage(74_000, MILLION)),
            NONE,
        ),
        (
            "a count under the one held waits for a second",
            Some(usage(74_000, MILLION)),
            NONE,
            usage(30_000, MILLION),
            PLAIN,
            Some(usage(74_000, MILLION)),
            Doubt { used: Some(30_000), size: None },
        ),
        (
            "a second count under the one held, in a row, is believed",
            Some(usage(74_000, MILLION)),
            Doubt { used: Some(30_000), size: None },
            usage(31_000, MILLION),
            PLAIN,
            Some(usage(31_000, MILLION)),
            NONE,
        ),
        ("a count under the one held is believed when the context was cut", Some(usage(74_000, MILLION)), NONE, usage(9_000, MILLION), CUT, Some(usage(9_000, MILLION)), NONE),
        ("a count over the one held is believed", Some(usage(74_000, MILLION)), NONE, usage(80_000, MILLION), PLAIN, Some(usage(80_000, MILLION)), NONE),
        (
            "a window other than the one held waits for a second",
            Some(usage(74_000, MILLION)),
            NONE,
            usage(75_000, 200_000),
            PLAIN,
            Some(usage(75_000, MILLION)),
            Doubt { used: None, size: Some(200_000) },
        ),
        (
            "the same other window, twice in a row, is believed",
            Some(usage(75_000, MILLION)),
            Doubt { used: None, size: Some(200_000) },
            usage(76_000, 200_000),
            PLAIN,
            Some(usage(76_000, 200_000)),
            NONE,
        ),
        ("a model that changed brings its window at once", Some(usage(74_000, MILLION)), NONE, usage(75_000, 200_000), MOVED, Some(usage(75_000, 200_000)), NONE),
        ("a cut brings the window that is said at once", Some(usage(74_000, MILLION)), NONE, usage(9_000, 200_000), CUT, Some(usage(9_000, 200_000)), NONE),
        ("a window said under the count held is the agent's own word for it", Some(usage(74_000, MILLION)), NONE, usage(74_000, 270_000), PLAIN, Some(usage(74_000, 270_000)), NONE),
        ("a report that says no window leaves the one held", Some(usage(74_000, MILLION)), NONE, usage(80_000, 0), PLAIN, Some(usage(80_000, MILLION)), NONE),
        ("a count that had no window takes the first that comes", Some(usage(35_651, 0)), NONE, usage(36_000, 1_310_720), PLAIN, Some(usage(36_000, 1_310_720)), NONE),
        (
            "the cost is kept for the reports that say none",
            Some(with_cost(74_000, MILLION, 0.30)),
            NONE,
            usage(80_000, MILLION),
            PLAIN,
            Some(with_cost(80_000, MILLION, 0.30)),
            NONE,
        ),
        (
            "a cost that falls is held",
            Some(with_cost(74_000, MILLION, 0.30)),
            NONE,
            with_cost(80_000, MILLION, 0.20),
            PLAIN,
            Some(with_cost(80_000, MILLION, 0.30)),
            NONE,
        ),
        (
            "a cost that rises is believed",
            Some(with_cost(74_000, MILLION, 0.30)),
            NONE,
            with_cost(80_000, MILLION, 0.31),
            PLAIN,
            Some(with_cost(80_000, MILLION, 0.31)),
            NONE,
        ),
        (
            "a cost in another currency is believed",
            Some(with_cost(74_000, MILLION, 0.30)),
            NONE,
            Usage { used: 80_000, size: MILLION, cost: Some(Cost { amount: 0.10, currency: "EUR".into() }) },
            PLAIN,
            Some(Usage { used: 80_000, size: MILLION, cost: Some(Cost { amount: 0.10, currency: "EUR".into() }) }),
            NONE,
        ),
        ("a cost with nothing else is a reading", None, NONE, with_cost(0, 0, 0.31), PLAIN, Some(with_cost(0, 0, 0.31)), NONE),
        (
            "a report of nothing says that there is no reading",
            Some(with_cost(74_000, MILLION, 0.30)),
            Doubt { used: Some(30_000), size: Some(200_000) },
            usage(0, 0),
            PLAIN,
            None,
            NONE,
        ),
    ];
    for (name, held, doubt, said, moment, shows, doubts) in table {
        let (now, doubted) = hold(held.as_ref(), doubt, &said, moment);
        assert_eq!(now, shows, "{name}");
        assert_eq!(doubted, doubts, "{name}: what it doubts after it");
    }
}

#[test]
fn the_requests_of_a_real_run_of_claude_code_never_take_the_ring_back_to_nothing() {
    // The order of `claude-2026-12-11-edit` (src/acp/tests/captures): each request says a count of nothing when it begins, and the cost comes with the update that ends the turn.
    let mut readout = Readout::default();
    let steps = [report(0, MILLION), report(23_339, MILLION), report(0, MILLION), report(24_717, MILLION), report(0, MILLION), paid(24_828, MILLION, 0.325636)];
    assert_eq!(
        after_each(&mut readout, &steps),
        [Some((0, MILLION)), Some((23_339, MILLION)), Some((23_339, MILLION)), Some((24_717, MILLION)), Some((24_717, MILLION)), Some((24_828, MILLION))]
    );
    assert_eq!(readout.shown().and_then(|usage| usage.cost.clone()), Some(spent(0.325636)));
    // The next turn begins as every request does, and its updates say no cost until it ends: what the session cost stays where it was.
    assert_eq!(after_each(&mut readout, &[report(0, MILLION), report(25_100, MILLION)]), [Some((24_828, MILLION)), Some((25_100, MILLION))]);
    assert_eq!(readout.shown().and_then(|usage| usage.cost.clone()), Some(spent(0.325636)));
}

#[test]
fn a_count_of_seventy_four_thousand_that_is_followed_by_nothing_is_not_nothing() {
    let mut readout = Readout::default();
    assert_eq!(after_each(&mut readout, &[report(74_000, MILLION), report(0, MILLION), report(0, 0), report(0, MILLION)]), [
        Some((74_000, MILLION)),
        Some((74_000, MILLION)),
        None,
        Some((0, MILLION))
    ]);
}

#[test]
fn the_window_does_not_flip_inside_a_turn_but_goes_where_the_agent_stays() {
    let mut readout = Readout::default();
    // 1M, 200k, 1M, 200k: the adapter names the window by the model that it asked each time; one report of the other window is a flip and is not believed.
    let flips = [report(10_000, MILLION), report(11_000, 200_000), report(12_000, MILLION), report(13_000, 200_000), report(14_000, MILLION)];
    assert_eq!(
        after_each(&mut readout, &flips),
        [Some((10_000, MILLION)), Some((11_000, MILLION)), Some((12_000, MILLION)), Some((13_000, MILLION)), Some((14_000, MILLION))]
    );
    // Two in a row are what the agent says now.
    assert_eq!(after_each(&mut readout, &[report(15_000, 200_000), report(16_000, 200_000)]), [Some((15_000, MILLION)), Some((16_000, 200_000))]);
}

#[test]
fn a_drop_that_nothing_explains_waits_for_a_second_report_and_a_compaction_explains_it() {
    let mut readout = Readout::default();
    assert_eq!(after_each(&mut readout, &[report(150_000, MILLION), report(12_000, MILLION)]), [Some((150_000, MILLION)), Some((150_000, MILLION))]);
    assert_eq!(after_each(&mut readout, &[report(12_500, MILLION)]), [Some((12_500, MILLION))], "the second in a row is believed");

    for (told, how) in [
        (user("/compact"), "the person asked for it"),
        (user("  /Compact keep the tests"), "with words after it, and in whatever case"),
        (user("/compress"), "under the other word for it"),
        (Event::Note { text: "Context compacted.".into(), bad: false }, "the agent says it did"),
        (Event::Note { text: "compacted: 84k -> 22k".into(), bad: false }, "the agent says the sizes"),
        (Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 1 }, "the agent is at it"),
    ] {
        let mut readout = Readout::default();
        let steps = [report(150_000, MILLION), told, report(0, MILLION), report(12_000, MILLION), report(13_000, MILLION)];
        let shown = after_each(&mut readout, &steps);
        assert_eq!(shown[3], Some((12_000, MILLION)), "{how}: the count after it is believed at once, though it is lower");
        assert_eq!(shown[2], Some((150_000, MILLION)), "{how}: the request that begins it says nothing yet");
        assert_eq!(shown[4], Some((13_000, MILLION)), "{how}");
    }
    // A word that only says the name is no compaction, and one that was not sent is not one that was asked for.
    let mut readout = Readout::default();
    let steps = [report(150_000, MILLION), user("what does /compact do?"), Event::User { text: "/compact".into(), queued: true, files: Vec::new() }, report(12_000, MILLION)];
    assert_eq!(after_each(&mut readout, &steps)[3], Some((150_000, MILLION)));
}

#[test]
fn a_conversation_that_begins_again_has_no_reading_until_the_agent_says_one() {
    for word in ["/clear", "/new", "/reset"] {
        let mut readout = Readout::default();
        let shown = after_each(&mut readout, &[report(150_000, MILLION), user(word), report(0, MILLION), report(3_000, MILLION)]);
        assert_eq!(shown, [Some((150_000, MILLION)), None, Some((0, MILLION)), Some((3_000, MILLION))], "{word}");
    }
    let mut readout = Readout::default();
    assert_eq!(after_each(&mut readout, &[paid(5_000, 200_000, 0.1), Event::Reset]), [Some((5_000, 200_000)), None]);
}

#[test]
fn what_another_session_said_is_not_what_this_one_says() {
    let mut readout = Readout::default();
    let steps = [session("a"), report(90_000, MILLION), session("a"), report(0, MILLION), session("b"), report(0, MILLION), report(4_000, MILLION)];
    assert_eq!(
        after_each(&mut readout, &steps),
        [None, Some((90_000, MILLION)), Some((90_000, MILLION)), Some((90_000, MILLION)), None, Some((0, MILLION)), Some((4_000, MILLION))]
    );
    // A session that is not told by its name says nothing of a change.
    let mut readout = Readout::default();
    let nameless = Event::Hello { who: "agent".into(), cwd: "~".into(), ready: false, session: None };
    assert_eq!(after_each(&mut readout, &[session("a"), report(90_000, MILLION), nameless]), [None, Some((90_000, MILLION)), Some((90_000, MILLION))]);
}

#[test]
fn a_model_that_is_changed_brings_its_window_at_once_and_another_setting_does_not() {
    let mut readout = Readout::default();
    let steps = [
        settings("default", "sonnet"),
        report(10_000, 200_000),
        settings("plan", "sonnet"),
        report(11_000, MILLION),
        settings("plan", "sonnet[1m]"),
        report(12_000, MILLION),
        report(13_000, 200_000),
    ];
    assert_eq!(
        after_each(&mut readout, &steps),
        [None, Some((10_000, 200_000)), Some((10_000, 200_000)), Some((11_000, 200_000)), Some((11_000, 200_000)), Some((12_000, MILLION)), Some((13_000, MILLION))],
        "a mode is no model: the window that it says is a flip; a model that changed says its own"
    );
}

#[test]
fn a_window_that_comes_later_is_told_the_reading_and_reads_it_as_it_stands() {
    let mut readout = Readout::default();
    assert_eq!(readout.told(), None, "before the agent says anything there is nothing to tell");
    let steps = [report(0, MILLION), report(23_339, MILLION), report(0, MILLION), paid(24_828, MILLION, 0.32), report(0, MILLION), report(20_000, MILLION)];
    for step in steps {
        readout.watch(&step);
        let mut later = Readout::default();
        if let Some(told) = readout.told() {
            later.watch(&told);
        }
        assert_eq!(later.shown(), readout.shown(), "after {step:?}");
    }
}

#[test]
fn a_report_that_changes_nothing_is_no_news() {
    let mut readout = Readout::default();
    assert!(readout.watch(&report(10_000, MILLION)));
    assert!(!readout.watch(&report(10_000, MILLION)), "the same again");
    assert!(!readout.watch(&report(10_000, 0)), "the same count with no window");
    assert!(!readout.watch(&report(0, MILLION)), "a request that begins");
    assert!(readout.watch(&report(11_000, MILLION)));
    assert!(readout.watch(&report(3_000, MILLION)), "a count under it is waited on, and that is a change of what the rule keeps");
}

#[test]
fn an_agent_that_always_says_nothing_of_the_count_has_a_window_and_no_count() {
    let mut readout = Readout::default();
    for _ in 0..3 {
        readout.watch(&report(0, 1_048_576));
    }
    let shown = readout.shown().expect("the window is known");
    assert_eq!((shown.used, shown.size), (0, 1_048_576));
    assert!(!shown.counted());
    readout.watch(&report(2_000, 1_048_576));
    assert!(readout.shown().is_some_and(Usage::counted));
}

#[test]
fn the_log_of_a_window_says_nothing_of_the_context_after_a_clear_or_another_session_until_the_agent_does() {
    // `ChatLog::usage` is the copy of the reading that the ring is drawn from: what takes the reading away takes it from there too.
    let mut log = crate::chat::ChatLog::default();
    let said = |log: &crate::chat::ChatLog| log.usage.as_ref().map(|usage| usage.used);
    log.apply(session("a"));
    log.apply(report(40_000, MILLION));
    assert_eq!(said(&log), Some(40_000));
    log.apply(user("/clear"));
    assert_eq!(said(&log), None, "a clear begins the conversation again");
    log.apply(report(0, MILLION));
    assert_eq!(said(&log), Some(0), "the window is known and no count is");
    log.apply(report(9_000, MILLION));
    assert_eq!(said(&log), Some(9_000));
    log.apply(session("a"));
    assert_eq!(said(&log), Some(9_000), "the same session, told again, is the same context");
    log.apply(session("b"));
    assert_eq!(said(&log), None, "another session is another context");
}
