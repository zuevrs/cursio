//! The window's part of the plugin that draws the messages of Threads (`plugin_message`): who draws, as the half says it, and what a plugin made of a message, are put into the book that the Thread draws
//! from (`chat_ui::message_book`), and the Threads that are open are told to draw again where something changed.
//!
//! This file does none of the drawing and none of the asking: the half works out who draws from what runs and what the person turned on, the book holds the trees and the faults, and the Thread
//! asks when it reaches a message. What is here is the three things that need the window: a change of who draws, an answer, and a time that ran out.

use super::*;
use crate::chat_ui::message_book::{self, Watcher};
use crate::plugin_message::book::{DOWN_FOR, Moved};
use crate::plugin_message::choice::Resolved;
use crate::plugin_message::tree::Tree;

impl Workspace {
    /// The half says who draws the messages of Threads now. Only one plugin does: a conflict of two that are chosen, or none, leaves every message to Cursio, and the half has said why in the logs of
    /// the plugins. A change of who draws sets the rows of every open Thread again.
    pub(super) fn plugin_messages_provider(&mut self, resolved: Resolved, cx: &mut Context<Self>) {
        let provider = match resolved {
            Resolved::Plugin(provider) => Some(provider),
            Resolved::Stock | Resolved::Conflict(_) => None,
        };
        if message_book::set_provider(provider) {
            self.message_rows_again(cx);
        }
    }

    /// What the plugin made, in the half of this window, for the ask `ticket`, or why there is nothing. The Threads that waited for it measure the row again; an ask that waited behind it goes out. An
    /// ask that was given to the half of another window is not answered here.
    pub(super) fn plugin_message_answer(&mut self, ticket: u64, tree: Result<Tree, String>, cx: &mut Context<Self>) {
        let moved = message_book::answered(cx.entity_id().as_u64(), ticket, tree);
        self.plugin_messages_moved(moved, cx);
    }

    /// The little while that a plugin has to answer for a message is over: the message stays Cursio's, and the plugin has a fault.
    pub(super) fn plugin_message_due(&mut self, ticket: u64, cx: &mut Context<Self>) {
        let moved = message_book::expired(ticket);
        self.plugin_messages_moved(moved, cx);
    }

    fn plugin_messages_moved(&mut self, moved: Moved<Watcher>, cx: &mut Context<Self>) {
        message_book::send(moved.asks);
        message_book::remeasure(moved.watchers, cx);
        if moved.down {
            // Three faults in a minute: every message goes back to Cursio at once, and the rows are set once more when the plugin is asked again.
            if let Some((plugin, why)) = message_book::held_down() {
                self.luau_note(&plugin, crate::plugin_message::held_line(&why));
            }
            self.message_rows_again(cx);
            let weak = cx.entity().downgrade();
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(DOWN_FOR + std::time::Duration::from_secs(1)).await;
                weak.update(cx, |this, cx| this.message_rows_again(cx)).ok();
            })
            .detach();
        }
    }

    /// The rows of every open Thread are made again, with the messages as they are drawn now.
    fn message_rows_again(&mut self, cx: &mut Context<Self>) {
        for view in self.thread_views(cx) {
            view.update(cx, |chat, cx| chat.messages_changed(cx));
        }
    }
}
