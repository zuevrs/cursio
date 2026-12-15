//! `release/windows/make_setup.ps1` makes the setup program of one person from the stage that `package.ps1` leaves, on a computer that has the compiler of Inno Setup, and where there
//! is none it stops and says what the zip does without it. The compiler is on no computer that runs these tests, so NO test here makes, runs, installs or removes a setup program. What is
//! held is the script: as text on every system, and, on Windows, what it does when it is run against a STAND-IN for the compiler (an `ISCC.exe` that the test writes in Rust, which writes a
//! file and knows nothing of Inno Setup). Every file that such a run leaves is called SIMULATED by the script itself; a test that sees the word GENUINE sees only that the stand-in wrote the
//! text that a setup program of Inno Setup starts its data with. That a real compiler writes it, and that what it makes installs, starts, updates a build that is there and removes without
//! loss, is owed to a computer that may be changed (`release/windows/SETUP_TEST.md`), and nothing here says otherwise.

use super::installer::{param, params, section};
use super::{read, unix};
use crate::testkit::scratch::Scratch;
use crate::win_install::{CURRENT, EXE, Install, LAUNCHER, PREVIOUS, STUB, pointer_text};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SCRIPT: &str = "release/windows/make_setup.ps1";
const ISS: &str = "release/windows/cursio.iss";
const READ_ME: &str = "Read me first.txt";

/// Every file below `dir`, by its path from `dir` written with `/`, and what is in it.
pub(super) fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, from: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, from, into);
            } else {
                let name = path.strip_prefix(from).unwrap().to_string_lossy().replace('\\', "/");
                into.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(dir, dir, &mut found);
    found
}

// ---- the script, as text, on every system -----------------------------------------------------------------------------------------------

/// Words that a script of PowerShell has for what this one must never do: fetch a file, start another program of the machine's setup, write the registry, the PATH, the Start menu, a task or a
/// service. The compiler and the program of the build are the only programs it runs, and git is only read from.
const NOT_IN_THE_SCRIPT: &[&str] = &[
    "start-process",
    "invoke-item",
    "invoke-webrequest",
    "invoke-restmethod",
    "invoke-expression",
    "net.webclient",
    "start-bitstransfer",
    "bitsadmin",
    "curl ",
    "wget ",
    "new-itemproperty",
    "set-itemproperty",
    "remove-itemproperty",
    "hkcu",
    "hklm",
    "registry::",
    "reg.exe",
    "reg add",
    "setenvironmentvariable",
    "setx ",
    "msiexec",
    "winget",
    "choco ",
    "scoop ",
    "install-module",
    "install-package",
    "set-executionpolicy",
    "schtasks",
    "register-scheduledtask",
    "new-service",
    "stop-process",
    "wmic",
    "invoke-cimmethod",
    "invoke-wmimethod",
    "wscript.shell",
    "createshortcut",
    "expand-archive",
];

/// The forms of PowerShell that only a newer one reads. The script is for the one that Windows 10 and 11 have (5.1), where such a line is a parse error and the whole script is none.
pub(super) const ONLY_NEWER: &[&str] = &[" && ", " || ", " ?? ", "??=", "-Parallel", "?."];

/// What a run may write, and where: the lines of the script that make a file or a folder, which are all of them, and each is below the output folder (or is the work folder in it).
const WRITES: &[&str] = &[
    "New-Item -ItemType Directory -Force -Path $Output | Out-Null",
    "New-Item -ItemType Directory -Path $Work | Out-Null",
    "[IO.File]::WriteAllLines($FinalLog, ",
    "Move-Item -LiteralPath $made -Destination $kept",
    "[IO.File]::WriteAllText($FinalSum, ",
    "[IO.File]::WriteAllLines($FinalRecord, ",
];

#[test]
fn the_script_is_plain_ascii_for_the_powershell_that_windows_has_and_installs_registers_and_runs_nothing_of_what_it_makes() {
    let text = unix(&read(SCRIPT));
    if let Some((at, ch)) = text.char_indices().find(|(_, ch)| !ch.is_ascii()) {
        panic!("{SCRIPT} has {ch:?} at byte {at}: Windows PowerShell reads a script that has no mark of its encoding in the code page of the computer, and a letter that is not ASCII is read as another one");
    }
    let (_help, code) = text.split_once("\n#>\n").expect("the script opens with its help, which ends with #>");
    for form in ONLY_NEWER {
        assert!(!code.contains(form), "{SCRIPT} has `{form}`, which PowerShell 5.1 does not read");
    }
    assert!(code.contains("Set-StrictMode -Version 2.0") && code.contains("$ErrorActionPreference = 'Stop'"), "a mistake in the script stops it, and does not pass");
    let lower = code.to_ascii_lowercase();
    for word in NOT_IN_THE_SCRIPT {
        assert!(!lower.contains(word), "{SCRIPT} has `{word}`: it fetches nothing, installs nothing, and writes nothing of the machine");
    }

    // What it starts: the compiler, the program of the build (asked its version and its build), and git (asked, never told). `& $name` is how PowerShell starts a program that a variable names.
    let mut starts: Vec<String> = Vec::new();
    for line in code.lines() {
        let mut rest = line;
        while let Some(at) = rest.find("& $") {
            rest = &rest[at + 3..];
            starts.push(rest.chars().take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '.').collect());
        }
    }
    starts.sort();
    starts.dedup();
    assert_eq!(starts, ["Block", "Iscc", "Program", "git.Source"], "the script starts the compiler, the program of the build and git, and `Run` is the one door they go through");
    for line in code.lines().filter(|line| line.contains("& $git.Source")) {
        assert!(line.contains(" rev-parse ") || line.contains(" status --porcelain "), "git is read from and never told to change anything: {line}");
    }
    assert!(code.contains("& $Iscc @arguments") && code.contains("& $Program $Word"));
    // The setup program is made, and never run: the file that the compiler wrote is moved and read, and no line starts it.
    assert!(!code.contains("& $made") && !code.contains("& $kept") && !code.contains("& $Final") && !code.contains("Invoke-Command"), "the setup program that was made is never run by this script");

    // What it deletes: its own earlier outputs by their five names, and the folder that it made for this run.
    let removals: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("Remove-Item")).collect();
    assert_eq!(removals.len(), 2, "{removals:#?}");
    assert!(removals[0].contains("Remove-Item -LiteralPath $stale -Force") && removals[1].contains("Remove-Item -LiteralPath $Work -Recurse -Force"), "{removals:#?}");
    assert!(code.contains("foreach ($stale in $Final, $FinalSum, $FinalRecord, $FinalSimulated, $FinalLog) {"), "only the five names of its own outputs are taken away first");
    for definition in [
        "$Final = Join-Path $Output $SetupName",
        "$FinalSum = \"$Final.sha256\"",
        "$FinalRecord = \"$Final.txt\"",
        "$FinalSimulated = \"$Final.SIMULATED\"",
        "$FinalLog = Join-Path $Output \"cursio-$Version-windows-x64-setup.log\"",
        "$Work = Join-Path $Output ('.setup-work-' + [Guid]::NewGuid().ToString('N').Substring(0, 8))",
    ] {
        assert!(code.contains(definition), "the script no more has `{definition}`: what it writes and takes away is below its output folder, by these names");
    }
    // What it writes: the lines that make a file or a folder are these and no others, so the stage and the zip are only read.
    let makes: Vec<&str> = code
        .lines()
        .map(str::trim)
        .filter(|line| ["WriteAll", "Move-Item", "Copy-Item", "New-Item", "Set-Content", "Add-Content", "Out-File", "Rename-Item", "Clear-Content", "Tee-Object", "Export-", "Compress-Archive"].iter().any(|word| line.contains(word)))
        .collect();
    assert_eq!(makes.len(), WRITES.len(), "{makes:#?}");
    for write in WRITES {
        assert!(makes.iter().any(|line| line.contains(write)), "the script no more has the line `{write}`: {makes:#?}");
    }
    // The output is never the stage or in it, and no path with a mark that the script of the setup program would read as something else is given to the compiler.
    assert!(code.contains("the output folder $Output is the stage or in it"));
    assert_eq!(code.matches("foreach ($mark in '\"', '{', '}')").count(), 2, "the stage path and the output path are both held to names");
}

#[test]
fn the_script_and_the_installer_script_name_the_same_files_the_same_output_and_the_same_switches() {
    let iss = unix(&read(ISS));
    let script = unix(&read(SCRIPT));
    // The files that the installer carries are the folder of the build and the four names that the script expects to find beside it.
    let mut carried: Vec<String> = Vec::new();
    for line in section(&iss, "Files").iter().map(|line| line.trim()).filter(|line| line.starts_with("Source:")) {
        let found = params(line);
        let source = param(&found, "Source").expect("a source");
        carried.push(source.strip_prefix("{#Source}\\").unwrap_or_else(|| panic!("{source} does not start in the stage")).to_string());
    }
    carried.sort();
    let list = script.lines().find(|line| line.starts_with("$StageNames = @(")).expect("the script lists the files that cursio.iss carries beside the folder of the build");
    let mut wanted: Vec<String> = list.split('\'').skip(1).step_by(2).map(str::to_string).collect();
    assert_eq!(wanted, [READ_ME, LAUNCHER, STUB, CURRENT], "the names are the ones of win_install, in the order of the script");
    wanted.push("{#Version}\\*".to_string());
    wanted.sort();
    assert_eq!(carried, wanted, "[Files] of cursio.iss and the list of the script are the same list");

    // The names of the zip and of the setup program: the ones of package.ps1 and of the installer.
    let package = unix(&read("release/windows/package.ps1"));
    let zip = package.lines().find_map(|line| line.strip_prefix("$ZipName = \"")?.strip_suffix('"')).expect("package.ps1 names the zip");
    let stem = zip.strip_suffix(".zip").expect("a zip");
    assert!(script.contains(&format!("$ZipName = \"{zip}\"")), "the script looks for the zip by the name that package.ps1 gives it");
    assert!(script.contains(&format!("$SetupName = \"{stem}-setup.exe\"")), "the script expects the setup program under the name that cursio.iss gives it");
    assert!(script.contains(&format!("\"{stem}-setup.log\"")));
    assert!(iss.contains(&format!("OutputBaseFilename={}-setup\n", stem.replace("$Version", "{#Version}"))));
    assert!(script.contains("OutputBaseFilename=cursio-\\{#Version\\}-windows-x64-setup"), "the script checks the name that cursio.iss gives its output");

    // The three words that the compiler is given are the three that the installer reads, and the installer stops when the first two are not given.
    for define in ["Version", "Source", "Output"] {
        assert!(iss.contains(&format!("#ifndef {define}\n")), "cursio.iss does not read /D{define}");
        assert!(script.contains(&format!("\"/D{define}=$")), "the script does not give /D{define}");
    }
    assert!(iss.contains("#ifndef Output\n  #define Output SourcePath\n#endif"), "with no /DOutput the compiler writes beside its script: the script gives one, always");
    assert!(iss.contains("OutputDir={#Output}\n"));

    // The pointer is the version and the line end that win_install writes and reads, and the version of this tree is one that the script takes.
    assert_eq!(pointer_text("1.2.3").as_deref(), Some("1.2.3\r\n"));
    assert!(script.contains("(-[0-9A-Za-z.]+)?)\\r\\n\\z'"), "the script reads the pointer as one line of a version and the line end of Windows");
    let version = env!("CARGO_PKG_VERSION");
    let (core, pre) = version.split_once('-').map_or((version, None), |(core, pre)| (core, Some(pre)));
    assert!(core.split('.').count() == 3 && core.split('.').all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())), "{version} is not x.y.z or x.y.z-pre");
    assert!(pre.is_none_or(|pre| !pre.is_empty() && pre.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')), "{version} has a pre-release part that the script does not take");
    assert!(crate::win_install::is_version(version), "{version} cannot be the name of a build's folder");
}

#[test]
fn the_zip_needs_no_compiler_package_ps1_does_not_know_the_script_or_the_compiler_and_no_workflow_runs_them() {
    let package = unix(&read("release/windows/package.ps1")).to_ascii_lowercase();
    for word in ["make_setup", "iscc", "inno setup", "-setup", "setup.exe"] {
        assert!(!package.contains(word), "package.ps1 names `{word}`: the zip is made, and works, on a computer that has no compiler, and nothing that makes it may reach for one");
    }
    // The only word of it for the installer is the one line that says what the stage is for.
    assert_eq!(package.lines().filter(|line| line.contains("cursio.iss")).count(), 1);
    // The script is one step that a person takes after package.ps1, and nothing runs it for them.
    let help = unix(&read(SCRIPT));
    assert!(help.contains("package.ps1 never calls it, never needs the compiler and never reads what this script writes"));
    for entry in std::fs::read_dir(crate::testkit::tree::root().join(".github/workflows")).expect("the workflows are there").flatten() {
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        assert!(!text.contains("make_setup"), "{} runs the script that makes the setup program: it is made by hand, on a computer that has the compiler", entry.path().display());
    }
}

// ---- the layout that the installer script makes, read by the code that keeps the builds (a model, on every system) --------------------------

/// A path of the script, which is written with `\` and starts with a constant (`{#Source}`, `{app}`), as a path of this system below `base`; the parts that are `{#Version}` are the version.
fn below(base: &Path, written: &str, constant: &str, version: &str) -> (PathBuf, Option<String>) {
    let rest = written.strip_prefix(constant).unwrap_or_else(|| panic!("{written} does not start with {constant}"));
    let mut parts: Vec<String> = rest.split('\\').filter(|part| !part.is_empty()).map(|part| part.replace("{#Version}", version)).collect();
    let last = if parts.last().is_some_and(|part| part == "*") { parts.pop() } else { None };
    (parts.iter().fold(base.to_path_buf(), |path, part| path.join(part)), last)
}

fn copy_tree(from: &Path, to: &Path, written: &mut Vec<PathBuf>) {
    std::fs::create_dir_all(to).unwrap();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(from).unwrap().flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for entry in entries {
        let target = to.join(entry.file_name().unwrap());
        if entry.is_dir() {
            copy_tree(&entry, &target, written);
        } else {
            std::fs::copy(&entry, &target).unwrap();
            written.push(target);
        }
    }
}

/// What the `[Files]` section of the script does, as Inno Setup does it for the lines that it has and for no others: each `Source` is a file of the stage, or all that is in a folder of it with its folders
/// (`\*`, `recursesubdirs createallsubdirs`), and goes to its `DestDir`, over a file that is there (`ignoreversion`). Nothing else of the script is done: not the registry, not the Start menu, not `[Code]`.
/// It is a MODEL of the installer (the files that it writes, in its order), and not the installer: the compiler that reads the script is not here.
fn lay_out(script: &str, stage: &Path, app: &Path, version: &str) -> Vec<PathBuf> {
    let mut written = Vec::new();
    for line in section(script, "Files").iter().map(|line| line.trim()).filter(|line| line.starts_with("Source:")) {
        let found = params(line);
        let flags = param(&found, "Flags").unwrap_or_default();
        assert!(flags.split_whitespace().any(|flag| flag == "ignoreversion"), "a file that is there is written over: {line}");
        let (source, whole) = below(stage, param(&found, "Source").expect("a source"), "{#Source}", version);
        let (dest, _) = below(app, param(&found, "DestDir").expect("a destination"), "{app}", version);
        if whole.is_some() {
            assert!(flags.contains("recursesubdirs") && flags.contains("createallsubdirs"), "a folder comes with its folders: {line}");
            copy_tree(&source, &dest, &mut written);
        } else {
            std::fs::create_dir_all(&dest).unwrap();
            let target = dest.join(source.file_name().unwrap());
            std::fs::copy(&source, &target).unwrap();
            written.push(target);
        }
    }
    written
}

/// A stage as `package.ps1` leaves it (what is in the files does not matter to the layout: the names and the places do).
fn write_stage(stage: &Path, version: &str, program: &str) {
    for (name, text) in [(READ_ME, "read me\r\n".to_string()), (LAUNCHER, "@echo off\r\n".to_string()), (STUB, "the small program".to_string()), (CURRENT, pointer_text(version).unwrap())] {
        std::fs::create_dir_all(stage).unwrap();
        std::fs::write(stage.join(name), text).unwrap();
    }
    let build = stage.join(version);
    std::fs::create_dir_all(build.join("remote")).unwrap();
    std::fs::write(build.join(EXE), program).unwrap();
    for name in ["LICENSE", "NOTICES.md", "remote/cursio-linux-x86_64"] {
        std::fs::write(build.join(name), format!("{name} of {version}")).unwrap();
    }
}

#[test]
fn what_the_files_section_lays_out_is_the_folder_that_win_install_reads_and_an_update_from_the_window_goes_on_from_it_and_a_later_setup_leaves_the_builds_there() {
    let script = unix(&read(ISS));
    let scratch = Scratch::new("setup-layout-model");
    let base = scratch.create().to_path_buf();
    let (first, second, third) = ("7.7.7-fixture.1", "7.7.8-fixture.1", "7.7.9-fixture.1");
    let app = base.join("Programs").join("Cursio");
    write_stage(&base.join("stage-one"), first, "the program of the first build");
    let written = lay_out(&script, &base.join("stage-one"), &app, first);
    // The pointer is the last file that is written: until it is, the build that was current still is.
    assert_eq!(written.last(), Some(&app.join(CURRENT)), "{written:?}");
    let install = Install::at(&app);
    assert_eq!((install.current().as_deref(), install.previous()), (Some(first), None));
    assert_eq!(install.versions(), [first]);
    assert!(install.stub().is_file() && install.launcher().is_file() && app.join(READ_ME).is_file(), "the small program and the launcher stand beside the folders of the builds");
    assert!(install.exe(first).is_some_and(|exe| exe.is_file()), "the program of the build is where win_install looks for it");
    // Every file of the folder that the script names in its entries (the Start menu, the start after the setup, the uninstaller's first step, the folder menu, the address, the icon of the
    // list) is one that the layout has, or one that the script itself makes (`previous`); no entry names a file in the folder of a build, which an update takes away.
    let mut named: Vec<String> = Vec::new();
    for line in script.lines().filter(|line| !line.trim_start().starts_with(';') && !line.trim_start().starts_with("//")) {
        let mut rest = line;
        while let Some(at) = rest.find("{app}\\") {
            rest = &rest[at + "{app}\\".len()..];
            named.push(rest.chars().take_while(|ch| !matches!(*ch, '"' | '\'' | ';' | ',' | ' ' | ')')).collect());
        }
    }
    named.sort();
    named.dedup();
    assert!(!named.is_empty(), "{named:?}");
    for name in &named {
        if name.starts_with("{#Version}") {
            continue;
        }
        assert!(app.join(name).is_file() || name == PREVIOUS, "the script names {{app}}\\{name}, which its [Files] do not lay out");
        assert!([LAUNCHER, STUB, CURRENT, PREVIOUS].contains(&name.as_str()), "{{app}}\\{name} is a file that win_install has no name for: {named:?}");
    }

    // The window's own update puts a second build beside the first and moves the pointers, and writes over nothing that the script wrote but those.
    let before = snapshot(&app);
    let program = base.join("the-second-program.exe");
    std::fs::write(&program, "the program of the second build").unwrap();
    install.stage(second, &program).unwrap();
    let applied = install.apply(&install.plan(second).unwrap()).unwrap();
    assert_eq!(applied, Default::default(), "a second build takes none away");
    assert_eq!((install.current().as_deref(), install.previous().as_deref()), (Some(second), Some(first)));
    let after = snapshot(&app);
    for (name, bytes) in &before {
        if name != CURRENT {
            assert_eq!(after.get(name), Some(bytes), "{name} was written over or taken away by the update");
        }
    }
    let new: Vec<&String> = after.keys().filter(|name| !before.contains_key(*name)).collect();
    assert!(new.iter().all(|name| name.starts_with(&format!("{second}/")) || *name == PREVIOUS), "an update writes the folder of its build and the pointers, and nothing else: {new:?}");
    let outside: Vec<String> = snapshot(&base).into_keys().filter(|name| !name.starts_with("Programs/") && !name.starts_with("stage-one/")).collect();
    assert_eq!(outside, ["the-second-program.exe"], "nothing is written outside the folder of the builds");

    // A later setup of a third build lays its own files over the launcher, the small program and the pointer, and the folders of the builds that are there are left as they were: the setup never
    // takes a build away (it is the updater that keeps three).
    let kept = snapshot(&app);
    write_stage(&base.join("stage-three"), third, "the program of the third build");
    lay_out(&script, &base.join("stage-three"), &app, third);
    assert_eq!(install.current().as_deref(), Some(third));
    assert_eq!(install.versions().len(), 3, "{:?}", install.versions());
    let now = snapshot(&app);
    for (name, bytes) in &kept {
        if name.starts_with(&format!("{first}/")) || name.starts_with(&format!("{second}/")) {
            assert_eq!(now.get(name), Some(bytes), "{name}, a build that was there, was written over or taken away by a later setup");
        }
    }
}

#[test]
fn the_folder_that_the_script_lays_out_is_an_install_to_the_way_out_of_cursio_and_a_folder_with_more_in_it_is_shown_and_not_moved() {
    use crate::uninstall::pc::{Leaving, entries_in, leaving};
    let script = unix(&read(ISS));
    let scratch = Scratch::new("setup-layout-leaving");
    let base = scratch.create().to_path_buf();
    let version = "7.7.7-fixture.1";
    let app = base.join("Programs").join("Cursio");
    write_stage(&base.join("stage"), version, "the program");
    lay_out(&script, &base.join("stage"), &app, version);
    // What a copy that was unpacked from the zip is, to the button of Settings: a folder of its own that holds nothing else (it goes to the Recycle Bin, whole, once the program has ended).
    assert_eq!(leaving(Some(&app), &entries_in(&app)), Leaving::Folder(app.clone()));
    // The files that Setup makes by itself are what makes it an install of Setup, and the button starts the uninstaller that stands there.
    std::fs::write(app.join("unins000.exe"), "the uninstaller").unwrap();
    std::fs::write(app.join("unins000.dat"), "its data").unwrap();
    assert_eq!(leaving(Some(&app), &entries_in(&app)), Leaving::Setup(app.join("unins000.exe")));
    // A folder of someone's work among them: the zip's folder is shown and never moved (the uninstaller of Setup is another matter, and has its own guard: `CurUninstallStepChanged`).
    std::fs::remove_file(app.join("unins000.exe")).unwrap();
    std::fs::remove_file(app.join("unins000.dat")).unwrap();
    std::fs::create_dir_all(app.join("My Project")).unwrap();
    std::fs::write(app.join("My Project").join("notes.txt"), "work").unwrap();
    assert_eq!(leaving(Some(&app), &entries_in(&app)), Leaving::Shared(app.clone()));
    assert!(app.join("My Project").join("notes.txt").is_file());
}

// ---- the script run against a stand-in for the compiler (Windows) ---------------------------------------------------------------------

#[cfg(windows)]
mod run {
    use super::*;
    use crate::testkit::scratch::names_in;
    use crate::testkit::stage_windows::{built, system_program};
    use std::process::{Command, Stdio};

    const VERSION: &str = "7.7.7-fixture.1";
    const BUILD: &str = "abc123def";
    /// A folder with a space and Cyrillic letters in its name (two words, "my repo" in Russian), as the folder of a person's profile may have: the paths that the script hands the compiler have both.
    const REPO_FOLDER: &str = "\u{41c}\u{43e}\u{439} \u{440}\u{435}\u{43f}\u{43e}";
    const EXPECT: [&str; 2] = ["-ExpectBuild", BUILD];

    /// A stand-in for `ISCC.exe`: it writes down the words it was run with, reads them as the compiler does (`/DName=value`, and a script), stops as `cursio.iss` does when a define is not given or a file that it
    /// names is not there, and writes a file, which is NOT a setup program of Inno Setup. `FAKE_ISCC_MODE` says how it goes wrong, or that it writes the text that Inno Setup starts its data with.
    const FAKE_COMPILER: &str = r#"
use std::io::Write;
use std::path::Path;

fn pe(subsystem: u16, tail: &str) -> Vec<u8> {
    let mut bytes = vec![0u8; 1024];
    bytes[0] = b'M';
    bytes[1] = b'Z';
    bytes[0x3c] = 0x80;
    bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
    bytes[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
    bytes[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    bytes[0x98 + 68..0x98 + 70].copy_from_slice(&subsystem.to_le_bytes());
    bytes.extend_from_slice(tail.as_bytes());
    bytes
}

fn stop(words: &str) -> ! {
    eprintln!("FAKE ISCC: Error: {words}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_ISCC_LOG") {
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap();
        writeln!(file, "run").unwrap();
        for arg in &args {
            writeln!(file, "[{}]", arg.to_string_lossy()).unwrap();
        }
    }
    println!("FAKE ISCC: a stand-in for the compiler of Inno Setup; no Inno Setup runs here");
    let mode = std::env::var("FAKE_ISCC_MODE").unwrap_or_default();
    let mut defines = std::collections::HashMap::new();
    let mut script = None;
    for arg in &args {
        let text = arg.to_string_lossy().into_owned();
        match text.strip_prefix("/D") {
            Some(define) => {
                let (name, value) = define.split_once('=').unwrap_or((define, ""));
                defines.insert(name.to_string(), value.to_string());
            }
            None => script = Some(text),
        }
    }
    let get = |name: &str| defines.get(name).cloned().unwrap_or_default();
    let (version, source, output) = (get("Version"), get("Source"), get("Output"));
    if version.is_empty() {
        stop("Give the version with /DVersion=0.1.0-alpha.2");
    }
    if source.is_empty() {
        stop("Give the stage folder that package.ps1 made with /DSource=FOLDER");
    }
    if output.is_empty() {
        stop("no /DOutput: the compiler would write beside the script");
    }
    let script = script.unwrap_or_else(|| stop("no script"));
    let text = std::fs::read(&script).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_else(|_| stop("the script is not there"));
    // What the compiler says of a file that [Files] names and that is not there.
    for (number, line) in text.lines().enumerate().filter(|(_, line)| line.trim_start().starts_with("Source:")) {
        let named = line.split('"').nth(1).unwrap_or("").replace("{#Source}", &source).replace("{#Version}", &version);
        let found = match named.strip_suffix("\\*") {
            Some(folder) => std::fs::read_dir(folder).map(|mut entries| entries.next().is_some()).unwrap_or(false),
            None => Path::new(&named).is_file(),
        };
        if !found {
            stop(&format!("on line {}: no files found matching {named}", number + 1));
        }
    }
    let name = format!("cursio-{version}-windows-x64-setup.exe");
    let target = Path::new(&output).join(&name);
    match mode.as_str() {
        "fail" => {
            std::fs::write(&target, pe(2, "PARTIAL")).unwrap();
            stop("on line 12: a stand-in that fails");
        }
        "nothing" => {}
        "other-name" => std::fs::write(Path::new(&output).join("Setup.exe"), pe(2, "OTHER")).unwrap(),
        "empty" => std::fs::write(&target, b"").unwrap(),
        "not-pe" => std::fs::write(&target, "this is not a program of Windows").unwrap(),
        "two-files" => {
            std::fs::write(&target, pe(2, "FAKE SETUP")).unwrap();
            std::fs::write(Path::new(&output).join("extra.txt"), "x").unwrap();
        }
        "marker" => std::fs::write(&target, pe(2, "Inno Setup Setup Data (6.4.0)")).unwrap(),
        _ => std::fs::write(&target, pe(2, "FAKE SETUP: a stand-in wrote this file, and no Inno Setup ran")).unwrap(),
    }
    println!("FAKE ISCC: ended well");
}
"#;

    /// A stand-in for `cursio.exe`: it says its version and its build as the program does (`--version`, `--build`), from what the test puts in its environment.
    const STAND_IN_CURSIO: &str = r#"
fn main() {
    let first = std::env::args().nth(1).unwrap_or_default();
    match first.as_str() {
        "--version" => println!("cursio {}", std::env::var("STAND_IN_VERSION").unwrap_or_default()),
        "--build" => println!("{}", std::env::var("STAND_IN_BUILD").unwrap_or_default()),
        _ => {
            eprintln!("a stand-in for cursio.exe: it knows --version and --build");
            std::process::exit(2);
        }
    }
}
"#;

    /// A stand-in for `cursio-launch.exe`: a program of the window subsystem that does nothing.
    const STAND_IN_STUB: &str = "#![windows_subsystem = \"windows\"]\nfn main() {}\n";

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }

    /// A zip of these files, each stored as it is under its name, as `package.ps1` leaves one for a tree (the names are written with `/`).
    fn stored_zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
        let (mut body, mut central) = (Vec::new(), Vec::new());
        for (name, data) in entries {
            let (crc, size, at, name) = (crc32(data), data.len() as u32, body.len() as u32, name.as_bytes());
            body.extend(0x0403_4b50u32.to_le_bytes());
            for word in [20u16, 0, 0, 0, 0x21] {
                body.extend(word.to_le_bytes());
            }
            for number in [crc, size, size] {
                body.extend(number.to_le_bytes());
            }
            body.extend((name.len() as u16).to_le_bytes());
            body.extend(0u16.to_le_bytes());
            body.extend(name);
            body.extend(data);
            central.extend(0x0201_4b50u32.to_le_bytes());
            for word in [20u16, 20, 0, 0, 0, 0x21] {
                central.extend(word.to_le_bytes());
            }
            for number in [crc, size, size] {
                central.extend(number.to_le_bytes());
            }
            central.extend((name.len() as u16).to_le_bytes());
            for word in [0u16, 0, 0, 0] {
                central.extend(word.to_le_bytes());
            }
            central.extend(0u32.to_le_bytes());
            central.extend(at.to_le_bytes());
            central.extend(name);
        }
        let (start, size) = (body.len() as u32, central.len() as u32);
        body.extend(central);
        body.extend(0x0605_4b50u32.to_le_bytes());
        for word in [0u16, 0, entries.len() as u16, entries.len() as u16] {
            body.extend(word.to_le_bytes());
        }
        body.extend(size.to_le_bytes());
        body.extend(start.to_le_bytes());
        body.extend(0u16.to_le_bytes());
        body
    }

    fn zip_name() -> String {
        format!("cursio-{VERSION}-windows-x64.zip")
    }

    fn setup_name() -> String {
        format!("cursio-{VERSION}-windows-x64-setup")
    }

    fn rm(path: &Path) {
        std::fs::remove_file(path).unwrap_or_else(|error| panic!("cannot remove {}: {error}", path.display()));
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The system's own folders, which are all that a run has on its PATH: a computer that has the compiler on its PATH does not give it to a test that has none.
    fn system_path() -> String {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        format!(r"{root}\System32;{root};{root}\System32\WindowsPowerShell\v1.0")
    }

    /// Whether the compiler of Inno Setup is in one of the folders that the script looks in: then a test that needs none leaves itself undone and says so.
    fn a_real_compiler_is_in_a_usual_place() -> bool {
        let bases = ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(|name| std::env::var_os(name).map(PathBuf::from)).chain(std::env::var_os("LOCALAPPDATA").map(|local| PathBuf::from(local).join("Programs")));
        bases.into_iter().any(|base| ["Inno Setup 6", "Inno Setup"].iter().any(|folder| base.join(folder).join("ISCC.exe").is_file()))
    }

    struct Ran {
        code: Option<i32>,
        said: String,
    }

    fn exec(mut command: Command) -> Ran {
        let done = command.stdin(Stdio::null()).output().expect("the PowerShell of the system starts");
        Ran { code: done.status.code(), said: format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr)) }
    }

    /// A tree of its own in a folder with a space and Cyrillic letters in its name: the script and the installer script as they are in the repository, a `Cargo.toml` with a made-up version, the stage that
    /// `package.ps1` would leave for it (stand-ins for the two programs, the two texts of the repository with the line ends of Windows, the pointer, the licences, the programs for Linux) and the zip beside
    /// it with its sum, and a stand-in for the compiler in a folder of its own.
    struct Fixture {
        _scratch: Scratch,
        log: PathBuf,
        base: PathBuf,
        repo: PathBuf,
        out: PathBuf,
        stage: PathBuf,
        fake: PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Option<Fixture> {
            let scratch = Scratch::new(name);
            let base = scratch.create().to_path_buf();
            let repo = base.join(REPO_FOLDER);
            let out = repo.join("out").join(VERSION);
            let stage = out.join("stage");
            let build = stage.join(VERSION);
            let fake = built(&base.join("tools"), "ISCC.exe", "setup-build-fake-compiler", FAKE_COMPILER)?;
            built(&build, EXE, "setup-build-stand-in-cursio", STAND_IN_CURSIO)?;
            built(&stage, STUB, "setup-build-stand-in-stub", STAND_IN_STUB)?;
            let here = repo.join("release").join("windows");
            std::fs::create_dir_all(&here).unwrap();
            for file in ["make_setup.ps1", "cursio.iss"] {
                std::fs::copy(crate::testkit::tree::root().join("release").join("windows").join(file), here.join(file)).unwrap();
            }
            for file in [LAUNCHER, READ_ME] {
                let text = read(&format!("release/windows/{file}"));
                std::fs::write(here.join(file), &text).unwrap();
                std::fs::write(stage.join(file), unix(&text).replace('\n', "\r\n")).unwrap();
            }
            std::fs::write(repo.join("Cargo.toml"), format!("[package]\nname = \"cursio\"\nversion = \"{VERSION}\"\n")).unwrap();
            std::fs::write(stage.join(CURRENT), pointer_text(VERSION).unwrap()).unwrap();
            for file in ["LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", "remote/cursio-linux-x86_64", "remote/cursio-linux-aarch64"] {
                put(&build.join(file), &format!("{file} of the fixture\n"));
            }
            let fixture = Fixture { log: base.join("compiler.log"), base, repo, out, stage, fake, _scratch: scratch };
            fixture.pack();
            Some(fixture)
        }

        /// The zip beside the stage and its sum, as `package.ps1` writes them: every file of the stage, in the order of the names, and a line `HEX  NAME` with a line feed.
        fn pack(&self) {
            let entries: Vec<(String, Vec<u8>)> = snapshot(&self.stage).into_iter().collect();
            let zip = stored_zip(&entries);
            std::fs::write(self.out.join(zip_name()), &zip).unwrap();
            std::fs::write(self.out.join(format!("{}.sha256", zip_name())), format!("{}  {}\n", crate::sha256::hex(&zip), zip_name())).unwrap();
        }

        /// The script in this tree, run by the PowerShell of the system, with no compiler named, the variable that would name one gone, and a PATH of the system's folders alone.
        fn script(&self) -> Command {
            let mut command = crate::os_exec::command(system_program(r"WindowsPowerShell\v1.0\powershell.exe"));
            command
                .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(self.repo.join("release").join("windows").join("make_setup.ps1"))
                .arg("-OutDir")
                .arg(self.repo.join("out"))
                .env_remove("CURSIO_ISCC")
                .env("PATH", system_path())
                .env("STAND_IN_VERSION", VERSION)
                .env("STAND_IN_BUILD", BUILD)
                .env("FAKE_ISCC_LOG", &self.log)
                .env("FAKE_ISCC_MODE", "ok")
                .current_dir(&self.base);
            command
        }

        /// `script`, told to use the stand-in for the compiler, which goes the way that `mode` says.
        fn with_compiler(&self, mode: &str) -> Command {
            let mut command = self.script();
            command.arg("-Compiler").arg(&self.fake).env("FAKE_ISCC_MODE", mode);
            command
        }

        /// What the compiler was run with, run by run: the words of each, whole.
        fn compiler_runs(&self) -> Vec<Vec<String>> {
            let Ok(text) = std::fs::read_to_string(&self.log) else { return Vec::new() };
            let mut runs: Vec<Vec<String>> = Vec::new();
            for line in text.lines() {
                if line == "run" {
                    runs.push(Vec::new());
                } else if let Some(word) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                    runs.last_mut().expect("a word of a run").push(word.to_string());
                }
            }
            runs
        }
    }

    #[test]
    fn a_run_against_a_stand_in_for_the_compiler_makes_a_file_that_says_it_is_simulated_and_never_one_that_could_be_taken_for_a_setup_program() {
        let Some(fixture) = Fixture::new("setup-build-simulated") else { return };
        let before = snapshot(&fixture.out);
        let mut command = fixture.with_compiler("ok");
        command.args(EXPECT).arg("-AllowSimulated");
        let ran = exec(command);
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        assert!(ran.said.contains("SIMULATED:") && ran.said.contains("NOT RUN:") && ran.said.contains("NOT an Inno Setup program"), "{}", ran.said);
        assert!(!ran.said.contains("GENUINE") && !ran.said.contains("UNSIGNED:"), "a file that a stand-in wrote is not called what it is not: {}", ran.said);
        // The compiler is run once, with its three defines and the script, each as ONE word: the paths have a space and Cyrillic letters in them.
        let runs = fixture.compiler_runs();
        assert_eq!(runs.len(), 1, "{runs:?}");
        let words = &runs[0];
        assert_eq!(words.len(), 4, "{words:?}");
        assert_eq!(words[0], format!("/DVersion={VERSION}"));
        assert_eq!(words[1], format!("/DSource={}", fixture.stage.display()));
        assert!(words[2].starts_with(&format!("/DOutput={}\\.setup-work-", fixture.out.display())), "the compiler writes in a folder that is made new for this run: {}", words[2]);
        assert_eq!(words[3], fixture.repo.join("release").join("windows").join("cursio.iss").display().to_string(), "the script that the compiler reads is the one of this tree");
        // Beside the zip: the file of the stand-in under a name that says what it is, the record, the words of the compiler; nothing else, and no folder of the run.
        let (zip, setup) = (zip_name(), setup_name());
        let mut expected = vec![format!("{setup}.exe.SIMULATED"), format!("{setup}.exe.txt"), format!("{setup}.log"), zip.clone(), format!("{zip}.sha256"), "stage".to_string()];
        expected.sort();
        assert_eq!(names_in(&fixture.out), expected);
        let kept = std::fs::read(fixture.out.join(format!("{setup}.exe.SIMULATED"))).unwrap();
        assert!(String::from_utf8_lossy(&kept).contains("FAKE SETUP"));
        let log = std::fs::read_to_string(fixture.out.join(format!("{setup}.log"))).unwrap();
        assert!(log.contains("FAKE ISCC: ended well"), "the words of the compiler are kept: {log}");
        let record = unix(&std::fs::read_to_string(fixture.out.join(format!("{setup}.exe.txt"))).unwrap());
        for line in [
            "kind: SIMULATED".to_string(),
            "inno-setup-text: NOT FOUND: the file was not made by Inno Setup".to_string(),
            "compiler-exit: 0".to_string(),
            "unsigned: yes".to_string(),
            format!("version: {VERSION}"),
            format!("build: {BUILD}"),
            format!("compiler: {}", fixture.fake.display()),
            format!("stage: {}", fixture.stage.display()),
            format!("sha256: {}", crate::sha256::hex(&kept)),
        ] {
            assert!(record.lines().any(|found| found == line), "the record has no line `{line}`:\n{record}");
        }
        assert!(record.contains("setup-was-run: NO. This script never starts a setup program."), "{record}");
        assert!(!record.contains("GENUINE"), "{record}");
        for (name, bytes) in snapshot(&fixture.stage) {
            let line = format!("  {}  {}  {}", crate::sha256::hex(&bytes), bytes.len(), name.replace('/', "\\"));
            assert!(record.lines().any(|found| found == line), "the record has no line `{line}` for a file of the stage:\n{record}");
        }
        // The stage, the zip and its sum are what they were: they are read and never written.
        let after = snapshot(&fixture.out);
        for (name, bytes) in &before {
            assert_eq!(after.get(name), Some(bytes), "{name} was written by the run");
        }
    }

    #[test]
    fn a_file_that_a_stand_in_wrote_is_thrown_away_unless_it_was_asked_for_and_the_files_of_an_earlier_run_are_never_taken_for_this_one() {
        let Some(fixture) = Fixture::new("setup-build-refused-fake") else { return };
        let setup = setup_name();
        // What an earlier run left, with the name of each of its five files, and a file of someone's that stands in the same folder.
        for stale in [format!("{setup}.exe"), format!("{setup}.exe.sha256"), format!("{setup}.exe.txt"), format!("{setup}.exe.SIMULATED"), format!("{setup}.log")] {
            put(&fixture.out.join(stale), "left by an earlier run");
        }
        put(&fixture.out.join("keep-me.txt"), "someone's own");
        let mut command = fixture.with_compiler("ok");
        command.args(EXPECT);
        let ran = exec(command);
        assert_eq!(ran.code, Some(1), "{}", ran.said);
        assert!(ran.said.contains("does not carry the text of a setup program of Inno Setup") && ran.said.contains("a stand-in"), "{}", ran.said);
        assert_eq!(ran.said.matches("took away").count(), 5, "each of the five files of the earlier run is said to be taken away: {}", ran.said);
        let mut expected = vec!["keep-me.txt".to_string(), format!("{setup}.log"), zip_name(), format!("{}.sha256", zip_name()), "stage".to_string()];
        expected.sort();
        assert_eq!(names_in(&fixture.out), expected, "the files of the earlier run are gone, the log is this run's, and the one file that is someone's is where it was");
        assert_eq!(std::fs::read_to_string(fixture.out.join("keep-me.txt")).unwrap(), "someone's own", "a file that the script did not make is not its to take away");
        assert!(std::fs::read_to_string(fixture.out.join(format!("{setup}.log"))).unwrap().contains("FAKE ISCC"), "the log is the one of this run, and not the earlier one");
    }

    #[test]
    fn a_compiler_that_fails_writes_nothing_or_writes_what_is_no_setup_program_leaves_no_file_that_looks_like_one_even_when_a_stand_in_is_welcome() {
        let setup = setup_name();
        let cases: Vec<(&str, String)> = vec![
            ("fail", "the compiler ended with 2 and no setup program was made".to_string()),
            ("nothing", format!("wrote no {setup}.exe in the folder it was given; it wrote: nothing")),
            ("other-name", "it wrote: Setup.exe".to_string()),
            ("empty", format!("{setup}.exe is empty")),
            ("not-pe", format!("{setup}.exe is not a program for Windows")),
            ("two-files", "and not only".to_string()),
        ];
        for (mode, phrase) in cases {
            let Some(fixture) = Fixture::new("setup-build-modes") else { return };
            let mut command = fixture.with_compiler(mode);
            command.args(EXPECT).arg("-AllowSimulated");
            let ran = exec(command);
            assert_eq!(ran.code, Some(1), "{mode}: {}", ran.said);
            assert!(ran.said.contains(&phrase), "{mode}: no `{phrase}` in {}", ran.said);
            let mut expected = vec![format!("{setup}.log"), zip_name(), format!("{}.sha256", zip_name()), "stage".to_string()];
            expected.sort();
            assert_eq!(names_in(&fixture.out), expected, "{mode}: what the compiler wrote is not left beside the zip, and no folder of the run is");
        }
    }

    #[test]
    fn a_file_with_the_text_of_inno_setup_in_it_is_called_genuine_which_is_a_reading_of_the_file_and_a_second_run_replaces_the_first() {
        let Some(fixture) = Fixture::new("setup-build-marker") else { return };
        let (setup, zip) = (setup_name(), zip_name());
        let go = |fixture: &Fixture| {
            let mut command = fixture.with_compiler("marker");
            command.args(EXPECT);
            exec(command)
        };
        let first = go(&fixture);
        assert_eq!(first.code, Some(0), "{}", first.said);
        for words in ["GENUINE:", "UNSIGNED:", "NOT RUN:", "Inno Setup Setup Data (6.4.0)"] {
            assert!(first.said.contains(words), "no `{words}` in {}", first.said);
        }
        let mut expected = vec![format!("{setup}.exe"), format!("{setup}.exe.sha256"), format!("{setup}.exe.txt"), format!("{setup}.log"), zip.clone(), format!("{zip}.sha256"), "stage".to_string()];
        expected.sort();
        assert_eq!(names_in(&fixture.out), expected);
        // The sum is a line that `sha256sum -c` reads, of the file that is there.
        let file = std::fs::read(fixture.out.join(format!("{setup}.exe"))).unwrap();
        assert_eq!(std::fs::read_to_string(fixture.out.join(format!("{setup}.exe.sha256"))).unwrap(), format!("{}  {setup}.exe\n", crate::sha256::hex(&file)));
        let record = unix(&std::fs::read_to_string(fixture.out.join(format!("{setup}.exe.txt"))).unwrap());
        assert!(record.lines().any(|line| line == "kind: GENUINE") && record.lines().any(|line| line == "inno-setup-text: Inno Setup Setup Data (6.4.0)") && record.contains("setup-was-run: NO."), "{record}");
        // A second run takes the files of the first away by their names and makes its own, so the folder is the same and no file in it is of an earlier run.
        let second = go(&fixture);
        assert_eq!(second.code, Some(0), "{}", second.said);
        assert_eq!(second.said.matches("took away").count(), 4, "the program, its sum, its record and its log are the ones of the earlier run: {}", second.said);
        assert_eq!(names_in(&fixture.out), expected);
        assert_eq!(fixture.compiler_runs().len(), 2);
    }

    #[test]
    fn where_there_is_no_compiler_the_run_ends_with_the_code_that_says_so_says_what_the_zip_does_without_it_and_writes_nothing() {
        if a_real_compiler_is_in_a_usual_place() {
            println!("SKIPPED: the compiler of Inno Setup is in one of the folders that the script looks in, so it is not a computer that has none");
            return;
        }
        let Some(fixture) = Fixture::new("setup-build-no-compiler") else { return };
        let before = snapshot(&fixture.out);
        let listing = names_in(&fixture.out);
        let mut command = fixture.script();
        command.args(EXPECT);
        let ran = exec(command);
        assert_eq!(ran.code, Some(3), "{}", ran.said);
        for words in ["NO COMPILER:", "The stage is fine.", "The zip does not need it", "nothing was installed or fetched", "SETUP_TEST.md"] {
            assert!(ran.said.contains(words), "no `{words}` in {}", ran.said);
        }
        assert_eq!(names_in(&fixture.out), listing);
        assert_eq!(snapshot(&fixture.out), before);
        assert!(fixture.compiler_runs().is_empty());
        // The look that compiles nothing says the same, with the same code, and a stage that is wrong is another code: a person and a script can tell them apart.
        let mut look = fixture.script();
        look.args(EXPECT).arg("-CheckOnly");
        assert_eq!(exec(look).code, Some(3));
        rm(&fixture.stage.join(CURRENT));
        let mut broken = fixture.script();
        broken.args(EXPECT).arg("-CheckOnly");
        assert_eq!(exec(broken).code, Some(1));
    }

    #[test]
    fn the_compiler_is_taken_from_the_switch_then_the_variable_then_the_path_and_one_that_is_named_and_not_there_is_no_reason_to_look_further() {
        let Some(fixture) = Fixture::new("setup-build-find") else { return };
        let ready = |ran: &Ran| ran.code == Some(0) && ran.said.contains("compiler ") && ran.said.contains("ready: -CheckOnly compiled nothing and wrote nothing");
        let mut by_switch = fixture.script();
        by_switch.args(EXPECT).arg("-CheckOnly").arg("-Compiler").arg(&fixture.fake);
        let found = exec(by_switch);
        assert!(ready(&found), "{}", found.said);
        let mut by_variable = fixture.script();
        by_variable.args(EXPECT).arg("-CheckOnly").env("CURSIO_ISCC", &fixture.fake);
        let found = exec(by_variable);
        assert!(ready(&found), "{}", found.said);
        let mut by_path = fixture.script();
        by_path.args(EXPECT).arg("-CheckOnly").env("PATH", format!("{};{}", fixture.fake.parent().unwrap().display(), system_path()));
        let found = exec(by_path);
        assert!(ready(&found), "{}", found.said);
        // A name that is not a file stops the run: the script does not go on to another compiler that it was not told about.
        let nowhere = fixture.base.join("nowhere").join("ISCC.exe");
        let mut named = fixture.script();
        named.args(EXPECT).arg("-CheckOnly").arg("-Compiler").arg(&nowhere).env("CURSIO_ISCC", &fixture.fake);
        let found = exec(named);
        assert_eq!(found.code, Some(1), "{}", found.said);
        assert!(found.said.contains("is not a file"), "{}", found.said);
        let mut variable = fixture.script();
        variable.args(EXPECT).arg("-CheckOnly").env("CURSIO_ISCC", &nowhere).env("PATH", format!("{};{}", fixture.fake.parent().unwrap().display(), system_path()));
        let found = exec(variable);
        assert_eq!(found.code, Some(1), "{}", found.said);
        assert!(found.said.contains("CURSIO_ISCC names a file that is not there"), "{}", found.said);
        // The look compiled nothing and wrote nothing.
        assert!(fixture.compiler_runs().is_empty());
        let mut expected = vec![zip_name(), format!("{}.sha256", zip_name()), "stage".to_string()];
        expected.sort();
        assert_eq!(names_in(&fixture.out), expected);
    }

    type Mend = fn(&Fixture);

    /// A run on a stage that was spoilt in one way: it stops with the one reason, it names the file, the compiler is never run, and nothing is written beside the zip.
    fn refused(label: &str, mend: Mend, repack: bool, phrase: &str) {
        let Some(fixture) = Fixture::new("setup-build-refused") else { return };
        mend(&fixture);
        if repack {
            fixture.pack();
        }
        let (before, listing) = (snapshot(&fixture.out), names_in(&fixture.out));
        let mut command = fixture.with_compiler("ok");
        command.args(EXPECT).arg("-AllowSimulated");
        let ran = exec(command);
        assert_eq!(ran.code, Some(1), "{label}: {}", ran.said);
        assert!(ran.said.contains(phrase), "{label}: no `{phrase}` in {}", ran.said);
        assert!(fixture.compiler_runs().is_empty(), "{label}: the compiler was run on a stage that is not whole");
        assert_eq!(names_in(&fixture.out), listing, "{label}: a file or a folder was made");
        assert_eq!(snapshot(&fixture.out), before, "{label}: a file was written");
    }

    #[test]
    fn a_stage_that_is_not_the_tree_that_package_ps1_makes_is_refused_with_its_reason_before_anything_is_written_and_the_compiler_is_not_run() {
        let cases: &[(&str, Mend, bool, &str)] = &[
            ("no pointer", |f| rm(&f.stage.join(CURRENT)), true, "has no file named current"),
            ("a pointer of another version", |f| put(&f.stage.join(CURRENT), "7.7.8\r\n"), true, "the stage is of version 7.7.8"),
            ("a pointer with the line end of a Unix", |f| put(&f.stage.join(CURRENT), &format!("{VERSION}\n")), true, "current of the stage must be one line"),
            ("no program of the build", |f| rm(&f.stage.join(VERSION).join(EXE)), true, "is not in the stage"),
            ("a program that is a text", |f| put(&f.stage.join(VERSION).join(EXE), "not a program"), true, "is not a program for Windows"),
            (
                "a small program of the console",
                |f| {
                    std::fs::copy(f.stage.join(VERSION).join(EXE), f.stage.join(STUB)).unwrap();
                },
                true,
                "is not of the window subsystem",
            ),
            ("no small program", |f| rm(&f.stage.join(STUB)), true, "is not in the stage"),
            ("a file that the installer does not carry", |f| put(&f.stage.join("notes.txt"), "x"), true, "cursio.iss does not carry it"),
            ("a folder that the installer does not carry", |f| put(&f.stage.join("other").join("x.txt"), "x"), true, "the folder other is in the stage"),
            ("a launcher that is not the one of the tree", |f| put(&f.stage.join(LAUNCHER), "@echo off\r\n"), true, "is not the one of release"),
            ("a read-me that is not the one of the tree", |f| put(&f.stage.join(READ_ME), "other\r\n"), true, "is not the one of release"),
            ("no licence", |f| rm(&f.stage.join(VERSION).join("LICENSE")), true, "is not in the stage"),
            ("one program for Linux and not both", |f| rm(&f.stage.join(VERSION).join("remote").join("cursio-linux-aarch64")), true, "not both programs for Linux"),
            ("a file that is not the one in the zip", |f| put(&f.stage.join(VERSION).join("NOTICES.md"), "changed"), false, "is not the file that"),
            ("a file that the zip lacks", |f| put(&f.stage.join(VERSION).join("more.txt"), "x"), false, "and not in cursio-7.7.7-fixture.1-windows-x64.zip"),
            ("a file that the stage lacks", |f| rm(&f.stage.join(VERSION).join("THIRD-PARTY-LICENSES.txt")), false, "and not in the stage"),
            ("no sum beside the zip", |f| rm(&f.out.join(format!("{}.sha256", zip_name()))), false, "has no cursio-7.7.7-fixture.1-windows-x64.zip.sha256 beside it"),
            ("a sum that is not the zip's", |f| put(&f.out.join(format!("{}.sha256", zip_name())), &format!("{}  {}\n", "0".repeat(64), zip_name())), false, ".sha256 says"),
            ("a tree of another version", |f| put(&f.repo.join("Cargo.toml"), "[package]\nversion = \"7.7.8\"\n"), false, "holds the stage of 7.7.7-fixture.1"),
            (
                "an installer that carries another file",
                |f| {
                    let path = f.repo.join("release").join("windows").join("cursio.iss");
                    let text = std::fs::read_to_string(&path).unwrap();
                    std::fs::write(&path, format!("{text}\nSource: \"{{#Source}}\\notes.txt\"; DestDir: \"{{app}}\"\n")).unwrap();
                },
                false,
                "cursio.iss carries notes.txt",
            ),
            (
                "an installer that names its output otherwise",
                |f| {
                    let path = f.repo.join("release").join("windows").join("cursio.iss");
                    let text = std::fs::read_to_string(&path).unwrap();
                    std::fs::write(&path, text.replace("windows-x64-setup\n", "windows-x64-installer\n")).unwrap();
                },
                false,
                "does not name its output",
            ),
            (
                "an installer that does not stop without the version",
                |f| {
                    let path = f.repo.join("release").join("windows").join("cursio.iss");
                    let text = std::fs::read_to_string(&path).unwrap();
                    std::fs::write(&path, text.replace("#ifndef Version\n", "#ifdef Version\n")).unwrap();
                },
                false,
                "does not stop when /DVersion is not given",
            ),
        ];
        for &(label, mend, repack, phrase) in cases {
            refused(label, mend, repack, phrase);
        }
    }

    #[test]
    fn a_stage_that_is_not_there_or_has_a_brace_or_a_quote_in_its_path_is_refused_and_a_link_in_it_is_named() {
        let Some(fixture) = Fixture::new("setup-build-places") else { return };
        let listing = names_in(&fixture.out);
        for (label, folder, there, phrase) in [
            ("a stage that is not there", fixture.base.join("nowhere"), false, "is not a folder"),
            ("a brace in the path", fixture.base.join("a{b}").join("stage"), true, "has a { in it"),
            ("a closing brace in the path", fixture.base.join("a}b").join("stage"), true, "has a } in it"),
        ] {
            if there {
                std::fs::create_dir_all(&folder).unwrap();
            }
            let mut command = fixture.with_compiler("ok");
            command.args(EXPECT).arg("-Stage").arg(&folder);
            let ran = exec(command);
            assert_eq!(ran.code, Some(1), "{label}: {}", ran.said);
            assert!(ran.said.contains(phrase), "{label}: no `{phrase}` in {}", ran.said);
        }
        // A link is a thing that the setup program would carry the target of: a junction needs no right that an ordinary account lacks, and where one cannot be made the case says so and is left.
        let target = fixture.base.join("somewhere-else");
        put(&target.join("x.txt"), "x");
        let link = fixture.stage.join(VERSION).join("linked");
        let made = crate::os_exec::command(system_program("cmd.exe")).arg("/c").arg("mklink").arg("/J").arg(&link).arg(&target).output().map(|done| done.status.success()).unwrap_or(false);
        if made {
            fixture.pack();
            let mut command = fixture.with_compiler("ok");
            command.args(EXPECT);
            let ran = exec(command);
            assert_eq!(ran.code, Some(1), "{}", ran.said);
            assert!(ran.said.contains("linked is a link, and the setup program would carry what it points to"), "{}", ran.said);
            crate::os_exec::command(system_program("cmd.exe")).arg("/c").arg("rmdir").arg(&link).output().unwrap();
            assert!(target.join("x.txt").is_file(), "the folder that a link pointed to is still there");
        } else {
            println!("SKIPPED: no junction could be made here");
        }
        assert!(fixture.compiler_runs().is_empty());
        assert_eq!(names_in(&fixture.out), listing);
    }

    #[test]
    fn a_build_that_is_not_the_one_that_was_asked_for_or_says_it_was_made_from_changes_that_were_not_committed_is_refused_and_the_program_is_asked_what_it_is() {
        let cases = [
            ("another build is expected", VERSION, BUILD, "fffffffff", "-ExpectBuild says fffffffff"),
            ("a build made from changes that were not committed", VERSION, "abc123def+1234567", "abc123def+1234567", "made from changes that were not committed"),
            ("a build that says unknown", VERSION, "unknown", "unknown", "the build says unknown"),
            ("a program that is another version", "7.7.8", BUILD, BUILD, "to --version"),
            ("a program that says no build", VERSION, "", BUILD, "does not say its build"),
        ];
        for (label, version, build, expect, phrase) in cases {
            let Some(fixture) = Fixture::new("setup-build-identity") else { return };
            let (before, listing) = (snapshot(&fixture.out), names_in(&fixture.out));
            let mut command = fixture.with_compiler("ok");
            command.args(["-ExpectBuild", expect]).arg("-AllowSimulated").env("STAND_IN_VERSION", version).env("STAND_IN_BUILD", build);
            let ran = exec(command);
            assert_eq!(ran.code, Some(1), "{label}: {}", ran.said);
            assert!(ran.said.contains(phrase), "{label}: no `{phrase}` in {}", ran.said);
            assert!(fixture.compiler_runs().is_empty(), "{label}");
            assert_eq!((names_in(&fixture.out), snapshot(&fixture.out)), (listing, before), "{label}");
        }
        // A setup program for a look, from a build of changes that were not committed, is what -AllowDirty is for, and nothing else is let through by it.
        let Some(fixture) = Fixture::new("setup-build-dirty") else { return };
        let mut look = fixture.script();
        look.args(["-ExpectBuild", "abc123def+1234567", "-AllowDirty", "-CheckOnly"]).arg("-Compiler").arg(&fixture.fake).env("STAND_IN_BUILD", "abc123def+1234567");
        let ran = exec(look);
        assert_eq!(ran.code, Some(0), "{}", ran.said);
    }

    #[test]
    fn with_no_build_given_the_stage_is_held_to_the_commit_of_the_tree_when_it_is_a_work_tree_of_its_own_and_changes_that_were_not_committed_are_named() {
        let Some(git) = crate::disk::git() else {
            println!("SKIPPED: git is not here");
            return;
        };
        let Some(fixture) = Fixture::new("setup-build-git") else { return };
        let path = format!("{};{}", system_path(), git.parent().unwrap().display());
        let check = |build: &str, args: &[&str]| -> Ran {
            let mut command = fixture.script();
            command.arg("-CheckOnly").arg("-Compiler").arg(&fixture.fake).args(args).env("PATH", &path).env("STAND_IN_BUILD", build);
            exec(command)
        };
        // A tree that is no work tree of its own is not compared with a commit, and the output says so, in words.
        let not_there = check(BUILD, &[]);
        assert_eq!(not_there.code, Some(0), "{}", not_there.said);
        assert!(not_there.said.contains("NOT compared with a commit"), "{}", not_there.said);
        let in_repo = |args: &[&str]| -> String {
            let mut command = crate::os_exec::command(&git);
            crate::testkit::git::hermetic(&mut command).args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main"]).args(args).current_dir(&fixture.repo).stdin(Stdio::null());
            let done = command.output().expect("git runs");
            assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
            String::from_utf8_lossy(&done.stdout).trim().to_string()
        };
        in_repo(&["init", "-q"]);
        in_repo(&["add", "Cargo.toml", "release"]);
        in_repo(&["commit", "-q", "-m", "the tree of the stage"]);
        let head = in_repo(&["rev-parse", "--short=9", "HEAD"]);
        let same = check(&head, &[]);
        assert_eq!(same.code, Some(0), "{}", same.said);
        assert!(same.said.contains("the commit of this tree"), "{}", same.said);
        let other = check("0123456ab", &[]);
        assert_eq!(other.code, Some(1), "{}", other.said);
        assert!(other.said.contains("the stage was made from another commit"), "{}", other.said);
        // A tracked file that was changed and not committed: named, and let through only by a switch that says what it is.
        let toml = fixture.repo.join("Cargo.toml");
        let text = std::fs::read_to_string(&toml).unwrap();
        std::fs::write(&toml, format!("{text}# a change\n")).unwrap();
        let changed = check(&head, &[]);
        assert_eq!(changed.code, Some(1), "{}", changed.said);
        assert!(changed.said.contains("changed files that were not committed"), "{}", changed.said);
        assert_eq!(check(&head, &["-AllowDirty"]).code, Some(0));
        // A build that is given is the one that is compared, and git is not asked.
        let given = check("0123456ab", &["-ExpectBuild", "0123456ab"]);
        assert_eq!(given.code, Some(0), "{}", given.said);
        assert!(given.said.contains("as -ExpectBuild says"), "{}", given.said);
    }

    #[test]
    fn the_setup_program_goes_to_the_folder_that_is_asked_for_and_never_into_the_stage_or_a_folder_in_it() {
        let Some(fixture) = Fixture::new("setup-build-output") else { return };
        let before = snapshot(&fixture.out);
        let elsewhere = fixture.base.join("\u{412}\u{44b}\u{445}\u{43e}\u{434} out");
        let mut command = fixture.with_compiler("ok");
        command.args(EXPECT).arg("-AllowSimulated").arg("-Output").arg(&elsewhere);
        let made = exec(command);
        assert_eq!(made.code, Some(0), "{}", made.said);
        assert!(names_in(&elsewhere).contains(&format!("{}.exe.SIMULATED", setup_name())), "{:?}", names_in(&elsewhere));
        assert_eq!(snapshot(&fixture.out), before, "the folder of the zip is as it was");
        let words = &fixture.compiler_runs()[0];
        assert!(words[2].starts_with(&format!("/DOutput={}\\.setup-work-", elsewhere.display())), "{words:?}");
        let (stage_listing, build_listing) = (names_in(&fixture.stage), names_in(&fixture.stage.join(VERSION)));
        for inside in [fixture.stage.clone(), fixture.stage.join(VERSION), fixture.stage.join("new folder")] {
            let mut command = fixture.with_compiler("ok");
            command.args(EXPECT).arg("-AllowSimulated").arg("-Output").arg(&inside);
            let refused = exec(command);
            assert_eq!(refused.code, Some(1), "{}", refused.said);
            assert!(refused.said.contains("is the stage or in it"), "{}", refused.said);
        }
        assert_eq!(snapshot(&fixture.out), before, "nothing was written in the stage");
        assert_eq!((names_in(&fixture.stage), names_in(&fixture.stage.join(VERSION))), (stage_listing, build_listing), "no folder was made in the stage");
        assert_eq!(fixture.compiler_runs().len(), 1, "the compiler was run for the first and for no other");
    }

    /// A stand-in for the program of a build that says which build it is (the name of its folder) and the words it was given, to the file that `STAND_IN_LOG` names (a line for each start), or to
    /// its output when none is named, and ends with the code that `STAND_IN_EXIT` says.
    const STAND_IN_BUILD_THAT_SAYS: &str = r#"
fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().unwrap();
    let build = exe.parent().and_then(|dir| dir.file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let line = format!("build={build}|args={}\n", words.join("|"));
    match std::env::var_os("STAND_IN_LOG") {
        Some(file) => {
            let mut text = std::fs::read_to_string(&file).unwrap_or_default();
            text.push_str(&line);
            std::fs::write(file, text).unwrap();
        }
        None => print!("{line}"),
    }
    std::process::exit(std::env::var("STAND_IN_EXIT").ok().and_then(|code| code.parse().ok()).unwrap_or(0));
}
"#;

    /// What a log holds, once it holds `line` (the program that a launcher starts is not waited for): the whole text, or what was there when the time was up.
    fn log_with(log: &Path, line: &str) -> String {
        let end = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(30));
        loop {
            let text = std::fs::read_to_string(log).unwrap_or_default();
            if text.lines().any(|found| found == line) || std::time::Instant::now() > end {
                return text;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[test]
    fn the_real_launchers_start_the_build_that_current_names_in_the_folder_that_the_files_section_lays_out_in_a_place_with_a_space_and_cyrillic_letters_and_follow_the_pointer_to_the_next_build() {
        let script = unix(&read(ISS));
        let scratch = Scratch::new("setup-launchers");
        let base = scratch.create().join(REPO_FOLDER);
        let (first, second, gone) = ("7.7.7-fixture.1", "7.7.8-fixture.1", "7.7.9-fixture.1");
        let Some(stub) = built(&base.join("tools"), STUB, "setup-build-real-stub", &read("release/windows/cursio_launch.rs")) else { return };
        let Some(build) = built(&base.join("tools"), EXE, "setup-build-build-that-says", STAND_IN_BUILD_THAT_SAYS) else { return };
        // The stage as `package.ps1` leaves it, with the launcher of the repository (with the line ends of Windows, as the zip has it), the real small program, and a stand-in for the program of the build.
        let stage = base.join("stage");
        write_stage(&stage, first, "a program");
        std::fs::write(stage.join(LAUNCHER), unix(&read(&format!("release/windows/{LAUNCHER}"))).replace('\n', "\r\n")).unwrap();
        std::fs::copy(&stub, stage.join(STUB)).unwrap();
        std::fs::copy(&build, stage.join(first).join(EXE)).unwrap();
        let app = base.join("Programs").join("Cursio");
        lay_out(&script, &stage, &app, first);

        let log = base.join("started.log");
        let in_place = |words: &[&str], code: &str| {
            let mut command = crate::os_exec::command(app.join(LAUNCHER));
            command.args(words).env("STAND_IN_EXIT", code).env_remove("STAND_IN_LOG").current_dir(&base);
            exec(command)
        };
        // The launcher of a terminal runs the program of the build that `current` names, in place, with every word as it was given, and ends with the code that the program ends with.
        let typed = in_place(&["one", "two words", "--flag"], "3");
        assert_eq!(typed.code, Some(3), "{}", typed.said);
        assert!(typed.said.contains(&format!("build={first}|args=one|two words|--flag")), "{}", typed.said);
        // The small program, which the Start menu and a double-click run, starts the same build, gives it its words, and does not wait for it.
        let mut command = crate::os_exec::command(app.join(STUB));
        command.args(["--word", "a b"]).env("STAND_IN_LOG", &log).current_dir(&base).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        assert!(command.status().expect("the small program starts").success());
        let text = log_with(&log, &format!("build={first}|args=--word|a b"));
        assert!(text.lines().any(|line| line == format!("build={first}|args=--word|a b")), "the build that current names was not started by the small program: {text:?}");

        // What the window's own update leaves (a build beside the other, and the pointer moved to it): both launchers follow the pointer, and the first build is still there.
        let install = Install::at(&app);
        install.stage(second, &build).unwrap();
        install.apply(&install.plan(second).unwrap()).unwrap();
        assert_eq!((install.current().as_deref(), install.previous().as_deref()), (Some(second), Some(first)));
        // The launcher of a terminal, given no word, starts the small program, as a double-click does, and that starts the build that the pointer names now.
        let mut command = crate::os_exec::command(app.join(LAUNCHER));
        command.env("STAND_IN_LOG", &log).current_dir(&base);
        let window = exec(command);
        assert_eq!(window.code, Some(0), "{}", window.said);
        let text = log_with(&log, &format!("build={second}|args="));
        assert!(text.lines().any(|line| line == format!("build={second}|args=")), "the launcher of a terminal, given no word, did not start the build that current names through the small program: {text:?}");
        let mut command = crate::os_exec::command(app.join(STUB));
        command.arg("--again").env("STAND_IN_LOG", &log).current_dir(&base).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        assert!(command.status().expect("the small program starts").success());
        let text = log_with(&log, &format!("build={second}|args=--again"));
        assert!(text.lines().any(|line| line == format!("build={second}|args=--again")), "the next build was not started after the pointer moved: {text:?}");
        let words = in_place(&["--words"], "0");
        assert!(words.said.contains(&format!("build={second}|args=--words")), "{}", words.said);
        assert!(app.join(first).join(EXE).is_file(), "the first build is still where it was");

        // A pointer that names a build that is not there is said by the launcher of a terminal in its own words, with the code that the system gives for a program that is not there. (The small program says
        // it in a box, which no test may wait on.)
        std::fs::write(app.join(CURRENT), pointer_text(gone).unwrap()).unwrap();
        let missing = in_place(&["--words"], "0");
        assert_eq!(missing.code, Some(9009), "{}", missing.said);
        assert!(missing.said.contains(&format!("the build \"{gone}\" is not in")), "{}", missing.said);
    }
}
