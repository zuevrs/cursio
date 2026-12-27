//! Bringing the Cursio on another computer up to date, and back.
//!
//! A window on another computer wants the same build there as here (see `remote::Build`). The way to it is one step
//! that can be trusted: this program (or the one made for that kind of computer) is sent to
//! `~/.cursio/bin/cursio-<build>` under a name of its own and renamed in place, run there with `--build` to see that it
//! is what was meant, and only then is the symlink `current` made to point at it. The next connection starts what
//! `current` says (see `remote::remote_command`); a session server that is running keeps what it was started from, and
//! is never ended by this (the programs it runs end with it). The build that was current is kept as `previous`, so
//! that going back is a switch of the same kind, and the builds older than the last three are removed.
//!
//! Everything that decides is a plain function of what the other computer said (the platform, the builds it keeps),
//! and everything that is asked of it goes through `remote::Ssh`, so that a test answers in its place.
//!
//! A Computer whose entry says a `command` runs THAT program, and never the build kept here (`remote::remote_command_with`), so an update
//! cannot change what it runs: the window refuses it (Update Cursio, `settings_ui`), and so does `cursio machine update NAME`
//! (`update_machine_with`). It asks nothing of the Computer, does not connect, and says `NAME runs PATH: the update did not change it`
//! (`own_program_words`); its document has `sent` and `up_to_date` both false, and it ends with 1, where it said `up_to_date: true` for such a
//! Computer before `fix129` because the build that it looked at was the one in `~/.cursio/bin`, which nothing there runs. This is the smaller of
//! the two ways that were drawn (the other: a `command` that is an absolute path in a folder the login may write is updated in place, the file
//! put beside it and renamed over it, the old one kept as `cursio.previous`, `up_to_date` judged from that place). It was not taken because it
//! writes a program into a path that a person chose, over ssh, into a folder that was never made for it (it may be a build of their own, a
//! package manager's file, or read-only), needs a second place for `previous` and a way back that the window does not have, and would make
//! the window's refusal and the command line disagree; the one place that an update owns is `~/.cursio/bin`. A Computer with no `command`
//! (the usual one, and one with only spaces in it) is updated exactly as before.

mod integrity;

use crate::remote::{Executed, Ssh, quote};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

/// The symlink that says which build is run, from the home of the other computer.
pub const CURRENT: &str = ".cursio/bin/current";
/// Where the builds are kept, as the shell there says it.
pub const HOME_DIR: &str = "\"$HOME/.cursio/bin\"";
/// How many builds are kept: the newest ones (the one that is current and the one that was before it always, whatever
/// their age).
pub const KEPT: usize = 3;

/// What the script that receives a file ends with when the file is not the build that was meant (the scripts for Windows, `remote_windows`, end with
/// the same codes).
pub(crate) const NOT_THE_BUILD: i32 = 42;
/// ... when fewer bytes came than were sent (the connection broke).
pub(crate) const SHORT: i32 = 43;
/// ... when the build that is to be switched to is not there.
pub(crate) const MISSING: i32 = 44;
pub(crate) const STALE: i32 = 45;
/// The program differs from the selected local file or its upload receipt.
pub(crate) const DAMAGED: i32 = 46;

/// A kind of computer, as `uname -sm` says it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Platform {
    pub os: String,
    pub arch: String,
}

impl Platform {
    /// What `uname -sm` said, taken apart: the names Linux and macOS give one processor are one name here. A login that
    /// printed things first leaves the answer on the last line. None when it is not two words.
    pub fn parse(said: &str) -> Option<Platform> {
        let line = said.lines().map(str::trim).rfind(|line| !line.is_empty())?;
        let mut words = line.split_whitespace();
        let (os, arch) = (words.next()?, words.next()?);
        if words.next().is_some() || !os.chars().chain(arch.chars()).all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return None;
        }
        let arch = match arch {
            "arm64" | "aarch64" => "aarch64",
            "amd64" | "x86_64" => "x86_64",
            other => other,
        };
        Some(Platform { os: os.to_string(), arch: arch.to_string() })
    }

    /// This computer.
    pub fn own() -> Platform {
        Platform::parse(&crate::remote::own_platform()).unwrap_or(Platform { os: "unknown".into(), arch: "unknown".into() })
    }

    /// As `uname -sm` words it on Linux (the other kinds are spelled the way they are asked about).
    pub fn says(&self) -> String {
        format!("{} {}", self.os, self.arch)
    }

    /// What the program made for this kind of computer is called: `cursio-linux-x86_64`.
    pub fn file(&self) -> String {
        format!("cursio-{}-{}", self.os.to_lowercase(), self.arch)
    }
}

/// Whether a build can be a word in a file name and in a script: letters, digits and `.` `_` `+` `-`, no more than a
/// build is long, and not a name that is a place (`..`) or an option.
pub fn is_build(build: &str) -> bool {
    !build.is_empty()
        && build.len() <= 40
        && !build.starts_with(['.', '-'])
        && build.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
}

/// The file a build is kept in: `cursio-<build>`.
pub fn file_of(build: &str) -> Option<String> {
    is_build(build).then(|| format!("cursio-{build}"))
}

/// The build a file holds, when it is one of ours.
pub fn build_of(file: &str) -> Option<&str> {
    file.strip_prefix("cursio-").filter(|build| is_build(build))
}

/// Whether a program's name is Cursio's own: `cursio`, or the file of a build (`file_of`). It is the one rule for every place that
/// asks (the wait for a Thread, the walk up from a hook to its agent, a status line that is Cursio's, the program that a Codex adapter
/// is given as its `codex`), so that a Computer that Cursio updated is not known by one of them and strangers to the rest. It is for a
/// place that has only a NAME; a place that has the path asks `is_cursio_path`, which knows the link `current` too.
///
/// A name that only starts with `cursio-` is not enough: a person's own `cursio-notes` is no build of ours, and cargo names a test binary
/// `cursio-<16 digits of a hash>`, which must never be taken for the program that is run as Cursio (as the `codex` of an adapter it would
/// run the tests). So the id after the dash must be what `build.rs` writes of a commit: 9 lowercase hex digits (`--short=9`; git gives
/// more when 9 do not tell one object from another, up to 12 here), and when the tree had changes that were not committed `+` and 7 more
/// (`{:07x}`). It may be only 8 digits long, because a system names a process by the first 15 characters of its file (`cursio-9d8b40f1`),
/// and a Mac does so when it cannot read a process's arguments. The ids that name no commit (`unknown`, a word that `CURSIO_BUILD` was
/// given by a pipeline) are not known by their name; the pipeline runs its builds as a file called `cursio`.
pub fn is_cursio_program(name: &str) -> bool {
    if name == "cursio" {
        return true;
    }
    let Some(build) = build_of(name) else { return false };
    let (commit, changes) = match build.split_once('+') {
        Some((commit, changes)) => (commit, Some(changes)),
        None => (build, None),
    };
    let hex = |text: &str| text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    (8..=12).contains(&commit.len()) && hex(commit) && changes.is_none_or(|changes| changes.len() == 7 && hex(changes))
}

/// Whether a program is Cursio's own by its PATH: the one rule for every place that has one (a command line, `current_exe`, the first
/// argument of a process), which is `is_cursio_program` of the file's name, or the link `current` of the folder an update makes
/// (`CURRENT`). A Computer runs Cursio as `<home>/.cursio/bin/current`, and what a program is told of itself is the link on a Mac
/// (`current_exe` there, and the first argument of its process, say the path that it was started by) and the file it points at on Linux,
/// so a Mac Computer's Cursio has the name `current` and no other. That name alone is no one's: a program that is only CALLED `current`
/// (`/usr/local/bin/current`, `./current`) is a stranger, as is a path that goes on past the link (`.cursio/bin/current/x`), and the
/// folder has to be the one that an update makes. The name is compared as it is: a caller that wants the case ignored lowers the path.
pub fn is_cursio_path(path: impl AsRef<Path>) -> bool {
    let path = path.as_ref();
    path.ends_with(CURRENT) || path.file_name().is_some_and(|name| is_cursio_program(&name.to_string_lossy()))
}

/// What the other computer says of itself and of the builds it keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct There {
    pub platform: Option<Platform>,
    /// The file that `current` points to, and the one `previous` does.
    pub current: Option<String>,
    pub previous: Option<String>,
    /// Every file that holds a build, the newest first.
    pub versions: Vec<String>,
}

impl There {
    /// What `look_script` printed. A line that is not one of its own (a login's talk) is not read, and a name that is
    /// not one of ours is not believed.
    pub fn parse(said: &str) -> There {
        let mut there = There::default();
        for line in said.lines() {
            let line = line.trim();
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = rest.trim();
            match word {
                "platform" => there.platform = Platform::parse(rest),
                "current" => there.current = build_of(rest).map(|_| rest.to_string()),
                "previous" => there.previous = build_of(rest).map(|_| rest.to_string()),
                "version" if build_of(rest).is_some() && !there.versions.iter().any(|one| one == rest) => {
                    there.versions.push(rest.to_string())
                }
                _ => {}
            }
        }
        there
    }

    /// The build that is run, when an update made it current.
    #[cfg(test)]
    pub fn current_build(&self) -> Option<&str> {
        self.current.as_deref().and_then(build_of)
    }

    /// The build that going back would run.
    pub fn previous_build(&self) -> Option<&str> {
        self.previous.as_deref().filter(|file| self.versions.contains(&file.to_string())).and_then(build_of)
    }
}

/// What to remove after a switch: the builds beyond the newest `KEPT`, but never the one that is current, nor the one
/// that was before it. `versions` is every file, the newest first, the new one among them.
pub fn prune(versions: &[String], current: &str, previous: Option<&str>) -> Vec<String> {
    versions
        .iter()
        .enumerate()
        .filter(|(at, file)| *at >= KEPT && file.as_str() != current && Some(file.as_str()) != previous)
        .map(|(_, file)| file.clone())
        .collect()
}

/// What an update, or a going back, is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub build: String,
    pub file: String,
    /// It is not kept there yet: it has to be sent.
    pub send: bool,
    /// It is what is current already.
    pub nothing: bool,
    /// What `previous` points to after: what was current.
    pub previous: Option<String>,
    /// The files to take away after the switch.
    pub prune: Vec<String>,
    /// A build that was kept and is now chosen again is made the newest, so that it is not the next to go.
    pub renew: bool,
}

/// What is to be done to have `build` current: send it unless it is kept already, switch, take the oldest away.
pub fn plan_update(there: &There, build: &str) -> Result<Plan, String> {
    let file = file_of(build).ok_or_else(|| format!("{build:?} cannot be the name of a build there"))?;
    let kept = there.versions.contains(&file);
    if there.current.as_deref() == Some(file.as_str()) && kept {
        return Ok(Plan { build: build.to_string(), file, send: false, nothing: true, previous: there.previous.clone(), prune: Vec::new(), renew: false });
    }
    // What is current now is what going back goes to; with none current, what was kept before stays.
    let previous = there.current.clone().filter(|current| *current != file).or_else(|| there.previous.clone().filter(|p| *p != file));
    let mut after = vec![file.clone()];
    after.extend(there.versions.iter().filter(|one| **one != file).cloned());
    let prune = prune(&after, &file, previous.as_deref());
    Ok(Plan { build: build.to_string(), file, send: !kept, nothing: false, previous, prune, renew: kept })
}

/// What is to be done to go back to the build that was current before: switch to it, and make what is current the one
/// to go back to (going back twice is going forward). Nothing is sent and nothing is taken away.
pub fn plan_rollback(there: &There) -> Result<Plan, String> {
    let Some(file) = there.previous.clone().filter(|file| there.versions.contains(file)) else {
        return Err("There is no earlier build kept there to go back to.".to_string());
    };
    let build = build_of(&file).unwrap_or_default().to_string();
    Ok(Plan { build, file, send: false, nothing: false, previous: there.current.clone(), prune: Vec::new(), renew: false })
}

// ---- what is run there ---------------------------------------------------------------------------------------------

/// Asks the other computer what it is and what it keeps. Changes nothing. For a Windows computer (its `dir` is one of Windows, `remote_windows::is_dir`)
/// this and the two scripts after it are scripts of PowerShell, which `remote::Over` sends as such.
pub fn look_script(dir: &str) -> String {
    if crate::remote_windows::is_dir(dir) {
        return crate::remote_windows::look_script(dir);
    }
    format!(
        "dir={dir}; printf 'platform %s\\n' \"$(uname -sm)\"; \
         printf 'target %s\\n' \"$(uname -n):$(id -u):$dir\"; \
         if [ -L \"$dir/current\" ]; then printf 'current %s\\n' \"$(readlink \"$dir/current\")\"; fi; \
         if [ -L \"$dir/previous\" ]; then printf 'previous %s\\n' \"$(readlink \"$dir/previous\")\"; fi; \
         if [ -d \"$dir\" ]; then for f in $(ls -t \"$dir\" 2>/dev/null); do \
         case \"$f\" in cursio-*) printf 'version %s\\n' \"$f\";; esac; done; fi; \
         if command -v gzip >/dev/null 2>&1; then printf 'gzip yes\\n'; fi; true"
    )
}

/// Whether what `look_script` printed says that the computer has `gzip`, which is what takes a program out that was sent compressed. A computer of Windows
/// says nothing of it, and what a login says is not read.
fn has_gzip(said: &str) -> bool {
    said.lines().any(|line| line.trim() == "gzip yes")
}

/// Receives the program on its input, as one new file: it is kept under a name of its own while it comes, counted, run
/// with `--build` to see that it says the build that was meant, and only then renamed to where it is kept. Whatever
/// else happens, the half of it that was made is removed, and nothing that was there is touched. Ends with
/// `NOT_THE_BUILD` and what the program said, or `SHORT`, when it is not what was meant.
pub fn send_script(dir: &str, build: &str, size: u64) -> String {
    if crate::remote_windows::is_dir(dir) {
        return crate::remote_windows::send_script(dir, build, size);
    }
    send_checked(dir, build, size, "cat", "", None, None)
}

/// `send_script` for a program that is sent compressed (`remote::on_the_wire`): the far end takes it out of its gzip as it comes, and counts what that
/// makes. A computer that has no `gzip` is not sent this (`look_script` asks), and a Windows computer is not sent it at all.
#[cfg(test)]
pub fn send_script_gzip(dir: &str, build: &str, size: u64) -> String {
    send_checked(dir, build, size, "gzip -dc", "", None, None)
}

/// The script of `send_script`, which writes what comes in with `taking`. A stream that is cut short or is not whole ends `gzip`, and the script with it, in
/// the words of `gzip` (the upload failed, and the half that was written is not kept); the count that follows is for a stream that ended whole.
fn send_checked(dir: &str, build: &str, size: u64, taking: &str, guard: &str, expected: Option<&str>, target: Option<&str>) -> String {
    let target = target_guard(target);
    let check = expected.map(integrity::upload).unwrap_or_default();
    let (build, file) = (quote(build), quote(&format!("cursio-{build}")));
    let receipt = expected.map(|_| integrity::receipt(&file)).unwrap_or_default();
    format!(
        "set -e; dir={dir}; {target}mkdir -p \"$dir\"; tmp=$(mktemp \"$dir/.cursio-new.XXXXXXXX\"); \
         trap 'rm -f \"$tmp\"' EXIT; trap 'exit 1' HUP INT TERM; \
         {taking} > \"$tmp\"; \
         got=$(wc -c < \"$tmp\" | tr -d ' '); \
         if [ \"$got\" != '{size}' ]; then printf 'only %s of {size} bytes came\\n' \"$got\" >&2; exit {SHORT}; fi; \
         (cd \"$dir\"; {guard} :); \
         {check}chmod 755 \"$tmp\"; \
         said=$(\"$tmp\" --build) || {{ printf '%s\\n' \"$said\" >&2; exit {NOT_THE_BUILD}; }}; \
         if [ \"$said\" != {build} ]; then printf '%s\\n' \"$said\" >&2; exit {NOT_THE_BUILD}; fi; \
         (cd \"$dir\"; {guard} [ ! -e {file} ] && [ ! -L {file} ] || exit {STALE}); \
         {receipt}mv -f \"$tmp\" \"$dir/\"{file}"
    )
}

/// Makes the build current: it is run with `--build` first to see that it is the one, then `previous` and `current`
/// are made as new links and renamed over the old ones (a link is never half made), and the files that are not wanted
/// any more are removed, unless they are what `current` or `previous` say after all. The lines are separate commands:
/// one that fails ends the script, and nothing after it is done.
pub fn switch_script(dir: &str, plan: &Plan) -> String {
    if crate::remote_windows::is_dir(dir) {
        return crate::remote_windows::switch_script(dir, plan);
    }
    switch_checked(dir, plan, "", None)
}

/// Check the target before launching the candidate and again before changing links.
fn switch_checked(dir: &str, plan: &Plan, guard: &str, expected: Option<&str>) -> String {
    let (build, file) = (quote(&plan.build), quote(&plan.file));
    let check = integrity::candidate(&file, expected);
    let mut script = format!(
        "set -e; dir={dir}; cd \"$dir\"\n\
         {guard}[ -x {file} ] || {{ printf '%s is not there\\n' {file} >&2; exit {MISSING}; }}\n\
         {check}said=$(./{file} --build) || {{ printf '%s\\n' \"$said\" >&2; exit {NOT_THE_BUILD}; }}\n\
         if [ \"$said\" != {build} ]; then printf '%s\\n' \"$said\" >&2; exit {NOT_THE_BUILD}; fi\n"
    );
    script.push_str(guard);
    script.push_str(&format!("check_file || exit {DAMAGED}\n"));
    let verify = format!(
        "[ \"$(readlink current)\" = {file} ] || exit {STALE}\n\
         check_file || exit 1\n\
         actual=$(./current --build) || exit 1\n\
         [ \"$actual\" = {build} ] || exit 1\n\
         [ \"$(readlink current)\" = {file} ] || exit {STALE}\n\
         check_file || exit 1\n\
         printf '%s\\n' \"$actual\"\n"
    );
    if plan.nothing {
        script.push_str(&verify);
        return script;
    }
    if plan.renew {
        script.push_str(&format!("touch ./{file}\n"));
    }
    // Keep both old links until the active entry point passes its probe.
    // A failed rollback needs the same protection as a forward switch.
    script.push_str(r#"backup=$(mktemp -d ./.switch.XXXXXXXX)
save_link() {
    [ ! -d "$1" ] || exit 1
    if [ -L "$1" ]; then
        old=$(readlink "$1")
        ln -s -- "$old" "$backup/$1"
    else
        [ ! -e "$1" ] || exit 1
    fi
}
restore_link() {
    if [ -L "$backup/$1" ]; then mv -f "$backup/$1" "$1"
    else rm -f "$1"; fi
}
finish() {
    status=$?
    trap - EXIT HUP INT TERM
    set +e
    if [ "$pending" = yes ]; then
        restore
    fi
    rm -f "$backup"/*
    rmdir "$backup"
    exit "$status"
}
pending=no
trap finish EXIT
trap 'exit 1' HUP INT TERM
save_link current
"#);
    if plan.previous.is_some() {
        script.push_str("save_link previous\n");
    }
    script.push_str(&format!(
        "restore() {{\n\
         active=$(readlink current || :)\n\
         if [ \"$active\" = {file} ]; then restore_link current || return 1\n\
         elif [ \"$active\" != \"$(readlink \"$backup/current\" || :)\" ]; then return 1; fi\n"
    ));
    if let Some(previous) = &plan.previous {
        script.push_str(&format!("if [ \"$(readlink previous)\" = {} ]; then restore_link previous; fi\n", quote(previous)));
    }
    script.push_str("}\n");
    script.push_str(guard);
    script.push_str("pending=yes\n");
    if let Some(previous) = &plan.previous {
        let previous = quote(previous);
        script.push_str(&format!("rm -f .previous.new\nln -s {previous} .previous.new\nmv -f .previous.new previous\n"));
    }
    script.push_str(&format!("rm -f .current.new\nln -s {file} .current.new\nmv -f .current.new current\n"));
    script.push_str(&verify);
    script.push_str("pending=no\n");
    if !plan.prune.is_empty() {
        script.push_str(
            "drop() { [ \"$(readlink current)\" = \"$1\" ] && return 0; [ \"$(readlink previous)\" = \"$1\" ] && return 0; rm -f -- \"$1\" \".sha256-$1\"; }\n",
        );
        for old in &plan.prune {
            script.push_str(&format!("drop {}\n", quote(old)));
        }
    }
    script
}

// ---- the whole of it -----------------------------------------------------------------------------------------------

/// Where the other computer is and where it keeps the builds: what a job is done to.
pub struct Job<'a> {
    pub ssh: &'a dyn Ssh,
    pub host: &'a str,
    /// The folder of the builds, as a word of the shell there (`HOME_DIR`).
    pub dir: &'a str,
}

/// How far an update has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Asking,
    Sending { sent: u64, of: u64 },
    Switching,
}

impl Step {
    /// In words, for a row that shows it: in the language of the window, and each as one sentence of the table (`i18n/ru.tsv`), none made of pieces.
    pub fn words(self) -> String {
        match self {
            Step::Asking => tr!("Asking what is there\u{2026}").to_string(),
            Step::Sending { sent, of } => tr_f!("Sending Cursio\u{2026} {sent} of {of}", sent = crate::figures::size_words(sent), of = crate::figures::size_words(of)),
            Step::Switching => tr!("Checking it runs there, and switching\u{2026}").to_string(),
        }
    }
}

/// What came of it, for the words of the settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub build: String,
    /// The build that going back goes to now.
    pub previous: Option<String>,
    pub sent: bool,
    /// It was current already: nothing was done.
    pub nothing: bool,
    pub rolled_back: bool,
    pub pruned: usize,
}

impl Outcome {
    /// What was done, and what is to be done about it: the connection that is open is the one before, and the next one
    /// starts this build. A session server that is running is not ended: what runs in it would end with it.
    ///
    /// In the language of the window. The sentence that says what was done is one of the table for each way it can be (put, or gone back to), the one that says what is kept is another, and
    /// what to do next a third: they are put one after the other, as the sentences of a paragraph are, and none is made of pieces of another.
    pub fn words(&self, computer: &str) -> String {
        let now = self.build.as_str();
        // The name is the config's text, whatever it is: it is said as a line of words (`remote::one_line`).
        let computer = crate::remote::one_line(computer);
        if self.nothing {
            return tr_f!("{name} runs this build ({build}) already: nothing was changed.", name = computer, build = now);
        }
        let did = if self.rolled_back {
            tr_f!("Went back to build {build} on {name}.", build = now, name = computer)
        } else {
            tr_f!("Put build {build} on {name}.", build = now, name = computer)
        };
        let mut said = vec![did];
        if let Some(before) = &self.previous {
            said.push(tr_f!("The one before ({previous}) is kept, to go back to.", previous = before));
        }
        said.push(tr!("Reconnect to use it: what is open now still runs the one before, and nothing there was ended.").to_string());
        said.join(" ")
    }
}

/// The program that the entry of a Computer says to run there (its `command`), when it says one: such a Computer runs it and not the
/// build that an update keeps in `~/.cursio/bin`, so an update changes nothing of what it runs. None for the usual Computer, and for a
/// `command` that is empty or only spaces.
pub fn runs_own_program(machine: &crate::config::MachineConfig) -> Option<&str> {
    machine.command.as_deref().map(str::trim).filter(|command| !command.is_empty() && !crate::remote_windows::is_ours(command))
}

/// The folder of the builds of a Computer, as a word of the shell there (`Job::dir`): `HOME_DIR`, and for a Computer whose `command` is a program as
/// Windows writes one (`remote_windows::is_windows_command`) the folder that `win_install` keeps them in, which is what makes the update of that
/// Computer a PowerShell one.
pub fn home_dir_of(machine: &crate::config::MachineConfig) -> &'static str {
    match machine.command.as_deref() {
        Some(command) if crate::remote_windows::is_windows_command(command) => crate::remote_windows::HOME_DIR,
        _ => HOME_DIR,
    }
}

/// Whether a Computer is a Windows one, as its `command` says (`remote_windows::is_windows_command`): it is asked and updated in PowerShell, and a line of
/// `sh` (`remote::install`) is no way to put Cursio on it.
pub fn is_windows_computer(machine: &crate::config::MachineConfig) -> bool {
    machine.command.as_deref().is_some_and(crate::remote_windows::is_windows_command)
}

/// What is said of an update that was asked of a Computer that runs a program of its own, and what `--json` has in `message`: nothing was
/// sent and nothing was changed, so the Computer is not up to date and is not said to be.
pub fn own_program_words(name: &str, command: &str) -> String {
    format!(
        "{name} runs {command}: the update did not change it. Its `command` names that program, and a build put in ~/.cursio/bin would \
         never be used there. Take `command` out of the entry (Settings, Computers), or bring that program up to date yourself."
    )
}

/// What `cursio machine update NAME` came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Updated {
    /// A build was put there, or was there already (`Outcome::nothing`).
    Put(Outcome),
    /// The Computer runs a program of its own: nothing was asked of it and nothing was changed, and these are the words that say so.
    Own(String),
}

/// What the other computer is, and what it keeps.
pub fn look(job: &Job) -> Result<There, String> {
    inspect(job).map(|(there, _, _)| there)
}

/// `look`, and whether the computer has `gzip` to take a program out that is sent compressed.
fn inspect(job: &Job) -> Result<(There, bool, Option<String>), String> {
    let done = job.ssh.run(&look_script(job.dir))?;
    if done.code != 0 {
        return Err(failed(job.host, &done));
    }
    let target = done.stdout.lines().filter_map(|line| line.strip_prefix("target ")).next_back().map(str::to_owned);
    Ok((There::parse(&done.stdout), has_gzip(&done.stdout), target))
}

/// The most letters of what the other computer printed that are said of a script that failed: its shell and ssh may say a page.
const MOST_SAID: usize = 300;

fn failed(host: &str, done: &Executed) -> String {
    let said = done.stderr.trim();
    if crate::remote_windows::lacks_sh(said) {
        return format!(
            "{host} has no `sh` (it said {}): it looks like a Windows computer, which is asked in PowerShell. Give the program as the `command` of its \
             entry (Settings, Computers), as `cursio.exe`, and Cursio asks it so.",
            crate::graphemes::head(said, MOST_SAID)
        );
    }
    if said.is_empty() {
        format!("{host} could not do it (it said {})", done.code)
    } else {
        format!("{host} could not do it: {}", crate::graphemes::head(said, MOST_SAID))
    }
}

/// What a script of this module said when it ended with a code of its own.
fn told(host: &str, done: &Executed, build: &str) -> String {
    let said = crate::graphemes::head(done.stderr.trim(), MOST_SAID);
    match done.code {
        DAMAGED => tr_f!("Could not verify the file on {host}. Check the saved build before retrying.", host = crate::remote::one_line(host)),
        STALE => tr_f!("The installation on {host} changed. Check the computer and try again.", host = host),
        NOT_THE_BUILD => format!(
            "What was put on {host} says {said:?}, not build {build}: nothing was switched, and what runs there is as it was. \
             The program that was sent is not this build (if it is the one made for that kind of computer, ./bundle.sh makes it again)."
        ),
        SHORT => format!("The copy to {host} came short ({said}): nothing was switched, and what runs there is as it was."),
        MISSING => format!("The build is not kept on {host} any more ({said}): nothing was switched."),
        _ => failed(host, done),
    }
}

/// What the system on the other computer says of a disk or a folder that will not take what is written to it, and the kind of fault that
/// `io_words` has words for, in the order they are looked for (lower case).
const FAR_REASONS: [(&str, ErrorKind); 4] = [
    ("no space left on device", ErrorKind::StorageFull),
    ("permission denied", ErrorKind::PermissionDenied),
    ("operation not permitted", ErrorKind::PermissionDenied),
    ("read-only file system", ErrorKind::ReadOnlyFilesystem),
];

/// What the send of the build said when it ended with a code that is none of the script's own (`told` has those): the UPLOAD failed, never the
/// login, which worked. The far shell's `Permission denied` is the one phrase that `remote::needs_of` reads as a refused login (`Needs a login`,
/// `Add your key to ...`) wherever a sentence with it is shown, so a disk that is full or a folder that the login may not write is told in the
/// words of `io_words` and the sentence says upload (Tern 0.9.12: "SSH setup no longer asks you to sign in when a build download fails for
/// another reason", `fix213`).
fn upload_failed(host: &str, done: &Executed) -> String {
    const ASIDE: &str = "Nothing was switched, and what runs there is as it was.";
    let said = done.stderr.trim();
    if said.is_empty() {
        return format!("The upload to {host} failed (it said {}). {ASIDE}", done.code);
    }
    let lower = said.to_lowercase();
    let why = match FAR_REASONS.iter().find(|(words, _)| lower.contains(words)) {
        Some((_, kind)) => crate::io_words::why(&std::io::Error::from(*kind)),
        None => crate::graphemes::head(said, MOST_SAID).trim_end_matches('.').to_string(),
    };
    format!("The upload to {host} failed: {why}. {ASIDE}")
}

/// A reader that says how much of a file has been read.
struct Counting<'a> {
    file: File,
    sent: u64,
    of: u64,
    last: u64,
    tell: &'a mut dyn FnMut(Step),
}

impl Read for Counting<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.file.read(buffer)?;
        self.sent += read as u64;
        // A few times a second, not for every block.
        if self.sent == self.of || self.sent - self.last >= (256 << 10) {
            self.last = self.sent;
            (self.tell)(Step::Sending { sent: self.sent, of: self.of });
        }
        Ok(read)
    }
}

/// Puts this build on the other computer and makes it current, as `plan_update` says. `exe` is this program, `helpers`
/// are where the programs made for other kinds of Linux are looked for (see `remote::helper_dirs`). A computer of a
/// kind that has no program to send gets nothing sent, and is told which one it needs.
pub fn update(
    job: &Job,
    ours: &Platform,
    exe: &Path,
    helpers: &[PathBuf],
    build: &str,
    tell: &mut dyn FnMut(Step),
) -> Result<Outcome, String> {
    tell(Step::Asking);
    let (there, gzip, target) = inspect(job)?;
    let theirs = there.platform.clone().ok_or_else(|| format!("{} did not say what kind of computer it is.", job.host))?;
    let plan = plan_update(&there, build)?;
    let windows = crate::remote_windows::is_dir(job.dir);
    let source = program_for(job.host, &theirs, ours, exe, helpers);
    let expected = if plan.send {
        let path = source?;
        let mut file = File::open(&path).map_err(|error| crate::io_words::cannot("read", path.display(), &error))?;
        let sum = integrity::fingerprint(&mut file).map_err(|error| crate::io_words::cannot("read", path.display(), &error))?;
        let size = file.metadata().map_err(|error| crate::io_words::cannot("read", path.display(), &error))?.len();
        tell(Step::Sending { sent: 0, of: size });
        let mut body = Counting { file, sent: 0, of: size, last: 0, tell };
        // The program goes compressed to a computer that has `gzip` to take it out (a Windows computer says nothing of it, and is sent it as it is).
        let squeeze = gzip && crate::host::can_squeeze() && !windows;
        let script = if windows {
            crate::remote_windows::send_verified(job.dir, &plan.build, size, Some(&sum), target.as_deref())
        } else {
            let taking = if squeeze { "gzip -dc" } else { "cat" };
            send_checked(job.dir, &plan.build, size, taking, &snapshot_guard(&there, target.as_deref()), Some(&sum), target.as_deref())
        };
        let done = job.ssh.put(&script, &mut crate::remote::on_the_wire(&mut body, squeeze))?;
        if done.code != 0 {
            return Err(match done.code {
                NOT_THE_BUILD | SHORT | STALE | DAMAGED => told(job.host, &done, &plan.build),
                _ => upload_failed(job.host, &done),
            });
        }
        Some(sum)
    } else if let Ok(path) = source
        && path.is_file()
    {
        Some(File::open(&path).and_then(|mut file| integrity::fingerprint(&mut file))
            .map_err(|error| crate::io_words::cannot("read", path.display(), &error))?)
    } else {
        None
    };
    if !plan.nothing {
        tell(Step::Switching);
    }
    switched(job, &plan, &there, false, expected.as_deref(), target.as_deref())
}

/// Goes back to the build that was current before the last update.
pub fn roll_back(job: &Job, tell: &mut dyn FnMut(Step)) -> Result<Outcome, String> {
    tell(Step::Asking);
    let (there, _, target) = inspect(job)?;
    let plan = plan_rollback(&there)?;
    if there.platform.is_none() {
        return Err(format!("{} did not say what kind of computer it is.", job.host));
    }
    tell(Step::Switching);
    switched(job, &plan, &there, true, None, target.as_deref())
}

/// Bind the separate connections to the same login and destination before creating any files.
fn target_guard(target: Option<&str>) -> String {
    target.map(|value| format!("[ \"$(uname -n):$(id -u):$dir\" = {} ] || exit {STALE}\n", quote(value))).unwrap_or_default()
}

/// A second SSH connection may see a different installation even with the same host alias.
fn snapshot_guard(there: &There, target: Option<&str>) -> String {
    let mut guard = target_guard(target);
    if let Some(platform) = &there.platform {
        guard.push_str("set -- $(uname -sm)\ncase $2 in arm64) arch=aarch64;; amd64) arch=x86_64;; *) arch=$2;; esac\n");
        guard.push_str(&format!("[ \"$1 $arch\" = {} ] || exit {STALE}\n", quote(&platform.says())));
    }
    for (link, target) in [("current", &there.current), ("previous", &there.previous)] {
        match target {
            Some(file) => guard.push_str(&format!("[ \"$(readlink {link})\" = {} ] || exit {STALE}\n", quote(file))),
            None => guard.push_str(&format!("[ ! -L {link} ] && [ ! -e {link} ] || exit {STALE}\n")),
        }
    }
    guard
}

/// The remote side may already have switched when the last reply is lost.
pub(crate) fn unverified(host: &str) -> String {
    tr_f!("Could not verify the active build on {host}. Check Settings, Computers before reconnecting. Roll back if needed.",
        host = crate::remote::one_line(host))
}

fn switched(job: &Job, plan: &Plan, there: &There, rolled_back: bool, expected: Option<&str>, target: Option<&str>) -> Result<Outcome, String> {
    // A successful rename alone cannot tell us what the next connection will launch.
    let script = if crate::remote_windows::is_dir(job.dir) {
        crate::remote_windows::switch_after_look(job.dir, plan, there, expected, target)
    } else {
        switch_checked(job.dir, plan, &snapshot_guard(there, target), expected)
    };
    let unconfirmed = || unverified(job.host);
    let done = job.ssh.run(&script).map_err(|why| format!("{} {why}", unconfirmed()))?;
    match done.code {
        0 if crate::remote::Build::of_answer(done.code, &done.stdout, &plan.build) == crate::remote::Build::Same => {}
        NOT_THE_BUILD | MISSING | STALE | DAMAGED => return Err(told(job.host, &done, &plan.build)),
        _ => return Err(unconfirmed()),
    }
    Ok(Outcome {
        build: plan.build.clone(),
        previous: plan.previous.as_deref().and_then(build_of).map(str::to_string),
        sent: plan.send,
        nothing: plan.nothing,
        rolled_back,
        pruned: plan.prune.len(),
    })
}

/// The program to send to a computer that is `theirs`: this one, when it is the kind of computer this runs on, and
/// otherwise the one made for it, found in one of `dirs`. A kind that has none is told which one it needs.
pub fn program_for(host: &str, theirs: &Platform, ours: &Platform, exe: &Path, dirs: &[PathBuf]) -> Result<PathBuf, String> {
    if theirs == ours {
        return Ok(exe.to_path_buf());
    }
    let wanted = theirs.file();
    // A Windows computer is sent the build made for it, `cursio-windows-x86_64.exe`, from the places that the builds for other kinds are looked for in:
    // the app of a Mac has it in its `remote` folder when it was bundled with one (`CURSIO_WINDOWS_EXE`), and a copy that was built with cargo has
    // none, so a person puts one there (or sets `CURSIO_HELPERS` to its folder).
    if theirs.os.eq_ignore_ascii_case("windows") {
        let name = format!("{wanted}.exe");
        return dirs.iter().map(|dir| dir.join(&name)).find(|path| path.is_file()).ok_or_else(|| {
            format!(
                "{host} is a {} computer, and this is a {} one: this program would not run there. It needs the build made for it, `{name}`, and it is \
                 not in this copy of Cursio: build it on a Windows computer (cargo build --release --no-default-features), and put it in the `remote` \
                 folder beside this program, or in the folder that `CURSIO_HELPERS` names. Nothing was sent.",
                theirs.says(),
                ours.says(),
            )
        });
    }
    match crate::remote::kind_of(&theirs.says()) {
        Some(kind) => {
            let name = format!("cursio-{kind}");
            dirs.iter().map(|dir| dir.join(&name)).find(|path| path.is_file()).ok_or_else(|| {
                // No build for Linux was found beside a Windows program: the same sentence as when the computer is set up, and nothing was sent either way.
                if ours.os.eq_ignore_ascii_case("windows") {
                    return format!("{} Nothing was sent.", crate::remote::linux_from_windows(host, &theirs.says(), &ours.says()));
                }
                format!(
                    "{host} is a {} computer, and this is a {} one: this program would not run there. It needs the headless build \
                     for it, `{name}`, and it is not in this copy of Cursio (./bundle.sh puts it in, once `rustup target add \
                     {}-unknown-linux-musl` has been run). Nothing was sent.",
                    theirs.says(),
                    ours.says(),
                    if theirs.arch == "aarch64" { "aarch64" } else { "x86_64" },
                )
            })
        }
        None => Err(format!(
            "{host} is a {} computer, and this is a {} one: this program would not run there, and no build of Cursio for it \
             comes with this copy. It needs `{wanted}`: build it on that computer (cargo build --release --no-default-features). \
             Nothing was sent.",
            theirs.says(),
            ours.says(),
        )),
    }
}

/// Script that streams an updated headless `cursio` binary into `$dir/cursio.new`, verifies its byte count
/// and `--build` stamp, and atomically renames `$dir/cursio.new` -> `$dir/cursio` (and `$dir/cursio-<build>` + `current`).
#[cfg(test)]
#[cfg(unix)]
pub fn atomic_install_script(dir: &str, build: &str, size: u64) -> String {
    let (build_q, file_q) = (quote(build), quote(&format!("cursio-{build}")));
    format!(
        "set -e; dir={dir}; mkdir -p \"$dir\"; tmp=\"$dir/cursio.new\"; \
         trap 'rm -f \"$tmp\"' EXIT; trap 'exit 1' HUP INT TERM; \
         cat > \"$tmp\"; \
         got=$(wc -c < \"$tmp\" | tr -d ' '); \
         if [ \"$got\" != '{size}' ]; then printf 'only %s of {size} bytes came\\n' \"$got\" >&2; exit {SHORT}; fi; \
         chmod 755 \"$tmp\"; \
         said=$(\"$tmp\" --build) || {{ printf '%s\\n' \"$said\" >&2; exit {NOT_THE_BUILD}; }}; \
         if [ \"$said\" != {build_q} ]; then printf '%s\\n' \"$said\" >&2; exit {NOT_THE_BUILD}; fi; \
         cp -f \"$tmp\" \"$dir/\"{file_q}; \
         mv -f \"$tmp\" \"$dir/cursio\"; \
         (cd \"$dir\" && rm -f .current.new && ln -s {file_q} .current.new && mv -f .current.new current)"
    )
}

/// Compares local and remote `CURSIO_BUILD` / architecture over `ssh` and streams/installs the updated
/// headless `cursio` binary atomically when needed.
#[allow(clippy::too_many_arguments)]
pub fn check_and_update_remote_with(
    ssh: &dyn Ssh,
    host: &str,
    ours: &Platform,
    exe: &Path,
    helpers: &[PathBuf],
    build: &str,
    dir: &str,
    tell: &mut dyn FnMut(Step),
) -> Result<Outcome, String> {
    let job = Job { ssh, host, dir };
    update(&job, ours, exe, helpers, build, tell)
}

/// `check_and_update_remote_with` for a Computer of the config: one that runs a program of its own (`runs_own_program`) is not asked
/// anything, and is told that the update did not change it (see the top of this file for why); any other is brought up to date.
#[allow(clippy::too_many_arguments)]
pub fn update_machine_with(
    machine: &crate::config::MachineConfig,
    ssh: &dyn Ssh,
    ours: &Platform,
    exe: &Path,
    helpers: &[PathBuf],
    build: &str,
    dir: &str,
    tell: &mut dyn FnMut(Step),
) -> Result<Updated, String> {
    if let Some(command) = runs_own_program(machine) {
        return Ok(Updated::Own(own_program_words(&machine.name, command)));
    }
    check_and_update_remote_with(ssh, &machine.host, ours, exe, helpers, build, dir, tell).map(Updated::Put)
}

/// Compares local `CURSIO_BUILD` and platform with `machine` over SSH, and streams/installs the updated
/// headless `cursio` binary atomically when the remote build differs. A Computer that runs a program of its own is not asked anything.
pub fn check_and_update_remote(machine: &crate::config::MachineConfig) -> Result<Updated, String> {
    if let Some(command) = runs_own_program(machine) {
        return Ok(Updated::Own(own_program_words(&machine.name, command)));
    }
    let exe = std::env::current_exe().map_err(|error| format!("cannot tell which program this is: {}", crate::io_words::why(&error)))?;
    let helpers = crate::remote::helper_dirs(&exe);
    let ours = Platform::own();
    let over = crate::remote::over(machine);
    let dir = dir_for(machine, std::env::var("CURSIO_REMOTE_DIR").ok());
    update_machine_with(machine, &over, &ours, &exe, &helpers, crate::build_stamp::build(), &dir, &mut |_| {})
}

/// The folder of the builds of a Computer as a word of the shell there, when `CURSIO_REMOTE_DIR` (a pipeline's, a test's) says `from_env`: a word of `sh`
/// for most Computers, and for a Windows one (`home_dir_of`) a Windows path, as written: a folder that is not one is not what a Windows computer can be
/// told, and the folder of `win_install` is used.
fn dir_for(machine: &crate::config::MachineConfig, from_env: Option<String>) -> String {
    let said = from_env.filter(|dir| !dir.trim().is_empty());
    if home_dir_of(machine) == HOME_DIR {
        return said.map_or_else(|| HOME_DIR.to_string(), |dir| quote(&dir));
    }
    said.filter(|dir| crate::remote_windows::is_dir(dir)).unwrap_or_else(|| home_dir_of(machine).to_string())
}

#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod windows_tests;
#[cfg(test)]
mod windows_window_tests;
#[cfg(test)]
mod wire_tests;
#[cfg(test)]
mod words_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;

    fn files(builds: &[&str]) -> Vec<String> {
        builds.iter().map(|build| format!("cursio-{build}")).collect()
    }

    fn there(current: Option<&str>, previous: Option<&str>, versions: &[&str]) -> There {
        There {
            platform: Platform::parse("Linux x86_64"),
            current: current.map(|build| format!("cursio-{build}")),
            previous: previous.map(|build| format!("cursio-{build}")),
            versions: files(versions),
        }
    }

    #[test]
    fn a_platform_is_told_from_what_uname_says_and_one_processor_has_one_name() {
        let linux = Platform::parse("Linux x86_64\n").unwrap();
        assert_eq!((linux.os.as_str(), linux.arch.as_str()), ("Linux", "x86_64"));
        assert_eq!(Platform::parse("Linux amd64"), Some(linux.clone()));
        // macOS says arm64 where Linux says aarch64: the same processor.
        assert_eq!(Platform::parse("Darwin arm64"), Platform::parse("Darwin aarch64"));
        assert_eq!(Platform::parse("Linux arm64").unwrap().file(), "cursio-linux-aarch64");
        assert_eq!(Platform::parse("Darwin x86_64").unwrap().file(), "cursio-darwin-x86_64");
        // What a login printed first is not it, and what is not two words is not a platform.
        assert_eq!(Platform::parse("Welcome to the box\nLast login: now\nLinux x86_64\n"), Some(linux));
        for not in ["", "  \n", "Linux", "Linux x86_64 extra", "Linux x86;64", "rm -rf /"] {
            assert_eq!(Platform::parse(not), None, "{not:?}");
        }
    }

    #[test]
    fn this_computer_is_a_platform_that_uname_names() {
        let ours = Platform::own();
        assert_ne!(ours.os, "unknown");
        assert_eq!(Platform::parse(&crate::remote::own_platform()), Some(ours));
    }

    #[test]
    fn a_build_is_a_word_for_a_file_name_and_the_file_says_which_build_it_holds() {
        for build in ["9d8b40f12", "9d8b40f12+0f0f0f0", "unknown", "v1.2.3-rc_1"] {
            assert!(is_build(build), "{build}");
            assert_eq!(build_of(&file_of(build).unwrap()), Some(build));
        }
        for not in ["", "..", ".hidden", "-rf", "a b", "a/b", "a;b", "a'b", "$(id)", "a\nb", &"x".repeat(41)] {
            assert!(!is_build(not), "{not:?}");
            assert_eq!(file_of(not), None, "{not:?}");
        }
        assert_eq!(build_of("cursio-"), None);
        assert_eq!(build_of("cursio-../x"), None);
        assert_eq!(build_of("other-abc"), None);
    }

    #[test]
    fn what_the_far_end_says_of_what_it_keeps_is_read_line_by_line() {
        let said = "Welcome\nplatform Linux aarch64\ncurrent cursio-bbb\nprevious cursio-aaa\nversion cursio-bbb\nversion cursio-aaa\n\
                    version cursio-aaa\nversion notours\nversion cursio-../etc\nversion cursio-old\n";
        let there = There::parse(said);
        assert_eq!(there.platform, Platform::parse("Linux arm64"));
        assert_eq!(there.current_build(), Some("bbb"));
        assert_eq!(there.previous_build(), Some("aaa"));
        // The newest first, once each, and only what is one of ours.
        assert_eq!(there.versions, files(&["bbb", "aaa", "old"]));
        // A link that points at what is not kept is not a build to go back to.
        let there = There::parse("current cursio-b\nprevious cursio-gone\nversion cursio-b\n");
        assert_eq!(there.previous_build(), None);
        assert_eq!(There::parse(""), There::default());
    }

    #[test]
    fn the_first_update_sends_the_build_and_makes_it_current_with_nothing_to_go_back_to() {
        let plan = plan_update(&There::default(), "bbb").unwrap();
        assert_eq!(plan, Plan { build: "bbb".into(), file: "cursio-bbb".into(), send: true, nothing: false, previous: None, prune: vec![], renew: false });
    }

    #[test]
    fn an_update_keeps_what_was_current_to_go_back_to_and_takes_away_what_is_older_than_the_last_three() {
        // Current is `d`, before it `c`, then `b` and `a`: `e` is new, so the three newest are e, d, c and `a`, `b` go.
        let kept = there(Some("d"), Some("c"), &["d", "c", "b", "a"]);
        let plan = plan_update(&kept, "e").unwrap();
        assert!(plan.send && !plan.nothing);
        assert_eq!(plan.previous.as_deref(), Some("cursio-d"));
        assert_eq!(plan.prune, files(&["b", "a"]));
        // Never what is current or previous, however old: a rolled back one is old, and still not taken away.
        let old = there(Some("a"), Some("z"), &["d", "c", "b", "a", "z"]);
        let plan = plan_update(&old, "e").unwrap();
        assert_eq!(plan.previous.as_deref(), Some("cursio-a"));
        assert_eq!(plan.prune, files(&["b", "z"]));
        for file in ["cursio-e", "cursio-a"] {
            assert!(!plan.prune.contains(&file.to_string()));
        }
    }

    #[test]
    fn the_build_that_is_current_already_is_not_sent_or_switched_and_one_that_is_kept_is_not_sent_again() {
        let plan = plan_update(&there(Some("b"), Some("a"), &["b", "a"]), "b").unwrap();
        assert!(plan.nothing && !plan.send);
        // Rolled back, and updated again to what was there: no new copy, the build is made the newest.
        let plan = plan_update(&there(Some("a"), Some("b"), &["b", "a"]), "b").unwrap();
        assert!(!plan.send && !plan.nothing && plan.renew);
        assert_eq!(plan.previous.as_deref(), Some("cursio-a"));
        // A build that is not a word is not sent.
        assert!(plan_update(&There::default(), "a b;rm -rf /").is_err());
    }

    #[test]
    fn going_back_swaps_what_is_current_with_what_was_before_and_needs_one_that_is_kept() {
        let plan = plan_rollback(&there(Some("b"), Some("a"), &["b", "a"])).unwrap();
        assert_eq!((plan.file.as_str(), plan.previous.as_deref()), ("cursio-a", Some("cursio-b")));
        assert!(!plan.send && plan.prune.is_empty() && !plan.renew);
        // Going back again is going forward.
        let again = plan_rollback(&there(Some("a"), Some("b"), &["b", "a"])).unwrap();
        assert_eq!(again.file, "cursio-b");
        // Nothing to go back to: none was kept, or it is gone.
        assert!(plan_rollback(&there(Some("b"), None, &["b"])).is_err());
        assert!(plan_rollback(&there(Some("b"), Some("a"), &["b"])).is_err());
    }

    #[test]
    fn pruning_keeps_the_newest_three_and_what_is_current_or_previous() {
        let all = files(&["e", "d", "c", "b", "a"]);
        assert_eq!(prune(&all, "cursio-e", Some("cursio-d")), files(&["b", "a"]));
        // A build that was gone back to is old, and is not taken away; nor is the one that was before it.
        assert_eq!(prune(&all, "cursio-a", Some("cursio-b")), Vec::<String>::new());
        assert_eq!(prune(&all[..3], "cursio-e", None), Vec::<String>::new());
    }

    #[test]
    fn what_is_sent_is_checked_before_it_is_renamed_and_current_is_not_touched_by_sending() {
        let script = send_script("\"$HOME/.cursio/bin\"", "9d8b40f12+0f0f0f0", 1234);
        // Written under a name of its own, counted, run, and only then renamed to the name of the build.
        let at = |needle: &str| script.find(needle).unwrap_or_else(|| panic!("{needle} is not in {script}"));
        assert!(at("cat > \"$tmp\"") < at("wc -c") && at("wc -c") < at("chmod 755") && at("chmod 755") < at("--build"));
        assert!(at("--build") < at("mv -f \"$tmp\""), "{script}");
        assert!(script.contains("'1234'") && script.contains("'9d8b40f12+0f0f0f0'"), "{script}");
        assert!(script.contains("trap 'rm -f \"$tmp\"' EXIT"), "what is half made is taken away");
        assert!(!script.contains("current") && !script.contains("previous"), "sending does not switch: {script}");
        assert!(script.ends_with("\"$dir/\"'cursio-9d8b40f12+0f0f0f0'"), "{script}");
    }

    #[test]
    fn the_switch_checks_the_build_first_and_makes_each_link_whole_before_it_is_named() {
        let plan = plan_update(&there(Some("d"), Some("c"), &["d", "c", "b", "a"]), "e").unwrap();
        let script = switch_script("\"$HOME/.cursio/bin\"", &plan);
        let at = |needle: &str| script.find(needle).unwrap_or_else(|| panic!("{needle} is not in {script}"));
        assert!(at("--build") < at("mv -f .previous.new previous"));
        assert!(at("mv -f .previous.new previous") < at("mv -f .current.new current"));
        assert!(at("mv -f .current.new current") < at("drop 'cursio-b'"), "what is old goes after the switch");
        assert!(script.contains("ln -s 'cursio-d' .previous.new") && script.contains("ln -s 'cursio-e' .current.new"), "{script}");
        // Each is its own command, so that one that fails ends it (a list of `&&` would not).
        assert!(!script.contains("&& mv") && !script.contains("&& ln"), "{script}");
        // What is current and previous after is never what is dropped.
        assert!(script.contains("readlink current") && script.contains("readlink previous"));
        // Nothing to take away, and no earlier one: no function, no `previous`.
        let first = switch_script("\"$HOME/.cursio/bin\"", &plan_update(&There::default(), "a").unwrap());
        assert!(!first.contains("drop") && !first.contains("previous"), "{first}");
        // A build that was kept and is chosen again is made the newest.
        let again = switch_script("d", &plan_update(&there(Some("a"), Some("b"), &["b", "a"]), "b").unwrap());
        assert!(again.contains("touch ./'cursio-b'"), "{again}");
    }

    /// Answers in place of the other computer, and says what it was asked.
    struct Recording {
        said: RefCell<Vec<String>>,
        /// What each call answers, in order: what it printed and the code it ended with.
        answers: RefCell<Vec<(i32, String, String)>>,
        got: RefCell<Vec<u8>>,
    }

    impl Recording {
        fn new(answers: &[(i32, &str, &str)]) -> Recording {
            let answers = answers.iter().rev().map(|(code, out, err)| (*code, out.to_string(), err.to_string())).collect();
            Recording { said: RefCell::new(Vec::new()), answers: RefCell::new(answers), got: RefCell::new(Vec::new()) }
        }

        fn answer(&self, script: &str) -> Result<Executed, String> {
            self.said.borrow_mut().push(script.to_string());
            let (code, stdout, stderr) = self.answers.borrow_mut().pop().expect("an answer for it");
            Ok(Executed { code, stdout, stderr })
        }
    }

    impl Ssh for Recording {
        fn run(&self, script: &str) -> Result<Executed, String> {
            self.answer(script)
        }

        fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
            let mut bytes = Vec::new();
            body.read_to_end(&mut bytes).map_err(|error| error.to_string())?;
            *self.got.borrow_mut() = bytes;
            self.answer(script)
        }

        fn get(&self, script: &str, _: &mut dyn std::io::Write) -> Result<Executed, String> {
            self.answer(script)
        }
    }

    #[cfg(unix)]
    fn write_executable(path: &Path, body: &str) {
        crate::testkit::stage::executable(path, body);
    }

    /// What is sent is the bytes of the file, which a Windows does not run: a file that is written whole, with the text as it is.
    #[cfg(windows)]
    fn write_executable(path: &Path, body: &str) {
        crate::testkit::stage_windows::shell_script(path, body);
    }

    fn program(name: &str, body: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-update-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cursio");
        write_executable(&path, body);
        path
    }

    #[test]
    fn an_update_asks_then_sends_then_switches_and_says_in_what_order() {
        let exe = program("order", "#!/bin/sh\necho bbb\n");
        let ours = Platform::parse("Linux x86_64").unwrap();
        let ssh = Recording::new(&[
            (0, "platform Linux x86_64\ncurrent cursio-aaa\nversion cursio-aaa\n", ""),
            (0, "", ""),
            (0, "bbb\n", ""),
        ]);
        let mut steps = Vec::new();
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let outcome = update(&job, &ours, &exe, &[], "bbb", &mut |step| steps.push(step)).unwrap();
        let said = ssh.said.borrow();
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(said[0].contains("uname -sm") && said[1].contains("cat >") && said[2].contains("mv -f .current.new current"));
        assert_eq!(*ssh.got.borrow(), std::fs::read(&exe).unwrap(), "what was sent is this program");
        assert_eq!(steps.first(), Some(&Step::Asking));
        assert!(matches!(steps.iter().rev().nth(1), Some(Step::Sending { sent, of }) if sent == of));
        assert_eq!(steps.last(), Some(&Step::Switching));
        assert_eq!((outcome.build.as_str(), outcome.previous.as_deref(), outcome.sent), ("bbb", Some("aaa"), true));
        let words = outcome.words("devbox");
        assert!(words.contains("Reconnect to use it") && words.contains("nothing there was ended") && words.contains("aaa"), "{words}");
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }

    #[test]
    fn what_came_wrong_is_not_switched_to() {
        let exe = program("wrong", "#!/bin/sh\necho aaa\n");
        let ours = Platform::parse("Linux x86_64").unwrap();
        // The far end ran what it was sent, and it said another build: the switch is never asked for.
        let ssh = Recording::new(&[(0, "platform Linux x86_64\n", ""), (NOT_THE_BUILD, "", "aaa\n")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let error = update(&job, &ours, &exe, &[], "bbb", &mut |_| {}).unwrap_err();
        assert!(error.contains("\"aaa\"") && error.contains("not build bbb") && error.contains("nothing was switched"), "{error}");
        assert_eq!(ssh.said.borrow().len(), 2, "no switch was asked for");
        // A copy that came short is told so, and nothing is switched either.
        let ssh = Recording::new(&[(0, "platform Linux x86_64\n", ""), (SHORT, "", "only 10 of 20 bytes came\n")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let error = update(&job, &ours, &exe, &[], "bbb", &mut |_| {}).unwrap_err();
        assert!(error.contains("came short") && error.contains("only 10 of 20"), "{error}");
        assert_eq!(ssh.said.borrow().len(), 2);
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }

    /// A disk that is full or a folder that the login may not write is the upload that failed (Tern 0.9.12: "SSH setup no longer asks you to sign
    /// in when a build download fails for another reason", `fix213`). The far shell's own words for them are the ones that `remote::needs_of`
    /// reads as a refused login (`Permission denied`: `Needs a login`, `Add your key to ...`) wherever a sentence with them is shown, so the words
    /// are told in `io_words`' and the sentence says upload.
    #[test]
    fn a_failed_upload_does_not_say_sign_in() {
        let exe = program("upload", "#!/bin/sh\necho bbb\n");
        let ours = Platform::parse("Linux x86_64").unwrap();
        for (said, why) in [
            ("mkdir: cannot create directory '/home/me/.cursio': Permission denied\n", "permission was denied"),
            ("sh: 1: cannot create /home/me/.cursio/bin/.cursio-new-41: Permission denied\n", "permission was denied"),
            ("cat: write error: No space left on device\n", "the disk is full"),
            ("cat: /home/me/.cursio/bin/.cursio-new-41: Read-only file system\n", "the disk is read-only"),
        ] {
            // The script ends with a code that is none of its own (`set -e` ends it with 1) when the far disk will not take the file.
            let ssh = Recording::new(&[(0, "platform Linux x86_64\n", ""), (1, "", said)]);
            let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
            let error = update(&job, &ours, &exe, &[], "bbb", &mut |_| {}).unwrap_err();
            assert!(error.contains("upload") && error.contains("me@devbox") && error.contains(why), "{said:?}: {error}");
            let lower = error.to_lowercase();
            assert!(!["sign in", "sign-in", "log in", "login"].iter().any(|word| lower.contains(word)), "{said:?}: {error}");
            assert_eq!(crate::remote::needs_of(&error), None, "{said:?} is read as something for a person to see to: {error}");
            assert!(error.contains("Nothing was switched"), "{error}");
            assert_eq!(ssh.said.borrow().len(), 2, "no switch was asked for");
        }
        // What has no words of its own here is still the upload that failed, in the far end's words, and is never made a refusal of the login.
        let ssh = Recording::new(&[(0, "platform Linux x86_64\n", ""), (2, "", "sh: 1: wc: not found\n")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let error = update(&job, &ours, &exe, &[], "bbb", &mut |_| {}).unwrap_err();
        assert!(error.starts_with("The upload to me@devbox failed: sh: 1: wc: not found."), "{error}");
        assert_eq!(crate::remote::needs_of(&error), None, "{error}");
        // A far end that said nothing is told by its code, still as the upload.
        let ssh = Recording::new(&[(0, "platform Linux x86_64\n", ""), (7, "", "  \n")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let error = update(&job, &ours, &exe, &[], "bbb", &mut |_| {}).unwrap_err();
        assert!(error.starts_with("The upload to me@devbox failed (it said 7)."), "{error}");
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_computer_of_another_kind_is_sent_nothing_and_told_which_build_it_needs() {
        let exe = program("kinds", "#!/bin/sh\necho bbb\n");
        let ours = Platform::parse("Darwin arm64").unwrap();
        let dir = exe.parent().unwrap().join("helpers");
        std::fs::create_dir_all(&dir).unwrap();
        // Linux with no program made for it in this copy.
        let ssh = Recording::new(&[(0, "platform Linux aarch64\n", "")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let error = update(&job, &ours, &exe, std::slice::from_ref(&dir), "bbb", &mut |_| {}).unwrap_err();
        assert!(error.contains("cursio-linux-aarch64") && error.contains("bundle.sh") && error.contains("Nothing was sent"), "{error}");
        assert_eq!(ssh.said.borrow().len(), 1, "only the question was asked");
        // A kind that has none at all: it says what file it needs.
        let ssh = Recording::new(&[(0, "platform Darwin x86_64\n", "")]);
        let job = Job { ssh: &ssh, host: "me@mini", dir: HOME_DIR };
        let error = update(&job, &ours, &exe, std::slice::from_ref(&dir), "bbb", &mut |_| {}).unwrap_err();
        assert!(error.contains("cursio-darwin-x86_64") && error.contains("cargo build"), "{error}");
        assert_eq!(ssh.said.borrow().len(), 1);
        // With the program there, it is the one that is sent, and not this one.
        std::fs::write(dir.join("cursio-linux-x86_64"), "for linux").unwrap();
        let ssh = Recording::new(&[(0, "platform Linux amd64\n", ""), (0, "", ""), (0, "bbb\n", "")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        update(&job, &ours, &exe, std::slice::from_ref(&dir), "bbb", &mut |_| {}).unwrap();
        assert_eq!(*ssh.got.borrow(), b"for linux");
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }

    #[test]
    fn an_update_to_what_runs_already_changes_nothing_and_going_back_asks_for_one_switch() {
        let exe = program("nothing", "#!/bin/sh\necho bbb\n");
        let ours = Platform::parse("Linux x86_64").unwrap();
        let ssh = Recording::new(&[(0, "platform Linux x86_64\ncurrent cursio-bbb\nversion cursio-bbb\n", ""), (0, "bbb\n", "")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let outcome = update(&job, &ours, &exe, &[], "bbb", &mut |_| {}).unwrap();
        assert!(outcome.nothing && ssh.said.borrow().len() == 2);
        assert!(outcome.words("devbox").contains("already"));
        let ssh = Recording::new(&[(0, "platform Linux x86_64\ncurrent cursio-bbb\nprevious cursio-aaa\nversion cursio-bbb\nversion cursio-aaa\n", ""), (0, "aaa\n", "")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        let outcome = roll_back(&job, &mut |_| {}).unwrap();
        assert!(outcome.rolled_back && outcome.build == "aaa" && outcome.previous.as_deref() == Some("bbb"));
        assert!(ssh.said.borrow()[1].contains("ln -s 'cursio-aaa' .current.new"));
        assert!(outcome.words("devbox").starts_with("Went back to build aaa"));
        // With nothing kept to go back to, nothing is asked beyond the question.
        let ssh = Recording::new(&[(0, "platform Linux x86_64\ncurrent cursio-bbb\nversion cursio-bbb\n", "")]);
        let job = Job { ssh: &ssh, host: "me@devbox", dir: HOME_DIR };
        assert!(roll_back(&job, &mut |_| {}).unwrap_err().contains("no earlier build"));
        assert_eq!(ssh.said.borrow().len(), 1);
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }

    /// A stand-in for ssh that runs what it is told to run here, in a home of its own.
    #[cfg(unix)]
    struct Standin {
        root: PathBuf,
        program: PathBuf,
    }

    #[cfg(unix)]
    impl Standin {
        #[cfg(unix)]
        fn new(name: &str) -> Standin {
            let root = std::env::temp_dir().join(format!("cursio-update-home-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("home")).unwrap();
            let program = root.join("ssh");
            write_executable(
                &program,
                &format!("#!/bin/sh\nfor last; do :; done; HOME='{}' exec sh -c \"exec $last\"\n", root.join("home").display()),
            );
            Standin { root, program }
        }

        fn over(&self) -> crate::remote::Over {
            let machine = crate::config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false };
            crate::remote::Over::standing_in(self.program.to_str().unwrap(), &machine)
        }

        fn bin(&self) -> PathBuf {
            self.root.join("home/.cursio/bin")
        }

        fn link(&self, name: &str) -> Option<String> {
            std::fs::read_link(self.bin().join(name)).ok().map(|target| target.to_string_lossy().into_owned())
        }

        fn builds(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(self.bin())
                .map(|dir| dir.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            names.sort();
            names
        }
    }

    #[cfg(unix)]
    impl Drop for Standin {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    // Stays on Unix: the far end is a POSIX `sh` that keeps the builds as links (`ln -s`, read back with `readlink`), and a Windows has no such link without the privilege for it.
    #[cfg(unix)]
    #[test]
    fn five_updates_against_a_computer_leave_three_builds_a_current_one_and_one_to_go_back_to() {
        let standin = Standin::new("five");
        let over = standin.over();
        let job = Job { ssh: &over, host: "me@devbox", dir: HOME_DIR };
        let here = Platform::own();
        let mut last = String::new();
        for build in ["b1", "b2", "b3", "b4", "b5"] {
            let exe = program(&format!("five-{build}"), &format!("#!/bin/sh\necho {build}\n"));
            let outcome = update(&job, &here, &exe, &[], build, &mut |_| {}).unwrap();
            assert_eq!((outcome.build.as_str(), outcome.sent), (build, true));
            last = build.to_string();
            // Each was made by its own name and is whole and runs.
            let file = standin.bin().join(format!("cursio-{build}"));
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o755);
            std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
            // The files get later times, which is what tells which is the newest.
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        assert_eq!(standin.link("current").as_deref(), Some("cursio-b5"));
        assert_eq!(standin.link("previous").as_deref(), Some("cursio-b4"));
        assert_eq!(standin.builds(), [".sha256-cursio-b3", ".sha256-cursio-b4", ".sha256-cursio-b5", "current", "cursio-b3", "cursio-b4", "cursio-b5", "previous"], "the older ones were taken away, and no half-made file is left");
        let there = look(&job).unwrap();
        assert_eq!(there.current_build(), Some("b5"));
        assert_eq!(there.versions, files(&["b5", "b4", "b3"]));
        assert_eq!(last, "b5");
        // What the connection starts is what current says.
        let said = std::process::Command::new(standin.bin().join("current")).arg("--build").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&said.stdout).trim(), "b5");
        // Going back, and then forward again.
        let back = roll_back(&job, &mut |_| {}).unwrap();
        assert_eq!((back.build.as_str(), back.previous.as_deref()), ("b4", Some("b5")));
        assert_eq!(standin.link("current").as_deref(), Some("cursio-b4"));
        let forth = roll_back(&job, &mut |_| {}).unwrap();
        assert_eq!(forth.build, "b5");
        assert_eq!(standin.link("current").as_deref(), Some("cursio-b5"));
    }

    // Stays on Unix: the far end is a POSIX `sh` that keeps the builds as links (`ln -s`, read back with `readlink`), and a Windows has no such link without the privilege for it.
    #[cfg(unix)]
    #[test]
    fn a_program_that_says_another_build_never_becomes_current_and_leaves_what_was_there_alone() {
        let standin = Standin::new("wrong");
        let over = standin.over();
        let job = Job { ssh: &over, host: "me@devbox", dir: HOME_DIR };
        let here = Platform::own();
        let good = program("wrong-good", "#!/bin/sh\necho good1\n");
        update(&job, &here, &good, &[], "good1", &mut |_| {}).unwrap();
        // Sent as `bad2`, it says `other`: the check there finds it out.
        let bad = program("wrong-bad", "#!/bin/sh\necho other\n");
        let error = update(&job, &here, &bad, &[], "bad2", &mut |_| {}).unwrap_err();
        assert!(error.contains("\"other\"") && error.contains("nothing was switched"), "{error}");
        assert_eq!(standin.link("current").as_deref(), Some("cursio-good1"));
        assert_eq!(standin.builds(), [".sha256-cursio-good1", "current", "cursio-good1"], "the one that was refused is not left, nor a half of it");
        // A program that does not run at all is refused the same way.
        std::fs::write(&bad, "not a program\n").unwrap();
        assert!(update(&job, &here, &bad, &[], "bad3", &mut |_| {}).is_err());
        assert_eq!(standin.builds(), [".sha256-cursio-good1", "current", "cursio-good1"]);
        for path in [good, bad] {
            std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
    }

    // Stays on Unix: the far end is a POSIX `sh` that keeps the builds as links (`ln -s`, read back with `readlink`), and a Windows has no such link without the privilege for it.
    #[cfg(unix)]
    #[test]
    fn a_connection_that_breaks_while_the_file_is_sent_leaves_nothing_in_its_place() {
        let standin = Standin::new("short");
        let over = standin.over();
        let job = Job { ssh: &over, host: "me@devbox", dir: HOME_DIR };
        let here = Platform::own();
        let good = program("short-good", "#!/bin/sh\necho good1\n");
        update(&job, &here, &good, &[], "good1", &mut |_| {}).unwrap();
        // The far end is told the size of the program, and fewer bytes came: a reader that fails is a connection that
        // broke, and what was there is as it was.
        struct Breaks(u32);
        impl Read for Breaks {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                if self.0 == 0 {
                    return Err(std::io::Error::other("the network went"));
                }
                self.0 -= 1;
                buffer[..4].copy_from_slice(b"#!/b");
                Ok(4)
            }
        }
        let error = over.put(&send_script(HOME_DIR, "bad", 1000), &mut Breaks(2)).unwrap_err();
        assert!(error.contains("broke"), "{error}");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(standin.link("current").as_deref(), Some("cursio-good1"));
        assert_eq!(standin.builds(), [".sha256-cursio-good1", "current", "cursio-good1"]);
        std::fs::remove_dir_all(good.parent().unwrap()).unwrap();
    }

    // Stays on Unix: the far end is a POSIX `sh` that keeps the builds as links (`ln -s`, read back with `readlink`), and a Windows has no such link without the privilege for it.
    #[cfg(unix)]
    #[test]
    fn computers_check_and_update_remote_and_atomic_install_script_stage_cursio_new_before_mv() {
        let script = atomic_install_script("\"$HOME/.cursio/bin\"", "9d8b40f12", 512);
        let at = |needle: &str| script.find(needle).unwrap_or_else(|| panic!("{needle} missing in {script}"));
        assert!(script.contains("tmp=\"$dir/cursio.new\""), "{script}");
        assert!(at("cat > \"$tmp\"") < at("chmod 755 \"$tmp\""));
        assert!(at("chmod 755 \"$tmp\"") < at("--build"));
        assert!(at("--build") < at("mv -f \"$tmp\" \"$dir/cursio\""));

        let standin = Standin::new("check-update");
        let over = standin.over();
        let here = Platform::own();
        let exe = program("check-update-bin", "#!/bin/sh\necho b99\n");
        let outcome = check_and_update_remote_with(&over, "me@devbox", &here, &exe, &[], "b99", HOME_DIR, &mut |_| {}).unwrap();
        assert!(outcome.sent && !outcome.nothing && outcome.build == "b99");
        assert_eq!(standin.link("current").as_deref(), Some("cursio-b99"));

        // Second check with same build is a no-op.
        let outcome2 = check_and_update_remote_with(&over, "me@devbox", &here, &exe, &[], "b99", HOME_DIR, &mut |_| {}).unwrap();
        assert!(outcome2.nothing && !outcome2.sent);
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }

    // Stays on Unix: the far end is a POSIX `sh` that keeps the builds as links (`ln -s`, read back with `readlink`), and a Windows has no such link without the privilege for it.
    #[cfg(unix)]
    #[test]
    fn a_computer_with_a_command_of_its_own_is_left_alone_and_one_without_is_updated_as_before() {
        let standin = Standin::new("by-command");
        let over = standin.over();
        let here = Platform::own();
        let exe = program("by-command-bin", "#!/bin/sh\necho b77\n");
        let machine = |command: Option<&str>| crate::config::MachineConfig {
            name: "devbox".into(),
            host: "me@devbox".into(),
            command: command.map(str::to_string),
            ssh_args: Vec::new(),
            watch: false,
        };
        let go = |command: Option<&str>| update_machine_with(&machine(command), &over, &here, &exe, &[], "b77", HOME_DIR, &mut |_| {}).unwrap();
        // A program of its own is run there, so nothing is put in the folder of the builds, and nothing is said to be up to date.
        assert_eq!(go(Some("/opt/cursio/bin/cursio")), Updated::Own(own_program_words("devbox", "/opt/cursio/bin/cursio")));
        assert!(standin.builds().is_empty(), "{:?}", standin.builds());
        // With none (or one that is only spaces) the build is put in the managed place, and the next ask finds it there.
        let Updated::Put(first) = go(None) else { panic!("not put") };
        assert!(first.sent && !first.nothing && first.build == "b77");
        assert_eq!(standin.link("current").as_deref(), Some("cursio-b77"));
        let Updated::Put(again) = go(Some("  ")) else { panic!("not put") };
        assert!(again.nothing && !again.sent);
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }
}

#[cfg(test)]
#[path = "remote_update_name_tests.rs"]
mod name_tests;
