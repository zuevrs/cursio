//! The lines that running plugins add to the menus of the words of a Thread (`[[message_actions]]` and `[[draft_transforms]]`, `plugin_host::actions`): which lines are offered for some words, from ONE resolver
//! for every menu (the bar over selected words, the menu of a message, the menu of the field), and what happens when one is pressed. The line is checked again at the press, because a plugin can be turned off
//! or changed while a menu stands open; the plugin is then asked once, under a ticket, and what it answers goes back to the Thread that asked (`chat_ui::plugin_acts`), which shows it before anything is done.
//! A window that shows another Computer, or a project that lives on one, offers none: what a plugin is given is words of this Mac's own Thread and its code runs here.

use super::*;
use crate::chat_ui::{ActAsk, ActLine, ActWhat};
use crate::plugin_action::bind::Stale;
use crate::plugin_host::actions::{self, Offer};

/// What a line says: the plugin's title for it, and the plugin's name after the title when two of the lines in one menu carry the same title, so that the lines can be told apart.
fn act_label(offer: &Offer, offers: &[Offer]) -> String {
    let alike = offers.iter().filter(|other| other.title.eq_ignore_ascii_case(&offer.title)).count();
    if alike > 1 { tr_f!("{} \u{b7} {}", offer.title, offer.plugin_name) } else { offer.title.clone() }
}

impl Workspace {
    /// The lines that plugins offer for `what`, in the order of the plugins: none where nothing runs here, and none for a plugin that is off, does not run, is not code that runs in this window or did not declare
    /// the permission (`actions::message_offers`, `transform_offers`).
    pub(super) fn act_lines_for(&self, what: ActWhat) -> Vec<ActLine> {
        if self.machine.is_some() || self.far.is_some() {
            return Vec::new();
        }
        let offers = match what {
            ActWhat::Message(on, role) => actions::message_offers(&self.plugins, on, role),
            ActWhat::Draft(on) => actions::transform_offers(&self.plugins, on),
        };
        offers.iter().map(|offer| ActLine { label: act_label(offer, &offers), offer: offer.clone(), what }).collect()
    }

    /// A line was pressed in the Thread of pane `from`. It is looked at once more, as it stands now: where the plugin was turned off, taken away or changed (its title or where its words go) since the menu stood
    /// open, nothing is asked and the Thread is told so. Otherwise the plugin's code is asked once.
    pub(super) fn plugin_act_asked(&mut self, from: PaneId, ask: &ActAsk, cx: &mut Context<Self>) {
        let standing = match ask.what {
            ActWhat::Message(on, role) => actions::allowed_message(&self.plugins, &ask.offer.provider, on, role),
            ActWhat::Draft(on) => actions::allowed_transform(&self.plugins, &ask.offer.provider, on),
        };
        let here = self.machine.is_none() && self.far.is_none();
        let asked = here && standing.as_ref() == Some(&ask.offer) && self.luau_act(&ask.offer.provider.plugin, &ask.offer.provider.function(), ask.ticket, ask.argument.clone());
        if asked {
            return;
        }
        if let Some(chat) = self.panes.get(&from).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.plugin_act_refused(ask.ticket, Stale::Plugin, cx));
        }
    }

    /// What the plugin answered for asking `ticket` (or why it did not). Every Thread of the window is asked whose it is: a Thread knows its own ticket, and the one that does not drops the answer.
    pub(super) fn plugin_act_answer(&mut self, ticket: u64, answer: Result<serde_json::Value, String>, cx: &mut Context<Self>) {
        let chats: Vec<_> = self.panes.values().filter_map(|pane| pane.chat.clone()).collect();
        for chat in chats {
            if chat.update(cx, |chat, cx| chat.plugin_act_heard(ticket, answer.clone(), cx)) {
                break;
            }
        }
    }
}
