//! `Explain a shortcut` in the palette: the next press is said in words and run by nobody.
//!
//! One press, in this window, for the pane that had the keyboard when the command was asked for. The press is taken before any key binding hears it (the way the palette's recorder takes one,
//! `palette/key_recorder.rs`), so the command it is bound to does not run, a letter is not typed into a field and the program in a Terminal is not given it; it is never dispatched again afterwards.
//! What it would have done is the keymap's own answer, asked as a dry run (`keymap::explain`), and is said at the foot of the window as every other short word of the window is. What the window's own
//! hearing and the pane do with a press besides the keymap is asked in the same way, so that the answer is where the press really goes: a key mode that is on takes it before anything
//! (`listen::mode_would`), and a Thread reads some keys of its own that no command of the table has (`ChatView::reads_by_itself`).
//!
//! The wait is only what the person asked for, and it ends on the first of:
//! - the press, which is explained (a modifier alone is not one: it goes on, and the wait with it). A key that stays down is sent again and again by the system, and each repeat is a press that the
//!   explanation was not for: the window's own hearing takes the repeats of the key that was explained (`listen::take_repeats_of`), until it is let go of or the first press of another key comes;
//! - Esc, which is taken and not given to the pane either;
//! - eight seconds with no key;
//! - the window losing the keyboard of the system, or the keyboard leaving the pane it was in (a press that finds either has ended the wait first, and goes where it would have gone);
//! - secure input: the command is not offered a password prompt, Secure Keyboard Entry turned on, or either coming on during the wait. The pane's program is typing something that no one else may read.
//!
//! Nothing here listens to the system or writes down what is typed: the wait is a subscription of the window that is dropped when it ends, and no event is guessed (a key that the
//! system never delivers is not heard). The only thing kept after the press is the name of the key that was explained and its modifiers, so that its repeats are told from a press of a hand; it goes at the
//! first press of another key. The line that asks for the press and the line that answers are said at the foot and are not put in the list of notices (`tell_to_read_unlisted`), which
//! keeps what the foot says: the answer names the key that was pressed, and a letter that was typed is not written down.

use super::*;
use crate::keymap::explain::{self, Where};
use crate::keymap::{listen, live};
use gpui_kit::KeystrokeEvent;

/// How long the window waits for the press: as long as the line that asks for it stays (`notice::READ`).
const WAIT: Duration = Duration::from_secs(8);

/// The wait for a press to explain, while there is one.
pub(super) struct Explaining {
    /// The pane that had the keyboard when it began: the press is explained for it, and only while it still has the keyboard.
    pane: PaneId,
    /// The window is not listened to for a double tap or a sequence while this is held (`listen::hold`): the press is not a start of either.
    _hold: listen::Hold,
    /// What hears the press before any key binding does.
    _hearing: Subscription,
    /// What ends the wait when the window loses the keyboard of the system.
    _left: Subscription,
    /// What ends the wait when the time is over.
    _time: Task<()>,
}

impl Workspace {
    /// Whether anything that is typed now might be a password, or is kept from other programs: the pane's program waits for one, or Secure Keyboard Entry is on.
    fn keyboard_is_secure(&self, cx: &gpui_kit::App) -> bool {
        self.secure_on || self.focused_pane_waits_for_a_password(cx)
    }

    /// The press of `Explain a shortcut`: the next press is explained and not run.
    pub(super) fn explain_a_shortcut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Asking again while one is waiting begins it over.
        self.explaining = None;
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused).filter(|id| self.panes.contains_key(id)) else {
            return;
        };
        if self.keyboard_is_secure(cx) {
            self.notice(tr!("A password is being typed here, so no key is listened for"), true, cx);
            return;
        }
        let (this, handle) = (cx.weak_entity(), window.window_handle());
        let hearing = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle {
                return;
            }
            let Some(this) = this.upgrade() else { return };
            if this.update(cx, |workspace, cx| workspace.explain_heard(event, window, cx)) {
                cx.stop_propagation();
            }
        });
        let left = cx.observe_window_activation(window, |this, window, cx| {
            if !notify::window_active(window) {
                this.stop_explaining(cx);
            }
        });
        let time = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WAIT).await;
            this.update(cx, |this, cx| this.stop_explaining(cx)).ok();
        });
        self.explaining = Some(Explaining { pane, _hold: listen::hold(handle), _hearing: hearing, _left: left, _time: time });
        self.tell_to_read_unlisted(tr!("Press the shortcut to explain. Esc cancels").to_string(), cx);
    }

    /// Whether the window waits for a press to explain (the tests ask; the window does not need to).
    #[cfg(test)]
    pub fn explaining_a_shortcut(&self) -> bool {
        self.explaining.is_some()
    }

    /// Ends the wait, with nothing said: the line that asked for the press goes with it.
    pub(super) fn stop_explaining(&mut self, cx: &mut Context<Self>) {
        if self.explaining.take().is_none() {
            return;
        }
        if self.notices.shown().is_some_and(|line| line.text == tr!("Press the shortcut to explain. Esc cancels")) {
            self.notices.dismiss();
        }
        cx.notify();
    }

    /// What has the keyboard in the pane that is explained for, as far as a press that no command has is concerned.
    fn explain_where(&self, pane: PaneId) -> Where {
        match self.panes.get(&pane) {
            Some(pane) if pane.shows_chat() => Where::Thread,
            Some(pane) if pane.browser.is_some() => Where::Other,
            _ => Where::Terminal,
        }
    }

    /// What the pane reads of the press by itself, as it stands now, after the commands of the keymap have had it: a Terminal in copy mode, at a prompt that Tab asks, or with a list open; a Thread with a
    /// question that waits. None where the press goes to the program or to the field as it does at rest.
    fn pane_reads(&self, pane: PaneId, press: &gpui_kit::Keystroke, window: &Window, cx: &gpui_kit::App) -> Option<explain::Reads> {
        let held = self.panes.get(&pane)?;
        match self.explain_where(pane) {
            Where::Thread => held.chat.as_ref()?.read(cx).key_reads(press, window, cx),
            Where::Terminal => held.view.read(cx).reads_by_itself(press, cx),
            _ => None,
        }
    }

    /// A press while the window waits for one. Whether the wait took it, so that nothing else hears it.
    fn explain_heard(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.explaining.as_ref().map(|waiting| waiting.pane) else { return false };
        // A press that finds the window or the pane without the keyboard, or a password asked for, finds the wait over: it is nobody's to take.
        let holds = notify::window_active(window)
            && self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane)
            && self.panes.get(&pane).is_some_and(|held| held.holds_keyboard(window, cx))
            && !self.keyboard_is_secure(cx);
        if !holds {
            self.stop_explaining(cx);
            return false;
        }
        let press = &event.keystroke;
        let bare = !(press.modifiers.control || press.modifiers.alt || press.modifiers.shift || press.modifiers.platform || press.modifiers.function);
        match press.key.as_str() {
            "shift" | "control" | "alt" | "platform" | "function" | "fn" => return false,
            "escape" if bare => {
                self.stop_explaining(cx);
                return true;
            }
            _ => {}
        }
        let layout = crate::app::keyboard_layout(cx);
        let here = self.explain_where(pane);
        // A Thread leaves the press of some commands' keys to what is behind them where it has nothing to do for them (a mode to step, a model to switch to): those are no holders of the press then.
        let thread = self.panes.get(&pane).filter(|_| here == Where::Thread).and_then(|held| held.chat.clone());
        let mut said = {
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let takes = |action: &dyn gpui_kit::Action| thread.as_ref().is_none_or(|thread| thread.read(cx).takes_the_key_of(action, press, cx));
            explain::said_with(press, &event.context_stack, &keymap, &live::keys(), layout.as_ref(), &live::armed(), here, &takes)
        };
        // What the window's own hearing does first is held back while the wait is on (`listen::hold`), so it is asked: the key mode that is on takes the press before anything else does. And the pane
        // reads some keys by itself after the keymap has had its turn, in the state it is in (a Terminal in copy mode, a Thread with a question that waits).
        if let Some((mode, does)) = listen::mode_would(window.window_handle(), press, &event.context_stack) {
            said = said.in_key_mode(&mode, &does);
        } else if let Some(reads) = self.pane_reads(pane, press, window, cx) {
            said = said.read_by(reads);
        }
        // The wait is over. The hand is on the key still, and the system sends it again and again: those repeats are the explanation's too, and the window's own hearing takes them before any
        // key mode, sequence or command can (`listen::take_repeats_of`). A press of a hand after the key was let go of goes where it goes.
        self.explaining = None;
        listen::take_repeats_of(window.window_handle(), press);
        self.tell_to_read_unlisted(said.words(), cx);
        true
    }
}
