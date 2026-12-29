//! Shell integration: how a shell in a pane is made to say where its prompts and its commands' output are.
//!
//! Terminals that have command blocks (iTerm2, kitty, WezTerm, Ghostty, Warp) do not ask the person to edit their shell's
//! files: they start the shell with a startup file of their own that reads the person's, and that adds a few hooks. So does
//! this. The scripts (`assets/shell`) are written to Cursio's state folder when the first shell is started, in a folder named
//! after what is in them (a newer Cursio writes beside the old one, and a shell that is already up goes on reading the one
//! it began with), and what a shell is started with is worked out by `plan`: nothing but environment variables and, for
//! bash, one argument. A shell that is not zsh, bash or fish, or a person who has switched it off
//! (`terminal.shell_integration`), gets the shell as it always was. On Windows PowerShell and `cmd` are given their marks by what they are started
//! with (`os_shell::prompt_marks`), which writes no file; Git Bash and the bash of a WSL distribution read the bash script of the Mac's route, from
//! the same folder, and are told where it is by what they are started with (`os_shell::unix_marks`).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The scripts, by where they are under the folder they are written to.
const FILES: &[(&str, &str)] = &[
    ("zsh/.zshenv", include_str!("../../assets/shell/zsh/.zshenv")),
    ("zsh/cursio-integration.zsh", include_str!("../../assets/shell/zsh/cursio-integration.zsh")),
    ("bash/cursio.bash", include_str!("../../assets/shell/bash/cursio.bash")),
    (
        "fish/fish/vendor_conf.d/cursio-shell-integration.fish",
        include_str!("../../assets/shell/fish/fish/vendor_conf.d/cursio-shell-integration.fish"),
    ),
];

/// The shells that are covered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Zsh,
    Bash,
    Fish,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Zsh, Kind::Bash, Kind::Fish];

    /// The shell that a path, or a name (`-zsh`, as a login shell is called), is. On Windows none is: PowerShell and `cmd` have no scripts here, and
    /// Git Bash and WSL are known by `os_shell::unix_shell`, so a shell there is not one of these, whatever its path.
    pub fn of(shell: &str) -> Option<Kind> {
        #[cfg(windows)]
        {
            let _ = shell;
            None
        }
        #[cfg(not(windows))]
        {
            match shell.rsplit('/').next()?.trim_start_matches('-') {
                "zsh" => Some(Kind::Zsh),
                "bash" => Some(Kind::Bash),
                "fish" => Some(Kind::Fish),
                _ => None,
            }
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Zsh => "zsh",
            Kind::Bash => "bash",
            Kind::Fish => "fish",
        }
    }
}

/// What a shell is started with, besides what it always is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub env: Vec<(String, String)>,
    pub args: Vec<String>,
    /// The shell is not started as a login shell (a leading dash in the name it is started under), as it is otherwise: bash
    /// reads the `--rcfile` it is given only when it is not one, and the file does what a login shell does.
    pub not_login: bool,
}

/// What to start `shell` with, for the scripts that are in `dir`. `user` reads the person's own environment, which is put
/// back for them by the script (zsh's `ZDOTDIR`) or kept in front of (fish's `XDG_DATA_DIRS`).
pub fn plan(shell: &str, enabled: bool, dir: &Path, user: &dyn Fn(&str) -> Option<String>) -> Plan {
    let Some(kind) = Kind::of(shell).filter(|_| enabled) else {
        return Plan::default();
    };
    let at = |rest: &str| dir.join(rest).to_string_lossy().into_owned();
    let mut plan = Plan { env: vec![("CURSIO_SHELL_INTEGRATION_DIR".into(), at(""))], args: Vec::new(), not_login: false };
    match kind {
        // zsh looks for its files where ZDOTDIR says: the first of them, `.zshenv`, is ours, and puts it back.
        Kind::Zsh => {
            if let Some(theirs) = user("ZDOTDIR") {
                plan.env.push(("CURSIO_USER_ZDOTDIR".into(), theirs));
            }
            plan.env.push(("ZDOTDIR".into(), at("zsh")));
        }
        // A login shell reads no --rcfile, so bash is started as one that is not, with the file of ours in the place of
        // the person's .bashrc: it reads what a login shell would have read (it is told to by CURSIO_BASH_LOGIN).
        Kind::Bash => {
            plan.not_login = true;
            plan.env.push(("CURSIO_BASH_LOGIN".into(), "1".into()));
            plan.args.push("--rcfile".into());
            plan.args.push(at("bash/cursio.bash"));
        }
        // fish reads `fish/vendor_conf.d/*.fish` of each folder of XDG_DATA_DIRS.
        Kind::Fish => {
            let rest = user("XDG_DATA_DIRS").filter(|dirs| !dirs.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
            plan.env.push(("XDG_DATA_DIRS".into(), format!("{}:{rest}", at("fish").trim_end_matches('/'))));
        }
    }
    plan
}

/// What names the scripts: they are another folder when anything in them is another.
fn version() -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (path, text) in FILES {
        for byte in path.bytes().chain([0]).chain(text.bytes()).chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

/// A script with `\n` at the end of each line, as the files of the repository have it. A checkout on Windows may have made every line end `\r\n` (git's
/// `core.autocrlf`), and a bash or a zsh reads the `\r` as a letter of the line (`command not found` at each, in the shell of a person who is waiting for
/// it), so what is written is the same whatever the checkout was.
fn with_lf(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains("\r\n") { std::borrow::Cow::Owned(text.replace("\r\n", "\n")) } else { std::borrow::Cow::Borrowed(text) }
}

/// What a script is written as: on Windows, where a checkout can have the other line ends, `with_lf`; elsewhere the text as it is.
fn as_written(text: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(windows) { with_lf(text) } else { std::borrow::Cow::Borrowed(text) }
}

fn complete(dir: &Path) -> bool {
    FILES.iter().all(|(path, text)| std::fs::metadata(dir.join(path)).is_ok_and(|meta| meta.len() == as_written(text).len() as u64))
}

/// What a crash leaves: the scratch folder of a program that is gone (the one that wrote it was cut off before it moved it into place).
/// Nothing reads it and no later write has its name, so it would stay for good; one of a program that still runs, and this one's own, stay.
fn left_by_crashes(root: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten().take(500) {
        let name = entry.file_name();
        let process = name.to_str().and_then(|name| name.strip_prefix(".writing-")).and_then(|rest| rest.split('-').next()).and_then(|digits| digits.parse::<u32>().ok());
        if process.is_some_and(|process| process != std::process::id() && !crate::atomic_file::is_running(process)) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Writes the scripts under `base`, in a folder of their own, all at once: they are written to a folder that nobody looks in
/// and that is moved to its place, so that a shell that starts at the same moment finds all of them or none. Where they are.
pub fn install_in(base: &Path) -> io::Result<PathBuf> {
    let root = base.join("shell-integration");
    let dir = root.join(version());
    if complete(&dir) {
        return Ok(dir);
    }
    std::fs::create_dir_all(&root)?;
    left_by_crashes(&root);
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.subsec_nanos());
    let scratch = root.join(format!(".writing-{}-{unique}", std::process::id()));
    let written = FILES.iter().try_for_each(|(path, text)| {
        let target = scratch.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Each script whole and on the disk before the folder is moved into place (`atomic_file`): a folder that the system took for whole is whole to its last letter.
        crate::atomic_file::write(&target, as_written(text).as_bytes(), crate::atomic_file::Mode::Usual)
    });
    let moved = written.and_then(|()| put_in_place(&scratch, &dir));
    match moved {
        Ok(()) => Ok(dir),
        // Another process put it there first.
        Err(_) if complete(&dir) => {
            let _ = std::fs::remove_dir_all(&scratch);
            Ok(dir)
        }
        Err(error) => {
            let _ = std::fs::remove_dir_all(&scratch);
            Err(error)
        }
    }
}

/// Moves the folder of scripts that was written at `scratch` to its place, `dir`: an error (`AlreadyExists`) where a whole folder is there, which stays.
fn put_in_place(scratch: &Path, dir: &Path) -> io::Result<()> {
    if dir.exists() {
        // Whole, it was put there by another program that started at the same moment, and the shells of that program read it: it is not taken out from under them.
        if complete(dir) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        // A folder that is not whole is not to be read.
        std::fs::remove_dir_all(dir)?;
    }
    crate::os_fs::rename_over(scratch, dir)
}

/// The scripts in Cursio's state folder, written once for as long as this program runs. `None` when they could not be
/// written: the shell is then started as it always was.
pub fn installed() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| install_in(&crate::config::data_dir()).ok()).as_deref()
}

/// What to start the shell at `shell` with, from the environment of this program: the marks of the shell integration where the shell is one of the
/// three and it is on, and the PATH of every pane, shell integration or not (`command_link::panes`: the folder of Cursio's own that has `cursio` in it).
pub fn prepare(shell: &str, enabled: bool) -> Plan {
    prepare_with(shell, enabled, crate::command_link::panes::path_of_panes())
}

/// `prepare` with the PATH that the shell is to be started with given: what the pane's folder makes of it (`None` where that is not to change). It goes
/// with the plan of every shell alike, the three that are covered and the ones that are not, since it is a variable of the shell's environment and no
/// startup file of ours is read for it; and it goes last, so that no other source of the same name overrides it.
pub fn prepare_with(shell: &str, enabled: bool, path: Option<String>) -> Plan {
    let mut plan = if Kind::of(shell).is_none() || !enabled {
        Plan::default()
    } else {
        match installed() {
            Some(dir) => self::plan(shell, true, dir, &|name| std::env::var(name).ok()),
            None => Plan::default(),
        }
    };
    // A shell of Windows says its marks from what it is started with and no file of ours (`os_shell::prompt_marks`), where integration is on.
    if cfg!(windows)
        && enabled
        && let Some(marks) = crate::os_shell::prompt_marks(shell, std::env::var("PROMPT").ok().as_deref())
    {
        plan.args.extend(marks.args);
        plan.env.extend(marks.env);
    }
    // Git Bash and a WSL shell read the bash script that a Mac's bash reads, from the folder of ours that it is written to (nothing is put into a file of
    // the person's), and are told where it is by what they are started with (`os_shell::unix_marks`). The folder is made only for these two.
    if cfg!(windows)
        && enabled
        && crate::os_shell::unix_shell(shell).is_some()
        && let Some(dir) = installed()
        && let Some(marks) = crate::os_shell::unix_marks(shell, &dir.to_string_lossy(), std::env::var("WSLENV").ok().as_deref())
    {
        plan.args.extend(marks.args);
        plan.env.extend(marks.env);
    }
    if let Some(path) = path {
        plan.env.retain(|(name, _)| name != "PATH");
        plan.env.push(("PATH".to_string(), path));
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[cfg(unix)]
    fn nobody(_: &str) -> Option<String> {
        None
    }

    #[cfg(unix)]
    fn lookup(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| pairs.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string())
    }

    fn env_of(plan: &Plan, name: &str) -> Option<String> {
        plan.env.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone())
    }

    fn temp(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(&format!("shellint-{name}"))
    }

    #[cfg(unix)]
    #[test]
    fn only_zsh_bash_and_fish_are_covered_and_only_when_it_is_on() {
        let dir = Path::new("/state/shell-integration/abc");
        for shell in ["/bin/zsh", "/opt/homebrew/bin/bash", "fish", "-zsh"] {
            assert!(!plan(shell, true, dir, &nobody).env.is_empty(), "{shell}");
            assert_eq!(plan(shell, false, dir, &nobody), Plan::default(), "{shell} off");
        }
        for shell in ["/bin/sh", "/usr/bin/dash", "nu", "xonsh", "/bin/ksh", "/usr/local/bin/tcsh", "login", ""] {
            assert_eq!(plan(shell, true, dir, &nobody), Plan::default(), "{shell}");
        }
        assert_eq!(Kind::of("/usr/bin/zsh5"), None);
    }

    #[cfg(unix)]
    #[test]
    fn zsh_is_pointed_at_a_zdotdir_of_ours_and_told_the_persons() {
        let dir = Path::new("/state/shell-integration/abc");
        let plain = plan("/bin/zsh", true, dir, &nobody);
        assert_eq!(env_of(&plain, "ZDOTDIR").as_deref(), Some("/state/shell-integration/abc/zsh"));
        assert_eq!(env_of(&plain, "CURSIO_USER_ZDOTDIR"), None);
        assert_eq!(env_of(&plain, "CURSIO_SHELL_INTEGRATION_DIR").as_deref(), Some("/state/shell-integration/abc/"));
        assert!(plain.args.is_empty() && !plain.not_login);
        let theirs = plan("/bin/zsh", true, dir, &lookup(&[("ZDOTDIR", "/home/me/.config/zsh")]));
        assert_eq!(env_of(&theirs, "CURSIO_USER_ZDOTDIR").as_deref(), Some("/home/me/.config/zsh"));
        assert_eq!(env_of(&theirs, "ZDOTDIR").as_deref(), Some("/state/shell-integration/abc/zsh"));
    }

    #[cfg(unix)]
    #[test]
    fn bash_is_started_with_a_rcfile_of_ours_and_fish_gets_a_data_dir() {
        let dir = Path::new("/state/shell-integration/abc");
        let bash = plan("/bin/bash", true, dir, &nobody);
        assert_eq!(bash.args, vec!["--rcfile".to_string(), "/state/shell-integration/abc/bash/cursio.bash".to_string()]);
        assert!(bash.not_login && env_of(&bash, "CURSIO_BASH_LOGIN").is_some());

        let fish = plan("/usr/bin/fish", true, dir, &nobody);
        assert_eq!(env_of(&fish, "XDG_DATA_DIRS").as_deref(), Some("/state/shell-integration/abc/fish:/usr/local/share:/usr/share"));
        let theirs = plan("/usr/bin/fish", true, dir, &lookup(&[("XDG_DATA_DIRS", "/a:/b")]));
        assert_eq!(env_of(&theirs, "XDG_DATA_DIRS").as_deref(), Some("/state/shell-integration/abc/fish:/a:/b"));
        assert!(fish.args.is_empty());
    }

    #[test]
    fn the_scripts_are_written_whole_once_and_found_again() {
        let base = temp("install");
        let dir = install_in(&base).unwrap();
        assert!(complete(&dir));
        assert!(dir.starts_with(base.join("shell-integration")));
        for (path, text) in FILES {
            assert_eq!(std::fs::read_to_string(dir.join(path)).unwrap(), as_written(text), "{path}");
        }
        // Again: the same folder, nothing left beside it.
        assert_eq!(install_in(&base).unwrap(), dir);
        let beside: Vec<_> = std::fs::read_dir(base.join("shell-integration")).unwrap().flatten().collect();
        assert_eq!(beside.len(), 1);
        // A folder that lost a file is written again, whole.
        std::fs::remove_file(dir.join("bash/cursio.bash")).unwrap();
        assert!(!complete(&dir));
        assert_eq!(install_in(&base).unwrap(), dir);
        assert!(complete(&dir));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Whether a program is on this machine, for the tests that need a shell.
    fn has(program: &str) -> Option<String> {
        ["/bin", "/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"]
            .iter()
            .map(|dir| format!("{dir}/{program}"))
            .find(|path| Path::new(path).exists())
    }

    #[test]
    fn the_scripts_are_valid_for_the_shells_that_are_here() {
        let dir = install_in(&temp("valid")).unwrap();
        let checks: [(&str, &[&str], &str); 3] = [
            ("zsh", &["-n"], "zsh/cursio-integration.zsh"),
            ("bash", &["-n"], "bash/cursio.bash"),
            ("fish", &["--no-execute"], "fish/fish/vendor_conf.d/cursio-shell-integration.fish"),
        ];
        for (shell, flags, file) in checks {
            let Some(path) = has(shell) else {
                eprintln!("SKIPPED: {shell} is not on this machine");
                continue;
            };
            let status = Command::new(path).args(flags).arg(dir.join(file)).stdin(Stdio::null()).status().unwrap();
            assert!(status.success(), "{shell} -n {file}");
        }
        if let Some(path) = has("zsh") {
            let status = Command::new(path).arg("-n").arg(dir.join("zsh/.zshenv")).status().unwrap();
            assert!(status.success(), "zsh -n .zshenv");
        }
    }

    /// What a shell says to a terminal while it starts, is given `commands`, and exits: everything it printed.
    fn heard_from(shell: &str, home: &Path, user_env: &[(&str, String)], commands: &str) -> String {
        use std::io::Write as _;
        let base = temp("run");
        let integration = install_in(&base).unwrap();
        let plan = plan(shell, true, &integration, &|name| user_env.iter().find(|(key, _)| *key == name).map(|(_, value)| value.clone()));
        let mut extra: Vec<(&str, String)> = vec![("HOME", home.to_string_lossy().into_owned())];
        extra.extend(user_env.iter().map(|(key, value)| (*key, value.clone())));
        let size = crate::pty::Size { cols: 100, rows: 30, cell_w: 8, cell_h: 16 };
        let spawned = crate::pty::spawn_shell(shell, Some(home), size, &extra, false, &plan).unwrap();
        let mut master = spawned.master.try_clone().unwrap();
        let mut said = Vec::new();
        let mut buffer = [0_u8; 4096];
        let began = std::time::Instant::now();
        let mut typed = false;
        let mut last_new = std::time::Instant::now();
        while began.elapsed() < std::time::Duration::from_secs(20) {
            match crate::pty::read_timeout(&spawned.master, &mut buffer, 100) {
                Ok(Some(0)) | Err(_) => break,
                Ok(Some(count)) => {
                    said.extend_from_slice(&buffer[..count]);
                    last_new = std::time::Instant::now();
                }
                Ok(None) => {}
            }
            // The first prompt is up when it has said `B`, and nothing more has come for a moment.
            let text = String::from_utf8_lossy(&said);
            if !typed && text.contains("\x1b]133;B") && last_new.elapsed() > std::time::Duration::from_millis(300) {
                master.write_all(commands.as_bytes()).unwrap();
                master.write_all(b"exit\r").unwrap();
                typed = true;
            }
        }
        let mut child = spawned.child;
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&base);
        String::from_utf8_lossy(&said).into_owned()
    }

    /// The marks in what was heard, in order: `A B C D;0`.
    fn marks_in(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find("\x1b]133;") {
            rest = &rest[at + 6..];
            let end = rest.find('\x07').unwrap_or(rest.len());
            found.push(rest[..end].replace(";cursio", ""));
            rest = &rest[end..];
        }
        found
    }

    fn files(home: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            std::fs::write(home.join(name), text).unwrap();
        }
    }

    #[test]
    fn a_real_zsh_says_its_marks_and_reads_the_persons_files() {
        let Some(zsh) = has("zsh") else {
            eprintln!("SKIPPED: zsh is not on this machine");
            return;
        };
        let home = temp("zsh-home");
        files(
            &home,
            &[
                (".zshenv", "export FROM_ENV=1\n"),
                (".zprofile", "export FROM_PROFILE=1\n"),
                (".zshrc", "PS1='%~ $ '\nexport FROM_RC=1\n"),
            ],
        );
        let heard = heard_from(&zsh, &home, &[], "echo \"files:$FROM_ENV$FROM_PROFILE$FROM_RC zdotdir:${ZDOTDIR-unset}\"\r");
        assert!(heard.contains("files:111 zdotdir:unset"), "{heard:?}");
        // The prompt, a command that printed something, a prompt, and the exit.
        let marks = marks_in(&heard);
        assert_eq!(&marks[..4], ["A", "B", "C", "D;0"], "{marks:?}");
        assert!(marks.iter().skip(4).any(|mark| mark == "A"), "{marks:?}");
        // The folder is said too.
        assert!(heard.contains("\x1b]7;file://"), "{heard:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_real_zsh_with_its_files_in_another_folder_reads_them_there_and_says_the_exit_of_a_failure() {
        let Some(zsh) = has("zsh") else {
            eprintln!("SKIPPED: zsh is not on this machine");
            return;
        };
        let home = temp("zsh-xdg-home");
        let there = home.join("zdot");
        std::fs::create_dir_all(&there).unwrap();
        files(&home, &[(".zshenv", "export ZDOTDIR=\"$HOME/zdot\"\n")]);
        files(&there, &[(".zshrc", "PS1='$ '\nexport FROM_THERE=1\n")]);
        let heard = heard_from(&zsh, &home, &[], "echo \"there:$FROM_THERE\"\rfalse\r");
        assert!(heard.contains("there:1"), "{heard:?}");
        let marks = marks_in(&heard);
        assert!(marks.contains(&"D;0".to_string()) && marks.contains(&"D;1".to_string()), "{marks:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_real_bash_says_its_marks_and_reads_the_files_of_a_login_shell() {
        let Some(bash) = has("bash") else {
            eprintln!("SKIPPED: bash is not on this machine");
            return;
        };
        let home = temp("bash-home");
        files(
            &home,
            &[
                (".bash_profile", "export FROM_PROFILE=1\n[ -r ~/.bashrc ] && . ~/.bashrc\n"),
                (".bashrc", "PS1='\\w $ '\nexport FROM_RC=1\n"),
            ],
        );
        let heard = heard_from(&bash, &home, &[], "echo \"files:$FROM_PROFILE$FROM_RC\"\rfalse\r");
        assert!(heard.contains("files:11"), "{heard:?}");
        let marks = marks_in(&heard);
        assert_eq!(&marks[..4], ["A", "B", "C", "D;0"], "{marks:?}");
        assert!(marks.contains(&"D;1".to_string()), "{marks:?}");
        assert!(heard.contains("\x1b]7;file://"), "{heard:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_shell_that_marks_its_own_prompts_is_left_alone() {
        let Some(zsh) = has("zsh") else {
            eprintln!("SKIPPED: zsh is not on this machine");
            return;
        };
        let home = temp("zsh-own");
        // What another terminal's integration does: marks in PS1.
        files(&home, &[(".zshrc", "PS1=$'%{\\e]133;A\\a%}$ %{\\e]133;B\\a%}'\n")]);
        let heard = heard_from(&zsh, &home, &[], "echo hi\r");
        assert!(heard.contains("hi"), "{heard:?}");
        assert!(!heard.contains("cursio\x07"), "ours were said as well: {heard:?}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_script_is_written_with_the_line_ends_of_the_repository_whatever_the_checkout_had_where_that_can_be() {
        assert_eq!(with_lf("a\r\nb\r\n\r\nc"), "a\nb\n\nc");
        assert_eq!(with_lf("a\nb\n"), "a\nb\n");
        assert_eq!(with_lf("a\rb"), "a\rb", "a lone return is no line end of a checkout");
        // A Windows writes what a checkout may have changed as it was; a Mac and Linux write the text they were given.
        assert_eq!(as_written("a\r\nb"), if cfg!(windows) { "a\nb" } else { "a\r\nb" });
        assert_eq!(as_written("a\nb"), "a\nb");
        // What `complete` counts is what is written.
        let base = temp("lf");
        let dir = install_in(&base).unwrap();
        for (path, text) in FILES {
            assert_eq!(std::fs::metadata(dir.join(path)).unwrap().len(), as_written(text).len() as u64, "{path}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_scripts_that_the_line_of_a_wsl_shell_reads_are_scripts_that_are_written() {
        let named: Vec<&str> = crate::os_shell::WSL_START.split("$d/").skip(1).filter_map(|rest| rest.split([' ', ';']).next()).collect();
        assert!(!named.is_empty());
        for path in named {
            assert!(FILES.iter().any(|(file, _)| *file == path), "{path} is read by the line of a WSL shell and is not written");
        }
    }

    #[cfg(windows)]
    #[test]
    fn git_bash_and_wsl_are_handed_our_script_from_a_folder_of_ours_where_integration_is_on_and_no_other_shell_is() {
        let git = r"C:\Program Files\Git\usr\bin\bash.exe";
        let on = prepare_with(git, true, None);
        assert_eq!(on.args.len(), 3, "{on:?}");
        assert!(on.args[0] == "--rcfile" && on.args[2] == "-i", "{on:?}");
        assert!(!on.not_login, "{on:?}");
        // The script is there, whole, in the folder of the scripts under the data folder of Cursio's, and its lines end as the repository's do.
        let script = PathBuf::from(&on.args[1]);
        assert!(script.starts_with(crate::config::data_dir().join("shell-integration")), "{script:?}");
        let (_, text) = FILES.iter().find(|(path, _)| *path == "bash/cursio.bash").unwrap();
        assert_eq!(std::fs::read_to_string(&script).unwrap(), with_lf(text));
        let folder = env_of(&on, "CURSIO_SHELL_INTEGRATION_DIR").expect("the folder is told");
        assert_eq!(on.args[1], format!("{folder}bash/cursio.bash"));
        assert_eq!(on.env.len(), 1, "nothing but the folder: {on:?}");
        // With the PATH of a pane it is one more variable, last.
        let with_path = prepare_with(git, true, Some(r"C:\Cursio;C:\Windows".to_string()));
        assert_eq!(with_path.env.last().map(|(name, value)| (name.as_str(), value.as_str())), Some(("PATH", r"C:\Cursio;C:\Windows")));
        assert_eq!(&with_path.args, &on.args);
        // Off: the shell as it always was.
        assert_eq!(prepare_with(git, false, None), Plan::default());
        // WSL is given the line, and the folder as Windows writes it, which `WSLENV` has WSL turn into one of its own.
        let wsl = prepare_with(r"C:\Windows\System32\wsl.exe", true, None);
        assert_eq!(wsl.args, ["-e", "sh", "-c", crate::os_shell::WSL_START]);
        let dir = env_of(&wsl, "CURSIO_SHELL_INTEGRATION_DIR").expect("the folder is told");
        assert!(Path::new(&dir).join("bash").join("cursio.bash").is_file(), "{dir}");
        assert!(dir.contains('\\') && !dir.ends_with('\\'), "{dir}");
        assert!(env_of(&wsl, "WSLENV").is_some_and(|names| names.split(':').next_back() == Some("CURSIO_SHELL_INTEGRATION_DIR/p")), "{wsl:?}");
        assert_eq!(prepare_with("wsl.exe", false, None), Plan::default());
        // The `bash.exe` of WSL's launcher, a bash with no folder, and the shells that have their own marks or none, are not given the script.
        for other in [r"C:\Windows\System32\bash.exe", "bash", "/bin/bash", "ubuntu.exe", r"C:\Windows\System32\cmd.exe", "pwsh"] {
            assert_eq!(env_of(&prepare_with(other, true, None), "CURSIO_SHELL_INTEGRATION_DIR"), None, "{other}");
        }
        assert_eq!(prepare_with(r"C:\Windows\System32\bash.exe", true, None), Plan::default());
    }
}

#[cfg(test)]
mod disk_failure_tests;

#[cfg(test)]
mod race_tests;

#[cfg(test)]
mod hooks_tests;

#[cfg(test)]
mod pane_env_tests;

#[cfg(test)]
mod pane_path_tests;
