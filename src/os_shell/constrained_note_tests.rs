//! A PowerShell whose language is constrained (a policy of the computer, or a profile that locks the session) may not call methods, so the script of the marks does nothing there: no rows for the
//! commands, no follow of the folder, and nothing said of why. The script says it, in one quiet line (dim and italic, as the other notes of a pane are), as it runs in the pane: it runs once for a
//! pane, so the line is said once, and only a PowerShell is given the script.

use super::*;

/// The words, as the person reads them.
const NOTE: &str = "this PowerShell cannot run Cursio's marks (constrained language): the Thread's command rows and the folder follow stay quiet in this pane";

#[test]
fn the_script_of_the_marks_says_in_one_quiet_line_where_it_cannot_run_and_says_it_only_there() {
    for shell in [r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", "pwsh", r"C:\Program Files\PowerShell\7\PWSH.EXE"] {
        let script = prompt_marks(shell, Some("$P$G")).unwrap_or_else(|| panic!("{shell} is given marks")).args[3].clone();
        // In a PowerShell string an apostrophe is written twice, and the script has no quote of the other kind.
        let written = NOTE.replace('\'', "''");
        assert_eq!(script.matches(&written).count(), 1, "{shell}: the line is in the script once: {script}");
        let at = script.find(&written).unwrap();
        // It follows what the full language does, in the branch that is not the full language, and is no part of a function: a function runs at each prompt, and the line is said once.
        assert!(script[..at].contains("FullLanguage") && script[..at].trim_end().ends_with("} else { Write-Host (([string][char]27) + '[2;3m' + '"), "{shell}: {script}");
        assert!(script[at + written.len()..].starts_with("' + ([string][char]27) + '[0m') }"), "{shell}: {script}");
        assert!(!script[at..].contains("function"), "{shell}: nothing that runs at a prompt says it");
    }
    // A shell that is not PowerShell is given no such line: `cmd` has a prompt, Git Bash and WSL their own script, any other shell nothing.
    for shell in [r"C:\Windows\System32\cmd.exe", "cmd"] {
        assert!(!format!("{:?}", prompt_marks(shell, None)).contains("constrained"), "{shell}");
    }
    for shell in [r"C:\Program Files\Git\usr\bin\bash.exe", r"C:\Windows\System32\wsl.exe", "wsl.exe"] {
        assert!(!format!("{:?}", unix_marks(shell, r"C:\scripts", None)).contains("constrained"), "{shell}");
    }
}
