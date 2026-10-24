//! Cursio's extensions for the agents that load files of their own: pi and
//! OpenCode. What they say is what Warp made up for agents to tell a terminal
//! (see `osc`): `cursio hooks install pi` puts a file in the folder where pi
//! looks for extensions, `cursio hooks install opencode` one where OpenCode
//! looks for plugins, and `uninstall` takes it out again.
//!
//! A file is Cursio's if it says so on its first line, and nothing else is
//! touched: a file of that name that is somebody else's is left where it is.
//! omp has nothing to install. It says how it is by itself, where it is told
//! that it is heard, and Cursio's panes tell it. dsh's plugin is a file and a
//! row in the patch file that dsh reads, which is `plugins/dsh.rs`.

pub mod dsh;

use crate::install::{Hooked, shown};
use crate::procinfo;
use std::path::{Path, PathBuf};

/// What a file of Cursio's says on its first line, with the version of the
/// extension: a file that has a number other than the one this Cursio has is
/// from another Cursio.
const MARK: &str = "cursio-extension:";

const PI: &str = include_str!("../extensions/pi.ts");
const OPENCODE: &str = include_str!("../extensions/opencode.js");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Pi,
    OpenCode,
}

impl Which {
    pub const ALL: [Which; 2] = [Which::Pi, Which::OpenCode];

    /// The name of the program, which is what is typed after `cursio hooks install`.
    pub fn word(self) -> &'static str {
        match self {
            Which::Pi => "pi",
            Which::OpenCode => "opencode",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Which::Pi => "pi",
            Which::OpenCode => "OpenCode",
        }
    }

    pub fn from_word(word: &str) -> Option<Which> {
        Which::ALL.into_iter().find(|which| which.word() == word)
    }

    /// Where the agent keeps its things: pi in the folder `PI_CODING_AGENT_DIR`
    /// names, OpenCode in the one `OPENCODE_CONFIG_DIR` does, or where the
    /// freedesktop way of it puts them.
    pub fn folder(self) -> PathBuf {
        let given = |variable: &str| std::env::var_os(variable).filter(|path| !path.is_empty()).map(PathBuf::from);
        let home = procinfo::home().unwrap_or_default();
        match self {
            Which::Pi => given("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi").join("agent")),
            Which::OpenCode => given("OPENCODE_CONFIG_DIR")
                .or_else(|| given("XDG_CONFIG_HOME").map(|config| config.join("opencode")))
                .unwrap_or_else(|| home.join(".config").join("opencode")),
        }
    }

    /// The file of Cursio's, in a folder of the agent's.
    pub fn file_in(self, folder: &Path) -> PathBuf {
        match self {
            Which::Pi => folder.join("extensions").join("cursio.ts"),
            Which::OpenCode => folder.join("plugins").join("cursio.js"),
        }
    }

    pub fn path(self) -> PathBuf {
        self.file_in(&self.folder())
    }

    /// What the file says.
    pub fn source(self) -> &'static str {
        match self {
            Which::Pi => PI,
            Which::OpenCode => OPENCODE,
        }
    }

    /// When a program that is running reads its extensions again, for the
    /// words said after `install`.
    fn when_read(self) -> &'static str {
        match self {
            Which::Pi => "a pi that is running reads its extensions when it starts, or at /reload",
            Which::OpenCode => "an OpenCode that is running reads its plugins when it starts",
        }
    }
}

/// Whether a file is one of Cursio's: it says so in its first lines.
fn is_ours(text: &str) -> bool {
    text.lines().take(3).any(|line| line.contains(MARK))
}

fn read(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(crate::io_words::cannot("read", path.display(), &error)),
    }
}

/// How the agent stands with Cursio's extension, and where it is, as it is
/// shown. Changes nothing.
pub fn hooked(which: Which) -> (Hooked, String) {
    hooked_in(which, &which.folder())
}

/// Replaces an older Cursio extension in `which.folder()` with the current one, leaving any absent or foreign file alone.
pub fn refresh_if_old(which: Which) {
    let folder = which.folder();
    if matches!(hooked_in(which, &folder).0, Hooked::Old) {
        let _ = write(&which.file_in(&folder), which.source());
    }
}

pub(crate) fn hooked_in(which: Which, folder: &Path) -> (Hooked, String) {
    let path = which.file_in(folder);
    let place = shown(&path);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let state = match read(&path) {
        Err(problem) => Hooked::Unreadable(problem),
        Ok(None) => Hooked::No,
        Ok(Some(text)) if text == which.source() => Hooked::Yes,
        Ok(Some(text)) if is_ours(&text) => Hooked::Old,
        Ok(Some(_)) => Hooked::Unreadable(format!("{place} is somebody else's file, not Cursio's")),
    };
    (state, place)
}

/// What is done to the agent's extension, by `cursio hooks install`,
/// `uninstall` or `status`: what is said of it, line by line, and what went
/// wrong if something did.
pub fn command(verb: &str, which: Which, dry: bool) -> (Vec<String>, Option<String>) {
    command_in(verb, which, &which.folder(), dry)
}

pub(crate) fn command_in(verb: &str, which: Which, folder: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let path = which.file_in(folder);
    let place = shown(&path);
    let text = match read(&path) {
        Ok(text) => text,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let ours = text.as_deref().is_some_and(is_ours);
    let current = text.as_deref() == Some(which.source());
    let foreign = || {
        format!(
            "{} is somebody else's file, not Cursio's; it is left as it is (move it away, and Cursio puts its own)",
            path.display()
        )
    };
    match verb {
        "status" => (
            vec![match (&text, current) {
                (None, _) => format!("no extension in {place}"),
                (Some(_), true) => format!("installed in {place}"),
                (Some(_), false) if ours => format!(
                    "an older Cursio's extension is in {place}; `cursio hooks install {}` brings it up to date",
                    which.word()
                ),
                (Some(_), false) => return (Vec::new(), Some(foreign())),
            }],
            None,
        ),
        "install" => {
            if text.is_some() && !ours {
                return (Vec::new(), Some(foreign()));
            }
            if current {
                return (vec![format!("{place} already has Cursio's extension")], None);
            }
            let older = text.is_some();
            if dry {
                let lines = which.source().lines().count();
                return (vec![format!("would write {place}: {lines} lines (nothing was written)")], None);
            }
            if let Err(error) = write(&path, which.source()) {
                return (Vec::new(), Some(crate::io_words::cannot("write", path.display(), &error)));
            }
            let mut lines = vec![if older {
                format!("replaced an older Cursio's extension in {place}")
            } else {
                format!("put Cursio's extension in {place} (a new file)")
            }];
            lines.push(format!("({}: it counts from its next session)", which.when_read()));
            (lines, None)
        }
        _ => {
            let Some(_) = text else {
                return (vec![format!("{place} has none of Cursio's: no file")], None);
            };
            if !ours {
                return (Vec::new(), Some(foreign()));
            }
            if dry {
                return (vec![format!("would remove {place} (nothing was removed)")], None);
            }
            match std::fs::remove_file(&path) {
                Ok(()) => (vec![format!("took Cursio's extension out of {place}")], None),
                Err(error) => (Vec::new(), Some(crate::io_words::cannot("remove", path.display(), &error))),
            }
        }
    }
}

/// The file whole, by way of one beside it, so that an agent that starts while
/// it is written never sees half of it.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Two Cursios that put the extension in at the same moment (a window starting, `cursio hooks install`) would share the one
    // beside it, and the second to rename would find it gone: they take turns (`install::hold`).
    let _held = crate::install::hold(path);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".cursio-new");
    let staging = path.with_file_name(name);
    // On the disk before it takes the old one's place: a power cut after a rename that came first leaves an empty file, which reads as
    // somebody else's.
    std::fs::File::create(&staging).and_then(|mut file| file.write_all(text.as_bytes()).and_then(|()| file.sync_all()))?;
    std::fs::rename(&staging, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&staging);
    })
}

#[cfg(test)]
mod files_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-plugins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_extensions_are_cursios_and_say_so_on_their_first_line() {
        for which in Which::ALL {
            let source = which.source();
            assert!(source.lines().next().unwrap().contains(MARK), "{}", which.word());
            assert!(is_ours(source));
            // Only where a pane says that it hears.
            assert!(source.contains("WARP_CLI_AGENT_PROTOCOL_VERSION"));
            assert!(source.contains("warp://cli-agent"));
        }
        assert!(!is_ours("export default function () {}\n"));
    }

    #[test]
    fn each_agent_has_its_file_where_it_looks() {
        let base = Path::new("/h/.pi/agent");
        assert_eq!(Which::Pi.file_in(base), Path::new("/h/.pi/agent/extensions/cursio.ts"));
        let base = Path::new("/h/.config/opencode");
        assert_eq!(Which::OpenCode.file_in(base), Path::new("/h/.config/opencode/plugins/cursio.js"));
        assert_eq!(Which::from_word("pi"), Some(Which::Pi));
        assert_eq!(Which::from_word("opencode"), Some(Which::OpenCode));
        assert_eq!(Which::from_word("omp"), None);
    }

    #[test]
    fn an_agent_that_was_not_run_here_has_no_folder_and_is_not_given_one() {
        let dir = folder("not-here");
        let nowhere = dir.join("none");
        assert_eq!(hooked_in(Which::Pi, &nowhere).0, Hooked::NotHere);
        assert!(!nowhere.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_extension_goes_in_and_comes_out_and_says_what_it_did() {
        let dir = folder("cycle");
        let which = Which::Pi;
        let file = which.file_in(&dir);
        assert_eq!(hooked_in(which, &dir).0, Hooked::No);

        // What is done by the command works on the agent's own folder, which
        // is given by the environment: the pieces are tried here.
        write(&file, which.source()).unwrap();
        assert_eq!(hooked_in(which, &dir).0, Hooked::Yes);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), which.source());
        // No staging file is left.
        let left: Vec<_> = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().collect();
        assert_eq!(left.len(), 1);

        // From an older Cursio.
        std::fs::write(&file, "// cursio-extension: 0\nold\n").unwrap();
        assert_eq!(hooked_in(which, &dir).0, Hooked::Old);

        // Somebody else's file of that name.
        std::fs::write(&file, "export default function () {}\n").unwrap();
        assert!(matches!(hooked_in(which, &dir).0, Hooked::Unreadable(problem) if problem.contains("somebody else's")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_commands_leave_what_is_not_cursios_alone() {
        let dir = folder("commands");
        let (pi, opencode) = (dir.join("pi"), dir.join("opencode"));
        let file = Which::Pi.file_in(&pi);
        assert_eq!(file, dir.join("pi/extensions/cursio.ts"));
        let say = |verb: &str, which: Which, dry: bool| {
            command_in(verb, which, if which == Which::Pi { &pi } else { &opencode }, dry)
        };
        // Nothing yet.
        let (lines, problem) = say("status", Which::Pi, false);
        assert_eq!((lines.len(), problem), (1, None));
        assert!(lines[0].starts_with("no extension in "), "{lines:?}");
        let (lines, _) = say("uninstall", Which::Pi, false);
        assert!(lines[0].contains("has none of Cursio's"), "{lines:?}");

        // A dry run writes nothing.
        let (lines, problem) = say("install", Which::Pi, true);
        assert!(problem.is_none() && lines[0].starts_with("would write "), "{lines:?}");
        assert!(!file.exists());

        // It goes in, once.
        let (lines, problem) = say("install", Which::Pi, false);
        assert!(problem.is_none() && lines[0].starts_with("put Cursio's extension in "), "{lines:?}");
        assert!(lines[0].contains("a new file"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), PI);
        let (lines, _) = say("install", Which::Pi, false);
        assert!(lines[0].contains("already has Cursio's extension"), "{lines:?}");
        let (lines, _) = say("status", Which::Pi, false);
        assert!(lines[0].starts_with("installed in "), "{lines:?}");

        // An older one is brought up to date.
        std::fs::write(&file, "// cursio-extension: 0\n").unwrap();
        let (lines, _) = say("status", Which::Pi, false);
        assert!(lines[0].contains("an older Cursio's extension"), "{lines:?}");
        let (lines, _) = say("install", Which::Pi, false);
        assert!(lines[0].starts_with("replaced an older"), "{lines:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), PI);

        // A dry uninstall leaves it; the real one takes it out.
        let (lines, _) = say("uninstall", Which::Pi, true);
        assert!(lines[0].starts_with("would remove "), "{lines:?}");
        assert!(file.exists());
        let (lines, problem) = say("uninstall", Which::Pi, false);
        assert!(problem.is_none() && lines[0].starts_with("took Cursio's extension out of "), "{lines:?}");
        assert!(!file.exists());

        // Somebody else's file of the name is not touched by any of it.
        let theirs = Which::OpenCode.file_in(&opencode);
        std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        std::fs::write(&theirs, "export const Mine = async () => ({})\n").unwrap();
        for verb in ["install", "uninstall", "status"] {
            let (lines, problem) = say(verb, Which::OpenCode, false);
            assert!(lines.is_empty(), "{verb}: {lines:?}");
            assert!(problem.is_some_and(|problem| problem.contains("somebody else's")), "{verb}");
        }
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "export const Mine = async () => ({})\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
