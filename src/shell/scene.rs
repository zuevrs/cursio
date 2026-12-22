//! The card that chooses what stands behind the Threads, as the shell holds it (A1145, `chat_ui::scene_card`). `Scene...` of the palette and the row `Thread background` of Settings ask for it.
//! It is the shell's because it is put over the window as the editor of a colour scheme is, and because what it tries is worn by every Thread of every window behind it
//! (`backdrops::set_preview`): nothing is written until a background is chosen, and the card going away, whichever way, puts the old one back.
//!
//! The settings are a window of their own (`settings_window.rs`): the row that asks for the card brings the first window forward and the card comes over it; the settings window stays where it
//! is, with its page, its scroll and its search, and the keyboard goes back to it when the card is put away. The sheet of Customize, which covers the first window, STEPS ASIDE while the card
//! is open: it is not drawn (the Thread behind is what the card is for) and it is not closed.

use super::*;
use crate::chat_ui::backdrops::{self, thread_scene};
use crate::chat_ui::scene_card::{Choice, Front, SceneCard, SceneCardEvent, ThreadFront};
use crate::plugin_customize::after_review::{Due, Pending};
use crate::settings_ui::plugins_page::PluginDo;
use std::time::Instant;

/// What stood for the background when a scene of a copy that is not on was picked: a pick is never written over a choice that the person made after it (the general setting, the project's own, the Thread's own).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Standing {
    general: crate::config::ThreadBackground,
    project: Option<crate::config::ThreadBackground>,
    thread: Option<crate::config::ThreadBackground>,
}

/// A pick of a scene of a copy that is not on, with the choice it would have written and what stood then, while the person is asked whether to turn the copy on.
pub(super) type Waiting = Pending<(Choice, Standing)>;

/// The card while it is open: the view, and what it is listened to by.
pub(super) struct OpenCard {
    pub(super) view: Entity<SceneCard>,
    /// Whether a row of the settings window asked for it: the keyboard goes back to that window when the card is put away, and not to the pane of the first window.
    from_settings: bool,
    _events: Subscription,
}

impl Drop for OpenCard {
    /// The card goes by being put away, and also with its window: what it tried and the scenes of copies that it listed are taken off for the windows that stay, whichever way it went.
    fn drop(&mut self) {
        backdrops::set_preview(None);
        backdrops::set_trials(Vec::new());
    }
}

impl Shell {
    /// Opens the card over the window in front, on the background that stands. With the card open already the keyboard comes back to it.
    pub(super) fn open_scene_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.scene_card {
            open.view.update(cx, |card, cx| card.take_keyboard(window, cx));
            return;
        }
        let Some(workspace) = self.workspace() else { return };
        let theme = workspace.read(cx).theme;
        let general = self.config.thread_background.clone();
        let front = self.front_of_card(cx);
        let thread = self.thread_of_card(cx);
        let view = cx.new(|cx| SceneCard::new(theme, general, front, cx).with_thread(thread));
        view.update(cx, |card, cx| card.take_keyboard(window, cx));
        let events = cx.subscribe_in(&view, window, Self::on_scene_card);
        self.scene_card = Some(OpenCard { view, from_settings: false, _events: events });
        self.read_trials(window, cx);
        cx.notify();
    }

    /// The card, asked for by a row of the settings window: as `open_scene_card`, and the settings window is where the keyboard goes back to.
    pub(super) fn open_scene_card_from_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_scene_card(window, cx);
        if let Some(open) = &mut self.scene_card {
            open.from_settings = true;
        }
    }

    /// The card is put away: the background that stood stands again (what the card tried is taken off every Thread), and the keyboard goes back to what was under it, the sheet that
    /// stepped aside, the settings window that asked for the card, or the pane that had it.
    pub(super) fn close_scene_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.scene_card.take() else {
            return;
        };
        backdrops::set_preview(None);
        backdrops::set_trials(Vec::new());
        if let Some(sheet) = &self.customize {
            sheet.update(cx, |sheet, cx| sheet.take_keyboard(window, cx));
        } else if open.from_settings && self.settings_window.is_some() {
            self.raise_settings_window(cx);
        } else if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
        cx.notify();
    }

    fn on_scene_card(&mut self, _: &Entity<SceneCard>, event: &SceneCardEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SceneCardEvent::Try(setting) => {
                backdrops::set_preview(setting.clone());
                cx.notify();
            }
            // A background that the person chooses in the card is theirs: a scene that waited for a review is let go of, and never written over it.
            SceneCardEvent::Save(changes) => {
                self.trial_pick = None;
                // A change that could not be written is said where it was picked (`write_changes`); the card is put away either way and the setting stands as the file has it.
                let _ = self.save_changes(changes, window, cx);
                self.close_scene_card(window, cx);
            }
            SceneCardEvent::Close => self.close_scene_card(window, cx),
            SceneCardEvent::SaveThread { thread, setting } => {
                self.trial_pick = None;
                // The Thread wears it from now on, whether or not the file could be written: there is no line of the card or of Settings to say a failure on, as the file of the settings has.
                if let Err(error) = thread_scene::choose(thread, setting) {
                    eprintln!("cursio: could not keep the scene of this Thread: {}", crate::io_words::why(&error));
                }
                self.close_scene_card(window, cx);
            }
            SceneCardEvent::FollowProject { thread } => {
                self.trial_pick = None;
                if let Err(error) = thread_scene::forget(thread) {
                    eprintln!("cursio: could not take the scene of this Thread away: {}", crate::io_words::why(&error));
                }
                self.close_scene_card(window, cx);
            }
            // A scene of a copy that is not on was chosen: nothing is written, the choice waits, the card is put away and the page of the plugins asks, as it does for any plugin, whether to turn the copy on.
            // The choice is written only after the person's yes to that copy (`settle_trial_pick`); a review that is left leaves the background as it stands.
            SceneCardEvent::Trial { plugin, key, then } => {
                self.hold_trial_pick(plugin, key, then.clone(), cx);
                self.close_scene_card(window, cx);
                self.review_plugin(plugin, window, cx);
            }
            SceneCardEvent::Make => {
                self.close_scene_card(window, cx);
                self.plugin_do_from_card(crate::settings_ui::plugins_page::PluginDo::Look, window, cx);
            }
            SceneCardEvent::Change(plugin) => {
                self.close_scene_card(window, cx);
                self.plugin_do_from_card(crate::settings_ui::plugins_page::PluginDo::Change(plugin.clone()), window, cx);
            }
        }
    }

    /// What stands for the background now, for a pick that waits to be compared with: the general setting, the front project's own and the front Thread's own.
    fn standing_of_card(&self, cx: &App) -> Standing {
        Standing {
            general: self.config.thread_background.clone(),
            project: self.front_of_card(cx).and_then(|front| front.own),
            thread: self.thread_of_card(cx).and_then(|thread| thread.own),
        }
    }

    /// A scene of the copy `plugin` that is not on was picked in the card: the choice waits for the answer to the review of the copy (`plugin_customize::after_review`). A pick that stood is replaced.
    fn hold_trial_pick(&mut self, plugin: &str, key: &str, then: Choice, cx: &App) {
        let standing = self.standing_of_card(cx);
        self.trial_pick = Some(Pending::new(plugin, key, (then, standing), Instant::now()));
    }

    /// The person said yes to turning a plugin on, in the review of a card of Settings: a pick that waits for that copy is for it from now on. Nothing is turned on here, which is the person's and the host's.
    pub(super) fn note_yes_to_plugin(&mut self, what: &PluginDo) {
        let (PluginDo::Enable(id) | PluginDo::EnableReviewed { id, .. }) = what else { return };
        if let Some(pick) = &mut self.trial_pick {
            pick.said_yes(id, Instant::now());
        }
    }

    /// The scenes that the plugins give were read again (`served` are their keys): a pick that waits is written, as the card writes a choice, when the person said yes to its copy and the list gives the
    /// scene now. It is let go of when it is too old, and it is not written over a background that the person chose meanwhile.
    pub(super) fn settle_trial_pick(&mut self, served: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = &mut self.trial_pick else { return };
        match pick.due(served, Instant::now()) {
            Due::Wait => {}
            Due::Drop => self.trial_pick = None,
            Due::Write => {
                let Some((then, before)) = self.trial_pick.take().map(Pending::into_held) else { return };
                if before != self.standing_of_card(cx) {
                    return;
                }
                match then {
                    Choice::Thread { thread, setting } => {
                        if let Err(error) = thread_scene::choose(&thread, &setting) {
                            eprintln!("cursio: could not keep the scene of this Thread: {}", crate::io_words::why(&error));
                        }
                    }
                    Choice::File(changes) => {
                        let _ = self.save_changes(&changes, window, cx);
                    }
                }
                cx.notify();
            }
        }
    }

    /// The plugins that give scenes changed: the card, while it is open, lists the scenes there are now and not the ones there were when it opened (b4917).
    pub(super) fn scenes_changed_in_card(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = &self.scene_card {
            open.view.update(cx, |card, cx| card.scenes_changed(cx));
        }
    }

    /// The window's colours or the setting changed: the card is drawn in the colours, and ticks the background that the setting says.
    pub(super) fn sync_scene_card(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.scene_card else { return };
        let theme = self.local().read(cx).theme;
        let general = self.config.thread_background.clone();
        let front = self.front_of_card(cx);
        let thread = self.thread_of_card(cx);
        open.view.update(cx, |card, cx| {
            card.set_look(theme, cx);
            card.set_general(general, cx);
            card.set_front(front, cx);
            card.set_thread(thread, cx);
        });
    }

    /// The project of the front tab, for the two choices at the head of the card (A1145): its folder's name, the folder its table is written under (the table that speaks for it already, as the file
    /// spells that, else its root: the same that Settings writes `This project` under) and the background that table says, where it says one. None where the front tab is in no project folder of
    /// this Mac.
    fn front_of_card(&self, cx: &App) -> Option<Front> {
        let (root, name) = self.workspace()?.read(cx).front_project()?;
        let view = self.config.for_folder(&root);
        Some(Front {
            name,
            folder: view.project_key().map_or_else(|| root.to_string_lossy().into_owned(), str::to_string),
            own: view.is_set(crate::config::project::Key::ThreadBackground).then(|| view.thread_background.clone()),
        })
    }

    /// The Thread of the front tab, for the choice `This Thread` of the card: its id (the session its agent told) and the scene it chose for itself, where it did. None where the front tab shows no
    /// Thread, or its agent has not told the session yet.
    fn thread_of_card(&self, cx: &App) -> Option<ThreadFront> {
        let id = self.workspace()?.read(cx).front_thread_id(cx)?;
        Some(ThreadFront { own: thread_scene::of(&id), id })
    }

    /// The card, while it is open, for the tests.
    #[cfg(test)]
    pub fn scene_card_view(&self) -> Option<Entity<SceneCard>> {
        self.scene_card.as_ref().map(|open| open.view.clone())
    }

    /// Whether the sheet of Customize is open and stepped aside for the card: what a test asks to tell a sheet that is hidden from one that is closed.
    #[cfg(test)]
    pub fn sheet_stepped_aside(&self) -> bool {
        self.customize.is_some() && self.scene_card.is_some()
    }

    /// What the card says of itself, for a script, when it is open.
    pub(super) fn describe_scene_card(&self, cx: &App) -> String {
        self.scene_card.as_ref().map(|open| open.view.read(cx).describe()).unwrap_or_default()
    }
}
