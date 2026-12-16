//! Restart shell, the window's part (`build81`, f6): the line in the pane's menu and the palette's command, what is asked first, and the swap of
//! the pane that the server makes (`server_restart.rs`, `Request::Restart`).
//!
//! The server ends the pane's shell the way closing a pane does and starts a fresh login shell in the folder the pane was in, as a pane of its own
//! (a new number), and tells every window of it BEFORE it tells that the old one is gone (`PaneInfo::restarted_from`). A window that holds the old pane
//! puts the new one exactly where it stood: the same place in the split or among the floats, the same tab, the same mark, the keyboard where it was.
//! It is the server that does it so that the window's menu, `cursio restart` and a Computer over ssh are one path, and a second window follows too.
//!
//! What is asked first: closing a pane never asks about a plain program in front of its shell (it asks for an agent that works), so a restart, which
//! ends that program just the same, asks with the smallest answer Cursio has (`confirm::Confirm`: the same press again, as `Close it again to confirm`
//! does for an agent at work). A pane where an agent runs is not a shell: its line is greyed and says so, and the server refuses it as well.

use super::*;

/// Why `Restart shell` cannot be done now: a bold word and the sentence that says what to do. Said in a tip on the greyed line of the menu, and in
/// the note of the pane when the palette's command is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NotNow {
    pub title: &'static str,
    pub says: &'static str,
}

impl NotNow {
    /// The same two texts in the language of the window: the consts keep the English words, which are the keys.
    fn asked(self) -> NotNow {
        NotNow { title: tr!(self.title), says: tr!(self.says) }
    }
}

/// An agent runs in the pane: it is not a shell, and the way to end it is the person's Close.
pub(super) const NOT_A_SHELL: NotNow = NotNow { title: tr_const!("Not a shell"), says: tr_const!("An agent runs in this pane, not a shell. Close the pane to end it.") };

/// The server was started by a Cursio that does not know the word (`Welcome::reads` has no `restart`): it outlived an update, on this Mac or on the
/// Computer. The way out is the person's own, so it is said where they look.
pub(super) const OLDER_SERVER: NotNow = NotNow {
    title: tr_const!("Older Cursio server"),
    says: tr_const!("This Cursio server was started by an older app. Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again to restart a shell."),
};

/// The link to the Computer is being mended: a restart is not kept for later, as typing is not.
pub(super) const NO_LINK: NotNow = NotNow { title: tr_const!("Not connected"), says: tr_const!("This Computer is not connected now. Try again when it is back.") };

/// What marks the question of a restart among the questions that `closing_pinned` asks (a pane's close, a tab's, a project's, the quit).
const RESTART_ASKED: u64 = 1_u64 << 59;

/// The key of the question "restart the shell of this pane?" in `closing_pinned`.
pub(super) fn restart_key(id: PaneId) -> u64 {
    u64::from(id) | RESTART_ASKED
}

/// What is said while the press is waited for: the program that would end, by the name a person knows it by.
pub(super) fn restart_asks(program: &str) -> String {
    tr_f!("{program} is running in this pane. Restart the shell again to confirm", program = program)
}

impl Workspace {
    /// Why the shell of the pane `id` cannot be restarted now, or none when it can: an agent runs there (the server judges it too, with what only
    /// it knows: a pane that was started with a command), the server does not know the word, or the link is down.
    pub(super) fn restart_not_now(&self, id: PaneId, cx: &gpui_kit::App) -> Option<NotNow> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        if terminal.status.is_some() || terminal.process.as_deref().is_some_and(|process| self.is_agent(process)) {
            return Some(NOT_A_SHELL.asked());
        }
        if !self.session.serves(crate::wire::READS_RESTART) {
            return Some(OLDER_SERVER.asked());
        }
        (!self.session.can_restart()).then(|| NO_LINK.asked())
    }

    /// The program that is in front of the shell of the pane `id`, by the name a person knows it by, when it is not the shell. None for a pane whose
    /// shell has ended: there is nothing running to lose.
    fn program_in_front(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        if terminal.exited.is_some() {
            return None;
        }
        let process = terminal.process.as_deref().filter(|process| !is_shell(process))?;
        Some(self.program_name(process))
    }

    /// `Restart shell` for the pane `id`: ended and started anew by the server, in the same folder, place and name. A program in front of the shell
    /// asks first. `repeated` is a press that follows another at once (a held key or a double click), which is never the answer to the question.
    /// True when the server was asked; false when the pane cannot be restarted now (said in its note) or the question was put and not yet answered.
    pub(super) fn restart_shell(&mut self, id: PaneId, repeated: bool, cx: &mut Context<Self>) -> bool {
        if let Some(why) = self.restart_not_now(id, cx) {
            self.say_here(why.says.to_string(), true, cx);
            return false;
        }
        if let Some(program) = self.program_in_front(id, cx) {
            if !self.closing_pinned.press(restart_key(id), Instant::now(), repeated) {
                self.put_question(restart_asks(&program), cx);
                return false;
            }
            self.question_over(cx);
        }
        self.session.restart_shell(id)
    }

    /// The palette's `Restart shell`: the pane that has the keyboard.
    pub(super) fn restart_shell_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return false;
        };
        self.focus_pane(id, window, cx);
        self.restart_shell(id, false, cx)
    }

    /// The server started a fresh shell in the place of the pane `old` (`PaneInfo::restarted_from`): the new pane stands where the old one stood. False
    /// when this window does not hold `old` (a window that was opened after it, or one that never had it): the new pane is then adopted as any
    /// pane that was started from outside.
    pub(super) fn take_restart(&mut self, info: &PaneInfo, old: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let ix = self.tabs.iter().position(|tab| self.float.holds(tab, old));
        let parked = self.parked_panes.contains(&old);
        let Some(held) = self.panes.get(&old).filter(|_| ix.is_some() || parked) else {
            return false;
        };
        let given_name = held.given_name.clone();
        let (mark, project, dimensions) = {
            let terminal = held.terminal.read(cx);
            (held.mark, held.project.clone(), terminal.dimensions())
        };
        let old_parent = self.session.parent_pane(old);
        let children: Vec<PaneId> =
            self.panes.keys().copied().filter(|&child| child != old && self.session.parent_pane(child) == Some(old)).collect();
        // The old one goes first, as when a pane is replaced: its children stay running under the pane that takes its place.
        super::panes::forget_pane_hud(&self.hud_key(old));
        self.idle_pane_gone(old);
        // What was typed in the prompt bar of the old pane in the last moments is written before its view goes (`keep_prompt_words_of`): the new shell stands in the same folder.
        self.keep_prompt_words_of(old, cx);
        self.panes.remove(&old);
        let new = self.attach_pane(info, window, cx);
        if let Some(created) = self.panes.get_mut(&new) {
            created.mark = mark;
            created.given_name = given_name;
            created.project = project;
            created.terminal.update(cx, |terminal, _| terminal.copy_dimensions(dimensions));
        }
        if let Some(parent) = old_parent {
            rail::set_parent(&(self.machine.clone(), new), Some((self.machine.clone(), parent)));
        }
        for child in children {
            rail::set_parent(&(self.machine.clone(), child), Some((self.machine.clone(), new)));
        }
        rail::set_parent(&(self.machine.clone(), old), None);
        match ix {
            Some(ix) => {
                let tab = &mut self.tabs[ix];
                tab.root.replace(old, new);
                self.float.replace(tab.id, old, new);
                if tab.focused == old {
                    tab.focused = new;
                }
                if tab.zoomed == Some(old) {
                    tab.zoomed = Some(new);
                }
            }
            None => {
                self.forget_parked(old);
                self.parked_panes.push(new);
            }
        }
        self.card_moved(old, new);
        self.close_peek(window, cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        true
    }
}

// What the fourth slice of the Workspace files says in the language of the window (`i18n_workspace_d`): a counted noun, a sentence with a hole and a text that a `const` keeps,
// and that no name that a machine reads is behind the language.
#[cfg(test)]
#[path = "language_d_tests.rs"]
mod language_d_tests;
