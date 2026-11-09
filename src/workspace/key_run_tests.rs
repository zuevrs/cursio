//! A key that runs a program of the person's own, in the window (`key_run.rs`, k3 of `build184`): the first run of each command line asks once, in a sheet
//! that names the program, the folder and the key; Esc and a press away are `Not now` and are not kept; `Run` is kept for the text of the line; a program
//! that fails is told in one quiet line; a place that is a pane or a tab opens a new one; and a window of another Computer runs nothing. The programs are
//! stand-ins of the test's own (`testkit::stage`) that write down what they were given, so what runs here is the real run (`keymap/scripts_run.rs`).
//! The line of the file, the keys and the run itself are `keymap::scripts_tests` and `keymap::scripts_run_tests`.

use super::key_run::Here;
use crate::keymap::listen;
#[cfg(unix)]
use crate::testkit::stage;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, window};
#[cfg(unix)]
use crate::workspace::popover_kit::{drawn, spots};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A folder of this test's own: new and empty, and gone when the test ends.
fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("key-run-window-{name}"))
}

/// A program that writes down, one line each time, what it was given: its folder, the three names and its words.
#[cfg(unix)]
fn thing(dir: &Path) -> PathBuf {
    let seen = dir.join("seen");
    let text = format!("#!/bin/sh\nprintf '%s|%s|%s|%s|%s\\n' \"$PWD\" \"$CURSIO_PANE\" \"$CURSIO_FOLDER\" \"$CURSIO_PROJECT\" \"$*\" >> '{}'\n", seen.display());
    stage::executable(&dir.join("thing"), text)
}

/// A program that says two lines on its error output and ends with status 3.
#[cfg(unix)]
fn fails(dir: &Path) -> PathBuf {
    stage::executable(&dir.join("fails"), "#!/bin/sh\necho 'no such table: runs' >&2\necho 'second line' >&2\nexit 3\n")
}

/// The lines that `thing` wrote down: how many times it ran.
#[cfg(unix)]
fn ran(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("seen")).map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// The keys of a file that says `text` about `[[key_run]]`.
fn keys_of(text: &str) -> crate::config::KeysConfig {
    let table: toml::Table = toml::from_str(text).expect("a file that is TOML");
    crate::config::KeysConfig { runs: crate::config::key_runs::KeyRuns::read(table.get("key_run")), ..Default::default() }
}

/// A window of one tab and one pane (a stand-in: nothing runs in it) with the keys of `text` bound as the app binds them.
fn scene(cx: &mut TestAppContext, text: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    listen::reset();
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        // Its number is far from the ones that a pane made in the test is given (`new_pane_id` counts up from the first), so that no new pane takes its place.
        tab_of(&mut ws, &[100], "key-run", window, cx);
        ws
    });
    cx.update(|cx| crate::app::bind_keys_with(cx, &keys_of(text)));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, workspace)
}

/// A frame is drawn twice, as a window on the screen has drawn before a key is pressed in it: an action goes to what the last frame put under the
/// keyboard, and a window that has drawn nothing has nothing there (the first run of this file found it so).
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The key of script `at` is pressed: the window is handed the action that the keymap binds it to, as a press does, and the frame that follows is drawn.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, at: usize) {
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(crate::actions::RunKeyScript(at)), cx)).expect("the window is open");
    cx.run_until_parked();
    settle(cx, handle);
}

#[cfg(unix)]
fn report(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.read(|cx| workspace.read(cx).key_run_report())
}

fn notice(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice_text_for_test())
}

#[cfg(unix)]
fn allowed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.read(|cx| workspace.read(cx).state(cx).key_runs_allowed)
}

/// The text of a file with one entry that runs `program` (and `more` words of its own: `in`, `cwd`, `name`).
#[cfg(unix)]
fn entry(program: &Path, more: &str) -> String {
    format!("[[key_run]]\nkeys = [\"cmd-shift-u\"]\nrun = '{}'\n{more}", program.display())
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_first_press_of_a_line_asks_and_runs_nothing_and_run_runs_it_in_its_folder_with_what_it_is_given(cx: &mut TestAppContext) {
    let (dir, work) = (folder("first"), folder("first-work"));
    let program = thing(&dir);
    let (_guard, handle, workspace) = scene(cx, &entry(&program, &format!("cwd = '{}'\n", work.display())));
    assert_eq!(report(cx, &workspace), "", "nothing is asked before a key is pressed");

    press(cx, handle, 0);
    assert!(ran(&dir).is_empty(), "the first press asks and runs nothing");
    let asked = report(cx, &workspace);
    let line = program.display().to_string();
    assert_eq!(asked, format!("key run ask: thing | {line} | {} | \u{21E7}\u{2318}U, in the background\n", work.display()), "{asked}");
    let named = drawn(cx, handle, "key-run-ask");
    for part in ["key-run-ask", "key-run-ask-no", "key-run-ask-yes"] {
        assert!(named.iter().any(|name| name == part), "the sheet has {part}: {named:?}");
    }
    assert!(allowed(cx, &workspace).is_empty(), "nothing is kept before the yes");

    click(cx, handle, "key-run-ask-yes", "key-run-ask-yes");
    cx.run_until_parked();
    assert_eq!(report(cx, &workspace), "", "the sheet is gone");
    let seen = ran(&dir);
    let [one] = &seen[..] else { panic!("it ran once: {seen:?}") };
    let parts: Vec<&str> = one.split('|').collect();
    let [pwd, pane, folder_name, project, words] = parts[..] else { panic!("five parts: {one:?}") };
    assert_eq!(crate::os_fs::canonical(pwd).ok(), crate::os_fs::canonical(&work).ok(), "it ran in the folder of the entry");
    assert_eq!((pane, folder_name, project, words), ("100", work.to_string_lossy().as_ref(), "", ""), "the pane that had the keyboard, the folder, no project");
    assert_eq!(allowed(cx, &workspace), std::slice::from_ref(&line), "the yes is kept for the line, in the layout and not in the file");
    assert_eq!(notice(cx, &workspace), None, "a program that ended well says nothing");

    // The second press of the same line asks nothing.
    press(cx, handle, 0);
    assert_eq!(report(cx, &workspace), "");
    assert_eq!(ran(&dir).len(), 2, "it ran at once");
}

#[cfg(unix)]
#[gpui_kit::test]
fn not_now_by_the_button_by_escape_or_by_a_press_away_runs_nothing_keeps_nothing_and_asks_again(cx: &mut TestAppContext) {
    let dir = folder("notnow");
    let (_guard, handle, workspace) = scene(cx, &entry(&thing(&dir), ""));

    press(cx, handle, 0);
    click(cx, handle, "key-run-ask-no", "key-run-ask-no");
    assert_eq!(report(cx, &workspace), "", "the button says Not now");

    press(cx, handle, 0);
    assert!(report(cx, &workspace).starts_with("key run ask: "), "it is asked again: Not now is not kept");
    cx.simulate_keystrokes(handle, "escape");
    cx.run_until_parked();
    assert_eq!(report(cx, &workspace), "", "Esc says Not now");

    press(cx, handle, 0);
    assert!(report(cx, &workspace).starts_with("key run ask: "));
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert!(report(cx, &workspace).starts_with("key run ask: "), "Return answers nothing: a press that was meant for a pane never runs a program");

    let at = spots(cx, handle, "key-run-ask");
    let [x, y, width, height] = *at.get("key-run-ask").expect("the sheet is drawn");
    // A press on the card is not a press away; one on the bar's empty corner of the layer is.
    crate::workspace::popover_kit::click_at(cx, handle, x + width / 2.0, y + height / 2.0);
    assert!(report(cx, &workspace).starts_with("key run ask: "), "a press on the card does not answer it");
    crate::workspace::popover_kit::click_at(cx, handle, 4.0, 4.0);
    assert_eq!(report(cx, &workspace), "", "a press away says Not now");

    assert!(ran(&dir).is_empty(), "nothing ran");
    assert!(allowed(cx, &workspace).is_empty(), "and nothing was kept");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_same_line_under_two_entries_asks_once_and_another_line_asks_again(cx: &mut TestAppContext) {
    let dir = folder("two");
    let program = thing(&dir);
    // The folder is said: a stand-in pane's own folder is a made-up one, and a program is not started in a folder that is not there.
    let text = format!(
        "[[key_run]]\nkeys = \"cmd-shift-u\"\nrun = '{0}'\ncwd = '{1}'\n\n[[key_run]]\nkeys = \"cmd-shift-j\"\nrun = '{0}'\ncwd = '{1}'\nname = \"Same\"\n\n[[key_run]]\nkeys = \"cmd-shift-k\"\nrun = '{0} other'\ncwd = '{1}'\n",
        program.display(),
        dir.display()
    );
    let (_guard, handle, workspace) = scene(cx, &text);
    press(cx, handle, 0);
    click(cx, handle, "key-run-ask-yes", "key-run-ask-yes");
    cx.run_until_parked();
    press(cx, handle, 1);
    assert_eq!(report(cx, &workspace), "", "the second entry has the same line, which was said yes to");
    assert_eq!(ran(&dir).len(), 2);
    press(cx, handle, 2);
    assert!(report(cx, &workspace).starts_with("key run ask: thing | "), "a line that was never said yes to is asked");
    assert_eq!(ran(&dir).len(), 2);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_program_that_fails_is_told_in_one_quiet_line_with_the_first_line_it_said_and_one_that_is_not_there_says_so(cx: &mut TestAppContext) {
    let dir = folder("fails");
    let program = fails(&dir);
    let missing = dir.join("not-there");
    // The folder is said: a stand-in pane's own folder is a made-up one, and a program is not started in a folder that is not there.
    let here = format!("cwd = '{}'\n", dir.display());
    let table = entry(&program, &format!("name = \"Table\"\n{here}"));
    let gone = format!("[[key_run]]\nkeys = \"cmd-shift-j\"\nrun = '{}'\nname = \"Gone\"\n{here}", missing.display());
    let (_guard, handle, workspace) = scene(cx, &format!("{table}\n{gone}"));
    press(cx, handle, 0);
    click(cx, handle, "key-run-ask-yes", "key-run-ask-yes");
    cx.run_until_parked();
    assert_eq!(notice(cx, &workspace), Some("Table ended with status 3: no such table: runs".to_string()));

    press(cx, handle, 1);
    click(cx, handle, "key-run-ask-yes", "key-run-ask-yes");
    cx.run_until_parked();
    assert_eq!(notice(cx, &workspace), Some(format!("Gone did not start: {} is not there", missing.display())));
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_key_reaches_the_window_through_the_keymap_and_asks(cx: &mut TestAppContext) {
    let dir = folder("keymap");
    let (_guard, handle, workspace) = scene(cx, &entry(&thing(&dir), ""));
    cx.simulate_keystrokes(handle, "cmd-shift-u");
    cx.run_until_parked();
    assert!(report(cx, &workspace).starts_with("key run ask: thing | "), "the key that the file gave the entry reaches the window");
    assert!(ran(&dir).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_press_while_the_question_is_open_replaces_it_and_a_script_that_the_file_no_longer_has_is_not_run(cx: &mut TestAppContext) {
    let dir = folder("replace");
    let program = thing(&dir);
    let text = format!(
        "[[key_run]]\nkeys = \"cmd-shift-u\"\nrun = '{0}'\nname = \"First\"\n\n[[key_run]]\nkeys = \"cmd-shift-j\"\nrun = '{0} two'\nname = \"Second\"\n",
        program.display()
    );
    let (_guard, handle, workspace) = scene(cx, &text);
    press(cx, handle, 0);
    assert!(report(cx, &workspace).starts_with("key run ask: First | "));
    press(cx, handle, 1);
    assert!(report(cx, &workspace).starts_with("key run ask: Second | "), "the newer press is the question");
    cx.update(|_| crate::keymap::live::remember(&crate::config::KeysConfig::default()));
    press(cx, handle, 0);
    press(cx, handle, 1);
    assert!(ran(&dir).is_empty(), "nothing ran: the entries are not in the file any more");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_window_of_another_computer_runs_nothing_and_says_so(cx: &mut TestAppContext) {
    let dir = folder("computer");
    let (_guard, handle, workspace) = scene(cx, &entry(&thing(&dir), ""));
    workspace.update(cx, |ws, _| ws.machine = Some("build-box".to_string()));
    press(cx, handle, 0);
    assert_eq!(report(cx, &workspace), "", "no question is asked for a program that cannot run here");
    assert_eq!(notice(cx, &workspace), Some("thing is a program of this Mac, and this window is of build-box".to_string()));
    assert!(ran(&dir).is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_pane_runs_the_program_as_its_own_process_and_a_new_terminal_is_typed_the_line_and_neither_types_into_the_one_that_was_there(cx: &mut TestAppContext) {
    let dir = folder("places");
    let program = thing(&dir);
    let path = program.display().to_string();
    // What the new pane was asked to run in place of the login shell: the program where it was found, for a pane; nothing for a new Terminal, whose shell is typed the line.
    for (word, panes_after, tabs_after, runs) in [("pane", 2, 1, Some(vec![path.clone()])), ("new-terminal", 2, 2, None)] {
        let (_guard, handle, workspace) = scene(cx, &entry(&program, &format!("in = \"{word}\"\n")));
        let old = workspace.read_with(cx, |ws, _| ws.panes.keys().copied().collect::<Vec<_>>());
        assert_eq!(old.len(), 1);
        press(cx, handle, 0);
        click(cx, handle, "key-run-ask-yes", "key-run-ask-yes");
        cx.run_until_parked();
        let (after, programs) = workspace.read_with(cx, |ws, cx| {
            let new: Vec<Option<Vec<String>>> = ws.panes.iter().filter(|(id, _)| !old.contains(id)).map(|(_, pane)| pane.terminal.read(cx).program.clone()).collect();
            ((ws.panes.len(), ws.tabs.len()), new)
        });
        assert_eq!(after, (panes_after, tabs_after), "in = {word}: a new pane, beside the one that was there or in a tab of its own");
        assert_eq!(programs, [runs], "in = {word}: the program that the new pane runs");
        assert!(ran(&dir).is_empty(), "in = {word}: the window does not run it itself");
    }
}

#[test]
fn the_lines_that_were_said_yes_to_are_kept_in_the_order_they_came_without_a_line_twice_and_the_oldest_go_first() {
    let mut here = Here::from_state(&["a".to_string(), "b".to_string(), "a".to_string()]);
    assert_eq!(here.saved(), ["a", "b"], "a line that is there twice is there once");
    assert!(here.allow("c") && !here.allow("c"));
    assert!(here.is_allowed("c") && !here.is_allowed("d"));
    let many: Vec<String> = (0..300).map(|at| format!("line {at}")).collect();
    let kept = Here::from_state(&many).saved();
    assert_eq!(kept.len(), 128);
    assert_eq!((kept.first().map(String::as_str), kept.last().map(String::as_str)), (Some("line 172"), Some("line 299")), "the newest are kept");
}

#[gpui_kit::test]
fn a_pane_whose_program_is_not_there_says_so_and_no_pane_is_opened_for_it(cx: &mut TestAppContext) {
    let dir = folder("pane-gone");
    let missing = dir.join("not-there");
    let text = format!("[[key_run]]\nkeys = \"cmd-shift-j\"\nrun = '{}'\nin = \"pane\"\nname = \"Gone\"\n", missing.display());
    let (_guard, handle, workspace) = scene(cx, &text);
    press(cx, handle, 0);
    click(cx, handle, "key-run-ask-yes", "key-run-ask-yes");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| (ws.panes.len(), ws.tabs.len())), (1, 1), "a pane that could not run it is not opened");
    assert_eq!(notice(cx, &workspace), Some(format!("Gone did not start: {} is not there", missing.display())));
}
