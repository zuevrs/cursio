//! Settings, Appearance: what the scenes of a plugin add to the page (b2700, A1145).
//!
//! The row `Thread background` is the picture of the background that stands, its name and `Choose...` (`scene_chooser`). The list that used to open under a chip, with a small preview before each name, is the
//! card that `Choose...` asks the window for (`SettingsEvent::ChooseScene`, `chat_ui::scene_card`): every background as a live thumbnail, tried behind the card; the Settings step aside while it is open, so that a
//! person sees which is which on the Thread and not through a sheet. The same control is the row `Scene` of a plugin's card (`plugins_page`). The picture is drawn by the card's own function (`scene_card::thumbnail`),
//! and for a scene it is the layers themselves, kept at the size of a tile by the card's own cache (`scene_card::small`, b4900): no program of the plugin is asked for it.
//!
//! The two places read as ONE choice, since a person who found the scenes in one of them asked why there were two blocks of themes: the plugin's row says that it is the choice of `Thread background`, and this page's row
//! says, while the background is a plugin's scene, whose scene it is and that the plugin's card has the same choice (`thread_background_about`, which the search's table reads too).
//!
//! Under the row, while the chosen background is such a scene and its plugin declares `parallax` in its own `[[settings]]`, stands the row `Scene parallax`: the steps that the plugin offers for how far
//! the layers follow the pointer (`plugin_scenes::FollowSetting`), and what a press picks is written to this computer's own file, `[plugin.ID] parallax` (`Pick::SceneFollow`). The window reads the
//! manifest and the file itself, so a plugin that is data only has the row too.
//!
//! Beside it stand the rows of the other choices that the window answers for a scene (`plugin_scenes::steps`): `Scene motion` (how fast the scene moves by itself: off, calm or normal), `Scene effect` (none, dither,
//! ASCII, halftone or scanlines laid over the picture), and, while an effect is chosen, `Effect strength` and, while it is ASCII, `Characters`. Each is there while the chosen background is a scene whose
//! plugin declares the setting in its own `[[settings]]`, offers the steps that it lists, and writes the pick to `[plugin.ID]` (`Pick::SceneSetting`), as `Scene parallax` does.

use super::*;
use crate::chat_ui::backdrops::{self, Backdrop, Draw};
use crate::chat_ui::scene_card;
use crate::plugin_scenes::{Density, Effect, Follow, FollowSetting, Offer, Pace, SceneData, Step, Strength};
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

/// How big the picture of the background in use is in a row, in points: the room of the Thread in miniature, as tall as a button and a half.
const THUMB: (f32, f32) = (72.0, 45.0);

/// What the row `Scene` of a plugin's card says under its title: it is the choice of the row `Thread background`, drawn again where the plugin is, and no second choice.
const CARD_ROW_ABOUT: &str = tr_const!("The same choice as Thread background, under Appearance");

/// The most letters of a plugin's name that the line under `Thread background` says: the line is 72 letters at most (the page's one sentence), and what it says besides the name is 52.
const NAME_MOST: usize = 20;

/// A plugin's name as the line under `Thread background` says it: whole up to `NAME_MOST` letters, and cut with an ellipsis after one letter fewer where it is longer, so that the line stays one line.
fn short_name(name: &str) -> String {
    let name = name.trim();
    if name.chars().count() <= NAME_MOST { name.to_string() } else { format!("{}\u{2026}", crate::graphemes::head(name, NAME_MOST - 1)) }
}

/// Whether the plugin `plugin` gives a scene to the list of backgrounds (an entry that is drawn from data and names it): the card of such a plugin on the Plugins page has the row `Scene`, and opens
/// even where the plugin declares no setting of its own.
pub(super) fn gives_scenes(list: &[Backdrop], plugin: &str) -> bool {
    list.iter().any(|entry| matches!(&entry.draw, Draw::Scene(scene) if scene.plugin == plugin))
}

impl SettingsView {
    /// The control of the row `Thread background` and of the row `Scene` of a plugin's card: the picture of the one that stands (`backdrops::shown`: a scene whose plugin is off is not in the list,
    /// and the row shows what the Thread draws instead), its name and `Choose...`. Its parts are known to scripts as `NAME-thumb`, `NAME-name-WORD` (the name of the background, made as the chips make their
    /// slugs) and `NAME-choose`, where `NAME` is `thread-background` for the page's row and `plugin-scene-ID` for a plugin's.
    pub(super) fn thread_background_control(&self, name: String, cx: &mut Context<Self>) -> Div {
        let list = backdrops::all();
        let shown = backdrops::shown(&self.config.thread_background);
        let at = list.iter().position(|entry| entry.setting() == shown).unwrap_or(0);
        // Two scenes of one name from two plugins would read alike, so each says its plugin (`backdrops::labels`); where no two are alike the words are the entry's own.
        let label = backdrops::labels(&list).into_iter().nth(at).unwrap_or_default();
        self.scene_chooser(name, &list[at], label, cx)
    }

    /// The picture of a background, its name and `Choose...`, which asks the window for the card that chooses (`SettingsEvent::ChooseScene`): the control of the row of this page and of the row of a plugin's
    /// card. `name` is what a script calls the parts by: `NAME-thumb`, `NAME-name-WORD` for the name and `NAME-choose` for the button. The name of a background has the word `name` before it, so that it
    /// is told from the picture and the button whatever a plugin calls its scene (one called `Choose` is `NAME-name-choose`), and so that the tests of the hit area, which excuse it as words, excuse it alone.
    fn scene_chooser(&self, name: String, entry: &Backdrop, label: SharedString, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let thumb_name = format!("{name}-thumb");
        let picture = named(div().flex_none().w(px(THUMB.0)).h(px(THUMB.1)).child(scene_card::thumbnail(entry, &theme)), move || thumb_name);
        let slug = crate::probe::slug(&label, || label.to_string());
        let words_name = format!("{name}-name-{slug}");
        let words = named(div().min_w_0().truncate().text_size(px(13.0)).text_color(theme.text).child(label), move || words_name);
        let choose_name = format!("{name}-choose");
        let choose = named(
            widgets::button(SharedString::from(choose_name.clone()), tr!("Choose\u{2026}"), Kind::Secondary, theme).on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::ChooseScene))),
            move || choose_name,
        );
        div().flex().items_center().gap(px(controls::SM)).child(picture).child(words).child(choose)
    }

    /// The row `Scene` of the card of a plugin on the Plugins page: the picture and the name of what stands behind the Threads now, and `Choose...`, which asks for the very card of the row
    /// `Thread background` (one chooser). It is the card of a plugin that gives scenes, above the settings that the plugin declares (`Scene parallax` among them), and it stands as one of them
    /// does: the words beside the control, or the control under them in a narrow window. Its parts are `plugin-scene-ID-thumb`, `plugin-scene-ID-name-WORD` and `plugin-scene-ID-choose`.
    pub(super) fn plugin_scene_row(&self, plugin: &str, stacked: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !gives_scenes(&backdrops::all(), plugin) {
            return None;
        }
        let theme = self.theme;
        let control = self.thread_background_control(format!("plugin-scene-{plugin}"), cx);
        let words = div()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(tr!("Scene"))))
            .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(tr!(CARD_ROW_ABOUT))));
        Some(if stacked {
            div().w_full().flex().flex_col().items_start().gap(px(controls::XS)).child(words.w_full()).child(control).into_any_element()
        } else {
            div().w_full().flex().items_center().gap(px(controls::MD)).child(words.flex_1()).child(control).into_any_element()
        })
    }

    /// The plugin whose scene stands behind the Threads, by the name its card has on the Plugins page. None while the background is one of the window's own, or a scene whose plugin is off (the Thread draws the
    /// first entry then, `backdrops::drawing`). Where the plugin is not in the list that the window was last told, its id stands for its name.
    fn scene_plugin_name(&self) -> Option<String> {
        let Draw::Scene(scene) = backdrops::drawing(&self.config.thread_background) else { return None };
        let listed = self.plugins.list.iter().find(|plugin| plugin.id == scene.plugin);
        Some(listed.map_or_else(|| scene.plugin.clone(), |plugin| crate::workspace::plugins::shown_name(plugin).to_string()))
    }

    /// What the row `Thread background` says under its title: its one sentence, or, while a plugin's scene is what stands behind the Threads, whose scene it is and that the plugin's card has this choice too, so that
    /// the two read as one choice drawn in two places. The page's row and the search's table both take it from here.
    pub(super) fn thread_background_about(&self) -> String {
        match self.scene_plugin_name() {
            Some(plugin) => tr_f!("A scene from {plugin}; the plugin's card has this choice too", plugin = short_name(&plugin)),
            None => tr!(terminal_page::THREAD_BACKGROUND_ABOUT).to_string(),
        }
    }

    /// The row `Thread background` of the Appearance page: the control that `thread_background_control` makes, in a row that is as tall as its picture, under the line that `thread_background_about` says.
    pub(super) fn thread_background_row(&self, control: Div) -> Item {
        let about = (SharedString::from(self.thread_background_about()), self.theme.text_dim);
        match self.row_told(tr!("Thread background"), Some(about), terminal_page::THREAD_BACKGROUND_WORDS, control) {
            Item::Row(row) => Item::Row(Row { fit: RowFit::Tall, ..row }),
            other => other,
        }
    }

    /// The scene that the Thread draws now, when it is a plugin's and that plugin offers steps in its own `[[settings]]`: the row `Scene parallax` is for it and for no other. A scene that a program draws has
    /// no layers to follow the pointer (it hears the hand by its program), so the row has nothing to give it.
    fn scene_with_steps(&self) -> Option<(Arc<SceneData>, FollowSetting)> {
        match backdrops::drawing(&self.config.thread_background) {
            Draw::Scene(scene) if scene.shader.is_none() => scene.follow_setting.clone().map(|setting| (scene, setting)),
            _ => None,
        }
    }

    /// The step that the person's file holds for the plugin of the chosen scene, as the Thread reads it (`FollowSetting::chosen`): from the settings window's own copy of the file, so that a press is
    /// seen at once and not when the list of scenes has been read again.
    fn scene_step(&self, scene: &SceneData, setting: &FollowSetting) -> Follow {
        setting.chosen(crate::plugin_scenes::parallax_word(&self.config, &scene.plugin).as_deref())
    }

    /// The rows of the steps under the row of the background, while it is a scene of a plugin that gives steps: `Scene parallax`, and then the rows of the motion and of the effect (`scene_step_kinds`); none
    /// otherwise.
    pub(super) fn scene_follow_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = Vec::new();
        if let Some((scene, setting)) = self.scene_with_steps() {
            let current = (scene.plugin.clone(), self.scene_step(&scene, &setting));
            let options: Vec<(SharedString, (String, Follow))> =
                setting.steps.iter().map(|step| (SharedString::from(step_words(*step)), (scene.plugin.clone(), *step))).collect();
            let control = self.choices(FOLLOW_SELECT, options, current, |(plugin, follow)| Pick::SceneFollow { plugin, follow }, cx);
            items.push(self.row(tr!(FOLLOW_TITLE), tr!(FOLLOW_ABOUT), FOLLOW_WORDS, control));
        }
        if let Some((scene, kinds)) = self.scene_step_kinds() {
            for kind in kinds {
                let item = match kind {
                    StepRow::Motion => scene.answers.paces.as_ref().map(|offer| self.step_item(&scene, offer, &MOTION, cx)),
                    StepRow::Effect => scene.answers.effects.as_ref().map(|offer| self.step_item(&scene, offer, &EFFECT, cx)),
                    StepRow::Strength => scene.answers.strengths.as_ref().map(|offer| self.step_item(&scene, offer, &STRENGTH, cx)),
                    StepRow::Characters => scene.answers.densities.as_ref().map(|offer| self.step_item(&scene, offer, &CHARACTERS, cx)),
                };
                items.extend(item);
            }
        }
        items
    }

    /// The rows as the search has them (`searchable_of`): there under the same conditions as the rows.
    pub(super) fn scene_follow_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let mut rows = Vec::new();
        if self.scene_with_steps().is_some() {
            rows.push((tr!(FOLLOW_TITLE), tr!(FOLLOW_ABOUT).to_string(), FOLLOW_WORDS, None));
        }
        if let Some((_, kinds)) = self.scene_step_kinds() {
            rows.extend(kinds.into_iter().map(|kind| {
                let words = kind.words();
                (tr!(words.title), tr!(words.about).to_string(), words.find, None)
            }));
        }
        rows
    }

    /// What the account of the window says of the step, for the scripts that read it: the key of the chosen scene, the step the Thread follows by and the steps the plugin offers; then a line for each
    /// of the other rows that stand (`thread scene motion`, `thread scene effect`, ...), in the same words. None while the chosen background is no scene that offers any.
    pub(super) fn scene_follow_account(&self) -> Option<String> {
        let mut text = String::new();
        if let Some((scene, setting)) = self.scene_with_steps() {
            let steps: Vec<&str> = setting.steps.iter().map(|step| step.word()).collect();
            text.push_str(&format!("  thread scene follows: {} {} of [{}]\n", scene.key(), self.scene_step(&scene, &setting).word(), steps.join(", ")));
        }
        if let Some((scene, kinds)) = self.scene_step_kinds() {
            for kind in kinds {
                let line = match kind {
                    StepRow::Motion => self.step_account(&scene, scene.answers.paces.as_ref()),
                    StepRow::Effect => self.step_account(&scene, scene.answers.effects.as_ref()),
                    StepRow::Strength => self.step_account(&scene, scene.answers.strengths.as_ref()),
                    StepRow::Characters => self.step_account(&scene, scene.answers.densities.as_ref()),
                };
                text.push_str(&line);
            }
        }
        (!text.is_empty()).then_some(text)
    }

    /// The scene that the Thread draws now and the rows of the steps that stand for it, in the order of the page: `Scene motion` where its plugin offers the motion, `Scene effect` where it offers the effect,
    /// and under that `Effect strength` while an effect is chosen and `Characters` while it is ASCII, each where the plugin offers it. None while the background is no scene or none of its plugin's rows stand.
    fn scene_step_kinds(&self) -> Option<(Arc<SceneData>, Vec<StepRow>)> {
        let Draw::Scene(scene) = backdrops::drawing(&self.config.thread_background) else { return None };
        let mut kinds = Vec::new();
        if scene.answers.paces.is_some() {
            kinds.push(StepRow::Motion);
        }
        if let Some(offer) = &scene.answers.effects {
            kinds.push(StepRow::Effect);
            let chosen = self.step_chosen(&scene, offer);
            if chosen != Effect::None && scene.answers.strengths.is_some() {
                kinds.push(StepRow::Strength);
            }
            if chosen == Effect::Ascii && scene.answers.densities.is_some() {
                kinds.push(StepRow::Characters);
            }
        }
        (!kinds.is_empty()).then_some((scene, kinds))
    }

    /// The step that the person's file holds for a choice of the scene's plugin, as the Thread reads it (`Offer::chosen`), from the settings window's own copy of the file so that a press is seen at once.
    fn step_chosen<T: Step>(&self, scene: &SceneData, offer: &Offer<T>) -> T {
        offer.chosen(crate::plugin_scenes::setting_word(&self.config, &scene.plugin, T::SETTING).as_deref())
    }

    /// One row of steps: the choice that `offer` lists, with the step the person's file holds chosen; a press writes the word of the step to the plugin's own table (`Pick::SceneSetting`).
    fn step_item<T: Said>(&self, scene: &SceneData, offer: &Offer<T>, words: &Words, cx: &mut Context<Self>) -> Item {
        let options: Vec<(SharedString, (String, T))> = offer.steps.iter().map(|step| (SharedString::from(step.said()), (scene.plugin.clone(), *step))).collect();
        let current = (scene.plugin.clone(), self.step_chosen(scene, offer));
        let control = self.choices(
            words.select,
            options,
            current,
            |(plugin, step): (String, T)| Pick::SceneSetting { plugin, key: T::SETTING.to_string(), word: step.word().to_string() },
            cx,
        );
        self.row(tr!(words.title), tr!(words.about), words.find, control)
    }

    /// The line of the account for one of the other rows: the key of the scene, the step chosen and the steps offered, as `thread scene follows` says them.
    fn step_account<T: Step>(&self, scene: &SceneData, offer: Option<&Offer<T>>) -> String {
        let Some(offer) = offer else { return String::new() };
        let steps: Vec<&str> = offer.steps.iter().map(|step| step.word()).collect();
        format!("  thread scene {}: {} {} of [{}]\n", T::SETTING, scene.key(), self.step_chosen(scene, offer).word(), steps.join(", "))
    }
}

/// Which of the rows of the other steps stands (`scene_step_kinds`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepRow {
    Motion,
    Effect,
    Strength,
    Characters,
}

/// What one of those rows says: its title, the line under it, the words that find it besides those, and the name of its choice, which a script calls it by (`select-NAME` for the chip of a list, the steps `NAME-STEP`).
struct Words {
    title: &'static str,
    about: &'static str,
    find: &'static str,
    select: &'static str,
}

const MOTION: Words = Words {
    title: tr_const!("Scene motion"),
    about: tr_const!("How fast the scene moves by itself"),
    find: "scene motion animation animated moving drift sway pace speed calm normal still off reduced plugin thread background",
    select: "scene-motion",
};

const EFFECT: Words = Words {
    title: tr_const!("Scene effect"),
    about: tr_const!("A look laid over the picture of the scene"),
    find: "scene effect filter dither ascii halftone scanlines retro characters dots lines none plugin thread background",
    select: "scene-effect",
};

const STRENGTH: Words = Words {
    title: tr_const!("Effect strength"),
    about: tr_const!("How much of the picture the effect takes over"),
    find: "effect strength intensity amount subtle medium strong scene dither ascii halftone scanlines",
    select: "scene-effect-strength",
};

const CHARACTERS: Words = Words {
    title: tr_const!("Characters"),
    about: tr_const!("How many characters the ASCII effect draws"),
    find: "characters letters ascii effect size cells sparse medium dense scene",
    select: "scene-effect-characters",
};

impl StepRow {
    fn words(self) -> &'static Words {
        match self {
            StepRow::Motion => &MOTION,
            StepRow::Effect => &EFFECT,
            StepRow::Strength => &STRENGTH,
            StepRow::Characters => &CHARACTERS,
        }
    }
}

/// The words that a row of steps has for a step: the window's own, since a step is the window's idea and not the plugin's.
trait Said: Step {
    fn said(self) -> &'static str;
}

impl Said for Pace {
    fn said(self) -> &'static str {
        match self {
            Pace::Off => tr!("Off"),
            Pace::Calm => tr!("Calm"),
            Pace::Normal => tr!("Normal"),
        }
    }
}

impl Said for Effect {
    fn said(self) -> &'static str {
        match self {
            Effect::None => tr!("None"),
            Effect::Dither => tr!("Dither"),
            Effect::Ascii => tr!("ASCII"),
            Effect::Halftone => tr!("Halftone"),
            Effect::Scanlines => tr!("Scanlines"),
        }
    }
}

impl Said for Strength {
    fn said(self) -> &'static str {
        match self {
            Strength::Subtle => tr!("Subtle"),
            Strength::Medium => tr!("Medium"),
            Strength::Strong => tr!("Strong"),
        }
    }
}

impl Said for Density {
    fn said(self) -> &'static str {
        match self {
            Density::Sparse => tr!("Sparse"),
            Density::Medium => tr!("Medium"),
            Density::Dense => tr!("Dense"),
        }
    }
}
