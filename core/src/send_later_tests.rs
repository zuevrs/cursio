//! The rules of a message that waits for a moment (`send_later`), as data: how a moment is chosen on a clock and in what the clock does that night, what is asked again when the moment comes, what
//! holds a message instead of saying it, and that it is said once however it is looked at. No window and no disk are used.

use super::*;
use crate::limits::Window;
use crate::zone::days_from_civil;

/// An instant from what a clock at `offset` hours east of UTC says.
fn at(offset: i64, year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60 - offset * 3600
}

fn moscow() -> Zone {
    Zone::fixed("Europe/Moscow", 3 * 3600)
}

fn who() -> Who {
    Who { host: String::new(), project: "/work/app".into(), agent: "claude".into(), account: "work".into(), session: Some("s1".into()) }
}

fn rights() -> Rights {
    Rights { mode: "default".into(), level: "safe".into() }
}

fn facts() -> Facts {
    Facts { up: true, asking: false, budget_stops: false }
}

fn nothing_changed(path: &str) -> Option<(u64, u64)> {
    (path == "/work/app/spec.md").then_some((42, 1_800_000_000))
}

fn plan(five: Option<(f32, Unix)>, week: Option<(f32, Unix)>) -> Limits {
    let window = |told: Option<(f32, Unix)>| told.map(|(used, resets_at)| Window { used, resets_at });
    Limits { pools: Vec::new(), five_hour: window(five), week: window(week), month: None, seen_at: 0, plan: None }
}

/// A message due at `due`, as the field held it.
fn later(due: Unix, basis: Basis) -> Later {
    Later {
        id: "a-1".into(),
        due,
        basis,
        words: "run the migration and tell me when it is done".into(),
        chips: Vec::new(),
        files: vec![KeptFile { path: "/work/app/spec.md".into(), size: 42, modified: 1_800_000_000 }],
        who: who(),
        model: "sonnet".into(),
        rights: rights(),
        made: due - 3600,
        state: State::Waiting,
    }
}

fn on_the_clock(due: Unix) -> Later {
    later(due, Basis::Clock { zone: "Europe/Moscow".into() })
}

/// What a look finds: the Thread as it was when the message was written, unless a test changes a part.
struct Thread {
    who: Who,
    model: String,
    rights: Rights,
    facts: Facts,
    plan: Option<Limits>,
}

impl Thread {
    fn as_written() -> Thread {
        Thread { who: who(), model: "sonnet".into(), rights: rights(), facts: facts(), plan: None }
    }

    fn look(&self, now: Unix) -> Look<'_> {
        Look { now, who: &self.who, model: &self.model, rights: &self.rights, facts: self.facts, plan: self.plan.as_ref(), account_moved: false }
    }
}

const NOON: Unix = 1_800_000_000;

// ---- choosing the moment ----------------------------------------------------------------------------------------------------

#[test]
fn a_time_of_day_is_the_next_time_the_clock_says_it() {
    let zone = moscow();
    let now = at(3, 2026, 12, 17, 10, 0);
    let chosen = |words: &str| choose(words, now, &zone, None, "work").map(|chosen| chosen.due);
    assert_eq!(chosen("18:40"), Ok(at(3, 2026, 12, 17, 18, 40)), "still ahead today");
    assert_eq!(chosen("9:05"), Ok(at(3, 2026, 12, 18, 9, 5)), "behind today, so tomorrow's");
    assert_eq!(chosen("10:00"), Ok(at(3, 2026, 12, 18, 10, 0)), "this very minute is no moment to wait for");
    assert_eq!(chosen("  18:40  "), Ok(at(3, 2026, 12, 17, 18, 40)), "spaces round it are nothing");
    assert_eq!(chosen("TOMORROW 09:00"), Ok(at(3, 2026, 12, 18, 9, 0)), "in any case");
}

#[test]
fn a_date_and_a_time_name_one_moment_and_today_and_tomorrow_follow_the_clock_of_the_zone() {
    let zone = moscow();
    let now = at(3, 2026, 12, 17, 23, 30);
    let chosen = |words: &str| choose(words, now, &zone, None, "work").map(|chosen| chosen.due);
    assert_eq!(chosen("2026-12-20 14:30"), Ok(at(3, 2026, 12, 20, 14, 30)));
    assert_eq!(chosen("2026-12-18 9:05"), Ok(at(3, 2026, 12, 18, 9, 5)), "one digit of an hour");
    assert_eq!(chosen("tomorrow 01:00"), Ok(at(3, 2026, 12, 18, 1, 0)), "tomorrow is the clock's, across midnight");
    assert_eq!(chosen("today 23:45"), Ok(at(3, 2026, 12, 17, 23, 45)));
    assert_eq!(chosen("today 09:00"), Err(Fault::NotAhead), "today's nine has gone by: it is not made tomorrow's");
    // The same instant is another day on another clock.
    let utc = Zone::utc();
    assert_eq!(choose("today 23:45", now, &utc, None, "work").map(|chosen| chosen.due), Ok(at(0, 2026, 12, 17, 23, 45)), "20:30 in UTC: the same day, another instant");
    // And the words of the window's other language are the same words.
    assert_eq!(chosen("\u{437}\u{430}\u{432}\u{442}\u{440}\u{430} 09:00"), Ok(at(3, 2026, 12, 18, 9, 0)));
    assert_eq!(chosen("\u{447}\u{435}\u{440}\u{435}\u{437} 2h"), Ok(now + 7200));
}

#[test]
fn a_span_is_counted_from_now_and_only_from_a_number_with_its_unit() {
    let zone = moscow();
    let now = at(3, 2026, 12, 17, 10, 0);
    let chosen = |words: &str| choose(words, now, &zone, None, "work").map(|chosen| chosen.due - now);
    assert_eq!(chosen("in 30m"), Ok(1800));
    assert_eq!(chosen("in 2h"), Ok(7200));
    assert_eq!(chosen("in 1h 30m"), Ok(5400));
    assert_eq!(chosen("in 1h30m"), Ok(5400));
    assert_eq!(chosen("in 90min"), Ok(5400));
    assert_eq!(chosen("in 2d"), Ok(2 * DAY));
    assert_eq!(chosen("in"), Err(Fault::Unreadable));
    assert_eq!(chosen("in 5"), Err(Fault::Unreadable), "a number says nothing without its unit");
    assert_eq!(chosen("in 3 weeks"), Err(Fault::Unreadable));
    assert_eq!(chosen("in 2hours"), Err(Fault::Unreadable));
    assert_eq!(chosen("in 0m"), Err(Fault::NotAhead));
    assert_eq!(chosen("in 15d"), Err(Fault::TooFar), "two weeks is the most");
    assert_eq!(chosen("in 99999999999999999999h"), Err(Fault::Unreadable), "a number that large is no span");
}

#[test]
fn what_is_no_moment_is_told_and_nothing_is_guessed() {
    let zone = moscow();
    let now = at(3, 2026, 12, 17, 10, 0);
    let chosen = |words: &str| choose(words, now, &zone, None, "work").map(|chosen| chosen.due);
    assert_eq!(chosen(""), Err(Fault::Empty));
    assert_eq!(chosen("   "), Err(Fault::Empty));
    for words in ["soonish", "25:00", "18:61", "18:5", "2026-02-30 09:00", "2026-13-01 09:00", "2026-12-18", "18:40 tomorrow", "tomorrow", "today 9", "1969-12-31 09:00", "in 5m 3", "reset soon"] {
        assert_eq!(chosen(words), Err(Fault::Unreadable), "{words:?}");
    }
    assert_eq!(chosen("2026-12-16 09:00"), Err(Fault::NotAhead));
    assert_eq!(chosen("2027-03-01 09:00"), Err(Fault::TooFar));
    assert_eq!(chosen("in 5s"), Err(Fault::Unreadable), "there are no seconds");
}

#[test]
fn a_reset_is_offered_only_where_the_agent_told_when_the_plan_resets() {
    let zone = moscow();
    let now = at(3, 2026, 12, 17, 10, 0);
    let choose_reset = |words: &str, told: Option<&Limits>| choose(words, now, &zone, told, "work");
    assert_eq!(choose_reset("reset", None), Err(Fault::NoReset), "nothing told: nothing is made up");
    let nothing_told = plan(None, None);
    assert_eq!(choose_reset("reset", Some(&nothing_told)), Err(Fault::NoReset));
    // A window that has reset is a new one, of which nothing is known.
    let over = plan(Some((100.0, now - 10)), None);
    assert_eq!(choose_reset("reset", Some(&over)), Err(Fault::NoReset));

    let five = now + 3 * 3600;
    let week = now + 3 * DAY;
    // The window that stops the agent is the one, and the later of two full ones.
    let both_full = plan(Some((100.0, five)), Some((100.0, week)));
    let chosen = choose_reset("reset", Some(&both_full)).unwrap();
    assert_eq!((chosen.due, &chosen.basis), (week + AFTER_RESET, &Basis::Reset { which: Which::Week, account: "work".into(), at: week }), "the week frees the agent last");
    let five_full = plan(Some((100.0, five)), Some((40.0, week)));
    let chosen = choose_reset("reset", Some(&five_full)).unwrap();
    assert_eq!((chosen.due, &chosen.basis), (five + AFTER_RESET, &Basis::Reset { which: Which::Five, account: "work".into(), at: five }), "a moment after the time the agent gave");
    // Where none is full, the nearest.
    let room = plan(Some((30.0, five)), Some((40.0, week)));
    assert_eq!(choose_reset("reset", Some(&room)).unwrap().due, five + AFTER_RESET);
    // A window can be named, and only where it is told.
    assert_eq!(choose_reset("reset week", Some(&room)).unwrap().due, week + AFTER_RESET);
    assert_eq!(choose_reset("reset month", Some(&room)), Err(Fault::NoReset), "the plan has none");
    assert_eq!(choose_reset("reset fortnight", Some(&room)), Err(Fault::Unreadable));
    // The account the reading is of goes with the choice: a reset is the account's.
    assert_eq!(choose("reset", now, &zone, Some(&room), "personal").unwrap().basis, Basis::Reset { which: Which::Five, account: "personal".into(), at: five });
    // A reset that is further off than a window can be is a number that was read wrongly.
    let far = plan(Some((100.0, now + 9 * DAY)), None);
    assert_eq!(choose_reset("reset", Some(&far)), Err(Fault::NoReset));
}

#[test]
fn the_hour_that_a_clock_skips_or_repeats_is_taken_as_the_schedules_take_it_and_said() {
    let new_york = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    let est = |month, day, hour, minute| at(-5, 2026, month, day, hour, minute);
    let edt = |month, day, hour, minute| at(-4, 2026, month, day, hour, minute);
    let now = est(3, 1, 12, 0);
    // 2026-03-08: the clock goes from 02:00 to 03:00, and 02:30 is on it never. The instant it jumps over it is taken, and the note says so.
    let skipped = choose("2026-03-08 02:30", now, &new_york, None, "work").unwrap();
    assert_eq!((skipped.due, skipped.note), (edt(3, 8, 3, 0), Some(Note::Skipped)));
    // 2026-11-01: the clock goes back from 02:00 to 01:00, and 01:30 is on it twice. The first is taken, and the note says when the second is.
    let now = edt(10, 25, 12, 0);
    let twice = choose("2026-11-01 01:30", now, &new_york, None, "work").unwrap();
    assert_eq!((twice.due, twice.note), (edt(11, 1, 1, 30), Some(Note::Twice { second: est(11, 1, 1, 30) })));
    // The night before and the night after are plain.
    assert_eq!(choose("2026-11-02 01:30", now, &new_york, None, "work").unwrap().note, None);
    assert_eq!(choose("2026-03-09 02:30", est(3, 1, 12, 0), &new_york, None, "work").unwrap().note, None);
    // A span is counted in seconds, and the clock's change does not enter into it: a day is a day of the instants that the person asked for.
    let before_the_change = est(3, 7, 12, 0);
    assert_eq!(choose("in 1d", before_the_change, &new_york, None, "work").unwrap().due - before_the_change, DAY);
    // And the same words are two moments on two clocks.
    let utc = Zone::utc();
    let now = est(3, 10, 12, 0);
    assert_ne!(choose("2026-03-20 09:00", now, &new_york, None, "work").unwrap().due, choose("2026-03-20 09:00", now, &utc, None, "work").unwrap().due);
}

// ---- asking again at the moment ---------------------------------------------------------------------------------------------

#[test]
fn a_look_that_finds_it_on_time_says_it_and_a_late_look_holds_it() {
    let message = on_the_clock(NOON);
    let thread = Thread::as_written();
    let find = |now: Unix, before: Option<Unix>| verdict(&message, &thread.look(now), before, nothing_changed);
    assert_eq!(find(NOON - 1, Some(NOON - 2)), Verdict::Wait, "its moment has not come");
    assert_eq!(find(NOON, Some(NOON - 1)), Verdict::Say);
    assert_eq!(find(NOON + 20, Some(NOON - 1)), Verdict::Say, "a busy window that looked before the moment and again twenty seconds late was awake all the time");
    assert_eq!(find(NOON + MOST_QUIET - 1, Some(NOON - 1)), Verdict::Say, "as late as a look may be");
    assert_eq!(find(NOON + MOST_QUIET + 1, Some(NOON - 1)), Verdict::Hold(Held::Overdue), "a look that is later was held up by something, and nothing is said that late");
    assert_eq!(find(NOON + 2, Some(NOON + 1)), Verdict::Hold(Held::Overdue), "a look that was after the moment too is no look before it");
}

#[test]
fn a_computer_that_slept_or_a_window_that_was_shut_across_the_moment_holds_the_message() {
    let message = on_the_clock(NOON);
    let thread = Thread::as_written();
    let find = |now: Unix, before: Option<Unix>| verdict(&message, &thread.look(now), before, nothing_changed);
    // The look before it was long ago: the window did not look in between, and a part of it was spent asleep.
    assert_eq!(find(NOON + 5, Some(NOON - 3600)), Verdict::Hold(Held::Overdue), "late by seconds, but the window was quiet for an hour");
    assert_eq!(find(NOON, Some(NOON - MOST_QUIET - 1)), Verdict::Hold(Held::Overdue));
    assert_eq!(find(NOON, Some(NOON - MOST_QUIET)), Verdict::Say, "the longest quiet that is no sleep");
    // The first look of a run finds a moment that is due already: it passed while no window was open, or before this one looked at anything.
    assert_eq!(find(NOON + 1, None), Verdict::Hold(Held::Overdue));
    assert_eq!(find(NOON - 1, None), Verdict::Wait, "one that is not due is waited for");
}

#[test]
fn a_sleep_too_short_for_the_look_to_show_it_still_holds_a_message_that_came_due_across_it() {
    let thread = Thread::as_written();
    // A window that was held up and looked again twenty seconds after the moment is on time: the look alone cannot tell that from a sleep of that length.
    let mut stalled = Book::default();
    stalled.set(on_the_clock(NOON)).unwrap();
    stalled.saw(NOON - 1);
    assert!(look_at(&mut stalled, &thread, NOON + 20).is_some(), "a stall is no sleep, and the message goes as late as the look was");
    // The same look after a wake that the clocks told of is not: nothing is said that came due across a sleep, however short it was.
    let mut slept = Book::default();
    slept.set(on_the_clock(NOON)).unwrap();
    slept.saw(NOON - 1);
    slept.woke();
    assert_eq!(look_at(&mut slept, &thread, NOON + 20), None);
    assert_eq!(slept.item().and_then(Later::held), Some(&Held::Overdue));
    assert_eq!(look_at(&mut slept, &thread, NOON + 21), None, "a hold is not looked at again");
    assert!(slept.say_now("a-1", NOON + 30).is_some(), "the person's own press says it, as it does for any message that is held");
    // A sleep that ended before the moment is no matter: the look that follows it is remembered as any other, and the moment is on time.
    let mut early = Book::default();
    early.set(on_the_clock(NOON)).unwrap();
    early.saw(NOON - 100);
    early.woke();
    early.saw(NOON - 59);
    assert!(look_at(&mut early, &thread, NOON).is_some());
}

#[test]
fn the_clocks_tell_a_sleep_that_a_look_cannot_and_so_does_a_return_that_was_told() {
    let (wall, kept) = (SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000), Instant::now());
    let mut wakes = Wakes::default();
    let mut look = |wall_secs: u64, kept_secs: u64, returns: u64| wakes.look(wall + Duration::from_secs(wall_secs), kept + Duration::from_secs(kept_secs), returns);
    assert!(!look(0, 0, 0), "the first look has none before it");
    assert!(!look(1, 1, 0), "a second that both clocks counted");
    assert!(!look(121, 121, 0), "two minutes in which the window was held up: both clocks counted them, and a stall is no sleep");
    assert!(look(141, 122, 0), "the wall clock went on by nineteen seconds that the other did not count: the computer slept");
    assert!(!look(142, 123, 0), "the look after it is of the second since");
    assert!(!look(150, 128, 0), "a few seconds between the clocks is a clock that was set a little, and no sleep");
    assert!(look(151, 129, 1), "a return that was told since the look before is one that the computer made, whatever the clocks say");
    assert!(!look(152, 130, 1), "and it is told once");
    assert!(!look(100, 131, 1), "a wall clock that was set back is no sleep");
}

#[test]
fn an_account_change_before_the_next_turn_holds_a_message_due_by_the_clock() {
    let thread = Thread::as_written();
    let mut look = thread.look(NOON);
    look.account_moved = true;
    assert_eq!(verdict(&on_the_clock(NOON), &look, Some(NOON - 1), nothing_changed), Verdict::Hold(Held::Moved { place: Place::Account }));
}

#[test]
fn two_unconfirmed_access_readings_never_allow_a_scheduled_send() {
    let mut message = on_the_clock(NOON);
    let mut thread = Thread::as_written();
    message.rights = Rights::unconfirmed();
    thread.rights = Rights::unconfirmed();
    assert_eq!(verdict(&message, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Hold(Held::Rights));
}

#[test]
fn what_changed_since_it_was_written_holds_it_and_says_which() {
    let message = on_the_clock(NOON);
    let held = |thread: &Thread| verdict(&message, &thread.look(NOON), Some(NOON - 1), nothing_changed);
    assert_eq!(held(&Thread::as_written()), Verdict::Say);

    for (change, place) in [("computer", Place::Computer), ("folder", Place::Folder), ("agent", Place::Agent), ("account", Place::Account), ("conversation", Place::Conversation)] {
        let mut thread = Thread::as_written();
        match change {
            "computer" => thread.who.host = "build-box".into(),
            "folder" => thread.who.project = "/work/other".into(),
            "agent" => thread.who.agent = "codex".into(),
            "account" => thread.who.account = "personal".into(),
            _ => thread.who.session = Some("s2".into()),
        }
        assert_eq!(held(&thread), Verdict::Hold(Held::Moved { place }), "{change}");
    }
    let mut thread = Thread::as_written();
    thread.who.session = None;
    assert_eq!(held(&thread), Verdict::Hold(Held::Moved { place: Place::Conversation }), "a Thread that names no conversation now is not the one it was written in");

    let mut thread = Thread::as_written();
    thread.model = "opus".into();
    assert_eq!(held(&thread), Verdict::Hold(Held::Model));
    let mut thread = Thread::as_written();
    thread.rights.mode = "acceptEdits".into();
    assert_eq!(held(&thread), Verdict::Hold(Held::Rights), "another mode");
    let mut thread = Thread::as_written();
    thread.rights.level = "full".into();
    assert_eq!(held(&thread), Verdict::Hold(Held::Rights), "more that the agent may do without asking");
    let mut thread = Thread::as_written();
    thread.rights.level = "unknown".into();
    assert_eq!(held(&thread), Verdict::Hold(Held::Rights), "what is no longer known is not what was");

    let mut thread = Thread::as_written();
    thread.facts.up = false;
    assert_eq!(held(&thread), Verdict::Hold(Held::NotUp));
    let mut thread = Thread::as_written();
    thread.facts.asking = true;
    assert_eq!(held(&thread), Verdict::Hold(Held::Asking), "the words are never the answer to a question");
    let mut thread = Thread::as_written();
    thread.facts.budget_stops = true;
    assert_eq!(held(&thread), Verdict::Hold(Held::Budget));
}

#[test]
fn a_file_that_went_with_it_must_be_there_and_as_it_was() {
    let message = on_the_clock(NOON);
    let thread = Thread::as_written();
    let find = |stat: &dyn Fn(&str) -> Option<(u64, u64)>| verdict(&message, &thread.look(NOON), Some(NOON - 1), stat);
    assert_eq!(find(&nothing_changed), Verdict::Say);
    assert_eq!(find(&|_| None), Verdict::Hold(Held::File { path: "/work/app/spec.md".into(), gone: true }));
    assert_eq!(find(&|_| Some((43, 1_800_000_000))), Verdict::Hold(Held::File { path: "/work/app/spec.md".into(), gone: false }), "its size");
    assert_eq!(find(&|_| Some((42, 1_800_000_001))), Verdict::Hold(Held::File { path: "/work/app/spec.md".into(), gone: false }), "its time");
}

#[test]
fn a_full_plan_holds_a_message_and_a_reset_that_moved_holds_the_one_that_waited_for_it() {
    let plan_full = plan(Some((100.0, NOON + 3600)), Some((50.0, NOON + 3 * DAY)));
    let mut thread = Thread::as_written();
    thread.plan = Some(plan_full.clone());
    let on_the_clock = on_the_clock(NOON);
    assert_eq!(
        verdict(&on_the_clock, &thread.look(NOON), Some(NOON - 1), nothing_changed),
        Verdict::Hold(Held::Limit { until: Some(NOON + 3600) }),
        "the words would be answered by the limit"
    );
    // A plan with room says nothing, and so does one that is not told at all: the agent may be one that tells nothing of its plan.
    thread.plan = Some(plan(Some((60.0, NOON + 3600)), None));
    assert_eq!(verdict(&on_the_clock, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Say);
    thread.plan = None;
    assert_eq!(verdict(&on_the_clock, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Say);

    // A message that waited for a reset: the window renewed, so there is room, and it goes.
    let waited = later(NOON, Basis::Reset { which: Which::Five, account: "work".into(), at: NOON - AFTER_RESET });
    thread.plan = Some(plan(Some((3.0, NOON + 5 * 3600)), Some((50.0, NOON + 3 * DAY))));
    assert_eq!(verdict(&waited, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Say, "the window that was full is a new one");
    // The window was dropped from what the agent tells because it is over: that is no word against it.
    thread.plan = Some(plan(Some((100.0, NOON - 30)), Some((50.0, NOON + 3 * DAY))));
    assert_eq!(verdict(&waited, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Say);
    // The window is still full at the same reset: it has not come.
    thread.plan = Some(plan(Some((100.0, NOON + 30)), None));
    assert_eq!(verdict(&waited, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Hold(Held::Limit { until: Some(NOON + 30) }));
    // The window is full and the agent now says another time: the reset moved, and the person is asked again.
    thread.plan = Some(plan(Some((100.0, NOON + 2 * 3600)), None));
    assert_eq!(verdict(&waited, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Hold(Held::Reset { now: Some(NOON + 2 * 3600) }));
    // Nothing of the plan is told at all: the reset it relied on cannot be seen.
    thread.plan = None;
    assert_eq!(verdict(&waited, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Hold(Held::Reset { now: None }));
    // Another window that is full stops it all the same.
    thread.plan = Some(plan(Some((3.0, NOON + 5 * 3600)), Some((100.0, NOON + 2 * DAY))));
    assert_eq!(verdict(&waited, &thread.look(NOON), Some(NOON - 1), nothing_changed), Verdict::Hold(Held::Limit { until: Some(NOON + 2 * DAY) }));
}

#[test]
fn a_message_that_is_not_due_asks_nothing_however_much_changed() {
    let message = on_the_clock(NOON);
    let mut thread = Thread::as_written();
    thread.who.agent = "codex".into();
    thread.facts.up = false;
    assert_eq!(verdict(&message, &thread.look(NOON - 5), Some(NOON - 6), |_| None), Verdict::Wait);
    // And a message that is held or being said is not looked at again.
    for state in [State::Held { why: Held::Overdue, at: NOON }, State::Sending { at: NOON }] {
        let held = Later { state, ..on_the_clock(NOON) };
        assert_eq!(verdict(&held, &Thread::as_written().look(NOON + 1), Some(NOON), nothing_changed), Verdict::Wait);
    }
}

#[test]
fn only_a_hold_after_a_hand_over_that_was_cut_short_says_that_the_message_may_have_gone() {
    for held in [Held::Overdue, Held::Model, Held::Rights, Held::NotTaken, Held::NotUp, Held::Asking, Held::Budget, Held::Limit { until: None }, Held::Reset { now: None }] {
        assert!(!held.may_have_gone(), "{held:?}");
    }
    assert!(Held::Unknown.may_have_gone());
}

// ---- the book ---------------------------------------------------------------------------------------------------------------

fn look_at(book: &mut Book, thread: &Thread, now: Unix) -> Option<Later> {
    book.look(&thread.look(now), nothing_changed)
}

#[test]
fn a_thread_has_one_message_that_waits() {
    let mut book = Book::default();
    assert!(book.set(on_the_clock(NOON)).is_ok());
    let revision = book.rev();
    assert_eq!(book.set(Later { id: "a-2".into(), ..on_the_clock(NOON + 60) }), Err(Fault::AlreadyOne));
    assert_eq!(book.item().map(|later| later.id.as_str()), Some("a-1"), "the first is untouched");
    assert_eq!(book.rev(), revision);
}

#[test]
fn two_looks_in_one_moment_and_two_windows_say_it_once() {
    let thread = Thread::as_written();
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    assert_eq!(look_at(&mut book, &thread, NOON - 1), None);
    let said = look_at(&mut book, &thread, NOON).expect("on time");
    assert_eq!(said.state, State::Sending { at: NOON }, "it is marked before it is handed over");
    assert_eq!(look_at(&mut book, &thread, NOON), None, "the same moment looked at twice");
    assert_eq!(look_at(&mut book, &thread, NOON + 1), None, "and the next");
    assert!(book.item().is_some_and(Later::is_sending));
    assert!(book.said("a-1"));
    assert!(book.is_empty());
    assert!(!book.said("a-1"), "it is the Thread's message now, and a second word of it is no word");
    assert_eq!(look_at(&mut book, &thread, NOON + 2), None);
}

#[test]
fn a_copy_that_another_window_dealt_with_goes_without_a_word_and_is_never_said() {
    let thread = Thread::as_written();
    let mut book = Book::default();
    assert!(!book.overtaken(), "there is nothing to let go of");
    book.set(on_the_clock(NOON)).unwrap();
    assert_eq!(look_at(&mut book, &thread, NOON - 1), None);
    let revision = book.rev();
    assert!(book.overtaken());
    assert!(book.is_empty());
    assert_ne!(book.rev(), revision, "the book changed, as it does for a cancel");
    assert_eq!(look_at(&mut book, &thread, NOON), None, "nothing is left to say at the moment");
    assert!(!book.overtaken(), "a second word finds nothing");
}

#[test]
fn a_cancel_that_comes_first_wins_and_one_that_comes_after_the_look_finds_it_gone() {
    let thread = Thread::as_written();
    // First: nothing is said after it.
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    assert_eq!(look_at(&mut book, &thread, NOON - 1), None);
    assert!(book.cancel("a-1").is_ok());
    assert_eq!(look_at(&mut book, &thread, NOON), None);
    assert!(book.is_empty());
    // After: it is being said, and Cancel does not pretend that it was cancelled.
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    look_at(&mut book, &thread, NOON - 1);
    assert!(look_at(&mut book, &thread, NOON).is_some());
    assert_eq!(book.cancel("a-1").map(|_| ()), Err(TooLate::Sending));
    assert_eq!(book.take("a-1").map(|_| ()), Err(TooLate::Sending), "nor can it be taken back to be changed");
    assert_eq!(book.cancel("another").map(|_| ()), Err(TooLate::Gone));
    assert!(book.item().is_some(), "it stays where it is, being said");
}

#[test]
fn a_message_that_is_taken_back_to_be_changed_is_not_said_behind_the_persons_back() {
    let thread = Thread::as_written();
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    look_at(&mut book, &thread, NOON - 5);
    let taken = book.take("a-1").expect("it waits, so it can be changed");
    assert_eq!(taken.words, "run the migration and tell me when it is done");
    assert_eq!(look_at(&mut book, &thread, NOON), None);
    assert!(book.is_empty());
    // A held message can be taken back as well: that is how the person changes one that was held.
    let mut book = Book::default();
    book.set(Later { state: State::Held { why: Held::Overdue, at: NOON }, ..on_the_clock(NOON) }).unwrap();
    assert!(book.take("a-1").is_ok());
}

#[test]
fn a_message_that_was_being_handed_over_when_the_window_ended_is_never_said_again_by_itself() {
    let thread = Thread::as_written();
    let mut book = Book::default();
    book.adopt(vec![Later { state: State::Sending { at: NOON }, ..on_the_clock(NOON) }]);
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Unknown), "it may have gone");
    // However late or early the first look is, and however often.
    for now in [NOON - 100, NOON, NOON + 5, NOON + 3600] {
        assert_eq!(look_at(&mut book, &thread, now), None, "{now}");
    }
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Unknown));
    // Only the person's own press says it, once.
    assert!(book.say_now("a-1", NOON + 3600).is_some());
    assert!(book.say_now("a-1", NOON + 3601).is_none(), "a second press finds it taken");
}

#[test]
fn a_message_that_waited_through_a_restart_is_held_if_its_moment_passed_and_said_if_it_did_not() {
    let thread = Thread::as_written();
    // The moment passed while no window ran.
    let mut book = Book::default();
    book.adopt(vec![on_the_clock(NOON)]);
    assert_eq!(look_at(&mut book, &thread, NOON + 600), None);
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Overdue));
    // Even one whose moment passed a second ago: nothing of this run was looking before it.
    let mut book = Book::default();
    book.adopt(vec![on_the_clock(NOON)]);
    assert_eq!(look_at(&mut book, &thread, NOON + 1), None);
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Overdue));
    // The moment is ahead: the run looks at it as it comes, and says it on time.
    let mut book = Book::default();
    book.adopt(vec![on_the_clock(NOON)]);
    for now in NOON - 3..NOON {
        assert_eq!(look_at(&mut book, &thread, now), None);
    }
    assert!(look_at(&mut book, &thread, NOON).is_some());
    // What was found in the file is taken once, and never over what the book has.
    let revision = book.rev();
    book.adopt(vec![Later { id: "other".into(), ..on_the_clock(NOON + 60) }]);
    assert_eq!((book.item().map(|later| later.id.as_str()), book.rev()), (Some("a-1"), revision));
}

#[test]
fn a_message_that_the_line_did_not_take_is_held_and_not_said_by_the_next_look() {
    let thread = Thread::as_written();
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    look_at(&mut book, &thread, NOON - 1);
    assert!(look_at(&mut book, &thread, NOON).is_some());
    book.refused("a-1", NOON);
    assert_eq!(book.item().and_then(Later::held), Some(&Held::NotTaken));
    assert_eq!(look_at(&mut book, &thread, NOON + 1), None, "a look never says a message that is held");
    // It is the person's own press that says it, and only a message that is held.
    assert!(book.say_now("a-1", NOON + 2).is_some());
    assert!(!book.said("other"));
    let mut waiting = Book::default();
    waiting.set(on_the_clock(NOON)).unwrap();
    assert!(waiting.say_now("a-1", NOON - 100).is_none(), "a message that waits is not said before its time by a press that was meant for one that is held");
    waiting.refused("a-1", NOON);
    assert_eq!(waiting.item().map(Later::is_waiting), Some(true), "and a line that never had it cannot refuse it");
}

#[test]
fn a_held_message_waits_for_the_person_and_is_not_looked_at_again() {
    let mut thread = Thread::as_written();
    thread.who.account = "personal".into();
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    look_at(&mut book, &thread, NOON - 1);
    assert_eq!(look_at(&mut book, &thread, NOON), None);
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Moved { place: Place::Account }));
    // The account is back: nothing is said by itself, the message stays held until the person says so.
    let back = Thread::as_written();
    for now in [NOON + 1, NOON + 2, NOON + 3600] {
        assert_eq!(look_at(&mut book, &back, now), None);
    }
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Moved { place: Place::Account }));
}

#[test]
fn a_look_that_found_nothing_to_do_is_remembered_so_that_a_message_is_said_on_time() {
    let thread = Thread::as_written();
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    // The window looks as it ticks, and the book is told of the looks that had nothing to say: a minute of them before the moment, and the first look at the moment is on time.
    for now in (NOON - 60..NOON).step_by(10) {
        book.saw(now);
    }
    assert!(look_at(&mut book, &thread, NOON).is_some(), "it was looked at a moment before, so it is on time");
    // A message that was set after the window had been quiet for a long time has no look before it: the first look is a late one.
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    book.saw(NOON - MOST_QUIET - 10);
    assert_eq!(look_at(&mut book, &thread, NOON), None);
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Overdue), "the window had gone quiet across the moment");
}

#[test]
fn a_message_that_another_window_took_is_held_here_as_one_that_may_have_gone() {
    let thread = Thread::as_written();
    let mut book = Book::default();
    book.set(on_the_clock(NOON)).unwrap();
    book.saw(NOON - 1);
    let said = look_at(&mut book, &thread, NOON).expect("on time");
    // The claim was lost: the other window says it, and this one never does, whatever is looked at after.
    book.taken_elsewhere(&said.id, NOON);
    assert_eq!(book.item().and_then(Later::held), Some(&Held::Unknown));
    assert_eq!(look_at(&mut book, &thread, NOON + 1), None);
    // Of another message nothing is said.
    let revision = book.rev();
    book.taken_elsewhere("other", NOON);
    assert_eq!(book.rev(), revision);
}

#[test]
fn a_span_may_be_written_in_the_units_of_the_other_language() {
    let zone = moscow();
    let now = at(3, 2026, 12, 17, 10, 0);
    let chosen = |words: &str| choose(words, now, &zone, None, "work").map(|chosen| chosen.due - now);
    assert_eq!(chosen("\u{447}\u{435}\u{440}\u{435}\u{437} 2\u{447}"), Ok(7200));
    assert_eq!(chosen("\u{447}\u{435}\u{440}\u{435}\u{437} 90\u{43c}\u{438}\u{43d}"), Ok(5400));
    assert_eq!(chosen("\u{447}\u{435}\u{440}\u{435}\u{437} 1\u{447} 30\u{43c}"), Ok(5400));
    assert_eq!(chosen("\u{447}\u{435}\u{440}\u{435}\u{437} 2\u{434}\u{43d}"), Ok(2 * DAY));
    assert_eq!(chosen("in 2\u{447}\u{430}\u{441}"), Ok(7200));
}

// ---- what is kept -----------------------------------------------------------------------------------------------------------

/// Every key of every object in a JSON text, however deep.
fn keys_of(value: &serde_json::Value, found: &mut std::collections::BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                found.insert(key.clone());
                keys_of(inner, found);
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|inner| keys_of(inner, found)),
        _ => {}
    }
}

#[test]
fn what_is_kept_is_names_times_and_the_persons_words_and_never_a_secret() {
    let mut message = later(NOON, Basis::Reset { which: Which::Week, account: "work".into(), at: NOON - 60 });
    message.chips = vec![SavedChip { start: 4, end: 9, id: "file".into(), label: "spec".into() }];
    message.state = State::Held { why: Held::File { path: "/work/app/spec.md".into(), gone: true }, at: NOON };
    let text = serde_json::to_string(&message).unwrap();
    let mut keys = std::collections::BTreeSet::new();
    keys_of(&serde_json::from_str(&text).unwrap(), &mut keys);
    let allowed = [
        "id", "due", "basis", "by", "which", "account", "at", "words", "chips", "start", "end", "label", "files", "path", "size", "modified", "who", "host", "project", "agent", "session", "model",
        "rights", "mode", "level", "made", "state", "is", "why", "gone",
    ];
    let unexpected: Vec<&String> = keys.iter().filter(|key| !allowed.contains(&key.as_str())).collect();
    assert!(unexpected.is_empty(), "keys that nobody asked for: {unexpected:?}");
    // And what is read back is what was written, whole.
    assert_eq!(serde_json::from_str::<Later>(&text).unwrap(), message);
    // Every state and every hold survives the file.
    for state in [
        State::Waiting,
        State::Sending { at: 5 },
        State::Held { why: Held::Overdue, at: 5 },
        State::Held { why: Held::Moved { place: Place::Conversation }, at: 5 },
        State::Held { why: Held::Limit { until: Some(9) }, at: 5 },
        State::Held { why: Held::Reset { now: None }, at: 5 },
        State::Held { why: Held::Unknown, at: 5 },
    ] {
        let kept = Later { state, ..on_the_clock(NOON) };
        assert_eq!(serde_json::from_str::<Later>(&serde_json::to_string(&kept).unwrap()).unwrap(), kept);
    }
}
