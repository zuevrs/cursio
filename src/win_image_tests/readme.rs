//! What `release/windows/README.md` says of the Windows image (t4) and what the README of the repository says of Windows (t6): each fact that a person
//! or a release maintainer acts on is held, so that a rewrite of the page cannot drop it without a test saying which.

use super::{read, unix};
use std::path::Path;

const FOLDER_README: &str = "release/windows/README.md";

#[test]
fn the_readme_of_the_folder_says_how_the_zip_is_made_on_the_test_pc_and_where_it_ends() {
    let text = unix(&read(FOLDER_README));
    // The page names no tool of the maintainer's own (it used to name the one that made the zip and the folder it pulled the zip into); the steps and the
    // places on the PC are what is held.
    for needle in [
        "### Making the zip on the Windows test PC",
        "a worktree of REV under `C:\\cp\\w\\`",
        "`C:\\cp\\out\\VERSION\\`",
        "to a folder outside the repository",
        "DRAFT release by hand",
        "`release.yml` is the Mac release and has no Windows step",
        "`CI_WINDOWS_RUNS_ON`",
        "It has not been built",
    ] {
        assert!(text.contains(needle), "{FOLDER_README} does not say `{needle}`");
    }
    // Every file that the section names is in the folder, and the table of the folder lists it.
    for file in ["package.ps1", "cursio.cmd", "cursio_launch.rs", "Read me first.txt", "cursio.iss"] {
        assert!(text.contains(&format!("| `{file}` |")), "{FOLDER_README} has no row for {file}");
        assert!(Path::new(env!("CARGO_MANIFEST_DIR")).join("release/windows").join(file).is_file(), "{file} is not in release/windows");
    }
}

#[test]
fn the_readme_of_the_folder_says_what_a_clean_pc_needs_in_the_words_the_program_says_and_with_the_measures_that_were_made() {
    let text = unix(&read(FOLDER_README));
    for needle in [
        "Windows 10 version 1809 (build 17763) or later",
        "### Git for Windows (a hard need)",
        "`%LOCALAPPDATA%\\Programs\\Git\\cmd`",
        "[target.x86_64-pc-windows-msvc]",
        "`dumpbin /dependents`",
        "`VCRUNTIME140.dll`",
        "### WebView2: not needed, not read",
        "HKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        "the value `pv`",
        "`HKEY_CURRENT_USER\\Software\\Microsoft\\EdgeUpdate\\Clients\\{...}`",
    ] {
        assert!(text.contains(needle), "{FOLDER_README} does not say `{needle}`");
    }
    // The sentence it quotes is the one the program says at start and in `cursio doctor`, and the address is the one of the worktree's sentence.
    assert!(text.contains(&crate::win_git::missing_words()), "the README quotes the words of a missing git:\n{}", crate::win_git::missing_words());
    assert!(text.contains(crate::win_git::GET_IT));
    // The floor that it names is the installer's.
    assert!(unix(&read("release/windows/cursio.iss")).contains("MinVersion=10.0.17763"));
}
const ROOT_README: &str = "README.md";

/// The text of the part of the README that follows `heading`, up to the next heading of the same level.
fn part<'a>(text: &'a str, heading: &str) -> &'a str {
    let from = text.find(heading).unwrap_or_else(|| panic!("the README has no {heading:?}"));
    let rest = &text[from + heading.len()..];
    &rest[..rest.find("\n## ").unwrap_or(rest.len())]
}

#[test]
fn the_readme_has_a_windows_part_with_the_smartscreen_steps_the_logs_and_what_is_not_done_as_a_list() {
    let text = unix(&read(ROOT_README));
    let windows = part(&text, "\n## On Windows\n");
    for needle in [
        "\"Windows protected your PC\" (SmartScreen)",
        "click **More info**, then **Run anyway**",
        "`cursio-<version>-windows-x64.zip`",
        "`.sha256` file",
        "[Git for Windows](https://git-scm.com/download/win)",
        "`%LOCALAPPDATA%\\cursio\\logs`",
        "`window.log`",
        "`server.log`",
        "`crash-<date>-<time>-<number>.txt`",
        "never a path of yours",
        "[release/windows/README.md](release/windows/README.md)",
    ] {
        assert!(windows.contains(needle), "the Windows part of the README does not say `{needle}`");
    }
    assert!(windows.contains(crate::win_git::GET_IT), "the README gives the place to get Git for Windows that the program says");
    // The names it gives are the names that the code writes (the crash file's is held in crash_file).
    assert_eq!(crate::window_log::FILE, "window.log");
    assert!(crate::config::log_path().ends_with("server.log"));
    // What is not done is a list, a line for each thing, and the verbs that `cursio doctor` lists as not there yet are in it (a test of the doctor
    // holds that list to `NOT_YET`).
    let gaps = windows.split("What does not work on Windows yet:\n").nth(1).expect("the Windows part lists what does not work yet");
    let items = gaps.lines().filter(|line| line.starts_with("- ")).count();
    assert!(items >= 10, "{items} lines of what does not work yet: the list of the reports of build174 to build182 is longer");
    // `cursio browser` is not among them any more: it runs on Windows. The list says what was seen of it and what was not (the pane in a real window), and
    // no longer says that it is not there (mended to the new fact: the line that said so was `... and the Browser pane (`cursio browser`) are not there`).
    for verb in ["cursio screen", "cursio rail", "cursio --voice", "app-server"] {
        assert!(gaps.contains(&format!("`{verb}`")), "the list does not name `{verb}`, which `cursio doctor` lists as not on Windows yet");
    }
    assert!(!gaps.contains("the Browser pane (`cursio browser`) are not there"), "the README still says that the browser is not on Windows");
    assert!(gaps.contains("The browser of the agents (`cursio browser`") && gaps.contains("has not been seen by a person"), "the list says what was seen of the browser, and what was not");
    // The line about the other systems names the build for Windows, and the sentence of the floor of the Mac release is where it was.
    assert!(text.contains("with a first, unsigned build for Windows (On Windows, above)"));
    assert!(text.contains("macOS 15 or newer"));
}
#[test]
fn the_readme_names_the_crash_file_as_the_code_names_it_and_says_what_is_in_it() {
    let text = unix(&read(ROOT_README));
    let windows = part(&text, "\n## On Windows\n");
    // `crash-<date>-<time>-<number>.txt` is `crash-2026-11-05-011012-4242.txt`: the date, the time of day and the number of the process.
    let name = crate::crash_file::file_name(1_793_841_012, 4242);
    assert_eq!(name, "crash-2026-11-05-011012-4242.txt");
    assert!(windows.contains("`crash-<date>-<time>-<number>.txt`") && name.starts_with("crash-") && name.ends_with(".txt"));
    // What the README says is in it (the version and the first words of the panic) is what `text` writes, and it says no more.
    let file = crate::crash_file::text("1.2.3", "abc", 1_793_841_012, "panic in the main thread at a/b.rs:1:2: words");
    assert!(file.contains("version: 1.2.3") && file.contains("panic in the main thread at a/b.rs:1:2: words"), "{file}");
    assert!(windows.contains("with the version and the first words of the panic and never a path of yours"));
}

#[test]
fn the_readme_says_that_windows_11_is_the_only_windows_it_has_run_on_and_does_not_promise_windows_10() {
    let text = unix(&read(ROOT_README));
    let windows = part(&text, "\n## On Windows\n");
    let first = windows.trim_start().split("\n\n").next().expect("the Windows part has a first paragraph");
    // What was run is Windows 11 (the build was tried on a Windows 11 PC). The floor of the code is named, and it is told not to be a promise: the README said "a first build for
    // 64-bit Windows 10 (version 1809 or newer) and Windows 11" while nothing had run on Windows 10 (the 1809 is what the pseudo-console of a pane needs).
    assert!(first.contains("There is a first build for 64-bit Windows 11."), "{first}");
    assert!(first.contains("It has been run on Windows 11 and on no other Windows."), "{first}");
    assert!(first.contains("Windows 10 version 1809 or newer") && first.contains("Nobody has run it on Windows 10"), "{first}");
    assert!(first.contains("not a promise that it works there"), "{first}");
    assert!(!first.contains("first build for 64-bit Windows 10") && !first.contains("Windows 10 (version 1809 or newer) and Windows 11"), "{first}");
    // The pointer at the end of the Download part says the same in short.
    let download = part(&text, "\n## Download\n");
    let pointer = download.lines().find(|line| line.starts_with("On a PC?")).expect("the Download part points a person on a PC to the Windows part");
    assert!(pointer.contains("64-bit Windows 11") && pointer.contains("no other Windows") && !pointer.contains("Windows 10"), "{pointer}");
    // The floor that the README names is the one that the installer and the doctor name (the README of the folder holds the same line).
    assert!(unix(&read("release/windows/cursio.iss")).contains("MinVersion=10.0.17763") && unix(&read("src/doctor/windows.rs")).contains("Windows 10 version 1809"));
}

#[test]
fn the_download_part_asks_a_person_on_an_intel_mac_or_windows_on_arm_to_open_an_issue_and_says_they_would_be_the_first() {
    let text = unix(&read(ROOT_README));
    let download = part(&text, "\n## Download\n");
    let line = download.lines().find(|line| line.starts_with("Intel Mac or Windows on ARM? Open an issue")).expect("the Download part has the line for the two kinds of machine that nobody has tried");
    assert!(line.contains("https://github.com/cursio-dev/cursio/issues") && line.contains("has not been tried on either") && line.contains("you would be the first"), "{line}");
    // It stands with the requirements, after the sentence that says who the release is for and before the words about the alpha, and not at the end of the page.
    let at = |needle: &str| download.find(needle).unwrap_or_else(|| panic!("the Download part has no {needle:?}"));
    assert!(at("You need a Mac with Apple silicon") < at("Intel Mac or Windows on ARM?") && at("Intel Mac or Windows on ARM?") < at("This is an alpha"));
}