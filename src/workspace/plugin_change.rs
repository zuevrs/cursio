//! Changing a plugin with an agent, as the window does it. `Change with an agent` (the card of a plugin, the card of the scenes) makes a personal copy of the plugin in the background, keeps its
//! note, opens a Thread of the default agent and puts the draft on its line, unsent; `Make one with an agent` does the same for a new look that starts from the template. What is done on disk is
//! `plugin_customize`; this is the window's half: where the work runs, what the person is told and where the draft goes. Nothing is ever sent, nothing is turned on, and a plugin of another computer
//! is not changed from here.

use super::plugins::{Level, shown_name};
use super::*;
use crate::plugin_customize::{Places, start};
use std::collections::HashSet;

/// What the window keeps of the starts that are under way: a plugin whose copy is being made is not copied again by a second press.
#[derive(Default)]
pub(crate) struct Changes {
    making: HashSet<String>,
}

/// What stands in `Changes::making` for a new look: no plugin has it, as an id is made of lower-case letters, digits and hyphens.
const NEW_LOOK: &str = "+look";

impl Workspace {
    /// `Change with an agent` on the plugin `id`: its copy is made, and the draft for it waits in a new Thread.
    pub(super) fn change_plugin(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change_plugin_in(Places::here(), id, window, cx);
    }

    /// The same in `places`, which a test sets to folders of its own.
    pub(super) fn change_plugin_in(&mut self, places: Places, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(plugin) = self.plugins.iter().find(|plugin| plugin.id == id) else {
            self.plugin_say((id, id), Level::Error, tr!("That plugin is not there any more."), None, Some(window), cx);
            return;
        };
        let (name, folder) = (shown_name(plugin).to_string(), PathBuf::from(&plugin.dir));
        // The agent of this window works in folders of this computer: a plugin of another one is told, not silently left.
        if self.machine.is_some() {
            self.plugin_say((id, &name), Level::Info, tr!("A plugin of another computer is not changed from here"), None, Some(window), cx);
            return;
        }
        if folder.as_os_str().is_empty() || !self.plugin_state.changes.making.insert(id.to_string()) {
            return;
        }
        let background = self.config.thread_background.word().to_string();
        let from = id.to_string();
        cx.spawn_in(window, async move |this, cx| {
            let (id, original) = (from.clone(), name.clone());
            let made = cx.background_executor().spawn(async move { start::change(&places, &folder, &id, &original, &background) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.change_started(&from, &name, made, window, cx));
        })
        .detach();
    }

    /// `Make one with an agent`: a new look from the template is made, and the draft for it waits in a new Thread.
    pub(super) fn make_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.make_look_in(Places::here(), window, cx);
    }

    /// The same in `places`, which a test sets to folders of its own.
    pub(super) fn make_look_in(&mut self, places: Places, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() || !self.plugin_state.changes.making.insert(NEW_LOOK.to_string()) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let made = cx.background_executor().spawn(async move { start::new_look(&places) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.change_started(NEW_LOOK, "", made, window, cx));
        })
        .detach();
    }

    /// What a start came to: the draft goes to a new Thread and the person is told in a message of the window, or the reason it could not be made is.
    fn change_started(&mut self, from: &str, original_name: &str, made: Result<start::Started, String>, window: &mut Window, cx: &mut Context<Self>) {
        self.plugin_state.changes.making.remove(from);
        match made {
            Ok(started) => {
                self.draft_in_a_new_thread(&started.draft, window, cx);
                // The host is asked for its list, so that the new plugin is on the page by the time the person looks.
                self.plugins_ask();
                let title = tr_f!("{name} is ready for an agent", name = started.name.as_str());
                let said = if from == NEW_LOOK {
                    tr!("It starts off. Turn it on when you have looked at it.")
                } else if started.left_out.count > 0 {
                    tr!("The original is not touched. Links, secrets and build output were not taken over.")
                } else {
                    tr!("The original is not touched. Turn this one on when you have looked at it.")
                };
                self.plugin_say((started.id.as_str(), started.name.as_str()), Level::Info, &title, Some(said), Some(window), cx);
            }
            Err(why) => {
                let (id, name) = if from == NEW_LOOK { ("", "") } else { (from, original_name) };
                self.plugin_say((id, name), Level::Error, tr!("The plugin did not get ready for an agent"), Some(why.as_str()), Some(window), cx);
            }
        }
    }

    /// A new Thread of the default agent, with `text` on its line and nothing sent: as the line for a new plugin is put there. Where no agent can be started the Thread opens all the same, with the list of
    /// agents to set up in it (`open_thread_tab` with an agentless Thread allowed), and the draft waits there: it is put in the pane that was opened and never in the Thread that happens to be in front.
    fn draft_in_a_new_thread(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.beginning_a_thread(|this| this.open_thread_tab(true, window, cx)) else { return };
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, cx| chat.add_text(text, window, cx));
        }
    }
}
