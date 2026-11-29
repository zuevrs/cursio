//! What the window of the install says for each event of the installer: the words, the bar and the buttons, with no window made.

use super::*;

fn copying(done: u64, total: u64, in_home: bool) -> Event {
    Event::Copying { done, total, in_home }
}

#[test]
fn a_copy_in_progress_says_where_to_and_how_far_and_has_a_bar_and_no_button() {
    let shown = shown(&copying(42, 100, false));
    assert_eq!(shown.headline, "Installing Cursio");
    assert_eq!(shown.line, "Copying to Applications – 42 %");
    assert_eq!(shown.bar, Some(0.42));
    assert!(shown.asks.is_empty() && !shown.problem);
}

#[test]
fn a_copy_into_the_home_folder_says_so_in_a_sentence_of_its_own() {
    assert_eq!(shown(&copying(7, 100, true)).line, "Copying to your Applications folder – 7 %");
}

#[test]
fn the_bar_and_the_number_stop_short_of_the_end_until_the_copy_is_opened() {
    let almost = shown(&copying(100, 100, false));
    assert_eq!(almost.line, "Copying to Applications – 99 %");
    assert!(almost.bar.is_some_and(|bar| bar < 1.0), "a full bar while things are still being done is a lie: {:?}", almost.bar);
    assert_eq!(shown(&copying(0, 0, false)).bar, Some(0.0), "nothing to copy is an empty bar and no division by nothing");
    assert!(shown(&copying(500, 100, false)).bar.is_some_and(|bar| bar <= 1.0));
}

#[test]
fn an_opened_copy_says_it_is_being_opened_with_a_full_bar() {
    for (event, line) in [
        (Event::Opening { already: None, in_home: false }, "Installed in Applications"),
        (Event::Opening { already: None, in_home: true }, "Installed in your Applications folder"),
        (Event::Opening { already: Some(Already::Same), in_home: false }, "It is in Applications already"),
        (Event::Opening { already: Some(Already::Same), in_home: true }, "It is in your Applications folder already"),
        (Event::Opening { already: Some(Already::Newer("0.1.0-alpha.12".into())), in_home: false }, "Cursio 0.1.0-alpha.12 is in Applications already"),
        (Event::Opening { already: Some(Already::Newer("0.1.0-alpha.12".into())), in_home: true }, "Cursio 0.1.0-alpha.12 is in your Applications folder already"),
    ] {
        let shown = shown(&event);
        assert_eq!((shown.headline.as_str(), shown.line.as_str(), shown.bar), ("Opening Cursio", line, Some(1.0)), "{event:?}");
        assert!(shown.asks.is_empty());
    }
}

#[test]
fn a_copy_that_is_open_says_so_and_is_no_fault() {
    let shown = shown(&Event::Stuck(Stuck::Running { version: "0.1.0-alpha.8".into() }));
    assert_eq!(shown.headline, "Cursio is open");
    assert_eq!(shown.line, "Quit it, then try again. Nothing was changed.");
    assert_eq!(shown.asks, [Ask::TryAgain, Ask::OpenFromImage]);
    assert!(shown.bar.is_none(), "a window that asks has no bar");
    assert!(!shown.problem, "an open Cursio is not a fault, so its line is not in the colour of one");
}

#[test]
fn too_little_room_says_how_much_is_needed_and_how_much_is_free() {
    let shown = shown(&Event::Stuck(Stuck::NoRoom { needed: 130_800_001, free: 12_900_000, in_home: false }));
    assert_eq!(shown.headline, "Not enough room");
    assert_eq!(shown.line, "Cursio needs 131 MB free, and this Mac has 12 MB.");
    assert_eq!(shown.asks, [Ask::TryAgain, Ask::OpenFromImage]);
    assert!(shown.problem);
}

#[test]
fn the_failures_say_the_cause_in_one_sentence_and_ask_the_same_two_things() {
    let failed = shown(&Event::Stuck(Stuck::Failed { why: "the disk is full".into() }));
    assert_eq!((failed.headline.as_str(), failed.line.as_str()), ("Cursio could not be installed", "Copying failed: the disk is full"));
    let not_opened = shown(&Event::Stuck(Stuck::OpenFailed { why: "it is not there".into() }));
    assert_eq!((not_opened.headline.as_str(), not_opened.line.as_str()), ("Cursio is installed", "macOS could not open it: it is not there"));
    let nowhere = shown(&Event::Stuck(Stuck::NoPlace));
    assert_eq!(nowhere.headline, "Cursio could not be installed");
    for state in [failed, not_opened, nowhere] {
        assert_eq!(state.asks, [Ask::TryAgain, Ask::OpenFromImage]);
        assert!(state.problem && state.bar.is_none());
    }
}

#[test]
fn what_the_window_says_before_the_installer_has_said_anything_is_an_empty_bar() {
    let start = Shown::starting();
    assert_eq!((start.headline.as_str(), start.line.as_str(), start.bar), ("Installing Cursio", "", Some(0.0)));
    assert!(start.asks.is_empty());
}

#[test]
fn sizes_are_told_as_the_finder_counts_and_never_promise_room_that_is_not_there() {
    assert_eq!(size_words(0, true), "1 MB");
    assert_eq!(size_words(0, false), "0 MB");
    assert_eq!(size_words(131_000_000, true), "131 MB");
    assert_eq!(size_words(130_000_001, true), "131 MB", "what is needed is rounded up");
    assert_eq!(size_words(12_999_999, false), "12 MB", "what is free is rounded down");
    assert_eq!(size_words(1_240_000_000, true), "1.3 GB");
    assert_eq!(size_words(1_240_000_000, false), "1.2 GB");
    assert_eq!(size_words(999_500_000, false), "999 MB");
}

#[test]
fn every_state_has_a_headline_and_the_buttons_have_the_names_a_script_presses() {
    for event in [
        copying(1, 2, false),
        Event::Opening { already: None, in_home: false },
        Event::Stuck(Stuck::Running { version: String::new() }),
        Event::Stuck(Stuck::NoPlace),
    ] {
        let shown = shown(&event);
        assert!(!shown.headline.is_empty() && !shown.line.is_empty(), "{event:?}");
    }
    assert_eq!([Ask::TryAgain.name(), Ask::OpenFromImage.name()], ["try-again", "open-from-image"]);
    assert_eq!((Ask::TryAgain.answer(), Ask::OpenFromImage.answer()), (Answer::TryAgain, Answer::OpenFromImage));
}

#[cfg(feature = "offscreen")]
#[test]
fn the_states_a_script_shows_by_hand_are_the_ones_the_installer_says() {
    use script::event_of;
    assert_eq!(event_of("copying 42"), Some(copying(42, 100, false)));
    assert_eq!(event_of("copying 42 home"), Some(copying(42, 100, true)));
    assert_eq!(event_of("installed"), Some(Event::Opening { already: None, in_home: false }));
    assert_eq!(event_of("same home"), Some(Event::Opening { already: Some(Already::Same), in_home: true }));
    assert_eq!(event_of("newer 0.1.0-alpha.12"), Some(Event::Opening { already: Some(Already::Newer("0.1.0-alpha.12".into())), in_home: false }));
    assert_eq!(event_of("running 0.1.0-alpha.8"), Some(Event::Stuck(Stuck::Running { version: "0.1.0-alpha.8".into() })));
    assert_eq!(event_of("noroom 131000000 12000000"), Some(Event::Stuck(Stuck::NoRoom { needed: 131_000_000, free: 12_000_000, in_home: false })));
    assert_eq!(event_of("noplace"), Some(Event::Stuck(Stuck::NoPlace)));
    assert_eq!(event_of("failed the disk is full"), Some(Event::Stuck(Stuck::Failed { why: "the disk is full".into() })));
    assert_eq!(event_of("openfailed no way"), Some(Event::Stuck(Stuck::OpenFailed { why: "no way".into() })));
    // A state that nobody has, and a number that is no number, are no event.
    for nonsense in ["", "dancing", "copying", "copying many", "noroom 1", "newer"] {
        assert_eq!(event_of(nonsense), None, "{nonsense:?}");
    }
}
