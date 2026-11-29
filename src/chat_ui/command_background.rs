//! `Move to background` on the row of a command that is at work (b1699).
//!
//! Cursor, Claude Code (Ctrl+B) and Warp let a person send a command that is slow to the background, so that the agent goes on without waiting for it. Where the agent's own steer does
//! that, the row of the command says so and the press is that steer: Claude Code's adapter moves the command that a turn waits for to the background when a message is taken into the
//! turn, and the command "was not interrupted" (`VendorAcpQuirks::steer_moves_command_to_background`, the fact of its card). The press tells the agent one fixed sentence as the person's
//! own message, the way Command and Return does in the field (`send_with`: told as a message that waits, then pressed `Send now`); the Thread shows it as that message, so nothing is
//! done to the agent that the row does not show. No other agent has the action: for it the press would be a message and nothing else, and where the agent cannot take a message into the
//! turn without stopping it (`SendFacts::may_steer`) the press would stop the turn. The command goes on below the adapter as any program that an agent left running does, which is what
//! the tray of background work lists (`tray.rs`); it does not become a pane of the window.

use super::*;
use crate::design::{Form, Shaped};

/// What the action on the row says.
pub(super) const MOVE_TO_BACKGROUND: &str = tr_const!("Move to background");

/// What the press tells the agent: the person's own message, one sentence that is the same every time, so that the agent knows it may go on and that the command was meant to run on.
pub(super) const BACKGROUND_WORDS: &str = tr_const!("Let the running command go on in the background and carry on without waiting for it.");

impl ChatView {
    /// Whether the row `ix` is the command that `Move to background` is for: the newest command of the turn that is at work and is the turn's own (the steps of a child agent are not what
    /// the turn waits for), in a Thread whose agent moves it when a message is taken in, where a message can be taken into the turn at all, and one that has not been asked for it already.
    pub(super) fn can_move_to_background(&self, ix: usize, cx: &App) -> bool {
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat() else { return false };
        let newest = log.items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.kind == "execute" && tool.parent.is_none() && tool.state == ToolState::Running));
        let moves = crate::vendors::by_name(&log.who).is_some_and(|vendor| vendor.spec().acp_quirks.steer_moves_command_to_background());
        // The press says its sentence once for a command: the message is in the Thread (or waits in its strip) after the row, and the action is gone.
        let asked = log.items.get(ix..).is_some_and(|rest| rest.iter().any(|item| matches!(item, Item::User { text, .. } if text == tr!(BACKGROUND_WORDS))));
        // Whether the agent takes a message into the turn at all does not depend on the person's choice of keys (`may_steer` does not read it), so the keys as they were stand in for it.
        newest == Some(ix) && moves && !asked && log.working.is_some() && send_ways::SendFacts::of(log, false, self.stopping(cx), send_ways::Choice::default()).may_steer()
    }

    /// The press of `Move to background` on the row `ix`: the sentence is told as a message that waits and is then pressed `Send now` at its place in the strip, as the field's Command and
    /// Return does it. Whether it was told; a row that no longer offers the action (the command ended in the meantime) tells nothing.
    pub(super) fn move_to_background(&mut self, ix: usize, cx: &mut Context<Self>) -> bool {
        if !self.can_move_to_background(ix, cx) {
            return false;
        }
        let text = tr!(BACKGROUND_WORDS).to_string();
        let at = self.terminal.read(cx).chat().map_or(0, rows::waiting_at_end);
        let said = self.tell(&chat::Input::Say { text: text.clone(), files: Vec::new() }, cx);
        if said {
            self.tell(&chat::Input::SendNow { at, text }, cx);
        }
        said
    }
}

/// The action in the line of a command at work, as words and no box (the ink of the time of a row, the ink of the text under the pointer), a Tab stop with its ring and its own name
/// `chat-background-ROW`; none where the row does not offer it. It is no taller than the line of the row, and its press does not open the row.
pub(super) fn offer(ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let (offered, handle) = view.read_with(cx, |this, cx| (this.can_move_to_background(ix, cx), this.stop_handle(&format!("chat-background-{ix}"), cx))).ok()?;
    if !offered {
        return None;
    }
    let press = view.clone();
    let action = div()
        .id(("chat-background", ix))
        .flex_none()
        .h(px(rich::TOOL_LINE))
        .px(px(S2))
        .flex()
        .items_center()
        .cursor_pointer()
        .shaped(Form::Chip)
        .text_size(px(THREAD_ROW))
        .text_color(dim(theme))
        .hover(move |style| style.text_color(theme.text))
        .child(SharedString::from(tr!(MOVE_TO_BACKGROUND)))
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            press.update(cx, |this, cx| this.move_to_background(ix, cx)).ok();
        });
    Some(named(crate::controls::key_stop(action, &handle, format!("chat-background-{ix}"), &theme), move || format!("chat-background-{ix}")).into_any_element())
}
