//! Cursio's extensions for the agents that load files of their own: pi and
//! OpenCode. What they say is what Warp made up for agents to tell a terminal
//! (see `osc`): `cursio hooks install pi` puts a file in the folder where pi
//! looks for extensions, `cursio hooks install opencode` one where OpenCode
//! looks for plugins, and `uninstall` takes it out again.
//!
//! A file is Cursio's if it says so on its first line, and nothing else is
//! touched: a file of that name that is somebody else's is left where it is.
//! omp has nothing to install for its state. It says how it is by itself, where it is told
//! that it is heard, and Cursio's panes tell it. The one file that omp is given is the
//! extension that hands a Thread the parts of its context, which is put in only when
//! it is asked for (`omp_context`). dsh's plugin is a file and a
//! row in the patch file that dsh reads, which is `plugins/dsh.rs`.

pub mod dsh;
mod folder_form;
pub mod omp_context;

use crate::install::{Hooked, shown};
use crate::procinfo;
use std::path::{Path, PathBuf};

/// What a file of Cursio's says on its first line, with the version of the
/// extension: a file that has a number other than the one this Cursio has is
/// from another Cursio.
const MARK: &str = "cursio-extension:";

crate::vendors::views::card_view! {
    /// An agent that loads an extension of Cursio's from a folder of its own: every card that has one (`VendorSpec::extension`), pi and OpenCode
    /// and a card that is added with its own.
    Which { Pi, OpenCode }
}

/// The order the extensions are listed in, by key; a card that is not named stands after these, in the order of the registry.
const ORDER: &[&str] = &["pi", "opencode"];

static LIST: crate::vendors::views::Derived<Which> = crate::vendors::views::Derived::new();

impl Which {
    /// Every agent that has an extension, in the order they are listed.
    pub fn all() -> &'static [Which] {
        LIST.get(|cards| crate::vendors::views::ordered(cards, ORDER, |card| card.extension.is_some(), Which))
    }

    /// What its card says of the extension; a `Which` is made of cards that have one, so `NONE` is never what is read.
    fn extension(self) -> &'static crate::vendors::extension::Extension {
        self.spec().extension.as_ref().unwrap_or(&crate::vendors::extension::Extension::NONE)
    }

    /// The name of the program, which is what is typed after `cursio hooks install`.
    pub fn word(self) -> &'static str {
        self.spec().key
    }

    pub fn title(self) -> &'static str {
        self.spec().display_name
    }

    /// What the agent calls its extensions (`extensions`, `plugins`), for the words of the hooks command.
    pub fn noun(self) -> &'static str {
        self.extension().noun
    }

    pub fn from_word(word: &str) -> Option<Which> {
        Which::all().iter().copied().find(|which| which.word() == word)
    }

    /// Where the agent keeps its things: pi in the folder `PI_CODING_AGENT_DIR`
    /// names, OpenCode in the one `OPENCODE_CONFIG_DIR` does, or where the
    /// freedesktop way of it puts them (each card says which of these it obeys).
    pub fn folder(self) -> PathBuf {
        let extension = self.extension();
        let given = |variable: &str| crate::moved_homes::var_os(variable).filter(|path| !path.is_empty()).map(PathBuf::from);
        let home = procinfo::home().unwrap_or_default();
        extension
            .folder_var
            .and_then(given)
            .or_else(|| extension.xdg_subdir.and_then(|sub| given("XDG_CONFIG_HOME").map(|config| config.join(sub))))
            .unwrap_or_else(|| self.default_folder_in(&home))
    }

    /// Where the agent keeps its things in a home folder when nothing moves them.
    pub fn default_folder_in(self, home: &Path) -> PathBuf {
        self.extension().home_rel.iter().fold(home.to_path_buf(), |folder, part| folder.join(part))
    }

    /// The file of Cursio's, in a folder of the agent's.
    pub fn file_in(self, folder: &Path) -> PathBuf {
        self.extension().file_rel.iter().fold(folder.to_path_buf(), |path, part| path.join(part))
    }

    pub fn path(self) -> PathBuf {
        self.file_in(&self.folder())
    }

    /// What the file says.
    pub fn source(self) -> &'static str {
        self.extension().source
    }

    /// When a program that is running reads its extensions again, for the
    /// words said after `install`.
    fn when_read(self) -> &'static str {
        self.extension().when_read
    }
}

/// Whether a file is one of Cursio's: it says so in its first lines.
fn is_ours(text: &str) -> bool {
    text.lines().take(3).any(|line| line.contains(MARK))
}

/// A file that is at the place of one of Cursio's extensions, against the text that this Cursio puts there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mine {
    /// It does not say that it is Cursio's.
    Not,
    /// Exactly what this Cursio puts there.
    Current,
    /// Cursio's, made by a Cursio of another number (the mark line differs) or the same text with other line ends or a byte order mark: put right when asked.
    Older,
    /// This Cursio's mark and a text that is not this Cursio's: somebody changed the file after Cursio put it there. It is theirs now, and it is left as it is.
    Edited,
}

/// Whose `text` is, when `source` is the extension that this Cursio would put in its place. A Cursio of another number is told by its mark line, so the number goes
/// up with every change of an extension's text (`the_text_of_each_extension_has_the_number_it_was_pinned_with`), and a file that was cut short while it was written
/// (the beginning of the extension, and nothing a person wrote) is an older one, which is put right.
pub(crate) fn mine(text: &str, source: &str) -> Mine {
    if text == source {
        return Mine::Current;
    }
    if !is_ours(text) {
        return Mine::Not;
    }
    let plain = |text: &str| text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mark = |text: &str| text.lines().take(3).find(|line| line.contains(MARK)).map(|line| line.trim().trim_start_matches('\u{feff}').to_string());
    let (here, there) = (plain(text), plain(source));
    if here == there || there.starts_with(&here) || mark(text) != mark(source) { Mine::Older } else { Mine::Edited }
}

/// What is said of a file of Cursio's that a person changed, after the place of the file: it is not somebody else's file, and it is left as it is.
pub(crate) const EDITED: &str = "was changed after Cursio put it there; it is left as it is (move it away, and Cursio puts its own)";

/// The same with the place of the file in front of it.
pub(crate) fn edited_words(place: &str) -> String {
    format!("{place} {EDITED}")
}

fn read(path: &Path) -> Result<Option<String>, String> {
    match crate::os_fs::refuse_a_pipe_or_device(path).and_then(|()| std::fs::read_to_string(path)) {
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

/// Replaces an older Cursio extension in `which.folder()` with the current one, leaving any absent or foreign file alone, and one that a person changed after Cursio put it there.
pub fn refresh_if_old(which: Which) {
    let folder = which.folder();
    if matches!(hooked_in(which, &folder).0, Hooked::Old) {
        if which.in_a_folder() {
            let _ = command_in_form("install", which, &folder, false, true);
        } else {
            let _ = write(&which.file_in(&folder), which.source());
        }
    }
}

/// How the extension stands in `folder`, in the form that the program on this computer reads (`Which::in_a_folder`).
pub(crate) fn hooked_in(which: Which, folder: &Path) -> (Hooked, String) {
    hooked_in_form(which, folder, which.in_a_folder())
}

/// The same for a form that is given: `as_folder` is true for the folder of files (`vendors::extension::FolderForm`), false for the one file.
pub(crate) fn hooked_in_form(which: Which, folder: &Path, as_folder: bool) -> (Hooked, String) {
    if as_folder && which.has_a_folder_form() {
        return folder_form::hooked(which, folder);
    }
    let path = which.file_in(folder);
    let place = shown(&path);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let state = match read(&path) {
        Err(problem) => Hooked::Unreadable(problem),
        Ok(None) => Hooked::No,
        Ok(Some(text)) => match mine(&text, which.source()) {
            Mine::Current => Hooked::Yes,
            Mine::Older => Hooked::Old,
            Mine::Edited => Hooked::Unreadable(edited_words(&place)),
            Mine::Not => Hooked::Unreadable(format!("{place} is somebody else's file, not Cursio's")),
        },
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
    command_in_form(verb, which, folder, dry, which.in_a_folder())
}

/// The same for a form that is given (`hooked_in_form`). Taking the extension out takes out both forms, whichever one stands.
pub(crate) fn command_in_form(verb: &str, which: Which, folder: &Path, dry: bool, as_folder: bool) -> (Vec<String>, Option<String>) {
    if which.has_a_folder_form() {
        match verb {
            "status" | "install" if as_folder => return folder_form::command(verb, which, folder, dry),
            "status" | "install" => {}
            _ => return folder_form::uninstall(which, folder, dry),
        }
    }
    command_one_file(verb, which, folder, dry)
}

fn command_one_file(verb: &str, which: Which, folder: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let path = which.file_in(folder);
    let place = shown(&path);
    let text = match read(&path) {
        Ok(text) => text,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let found = text.as_deref().map(|text| mine(text, which.source()));
    let current = found == Some(Mine::Current);
    // Whose file it is, where it is not Cursio's to change: somebody else's, or Cursio's that a person has changed since.
    let left_alone = || match found {
        Some(Mine::Edited) => Some(edited_words(&path.display().to_string())),
        Some(Mine::Not) => Some(format!(
            "{} is somebody else's file, not Cursio's; it is left as it is (move it away, and Cursio puts its own)",
            path.display()
        )),
        _ => None,
    };
    match verb {
        "status" => {
            if let Some(problem) = left_alone() {
                return (Vec::new(), Some(problem));
            }
            (
                vec![match found {
                    None => format!("no extension in {place}"),
                    Some(Mine::Current) => format!("installed in {place}"),
                    _ => format!(
                        "an older Cursio's extension is in {place}; `cursio hooks install {}` brings it up to date",
                        which.word()
                    ),
                }],
                None,
            )
        }
        "install" => {
            if let Some(problem) = left_alone() {
                return (Vec::new(), Some(problem));
            }
            if current {
                return (vec![format!("{place} already has Cursio's extension")], None);
            }
            let older = text.is_some();
            if dry {
                let lines = which.source().lines().count();
                return (vec![format!("would write {place}: {} (nothing was written)", crate::figures::counted_en(lines, "line", "lines"))], None);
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
            if let Some(problem) = left_alone() {
                return (Vec::new(), Some(problem));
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

/// The file whole, by way of one beside it, so that an agent that starts while it is written never sees half of it. A link at its
/// place (the agent's folder kept in the person's dotfiles) is written where it points and stays a link, as every other file of an
/// agent is, and the file is on the disk before it takes the old one's place: a power cut after a rename that came first leaves an
/// empty file, which reads as somebody else's (`atomic_file::write`).
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        // (A link that leads nowhere is told as a place that is not there, as every other writer of an agent's folder tells it.)
        std::fs::create_dir_all(folder).map_err(|error| crate::atomic_file::folder_cause(folder, error))?;
    }
    // Two Cursios that put the extension in at the same moment (a window starting, `cursio hooks install`) take turns, as every other
    // writer in an agent's folder does (`install::hold`).
    let _held = crate::install::hold(path);
    crate::atomic_file::write(path, text.as_bytes(), crate::atomic_file::Mode::Usual)
}

#[cfg(test)]
mod edited_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod link_tests;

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
        for &which in Which::all() {
            let source = which.source();
            assert!(source.lines().next().unwrap().contains(MARK), "{}", which.word());
            assert!(is_ours(source));
            // Only where a pane says that it hears.
            assert!(source.contains("WARP_CLI_AGENT_PROTOCOL_VERSION"));
            assert!(source.contains("warp://cli-agent"));
        }
        assert!(!is_ours("export default function () {}\n"));
    }

    /// Windows has no `/dev/tty`: the write there fails and the `catch` beside it swallows the error, so a pane that runs pi or OpenCode
    /// on Windows never said how the agent was (no state on the rail or the tab, no `Needs you`). There the sequence goes out through
    /// standard output, which the pane's pseudo-console carries to Cursio; the platform is asked before the write to `/dev/tty`.
    #[test]
    fn the_extensions_tell_the_state_through_standard_output_where_there_is_no_dev_tty() {
        for which in [Which::Pi, Which::OpenCode] {
            let (word, source) = (which.word(), which.source());
            let windows = source.find("process.platform === \"win32\"").unwrap_or_else(|| panic!("{word}: nothing is done for Windows"));
            let tty = source.find("writeFileSync(\"/dev/tty\"").unwrap_or_else(|| panic!("{word}: no write to /dev/tty"));
            assert!(windows < tty, "{word}: the platform is asked after the write to /dev/tty");
            assert!(source[windows..tty].contains("process.stdout.write("), "{word}: Windows is not told through standard output");
        }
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
        assert_eq!(std::fs::read_to_string(&file).unwrap(), Which::Pi.source());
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
        assert_eq!(std::fs::read_to_string(&file).unwrap(), Which::Pi.source());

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
