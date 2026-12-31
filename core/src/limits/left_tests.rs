//! The switch that turns every bar of a plan's limits from what is used to what is left (`limits_left`, b2780): the figure, the fill and the words of a bar follow it from one place
//! (`Part::shown_percent`, `Part::shown_fill`, `Said::brief`), and the key of the file reads and writes as the other switches' do. What the card, the line under the field and the rail
//! draw of it is held where they are (`controls/limits_card.rs`, `settings_ui/window_tests/limits_left_row.rs`).

use super::*;

const TEN: i64 = 1_791_799_200;

/// What an agent told: the 5 hours used `five` per cent with two hours to go, and the week `week` per cent with three days.
fn told(five: f32, week: f32) -> Said {
    let limits = Limits {
        pools: Vec::new(),
        five_hour: Some(Window { used: five, resets_at: TEN + 7200 }),
        week: Some(Window { used: week, resets_at: TEN + 3 * 86_400 }),
        month: None,
        seen_at: TEN,
        plan: None,
    };
    said(&limits, TEN, 0).expect("both windows are live")
}

fn near_by(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn the_bars_say_what_is_used_until_the_person_asks_for_what_is_left() {
    let said = told(42.9, 15.0);
    let five = said.five.as_ref().unwrap();
    assert!(!showing_left(), "off unless it was asked for");
    assert_eq!(five.shown_percent(), 42, "what the card says is used: cut, not rounded");
    assert!(near_by(five.shown_fill(), 0.429), "{}", five.shown_fill());
    set_showing_left(true);
    assert!(showing_left());
    assert_eq!(five.shown_percent(), 58, "a hundred less what the card says is used");
    assert!(near_by(five.shown_fill(), 0.571), "the bar is as full as what is left: {}", five.shown_fill());
    set_showing_left(false);
    assert_eq!(five.shown_percent(), 42, "and back");
    assert_eq!(five.percent, 42, "what is used is never changed by what is shown: the levels and the rules go by it");
}

#[test]
fn what_is_shown_and_what_is_used_make_a_hundred_at_every_figure_and_the_bar_stays_in_its_track() {
    set_showing_left(true);
    for used in [0.0, 0.4, 1.0, 44.6, 50.0, 79.9, 80.0, 99.9, 100.0] {
        let said = told(used, 0.0);
        let part = said.five.as_ref().unwrap();
        assert_eq!(part.shown_percent() + part.percent, 100, "{used} used");
        assert!((0.0..=1.0).contains(&part.shown_fill()), "{used}: the fill is in the bar");
        assert!(near_by(part.shown_fill() + part.fill, 1.0), "{used}: the two fills fill the bar between them");
    }
    // A figure that a hostile file made too large is held in the bar, not past it.
    let past = Part { percent: 250, fill: 2.5, pace: Pace::On, resets_in: "1h".into(), at: "17:00".into() };
    assert_eq!((past.shown_percent(), past.shown_fill()), (0, 0.0));
}

#[test]
fn a_line_of_windows_says_left_in_a_word_when_left_is_asked_for_and_keeps_the_pace_word() {
    let said = told(42.0, 15.0);
    assert_eq!(said.brief(), "5h 42% \u{b7} week 15%");
    set_showing_left(true);
    assert_eq!(said.brief(), "5h 58% left \u{b7} week 85% left");
    let fast = told(90.0, 15.0);
    assert!(fast.brief().starts_with("5h 10% left (over pace) \u{b7} week 85% left"), "{}", fast.brief());
}

#[test]
fn what_is_left_for_the_chip_and_the_tip_is_the_same_whatever_the_bars_say() {
    let said = told(42.0, 15.0);
    let used = (left_words(&said), left_tip(&said));
    set_showing_left(true);
    assert_eq!((left_words(&said), left_tip(&said)), used, "the chip already says what is left, and it says it the one way");
}

#[test]
fn the_key_is_off_by_default_reads_when_the_file_says_so_and_a_pick_writes_it_both_ways() {
    assert!(!crate::config::Config::default().limits_left);
    assert!(!crate::config::Config::parse("").unwrap().limits_left);
    assert!(crate::config::Config::parse("limits_left = true\n").unwrap().limits_left);
    for on in [true, false] {
        let text = crate::config_edit::apply("", &crate::config_edit::Pick::LimitsLeft(on).changes()).expect("a flat key can be written");
        assert!(text.contains(&format!("limits_left = {on}")), "{text}");
        assert_eq!(crate::config::Config::parse(&text).unwrap().limits_left, on);
    }
}

#[test]
fn the_answer_of_a_test_is_kept_by_its_thread_so_that_no_other_test_sees_it() {
    set_showing_left(true);
    assert!(!std::thread::spawn(showing_left).join().unwrap(), "another thread (another test) has its own answer");
    assert!(showing_left());
}
