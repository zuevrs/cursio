//! The Plugins page of the settings: small programs that add commands, chips and tabs to Cursio, a card for each, and the
//! way to turn one on (an agent can write a plugin, and Cursio's own commands keep it from turning one on; it runs as you, so the
//! card still says to turn on only what you trust).
//!
//! The page keeps what the window last said of the plugins and asks for nothing itself: a click is a `SettingsEvent::Plugin` that
//! the window turns into a request, and what changes comes back as the next list. Turning a plugin on opens a card that says what
//! that means, and only its `Turn on` sends the request; turning one off is at once.

use super::*;
use crate::plugin_proto::{PluginSettingSummary, PluginStatus, PluginSummary, SettingKind};
use crate::workspace::plugins as plugin_words;
use serde_json::{Number, Value};
use std::time::{Duration, Instant};
use crate::design::{Form, Shaped};

/// What the page, the strip and the one search ask of the window about a plugin.
#[derive(Clone, Debug, PartialEq)]
pub enum PluginDo {
    /// Turn it on: only after the person said yes on the confirmation card.
    Enable(String),
    Disable(String),
    Reload(String),
    ReloadAll,
    Setting { id: String, key: String, value: Value },
    /// Show its log.
    Logs(String),
    /// A chat is opened, with the start of the plugin the agent is to write on its line, not sent.
    New,
    /// Install a plugin from a URL, `owner/repo`, folder, or catalog name.
    Install { source: String, ref_: Option<String> },
    /// Update a plugin to the latest remote revision.
    Update(String),
    /// Restore the newest snapshot of a plugin.
    Rollback(String),
    /// Dismiss the rollback notice on a plugin card.
    DismissRolledBack(String),
    /// Check all installed plugins with a `source.json` against their remotes.
    CheckUpdates,
    /// Take a plugin away for good: only after the person said yes on the card that says what that means.
    Remove(String),
    /// A personal copy of the plugin is made for an agent to change, and a Thread opens with the draft for it on its line, not sent.
    Change(String),
    /// A new look is made from the template for an agent to work on, with the draft for it on the line of a new Thread, not sent.
    Look,
    /// Turn it on, as `Enable` does, for the folder that the card showed: `reviewed` is the `pin` that the list had for the plugin when the card was made (`PluginSummary::pin`), and the host turns it on only while its
    /// folder is still that one. A card that was made from a list that has no pin (an older server's) sends `Enable`.
    EnableReviewed { id: String, reviewed: String },
}

/// How a removal that the person said yes to stands, on the card of its plugin: the card's `Remove` waits while the host takes the plugin away
/// (the list that has no more of it ends that), and the card says why where the plugin stayed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Removal {
    Working,
    Stayed(String),
}

/// How long the card of a plugin waits for the answer to its removal. The server answers within a few seconds, so a card that still waits after this has lost its answer (the
/// connection went away with the request) and says so, as the row of a computer does for `Reconnect now`.
pub(super) const REMOVAL_WITHIN: Duration = Duration::from_secs(30);

/// How long a card that came back after a refusal waits before it takes a press on `Turn on`: the second click of a double click, or a key still held down, was for the card that went and not
/// for this one, which the person has not read yet.
pub(super) const READ_AGAIN_SETTLE: Duration = Duration::from_millis(500);

/// A card that was put up again because the host would not take the yes that was given on it (`plugin_read_again`): whose it is and when it came back.
pub(super) struct Reread {
    pub(super) plugin: String,
    pub(super) at: Instant,
}

/// What the Plugins page remembers between frames.
#[derive(Default)]
pub(super) struct PluginsPage {
    /// What the window last said of the plugins on this Mac.
    pub(super) list: Vec<PluginSummary>,
    /// Whether the server of this Mac hosts plugins at all: an older one is not asked, and the page says what to do about it.
    pub(super) known: bool,
    /// The plugins whose cards are open, with their settings.
    pub(super) open: HashSet<String>,
    /// The plugin that the person is being asked about: the card that says what turning it on means is up.
    pub(super) asking: Option<String>,
    /// What the card of `asking` showed when it opened (`plugins_review::Facts`): a list that says other words of that plugin puts the card away, so that a yes is for what was shown.
    pub(super) asked: Option<plugins_review::Facts>,
    /// The `pin` that the list had for `asking` when its card was made (`PluginSummary::pin`): the yes on the card is for the folder that it names, and it goes to the host with the yes (`PluginDo::EnableReviewed`), which
    /// turns the plugin on only while its folder is that one. A list that gives the plugin another pin does not change it, for the card has not been read again: the yes is refused and the card comes back
    /// (`plugin_read_again`). None where the list has no pin to give (an older server's), and a yes is then held as it always was.
    pub(super) asked_pin: Option<String>,
    /// The plugin whose card was put up again because the host would not take a yes on it: the plugin was written again after the card was read (`plugin_read_again`). That card says so, in the
    /// same place for the same plugin, and no other card does; a card that a person opens is a new review and never carries it.
    pub(super) changed: Option<Reread>,
    /// The plugin that the person is being asked about taking away: the card that says what that deletes is up (never together with `asking`).
    pub(super) removing: Option<String>,
    /// The removals that were confirmed and have not ended, or ended with the plugin staying, by plugin: its card says so where `Remove` is.
    pub(super) removals: HashMap<String, Removal>,
    /// The time given to each removal that waits (`REMOVAL_WITHIN`): a press that is made again takes the place of the one before it, which then never ends it.
    pub(super) removal_waits: HashMap<String, gpui_kit::Task<()>>,
    /// The fields of the settings that are text, by plugin and key: what is typed is sent with Enter.
    pub(super) fields: HashMap<(String, String), Entity<Field>>,
    /// The plugins that have a log to show, as of the last list: a card offers Logs for a plugin that is off only when it has one.
    pub(super) logged: HashSet<String>,
    /// The text field in `Get plugins` (`plugins-install-field`).
    pub(super) install_field: Option<Entity<Field>>,
    /// Whether `install_field` should be cleared on the next prepare pass after a completed install.
    pub(super) clear_install_field: bool,
    /// Latest progress or error from `Install`, `Update`, `Rollback`, or `Check for updates`.
    pub(super) progress: Option<crate::workspace::plugins::PluginProgressState>,
    /// Whether configured `[plugins] catalogs` have been loaded into `catalog_entries`.
    pub(super) catalogs_loaded: bool,
    /// Entries loaded from configured `[plugins] catalogs`.
    pub(super) catalog_entries: Vec<crate::plugin_install::CatalogEntry>,
    /// The read of the catalogs while it is on: it waits on a network (git clones a catalog that was never read and fetches one that is old), so it is not made on the window's thread.
    pub(super) catalogs_task: Option<gpui_kit::Task<()>>,
}

/// Below this width of the window the page stacks: the lead has a full-width line of its own with its buttons under it, and what a
/// card or a setting does goes under its words and not beside them. At 420 points the lead was left about 90 points beside its two
/// buttons (seven lines), and a card's description wrapped to "Stops the / moment it" beside Reload, Logs and the switch.
/// It is kept because it is reached: the width is read in design points (`scale::viewport`), and the window of the Settings is 560 real points wide at the least (`MIN_WIDTH`), which at a scale of 115 per cent or more is under 500 design points.
pub(crate) const STACK_BELOW: f32 = 500.0;

/// Whether the page stacks in a window this wide (in points).
pub(crate) fn stacked(width: f32) -> bool {
    width < STACK_BELOW
}

/// The step of a number setting: a whole one unless its default is not whole.
fn step_of(setting: &PluginSettingSummary) -> f64 {
    match setting.default.as_f64() {
        Some(default) if default.fract() != 0.0 => 0.1,
        _ => 1.0,
    }
}

/// A number setting moved one step (down or up), kept between its least and its most; none where it cannot move that way.
pub(crate) fn stepped(setting: &PluginSettingSummary, up: bool) -> Option<f64> {
    let now = setting.value.as_f64().or_else(|| setting.default.as_f64())?;
    let step = step_of(setting);
    let next = if up { now + step } else { now - step };
    let next = (next * 1000.0).round() / 1000.0;
    let next = next.max(setting.min.unwrap_or(f64::MIN)).min(setting.max.unwrap_or(f64::MAX));
    ((next - now).abs() > 1e-9).then_some(next)
}

/// A number as a JSON value: a whole number as an integer, so that `[plugin.id]` keeps `3` and not `3.0`.
pub(crate) fn number_value(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        Value::Number(Number::from(number as i64))
    } else {
        Number::from_f64(number).map_or(Value::Null, Value::Number)
    }
}

/// How a setting's value is shown on its control.
fn shown_number(value: &Value) -> String {
    match value.as_f64() {
        Some(number) if number.fract() == 0.0 => format!("{}", number as i64),
        Some(number) => format!("{number:.1}"),
        None => value.to_string(),
    }
}

/// The fold behind the page's other rows: `settings-advanced-plugins`.
pub(super) const MORE_ID: &str = "plugins";

/// What the page says of itself, in its lead line: these are Cursio's own plugins, which are not the ones that an agent installs for itself (those
/// are listed in Customize, under Plugins).
pub(super) const LEAD: &str =
    tr_const!("Small programs that add commands, chips and tabs. Plugins of your agents are in Customize.");

/// What a plugin declares, as the lines that stand under its name in the card that turns it on and in the card of a plugin that comes with Cursio, which asks nothing: the words that are only
/// declared, and the places of the window that it may fill, each with quieter words that say whether Cursio keeps it. A line is there only where the plugin declares something for it; `ids` are
/// the names that a script clicks or reads them by.
pub(super) fn declared_lines(theme: Theme, plugin: &PluginSummary, ids: [String; 5]) -> Vec<AnyElement> {
    let [declares_id, places_id, files_id, messages_id, blocks_id] = ids;
    // The name of the line of `actions` is the first one's with its word changed (`plugin-declares-ID`, `plugin-confirm-declares`): a script reads the same names that the two cards had before it.
    let actions_id = declares_id.replacen("declares", "actions", 1);
    let mut lines = Vec::new();
    let unkept = crate::plugin_host::needs::not_enforced(&plugin.capabilities);
    if !unkept.is_empty() {
        // What it says it uses, and in quieter words that nothing of it is checked.
        lines.push(
            named(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(SharedString::from(tr_f!("Declares: {}", unkept.join(", "))))
                    .child(div().text_color(theme.text_faint).child(SharedString::from(tr!(crate::plugin_host::needs::NOT_ENFORCED)))),
                move || declares_id,
            )
            .into_any_element(),
        );
    }
    if crate::plugin_host::needs::declares_places(&plugin.capabilities) {
        // The one word that Cursio keeps (b2702): the places it may fill, said from the table that the host checks, and in quieter words that this one is enforced.
        let places = plugins_review::Holds::of(plugin).places().into_iter().map(|what| tr!(what)).collect::<Vec<_>>().join(", ");
        // The words of four places are wider than the card: a text that is a flex item measures its whole length as its least width, so without `min_w_0` it runs past the card's edge and the last places are cut off.
        lines.push(
            named(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(div().min_w_0().child(SharedString::from(format!("{}: {places}", tr!("Places")))))
                    .child(div().text_color(theme.text_faint).child(SharedString::from(tr!(crate::plugin_host::needs::ENFORCED)))),
                move || places_id,
            )
            .into_any_element(),
        );
    }
    if crate::plugin_host::needs::declares_files(&plugin.capabilities) {
        // The other word that Cursio keeps: what a viewer of the plugin is given of a file that the person opens with it, from the bound that the grant holds (`viewer_grant`).
        let files = tr_f!("the text of a file that you open with it, up to {size} KiB of it, to read and nothing else", size = crate::plugin_host::viewer_grant::MAX_BYTES / 1024);
        lines.push(
            named(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(div().min_w_0().child(SharedString::from(format!("{}: {files}", tr!("Files")))))
                    .child(div().text_color(theme.text_faint).child(SharedString::from(tr!(crate::plugin_host::needs::ENFORCED)))),
                move || files_id,
            )
            .into_any_element(),
        );
    }
    if crate::plugin_host::needs::declares_messages(&plugin.capabilities) {
        // The other word that Cursio keeps: what the plugin may draw. It draws nothing until a person turns the switch of its card on.
        lines.push(
            named(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(div().min_w_0().child(SharedString::from(format!("{}: {}", tr!("Messages"), tr!(crate::plugin_host::messages::WHAT)))))
                    .child(div().text_color(theme.text_faint).child(SharedString::from(tr!(crate::plugin_host::needs::ENFORCED)))),
                move || messages_id,
            )
            .into_any_element(),
        );
    }
    if crate::plugin_host::blocks::declares(&plugin.capabilities) && !plugin.blocks.is_empty() {
        // The second word that Cursio keeps: the languages of the blocks of an answer that the plugin's code draws, as it named them.
        let langs = plugin.blocks.iter().map(|spec| spec.lang.as_str()).collect::<Vec<_>>().join(", ");
        lines.push(
            named(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(div().min_w_0().child(SharedString::from(format!("{}: {langs}", tr!("Blocks")))))
                    .child(div().text_color(theme.text_faint).child(SharedString::from(tr!(crate::plugin_host::needs::ENFORCED)))),
                move || blocks_id,
            )
            .into_any_element(),
        );
    }
    if crate::plugin_host::needs::declares_actions(&plugin.capabilities) {
        // The other word that Cursio keeps: the lines that the plugin adds to the menus of a message and of the draft, the only words it is given, and that what it makes is shown first.
        lines.push(
            named(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(div().min_w_0().child(SharedString::from(format!("{}: {}", tr!("Actions"), tr!(crate::plugin_host::actions::WHAT)))))
                    .child(div().text_color(theme.text_faint).child(SharedString::from(tr!(crate::plugin_host::needs::ENFORCED)))),
                move || actions_id,
            )
            .into_any_element(),
        );
    }
    lines
}

/// The line for a plugin that names no word to declare (`declared_lines` has nothing for it): that it says it uses nothing, or that its manifest has no list at all, with quieter words that say what that is worth. A plugin
/// whose manifest cannot be read has no such line: there is no list to speak of. `id` is the name that a script clicks or reads it by.
pub(super) fn access_line(theme: Theme, plugin: &PluginSummary, id: String) -> Option<AnyElement> {
    if matches!(plugin.status, PluginStatus::Invalid(_)) {
        return None;
    }
    let access = plugins_review::Access::of(plugin);
    let (line, aside) = (access.bare()?, access.aside()?);
    Some(
        named(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(div().min_w_0().child(SharedString::from(line)))
                .child(div().text_color(theme.text_faint).child(SharedString::from(aside))),
            move || id,
        )
        .into_any_element(),
    )
}

impl SettingsView {
    /// The window says what the plugins are (and whether the server hosts them at all).
    pub fn set_plugins(&mut self, list: Vec<PluginSummary>, known: bool, cx: &mut Context<Self>) {
        // A card that asks about a plugin that is running now, or is gone, has nothing to ask.
        if let Some(asking) = &self.plugins.asking
            && !list.iter().any(|plugin| &plugin.id == asking && !matches!(plugin.status, PluginStatus::Running | PluginStatus::Building))
        {
            self.plugins.asking = None;
        }
        // A card whose plugin now says other words (a new version, another list of what it uses, a place that was not recorded before) was read for the old ones: it is put away, and the next look is at the new.
        if let Some(asking) = &self.plugins.asking
            && let Some(shown) = &self.plugins.asked
            && list.iter().find(|plugin| &plugin.id == asking).is_some_and(|plugin| &plugins_review::Facts::of(plugin) != shown)
        {
            self.plugins.asking = None;
        }
        if self.plugins.asking.is_none() {
            self.plugins.asked = None;
            self.plugins.asked_pin = None;
            self.plugins.changed = None;
        }
        // A card that asks about taking a plugin away has nothing to ask once the plugin is gone from the list.
        if let Some(removing) = &self.plugins.removing
            && !list.iter().any(|plugin| &plugin.id == removing)
        {
            self.plugins.removing = None;
        }
        self.plugins.open.retain(|id| list.iter().any(|plugin| &plugin.id == id));
        // A removal is over for a plugin that is not in the list any more.
        self.plugins.removals.retain(|id, _| list.iter().any(|plugin| &plugin.id == id));
        self.plugins.removal_waits.retain(|id, _| self.plugins.removals.contains_key(id));
        // The same file that Logs shows (`Workspace::show_plugin_log`): a stat for each plugin when the list is another, not for each frame.
        let data = crate::config::data_dir();
        self.plugins.logged =
            list.iter().filter(|plugin| crate::plugin_host::plugin_log_path(&data, &plugin.id).is_file()).map(|plugin| plugin.id.clone()).collect();
        self.plugins.list = list;
        self.plugins.known = known;
        // The Diagnostics page tells each plugin as `cursio plugin doctor` does, from this same list.
        self.diagnostics_plugins_changed();
        cx.notify();
    }

    /// Whether the page is stacked in this window (see `STACK_BELOW`).
    pub(super) fn plugins_stacked(window: &Window) -> bool {
        stacked(f32::from(crate::scale::viewport(window).width))
    }

    /// The page of the plugins.
    pub fn show_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Plugins, window, cx);
        cx.notify();
    }

    /// The page of the plugins with the card that asks whether to turn `id` on open: where a scene of a copy that is not on leads, and the one way to run what an agent wrote.
    pub fn show_review(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Plugins, window, cx);
        self.plugin_flip(id, true, cx);
        cx.notify();
    }

    pub(super) fn plugin_do(&mut self, what: PluginDo, cx: &mut Context<Self>) {
        cx.emit(SettingsEvent::Plugin(what));
    }

    /// The switch of a card was flipped: off is at once, and on asks first.
    pub(super) fn plugin_flip(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        // A plugin that this Cursio will not turn on says why on its card and asks nothing: the host would refuse the turn-on anyway.
        if on && self.plugins.list.iter().any(|plugin| plugin.id == id && plugin.cannot_turn_on.is_some()) {
            return;
        }
        // A plugin that comes with Cursio is turned on at once: it is part of what was installed, and its card says what it declares.
        if on && self.plugins.list.iter().any(|plugin| plugin.id == id && plugin.included) {
            self.plugins.asking = None;
            self.plugins.changed = None;
            self.plugin_do(PluginDo::Enable(id.to_string()), cx);
        } else if on {
            // The card that is up for this plugin already keeps what it says; any other is a new review.
            if self.plugins.asking.as_deref() != Some(id) {
                self.plugins.changed = None;
            }
            let shown = self.plugins.list.iter().find(|plugin| plugin.id == id);
            self.plugins.asked = shown.map(plugins_review::Facts::of);
            self.plugins.asked_pin = shown.and_then(|plugin| plugin.pin.clone());
            self.plugins.asking = Some(id.to_string());
            self.plugins.removing = None;
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            cx.notify();
        } else {
            self.plugins.asking = None;
            self.plugins.asked = None;
            self.plugins.asked_pin = None;
            self.plugins.changed = None;
            self.plugin_do(PluginDo::Disable(id.to_string()), cx);
        }
    }

    /// The host did not take the yes that was given on the card of `id`: the plugin was written again after the card was read, so nothing was turned on, approved or started. The card is put up again,
    /// read from the list as it stands now, with the words that say it was changed (as the card that hands a message over does, `handover_card.rs`), so that the next yes is for what is shown.
    /// Where there is no card to put up (the plugin is gone, is on already, or is one that this Cursio will not turn on) its row says what is so, and a card that is open for another plugin
    /// or for a removal is left as it is: no card takes the place of one that a person is reading.
    pub fn plugin_read_again(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(plugin) = self.plugins.list.iter().find(|plugin| plugin.id == id) else { return };
        let turns_on = matches!(plugin.status, PluginStatus::Off | PluginStatus::NeedsApproval | PluginStatus::Failed(_));
        if !turns_on || plugin.included || plugin.cannot_turn_on.is_some() || self.plugins.removing.is_some() {
            return;
        }
        if self.plugins.asking.as_deref().is_some_and(|open| open != id) {
            return;
        }
        self.plugins.asked = Some(plugins_review::Facts::of(plugin));
        self.plugins.asked_pin = plugin.pin.clone();
        self.plugins.asking = Some(id.to_string());
        self.plugins.changed = Some(Reread { plugin: id.to_string(), at: crate::widgets::now() });
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// `Turn on` on the card: the only way a plugin is turned on from here.
    fn plugin_confirm(&mut self, cx: &mut Context<Self>) {
        // A card that has only just come back is not read yet: a press that follows the one that was refused is not a yes on it.
        let now = crate::widgets::now();
        let asking = self.plugins.asking.as_deref();
        if self.plugins.changed.as_ref().is_some_and(|again| asking == Some(again.plugin.as_str()) && now.saturating_duration_since(again.at) < READ_AGAIN_SETTLE) {
            return;
        }
        self.plugins.asked = None;
        self.plugins.changed = None;
        let reviewed = self.plugins.asked_pin.take();
        if let Some(id) = self.plugins.asking.take() {
            // The yes is for the folder that the card was made from: the host turns the plugin on only while its folder is that one, and the card comes back for one that was written again since.
            self.plugin_do(
                match reviewed {
                    Some(reviewed) => PluginDo::EnableReviewed { id, reviewed },
                    None => PluginDo::Enable(id),
                },
                cx,
            );
        }
        cx.notify();
    }

    fn plugin_cancel(&mut self, cx: &mut Context<Self>) {
        self.plugins.asking = None;
        self.plugins.asked = None;
        self.plugins.asked_pin = None;
        self.plugins.changed = None;
        cx.notify();
    }

    /// `Remove` on a card: it only asks. The card that says what is deleted opens at the top, and the one that asks to turn a plugin on closes.
    pub(super) fn plugin_ask_remove(&mut self, id: &str, cx: &mut Context<Self>) {
        // A removal that is under way is not asked for again; one that stayed starts clean, with its old words gone.
        if self.plugins.removals.get(id) == Some(&Removal::Working) {
            return;
        }
        self.plugins.removals.remove(id);
        self.plugins.removing = Some(id.to_string());
        self.plugins.asking = None;
        self.plugins.changed = None;
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// `Remove` on the card that asks: the only way a plugin is taken away from here.
    fn plugin_remove_confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.plugins.removing.take() {
            // The card that asked goes; the card of the plugin waits, and says how it ended.
            self.plugins.removals.insert(id.clone(), Removal::Working);
            let waiting = id.clone();
            let wait = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(REMOVAL_WITHIN).await;
                let _ = this.update(cx, |this, cx| {
                    if this.plugins.removals.get(&waiting) == Some(&Removal::Working) {
                        let said = plugin_words::removal_stayed(tr!("The server did not answer."));
                        this.plugins.removals.insert(waiting, Removal::Stayed(said));
                        cx.notify();
                    }
                });
            });
            self.plugins.removal_waits.insert(id.clone(), wait);
            self.plugin_do(PluginDo::Remove(id), cx);
        }
        cx.notify();
    }

    fn plugin_remove_cancel(&mut self, cx: &mut Context<Self>) {
        self.plugins.removing = None;
        cx.notify();
    }

    pub(super) fn plugin_toggle_card(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.plugins.open.remove(id) {
            self.plugins.open.insert(id.to_string());
        }
        cx.notify();
    }

    /// The fields of the text settings, made before the page is laid out (a page is laid out from `&self`, and a field needs the
    /// window): each is set to what the host says the value is when it is made, and left alone after, for what is typed in it.
    pub(super) fn plugins_prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != Page::Plugins {
            return;
        }
        let theme = self.theme;
        let wanted: Vec<(String, String, String)> = self
            .plugins
            .list
            .iter()
            .flat_map(|plugin| {
                plugin
                    .settings
                    .iter()
                    .filter(|setting| setting.kind == SettingKind::Text)
                    .map(move |setting| (plugin.id.clone(), setting.key.clone(), setting.value.as_str().unwrap_or_default().to_string()))
            })
            .collect();
        for (id, key, shown) in wanted {
            if self.plugins.fields.contains_key(&(id.clone(), key.clone())) {
                continue;
            }
            let field = cx.new(|cx| Field::new(tr!("Type, then press Enter"), theme, 13.0, window, cx));
            field.update(cx, |field, cx| field.preset(&shown, window, cx));
            self.plugins.fields.insert((id, key), field);
        }
        self.plugins_get_prepare(window, cx);
    }

    /// What the page says, for tests and scripts.
    pub(super) fn plugins_describe(&self, cx: &gpui_kit::App) -> String {
        if self.page != Page::Plugins {
            return String::new();
        }
        let mut out = format!("  plugins: {}\n", if self.plugins.known { "hosted" } else { "not hosted by this server" });
        for plugin in &self.plugins.list {
            let (words, _) = plugin_words::standing(&plugin.status);
            out.push_str(&format!(
                "  plugin {}: {words}{}{}\n",
                plugin.id,
                if self.plugins.open.contains(&plugin.id) { " (open)" } else { "" },
                plugin.settings.iter().map(|setting| format!(" [{}={}]", setting.key, setting.value)).collect::<String>(),
            ));
            // What the card draws, so that a script can say that a plugin that is off has no Reload and a failure is said once.
            let (reload, logs) = plugin_words::offers(&plugin.status, self.plugins.logged.contains(&plugin.id));
            out.push_str(&format!(
                "  plugin {} card: pill {:?}, reason {:?}, buttons {}\n",
                plugin.id,
                plugin_words::card_says(&plugin.status).map_or("none".to_string(), |(words, _)| words),
                plugin_words::failure_line(&plugin.status).unwrap_or_else(|| "none".to_string()),
                match (reload, logs) {
                    (true, true) => "reload logs",
                    (true, false) => "reload",
                    (false, true) => "logs",
                    (false, false) => "none",
                },
            ));
            if let Some(words) = &plugin.cannot_turn_on {
                out.push_str(&format!("  plugin {} cannot turn on: {words}\n", plugin.id));
            }
            match self.plugins.removals.get(&plugin.id) {
                Some(Removal::Working) => out.push_str(&format!("  plugin {} removal: working\n", plugin.id)),
                Some(Removal::Stayed(why)) => out.push_str(&format!("  plugin {} removal: stayed, {why}\n", plugin.id)),
                None => {}
            }
            // What a plugin that comes with Cursio shows in place of the card that asks: the word.
            if plugin.included {
                out.push_str(&format!("  plugin {} included: yes, enabled {}\n", plugin.id, if plugin.enabled { "yes" } else { "no" }));
            }
            // What every plugin says under its name, before it is turned on or after: what it declares, and that no record says where it came from.
            let unkept = crate::plugin_host::needs::not_enforced(&plugin.capabilities);
            if !unkept.is_empty() {
                out.push_str(&format!("  plugin {} declares: {} ({})\n", plugin.id, unkept.join(", "), crate::plugin_host::needs::NOT_ENFORCED));
            }
            if crate::plugin_host::needs::declares_places(&plugin.capabilities) {
                out.push_str(&format!("  plugin {} places: {} ({})\n", plugin.id, plugins_review::Holds::of(plugin).places().join(", "), crate::plugin_host::needs::ENFORCED));
            }
            if crate::plugin_host::needs::declares_files(&plugin.capabilities) {
                out.push_str(&format!("  plugin {} files: {} ({})\n", plugin.id, crate::plugin_host::needs::files_words(), crate::plugin_host::needs::ENFORCED));
            }
            if crate::plugin_host::needs::declares_messages(&plugin.capabilities) {
                out.push_str(&format!("  plugin {} messages: {} ({})\n", plugin.id, crate::plugin_host::messages::WHAT, crate::plugin_host::needs::ENFORCED));
            }
            if crate::plugin_host::blocks::declares(&plugin.capabilities) && !plugin.blocks.is_empty() {
                out.push_str(&format!("  plugin {} blocks: {} ({})\n", plugin.id, plugin.blocks.iter().map(|spec| spec.lang.as_str()).collect::<Vec<_>>().join(", "), crate::plugin_host::needs::ENFORCED));
            }
            if crate::plugin_host::needs::declares_actions(&plugin.capabilities) {
                out.push_str(&format!("  plugin {} actions: {} ({})\n", plugin.id, crate::plugin_host::actions::WHAT, crate::plugin_host::needs::ENFORCED));
            }
            if !matches!(plugin.status, PluginStatus::Invalid(_)) {
                let access = plugins_review::Access::of(plugin);
                if let (Some(line), Some(aside)) = (access.bare(), access.aside()) {
                    out.push_str(&format!("  plugin {} access: {line} ({aside})\n", plugin.id));
                }
            }
            if plugins_review::Origin::of(plugin) == plugins_review::Origin::NotRecorded {
                out.push_str(&format!("  plugin {} origin: not recorded\n", plugin.id));
            }
            if plugins_review::needs_review(plugin) {
                out.push_str(&format!("  plugin {} waits: review access\n", plugin.id));
            }
        }
        if let Some(asking) = &self.plugins.asking {
            out.push_str(&format!("  plugins asking: turn on {asking}\n"));
            if self.plugins.changed.as_ref().is_some_and(|again| &again.plugin == asking) {
                out.push_str("  plugins asking reread: it was changed since you looked at it, and this is how it is now\n");
            }
            // The two dim lines of the card, where the plugin has the data for them (`plugin_confirmation`).
            if let Some(plugin) = self.plugins.list.iter().find(|plugin| &plugin.id == asking) {
                // Where the code of the plugin runs, as a word that a script reads and not the card's sentence: Luau code runs in the window (b2707), scenes have no code to run, and a program's card says what it always did.
                if let Some(runs) = plugins_review::Holds::of(plugin).runs() {
                    out.push_str(&format!("  plugins asking runs: {runs}\n"));
                }
                if let Some(words) = &plugin.build_words {
                    out.push_str(&format!("  plugins asking build: {words}\n"));
                }
                if !plugin.version.trim().is_empty() {
                    out.push_str(&format!("  plugins asking version: {}\n", plugin.version.trim()));
                }
                let origin = plugins_review::Origin::of(plugin);
                if let Some(words) = origin.recorded() {
                    out.push_str(&format!("  plugins asking from: {words}\n"));
                }
                if origin == plugins_review::Origin::NotRecorded {
                    out.push_str("  plugins asking origin: not recorded\n");
                }
                let unkept = crate::plugin_host::needs::not_enforced(&plugin.capabilities);
                if !unkept.is_empty() {
                    out.push_str(&format!("  plugins asking declares: {} ({})\n", unkept.join(", "), crate::plugin_host::needs::NOT_ENFORCED));
                }
                let access = plugins_review::Access::of(plugin);
                if let (Some(line), Some(aside)) = (access.bare(), access.aside()) {
                    out.push_str(&format!("  plugins asking access: {line} ({aside})\n"));
                }
                if crate::plugin_host::needs::declares_places(&plugin.capabilities) {
                    out.push_str(&format!("  plugins asking places: {} ({})\n", plugins_review::Holds::of(plugin).places().join(", "), crate::plugin_host::needs::ENFORCED));
                }
                if crate::plugin_host::needs::declares_files(&plugin.capabilities) {
                    out.push_str(&format!("  plugins asking files: {} ({})\n", crate::plugin_host::needs::files_words(), crate::plugin_host::needs::ENFORCED));
                }
                if crate::plugin_host::needs::declares_messages(&plugin.capabilities) {
                    out.push_str(&format!("  plugins asking messages: {} ({})\n", crate::plugin_host::messages::WHAT, crate::plugin_host::needs::ENFORCED));
                }
                if crate::plugin_host::blocks::declares(&plugin.capabilities) && !plugin.blocks.is_empty() {
                    out.push_str(&format!("  plugins asking blocks: {} ({})\n", plugin.blocks.iter().map(|spec| spec.lang.as_str()).collect::<Vec<_>>().join(", "), crate::plugin_host::needs::ENFORCED));
                }
                if crate::plugin_host::needs::declares_actions(&plugin.capabilities) {
                    out.push_str(&format!("  plugins asking actions: {} ({})\n", crate::plugin_host::actions::WHAT, crate::plugin_host::needs::ENFORCED));
                }
                if plugin.checks_turns {
                    out.push_str(&format!("  plugins asking checks: {}\n", crate::turn_check::CHECKS_TURNS_LINE));
                }
            }
        }
        if let Some(removing) = &self.plugins.removing {
            out.push_str(&format!("  plugins asking: remove {removing}\n"));
            if let Some(plugin) = self.plugins.list.iter().find(|plugin| &plugin.id == removing) {
                out.push_str(&format!("  plugins asking says: {}\n", plugin_words::removal_says(plugin)));
            }
        }
        out.push_str(&self.plugins_get_describe(cx));
        out
    }

    // ---- what is drawn -------------------------------------------------------------------------

    /// The line that opens the page's body. The head has said its first sentence already under the title (`page_leads`), so the body goes on from there and does not say it again (his A1163d, "the same thing
    /// twice"); where the head does not say it (a window too low for it) the body says the whole line.
    pub(super) fn plugins_lead_line(&self) -> &'static str {
        let line = tr!(LEAD);
        if self.lead_shown.get() { page_leads::after_lead(Page::Plugins, line) } else { line }
    }

    pub(super) fn plugins_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        if !self.plugins.known {
            items.push(Item::Block {
                label: tr!("Plugins"),
                #[cfg(test)]
                words: "plugins plugin small programs commands chips tabs extensions older server app quit end sessions",
                body: self.lead(self.plugins_lead_line()).into_any_element(),
            });
            items.push(Item::Trouble(SharedString::from(tr!(plugin_words::OLDER_SERVER))));
            return items;
        }
        // The head has said what a plugin is. Where it does not (a window too low for it) the body says it, and where the plugins of the agents are is a row of the card that adds one.
        let agents = page_leads::after_lead(Page::Plugins, tr!(LEAD));
        if let Some(first) = self.plugins_lead_line().strip_suffix(agents).map(str::trim_end).filter(|first| !first.is_empty()) {
            items.push(Item::About(first));
        }
        if let Some(asking) = self.plugins.asking.clone()
            && let Some(plugin) = self.plugins.list.iter().find(|plugin| plugin.id == asking).cloned()
        {
            items.push(Item::Block {
                label: tr!("Turn on a plugin"),
                #[cfg(test)]
                words: "plugins turn on enable trust approve code runs account",
                body: self.plugin_confirmation(&plugin, cx).into_any_element(),
            });
        }
        if let Some(removing) = self.plugins.removing.clone()
            && let Some(plugin) = self.plugins.list.iter().find(|plugin| plugin.id == removing).cloned()
        {
            items.push(Item::Block {
                label: tr!("Remove a plugin"),
                #[cfg(test)]
                words: "plugins remove delete uninstall take away folder approval settings data",
                body: self.plugin_removal(&plugin, cx).into_any_element(),
            });
        }
        if self.plugins.list.is_empty() {
            items.push(Item::Block {
                label: tr!("No plugins yet"),
                #[cfg(test)]
                words: "plugins none empty folder config cursio plugins new",
                body: self.plugins_empty().into_any_element(),
            });
        } else {
            items.push(self.plugins_installed(window, cx));
        }
        items.extend(self.plugins_add_items(window, cx));
        items.extend(self.plugins_catalogue(cx));
        let more = self.plugins_more_rows(cx);
        items.push(self.calm_more(calm::MoreFold { id: MORE_ID }, more, cx));
        items
    }

    /// What the page says when there is no plugin: where they live. That an agent can write one is the lead's line, a line above, so the state does not say it again (his A1163d, "the same thing twice"). It is the empty state of every other
    /// list (`controls::state_block`), and the button that makes one is the head's, a line above it, so the state has none of its own.
    fn plugins_empty(&self) -> controls::StateBlock {
        controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No plugins yet"), &self.theme)
            .hint(tr!("Plugins live in ~/.config/cursio/plugins"))
            .named("state-plugins-empty")
    }

    /// The frame of the cards that ask before a plugin is turned on or taken away: its edge, its fill, and the question as its title.
    fn ask_card(&self, title: String) -> Div {
        let theme = self.theme;
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(controls::LG))
            .shaped(Form::Card)
            .border_1()
            // accent: owed — the edge of the plugin card that is open (B6)
            .border_color(theme.accent.opacity(0.65))
            .bg(design::fill(&theme, Tone::Raised))
            .child(div().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(title)))
    }

    /// The card that says what taking a plugin away means: only its `Remove` does it.
    fn plugin_removal(&self, plugin: &PluginSummary, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let name = plugin_words::shown_name(plugin).to_string();
        let cancel = named(
            widgets::button("plugin-remove-cancel", tr!("Cancel"), Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_remove_cancel(cx))),
            || "plugin-remove-cancel".to_string(),
        );
        let remove = named(
            widgets::button("plugin-remove-confirm", tr!("Remove"), Kind::Primary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_remove_confirm(cx))),
            || "plugin-remove-confirm".to_string(),
        );
        self.ask_card(tr_f!("Remove \u{201c}{name}\u{201d}?", name = name))
            .child(div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(plugin_words::removal_says(plugin))))
            .child(div().flex().items_center().justify_end().gap(px(controls::SM)).child(cancel).child(remove))
    }

    /// The card that says what turning a plugin on means: only its `Turn on` does it.
    fn plugin_confirmation(&self, plugin: &PluginSummary, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let name = plugin_words::shown_name(plugin).to_string();
        let cancel = named(
            widgets::button("plugin-cancel", tr!("Cancel"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_cancel(cx))),
            || "plugin-cancel".to_string(),
        );
        let turn_on = named(
            widgets::button("plugin-confirm", tr!("Turn on"), Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_confirm(cx))),
            || "plugin-confirm".to_string(),
        );
        let changed = matches!(plugin.status, PluginStatus::NeedsApproval);
        // What it holds that runs: the card says which of the three it is, and only code gets the warning that code carries (`plugins_review::Holds`).
        let holds = plugins_review::Holds::of(plugin);
        let origin = plugins_review::Origin::of(plugin);
        // The card that came back after a refusal says that what it shows is what the plugin is now (the card that hands a message over says the same, in the same words).
        let reread = self.plugins.changed.as_ref().is_some_and(|again| again.plugin == plugin.id);
        self.ask_card(tr_f!("Turn on \u{201c}{name}\u{201d}?", name = name))
            .when(reread, |card| {
                card.child(named(
                    div().text_size(px(12.5)).text_color(theme.warn).child(SharedString::from(tr!("It was changed since you looked at it: this is how it is now"))),
                    || "plugin-confirm-reread".to_string(),
                ))
            })
            .when(changed, |card| card.child(div().text_size(px(12.5)).text_color(theme.warn).child(holds.changed())))
            // What it does, in its own words: the row that was pressed says where it came from and what it uses, and this says what for.
            .when(!plugin.description.trim().is_empty(), |card| {
                card.child(named(
                    div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(plugin_words::cut(plugin.description.trim(), 240))),
                    || "plugin-confirm-about".to_string(),
                ))
            })
            .when(holds == plugins_review::Holds::Program, |card| {
                card.child(named(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.0))
                        .text_color(theme.text)
                        .child(SharedString::from(tr_f!(
                            "This plugin runs its own code on {}, with your user account\u{2019}s access, whenever Cursio is open. Turn on only plugins that you wrote or that you trust.",
                            crate::this_computer::in_a_sentence()
                        ))),
                    || "plugin-confirm-runs".to_string(),
                ))
            })
            // Scenes with no code are only data that the window reads: the card says that nothing of the plugin runs, and not that code does.
            .when(holds == plugins_review::Holds::Nothing, |card| {
                card.child(named(
                    div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(tr!(
                        "This plugin is data only: scenes that the window draws itself. It has no code and starts no program."
                    ))),
                    || "plugin-confirm-data".to_string(),
                ))
            })
            // Luau code has no program: it runs inside the window itself, and the card says that instead of where a program runs (b2707).
            .when(holds == plugins_review::Holds::Luau, |card| {
                card.child(named(
                    div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(tr!(
                        "This plugin is Luau code. It runs inside the Cursio window, with no program of its own, whenever Cursio is open. Turn on only plugins that you wrote or that you trust."
                    ))),
                    || "plugin-confirm-luau".to_string(),
                ))
            })
            // What it is and what it asks, before a yes: the version, where it came from (or that no record says), how turning it on builds it and what it declares (a list that says nothing, or no list, is
            // said as it is), each as the plugin or the record of its install says it and never as something that Cursio checked (`plugins_review`).
            .child({
                let line = |id: &'static str, label: &str, words: &str| named(div().child(SharedString::from(format!("{label}: {words}"))), move || id.to_string());
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(theme.text_dim)
                    .when(!plugin.version.trim().is_empty(), |lines| lines.child(line("plugin-confirm-version", tr!("Version"), plugin.version.trim())))
                    .when_some(origin.recorded(), |lines, words| lines.child(line("plugin-confirm-from", tr!("From"), words)))
                    .when(origin == plugins_review::Origin::NotRecorded, |lines| lines.child(line("plugin-confirm-unrecorded", tr!("From"), tr!("not recorded"))))
                    .when_some(plugin.build_words.as_deref(), |lines, words| lines.child(line("plugin-confirm-build", tr!("Build"), words)))
                    .children(declared_lines(theme, plugin, ["plugin-confirm-declares".to_string(), "plugin-confirm-places".to_string(), "plugin-confirm-files".to_string(), "plugin-confirm-messages".to_string(), "plugin-confirm-blocks".to_string()]))
                    .children(access_line(theme, plugin, "plugin-confirm-access".to_string()))
                    // A plugin that checks the end of a turn says what that lets it do and what it never does (b1508): it may hold Done with a reason, and allows nothing.
                    .when(plugin.checks_turns, |lines| lines.child(named(div().child(crate::turn_check::CHECKS_TURNS_LINE), || "plugin-confirm-checks".to_string())))
            })
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(theme.text_dim)
                    .child(tr!("An agent can write a plugin, but Cursio\u{2019}s own commands keep it from turning one on.")),
            )
            .child(div().flex().items_center().justify_end().gap(px(controls::SM)).child(cancel).child(turn_on))
    }

    /// One setting of a plugin, as the manifest declares it: a switch, a number that steps between its least and its most, a line of
    /// text, or a choice. What it shows is what the host says the value is: a click asks, and the answer is the next list.
    pub(super) fn plugin_setting(&self, id: &str, setting: &PluginSettingSummary, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let probe_name = format!("plugin-setting-{id}-{}", setting.key);
        let (plugin, key) = (id.to_string(), setting.key.clone());
        let control: AnyElement = match setting.kind {
            SettingKind::Switch => {
                let on = setting.value.as_bool().unwrap_or(false);
                named(
                    div().id(SharedString::from(format!("{probe_name}-box"))).flex().flex_none().child(
                        Switch::new(SharedString::from(format!("{probe_name}-switch"))).checked(on).on_click(cx.listener(
                            move |this, flipped: &bool, _, cx| {
                                this.plugin_do(PluginDo::Setting { id: plugin.clone(), key: key.clone(), value: Value::Bool(*flipped) }, cx)
                            },
                        )),
                    ),
                    {
                        let name = probe_name.clone();
                        move || name
                    },
                )
                .into_any_element()
            }
            SettingKind::Number => {
                let button = |which: usize, icon: &'static str, to: Option<f64>, cx: &mut Context<Self>| {
                    let (plugin, key) = (plugin.clone(), key.clone());
                    let name = format!("{probe_name}-{}", if which == 0 { "down" } else { "up" });
                    named(
                        controls::icon_button(SharedString::from(name.clone()), icon, theme).disabled(to.is_none()).when_some(to, |button, to| {
                            button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.plugin_do(PluginDo::Setting { id: plugin.clone(), key: key.clone(), value: number_value(to) }, cx)
                            }))
                        }),
                        move || name,
                    )
                };
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .child(button(0, assets::MINUS, stepped(setting, false), cx))
                    .child(
                        named(
                            div()
                                .w(px(54.0))
                                .flex()
                                .justify_center()
                                .text_size(px(13.0))
                                .font_weight(crate::theme::medium())
                                .text_color(theme.text)
                                .child(SharedString::from(shown_number(&setting.value))),
                            {
                                let name = probe_name.clone();
                                move || name
                            },
                        ),
                    )
                    .child(button(1, assets::PLUS, stepped(setting, true), cx))
                    .into_any_element()
            }
            SettingKind::Text => {
                let Some(field) = self.plugins.fields.get(&(id.to_string(), setting.key.clone())).cloned() else {
                    return div().into_any_element();
                };
                let state = if field.read(cx).focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
                named(
                    div()
                        .id(SharedString::from(format!("{probe_name}-box")))
                        .w_full()
                        .flex_none()
                        .on_key_down(cx.listener({
                            let (plugin, key, field) = (plugin.clone(), key.clone(), field.clone());
                            move |this, event: &KeyDownEvent, _, cx| {
                                if event.keystroke.key == "enter" {
                                    let text = field.read(cx).text().to_string();
                                    this.plugin_do(PluginDo::Setting { id: plugin.clone(), key: key.clone(), value: Value::String(text) }, cx);
                                    cx.stop_propagation();
                                }
                            }
                        }))
                        .child(controls::field_well(&theme, state).child(field)),
                    {
                        let name = probe_name.clone();
                        move || name
                    },
                )
                .into_any_element()
            }
            SettingKind::Choice => {
                let current = setting.value.as_str().unwrap_or_default().to_string();
                let chosen = setting.choices.iter().position(|choice| *choice == current);
                let values = setting.choices.clone();
                let (keyed, keyed_plugin, keyed_key) = (values.clone(), plugin.clone(), key.clone());
                let theme = self.theme;
                let words = setting
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(ix, choice)| controls::Word { label: SharedString::from(choice.clone()), probe: format!("{probe_name}-{}", probe::slug(choice, || ix.to_string())), tip: None })
                    .collect();
                let this = cx.entity();
                let bar = controls::words_track(SharedString::from(probe_name.clone()), words, chosen, theme, move |ix, _, cx| {
                    if let Some(value) = values.get(ix) {
                        let change = PluginDo::Setting { id: plugin.clone(), key: key.clone(), value: Value::String(value.clone()) };
                        this.update(cx, |this, cx| this.plugin_do(change, cx));
                    }
                });
                // One stop of the Tab key for the row, and the arrows choose inside it by the one rule (`controls::walk`).
                let stop = self.stop_of(
                    &probe_name,
                    Form::Control.corner(),
                    move |this, event, _, cx| {
                        let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen.unwrap_or(0), keyed.len(), event.is_held) else { return false };
                        if let Some(value) = keyed.get(to).filter(|_| Some(to) != chosen) {
                            this.plugin_do(
                                PluginDo::Setting { id: keyed_plugin.clone(), key: keyed_key.clone(), value: Value::String(value.clone()) },
                                cx,
                            );
                        }
                        true
                    },
                    bar,
                    cx,
                );
                named(
                    div().flex_none().child(stop),
                    {
                        let name = probe_name.clone();
                        move || name
                    },
                )
                .into_any_element()
            }
        };
        let title = if setting.title.is_empty() { setting.key.clone() } else { setting.title.clone() };
        // A typed line goes under its words at the width of the card at every width, as the field rows of the other pages do; the rest of the controls stand at the end of the row while it has the room.
        let stacked = Self::plugins_stacked(window) || setting.kind == SettingKind::Text;
        let words = div()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(title)))
            .children(setting.description.clone().filter(|about| !about.is_empty()).map(|about| {
                div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(about))
            }));
        if stacked {
            // The control goes under its words: beside them, a field left the words about 50 points.
            div().w_full().flex().flex_col().items_start().gap(px(controls::XS)).child(words.w_full()).child(control).into_any_element()
        } else {
            div().w_full().flex().items_center().gap(px(controls::MD)).child(words.flex_1()).child(control).into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn number(value: f64, min: Option<f64>, max: Option<f64>, default: f64) -> PluginSettingSummary {
        PluginSettingSummary {
            key: "n".into(),
            kind: SettingKind::Number,
            title: "N".into(),
            default: json!(default),
            value: json!(value),
            choices: Vec::new(),
            min,
            max,
            description: None,
        }
    }

    #[test]
    fn a_number_steps_between_its_least_and_its_most_and_stops_there() {
        let setting = number(5.0, Some(1.0), Some(6.0), 3.0);
        assert_eq!((stepped(&setting, false), stepped(&setting, true)), (Some(4.0), Some(6.0)));
        let at_most = number(6.0, Some(1.0), Some(6.0), 3.0);
        assert_eq!((stepped(&at_most, true), stepped(&at_most, false)), (None, Some(5.0)));
        let at_least = number(1.0, Some(1.0), Some(6.0), 3.0);
        assert_eq!(stepped(&at_least, false), None);
        // A default that is not whole steps by a tenth, and the sum is kept clean.
        let tenth = number(0.3, Some(0.0), Some(1.0), 0.5);
        assert_eq!(stepped(&tenth, true), Some(0.4));
    }

    /// Under 500 points the lead, its buttons and a row's controls stand one above the other; at 500 and more they stand side by side.
    #[test]
    fn the_page_stacks_below_five_hundred_points_and_not_at_five_hundred() {
        assert_eq!([320.0, 420.0, 499.0, 500.0, 560.0, 1320.0].map(stacked), [true, true, true, false, false, false]);
    }

    #[test]
    fn a_whole_number_goes_to_the_host_as_an_integer() {
        assert_eq!(number_value(3.0), json!(3));
        assert_eq!(number_value(0.4), json!(0.4));
        assert_eq!(shown_number(&json!(3)), "3");
        assert_eq!(shown_number(&json!(0.5)), "0.5");
    }
}
