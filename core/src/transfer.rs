//! Sending a file to another computer, and fetching one from it.
//!
//! The bytes go over the one channel that Cursio already has that can carry them: an ssh that runs `cat` there (see
//! `remote::Ssh`), the way a program is put there for an update. `scp` and `sftp` were not used: they are more programs
//! to be there (and to be told apart in a test), they take the options of the user's ssh config by their own rules,
//! and they say how far they have come only to a terminal, where this counts the bytes that it moves itself, which is
//! what a progress row and a cancel need. `far` answers questions a line at a time and cannot carry a file.
//!
//! What is done is careful, in this order: the far end is asked what is at the place (a file that is there is not
//! written over without a yes, a link is not written over at all, a folder that is not there is not made, a file over
//! 200 MB is not moved without a yes, a computer that has no program to sum a file is not moved to or from), and what it
//! said is kept in the plan (`Guard`). When the person has said yes the scripts look at that again before they move
//! anything: it is the same computer, the folder is the one that was looked at, and the file that is there is the one that
//! was said yes to. The bytes are written to a name of their own beside the place, counted against what was asked, summed,
//! and only then put in place: a file that was not there is put by a link that fails when something was made there in the
//! meantime, and one that was is replaced by one rename. A cancel, a connection that broke, a file that came short or
//! different and a place that changed leave nothing behind, and what was there is as it was. One thing a broken connection
//! hides is the end: it may break after the far end has put the file in place and before it could say so. A send whose whole
//! file had gone then looks at the place (`after_lost_answer`), and again for as long as a part of the file is beside it, for the
//! far end goes on with what it was given after the connection is lost: a file there with the size and the sum that were sent is
//! the answer and a success, anything else is said as it stands, and nothing is sent again or written over by itself.

use crate::remote::{Executed, Ssh, quote};
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::{self, Read, Seek, Write};
use crate::os_fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// A file larger than this is not moved without a yes.
pub const BIG: u64 = 200 << 20;
/// What the script that receives a file ends with when fewer bytes came than were sent.
const SHORT: i32 = 43;
/// What a script ends with when the place is not what the plan looked at: a file was made there, the one that was is not the same, the folder is another.
const CHANGED: i32 = 44;
/// What a script ends with when the computer that answers is not the one that was asked.
const ELSEWHERE: i32 = 45;
/// What the script that receives a file ends with when what came is not what was sent.
const DIFFERS: i32 = 46;

/// Which way a file goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// From this Mac to the other computer.
    Send,
    /// From the other computer to this Mac.
    Fetch,
}

/// What is at a place on the far end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Nothing,
    File(u64),
    Folder,
    /// A device, a socket, a pipe.
    Other,
}

/// The program that sums a file on the far end, which is what a copy is checked against. A computer that has none of them is not moved to or from: the
/// bytes would be counted and never checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sum {
    Sha256sum,
    Shasum,
    /// The `sha256` of the BSDs.
    Sha256,
    Openssl,
}

impl Sum {
    /// The program that `stat_script` named. Only these four words are ever put into a script.
    fn of(word: &str) -> Option<Sum> {
        match word {
            "sha256sum" => Some(Sum::Sha256sum),
            "shasum" => Some(Sum::Shasum),
            "sha256" => Some(Sum::Sha256),
            "openssl" => Some(Sum::Openssl),
            _ => None,
        }
    }

    /// Words of a script that print the sum of the file that `file` (a quoted word) names, as 64 hex digits and nothing else.
    fn command(self, file: &str) -> String {
        match self {
            Sum::Sha256sum => format!("sha256sum < {file} | cut -d' ' -f1"),
            Sum::Shasum => format!("shasum -a 256 < {file} | cut -d' ' -f1"),
            Sum::Sha256 => format!("sha256 -q < {file}"),
            Sum::Openssl => format!("openssl dgst -sha256 < {file} | sed 's/^.*= *//'"),
        }
    }
}

/// Whether this is what a program prints for the sum of a file: 64 hex digits.
fn is_sum(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// What `stat_script` said of a path there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat {
    pub kind: Kind,
    /// Whether the folder it is in is there.
    pub parent_is_folder: bool,
    /// The path as the far end has it, with `~` made the home folder.
    pub path: String,
    /// Whether the last name of the path is a link (`kind` is what it leads to).
    pub link: bool,
    /// What the far end calls itself and its account (`who`): the same words every time it is asked, whatever the name that it was reached by.
    pub who: Option<String>,
    /// What tells the file that is there from another at the same place: where it is kept, its size and the time it changed.
    pub ident: Option<String>,
    /// The folder the path is in, as the disk has it: links on the way followed.
    pub real: Option<String>,
    /// The program that sums a file there, when there is one.
    pub sum: Option<Sum>,
}

/// Makes the path in `p` a full one: `~` is the home folder, and a path with no beginning is taken from it.
const RESOLVE: &str = "case \"$p\" in \"~\") p=\"$HOME\";; \"~/\"*) p=\"$HOME/${p#\"~/\"}\";; /*) ;; *) p=\"$HOME/$p\";; esac;";

/// Words of a script that print what tells the file at `$p` from another there (GNU `stat` first, and then the one of the BSDs and macOS): the disk and the place on it, the size
/// and the time of change. What is a link is looked through, so that a file that is swapped for another by a link is told, and one that changed in place is too.
const IDENT: &str = "stat -L -c '%d:%i:%s:%Y' -- \"$p\" 2>/dev/null || stat -L -f '%d:%i:%z:%m' -- \"$p\" 2>/dev/null";

/// The test, in a script, that this is the computer that was asked about: what it calls itself, the account and its home.
const WHO: &str = "\"$(uname -n 2>/dev/null)|$(id -u 2>/dev/null)|$HOME\"";

/// Asks what is at a path there (`~` is the home folder), and what the far end is and has. Changes nothing.
pub fn stat_script(path: &str) -> String {
    format!(
        "p={}; {RESOLVE} \
         if [ -L \"$p\" ]; then echo link; fi; \
         if [ -d \"$p\" ]; then echo folder; elif [ -f \"$p\" ]; then printf 'file %s\\n' \"$(wc -c < \"$p\" | tr -d ' ')\"; \
         elif [ -e \"$p\" ]; then echo other; else echo nothing; fi; \
         d=$(dirname -- \"$p\"); if [ -d \"$d\" ]; then echo 'parent folder'; else echo 'parent none'; fi; \
         printf 'path %s\\n' \"$p\"; printf 'who %s\\n' {WHO}; \
         i=$({IDENT}); if [ -n \"$i\" ]; then printf 'ident %s\\n' \"$i\"; fi; \
         r=$(cd -P -- \"$d\" 2>/dev/null && pwd -P); if [ -n \"$r\" ]; then printf 'real %s\\n' \"$r\"; fi; \
         if command -v sha256sum >/dev/null 2>&1; then echo 'tool sha256sum'; elif command -v shasum >/dev/null 2>&1; then echo 'tool shasum'; \
         elif command -v sha256 >/dev/null 2>&1; then echo 'tool sha256'; elif command -v openssl >/dev/null 2>&1; then echo 'tool openssl'; \
         else echo 'tool none'; fi",
        quote(path)
    )
}

impl Stat {
    /// What `stat_script` printed. Lines that are not its own (a login's talk) are not read; what has no path is no answer. The blanks round the words
    /// before a path are let go, the path is not: a blank at the end of a name is a letter of it, and the file that has it is not the file without it.
    pub fn parse(said: &str) -> Option<Stat> {
        let (mut kind, mut parent, mut path) = (None, false, None);
        let (mut link, mut who, mut ident, mut real, mut sum) = (false, None, None, None, None);
        for line in said.lines().map(str::trim_start) {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match (word.trim_end(), rest.trim_end()) {
                ("folder", "") => kind = Some(Kind::Folder),
                ("nothing", "") => kind = Some(Kind::Nothing),
                ("other", "") => kind = Some(Kind::Other),
                ("file", size) => kind = size.trim().parse().ok().map(Kind::File).or(kind),
                ("link", "") => link = true,
                ("parent", "folder") => parent = true,
                ("path", _) if rest.starts_with('/') => path = Some(rest.to_string()),
                ("who", _) if !rest.is_empty() => who = Some(rest.to_string()),
                ("real", _) if rest.starts_with('/') => real = Some(rest.to_string()),
                ("ident", words) if !words.is_empty() && words.len() <= 100 && words.bytes().all(|byte| byte.is_ascii_digit() || byte == b':' || byte == b'-') => {
                    ident = Some(words.to_string());
                }
                ("tool", name) => sum = Sum::of(name),
                _ => {}
            }
        }
        Some(Stat { kind: kind?, parent_is_folder: parent, path: path?, link, who, ident, real, sum })
    }
}

/// Receives a file on its input under a name of its own beside the place it goes to, and puts it there when it is what it should be. What is half made
/// is removed whatever happens. The name is made by `mktemp` (a file that is new, private to its owner and never a link): a name worked out from the
/// process number could be guessed by another user of a shared folder, who would make a link of it to a file of the person's, and `cat >` would write
/// through it. Nothing is made before the computer is known to be the one that was asked and the folder the one that was looked at. The input is the sum
/// of the file on a line, and then the file: what came is counted against `size` and summed, and a sum that is not the one said ends it. Then the place
/// is looked at once more: a file that was not there is put by a link, which fails when something was made there in the meantime, and one that was is
/// put by a rename when it is still the one that was said yes to.
///
/// After a disconnect even stderr may be a broken pipe. Ignore SIGPIPE in the receiver so a short-read diagnostic cannot kill the shell before its EXIT cleanup.
pub fn receive_script(path: &str, size: u64, guard: &Guard) -> String {
    let who = quote(&guard.who);
    let folder = guard.real.as_ref().map_or(String::new(), |real| {
        format!(
            "r=$(cd -P -- \"$d\" 2>/dev/null && pwd -P) || r=; \
             if [ \"$r\" != {} ]; then echo 'the folder is not the one that was looked at' >&2; exit {CHANGED}; fi; ",
            quote(real)
        )
    });
    let sum = guard.sum.command("\"$tmp\"");
    let put = match &guard.place {
        Place::Nothing => format!(
            "if [ -e \"$p\" ] || [ -L \"$p\" ]; then echo 'something was put there while you looked' >&2; exit {CHANGED}; fi; \
             if ln \"$tmp\" \"$p\" 2>/dev/null; then rm -f \"$tmp\"; \
             else mv -n \"$tmp\" \"$p\"; if [ -e \"$tmp\" ]; then echo 'something was put there while you looked' >&2; exit {CHANGED}; fi; fi"
        ),
        Place::File { ident } => format!(
            "if [ -L \"$p\" ] || [ ! -f \"$p\" ]; then echo 'what is there is not the file that was looked at' >&2; exit {CHANGED}; fi; {}mv -f \"$tmp\" \"$p\"",
            same_file(ident)
        ),
    };
    format!(
        "set -e; p={}; {RESOLVE} \
         if [ {WHO} != {who} ]; then echo 'this is not the computer that was asked about' >&2; exit {ELSEWHERE}; fi; \
         d=$(dirname -- \"$p\"); b=$(basename -- \"$p\"); {folder}tmp=$(mktemp \"$d/.$b.cursio-part-XXXXXX\"); \
         trap 'rm -f \"$tmp\"' EXIT; trap 'exit 1' HUP INT TERM; trap '' PIPE; \
         IFS= read -r want; cat > \"$tmp\"; \
         got=$(wc -c < \"$tmp\" | tr -d ' '); \
         if [ \"$got\" != '{size}' ]; then printf 'only %s of {size} bytes came\\n' \"$got\" >&2; exit {SHORT}; fi; \
         sum=$({sum}); \
         if [ \"$sum\" != \"$want\" ]; then echo 'what came is not what was sent' >&2; exit {DIFFERS}; fi; \
         {put}",
        quote(path)
    )
}

/// The words of a script that end it when the file at `$p` is not the one that has `ident`: nothing, where the far end could not tell one from another.
fn same_file(ident: &str) -> String {
    if ident.is_empty() {
        return String::new();
    }
    format!("now=$({IDENT}); if [ \"$now\" != {} ]; then echo 'the file there changed while you looked' >&2; exit {CHANGED}; fi; ", quote(ident))
}

/// Prints a file, after the sum of it on the line of what it prints of itself (standard error): what comes is held to that when it has come. Nothing is read
/// before the computer is known to be the one that was asked, and the file the one that was said yes to.
pub fn read_script(path: &str, guard: &Guard) -> String {
    let who = quote(&guard.who);
    let ident = match &guard.place {
        Place::File { ident } => same_file(ident),
        Place::Nothing => String::new(),
    };
    let sum = guard.sum.command("\"$p\"");
    format!(
        "p={}; {RESOLVE} \
         if [ {WHO} != {who} ]; then echo 'this is not the computer that was asked about' >&2; exit {ELSEWHERE}; fi; \
         if [ ! -f \"$p\" ]; then echo 'what is there is not the file that was looked at' >&2; exit {CHANGED}; fi; \
         {ident}want=$({sum}); printf 'sum %s\\n' \"$want\" >&2; exec cat -- \"$p\"",
        quote(path)
    )
}

/// A thing that a person is asked before it is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Confirm {
    /// There is a file at the place already, and it would be replaced.
    Overwrite(String),
    /// The file is larger than `BIG`.
    Big(u64),
}

impl Confirm {
    /// The question, in words.
    pub fn words(&self) -> String {
        match self {
            Confirm::Overwrite(path) => tr_f!("{path} is there already. Replace it?", path = path),
            Confirm::Big(size) => tr_f!("This file is {size}. Move it?", size = crate::figures::size_words(*size)),
        }
    }
}

/// What was at the place a fetch goes to when its plan was made. The yes that the person gave was for that: when the file has
/// come, what is there is looked at again, and anything else is not written over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    Nothing,
    /// A file, a link or whatever it is (not a folder: that stops the plan), by its kind, size and time of change.
    Something { kind: u32, size: u64, modified: Option<std::time::SystemTime> },
}

impl Seen {
    fn of(meta: &std::fs::Metadata) -> Seen {
        use crate::os_fs::MetadataExt as _;
        Seen::Something { kind: meta.mode() & 0o170_000, size: meta.len(), modified: meta.modified().ok() }
    }

    /// What is at `path` now: a link is itself and not what it points at, because it is the link that a rename replaces.
    fn at(path: &Path) -> Seen {
        std::fs::symlink_metadata(path).map_or(Seen::Nothing, |meta| Seen::of(&meta))
    }
}

/// What was at the place on the far end when the plan was made: for a send the place the file goes to, for a fetch the file that is fetched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Nothing,
    /// A file, and what told it from another at the place (`Stat::ident`, empty when the far end could not tell).
    File { ident: String },
}

/// What the scripts of a move hold the far end to before they move anything, so that what is done is what the person looked at: the computer that answers is
/// the one that was asked, the folder is the one that was looked at, the place is what it was, and what came is what was sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guard {
    /// What the far end called itself and its account when it was asked (`Stat::who`).
    pub who: String,
    /// The program that sums a file there.
    pub sum: Sum,
    pub place: Place,
    /// For a send: the folder it goes into, as the disk has it.
    pub real: Option<String>,
}

/// What is to be done, once it is known where to and what the far end holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub direction: Direction,
    /// Where it comes from and where it goes: a path here and a path there, in the order of the direction.
    pub from: String,
    pub to: String,
    pub size: u64,
    /// What is to be said yes to before it is moved.
    pub confirm: Vec<Confirm>,
    /// For a fetch: what was at `to` here when it was planned. A send has none: the far end looks at the place itself, in the script that puts the file there.
    pub seen: Option<Seen>,
    /// What the far end was when it was asked, and what it held.
    pub guard: Guard,
    /// How the computer was reached when it was asked (`target_of`): a plan is for that one, and not for what the name of the computer has come to mean since.
    pub target: String,
}

impl Plan {
    /// The same plan, for the computer that is reached as `target` says.
    pub fn for_target(mut self, target: String) -> Plan {
        self.target = target;
        self
    }
}

/// How a computer is reached, as one text: the host, the options of ssh and the command. A plan is held to it when it is gone on with, because a Computer
/// that was edited between the question and the yes is not the one that was looked at.
pub fn target_of(machine: &crate::config::MachineConfig) -> String {
    let mut parts = vec![machine.host.clone()];
    parts.extend(machine.ssh_args.iter().cloned());
    parts.push(machine.command.clone().unwrap_or_default());
    parts.join("\u{1f}")
}

/// Where a move goes, for the person to read before it begins and while it goes: the two computers, the full folders, the name and the size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub name: String,
    pub size: u64,
    pub from_computer: String,
    pub from_folder: String,
    pub to_computer: String,
    pub to_folder: String,
}

impl Plan {
    /// The route of this plan, with `computer` for the other computer and `this` for this one, in the words of a sentence.
    pub fn route(&self, computer: &str, this: &str) -> Route {
        let (from_computer, to_computer, from_folder, to_folder) = match self.direction {
            Direction::Send => (this, computer, folder_here(&self.from), folder_there(&self.to)),
            Direction::Fetch => (computer, this, folder_there(&self.from), folder_here(&self.to)),
        };
        let name = match self.direction {
            Direction::Send => Path::new(&self.from).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            Direction::Fetch => base_of(&self.from).to_string(),
        };
        Route { name, size: self.size, from_computer: from_computer.to_string(), from_folder, to_computer: to_computer.to_string(), to_folder }
    }
}

/// The folder that a path of this computer is in.
fn folder_here(path: &str) -> String {
    Path::new(path).parent().map(|folder| folder.display().to_string()).unwrap_or_default()
}

/// The folder that a path of the far end is in.
fn folder_there(path: &str) -> String {
    match path.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) => "/".to_string(),
        Some((folder, _)) => folder.to_string(),
        None => String::new(),
    }
}

/// Whether what a far end called a file is a name that can be a file here: one name, not a place, nothing in it that is
/// a control. What parts the names of a place here is a separator of this system (a `\` on Windows, which reads it as a `/`), and a colon makes a name a
/// drive or a stream of another file on Windows (`C:x`, `a:b`): a name with one of them is a place, as it is where the far end said it. A Windows also takes the dots and the spaces off the end of
/// a name (`a.` is `a`): a file put in place under such a name would be another file there, and the person told that it is at a place that it is not.
pub fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(crate::os_paths::separators())
        && !(cfg!(windows) && (name.contains(':') || name.ends_with(['.', ' '])))
        && !name.chars().any(char::is_control)
        && name.len() <= 255
}

/// Whether this system keeps `name` for one of its devices, so that no file is made under it: on Windows `nul`, `con`, `prn`, `aux`, `com0` to `com9` and `lpt0` to `lpt9`, the console's `conin$` and `conout$`
/// and the ports with a superscript digit, in any case and with any ending after a dot (`nul.txt` is `nul`). It is the table that the places which name a file or a folder from a word ask
/// (`os_fs::names_a_device`), and the plan, the place and the list that is offered all ask it here, so that what is offered is what a plan is made for. A Mac or a Linux keeps no name for a device, and there
/// every name is a name.
fn is_kept_for_a_device(name: &str) -> bool {
    cfg!(windows) && crate::os_fs::names_a_device(name)
}

/// The words that say why `name` is kept for a device, where it is: the ones that the Files panel says of the same name (`io_words::device_words`). None where this system keeps no such name.
fn why_kept_for_a_device(name: &str) -> Option<String> {
    if cfg!(windows) { crate::os_fs::device_named(name).map(|device| crate::io_words::device_words(&device)) } else { None }
}

/// A refusal with its reason after it where there is one: the sentence that says no stays as it was, and the reason is a sentence of its own.
fn with_reason(refusal: String, why: Option<String>) -> String {
    match why {
        Some(why) => format!("{refusal} {why}."),
        None => refusal,
    }
}

fn base_of(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

fn stat_of(ssh: &dyn Ssh, host: &str, path: &str) -> Result<Stat, String> {
    let done = ssh.run(&stat_script(path))?;
    if done.code != 0 {
        return Err(failed(host, &done));
    }
    Stat::parse(&done.stdout).ok_or_else(|| tr_f!("{host} did not answer as it should.", host = host))
}

/// What a receive that was given less than it was told to expect said of it: the line that the far script prints (`receive_script`), and not what ssh or a login said round it (a warning about its key, a banner), which is
/// no word of why the file came short. What was said whole when that line is not there.
fn short_words(stderr: &str) -> &str {
    stderr.lines().map(str::trim).find(|line| line.starts_with("only ") && line.ends_with(" bytes came")).unwrap_or_else(|| stderr.trim())
}

fn failed(host: &str, done: &Executed) -> String {
    let said = done.stderr.trim();
    if said.is_empty() { tr_f!("{host} could not do it (it said {code})", host = host, code = done.code) } else { tr_f!("{host} could not do it: {said}", host = host, said = said) }
}

/// What it takes to send `local` to `typed` on the far end: a folder there that is named gets the file under its own name;
/// a name that is a file is written over (with a yes); a name that is nothing, in a folder that is there, is made. A folder
/// that is not there is not made, and neither is anything that is not a file or a folder.
pub fn prepare_send(ssh: &dyn Ssh, host: &str, local: &Path, typed: &str) -> Result<Plan, String> {
    let name = local.file_name().and_then(|name| name.to_str()).filter(|name| is_file_name(name)).ok_or(tr!("That is not a file that can be sent."))?;
    let meta = std::fs::metadata(local).map_err(|error| crate::io_words::cannot("read", local.display(), &error))?;
    if !meta.is_file() {
        return Err(tr_f!("{path} is not a file: only files are sent.", path = local.display()));
    }
    if typed.trim().is_empty() {
        return Err(tr!("Say where on that computer it goes: a folder, or a name.").to_string());
    }
    let first = stat_of(ssh, host, typed.trim())?;
    let (target, confirm_overwrite) = match first.kind {
        Kind::Folder => {
            let inside = format!("{}/{name}", first.path.trim_end_matches('/'));
            let second = stat_of(ssh, host, &inside)?;
            match second.kind {
                Kind::Nothing => (second, false),
                Kind::File(_) => (second, true),
                Kind::Folder => return Err(tr_f!("{inside} is a folder there: choose another name.", inside = inside)),
                Kind::Other => return Err(tr_f!("{inside} is not a file there, and is not written over.", inside = inside)),
            }
        }
        Kind::File(_) => (first, true),
        Kind::Nothing if typed.trim().ends_with('/') => {
            return Err(tr_f!("The folder {folder} is not there on {host}. Cursio does not make folders: make it there first.", folder = first.path, host = host));
        }
        Kind::Nothing if first.parent_is_folder => (first, false),
        Kind::Nothing => {
            let folder = first.path.rsplit_once('/').map_or("", |(folder, _)| folder);
            return Err(tr_f!("The folder {folder} is not there on {host}. Cursio does not make folders: make it there first.", folder = folder, host = host));
        }
        Kind::Other => return Err(tr_f!("{path} is not a file or a folder there, and is not written over.", path = first.path)),
    };
    // A link at the place is neither what is looked at nor what a rename would leave: the rename replaces the link, and the file that it leads to stays.
    if target.link {
        return Err(tr_f!("{path} is a link there, and is not written over.", path = target.path));
    }
    let guard = guard_of(&target, host, Place::of(&target))?;
    let size = meta.len();
    let mut confirm = Vec::new();
    if confirm_overwrite {
        confirm.push(Confirm::Overwrite(target.path.clone()));
    }
    if size > BIG {
        confirm.push(Confirm::Big(size));
    }
    Ok(Plan {
        direction: Direction::Send,
        from: local.to_string_lossy().into_owned(),
        to: target.path,
        size,
        confirm,
        seen: None,
        guard,
        target: String::new(),
    })
}

impl Place {
    /// What was at the place that `stat` says.
    fn of(stat: &Stat) -> Place {
        match stat.kind {
            Kind::File(_) => Place::File { ident: stat.ident.clone().unwrap_or_default() },
            _ => Place::Nothing,
        }
    }
}

/// What the far end said of itself, as the scripts of the move hold it to. A far end that did not say who it is, or that has no program to sum a file with, is not
/// moved to or from: what came could not be told from what was sent.
fn guard_of(stat: &Stat, host: &str, place: Place) -> Result<Guard, String> {
    let who = stat.who.clone().ok_or_else(|| tr_f!("{host} did not answer as it should.", host = host))?;
    let sum = stat.sum.ok_or_else(|| {
        tr_f!("{host} has no program that sums a file (sha256sum, shasum, sha256 or openssl), so what comes could not be checked. Nothing was moved.", host = host)
    })?;
    Ok(Guard { who, sum, place, real: stat.real.clone() })
}

/// What it takes to fetch `typed` from the far end into the folder `into` here: it must be a file there, and the folder
/// must be there (none is made); a file of that name here is written over only with a yes.
pub fn prepare_fetch(ssh: &dyn Ssh, host: &str, typed: &str, into: &Path) -> Result<Plan, String> {
    if typed.trim().is_empty() {
        return Err(tr!("Say which file on that computer.").to_string());
    }
    let found = stat_of(ssh, host, typed.trim())?;
    let size = match found.kind {
        Kind::File(size) => size,
        Kind::Folder => return Err(tr_f!("{path} is a folder: only files are fetched.", path = found.path)),
        Kind::Nothing => return Err(tr_f!("There is no file {path} on {host}.", path = found.path, host = host)),
        Kind::Other => return Err(tr_f!("{path} is not a file there.", path = found.path)),
    };
    let name = base_of(&found.path);
    // A name that this system keeps for a device is no name for a file either: it is refused as the others are, before the person is asked anything and before anything is made here.
    if !is_file_name(name) || is_kept_for_a_device(name) {
        return Err(with_reason(tr_f!("{path} has a name that cannot be a file here.", path = found.path), why_kept_for_a_device(name)));
    }
    // The far end only puts the home folder in front of what was typed, so the last name is the one that was typed. One that answers
    // with another name is not the file that was asked about, and a name it picked is not made a file here (`.bash_profile` for `notes.txt`).
    if name != base_of(typed.trim()) {
        return Err(tr_f!("{host} did not answer as it should.", host = host));
    }
    if !into.is_dir() {
        return Err(tr_f!("The folder {folder} is not there. Cursio does not make folders: make it first.", folder = into.display()));
    }
    let guard = Guard { real: None, ..guard_of(&found, host, Place::of(&found))? };
    let target = into.join(name);
    let mut confirm = Vec::new();
    let mut seen = Seen::Nothing;
    match std::fs::symlink_metadata(&target) {
        Ok(meta) if meta.is_dir() => return Err(tr_f!("{path} is a folder here: choose another folder.", path = target.display())),
        Ok(meta) => {
            seen = Seen::of(&meta);
            confirm.push(Confirm::Overwrite(target.to_string_lossy().into_owned()));
        }
        Err(_) => {}
    }
    if size > BIG {
        confirm.push(Confirm::Big(size));
    }
    Ok(Plan {
        direction: Direction::Fetch,
        from: found.path,
        to: target.to_string_lossy().into_owned(),
        size,
        confirm,
        seen: Some(seen),
        guard,
        target: String::new(),
    })
}

/// Why a transfer did not finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The person ended it. Nothing is left of it.
    Cancelled,
    Said(String),
}

impl Failure {
    pub fn words(&self) -> String {
        match self {
            Failure::Cancelled => tr!("Canceled. Nothing was left behind.").to_string(),
            Failure::Said(said) => said.clone(),
        }
    }
}

/// Moves bytes, counts them, and stops when it is told to.
struct Watching<'a, T> {
    inner: T,
    done: u64,
    cancel: &'a AtomicBool,
    tell: &'a mut dyn FnMut(u64),
    last: u64,
    /// For the reader of a file that is sent: how long the file is (`with_size`), so that a cancel that comes once all of it was read is not the end of it.
    whole: Option<u64>,
    /// Whether the byte that is not the file's was given (`read`).
    spoiled: bool,
}

impl<'a, T> Watching<'a, T> {
    fn new(inner: T, cancel: &'a AtomicBool, tell: &'a mut dyn FnMut(u64)) -> Self {
        Watching { inner, done: 0, cancel, tell, last: 0, whole: None, spoiled: false }
    }

    fn with_size(mut self, size: u64) -> Self {
        self.whole = Some(size);
        self
    }

    fn counted(&mut self, bytes: usize) {
        self.done += bytes as u64;
        if self.done - self.last >= (128 << 10) {
            self.last = self.done;
            (self.tell)(self.done);
        }
    }

    fn check(&self) -> io::Result<()> {
        if self.cancel.load(Ordering::SeqCst) { Err(io::Error::other("cancelled")) } else { Ok(()) }
    }
}

impl<T: Read> Read for Watching<'_, T> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if let Err(stopped) = self.check() {
            // All of the file has been read, and the person ends the send while the last of it is on its way. Ending the copy here would close the far end's input where a whole
            // file ends, and the far end would put the file in place and say so a moment after the person was told that nothing was left behind. One byte more than the far end
            // was told to expect makes it refuse, as it refuses a file that came short (`SHORT`). The byte is not the file's: it is not counted and nothing is told of it.
            if self.whole == Some(self.done) && !self.spoiled && !buffer.is_empty() {
                self.spoiled = true;
                buffer[0] = 0;
                return Ok(1);
            }
            return Err(stopped);
        }
        let read = self.inner.read(buffer)?;
        self.counted(read);
        Ok(read)
    }
}

impl<T: Write> Write for Watching<'_, T> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.check()?;
        let written = self.inner.write(buffer)?;
        self.counted(written);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Sums what is read from `file` to its end, and says so when `cancel` is set while it is read. The sum is what the far end holds what it receives to.
fn sum_of(file: &mut File, cancel: &AtomicBool) -> Result<String, Failure> {
    let mut sha = Sha256::new();
    let mut chunk = vec![0_u8; 256 << 10];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(Failure::Cancelled);
        }
        let read = file.read(&mut chunk).map_err(|error| Failure::Said(crate::io_words::why(&error)))?;
        if read == 0 {
            break;
        }
        sha.update(&chunk[..read]);
    }
    Ok(sha.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Sends the file of `plan`. `tell` is given how many bytes have gone, now and then; `cancel` set ends it, and nothing is put in place after it, even when it comes with the last of the file
/// (`Watching`). A cancel that comes once the far end has been given all of the file and its end is too late to stop it: what is at the place decides what the person is told. The file is summed
/// first, and the sum goes before it: the far end sums what it receives and puts it in place only when the two are the same, so that a file that changed while it was read, or bytes that were
/// damaged on the way, are not put in place. A file that is not the size it had when the person looked is not sent.
pub fn send(ssh: &dyn Ssh, host: &str, plan: &Plan, cancel: &AtomicBool, tell: &mut dyn FnMut(u64)) -> Result<(), Failure> {
    send_patiently(ssh, host, plan, cancel, tell, far_patience(plan.size))
}

/// `send`, with how long to wait for a far end that is still at the file once the connection to it has failed (`after_lost_answer`).
fn send_patiently(ssh: &dyn Ssh, host: &str, plan: &Plan, cancel: &AtomicBool, tell: &mut dyn FnMut(u64), patience: Duration) -> Result<(), Failure> {
    let mut file = File::open(&plan.from).map_err(|error| Failure::Said(crate::io_words::cannot("read", &plan.from, &error)))?;
    let meta = file.metadata().map_err(|error| Failure::Said(crate::io_words::cannot("read", &plan.from, &error)))?;
    if !meta.is_file() {
        return Err(Failure::Said(tr_f!("{path} is not a file: only files are sent.", path = plan.from)));
    }
    let size = meta.len();
    if size != plan.size {
        return Err(Failure::Said(tr_f!(
            "{path} changed while you looked: it is {now} now and was {then}. It was not sent.",
            path = plan.from,
            now = crate::figures::size_words(size),
            then = crate::figures::size_words(plan.size)
        )));
    }
    let sum = sum_of(&mut file, cancel)?;
    file.rewind().map_err(|error| Failure::Said(crate::io_words::cannot("read", &plan.from, &error)))?;
    let mut body = io::Cursor::new(format!("{sum}\n").into_bytes()).chain(Watching::new(file, cancel, tell).with_size(size));
    let done = ssh.put(&receive_script(&plan.to, size, &plan.guard), &mut body);
    let reader = body.into_inner().1;
    // The far end can have put the file in place without a word of it coming back only when all of the file was read for it: less than that came short there, and nothing was put in place.
    let whole_gone = reader.done >= size;
    // A cancel that ended the reader is the person's: the far end was made to refuse what came. One that came after the far end had been given all of the file and its end is too late for that, and what is at
    // the place says what became of the file.
    let cancelled = cancel.load(Ordering::SeqCst);
    let ended = cancelled && (!whole_gone || reader.spoiled);
    match done {
        Err(_) if ended => Err(Failure::Cancelled),
        Err(said) if whole_gone => after_lost_answer(ssh, host, plan, &sum, said, cancel, patience),
        Err(said) => Err(Failure::Said(said)),
        Ok(done) if done.code == 0 => Ok(()),
        Ok(done) if done.code == SHORT => Err(Failure::Said(tr_f!(
            "The file came short to {host} ({said}): it was not put in place, and nothing was left there. The file may have changed while it was sent.",
            host = host,
            said = short_words(&done.stderr)
        ))),
        Ok(done) if done.code == DIFFERS => Err(Failure::Said(tr_f!(
            "What came to {host} is not what was sent (the sums differ): it was not put in place, and nothing was left there. The file may have changed while it was sent.",
            host = host
        ))),
        Ok(done) if done.code == CHANGED => Err(Failure::Said(tr_f!(
            "The place on {host} changed while you looked: nothing was put there, and what was there is as it was. Send it again to see what is there now.",
            host = host
        ))),
        Ok(done) if done.code == ELSEWHERE => Err(Failure::Said(tr_f!("{host} is not the computer that was asked about any more: nothing was sent.", host = host))),
        // The far script was ended from outside (a hangup, as the far system gives to what a login left behind) with a status of its own, and a hangup that comes once the file is put in place ends it as
        // it ends one that comes before: the place is looked at, and a file there that is the one that was sent is a success.
        Ok(_) if whole_gone && landed(ssh, host, plan, &sum) == Landed::Same => Ok(()),
        Ok(done) => Err(Failure::Said(failed(host, &done))),
    }
}

/// Looks at the place that a send went to once the answer to it was lost with the whole file on its way: what `stat_script` says of the place, the sum of what is there when it is a file of the
/// size that was sent, and `busy` when the part of a file that goes there (`receive_script`) is in the folder still: a receiving script that is at work has it, and removes it or puts it in place. It
/// changes nothing.
fn landed_script(plan: &Plan) -> String {
    let sum = plan.guard.sum.command("\"$p\"");
    format!(
        "{}; if [ -f \"$p\" ] && [ ! -L \"$p\" ] && [ \"$(wc -c < \"$p\" | tr -d ' ')\" = '{}' ]; then printf 'sum %s\\n' \"$({sum})\"; fi; \
         b=$(basename -- \"$p\"); for f in \"$d\"/.\"$b\".cursio-part-*; do if [ -e \"$f\" ]; then echo busy; break; fi; done",
        stat_script(&plan.to),
        plan.size
    )
}

/// What a look at the place of a send found, once the answer to the send was lost.
#[derive(Debug, PartialEq, Eq)]
enum Landed {
    /// A file is there that has the size and the sum that were sent.
    Same,
    /// Nothing is there.
    Nothing,
    /// The file that was there when the plan was made is there still, as it was.
    Kept,
    /// Something else is there: another file, a folder, a link.
    Other,
    /// The place could not be looked at (why).
    Unknown(String),
    /// Neither the file that was sent nor anything else is there, and the far end was still at work on it when the look ended (`settled`).
    Busy,
}

/// Looks once at the place that `plan` sent to and says what is there, held to the sum that was sent, and whether a receiving script of the far end was at work beside it (`landed_script`). What answers must be
/// the computer that the plan was made with.
fn look(ssh: &dyn Ssh, host: &str, plan: &Plan, sum: &str) -> (Landed, bool) {
    let done = match ssh.run(&landed_script(plan)) {
        Ok(done) if done.code == 0 => done,
        Ok(done) => return (Landed::Unknown(failed(host, &done)), false),
        Err(why) => return (Landed::Unknown(why), false),
    };
    let busy = done.stdout.lines().any(|line| line.trim() == "busy");
    let looked = Stat::parse(&done.stdout).filter(|stat| stat.who.as_deref() == Some(plan.guard.who.as_str()));
    let Some(stat) = looked else { return (Landed::Unknown(tr_f!("{host} did not answer as it should.", host = host)), false) };
    let found = match stat.kind {
        Kind::Nothing if !stat.link => Landed::Nothing,
        Kind::File(there) if !stat.link && there == plan.size && sum_said(&done.stdout).as_deref() == Some(sum) => Landed::Same,
        Kind::File(_) if !stat.link && matches!(&plan.guard.place, Place::File { ident } if !ident.is_empty() && stat.ident.as_deref() == Some(ident.as_str())) => Landed::Kept,
        _ => Landed::Other,
    };
    (found, busy)
}

/// What is at the place of a send once, as it is when the far script that ended with a status of its own has ended (`send`).
fn landed(ssh: &dyn Ssh, host: &str, plan: &Plan, sum: &str) -> Landed {
    look(ssh, host, plan, sum).0
}

/// What is at the place of a send when the far end is no longer at work on it. A receiving script does not end with the connection that fed it: a login that is cut off leaves what it ran behind, and the rename
/// of a long file comes after the sum of it was taken, which can be after the look. So a place that has nothing, or the file that was there, while the part of a file is beside it is looked at again, a little
/// later each time, until the part is gone: what it became is then the answer. When `patience` is used up or the person ends the wait (`cancel`) it is `Landed::Busy`. What else is found (the file that
/// was sent, something else, no answer at all) is the answer at once.
fn settled(ssh: &dyn Ssh, host: &str, plan: &Plan, sum: &str, cancel: &AtomicBool, patience: Duration) -> Landed {
    let began = std::time::Instant::now();
    let mut looks = 0_u64;
    loop {
        let (found, busy) = look(ssh, host, plan, sum);
        if !busy || !matches!(found, Landed::Nothing | Landed::Kept) {
            return found;
        }
        let left = patience.saturating_sub(began.elapsed());
        if cancel.load(Ordering::SeqCst) || left.is_zero() {
            return Landed::Busy;
        }
        looks += 1;
        std::thread::sleep(Duration::from_secs(looks.min(5)).min(left));
    }
}

/// How long a send waits for a far end that is still at its file once the connection to it has failed: what the sum of a file there takes to be told, with room to spare, and no more than ten minutes.
fn far_patience(size: u64) -> Duration {
    Duration::from_secs((10 + size / (20 << 20)).min(600))
}

/// A send that failed once all of the file had been read for ssh (`lost` is what ssh said). The far end may have put the file in place and been cut off before it could say so, or may be putting it there still, so the
/// place is looked at (`settled`, which waits up to `patience` for a far end that is at work): a file there that has the size and the sum that were sent is a success, and anything else is said as it stands.
/// Nothing is sent again here and nothing is written over: sending it again is the person's, and asks first where a file is. A small file is read whole before a connection that never came up has failed, so the words
/// say that the connection broke while the file was sent and never when. A person who ended the send (`cancel`) after all of the file had gone is told that it was ended when nothing was put in place, and what is
/// put there is a success all the same.
fn after_lost_answer(ssh: &dyn Ssh, host: &str, plan: &Plan, sum: &str, lost: String, cancel: &AtomicBool, patience: Duration) -> Result<(), Failure> {
    let to = &plan.to;
    let stands = match settled(ssh, host, plan, sum, cancel, patience) {
        Landed::Same => return Ok(()),
        Landed::Nothing | Landed::Kept if cancel.load(Ordering::SeqCst) => return Err(Failure::Cancelled),
        Landed::Nothing => tr_f!(
            "The connection to {host} broke while the file was being sent. The place was looked at: nothing is at {to}, so the file was not put in place. Send it again.",
            host = host,
            to = to
        ),
        Landed::Kept => tr_f!(
            "The connection to {host} broke while the file was being sent. The place was looked at: the file that was at {to} is still there as it was, and the new one was not put in place. Send it again to replace it.",
            host = host,
            to = to
        ),
        Landed::Other => tr_f!(
            "The connection to {host} broke while the file was being sent. The place was looked at: what is at {to} now is not what was sent, and it was not written over. Look at it, then send again.",
            host = host,
            to = to
        ),
        Landed::Unknown(why) => tr_f!(
            "The connection to {host} broke while the file was being sent, and the place could not be looked at ({why}). The file may or may not be in place at {to}: look at it before you send it again. A send asks first where a file is.",
            host = host,
            to = to,
            why = why.lines().next().unwrap_or_default()
        ),
        Landed::Busy => tr_f!(
            "The connection to {host} broke while the file was being sent, and {host} was still checking it when the place was looked at: it may be put in place at {to} in a moment. Look at it there before you send it again. A send asks first where a file is.",
            host = host,
            to = to
        ),
    };
    Err(Failure::Said(format!("{stands}\n\n{lost}")))
}

/// What is said of files that were dropped on a tab of the far end, which sends each to the folder the tab is in. A file
/// that is there already or is large is not sent: a drop is not a yes, and the settings ask. When the person ends the sending
/// (`cancel`) the file that was on its way is ended and the files after it are not started: each would end the same way, after a
/// look at the far end for nothing. What was sent before is told, and the file that was ended.
pub fn upload_dropped(ssh: &dyn Ssh, host: &str, files: &[PathBuf], folder: &str, cancel: &AtomicBool) -> String {
    let inside = format!("{}/", folder.trim_end_matches('/'));
    let (mut sent, mut said) = (Vec::new(), Vec::new());
    for file in files {
        let name = file.file_name().map_or_else(|| file.display().to_string(), |name| name.to_string_lossy().into_owned());
        match prepare_send(ssh, host, file, &inside) {
            Err(why) => said.push(format!("{name}: {why}")),
            Ok(plan) if !plan.confirm.is_empty() => {
                said.push(tr_f!(
                    "{name} was not sent. {question} Send it from the computer's row in the settings, which asks first.",
                    name = name,
                    question = plan.confirm[0].words()
                ))
            }
            Ok(plan) => match send(ssh, host, &plan, cancel, &mut |_| {}) {
                Ok(()) => sent.push(name),
                Err(failure) => {
                    said.push(format!("{name}: {}", failure.words()));
                    if failure == Failure::Cancelled {
                        break;
                    }
                }
            },
        }
    }
    if !sent.is_empty() {
        said.insert(0, tr_f!("Sent {names} to {host}:{inside}", names = sent.join(", "), host = host, inside = inside));
    }
    said.join(" ")
}

/// The sendings of dropped files that are on their way, ended together by the computer they go to: every sending to a computer is given the same flag, which the
/// window sets when the person lets go of that computer (cancels its connecting, or closes its tab). A sending that starts after that has a flag of its own.
#[derive(Default)]
pub struct Sendings(std::collections::HashMap<String, std::sync::Arc<AtomicBool>>);

impl Sendings {
    /// The flag for a sending to `machine`: the one that the sendings on their way to it have.
    pub fn flag(&mut self, machine: &str) -> std::sync::Arc<AtomicBool> {
        self.0.entry(machine.to_string()).or_default().clone()
    }

    /// The person let go of `machine`: what is on its way to it is ended (`send` says `Cancelled`), and a sending after this one is given a flag that nobody has set.
    pub fn end(&mut self, machine: &str) {
        if let Some(flag) = self.0.remove(machine) {
            flag.store(true, Ordering::SeqCst);
        }
    }
}

/// Sums what is written through it, as it goes by, and keeps what the disk said when it would not take it: the copy then ends with the words of the disk, and
/// not with those of a connection that broke.
struct Summing<T> {
    inner: T,
    sha: Sha256,
    part: PathBuf,
    refused: Option<String>,
}

impl<T: Write> Write for Summing<T> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let written = match self.inner.write(buffer) {
            Ok(written) => written,
            Err(error) => {
                self.refused.get_or_insert_with(|| crate::io_words::cannot("write", self.part.display(), &error));
                return Err(error);
            }
        };
        self.sha.update(&buffer[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// The sum that the far end said of the file before it printed it (`read_script`), when it said one that is a sum.
fn sum_said(stderr: &str) -> Option<String> {
    stderr.lines().filter_map(|line| line.trim().strip_prefix("sum ")).map(str::trim).rfind(|text| is_sum(text)).map(str::to_ascii_lowercase)
}

/// What a fetch that failed said, less the line in which the far end gave the sum of the file (`read_script` prints it first, before the file goes): it is a number that tells a person nothing of why the
/// fetch failed, and a connection that was cut off part way had it among its words.
fn without_sum_line(said: &str) -> String {
    said.lines().filter(|line| !line.trim().strip_prefix("sum ").is_some_and(|text| is_sum(text.trim()))).collect::<Vec<_>>().join("\n")
}

/// Fetches the file of `plan`: it is written beside the place it goes to, under a name of its own, summed as it comes, and renamed when it has all
/// come and is what the far end said it is.
pub fn fetch(ssh: &dyn Ssh, host: &str, plan: &Plan, cancel: &AtomicBool, tell: &mut dyn FnMut(u64)) -> Result<(), Failure> {
    fetch_onto(ssh, host, plan, cancel, tell, &|file| -> Box<dyn Write> { Box::new(file) })
}

/// What the name of a part leaves room for after the head of the file's name: the dot before it, `.cursio-part-`, the number of the process (ten digits at most), a dash and the number of the part (twenty at
/// most), and a few to spare. The longest name that a disk takes is 255 bytes and a file may have it, and the part beside it carries the same name and more: a name with less room than this left is cut short
/// in the part's name (`atomic_file::piece_stem`), where the whole of it was refused as `the name is not allowed` for a file that had a good name.
const PART_ROOM: usize = 48;

/// Makes the part of a fetch: a file under a name that begins with `start` and is free, beside the place. The part is this fetch's alone: one that a program still held when an earlier fetch of the file
/// gave up is taken away later (`atomic_file::take_away`), and a name that this process used before would refuse every fetch of the file until then, so each part has a number. A name is taken all the same
/// when a process that was cut off in the middle of a fetch had the number of this one (a Windows gives the number of a process that has ended to the next one that starts): what that one left is not
/// taken away, for the parts of a process that runs are its own, so the name is stepped over and the person is not told of it. What comes from another computer is the person's, and is private until they
/// say otherwise: the file that is made for it is not readable by others while it comes, nor after.
fn make_part(folder: &Path, start: &str) -> io::Result<(PathBuf, File)> {
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut taken = 0;
    loop {
        let part = folder.join(format!("{start}{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && taken < 1_000 => taken += 1,
            opened => return opened.map(|file| (part, file)),
        }
    }
}

/// `fetch` with what the part of the file is written to: the file that was made for it, or a stand-in for a disk that has no room left (a test's).
fn fetch_onto(ssh: &dyn Ssh, host: &str, plan: &Plan, cancel: &AtomicBool, tell: &mut dyn FnMut(u64), disk: &dyn Fn(File) -> Box<dyn Write>) -> Result<(), Failure> {
    let target = PathBuf::from(&plan.to);
    // A place that no file can be put at (no folder, no name, a name that the system keeps for a device) is turned away before the folder is touched: no part is made, and none that an earlier try left is taken away.
    let place_name = target.file_name().and_then(|name| name.to_str());
    let (Some(folder), Some(name)) = (target.parent(), place_name.filter(|name| !is_kept_for_a_device(name))) else {
        return Err(Failure::Said(with_reason(tr_f!("{path} is not a place a file can go to.", path = plan.to), place_name.and_then(why_kept_for_a_device))));
    };
    // The part of an earlier fetch of this file that was cut off with its process (a kill, a crash, a power cut) is nobody's now, and stays in the person's folder for good.
    let start = format!(".{}.cursio-part-", crate::atomic_file::piece_stem(name, PART_ROOM));
    crate::atomic_file::clear_pieces_of_dead(folder, &start);
    let (part, file) = make_part(folder, &start)
        .map_err(|error| Failure::Said(tr_f!("cannot write in {folder}: {why}", folder = folder.display(), why = crate::io_words::why(&error))))?;
    // A Windows does not take away a part that a program holds (a virus scanner that is looking at it): it is kept for the next write of the process to ask for again.
    let gone = |failure: Failure| {
        crate::atomic_file::take_away(&part);
        failure
    };
    let summing = Summing { inner: io::BufWriter::new(disk(file)), sha: Sha256::new(), part: part.clone(), refused: None };
    let mut sink = Watching::new(summing, cancel, tell);
    let done = ssh.get(&read_script(&plan.from, &plan.guard), &mut sink);
    let flushed = sink.flush();
    let written = sink.done;
    let sum_here: String = sink.inner.sha.finalize_reset().iter().map(|byte| format!("{byte:02x}")).collect();
    let refused = sink.inner.refused.take();
    drop(sink);
    let said = match done {
        Err(_) if cancel.load(Ordering::SeqCst) => return Err(gone(Failure::Cancelled)),
        // All of the file came and it is the sum that the far end said before it sent it: a connection that failed only where the status of the far end was to come lost nothing that the file needs, and the
        // person is not made to fetch it again. What is said of how it ended is read as the words of a fetch that ended well, and the checks below hold it to the same sum and size.
        Err(said) if refused.is_none() && written == plan.size && sum_said(&said).as_deref() == Some(sum_here.as_str()) => said,
        Err(said) => {
            let said = without_sum_line(&said);
            // A connection that ended with nothing else said is told as every other is.
            let said = if said.trim().is_empty() { crate::remote::explain("", host) } else { said.trim().to_string() };
            return Err(gone(Failure::Said(refused.unwrap_or(said))));
        }
        Ok(done) if done.code == CHANGED => {
            return Err(gone(Failure::Said(tr_f!(
                "{path} changed on {host} while you looked: it was not fetched. Fetch it again to see what it is now.",
                path = plan.from,
                host = host
            ))));
        }
        Ok(done) if done.code == ELSEWHERE => {
            return Err(gone(Failure::Said(tr_f!("{host} is not the computer that was asked about any more: nothing was fetched.", host = host))));
        }
        Ok(done) if done.code != 0 => return Err(gone(Failure::Said(failed(host, &Executed { stderr: without_sum_line(&done.stderr), ..done })))),
        Ok(done) => done.stderr,
    };
    if let Err(error) = flushed {
        return Err(gone(Failure::Said(crate::io_words::cannot("write", part.display(), &error))));
    }
    if written != plan.size {
        return Err(gone(Failure::Said(tr_f!(
            "{written} bytes came and {size} were expected: the file changed on {host} while it was fetched, or the connection broke. It was not put in place.",
            written = written,
            size = plan.size,
            host = host
        ))));
    }
    // What came is what the far end summed before it sent it: a file that changed in place, or bytes that were damaged on the way, are not put in place.
    if sum_said(&said).as_deref() != Some(sum_here.as_str()) {
        return Err(gone(Failure::Said(tr_f!(
            "What came from {host} is not what it has (the sums differ): it was not put in place. The file may have changed while it was fetched.",
            host = host
        ))));
    }
    // The cancel that came with the last bytes is the person's: nothing is put in place after it.
    if cancel.load(Ordering::SeqCst) {
        return Err(gone(Failure::Cancelled));
    }
    // The yes was given for what was there when the plan was made, minutes ago perhaps: a file that was made or changed since is not
    // taken away by a rename that has no say in it.
    let changed = || {
        Failure::Said(tr_f!("{path} changed while you looked: what came was not put in place. Fetch it again to see what is there now.", path = target.display()))
    };
    let not_put = |error: io::Error| Failure::Said(tr_f!("cannot put {path} in place: {why}", path = target.display(), why = crate::io_words::why(&error)));
    match &plan.seen {
        // Where nothing was, something may have been made since, and a rename would take it away: the part is made a second name of the place, which the system refuses then.
        Some(Seen::Nothing) => match put_where_nothing_was(&part, &target) {
            Ok(true) => Ok(()),
            Ok(false) => Err(gone(changed())),
            Err(error) => Err(gone(not_put(error))),
        },
        Some(seen) if Seen::at(&target) != *seen => Err(gone(changed())),
        _ => crate::os_fs::rename_over(&part, &target).map_err(|error| gone(not_put(error))),
    }
}

/// Puts the part where nothing was: as a second name of it, which the system refuses when something has been made there since (false), and then the first name is
/// taken away. A disk that has no second names (a card, a share) is given the rename after one more look at the place.
fn put_where_nothing_was(part: &Path, target: &Path) -> io::Result<bool> {
    match std::fs::hard_link(part, target) {
        Ok(()) => {
            crate::atomic_file::take_away(part);
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(_) if Seen::at(target) != Seen::Nothing => Ok(false),
        Err(_) => crate::os_fs::rename_over(part, target).map(|()| true),
    }
}

// ---- the path that is typed, and what the far disk offers for it -------------------------------------------------------

/// A path that is being typed, in the folder that is done and the beginning of the name that is not: `~/code/ap` is
/// (`~/code/`, `ap`). Nothing of the folder is changed, so that what is offered goes back after it as it was typed.
pub fn split_typed(typed: &str) -> (&str, &str) {
    match typed.rfind('/') {
        Some(at) => typed.split_at(at + 1),
        None => ("", typed),
    }
}

/// The folder to ask the far end about, for the folder part of what is typed (`~/code/`, `/etc/`, `code/`, or nothing): home when
/// it is nothing, `~` is home, and a path with no beginning is taken from it. None when home is needed and not known.
pub fn folder_to_list(folder: &str, home: Option<&str>) -> Option<String> {
    let home = home.map(|home| home.trim_end_matches('/'));
    let folder = folder.trim();
    let list = if folder.is_empty() || folder == "~" || folder == "~/" {
        home?.to_string()
    } else if let Some(rest) = folder.strip_prefix("~/") {
        format!("{}/{}", home?, rest.trim_end_matches('/'))
    } else if folder.starts_with('/') {
        let trimmed = folder.trim_end_matches('/');
        if trimmed.is_empty() { "/".to_string() } else { trimmed.to_string() }
    } else {
        format!("{}/{}", home?, folder.trim_end_matches('/'))
    };
    Some(list)
}

/// What a folder holds that begins with what is typed after its last `/`, as the whole line it would make: folders end in
/// `/`. Folders come first, and what begins with a dot is left out unless a dot is typed. At most `most`. A name that cannot be a file here is left out, and so is a file that this system keeps the name of
/// for a device: a plan turns it away (`prepare_fetch`), so what is offered is what a plan is made for. A folder of such a name is offered, for the file that is fetched is the one in it. The list does not
/// know which way a file goes, so a send does not have such a file offered either: its name can still be typed.
pub fn offered(typed: &str, items: &[(String, bool)], most: usize) -> Vec<String> {
    let (folder, begun) = split_typed(typed);
    let mut found: Vec<(&String, bool)> = items
        .iter()
        .filter(|(name, dir)| name.starts_with(begun) && is_file_name(name) && (*dir || !is_kept_for_a_device(name)) && (begun.starts_with('.') || !name.starts_with('.')))
        .map(|(name, dir)| (name, *dir))
        .collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    found.into_iter().take(most).map(|(name, dir)| format!("{folder}{name}{}", if dir { "/" } else { "" })).collect()
}

/// What Tab puts: the longest beginning that all the offers share (the offer itself when it is one).
pub fn common(offers: &[String]) -> Option<String> {
    let first = offers.first()?;
    let mut end = first.len();
    for other in &offers[1..] {
        end = end.min(first.bytes().zip(other.bytes()).take_while(|(a, b)| a == b).count());
    }
    while !first.is_char_boundary(end) {
        end -= 1;
    }
    Some(first[..end].to_string())
}

/// The names that the far end says: a name is a file here where it is one name of this system, and what it prints of a place is read to its last letter.
#[cfg(test)]
#[path = "transfer_far_names_tests.rs"]
mod far_names_tests;

/// What a far end that is the computer `devbox` and sums files says of itself, after what it says of a place (the stand-ins of the tests add it to every answer).
#[cfg(any(test, test_support))]
pub const FAR_FACTS: &str = "who devbox|501|/home/me\ntool sha256sum\n";

/// Files dropped on a tab of another computer, and the person ending the sending: what comes after the file that was ended is not started.
#[cfg(test)]
#[path = "transfer_drop_cancel_tests.rs"]
mod drop_cancel_tests;

/// What a move is held to before it puts anything in place: the computer that was asked, the place that was looked at, the sum of what was sent. A move that is cut off, finds the place
/// changed or does not add up leaves what was there as it was, and nothing of its own.
#[cfg(all(test, unix))]
#[path = "transfer_guard_tests.rs"]
mod guard_tests;

/// A send whose answer is lost after the whole file has gone: the place is looked at, a file there with the sum that was sent is a success, anything else is said as it stands, and nothing is sent twice.
#[cfg(all(test, unix))]
#[path = "transfer_lost_answer_tests.rs"]
mod lost_answer_tests;

/// A send that is cut off just after the far end put the file in place, when the place changes before it is looked at again: the far end is in memory, so this runs on every system. What the place holds
/// is kept as it is, the far end is read back to show that the file was given to it once, and what is told of the send is what the look found there.
#[cfg(test)]
#[path = "transfer_after_rename_tests.rs"]
mod after_rename_tests;

/// A send and a fetch that are broken before the file is whole, the connection lost and made again, and the second try that follows: the far end is in memory, so this runs on every system. Nothing is
/// resumed, the plans of the first try are no yes for what is there after it, and each file is put in place once.
#[cfg(test)]
#[path = "transfer_reconnect_tests.rs"]
mod reconnect_tests;

/// A move that is cut off after some of its bytes, or that the person ends part way, and the second try that follows: the file that was at the place is as it was, nothing of the new one is under its
/// name or beside it, and the second try is held to what is at the place then.
#[cfg(all(test, unix))]
#[path = "transfer_cut_tests.rs"]
mod cut_tests;

/// The last answer of a move, lost, late, hung up or wrapped in text of ssh's: what is at the place decides what is said of a send once the far end is done with it, a download that came whole is kept, and the person's next try is a new look.
#[cfg(all(test, unix))]
#[path = "transfer_final_answer_tests.rs"]
mod final_answer_tests;

/// A fetch that fails while a program holds the part that it wrote or the file that it was to replace: what it tells, what is left in the folder, and what goes once the program lets go.
#[cfg(all(test, windows))]
#[path = "transfer_held_part_tests.rs"]
mod held_part_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::cell::RefCell;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;

    /// A folder of its own for a test, and a stand-in for ssh that runs what it is told to run here, in a home inside it.
    #[cfg(unix)]
    pub(super) struct World {
        pub(super) root: PathBuf,
        program: PathBuf,
    }

    #[cfg(unix)]
    impl World {
        #[cfg(unix)]
        pub(super) fn new(name: &str) -> World {
            let root = std::env::temp_dir().join(format!("cursio-transfer-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("home/inbox")).unwrap();
            std::fs::create_dir_all(root.join("here")).unwrap();
            let script = format!("#!/bin/sh\nfor last; do :; done; HOME='{}' exec sh -c \"$last\"\n", root.join("home").display());
            let program = crate::testkit::stage::executable(&root.join("ssh"), script);
            World { root, program }
        }

        pub(super) fn over(&self) -> crate::remote::Over {
            let machine = crate::config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false };
            crate::remote::Over::standing_in(self.program.to_str().unwrap(), &machine)
        }

        pub(super) fn there(&self, path: &str) -> PathBuf {
            self.root.join("home").join(path)
        }

        pub(super) fn here(&self, path: &str) -> PathBuf {
            self.root.join("here").join(path)
        }

        /// Every file under the folder of the far end and the folder here, hidden ones too.
        pub(super) fn left(&self) -> Vec<String> {
            let mut names = Vec::new();
            for (place, tag) in [(self.root.join("home"), "there"), (self.root.join("here"), "here")] {
                let mut stack = vec![place.clone()];
                while let Some(dir) = stack.pop() {
                    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            stack.push(path);
                        } else {
                            names.push(format!("{tag}:{}", path.strip_prefix(&place).unwrap().display()));
                        }
                    }
                }
            }
            names.sort();
            names
        }
    }

    #[cfg(unix)]
    impl Drop for World {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[cfg(unix)]
    static NOT: AtomicBool = AtomicBool::new(false);

    #[test]
    fn what_the_far_end_says_of_a_place_is_read_and_a_login_s_talk_is_not() {
        let said = "Welcome\nfile 12\nparent folder\npath /home/me/a.txt\n";
        let plain = Stat { kind: Kind::File(12), parent_is_folder: true, path: "/home/me/a.txt".into(), link: false, who: None, ident: None, real: None, sum: None };
        assert_eq!(Stat::parse(said), Some(plain.clone()));
        // What the far end says of itself and of the place is read with it.
        let more = format!("{said}link\nwho devbox|501|/home/me\nident 66306:1234:12:1700000000\nreal /home/me\ntool shasum\n");
        let more = Stat::parse(&more).unwrap();
        assert_eq!(
            (more.link, more.who.as_deref(), more.ident.as_deref(), more.real.as_deref(), more.sum),
            (true, Some("devbox|501|/home/me"), Some("66306:1234:12:1700000000"), Some("/home/me"), Some(Sum::Shasum))
        );
        // A program that is not one of the four, and what is not a sum's own letters in an ident, are not taken.
        let odd = Stat::parse(&format!("{said}tool rm\nident $(id)\nreal relative\n")).unwrap();
        assert_eq!((odd.sum, odd.ident, odd.real), (None, None, None));
        assert_eq!(Stat::parse("folder\nparent folder\npath /x\n").unwrap().kind, Kind::Folder);
        assert!(!Stat::parse("nothing\nparent none\npath /x/y\n").unwrap().parent_is_folder);
        assert_eq!(Stat::parse("other\nparent folder\npath /dev/null\n").unwrap().kind, Kind::Other);
        // No kind, or no path that is a full one, is no answer.
        assert_eq!(Stat::parse("parent folder\npath /x\n"), None);
        assert_eq!(Stat::parse("folder\npath relative\n"), None);
        assert_eq!(Stat::parse("file many\npath /x\n"), None);
    }

    #[test]
    fn a_name_that_can_be_a_file_here_is_one_name_and_not_a_place() {
        for name in ["a.txt", "My Photo (1).png", ".env", "ü.txt"] {
            assert!(is_file_name(name), "{name}");
        }
        for not in ["", ".", "..", "a/b", "/etc", "a\nb", "a\u{7}b", &"x".repeat(256)] {
            assert!(!is_file_name(not), "{not:?}");
        }
        assert_eq!(base_of("/home/me/a.txt"), "a.txt");
        assert_eq!(base_of("/home/me/"), "me");
    }

    #[test]
    fn a_path_that_is_typed_is_offered_what_the_folder_holds_folders_first() {
        let items: Vec<(String, bool)> = [("src", true), ("README.md", false), (".git", true), ("setup.sh", false), ("Spec", true), ("bad/name", false)]
            .iter()
            .map(|(name, dir)| (name.to_string(), *dir))
            .collect();
        assert_eq!(split_typed("~/code/ap"), ("~/code/", "ap"));
        assert_eq!(split_typed("plain"), ("", "plain"));
        assert_eq!(split_typed("/"), ("/", ""));
        assert_eq!(offered("~/code/", &items, 10), ["~/code/Spec/", "~/code/src/", "~/code/README.md", "~/code/setup.sh"]);
        assert_eq!(offered("~/code/s", &items, 10), ["~/code/src/", "~/code/setup.sh"]);
        assert_eq!(offered("~/code/.", &items, 10), ["~/code/.git/"]);
        assert_eq!(offered("~/code/s", &items, 1), ["~/code/src/"]);
        assert_eq!(common(&offered("~/code/s", &items, 10)).as_deref(), Some("~/code/s"));
        assert_eq!(common(&["a/bc/".to_string()]).as_deref(), Some("a/bc/"));
        assert_eq!(common(&[]), None);
        assert_eq!(common(&["ab\u{e9}".to_string(), "ab\u{e8}".to_string()]).as_deref(), Some("ab"));
    }

    #[test]
    fn the_folder_that_is_typed_is_the_one_that_is_asked_about() {
        assert_eq!(folder_to_list("", Some("/home/me")).as_deref(), Some("/home/me"));
        assert_eq!(folder_to_list("~/", Some("/home/me/")).as_deref(), Some("/home/me"));
        assert_eq!(folder_to_list("~/code/", Some("/home/me")).as_deref(), Some("/home/me/code"));
        assert_eq!(folder_to_list("code/app/", Some("/home/me")).as_deref(), Some("/home/me/code/app"));
        assert_eq!(folder_to_list("/etc/", None).as_deref(), Some("/etc"));
        assert_eq!(folder_to_list("/", None).as_deref(), Some("/"));
        assert_eq!(folder_to_list("~/code/", None), None);
        assert_eq!(folder_to_list("", None), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_sent_under_a_name_of_its_own_and_renamed_and_the_folder_gets_it_under_its_own_name() {
        let world = World::new("send");
        std::fs::write(world.here("report.txt"), b"hello there").unwrap();
        let over = world.over();
        let plan = prepare_send(&over, "me@devbox", &world.here("report.txt"), "~/inbox").unwrap();
        assert_eq!(plan.to, world.there("inbox/report.txt").to_string_lossy());
        assert!(plan.confirm.is_empty());
        let mut told = Vec::new();
        send(&over, "me@devbox", &plan, &NOT, &mut |sent| told.push(sent)).unwrap();
        assert_eq!(std::fs::read(world.there("inbox/report.txt")).unwrap(), b"hello there");
        assert_eq!(world.left(), ["here:report.txt", "there:inbox/report.txt"], "nothing else is left, a half-made file least");
        // A name that is typed is the name it gets.
        let plan = prepare_send(&over, "me@devbox", &world.here("report.txt"), "~/inbox/renamed.txt").unwrap();
        send(&over, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(world.there("inbox/renamed.txt")).unwrap(), b"hello there");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_there_is_not_written_over_without_a_yes_and_a_folder_is_not_made() {
        let world = World::new("careful");
        std::fs::write(world.here("a.txt"), b"new").unwrap();
        std::fs::write(world.there("inbox/a.txt"), b"old").unwrap();
        let over = world.over();
        let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/").unwrap();
        assert_eq!(plan.confirm, [Confirm::Overwrite(world.there("inbox/a.txt").to_string_lossy().into_owned())]);
        assert!(plan.confirm[0].words().contains("Replace it?"));
        // Nothing is done by preparing it.
        assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"old");
        // With the yes it is written over, as one rename.
        send(&over, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"new");
        // A folder that is not there is not made, for a folder that is named and for a path that goes into one.
        for typed in ["~/nope/", "~/nope/a.txt"] {
            let error = prepare_send(&over, "me@devbox", &world.here("a.txt"), typed).unwrap_err();
            assert!(error.contains("not there") && error.contains("does not make folders"), "{typed}: {error}");
        }
        assert!(!world.there("nope").exists());
        // What is not a file is not sent, and a name that is a folder there is not written over.
        assert!(prepare_send(&over, "me@devbox", &world.root.join("here"), "~/inbox").unwrap_err().contains("not a file"));
        std::fs::create_dir(world.there("inbox/a.txt.d")).unwrap();
        std::fs::write(world.here("a.txt.d"), b"x").unwrap();
        assert!(prepare_send(&over, "me@devbox", &world.here("a.txt.d"), "~/inbox").unwrap_err().contains("is a folder there"));
        assert!(prepare_send(&over, "me@devbox", &world.here("a.txt"), "").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_fetched_into_a_name_of_its_own_and_renamed_and_what_is_there_is_asked_about() {
        let world = World::new("fetch");
        let body: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
        std::fs::write(world.there("inbox/data.bin"), &body).unwrap();
        let over = world.over();
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/data.bin", &world.root.join("here")).unwrap();
        assert_eq!((plan.size, plan.to.as_str()), (300_000, world.here("data.bin").to_str().unwrap()));
        assert!(plan.confirm.is_empty());
        let mut told = Vec::new();
        fetch(&over, "me@devbox", &plan, &NOT, &mut |got| told.push(got)).unwrap();
        assert_eq!(std::fs::read(world.here("data.bin")).unwrap(), body);
        assert!(told.windows(2).all(|pair| pair[0] < pair[1]) && told.last().is_some_and(|last| *last <= 300_000), "{told:?}");
        assert_eq!(world.left(), ["here:data.bin", "there:inbox/data.bin"]);
        // Fetched again, it is there, and asks.
        let again = prepare_fetch(&over, "me@devbox", "~/inbox/data.bin", &world.root.join("here")).unwrap();
        assert_eq!(again.confirm, [Confirm::Overwrite(world.here("data.bin").to_string_lossy().into_owned())]);
        // A folder, a file that is not there and a folder here that is not there are told, and nothing is made.
        assert!(prepare_fetch(&over, "me@devbox", "~/inbox", &world.root.join("here")).unwrap_err().contains("is a folder"));
        assert!(prepare_fetch(&over, "me@devbox", "~/inbox/none", &world.root.join("here")).unwrap_err().contains("no file"));
        let error = prepare_fetch(&over, "me@devbox", "~/inbox/data.bin", &world.root.join("nowhere")).unwrap_err();
        assert!(error.contains("does not make folders"), "{error}");
        assert!(!world.root.join("nowhere").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_over_two_hundred_megabytes_asks_and_a_smaller_one_does_not() {
        let world = World::new("big");
        let over = world.over();
        // A sparse file: its size is what counts, and it costs no disk.
        let big = world.there("inbox/big.bin");
        let file = File::create(&big).unwrap();
        file.set_len(BIG + 1).unwrap();
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/big.bin", &world.root.join("here")).unwrap();
        assert_eq!(plan.confirm, [Confirm::Big(BIG + 1)]);
        assert!(plan.confirm[0].words().contains("MB"), "{}", plan.confirm[0].words());
        file.set_len(BIG).unwrap();
        assert!(prepare_fetch(&over, "me@devbox", "~/inbox/big.bin", &world.root.join("here")).unwrap().confirm.is_empty());
        // And the other way.
        let local = world.here("big.bin");
        File::create(&local).unwrap().set_len(BIG + 1).unwrap();
        let plan = prepare_send(&over, "me@devbox", &local, "~/inbox/new.bin").unwrap();
        assert_eq!(plan.confirm, [Confirm::Big(BIG + 1)]);
    }

    #[test]
    fn the_question_about_a_big_file_says_its_size_in_the_unit_that_fits() {
        assert_eq!(Confirm::Big(BIG + 1).words(), "This file is 200 MB. Move it?");
        assert_eq!(Confirm::Big(5 << 30).words(), "This file is 5.0 GB. Move it?", "five gigabytes are not `5120 MB`");
    }

    #[cfg(unix)]
    #[test]
    fn a_cancel_leaves_nothing_behind_either_way() {
        let world = World::new("cancel");
        let over = world.over();
        let body = vec![7_u8; 6 << 20];
        std::fs::write(world.here("big.bin"), &body).unwrap();
        std::fs::write(world.there("inbox/down.bin"), &body).unwrap();
        // Sending: the cancel is set after the first bytes have gone.
        let plan = prepare_send(&over, "me@devbox", &world.here("big.bin"), "~/inbox/up.bin").unwrap();
        let cancel = AtomicBool::new(false);
        let outcome = send(&over, "me@devbox", &plan, &cancel, &mut |sent| {
            if sent > 0 {
                cancel.store(true, Ordering::SeqCst);
            }
        });
        assert_eq!(outcome, Err(Failure::Cancelled));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!world.there("inbox/up.bin").exists());
        assert_eq!(world.left(), ["here:big.bin", "there:inbox/down.bin"], "no half of it is left there");
        // Fetching.
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/down.bin", &world.root.join("here")).unwrap();
        let cancel = AtomicBool::new(false);
        let outcome = fetch(&over, "me@devbox", &plan, &cancel, &mut |got| {
            if got > 0 {
                cancel.store(true, Ordering::SeqCst);
            }
        });
        assert_eq!(outcome, Err(Failure::Cancelled));
        assert_eq!(world.left(), ["here:big.bin", "there:inbox/down.bin"], "no half of it is left here");
        assert!(Failure::Cancelled.words().contains("Nothing was left"));
    }

    #[cfg(unix)]
    #[test]
    fn the_part_of_a_file_that_is_sent_has_a_name_nobody_can_guess_and_the_file_that_lands_is_private() {
        let world = World::new("private");
        std::fs::write(world.here("key.txt"), b"secret").unwrap();
        let victim = world.there("inbox/victim");
        std::fs::write(&victim, b"keep").unwrap();
        let over = world.over();
        let plan = prepare_send(&over, "me@devbox", &world.here("key.txt"), "~/inbox/key.txt").unwrap();
        // No process number in a name: another user of the folder could make a link at it, ahead of time.
        let script = receive_script(&plan.to, 6, &plan.guard);
        assert!(script.contains("mktemp \"$d/.$b.cursio-part-XXXXXX\"") && !script.contains("part-$$"), "{script}");
        // The stand-in runs it here, with the umask of whoever runs the test: the file is private all the same.
        send(&over, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap();
        let landed = std::fs::metadata(world.there("inbox/key.txt")).unwrap();
        assert_eq!(landed.permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read(world.there("inbox/key.txt")).unwrap(), b"secret");
        assert_eq!(std::fs::read(&victim).unwrap(), b"keep");
        assert_eq!(world.left(), ["here:key.txt", "there:inbox/key.txt", "there:inbox/victim"], "no part of it is left");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_changed_size_on_the_way_is_not_put_in_place() {
        let world = World::new("short");
        std::fs::write(world.there("inbox/grow.txt"), b"1234567890").unwrap();
        let over = world.over();
        let mut plan = prepare_fetch(&over, "me@devbox", "~/inbox/grow.txt", &world.root.join("here")).unwrap();
        // It was said to be 4 bytes long, and 10 came.
        plan.size = 4;
        let outcome = fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {});
        assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("10 bytes came and 4 were expected")), "{outcome:?}");
        assert_eq!(world.left(), ["there:inbox/grow.txt"]);
        // Sent as larger than it is: the far end counts, and refuses.
        std::fs::write(world.here("s.txt"), b"abc").unwrap();
        let plan = prepare_send(&over, "me@devbox", &world.here("s.txt"), "~/inbox/s.txt").unwrap();
        let script = receive_script(&plan.to, 99, &plan.guard);
        // The far end is given a sum first, and then the bytes (`send`): what the sum is is for after the count.
        let done = over.put(&script, &mut format!("{}\nabc", "0".repeat(64)).as_bytes()).unwrap();
        assert_eq!(done.code, SHORT);
        assert!(!world.there("inbox/s.txt").exists());
        assert_eq!(world.left(), ["here:s.txt", "there:inbox/grow.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn losing_the_error_channel_during_a_short_upload_does_not_leave_a_part() {
        use std::process::{Command, Stdio};

        let world = World::new("lost-stderr");
        let file = world.here("short.bin");
        std::fs::write(&file, b"complete").unwrap();
        let plan = prepare_send(&world.over(), "me@devbox", &file, "~/inbox/short.bin").unwrap();
        let script = receive_script(&plan.to, plan.size, &plan.guard);
        let mut child = Command::new("sh").arg("-c").arg(script).env("HOME", world.root.join("home"))
            .stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        // ssh is already gone by the time the receiver sees EOF and tries to report the short read.
        drop(child.stderr.take());
        child.stdin.take().unwrap().write_all(format!("{}\nshort", "0".repeat(64)).as_bytes()).unwrap();
        assert!(!child.wait().unwrap().success());
        assert_eq!(world.left(), ["here:short.bin"]);
    }

    #[cfg(unix)]
    #[test]
    fn what_came_is_not_put_over_a_file_that_is_not_the_one_the_yes_was_for() {
        let world = World::new("changed");
        std::fs::write(world.there("inbox/a.txt"), b"fetched").unwrap();
        let over = world.over();
        let here = world.root.join("here");
        let said = |outcome: &Result<(), Failure>| matches!(outcome, Err(Failure::Said(said)) if said.contains("changed while you looked"));
        // Nothing was there when it was planned, and something is there when the file has come.
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/a.txt", &here).unwrap();
        assert_eq!(plan.seen, Some(Seen::Nothing));
        std::fs::write(world.here("a.txt"), b"made by the person meanwhile").unwrap();
        let outcome = fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {});
        assert!(said(&outcome), "{outcome:?}");
        assert_eq!(std::fs::read(world.here("a.txt")).unwrap(), b"made by the person meanwhile");
        assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"], "what came is not left as a part file either");
        // The file that the yes was for, as it was, is written over.
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/a.txt", &here).unwrap();
        assert!(matches!(plan.seen, Some(Seen::Something { .. })));
        fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(world.here("a.txt")).unwrap(), b"fetched");
        // Another size by then.
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/a.txt", &here).unwrap();
        std::fs::write(world.here("a.txt"), b"longer than what was there").unwrap();
        let outcome = fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {});
        assert!(said(&outcome), "{outcome:?}");
        assert_eq!(std::fs::read(world.here("a.txt")).unwrap(), b"longer than what was there");
        // The same size and another time of change.
        std::fs::write(world.here("a.txt"), b"same size").unwrap();
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/a.txt", &here).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        File::options().write(true).open(world.here("a.txt")).unwrap().set_modified(later).unwrap();
        let outcome = fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {});
        assert!(said(&outcome), "{outcome:?}");
        assert_eq!(std::fs::read(world.here("a.txt")).unwrap(), b"same size");
        // A link in its place, which a rename would replace.
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/a.txt", &here).unwrap();
        std::fs::remove_file(world.here("a.txt")).unwrap();
        std::fs::write(world.root.join("scratch.txt"), b"scratch").unwrap();
        crate::os_fs::symlink(world.root.join("scratch.txt"), world.here("a.txt")).unwrap();
        let outcome = fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {});
        assert!(said(&outcome), "{outcome:?}");
        assert!(std::fs::symlink_metadata(world.here("a.txt")).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read(world.root.join("scratch.txt")).unwrap(), b"scratch");
    }

    #[cfg(unix)]
    #[test]
    fn the_part_of_a_fetch_that_was_cut_off_with_its_process_is_taken_away_by_the_next_fetch_of_the_file() {
        let world = World::new("dead-part");
        std::fs::write(world.there("inbox/key.bin"), b"fetched").unwrap();
        let over = world.over();
        let here = world.root.join("here");
        std::fs::create_dir_all(&here).unwrap();
        let mut ended = std::process::Command::new("true").spawn().unwrap();
        let dead = ended.id();
        ended.wait().unwrap();
        let mut running = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let alive = running.id();
        let part = |name: &str, process: &str| here.join(format!(".{name}.cursio-part-{process}"));
        for file in [part("key.bin", &dead.to_string()), part("other.bin", &dead.to_string()), part("key.bin", &alive.to_string()), part("key.bin", "notes")] {
            std::fs::write(file, b"half").unwrap();
        }
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/key.bin", &here).unwrap();
        let outcome = fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {});
        let _ = running.kill();
        let _ = running.wait();
        outcome.unwrap();
        assert_eq!(std::fs::read(world.here("key.bin")).unwrap(), b"fetched");
        assert!(!part("key.bin", &dead.to_string()).exists(), "the part that a process left that is gone is taken away");
        assert!(part("other.bin", &dead.to_string()).exists(), "the part of another file is not this fetch's to take");
        assert!(part("key.bin", &alive.to_string()).exists(), "the part of a process that runs is its own");
        assert!(part("key.bin", "notes").exists(), "and a file of the person's that only begins the same way is theirs");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_fetched_is_private_while_it_comes_and_after() {
        let world = World::new("private-fetch");
        let body: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
        std::fs::write(world.there("inbox/key.bin"), &body).unwrap();
        let over = world.over();
        let here = world.root.join("here");
        let plan = prepare_fetch(&over, "me@devbox", "~/inbox/key.bin", &here).unwrap();
        // Looked at while the bytes are coming: the part file is there, and nobody else can read it.
        let mut modes = Vec::new();
        fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {
            for entry in std::fs::read_dir(&here).unwrap().flatten() {
                if entry.file_name().to_string_lossy().contains(".cursio-part-") {
                    modes.push(entry.metadata().unwrap().permissions().mode() & 0o777);
                }
            }
        })
        .unwrap();
        assert!(!modes.is_empty(), "the part file was not seen");
        assert!(modes.iter().all(|mode| *mode == 0o600), "the modes of the part file (decimal): {modes:?}");
        assert_eq!(std::fs::metadata(world.here("key.bin")).unwrap().permissions().mode() & 0o777, 0o600);
    }

    /// Answers in place of the far end, and says what it was asked.
    #[cfg(unix)]
    struct Asked(RefCell<Vec<String>>);

    #[cfg(unix)]
    impl Ssh for Asked {
        fn run(&self, script: &str) -> Result<Executed, String> {
            self.0.borrow_mut().push(script.to_string());
            Ok(Executed { code: 0, stdout: format!("nothing\nparent folder\npath /home/me/new.txt\n{FAR_FACTS}"), stderr: String::new() })
        }

        fn put(&self, script: &str, _: &mut dyn Read) -> Result<Executed, String> {
            self.0.borrow_mut().push(script.to_string());
            Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
        }

        fn get(&self, script: &str, _: &mut dyn Write) -> Result<Executed, String> {
            self.0.borrow_mut().push(script.to_string());
            Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
        }
    }

    #[cfg(unix)]
    #[test]
    fn what_is_typed_is_one_word_of_the_script_there_whatever_is_in_it() {
        let world = World::new("quote");
        std::fs::write(world.here("a.txt"), b"x").unwrap();
        let asked = Asked(RefCell::new(Vec::new()));
        let nasty = "~/it's $(rm -rf /); `id` \"x\".txt";
        let plan = prepare_send(&asked, "me@devbox", &world.here("a.txt"), nasty).unwrap();
        let said = asked.0.borrow()[0].clone();
        assert!(said.starts_with("p='~/it'\\''s $(rm -rf /); `id` \"x\".txt'"), "{said}");
        // And the scripts that move it have the same.
        let script = receive_script(nasty, 3, &plan.guard);
        assert!(script.contains("p='~/it'\\''s $(rm -rf /); `id` \"x\".txt'"), "{script}");
        assert!(read_script(nasty, &plan.guard).contains("p='~/it'\\''s $(rm -rf /); `id` \"x\".txt'"));
        // The file is written beside its place, under a name of its own, counted, summed, and only then put in place: where nothing was, by a name that is refused when
        // something was made there meanwhile.
        let at = |needle: &str| script.find(needle).unwrap_or_else(|| panic!("{needle} is not in {script}"));
        assert!(at("cat > \"$tmp\"") < at("wc -c") && at("wc -c") < at("sha256sum") && at("sha256sum") < at("ln \"$tmp\" \"$p\""));
        assert!(script.contains("trap 'rm -f \"$tmp\"' EXIT"));
    }

    #[cfg(unix)]
    #[test]
    fn files_dropped_on_a_tab_are_sent_into_its_folder_and_a_drop_is_not_a_yes() {
        let world = World::new("dropped");
        std::fs::write(world.here("new.txt"), b"fresh").unwrap();
        std::fs::write(world.here("old.txt"), b"fresh").unwrap();
        std::fs::write(world.there("inbox/old.txt"), b"kept").unwrap();
        let folder = world.there("inbox").to_string_lossy().into_owned();
        let said = upload_dropped(
            &world.over(),
            "me@devbox",
            &[world.here("new.txt"), world.here("old.txt"), world.here("missing.txt")],
            &folder,
            &NOT,
        );
        assert_eq!(std::fs::read(world.there("inbox/new.txt")).unwrap(), b"fresh");
        assert_eq!(std::fs::read(world.there("inbox/old.txt")).unwrap(), b"kept", "what is there is not written over");
        assert!(said.starts_with("Sent new.txt to me@devbox:"), "{said}");
        assert!(said.contains("old.txt was not sent. ") && said.contains("is there already. Replace it?"), "{said}");
        assert!(said.contains("missing.txt: cannot read "), "{said}");
        // A folder that is not there is not made.
        let said = upload_dropped(&world.over(), "me@devbox", &[world.here("new.txt")], &world.there("nowhere").to_string_lossy(), &NOT);
        assert!(said.contains("is not there on me@devbox") && !world.there("nowhere").exists(), "{said}");
    }
}
