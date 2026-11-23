//! The address of a file on the site that keeps its project's repository (`b3385`, `Copy Remote URL` in the menu of a file). It is read from the project's own git
//! (the remote that the branch follows, else `origin`, else the only one; the branch the folder is on, under the name the remote has for it, or the commit when it is on
//! none) and written the way the sites write it: GitHub `blob/BRANCH/PATH`, GitLab `-/blob/BRANCH/PATH` and Bitbucket `src/BRANCH/PATH`. A server of another kind, a
//! remote that is a folder of this computer and an address that holds more than plain names are none: no address is guessed, and the person is told so.
//!
//! The address that is given is made of the site, the names and the path alone, and never of what the remote's own address carried beside them (a user, a password or
//! a token, a port): those are read here and left behind, and nothing of them is printed or kept.

use super::*;
use std::fmt::Write as _;

/// Why there is no address to give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoUrl {
    /// Git could not say: it is not there, the folder is no project, the project has no remote, or it failed in its own words.
    Git(Error),
    /// The file is in the project's folder, but git does not keep it yet: its page would not be found.
    NotKept,
    /// The remote is no site whose addresses of a file are known, or what its address holds is more than names.
    UnknownSite,
}

/// The sites whose addresses of a file are known: the host, what stands between the name of the repository and the branch, and whether the repository may sit in groups
/// (GitLab's `group/subgroup/project`; the other two have an owner and a name).
const SITES: [(&str, &str, bool); 3] = [("github.com", "blob", false), ("gitlab.com", "-/blob", true), ("bitbucket.org", "src", false)];

/// The address of `file` on the site of its project, for the branch the project is on, or for the commit when it is on none.
pub fn remote_url_of(file: &Path) -> Result<String, NoUrl> {
    let bad = || NoUrl::Git(Error::BadPath { path: crate::graphemes::head(&file.display().to_string(), 200).to_string() });
    let name = file.file_name().and_then(|name| name.to_str()).ok_or_else(bad)?;
    let dir = file.parent().ok_or_else(bad)?;
    // Where the folder of the file is from the top of the project, as git says it (`src/`, or nothing at the top): no spelling of the folder, a link or a letter's case,
    // has to be matched against the top.
    let prefix = git_ok(dir, &["rev-parse", "--show-prefix"], QUICK, true, None).map_err(NoUrl::Git)?;
    let inside = format!("{}{name}", prefix.out().trim_end_matches('\n'));
    // A file that git does not keep has no page. The name is a name and not a pattern (a file called `*.rs` is not every Rust file).
    let kept = git(dir, &["ls-files", "--error-unmatch", "--", &format!(":(literal){name}")], QUICK, true, None).map_err(NoUrl::Git)?;
    if !kept.ok() {
        return Err(NoUrl::NotKept);
    }
    let head = git(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"], QUICK, true, None).map_err(NoUrl::Git)?;
    let branch = Some(head.out().trim().to_string()).filter(|branch| head.ok() && !branch.is_empty());
    let (remote, rev) = match branch {
        Some(branch) => {
            let remote = remote_of(dir, &branch).map_err(NoUrl::Git)?;
            // What the remote calls the branch (`branch.NAME.merge`) is what its page is under, when the project calls it something else.
            let on_remote = config_get(dir, &format!("branch.{branch}.merge")).and_then(|merge| merge.strip_prefix("refs/heads/").map(str::to_string));
            (remote, on_remote.unwrap_or(branch))
        }
        // HEAD is on a commit: the page of that commit stays what it is.
        None => (remote_of(dir, "HEAD").map_err(NoUrl::Git)?, head_oid(dir).map_err(NoUrl::Git)?),
    };
    // A name that begins with a dash is a switch to git, not a remote.
    if remote.starts_with('-') {
        return Err(NoUrl::Git(Error::NoRemote));
    }
    // The address as git would use it, with the person's `insteadOf` words taken in; nothing is asked of the remote.
    let address = git_ok(dir, &["ls-remote", "--get-url", &remote], QUICK, true, None).map_err(NoUrl::Git)?;
    web_url(address.out().trim(), &rev, &inside).ok_or(NoUrl::UnknownSite)
}

/// The address of a file on a site. `remote` is the address that the project's remote is written with, `rev` a branch or a commit, and `path` the file from the top of
/// the project with a `/` between its names. None where the site is not one of `SITES` or the address holds more than names.
pub(super) fn web_url(remote: &str, rev: &str, path: &str) -> Option<String> {
    let (host, repository) = split_remote(remote)?;
    let (site, between, groups) = SITES.iter().find(|(site, ..)| *site == host)?;
    let repository = repository.trim_matches('/');
    let repository = repository.strip_suffix(".git").unwrap_or(repository);
    let names: Vec<&str> = repository.split('/').collect();
    if !names.iter().all(|name| plain(name)) || names.len() < 2 || (!groups && names.len() != 2) {
        return None;
    }
    let words = |text: &str| -> Option<String> {
        let parts: Vec<&str> = text.split('/').collect();
        parts.iter().all(|part| !part.is_empty()).then(|| parts.iter().map(|part| encode(part)).collect::<Vec<_>>().join("/"))
    };
    Some(format!("https://{site}/{}/{between}/{}/{}", names.join("/"), words(rev)?, words(path)?))
}

/// The host and the path of a repository as a remote writes them: `https://host/owner/name.git`, `ssh://git@host:22/owner/name`, or `git@host:owner/name.git`. The user,
/// the password and the port that an address may carry are left behind. A folder of this computer, a `file:` address and anything that is not written as a server's
/// are none.
fn split_remote(remote: &str) -> Option<(String, &str)> {
    let remote = remote.trim();
    let (host, path) = match remote.split_once("://") {
        Some((scheme, rest)) => {
            if !matches!(scheme.to_ascii_lowercase().as_str(), "https" | "http" | "ssh" | "git" | "git+ssh" | "ssh+git") {
                return None;
            }
            let (authority, path) = rest.split_once('/')?;
            // `user:password@host:port`: the host is what stands after the last `@` and before the colon of a port.
            (authority.rsplit('@').next()?.split(':').next()?, path)
        }
        None => {
            // `git@host:owner/name.git`: a colon after the host, with no slash before it (a path of this computer has one, or a drive).
            let (before, path) = remote.split_once(':')?;
            if before.contains('/') {
                return None;
            }
            (before.rsplit('@').next()?, path)
        }
    };
    Some((host.to_ascii_lowercase(), path))
}

/// Whether a name of an owner, a group or a repository is plain: letters, digits, dots, dashes and underscores, and not `.` or `..`.
fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && name != "." && name != ".." && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// A name of a branch or of a file as a part of an address: every byte that is not a letter, a digit or one of `-._~` is written as `%` and its two digits.
fn encode(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}
