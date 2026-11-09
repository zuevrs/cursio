//! `release/windows/cursio.iss` makes the installer of one person (t2): it puts the builds where `win_install` keeps them, writes nothing outside the person's profile, and
//! is held here as text because Inno Setup's compiler (`ISCC.exe`) is on no computer that runs these tests: that it compiles is owed to one that has it.

use super::{STUB, read, unix};
use crate::win_install::{CURRENT, EXE, LAUNCHER, PREVIOUS, UNDER_LOCAL, pointer_text};

const SCRIPT: &str = "release/windows/cursio.iss";

/// The lines of one section of the script (`Files` for `[Files]`), up to the next section.
fn section(text: &str, name: &str) -> Vec<String> {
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
    for name in ["Setup", "Files", "Icons", "Tasks", "Run", "Code"] {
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
    // What is written to the registry is the person's own and only the PATH; the machine's registry is only read (Git for Windows says where it is there).
    assert!(!text.contains("[Registry]"), "the PATH is edited by the code, so that its removal is the code's too");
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
    // The icon of the entry names the program of the build, as win_install does. The shortcut and the start of the app after the setup run the
    // stub, which follows `current` and starts the program of that build, and not a program of one build and not the launcher: a double-click on
    // the launcher makes the console of a batch file, which is what the stub is there to spare. A console that is not there needs no `runminimized`.
    assert!(text.contains(&format!("UninstallDisplayIcon={{app}}\\{{#Version}}\\{EXE}")));
    assert!(text.contains(&format!("IconFilename: \"{{app}}\\{{#Version}}\\{EXE}\"")));
    let entries: Vec<String> = ["Icons", "Run"].iter().flat_map(|name| section(&text, name)).filter(|line| line.contains("Filename:")).collect();
    assert_eq!(entries.len(), 2, "the Start menu entry and the start after the setup: {entries:?}");
    for entry in &entries {
        assert!(entry.contains(&format!("Filename: \"{{app}}\\{STUB}\"")), "the entries run the stub: {entry}");
        assert!(!entry.contains("runminimized"), "no console is made for the stub, so there is none to keep in the taskbar: {entry}");
    }
    assert!(!text.contains(&format!("Filename: \"{{app}}\\{LAUNCHER}\"")), "no entry runs the launcher: it is for a terminal");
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
    // The uninstaller takes the folder away whole (the builds that Cursio put there itself are not among what Setup installed), but only a folder called Cursio.
    let delete = text.find("DelTree(ExpandConstant('{app}'), True, True, True)").expect("the uninstaller takes the folder with the builds of the updater away");
    let guard = text.find("CompareText(ExtractFileName(Plain(ExpandConstant('{app}'))), 'Cursio') = 0").expect("only a folder that is called Cursio");
    assert!(guard < delete, "the name is looked at before the folder is taken away");
    // Git for Windows is looked for, and said in words, with the page to get it from.
    assert!(text.contains("function GitIsHere") && text.contains("https://git-scm.com/download/win") && text.contains("SOFTWARE\\GitForWindows"));
}

#[test]
fn a_second_setup_keeps_what_was_current_as_previous_in_the_way_win_install_writes_it() {
    let text = unix(&read(SCRIPT));
    assert!(text.contains(&format!("LoadStringsFromFile(ExpandConstant('{{app}}\\{CURRENT}')")));
    assert!(text.contains(&format!("SaveStringToFile(ExpandConstant('{{app}}\\{PREVIOUS}'), Old + #13#10, False)")), "the build and a line end of Windows, as pointer_text has it");
    assert_eq!(pointer_text("0.1.0-alpha.1").as_deref(), Some("0.1.0-alpha.1\r\n"));
    // It is kept before any file is written (the pointer is still the old one then), and the PATH after (the folder is there).
    let install = text.find("if CurStep = ssInstall then\n    KeepPrevious;").expect("KeepPrevious runs at ssInstall");
    let post = text.find("if CurStep = ssPostInstall then").expect("the PATH and the Git look run at ssPostInstall");
    assert!(install < post);
    // The build that is installed again is not its own predecessor.
    assert!(text.contains("(Old = '{#Version}')"));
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
    assert!(read("src/doctor/windows.rs").contains("Windows 10 version 1809"), "the doctor and the installer name the same floor");
}
