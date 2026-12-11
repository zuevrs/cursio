//! Where an editor is looked for, and what is not one: the tests of `detect`. The launchers here are files that are never run.

use super::*;

fn scratch(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("cursio-editor-find-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file that can be run, with `text` in it, where a launcher would be.
#[cfg(unix)]
fn launcher(path: &Path, text: &str) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    crate::testkit::stage::with_mode(path, text, 0o755)
}

/// What the `cursor` that Cursor Agent's installer puts in `~/.local/bin` says: without the Cursor app on the `PATH` it only answers
/// `cursor agent`, and anything else is an error that names the missing app.
#[cfg(unix)]
const AGENT_SHIM: &str = "#!/bin/sh\nset -eu\nif [ \"${1:-}\" != \"agent\" ]; then\n  echo \"Error: No Cursor IDE installation found. Use 'cursor agent' or 'agent' to run the agent.\" 1>&2\n  exit 1\nfi\nexec \"$HOME/.local/bin/agent\" \"$@\"\n";

#[cfg(unix)]
#[test]
fn the_cursor_command_that_cursor_agent_installs_is_not_the_cursor_editor() {
    let root = scratch("shim");
    let (agent_bin, other_bin) = (root.join("agent-bin"), root.join("bin"));
    launcher(&agent_bin.join("cursor"), AGENT_SHIM);
    let zed = launcher(&other_bin.join("zed"), "#!/bin/sh\n");
    let found = detect(&Roots { path: vec![agent_bin.clone(), other_bin.clone()], ..Roots::default() });
    assert_eq!(found, vec![Found { editor: Editor::Zed, launcher: zed }], "a Mac with the agent's command and no Cursor has Zed, not Cursor");
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn a_real_cursor_after_the_agents_command_on_the_path_is_found_and_so_is_the_app_before_it() {
    let root = scratch("shim-then-real");
    let (agent_bin, real_bin, apps) = (root.join("agent-bin"), root.join("real-bin"), root.join("Applications"));
    launcher(&agent_bin.join("cursor"), AGENT_SHIM);
    let real = launcher(&real_bin.join("cursor"), "#!/usr/bin/env bash\nexec \"$APP/cli\" \"$@\"\n");
    let found = detect(&Roots { path: vec![agent_bin.clone(), real_bin], ..Roots::default() });
    assert_eq!(found, vec![Found { editor: Editor::Cursor, launcher: real }], "the search goes on past the shim, to the next folder of the PATH");
    let inside = launcher(&apps.join("Cursor.app/Contents/Resources/app/bin/cursor"), "#!/usr/bin/env bash\n");
    let with_app = detect(&Roots { apps: vec![apps], path: vec![agent_bin], ..Roots::default() });
    assert_eq!(with_app, vec![Found { editor: Editor::Cursor, launcher: inside }]);
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn a_zed_in_an_sbin_folder_is_the_daemon_of_openzfs_and_not_the_editor() {
    let root = scratch("zfs");
    let (sbin, bin) = (root.join("sbin"), root.join("bin"));
    launcher(&sbin.join("zed"), "#!/bin/sh\n");
    assert_eq!(detect(&Roots { path: vec![sbin.clone()], ..Roots::default() }), vec![], "an `sbin` has no editor in it");
    let zed = launcher(&bin.join("zed"), "#!/bin/sh\n");
    assert_eq!(detect(&Roots { path: vec![sbin, bin], ..Roots::default() }), vec![Found { editor: Editor::Zed, launcher: zed }]);
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn an_app_named_with_a_version_is_found_by_the_start_of_its_name_and_the_newest_one_is_the_launcher() {
    let root = scratch("versions");
    let apps = root.join("Applications");
    launcher(&apps.join("PyCharm 2025.1.app/Contents/MacOS/pycharm"), "#!/bin/sh\n");
    let newest = launcher(&apps.join("PyCharm 2025.2.app/Contents/MacOS/pycharm"), "#!/bin/sh\n");
    let community = launcher(&apps.join("IntelliJ IDEA CE.app/Contents/MacOS/idea"), "#!/bin/sh\n");
    // A folder with the start of a name and nothing to start in it is no editor, and `Android Studio Preview.app` is the studio's.
    std::fs::create_dir_all(apps.join("WebStorm 2025.2.app/Contents")).unwrap();
    let studio = launcher(&apps.join("Android Studio Preview.app/Contents/MacOS/studio"), "#!/bin/sh\n");
    let found = detect(&Roots { apps: vec![apps], ..Roots::default() });
    assert_eq!(
        found,
        vec![
            Found { editor: Editor::IntelliJIdea, launcher: community },
            Found { editor: Editor::PyCharm, launcher: newest },
            Found { editor: Editor::AndroidStudio, launcher: studio },
        ]
    );
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn the_folders_of_programs_that_windows_has_are_read_the_same_way_with_a_slash_between_the_names() {
    let root = scratch("programs");
    let programs = root.join("Programs");
    let code = launcher(&programs.join("Microsoft VS Code/bin/code.cmd"), "@echo off\r\n");
    let idea = launcher(&programs.join("JetBrains/IntelliJ IDEA 2025.2/bin/idea64.exe"), "MZ");
    let studio = launcher(&programs.join("Android/Android Studio/bin/studio64.exe"), "MZ");
    let found = detect(&Roots { programs: vec![programs], ..Roots::default() });
    assert_eq!(
        found,
        vec![
            Found { editor: Editor::VsCode, launcher: code },
            Found { editor: Editor::IntelliJIdea, launcher: idea },
            Found { editor: Editor::AndroidStudio, launcher: studio },
        ]
    );
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn the_editors_that_are_found_come_in_the_order_of_the_table_wherever_each_is_found() {
    let root = scratch("order-table");
    let (apps, bin) = (root.join("Applications"), root.join("bin"));
    let xcode = launcher(&apps.join("Xcode.app/Contents/Developer/usr/bin/xed"), "#!/bin/sh\n");
    let windsurf = launcher(&apps.join("Windsurf.app/Contents/Resources/app/bin/windsurf"), "#!/bin/sh\n");
    let subl = launcher(&bin.join("subl"), "#!/bin/sh\n");
    let insiders = launcher(&bin.join("code-insiders"), "#!/bin/sh\n");
    let found = detect(&Roots { apps: vec![apps], path: vec![bin], ..Roots::default() });
    assert_eq!(
        found,
        vec![
            Found { editor: Editor::VsCodeInsiders, launcher: insiders },
            Found { editor: Editor::Windsurf, launcher: windsurf },
            Found { editor: Editor::SublimeText, launcher: subl },
            Found { editor: Editor::Xcode, launcher: xcode },
        ]
    );
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn nova_is_the_folder_of_its_app_and_it_is_started_through_open() {
    let root = scratch("nova");
    let apps = root.join("Applications");
    std::fs::create_dir_all(apps.join("Nova.app/Contents")).unwrap();
    let found = detect(&Roots { apps: vec![apps.clone()], ..Roots::default() });
    assert_eq!(found, vec![Found { editor: Editor::Nova, launcher: apps.join("Nova.app") }]);
    // A file called Nova.app is not the app.
    let plain = root.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("Nova.app"), "x").unwrap();
    assert_eq!(detect(&Roots { apps: vec![plain], ..Roots::default() }), vec![]);
    let folder = scratch("nova-folder");
    let here = Place { path: folder.clone(), line: None, there: None, project: None };
    let planned = plan(Which::Is(Editor::Nova), Ask::default(), &found, &here).unwrap();
    assert_eq!(planned.program, PathBuf::from("/usr/bin/open"));
    assert_eq!(planned.args, vec![OsString::from("-a"), apps.join("Nova.app").into_os_string(), folder.clone().into_os_string()]);
    std::fs::remove_dir_all(&root).ok();
    std::fs::remove_dir_all(&folder).ok();
}
