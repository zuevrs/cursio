//! The folder that a start by name is asked to begin in, looked at before anything starts (b436, `fix146`). `pty::spawn` leaves out a folder that is no
//! directory and starts the program where the server is: the way for a pane that a window brings back (its folder may be gone and the pane must
//! come all the same), and the wrong one for a person's own word. `cursio spawn --cwd typo --run 'make clean'` ran in whatever folder the server
//! was in, and nothing said so. The doors that name a folder (`Server::launch`: `spawn`, `agent start`, a plugin's spawn, a helper that is
//! brought back; `Server::open_tab_with`: `tab new`) ask here first and refuse in these words. A pane that a window starts for itself does not
//! come through here: its fallback stays, and the window says it (`Workspace::restore`). `cursio acp --cwd` says a folder that is gone in the same
//! words (`is_folder`; b438).

use crate::io_words;
use std::io::ErrorKind;
use std::path::Path;

/// Nothing when `typed` is a folder to start in; else the words of a refusal that name it as it was written (`~` is the home of this computer,
/// which is where the server runs), then why, in the words of `io_words`: `~/work/typo is not a folder: it is not there`. A word of no letters
/// names no folder, and the start is as one that named none.
pub fn check(typed: &str) -> Result<(), String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(());
    }
    is_folder(Path::new(&crate::worktree::expand(typed, crate::procinfo::home().as_deref())), typed)
}

/// The same for a path that is whole already (a `--cwd` that `cursio acp` made absolute): nothing when it is a folder, else the words of
/// `check`, naming `shown`.
pub fn is_folder(path: &Path, shown: &str) -> Result<(), String> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(()),
        // A path that runs through a file already says what is wrong with it: the cause would only say it again.
        Ok(_) => Err(format!("{shown} is not a folder")),
        Err(error) if runs_through_a_file(path, &error) => Err(format!("{shown} is not a folder")),
        Err(error) => Err(format!("{shown} is not a folder: {}", io_words::why(&error))),
    }
}

/// Whether the path could not be looked at because a part of it is a file. A Unix says so (`not a directory`). Windows says that the path is not found, as it
/// says of a path that is not there at all, so where it says that the first part of the path that is there is looked at: a file is what a folder was asked of.
pub(crate) fn runs_through_a_file(path: &Path, error: &std::io::Error) -> bool {
    match error.kind() {
        ErrorKind::NotADirectory => true,
        ErrorKind::NotFound if cfg!(windows) => path.ancestors().skip(1).find(|part| part.exists()).is_some_and(|part| !part.is_dir()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn a_folder_that_is_there_and_a_word_of_no_letters_are_let_through() {
        let scratch = Scratch::new("start-folder-there");
        let folder = scratch.create().to_string_lossy().into_owned();
        assert_eq!(check(&folder), Ok(()));
        assert_eq!(check(&format!("  {folder}  ")), Ok(()), "a word is read as the folders of a start are read: with its spaces taken off");
        assert_eq!(check("~"), Ok(()), "the home of this computer is a folder");
        assert_eq!(check(""), Ok(()));
        assert_eq!(check("   "), Ok(()));
    }

    #[test]
    fn a_folder_that_is_not_there_is_named_as_it_was_written_and_the_reason_is_in_words() {
        assert_eq!(check("/nonexistent/cursio/work"), Err("/nonexistent/cursio/work is not a folder: it is not there".to_string()));
        assert_eq!(
            check("~/cursio-start-folder-no-such-folder"),
            Err("~/cursio-start-folder-no-such-folder is not a folder: it is not there".to_string()),
            "a `~` is shown as the person wrote it and looked for in the home of this computer"
        );
    }

    #[test]
    fn a_file_is_no_folder_and_neither_is_a_path_that_runs_through_one() {
        let scratch = Scratch::new("start-folder-file");
        let file = scratch.create().join("notes.txt");
        std::fs::write(&file, "text").expect("a file");
        let file = file.to_string_lossy().into_owned();
        assert_eq!(check(&file), Err(format!("{file} is not a folder")));
        assert_eq!(check(&format!("{file}/inside")), Err(format!("{file}/inside is not a folder")));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_looked_into_says_so_in_its_own_words() {
        use std::os::unix::fs::PermissionsExt as _;
        let scratch = Scratch::new("start-folder-closed");
        let closed = scratch.create().join("closed");
        std::fs::create_dir_all(closed.join("inside")).expect("a folder");
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).expect("closed");
        let folder = format!("{}/inside", closed.display());
        let said = check(&folder);
        // A person that may look into it anyway (root) is no test of this: the folder is open to them.
        if std::fs::metadata(&folder).is_err() {
            assert_eq!(said, Err(format!("{folder} is not a folder: permission was denied")));
        }
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o755)).expect("opened again, so that it is taken away");
    }
}
