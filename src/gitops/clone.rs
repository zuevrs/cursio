//! A repository brought to this computer by its address (`Open repository...`, b873): what a person pastes is read once (`address`), the
//! clone is made with git's own progress lines said calmly (`calm`), and a clone that does not end leaves nothing behind.
//!
//! The address is the one place where text that a person (or a page they copied from) wrote reaches a program's command line, so it is
//! taken as a whole or not at all: `https://host/owner/repo`, `ssh://host/owner/repo`, `git@host:owner/repo.git` or `owner/repo` (GitHub),
//! with no space, no line break, no name and password in it, no dash in front, no `..` in a path and a host that is only letters, digits,
//! dots and hyphens. What is left is also given to git after `--`, so that no address is ever an option, and git is told that the `ext`
//! transport (a program that the address names) is never to be run.
//!
//! A clone makes a folder, and makes the folders above it when they are not there. When it fails or is stopped, the folder it made and the
//! folders above it that it made, while they are empty, are taken away: what was there before is never touched, and a folder that exists is
//! refused before git is run (`Error::Exists`), even an empty one.

use super::{Error, Ran, disk, failure, gh, git, prepared};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

// ---- the address ---------------------------------------------------------------------------

/// What a person gave as a repository, read: where git gets it from and what to call it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    /// What git is given: an `https://` or `ssh://` address, or the `user@host:path` form of ssh.
    pub url: String,
    /// The repository's own name, which is the folder's name unless the person says another.
    pub name: String,
    /// `owner/repo` where the host is GitHub.
    pub github: Option<String>,
    /// The person typed only `owner/repo`: the way in is theirs to have (`gh` where it is signed in, https where it is not).
    pub short: bool,
}

impl Address {
    /// How a line of words calls it: `owner/repo` on GitHub, else the name.
    pub fn shown(&self) -> &str {
        self.github.as_deref().unwrap_or(&self.name)
    }
}

/// The most an address may be.
const MOST_ADDRESS: usize = 300;

/// The pages of a repository on GitHub that an address copied from the browser may end in: the repository is the first two words.
const GITHUB_PAGES: &[&str] = &[
    "tree", "blob", "pull", "pulls", "issues", "commit", "commits", "releases", "actions", "tags", "branches", "wiki", "compare", "projects",
    "discussions", "security", "pulse", "graphs", "network", "settings", "raw", "blame", "milestones", "labels",
];

/// The address a person typed or pasted, taken whole, or the sentence that says what is wrong with it (it goes into the window's own line,
/// so it begins with a capital and ends with no full stop).
pub fn address(text: &str) -> Result<Address, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(tr!("Type an address, like https://github.com/owner/repo, or owner/repo").to_string());
    }
    if text.chars().count() > MOST_ADDRESS {
        return Err(tr!("That is too long for an address").to_string());
    }
    // First, because a line that begins with a dash is an option whatever follows it, and that is what is said of it.
    if text.starts_with('-') {
        return Err(tr!("An address does not begin with a dash").to_string());
    }
    if text.chars().any(|ch| ch.is_whitespace() || ch.is_control() || crate::graphemes::is_unseen(ch)) {
        return Err(tr!("An address has no spaces or line breaks in it").to_string());
    }
    if let Some(rest) = scheme(text, "https://") {
        return web(rest);
    }
    if scheme(text, "http://").is_some() {
        return Err(tr!("An address that begins with http:// is not safe for a repository: use https://").to_string());
    }
    if let Some(rest) = scheme(text, "ssh://") {
        return ssh_url(rest);
    }
    if text.contains("://") || text.starts_with("file:") || text.starts_with("ext:") {
        return Err(tr!("Only https, ssh or owner/repo addresses are opened here").to_string());
    }
    // A repository that is a path without a scheme: `github.com/owner/repo` as the address bar shows it.
    if let Some((first, rest)) = text.split_once('/')
        && is_github(first)
    {
        return web(&format!("{first}/{rest}"));
    }
    // `git@github.com:owner/repo.git`.
    if let Some((front, path)) = text.split_once(':')
        && front.contains('@')
        && !front.contains('/')
    {
        return scp_form(front, path);
    }
    short(text)
}

/// A repository that is a folder, or a `file://` address of one, on this computer: what a script may clone (the window opens addresses on the
/// web only). The folder is there, its path is whole, and its name is a plain word that can be the new folder's own. Gives the way in and the name.
pub fn local(text: &str) -> Option<(Source, String)> {
    let named = scheme(text, "file://").unwrap_or(text);
    // Where a path has a drive the address writes a slash before it (`file:///C:/dir`): that slash is the address's own, and no part of the path.
    let named = match named.as_bytes() {
        [b'/', drive, b':', ..] if cfg!(windows) && drive.is_ascii_alphabetic() => &named[1..],
        _ => named,
    };
    let path = Path::new(named);
    if !path.is_absolute() || !path.is_dir() {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    generic_part_ok(name).then(|| (Source::Url(text.to_string()), name.to_string()))
}

/// `rest` of `text` after `scheme` when `text` begins with it, whatever the case of the letters.
fn scheme<'a>(text: &'a str, scheme: &str) -> Option<&'a str> {
    let head = text.get(..scheme.len())?;
    head.eq_ignore_ascii_case(scheme).then(|| &text[scheme.len()..])
}

fn is_github(host: &str) -> bool {
    host.eq_ignore_ascii_case("github.com") || host.eq_ignore_ascii_case("www.github.com")
}

/// `owner/repo`.
fn short(text: &str) -> Result<Address, String> {
    let (owner, repo) = text.split_once('/').ok_or_else(|| tr!("That is not an address. Try https://github.com/owner/repo or owner/repo").to_string())?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if !github_owner_ok(owner) || !github_repo_ok(repo) {
        return Err(tr!("That is not an address. Try https://github.com/owner/repo or owner/repo").to_string());
    }
    Ok(Address { url: format!("https://github.com/{owner}/{repo}.git"), name: repo.to_string(), github: Some(format!("{owner}/{repo}")), short: true })
}

/// What follows `https://`: the host, and the path of the repository.
fn web(rest: &str) -> Result<Address, String> {
    // What a page of the browser adds after the repository is not part of it.
    let rest = rest.split(['#', '?']).next().unwrap_or(rest);
    let (authority, path) = rest.split_once('/').ok_or_else(|| tr!("That address has no repository in it").to_string())?;
    if authority.contains('@') {
        return Err(tr!("An address with a name or a password in it is not taken: sign in with gh or git instead").to_string());
    }
    let (host, port) = host_and_port(authority)?;
    let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    if is_github(&host) {
        return github_path(&parts);
    }
    let name = generic_path(&parts)?;
    let port = port.map(|port| format!(":{port}")).unwrap_or_default();
    Ok(Address { url: format!("https://{host}{port}/{}", parts.join("/")), name, github: None, short: false })
}

/// What follows `ssh://`: `[user@]host[:port]/path`.
fn ssh_url(rest: &str) -> Result<Address, String> {
    let (authority, path) = rest.split_once('/').ok_or_else(|| tr!("That address has no repository in it").to_string())?;
    let (user, authority) = match authority.split_once('@') {
        Some((user, authority)) => (Some(user), authority),
        None => (None, authority),
    };
    if user.is_some_and(|user| !user_ok(user)) {
        return Err(tr!("That address has a user name that cannot be one").to_string());
    }
    let (host, port) = host_and_port(authority)?;
    let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    let (name, github) = if is_github(&host) {
        let found = github_path(&parts)?;
        (found.name, found.github)
    } else {
        (generic_path(&parts)?, None)
    };
    let user = user.map(|user| format!("{user}@")).unwrap_or_default();
    let port = port.map(|port| format!(":{port}")).unwrap_or_default();
    Ok(Address { url: format!("ssh://{user}{host}{port}/{}", parts.join("/")), name, github, short: false })
}

/// `user@host:path`, the form that ssh and GitHub's own page give.
fn scp_form(front: &str, path: &str) -> Result<Address, String> {
    let (user, host) = front.split_once('@').ok_or_else(|| tr!("That is not an address").to_string())?;
    if !user_ok(user) {
        return Err(tr!("That address has a user name that cannot be one").to_string());
    }
    let (host, port) = host_and_port(host)?;
    if port.is_some() {
        return Err(tr!("That address has a port in a form that git does not read: write it as ssh://host:port/owner/repo").to_string());
    }
    let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    let (name, github) = if is_github(&host) {
        let found = github_path(&parts)?;
        (found.name, found.github)
    } else {
        (generic_path(&parts)?, None)
    };
    Ok(Address { url: format!("{user}@{host}:{}", parts.join("/")), name, github, short: false })
}

/// The owner and the repository of an address on GitHub, with the page of the repository that may follow them.
fn github_path(parts: &[&str]) -> Result<Address, String> {
    let [owner, repo, more @ ..] = parts else {
        return Err(tr!("That address has no repository in it").to_string());
    };
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if !github_owner_ok(owner) || !github_repo_ok(repo) {
        return Err(tr!("That is not the address of a repository on GitHub").to_string());
    }
    if more.first().is_some_and(|page| !GITHUB_PAGES.contains(page)) {
        return Err(tr!("That is a page of GitHub that is not a repository's: give the address of the repository").to_string());
    }
    Ok(Address { url: format!("https://github.com/{owner}/{repo}.git"), name: repo.to_string(), github: Some(format!("{owner}/{repo}")), short: false })
}

/// The path of a repository on another host: the owner (or the owners) and the name, each a plain word. Gives the name.
fn generic_path(parts: &[&str]) -> Result<String, String> {
    if parts.len() < 2 || !parts.iter().all(|part| generic_part_ok(part)) {
        return Err(tr!("That address is not a repository's: after the host it needs an owner and a name, as in owner/repo").to_string());
    }
    let last = parts[parts.len() - 1];
    let name = last.strip_suffix(".git").unwrap_or(last);
    if name.is_empty() || name == "." || name == ".." {
        return Err(tr!("That address has no name of a repository in it").to_string());
    }
    Ok(name.to_string())
}

fn generic_part_ok(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= 120
        && part != "."
        && part != ".."
        && !part.starts_with('-')
        && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'~'))
}

/// A name on GitHub (an account made by an enterprise has an underscore in its name).
fn github_owner_ok(owner: &str) -> bool {
    !owner.is_empty()
        && owner.len() <= 39
        && owner.starts_with(|ch: char| ch.is_ascii_alphanumeric())
        && owner.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn github_repo_ok(repo: &str) -> bool {
    !repo.is_empty()
        && repo.len() <= 100
        && repo != "."
        && repo != ".."
        && !repo.starts_with('-')
        && repo.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn user_ok(user: &str) -> bool {
    !user.is_empty() && user.len() <= 64 && !user.starts_with('-') && user.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// A host and the port after it, if there is one: the host is only letters, digits, dots and hyphens, none of its words begins or ends with a hyphen
/// (so no host can be an option of ssh), and the port is a number of five digits at most.
fn host_and_port(authority: &str) -> Result<(String, Option<u16>), String> {
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            let number = port.parse::<u16>().ok().filter(|number| *number > 0).ok_or_else(|| tr!("That address has a port that is not a number").to_string())?;
            (host, Some(number))
        }
        None => (authority, None),
    };
    let words_ok = host.split('.').all(|word| {
        !word.is_empty() && word.len() <= 63 && !word.starts_with('-') && !word.ends_with('-') && word.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    });
    if host.is_empty() || host.len() > 253 || !words_ok {
        return Err(tr!("That address has a host that cannot be one").to_string());
    }
    Ok((host.to_ascii_lowercase(), port))
}

// ---- what a clone is told and says ---------------------------------------------------------------

/// Where a clone gets the repository from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// An address that git is given.
    Url(String),
    /// `owner/repo` on GitHub, which `gh repo clone` gets with the person's own sign-in and their own choice of https or ssh.
    GitHub(String),
}

impl Source {
    /// The way in for an address. `owner/repo` goes through `gh` where `gh` is signed in (`signed_in` is asked only then) and through https
    /// where it is not; an address that says its protocol is used as it was written.
    pub fn for_address(address: &Address, signed_in: impl FnOnce() -> bool) -> Source {
        match (&address.github, address.short) {
            (Some(repo), true) if signed_in() => Source::GitHub(repo.clone()),
            _ => Source::Url(address.url.clone()),
        }
    }
}

/// Whether `gh` is there and somebody is signed in to it (`gh auth status` says no with a status that is not 0). It asks GitHub, so it is not
/// asked on a thread that draws. It runs in the root folder: `auth status` reads no repository, and nobody else can put a `.git` or a
/// configuration of `gh` there.
pub fn gh_signed_in() -> bool {
    gh::gh(Path::new("/"), &["auth", "status"], None, super::QUICK).map(|ran| ran.ok()).unwrap_or(false)
}

/// A way to stop a clone that is running, from another thread. Cloning it hands the same switch on.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

impl PartialEq for Cancel {
    fn eq(&self, other: &Cancel) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Cancel {}

/// How long a clone may be quiet, and how long it may take whole. git says something at least every few seconds while it works, so a quiet of
/// minutes is a connection that is dead; the whole is for a repository that is very large on a slow line.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub quiet: Duration,
    pub whole: Duration,
}

impl Limits {
    pub const USUAL: Limits = Limits { quiet: Duration::from_secs(180), whole: Duration::from_secs(3 * 3600) };
}

/// What a clone made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cloned {
    /// The folder, whole; a name that is no text is written in its lossy form (`serde` writes no path that is not UTF-8).
    #[serde(serialize_with = "crate::config::folder_as_text")]
    pub path: PathBuf,
    /// The branch it is on, if it is on one.
    pub branch: Option<String>,
}

/// One of git's progress lines (it ends each with a carriage return, not a line break) as the few words that a person is told: what it is doing
/// and how far it has got. Lines that tell no progress give none.
pub fn calm(line: &str) -> Option<String> {
    let line = line.trim();
    let line = line.strip_prefix("remote:").map_or(line, str::trim_start);
    let (phase, rest) = line.split_once(':')?;
    let step = match phase.trim() {
        "Enumerating objects" | "Counting objects" | "Compressing objects" => tr!("counting"),
        "Receiving objects" => tr!("downloading"),
        "Resolving deltas" => tr!("unpacking"),
        "Updating files" | "Checking out files" => tr!("writing the files"),
        // A repository of Git LFS: its large files come down in the filter that checks them out, after every object is there.
        "Filtering content" => tr!("downloading the large files"),
        _ => return None,
    };
    let percent = rest.split_once('%').and_then(|(digits, _)| digits.trim().parse::<u8>().ok()).filter(|percent| *percent <= 100);
    Some(match percent {
        Some(percent) => format!("{step} {percent}%"),
        None => step.to_string(),
    })
}

/// What a person is told of a clone that did not end, in a sentence that goes after `owner/repo did not open:` (lower case, no full stop):
/// the cause, in plain words, and what to do where there is one. `shown` is what the repository is called in the line.
pub fn why(error: &Error, shown: &str) -> String {
    match error {
        Error::Cancelled => tr!("it was stopped").to_string(),
        Error::Exists { path } => tr_f!("{path} is there already: give a folder that is not", path = path),
        Error::BadAddress { .. } => tr!("that is not an address that can be opened").to_string(),
        Error::Auth { .. } | Error::GhNotSignedIn => {
            tr_f!("{shown} needs a login that this computer does not have. Sign in with `gh auth login`, or set up an ssh key, in a terminal, then try again", shown = shown)
        }
        Error::Offline { .. } => tr!("the server cannot be reached: is there a network?").to_string(),
        // `gh` said what it was (a gateway that is down, a rate limit, a certificate that was not taken): asking a person whether there is a network would blame a network that is there.
        Error::GhUnreachable { why, .. } => why.words(),
        Error::NoGit => tr!("git is not installed").to_string(),
        Error::Timeout { secs } => tr_f!("the server did not answer in {}: try again", crate::elapsed::span(*secs)),
        Error::Failed { output, .. } | Error::GhFailed { output, .. } => {
            let low = output.to_lowercase();
            if let Some(kind) = io_kind(&low) {
                return crate::io_words::why(&std::io::Error::from(kind));
            }
            if ["not found", "could not resolve to a repository", "does not exist", "not exist", "does not appear to be a git repository"].iter().any(|words| low.contains(words)) {
                return tr_f!("there is no repository {shown}, or it is private and needs a login. Sign in with `gh auth login` and try again", shown = shown);
            }
            error.to_string()
        }
        other => other.to_string(),
    }
}

/// The failure of the disk that git's words are of, so that it is said as every other failure of the disk is (`io_words`). Git says the failure in the words of the system that it
/// runs on: those of a Unix, those of the C library of git for Windows (`Filename too long`) and those of Windows itself (`There is not enough space on the disk.`). `low` is lower case.
fn io_kind(low: &str) -> Option<std::io::ErrorKind> {
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    if has(&["permission denied"]) && !low.contains("publickey") {
        Some(std::io::ErrorKind::PermissionDenied)
    } else if has(&["no space left", "not enough space on the disk", "the disk is full"]) {
        Some(std::io::ErrorKind::StorageFull)
    } else if has(&["read-only file system", "media is write protected"]) {
        Some(std::io::ErrorKind::ReadOnlyFilesystem)
    } else if has(&["file name too long", "filename too long", "filename or extension is too long"]) {
        Some(std::io::ErrorKind::InvalidFilename)
    } else {
        None
    }
}

// ---- the clone -------------------------------------------------------------------------------

/// What git said when the folder was made by another, in the time between the look at it and git's own: that folder is not ours to take away.
const NOT_OURS: &str = "already exists and is not an empty directory";

/// The most of what git said that is kept for a failure.
const KEPT_LINES: usize = 60;

/// Brings the repository into `dest`, a folder that is not there. `said` is told each progress line that `calm` has words for, once for each
/// change of them. A clone that fails or is stopped leaves nothing behind (the module's own words above).
pub fn clone(source: &Source, dest: &Path, limits: Limits, cancel: &Cancel, said: &mut dyn FnMut(&str)) -> Result<Cloned, Error> {
    check(source)?;
    let dest = whole_path(dest)?;
    if dest.symlink_metadata().is_ok() {
        return Err(Error::Exists { path: dest.display().to_string() });
    }
    let from = dest.ancestors().find(|folder| folder.is_dir()).map(Path::to_path_buf).ok_or_else(|| Error::BadPath { path: dest.display().to_string() })?;
    let made = first_missing(&dest);
    match run_clone(source, &dest, &from, limits, cancel, said) {
        Ok(cloned) => Ok(cloned),
        Err(error) => {
            let theirs = error.output().is_some_and(|output| output.contains(NOT_OURS));
            let left = if theirs { None } else { unmake(&dest, &made) };
            Err(match (left, error) {
                (Some(note), Error::Failed { code, output }) => Error::Failed { code, output: format!("{output}\n{note}") },
                (Some(note), Error::GhFailed { code, output }) => Error::GhFailed { code, output: format!("{output}\n{note}") },
                (_, error) => error,
            })
        }
    }
}

/// An address is never an option, and never more than a line.
fn check(source: &Source) -> Result<(), Error> {
    let text = match source {
        Source::Url(text) | Source::GitHub(text) => text,
    };
    let bad = text.is_empty() || text.starts_with('-') || text.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch));
    let github_shape = match source {
        Source::GitHub(repo) => repo.split_once('/').is_some_and(|(owner, name)| github_owner_ok(owner) && github_repo_ok(name)),
        Source::Url(_) => true,
    };
    if bad || !github_shape {
        return Err(Error::BadAddress { address: crate::graphemes::head(text, 80).to_string() });
    }
    Ok(())
}

/// `dest` as a whole path: from the folder this process is in when it is not whole, and with no `..` in it (a folder is named, never walked to).
fn whole_path(dest: &Path) -> Result<PathBuf, Error> {
    let bad = || Error::BadPath { path: dest.display().to_string() };
    if dest.as_os_str().is_empty() || dest.components().any(|part| matches!(part, std::path::Component::ParentDir)) {
        return Err(bad());
    }
    let whole = if dest.is_absolute() { dest.to_path_buf() } else { std::env::current_dir().map_err(|_| bad())?.join(dest) };
    // `./a` and `a/.` are the same folder; the path is read as it is spelled once those are out.
    let whole: PathBuf = whole.components().collect();
    // Git is told the folder in words: a name that is not text would be told with a mark in place of what it has, which is another folder.
    if whole.to_str().is_none() {
        return Err(bad());
    }
    Ok(whole)
}

/// The folder nearest the top that is not there, which a clone into `dest` will make (`dest` itself when its parent is there).
fn first_missing(dest: &Path) -> PathBuf {
    let mut first = dest.to_path_buf();
    for above in dest.ancestors().skip(1) {
        if above.symlink_metadata().is_ok() {
            break;
        }
        first = above.to_path_buf();
    }
    first
}

/// Takes away what a clone that did not end made: its folder, and the folders above it that were not there before it (`made` is the highest),
/// from the inside out and only while each is empty. Says what could not be taken away.
fn unmake(dest: &Path, made: &Path) -> Option<String> {
    let mut note = None;
    if dest.symlink_metadata().is_ok()
        && let Err(error) = std::fs::remove_dir_all(dest)
    {
        note = Some(format!("{} could not be taken away: {}", dest.display(), crate::io_words::why(&error)));
    }
    if made != dest && note.is_none() {
        for above in dest.ancestors().skip(1) {
            if std::fs::remove_dir(above).is_err() || above == made {
                break;
            }
        }
    }
    note
}

fn run_clone(source: &Source, dest: &Path, from: &Path, limits: Limits, cancel: &Cancel, said: &mut dyn FnMut(&str)) -> Result<Cloned, Error> {
    let target = dest.to_string_lossy().into_owned();
    let (program, args, envs): (PathBuf, Vec<String>, Vec<(&str, String)>) = match source {
        Source::Url(url) => {
            let program = disk::git().ok_or(Error::NoGit)?;
            let args = ["-c", "protocol.ext.allow=never", "clone", "--progress", "--", url.as_str(), target.as_str()].map(String::from).to_vec();
            (program, args, Vec::new())
        }
        Source::GitHub(repo) => {
            let program = gh::program()?;
            let args = ["repo", "clone", repo.as_str(), target.as_str(), "--", "--progress"].map(String::from).to_vec();
            (program, args, gh::world().into_iter().collect())
        }
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let envs: Vec<(&str, &str)> = envs.iter().map(|(key, value)| (*key, value.as_str())).collect();
    let mut command = prepared(&program, from, &words, &envs, false);
    // `prepared` says it too. A clone is the one call that waits on the network for minutes, and a poll for a password there would never end.
    command.env("GIT_TERMINAL_PROMPT", "0");
    let mut child = crate::catalogue::spawn_until(&mut command, Instant::now() + Duration::from_secs(30)).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound if matches!(source, Source::Url(_)) => Error::NoGit,
        std::io::ErrorKind::NotFound => Error::GhMissing,
        _ => Error::Failed { code: None, output: crate::io_words::not_started(program.display(), &error) },
    })?;
    let following = super::follow_group(&child);
    // What it says on its error stream is the progress, as lines that end in a line break or in a carriage return; what it says on the other is
    // read and let go, so that it is never left waiting to say it.
    let (lines, heard) = mpsc::channel::<String>();
    let reader = child.stderr.take().map(|stream| std::thread::spawn(move || read_lines(stream, &lines)));
    let letting_go = child.stdout.take().map(|mut stream| {
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut stream, &mut std::io::sink());
        })
    });
    let (began, mut last_heard) = (Instant::now(), Instant::now());
    let (mut kept, mut last_calm): (Vec<String>, Option<String>) = (Vec::new(), None);
    let mut take = |line: String, kept: &mut Vec<String>, last_calm: &mut Option<String>| {
        if let Some(words) = calm(&line)
            && last_calm.as_deref() != Some(words.as_str())
        {
            said(&words);
            *last_calm = Some(words);
        }
        if kept.len() == KEPT_LINES {
            kept.remove(0);
        }
        kept.push(line);
    };
    let ended = loop {
        match heard.recv_timeout(Duration::from_millis(50)) {
            Ok(line) => {
                last_heard = Instant::now();
                take(line, &mut kept, &mut last_calm);
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            // The stream is closed: the program is ending, or has closed it; looking for its end is next, and not at the speed of a loop.
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(20)),
        }
        if cancel.stopped() {
            end(&mut child);
            break Err(Error::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => {}
            Err(error) => break Err(Error::Failed { code: None, output: crate::io_words::why(&error) }),
        }
        let (quiet, whole) = (last_heard.elapsed(), began.elapsed());
        if quiet > limits.quiet || whole > limits.whole {
            end(&mut child);
            break Err(Error::Timeout { secs: if quiet > limits.quiet { quiet.as_secs() } else { whole.as_secs() } });
        }
    };
    if let Some(reader) = reader {
        // The end of the stream comes with the end of the program, unless something it started still holds it open: that is waited for no longer.
        let until = Instant::now() + super::GRACE;
        while !reader.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    for line in heard.try_iter() {
        take(line, &mut kept, &mut last_calm);
    }
    drop(letting_go);
    let status = ended?;
    following.stand_down();
    if !status.success() {
        let ran = Ran { code: status.code(), signal: crate::os_process::signal_of(&status), stdout: Vec::new(), stderr: kept.join("\n").into_bytes(), cut: false };
        return Err(match source {
            Source::Url(_) => failure(&ran),
            Source::GitHub(_) => gh::failure(&ran),
        });
    }
    // Where it is: a folder that is a repository, on a branch if it is on one (an empty repository is on the branch that it will have).
    git(dest, &["rev-parse", "--git-dir"], super::QUICK, true, None)?;
    let branch = git(dest, &["symbolic-ref", "--short", "-q", "HEAD"], super::QUICK, true, None).ok().filter(Ran::ok).map(|ran| ran.out().trim().to_string()).filter(|name| !name.is_empty());
    Ok(Cloned { path: dest.to_path_buf(), branch })
}

/// Ends the program and everything it started, and waits for it.
fn end(child: &mut std::process::Child) {
    super::end_group(child);
}

/// Reads `stream` and sends each line that ends in a line break or a carriage return (git's progress lines are made with the second, over the
/// one before), the first thousand bytes of it at most.
fn read_lines(mut stream: impl Read, lines: &mpsc::Sender<String>) {
    let mut chunk = [0u8; 4096];
    let mut line: Vec<u8> = Vec::new();
    let flush = |line: &mut Vec<u8>| {
        if !line.is_empty() {
            let text = String::from_utf8_lossy(line).trim().to_string();
            line.clear();
            if !text.is_empty() {
                let _ = lines.send(text);
            }
        }
    };
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                for &byte in &chunk[..count] {
                    if byte == b'\n' || byte == b'\r' {
                        flush(&mut line);
                    } else if line.len() < 1000 {
                        line.push(byte);
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    flush(&mut line);
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod unmake_tests;
#[cfg(test)]
mod refusal_words_tests;
