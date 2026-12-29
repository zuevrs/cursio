//! Where a Thread works, as a path of the disk (b713, `fix181` t1).
//!
//! `ChatLog::cwd` is what the agent's engine SAID, for a person to read: `tidy_home` (`acp/engine.rs`) writes the home folder as `~`, so a Thread in
//! `/Users/me/proj` says `~/proj`. It is no path: handed to a program as one it is a RELATIVE path, which the server's `pty::spawn_shell` drops without a
//! word (a folder that is not one) and starts the pane where the server itself is, `/`. The side of a Thread was started so (omp then answered `cancelled`
//! to a switch of session whose header named `~/proj`), and so were a few other places that turned the words into a path with `PathBuf::from`.
//!
//! `ChatLog::folder` is the ONE way from the words to the folder: `~` and what is under it are the person's home, a whole path is itself, and anything else
//! (no words, a relative path, `~name`) is NONE, never a guess. A caller that needs a folder that is there asks `is_dir` of it, as the side does
//! (`side::offer`). `folder_rules_tests` reads the sources and fails for a new `PathBuf::from(&log.cwd)`.

use super::ChatLog;
use std::path::{Path, PathBuf};

impl ChatLog {
    /// The folder the Thread works in on THIS computer, from the home folder of this computer (`procinfo::home`), or none: see `real_folder`. A Thread of a
    /// Computer says a folder of that one's disk: a caller that looks at the disk asks first whether the agent is here (`ChatView::local`).
    pub fn folder(&self) -> Option<PathBuf> {
        self.folder_in(crate::procinfo::home().as_deref())
    }

    /// `folder` with the home folder given, for a test that names its own (a test never sets `HOME`).
    pub fn folder_in(&self, home: Option<&Path>) -> Option<PathBuf> {
        real_folder(&self.cwd, home)
    }

    /// The folder as the text of a whole path, where the agent runs on THIS computer (`here`), and none otherwise: what `chat_options::footer_in` is given to read the
    /// agent's own settings files from (the level they force). A Thread of a Computer says a folder of that one's disk, which is no place to look here, and the words
    /// `~/proj` are no path (r206 mend: `build176` s3 handed the words on; a project's own settings file of a Thread under the home folder was never found).
    pub fn folder_text_here(&self, here: bool) -> Option<String> {
        self.folder().filter(|_| here).and_then(|folder| folder.to_str().map(str::to_owned))
    }
}

/// The folder that an agent's words for where it works are: `~` is `home` and `~/rest` is under it, a whole path is itself, and everything else is none.
/// A path that is not whole would be read from wherever the program that is given it happens to be, and `~name` is another person's home, which no
/// engine writes: neither is turned into a guess. Nothing here asks the disk, so the folder may not be there.
pub fn real_folder(shown: &str, home: Option<&Path>) -> Option<PathBuf> {
    let shown = shown.trim();
    if shown == "~" {
        return home.map(Path::to_path_buf);
    }
    crate::projects::expand_root(shown, home)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/me";

    fn said(shown: &str, home: Option<&str>) -> Option<PathBuf> {
        real_folder(shown, home.map(Path::new))
    }

    #[test]
    fn the_words_an_engine_says_are_turned_into_the_folder_they_name() {
        assert_eq!(said("~/proj", Some(HOME)), Some(PathBuf::from("/Users/me/proj")), "a folder under the home");
        assert_eq!(said("~", Some(HOME)), Some(PathBuf::from(HOME)), "the home itself");
        assert_eq!(said("  ~/new/app ", Some(HOME)), Some(PathBuf::from("/Users/me/new/app")), "a blank around the words is not part of them");
        assert_eq!(said("/srv/git/app", Some(HOME)), Some(PathBuf::from("/srv/git/app")), "a whole path is itself, home or none");
        assert_eq!(said("/srv/git/app", None), Some(PathBuf::from("/srv/git/app")));
    }

    #[test]
    fn what_is_no_folder_of_this_disk_is_none_and_never_a_guess() {
        for words in ["", "   ", "proj", "./proj", "../proj", "~root", "~root/proj", "proj/~"] {
            assert_eq!(said(words, Some(HOME)), None, "{words:?} names no folder");
        }
        assert_eq!(said("~", None), None, "no home folder, no folder from it");
        assert_eq!(said("~/proj", None), None);
    }

    #[test]
    fn the_log_gives_its_folder_from_the_home_it_is_given() {
        let mut log = ChatLog::default();
        assert_eq!(log.folder_in(Some(Path::new(HOME))), None, "a Thread that has said nothing has no folder");
        log.apply(crate::chat::Event::Hello { who: "omp".into(), cwd: "~/proj".into(), ready: true, session: None });
        assert_eq!(log.folder_in(Some(Path::new(HOME))), Some(PathBuf::from("/Users/me/proj")));
        assert_eq!(log.folder_in(Some(Path::new("/home/you"))), Some(PathBuf::from("/home/you/proj")), "the home is the one that is asked, never a fixed one");
        assert_eq!(log.folder_in(None), None);
    }
}
