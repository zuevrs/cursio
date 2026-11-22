//! What the window says when a palette command of the blocks of a shell (`Go to the previous prompt`, `Select the output of the last command`, ...) found nothing to
//! take: the command used to close the palette and do nothing, so that a person could not tell a broken row from a pane that has no blocks. Each sentence says
//! what is missing and what to do next. The keys of the same names are not here: they go on to the program when the pane has nothing to take.

use crate::palette::Command;

/// The words for `command` that took nothing: `marked` says whether the shell in the pane has marked any prompt, `thread` whether the pane shows a Thread (which
/// has no prompts of a shell and no output of a command in view).
pub(super) fn words(command: Command, marked: bool, thread: bool) -> &'static str {
    let walk = matches!(command, Command::PreviousPrompt | Command::NextPrompt);
    if thread {
        return if walk {
            tr!("A Thread has no shell prompts; Go to your previous message steps through your messages")
        } else {
            tr!("A Thread has no command output; select its text and copy it")
        };
    }
    if !marked {
        return tr!("No commands are marked in this pane; Settings, Terminal, Let shells say where commands are, turns the marks on for new panes");
    }
    match command {
        Command::PreviousPrompt => tr!("No earlier prompt in this pane; Go to the next prompt goes the other way"),
        Command::NextPrompt => tr!("No later prompt in this pane; this is the end of it"),
        _ => tr!("No command has printed anything yet; run one, then try again"),
    }
}
