//! The rule of what the Mac is asked to do with a path, at the one place every door passes (`fix120`, b361). A folder that came by a clone
//! carries a script, an app or an installer with no quarantine mark, and the Mac's `open` RUNS what it is given, so the arguments are made
//! here and not by each door: the Files menu's `Open` had the rule and the preview's `Open` had none.
//!
//! The second half is the map of every place that hands a path of a person's folder to the Mac, kept as a test as `page_doors_tests` keeps the
//! addresses: a new one fails it until a person has read what it opens and has given it a row.

use super::*;
use crate::testkit::scratch::Scratch;

/// What `open` would be given, as words.
fn words(path: &Path, how: Open) -> Vec<String> {
    open_arguments(path, how).iter().map(|part| part.to_string_lossy().into_owned()).collect()
}

fn path_text(path: &Path) -> String {
    path.display().to_string()
}

/// Names of the kinds that run, with capitals, a second dot, a space, and a name that is only the kind.
const RUNNING_NAMES: [&str; 14] = [
    "a.command", "A.COMMAND", "b.Tool", "c.terminal", "d.app", "e.workflow", "f.scpt", "g.pkg", "a.Pkg", "h.dmg", "a.tar.dmg", "b c.jar", "x.JAR", "y.Jar",
];

/// Names that look like a kind that runs and are not one.
const QUIET_NAMES: [&str; 8] = ["a.command.txt", "a.commands", "a.app2", "command", "jar", "a.jarx", "notes.md", "main.rs"];

#[test]
fn every_kind_that_runs_is_opened_as_text_whatever_door_asks_for_the_mac_s_own_way() {
    let scratch = Scratch::new("open-guard-default");
    let dir = scratch.create();
    for name in RUNNING_NAMES {
        let path = dir.join(name);
        std::fs::write(&path, "echo hi\n").unwrap();
        assert_eq!(words(&path, Open::Default), vec!["-t".to_string(), path_text(&path)], "{name}: the Mac's own way would run it");
        assert!(runs_when_opened(&path), "{name} is a kind that runs");
    }
    for name in QUIET_NAMES {
        let path = dir.join(name);
        std::fs::write(&path, "text\n").unwrap();
        assert_eq!(words(&path, Open::Default), vec![path_text(&path)], "{name}: the Mac shows it, so it is left to the Mac");
        assert!(!runs_when_opened(&path), "{name} is not a kind that runs");
    }
}

#[cfg(unix)]
#[test]
fn a_file_that_is_gone_is_judged_by_its_name_and_a_link_by_what_it_leads_to_as_well() {
    let scratch = Scratch::new("open-guard-links");
    let dir = scratch.create();
    let gone = dir.join("gone.jar");
    assert_eq!(words(&gone, Open::Default), vec!["-t".to_string(), path_text(&gone)], "a name that runs is held back whether or not the file is there");
    let script = dir.join("setup.command");
    std::fs::write(&script, "echo hi\n").unwrap();
    let plain_name = dir.join("readme.txt");
    std::os::unix::fs::symlink(&script, &plain_name).unwrap();
    assert_eq!(words(&plain_name, Open::Default), vec!["-t".to_string(), path_text(&plain_name)], "a `.txt` link to a script runs the script");
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "text\n").unwrap();
    let running_name = dir.join("fake.command");
    std::os::unix::fs::symlink(&notes, &running_name).unwrap();
    assert_eq!(words(&running_name, Open::Default), vec!["-t".to_string(), path_text(&running_name)], "a `.command` link to text is held back by its name");
    let quiet = dir.join("quiet.txt");
    std::os::unix::fs::symlink(&notes, &quiet).unwrap();
    assert_eq!(words(&quiet, Open::Default), vec![path_text(&quiet)], "a link from text to text is left to the Mac");
}

#[test]
fn the_ways_that_name_what_they_do_are_kept_and_are_not_held_back() {
    let scratch = Scratch::new("open-guard-kept");
    let dir = scratch.create();
    for name in ["a.command", "notes.md"] {
        let path = dir.join(name);
        std::fs::write(&path, "x\n").unwrap();
        assert_eq!(words(&path, Open::Text), vec!["-t".to_string(), path_text(&path)], "{name}: as text is as text");
        assert_eq!(words(&path, Open::Show), vec!["-R".to_string(), path_text(&path)], "{name}: a file is shown in Finder, selected");
        // The person named the app: a script handed to an editor is a document of the editor, and a program that is named to run files has
        // been asked to. The ways are told apart so that nobody takes the one for the other.
        assert_eq!(words(&path, Open::With("Zed")), vec!["-a".to_string(), "Zed".to_string(), path_text(&path)], "{name}: the named app");
    }
}

#[test]
fn a_folder_that_runs_when_it_is_opened_is_shown_in_finder_and_not_opened() {
    let scratch = Scratch::new("open-guard-folders");
    let dir = scratch.create();
    // (A Mac's disk does not tell `Tool.app` from `TOOL.APP`, so the capitals are in another name.)
    for name in ["Tool.app", "OTHER.APP", "flow.workflow", "x.pkg", "image.dmg", "run.command"] {
        let folder = dir.join(name);
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(words(&folder, Open::Show), vec!["-R".to_string(), path_text(&folder)], "{name}: `open` on the folder itself would launch it");
        assert_eq!(words(&folder, Open::Default), vec!["-t".to_string(), path_text(&folder)], "{name}: and as the Mac's own way it is held back too");
    }
    for name in ["src", "docs.d", "app", "my app"] {
        let folder = dir.join(name);
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(words(&folder, Open::Show), vec![path_text(&folder)], "{name}: a folder is opened in Finder");
        assert_eq!(words(&folder, Open::Default), vec![path_text(&folder)], "{name}: and left to the Mac");
    }
}

/// `files::open` goes through the same arguments, and an offscreen build records them (it never opens anything: a person's Mac is under it).
#[cfg(feature = "offscreen")]
#[test]
fn open_gives_the_mac_what_open_arguments_made_and_nothing_else() {
    let scratch = Scratch::new("open-guard-recorded");
    let dir = scratch.create();
    let script = dir.join("go.tool");
    std::fs::write(&script, "echo hi\n").unwrap();
    open(&script, Open::Default);
    let mine = |tail: &str| opened().into_iter().filter(|line| line.ends_with(tail)).collect::<Vec<_>>();
    assert_eq!(mine(&path_text(&script)), vec![format!("-t {}", script.display())]);
}

// ---- the map of the doors ---------------------------------------------------------------------------------------------------------------

/// What each door is called in the code. The addresses (`links::open`, `cx.open_url`) are `page_doors_tests`'s. `files::open_told(` is `files::open(` that also gives back the
/// words for a program that was named and is not there (build263b): the same arguments, `open_arguments`.
const NEEDLES: [&str; 5] = ["files::open(", "files::open_told(", "\"/usr/bin/open\"", "cx.open_with_system(", "cx.reveal_path("];

/// Every place outside the tests that hands the Mac a path, with how many times and what the path is and how it is opened. A row says
/// whether the Mac's `open` can RUN what it is given and what stops it.
const FILE_DOORS: [(&str, &str, usize, &str); 21] = [
    // MENDED to the new fact (agent_page_retire): the sheet of an agent's settings is gone, and its one row (three calls) with it; the page of an agent has the one call that it kept.
    (
        "files::open(",
        "src/settings_ui/agent_page.rs",
        1,
        "the page of an agent: `Open file` on the line of its settings file, opened as TEXT (`Open::Text`, which never runs: `open_arguments` gives `-t`), and only where the \
         file is there (`Facts::can_open_file`)",
    ),
    // A new row: the frame `Allowed` of the same page has `Open file` on the settings file whose rules the card counts.
    (
        "files::open(",
        "src/settings_ui/agent_page/allowed.rs",
        1,
        "the frame `Allowed` of the page of an agent: `Open file` on the settings file whose allow-rules the card counts, opened as TEXT (`Open::Text`, which never runs: `open_arguments` gives \
         `-t`), and only where the file is there",
    ),
    (
        "files::open_told(",
        "src/workspace/card/preview.rs",
        2,
        "the head's Open of the file in the viewer: the app that the person named (`Open::With`, their own choice) or the Mac's own way \
         (`Open::Default`: a file that runs is opened as text by `open_arguments`, b361); what it cannot start is said in the pane's words",
    ),
    (
        "files::open(",
        "src/workspace/card/session_rows.rs",
        1,
        "Reveal of a session's file: `Open::Show`, selected in Finder; the file is the agent's own and is never opened",
    ),
    (
        "files::open(",
        "src/links.rs",
        1,
        "`open_picture`: the file of a picture of a Thread, only when it is named as one (`png`, `jpg`, `jpeg`, `gif`, `webp`) and is there: the Mac's own \
         way (`Open::Default`, which `open_arguments` keeps from running a file)",
    ),
    (
        "files::open(",
        "src/settings_ui/about_page.rs",
        1,
        "Settings, About: the dmg of a newer Cursio that Cursio downloaded and checked, shown in Finder (`Open::Show`, `-R`: the Mac selects it and runs \
         nothing; Cursio never opens the installer, and a quarantine mark is the Mac's to put when the person does)",
    ),
    (
        "files::open(",
        "src/settings_ui/catalogue_page/health.rs",
        1,
        "the Health page's fix `OpenFolder` (`agents_health`): an agent's own folder, its home when its settings file cannot be read or its folder of \
         sessions when they cannot be listed, shown in Finder (`Open::Show`, `-R`: the Mac selects it and runs nothing)",
    ),
    // MENDED to the new fact (b3375): the group Storage has a second `Show folder`, on the folder of Cursio's state.
    // Mended to the NEW fact (b3638): the row `Logs` has `Open log` (the row `Window log` until his A1163d), a third place, on the window's own log.
    (
        "files::open(",
        "src/settings_ui/diagnostics_page.rs",
        3,
        "Settings, Diagnostics: `Show folder` on the folder where Cursio keeps its logs and, in the group Storage, on the folder of its state, shown in Finder \
         (`Open::Show`, `-R`: the Mac selects the folder and runs nothing; both folders are Cursio's own and the buttons open no file in them), and `Open log` \
         on `window.log`, the file that Cursio itself writes, opened as text (`Open::Text`, `-t`: the Mac shows it in a text editor and runs nothing)",
    ),
    // MENDED to the new fact (b4685): the sheet `Remove Cursio from this Mac…` shows Cursio's own app in Finder where it cannot move it to the Trash itself.
    (
        "files::open(",
        "src/settings_ui/leave.rs",
        1,
        "Settings, About, the sheet `Remove Cursio from this Mac…`: its last button shows the app's own bundle in Finder (`Open::Show`, `-R`: the Mac selects it and runs nothing) when the app is not in \
         Applications, or when the move to the Trash was refused; the path is the program that is running, never one that a person or a clone gave",
    ),
    ("files::open(", "src/workspace/firstrun.rs", 1, "the report that Report a Problem wrote, shown in Finder (`Open::Show`)"),
    (
        "files::open(",
        "src/workspace/menus.rs",
        // MENDED to the new fact (b3453): a pane's menu has a third, `Show in Finder` over a path or a `file:` link of the Terminal that exists.
        3,
        "the Files menu: Show in Finder (`Show`) and Open (`Default`: guarded by `open_arguments`); a Terminal pane's menu: Show in Finder on a path or `file:` link under the pointer \
         that exists (`Show`, `-R`: the Mac selects it and runs nothing)",
    ),
    (
        "files::open_told(",
        "src/workspace/menus.rs",
        1,
        "the Files menu's Open in one of `editors()` (`With`): the program of the person's choosing, and the words when it is not there",
    ),
    ("files::open(", "src/workspace/plugins.rs", 1, "the log that Cursio wrote for a plugin, shown in Finder (`Open::Show`)"),
    ("\"/usr/bin/open\"", "src/config.rs", 1, "`open_settings`: Cursio's own settings file as text (`-t`) on this Mac, `xdg-open` elsewhere"),
    (
        "\"/usr/bin/open\"",
        "src/control/open.rs",
        1,
        "`open -a` with Cursio's own app bundle, to start the window; no path of a person's folder goes to it",
    ),
    // Mended to the new fact (build261, r259): the start of an editor that is an app of this Mac with no command line of its own.
    (
        "\"/usr/bin/open\"",
        "src/editor.rs",
        1,
        "`editor::plan`: an editor app that has no command of its own (`spec().app`) is started by `open -a APP` with the person's folder or file as \
         its argument; the app is one that was found installed and the path is only opened BY it as a document, so the Mac runs nothing that the path names",
    ),
    ("\"/usr/bin/open\"", "src/files.rs", 1, "`files::open`: the one door for a path of a person's folder; its arguments are `open_arguments`'s"),
    (
        "\"/usr/bin/open\"",
        "src/install_from_image.rs",
        1,
        "the disk image that installs itself: starts the copy of Cursio that it has just made in Applications (`open -n APP --args ...`, or `open APP` when that copy runs already). \
         These are the very bytes that the person has just allowed to run by opening them from the image (the copy is made with `ditto --noqtn` for that reason); no file of a clone \
         or of a download is given to it, and the volume goes to the copy as an argument, never as something to open",
    ),
    ("\"/usr/bin/open\"", "src/region.rs", 1, "the Screen Recording pane of System Settings: a fixed address, no path"),
    (
        "cx.open_with_system(",
        "src/guide.rs",
        1,
        "`docs/GUIDE.md` of the app's own folder: a fixed name that ends `.md`, which the Mac shows and does not run",
    ),
    (
        "cx.reveal_path(",
        "src/links.rs",
        1,
        "a `file:` link of a Thread or a page that leads to a file that exists is REVEALED in Finder and never opened (`links::clicked`)",
    ),
];

#[test]
fn every_place_that_hands_a_path_to_the_mac_is_named_with_what_it_is_given() {
    let mut found: Vec<(String, String, usize)> = Vec::new();
    for (file, lines) in crate::inbound_doors_tests::code() {
        for needle in NEEDLES {
            let count: usize = lines.iter().map(|line| line.matches(needle).count()).sum();
            if count > 0 {
                found.push((needle.to_string(), file.clone(), count));
            }
        }
    }
    found.sort();
    let mut said: Vec<(String, String, usize)> = FILE_DOORS.iter().map(|(needle, file, count, _)| (needle.to_string(), file.to_string(), *count)).collect();
    said.sort();
    assert_eq!(
        found, said,
        "a place that hands a path to the Mac's `open` is new, gone or has another count: read what it opens, whether the Mac can RUN it (a clone's \
         script, app or installer carries no quarantine mark) and give it a row in FILE_DOORS; a door that opens a person's file takes `files::open`, \
         so that `open_arguments` is the one rule"
    );
}

#[test]
fn every_row_of_the_map_says_why_the_mac_cannot_run_what_the_door_opens() {
    for (needle, file, _, why) in FILE_DOORS {
        assert!(why.len() > 30, "{needle} in {file}: a row says in words what it opens and why that does not run");
        assert!(crate::testkit::tree::root().join(file).is_file(), "{file} is not a file of the code any more: take its row out");
    }
}
