//! A Thread whose folder was removed from outside while it ran (b443; T3 Code #18359: a thread whose worktree was deleted recovers on the
//! next message). The agent keeps running in a folder that is not there, and what it runs next fails with words about its shell
//! (`spawn /bin/zsh ENOENT`), not about the folder. The engine looks at the folder where a turn would begin: a message is not sent to an
//! agent that has nowhere to work, it is not shown as sent and is given back to the field, and the Thread says that the folder is gone and
//! to start a new Thread; a turn that fails for want of the folder says so and not the agent's words.
//!
//! Only a folder that WAS there when the engine began can be removed from under it. One that never was is told at the start
//! (`start_folder`), and the engines of the tests, which are given a folder that is not on the disk, are left alone.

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
