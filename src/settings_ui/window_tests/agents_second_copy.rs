//! The Details of an agent's row say which folder its program was read in, and when the program stands in another folder too, where (the owner's A741: Claude Code stood on his Mac twice,
//! installed by npm and by its own installer, and the line said `Installed` and one version). A second copy is a fact and not a fault: the line under the row is still about what is wrong,
//! and the copy has no colour of a fault and no button. The programs are stand-ins in a home that the test made and none of them is run.

use super::agent_list::{entries_named, home_of, the_list};
use super::*;
use crate::agents_health::Where;
use crate::catalogue::State;
use crate::testkit::stage;
use std::path::{Path, PathBuf};

/// Claude Code twice: the native installer's link in `bin` to a file that is named for its version, and npm's link in `npm/bin` to the script of a package whose own file says its
/// version. The folders of both, the native one first.
fn claude_twice(home: &Path) -> (PathBuf, PathBuf) {
    let versions = home.join("share/claude/versions");
    std::fs::create_dir_all(&versions).unwrap();
    let native = stage::executable(&versions.join("2.1.295"), "#!/bin/sh\n");
    std::fs::create_dir_all(home.join("bin")).unwrap();
    std::os::unix::fs::symlink(&native, home.join("bin/claude")).unwrap();
    let package = home.join("lib/node_modules/@anthropic-ai/claude-code");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(package.join("package.json"), b"{\"name\":\"@anthropic-ai/claude-code\",\"version\":\"2.1.284\"}").unwrap();
    let script = stage::executable(&package.join("cli.js"), "#!/bin/sh\n");
    std::fs::create_dir_all(home.join("npm/bin")).unwrap();
    std::os::unix::fs::symlink(&script, home.join("npm/bin/claude")).unwrap();
    (home.join("bin"), home.join("npm/bin"))
}

#[gpui_kit::test]
fn the_details_say_which_folder_the_program_was_read_in_and_a_second_copy_as_a_quiet_fact(cx: &mut TestAppContext) {
    let home = home_of("second-copy");
    let (native, npm) = claude_twice(&home);
    let entry = entries_named(&["Claude Code"]).remove(0);
    let id = entry.id.clone();
    // How Check left it: signed out, so that the head says that. Nothing of Cursio's is in the home, so the line under the row is about the hooks, and that is where `Details` are.
    let (_guard, handle, view) = the_list(cx, &Config::default(), vec![(entry, State::NeedsSignIn)], &home);
    let look = |cx: &mut TestAppContext, dirs: Vec<PathBuf>| {
        let mut place = Where::under(&home);
        place.dirs = dirs;
        cx.update(|cx| view.update(cx, |view, cx| view.catalogue_look_in(place, cx)));
    };
    let shown = |folder: &Path| crate::os_paths::shown(folder);

    look(cx, vec![native.clone(), npm.clone()]);
    let line = format!("  health {id}: hooks -- Hooks are not installed [Install hooks] (details shut)\n");
    assert!(said(cx, &view).contains(&line), "{}", said(cx, &view));
    click(cx, handle, &format!("agents-health-details-{id}"));
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    let both = format!("    health {id} installed: ok -- 2.1.295 in {}; another copy: {}, 2.1.284\n", shown(&native), shown(&npm));
    assert!(seen.contains(&both), "the folder that is read, and the other copy with its own version: {seen}");
    assert!(boxes.has(&format!("agents-health-line-{id}-installed")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // A fact, not a fault: the line under the row is still about the hooks, with the one button that is theirs, and the copy has none.
    assert!(seen.contains(&line.replace("details shut", "details open")), "{seen}");
    let buttons: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("agents-health-fix-") || name.starts_with("agent-move-now-")).collect();
    assert_eq!(buttons, [&format!("agents-health-fix-{id}")], "{buttons:?}");

    // With npm's folder first, the page says it reads that one, and that the native installer's is the other.
    look(cx, vec![npm.clone(), native.clone()]);
    let seen = said(cx, &view);
    let both = format!("    health {id} installed: ok -- 2.1.284 in {}; another copy: {}, 2.1.295\n", shown(&npm), shown(&native));
    assert!(seen.contains(&both), "{seen}");

    // One copy: the folder it was read in, and no word of another.
    look(cx, vec![native.clone()]);
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("    health {id} installed: ok -- 2.1.295 in {}\n", shown(&native))), "{seen}");
    assert!(!seen.contains("another copy"), "{seen}");
}
