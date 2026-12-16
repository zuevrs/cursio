//! Settings, Notifications: the tone of each event (`notifications.working_tone` and the three like it; b3507), on the line of the event in the events card and behind no fold. A list of the eight
//! tones and a button that plays the one that is chosen: a word taken from a list is a pick that writes that state's key and nothing else; the button asks the window to play the tone that
//! stands in the list (and no key is written) where the tone would be heard (`notify_play.rs` holds what it does where it would not); the readout says the four tones; and the search finds the
//! card that has them by what a person would call a tone or a state. MENDED to the new fact: the four tones were four things of the page that a search listed by their own names; the calm
//! shape counts the things of a page (at most seven before `More`), so the card is the one thing and its words are the tones' (`notify_grid::GRID_WORDS`). Where the tones stand on the page is a
//! look and is not pinned here (`kit_rules` reads the cards of every page).

use super::keyboard_page::touch;
use super::*;
use super::super::notify_grid::{GRID_TITLE, GRID_WORDS};
use crate::config::SoundTone;
use crate::config::grid::{STATES, State};

/// The pick that a word of the list of a state is.
fn pick_of(state: State, tone: SoundTone) -> Pick {
    match state {
        State::Working => Pick::WorkingTone(tone),
        State::Needs => Pick::NeedsTone(tone),
        State::Error => Pick::ErrorTone(tone),
        State::Done => Pick::DoneTone(tone),
    }
}

/// The tones that the window was asked to play (`SettingsEvent::PlayTone`), in the order of the presses.
fn listen_to_play(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<SoundTone>>>, gpui_kit::Subscription) {
    let played = Rc::new(RefCell::new(Vec::<SoundTone>::new()));
    let heard = played.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::PlayTone(tone) = event {
                heard.borrow_mut().push(*tone);
            }
        })
    });
    (played, listening)
}

/// A tone that was heard is over: the page lets the next press play. (What a person waits for between two presses.)
fn the_tone_is_over(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| view.update(cx, |view, _| view.events.hold = Default::default()));
}

/// The four Sound switches of the events on, so that a tone is heard where nothing else holds it.
fn sounds_on() -> Config {
    Config::parse("[notifications]\nworking_sound = true\nneeds_sound = true\nerror_sound = true\ndone_sound = true\n").unwrap()
}

#[gpui_kit::test]
fn the_tone_of_each_state_is_on_the_line_of_its_event_and_behind_no_fold(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Notifications, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(!boxes.0.keys().any(|name| name.contains("notifications-sounds")), "no fold is drawn for them: {:?}", boxes.0.keys().filter(|name| name.contains("sound")).collect::<Vec<_>>());
    for state in STATES {
        let row = boxes.at(&format!("notify-grid-row-{}", state.word()));
        for name in [format!("select-sound-{}", state.word()), format!("play-sound-{}", state.word())] {
            let control = boxes.at(&name);
            assert!(row.y <= control.y + 0.5 && control.bottom() <= row.bottom() + 0.5, "{name} stands on the line of its event: {control:?} in {row:?}");
        }
    }
}

#[gpui_kit::test]
fn a_word_taken_from_the_list_of_a_state_picks_that_states_tone_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (played, _hearing) = listen_to_play(cx, &view);
    for (at, state) in STATES.into_iter().enumerate() {
        let tone = SoundTone::ALL[SoundTone::ALL.len() - 1 - at];
        let list = format!("select-sound-{}", state.word());
        touch(cx, handle, &view, &list);
        let row = format!("sound-{}-{}", state.word(), tone.word());
        assert!(drawn(cx, handle).has(&row), "{row} is a row of the list that is open: {:?}", drawn(cx, handle).0.keys().filter(|name| name.contains("sound-")).collect::<Vec<_>>());
        click(cx, handle, &row);
        assert_eq!(picked.borrow().last(), Some(&pick_of(state, tone)), "{row}");
    }
    assert_eq!(picked.borrow().len(), 4, "one pick for each word taken, and nothing else: {:?}", picked.borrow());
    assert!(played.borrow().is_empty(), "taking a word from a list plays nothing: the button does");
}

#[gpui_kit::test]
fn the_button_of_a_state_asks_the_window_to_play_the_tone_that_stands_in_its_list_and_writes_nothing(cx: &mut TestAppContext) {
    let mut config = sounds_on();
    config.notifications.needs_tone = SoundTone::Chime;
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
    let (picked, _listening) = listen(cx, &view);
    let (played, _hearing) = listen_to_play(cx, &view);
    // What each state has by default, then the one that the file gave to a state.
    for (state, tone) in [(State::Working, SoundTone::Tick), (State::Needs, SoundTone::Chime), (State::Error, SoundTone::Fall), (State::Done, SoundTone::Bell)] {
        the_tone_is_over(cx, &view);
        touch(cx, handle, &view, &format!("play-sound-{}", state.word()));
        assert_eq!(played.borrow().last(), Some(&tone), "{state:?}");
    }
    assert_eq!(played.borrow().len(), 4, "one ask for each press: {:?}", played.borrow());
    assert!(picked.borrow().is_empty(), "the button is no pick: no key is written ({:?})", picked.borrow());
    // The tone that the list shows when the button is pressed is the one that plays: the file is read again with another word, and the same button asks for it.
    config.notifications.needs_tone = SoundTone::Knock;
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
    the_tone_is_over(cx, &view);
    touch(cx, handle, &view, "play-sound-needs");
    assert_eq!(played.borrow().last(), Some(&SoundTone::Knock));
}

#[gpui_kit::test]
fn the_readout_says_the_four_tones_and_the_tones_stand_with_the_banners_off_too(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.enabled = false;
    config.notifications.error_tone = SoundTone::Trill;
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
    let said_now = said(cx, &view);
    assert!(said_now.contains("sound tones: working tick, needs rise, error trill, done bell\n"), "{said_now}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("select-sound-error") && boxes.has("play-sound-error"), "and its controls are drawn: {:?}", boxes.0.keys().filter(|name| name.contains("sound")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_search_finds_the_card_that_has_the_tones_by_what_a_person_would_call_a_tone_or_a_state(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // The words of the card are typed as they are, and every word of it finds it: the eight tones, and the states in the other words that a person has for them.
    assert!(GRID_WORDS.split(' ').filter(|word| !word.is_empty()).count() > 20, "the card has the words of the tones and the states");
    for query in ["chime", "trill", "knock", "tone", "blocked", "complete", "failure", "listen"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, found_title, ..)| *page == Page::Notifications && *found_title == tr!(GRID_TITLE)), "{query:?}: {found:?}");
    }
}
