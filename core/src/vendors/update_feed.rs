//! Where an agent says which version of it is the newest (`update_feed`, the slice of the card that the update notices read; the check is
//! `update_check.rs`). One of six things, each of which is one plain request that carries no version of Cursio, no token and no login:
//! nothing, a page whose body is the version, the latest release of a GitHub repository, a package of the npm registry, a JSON manifest that
//! names the version, or an install script that has the newest build written in one line of it.
//!
//! An agent with no feed gets no row in the list of newer versions and no guess. A fact about one more agent is a line in its own card.

/// What stands for the computer in the address of a manifest that has one file for each kind of computer (`Feed::Manifest`).
pub const PLATFORM_HOLE: &str = "{platform}";

/// An agent's own way to a newer MAJOR line, for an agent whose ordinary update line stays inside the line it is on (OpenCode: `opencode upgrade` never leaves 1.x). Where a feed names a
/// release of a later line than the one that runs, the row says what `words` says and offers `Open in Terminal`, which types `line` into a new tab and leaves it: the jump is the
/// person's, and Cursio never runs it or presses Return for it, whatever the person allowed for the other update lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Major {
    /// The line that makes the jump, typed and not run.
    pub line: &'static str,
    /// What the agent itself says that `line` does, in its own words, which are shown as they are and not translated.
    pub words: &'static str,
}

/// An agent whose own update follows a release channel that the person chose, one of which trails the newest version that its feed names (Claude Code: `stable` is about a week behind `latest`): the
/// feed's own newest is then not what `Update` can bring, and the row must not promise it. The choice is read from the agent's own settings file, the key and nothing else of it, and Cursio never
/// writes it. Where the file does not name the trailing channel, or there is no file, nothing is known and the feed's newest stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    /// The settings file of the agent, below its folder, and the key of it that holds the choice.
    pub file: &'static str,
    pub key: &'static str,
    /// The word of that key for the channel that trails the feed, which is also what a row says of it.
    pub word: &'static str,
    /// The page of the same feed whose body is the newest version of that channel, read as a `Feed::Text` is.
    pub newest: &'static str,
}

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
    /// A JSON file at this https address whose top-level `version` is the newest version and whose other fields are not read (Devin's
    /// `.../current/manifest.json`; the registry's `latest` of a package has the same shape). An address that has `{platform}` in it is one
    /// file for each kind of computer, as the agent's own installer asks for it: the word is `platform_word`'s, and a computer that has no word has
    /// no file to ask for, so the feed is not asked there and never guessed at. A body of another shape, or of more than a manifest can be, is no
    /// version (`update_check::agents::read_manifest`).
    Manifest(&'static str),
    /// A script that people pipe into a shell to install the agent, at this https address, which has the newest build written into the
    /// address it downloads from (Cursor Agent: `.../lab/2026.11.13-eacade1/...`). The page is read, never run: of its FIRST line that has
    /// `marker` in it, the text after the marker up to the next `/` is the version, and it must be a build named by its day and the start
    /// of its commit (`update_version::is_dated_build`). No such line, a text of any other shape or a page of more than 64 KiB is no
    /// version and no guess (`update_check::agents::read_script`).
    Script { url: &'static str, marker: &'static str },
}

/// Where the registry tells the newest version of a package.
const REGISTRY: &str = "https://registry.npmjs.org";

/// The word that the installer of an agent that has one manifest for each kind of computer (Antigravity's `agy`) puts for this computer in the
/// address of its file: the system and the chip joined by `_`, and `_musl` after a Linux that has the C library musl. It is the ONE place that
/// tells it, and it names only the computers whose files were seen to answer with a version (SEEN, 2026-11-21: `darwin_arm64`, `darwin_amd64`,
/// `linux_amd64`; the musl form is the one that the installer builds for such a Linux). Any other computer (Windows, Linux on another chip, a
/// system that has no installer) has no word, and a word that nobody has seen answer is not made up for it. The inputs are what Rust says of
/// the build (`std::env::consts`), given and not read, so that a test asks for each computer.
pub fn platform_word(os: &str, arch: &str, musl: bool) -> Option<&'static str> {
    Some(match (os, arch, musl) {
        ("macos", "aarch64", _) => "darwin_arm64",
        ("macos", "x86_64", _) => "darwin_amd64",
        ("linux", "x86_64", false) => "linux_amd64",
        ("linux", "x86_64", true) => "linux_amd64_musl",
        _ => return None,
    })
}

/// `platform_word` for the computer that this runs on.
pub fn platform_here() -> Option<&'static str> {
    platform_word(std::env::consts::OS, std::env::consts::ARCH, cfg!(target_env = "musl"))
}

impl Feed {
    /// The address that is asked for this feed on this computer, when it has one that is not the repository's page (that one is
    /// `update_check::latest_url`, and reads a redirect and not a body): the page of a `Text`, the registry's `latest` of an `Npm`, the file of
    /// a `Manifest` and the script of a `Script`.
    pub fn body_url(self) -> Option<String> {
        self.body_url_on(platform_here())
    }

    /// `body_url` for a computer whose `platform_word` is given. A manifest that wants a word and is given none has no address.
    pub fn body_url_on(self, platform: Option<&str>) -> Option<String> {
        match self {
            Feed::Text(url) | Feed::Script { url, .. } => Some(url.to_string()),
            Feed::Npm(package) => Some(format!("{REGISTRY}/{package}/latest")),
            // The word is one of `platform_word`'s, and an address is never made of a word that is not a plain one.
            Feed::Manifest(url) if url.contains(PLATFORM_HOLE) => platform
                .filter(|word| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'))
                .map(|word| url.replace(PLATFORM_HOLE, word)),
            Feed::Manifest(url) => Some(url.to_string()),
            Feed::None | Feed::GithubTag(_) => None,
        }
    }

    /// Whether the agent has a feed at all, on whatever computer.
    pub fn is_told(self) -> bool {
        self != Feed::None
    }

    /// Whether the check can ask this feed on this computer: it is told, and a manifest that has a file for each kind of computer has one for this kind.
    pub fn is_asked_here(self) -> bool {
        self.is_asked_on(platform_here())
    }

    /// `is_asked_here` for a computer whose `platform_word` is given.
    pub fn is_asked_on(self, platform: Option<&str>) -> bool {
        match self {
            Feed::None => false,
            Feed::Manifest(_) => self.body_url_on(platform).is_some(),
            Feed::Text(_) | Feed::GithubTag(_) | Feed::Npm(_) | Feed::Script { .. } => true,
        }
    }

    /// The place that tells it, in a word the person knows: where the check asks. It is what the notices' own sentences name.
    pub fn place(self) -> &'static str {
        match self {
            Feed::None => "nowhere",
            Feed::Text(_) => "the agent's download page",
            Feed::GithubTag(_) => "GitHub",
            Feed::Npm(_) => "npm",
            Feed::Manifest(_) => "the agent's update manifest",
            Feed::Script { .. } => "the agent's install page",
        }
    }
}
