//! The row `Server` of the About page (`about_page.rs`, `build281_about_server_row`, b2275): what the window says of what holds its panes, the one plain line and the button that stand only
//! where the window KNOWS that the server is not of its own build (older, or another build), the question that the button asks first, and the line that says what the two Quits do with
//! the panes that run. The windows are GPUI's test platform: nothing is ended. A press of `Yes` is only heard, as the event that the window answers by doing what `Quit and End All Panes`
//! does, and a pin on the source says that the window answers it with that one function.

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

/// The window tells the page how many panes run.
fn told_panes(cx: &mut TestAppContext, view: &Entity<SettingsView>, panes: usize) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_panes_running(panes, cx)));
}

/// What the page says of the other build: the line for the version of this window, as the page knows it (`About::read`). MENDED to the new fact: the line names the version a person has just
/// updated to, so it is no longer one sentence for every window; the words of it are not pinned here (a word is a look), and what is pinned is that the page says THIS line for THIS version.
fn other_build_line() -> String {
    about_page::server_other(about_page::version_word(env!("CARGO_PKG_VERSION")))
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
fn the_row_says_a_server_is_older_only_where_the_window_knows_it_and_another_build_is_only_another() {
    use super::about_page::{Apart, ServerRow, server_row};
    // The same build: the row has both ids, and no line and no button.
    let same = server_row(Some(&Holder::Server(Build::Same)), OURS);
    assert_eq!(same, ServerRow { value: format!("{OURS} \u{b7} this window {OURS}"), apart: Apart::Not });
    // Another build (b2275, MENDED to the new fact: it used to have no line and no button): both ids, and the row says that the build is ANOTHER, never that it is older or newer, for the
    // ids have no order and the window cannot tell which is the newer.
    let other = server_row(Some(&Holder::Server(Build::Other("0123abcde".to_string()))), OURS);
    assert_eq!(other, ServerRow { value: format!("0123abcde \u{b7} this window {OURS}"), apart: Apart::Other });
    // A server that names no build is from before the word: it is older, the one thing the window knows.
    let older = server_row(Some(&Holder::Server(Build::Older)), OURS);
    assert_eq!(older, ServerRow { value: format!("No build named \u{b7} this window {OURS}"), apart: Apart::Older });
    // A window that runs its panes itself has no other server to be older than it, and the row says whose panes they are.
    assert_eq!(server_row(Some(&Holder::ThisWindow), OURS), ServerRow { value: "This window".to_string(), apart: Apart::Not });
    // A server that was not read is not older either, and the row is not blank.
    let unknown = server_row(None, OURS);
    assert!(unknown.apart == Apart::Not && !unknown.value.trim().is_empty(), "{unknown:?}");
}

#[gpui_kit::test]
fn the_row_stands_under_the_version_and_its_line_and_button_come_only_with_an_older_server_or_another_build(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    // Nothing told: the row is there, with no line and no button.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server"), "the row is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("about-version").y < boxes.at("about-server").y, "it stands under the version: {:?} {:?}", boxes.at("about-version"), boxes.at("about-server"));
    assert!(!boxes.has("about-server-end") && !boxes.has("about-server-older"), "a server that was not read is not older");
    assert_eq!(detail(cx, &view), "");
    // The panes of a window that runs them itself and a server of this build: the row, and nothing more.
    for holder in [Holder::ThisWindow, Holder::Server(Build::Same)] {
        told(cx, &view, holder.clone());
        let boxes = drawn(cx, handle);
        assert!(boxes.has("about-server"), "{holder:?}: the row is drawn");
        assert!(!boxes.has("about-server-end") && !boxes.has("about-server-older") && !boxes.has("about-server-other"), "{holder:?}: no line and no button where the window does not know that the server is of another build");
        assert_eq!(detail(cx, &view), "", "{holder:?}");
    }
    // A server that names no build is older: ONE plain line under the title and the button.
    told(cx, &view, Holder::Server(Build::Older));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server") && boxes.has("about-server-older") && boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("about-server-other"), "an older server is not said to be of another build");
    assert_eq!(detail(cx, &view), about_page::SERVER_OLDER);
    assert_eq!(about_page::SERVER_END, "End all panes and restart server");
    // A server of another build (b2275, MENDED to the new fact: it had no line and no button): ONE plain line of its own, that does not say older, and the same button.
    told(cx, &view, Holder::Server(Build::Other("0123abcde".to_string())));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server") && boxes.has("about-server-other") && boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("about-server-older"), "another build is not said to be older");
    assert_eq!(detail(cx, &view), other_build_line());
    assert!(!other_build_line().contains("older") && !other_build_line().contains("newer"), "the ids have no order: the line never says which build is the newer");
    // The page that is opened again keeps what the window told it of the server.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(drawn(cx, handle).has("about-server-end"), "what the window told is kept when the page is read again");
}

/// The press of `End all panes and restart server` asks first, whichever the build that the row says is not this window's (`line` is what the row says of it), and only a yes asks the window.
fn asks_first_and_only_a_yes_ends(cx: &mut TestAppContext, build: Build, line: &str) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let asked = count_quit_and_end(cx, &view);
    told(cx, &view, Holder::Server(build));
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
    assert_eq!(detail(cx, &view), line);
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

#[gpui_kit::test]
fn the_button_asks_first_and_only_a_yes_asks_the_window_to_end_all_panes(cx: &mut TestAppContext) {
    asks_first_and_only_a_yes_ends(cx, Build::Older, about_page::SERVER_OLDER);
}

/// The same for a server of another build (b2275): the same button, the same question, the same one call.
#[gpui_kit::test]
fn the_button_of_another_build_asks_first_and_only_a_yes_asks_the_window_to_end_all_panes(cx: &mut TestAppContext) {
    asks_first_and_only_a_yes_ends(cx, Build::Other("0123abcde".to_string()), &other_build_line());
}

#[test]
fn the_line_of_another_build_names_the_version_of_this_window_and_never_says_which_build_is_newer() {
    let line = about_page::server_other("0.1.0-alpha.10");
    assert!(line.contains("0.1.0-alpha.10"), "a person who has just updated reads which version this window is: {line}");
    assert!(!line.contains("older") && !line.contains("newer"), "the ids have no order: the line never says which build is the newer: {line}");
    // Nothing but the version differs from one window to another: no id of a build is in it, so it is the one sentence for every server of another build.
    assert_eq!(about_page::server_other("1.2.3").replace("1.2.3", "0.1.0-alpha.10"), line);
}

#[test]
fn the_words_under_the_row_are_chosen_by_how_the_server_stands_and_by_whether_the_row_asks() {
    use super::about_page::{Apart, server_line};
    let version = "0.1.0-alpha.10";
    // A server that needs nothing said, and a window that runs its panes itself, have no line, asking or not.
    assert_eq!(server_line(Apart::Not, false, version), None);
    assert_eq!(server_line(Apart::Not, true, version), None);
    // One line for each kind that is apart: older where the server names no build, and the line for this version where it names another.
    assert_eq!(server_line(Apart::Older, false, version).as_deref(), Some(about_page::SERVER_OLDER));
    assert_eq!(server_line(Apart::Other, false, version), Some(about_page::server_other(version)));
    assert_ne!(about_page::SERVER_OLDER, about_page::server_other(version), "the two kinds are told apart");
    // While the row asks, the question is the one thing to read, whichever kind of server it is.
    assert_eq!(server_line(Apart::Older, true, version).as_deref(), Some(about_page::SERVER_ASK));
    assert_eq!(server_line(Apart::Other, true, version).as_deref(), Some(about_page::SERVER_ASK));
}

/// Two boxes that do not lie over each other.
fn apart(a: Spot, b: Spot) -> bool {
    a.right() <= b.x + 0.5 || b.right() <= a.x + 0.5 || a.bottom() <= b.y + 0.5 || b.bottom() <= a.y + 0.5
}

#[gpui_kit::test]
fn the_row_of_a_server_that_is_not_of_this_build_is_whole_at_410_700_and_1100_points_and_its_control_never_lies_over_its_words_or_the_next_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    // An older server and one of another build (b2275), with no pane told and with three: the second line of the words (what the two Quits do) grows the row and moves nothing over it.
    let cases = [
        (Build::Older, "about-server-older", 0),
        (Build::Other("0123abcde".to_string()), "about-server-other", 0),
        (Build::Older, "about-server-older", 3),
        (Build::Other("0123abcde".to_string()), "about-server-other", 3),
    ];
    for (build, said, panes) in cases {
        told(cx, &view, Holder::Server(build.clone()));
        told_panes(cx, &view, panes);
        for asking in [false, true] {
            if asking {
                // The press lands where the button was LAST drawn: the window is brought back to the width it had, and drawn again, so that it is where this case has it.
                narrow(cx, handle, 1100.0, 900.0);
                click(cx, handle, "about-server-end");
            }
            for width in [1100.0, 700.0, 410.0] {
                let boxes = narrow(cx, handle, width, 900.0);
                let body = boxes.at("settings-body");
                let words = boxes.at(if asking { "about-server-ask" } else { said });
                let buttons: &[&str] = if asking { &["about-server-end-yes", "about-server-end-no"] } else { &["about-server-end"] };
                let case = format!("{build:?}, {panes} panes, {width} points, asking: {asking}");
                // The control is the builds over the buttons: all of it is in the body, and none of it stands over the words.
                for name in buttons.iter().chain(&["about-server"]) {
                    let spot = boxes.at(name);
                    assert!(
                        spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5,
                        "{case}: {name} {spot:?} is whole in the body {body:?} (the id of this build is {:?}: a build of a tree with changes in it has eight more characters)",
                        crate::BUILD
                    );
                    assert!(apart(spot, words), "{case}: {name} {spot:?} lies over the words {words:?}");
                }
                assert!(apart(boxes.at("about-server"), boxes.at(buttons[0])), "{case}: the builds do not lie over the button");
                if asking {
                    let (yes, no) = (boxes.at("about-server-end-yes"), boxes.at("about-server-end-no"));
                    assert!(apart(yes, no), "{case}: the two buttons do not lie over each other: {yes:?} {no:?}");
                }
                // The row under it starts where this one ends: its title is under the words and under the control.
                let lowest = buttons.iter().map(|name| boxes.at(name).bottom()).fold(words.bottom(), f32::max);
                // MENDED to the new fact: the rows of the updates are on General, and the line that points there is the row under `Server`.
                let next = boxes.at("settings-row-updates");
                assert!(next.y >= lowest, "{case}: the next row {next:?} is not under what ends at {lowest}");
                assert!(boxes.at("settings-row-server").y >= boxes.at("about-version").bottom(), "{case}: the row stands under the version");
            }
            if asking {
                click(cx, handle, "about-server-end-no");
            }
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

/// The two keys as the window shows them now (`keymap::live::shown`), which a person may have changed.
fn the_two_keys() -> (&'static str, &'static str) {
    (crate::keymap::live::shown("quit"), crate::keymap::live::shown("quit-and-end-sessions"))
}

#[test]
fn the_line_names_both_quits_with_their_keys_and_the_count_of_panes_that_run() {
    use super::about_page::quit_line;
    // The owner's words (b2275), with the keys of a Mac: three panes, then one, and none.
    assert_eq!(
        quit_line(3, "\u{2318}Q", "\u{2325}\u{2318}Q").as_deref(),
        Some("Quit (\u{2318}Q) leaves 3 panes running; Quit and End All Panes (\u{2325}\u{2318}Q) ends them")
    );
    assert_eq!(
        quit_line(1, "\u{2318}Q", "\u{2325}\u{2318}Q").as_deref(),
        Some("Quit (\u{2318}Q) leaves 1 pane running; Quit and End All Panes (\u{2325}\u{2318}Q) ends it")
    );
    assert_eq!(quit_line(0, "\u{2318}Q", "\u{2325}\u{2318}Q"), None, "no pane runs: nothing to say");
    // A command that has no key is said without its brackets, never as `Quit ()`.
    assert_eq!(quit_line(2, "", "\u{2325}\u{2318}Q").as_deref(), Some("Quit leaves 2 panes running; Quit and End All Panes ends them"));
    assert_eq!(quit_line(2, "\u{2318}Q", "").as_deref(), Some("Quit leaves 2 panes running; Quit and End All Panes ends them"));
}

#[gpui_kit::test]
fn the_row_says_what_quit_leaves_only_while_panes_run_in_a_server_that_outlives_the_window(cx: &mut TestAppContext) {
    use super::about_page::quit_line;
    let (quit, end) = the_two_keys();
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    // Panes are told but the window has not been told what holds them: nothing is known, so nothing is said.
    told_panes(cx, &view, 3);
    assert_eq!(detail(cx, &view), "");
    // A window that runs its panes itself ends them with it: no Quit leaves them, and the row does not say so.
    told(cx, &view, Holder::ThisWindow);
    assert_eq!(detail(cx, &view), "");
    assert!(!drawn(cx, handle).has("about-server-quit"));
    // A server that outlives the window, with no pane running: nothing is left running either.
    told(cx, &view, Holder::Server(Build::Same));
    told_panes(cx, &view, 0);
    assert_eq!(detail(cx, &view), "");
    // Three panes run: ONE line under the title, no button (the build is this window's), and the keys that the window shows.
    told_panes(cx, &view, 3);
    let line = quit_line(3, quit, end).expect("three panes run");
    assert_eq!(detail(cx, &view), line);
    // The line is on the tip of the title and is not drawn under it, so the pin that its box stands is DELETED (a pin of look, rule 8): the row has no button of the other build.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // On a Mac these are the owner's words as he wrote them.
    #[cfg(target_os = "macos")]
    assert_eq!(line, "Quit (\u{2318}Q) leaves 3 panes running; Quit and End All Panes (\u{2325}\u{2318}Q) ends them");
    // A count that is told again replaces the one before, and one pane is said in the singular.
    told_panes(cx, &view, 1);
    assert_eq!(detail(cx, &view), quit_line(1, quit, end).expect("one pane runs"));
    assert!(detail(cx, &view).contains("1 pane running") && detail(cx, &view).ends_with("ends it"), "{}", detail(cx, &view));
    told_panes(cx, &view, 3);
    // Another build and an older server: the line about the build first, and the line about the Quits under it, one row.
    for (build, said, name) in [(Build::Older, about_page::SERVER_OLDER.to_string(), "about-server-older"), (Build::Other("0123abcde".to_string()), other_build_line(), "about-server-other")] {
        told(cx, &view, Holder::Server(build.clone()));
        assert_eq!(detail(cx, &view), format!("{said}\n{line}"), "{build:?}");
        let boxes = drawn(cx, handle);
        assert!(boxes.has(name) && boxes.has("about-server-end") && !boxes.has("about-server-quit"), "{build:?}: {:?}", boxes.0.keys().collect::<Vec<_>>());
        // While the row asks, the question is the one thing to read: the line about the Quits waits.
        click(cx, handle, "about-server-end");
        assert_eq!(detail(cx, &view), about_page::SERVER_ASK, "{build:?}");
        click(cx, handle, "about-server-end-no");
        assert_eq!(detail(cx, &view), format!("{said}\n{line}"), "{build:?}: the line is back once the answer is no");
    }
    // The page that is opened again keeps the count that the window told it.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(detail(cx, &view).ends_with(&line), "the count is kept when the page is read again: {}", detail(cx, &view));
}

#[test]
fn quit_asks_nothing_and_the_row_only_says_what_it_leaves() {
    // The owner chose a line in About and no dialog at Cmd-Q (b2275): `Shell::quit` writes the layout, lets the notices go and quits, and asks nothing.
    let shell = include_str!("../../shell.rs");
    let body = shell
        .split("    fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {")
        .nth(1)
        .and_then(|rest| rest.split("\n    }\n").next())
        .expect("src/shell.rs has no `Shell::quit`");
    assert!(body.contains("cx.quit()"), "`Shell::quit` no longer quits: {body}");
    for ask in ["confirm", "say_here", "closing_pinned", "press("] {
        assert!(!body.contains(ask), "`Shell::quit` asks something (`{ask}`), and the owner chose no dialog at Cmd-Q: {body}");
    }
}

#[gpui_kit::test]
fn a_server_that_did_not_end_is_said_first_in_the_row_with_the_line_that_was_there_and_the_next_yes_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    told(cx, &view, Holder::Server(Build::Older));
    let words = "the server that holds your panes did not end in time, so the panes still run".to_string();
    // The window says it when `Quit and End All Panes` came to nothing (`Shell::quit_and_end`).
    cx.update(|cx| view.update(cx, |view, cx| view.end_failed(Some(words.clone()), cx)));
    let said = detail(cx, &view);
    assert!(said.starts_with(&words), "the row says first that the server stayed: {said:?}");
    assert!(said.contains(about_page::SERVER_OLDER), "and keeps the line that was there: {said:?}");
    assert!(drawn(cx, handle).has("about-server-end"), "the button is still there to ask again");
    // Asked again, the question is the one thing to read, and the yes takes the failure away: the window says its own if the server stays again.
    click(cx, handle, "about-server-end");
    assert_eq!(detail(cx, &view), about_page::SERVER_ASK);
    click(cx, handle, "about-server-end-yes");
    assert_eq!(detail(cx, &view), about_page::SERVER_OLDER);
    // A page that is read again keeps what the window told it: the server is still there.
    cx.update(|cx| view.update(cx, |view, cx| view.end_failed(Some(words.clone()), cx)));
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(detail(cx, &view).starts_with(&words), "a page that is opened again still says that the server stayed");
}
