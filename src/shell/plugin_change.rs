//! What the shell does for changing a plugin with an agent. The card that chooses the background lists the scenes of copies that are not on yet, read once when it opens and away from the window's thread
//! (`plugin_customize::trial`); choosing one of them opens the review that turns that copy on, as the switch of any plugin does; the two links of the card hand `Change with an agent` and `Make one with
//! an agent` to the window; and a choice of the background that points at a copy which cannot give its scene any more goes back to what it was before the copy was made.

use super::*;
use crate::chat_ui::backdrops;
use crate::plugin_customize::{Places, choice, record, trial};
use crate::settings_ui::plugins_page::PluginDo;
use std::sync::Arc;

impl Shell {
    /// The scenes of the copies that are not on, read away from the window's thread and given to the card that is open: the card lists them when they have come.
    pub(super) fn read_trials(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (places, turned_on) = (Places::here(), self.config.plugins.enabled.clone());
        cx.spawn_in(window, async move |this, cx| {
            let found = cx.background_executor().spawn(async move { trial::read(&places, &turned_on) }).await;
            let _ = this.update_in(cx, |shell, _, cx| {
                // A card that was put away while they were read has no use for them.
                if shell.scene_card.is_none() {
                    return;
                }
                backdrops::set_trials(found.into_iter().map(Arc::new).collect());
                shell.scenes_changed_in_card(cx);
            });
        })
        .detach();
    }

    /// The page of the plugins with the card that asks whether to turn `plugin` on: where a scene of a copy that is not on leads, and the only way to run what an agent wrote.
    pub(super) fn review_plugin(&mut self, plugin: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(window, cx);
        self.show_plugins_in_settings(cx);
        let plugin = plugin.to_string();
        self.in_settings_window(cx, move |settings, window, cx| settings.show_review(&plugin, window, cx));
    }

    /// `Change with an agent` and `Make one with an agent` of the card: the window does what the page of the plugins asks of it for the same words.
    pub(super) fn plugin_do_from_card(&mut self, what: PluginDo, window: &mut Window, cx: &mut Context<Self>) {
        self.local().update(cx, |workspace, cx| workspace.plugin_do(what, window, cx));
    }

    /// A choice of the Thread's background that is on a scene of a copy which no longer gives it (`choice::mend`) is written back as it was before the copy was made, and the person is told once. A
    /// copy that is gone has its note taken away with it. Nothing is read from the disk where the choice is no scene, which is the case for most people.
    pub(super) fn mend_copy_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.config.thread_background, crate::config::ThreadBackground::Scene(_)) {
            return;
        }
        let places = Places::here();
        for session in record::all(&places.data_dir) {
            let Some(back) = choice::mend(&places, &session, &self.config.thread_background) else { continue };
            if !places.plugins_dir.join(&session.copy).is_dir() {
                record::forget(&places.data_dir, &session.copy);
            }
            if self.save_changes(&Pick::ThreadBackground(back).changes(), window, cx) {
                let line = tr_f!("{name} cannot show its scene, so the background is as it was before", name = session.copy.as_str());
                self.local().update(cx, |_, cx| cx.emit(WorkspaceEvent::Tell(line)));
            }
            return;
        }
    }
}
