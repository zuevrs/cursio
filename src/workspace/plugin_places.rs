//! The places of the window that plugins fill (`ui.place.set`): today the one chip next to the title of a pane's head, `pane.chip`.
//!
//! The server tells every window what a plugin put in a place (`Reply::PluginPlace`), and tells a window that joins what stands. This window keeps it by plugin and place, and draws
//! it where the place is: the chip is the plugin's, the same on the head of every pane, and a click runs the plugin's command for the pane whose head it is in
//! (`run_plugin_command_in`). Two rules stand here. A window that shows ANOTHER Computer draws none of it: the look of a window is made by the plugins of the computer the
//! person sits at, and nothing of a foreign machine's plugins is drawn (so no picture of it is read). And a picture is drawn only from the host's own folder of checked pictures
//! (`picture::is_kept`), through `picture_cache::source`, so that a path that was put in a chip by anything else is never opened.

use super::plugins::{chip_ink, cut, icon_of, look_of};
use super::*;
use crate::design;
use crate::plugin_proto::{MAX_PLACE_WORDS, PLACE_PANE_CHIP, PlaceChip, PluginStatus, PluginSummary, Tone as PluginTone, picture};
use gpui_kit::{ObjectFit, StyledImage as _, img};
use std::collections::BTreeMap;

/// The most letters of a chip's words that the head draws: a longer word is cut with an ellipsis, and the chip's tooltip has it whole.
pub(crate) const PLACE_LETTERS: usize = 24;

/// The side of the picture of a chip, in points.
const PLACE_PICTURE: f32 = 14.0;

/// What the window keeps of the places that plugins filled: the chip of each plugin in each place, as the server last said it.
#[derive(Default)]
pub(crate) struct Places {
    chips: BTreeMap<(String, String), PlaceChip>,
}

impl Places {
    /// Keeps what a plugin put in a place, or takes it away (none). Whether anything changed: a window that is told the same chip again is not drawn again. A place
    /// that this window has no use for is not kept, so that a server cannot make it hold more than the chips of the places it draws.
    pub(crate) fn set(&mut self, plugin: String, place: String, chip: Option<PlaceChip>) -> bool {
        if place != PLACE_PANE_CHIP {
            return false;
        }
        let key = (plugin, place);
        if self.chips.get(&key) == chip.as_ref() {
            return false;
        }
        match chip {
            Some(chip) => {
                self.chips.insert(key, chip);
            }
            None => {
                self.chips.remove(&key);
            }
        }
        true
    }

    /// What `plugin` put in `place`.
    pub(crate) fn chip(&self, plugin: &str, place: &str) -> Option<&PlaceChip> {
        self.chips.get(&(plugin.to_string(), place.to_string()))
    }

    /// Forgets what plugins that are no longer in the list put in the places.
    pub(crate) fn keep_only(&mut self, plugins: &[PluginSummary]) {
        self.chips.retain(|(plugin, _), _| plugins.iter().any(|listed| &listed.id == plugin));
    }

    /// How many chips are held.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.chips.len()
    }
}

/// The chip of the head, ready to be drawn: whose it is, what it says whole and cut for the head, what its tooltip says, its picture and icon, how it looks, and what a
/// click on it runs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlaceView {
    pub plugin: String,
    pub plugin_name: String,
    /// What the chip says, the first line of it whole.
    pub full: String,
    /// What the head draws of it: `full` cut to `PLACE_LETTERS`.
    pub label: String,
    /// What the tooltip says: the plugin's `tip`, or else `full`.
    pub tip: String,
    pub icon: Option<&'static str>,
    /// The file of its picture, which the host kept (`picture::is_kept`); none when the chip has none, or has one that this window does not draw.
    pub picture: Option<String>,
    pub look: rail::Look,
    /// Its tone is a warning or a fault: it asks the person for a look, so the head draws it while the pointer is not on it too (`AtRest`).
    pub asks: bool,
    pub command: Option<String>,
}

impl PlaceView {
    /// How many letters the head counts for it.
    pub(crate) fn letters(&self) -> usize {
        self.label.chars().count()
    }

    /// What the scripts call it in the head of a pane: `ctl pane-place-N`.
    pub(crate) fn probe(pane: PaneId) -> String {
        format!("pane-place-{pane}")
    }

    /// The line of the pane's menu for a chip that the head had no room for, when it runs a command: its words and the plugin's name beside them.
    pub(super) fn menu_row(&self) -> Option<(String, String, pane_view::HeaderMenuDo, bool)> {
        let command = self.command.clone()?;
        let words = if self.full.is_empty() { self.tip.clone() } else { self.full.clone() };
        Some((
            format!("{words} \u{b7} {}", self.plugin_name),
            format!("plugin-{}-place", self.plugin),
            pane_view::HeaderMenuDo::Plugin { plugin: self.plugin.clone(), action: command },
            true,
        ))
    }
}

/// The chip of `plugin` as the head draws it, or none where it has nothing to draw: no words, no icon and no picture that this window may draw.
pub(crate) fn view_of(plugin: &PluginSummary, chip: &PlaceChip) -> Option<PlaceView> {
    let picture = chip.picture.as_ref().filter(|picture| picture::is_kept(&picture.file)).map(|picture| picture.file.clone());
    let icon = (!chip.icon.trim().is_empty()).then(|| icon_of(&chip.icon));
    let full = cut(&chip.text, MAX_PLACE_WORDS);
    let label = cut(&chip.text, PLACE_LETTERS);
    if label.is_empty() && icon.is_none() && picture.is_none() {
        return None;
    }
    let tip = match cut(&chip.tip, MAX_PLACE_WORDS) {
        tip if tip.is_empty() => full.clone(),
        tip => tip,
    };
    Some(PlaceView {
        plugin: plugin.id.clone(),
        plugin_name: plugins::shown_name(plugin).to_string(),
        full,
        label,
        tip,
        icon,
        picture,
        look: look_of(chip.tone),
        asks: matches!(chip.tone, Some(PluginTone::Warn | PluginTone::Bad)),
        command: chip.command.clone().filter(|command| !command.is_empty()),
    })
}

impl Workspace {
    /// A plugin filled a place of the window, or took what it put there away (`Reply::PluginPlace`): the heads are drawn again when it changed what they show.
    pub(super) fn plugin_place(&mut self, plugin: String, place: String, chip: Option<PlaceChip>, cx: &mut Context<Self>) {
        if self.plugin_state.places.set(plugin, place, chip) {
            cx.notify();
        }
    }

    /// The chip that a plugin put next to the title of a pane's head, which is the chip of the first running plugin that put one (the order of the plugins), the same on every head.
    /// None in a window that shows another Computer: the plugins it would hear are the other machine's, and nothing of those is drawn.
    pub(super) fn place_chip(&self) -> Option<PlaceView> {
        if self.machine.is_some() {
            return None;
        }
        self.plugins
            .iter()
            .filter(|plugin| plugin.status == PluginStatus::Running)
            .find_map(|plugin| self.plugin_state.places.chip(&plugin.id, PLACE_PANE_CHIP).and_then(|chip| view_of(plugin, chip)))
    }

    /// The chip in the head of pane `id`: a pill of the head's own kind (as the Manager's badge and the chip of a helper's Manager are), its picture or icon first and its words
    /// after, in the ink of its tone. A click runs its command for this pane; a chip with no command is only said. It is drawn with the head (`with_head`: the head's `group`, and
    /// `kept` when it stays at rest).
    pub(super) fn place_chip_view(&self, id: PaneId, view: &PlaceView, (group, kept): (&SharedString, bool), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        let ink = chip_ink(view.look, &theme);
        let (plugin, command) = (view.plugin.clone(), view.command.clone());
        let name = PlaceView::probe(id);
        let chip = probe::named(
            div()
                .id(("pane-place", id))
                .flex_none()
                .h(px(18.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded(px(controls::RADIUS))
                .bg(quiet.fill)
                .when(command.is_some(), |chip| chip.cursor_pointer().hover(move |style| style.bg(quiet.hover)).active(move |style| style.bg(quiet.pressed)))
                .text_size(px(11.0))
                .text_color(ink)
                .tooltip(widgets::tip_with(view.tip.clone(), tr_f!("Plugin \u{b7} {name}", name = view.plugin_name), theme))
                .when_some(command, |chip, command| {
                    chip.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.run_plugin_command_in(&plugin, &command, Some(id));
                        cx.notify();
                    }))
                })
                .when_some(view.picture.clone(), |chip, file| {
                    chip.child(img(crate::picture_cache::source(file)).flex_none().size(px(PLACE_PICTURE)).object_fit(ObjectFit::Contain))
                })
                .when_some(view.icon.filter(|_| view.picture.is_none()), |chip, icon| chip.child(glyph(icon, controls::ICON_SMALL, ink)))
                .when(!view.label.is_empty(), |chip| chip.child(SharedString::from(view.label.clone()))),
            move || name.clone(),
        );
        pane_view::seen(pane_view::with_head(chip, group, kept))
    }
}
