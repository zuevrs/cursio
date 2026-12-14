//! The row of Cursio on the Updates page where the window brings the new build in beside itself (`workspace/update_told.rs`, his b6165): it says how far the update has got, in the stages of the window's own
//! card, and where the new build is in place it carries `Restart` and `Later`, so that a person never has to find the card. What it says is told by the window (`SettingsView::update_inside`); a page that was
//! told nothing draws the row as it always did (`updates_rows.rs`). A press is only heard, as the event that the window answers by doing what the buttons of the card do (`update_from_settings`).

use super::*;
use crate::settings_ui::updates_page::Says;
use crate::workspace::update_told::{Act, Stage, Told};

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";
const NEWEST: &str = "0.1.0-alpha.99";

/// The page told of a newer version, as the check's file would tell it when the page was opened.
fn a_newer(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some((NEWEST.to_string(), LATEST.to_string()));
            cx.notify();
        })
    });
}

/// The window tells the page how the update from the window stands: the version and stage, or none, and whether a start by itself still waits.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, version: &str, stage: Option<Stage>, by_itself: bool) {
    let told = Told { stage: stage.map(|stage| (version.to_string(), stage)), by_itself, held: false };
    cx.update(|cx| view.update(cx, |view, cx| view.update_inside(told, cx)));
}

/// How Cursio stands, as the page says it.
fn cursio(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Says, String) {
    cx.update(|cx| view.read(cx).cursio_state())
}

/// What the page is asked to send the window, counted as it comes: the stand-in for `Shell::on_settings`.
fn listen(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<Vec<Act>>> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let tell = heard.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::UpdateFromWindow(act) = event {
                tell.borrow_mut().push(*act);
            }
        })
        .detach();
    });
    heard
}

#[gpui_kit::test]
fn the_row_says_where_the_update_from_the_window_stands_in_the_stages_of_the_card(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Updates, &Config::default());
    a_newer(cx, &view);
    let stopped = Stage::Stopped("the download did not come".to_string());
    let cases = [
        (Stage::Downloading, Says::Updating),
        (Stage::Installing, Says::Updating),
        (Stage::Ready, Says::Ready),
        (Stage::Asks, Says::Ready),
        (Stage::Starting, Says::Updating),
        (stopped.clone(), Says::Failed),
    ];
    for (stage, says) in cases {
        told(cx, &view, NEWEST, Some(stage.clone()), true);
        let (now, hint) = cursio(cx, &view);
        assert_eq!(now, says, "{stage:?}: {hint}");
    }
    // The reason of a stop stands under the name, and the version that a step is for while it goes.
    told(cx, &view, NEWEST, Some(stopped), true);
    assert!(cursio(cx, &view).1.contains("the download did not come"), "{:?}", cursio(cx, &view));
    for stage in [Stage::Downloading, Stage::Installing] {
        told(cx, &view, NEWEST, Some(stage.clone()), true);
        assert!(cursio(cx, &view).1.contains(NEWEST), "{stage:?}: {:?}", cursio(cx, &view));
    }
    // A stage of another version than the newest that the page names is the window's news of something else: the row says what it said before.
    told(cx, &view, "0.0.1", Some(Stage::Ready), true);
    assert_eq!(cursio(cx, &view).0, Says::Available);
    told(cx, &view, NEWEST, None, true);
    assert_eq!(cursio(cx, &view).0, Says::Available, "nothing was begun: the row says what it always said");
}

#[gpui_kit::test]
fn the_row_carries_restart_and_later_only_where_the_new_build_is_in_place_and_a_press_is_heard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    a_newer(cx, &view);
    let heard = listen(cx, &view);
    let others = ["about-update", "about-update-show", "updates-retry-cursio", "updates-copy-cursio"];
    // A step goes on: there is nothing to press, and the page of the release is not offered beside it.
    for stage in [Stage::Downloading, Stage::Installing, Stage::Starting] {
        told(cx, &view, NEWEST, Some(stage.clone()), true);
        let boxes = drawn(cx, handle);
        for name in ["updates-restart-cursio", "updates-later-cursio"].into_iter().chain(others) {
            assert!(!boxes.has(name), "{stage:?}: no {name} while a step goes on");
        }
    }
    // The new build is in place and the window starts it by itself at a quiet moment: both buttons.
    told(cx, &view, NEWEST, Some(Stage::Ready), true);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-restart-cursio") && boxes.has("updates-later-cursio"), "Restart and Later stand in the row");
    assert!(others.into_iter().all(|name| !boxes.has(name)), "the row has no other button");
    click(cx, handle, "updates-later-cursio");
    click(cx, handle, "updates-restart-cursio");
    assert_eq!(*heard.borrow(), vec![Act::Later, Act::Restart]);
    // Nothing is started by itself (the switch is off, or Later was pressed): there is nothing for Later to hold back.
    told(cx, &view, NEWEST, Some(Stage::Ready), false);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-restart-cursio") && !boxes.has("updates-later-cursio"), "Restart alone");
    // A build of another language is never started without the question of the card: Restart brings the card back, and Later holds nothing.
    told(cx, &view, NEWEST, Some(Stage::Asks), true);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-restart-cursio") && !boxes.has("updates-later-cursio"), "Restart alone, where the card asks");
    // A stop has the way to try again, and what the stop said to copy.
    told(cx, &view, NEWEST, Some(Stage::Stopped("it stopped".to_string())), true);
    heard.borrow_mut().clear();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-retry-cursio") && boxes.has("updates-copy-cursio") && !boxes.has("updates-restart-cursio"));
    click(cx, handle, "updates-retry-cursio");
    assert_eq!(*heard.borrow(), vec![Act::Update], "Retry begins the update from the window again, as the card's Update does");
}

#[gpui_kit::test]
fn a_page_that_was_told_nothing_keeps_the_row_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    a_newer(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-update") && !boxes.has("updates-restart-cursio") && !boxes.has("updates-later-cursio"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("updates")).collect::<Vec<_>>());
}
