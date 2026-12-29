//! The session server on the Updates page (`updates_page.rs`, `build281_about_server_row`, b2275; the row was About's `Server`): what the window says of what holds its panes, the one plain line and the buttons
//! that stand only where the window KNOWS that the server is not of its own build (older, or another build), the question that the button asks first, and the line that says what the two Quits do with the
//! panes that run, which is under the row `Session server` of Diagnostics now. The windows are GPUI's test platform: nothing is ended. A press of `Yes` is only heard, as the event that the window
//! answers by doing what `Quit and End All Panes` does, and a pin on the source says that the window answers it with that one function.

use super::*;
use crate::remote::Build;
use crate::session::Holder;
use crate::testkit::doctor::standing::sample_look_at;

const OURS: &str = "abc123def";

/// What the page says under the name of the row of the server; none where the row is not drawn.
fn hint(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).server_hint())
}

/// The window tells the page what holds its panes.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, holder: Holder) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_server(holder, cx)));
}

/// The window tells the page how many panes run.
fn told_panes(cx: &mut TestAppContext, view: &Entity<SettingsView>, panes: usize) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_panes_running(panes, cx)));
}

/// What the page says of the other build: the one sentence for a server that another build started. MENDED to the new fact: it no longer names the version of this window (the row of Cursio above it does), so it
/// is one sentence for every window.
fn other_build_line() -> String {
    about_page::server_other()
}

/// What the window is asked to do by the page, counted as it comes: the stand-in for `Shell::quit_and_end`. MENDED to the new fact: the Server row asks it as `EndAndOpenAgain` (the end that opens Cursio again where
/// the window can), and `QuitAndEnd` stays the sheet `Leave`'s.
fn count_quit_and_end(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<u32>> {
    let asked = Rc::new(RefCell::new(0));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::EndAndOpenAgain) {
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
fn the_row_is_on_the_updates_page_only_with_an_older_server_or_another_build_and_has_its_line_and_button_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // Nothing told: no row, no line and no button.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("updates-state-server") && !boxes.has("about-server-end"), "a server that was not read is not older: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view), None);
    // The panes of a window that runs them itself and a server of this build: no row either.
    for holder in [Holder::ThisWindow, Holder::Server(Build::Same)] {
        told(cx, &view, holder.clone());
        let boxes = drawn(cx, handle);
        assert!(!boxes.has("updates-state-server") && !boxes.has("about-server-end"), "{holder:?}: no row where the window does not know that the server is of another build");
        assert_eq!(hint(cx, &view), None, "{holder:?}");
    }
    // A server that names no build is older: ONE plain line under the title and the button.
    told(cx, &view, Holder::Server(Build::Older));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-row-session-server") && boxes.has("updates-state-server") && boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_OLDER));
    assert_eq!(about_page::SERVER_END, "End all panes and restart server");
    // A server of another build (b2275): ONE plain line of its own, that does not say older, and the same button.
    told(cx, &view, Holder::Server(Build::Other("0123abcde".to_string())));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-state-server") && boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view), Some(other_build_line()));
    assert!(!other_build_line().contains("older") && !other_build_line().contains("newer"), "the ids have no order: the line never says which build is the newer");
    // The page that is opened again keeps what the window told it of the server.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(drawn(cx, handle).has("about-server-end"), "what the window told is kept when the page is read again");
}

/// The press of `End all panes and restart server` asks first, whichever the build that the row says is not this window's (`line` is what the row says of it), and only a yes asks the window.
fn asks_first_and_only_a_yes_ends(cx: &mut TestAppContext, build: Build, line: &str) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let asked = count_quit_and_end(cx, &view);
    told(cx, &view, Holder::Server(build));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server-end") && !boxes.has("about-server-end-yes") && !boxes.has("about-server-end-no"), "at rest there is the button only");
    // The first press asks, in the same row, and ends nothing.
    click(cx, handle, "about-server-end");
    assert_eq!(*asked.borrow(), 0, "the first press asks and ends nothing");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server-end-yes") && boxes.has("about-server-end-no") && !boxes.has("about-server-end"), "the row asks: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view), Some(about_page::end_question(&about_page::AtStake::default(), false)));
    // No: the question goes away, the line is back, and nothing was ended.
    click(cx, handle, "about-server-end-no");
    assert_eq!(*asked.borrow(), 0, "no ends nothing");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server-end") && !boxes.has("about-server-end-yes") && !boxes.has("about-server-end-no"), "the row is as it was");
    assert_eq!(hint(cx, &view).as_deref(), Some(line));
    // A page that is opened again does not ask.
    click(cx, handle, "about-server-end");
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(!drawn(cx, handle).has("about-server-end-yes"), "a page that is opened again does not ask");
    // Yes: the window is asked ONCE.
    click(cx, handle, "about-server-end");
    click(cx, handle, "about-server-end-yes");
    assert_eq!(*asked.borrow(), 1, "one yes, one call");
    // MENDED to the new fact: the question is gone once it is answered, and so is the button: the row says what is happening, and there is nothing to press twice until the window goes or the end did not take.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("about-server-end-yes") && !boxes.has("about-server-end-no") && !boxes.has("about-server-end"), "nothing to press while the panes end: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_ENDING));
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
fn the_line_of_another_build_never_says_which_build_is_newer() {
    let line = about_page::server_other();
    assert!(!line.contains("older") && !line.contains("newer"), "the ids have no order: the line never says which build is the newer: {line}");
    // No id of a build is in it, so it is the one sentence for every server of another build.
    assert!(!line.contains("0123abcde"), "{line}");
}

#[test]
fn the_words_under_the_row_are_chosen_by_how_the_server_stands() {
    use super::about_page::{Apart, server_line};
    // A server that needs nothing said, and a window that runs its panes itself, have no line.
    assert_eq!(server_line(Apart::Not), None);
    // One line for each kind that is apart: older where the server names no build, and the line for another build where it names one.
    assert_eq!(server_line(Apart::Older).as_deref(), Some(about_page::SERVER_OLDER));
    assert_eq!(server_line(Apart::Other), Some(about_page::server_other()));
    assert_ne!(about_page::SERVER_OLDER, about_page::server_other(), "the two kinds are told apart");
}

/// MENDED to the new fact (the yes of the Server row used to reach `Shell::quit_and_end` the way the command does, which asked its own question first, in another window, and ended nothing): the yes of
/// the row is the ANSWER, so the window ends the panes by the one function with the answered mode and asks nothing more, a moment later so that the row draws what it says first. The one function is still
/// the only place that ends the panes, and the command's own doors still go through it as the command (`EndAsked::ByCommand`), which asks first.
#[test]
fn the_window_answers_the_yes_with_the_one_function_of_the_command_and_writes_no_second_path() {
    let shell = crate::testkit::tree::read("src/shell.rs");
    for (event, how) in [("SettingsEvent::EndAndOpenAgain", "EndAsked::AnsweredToOpenAgain"), ("SettingsEvent::QuitAndEnd", "EndAsked::Answered")] {
        let arm = shell.split(&format!("{event} =>")).nth(1).and_then(|rest| rest.split('\n').next()).unwrap_or_else(|| panic!("src/shell.rs has no arm for `{event}`"));
        assert!(arm.contains(&format!("self.end_once_the_row_drew({how}, window, cx)")), "the yes of a row does not end in `end_once_the_row_drew` with `{how}`: {arm}");
        for second in ["end_panes", "shutdown", "cx.quit()", "confirm_quit_and_end", "ByCommand"] {
            assert!(!arm.contains(second), "the arm of `{event}` writes a second path or asks the command's question (`{second}`): {arm}");
        }
    }
    // The wait that lets the row draw ends in the one function with the mode it was given, and ends nothing by itself.
    let later = shell.split("fn end_once_the_row_drew(").nth(1).and_then(|rest| rest.split("\n    }\n").next()).expect("src/shell.rs has no `end_once_the_row_drew`");
    assert!(later.contains("this.quit_and_end(asked, window, cx)"), "the wait does not end in `quit_and_end`: {later}");
    for second in ["end_panes", "shutdown", "cx.quit()", "confirm_quit_and_end", "ByCommand"] {
        assert!(!later.contains(second), "the wait writes a second path (`{second}`): {later}");
    }
    // The command's own doors, the menu action and the workspace's event, end in that same function as the command, and it is defined once.
    assert!(shell.contains("WorkspaceEvent::QuitAndEnd => self.quit_and_end(EndAsked::ByCommand, window, cx)"), "the command's event no longer ends in `quit_and_end` as the command");
    assert!(shell.contains("this.quit_and_end(EndAsked::ByCommand, window, cx)"), "the command's action no longer ends in `quit_and_end` as the command");
    assert_eq!(shell.matches("fn quit_and_end(").count(), 1, "`Shell::quit_and_end` is defined once");
    // The one function asks only for the command, and ends the panes by the workspace's own one.
    let one = shell.split("fn quit_and_end(").nth(1).and_then(|rest| rest.split("\n    }\n").next()).expect("src/shell.rs has no `quit_and_end`");
    assert!(one.contains("self.asks_before_ending(asked, cx)") && one.contains("workspace.quit_and_end(cx)"), "{one}");
    let asks = shell.split("fn asks_before_ending(").nth(1).and_then(|rest| rest.split("\n    }\n").next()).expect("src/shell.rs has no `asks_before_ending`");
    assert!(asks.contains("if !asked.asks()") && asks.contains("return false"), "an end that was answered must ask nothing: {asks}");
    assert_eq!(shell.matches("workspace.quit_and_end(cx)").count(), 1, "the panes are ended by one call");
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
fn the_row_of_the_session_server_says_what_quit_leaves_only_while_panes_run_in_a_server_that_outlives_the_window(cx: &mut TestAppContext) {
    use super::about_page::quit_line;
    let (quit, end) = the_two_keys();
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    // The row is Diagnostics' own (the page of the updates has a row of the server only where the build is another); it says how the server stands once the look is in.
    let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.diagnostics_found(sample_look_at(&home), cx))).expect("the window is open");
    let detail = |cx: &mut TestAppContext| -> String {
        let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Diagnostics));
        rows.into_iter().find(|row| row.0 == "Session server").expect("the row of the server").1
    };
    let plain = "running, with 3 panes";
    // Panes are told but the window has not been told what holds them: nothing is known, so nothing is said.
    told_panes(cx, &view, 3);
    assert_eq!(detail(cx), plain);
    // A window that runs its panes itself ends them with it: no Quit leaves them, and the row does not say so.
    told(cx, &view, Holder::ThisWindow);
    assert_eq!(detail(cx), plain);
    // A server that outlives the window, with no pane running: nothing is left running either.
    told(cx, &view, Holder::Server(Build::Same));
    told_panes(cx, &view, 0);
    assert_eq!(detail(cx), plain);
    // Three panes run: ONE line under the title, and the keys that the window shows.
    told_panes(cx, &view, 3);
    let line = quit_line(3, quit, end).expect("three panes run");
    assert_eq!(detail(cx), line);
    // On a Mac these are the owner's words as he wrote them.
    #[cfg(target_os = "macos")]
    assert_eq!(line, "Quit (\u{2318}Q) leaves 3 panes running; Quit and End All Panes (\u{2325}\u{2318}Q) ends them");
    // A count that is told again replaces the one before, and one pane is said in the singular.
    told_panes(cx, &view, 1);
    assert_eq!(detail(cx), quit_line(1, quit, end).expect("one pane runs"));
    assert!(detail(cx).contains("1 pane running") && detail(cx).ends_with("ends it"), "{}", detail(cx));
    told_panes(cx, &view, 3);
    // The page that is opened again keeps the count that the window told it.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert_eq!(detail(cx), line, "the count is kept when the page is read again");
}

#[test]
fn quit_asks_nothing_and_the_row_only_says_what_it_leaves() {
    // The owner chose a line in the window and no dialog at Cmd-Q (b2275): `Shell::quit_now` writes the layout, lets the notices go and quits, and asks nothing. MENDED to the new fact: `Shell::quit`
    // first looks whether the Quick Terminal's shell runs a program that the end would hang up on (`quit_waits_for_the_panel`: a line in the window, never a dialog) and then ends in `quit_now`.
    let shell = crate::testkit::tree::read("src/shell.rs");
    let body_of = |head: &str| -> String {
        shell.split(head).nth(1).and_then(|rest| rest.split("\n    }\n").next()).unwrap_or_else(|| panic!("src/shell.rs has no `{head}`")).to_string()
    };
    let ends = body_of("    fn quit_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {");
    assert!(ends.contains("cx.quit()"), "`Shell::quit_now` no longer quits: {ends}");
    let quit = body_of("    fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {");
    assert!(quit.contains("self.quit_now(window, cx)"), "`Shell::quit` no longer ends in `quit_now`: {quit}");
    for body in [&ends, &quit] {
        for ask in ["confirm", "say_here", "closing_pinned", "press("] {
            assert!(!body.contains(ask), "`Shell::quit` asks something (`{ask}`), and the owner chose no dialog at Cmd-Q: {body}");
        }
    }
}

#[gpui_kit::test]
fn a_server_that_did_not_end_is_said_first_in_the_row_with_the_line_that_was_there_and_the_next_yes_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    told(cx, &view, Holder::Server(Build::Older));
    let words = "the server that holds your panes did not end in time, so the panes still run".to_string();
    // The window says it when `Quit and End All Panes` came to nothing (`Shell::quit_and_end`).
    cx.update(|cx| view.update(cx, |view, cx| view.end_failed(Some(words.clone()), cx)));
    // MENDED to the new fact: the row says why the server stayed, and the line that was there is one press away (the question takes its place at the next press).
    assert_eq!(hint(cx, &view).as_deref(), Some(words.as_str()), "the row says that the server stayed");
    assert!(drawn(cx, handle).has("about-server-end"), "the button is still there to ask again");
    // Asked again, the question is the one thing to read, and the yes takes the failure away: the window says its own if the server stays again.
    click(cx, handle, "about-server-end");
    assert_eq!(hint(cx, &view), Some(about_page::end_question(&about_page::AtStake::default(), false)));
    click(cx, handle, "about-server-end-yes");
    // MENDED to the new fact: the yes says what is happening (the line that was there comes back only if the end did not take).
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_ENDING));
    // The end did not take: the row says why and has its button again.
    cx.update(|cx| view.update(cx, |view, cx| view.end_failed(Some(words.clone()), cx)));
    assert!(drawn(cx, handle).has("about-server-end"), "the button is back after a failure");
    // A page that is read again keeps what the window told it: the server is still there.
    cx.update(|cx| view.update(cx, |view, cx| view.end_failed(Some(words.clone()), cx)));
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert_eq!(hint(cx, &view).as_deref(), Some(words.as_str()), "a page that is opened again still says that the server stayed");
}
