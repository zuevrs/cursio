//! What the Thread knows of the time of its messages, as data: how a day is worded (the line between two days; the time of a message is said by its
//! buttons, `rows::clock_words`, and no longer by a label over it: the clock alone for a moment of today, and its day before the clock for an earlier one,
//! fix320), and which messages are stamped at all (only one that was seen to come, never one that was told again).

use super::*;
use crate::chat::Item;

fn at(secs: i64) -> SystemTime {
    if secs >= 0 { UNIX_EPOCH + Duration::from_secs(secs as u64) } else { UNIX_EPOCH - Duration::from_secs((-secs) as u64) }
}

/// 2026-10-28 14:07:30 UTC.
const OCT_28: i64 = 1_793_196_450;

fn utc(_: SystemTime) -> i64 {
    0
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), files: Vec::new(), queued: false }
}

fn waiting(text: &str) -> Item {
    Item::User { text: text.into(), files: Vec::new(), queued: true }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn tool() -> Item {
    Item::Note { text: "a note".into(), bad: false }
}

/// A view that began at `t0` with `len` items in the Thread, and the clock the tests move.
fn view(len: usize) -> (Whens, Instant) {
    let t0 = Instant::now();
    (Whens::begin(len, t0), t0)
}

fn later(t0: Instant, ms: u64) -> Instant {
    t0 + Duration::from_millis(ms)
}

/// The messages come one at a time, as they do when the window looks: the view looks after each of them, `step` ms apart from 5 s on.
fn come(whens: &mut Whens, items: &mut Vec<Item>, t0: Instant, told: Vec<Item>) {
    for item in told {
        items.push(item);
        let step = items.len() as u64;
        whens.look(items, 0, 0, later(t0, 5_000 + step * 10), at(OCT_28 + step as i64));
    }
}

#[test]
fn the_day_is_the_one_on_the_wall_of_the_person_not_the_one_of_greenwich() {
    let now = at(OCT_28);
    let east = |_: SystemTime| 3 * 3600;
    // 22:30 at Greenwich is half past one of the next day three hours east of it: the same moment is yesterday's by then.
    let late = at(OCT_28 + 8 * 3600 + 23 * 60);
    assert_eq!(day_words(now, now, &east), "Today");
    assert_eq!(day_words(at(OCT_28), late, &east), "Yesterday");
    assert_eq!(day_words(at(OCT_28), late, &utc), "Today");
}

#[test]
fn midnight_is_the_start_of_the_next_day_to_the_second() {
    let midnight = (OCT_28 / 86_400 + 1) * 86_400;
    let (before, after) = (at(midnight - 1), at(midnight));
    assert_ne!(day_of(before, &utc), day_of(after, &utc));
    assert_eq!(day_words(before, after, &utc), "Yesterday");
}

/// Seconds since 1970 at a time of the UTC clock.
fn utc_at(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    zone::days_from_civil(year, month, day) * zone::DAY + hour * 3600 + minute * 60
}

#[test]
fn a_night_in_which_the_clock_is_set_back_is_two_days_and_not_a_day_of_twenty_five_hours() {
    // Summer time ends at 01:00 UTC on the 25th of October: the clock is two hours ahead of UTC until then and one hour after it.
    let switch = at(utc_at(2026, 10, 25, 1, 0));
    let zone = move |moment: SystemTime| if moment < switch { 2 * 3600 } else { 3600 };
    let now = at(utc_at(2026, 10, 27, 12, 0));
    // 23:30 on the wall of the 25th and 00:30 on the wall of the 26th are an hour apart and two days.
    let (late_25th, early_26th) = (at(utc_at(2026, 10, 25, 22, 30)), at(utc_at(2026, 10, 25, 23, 30)));
    assert_eq!(day_words(late_25th, now, &zone), "Oct 25");
    assert_eq!(day_words(early_26th, now, &zone), "Yesterday");
    // Before the change the same wall hour is read with the other offset: 23:30 UTC on the 24th is 01:30 of the 25th.
    assert_eq!(day_words(at(utc_at(2026, 10, 24, 23, 30)), now, &zone), "Oct 25");
}

#[test]
fn what_is_said_between_days_is_today_yesterday_or_the_date_and_a_time_before_1970_does_not_break_it() {
    let now = at(OCT_28);
    assert_eq!(day_words(now, now, &utc), "Today");
    assert_eq!(day_words(at(OCT_28 - 86_400), now, &utc), "Yesterday");
    assert_eq!(day_words(at(OCT_28 - 2 * 86_400), now, &utc), "Oct 26");
    assert_eq!(day_words(at(OCT_28 - 400 * 86_400), now, &utc), "Sep 23, 2025");
    // A clock that was never set says 1969: no panic, and a date that is still a date.
    assert_eq!(day_words(at(-1), now, &utc), "Dec 31, 1969");
}

#[test]
fn a_time_of_an_earlier_day_says_its_day_before_the_clock_and_one_of_today_or_not_yet_says_the_clock_alone() {
    let now = at(utc_at(2026, 11, 10, 9, 22));
    let said = |year, month, day, hour, minute| at(utc_at(year, month, day, hour, minute));
    // Today, from its first minute to its last (a moment later in the day than now is not yet, and is still the clock): as it always was.
    assert_eq!(clock_words(said(2026, 11, 10, 9, 22), now, &utc), "09:22");
    assert_eq!(clock_words(said(2026, 11, 10, 0, 0), now, &utc), "00:00");
    assert_eq!(clock_words(said(2026, 11, 10, 23, 59), now, &utc), "23:59");
    // The day before today says `Yesterday`, as the line between two days does, and the clock after a comma (mended to the new fact: it said its date, `Nov 9, 23:59`).
    assert_eq!(clock_words(said(2026, 11, 9, 23, 59), now, &utc), "Yesterday, 23:59", "yesterday, to its last minute");
    assert_eq!(clock_words(said(2026, 11, 9, 0, 0), now, &utc), "Yesterday, 00:00", "and from its first");
    // An older day of this year: the short month and the day, a comma, the clock.
    assert_eq!(clock_words(said(2026, 11, 8, 14, 53), now, &utc), "Nov 8, 14:53");
    assert_eq!(clock_words(said(2026, 1, 1, 0, 0), now, &utc), "Jan 1, 00:00", "the first minute of the year is of this year");
    // Another year: the year follows the day, and a comma the year.
    assert_eq!(clock_words(said(2025, 11, 8, 14, 53), now, &utc), "Nov 8, 2025, 14:53");
    assert_eq!(clock_words(said(2025, 12, 31, 23, 59), now, &utc), "Dec 31, 2025, 23:59", "the last minute of last year");
    // The 1st of January against the 31st of December: yesterday is of another year and is still `Yesterday` (mended to the new fact: it said `Dec 31, 2026, 23:50`), the day
    // before it says its year, and what is said on the 1st is today's.
    let new_year = said(2027, 1, 1, 0, 5);
    assert_eq!(clock_words(said(2026, 12, 31, 23, 50), new_year, &utc), "Yesterday, 23:50");
    assert_eq!(clock_words(said(2026, 12, 30, 23, 50), new_year, &utc), "Dec 30, 2026, 23:50");
    assert_eq!(clock_words(said(2027, 1, 1, 0, 1), new_year, &utc), "00:01");
    // A moment ahead of now, of a day or a year that is to come (a clock that is behind): the clock alone, never a date that has not been.
    assert_eq!(clock_words(said(2026, 11, 11, 8, 0), now, &utc), "08:00");
    assert_eq!(clock_words(said(2027, 3, 4, 8, 0), now, &utc), "08:00");
    // A clock that was never set says 1969: no panic, and a day that is still a day.
    assert_eq!(clock_words(at(-1), now, &utc), "Dec 31, 1969, 23:59");
}

/// The time that the corner of a message says, by how far back it was said: a table of the moment, what the clock of the person says now, and the words.
#[test]
fn the_time_of_a_message_reads_by_how_far_back_it_was_said() {
    let now = at(utc_at(2026, 12, 15, 14, 30));
    let table = [
        ("a moment ago", utc_at(2026, 12, 15, 14, 29), "14:29"),
        ("this morning", utc_at(2026, 12, 15, 9, 5), "09:05"),
        ("the first minute of today", utc_at(2026, 12, 15, 0, 0), "00:00"),
        ("the last minute of yesterday", utc_at(2026, 12, 14, 23, 59), "Yesterday, 23:59"),
        ("yesterday at noon", utc_at(2026, 12, 14, 12, 0), "Yesterday, 12:00"),
        ("the first minute of yesterday", utc_at(2026, 12, 14, 0, 0), "Yesterday, 00:00"),
        ("the day before yesterday", utc_at(2026, 12, 13, 18, 45), "Dec 13, 18:45"),
        ("last week", utc_at(2026, 12, 8, 10, 0), "Dec 8, 10:00"),
        ("the start of this year", utc_at(2026, 1, 1, 0, 0), "Jan 1, 00:00"),
        ("the last minute of last year", utc_at(2025, 12, 31, 23, 59), "Dec 31, 2025, 23:59"),
        ("a year ago", utc_at(2025, 12, 15, 14, 30), "Dec 15, 2025, 14:30"),
        ("a clock that is a minute ahead", utc_at(2026, 12, 15, 14, 31), "14:31"),
    ];
    for (what, said, words) in table {
        assert_eq!(clock_words(at(said), now, &utc), words, "{what}");
    }
    // It is always the clock of the person that is read: three hours east of Greenwich the same moments are a day later on the wall.
    let east = |_: SystemTime| 3 * 3600;
    assert_eq!(clock_words(at(utc_at(2026, 12, 14, 21, 30)), now, &east), "00:30", "21:30 at Greenwich is half past midnight of today there");
    assert_eq!(clock_words(at(utc_at(2026, 12, 14, 20, 59)), now, &east), "Yesterday, 23:59", "and a minute before is the end of yesterday");
}

#[test]
fn the_day_of_a_time_is_the_one_on_the_wall_of_the_person_at_that_moment_and_today_is_the_one_on_it_at_now() {
    let now = at(utc_at(2026, 11, 10, 9, 22));
    let (east, west) = (|_: SystemTime| 3 * 3600, |_: SystemTime| -5 * 3600);
    // 22:30 at Greenwich on the 9th is half past one on the wall of the 10th three hours east of it: today there, and yesterday at Greenwich.
    let late = at(utc_at(2026, 11, 9, 22, 30));
    assert_eq!(clock_words(late, now, &utc), "Yesterday, 22:30");
    assert_eq!(clock_words(late, now, &east), "01:30");
    assert_eq!(clock_words(late, now, &west), "Yesterday, 17:30");
    // 03:00 at Greenwich on the 10th is still 22:00 of the 9th five hours west of it: yesterday there, and today at Greenwich.
    let early = at(utc_at(2026, 11, 10, 3, 0));
    assert_eq!(clock_words(early, now, &utc), "03:00");
    assert_eq!(clock_words(early, now, &west), "Yesterday, 22:00");
    // Summer time begins at 01:00 UTC on the 28th of March: one hour ahead of UTC until then and two after it. Now is asked for its own offset and not the
    // moment's: 22:30 UTC on the 28th is half past midnight of the 29th, and with the moment's offset it would still be the 28th and say nothing.
    let switch = at(utc_at(2027, 3, 28, 1, 0));
    let zone = move |moment: SystemTime| if moment < switch { 3600 } else { 2 * 3600 };
    let now = at(utc_at(2027, 3, 28, 22, 30));
    assert_eq!(clock_words(at(utc_at(2027, 3, 28, 0, 30)), now, &zone), "Yesterday, 01:30");
    assert_eq!(clock_words(at(utc_at(2027, 3, 28, 21, 30)), now, &zone), "Yesterday, 23:30", "an hour before now, and on the wall the day before it");
    assert_eq!(clock_words(now, now, &zone), "00:30", "and now is today to itself");
}

#[test]
fn a_message_that_comes_while_the_view_looks_has_the_time_that_it_came_at() {
    let (mut whens, t0) = view(0);
    let items = vec![user("fix the build"), said("on it")];
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    assert_eq!((whens.of(0, &items), whens.of(1, &items)), (Some(at(OCT_28)), Some(at(OCT_28))));
    // A later one has its own, and the first keeps what it had.
    let mut items = items;
    items.push(user("and the tests"));
    whens.look(&items, 0, 0, later(t0, 65_000), at(OCT_28 + 60));
    assert_eq!(whens.of(2, &items), Some(at(OCT_28 + 60)));
    assert_eq!(whens.of(0, &items), Some(at(OCT_28)));
}

#[test]
fn what_was_in_the_thread_when_the_view_began_has_no_time_and_never_gets_one() {
    let (mut whens, t0) = view(3);
    let mut items = vec![user("one"), said("two"), user("three")];
    whens.look(&items, 0, 0, later(t0, 9_000), at(OCT_28));
    assert_eq!((whens.of(0, &items), whens.of(1, &items), whens.of(2, &items)), (None, None, None));
    // The first that comes after has one.
    items.push(said("four"));
    whens.look(&items, 0, 0, later(t0, 10_000), at(OCT_28 + 10));
    assert_eq!(whens.of(3, &items), Some(at(OCT_28 + 10)));
    assert_eq!(whens.of(0, &items), None, "an old message is not stamped by a look from the top");
}

#[test]
fn the_rows_of_a_session_that_was_told_again_have_no_time_whatever_the_view_had_made_of_them() {
    let (mut whens, t0) = view(0);
    // The agent said the session's rows one by one and the view looked after each (no burst, no first moments): they are stamped.
    let mut items = vec![user("old question")];
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    items.push(said("old answer"));
    whens.look(&items, 0, 0, later(t0, 5_100), at(OCT_28));
    assert!(whens.of(0, &items).is_some());
    // Then `Event::Resumed` says that those two were history: none of it came while the window looked.
    whens.look(&items, 0, 2, later(t0, 5_200), at(OCT_28));
    assert_eq!((whens.of(0, &items), whens.of(1, &items)), (None, None));
    items.push(user("a new one"));
    whens.look(&items, 0, 2, later(t0, 9_000), at(OCT_28 + 4));
    assert_eq!(whens.of(2, &items), Some(at(OCT_28 + 4)));
}

#[test]
fn nothing_is_stamped_in_the_first_moments_of_a_view_because_that_is_when_a_late_window_is_told_everything_again() {
    let (mut whens, t0) = view(0);
    let items = vec![user("told again")];
    whens.look(&items, 0, 0, later(t0, ATTACH.as_millis() as u64 - 1), at(OCT_28));
    assert_eq!(whens.of(0, &items), None);
    // It stays without a time when the view is older, and the next message is stamped.
    let mut items = items;
    whens.look(&items, 0, 0, later(t0, ATTACH.as_millis() as u64 + 1), at(OCT_28 + 3));
    assert_eq!(whens.of(0, &items), None);
    items.push(said("live"));
    whens.look(&items, 0, 0, later(t0, ATTACH.as_millis() as u64 + 2), at(OCT_28 + 4));
    assert_eq!(whens.of(1, &items), Some(at(OCT_28 + 4)));
}

#[test]
fn a_look_that_finds_more_than_two_new_messages_is_a_conversation_told_again_and_stamps_none_of_them() {
    let (mut whens, t0) = view(0);
    let mut items = vec![user("a"), said("b")];
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    assert!(whens.of(1, &items).is_some());
    // The agent is asked for the whole of it again after a lost connection: five messages come at once.
    items.extend([user("c"), said("d"), user("e"), said("f"), user("g")]);
    whens.look(&items, 0, 0, later(t0, 50_000), at(OCT_28 + 45));
    for place in 2..7 {
        assert_eq!(whens.of(place, &items), None, "place {place}");
    }
    // What came before the burst keeps its time, and what comes after it is stamped as ever.
    assert_eq!(whens.of(0, &items), Some(at(OCT_28)));
    items.push(said("h"));
    whens.look(&items, 0, 0, later(t0, 51_000), at(OCT_28 + 46));
    assert_eq!(whens.of(7, &items), Some(at(OCT_28 + 46)));
}

#[test]
fn a_thread_that_began_again_forgets_every_time_and_holds_the_first_moments_off_again() {
    let (mut whens, t0) = view(0);
    let items = vec![user("a")];
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    assert!(whens.of(0, &items).is_some());
    whens.restart(1, later(t0, 6_000));
    assert_eq!(whens.of(0, &items), None);
    let mut items = items;
    items.push(said("the rest of what was told again"));
    whens.look(&items, 0, 0, later(t0, 6_100), at(OCT_28 + 6));
    assert_eq!(whens.of(1, &items), None, "inside the first moments of the new start");
}

#[test]
fn a_message_that_waited_for_its_turn_has_a_time_from_the_moment_the_agent_took_it() {
    let (mut whens, t0) = view(0);
    let mut items = vec![user("first"), said("working"), waiting("and then this")];
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    assert_eq!(whens.of(2, &items), None, "it has no row of the conversation, and no time");
    // The agent takes it: the same place is a message from now on.
    items[2] = user("and then this");
    whens.look(&items, 0, 0, later(t0, 30_000), at(OCT_28 + 25));
    assert_eq!(whens.of(2, &items), Some(at(OCT_28 + 25)));
}

#[test]
fn a_message_that_was_taken_out_and_put_at_the_end_of_the_queue_does_not_wear_the_time_of_the_one_that_stood_there() {
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    come(&mut whens, &mut items, t0, vec![user("one"), user("two"), said("three")]);
    assert_eq!(whens.of(1, &items), Some(at(OCT_28 + 2)));
    // A steered message goes out of the middle: what was behind it moves up one place.
    items.remove(1);
    items.push(waiting("two"));
    whens.look(&items, 0, 0, later(t0, 6_000), at(OCT_28 + 10));
    assert_eq!(whens.of(0, &items), Some(at(OCT_28 + 1)));
    assert_eq!(whens.of(1, &items), None, "an answer moved up into the place that the user's words had: the stamp was of the words");
    assert_eq!(whens.of(2, &items), None, "a message that waits has no row and no time");
    // The agent takes it: it is a message from that moment, and its time is that one.
    items[2] = user("two");
    whens.look(&items, 0, 0, later(t0, 20_000), at(OCT_28 + 20));
    assert_eq!(whens.of(2, &items), Some(at(OCT_28 + 20)));
}

#[test]
fn a_message_that_was_taken_back_leaves_nothing_behind_for_the_one_that_takes_its_place() {
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    come(&mut whens, &mut items, t0, vec![user("one"), said("two"), user("three")]);
    items.truncate(1);
    whens.look(&items, 0, 0, later(t0, 6_000), at(OCT_28 + 10));
    items.push(user("another three"));
    whens.look(&items, 0, 0, later(t0, 7_000), at(OCT_28 + 11));
    assert_eq!(whens.of(1, &items), Some(at(OCT_28 + 11)), "its own time, not the one that stood there");
    assert_eq!(whens.of(0, &items), Some(at(OCT_28 + 1)));
}

#[test]
fn only_what_the_user_said_and_what_the_agent_said_has_a_time() {
    let (mut whens, t0) = view(0);
    let items = vec![tool(), user("a"), tool(), said("b"), waiting("c")];
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    let known: Vec<usize> = (0..items.len()).filter(|&place| whens.of(place, &items).is_some()).collect();
    assert_eq!(known, vec![1, 3]);
}

#[test]
fn the_message_before_one_is_the_nearest_with_a_time_and_a_message_that_was_not_seen_to_come_is_not_one() {
    let (mut whens, t0) = view(2);
    let mut items = vec![user("old"), said("old answer")];
    items.push(user("first live"));
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    items.extend([tool(), said("an answer"), user("next")]);
    whens.look(&items, 0, 0, later(t0, 5_001), at(OCT_28 + 1));
    assert_eq!(whens.before(2, &items), None, "the old ones have no time to stand for");
    assert_eq!(whens.before(4, &items), Some((2, at(OCT_28))));
    assert_eq!(whens.before(5, &items), Some((4, at(OCT_28 + 1))));
}

#[test]
fn a_conversation_of_fifty_thousand_messages_costs_a_look_what_the_new_ones_cost() {
    let (mut whens, t0) = view(0);
    let mut items: Vec<Item> = Vec::new();
    for round in 0..25_000u64 {
        items.push(user(&format!("question {round}")));
        whens.look(&items, 0, 0, later(t0, 5_000 + round * 3), at(OCT_28 + round as i64));
        items.push(said(&format!("answer {round}")));
        whens.look(&items, 0, 0, later(t0, 5_001 + round * 3), at(OCT_28 + round as i64));
    }
    assert_eq!(whens.at.len(), 50_000);
    // A look with nothing new looks at the end of the items, not at all of them: this one must not cost a second.
    let began = Instant::now();
    for step in 0..2_000u64 {
        whens.look(&items, 0, 0, later(t0, 500_000 + step), at(OCT_28 + 90_000));
    }
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "2,000 looks took {:?}", began.elapsed());
    assert_eq!(whens.of(49_999, &items), Some(at(OCT_28 + 24_999)));
}

#[test]
fn a_message_of_family_emoji_flags_accents_and_right_to_left_letters_keeps_its_time() {
    let (mut whens, t0) = view(0);
    let items = vec![
        user("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466} \u{1F1FA}\u{1F1E6} cafe\u{301} \u{5E9}\u{5DC}\u{5D5}\u{5DD}"),
        said("\u{627}\u{644}\u{633}\u{644}\u{627}\u{645}"),
    ];
    whens.look(&items, 0, 0, later(t0, 5_000), at(OCT_28));
    assert_eq!((whens.of(0, &items), whens.of(1, &items)), (Some(at(OCT_28)), Some(at(OCT_28))));
}

#[test]
fn an_empty_thread_and_a_look_past_its_end_do_nothing() {
    let (mut whens, t0) = view(0);
    whens.look(&[], 0, 0, later(t0, 5_000), at(OCT_28));
    whens.look(&[user("x")], 9, 4, later(t0, 5_001), at(OCT_28));
    assert_eq!(whens.of(0, &[user("x")]), None);
    assert_eq!(whens.of(usize::MAX, &[]), None);
    assert_eq!(whens.before(usize::MAX, &[]), None);
}

// ---- the line between two days (`t7`) ---------------------------------------------------------------------------------------------------

/// The first second of 2026-10-29 by the UTC clock: the midnight after `OCT_28`.
const OCT_29: i64 = OCT_28 - (14 * 3600 + 7 * 60 + 30) + 86_400;

/// A message that came at `secs` (by the wall clock) and was seen to come `ms` after the view began.
fn stamp(whens: &mut Whens, items: &mut Vec<Item>, t0: Instant, item: Item, ms: u64, secs: i64) {
    items.push(item);
    whens.look(items, 0, 0, later(t0, ms), at(secs));
}

#[test]
fn the_first_message_of_a_new_day_begins_it_and_the_first_message_of_the_thread_never_does() {
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    stamp(&mut whens, &mut items, t0, user("one"), 5_000, OCT_28);
    stamp(&mut whens, &mut items, t0, said("two"), 5_100, OCT_28 + 60);
    stamp(&mut whens, &mut items, t0, user("three"), 5_200, OCT_29 + 300);
    stamp(&mut whens, &mut items, t0, said("four"), 5_300, OCT_29 + 360);
    let day = |place: usize| whens.begins_day(place, &items, &utc);
    assert_eq!(day(0), None, "never a line before the first message");
    assert_eq!(day(1), None, "the same day as the one before it");
    assert_eq!(day(2), Some(at(OCT_29 + 300)), "the first message after midnight begins the day");
    assert_eq!(day(3), None, "and the one after it does not");
    assert_eq!(day(4), None, "a place past the end has nothing");
}

#[test]
fn midnight_to_the_second_is_the_other_day_and_one_second_before_it_is_not() {
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    stamp(&mut whens, &mut items, t0, user("late"), 5_000, OCT_29 - 3);
    stamp(&mut whens, &mut items, t0, said("just before"), 5_100, OCT_29 - 1);
    stamp(&mut whens, &mut items, t0, user("just after"), 5_200, OCT_29);
    assert_eq!(whens.begins_day(1, &items, &utc), None);
    assert_eq!(whens.begins_day(2, &items, &utc), Some(at(OCT_29)));
}

#[test]
fn a_message_with_no_time_has_no_line_and_is_passed_over_by_the_one_after_it() {
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    stamp(&mut whens, &mut items, t0, user("one"), 5_000, OCT_28);
    // Something that was never stamped (a note) stands between the days: the line is for the message that has a time.
    items.push(tool());
    stamp(&mut whens, &mut items, t0, user("next day"), 5_100, OCT_29 + 5);
    assert_eq!(whens.begins_day(1, &items, &utc), None, "a note has no time and so no line");
    assert_eq!(whens.begins_day(2, &items, &utc), Some(at(OCT_29 + 5)), "the nearest message before it with a time is the one that is compared");
}

#[test]
fn a_thread_whose_old_messages_have_no_time_has_no_line_for_the_first_one_that_has_one() {
    // A session that was resumed: what was in the Thread when the view began has no time and never gets one, so a day is never guessed for it.
    let t0 = Instant::now();
    let mut items = vec![user("old one"), said("old answer"), user("old two")];
    let mut whens = Whens::begin(items.len(), t0);
    stamp(&mut whens, &mut items, t0, user("first of this run"), 5_000, OCT_29 + 10);
    assert_eq!(whens.begins_day(3, &items, &utc), None, "nothing before it has a time to be another day than");
    stamp(&mut whens, &mut items, t0, said("answer"), 5_100, OCT_29 + 70);
    assert_eq!(whens.begins_day(4, &items, &utc), None);
}

#[test]
fn a_thread_that_began_again_forgets_the_days_with_the_times() {
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    stamp(&mut whens, &mut items, t0, user("one"), 5_000, OCT_28);
    stamp(&mut whens, &mut items, t0, user("two"), 5_100, OCT_29 + 5);
    assert!(whens.begins_day(1, &items, &utc).is_some());
    whens = Whens::begin(items.len(), later(t0, 6_000));
    assert_eq!(whens.begins_day(1, &items, &utc), None);
}

#[test]
fn the_day_is_the_day_on_the_wall_of_the_person_wherever_the_person_is() {
    // 09:59 and 10:01 UTC are 23:59 and 00:01 at 14 hours east: two days. At 11 hours west they are 22:59 and 23:01 of the day before: one.
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    stamp(&mut whens, &mut items, t0, user("one"), 5_000, OCT_29 + 9 * 3600 + 59 * 60);
    stamp(&mut whens, &mut items, t0, user("two"), 5_100, OCT_29 + 10 * 3600 + 60);
    assert_eq!(whens.begins_day(1, &items, &|_| 14 * 3600), Some(at(OCT_29 + 10 * 3600 + 60)));
    assert_eq!(whens.begins_day(1, &items, &|_| -11 * 3600), None);
    assert_eq!(whens.begins_day(1, &items, &utc), None);
}

#[test]
fn a_day_of_twenty_five_hours_is_one_day_and_the_hour_that_comes_twice_does_not_make_a_second_one() {
    // Summer time ends at 01:00 UTC on the 25th of October: two hours ahead of UTC until then, one hour after it.
    let switch = at(utc_at(2026, 10, 25, 1, 0));
    let zone = move |moment: SystemTime| if moment < switch { 2 * 3600 } else { 3600 };
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    // 00:30 on the wall of the 25th (22:30 UTC the evening before), then 23:59 of the same day on the wall, 24 hours and 29 minutes later.
    stamp(&mut whens, &mut items, t0, user("early"), 5_000, utc_at(2026, 10, 24, 22, 30));
    stamp(&mut whens, &mut items, t0, user("late"), 5_100, utc_at(2026, 10, 25, 22, 59));
    stamp(&mut whens, &mut items, t0, user("next"), 5_200, utc_at(2026, 10, 25, 23, 0));
    assert_eq!(whens.begins_day(1, &items, &zone), None, "more than twenty-four hours apart and still the 25th by the wall");
    assert_eq!(whens.begins_day(2, &items, &zone), Some(at(utc_at(2026, 10, 25, 23, 0))), "00:00 on the 26th by the wall");
}

#[test]
fn messages_of_family_emoji_flags_accents_and_right_to_left_letters_have_the_line_like_any_other() {
    let (mut whens, t0) = view(0);
    let mut items = Vec::new();
    stamp(&mut whens, &mut items, t0, user("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{1F1F7}\u{1F1FA} cafe\u{301}"), 5_000, OCT_28);
    stamp(&mut whens, &mut items, t0, user("\u{5E9}\u{5DC}\u{5D5}\u{5DD}"), 5_100, OCT_29 + 5);
    assert_eq!(whens.begins_day(1, &items, &utc), Some(at(OCT_29 + 5)));
}

#[test]
fn a_conversation_of_fifty_thousand_messages_asks_for_a_line_at_the_cost_of_a_look() {
    let items: Vec<Item> = (0..50_000).map(|n| user(&format!("message {n}"))).collect();
    let t0 = Instant::now();
    let whens = Whens::begin(items.len(), t0);
    let started = Instant::now();
    for place in (0..50_000).step_by(997) {
        assert_eq!(whens.begins_day(place, &items, &utc), None);
    }
    assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "asking for a few lines of a long Thread does not walk it: {:?}", started.elapsed());
}
