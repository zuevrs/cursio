//! The row `Server` of the About page (`about_page.rs`, `build281_about_server_row`): what the window says of what holds its panes, the one plain line and the button that stand only
//! where the window KNOWS that the server is older than itself, and the question that the button asks first. The windows are GPUI's test platform: nothing is ended. A press of
//! `Yes` is only heard, as the event that the window answers by doing what `Quit and End All Panes` does, and a pin on the source says that the window answers it with that one function.

use super::welcome_settings::narrow;
use super::*;
use crate::remote::Build;
use crate::session::Holder;

const OURS: &str = "abc123def";

/// What the page says under the title of a row, as a search reads it.
fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    rows.into_iter().find(|row| row.0 == "Server").expect("the row Server is a row of the page").1
}

/// The window tells the page what holds its panes.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, holder: Holder) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_server(holder, cx)));
}

/// What the window is asked to do by the page, counted as it comes: the stand-in for `Shell::quit_and_end`.
fn count_quit_and_end(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<u32>> {
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::QuitAndEnd) {
                *heard.borrow_mut() += 1;
            }
        })
        .detach();
    });
    asked
}

#[test]
fn the_row_says_a_server_is_older_only_where_the_window_knows_it() {
    use super::about_page::{ServerRow, server_row};
    // The same build: the row has both ids, and no line and no button.
    let same = server_row(Some(&Holder::Server(Build::Same)), OURS);
    assert_eq!(same, ServerRow { value: format!("{OURS} \u{b7} this window {OURS}"), older: false });
    // Another build: both ids, and no more is said, for the ids have no order and the window cannot tell which is the newer.
    let other = server_row(Some(&Holder::Server(Build::Other("0123abcde".to_string()))), OURS);
    assert_eq!(other, ServerRow { value: format!("0123abcde \u{b7} this window {OURS}"), older: false });
    // A server that names no build is from before the word: it is older, the one thing the window knows.
    let older = server_row(Some(&Holder::Server(Build::Older)), OURS);
    assert_eq!(older, ServerRow { value: format!("No build named \u{b7} this window {OURS}"), older: true });
    // A window that runs its panes itself has no other server to be older than it, and the row says whose panes they are.
    assert_eq!(server_row(Some(&Holder::ThisWindow), OURS), ServerRow { value: "This window".to_string(), older: false });
    // A server that was not read is not older either, and the row is not blank.
    let unknown = server_row(None, OURS);
    assert!(!unknown.older && !unknown.value.trim().is_empty(), "{unknown:?}");
}

#[gpui_kit::test]
fn the_row_stands_under_the_version_and_its_line_and_button_come_only_with_an_older_server(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    // Nothing told: the row is there, with no line and no button.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server"), "the row is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("about-version").y < boxes.at("about-server").y, "it stands under the version: {:?} {:?}", boxes.at("about-version"), boxes.at("about-server"));
    assert!(!boxes.has("about-server-end") && !boxes.has("about-server-older"), "a server that was not read is not older");
    assert_eq!(detail(cx, &view), "");
    // The panes of a window that runs them itself, a server of this build and a server of another build: the row, and nothing more.
    for holder in [Holder::ThisWindow, Holder::Server(Build::Same), Holder::Server(Build::Other("0123abcde".to_string()))] {
        told(cx, &view, holder.clone());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("about-server"), "{holder:?}: the row is drawn");
        assert!(!boxes.has("about-server-end") && !boxes.has("about-server-older"), "{holder:?}: no line and no button where the window does not know that the server is older");
        assert_eq!(detail(cx, &view), "", "{holder:?}");
    }
    // A server that names no build is older: ONE plain line under the title and the button.
    told(cx, &view, Holder::Server(Build::Older));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server") && boxes.has("about-server-older") && boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(detail(cx, &view), about_page::SERVER_OLDER);
    assert_eq!(about_page::SERVER_OLDER, "This server is older than the window. Panes keep running; new abilities may wait for a new server.");
    assert_eq!(about_page::SERVER_END, "End all panes and restart server");
    // The page that is opened again keeps what the window told it of the server.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(drawn(cx, handle).has("about-server-end"), "what the window told is kept when the page is read again");
}

#[gpui_kit::test]
fn the_button_asks_first_and_only_a_yes_asks_the_window_to_end_all_panes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let asked = count_quit_and_end(cx, &view);
    told(cx, &view, Holder::Server(Build::Older));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server-end") && !boxes.has("about-server-end-yes") && !boxes.has("about-server-end-no"), "at rest there is the button only");
    // The first press asks, in the same row, and ends nothing.
    click(cx, handle, "about-server-end");
    assert_eq!(*asked.borrow(), 0, "the first press asks and ends nothing");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server-end-yes") && boxes.has("about-server-end-no") && !boxes.has("about-server-end"), "the row asks: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(detail(cx, &view), about_page::SERVER_ASK);
    assert!(boxes.at("about-server-end-yes").x < boxes.at("about-server-end-no").x, "the yes is first");
    // No: the question goes away, the line is back, and nothing was ended.
    click(cx, handle, "about-server-end-no");
    assert_eq!(*asked.borrow(), 0, "no ends nothing");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server-end") && !boxes.has("about-server-end-yes") && !boxes.has("about-server-end-no"), "the row is as it was");
    assert_eq!(detail(cx, &view), about_page::SERVER_OLDER);
    // A page that is opened again does not ask.
    click(cx, handle, "about-server-end");
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(!drawn(cx, handle).has("about-server-end-yes"), "a page that is opened again does not ask");
    // Yes: the window is asked ONCE.
    click(cx, handle, "about-server-end");
    click(cx, handle, "about-server-end-yes");
    assert_eq!(*asked.borrow(), 1, "one yes, one call");
    assert!(!drawn(cx, handle).has("about-server-end-yes"), "the question is gone once it is answered");
}

/// Two boxes that do not lie over each other.
fn apart(a: Spot, b: Spot) -> bool {
    a.right() <= b.x + 0.5 || b.right() <= a.x + 0.5 || a.bottom() <= b.y + 0.5 || b.bottom() <= a.y + 0.5
}

#[gpui_kit::test]
fn the_row_of_an_older_server_is_whole_at_410_700_and_1100_points_and_its_control_never_lies_over_its_words_or_the_next_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    told(cx, &view, Holder::Server(Build::Older));
    for asking in [false, true] {
        if asking {
            click(cx, handle, "about-server-end");
        }
        for width in [1100.0, 700.0, 410.0] {
            let boxes = narrow(cx, handle, width, 900.0);
            let body = boxes.at("settings-body");
            let words = boxes.at(if asking { "about-server-ask" } else { "about-server-older" });
            let buttons: &[&str] = if asking { &["about-server-end-yes", "about-server-end-no"] } else { &["about-server-end"] };
            // The control is the builds over the buttons: all of it is in the body, and none of it stands over the words.
            for name in buttons.iter().chain(&["about-server"]) {
                let spot = boxes.at(name);
                assert!(
                    spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5,
                    "{width} (asking: {asking}): {name} {spot:?} is whole in the body {body:?} (the id of this build is {:?}: a build of a tree with changes in it has eight more characters)",
                    crate::BUILD
                );
                assert!(apart(spot, words), "{width} (asking: {asking}): {name} {spot:?} lies over the words {words:?}");
            }
            assert!(apart(boxes.at("about-server"), boxes.at(buttons[0])), "{width}: the builds do not lie over the button");
            if asking {
                let (yes, no) = (boxes.at("about-server-end-yes"), boxes.at("about-server-end-no"));
                assert!(apart(yes, no), "{width}: the two buttons do not lie over each other: {yes:?} {no:?}");
            }
            // The row under it starts where this one ends: its title is under the words and under the control.
            let lowest = buttons.iter().map(|name| boxes.at(name).bottom()).fold(words.bottom(), f32::max);
            let next = boxes.at("settings-row-look-for-updates");
            assert!(next.y >= lowest, "{width} (asking: {asking}): the next row {next:?} is not under what ends at {lowest}");
            assert!(boxes.at("settings-row-server").y >= boxes.at("about-version").bottom(), "{width}: the row stands under the version");
        }
    }
}

#[test]
fn the_window_answers_the_yes_with_the_one_function_of_the_command_and_writes_no_second_path() {
    let shell = include_str!("../../shell.rs");
    let arm = shell
        .split("SettingsEvent::QuitAndEnd =>")
        .nth(1)
        .and_then(|rest| rest.split("\n            }\n").next())
        .expect("src/shell.rs has no arm for the event of the Server row");
    assert!(arm.contains("self.quit_and_end(window, cx)"), "the yes of the Server row does not call `Shell::quit_and_end`: {arm}");
    for second in ["end_panes", "shutdown", "cx.quit()", "confirm_quit_and_end"] {
        assert!(!arm.contains(second), "the arm of the Server row writes a second path (`{second}`): {arm}");
    }
    // The command's own doors, the menu action and the workspace's event, end in that same function, and it is defined once.
    assert!(shell.contains("WorkspaceEvent::QuitAndEnd => self.quit_and_end(window, cx)"), "the command's event no longer ends in `quit_and_end`");
    assert!(shell.contains("this.quit_and_end(window, cx)"), "the command's action no longer ends in `quit_and_end`");
    assert_eq!(shell.matches("fn quit_and_end(").count(), 1, "`Shell::quit_and_end` is defined once");
}
