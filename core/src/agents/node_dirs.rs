//! Where `npm install -g`, yarn, pnpm and the managers of Node put a program, beyond the folders that `agents::search_dirs` always names.
//!
//! A window that was opened from the Dock has a bare PATH, and the pane's shell, where the person ran the install, has the one that their startup files made: an agent that
//! `npm install -g` put in a folder that only that shell knew was said not to be installed, and the page gave its install line again after the person had run it. These are the
//! places that the install goes to when npm is told another prefix (`NPM_CONFIG_PREFIX`, or `prefix=` in the person's own `~/.npmrc`: the way the npm manual tells to avoid `sudo`),
//! and the folders that nvm, fnm, asdf and mise keep for each version of Node, where the programs of one version stay.
//!
//! Nothing is run and no PATH is split here: the places are read from variables and one small file of the person's home, which a test hands in. Only folders named from the root
//! count, as everywhere else (`agents::path_dirs`), and the person's home is the only place that a file is read from: never a project's `.npmrc`.

use crate::os_paths::below;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The most versions of Node that one manager keeps that are looked in, the newest first: a person has a few, and the programs that `npm install -g` put in a version stay in it.
pub(super) const MOST_VERSIONS: usize = 12;

/// The most of `~/.npmrc` that is read: a file of settings, which is a few lines.
const MOST_NPMRC: u64 = 64 * 1024;

/// The folders that a global install of npm, yarn or pnpm, or a manager of Node, puts programs in, under `home`. `var` says what a variable is (the environment of the process, or what a
/// test hands in). Folders that are not there are named too (a lookup that stats them finds nothing), except under a manager's folder of versions, where only the versions that are
/// there are. `from_disk` says whether the disk is asked at all: where it is not, the person's `~/.npmrc` is not read and the versions that a manager keeps are not listed, so that the
/// answer is every folder that is named without a look and nothing waits for a home that does not answer (`agents::search_dirs_within`).
pub(super) fn node_tool_dirs(home: &Path, var: &dyn Fn(&str) -> Option<OsString>, from_disk: bool) -> Vec<PathBuf> {
    let versions = |root: &Path, tail: &str| if from_disk { versions_in(root, tail) } else { Vec::new() };
    let mut dirs: Vec<PathBuf> = Vec::new();
    // The prefix that npm is told, by the environment first and then by the person's own file; a program is in its `bin` (on Windows in the prefix itself).
    for name in ["NPM_CONFIG_PREFIX", "npm_config_prefix"] {
        if let Some(prefix) = var(name).map(PathBuf::from) {
            dirs.extend(programs_of_prefix(prefix));
        }
    }
    if let Some(prefix) = from_disk.then(|| npmrc_prefix(home)).flatten() {
        dirs.extend(programs_of_prefix(prefix));
    }
    // pnpm's home is the folder that holds its global programs, and the default places of yarn, pnpm and the manual's `~/.npm-packages`.
    dirs.extend(var("PNPM_HOME").map(PathBuf::from));
    for sub in [".npm-packages/bin", ".yarn/bin", ".config/yarn/global/node_modules/.bin", "Library/pnpm", ".local/share/pnpm"] {
        dirs.push(below(home, sub));
    }
    // The managers of Node keep each version in a folder of its own, with its own global programs. nvm keeps them where `NVM_DIR` says, else in `~/.nvm` and in the folder that its install
    // script picks for a person who has `XDG_CONFIG_HOME` (`$XDG_CONFIG_HOME/nvm`, `~/.config/nvm` for a window from the Dock, which has no such variable).
    let config = crate::os_paths::xdg_folder(var("XDG_CONFIG_HOME")).unwrap_or_else(|| home.join(".config"));
    let nvm_roots = match var("NVM_DIR").map(PathBuf::from).filter(|dir| dir.is_absolute()) {
        Some(moved) => vec![moved],
        None => vec![home.join(".nvm"), below(&config, "nvm")],
    };
    for nvm in nvm_roots {
        dirs.extend(versions(&below(&nvm, "versions/node"), "bin"));
    }
    for fnm in [".local/share/fnm/node-versions", ".fnm/node-versions", "Library/Application Support/fnm/node-versions"] {
        dirs.extend(versions(&below(home, fnm), "installation/bin"));
    }
    dirs.push(below(home, ".asdf/shims"));
    dirs.extend(versions(&below(home, ".asdf/installs/nodejs"), "bin"));
    // mise too: a person who runs `mise activate` has the folder of the Node it chose on the PATH and no folder of shims, so what `npm install -g` put there is in no shim folder
    // (`agents::home_dirs` names the shims for the one who uses them).
    dirs.extend(versions(&below(home, ".local/share/mise/installs/node"), "bin"));
    // Only what is named from the root, each once.
    let mut seen: Vec<PathBuf> = Vec::new();
    dirs.retain(|dir| {
        let fresh = dir.is_absolute() && !seen.contains(dir);
        if fresh {
            seen.push(dir.clone());
        }
        fresh
    });
    dirs
}

/// Where a program is that `npm install -g` put under `prefix`: `prefix/bin`, and on Windows the prefix itself.
fn programs_of_prefix(prefix: PathBuf) -> Option<PathBuf> {
    (!prefix.as_os_str().is_empty()).then(|| if cfg!(windows) { prefix } else { prefix.join("bin") })
}

/// The `prefix` that the person's `~/.npmrc` sets, if it does and names a folder from the root.
fn npmrc_prefix(home: &Path) -> Option<PathBuf> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(home.join(".npmrc")).ok()?.take(MOST_NPMRC).read_to_end(&mut bytes).ok()?;
    // Read as npm reads it: as UTF-8, where a byte that is no letter of it is a replacement mark and the lines around it are still read. A file that a Notepad saved in the code page of a PC (a comment in
    // Cyrillic) is no UTF-8 text, and the plain line of its prefix says it all the same.
    prefix_in(&String::from_utf8_lossy(&bytes), home)
}

/// The `prefix` that a `.npmrc` says: the last `prefix=` line wins, a `~` or `$HOME` (also `${HOME}`) at its start is the person's home, quotes are not part of it, and a folder that is
/// not named from the root is no answer (npm would take it from the folder that a command runs in). The mark that a program puts at the start of a file to say that it is UTF-8 (Windows
/// PowerShell's `Out-File -Encoding utf8` and `Set-Content -Encoding utf8` write it) is blank to npm's reader, as it is here: it is no part of the first key.
pub(super) fn prefix_in(text: &str, home: &Path) -> Option<PathBuf> {
    let blank = |ch: char| ch.is_whitespace() || ch == '\u{feff}';
    let value = text
        .lines()
        .map(|line| line.trim_matches(blank))
        .filter(|line| !line.starts_with([';', '#']))
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| key.trim_matches(blank) == "prefix")
        .map(|(_, value)| value.trim_matches(blank).trim_matches(['"', '\'']).trim_matches(blank))
        .next_back()?;
    let home_text = home.to_string_lossy();
    let rest = ["${HOME}", "$HOME", "~"].iter().find_map(|word| value.strip_prefix(word));
    let path = match rest {
        Some(rest) if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') => PathBuf::from(format!("{home_text}{rest}")),
        Some(_) => return None,
        None => PathBuf::from(value),
    };
    path.is_absolute().then_some(path)
}

/// The folders `tail` of each version of Node that a manager keeps under `root` (`v22.11.0` or `22.11.0`), the newest version first and at most `MOST_VERSIONS`; only those that exist.
fn versions_in(root: &Path, tail: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    let mut found: Vec<(Vec<u64>, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let numbers = version_numbers(&entry.file_name().to_string_lossy())?;
            let bin = below(&entry.path(), tail);
            bin.is_dir().then_some((numbers, bin))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().take(MOST_VERSIONS).map(|(_, bin)| bin).collect()
}

/// The numbers of a version's folder name: `v22.11.0` is `[22, 11, 0]`. A name that is no version is none.
fn version_numbers(name: &str) -> Option<Vec<u64>> {
    let name = name.strip_prefix('v').unwrap_or(name);
    let numbers: Option<Vec<u64>> = name.split('.').map(|part| part.parse().ok()).collect();
    numbers.filter(|numbers| !numbers.is_empty())
}
