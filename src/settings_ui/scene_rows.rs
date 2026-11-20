//! Settings, Appearance: what the scenes of a plugin add to the page (b2700).
//!
//! The row `Empty Thread background` lists a plugin's scenes after the five of the window, each by the name its plugin gave it, and where there is a scene it puts a PREVIEW before every name of the
//! list and on the chip for the one that is chosen: the scene's layers lie over one another over the ground of the Thread, from the back to the front, as the Thread draws them at rest. A window
//! with no scene has the list it always had, with no box before a name. The preview is the layers themselves, read through the bounded cache of pictures (`picture_cache`), and no program of the
//! plugin is asked for it.
//!
//! Under the row, while the chosen background is such a scene and its plugin declares `parallax` in its own `[[settings]]`, stands the row `Scene parallax`: the steps that the plugin offers for how far
//! the layers follow the pointer (`plugin_scenes::FollowSetting`), and what a press picks is written to this computer's own file, `[plugin.ID] parallax` (`Pick::SceneFollow`). The window reads the
//! manifest and the file itself, so a plugin that is data only has the row too.

use super::*;
use crate::chat_ui::backdrops::{self, Draw};
use crate::config::ThreadBackground;
use crate::plugin_scenes::{Follow, FollowSetting, SceneData};
use gpui_kit::{ObjectFit, StyledImage as _, img};
use std::sync::Arc;

/// What the row `Scene parallax` says under its title, one short line with no full stop, as the rows beside it have: the page's row and the search's table share it.
const FOLLOW_ABOUT: &str = tr_const!("How far the layers of the scene follow the pointer");

/// The words that find the row `Scene parallax` besides the ones it says.
const FOLLOW_WORDS: &str = "scene parallax depth layers pointer mouse follow shift move motion still off subtle normal deep plugin thread background";

/// The title of the row of the steps.
const FOLLOW_TITLE: &str = tr_const!("Scene parallax");

/// The name of the select of the steps, which a script calls it by: its chip is `select-scene-parallax` and each step of its list `scene-parallax-STEP`.
const FOLLOW_SELECT: &str = "scene-parallax";

/// The words that the chip and the list have for a step: the window's own, since a step is the window's idea and not the plugin's.
fn step_words(step: Follow) -> &'static str {
    match step {
        Follow::Off => tr!("Off"),
        Follow::Subtle => tr!("Subtle"),
        Follow::Normal => tr!("Normal"),
        Follow::Deep => tr!("Deep"),
    }
}

/// The preview of a scene, `controls::SELECT_LEAD` points to a side: its layers from the back to the front, each covering the box (the middle of a picture that is not square), over the ground of the
/// Thread in the look that is worn, so that a layer with see-through parts shows what it will show over the Thread. A layer that cannot be read is left out, as the Thread leaves it out. The line
/// round it is laid over the layers, so that a scene as pale as the list is found.
fn preview(scene: &SceneData, theme: &Theme) -> AnyElement {
    let gone = || div().into_any_element();
    div()
        .relative()
        .size_full()
        .rounded(px(controls::RADIUS))
        .bg(backdrops::ground(theme))
        .children(scene.layers.iter().map(|layer| {
            img(crate::picture_cache::layer_source(layer.file.clone()))
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(controls::RADIUS))
                .object_fit(ObjectFit::Cover)
                .with_fallback(gone)
        }))
        .child(div().absolute().inset_0().rounded(px(controls::RADIUS)).edged(design::edge(theme, Tone::Floating)))
        .into_any_element()
}

/// What stands before the name of a background that has no picture of its own (the five of the window are drawn by code, and the plain ground has nothing to show): the ground of the Thread, with
/// the line that a preview has, so that every name of the list stands at one place whether it has a preview or not.
fn bare(theme: &Theme) -> AnyElement {
    div().size_full().rounded(px(controls::RADIUS)).bg(backdrops::ground(theme)).edge(theme, Tone::Floating).into_any_element()
}

impl SettingsView {
    /// The control of the row `Empty Thread background`: the chip and the list of every background there is, `backdrops::all()`, with the chosen one ticked (`backdrops::shown`: a scene whose plugin is off
    /// is not in the list, and the chip shows what the Thread draws instead). Where a plugin gives a scene each name has a box before it (`preview`), and where none does the list is as it was.
    pub(super) fn thread_background_control(&self, cx: &mut Context<Self>) -> Div {
        let list = backdrops::all();
        // Two scenes of one name from two plugins would read alike, so each says its plugin (`backdrops::labels`); where no two are alike the words are the entries' own.
        let options: Vec<(SharedString, ThreadBackground)> = backdrops::labels(&list).into_iter().zip(&list).map(|(label, entry)| (label, entry.setting())).collect();
        let scenes: Vec<Option<Arc<SceneData>>> = list
            .iter()
            .map(|entry| match &entry.draw {
                Draw::Scene(scene) => Some(scene.clone()),
                _ => None,
            })
            .collect();
        let lead = scenes.iter().any(Option::is_some).then(|| {
            let theme = self.theme;
            Rc::new(move |at: usize| match scenes.get(at) {
                Some(Some(scene)) => preview(scene, &theme),
                _ => bare(&theme),
            }) as Rc<dyn Fn(usize) -> AnyElement>
        });
        self.choices_led("thread-background", options, backdrops::shown(&self.config.thread_background), Pick::ThreadBackground, lead, cx)
    }

    /// The scene that the Thread draws now, when it is a plugin's and that plugin offers steps in its own `[[settings]]`: the row `Scene parallax` is for it and for no other.
    fn scene_with_steps(&self) -> Option<(Arc<SceneData>, FollowSetting)> {
        match backdrops::drawing(&self.config.thread_background) {
            Draw::Scene(scene) => scene.follow_setting.clone().map(|setting| (scene, setting)),
            _ => None,
        }
    }

    /// The step that the person's file holds for the plugin of the chosen scene, as the Thread reads it (`FollowSetting::chosen`): from the settings window's own copy of the file, so that a press is
    /// seen at once and not when the list of scenes has been read again.
    fn scene_step(&self, scene: &SceneData, setting: &FollowSetting) -> Follow {
        setting.chosen(crate::plugin_scenes::parallax_word(&self.config, &scene.plugin).as_deref())
    }

    /// The row `Scene parallax`, under the row of the background while it is a scene of a plugin that gives steps; none otherwise.
    pub(super) fn scene_follow_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let Some((scene, setting)) = self.scene_with_steps() else { return Vec::new() };
        let current = (scene.plugin.clone(), self.scene_step(&scene, &setting));
        let options: Vec<(SharedString, (String, Follow))> =
            setting.steps.iter().map(|step| (SharedString::from(step_words(*step)), (scene.plugin.clone(), *step))).collect();
        let control = self.choices(FOLLOW_SELECT, options, current, |(plugin, follow)| Pick::SceneFollow { plugin, follow }, cx);
        vec![self.row(tr!(FOLLOW_TITLE), tr!(FOLLOW_ABOUT), FOLLOW_WORDS, control)]
    }

    /// The row as the search has it (`searchable_of`): there under the same condition as the row.
    pub(super) fn scene_follow_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        if self.scene_with_steps().is_none() {
            return Vec::new();
        }
        vec![(tr!(FOLLOW_TITLE), tr!(FOLLOW_ABOUT).to_string(), FOLLOW_WORDS, None)]
    }

    /// What the account of the window says of the step, for the scripts that read it: the key of the chosen scene, the step the Thread follows by and the steps the plugin offers. None while the
    /// chosen background is no scene that offers steps.
    pub(super) fn scene_follow_account(&self) -> Option<String> {
        let (scene, setting) = self.scene_with_steps()?;
        let steps: Vec<&str> = setting.steps.iter().map(|step| step.word()).collect();
        Some(format!("  thread scene follows: {} {} of [{}]\n", scene.key(), self.scene_step(&scene, &setting).word(), steps.join(", ")))
    }
}
