//! The parts of an address of an issue or a pull request on github.com. The chips of the Thread (`chat_ui::issue_chip`) and the links that an agent opens (`deeplink`)
//! read an address the same way, and it names no window.

/// One issue or pull request, as a link names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ref {
    pub owner: String,
    pub repo: String,
    pub number: u64,
    /// The link said `pull` and not `issues`.
    pub pull: bool,
}

impl Ref {
    /// What the cache is keyed by: GitHub does not tell `Acme/Widgets` from `acme/widgets`, and a number is the same on both sides of it.
    pub fn key(&self) -> String {
        format!("{}/{}#{}", self.owner.to_ascii_lowercase(), self.repo.to_ascii_lowercase(), self.number)
    }

    /// The address of the page, rebuilt from the parts that were understood.
    pub fn address(&self) -> String {
        format!("https://github.com/{}/{}/{}/{}", self.owner, self.repo, if self.pull { "pull" } else { "issues" }, self.number)
    }
}

/// The most digits of a number: GitHub's are far below a billion (the same bound as `gitops::named`).
const MOST_DIGITS: usize = 9;

/// The parts of an address of an issue or a pull request on github.com, none for any other address. What follows the number (`/files`,
/// `#issuecomment-1`, `?x=1`) is not a part of it; `www.` is not GitHub's host for it, and a word that is not `issues` or `pull` is not one.
pub fn ref_of_url(url: &str) -> Option<Ref> {
    let rest = url.trim().strip_prefix("https://")?;
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.split('/');
    let (host, owner, repo, word, number) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let clean = |part: &str| !part.is_empty() && part.len() <= 100 && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if !host.eq_ignore_ascii_case("github.com") || !matches!(word, "issues" | "pull") {
        return None;
    }
    if !clean(owner) || !clean(repo) || owner.starts_with(['-', '.']) || repo.starts_with(['-', '.']) {
        return None;
    }
    if number.is_empty() || number.len() > MOST_DIGITS || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number: u64 = number.parse().ok().filter(|number| *number > 0)?;
    Some(Ref { owner: owner.to_string(), repo: repo.to_string(), number, pull: word == "pull" })
}
