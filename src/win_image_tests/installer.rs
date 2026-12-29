//! `release/windows/cursio.iss` makes the installer of one person (t2): it puts the builds where `win_install` keeps them, writes nothing outside the person's profile, and
//! is held here as text because Inno Setup's compiler (`ISCC.exe`) is on no computer that runs these tests: that it compiles is owed to one that has it.

use super::{STUB, read, unix};
use crate::win_install::{CURRENT, LAUNCHER, PREVIOUS, pointer_text, way_back_text};
use crate::testkit::win_install::UNDER_LOCAL;

const SCRIPT: &str = "release/windows/cursio.iss";

/// The lines of one section of the script (`Files` for `[Files]`), up to the next section.
pub(super) fn section(text: &str, name: &str) -> Vec<String> {
    let header = format!("[{name}]");
    let lines: Vec<String> = text.lines().skip_while(|line| line.trim() != header).skip(1).take_while(|line| !line.trim_start().starts_with('[')).map(str::to_string).collect();
    assert!(!lines.is_empty(), "{SCRIPT} has no section {header}");
    lines
}

#[test]
fn the_installer_is_ascii_text_that_asks_for_what_it_needs_and_stops_without_it() {
    let text = unix(&read(SCRIPT));
    if let Some((at, ch)) = text.char_indices().find(|(_, ch)| !ch.is_ascii()) {
        panic!("{SCRIPT} has {ch:?} at byte {at}: the script is ASCII only");
    }
    for name in ["Setup", "Files", "Icons", "Registry", "Tasks", "Run", "UninstallRun", "Code"] {
        section(&text, name);
    }
    // The compiler is told the version and where package.ps1 put the tree, and stops with a sentence when it is not.
    for define in ["Version", "Source"] {
        assert!(text.contains(&format!("#ifndef {define}\n  #error")), "{SCRIPT} must stop when {define} is not given");
    }
    // `x64compatible` is of Inno Setup 6.3: a script that names it says so, or an older compiler stops with a word it does not know.
    assert!(text.contains("ArchitecturesAllowed=x64compatible") && text.contains("#if VER < EncodeVer(6, 3, 0)"));
}

#[test]
fn the_installer_is_for_one_person_and_puts_the_builds_where_win_install_keeps_them() {
    let text = unix(&read(SCRIPT));
    assert!(text.contains(&format!("DefaultDirName={{localappdata}}\\{UNDER_LOCAL}\n")), "the folder is %LOCALAPPDATA%\\{UNDER_LOCAL}, where win_install keeps the builds");
    assert!(text.contains("PrivilegesRequired=lowest") && !text.contains("PrivilegesRequiredOverridesAllowed"), "no administrator, and none to be asked for");
    assert!(text.contains("DisableDirPage=yes") && text.contains("UsePreviousAppDir=no"), "the folder is not a choice: the updater and the launcher look in this one");
    for outside in ["{autopf}", "{commonpf", "{pf}", "{commonappdata}", "{commonprograms}", "{sys}", "{win}", "{cf}"] {
        assert!(!text.contains(outside), "{SCRIPT} names {outside}, a place outside the profile of one person");
    }
    // What is written to the registry is the person's own: the PATH, which the code edits so that its removal is the code's too, and the two verbs of the folder
    // menu, which the `[Registry]` section writes and the uninstaller takes away (a test of its own holds them). The machine's registry is only read (Git for Windows
    // says where it is there).
    for line in text.lines().filter(|line| line.trim_start().starts_with("Root:")) {
        assert!(line.trim_start().starts_with("Root: HKCU;"), "a setup of one person writes the registry of that person: {line}");
    }
    for line in text.lines().filter(|line| line.contains("RegWrite")) {
        assert!(line.contains("HKEY_CURRENT_USER, 'Environment', 'Path'"), "{line}");
    }
    for line in text.lines().filter(|line| line.contains("HKEY_LOCAL_MACHINE")) {
        assert!(line.contains("RegQueryStringValue"), "the machine's registry is only read: {line}");
    }
}

#[test]
fn the_files_it_installs_are_the_tree_that_package_ps1_makes_with_the_pointer_last() {
    let text = unix(&read(SCRIPT));
    let files = section(&text, "Files");
    let sources: Vec<&str> = files.iter().map(|line| line.trim()).filter(|line| line.starts_with("Source:")).collect();
    assert_eq!(sources.len(), 5, "{sources:?}");
    // The folder of the build with all that is in it, the read-me, the launcher, the program that a double-click starts, and last the pointer: until
    // it is written the build that was current still is.
    assert!(sources[0].starts_with("Source: \"{#Source}\\{#Version}\\*\"; DestDir: \"{app}\\{#Version}\""), "{}", sources[0]);
    assert!(sources[2].starts_with(&format!("Source: \"{{#Source}}\\{LAUNCHER}\"; DestDir: \"{{app}}\"")), "{}", sources[2]);
    assert!(sources[3].starts_with(&format!("Source: \"{{#Source}}\\{STUB}\"; DestDir: \"{{app}}\"")), "{}", sources[3]);
    assert!(sources[4].starts_with(&format!("Source: \"{{#Source}}\\{CURRENT}\"; DestDir: \"{{app}}\"")), "the pointer is the last file: {}", sources[4]);
    // Each of them is one that package.ps1 writes into the tree, by the same name.
    let package = read("release/windows/package.ps1");
    for name in [LAUNCHER, STUB, CURRENT, "Read me first.txt"] {
        assert!(package.contains(&format!("'{name}'")), "package.ps1 does not write {name}, which the installer installs");
        assert!(text.contains(&format!("\\{name}\"")), "{SCRIPT} does not install {name}");
    }
    // The icon of the entry and of the line in the list of apps is the stub's, which has the same icon built into it as the program of a build has (`resource::PROGRAMS`), and which stands in
    // the same place for every build. An update takes a build away once three newer ones are there, and an icon that was in the folder of that build is then the blank page of a file with no
    // icon, in the Start menu and in the list. The shortcut and the start of the app after the setup run the stub, which follows `current` and starts the program of that build, and not a
    // program of one build and not the launcher: a double-click on the launcher makes the console of a batch file, which is what the stub is there to spare. A console that is not there needs no `runminimized`.
    assert!(text.contains(&format!("UninstallDisplayIcon={{app}}\\{STUB}\n")));
    assert!(text.contains(&format!("IconFilename: \"{{app}}\\{STUB}\"")));
    for line in text.lines().filter(|line| line.contains("IconFilename") || line.starts_with("UninstallDisplayIcon")) {
        assert!(!line.contains("{#Version}"), "an icon in the folder of one build is gone when an update takes that build away: {line}");
    }
    let entries: Vec<String> = ["Icons", "Run"].iter().flat_map(|name| section(&text, name)).filter(|line| line.contains("Filename:")).collect();
    assert_eq!(entries.len(), 2, "the Start menu entry and the start after the setup: {entries:?}");
    for entry in &entries {
        assert!(entry.contains(&format!("Filename: \"{{app}}\\{STUB}\"")), "the entries run the stub: {entry}");
        assert!(!entry.contains("runminimized"), "no console is made for the stub, so there is none to keep in the taskbar: {entry}");
    }
    // MENDED to the new fact (the uninstaller ends the session server): the launcher is run once now, by the entry of `[UninstallRun]`, which gives it a verb and hides it. No entry of the
    // Start menu or of the start after the setup runs it (the loop above holds that: they run the stub), and a double-click never reaches it.
    let runs_launcher: Vec<&str> = text.lines().filter(|line| line.contains(&format!("Filename: \"{{app}}\\{LAUNCHER}\""))).collect();
    assert_eq!(runs_launcher.len(), 1, "one entry runs the launcher, which is for a terminal: {runs_launcher:?}");
    assert!(section(&text, "UninstallRun").iter().any(|line| line == runs_launcher[0]), "the entry that runs the launcher is the uninstaller's: {}", runs_launcher[0]);
}

#[test]
fn the_start_menu_the_path_and_the_uninstaller_are_there_and_take_only_what_is_theirs() {
    let text = unix(&read(SCRIPT));
    assert!(section(&text, "Icons").iter().any(|line| line.contains("{autoprograms}\\Cursio")), "an entry of the Start menu");
    assert!(section(&text, "Tasks").iter().any(|line| line.contains("Name: \"path\"")), "the PATH is a choice, which is on unless it is taken off");
    assert!(text.contains("ChangesEnvironment=yes"), "the programs that are open are told that the PATH changed");
    // Put at the end, once; taken out by the folder and nothing else, with what was there written as it was.
    for needle in [
        "procedure AddToUserPath",
        "procedure RemoveFromUserPath",
        "if WizardIsTaskSelected('path') then",
        "RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path'",
        "procedure CurUninstallStepChanged",
        "if CurUninstallStep = usPostUninstall then",
    ] {
        assert!(text.contains(needle), "{SCRIPT} has no `{needle}`");
    }
    // The builds that Cursio put there itself are not among what Setup installed, and the uninstaller takes them, but only from the folder that the setup chooses for itself:
    // a folder that was named with /DIR, whatever it is called, may be a person's own, and is left with what Setup did not write there.
    // MENDED to the new fact: the uninstaller no longer takes the folder whole with a `DelTree` of its name, which took a file or a folder of the person's own with the rest. It takes the builds and the
    // pointer that it finds and has looked at, one folder at a time (`RemoveLeftBuilds`), and the folder is left to the uninstaller, which removes it when nothing is in it.
    assert!(!text.contains("DelTree(ExpandConstant('{app}')"), "the folder of the install is never taken whole by its name");
    let delete = text.find("RemoveLeftBuilds(Plain(ExpandConstant('{app}')))").expect("the uninstaller takes the builds of the updater away, one at a time");
    let default_folder = format!("Plain(ExpandConstant('{{localappdata}}\\{UNDER_LOCAL}'))");
    let guard = text.find(&format!("CompareText(Plain(ExpandConstant('{{app}}')), {default_folder}) = 0")).expect("only the folder that the setup chose for itself");
    assert!(guard < delete, "the folder is looked at before anything is taken from it");
    // The one `DelTree` is given a folder that a search found and `IsLeftBuild` has looked at, and the one wildcard of the code is that search: nothing is ever deleted by a pattern.
    let code = section(&text, "Code").join("\n");
    assert_eq!(code.matches("DelTree(").count(), 1, "one place takes a folder away");
    assert!(code.contains("if IsLeftBuild(Folder, Name) then\n      DelTree(Folder + '\\' + Name, True, True, True);"), "the folder of a build that was looked at, and nothing else");
    let patterns: Vec<&str> = code.lines().filter(|line| line.contains(r"\*")).collect();
    assert_eq!(patterns.len(), 1, "{patterns:?}");
    assert!(patterns[0].trim_start().starts_with("if FindFirst(Folder + '\\*', Entry) then"), "a pattern is for finding and not for deleting: {patterns:?}");
    assert!(!text.contains("ExtractFileName"), "a name that a folder has is no proof that it is the one that was installed in");
    // Git for Windows is looked for, and said in words, with the page to get it from.
    assert!(text.contains("function GitIsHere") && text.contains("https://git-scm.com/download/win") && text.contains("SOFTWARE\\GitForWindows"));
}

#[test]
fn a_second_setup_keeps_what_was_current_as_previous_in_the_way_win_install_writes_it() {
    let text = unix(&read(SCRIPT));
    assert!(text.contains(&format!("LoadStringsFromFile(ExpandConstant('{{app}}\\{CURRENT}')")));
    assert!(text.contains(&format!("WritePointer(ExpandConstant('{{app}}\\{PREVIOUS}'), Old + #13#10)")), "the build and a line end of Windows, as pointer_text has it");
    assert_eq!(pointer_text("0.1.0-alpha.1").as_deref(), Some("0.1.0-alpha.1\r\n"));
    // Where `previous` named a build before, that build goes on a second line of the same write, as `way_back_text` has it, so that a kill between this write and the write of the pointer leaves the way back
    // (the first line, which every reader of the pointer reads, is the same).
    assert!(text.contains(&format!("WritePointer(ExpandConstant('{{app}}\\{PREVIOUS}'), Old + #13#10 + Older + #13#10)")));
    assert_eq!(way_back_text("0.1.0-alpha.2", Some("0.1.0-alpha.1")).as_deref(), Some("0.1.0-alpha.2\r\n0.1.0-alpha.1\r\n"));
    // It is kept right before the pointer is replaced (the pointer is still the old one then), and not at the start of the setup: a setup that stops before its last file would leave `previous` and
    // `current` naming one build, and the window would be told that no earlier build is kept (`setup_model_tests` cuts a setup off at every step and asks the program's own rule). The PATH is after
    // (the folder is there).
    let rows: Vec<Vec<(String, String)>> = section(&text, "Files").iter().map(|line| line.trim()).filter(|line| line.starts_with("Source:")).map(params).collect();
    let pointer = rows.iter().find(|row| param(row, "Source") == Some(format!("{{#Source}}\\{CURRENT}").as_str())).expect("a row for the pointer");
    assert_eq!(param(pointer, "BeforeInstall"), Some("KeepPrevious"));
    assert_eq!(param(pointer, "DestName"), Some("{code:PointerStage}"));
    assert_eq!(param(pointer, "AfterInstall"), Some("CommitCurrent"));
    let native = unix(&read("release/windows/setup_commit.inc"));
    assert!(text.contains("#include \"setup_commit.inc\""));
    assert!(native.contains("MoveFileExW@kernel32.dll") && native.contains("ReplacePointer(ScratchPath, Target, 9)"));
    assert!(native.contains("PublishPointer('current')") && native.contains("RaiseException(SysErrorMessage(DLLGetLastError))"));
    assert!(native.contains(".cursio-install.lock") && native.contains("$04000000"));
    assert!(!text.contains("if CurStep = ssInstall then"), "nothing is done at the start of the setup that a stop before the pointer leaves behind");
    assert!(text.contains("if CurStep = ssPostInstall then"), "the PATH and the Git look run at ssPostInstall");
    // The build that is installed again is not its own predecessor.
    assert!(text.contains("(Old = '{#Version}')"));
}

/// The uninstaller ends the session server before it takes a file away. The server and the programs of the panes run from files of the folder that is being removed, and Windows does not
/// delete a program while it runs, so a folder taken away under a server that lives is left half there, with the panes working behind it. An entry of `[UninstallRun]` (which Inno Setup runs
/// before any file goes) runs `cursio.cmd --kill-server` of that folder, hidden and waited for. Where no server runs, the word ends at once and quietly: one line on its error output and the
/// code 1, which nobody sees (the entry is hidden) and the uninstall does not ask for (the code of an entry is not looked at); and an entry whose file is already gone is skipped. The zip has no
/// uninstaller, so its read-me says the same to a person who removes the folder by hand, in this order: end the programs and the server, delete the folder, take it off the PATH if it was put there.
#[test]
fn the_uninstaller_ends_the_session_server_first_and_the_read_me_says_how_to_remove_the_zip_in_that_order() {
    let text = unix(&read(SCRIPT));
    let entries: Vec<Vec<(String, String)>> = section(&text, "UninstallRun").iter().map(|line| line.trim()).filter(|line| !line.is_empty() && !line.starts_with(';')).map(params).collect();
    assert_eq!(entries.len(), 1, "the uninstall starts one program, and it is the one that ends the server: {entries:?}");
    let entry = &entries[0];
    assert_eq!(param(entry, "Filename"), Some(format!("{{app}}\\{LAUNCHER}").as_str()), "the launcher of the folder that is being removed, and not one that the PATH finds");
    assert_eq!(param(entry, "Parameters"), Some("--kill-server"));
    let flags: Vec<&str> = param(entry, "Flags").unwrap_or_default().split_whitespace().collect();
    for flag in ["runhidden", "skipifdoesntexist"] {
        assert!(flags.contains(&flag), "`{flag}` is not among the flags of the entry: {flags:?}");
    }
    assert!(!flags.contains(&"nowait"), "the uninstaller waits until the server has ended, and only then takes the files: {flags:?}");
    assert!(param(entry, "RunOnceId").is_some_and(|id| !id.is_empty()), "an id, so that a setup run over an earlier one does not add a second run of the entry to the log of the uninstall");
    // With no server the word ends at once and says so in one line on its error output, with the code 1: it asks nothing and waits for nothing. The file of a server that is not there is
    // `NotFound` (a file that a server left behind is `ConnectionRefused`), and both are the same words.
    // MENDED to the new fact (`cursio server stop`, 93575f091, over the pack of the PC's setup): the word `--kill-server` is a line of main.rs that exits with the code of `server_cmd::stop`, the same act as
    // `server stop`, and the arm of a missing server lives there now and returns the code 1 where it once exited with it.
    let main = unix(&read("src/main.rs"));
    assert!(main.contains("Some(\"--kill-server\") => std::process::exit(server_cmd::stop()),"), "src/main.rs has the word --kill-server, and it is `server stop`");
    let stop = unix(&read("core/src/server_cmd.rs"));
    let arm = stop.split("pub(crate) fn stop() -> i32 {").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("src/server_cmd.rs has `stop`");
    assert!(arm.contains("eprintln!(\"cursio: {}\", control::server_words(&error));\n            1\n"), "no server: one line on the error output, then the code 1:\n{arm}");
    let nowhere = crate::testkit::scratch::Scratch::new("kill-server-no-server");
    let error = crate::server::ask_at(&nowhere.create().join("session.sock"), crate::wire::Request::Shutdown, std::time::Duration::from_secs(5)).expect_err("no server is there");
    assert_eq!(crate::control::server_words(&error), "no session server is running (open Cursio, or start a pane with `cursio spawn`)");
    // The page that lists what the Setup writes has the row of the program that it starts at the uninstall.
    let setup_md = unix(&read("release/windows/SETUP.md"));
    let row = setup_md.lines().find(|line| line.contains("[UninstallRun]")).expect("release/windows/SETUP.md has the row of the program that the uninstaller starts");
    assert!(row.starts_with("| ") && row.contains(&format!("{LAUNCHER} --kill-server")) && row.contains("hidden"), "{row}");
    // The read-me of the zip: end the programs and the server, delete the folder, take it off the PATH with one line (which is not written for a person to find out).
    let note = unix(&read("release/windows/Read me first.txt"));
    let removing = note.split("\nTo remove it, in this order:\n").nth(1).and_then(|rest| rest.trim_start().split("\n\n").next()).expect("the read-me has a paragraph `To remove it, in this order:`");
    let at = |needle: &str| removing.find(needle).unwrap_or_else(|| panic!("the paragraph on removing it does not say `{needle}`:\n{removing}"));
    let ends = [at("Quit and end all panes"), at("Alt+Shift+Q"), at(&format!("{LAUNCHER} --kill-server"))];
    let (deleted, path, line) = (at("Delete this folder"), at("PATH"), at("HKCU:\\Environment"));
    assert!(ends.iter().all(|&end| end < deleted), "the programs and the server are ended before the folder is deleted: {ends:?} then {deleted}:\n{removing}");
    assert!(deleted < path && path < line, "then the folder is deleted, then it is taken off the PATH, with the line that does it:\n{removing}");
    let one_line = removing.lines().filter(|line| line.contains("HKCU:\\Environment")).collect::<Vec<_>>();
    assert_eq!(one_line.len(), 1, "one line, to be copied whole: {one_line:?}");
    // What was there is read as it was written and written as that kind of value again (the folders that are named by `%USERPROFILE%` stay named), as the uninstaller does it.
    for needle in ["Set-ItemProperty", "-Type ExpandString", "DoNotExpandEnvironmentNames"] {
        assert!(one_line[0].contains(needle), "the line does not have `{needle}`: {}", one_line[0]);
    }
    assert!(!one_line[0].contains("SetEnvironmentVariable"), "that call writes every entry as plain text and changes the ones that name another: {}", one_line[0]);
}

#[test]
fn the_installer_is_named_after_the_zip_and_needs_a_windows_that_has_the_pseudo_console() {
    let text = unix(&read(SCRIPT));
    let package = read("release/windows/package.ps1");
    // `cursio-VERSION-windows-x64.zip` and `cursio-VERSION-windows-x64-setup.exe`: the same words, and the setup is what a release page lists beside the zip.
    let zip = package.lines().find_map(|line| line.strip_prefix("$ZipName = \"")?.strip_suffix('"')).expect("package.ps1 names the zip");
    assert_eq!(zip, crate::update_check::download::zip_name("$Version"), "the zip is named as the update check of the program names it");
    let stem = zip.strip_suffix(".zip").expect("a zip").replace("$Version", "{#Version}");
    assert!(text.contains(&format!("OutputBaseFilename={stem}-setup\n")), "the installer is {stem}-setup.exe");
    // Windows 10 version 1809 (build 17763) is the first that has the pseudo-console of a pane, and the doctor says the same of it.
    assert!(text.contains("MinVersion=10.0.17763"));
    assert!(read("core/src/doctor/windows.rs").contains("Windows 10 version 1809"), "the doctor and the installer name the same floor");
}

/// The parameters of a line of the script as Inno Setup reads them (`Name: "value"; Name: value`): a quoted value may hold a semicolon, and a quote inside one is written twice.
pub(super) fn params(line: &str) -> Vec<(String, String)> {
    let mut chars = line.trim().chars().peekable();
    let mut found = Vec::new();
    while chars.peek().is_some() {
        let name: String = std::iter::from_fn(|| chars.next_if(|&ch| ch != ':')).collect();
        chars.next();
        while chars.next_if_eq(&' ').is_some() {}
        let mut value = String::new();
        if chars.next_if_eq(&'"').is_some() {
            while let Some(ch) = chars.next() {
                if ch != '"' {
                    value.push(ch);
                } else if chars.next_if_eq(&'"').is_some() {
                    value.push('"');
                } else {
                    break;
                }
            }
            while chars.next_if(|&ch| ch != ';').is_some() {}
            chars.next();
        } else {
            for ch in chars.by_ref() {
                if ch == ';' {
                    break;
                }
                value.push(ch);
            }
        }
        while chars.next_if_eq(&' ').is_some() {}
        found.push((name.trim().to_string(), value.trim().to_string()));
    }
    found
}

pub(super) fn param<'a>(line: &'a [(String, String)], name: &str) -> Option<&'a str> {
    line.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
}

/// The line of the registry section that writes the value `name` of the key `subkey`.
fn value_of<'a>(lines: &'a [Vec<(String, String)>], subkey: &str, name: &str) -> &'a [(String, String)] {
    lines
        .iter()
        .find(|line| param(line, "Subkey") == Some(subkey) && param(line, "ValueName") == Some(name))
        .unwrap_or_else(|| panic!("{SCRIPT} has no value `{name}` under {subkey}"))
}

/// A command line split into the words that Windows hands a program (`CommandLineToArgvW`, which the standard library's `args` follows): a quote holds spaces in a word,
/// and backslashes right before a quote are half of themselves and, when they are odd in number, make the quote a plain one.
fn words_of(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let (mut words, mut word, mut quoted, mut begun, mut at) = (Vec::new(), String::new(), false, false, 0);
    while at < chars.len() {
        match chars[at] {
            '\\' => {
                let mut slashes = 0;
                while at < chars.len() && chars[at] == '\\' {
                    slashes += 1;
                    at += 1;
                }
                begun = true;
                if at < chars.len() && chars[at] == '"' {
                    word.push_str(&"\\".repeat(slashes / 2));
                    if slashes % 2 == 1 {
                        word.push('"');
                        at += 1;
                    }
                } else {
                    word.push_str(&"\\".repeat(slashes));
                }
                continue;
            }
            '"' => {
                quoted = !quoted;
                begun = true;
            }
            ' ' | '\t' if !quoted => {
                if begun {
                    words.push(std::mem::take(&mut word));
                    begun = false;
                }
            }
            ch => {
                word.push(ch);
                begun = true;
            }
        }
        at += 1;
    }
    if begun {
        words.push(word);
    }
    words
}

#[test]
fn the_words_of_a_command_line_are_split_as_windows_splits_them() {
    assert_eq!(words_of(r#""C:\a b\x.exe" "C:\My Project\.""#), [r"C:\a b\x.exe", r"C:\My Project\."]);
    assert_eq!(words_of(r#""C:\a b\x.exe" "D:\\.""#), [r"C:\a b\x.exe", r"D:\\."]);
    // A backslash that ends a quoted word escapes the quote after it, which is why a drive's root cannot be handed over as it is.
    assert_eq!(words_of(r#""x.exe" "D:\""#), ["x.exe", "D:\""]);
    assert_eq!(words_of(r#"x.exe  one   "two  words""#), ["x.exe", "one", "two  words"]);
}

#[test]
fn the_parameters_of_a_line_of_the_script_are_read_with_their_quotes() {
    let line = r#"Root: HKCU; Subkey: "Software\Classes\X"; ValueName: ""; ValueData: """{app}\a.exe"" ""%1\."""; Flags: uninsdeletekey"#;
    let found = params(line);
    assert_eq!(param(&found, "Root"), Some("HKCU"));
    assert_eq!(param(&found, "Subkey"), Some(r"Software\Classes\X"));
    assert_eq!(param(&found, "ValueName"), Some(""));
    assert_eq!(param(&found, "ValueData"), Some(r#""{app}\a.exe" "%1\.""#));
    assert_eq!(param(&found, "Flags"), Some("uninsdeletekey"));
}

/// What the program calls itself to Windows is what the Start entry is told to be called: the same id, so that the button of the window in the taskbar is the one of the
/// entry that it was pinned from, and Windows lists one Cursio and not two.
#[test]
fn the_start_entry_carries_the_id_that_the_program_gives_its_own_process() {
    let text = unix(&read(SCRIPT));
    let identity = read("src/os_identity.rs");
    let id = identity
        .lines()
        .find_map(|line| line.trim_start_matches("pub(crate) ").strip_prefix("const APP_USER_MODEL_ID: &str = \"")?.strip_suffix("\";"))
        .expect("src/os_identity.rs names the id of the process in a constant");
    let entries: Vec<String> = section(&text, "Icons").into_iter().filter(|line| line.contains("{autoprograms}\\Cursio")).collect();
    assert_eq!(entries.len(), 1, "one entry of the Start menu: {entries:?}");
    assert_eq!(param(&params(&entries[0]), "AppUserModelID"), Some(id), "the entry of the Start menu does not carry the id `{id}` of the process: {}", entries[0]);
}

/// The folder menu of Explorer: `Open in Cursio` on a folder and on the background of one that is open (where nothing is selected), the words of the Mac's service
/// of the same name, for this person only, and gone with the uninstaller.
#[test]
fn the_folder_menu_has_open_in_cursio_on_a_folder_and_on_its_background_and_the_uninstaller_takes_it_away() {
    const APP: &str = r"C:\Users\Some One\AppData\Local\Programs\Cursio";
    // A folder with a space in it, a short one, and the root of a drive, which is the one folder that Explorer names with a backslash at its end.
    const FOLDERS: [&str; 3] = [r"C:\Users\Some One\My Project", r"C:\a\b", r"D:\"];
    let text = unix(&read(SCRIPT));
    let lines: Vec<Vec<(String, String)>> = section(&text, "Registry").iter().map(|line| line.trim()).filter(|line| !line.is_empty() && !line.starts_with(';')).map(params).collect();
    // MENDED to the new fact (b2578): the section holds the address `cursio://` as well, which a test of its own holds (`the_address_cursio_is_registered_for_this_person...`); the folder menu is the lines under `Directory\`.
    let menu = lines.iter().filter(|line| param(line, "Subkey").is_some_and(|key| key.starts_with("Software\\Classes\\Directory\\"))).count();
    assert_eq!(menu, 6, "two verbs of three values each: {lines:?}");
    for line in &lines {
        assert_eq!(param(line, "Root"), Some("HKCU"), "the registry of the person, never the machine's: {line:?}");
        assert_eq!(param(line, "ValueType"), Some("string"), "{line:?}");
    }
    for (place, selected) in [("Directory\\shell", "%1"), ("Directory\\Background\\shell", "%V")] {
        let key = format!("Software\\Classes\\{place}\\Cursio");
        let value = |subkey: &str, name: &str| value_of(&lines, subkey, name);
        let label = value(&key, "");
        assert_eq!(param(label, "ValueData"), Some("Open in Cursio"), "{key}");
        assert!(read("bundle.sh").contains("Open in Cursio"), "the Mac's service of the same name is not there to have the same words");
        // MENDED to the new fact: the key is no longer taken whole by its name (`uninsdeletekey` takes what somebody else put under it too). The command is the first row of the key, every row has the Check that
        // is false where another program's command stands, and the uninstaller takes the values that the rows write and the keys that are then empty (`RemoveOwnRegistrations`, which
        // `setup_model_foreign_tests` runs over a PC that has a foreign verb of the same name).
        assert!(param(label, "Flags").is_none(), "{key} is taken whole by its name at the uninstall, whoever wrote what is in it: {label:?}");
        let check = if place.contains("Background") { "BackgroundMenuMayBeWritten" } else { "FolderMenuMayBeWritten" };
        let of_key: Vec<&Vec<(String, String)>> = lines.iter().filter(|line| param(line, "Subkey").is_some_and(|sub| sub == key || sub.starts_with(&format!("{key}\\")))).collect();
        assert_eq!(param(of_key[0], "Subkey"), Some(format!("{key}\\command").as_str()), "the command is the first row of the key, so that every Check after it reads this setup's own command: {of_key:?}");
        assert!(of_key.iter().all(|line| param(line, "Check") == Some(check) && param(line, "Flags").is_none()), "{key}: {of_key:?}");
        // The icon is the one of the launcher, whose path is the same for every build, so that an update does not leave the menu with an icon that is gone.
        assert_eq!(param(value(&key, "Icon"), "ValueData"), Some(format!("\"{{app}}\\{STUB}\"").as_str()), "{key}");
        let command = param(value(&format!("{key}\\command"), ""), "ValueData").unwrap_or_else(|| panic!("{key} has no command"));
        for folder in FOLDERS {
            let words = words_of(&command.replace("{app}", APP).replace(selected, folder));
            // The launcher and the folder as ONE word, which is what `cursio PATH` takes. The dot ends the word with something that is not a backslash (a root
            // would escape the quote), and the program works `.` out of the path as `cursio .` does.
            assert_eq!(words, [format!("{APP}\\{STUB}"), format!("{folder}\\.")], "{key}: {command}");
        }
        let here = crate::testkit::tree::root().to_str().expect("the tree is at a path that is text");
        let word = command.replace("{app}", APP).replace(selected, here);
        let given = words_of(&word).pop().expect("the folder");
        assert!(!given.starts_with('-'), "the word would be read as an option: {given}");
        #[cfg(windows)]
        assert!(crate::control::is_path_word(&given), "`cursio {given}` is not taken as a path to open");
    }
    // What the README of the folder says the verb does when no window is open is what the code does. It said "it does nothing yet", for only a Mac started the window for a
    // folder; this is mended to the new fact: a PC starts it through the launcher of the install, the program that a double-click runs (`way_to_start` gives a PC the launcher that
    // stands above the folder of the build, beside `current`, and `start_app` runs it apart from this program), and `open_app` is the Mac's alone. The day that changes again,
    // this fails and names the sentence to mend.
    let open = unix(&read("core/src/control/open.rs"));
    for held in [
        "Start::Launcher(launcher) => run_launcher(&launcher),",
        "return launcher_beside(program, is_file).map(Start::Launcher)",
        "(is_file(&launcher) && is_file(&root.join(POINTER))).then_some(launcher)",
        "crate::os_process::spawn_detached(&mut command)",
        "const COMES_UP: Duration = Duration::from_secs(25);",
    ] {
        assert!(open.contains(held), "src/control/open.rs does not start the window of a PC as the README of release/windows says it does: `{held}` is gone");
    }
    let page = unix(&read("release/windows/README.md"));
    assert!(page.contains("with no window open it starts one through `cursio-launch.exe`") && page.contains("waits up to 25 seconds"), "the README of release/windows does not say how the verb starts a window");
    assert!(!page.contains("it does nothing yet"), "the README of release/windows says again that the verb does nothing when no window is open");
}

/// The address `cursio://` (b2578): the key `Software\Classes\cursio` of this person only, marked as an address, with the launcher as the program of its command and the WHOLE link as the one word after it.
/// A link is what a browser or a tracker hands over, so what is held is that the command is the launcher and one word, and that a link with the characters that a command line treats specially (a space
/// kept as `%20`, `&`, `%`, `=`, `?`) is still that one word to the program that is started.
#[test]
fn the_address_cursio_is_registered_for_this_person_and_hands_the_whole_link_to_the_launcher_as_one_word() {
    const APP: &str = r"C:\Users\Some One\AppData\Local\Programs\Cursio";
    let text = unix(&read(SCRIPT));
    let lines: Vec<Vec<(String, String)>> = section(&text, "Registry").iter().map(|line| line.trim()).filter(|line| !line.is_empty() && !line.starts_with(';')).map(params).collect();
    let key = "Software\\Classes\\cursio";
    let of_the_address: Vec<&Vec<(String, String)>> = lines.iter().filter(|line| param(line, "Subkey").is_some_and(|sub| sub == key || sub.starts_with("Software\\Classes\\cursio\\"))).collect();
    assert_eq!(of_the_address.len(), 4, "the address, its marker, its icon and its command: {of_the_address:?}");
    for line in &of_the_address {
        assert_eq!(param(line, "Root"), Some("HKCU"), "the registry of the person, never the machine's: {line:?}");
        assert_eq!(param(line, "ValueType"), Some("string"), "{line:?}");
    }
    let label = value_of(&lines, key, "");
    assert!(param(label, "ValueData").is_some_and(|data| data.starts_with("URL:")), "{label:?}");
    // MENDED to the new fact: the key is no longer taken whole by its name (`uninsdeletekey`), whoever wrote what is in it. The command is the first row, every row has the Check that is false where another
    // program's command stands, and the uninstaller takes the values that the rows write and the keys that are then empty (`RemoveOwnRegistrations`; `setup_model_foreign_tests` runs it).
    assert!(param(label, "Flags").is_none(), "the key is taken whole by its name at the uninstall: {label:?}");
    assert_eq!(param(of_the_address[0], "Subkey"), Some("Software\\Classes\\cursio\\shell\\open\\command"), "the command is the first row, so that every Check after it reads this setup's own command: {of_the_address:?}");
    assert!(of_the_address.iter().all(|line| param(line, "Check") == Some("AddressMayBeWritten") && param(line, "Flags").is_none()), "{of_the_address:?}");
    // An empty `URL Protocol` is what makes Windows hand a link to the command.
    assert_eq!(param(value_of(&lines, key, "URL Protocol"), "ValueData"), Some(""));
    // The scheme is the one that the program reads, and the icon is the launcher's, whose path is the same for every build.
    assert!(read("core/src/deeplink.rs").contains("pub const SCHEME: &str = \"cursio\";"), "the address that is registered is not the one the program reads");
    assert_eq!(param(value_of(&lines, &format!("{key}\\DefaultIcon"), ""), "ValueData"), Some(format!("\"{{app}}\\{STUB}\"").as_str()));
    let command = param(value_of(&lines, &format!("{key}\\shell\\open\\command"), ""), "ValueData").expect("the command has data");
    for link in [
        "cursio://prompt?text=hello",
        "cursio://prompt?agent=claude&text=a%20b+c",
        "cursio://open?folder=C%3A%5CUsers%5Cme%5CMy%20Project",
        "cursio://review?url=https%3A%2F%2Fgithub.com%2Facme%2Fwidgets%2Fpull%2F7",
    ] {
        let words = words_of(&command.replace("{app}", APP).replace("%1", link));
        assert_eq!(words, [format!("{APP}\\{STUB}"), link.to_string()], "{command}");
    }
}

/// The zip has no shortcut, and says so, and says that it has no setup program yet: a person who unpacks it looks for an entry in the Start menu and for the verb in
/// Explorer, and no release has a setup program, so the read-me must not send them to a file that a release page does not list.
#[test]
fn the_zip_makes_no_shortcut_and_its_read_me_says_so_and_says_that_it_has_no_setup_program_yet() {
    let package = read("release/windows/package.ps1");
    for made in [".lnk", "CreateShortcut", "WScript.Shell", "HKCU:", "New-ItemProperty", "reg add"] {
        assert!(!package.contains(made), "package.ps1 has `{made}`: the zip makes no shortcut and writes no registry, so its read-me says so");
    }
    let note = unix(&read("release/windows/Read me first.txt"));
    for said in ["makes no shortcut", "Start menu", "Open in Cursio", "no setup program yet", STUB, "cursio.cmd"] {
        assert!(note.contains(said), "the read-me of the zip does not say `{said}` of the shortcut that the zip does not make");
    }
    // `cursio.iss` has never been built and no release lists `cursio-VERSION-windows-x64-setup.exe`: a read-me that names that file sends a person to look for it on the page.
    assert!(!note.contains("-setup.exe"), "the read-me of the zip names a setup file, and no release has one: it says that there is no setup program yet");
}

/// The login item (`settings_ui::login_item`) is one value in the person's own `Run` key, which the switch of Settings in Cursio writes and the setup never does, so the uninstaller does not
/// know it: with the folder gone it would ask Windows to start a program that is not there at every sign-in. The uninstaller takes it away, and the note that Settings makes beside it, when it
/// names a program of this folder; the value of another install of the person's is not its to take.
#[test]
fn the_uninstaller_takes_the_login_item_away_when_it_starts_a_program_of_the_folder_and_no_other() {
    let text = unix(&read(SCRIPT));
    let login = unix(&read("src/settings_ui/login_item/run.rs"));
    let keys = [
        ("RUN_KEY", r"Software\Microsoft\Windows\CurrentVersion\Run"),
        ("APPROVED_KEY", r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
    ];
    // The names are the ones of the code that writes the value: a change of either there is a change here.
    for (name, key) in keys {
        assert!(login.contains(&format!("const {name}: &str = r\"{key}\";")), "`{name}` of the login item is not `{key}` any more: the script takes the value of that key away");
    }
    assert!(login.contains("const VALUE: &str = \"Cursio\";"), "the value of the login item is not called `Cursio` any more");
    let body = text.split("procedure RemoveLoginItem;").nth(1).and_then(|rest| rest.split("\nend;\n").next()).expect("the script has `procedure RemoveLoginItem`");
    let looks = body.find(&format!("RegQueryStringValue(HKEY_CURRENT_USER, '{}', 'Cursio'", keys[0].1)).expect("the value is read before it is taken away");
    let folder = body.find("ExpandConstant('{app}')").expect("and compared with the folder that is being removed");
    for (_, key) in keys {
        let delete = body.find(&format!("RegDeleteValue(HKEY_CURRENT_USER, '{key}', 'Cursio')")).unwrap_or_else(|| panic!("the uninstaller does not take the value `Cursio` of `{key}` away"));
        assert!(looks < delete && folder < delete, "the value is read and compared with the folder before anything is taken away: {body}");
    }
    // At the end of the uninstall, where the PATH is taken out.
    let end = text.split("if CurUninstallStep = usPostUninstall then").nth(1).expect("the script has an end of the uninstall");
    assert!(end.contains("RemoveLoginItem;"), "the uninstaller does not call `RemoveLoginItem` at its end");
    // The page that lists what the setup writes says what the uninstaller does with it.
    let setup_md = unix(&read("release/windows/SETUP.md"));
    assert!(setup_md.lines().any(|line| line.contains("RemoveLoginItem") && line.contains("CurrentVersion\\Run")), "release/windows/SETUP.md has no row for what the uninstaller does with the login item");
}