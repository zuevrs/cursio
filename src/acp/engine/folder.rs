//! A Thread whose folder was removed from outside while it ran (b443; T3 Code #18359: a thread whose worktree was deleted recovers on the
//! next message). The agent keeps running in a folder that is not there, and what it runs next fails with words about its shell
//! (`spawn /bin/zsh ENOENT`), not about the folder. The engine looks at the folder where a turn would begin: a message is not sent to an
//! agent that has nowhere to work, it is not shown as sent and is given back to the field, and the Thread says that the folder is gone and
//! to start a new Thread; a turn that fails for want of the folder says so and not the agent's words.
//!
//! Only a folder that WAS there when the engine began can be removed from under it. One that never was is told at the start
//! (`start_folder`), and the engines of the tests, which are given a folder that is not on the disk, are left alone.
//!
//! A folder that is there and that this program may not look into is told at the start too (b5975): macOS keeps Desktop, Documents, Downloads and the drives from an app until the person
//! allows it, and the agent that is started there says it in its own words (`EPERM ... uv_cwd`), which read as if it were the agent that had no right.

use super::*;

impl Engine {
    /// The folder of this Thread, as it is shown, when it was there as the engine began and is not now: a Worktree that was deleted from
    /// outside, or a folder that was moved.
    pub(super) fn folder_removed(&self) -> Option<String> {
        (self.folder_was_there && !self.opts.cwd.is_dir()).then(|| tidy_home(&self.opts.cwd))
    }

    /// The note of a folder that is gone, as the window sets a note (`chat_ui/notes.rs`): a first line of two short sentences, what is and what
    /// to do, of which a narrow pane shows the first; and under `Details` which folder, and what became of what was said.
    fn removed_note(shown: &str, given: usize) -> String {
        let sent = if given == 0 {
            String::new()
        } else {
            format!(" {}", tr_n!(given, "Your message was not sent: it is back in the field.", "Your messages were not sent: they are back in the field."))
        };
        format!(
            "{}\n{}{sent}",
            tr!("The folder of this Thread is gone. Start a new Thread in the project to go on."),
            tr_f!("{shown} is not there any more.", shown = shown)
        )
    }

    /// The note to the window, and to the screen of a Thread that is seen as a terminal, where it is one line.
    fn say_removed(&mut self, note: String, out: &mut Vec<Out>) {
        self.window(out, chat::Event::Note { text: note.clone(), bad: true });
        let line = self.look.red(&format!("  {}", note.replace('\n', " ")));
        self.note(out, &line);
    }

    /// A message that comes to a Thread with no folder: it is not sent and is not shown as sent, and it is given back to the field (as a Stop
    /// gives back what waited), with the words.
    pub(super) fn refuse_in_removed_folder(&mut self, shown: &str, message: Saying, out: &mut Vec<Out>) {
        self.say_removed(Self::removed_note(shown, 1), out);
        let files = if message.files.is_empty() { Vec::new() } else { vec![message.files] };
        self.window(out, chat::Event::QueueDropped { texts: vec![message.text], files });
    }

    /// What waited behind a turn and would begin now, in a folder that is gone: given back to the field, as a Stop gives it back. The Thread
    /// is left as it is (a message that is said to one that sleeps does not wake it either), and `next` goes on to wait for the person.
    pub(super) fn refuse_queue_in_removed_folder(&mut self, shown: &str, out: &mut Vec<Out>) {
        let given = self.drop_queue_to_composer(out);
        self.say_removed(Self::removed_note(shown, given), out);
    }

    /// What a turn that failed says when the agent's own words are about the folder that is gone: the shell that could not start, a file or a
    /// folder that is not there. Other words of a failure are the agent's, and stay.
    pub(super) fn removed_folder_failure(&self, said: &str) -> Option<String> {
        let shown = self.folder_removed()?;
        let lower = said.to_ascii_lowercase();
        ["enoent", "no such file or directory", "os error 2"]
            .iter()
            .any(|word| lower.contains(word))
            .then(|| tr_f!("the folder of this Thread is gone ({shown}): start a new Thread in the project to go on", shown = shown))
    }
}

impl Engine {
    /// A folder that is there and that this program may not look into: the words of what is the matter and of where to allow it, before the agent is asked for a session. The agent is a child
    /// of this program and is under the same grants, so what this program may not read the agent may not either, and the first look it takes at where it is ends in a line of its own about
    /// a shell or a working folder. The start goes on: these words are the whole of this, and a person that macOS has just asked, and who said yes, finds the folder open. A side is in the
    /// folder of its Thread, which has said it.
    pub(super) fn say_unreadable_folder(&mut self, out: &mut Vec<Out>) {
        if self.opts.side.is_some() || !self.opts.cwd.is_dir() {
            return;
        }
        let Err(error) = std::fs::read_dir(&self.opts.cwd) else { return };
        if let Some(note) = unreadable_note(&tidy_home(&self.opts.cwd), &error, cfg!(target_os = "macos")) {
            self.say_removed(note, out);
        }
    }
}

/// The words for a folder that `error` says may not be read, and none for an error that says something else (a folder that is not there is told by `folder_removed` and `start_folder`). `macos`
/// is where the program runs: there a refusal that says `operation not permitted` (EPERM, 1) is the system keeping the folder from the app, and the pane that allows it is named; a refusal
/// that says `permission denied` (EACCES) is the folder's own mode, which that pane does not change, and is worded as it is everywhere else.
pub(super) fn unreadable_note(shown: &str, error: &std::io::Error, macos: bool) -> Option<String> {
    if error.kind() != std::io::ErrorKind::PermissionDenied {
        return None;
    }
    Some(if macos && error.raw_os_error() == Some(1) {
        tr_f!("macOS keeps {shown} from Cursio, so the agent cannot work there. Open System Settings, Privacy & Security, Files & Folders, switch Cursio on, then start a new Thread.", shown = shown)
    } else {
        tr_f!("Cursio may not read {shown}, so the agent cannot work there. Allow the folder to be read, then start a new Thread.", shown = shown)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[cfg(unix)]
    #[test]
    fn a_refusal_of_the_system_to_the_app_names_the_pane_that_allows_it_and_the_folder_s_own_mode_does_not() {
        let kept = Error::from_raw_os_error(1);
        assert_eq!(kept.kind(), ErrorKind::PermissionDenied, "the refusal that macOS gives is a refusal of permission");
        let said = unreadable_note("~/Documents/app", &kept, true).expect("words");
        assert!(said.contains("~/Documents/app") && said.contains("Privacy & Security"), "{said}");
        // The same refusal where no system keeps folders from apps, and the folder's own mode on a Mac: no pane to open.
        for (error, macos) in [(Error::from_raw_os_error(1), false), (Error::from_raw_os_error(13), true), (Error::from_raw_os_error(13), false)] {
            let said = unreadable_note("~/closed", &error, macos).expect("words");
            assert!(said.contains("~/closed") && !said.contains("Privacy"), "{said}");
        }
    }

    #[test]
    fn an_error_that_is_no_refusal_says_nothing_here() {
        for kind in [ErrorKind::NotFound, ErrorKind::NotADirectory, ErrorKind::Other] {
            assert_eq!(unreadable_note("~/x", &Error::from(kind), true), None, "{kind:?}");
        }
    }
}
