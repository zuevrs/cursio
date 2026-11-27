//! The line of a setup (the project's own, `worktree_made_command` and `worktree_removed_command`) as the shell that runs it reads it. Where its program is a shim of npm (`npm install`:
//! a `.cmd` with a `.ps1` beside it), PowerShell takes the script and a computer that has not allowed scripts, which is how Windows has it, refuses to run it: the line goes through
//! `cmd /c` there, as the line of an agent does (`os_shell::through_cmd_for`). Every shell is tried on every system.

use super::*;
use crate::os_shell::{PowerShell, Typed as _};

const PWSH: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";
const WINDOWS_POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const GIT_BASH: &str = r"C:\Program Files\Git\usr\bin\bash.exe";

/// A computer where Node put npm, npx and pnpm (each a `.cmd` shim, with a `.ps1` beside it), cargo is an `.exe`, and a tool that only has a shim has no script with no ending beside
/// it: what `agents::find` says of a bare name.
fn found(name: &str) -> Option<PathBuf> {
    match name {
        "npm" | "npx" | "pnpm" => Some(PathBuf::from(format!(r"C:\Program Files\nodejs\{name}.cmd"))),
        "cargo" => Some(PathBuf::from(r"C:\Users\a\.cargo\bin\cargo.exe")),
        "setup-tool" => Some(PathBuf::from(r"C:\Users\a\AppData\Roaming\npm\setup-tool.cmd")),
        _ => None,
    }
}

#[test]
fn a_setup_whose_program_is_a_shim_of_npm_is_read_through_cmd_by_powershell_and_every_other_line_is_as_it_was() {
    for shell in [PWSH, WINDOWS_POWERSHELL] {
        let go = |command: &str| setup_line_with(Path::new(shell), command, found);
        assert_eq!(go("npm install"), "cmd /c npm install", "{shell}");
        assert_eq!(go("pnpm i --frozen-lockfile"), "cmd /c pnpm i --frozen-lockfile", "{shell}");
        assert_eq!(go("npx prisma generate\r\n"), "cmd /c npx prisma generate\r\n", "{shell}: what ends the line stays");
        // Commands that `&&` joins are each read, as a line that starts an agent is.
        assert_eq!(go("npm install && npm run build"), PowerShell.and_then("cmd /c npm install", "cmd /c npm run build"), "{shell}");
        // As it was: a program that is an `.exe`, one that is not found, a way, a script of PowerShell, more than one command, a pipe.
        for command in ["cargo fetch", "make setup", ".\\setup.ps1", "C:\\tools\\setup.cmd", "npm install; npm test", "npm ls | more", "cd web; npm install"] {
            assert_eq!(go(command), command, "{shell}: {command:?}");
        }
        // A line that begins in quotes is a string to PowerShell, and the call operator makes it the command it was written as.
        assert_eq!(go("\"C:\\Program Files\\Git\\bin\\bash.exe\" setup.sh"), "& \"C:\\Program Files\\Git\\bin\\bash.exe\" setup.sh", "{shell}");
    }
    // `cmd` reads a bare name as it is, and so does any shell that reads as a POSIX one does but a Git Bash, which finds no `.cmd` by the bare name.
    for shell in [CMD, "/bin/sh", "/bin/zsh", "bash"] {
        for command in ["npm install", "setup-tool --x", "npm install && npm run build"] {
            assert_eq!(setup_line_with(Path::new(shell), command, found), command, "{shell}: {command:?}");
        }
    }
    assert_eq!(setup_line_with(Path::new(GIT_BASH), "setup-tool --x", found), "setup-tool.cmd --x");
    assert_eq!(setup_line_with(Path::new(GIT_BASH), "cargo fetch", found), "cargo fetch");
}

/// The setup of a task run by the real Windows PowerShell, with a program that is a `.cmd`: the shim is in the folder that the setup runs in, which `cmd` looks in before the PATH and
/// PowerShell does not look in at all, and a copy is where the lookup of the test finds it. It is what the line is made of (`cmd /c`) that lets it run.
#[cfg(windows)]
#[test]
fn on_windows_a_setup_that_is_a_shim_is_run_by_powershell_through_cmd() {
    let dir = crate::testkit::scratch::Scratch::new("setup shim real");
    dir.create();
    let (top, new) = (dir.join("top"), dir.join("new"));
    fs::create_dir_all(&top).unwrap();
    fs::create_dir_all(&new).unwrap();
    let first = crate::testkit::programs_first::with(&["setupshimnpm"]);
    for place in [first.folder().to_path_buf(), new.clone()] {
        crate::testkit::stage_windows::batch(&place, "setupshimnpm", "echo ran %* > ran.txt");
    }
    let powershell = crate::testkit::stage_windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");
    let flags = crate::os_shell::command_args(&powershell);
    let done = run_setup(&powershell, &flags, &new, &top, "t", "setupshimnpm install", crate::testkit::slack_for(Duration::from_secs(60)), &Stop::default());
    let Setup::Done { log, .. } = done else { panic!("{done:?}") };
    let said = fs::read_to_string(new.join("ran.txt")).unwrap_or_else(|error| panic!("the shim did not run ({error}): {}", fs::read_to_string(&log).unwrap_or_default()));
    assert!(said.contains("ran install"), "{said:?}");
}
