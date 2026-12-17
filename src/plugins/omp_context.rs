//! The extension that hands omp's breakdown of its context to a Thread (`extensions/omp_context.ts`): the maker of the status line `cursio.context.v1` that
//! `acp::context_parts::omp_status` reads.
//!
//! It is none of `plugins::Which` (the extensions that tell a pane how an agent is, which `cursio hooks install` puts in for the agents that are named and the
//! first run's Set up puts in with the hooks): this one is put in only by `cursio hooks install omp --context`, which says what it would write first (`--dry-run`), and
//! only in the folder where omp on this computer reads its extensions (the account in use, `vendors::omp::omp_folder`). Nothing of omp's own is read or written but that
//! one file: no setting, no profile that is not the one in use, no extension that is switched off. Where the environment selects a named profile of omp the file is not
//! put in at all, because a profile reads only its own folder and is the person's to change; the command prints the file for that case instead (`cursio hooks omp --context`).

use super::{Mine, edited_words, mine, read, write};
use crate::install::shown;
use std::path::{Path, PathBuf};

/// What the extension says, with the mark of Cursio's on its first line. A `static`, so that the program holds its text once.
pub static SOURCE: &str = include_str!("../../extensions/omp_context.ts");

/// Its file in omp's folder: a name of its own, so that no file of the person's is at the place.
const FILE: [&str; 2] = ["extensions", "cursio-context.ts"];

/// The oldest omp that Cursio has seen give an extension the breakdown (`getContextBreakdown`, read in the `runtime-init.ts` of 19.4.9 and 19.7.1); 18.6.1 and 19.0.0 give none.
pub const FIRST_WITH: &str = "19.4.9";

/// The file of the extension, in a folder of omp's.
pub fn file_in(folder: &Path) -> PathBuf {
    FILE.iter().fold(folder.to_path_buf(), |path, part| path.join(part))
}

/// What the environment says of omp, which no file of Cursio's tells and the extension depends on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around {
    /// The named profile of omp that the environment selects (`profile_of`); none for the default one.
    pub profile: Option<String>,
    /// What `omp --version` printed for the omp that the PATH finds; none where there is none or it did not say.
    pub version: Option<String>,
}

impl Around {
    /// What this computer says. The version is asked of the program, as the Agents page asks it (`catalogue::version_of_binary`), only where `with_version` is set, which is for the one verb
    /// that says what it comes to (`install`); nothing else of omp is run, and `status` and `uninstall` run none of it.
    pub fn here(with_version: bool) -> Around {
        let version = with_version
            .then(|| crate::agents::find("omp", &crate::agents::search_dirs()).and_then(|program| crate::catalogue::version_of_binary(&program, &["--version"])))
            .flatten();
        Around { profile: profile_of(|name| std::env::var(name).ok()), version }
    }
}

/// The named profile that an environment selects (omp's `docs/config-usage.md`): `OMP_PROFILE` wins where it is defined, even empty, and `PI_PROFILE` is the older word for it;
/// `default`, empty and blank all select the default profile, which is none here.
pub fn profile_of(env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let said = env("OMP_PROFILE").or_else(|| env("PI_PROFILE"))?;
    let name = said.trim();
    (!name.is_empty() && name != "default").then(|| name.to_string())
}

/// What the file does and what it leaves alone, in the lines that are said before it is written and after.
fn about(around: &Around) -> Vec<String> {
    let mut lines = vec![
        "it hands Cursio omp's own count of what the context is made of, as one status line under the key cursio.context.v1, after a turn, a compaction and a change of session".to_string(),
        "it speaks only in omp's RPC mode, which a Thread of Cursio runs; it runs no command, opens no connection, reads and writes no file, and changes no setting of omp".to_string(),
        "omp's settings are not read or changed: where extensions are off (--no-extensions, or the file is named in disabledExtensions) it does not load, and Cursio turns nothing on".to_string(),
    ];
    if let Some(version) = around.version.as_deref().filter(|version| crate::vendors::npm_spec::is_older(version, FIRST_WITH)) {
        lines.push(format!(
            "the omp that the PATH finds says {version}: omp before {FIRST_WITH} gives an extension no breakdown, so there the file says nothing (updating omp is yours to do; /context in the tray stays the way to ask)"
        ));
    }
    lines
}

/// Why nothing is put in while a named profile of omp is selected: the profile reads its own folder and no other, and it is not Cursio's to change.
fn profile_words(profile: &str) -> String {
    format!(
        "omp's profile {profile} is selected here, and a profile reads only its own folder of extensions (profiles/{profile}/agent/extensions in omp's folder), which is yours to change: \
         Cursio puts nothing in it (`cursio hooks omp --context` prints the file, for you to put there)"
    )
}

/// What `cursio hooks install`, `uninstall` or `status` comes to for the extension in omp's folder on this computer: what is said of it, line by line, and what went wrong if something did.
pub fn command(verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    command_in(verb, &crate::vendors::omp::omp_folder(), dry, &Around::here(verb == "install"))
}

/// The same in a folder that is given and with what the environment says given too.
pub(crate) fn command_in(verb: &str, folder: &Path, dry: bool, around: &Around) -> (Vec<String>, Option<String>) {
    let path = file_in(folder);
    let place = shown(&path);
    let text = match read(&path) {
        Ok(text) => text,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let found = text.as_deref().map(|text| mine(text, SOURCE));
    // Whose file it is, where it is not Cursio's to change: somebody else's, or Cursio's that a person has changed since.
    let left_alone = || match found {
        Some(Mine::Edited) => Some(edited_words(&path.display().to_string())),
        Some(Mine::Not) => Some(format!("{} is somebody else's file, not Cursio's; it is left as it is (move it away, and Cursio puts its own)", path.display())),
        _ => None,
    };
    match verb {
        "status" => {
            if let Some(problem) = left_alone() {
                return (Vec::new(), Some(problem));
            }
            let mut lines = vec![match found {
                None => format!("no context extension in {place}"),
                Some(Mine::Current) => format!("the context extension is in {place}"),
                _ => format!("an older Cursio's context extension is in {place}; `cursio hooks install omp --context` brings it up to date"),
            }];
            if let Some(profile) = &around.profile {
                lines.push(format!("omp's profile {profile} is selected here: it reads its own folder of extensions and not this one"));
            }
            (lines, None)
        }
        "install" => {
            if let Some(problem) = left_alone() {
                return (Vec::new(), Some(problem));
            }
            if let Some(profile) = &around.profile {
                return (Vec::new(), Some(profile_words(profile)));
            }
            if found == Some(Mine::Current) {
                return (vec![format!("{place} already has Cursio's context extension")], None);
            }
            let older = text.is_some();
            let mut lines = Vec::new();
            if dry {
                let counted = crate::figures::counted_en(SOURCE.lines().count(), "line", "lines");
                lines.push(format!("would write {place}: {counted} (nothing was written)"));
            } else {
                if let Err(error) = write(&path, SOURCE) {
                    return (Vec::new(), Some(crate::io_words::cannot("write", path.display(), &error)));
                }
                lines.push(if older {
                    format!("replaced an older Cursio's context extension in {place}")
                } else {
                    format!("put Cursio's context extension in {place} (a new file)")
                });
                lines.push("(omp reads its extensions when a session starts: it counts from the next session)".to_string());
            }
            lines.extend(about(around));
            (lines, None)
        }
        _ => {
            let Some(_) = text else {
                return (vec![format!("{place} has none of Cursio's context extension: no file")], None);
            };
            if let Some(problem) = left_alone() {
                return (Vec::new(), Some(problem));
            }
            if dry {
                return (vec![format!("would remove {place} (nothing was removed)")], None);
            }
            match std::fs::remove_file(&path) {
                Ok(()) => (vec![format!("took Cursio's context extension out of {place}")], None),
                Err(error) => (Vec::new(), Some(crate::io_words::cannot("remove", path.display(), &error))),
            }
        }
    }
}

/// What `cursio hooks omp --context` prints: where omp reads extensions, and the extension, for a person who puts it there by hand (a named profile's folder, or any other place).
pub fn explain() -> String {
    format!(
        "omp: put this where omp looks for extensions, which is {} in omp's folder for the profile in use (a file that begins with the line it has now is known for Cursio's by\n\
         `cursio hooks uninstall omp --context`). It says nothing outside omp's RPC mode, which a Thread of Cursio runs, and nothing in an omp older than {FIRST_WITH}:\n\n{SOURCE}",
        FILE.join("/")
    )
}

#[cfg(test)]
mod tests;
