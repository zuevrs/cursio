//! ⌘V with a picture and no words on the clipboard, in a Terminal pane (b858). A terminal pastes words only, so a screenshot used to give nothing at all,
//! while an agent's own screen reads the clipboard's picture itself when it is pressed Ctrl+V (Claude Code, Codex and OpenCode say so in their own
//! help). The pane's view says that it found a picture and no words (`TerminalViewEvent::PictureOnly`); the window, which knows what runs in each
//! pane, types the key where an agent runs and types nothing where a shell does (Ctrl+V in a shell quotes the next key). A window of another
//! computer types nothing either: the agent there reads that computer's clipboard, where the picture is not, and a Ctrl+V would only make it say
//! so or paste whatever else that clipboard holds. A program that could be an agent that no card knows (`unknown_program`) is typed nothing too, and since
//! b907 the pane says so once, in its corner, with the one way that is left: the picture's file dropped on the pane types its path.

use super::*;
use crate::reasons::{Reason, Spot};

impl Workspace {
    /// The pane `id` was asked to paste and the clipboard has a picture and no words: where its program is an agent (`pane_runs_agent`), Ctrl+V is
    /// typed for it, in the words of the screen's own mode. A Thread's field has its own paste and is not asked.
    pub(super) fn paste_picture_into_agent(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            // The picture is on this clipboard and the agent there reads its own computer's: nothing is typed, and the pane says why.
            self.say(id, Reason::NoFilesToAnotherComputer.at(Spot::Notice).to_string(), false, cx);
            return;
        }
        let Some(pane) = self.panes.get(&id) else { return };
        if pane.shows_chat() {
            return;
        }
        if !self.pane_runs_agent(pane, cx) {
            self.say_picture_not_pasted(id, cx);
            return;
        }
        let view = pane.view.clone();
        view.update(cx, |view, cx| view.press_ctrl_v(cx));
    }

    /// A picture was pasted into a program that could be an agent that no card knows (`unknown_program`: not a shell, not an agent that is followed, and not one
    /// that the person said is none): nothing is typed for it, for no way to give it a picture is known, and the pane says so, once for the pane and in the one
    /// quiet line of its corner (b907). A shell, a program that is never an agent and a pane with no program are told nothing: the picture means nothing there.
    fn say_picture_not_pasted(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let unknown = self.unknown_program(id, cx).filter(|program| !agent_sense::never(program) && !self.not_agents.contains(program));
        let Some(pane) = self.panes.get_mut(&id) else { return };
        if unknown.is_none() || std::mem::replace(&mut pane.picture_told, true) {
            return;
        }
        self.say(id, tr!(PICTURE_NOT_PASTED).to_string(), false, cx);
    }
}

/// What the pane says, once, when a picture is pasted into a program that could be an agent that no card knows (b907). The words follow the nearest that exist,
/// `chat_ui::refusal_words` (`{who} takes no pictures, so {name} was not attached`); a file that is dropped on a Terminal pane types its path (`drop_paths`), which
/// is the one way a picture reaches such a program.
pub(super) const PICTURE_NOT_PASTED: &str = tr_const!("Cursio does not know how this program takes a picture, so it was not pasted. Drop its file on the pane to type its path.");
