//! The history of PowerShell, which PSReadLine keeps in `ConsoleHost_history.txt`: where that file is on a PC (under `%APPDATA%`, with no `HOME`
//! in the environment) and on a Unix, what is read of it, and what is done with a command of more than one line. Every file here is a stand-in in a
//! folder of the test: nothing reads the history of the person who runs it.

use super::*;
use std::collections::HashMap;
use std::ffi::OsString;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-history-ps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| text.to_string()).collect()
}

fn powershell_file(base: &Path) -> PathBuf {
    base.join("Microsoft").join("Windows").join("PowerShell").join("PSReadLine").join("ConsoleHost_history.txt")
}

#[test]
fn powershell_is_known_by_its_name() {
    for program in ["pwsh", "powershell", "-pwsh", "/usr/local/bin/pwsh", "  pwsh  "] {
        assert_eq!(Kind::of(program), Some(Kind::PowerShell), "{program}");
    }
    assert_eq!(Kind::PowerShell.name(), "powershell");
    // What is not a shell with a file that is read is still not one.
    for program in ["cmd", "nu", "powershell_ise", ""] {
        assert_eq!(Kind::of(program), None, "{program}");
    }
}

#[cfg(windows)]
#[test]
fn on_windows_both_powershells_are_known_by_the_place_of_the_program() {
    assert_eq!(Kind::of(r"C:\Program Files\PowerShell\7\pwsh.exe"), Some(Kind::PowerShell));
    assert_eq!(Kind::of(r"C:\WINDOWS\System32\WindowsPowerShell\v1.0\powershell.exe"), Some(Kind::PowerShell));
    assert_eq!(Kind::of("C:/Program Files/PowerShell/7/pwsh.exe"), Some(Kind::PowerShell));
}

#[test]
fn on_a_pc_the_file_is_under_appdata_and_no_home_is_needed() {
    let appdata = PathBuf::from("roaming");
    let pc = Env { appdata: Some(appdata.clone()), ..Env::default() };
    assert_eq!(file_for(Kind::PowerShell, &pc), Some(powershell_file(&appdata)));
    // With a home as well it is still there, and not under the home.
    let with_home = Env { home: Some(PathBuf::from("me")), ..pc.clone() };
    assert_eq!(file_for(Kind::PowerShell, &with_home), Some(powershell_file(&appdata)));
    assert_eq!(locate(Kind::PowerShell, &with_home, ""), Some((powershell_file(&appdata), Origin::Usual)));
}

#[test]
fn on_a_unix_the_file_is_under_the_data_folder_as_powershell_7_keeps_it() {
    let unix = Env { home: Some(PathBuf::from("me")), ..Env::default() };
    let kept = |base: &Path| base.join("powershell").join("PSReadLine").join("ConsoleHost_history.txt");
    assert_eq!(file_for(Kind::PowerShell, &unix), Some(kept(&PathBuf::from("me").join(".local").join("share"))));
    let moved = Env { data_home: Some(PathBuf::from("data")), ..unix };
    assert_eq!(file_for(Kind::PowerShell, &moved), Some(kept(Path::new("data"))));
    // Nothing to go by, nowhere to look.
    assert_eq!(file_for(Kind::PowerShell, &Env::default()), None);
}

#[test]
fn no_startup_file_is_believed_for_powershell() {
    // `Set-PSReadLineOption -HistorySavePath` is a line of a profile, which is a program: it is not read.
    let pc = Env { home: Some(PathBuf::from("me")), appdata: Some(PathBuf::from("roaming")), ..Env::default() };
    assert_eq!(declared(Kind::PowerShell, &pc), None);
}

#[test]
fn the_environment_says_the_home_the_folder_for_appdata_and_nothing_empty() {
    let vars: HashMap<&str, &str> = [("APPDATA", "roaming"), ("XDG_DATA_HOME", "data"), ("ZDOTDIR", "")].into();
    let var = |name: &str| vars.get(name).map(OsString::from);
    let env = Env::read(&var, Some(OsString::from("me")));
    assert_eq!(env.home, Some(PathBuf::from("me")));
    assert_eq!(env.appdata, Some(PathBuf::from("roaming")));
    assert_eq!(env.data_home, Some(PathBuf::from("data")));
    assert_eq!(env.zdotdir, None, "an empty variable is no folder");
    assert_eq!(Env::read(&var, Some(OsString::new())).home, None);
    assert_eq!(Env::read(&|_| None, None), Env::default());
}

#[test]
fn a_command_of_several_lines_is_left_out_whole_and_the_others_are_read_as_they_are() {
    // What PSReadLine writes: one command to a line, and a backtick at the end of each line of a command that has more but the last. The file
    // may begin with a mark of its encoding and has the line ends of Windows.
    let file = "\u{feff}Get-Date\r\n\
                Get-ChildItem `\r\n  -Recurse `\r\n  -Force\r\n\
                Set-Location 'C:\\Users\\me'\r\n\
                \r\n\
                Write-Host \"a ` b\"\r\n\
                git commit -m `\r\n  'two lines'\r\n\
                whoami\r\n\
                Write-Host `\r\n";
    assert_eq!(
        parse(Kind::PowerShell, file.as_bytes()),
        strings(&["Get-Date", "Set-Location 'C:\\Users\\me'", "Write-Host \"a ` b\"", "whoami"]),
        "a command that goes on in the next line is left out with all its lines, and so is one whose end is not there"
    );
    // The line ends of a Unix, and no mark.
    assert_eq!(parse(Kind::PowerShell, b"ls\nGet-Content a `\n  b\npwd\n"), strings(&["ls", "pwd"]));
}

#[test]
fn a_file_of_powershell_is_read_latest_first_with_each_command_once() {
    let dir = temp("load");
    let path = powershell_file(&dir);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "one\r\ntwo\r\nGet-Item `\r\n  x\r\none\r\n").unwrap();
    let pc = Env { appdata: Some(dir.clone()), ..Env::default() };
    let (found, _) = locate(Kind::PowerShell, &pc, "").unwrap();
    assert_eq!(found, path);
    assert_eq!(load(Kind::PowerShell, &found).unwrap(), strings(&["one", "two"]));
    let _ = std::fs::remove_dir_all(dir);
}
