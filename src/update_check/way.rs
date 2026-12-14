//! How the copy of an agent that is on this computer came to stand where it does, and the line of its card that can update a copy of that way. No window and no program is run
//! here: the place a program stands in says the way, and the card says the line. `agent_update_run` runs the line, and `give` says whether a copy is to be offered it at all.

use crate::vendors::VendorSpec;
use std::path::Path;

/// How a copy of an agent came to stand where it does, as far as its place says: the way decides which line can update it, and a line that is another way's changes another copy, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// Homebrew's: its place, with every link followed, is in a `Cellar` or a `Caskroom`.
    Homebrew,
    /// npm's: a program of a package that stands under a `node_modules`, in whichever prefix (Homebrew's own node has its prefix at `/opt/homebrew`, a version manager has its own): it is npm that put it there.
    Npm,
    /// Any other: the agent's own installer (`~/.local/bin`), the folders of bun, pnpm and yarn, a download. The agent's own update line is the way.
    Own,
}

impl Came {
    /// The word that `update.json` keeps for the way (`Record::agents_ways`): none for the agent's own installer, which is what an entry with no word says.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Came::Homebrew => Some("brew"),
            Came::Npm => Some("npm"),
            Came::Own => None,
        }
    }

    /// The way that a kept word says; a word that is none of these (a file that someone changed) is the agent's own.
    pub fn from_word(word: &str) -> Came {
        match word {
            "brew" => Came::Homebrew,
            "npm" => Came::Npm,
            _ => Came::Own,
        }
    }
}

/// `came_by` for the program at `program`: its place with every link followed, or where it was given when it cannot be looked at.
pub fn came_of(program: &Path) -> Came {
    came_by(&std::fs::canonicalize(program).unwrap_or_else(|_| program.to_path_buf()))
}

/// What a place says of how the program that stands in it came: a `Cellar` or a `Caskroom` is Homebrew's, a `node_modules` is npm's (the folders of bun, pnpm and yarn are not: their packages stand under a
/// `node_modules` that they made, `npm install -g` would put a second copy beside it, and the agent's own line is the way there), and anything else is the agent's own.
pub fn came_by(place: &Path) -> Came {
    let parts: Vec<&str> = place.components().filter_map(|part| part.as_os_str().to_str()).collect();
    if parts.iter().any(|part| matches!(*part, "Cellar" | "Caskroom")) {
        Came::Homebrew
    } else if parts.iter().any(|part| matches!(*part, ".bun" | "pnpm" | ".pnpm" | "yarn" | ".yarn")) {
        Came::Own
    } else if parts.contains(&"node_modules") {
        Came::Npm
    } else {
        Came::Own
    }
}

/// The line that updates a copy of the agent with this card that `came` put there: the card's own update line for a copy of its own installer, the card's npm way for a copy of npm's, and
/// `brew upgrade` of what the card's way with brew installs for a copy of Homebrew's (`brew install NAME` is the card's, `brew upgrade NAME` updates what it put there). None where the card has no
/// such way: nothing is guessed for it, and the row is the Terminal's.
pub fn line_for(spec: &VendorSpec, came: Came) -> Option<String> {
    let way = |label: &str| spec.install.iter().find(|way| way.label == label).map(|way| way.line);
    match came {
        Came::Own => spec.update_line.map(str::to_string),
        Came::Homebrew => way("brew").and_then(|install| install.strip_prefix("brew install ").map(|rest| format!("brew upgrade {rest}"))),
        Came::Npm => way("npm").map(str::to_string),
    }
}

/// The package that the card's way with npm installs (`npm install -g PACKAGE`), where the card has one: the newest that npm can bring to a copy of npm's is the one that this package's page names.
pub fn npm_package(spec: &VendorSpec) -> Option<&'static str> {
    spec.install.iter().find(|way| way.label == "npm").and_then(|way| way.line.strip_prefix("npm install -g "))
}

/// The line that `Open in Terminal` types for a copy that came by `came`: the line of its way where the card has one (what `Update` would have run, so that a Homebrew copy is not sent to npm and an npm copy
/// is not sent to the agent's own installer), and the card's own update line where the card has none for the way (the agent says by itself what is to be done for a copy of a way that it does not know).
pub fn typed_for(spec: &VendorSpec, came: Came) -> Option<String> {
    line_for(spec, came).or_else(|| spec.update_line.map(str::to_string))
}
