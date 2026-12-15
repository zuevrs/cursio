//! The link to a file of the project on the page of the host that keeps its remote, a line or lines of it too (`Copy remote URL`): the window's, read only. `file_link` asks git where the
//! remote is, which of its commits or branches the file can be looked at on, and that the file is there; `parse` and `link` are the plain part (what an address is, how a host writes a link),
//! with nothing of git in it.
//!
//! What is read is bounded and has no shell: the names that git gave (a remote, a branch) are what is handed to git again, and none of them is an option. What stands before an `@` in an
//! address (a user, or a token) is never kept, so that no secret reaches a clipboard or a sentence.

use super::*;

/// How a host writes the address of a file and of a line of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    GitHub,
    GitLab,
    Bitbucket,
    /// Gitea, Forgejo and Codeberg write it alike.
    Gitea,
}

/// A remote read from its address: how its host writes links, and the page of the project (no `.git`, no end slash, no credentials).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub host: Host,
    pub page: String,
}

/// What a link names the file at: a commit's hash in full, or the name of a branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rev<'a> {
    Commit(&'a str),
    Branch(&'a str),
}

/// The host's way, known by its name: a self-hosted one carries the name of its program in its own (`github.example.com`, `gitlab.example.org`).
fn host_of(name: &str) -> Option<Host> {
    let name = name.to_ascii_lowercase();
    if name.contains("github") {
        Some(Host::GitHub)
    } else if name.contains("gitlab") {
        Some(Host::GitLab)
    } else if name.contains("bitbucket") {
        Some(Host::Bitbucket)
    } else if name.contains("gitea") || name.contains("forgejo") || name.contains("codeberg") {
        Some(Host::Gitea)
    } else {
        None
    }
}

/// The page of a remote's address: `https://host/a/b.git`, `git@host:a/b.git`, `ssh://git@host:22/a/b` and `git://host/a/b` are all `https://host/a/b`.
/// What stands before an `@` (a user, or a token) is never kept: the page is what goes onto a clipboard. A path on the disk is no remote of a host.
/// The host is not known when the program that serves it is not named in it.
pub fn parse(address: &str) -> Option<Remote> {
    let address = address.trim();
    let (secure, rest) = if let Some(rest) = address.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = address.strip_prefix("http://") {
        (false, rest)
    } else if let Some(rest) = address.strip_prefix("ssh://").or_else(|| address.strip_prefix("git://")) {
        (true, rest)
    } else if address.contains("://") || address.starts_with('/') || address.starts_with('.') || address.starts_with('~') {
        return None;
    } else {
        // `user@host:path`: the colon ends the host and is no port.
        let (front, path) = address.split_once(':')?;
        let host = front.rsplit_once('@').map_or(front, |(_, host)| host);
        return page_of(true, host, path, false);
    };
    let (front, path) = rest.split_once('/')?;
    let host = front.rsplit_once('@').map_or(front, |(_, host)| host);
    // A port that an `ssh://` address has is the port of ssh and not of the web page; the web page of an `http` one keeps its own.
    let web = address.starts_with("http");
    page_of(secure, host, path, web)
}

fn page_of(secure: bool, host: &str, path: &str, keep_port: bool) -> Option<Remote> {
    let name = if keep_port { host } else { host.split(':').next().unwrap_or(host) };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let kind = host_of(name.split(':').next().unwrap_or(name))?;
    if name.is_empty() || !path.contains('/') {
        return None;
    }
    let scheme = if secure { "https" } else { "http" };
    Some(Remote { host: kind, page: format!("{scheme}://{name}/{path}") })
}

/// A part of a link: every byte that is not a letter, a digit, `-`, `.`, `_`, `~` or the slash is written as `%` and its two hex digits, so that a
/// space, a `#` or a `?` in the name of a file does not end the path early, and what is not ASCII is written as its UTF-8 bytes.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The link to the file `rel` (from the root of the project, with slashes) at `rev`, and to its lines `first` to `last` (counted from one) when they are given.
pub fn link(remote: &Remote, rev: Rev<'_>, rel: &str, lines: Option<(usize, usize)>) -> String {
    let rel = encoded(rel);
    let (first, last) = lines.map_or((0, 0), |(a, b)| (a.min(b), a.max(b)));
    let (path, fragment) = match remote.host {
        Host::GitHub => {
            let name = match rev {
                Rev::Commit(oid) | Rev::Branch(oid) => encoded(oid),
            };
            (format!("{}/blob/{name}/{rel}", remote.page), range(first, last, "#L", "-L"))
        }
        Host::GitLab => {
            let name = match rev {
                Rev::Commit(oid) | Rev::Branch(oid) => encoded(oid),
            };
            (format!("{}/-/blob/{name}/{rel}", remote.page), range(first, last, "#L", "-"))
        }
        Host::Bitbucket => {
            let name = match rev {
                Rev::Commit(oid) | Rev::Branch(oid) => encoded(oid),
            };
            (format!("{}/src/{name}/{rel}", remote.page), range(first, last, "#lines-", ":"))
        }
        Host::Gitea => {
            let way = match rev {
                Rev::Commit(oid) => format!("commit/{}", encoded(oid)),
                Rev::Branch(name) => format!("branch/{}", encoded(name)),
            };
            (format!("{}/src/{way}/{rel}", remote.page), range(first, last, "#L", "-L"))
        }
    };
    format!("{path}{fragment}")
}

/// The part of a link that names the lines: none for no line, one for one, and a pair joined as the host writes it.
fn range(first: usize, last: usize, start: &str, join: &str) -> String {
    match (first, last) {
        (0, _) | (_, 0) => String::new(),
        (first, last) if first == last => format!("{start}{first}"),
        (first, last) => format!("{start}{first}{join}{last}"),
    }
}

/// Why there is no link to give: what a person is told instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoLink {
    /// The project has no remote.
    NoRemote,
    /// The remote is on a host that has no way of writing a link that is known here.
    Unknown { remote: String },
    /// The project has no commit yet.
    NoCommit,
    /// None of the branches of the remote is known here (it was not fetched).
    NotFetched { remote: String },
    /// The remote does not have the file.
    NotThere,
    /// Git refused, or the path is none of the project's.
    Git(Error),
}

impl From<Error> for NoLink {
    fn from(error: Error) -> NoLink {
        NoLink::Git(error)
    }
}

impl NoLink {
    /// The sentence for a person. A remote is named by the name that git has for it, never by its address.
    pub fn words(&self) -> String {
        match self {
            NoLink::NoRemote => tr!("This project has no remote, so there is no page to link to").to_string(),
            NoLink::Unknown { remote } => tr_f!("The remote {remote} is not on a host that links can be made for (GitHub, GitLab, Bitbucket or Gitea)", remote = remote),
            NoLink::NoCommit => tr!("There is no commit yet to link to").to_string(),
            NoLink::NotFetched { remote } => tr_f!("None of the branches of the remote {remote} is known here: fetch it, and ask again", remote = remote),
            NoLink::NotThere => tr!("That file is not on the remote yet").to_string(),
            NoLink::Git(error) => error.to_string(),
        }
    }
}

/// The branch the folder is on: none when HEAD is on a commit.
fn branch_of(root: &Path) -> Result<Option<String>, Error> {
    let ran = git(root, &["symbolic-ref", "-q", "HEAD"], QUICK, true, None)?;
    // `-q` ends with 1 for a HEAD that is no branch; any other code is git refusing the folder.
    if ran.ok() {
        Ok(branch_said(&ran.out()))
    } else if ran.code == Some(1) {
        Ok(None)
    } else {
        Err(failure(&ran))
    }
}

/// The remote that links are made for: the one the branch follows when it follows one, else `origin`, else the first that there is.
fn remote_of(root: &Path, branch: Option<&str>) -> Result<String, NoLink> {
    let listed = git_ok(root, &["remote"], QUICK, true, None)?.out();
    // A name that begins with a dash is never handed back to git.
    let names: Vec<&str> = listed.lines().map(str::trim).filter(|name| !name.is_empty() && !name.starts_with('-')).collect();
    if let Some(branch) = branch {
        let key = format!("branch.{branch}.remote");
        let ran = git(root, &["config", "--get", &key], QUICK, true, None)?;
        let said = ran.out();
        if ran.ok() && names.contains(&said.trim()) {
            return Ok(said.trim().to_string());
        }
    }
    if names.contains(&"origin") {
        return Ok("origin".to_string());
    }
    names.first().map(|name| name.to_string()).ok_or(NoLink::NoRemote)
}

/// The commit that `rev` names, whole: none when there is no such commit (a project with no commit yet).
fn oid_of(root: &Path, rev: &str) -> Result<Option<String>, Error> {
    let named = rev.to_string() + "^{commit}";
    let ran = git(root, &["rev-parse", "--verify", "--quiet", &named], QUICK, true, None)?;
    if ran.ok() {
        let oid = ran.out().trim().to_string();
        return Ok((!oid.is_empty() && oid.chars().all(|ch| ch.is_ascii_hexdigit())).then_some(oid));
    }
    if ran.code == Some(1) { Ok(None) } else { Err(failure(&ran)) }
}

/// Whether git has this name as a ref (`refs/remotes/origin/main`).
fn has_ref(root: &Path, name: &str) -> Result<bool, Error> {
    let ran = git(root, &["rev-parse", "--verify", "--quiet", name], QUICK, true, None)?;
    if ran.ok() {
        Ok(true)
    } else if ran.code == Some(1) {
        Ok(false)
    } else {
        Err(failure(&ran))
    }
}

/// The branch of the remote that a link may name: the one the folder's branch follows when the remote has it, else the one the remote itself points at (`refs/remotes/NAME/HEAD`).
fn branch_on(root: &Path, remote: &str, branch: Option<&str>) -> Result<Option<String>, Error> {
    if let Some(branch) = branch {
        let key = format!("branch.{branch}.merge");
        let ran = git(root, &["config", "--get", &key], QUICK, true, None)?;
        let said = ran.out();
        if let Some(name) = said.trim().strip_prefix("refs/heads/").filter(|name| ran.ok() && !name.is_empty() && !name.starts_with('-'))
            && has_ref(root, &format!("refs/remotes/{remote}/{name}"))?
        {
            return Ok(Some(name.to_string()));
        }
    }
    let at = format!("refs/remotes/{remote}/HEAD");
    let ran = git(root, &["symbolic-ref", "-q", &at], QUICK, true, None)?;
    let said = ran.out();
    // The whole name, cut by the remote's own: the short one (`origin/main`) is `remotes/origin/main` where a branch of the project has that name.
    Ok(said.trim().strip_prefix(&format!("refs/remotes/{remote}/")).filter(|name| ran.ok() && !name.is_empty() && !name.starts_with('-')).map(str::to_string))
}

/// The link to the file at `path` (from the root of the project) on the page of the host that keeps the project's remote, and to its lines `first` to `last` when they are given. The
/// commit that the folder is on is what is linked to when the remote has it (a link to it does not move); when it has not, the branch that the folder's branch follows, else the one the
/// remote points at. What stops a link is told by `NoLink`: no remote, a host that is not known, no commit, no branch of the remote that is here, and a file that is not on the remote yet.
/// Nothing is sent to the remote: its refs are those of the last fetch.
pub fn file_link(root: &Path, path: &str, lines: Option<(usize, usize)>) -> Result<String, NoLink> {
    let rel = clean(path)?;
    let branch = branch_of(root)?;
    let remote = remote_of(root, branch.as_deref())?;
    let address = git_ok(root, &["remote", "get-url", &remote], QUICK, true, None)?.out();
    let Some(page) = parse(&address) else { return Err(NoLink::Unknown { remote }) };
    let Some(head) = oid_of(root, "HEAD")? else { return Err(NoLink::NoCommit) };
    // The folder of the project may be a folder inside the working tree of git and not its top: a link names the file from the top, as the host has it.
    let prefix = git_ok(root, &["rev-parse", "--show-prefix"], QUICK, true, None)?.out();
    let rel = format!("{}{rel}", prefix.trim());
    let held = git_ok(root, &["for-each-ref", "--contains", &head, "--count=1", "--format=%(refname)", &format!("refs/remotes/{remote}/*")], QUICK, true, None)?;
    let on_branch;
    let (rev, spec) = if !held.out().trim().is_empty() {
        (Rev::Commit(&head), format!("{head}:{rel}"))
    } else {
        let Some(name) = branch_on(root, &remote, branch.as_deref())? else { return Err(NoLink::NotFetched { remote }) };
        on_branch = name;
        (Rev::Branch(&on_branch), format!("refs/remotes/{remote}/{on_branch}:{rel}"))
    };
    // A link to a file that the host does not have is a page that is not found: that is told here instead.
    if !git(root, &["cat-file", "-e", &spec], QUICK, true, None)?.ok() {
        return Err(NoLink::NotThere);
    }
    Ok(link(&page, rev, &rel, lines))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(address: &str) -> Option<String> {
        parse(address).map(|remote| remote.page)
    }

    #[test]
    fn every_way_a_remote_is_written_is_the_same_page() {
        for address in [
            "https://github.com/zuevrs/cursio.git",
            "https://github.com/zuevrs/cursio",
            "https://github.com/zuevrs/cursio/",
            "git@github.com:zuevrs/cursio.git",
            "ssh://git@github.com/zuevrs/cursio.git",
            "ssh://git@github.com:22/zuevrs/cursio.git",
            "git://github.com/zuevrs/cursio.git",
            "  https://github.com/zuevrs/cursio.git\n",
        ] {
            assert_eq!(page(address).as_deref(), Some("https://github.com/zuevrs/cursio"), "{address}");
        }
    }

    #[test]
    fn what_stands_before_an_at_sign_never_reaches_the_page() {
        let said = page("https://zuevrs:ghp_secret123@github.com/zuevrs/cursio.git").unwrap();
        assert_eq!(said, "https://github.com/zuevrs/cursio");
        assert!(!said.contains("secret") && !said.contains('@'));
        // A token with an `@` in it is cut at the last one: the host is what follows it.
        assert_eq!(page("https://user:p@ss@gitlab.com/g/p.git").as_deref(), Some("https://gitlab.com/g/p"));
    }

    #[test]
    fn the_web_page_keeps_its_port_and_the_ssh_one_drops_it() {
        assert_eq!(page("https://gitlab.example.org:8443/g/p.git").as_deref(), Some("https://gitlab.example.org:8443/g/p"));
        assert_eq!(page("ssh://git@gitlab.example.org:2222/g/p.git").as_deref(), Some("https://gitlab.example.org/g/p"));
        assert_eq!(page("http://gitea.lan/me/it.git").as_deref(), Some("http://gitea.lan/me/it"));
    }

    #[test]
    fn a_path_on_a_disk_and_a_host_that_is_not_known_are_no_page() {
        for address in ["/Users/me/project", "../project", "~/project", "file:///tmp/repo.git", "", "origin", "https://example.com/a/b.git", "git@example.com:a/b.git", "https://github.com/", "https://github.com/onlyowner"] {
            assert_eq!(page(address), None, "{address}");
        }
    }

    #[test]
    fn a_group_of_gitlab_may_be_deeper_than_two() {
        assert_eq!(page("git@gitlab.com:group/sub/inner/project.git").as_deref(), Some("https://gitlab.com/group/sub/inner/project"));
    }

    #[test]
    fn each_host_writes_the_file_and_the_lines_its_own_way() {
        let oid = "0123456789abcdef0123456789abcdef01234567";
        let github = parse("git@github.com:o/r.git").unwrap();
        assert_eq!(link(&github, Rev::Commit(oid), "src/main.rs", None), format!("https://github.com/o/r/blob/{oid}/src/main.rs"));
        assert_eq!(link(&github, Rev::Branch("main"), "src/main.rs", Some((7, 7))), "https://github.com/o/r/blob/main/src/main.rs#L7");
        assert_eq!(link(&github, Rev::Branch("main"), "src/main.rs", Some((7, 12))), "https://github.com/o/r/blob/main/src/main.rs#L7-L12");
        let gitlab = parse("https://gitlab.com/g/p.git").unwrap();
        assert_eq!(link(&gitlab, Rev::Branch("main"), "a.rs", Some((3, 9))), "https://gitlab.com/g/p/-/blob/main/a.rs#L3-9");
        let bitbucket = parse("git@bitbucket.org:o/r.git").unwrap();
        assert_eq!(link(&bitbucket, Rev::Branch("main"), "a.rs", Some((3, 9))), "https://bitbucket.org/o/r/src/main/a.rs#lines-3:9");
        assert_eq!(link(&bitbucket, Rev::Branch("main"), "a.rs", Some((3, 3))), "https://bitbucket.org/o/r/src/main/a.rs#lines-3");
        let gitea = parse("https://codeberg.org/o/r.git").unwrap();
        assert_eq!(link(&gitea, Rev::Commit(oid), "a.rs", Some((3, 9))), format!("https://codeberg.org/o/r/src/commit/{oid}/a.rs#L3-L9"));
        assert_eq!(link(&gitea, Rev::Branch("dev"), "a.rs", None), "https://codeberg.org/o/r/src/branch/dev/a.rs");
    }

    #[test]
    fn lines_given_the_wrong_way_round_or_as_zero_are_put_right() {
        let github = parse("git@github.com:o/r.git").unwrap();
        assert_eq!(link(&github, Rev::Branch("main"), "a", Some((12, 7))), "https://github.com/o/r/blob/main/a#L7-L12");
        assert_eq!(link(&github, Rev::Branch("main"), "a", Some((0, 0))), "https://github.com/o/r/blob/main/a");
    }

    #[test]
    fn a_name_with_a_space_a_hash_or_accents_stays_one_path() {
        let github = parse("git@github.com:o/r.git").unwrap();
        assert_eq!(link(&github, Rev::Branch("feature/x y"), "docs/a b#c?d%e.md", None), "https://github.com/o/r/blob/feature/x%20y/docs/a%20b%23c%3Fd%25e.md");
        assert_eq!(link(&github, Rev::Branch("main"), "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}.txt", None), "https://github.com/o/r/blob/main/%D0%BF%D1%80%D0%B8%D0%B2%D0%B5%D1%82.txt");
    }
}
