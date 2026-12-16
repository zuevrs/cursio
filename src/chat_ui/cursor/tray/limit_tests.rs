//! What the tray says of where an agent compacts the context by itself and of the room before it: logic only, no window. A point that the agent did not say is no row and no mark; one that it said
//! is a row with its words, the room before it is another row that is never made of what was not counted, and what is left of the window stays its own row. Nothing here pins a size, a colour or
//! a word of the look.

use super::*;

fn usage(used: u64, size: u64) -> chat::Usage {
    chat::Usage { used, size, cost: None }
}

fn value_of<'a>(tray: &'a Tray, probe: &str) -> Option<&'a str> {
    tray.rows.iter().find(|row| row.probe == probe).map(|row| row.value.as_str())
}

fn probes(tray: &Tray) -> Vec<&'static str> {
    tray.rows.iter().map(|row| row.probe).collect()
}

/// What a row says of `tokens`: the one phrase that both of the rows are made with.
fn about(tokens: u64) -> String {
    tr_f!("about {count} tokens", count = cache_hint::about_words(tokens))
}

#[test]
fn a_point_that_the_agent_said_is_a_row_and_a_mark_and_the_room_before_it_is_another_row() {
    let tray = tray_at(&usage(125_000, 270_000), None, Some(237_000));
    assert_eq!(probes(&tray), ["chat-usage-left", "chat-usage-compacts-at", "chat-usage-room"], "what is left of the window, then the point, then the room before it");
    assert_eq!(value_of(&tray, "chat-usage-compacts-at"), Some(about(237_000).as_str()));
    assert_eq!(value_of(&tray, "chat-usage-room"), Some(about(112_000).as_str()));
    assert_eq!(value_of(&tray, "chat-usage-left"), Some(chat::compact(145_000).as_str()), "what is left of the window is its own number, and the room before the point is not it");
    let mark = tray.tick.expect("a mark on the bar where the point is");
    assert!((mark - 237.0 / 270.0).abs() < 1e-4, "the share of the window that the point is: {mark}");
}

#[test]
fn a_point_that_was_not_said_is_no_row_and_no_mark() {
    for usage in [usage(125_000, 270_000), usage(0, 270_000), usage(5_000, 0), usage(0, 0)] {
        let tray = tray_at(&usage, None, None);
        assert_eq!(tray, tray_of(&usage, None), "no point is the tray as it was");
        assert_eq!(tray.tick, None);
        assert!(value_of(&tray, "chat-usage-compacts-at").is_none() && value_of(&tray, "chat-usage-room").is_none(), "{tray:?}");
    }
}

#[test]
fn a_point_with_no_count_is_said_and_no_room_is_made_of_it() {
    // A count of nothing is no count (`Usage::counted`): the whole of the point is not the room of a context that was not counted.
    let tray = tray_at(&usage(0, 270_000), None, Some(237_000));
    assert_eq!(value_of(&tray, "chat-usage-compacts-at"), Some(about(237_000).as_str()));
    assert_eq!(value_of(&tray, "chat-usage-room"), None);
    assert!(tray.tick.is_some(), "the point is where it is, counted or not");
}

#[test]
fn a_count_that_has_reached_the_point_has_no_room_and_the_tray_promises_nothing() {
    for used in [237_000, 250_000, 270_000, 310_000] {
        let tray = tray_at(&usage(used, 270_000), None, Some(237_000));
        assert_eq!(value_of(&tray, "chat-usage-compacts-at"), Some(about(237_000).as_str()), "{used}: the point is still where it was said");
        assert_eq!(value_of(&tray, "chat-usage-room"), None, "{used}: no room is said past the point");
        assert_eq!(tray.note, None, "{used}: and nothing is said in words of what the agent does about it: {:?}", tray.note);
    }
}

#[test]
fn a_point_that_is_not_inside_the_window_is_nothing() {
    for (size, at) in [(270_000, 0), (270_000, 270_000), (270_000, 300_000), (0, 100)] {
        let tray = tray_at(&usage(1_000, size), None, Some(at));
        assert_eq!(tray.tick, None, "{at} of {size}");
        assert_eq!(value_of(&tray, "chat-usage-compacts-at"), None, "{at} of {size}");
        assert_eq!(value_of(&tray, "chat-usage-room"), None, "{at} of {size}");
    }
}

#[test]
fn the_room_is_the_point_less_the_count_and_goes_down_as_the_count_goes_up() {
    let mut rooms = Vec::new();
    for used in [10_000, 100_000, 200_000, 236_000] {
        let tray = tray_at(&usage(used, 270_000), None, Some(237_000));
        assert_eq!(value_of(&tray, "chat-usage-room"), Some(about(237_000 - used).as_str()), "{used}");
        rooms.push(237_000 - used);
    }
    assert!(rooms.windows(2).all(|pair| pair[0] > pair[1]), "{rooms:?}");
}

#[test]
fn the_words_of_the_point_are_said_in_the_language_of_the_window() {
    let english = tray_at(&usage(125_000, 270_000), None, Some(237_000));
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let russian = tray_at(&usage(125_000, 270_000), None, Some(237_000));
    for probe in ["chat-usage-compacts-at", "chat-usage-room"] {
        let (said, own) = (english.rows.iter().find(|row| row.probe == probe).expect("a row"), russian.rows.iter().find(|row| row.probe == probe).expect("a row"));
        assert_ne!(said.name, own.name, "{probe}: the name has its Russian row");
        assert_ne!(said.value, own.value, "{probe}: so has the phrase of the number, with its unit");
    }
}
