//! The program that a double-click starts (`release/windows/cursio_launch.rs`): a second program of the package, of the window subsystem, so that
//! Windows makes no console for it and nothing of ours is seen at a double-click but the window. Cargo, the script that makes the zip, the
//! installer and the pages that tell a person to start Cursio each name it, and each is held here to the same name. What the stub does is
//! tested in its own file, which is a program of its own and has its own tests.

use super::{STUB, read, unix};

const SOURCE: &str = "release/windows/cursio_launch.rs";

/// The source of the stub without its tests: what it does, not what it is tested with.
fn program() -> String {
    let text = unix(&read(SOURCE));
    let (program, _tests) = text.split_once("#[cfg(test)]\nmod tests {").expect("the stub has its tests in a module of their own, at the end");
    program.to_string()
}

#[test]
fn cargo_builds_the_stub_as_a_second_program_and_cargo_run_still_runs_the_app() {
    let manifest = unix(&read("Cargo.toml"));
    let name = STUB.strip_suffix(".exe").expect("a program of Windows");
    assert!(manifest.contains(&format!("[[bin]]\nname = \"{name}\"\npath = \"{SOURCE}\"\n")), "Cargo.toml does not declare {name} at {SOURCE}");
    assert_eq!(manifest.matches("[[bin]]").count(), 1, "the app has no table of its own: Cargo finds it at src/main.rs");
    assert!(manifest.contains("\ndefault-run = \"cursio\"\n"), "`cargo run` would ask which of two programs to run");
    // Nothing is asked of a build for a Mac or a Linux for it: no feature that has to be on, no condition. It builds there as a plain program.
    let table = &manifest[manifest.find("[[bin]]").expect("a table")..];
    let table = &table[..table.find("\n\n").expect("the table ends")];
    assert!(!table.contains("required-features") && !table.contains("cfg("), "{table}");
}

#[test]
fn the_stub_is_of_the_window_subsystem_and_starts_the_app_apart_with_no_console_window_of_its_own() {
    let program = program();
    // Of the window subsystem on Windows: Windows makes a console for a program of the console one that Explorer, a shortcut or `start` runs.
    assert!(program.contains("#![cfg_attr(windows, windows_subsystem = \"windows\")]"), "{SOURCE} is not of the window subsystem");
    // The app is a console program, and gets a console that has no window of its own to be seen, and lets it go.
    assert!(program.contains("command.creation_flags(0x0800_0000)") && program.contains("CREATE_NO_WINDOW"), "{SOURCE} does not start the app with CREATE_NO_WINDOW");
    // It ends at once: it starts the app and does not wait for it.
    assert!(program.contains("command.spawn()"), "{SOURCE} does not spawn the app");
    for waits in [".wait(", ".status(", ".output(", ".wait_with_output("] {
        assert!(!program.contains(waits), "{SOURCE} waits for the app (`{waits}`): a double-click must end at once");
    }
    // A program of the window subsystem has no console handles to pass on, and a child that is given handles that do not work does not start.
    assert!(program.contains(".stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())"), "{SOURCE} does not give the app null handles to inherit");
}

#[test]
fn the_stub_shares_no_code_with_the_app_and_uses_only_the_standard_library() {
    for (number, line) in program().lines().enumerate() {
        let line = line.trim();
        if line.starts_with("//") {
            continue;
        }
        if let Some(path) = line.strip_prefix("use ") {
            assert!(path.starts_with("std::"), "{SOURCE}:{}: the stub uses only the standard library: {line}", number + 1);
        }
        for banned in ["mod ", "include!(", "#[path", "crate::", "extern crate"] {
            assert!(!line.starts_with(banned) && !line.contains(&format!(" {banned}")), "{SOURCE}:{}: the stub shares no code with the app: {line}", number + 1);
        }
    }
}

#[test]
fn the_zip_and_the_pages_that_say_how_to_start_it_name_the_stub() {
    // package.ps1: the same build command makes it, it is required, it must be of the window subsystem, and it is put at the root of the tree.
    let package = read("release/windows/package.ps1");
    assert!(package.contains(&format!("[IO.Path]::Combine($Root, $target, 'release', '{STUB}')")), "package.ps1 does not look for {STUB} where cargo builds it");
    assert!(package.contains("if (-not (Test-Path -LiteralPath $Stub)) { Fail \"$Stub is not there\" }"), "package.ps1 does not require it");
    assert!(package.contains("'subsystem (Windows GUI)'"), "package.ps1 does not refuse a stub that is of the console subsystem");
    assert!(package.contains(&format!("Copy-Item -LiteralPath $Stub -Destination (Join-Path $Stage '{STUB}')")), "package.ps1 does not put {STUB} at the root of the zip");
    // What a person reads to start it: the text in the zip, the page of the repository and the steps of an update by hand.
    assert!(read("release/windows/Read me first.txt").contains(&format!("double-click {STUB}")));
    // Mended to the new place (A881): the steps for a PC moved from the README to `docs/WINDOWS.md`, word for word.
    assert!(unix(&read("docs/WINDOWS.md")).contains(&format!("Double-click `{STUB}`")));
    assert!(unix(&read("docs/INSTALL.md")).contains(&format!("Start `{STUB}`")));
    // The page of the folder says what it is, and that a verb never goes through it.
    let page = unix(&read("release/windows/README.md"));
    assert!(page.contains(&format!("| `cursio_launch.rs` | The second program of the package, `{STUB}`")));
    assert!(page.contains("A verb never goes through it: `cursio.cmd` stays for a terminal"));
}

/// The app is the other way: one file for the window and for every verb, so of the console subsystem, which is where a verb's words go. What keeps a console
/// window from standing beside it at a double-click is that the double-click runs the stub, which starts it with no window for the console that Windows makes.
#[cfg(windows)]
#[test]
fn the_app_says_in_its_file_that_it_is_of_the_console_subsystem_and_the_double_click_does_not_run_it() {
    use super::pe::{Pe, WINDOWS_CUI};
    let exe = std::env::current_exe().expect("this program");
    assert_eq!(Pe::open(&exe).subsystem(), WINDOWS_CUI, "{} is not of the console subsystem: a verb would print nowhere", exe.display());
    // What a double-click and a shortcut run is the stub: the installer's entry and the start after the setup, and the batch file when it is given no words.
    // MENDED to the new fact (the uninstaller ends the session server first): `[UninstallRun]`, which comes last among the sections that run a program, runs `cursio.cmd --kill-server`, hidden, before any
    // file is taken away. It is no double-click and no shortcut, so this is held of the entries that come before it, and `installer.rs` holds that the one entry of that section is the only one that runs
    // the launcher.
    let installer = unix(&read("release/windows/cursio.iss"));
    let before_the_uninstall = installer.split("\n[UninstallRun]").next().unwrap_or_default();
    let runs: Vec<&str> = before_the_uninstall.lines().filter(|line| line.contains("Filename: \"{app}\\")).collect();
    assert_eq!(runs.len(), 2, "the Start entry and the start after the setup: {runs:?}");
    assert!(runs.iter().all(|line| line.contains(&format!("Filename: \"{{app}}\\{STUB}\""))), "an entry of the installer runs a file that is not the stub: {runs:?}");
    assert!(unix(&read("release/windows/cursio.cmd")).contains(&format!("start \"\" \"%ROOT%{STUB}\"")), "cursio.cmd does not hand a start with no words to the stub");
}
