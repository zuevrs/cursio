//! Where an agent says which version of it is the newest (`update_feed`, the slice of the card that the update notices read; the check is
//! `update_check.rs`). One of five things, each of which is one plain request that carries no version of Cursio, no token and no login:
//! nothing, a page whose body is the version, the latest release of a GitHub repository, a package of the npm registry, or an install
//! script that has the newest build written in one line of it.
//!
//! An agent with no feed gets no row in the list of newer versions and no guess: nobody has looked at where Grok and dsh tell theirs. A
//! fact about one more agent is a line in its own card.

/// Where one agent's newest version is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feed {
    /// None that a program can read. The agent is never asked about and never has a row.
    None,
    /// A page whose body is the version and nothing else (a plain text of a few characters), at this https address.
    Text(&'static str),
    /// The latest release of the GitHub repository `OWNER/NAME`: the address its `releases/latest` sends to ends in a tag, which goes through
    /// `update_version::from_tag` (`rust-v0.164.0` is `0.164.0`). The same single request that the app's own check makes.
    GithubTag(&'static str),
    /// A package of the npm registry, scoped (`@scope/name`) or not: the field `version` of `https://registry.npmjs.org/PACKAGE/latest`.
    Npm(&'static str),
    /// A script that people pipe into a shell to install the agent, at this https address, which has the newest build written into the
    /// address it downloads from (Cursor Agent: `.../lab/2026.11.13-eacade1/...`). The page is read, never run: of its FIRST line that has
    /// `marker` in it, the text after the marker up to the next `/` is the version, and it must be a build named by its day and the start
    /// of its commit (`update_version::is_dated_build`). No such line, a text of any other shape or a page of more than 64 KiB is no
    /// version and no guess (`update_check::agents::read_script`).
    Script { url: &'static str, marker: &'static str },
}

/// Where the registry tells the newest version of a package.
const REGISTRY: &str = "https://registry.npmjs.org";

impl Feed {
    /// The address that is asked for this feed, when it has one that is not the repository's page (that one is `update_check::latest_url`,
    /// and reads a redirect and not a body): the page of a `Text`, the registry's `latest` of an `Npm`, the script of a `Script`.
    pub fn body_url(self) -> Option<String> {
        match self {
            Feed::Text(url) | Feed::Script { url, .. } => Some(url.to_string()),
            Feed::Npm(package) => Some(format!("{REGISTRY}/{package}/latest")),
            Feed::None | Feed::GithubTag(_) => None,
        }
    }

    /// Whether the agent has a feed at all.
    pub fn is_told(self) -> bool {
        self != Feed::None
    }

    /// The place that tells it, in a word the person knows: where the check asks. It is what the notices' own sentences name.
    pub fn place(self) -> &'static str {
        match self {
            Feed::None => "nowhere",
            Feed::Text(_) => "the agent's download page",
            Feed::GithubTag(_) => "GitHub",
            Feed::Npm(_) => "npm",
            Feed::Script { .. } => "the agent's install page",
        }
    }
}
