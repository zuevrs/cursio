//! Settings, Notifications: the fold `Sounds` (`notifications.working_tone` and the three like it; b3507), under the grid; the tests open it first, as a press on its line does. A row for each state, a list of the eight
//! tones and a button that plays the one that is chosen: a word taken from a list is a pick that writes that state's key and nothing else; the button asks the window to play the tone that
//! stands in the list (and no key is written); the readout says the four tones; and the search finds the rows by what a person would call them. The titles are read from
//! `tone_rows::title` and no word of the window is typed here, so that a row can be renamed without this file; where the rows stand on the page is a look and is not pinned here
//! (`kit_rules` reads the cards of every page).

use super::keyboard_page::touch;
use super::*;
use super::super::notifications_page::SOUNDS_ID;
use super::super::tone_rows::title;
use crate::config::SoundTone;
use crate::config::grid::{STATES, State};

/// The titles of the rows of the Notifications page, in the order that it draws them.
fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<&'static str> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            titles_of(&view.items(Page::Notifications, window, cx))
        })
    })
    .expect("the window is open")
}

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

#[gpui_kit::test]
fn the_page_has_a_row_for_each_state_one_after_another_in_the_order_of_the_grid(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    open_more(cx, handle, &view, SOUNDS_ID);
    let rows = titles(cx, handle, &view);
    let at = |title: &str| rows.iter().position(|row| *row == title).unwrap_or_else(|| panic!("the page has {title}: {rows:?}"));
    let wanted = STATES.map(title);
    for pair in wanted.windows(2) {
        assert_eq!(at(pair[0]) + 1, at(pair[1]), "the four stand one after another, in the order of the grid: {rows:?}");
    }
    for state in STATES {
        assert_eq!(rows.iter().filter(|row| **row == title(state)).count(), 1, "{state:?}: {rows:?}");
    }
    let boxes = drawn(cx, handle);
    for state in STATES {
        for name in [format!("select-sound-{}", state.word()), format!("play-sound-{}", state.word())] {
            assert!(boxes.has(&name), "{name} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("sound")).collect::<Vec<_>>());
        }
    }
}

#[gpui_kit::test]
fn a_word_taken_from_the_list_of_a_state_picks_that_states_tone_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &Config::default());
    open_more(cx, handle, &view, SOUNDS_ID);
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
fn the_button_of_a_row_asks_the_window_to_play_the_tone_that_stands_in_its_list_and_writes_nothing(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.needs_tone = SoundTone::Chime;
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
    open_more(cx, handle, &view, SOUNDS_ID);
    let (picked, _listening) = listen(cx, &view);
    let (played, _hearing) = listen_to_play(cx, &view);
    // What each state has by default, then the one that the file gave to a state.
    for (state, tone) in [(State::Working, SoundTone::Tick), (State::Needs, SoundTone::Chime), (State::Error, SoundTone::Fall), (State::Done, SoundTone::Bell)] {
        touch(cx, handle, &view, &format!("play-sound-{}", state.word()));
        assert_eq!(played.borrow().last(), Some(&tone), "{state:?}");
    }
    assert_eq!(played.borrow().len(), 4, "one ask for each press: {:?}", played.borrow());
    assert!(picked.borrow().is_empty(), "the button is no pick: no key is written ({:?})", picked.borrow());
    // The tone that the list shows when the button is pressed is the one that plays: the file is read again with another word, and the same button asks for it.
    config.notifications.needs_tone = SoundTone::Knock;
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
    touch(cx, handle, &view, "play-sound-needs");
    assert_eq!(played.borrow().last(), Some(&SoundTone::Knock));
}

#[gpui_kit::test]
fn the_readout_says_the_four_tones_and_the_rows_stand_with_the_banners_off_too(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.notifications.enabled = false;
    config.notifications.error_tone = SoundTone::Trill;
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
    open_more(cx, handle, &view, SOUNDS_ID);
    let said_now = said(cx, &view);
    assert!(said_now.contains("sound tones: working tick, needs rise, error trill, done bell\n"), "{said_now}");
    let rows = titles(cx, handle, &view);
    assert!(rows.contains(&title(State::Error)), "a tone does not need the banners: {rows:?}");
}

#[gpui_kit::test]
fn the_search_finds_the_rows_by_what_a_person_would_call_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    // The title of a row, as it is typed, and what else a person would call the state: the words that find a row besides its title.
    let mut asked: Vec<(String, State)> = STATES.into_iter().map(|state| (title(state).to_lowercase(), state)).collect();
    asked.extend([("blocked".to_string(), State::Needs), ("complete".to_string(), State::Done), ("failure".to_string(), State::Error)]);
    for (query, state) in asked {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(&query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, found_title, ..)| *page == Page::Notifications && *found_title == title(state)), "{query:?}: {found:?}");
    }
}
