//! What the shell does for changing a plugin with an agent. The card that chooses the background lists the scenes of copies that are not on yet, read once when it opens and away from the window's thread
//! (`plugin_customize::trial`); choosing one of them opens the review that turns that copy on, as the switch of any plugin does; the two links of the card hand `Change with an agent` and `Make one with
//! an agent` to the window; and a choice of the background that points at a copy which cannot give its scene any more goes back to what it was before the copy was made.

use super::*;
use crate::chat_ui::backdrops;
use crate::plugin_customize::{Places, choice, record, trial};
use crate::settings_ui::plugins_page::PluginDo;
use std::sync::Arc;

impl Shell {
    /// The scenes of the copies that the list does not give, read away from the window's thread and given to the card that is open: the card lists them when they have come. A copy that is on but was
    /// changed by an agent since the person turned it on is one of them, as its scenes are no longer the list's (`trial::listed`).
    pub(super) fn read_trials(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (places, enabled, disabled) = (Places::here(), self.config.plugins.enabled.clone(), self.config.plugins.disabled.clone());
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let on = crate::plugin_included::on_ids(&enabled, &disabled, &crate::plugin_included::Roots::here().on_by_default());
                    trial::read(&places, &trial::listed(&places, &on))
                })
                .await;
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

    /// A choice of the Thread's background that is on a scene of a copy which no longer gives it (`choice::settle`) is written back as it was before the copy was made, and the person is told once. Where
    /// that is a scene of another copy that cannot give it either, it goes back again, so that one write leaves the Thread on a scene that is drawn. A copy that is gone has its note taken away with it, but
    /// only once the choice is written: the note is all that says what the choice was, so a write that fails leaves it for the next look. A choice that the file has got since this window read it (the person
    /// chose in another window, or by hand) is the last and is not written over. Nothing is read from the disk where the choice is no scene, which is the case for most people.
    pub(super) fn mend_copy_choice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.config.thread_background, crate::config::ThreadBackground::Scene(_)) {
            return;
        }
        let places = Places::here();
        let sessions = record::all(&places.data_dir);
        let Some((back, left)) = choice::settle(&places, &sessions, &self.config.thread_background) else { return };
        if !self.file_still_has_the_choice() {
            return;
        }
        if self.save_changes(&Pick::ThreadBackground(back).changes(), window, cx) {
            for copy in left.iter().filter(|copy| !places.plugins_dir.join(copy).is_dir()) {
                record::forget(&places.data_dir, copy);
            }
            let line = tr_f!("{name} cannot show its scene, so the background is as it was before", name = left[0].as_str());
            self.local().update(cx, |_, cx| cx.emit(WorkspaceEvent::Tell(line)));
        }
    }

    /// Whether the settings file still says, for the background of the Threads, what this window has. It may have got another since, and this window not read it yet. A file that cannot be read whole
    /// now (it is being typed, or does not read) cannot be told apart from one that holds a choice of its own, and is not written over either.
    fn file_still_has_the_choice(&self) -> bool {
        crate::config::Config::load_whole().is_some_and(|file| file.thread_background == self.config.thread_background)
    }
}
