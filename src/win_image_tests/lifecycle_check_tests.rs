//! `release/windows/verify_lifecycle.ps1` runs the life of the setup program on a disposable Windows (the silent setup, the same one again, a later one over it, the window and a terminal after
//! each, the uninstaller) and says whether what it planted that is not Cursio's came through every step. It is for a virtual machine with a snapshot (`release/windows/SETUP_TEST.md`, section 3a)
//! and is not run here. What is held is the script, as text on every system: it is plain ASCII for Windows PowerShell 5.1, it refuses before it writes anything, it touches nothing of the machine,
//! it takes away only what it planted and by exact names, every program that it starts is waited for for a bounded time, and the names, commands and keys that it looks for are the ones of
//! `cursio.iss`. The values that it plants are given to the model of the setup (`setup_model`: the text of `cursio.iss` run over a PC in memory), so that what the script expects after each step
//! is what the model gives; and, on Windows only, the PowerShell of the system reads the script with its parser, which runs none of it. Whether Inno Setup and Windows do what the model says is
//! what the script is for.

use super::installer::{param, params, section};
use super::setup_build_tests::ONLY_NEWER;
use super::setup_model::{ENVIRONMENT, Ended, Iss, Machine, RUN_KEY, Removal, Setup};
use super::{read, unix};
use std::collections::BTreeSet;

const SCRIPT: &str = "release/windows/verify_lifecycle.ps1";
const ISS: &str = "release/windows/cursio.iss";
const PAGE: &str = "release/windows/SETUP_TEST.md";
const V1: &str = "0.1.0-alpha.1";
const V2: &str = "0.1.0-alpha.2";
const PROFILE: &str = r"C:\Users\Ann Lee";

fn script() -> String {
    unix(&read(SCRIPT))
}

/// What follows the help of the script, which is what PowerShell runs.
fn code_of(text: &str) -> &str {
    text.split_once("\n#>\n").expect("the script opens with its help, which ends with #>").1
}

/// The text of the line `$Name = '...'` of the script.
fn quoted(code: &str, name: &str) -> String {
    let head = format!("\n${name} = '");
    let rest = code.split(&head).nth(1).unwrap_or_else(|| panic!("{SCRIPT} has no line `${name} = '...'`"));
    rest.split("'\n").next().expect("the line ends").to_string()
}

#[test]
fn the_script_is_plain_ascii_in_the_form_that_powershell_5_1_reads_and_has_the_parameters_that_the_page_gives_it() {
    let text = script();
    if let Some((at, ch)) = text.char_indices().find(|(_, ch)| !ch.is_ascii()) {
        panic!("{SCRIPT} has {ch:?} at byte {at}: Windows PowerShell reads a script that has no mark of its encoding in the code page of the computer, and a letter that is not ASCII is read as another one");
    }
    let (help, code) = text.split_once("\n#>\n").expect("the script opens with its help, which ends with #>");
    assert!(help.starts_with("<#\n.SYNOPSIS\n"), "{help}");
    // PowerShell reads a line of the help that begins with a dot as the name of a part of it.
    let parts: Vec<&str> = help.lines().filter(|line| line.starts_with('.')).collect();
    assert_eq!(parts, [".SYNOPSIS", ".DESCRIPTION"]);
    for form in ONLY_NEWER {
        assert!(!code.contains(form), "{SCRIPT} has `{form}`, which PowerShell 5.1 does not read");
    }
    assert!(code.contains("\nSet-StrictMode -Version 2.0\n$ErrorActionPreference = 'Stop'\n"), "a fault is a stop, and a name that is not there is an error");

    let block = text.split("\nparam(\n").nth(1).and_then(|rest| rest.split("\n)\n").next()).expect("the script has a param( block");
    let names: BTreeSet<String> = block.lines().filter_map(|line| line.split_once('$').map(|(_, rest)| rest.chars().take_while(|ch| ch.is_ascii_alphanumeric()).collect::<String>())).collect();
    let expected: BTreeSet<String> = ["Setup", "Newer", "Work", "SkipWindow", "NoCleanup", "ThisPcIsDisposable"].into_iter().map(String::from).collect();
    assert_eq!(names, expected);

    // A variable that a colon and a space follow inside a string is read as the name of a drive (`"$When: x"`): it is written `${When}:`.
    for (at, _) in code.match_indices('$') {
        let name: String = code[at + 1..].chars().take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_').collect();
        if code[at + 1 + name.len()..].starts_with(": ") && !["script", "global", "env"].contains(&name.as_str()) {
            panic!("{SCRIPT} has `${name}: `, which PowerShell reads as a drive: write `${{{name}}}:`");
        }
    }
}

#[test]
fn it_refuses_with_2_and_before_it_writes_anything_unless_it_is_told_that_the_pc_is_disposable_the_person_is_no_administrator_and_nothing_of_cursio_is_there() {
    let text = script();
    let code = code_of(&text);
    // The refusals come in this order, and every one of them before the first thing that the script writes (the folder of its log) and before it plants anything.
    let order = [
        "if (-not $ThisPcIsDisposable) {",
        "if (-not $Setup) {",
        "if (-not (Test-Path -LiteralPath $Setup -PathType Leaf))",
        "IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)",
        "if ($InTheWay.Count -gt 0) {",
        "if (Test-Path -LiteralPath $Work) { Refuse",
        "[void](New-Item -ItemType Directory -Path $Work)",
        "\n    Plant\n",
    ];
    let mut last = 0;
    for needle in order {
        let at = code.find(needle).unwrap_or_else(|| panic!("{SCRIPT} has no `{needle}`"));
        assert!(at > last, "`{needle}` comes before a step that has to precede it");
        last = at;
    }
    assert!(code.contains("function Refuse([string]$Words) {\n    Say \"REFUSED: $Words\"\n    exit 2\n}\n"), "a refusal says so and ends with 2");
    // What is in the way: the folder and the entry of an install, the keys that the setup writes, the names that the script plants, and both values of Run.
    for needle in ["@($App, $Entry)", "@($UninstallKey, $MenuKey, $BackgroundKey, $AddressKey, $MarkerKey)", "@('Cursio', 'CursioLifecycleOther')"] {
        assert!(code.contains(needle), "the check that nothing of Cursio's is there no more looks at {needle}");
    }
    assert!(code.contains("and say so with -ThisPcIsDisposable.'"), "the refusal tells the person what to say");
}

#[test]
fn it_touches_nothing_of_the_machine_fetches_nothing_and_takes_away_only_what_it_planted_by_exact_names() {
    let text = script();
    let (help, code) = text.split_once("\n#>\n").expect("the help ends with #>");
    let lower = code.to_lowercase();
    for word in [
        "hklm",
        "hkey_local_machine",
        "localmachine",
        "reg add",
        "reg delete",
        "reg.exe",
        "setx",
        "set-executionpolicy",
        "invoke-webrequest",
        "invoke-restmethod",
        "invoke-expression",
        "invoke-command",
        "net.webclient",
        "bitstransfer",
        "winget",
        "choco",
        "msiexec",
        "add-type",
        "new-service",
        "schtasks",
        "scheduledtask",
        "stop-process",
        "taskkill",
        "set-itemproperty",
        "new-itemproperty",
        "remove-itemproperty",
    ] {
        assert!(!lower.contains(word), "{SCRIPT} has `{word}`: it writes no key of the machine, fetches nothing and starts no tool of the system");
    }

    // What is taken away: two kinds of file by exact names, three folders by exact names, two keys by exact names, three values, and the folder of the install when nothing is left in it.
    let removals: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("Remove-Item")).collect();
    assert_eq!(
        removals,
        [
            "foreach ($file in @($NotesFile, $BackupFile)) { if (Test-Path -LiteralPath $file -PathType Leaf) { Remove-Item -LiteralPath $file } }",
            "foreach ($folder in @($DecoyBuild, $DecoyStage, $BackupFolder)) { if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse } }",
        ]
    );
    assert_eq!(code.matches("-Recurse").count(), 1, "one folder is taken with what is in it: each of the three that the script made, by its own name");
    assert!(code.lines().filter(|line| line.contains("Remove-Item") || line.contains("Delete")).all(|line| !line.contains('*')), "no wildcard where something is taken away");
    let deletes: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("DeleteSubKeyTree(") || line.contains(".DeleteValue(") || line.contains("Directory]::Delete(")).collect();
    assert_eq!(
        deletes,
        [
            "if ((Test-Path -LiteralPath $App) -and (@(Get-ChildItem -LiteralPath $App -Force).Count -eq 0)) { [IO.Directory]::Delete($App) }",
            "foreach ($path in @($BackgroundKey, $MarkerKey)) { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($path, $false) }",
            "if (Value-Is (Read-Reg $RunKey 'CursioLifecycleOther') $OtherTool) { $run.DeleteValue('CursioLifecycleOther', $false) }",
            "if (Value-Is (Read-Reg $RunKey 'Cursio') $OtherInstall) { $run.DeleteValue('Cursio', $false) }",
            "if ($PathBefore -eq $null) { $environment.DeleteValue('Path', $false) }",
        ],
        "the folder of the install goes only when it is empty, a value of Run only while it is what the script planted"
    );

    // What is written: the registry through Write-Reg (one CreateSubKey), by these names and no others; the files by these names.
    let writes: Vec<&str> = code.lines().map(str::trim).filter(|line| line.starts_with("Write-Reg ")).collect();
    assert_eq!(
        writes,
        [
            "Write-Reg ($BackgroundKey + '\\command') '' $ForeignCommand $AsString",
            "Write-Reg $MarkerKey 'Keep' '1' $AsString",
            "Write-Reg ($MarkerKey + '\\Child') 'Keep' '2' $AsString",
            "Write-Reg $RunKey 'CursioLifecycleOther' $OtherTool $AsString",
            "Write-Reg $RunKey 'Cursio' $OtherInstall $AsString",
            "Write-Reg 'Environment' 'Path' $PlantedPath $AsString",
        ]
    );
    assert_eq!(code.matches("CreateSubKey(").count(), 1);
    let sets: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains(".SetValue(")).collect();
    assert_eq!(sets.len(), 2, "{sets:?}");
    assert!(sets[0].contains("$key.SetValue($Name, $Text, $Kind)") && sets[1].contains("$environment.SetValue('Path', $PathBefore.Text,"), "the value of Path is put back as it was: {sets:?}");
    let files: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("WriteAllText(")).collect();
    assert_eq!(
        files,
        [
            "[IO.File]::WriteAllText($NotesFile, 'my notes', $Utf8)",
            "[IO.File]::WriteAllText($BackupFile, 'my backup', $Utf8)",
            "[IO.File]::WriteAllText((Join-Path $DecoyBuild 'cursio.exe'), 'a build that the window put there', $Utf8)",
            "[IO.File]::WriteAllText((Join-Path $DecoyBuild '.kept'), '0', $Utf8)",
            "[IO.File]::WriteAllText((Join-Path $DecoyStage 'cursio.exe'), 'a try that stopped', $Utf8)",
        ]
    );

    // The names that are planted: where they are, and that the help says them (a person who reads the help knows what will be written).
    for (name, value) in [
        ("NotesFile", "Join-Path $App 'my-notes.txt'"),
        ("BackupFolder", "Join-Path $App 'My Backup'"),
        ("BackupFile", "Join-Path $BackupFolder 'keep.txt'"),
        ("DecoyBuild", "Join-Path $App '0.0.1-extra'"),
        ("DecoyStage", "Join-Path $App '.stage-0.0.2'"),
    ] {
        assert!(code.contains(&format!("\n${name} = {value}\n")), "{name} is {value}");
    }
    let planted_path = quoted(code, "PlantedPath");
    for word in ["my-notes.txt", "My Backup\\keep.txt", "0.0.1-extra", ".stage-0.0.2", "CursioLifecycleOther", "Software\\CursioLifecycle", planted_path.as_str()] {
        assert!(help.contains(word), "the help of the script does not say that it plants {word}");
    }
}

#[test]
fn the_names_commands_and_keys_that_it_looks_for_are_the_ones_that_cursio_iss_writes() {
    let text = script();
    let code = code_of(&text);
    let iss = unix(&read(ISS));
    let id = iss.lines().find_map(|line| line.strip_prefix("AppId={{")).expect("the script has an AppId").trim_end_matches('}');
    assert!(code.contains(&format!("{{{id}}}_is1")), "the key of the list of apps is named after the AppId of the script");
    assert!(iss.contains("DefaultDirName={localappdata}\\Programs\\Cursio") && code.contains("\n$App = Join-Path $env:LOCALAPPDATA 'Programs\\Cursio'\n"), "the folder that a setup chooses for itself");
    let icons: Vec<Vec<(String, String)>> = section(&iss, "Icons").iter().map(|line| line.trim()).filter(|line| line.starts_with("Name:")).map(params).collect();
    assert!(icons.iter().any(|row| param(row, "Name") == Some("{autoprograms}\\Cursio")) && code.contains("$Entry = Join-Path $env:APPDATA 'Microsoft\\Windows\\Start Menu\\Programs\\Cursio.lnk'"), "the entry of the Start menu");

    // The keys of the registry that the setup writes are the three that the script knows, and each of the three is written.
    let rows: Vec<Vec<(String, String)>> = section(&iss, "Registry").iter().map(|line| line.trim()).filter(|line| line.starts_with("Root:")).map(params).collect();
    let keys = [quoted(code, "MenuKey"), quoted(code, "BackgroundKey"), quoted(code, "AddressKey")];
    for row in &rows {
        let subkey = param(row, "Subkey").expect("a row has a key");
        assert!(keys.iter().any(|key| subkey == key.as_str() || subkey.starts_with(&format!("{key}\\"))), "the script does not know the key {subkey}, which the setup writes");
    }
    for key in &keys {
        assert!(rows.iter().any(|row| param(row, "Subkey") == Some(key.as_str())), "{key} is no key that the setup writes");
    }
    // The command that a row writes, and what the script looks for after the program of this folder in it, are the same words.
    let command_of = |key: &str| {
        let row = rows.iter().find(|row| param(row, "Subkey") == Some(key)).unwrap_or_else(|| panic!("no row writes {key}"));
        param(row, "ValueData").expect("a command").to_string()
    };
    let launcher = "\"{app}\\cursio-launch.exe\"";
    assert!(code.contains("\n    $launcher = '\"' + $App + '\\cursio-launch.exe\"'\n"));
    for (key, expected) in [(format!("{}\\command", keys[0]), "\"%1\\.\""), (format!("{}\\shell\\open\\command", keys[2]), "\"%1\"")] {
        let data = command_of(&key);
        let tail = data.strip_prefix(launcher).unwrap_or_else(|| panic!("the command of {key} is {data}")).to_string();
        assert_eq!(tail, format!(" {expected}"), "{key}");
        assert!(code.contains(&format!("$launcher + '{tail}'")), "the script looks for {tail} after the launcher at {key}");
    }
    assert_eq!(command_of(&keys[0]), "Open in Cursio");
    assert!(code.contains("'Open in Cursio'"));

    // The one task is the PATH, which is ticked until it is unticked: a silent setup unticks it with the switch that the script gives.
    let tasks: Vec<Vec<(String, String)>> = section(&iss, "Tasks").iter().map(|line| line.trim()).filter(|line| line.starts_with("Name:")).map(params).collect();
    assert_eq!(tasks.iter().filter_map(|row| param(row, "Name")).collect::<Vec<_>>(), ["path"]);
    assert!(code.contains("'/TASKS=\"!path\"'"));

    // The files that the setup puts in the folder of the install itself.
    let files: Vec<Vec<(String, String)>> = section(&iss, "Files").iter().map(|line| line.trim()).filter(|line| line.starts_with("Source:")).map(params).collect();
    let loose: Vec<String> = files.iter().filter(|row| param(row, "DestDir") == Some("{app}")).map(|row| param(row, "Source").expect("a source").rsplit('\\').next().unwrap_or("").to_string()).collect();
    assert!(loose.len() >= 4, "{loose:?}");
    for name in &loose {
        assert!(code.contains(&format!("'{name}'")), "the script does not look for {name}, which the setup puts in the folder");
    }

    // What the setup says in its log about a registration that is not its own, and where the login item of another install is.
    assert!(iss.contains("registered at HKCU\\' + Command + ' is not shown to belong to this install"));
    assert!(code.contains("\n$BackgroundLogged = 'registered at HKCU\\' + $BackgroundKey + '\\command is not shown to belong to this install'\n"));
    assert!(iss.contains(&format!("'{}'", quoted(code, "RunKey"))), "the key of the login item is the one of the script");
}

#[test]
fn the_programs_it_starts_are_the_setup_programs_the_uninstaller_the_entry_and_cmd_and_every_wait_is_bounded() {
    let text = script();
    let code = code_of(&text);
    let starts: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("Start-Process") || line.contains("Process]::Start(")).collect();
    assert_eq!(
        starts,
        ["$process = Start-Process -FilePath $File -ArgumentList $Words -PassThru", "$process = [Diagnostics.Process]::Start($info)", "Start-Process -FilePath $Entry"],
        "a program is started by Run-Program (given a file by Run-Setup or by the uninstaller's own line), as cmd.exe, or from the entry of the Start menu"
    );
    assert!(code.contains("$info.FileName = Join-Path $env:SystemRoot 'System32\\cmd.exe'"));
    let runs: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("Run-Program ")).collect();
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert!(runs[0] == "return (Run-Program $File $words 600)" && runs[1].starts_with("[void](Run-Program $uninstaller @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART',"), "{runs:?}");
    let setups: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("= Run-Setup ")).collect();
    assert_eq!(setups.len(), 3, "{setups:?}");
    assert!(setups.iter().all(|line| line.contains("= Run-Setup $Setup ") || line.contains("= Run-Setup $Newer ")), "a setup program is started only with the file that was given: {setups:?}");

    for line in code.lines().filter(|line| line.contains("WaitForExit(")) {
        assert!(line.contains("WaitForExit($Seconds * 1000)") || line.contains("WaitForExit(60000)"), "a wait for a program has an end: {line}");
    }
    for word in ["while (", "Wait-Process", "-Wait ", "-Wait\n", "do {", "Read-Host", "Pause", "$host.UI.RawUI.ReadKey"] {
        assert!(!code.contains(word), "{SCRIPT} has `{word}`, which can wait for ever");
    }
    let loops: Vec<&str> = code.lines().map(str::trim).filter(|line| line.contains("for (")).collect();
    assert_eq!(loops.len(), 4, "{loops:?}");
    for line in loops {
        let bound = line.split("$waited -lt ").nth(1).and_then(|rest| rest.split(';').next()).and_then(|number| number.parse::<u32>().ok());
        assert!(bound.is_some_and(|seconds| (1..=180).contains(&seconds)), "every loop of waiting is bounded, at three minutes at most: {line}");
    }
    assert!(code.contains("for ($waited = 0; $waited -lt 180; $waited++) { if (-not (Key-There $UninstallKey)) { break }; Start-Sleep -Seconds 1 }"), "the end of the uninstaller is the key that it takes from the list of apps");
}

#[test]
fn the_page_says_how_the_script_ends_and_what_it_plants_in_the_words_that_the_script_prints() {
    let text = script();
    let code = code_of(&text);
    let page = unix(&read(PAGE));
    for (line, number) in [("RESULT: PASS", 0), ("RESULT: FAIL", 1), ("RESULT: INCOMPLETE", 3), ("REFUSED:", 2)] {
        assert!(code.contains(line) && code.contains(&format!("exit {number}")), "the script has {line} and ends with {number}");
        assert!(page.contains(&format!("`{line}` and {number}")), "the page does not say that {line} is {number}");
    }
    for word in ["PASS:", "FAIL:", "SKIP:"] {
        assert!(code.contains(&format!("\"{word} ")) && page.contains(&format!("`{word}`")), "{word}");
    }
    let part = page.split("\n## 3a.").nth(1).and_then(|rest| rest.split("\n## 4.").next()).expect("the page has the section 3a");
    for word in [
        quoted(code, "PlantedPath"),
        format!("HKCU\\{}\\command", quoted(code, "BackgroundKey")),
        format!("HKCU\\{}", quoted(code, "MarkerKey")),
        "my-notes.txt".to_string(),
        "My Backup\\keep.txt".to_string(),
        "0.0.1-extra".to_string(),
        ".stage-0.0.2".to_string(),
        "CursioLifecycleOther".to_string(),
        "-ThisPcIsDisposable".to_string(),
        "-SkipWindow".to_string(),
        "-NoCleanup".to_string(),
        "has never been run".to_string(),
    ] {
        assert!(part.contains(&word), "section 3a of the page does not say {word}");
    }
}

#[test]
fn what_the_script_plants_and_expects_over_its_four_steps_is_what_the_model_of_the_setup_gives_for_the_same_values() {
    let text = script();
    let code = code_of(&text);
    let (planted_path, foreign, other_tool, other_install) = (quoted(code, "PlantedPath"), quoted(code, "ForeignCommand"), quoted(code, "OtherTool"), quoted(code, "OtherInstall"));
    let (menu, background, address, marker) = (quoted(code, "MenuKey"), quoted(code, "BackgroundKey"), quoted(code, "AddressKey"), quoted(code, "MarkerKey"));
    let iss = unix(&read(ISS));
    let (first, later) = (Iss::read(&iss, V1), Iss::read(&iss, V2));

    // What Plant writes, by the names that it writes them under.
    let mut pc = Machine::person(PROFILE);
    let app = pc.app();
    for path in [r"my-notes.txt", r"My Backup\keep.txt", r"0.0.1-extra\cursio.exe", r"0.0.1-extra\.kept", r".stage-0.0.2\cursio.exe"] {
        pc.put(&format!(r"{app}\{path}"), "planted").expect("nothing is held");
    }
    pc.set(&format!(r"HKCU\{background}\command"), "", &foreign, false);
    pc.set(&format!(r"HKCU\{marker}"), "Keep", "1", false);
    pc.set(&format!(r"HKCU\{marker}\Child"), "Keep", "2", false);
    pc.set(RUN_KEY, "CursioLifecycleOther", &other_tool, false);
    pc.set(RUN_KEY, "Cursio", &other_install, false);
    pc.set(ENVIRONMENT, "Path", &planted_path, false);
    // What Check-Foreign looks at: each of the planted things, and the label and the icon that the setup must not give to the verb of another program.
    let planted = |pc: &Machine| {
        let value = |key: &str, name: &str| pc.value(key, name).map(|found| (found.text.clone(), found.expandable));
        (
            value(&format!(r"HKCU\{background}\command"), ""),
            value(&format!(r"HKCU\{background}"), ""),
            value(&format!(r"HKCU\{background}"), "Icon"),
            value(&format!(r"HKCU\{marker}"), "Keep"),
            value(&format!(r"HKCU\{marker}\Child"), "Keep"),
            value(RUN_KEY, "CursioLifecycleOther"),
            value(RUN_KEY, "Cursio"),
            pc.text(&format!(r"{app}\my-notes.txt")),
            pc.text(&format!(r"{app}\My Backup\keep.txt")),
        )
    };
    let before = planted(&pc);
    assert!(before.0.is_some() && before.1.is_none() && before.5.is_some() && before.7.is_some(), "the planting is in the model: {before:?}");
    let launcher = format!("\"{app}\\cursio-launch.exe\"");

    // L1: the setup program with the task of the PATH off.
    assert_eq!(Setup::new(&first, &pc).without("path").run(&mut pc, None), Ended::Whole);
    assert_eq!(planted(&pc), before, "L1: what is another program's is as it was");
    let command = |pc: &Machine, key: &str| pc.value(&format!(r"HKCU\{key}\command"), "").map(|value| value.text.clone());
    assert_eq!(command(&pc, &menu).as_deref(), Some(format!("{launcher} \"%1\\.\"").as_str()), "L1: the folder menu runs the launcher of this install on the folder");
    assert_eq!(pc.value(&format!(r"HKCU\{menu}"), "").map(|value| value.text.as_str()), Some("Open in Cursio"));
    assert_eq!(pc.value(&format!(r"HKCU\{address}\shell\open\command"), "").map(|value| value.text.clone()).as_deref(), Some(format!("{launcher} \"%1\"").as_str()), "L1: the address runs the launcher with the whole link");
    assert!(pc.value(&format!(r"HKCU\{address}"), "URL Protocol").is_some());
    let path = pc.value(ENVIRONMENT, "Path").map(|value| (value.text.clone(), value.expandable));
    assert_eq!(path, Some((planted_path.clone(), false)), "L1: the Path is the planted one, as a plain string");
    let said = format!("registered at HKCU\\{background}\\command is not shown to belong to this install");
    assert!(pc.said.iter().any(|line| line.contains(&said)), "L1: the log of the setup says that it left the verb of another program: {:?}", pc.said);

    // L2: the same setup program again, with the task on.
    assert_eq!(Setup::new(&first, &pc).run(&mut pc, None), Ended::Whole);
    assert_eq!(planted(&pc), before, "L2");
    assert_eq!(pc.value(ENVIRONMENT, "Path").map(|value| value.text.clone()), Some(format!("{planted_path}{app};")), "L2: the folder is at the end, once, and the empty pieces before it are as they were");

    // L3: the later setup program over it.
    assert_eq!(Setup::new(&later, &pc).run(&mut pc, None), Ended::Whole);
    assert_eq!(planted(&pc), before, "L3");
    let first_line = |path: &str| pc.text(path).and_then(|text| text.lines().next().map(str::to_string));
    assert_eq!(first_line(&format!(r"{app}\current")).as_deref(), Some(V2), "L3: current names the later build");
    assert_eq!(first_line(&format!(r"{app}\previous")).as_deref(), Some(V1), "L3: previous names the earlier one");
    assert!(pc.has(&format!(r"{app}\{V1}\cursio.exe")) && pc.has(&format!(r"{app}\{V2}\cursio.exe")), "L3: both builds are there");

    // L4: the uninstaller.
    assert_eq!(later.uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
    assert_eq!(planted(&pc), before, "L4: what is another program's is as it was");
    let mut names = pc.names_in(&app);
    names.sort();
    assert_eq!(names, ["My Backup", "my-notes.txt"], "L4: only what is the person's is left in the folder of the install");
    for gone in ["cursio-launch.exe", "cursio.cmd", "current", "previous", "Read me first.txt", "unins000.exe", "unins000.dat", V1, V2, "0.0.1-extra", ".stage-0.0.2"] {
        assert!(!pc.has(&format!(r"{app}\{gone}")), "L4: {gone} is gone");
    }
    for gone in [&menu, &address] {
        assert!(!pc.has_key(&format!(r"HKCU\{gone}")), "L4: {gone} is gone");
    }
    assert_eq!(pc.value(ENVIRONMENT, "Path").map(|value| value.text.clone()), Some(planted_path.clone()), "L4: the Path is the planted text again, empty pieces and all");
    // The kind of the Path is the one thing that is not given back: it was written as an expandable string by the setup with the task on.
    assert_eq!(pc.value(ENVIRONMENT, "Path").map(|value| value.expandable), Some(true), "the script says in its last lines that the kind is not changed back");
    assert!(code.contains("the removal does not change the kind back"));
}

#[cfg(windows)]
mod parse {
    use crate::testkit::stage_windows::system_program;
    use std::process::Stdio;

    fn check_powershell(body: &str, expected: &str) {
        let mut command = crate::os_exec::command(system_program(r"WindowsPowerShell\v1.0\powershell.exe"));
        command
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"])
            .arg(body)
            .env("SCRIPT_TO_PARSE", crate::testkit::tree::root().join("release").join("windows").join("verify_lifecycle.ps1"))
            .stdin(Stdio::null());
        let done = command.output().expect("the PowerShell of the system starts");
        let said = format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
        assert!(done.status.success() && said.contains(expected), "{said}");
    }

    #[test]
    fn the_script_parses_in_the_powershell_that_windows_has_and_none_of_it_is_run() {
        check_powershell("$errors = $null; $tokens = $null; [void][System.Management.Automation.Language.Parser]::ParseFile($env:SCRIPT_TO_PARSE, [ref]$tokens, [ref]$errors); if ($errors.Count -gt 0) { $errors | ForEach-Object { $_.Message }; exit 1 }; 'parsed'", "parsed");
    }

    #[test]
    fn only_the_exact_version_and_a_new_window_of_that_build_count() {
        // Run only the predicates over plain objects. Never load the installer script or enumerate processes.
        let script = super::script();
        let mut check = String::new();
        for name in ["Version-Of", "Test-Upgrades", "Test-TerminalVersion", "Test-NewWindow"] {
            let start = script.find(&format!("function {name}(")).expect("the predicate is defined");
            let (body, _) = script[start..].split_once("\n}").expect("the function ends");
            check.push_str(body);
            check.push_str("\n}\n");
        }
        check.push_str(r#"
$ErrorActionPreference = 'Stop'
$first = Version-Of 'C:\With spaces\cursio-0.1.0-alpha.9-windows-x64-setup.exe'
$second = Version-Of 'cursio-0.1.0-alpha.10-windows-x64-setup.exe'
if ($first -ne '0.1.0-alpha.9' -or $second -ne '0.1.0-alpha.10') { throw 'names' }
if (Version-Of 'cursio-old-windows-x64-setup.exe') { throw 'unknown version' }
if (Version-Of 'cursio-0.1.0-alpha.09-windows-x64-setup.exe') { throw 'leading zero' }
if (-not (Test-Upgrades $first $second)) { throw 'numeric upgrade' }
if (Test-Upgrades $second $first) { throw 'downgrade' }
if (Test-Upgrades $first $first) { throw 'same version' }
if (Test-Upgrades '0.1.0' $first) { throw 'older prerelease' }
if (-not (Test-Upgrades $first '0.1.0')) { throw 'stable release' }
if (-not (Test-Upgrades '0.1.9' '0.1.10-alpha.1')) { throw 'next patch' }
if (-not (Test-Upgrades '0.1.0-alpha' $first)) { throw 'extra identifier' }
if (-not (Test-Upgrades $first '0.1.0-beta.1')) { throw 'next prerelease' }
$r = [pscustomobject]@{ Code = 0; Said = 'cursio 0.1.0-alpha.1' }
if (-not (Test-TerminalVersion $r '0.1.0-alpha.1')) { throw 'exact version' }
if (Test-TerminalVersion $r '0.1.0') { throw 'prerelease' }
$r.Said = 'cursio 0.1.0-alpha.10'
if (Test-TerminalVersion $r '0.1.0-alpha.1') { throw 'prefix' }
$r.Code = 1
if (Test-TerminalVersion $r '0.1.0-alpha.10') { throw 'exit code' }
$path = 'C:\With spaces\0.1.0\cursio.exe'
$p = [pscustomobject]@{ Id = 42; Path = $path.ToUpperInvariant(); MainWindowHandle = [IntPtr]7; HasExited = $false }
if (-not (Test-NewWindow $p $path @())) { throw 'new window' }
if (Test-NewWindow $p $path @(41, 42)) { throw 'old process' }
if (Test-NewWindow $p 'C:\With spaces\0.2.0\cursio.exe' @()) { throw 'old build' }
$p.MainWindowHandle = [IntPtr]::Zero
if (Test-NewWindow $p $path @()) { throw 'server' }
$p.MainWindowHandle = [IntPtr]7
$p.HasExited = $true
if (Test-NewWindow $p $path @()) { throw 'already gone' }
$p.HasExited = $false
$p.Path = 'C:\With spaces\cursio-launch.exe'
if (Test-NewWindow $p $path @()) { throw 'launcher' }
'version and window verified'
"#);
        check_powershell(&check, "version and window verified");
    }
}
