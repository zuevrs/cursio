//! The door of every agent on a PC, one row for each card, read in four cells: how its program is found, the line that a pane types for it into each of the four shells of a PC, where its own folder is
//! against where Cursio looks for it, and what a person is shown to get it and to update it. Every folder is made in a folder of the test's own and every variable is handed in, so that no row depends on
//! the PC that runs it: the account has a space in the name of its profile, and `%APPDATA%` and `%LOCALAPPDATA%` are folders that are not under it (an administrator moved them). The rows are printed
//! as they are read (`--nocapture`), and a row that is wrong is noted and the table goes on, so that the table is read whole and each wrong row is told at the end. What only a real agent can show
//! (where it really keeps its own folder, what its installer really leaves) is not judged here.

use super::*;
use crate::os_shell::start_line_for;
use crate::vendors::VendorId;
#[cfg(windows)]
use crate::vendors::VendorSpec;

/// The four shells that a pane of a PC may be: the name that a person calls each by, and the program that starts it.
const SHELLS: [(&str, &str); 4] = [
    ("PowerShell 7", r"C:\Program Files\PowerShell\7\pwsh.exe"),
    ("Windows PowerShell", r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"),
    ("cmd", r"C:\Windows\System32\cmd.exe"),
    ("Git Bash", r"C:\Program Files\Git\bin\bash.exe"),
];

/// The words of a line that a Unix shell reads and Windows PowerShell and `cmd` do not (`curl` and `brew` stand where a PC has another program or none).
const UNIX_ONLY: [&str; 8] = ["| bash", "| sh", "brew ", "sudo ", "$(", "~/", "$HOME", "chmod "];

/// Notes a row that is wrong and goes on, so that the table is printed whole before the test fails: a card that is wrong is a line of the table to read, and the cards after it are not hidden behind it.
fn wrong_unless(wrong: &mut Vec<String>, ok: bool, what: impl FnOnce() -> String) {
    if !ok {
        wrong.push(what());
    }
}

/// An account of a PC in a folder of the test's own: a space in the name of the profile, and the two folders of app data apart from it.
#[cfg(windows)]
struct Account {
    _folder: crate::testkit::scratch::Scratch,
    home: PathBuf,
    roaming: PathBuf,
    local: PathBuf,
    /// The one folder that the PATH of the process names.
    bin: PathBuf,
}

#[cfg(windows)]
impl Account {
    fn new(name: &str) -> Account {
        let folder = crate::testkit::scratch::Scratch::new(name);
        let base = folder.create().to_path_buf();
        let (home, roaming, local, bin) = (base.join("Users").join("Ann Lee"), base.join("Roaming Data"), base.join("Local Data"), base.join("Program Files").join("Tools"));
        for dir in [&home, &roaming, &local, &bin] {
            std::fs::create_dir_all(dir).unwrap();
        }
        Account { _folder: folder, home, roaming, local, bin }
    }

    /// The places that Cursio looks in for a process of this account: what `search_dirs` makes of its PATH, its profile and its two folders of app data.
    fn dirs(&self) -> Vec<PathBuf> {
        let path = std::env::join_paths([&self.bin]).unwrap();
        let none = |_: &str| -> Option<std::ffi::OsString> { None };
        let mut dirs = places_for(Some(path.as_os_str()), Some(self.home.as_path()), &none, &[]);
        let cards: Vec<&VendorSpec> = VendorId::ALL.iter().map(|id| id.spec()).collect();
        add_new(&mut dirs, windows_dirs(Some(self.home.as_path()), &self.roaming, &self.local, &cards));
        dirs
    }

    /// Where a folder that a card writes (`AppData\Local\cursor-agent`, `.local\bin`) is on this account: below the folder that the variable names where the card writes it below one of the two.
    fn folder_of(&self, rel: &str) -> PathBuf {
        match (rel.strip_prefix("AppData\\Local\\"), rel.strip_prefix("AppData\\Roaming\\")) {
            (Some(inside), _) => crate::vendors::windows::under(&self.local, inside),
            (_, Some(inside)) => crate::vendors::windows::under(&self.roaming, inside),
            _ => crate::vendors::windows::under(&self.home, rel),
        }
    }
}

/// Cell 1, FOUND: each door that a PC has for a program, tried for each card by the bare name of its program: an `.exe` in a folder of the PATH, an npm shim (a `.cmd` with a `.ps1` and a script with no ending
/// beside it) in npm's own folder under `%APPDATA%`, an `.exe` in each folder that the card itself names, and a `.ps1` alone, which no one starts by a name. The way that is found is spelt with `\` in
/// every place, as a PC shows it and types it.
#[cfg(windows)]
#[test]
fn every_card_s_program_is_found_through_each_door_of_a_pc_with_its_app_data_folders_moved_and_a_ps1_alone_is_none() {
    let account = Account::new("doors-found");
    let dirs = account.dirs();
    let (mut rows, mut wrong) = (Vec::new(), Vec::new());
    for id in VendorId::ALL {
        let spec = id.spec();
        let program = spec.tui_binary;
        let mut doors: Vec<(String, PathBuf, Vec<String>)> = vec![
            ("PATH".to_string(), account.bin.clone(), vec![format!("{program}.exe")]),
            ("npm".to_string(), account.roaming.join("npm"), vec![format!("{program}.cmd"), format!("{program}.ps1"), program.to_string()]),
        ];
        for rel in spec.windows.program_dirs {
            doors.push((format!("card: {rel}"), account.folder_of(rel), vec![format!("{program}.exe")]));
        }
        for (door, folder, files) in doors {
            std::fs::create_dir_all(&folder).unwrap();
            for file in &files {
                std::fs::write(folder.join(file), "").unwrap();
            }
            let found = find(program, &dirs);
            let wanted = Some(folder.join(&files[0]));
            wrong_unless(&mut wrong, found == wanted, || format!("{id:?} through {door}: found {found:?}, wanted {wanted:?}"));
            let shown = found.as_ref().map_or("NOT FOUND".to_string(), |file| file.display().to_string());
            wrong_unless(&mut wrong, !shown.contains('/'), || format!("{id:?} through {door}: found as {shown}, which has a `/` in it where a PC writes `\\`"));
            rows.push(format!("{:<12} {door:<44} {shown}", spec.key));
            for file in &files {
                std::fs::remove_file(folder.join(file)).unwrap();
            }
        }
        let npm = account.roaming.join("npm");
        std::fs::create_dir_all(&npm).unwrap();
        std::fs::write(npm.join(format!("{program}.ps1")), "").unwrap();
        let alone = find(program, &dirs);
        wrong_unless(&mut wrong, alone.is_none(), || format!("{id:?}: a .ps1 alone is no program that the system starts by its name, and it was found as {alone:?}"));
        std::fs::remove_file(npm.join(format!("{program}.ps1"))).unwrap();
    }
    println!("FOUND\n{}", rows.join("\n"));
    assert!(wrong.is_empty(), "wrong rows of FOUND:\n{}", wrong.join("\n"));
}

/// Cell 2, TYPED: the line that a pane types to start a card's program, in each of the four shells, for the three forms that a program has: an npm shim, an `.exe`, and the way to an `.exe` that has a space and
/// a `\` in it. PowerShell takes `name.ps1` before `name.cmd` and a PC that allows no scripts refuses it, so a shim is run through `cmd`; a way that begins in quotes is no command to PowerShell without `&`; a Git
/// Bash runs a file by the name it has and adds no ending; `cmd` reads each as it is. The program is found by `found`, which is what the folders of the account say.
#[test]
fn the_line_typed_for_each_card_is_spelt_for_each_shell_of_a_pc() {
    let shim = |name: &str| Some(PathBuf::from(format!(r"C:\Users\Ann Lee\AppData\Roaming\npm\{name}.cmd")));
    let exe = |name: &str| Some(PathBuf::from(format!(r"C:\Users\Ann Lee\.local\bin\{name}.exe")));
    let (mut rows, mut wrong) = (Vec::new(), Vec::new());
    for id in VendorId::ALL {
        let spec = id.spec();
        let program = spec.tui_binary;
        let way = format!(r#""C:\Users\Ann Lee\.local\bin\{program}.exe" --resume 1"#);
        for (name, place) in SHELLS {
            let shell = Path::new(place);
            let powershell = crate::os_shell::dialect_of(shell) == crate::os_shell::Dialect::PowerShell;
            let git_bash = name == "Git Bash";
            let shimmed = start_line_for(shell, program, shim);
            let wanted = if powershell {
                format!("cmd /c {program}")
            } else if git_bash {
                format!("{program}.cmd")
            } else {
                program.to_string()
            };
            wrong_unless(&mut wrong, shimmed == wanted, || format!("{id:?} in {name}: a shim of npm is typed `{shimmed}`, wanted `{wanted}`"));
            let plain = start_line_for(shell, program, exe);
            wrong_unless(&mut wrong, plain == program, || format!("{id:?} in {name}: an .exe is typed `{plain}`, wanted `{program}`"));
            let missing = start_line_for(shell, program, |_: &str| None);
            wrong_unless(&mut wrong, missing == program, || format!("{id:?} in {name}: a program that is not found is typed `{missing}`, wanted `{program}`"));
            let spelt = start_line_for(shell, &way, exe);
            let wanted = if powershell { format!("& {way}") } else { way.clone() };
            wrong_unless(&mut wrong, spelt == wanted, || format!("{id:?} in {name}: a way with a space and a backslash is typed `{spelt}`, wanted `{wanted}`"));
            rows.push(format!("{:<12} {name:<20} shim: {shimmed:<26} way: {spelt}", spec.key));
        }
    }
    println!("TYPED\n{}", rows.join("\n"));
    assert!(wrong.is_empty(), "wrong rows of TYPED:\n{}", wrong.join("\n"));
}

/// Cell 3, SETTINGS: where Cursio looks for the folder of each card on an account, and what the card says of where the agent keeps it on a PC. The folder is the one the card's variable names where it is set
/// (`home_given`), else the card's `default_home_rel` below the profile with the separator of the system, whatever else the account has moved. A card that names its folder on a PC below `AppData\Roaming`
/// (Devin's, `%APPDATA%\devin`) keeps it in the folder that `%APPDATA%` names, which is not under the profile where an administrator moved it: the row says where each is.
#[test]
fn where_cursio_looks_for_the_folder_of_each_card_is_below_the_profile_whatever_the_account_has_moved() {
    let (home, roaming) = if cfg!(windows) { (Path::new(r"C:\Users\Ann Lee"), Path::new(r"D:\Roaming Data")) } else { (Path::new("/home/ann lee"), Path::new("/data/roaming data")) };
    let (mut rows, mut wrong) = (Vec::new(), Vec::new());
    for id in VendorId::ALL {
        let spec = id.spec();
        let looks = spec.home_given(|_: &str| None, Some(home.to_path_buf()));
        wrong_unless(&mut wrong, looks.starts_with(home) && looks != home, || format!("{id:?}: Cursio looks in {}, which is no folder below the profile", looks.display()));
        let own = spec.default_home_in(home);
        wrong_unless(&mut wrong, looks == own, || format!("{id:?}: with no variable set Cursio looks in {}, and the card's own folder is {}", looks.display(), own.display()));
        let kept = spec.windows.places.iter().find_map(|place| place.strip_prefix("AppData\\Roaming\\")).map(|inside| crate::vendors::windows::under(roaming, inside));
        let says = match kept {
            Some(kept) if !kept.starts_with(home) => format!("the agent keeps it in {} where %APPDATA% is moved", kept.display()),
            Some(_) => "under the profile".to_string(),
            None if spec.windows.places.is_empty() => "owed: no page says where a real agent keeps it on a PC".to_string(),
            None => "under the profile".to_string(),
        };
        rows.push(format!("{:<12} Cursio looks in {:<44} {says}", spec.key, looks.display()));
    }
    println!("SETTINGS\n{}", rows.join("\n"));
    assert!(wrong.is_empty(), "wrong rows of SETTINGS:\n{}", wrong.join("\n"));
}

/// Cell 4, WORDS: what a PC is shown to get an agent whose program is not there, to update it, and to mend a version that is known to be bad: the lines of the card for Windows (`install_for`), its `update_line` and
/// the `fix_line` of its bad windows, each as it is typed into Windows PowerShell 5.1 and into `cmd`: no `&&` is left for the first (it has none), no `$(...)` for the second, and no word that only a Unix shell has
/// is in any line or in the words that stand in the place of a line.
#[test]
fn what_a_pc_is_shown_to_get_an_agent_and_to_update_it_runs_in_the_shells_of_a_pc() {
    let power5 = Path::new(SHELLS[1].1);
    let cmd = Path::new(SHELLS[2].1);
    let (mut rows, mut wrong) = (Vec::new(), Vec::new());
    for id in VendorId::ALL {
        let spec = id.spec();
        let mut lines: Vec<(&str, String)> = crate::vendors::windows::install_for(spec, true).iter().map(|way| ("install", way.line.to_string())).collect();
        lines.extend(spec.update_line.map(|line| ("update", line.to_string())));
        lines.extend(spec.known_bad.iter().filter(|bad| !bad.fix_line.is_empty()).map(|bad| ("fix", bad.fix_line.to_string())));
        for (what, line) in &lines {
            for word in UNIX_ONLY {
                wrong_unless(&mut wrong, !line.contains(word), || format!("{id:?}: the {what} line `{line}` has `{word}`, which only a Unix shell reads"));
            }
            let power = start_line_for(power5, line, |_: &str| None);
            wrong_unless(&mut wrong, !power.contains(" && "), || format!("{id:?}: the {what} line typed into Windows PowerShell 5.1 is `{power}`"));
            let typed = start_line_for(cmd, line, |_: &str| None);
            wrong_unless(&mut wrong, !typed.contains("$("), || format!("{id:?}: the {what} line typed into cmd is `{typed}`"));
            rows.push(format!("{:<12} {what:<8} {line}", spec.key));
        }
        if let Some(words) = spec.windows.words_when(false) {
            for word in UNIX_ONLY {
                wrong_unless(&mut wrong, !words.contains(word), || format!("{id:?}: the words that stand in the place of a line have `{word}`: {words}"));
            }
            rows.push(format!("{:<12} {:<8} {words}", spec.key, "words"));
        }
        if lines.is_empty() && spec.windows.words_when(false).is_none() {
            rows.push(format!("{:<12} {:<8} nothing: the homepage is where a person is sent", spec.key, "words"));
        }
    }
    println!("WORDS\n{}", rows.join("\n"));
    assert!(wrong.is_empty(), "wrong rows of WORDS:\n{}", wrong.join("\n"));
}
