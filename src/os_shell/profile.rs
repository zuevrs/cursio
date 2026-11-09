//! What a person calls the program that a pane runs, and the title that a console gives it before it has said one.
//!
//! A program that runs on a pseudo-console has, until it sets a title of its own, the PATH of its program for the console's title
//! (`C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe`): the console has no other word for it, and Windows Terminal puts the name of
//! the profile there instead. The tab, the head of a pane and the title of the window read the pane's title, so they read a path where a name
//! belongs. This file tells a title that is only such a path from one that a program set, and has the name for the programs that people run
//! as their shell, folded by case and by `.exe` as a Windows path is read (`program_name`), so that the table can be tried on any system.

use super::program_name;

/// The program that `title` is the path of, when the title is nothing but that: an absolute path of Windows (a drive, or `\\` for a share), with
/// no break of a line or other control in it, that ends in the name of a program (`.exe`, `.cmd` or `.bat`), with or without the quotes that a
/// command line wraps one in. Nothing for words, a folder, or a path that a program put words after (`... cmd.exe - python x.py`).
pub(crate) fn program_in(title: &str) -> Option<&str> {
    let text = title.trim();
    let text = text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(text);
    if text.chars().any(char::is_control) {
        return None;
    }
    let bytes = text.as_bytes();
    let on_a_drive = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    if !on_a_drive && !text.starts_with("\\\\") {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let is_program = [".exe", ".cmd", ".bat"].iter().any(|ending| lower.ends_with(ending));
    // A name before the ending: `C:\.exe` is no program.
    let name = text.rsplit(['\\', '/']).next().unwrap_or(text);
    (is_program && name.len() > 4).then_some(text)
}

/// The name of a program that `program` (a path, or a name) is, where people know it by one: what Windows Terminal calls the profile of the same
/// program. The case and the `.exe` do not matter.
pub(crate) fn profile_name(program: &str) -> Option<String> {
    let stem = program_name(program);
    let name = match stem.as_str() {
        "powershell" => "Windows PowerShell".to_string(),
        "pwsh" => "PowerShell".to_string(),
        "cmd" => "Command Prompt".to_string(),
        "git-bash" => "Git Bash".to_string(),
        "wsl" => "WSL".to_string(),
        "bash" => bash_name(program).to_string(),
        "debian" => "Debian".to_string(),
        "kali" | "kali-linux" => "Kali Linux".to_string(),
        other => ubuntu_name(other)?,
    };
    Some(name)
}

/// Which bash a `bash.exe` is, by where it stands: the one in a folder named Git is Git Bash, the one in the system folder is the launcher of the
/// Windows Subsystem for Linux, and any other (MSYS2, a copy) is a bash.
fn bash_name(program: &str) -> &'static str {
    let lower = program.to_ascii_lowercase();
    let folders: Vec<&str> = lower.split(['\\', '/']).collect();
    if folders.iter().any(|folder| *folder == "git") {
        "Git Bash"
    } else if folders.iter().any(|folder| matches!(*folder, "system32" | "sysnative")) {
        "WSL"
    } else {
        "Bash"
    }
}

/// The launcher that the Store puts in for an Ubuntu: `ubuntu` is Ubuntu and `ubuntu2204` is Ubuntu 22.04 (year and month of the release).
fn ubuntu_name(stem: &str) -> Option<String> {
    let release = stem.strip_prefix("ubuntu")?;
    if release.is_empty() {
        return Some("Ubuntu".to_string());
    }
    let digits = release.len() == 4 && release.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| format!("Ubuntu {}.{}", &release[..2], &release[2..]))
}

/// A pane's title cut in two: the words that a program set (kept where they are), and, when the title was only the path of a program, the name of
/// that program where it has one (none for a program that people do not know by a name: the pane is then called by what runs in it, or by its
/// folder, as it is on any system). A title that is a path is no word that a program said, so it is never in the first place.
pub(crate) fn split_title(title: Option<&str>) -> (Option<&str>, Option<String>) {
    match title.and_then(program_in) {
        Some(path) => (None, profile_name(path)),
        None => (title, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_programs_people_run_as_a_shell_have_the_names_of_windows_terminals_profiles_whatever_the_case_and_the_ending() {
        let table = [
            (r"C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe", "Windows PowerShell"),
            (r"C:\WINDOWS\SYSTEM32\WINDOWSPOWERSHELL\V1.0\POWERSHELL.EXE", "Windows PowerShell"),
            ("powershell", "Windows PowerShell"),
            (r"C:\Program Files\PowerShell\7\pwsh.exe", "PowerShell"),
            ("pwsh", "PowerShell"),
            (r"C:\Windows\System32\cmd.exe", "Command Prompt"),
            ("CMD.EXE", "Command Prompt"),
            ("cmd", "Command Prompt"),
            (r"C:\Program Files\Git\bin\bash.exe", "Git Bash"),
            (r"C:\Program Files\Git\usr\bin\bash.exe", "Git Bash"),
            ("C:/Program Files/Git/bin/bash.exe", "Git Bash"),
            (r"C:\Program Files\Git\git-bash.exe", "Git Bash"),
            (r"C:\Windows\System32\bash.exe", "WSL"),
            (r"C:\msys64\usr\bin\bash.exe", "Bash"),
            (r"C:\Windows\System32\wsl.exe", "WSL"),
            ("ubuntu.exe", "Ubuntu"),
            ("Ubuntu2204.exe", "Ubuntu 22.04"),
            ("ubuntu1804", "Ubuntu 18.04"),
            ("debian.exe", "Debian"),
            ("kali.exe", "Kali Linux"),
        ];
        for (program, name) in table {
            assert_eq!(profile_name(program).as_deref(), Some(name), "{program}");
        }
        // A program that people do not know by a name has none, and neither has a name that only begins like one.
        for unknown in [r"C:\tools\mytool.exe", "claude", "ubuntu22", "ubuntux", "ubuntu22040", "bashful", "powershellx", ""] {
            assert_eq!(profile_name(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn a_title_that_is_only_the_path_of_a_program_is_the_one_the_console_made_and_no_word_of_the_program() {
        for path in [
            r"C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            r"C:\Program Files\Git\bin\bash.exe",
            "c:/windows/system32/cmd.exe",
            r"\\server\share\tools\shell.exe",
            r"C:\tools\run.cmd",
            r"C:\tools\run.BAT",
        ] {
            assert_eq!(program_in(path), Some(path), "{path}");
        }
        // The quotes of a command line, and the blanks round the title, are not part of the path.
        assert_eq!(program_in(r#"  "C:\Program Files\PowerShell\7\pwsh.exe"  "#), Some(r"C:\Program Files\PowerShell\7\pwsh.exe"));
        // Words are words: a program set them, or put them after its own path.
        for words in [
            "Windows PowerShell",
            "cmd.exe",
            r"C:\Users\RZuev",
            r"C:\Users\RZuev\project",
            r"C:\windows\System32\cmd.exe - python build.py",
            "MINGW64:/c/Users/RZuev",
            "vim README.md",
            r"relative\path\tool.exe",
            r"C:\.exe",
            r"C:\tools\run.exe\nrm -rf /",
            "C:\\tools\\run.exe\nrm -rf /",
            "",
            "   ",
        ] {
            assert_eq!(program_in(words), None, "{words:?}");
        }
    }

    #[test]
    fn a_pane_called_by_a_path_is_called_by_the_name_of_its_program_and_one_called_by_words_keeps_them() {
        let powershell = r"C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        assert_eq!(split_title(Some(powershell)), (None, Some("Windows PowerShell".to_string())));
        assert_eq!(split_title(Some(r"C:\Windows\System32\cmd.exe")), (None, Some("Command Prompt".to_string())));
        // What a program said stays what it said, and no name is made up beside it.
        assert_eq!(split_title(Some("\u{2733} Fix the login form")), (Some("\u{2733} Fix the login form"), None));
        assert_eq!(split_title(Some("MINGW64:/c/Users/RZuev")), (Some("MINGW64:/c/Users/RZuev"), None));
        // A path of a program with no name that people know it by is no word either: the pane is called by what runs in it or by its folder.
        assert_eq!(split_title(Some(r"C:\tools\mytool.exe")), (None, None));
        assert_eq!(split_title(None), (None, None));
    }
}
