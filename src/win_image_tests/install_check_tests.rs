//! `release/windows/check_install.ps1` writes down what a setup program may change and what it must leave alone, and says what differs between two such notes. It is for a computer that may be
//! changed (`release/windows/SETUP_TEST.md`), where a person runs the setup program for real; no setup program is run here, and the registry of this computer is never read by a test: the
//! switch that reads it (`-Registry`) is held as text, and parsed, and not run. What is held is the script, as text on every system (it writes the one file it is given and opens every key to read
//! it; the keys it reads are the ones that `cursio.iss` writes; the page that tells a person to use it names files and switches that exist and does not say that it was done), and, on Windows, what
//! it does with folders that the test makes: the same notes twice are the same, a changed, added or taken-away file of a kept folder is a difference that ends with 2, a difference of the
//! install alone ends with 1, a link is written down and not followed, and the script refuses to write over a note or in a folder that is to be left as it is.

use super::installer::{param, params, section};
use super::setup_build_tests::ONLY_NEWER;
use super::{read, unix};
use std::collections::BTreeSet;

const SCRIPT: &str = "release/windows/check_install.ps1";
const MAKE: &str = "release/windows/make_setup.ps1";
const PACKAGE: &str = "release/windows/package.ps1";
const VERIFY: &str = "release/windows/verify_lifecycle.ps1";
const PAGE: &str = "release/windows/SETUP_TEST.md";
const ISS: &str = "release/windows/cursio.iss";

/// What a script that only reads must not have in it: a way to fetch, to install, to start another program, to write a key or a value, a file, a folder or the machine's settings. The
/// one file it writes is checked by its line, below, and the registry is opened for reading and never for writing.
const NEVER: &[&str] = &[
    "start-process",
    "invoke-item",
    "invoke-webrequest",
    "invoke-restmethod",
    "invoke-expression",
    "invoke-command",
    "net.webclient",
    "start-bitstransfer",
    "bitsadmin",
    "curl ",
    "wget ",
    "new-itemproperty",
    "set-itemproperty",
    "remove-itemproperty",
    "clear-itemproperty",
    "set-item ",
    "set-content",
    "add-content",
    "out-file",
    "new-item",
    "remove-item",
    "move-item",
    "copy-item",
    "rename-item",
    "tee-object",
    "export-",
    "compress-archive",
    "expand-archive",
    "setvalue",
    "createsubkey",
    "deletesubkey",
    "deletevalue",
    "registry::",
    "reg.exe",
    "reg add",
    "reg delete",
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
    "get-ciminstance",
    "invoke-cimmethod",
    "invoke-wmimethod",
    "get-wmiobject",
    "wscript.shell",
    "createshortcut",
    "add-type",
];

/// The names of the parameters of a script of PowerShell: what is after the `$` on the lines of its `param(` block.
fn parameters_of(text: &str) -> BTreeSet<String> {
    let block = text.split("\nparam(\n").nth(1).and_then(|rest| rest.split("\n)\n").next()).expect("the script has a param( block");
    block.lines().filter_map(|line| line.split_once('$').map(|(_, rest)| rest.chars().take_while(|ch| ch.is_ascii_alphanumeric()).collect::<String>())).filter(|name| !name.is_empty()).collect()
}

#[test]
fn the_check_script_is_plain_ascii_never_starts_another_program_writes_only_the_file_it_is_given_and_opens_every_key_to_read_it() {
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
    for word in NEVER {
        assert!(!lower.contains(word), "{SCRIPT} has `{word}`: it only reads, and writes the one file that it is given");
    }
    // It starts no program: the call operator is not in it, and the one thing that other scripts of the folder start (the compiler, the build, git) is not here.
    assert!(!code.contains("& $") && !code.contains("& '") && !code.contains("& \"") && !code.contains("git ") && !lower.contains("iscc"), "the script starts a program");

    // The one line that writes: the notes, to the place that was given and that was checked not to be a folder that is to be left as it is.
    let makes: Vec<&str> = code.lines().map(str::trim).filter(|line| ["WriteAll", "Move-Item", "Copy-Item", "Set-Content", "Add-Content", "Out-File", "Delete(", "CreateDirectory", ".Create(", "OpenWrite", "AppendAll"].iter().any(|word| line.contains(word))).collect();
    assert_eq!(makes.len(), 1, "{makes:#?}");
    assert!(makes[0].starts_with("[IO.File]::WriteAllLines($SnapshotPath, "), "{}", makes[0]);
    for refusal in ["is there already, and a snapshot is not written over another", "would be written in $folder, which is to be left as it is", "would be written in $installTop, which the setup program takes away"] {
        assert!(code.contains(refusal), "the script no more refuses `{refusal}`");
    }

    // Every key is opened for reading: `OpenSubKey($Path)` with no second word (the second word is what opens one for writing).
    let opens: Vec<&str> = code.lines().filter(|line| line.contains("OpenSubKey(")).collect();
    assert_eq!(opens.len(), 2, "{opens:#?}");
    for line in &opens {
        assert!(line.contains(".OpenSubKey($Path)"), "a key is opened in a way that is not for reading only: {line}");
    }
    // A link is written down and never followed, and nothing is hashed that is not a file.
    assert!(code.contains("[IO.FileAttributes]::ReparsePoint") && code.contains("|link|"), "a link is written down as a link");
    // What of the environment it reads is the Path of the person, whole, and the names of the rest: the values of the others (a token that a person set there) are never written down.
    assert!(code.contains("Add-Key 'HKCU' 'Environment' 'Path'") && code.contains("Add-Key 'HKCU' 'Software\\Microsoft\\Windows\\CurrentVersion\\Run' 'Cursio'"));
    assert!(code.contains("if ($Only -and $name -ne $Only) { $script:Lines.Add(\"reg|$Hive\\$Path|name|$(Clean $name)\"); continue }"), "the other values of a key are named and not read");
}

#[test]
fn the_keys_that_the_check_script_reads_are_the_ones_that_the_installer_script_writes_and_the_places_where_the_person_s_own_things_are() {
    let iss = unix(&read(ISS));
    let script = unix(&read(SCRIPT));
    let written: BTreeSet<String> = section(&iss, "Registry")
        .iter()
        .filter(|line| line.starts_with("Root:"))
        .map(|line| {
            let found = params(line);
            assert_eq!(param(&found, "Root"), Some("HKCU"), "{line}");
            param(&found, "Subkey").expect("a subkey").to_string()
        })
        .collect();
    assert!(written.len() >= 7, "{written:?}");
    for subkey in &written {
        assert!(script.contains(&format!("'{subkey}'")), "the check script does not read `{subkey}`, which cursio.iss writes");
    }
    // The key of Apps is named after the AppId of the script, which is the same for every version.
    let id = iss.lines().find_map(|line| line.strip_prefix("AppId={{")).expect("the installer script has an AppId");
    assert!(script.contains(&format!("\\{{{id}_is1'")), "the check script does not read the key of Apps that the AppId {id} makes");
    // The Path, the login item and its note: the places that the installer script reads or takes a value from.
    for key in ["Environment", "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run"] {
        assert!(iss.contains(&format!("'{key}'")), "cursio.iss no more touches {key}");
        assert!(script.contains(&format!("'{key}'")), "the check script does not read {key}");
    }
    // The machine's keys are only named: the setup of one person writes none of them, and a difference there is a finding.
    assert!(script.contains("Add-SubkeyNames 'HKLM' 'SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall'"));
    assert!(iss.matches("HKEY_LOCAL_MACHINE").count() == 1 && iss.contains("RegQueryStringValue(HKEY_LOCAL_MACHINE, 'SOFTWARE\\GitForWindows'"), "cursio.iss does more with the machine's keys than read where Git for Windows is: SETUP.md and the check script say that it writes none");
    // The entry of the Start menu and the folder that the setup chooses: the ones that the script writes.
    assert!(iss.contains("{autoprograms}\\Cursio") && script.contains("Microsoft\\Windows\\Start Menu\\Programs") && script.contains("-like 'Cursio*'"));
}

#[test]
fn the_page_of_steps_names_files_and_switches_that_exist_and_says_that_none_of_it_was_done_exactly_while_no_box_of_its_table_is_filled() {
    let page = unix(&read(PAGE));
    let folder = crate::testkit::tree::root().join("release").join("windows");
    for name in ["package.ps1", "make_setup.ps1", "check_install.ps1", "verify_lifecycle.ps1", "cursio.iss", "SETUP.md", "README.md"] {
        assert!(page.contains(name), "{PAGE} does not name {name}");
        assert!(folder.join(name).is_file(), "{PAGE} names {name}, which is not in release/windows");
    }
    // The switches that its commands pass are the parameters of the script that each command runs.
    let make = parameters_of(&unix(&read(MAKE)));
    let package = parameters_of(&unix(&read(PACKAGE)));
    let check = parameters_of(&unix(&read(SCRIPT)));
    let verify = parameters_of(&unix(&read(VERIFY)));
    let mut fenced = false;
    let mut seen = 0;
    for line in page.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced || !line.contains(" -File ") {
            continue;
        }
        let (parameters, script) = if line.contains("make_setup.ps1") {
            (&make, "make_setup.ps1")
        } else if line.contains("package.ps1") {
            (&package, "package.ps1")
        } else if line.contains("-File $check") {
            (&check, "check_install.ps1")
        } else if line.contains("-File $verify") {
            (&verify, "verify_lifecycle.ps1")
        } else {
            panic!("a command of {PAGE} runs a script that the test does not know: {line}");
        };
        let after = line.split(" -File ").nth(1).expect("the script of the command");
        for word in after.split_whitespace().skip(1).filter(|word| word.starts_with('-') && word.len() > 1 && word.as_bytes()[1].is_ascii_alphabetic()) {
            assert!(parameters.contains(&word[1..]), "{PAGE} gives `{word}` to {script}, which has no such parameter: {parameters:?}");
            seen += 1;
        }
    }
    assert!(seen >= 8, "{seen} switches of commands were read: the commands of the page are no more what this test reads");
    for switch in ["AllowDirty", "AllowSimulated", "Stage", "CheckOnly"] {
        assert!(page.contains(&format!("-{switch}")) && make.contains(switch), "{switch}");
    }
    // The words that the page tells a person to look for are the ones that the script says.
    let script = unix(&read(MAKE));
    for word in ["GENUINE", "UNSIGNED", "NOT RUN", "SIMULATED"] {
        assert!(page.contains(word) && (script.contains(&format!("Say \"{word}:")) || script.contains(&format!("Say '{word}:"))), "make_setup.ps1 no more says {word}: at the start of a line");
    }
    assert!(script.contains("Leave 3 ('NO COMPILER:") && page.contains("with 3 when there is no compiler"), "the code of a run with no compiler");

    // None of it was done, and the table that would say so is empty: the sentence and the table are filled in together, or not at all.
    let rows: Vec<Vec<String>> = page.lines().skip_while(|line| !line.starts_with("| Pass |")).take_while(|line| line.starts_with('|')).skip(2).map(|line| line.trim().trim_matches('|').split('|').map(|cell| cell.trim().to_string()).collect()).collect();
    assert!(rows.len() >= 9, "{rows:?}");
    assert!(rows.iter().all(|row| row.len() == 5), "{rows:?}");
    let filled = rows.iter().any(|row| row[1..].iter().any(|cell| !cell.is_empty()));
    assert_eq!(page.contains("None of it has been done"), !filled, "the page says that none of it was done exactly while no box of its table is filled in");
    assert!(page.contains("every box in the table at the end is empty") || filled);
}

#[test]
fn the_pages_that_a_person_reads_say_that_the_setup_program_is_optional_has_not_been_built_and_where_the_steps_are() {
    let readme = unix(&read("release/windows/README.md"));
    for name in ["make_setup.ps1", "check_install.ps1", "verify_lifecycle.ps1", "SETUP_TEST.md"] {
        assert!(readme.contains(&format!("| `{name}` |")), "the table of the files of release/windows has no row for {name}");
    }
    assert!(readme.contains("It has not been built"), "the README of the folder says no more that the setup program has not been built");
    assert!(readme.contains("[SETUP_TEST.md](SETUP_TEST.md)"));
    let windows = unix(&read("docs/WINDOWS.md"));
    for needle in [
        "`release/windows/cursio.iss`, is written and has not been built, and it is optional: the zip is the way to get Cursio on a PC and needs nothing else.",
        "`release/windows/make_setup.ps1` makes the installer on a computer that has Inno Setup",
        "`release/windows/SETUP_TEST.md` lists the steps for a computer that may be changed",
        "The zip stays as it is whether or not the setup program is ever made.",
    ] {
        assert!(windows.contains(needle), "docs/WINDOWS.md does not say `{needle}`");
    }
    // The zip's own text does not send a person to a setup program that does not exist.
    assert!(!unix(&read("release/windows/Read me first.txt")).contains("-setup.exe"));
}

#[cfg(windows)]
mod run {
    use crate::testkit::scratch::Scratch;
    use crate::testkit::stage_windows::system_program;
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};
    use std::process::Stdio;

    /// "Moj proekt" in Cyrillic letters with a space in it: the folder that the places of a test are in.
    const FOLDER: &str = "\u{41c}\u{43e}\u{439} \u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}";

    struct Ran {
        code: Option<i32>,
        said: String,
    }

    /// The places of one test: a project and a folder of settings to keep, an install, a Start menu and a notes folder, all under a folder with a space and Cyrillic letters in its name. The script runs
    /// with `APPDATA` and `ProgramData` in this folder, so that the Start menu that it looks at is the test's own.
    struct World {
        _scratch: Scratch,
        base: PathBuf,
        project: PathBuf,
        settings: PathBuf,
        install: PathBuf,
        notes: PathBuf,
        appdata: PathBuf,
        program_data: PathBuf,
    }

    impl World {
        fn new(name: &str) -> World {
            let scratch = Scratch::new(name);
            let base = scratch.create().join(FOLDER);
            let world = World {
                project: base.join("project"),
                settings: base.join("settings"),
                install: base.join("Programs").join("Cursio"),
                notes: base.join("notes"),
                appdata: base.join("roaming"),
                program_data: base.join("everybody"),
                base,
                _scratch: scratch,
            };
            put(&world.project.join("notes.txt"), "my work");
            put(&world.project.join("src").join("a.txt"), "one");
            std::fs::create_dir_all(world.project.join("empty")).unwrap();
            put(&world.settings.join("one.json"), "{\"a\":1}");
            std::fs::create_dir_all(&world.notes).unwrap();
            std::fs::create_dir_all(&world.appdata).unwrap();
            std::fs::create_dir_all(&world.program_data).unwrap();
            world
        }

        /// The places that are the person's, as the one word that `-Keep` is given: two names with a comma between.
        fn keep(&self) -> String {
            format!("{},{}", self.project.display(), self.settings.display())
        }

        fn note(&self, name: &str) -> PathBuf {
            self.notes.join(name)
        }

        /// Every file under the places that a run must leave as they are (all but the notes), by path, and what is in each.
        fn files(&self) -> std::collections::BTreeMap<String, Vec<u8>> {
            let mut found = std::collections::BTreeMap::new();
            for (name, folder) in [("project", &self.project), ("settings", &self.settings), ("install", &self.install), ("roaming", &self.appdata), ("everybody", &self.program_data)] {
                if folder.is_dir() {
                    for (path, bytes) in super::super::setup_build_tests::snapshot(folder) {
                        found.insert(format!("{name}/{path}"), bytes);
                    }
                }
            }
            found
        }

        /// The script, run by the PowerShell of the system with the places of this world, and what it said.
        fn check(&self, args: &[&OsStr]) -> Ran {
            let mut command = crate::os_exec::command(system_program(r"WindowsPowerShell\v1.0\powershell.exe"));
            command
                .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(crate::testkit::tree::root().join("release").join("windows").join("check_install.ps1"))
                .args(args)
                .env("APPDATA", &self.appdata)
                .env("ProgramData", &self.program_data)
                .stdin(Stdio::null())
                .current_dir(&self.base);
            let done = command.output().expect("the PowerShell of the system starts");
            Ran { code: done.status.code(), said: format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr)) }
        }

        /// A note of what is there now, of the kept places, and of the install when `install` is asked for.
        fn snapshot(&self, name: &str, install: bool) -> Ran {
            let (file, keep) = (self.note(name), self.keep());
            let mut args: Vec<&OsStr> = vec![OsStr::new("-Snapshot"), file.as_os_str(), OsStr::new("-Keep"), OsStr::new(&keep)];
            if install {
                args.push(OsStr::new("-Install"));
                args.push(self.install.as_os_str());
            }
            self.check(&args)
        }

        fn compare(&self, before: &str, after: &str) -> Ran {
            let pair = format!("{},{}", self.note(before).display(), self.note(after).display());
            self.check(&[OsStr::new("-Compare"), OsStr::new(&pair)])
        }

        fn lines(&self, name: &str) -> Vec<String> {
            let bytes = std::fs::read(self.note(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(bytes.starts_with(b"#"), "the notes start with their own line, and no mark of the encoding");
            String::from_utf8(bytes).expect("the notes are UTF-8").lines().map(str::to_string).collect()
        }
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A line of the notes that is a file of the kept project: its place ends the way a line ends that the script writes (`|file|NAME|SIZE|SHA-256`).
    fn file_line(lines: &[String], name: &str, content: &str) -> bool {
        let tail = format!("|file|{name}|{}|{}", content.len(), crate::sha256::hex(content.as_bytes()));
        lines.iter().any(|line| line.starts_with("keep|") && line.ends_with(&tail))
    }

    #[test]
    fn the_script_parses_in_the_powershell_that_windows_has_including_the_part_that_reads_the_registry_which_no_test_runs() {
        let mut command = crate::os_exec::command(system_program(r"WindowsPowerShell\v1.0\powershell.exe"));
        command
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"])
            .arg("$errors = $null; $tokens = $null; [void][System.Management.Automation.Language.Parser]::ParseFile($env:SCRIPT_TO_PARSE, [ref]$tokens, [ref]$errors); if ($errors.Count -gt 0) { $errors | ForEach-Object { $_.Message }; exit 1 }; 'parsed'")
            .env("SCRIPT_TO_PARSE", crate::testkit::tree::root().join("release").join("windows").join("check_install.ps1"))
            .stdin(Stdio::null());
        let done = command.output().expect("the PowerShell of the system starts");
        let said = format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
        assert!(done.status.success() && said.contains("parsed"), "{said}");
    }

    #[test]
    fn replacing_a_shortcut_with_one_of_the_same_size_shows_up_in_either_start_menu() {
        let world = World::new("check-menu-replacement");
        for (place, base) in [("mine", &world.appdata), ("everybody", &world.program_data)] {
            let shortcut = base.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("Cursio.lnk");
            let before = format!("{place}-before.txt");
            let after = format!("{place}-after.txt");
            put(&shortcut, "first");
            assert_eq!(world.snapshot(&before, false).code, Some(0));
            put(&shortcut, "other");
            assert_eq!(world.snapshot(&after, false).code, Some(0));
            let changed = world.compare(&before, &after);
            assert_eq!(changed.code, Some(1), "{}", changed.said);
            assert!(changed.said.contains(&format!("menu|{place}|entry|Cursio.lnk|")), "{}", changed.said);
            assert_eq!(std::fs::read(shortcut).unwrap(), b"other");
        }
    }

    #[test]
    fn the_same_places_written_down_twice_are_the_same_and_the_notes_hold_every_file_and_folder_with_its_size_and_sum() {
        let world = World::new("check-install-same");
        let before = world.files();
        let first = world.snapshot("first.txt", false);
        assert_eq!(first.code, Some(0), "{}", first.said);
        assert!(first.said.contains("check: wrote "), "{}", first.said);
        let lines = world.lines("first.txt");
        assert!(file_line(&lines, "notes.txt", "my work") && file_line(&lines, "src\\a.txt", "one") && file_line(&lines, "one.json", "{\"a\":1}"), "{lines:#?}");
        assert!(lines.iter().any(|line| line.starts_with("keep|") && line.ends_with("|dir|empty")), "an empty folder is written down: {lines:#?}");
        assert!(lines.iter().any(|line| line.starts_with("keep|") && line.ends_with("|dir|src")));
        assert_eq!(lines.iter().filter(|line| line.contains("|PRESENT")).count(), 2, "the two kept places are there: {lines:#?}");
        assert!(lines.contains(&"menu|mine|no Start menu folder".to_string()) && lines.contains(&"menu|everybody|no Start menu folder".to_string()), "{lines:#?}");
        let mut sorted = lines[1..].to_vec();
        sorted.sort();
        assert_eq!(sorted, lines[1..], "the lines are in the order of their bytes, so that two notes of one state are one text");

        let second = world.snapshot("second.txt", false);
        assert_eq!(second.code, Some(0), "{}", second.said);
        let compared = world.compare("first.txt", "second.txt");
        assert_eq!(compared.code, Some(0), "{}", compared.said);
        assert!(compared.said.contains("the two snapshots are the same") && compared.said.contains("keep: no difference"), "{}", compared.said);
        // It read, and wrote the two notes and nothing else.
        assert_eq!(world.files(), before, "a place that was to be left as it is was written in");
        assert_eq!(crate::testkit::scratch::names_in(&world.notes), ["first.txt", "second.txt"]);
    }

    #[test]
    fn a_file_that_is_changed_added_or_taken_away_in_a_kept_place_is_a_difference_that_ends_with_two_and_the_install_alone_ends_with_one() {
        let world = World::new("check-install-differ");
        assert_eq!(world.snapshot("0-before.txt", true).code, Some(0));
        let missing = world.lines("0-before.txt");
        assert!(missing.iter().any(|line| line.starts_with("install|") && line.ends_with("|MISSING")), "an install that is not there is written down as that: {missing:#?}");

        // What a setup program does to its own folder and to the Start menu: files come, an entry is made. Nothing of the person's is touched, and the end is 1.
        put(&world.install.join("cursio.cmd"), "@echo off\r\n");
        put(&world.install.join("1.2.3").join("cursio.exe"), "program");
        put(&world.install.join("current"), "1.2.3\r\n");
        put(&world.appdata.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("Cursio.lnk"), "link");
        assert_eq!(world.snapshot("1-installed.txt", true).code, Some(0));
        let installed = world.compare("0-before.txt", "1-installed.txt");
        assert_eq!(installed.code, Some(1), "{}", installed.said);
        assert!(installed.said.contains("keep: no difference") && installed.said.contains("install: 6 lines differ") && installed.said.contains("menu: "), "{}", installed.said);
        assert!(installed.said.contains("+ install|") && installed.said.contains("|file|cursio.cmd|") && installed.said.contains("|file|1.2.3\\cursio.exe|") && installed.said.contains("+ menu|mine|entry|Cursio.lnk|4"), "{}", installed.said);
        assert!(installed.said.contains("only install, registry and menu lines differ") && !installed.said.contains("KEEP DIFFERS"), "{}", installed.said);
        assert_eq!(std::fs::read(world.install.join("current")).unwrap(), b"1.2.3\r\n");

        // What a setup program must never do: a project's file is written over, a setting is taken away, a file is added to a kept folder, a folder is made in it.
        put(&world.project.join("notes.txt"), "my work, changed");
        std::fs::remove_file(world.project.join("src").join("a.txt")).unwrap();
        put(&world.project.join("added.txt"), "added");
        std::fs::remove_file(world.settings.join("one.json")).unwrap();
        std::fs::create_dir_all(world.settings.join("new-folder")).unwrap();
        assert_eq!(world.snapshot("2-damaged.txt", true).code, Some(0));
        let damaged = world.compare("1-installed.txt", "2-damaged.txt");
        assert_eq!(damaged.code, Some(2), "{}", damaged.said);
        assert!(damaged.said.contains("keep: 6 lines differ") && damaged.said.contains("KEEP DIFFERS"), "{}", damaged.said);
        for line in ["- keep|", "+ keep|", "|file|notes.txt|7|", "|file|notes.txt|16|", "|file|src\\a.txt|", "|file|added.txt|5|", "|file|one.json|", "|dir|new-folder"] {
            assert!(damaged.said.contains(line), "no `{line}` in {}", damaged.said);
        }
        assert!(damaged.said.contains("install: no difference"), "{}", damaged.said);
        // Put back, it is the same again, and the order of the two notes does not change what is said but which side a line is on.
        put(&world.project.join("notes.txt"), "my work");
        put(&world.project.join("src").join("a.txt"), "one");
        std::fs::remove_file(world.project.join("added.txt")).unwrap();
        put(&world.settings.join("one.json"), "{\"a\":1}");
        std::fs::remove_dir(world.settings.join("new-folder")).unwrap();
        assert_eq!(world.snapshot("3-mended.txt", true).code, Some(0));
        assert_eq!(world.compare("1-installed.txt", "3-mended.txt").code, Some(0));
        let back = world.compare("2-damaged.txt", "1-installed.txt");
        assert_eq!(back.code, Some(2), "{}", back.said);
        assert!(back.said.contains("+ keep|") && back.said.contains("|file|notes.txt|7|"), "{}", back.said);
    }

    #[test]
    fn a_note_is_never_written_over_or_in_a_place_to_be_left_as_it_is_and_a_wrong_call_is_told_and_writes_nothing() {
        let world = World::new("check-install-refuse");
        let before = world.files();
        let first = world.snapshot("first.txt", false);
        assert_eq!(first.code, Some(0), "{}", first.said);
        let kept = std::fs::read(world.note("first.txt")).unwrap();
        let again = world.snapshot("first.txt", false);
        assert_eq!(again.code, Some(1), "{}", again.said);
        assert!(again.said.contains("is there already, and a snapshot is not written over another"), "{}", again.said);
        assert_eq!(std::fs::read(world.note("first.txt")).unwrap(), kept, "the note that was there is as it was");
        // -Force says that it may.
        let (file, keep) = (world.note("first.txt"), world.keep());
        let forced = world.check(&[OsStr::new("-Snapshot"), file.as_os_str(), OsStr::new("-Keep"), OsStr::new(&keep), OsStr::new("-Force")]);
        assert_eq!(forced.code, Some(0), "{}", forced.said);

        // In a place to be left as it is, or in the install that the setup program takes away: no note is made.
        let inside = world.project.join("note.txt");
        let in_keep = world.check(&[OsStr::new("-Snapshot"), inside.as_os_str(), OsStr::new("-Keep"), OsStr::new(&keep)]);
        assert_eq!(in_keep.code, Some(1), "{}", in_keep.said);
        assert!(in_keep.said.contains("which is to be left as it is") && !inside.exists(), "{}", in_keep.said);
        let in_install = world.install.join("note.txt");
        let in_install_ran = world.check(&[OsStr::new("-Snapshot"), in_install.as_os_str(), OsStr::new("-Install"), world.install.as_os_str()]);
        assert_eq!(in_install_ran.code, Some(1), "{}", in_install_ran.said);
        assert!(in_install_ran.said.contains("which the setup program takes away") && !in_install.exists() && !world.install.exists(), "{}", in_install_ran.said);

        // A call that says nothing, or two things, or a compare of one note or of a note that is not there.
        let nothing = world.check(&[]);
        assert_eq!(nothing.code, Some(1), "{}", nothing.said);
        assert!(nothing.said.contains("give -Snapshot FILE to write a snapshot or -Compare BEFORE,AFTER"), "{}", nothing.said);
        let (extra, first) = (world.note("x.txt"), world.note("first.txt"));
        let both = world.check(&[OsStr::new("-Snapshot"), extra.as_os_str(), OsStr::new("-Compare"), first.as_os_str()]);
        assert_eq!(both.code, Some(1), "{}", both.said);
        assert!(both.said.contains("not both") && !extra.exists(), "{}", both.said);
        let one = world.check(&[OsStr::new("-Compare"), first.as_os_str()]);
        assert_eq!(one.code, Some(1), "{}", one.said);
        assert!(one.said.contains("-Compare takes two files"), "{}", one.said);
        let gone = world.compare("first.txt", "nowhere.txt");
        assert_eq!(gone.code, Some(1), "{}", gone.said);
        assert!(gone.said.contains("is not a file"), "{}", gone.said);

        assert_eq!(world.files(), before, "a place that was to be left as it is was written in");
        assert_eq!(crate::testkit::scratch::names_in(&world.notes), ["first.txt"]);
    }

    #[test]
    fn a_link_in_a_kept_place_is_written_down_as_a_link_and_what_it_leads_to_is_not_read() {
        let world = World::new("check-install-link");
        let outside = world.base.join("outside");
        put(&outside.join("secret.txt"), "not of this place");
        let link = world.project.join("linked");
        let made = crate::os_exec::command(system_program("cmd.exe")).arg("/c").arg("mklink").arg("/J").arg(&link).arg(&outside).output().map(|done| done.status.success()).unwrap_or(false);
        if !made {
            println!("SKIPPED: no junction could be made here");
            return;
        }
        let ran = world.snapshot("linked.txt", false);
        let lines = world.lines("linked.txt");
        // A junction given as a root, or above the note, is never walked.
        let note = world.note("refused.txt");
        let read = world.check(&[OsStr::new("-Snapshot"), note.as_os_str(), OsStr::new("-Keep"), link.as_os_str()]);
        let write = world.check(&[OsStr::new("-Snapshot"), link.join("refused.txt").as_os_str(), OsStr::new("-Keep"), outside.as_os_str()]);
        crate::os_exec::command(system_program("cmd.exe")).arg("/c").arg("rmdir").arg(&link).output().unwrap();
        for refusal in [read, write] {
            assert_eq!(refusal.code, Some(1), "{}", refusal.said);
        }
        assert!(!note.exists() && !outside.join("refused.txt").exists());
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        assert!(lines.iter().any(|line| line.starts_with("keep|") && line.ends_with("|link|linked")), "{lines:#?}");
        assert!(!lines.iter().any(|line| line.contains("secret.txt")), "the folder that a link leads to was walked: {lines:#?}");
        assert!(outside.join("secret.txt").is_file(), "the folder that the link led to is still there");
    }
}
