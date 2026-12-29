//! What a person is told of the program that runs now (G39): the read-me beside the files of the zip, and the two rules of `docs/WINDOWS.md` that tell what the
//! window and its console are. What they say that the code can be asked is asked of the code, so that a text that names a thing the program does not do, or that
//! speaks in the words of another system, fails here and says which.

use super::{read, unix};
use crate::win_install::STUB;

const READ_ME: &str = "release/windows/Read me first.txt";
const PAGE: &str = "docs/WINDOWS.md";

/// The words and the marks of a Mac, which a text for Windows has none of: the keys of a Mac are named by the key map of the system the program runs on.
const MAC_WORDS: [&str; 10] = ["Mac", "macOS", "Finder", "Dock", "Command-", "Option-", "Cmd", "\u{2318}", "\u{2325}", "\u{21e7}"];

/// The numbered rule of the page (`6. **A child has no console window.** ...`), as one line.
fn rule(page: &str, number: u32) -> &str {
    let start = format!("{number}. ");
    page.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("{PAGE} has no rule {number}"))
}

#[test]
fn no_word_of_a_mac_is_in_what_is_told_of_the_console_of_closing_and_of_quitting() {
    let page = unix(&read(PAGE));
    let read_me = unix(&read(READ_ME));
    for (name, text) in [("the read-me of the zip", read_me.as_str()), ("rule 6 of docs/WINDOWS.md", rule(&page, 6)), ("rule 10 of docs/WINDOWS.md", rule(&page, 10))] {
        for word in MAC_WORDS {
            assert!(!text.contains(word), "{name} has `{word}`: it is for Windows, and says Alt and Ctrl and Shift as the keys are called there");
        }
    }
}

/// What the read-me and the two rules say that the window and its console are, each held to the file that makes it so.
#[test]
fn what_the_read_me_and_the_rules_say_of_the_console_is_what_the_program_does() {
    let page = unix(&read(PAGE));
    let read_me = unix(&read(READ_ME));
    let (child, file) = (rule(&page, 6), rule(&page, 10));
    let launcher = read("release/windows/cursio_launch.rs");
    let console = read("core/src/os_console.rs");
    let process = read("core/src/os_process.rs");
    let main = read("src/main.rs");
    // A double-click starts the launcher, which is of the window subsystem, so Windows makes no console for it, and which starts the window with `CREATE_NO_WINDOW` (0x08000000).
    assert!(read_me.contains("no console window") && read_me.contains(STUB), "the read-me does not say that the start has no console window");
    assert!(launcher.contains("windows_subsystem = \"windows\""), "the launcher is no longer of the window subsystem");
    assert!(launcher.contains("creation_flags(0x0800_0000)"), "the launcher does not start the window with CREATE_NO_WINDOW");
    // The window is the file of every verb, so a console program; it lets go of the console that Windows still made for it when the console is its alone, and does so first.
    assert!(!main.contains("windows_subsystem"), "cursio.exe is of the window subsystem: rule 10 says that it is a console program");
    assert!(console.contains("GetConsoleProcessList") && console.contains("FreeConsole"), "src/os_console.rs no longer lets go of an own console");
    assert!(main.contains("os_console::let_go_when_alone();"), "the window does not let go of its console at its start");
    for said in ["`cursio-launch.exe`", "`cursio.exe`", "`os_console`", "CREATE_NO_WINDOW"] {
        assert!(child.contains(said), "rule 6 does not name {said}");
    }
    // A child that is started with no flag opens a console window of its own, and the one function that starts children says the flag.
    assert!(process.contains("const CREATE_NO_WINDOW: u32 = 0x0800_0000;") && process.contains("creation_flags("), "src/os_process.rs does not start a child with CREATE_NO_WINDOW");
    assert!(child.contains("`os_exec`") && read("core/src/os_exec.rs").contains("CREATE_NO_WINDOW"), "rule 6 names os_exec, which does not say the flag");
    // Rule 10: one file is the window and every verb, and the launcher is the one file with no console, which a hook or a verb that prints cannot be given.
    for said in ["console program", "`cursio.exe`", "`cursio-launch.exe`", "`current_exe()`"] {
        assert!(file.contains(said), "rule 10 does not name {said}");
    }
    assert!(read("core/src/hooks.rs").contains("std::env::current_exe()"), "the hooks are not given the file that is running, which rule 10 says they are");
}

/// Closing the window ends the window and leaves the session server and its panes running; `Quit and end all panes` is what ends them as well, and it is on Alt+Shift+Q.
#[test]
fn what_the_read_me_says_of_closing_and_of_quitting_is_what_the_window_does() {
    let read_me = unix(&read(READ_ME));
    let app = read("src/app.rs");
    let closed = app.split("cx.on_window_closed(").nth(1).and_then(|rest| rest.split(".detach();").next()).expect("src/app.rs has no handler for a window that is closed");
    assert!(closed.contains("cx.quit()"), "the app does not end when its last window is closed");
    assert!(!closed.contains("shutdown") && !closed.contains("quit_and_end"), "closing the window ends the session server");
    let actions = read("src/workspace/actions.rs");
    let ends = actions.split("pub fn quit_and_end(").nth(1).and_then(|rest| rest.split("\n    }\n").next()).expect("src/workspace/actions.rs has no quit_and_end");
    // MENDED to the new fact (build238, item 4): what ends the session server is `end_panes` now, so that the update from the window can end the panes without ending the app
    // (it starts the new build in between). `quit_and_end` is still that and then the app, and `end_panes` is still the one place that shuts the server.
    let shuts = actions.split("fn end_panes(").nth(1).and_then(|rest| rest.split("\n    }\n").next()).expect("src/workspace/actions.rs has no end_panes");
    // MENDED again to the new fact (b1519, item 2): `end_panes` no longer pauses for a fixed time after `self.session.shutdown()`; it ends the server through `shutdown_and_wait`, which
    // waits until the server's key file is gone. It is still the one place that shuts the server.
    assert!(shuts.contains("self.session.shutdown_and_wait("), "`end_panes` does not end the session server and wait for it to be gone");
    assert!(ends.contains("self.end_panes()") && ends.contains("cx.quit()") && ends.find("self.end_panes()") < ends.find("cx.quit()"), "`Quit and end all panes` does not end the session server and then the app");
    let keys = read("src/keymap/windows.rs");
    let row = keys.lines().find(|line| line.trim_start().starts_with("keys(\"quit-and-end-sessions\"")).expect("the keys of Windows have no row for quit-and-end-sessions");
    assert!(row.contains("\"alt-shift-q\""), "Quit and end all panes is no longer Alt+Shift+Q");
    let label = read("src/keymap/table.rs");
    // MENDED to the new fact (his A1033, the key table behind the language layer): the titles of the key table's rows stand behind it, so the row reads `tr_const!("Quit and end all panes")` where it
    // read the bare text; the command's id and its words are the same as they were.
    assert!(label.contains("row(\"quit-and-end-sessions\", tr_const!(\"Quit and end all panes\")"), "the command is no longer called `Quit and end all panes`");
    for said in ["Closing the window leaves", "session server", "Quit and end all panes", "Alt+Shift+Q"] {
        assert!(read_me.contains(said), "the read-me does not say `{said}` of closing the window");
    }
}

/// The update is said two ways, in this order. From the window comes first: the card's `Update`, then `Downloaded and checked` and `Restart to update`, that it restarts
/// by itself only through `Install updates automatically` (on until the person turns it off), that the panes keep running, that the old build stays, and what is not replaced that way and what to do when a release says so. By hand is the way for a card that
/// does not come, in four steps that run in an order that writes over nothing that runs: the old build ends its own server before any file is written over (a server of another
/// version refuses to be ended by a program of this one), the zip is unpacked over the folder, the new build is started, and the folder of the old one goes last.
///
/// MENDED to the new fact (build238, item 5): the text began at `To update a Cursio that is already here (Cursio never replaces itself):` with the four steps and nothing before
/// them, and it was held that the steps were four and in that order. The program updates itself from the window now, so the text says that first and the four steps follow it as
/// the way by hand; the four steps, their words and their order are held as they were.
#[test]
fn the_update_in_the_read_me_is_the_card_first_and_four_steps_by_hand_in_the_order_that_writes_over_nothing_that_runs() {
    let read_me = unix(&read(READ_ME));
    let update = read_me.split("To update a Cursio that is already here").nth(1).expect("the read-me says how to update");
    let at = |number: u32| update.find(&format!("\n  {number}. ")).unwrap_or_else(|| panic!("the update has no step {number}"));
    let (one, two, three, four) = (at(1), at(2), at(3), at(4));
    assert!(one < two && two < three && three < four, "the steps of the update are not in order");
    assert!(update.find("\n  5. ").is_none(), "the update has more than four steps");
    assert!(!read_me.contains("Cursio never replaces itself"), "the read-me says that Cursio never replaces itself, and it updates itself from the window");
    // From the window, before the steps by hand, and the steps are said to be for the card that does not come.
    let (window, by_hand) = (update.find("From the window.").expect("the update does not begin with the window"), update.find("By hand, when the card does not come").expect("the steps are not said to be by hand"));
    assert!(window < by_hand && by_hand < one, "the window is not said first and the steps by hand after it");
    // The words are looked for in the order that the card says them, with the line ends of the text taken for spaces: where a line breaks is not what is held.
    let from_the_window = update[window..by_hand].split_whitespace().collect::<Vec<_>>().join(" ");
    let mut last = 0;
    // Mended to the new fact (`install_updates` is on unless the file says `false`): the read-me says that only that switch restarts it by itself, no longer that nothing does unless it is turned on.
    for said in ["Update", "Downloaded and checked", "Restart to update", "restarts by itself only through", "keep running", "for a way back", "cursio.cmd, cursio-launch.exe", "run the setup again"] {
        let found = from_the_window[last..].find(said).unwrap_or_else(|| panic!("the part for the window does not say `{said}` after what it said before: {from_the_window}"));
        last += found + said.len();
    }
    let steps = [&update[one..two], &update[two..three], &update[three..four], &update[four..]];
    for (step, said) in [
        (0, ["Alt+Shift+Q", "--kill-server", "before step 2"]),
        (1, ["Unpack the new zip", "same folder as the old one", "Replace the files"]),
        (2, ["Start cursio-launch.exe", "Windows asks about the new build", "once again"]),
        (3, ["delete the folder of the old one", "new version works", "When"]),
    ] {
        for word in said {
            assert!(steps[step].contains(word), "step {} of the update does not say `{word}`: {}", step + 1, steps[step]);
        }
    }
}

/// The README of the folder tells the console and the launcher once, as they are built, and has a row for each file of the folder that the build uses.
#[test]
fn the_readme_of_the_folder_tells_of_the_launcher_and_the_console_once_and_as_they_are_built() {
    let text = unix(&read("release/windows/README.md"));
    assert_eq!(text.matches("\n### The launcher and the console\n").count(), 1, "the part on the launcher and the console is there twice, and the older one says what is built is not");
    for old in ["that is the next step and is not built", "Given none it runs `start \"\" /min` of the program", "The shortcut of the installer is `runminimized`"] {
        assert!(!text.contains(old), "the README says `{old}` of the launcher, and the launcher is built and runs the stub");
    }
    // What the part says the launcher does is what `cursio.cmd` does, and what the stub is.
    let cmd = read("release/windows/cursio.cmd");
    assert!(cmd.contains("start \"\" \"%ROOT%cursio-launch.exe\"") && text.contains("runs `start \"\" cursio-launch.exe`"), "cursio.cmd and the README do not say the same of a start with no words");
    for file in ["cursio.ico", "make_ico.ps1", "resource.rs", "cursio.manifest"] {
        assert!(text.contains(&format!("| `{file}` |")), "the table of release/windows/README.md has no row for {file}");
        assert!(crate::testkit::tree::root().join("release/windows").join(file).is_file(), "{file} is not in release/windows");
    }
}
