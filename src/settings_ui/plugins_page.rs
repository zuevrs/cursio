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
    /// The plugin that the person is being asked about taking away: the card that says what that deletes is up (never together with `asking`).
    pub(super) removing: Option<String>,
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

/// What the page says of itself, in its lead line: these are Cursio's own plugins, which are not the ones that an agent installs for itself (those
/// are listed in Customize, under Plugins).
pub(super) const LEAD: &str =
    tr_const!("Cursio's own plugins: small programs that add commands, chips and tabs to Cursio. An agent can write one for you. The plugins that agents install for themselves are in Customize.");

/// What a plugin declares, as the lines that stand under its name in the card that turns it on and in the card of a plugin that comes with Cursio, which asks nothing: the words that are only
/// declared, and the places of the window that it may fill, each with quieter words that say whether Cursio keeps it. A line is there only where the plugin declares something for it; `ids` are
/// the names that a script clicks or reads them by.
fn declared_lines(theme: Theme, plugin: &PluginSummary, ids: [String; 2]) -> Vec<AnyElement> {
    let [declares_id, places_id] = ids;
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
                    .child(div().text_color(theme.text_faint).child(SharedString::from(crate::plugin_host::needs::NOT_ENFORCED))),
                move || declares_id,
            )
            .into_any_element(),
        );
    }
    if crate::plugin_host::needs::declares_places(&plugin.capabilities) {
        // The one word that Cursio keeps (b2702): the places it may fill, said from the table that the host checks, and in quieter words that this one is enforced.
        let places = crate::plugin_host::places::words_of_places().into_iter().map(|what| tr!(what)).collect::<Vec<_>>().join(", ");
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
    lines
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
        // A card that asks about taking a plugin away has nothing to ask once the plugin is gone from the list.
        if let Some(removing) = &self.plugins.removing
            && !list.iter().any(|plugin| &plugin.id == removing)
        {
            self.plugins.removing = None;
        }
        self.plugins.open.retain(|id| list.iter().any(|plugin| &plugin.id == id));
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

    pub(super) fn plugin_do(&mut self, what: PluginDo, cx: &mut Context<Self>) {
        cx.emit(SettingsEvent::Plugin(what));
    }

    /// The switch of a card was flipped: off is at once, and on asks first.
    fn plugin_flip(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        // A plugin that this Cursio will not turn on says why on its card and asks nothing: the host would refuse the turn-on anyway.
        if on && self.plugins.list.iter().any(|plugin| plugin.id == id && plugin.cannot_turn_on.is_some()) {
            return;
        }
        // A plugin that comes with Cursio is turned on at once: it is part of what was installed, and its card says what it declares.
        if on && self.plugins.list.iter().any(|plugin| plugin.id == id && plugin.included) {
            self.plugins.asking = None;
            self.plugin_do(PluginDo::Enable(id.to_string()), cx);
        } else if on {
            self.plugins.asking = Some(id.to_string());
            self.plugins.removing = None;
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            cx.notify();
        } else {
            self.plugins.asking = None;
            self.plugin_do(PluginDo::Disable(id.to_string()), cx);
        }
    }

    /// `Turn on` on the card: the only way a plugin is turned on from here.
    fn plugin_confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.plugins.asking.take() {
            self.plugin_do(PluginDo::Enable(id), cx);
        }
        cx.notify();
    }

    fn plugin_cancel(&mut self, cx: &mut Context<Self>) {
        self.plugins.asking = None;
        cx.notify();
    }

    /// `Remove` on a card: it only asks. The card that says what is deleted opens at the top, and the one that asks to turn a plugin on closes.
    fn plugin_ask_remove(&mut self, id: &str, cx: &mut Context<Self>) {
        self.plugins.removing = Some(id.to_string());
        self.plugins.asking = None;
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// `Remove` on the card that asks: the only way a plugin is taken away from here.
    fn plugin_remove_confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.plugins.removing.take() {
            self.plugin_do(PluginDo::Remove(id), cx);
        }
        cx.notify();
    }

    fn plugin_remove_cancel(&mut self, cx: &mut Context<Self>) {
        self.plugins.removing = None;
        cx.notify();
    }

    fn plugin_toggle_card(&mut self, id: &str, cx: &mut Context<Self>) {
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
            // What a plugin that comes with Cursio shows in place of the card that asks: the word, and what it declares.
            if plugin.included {
                out.push_str(&format!("  plugin {} included: yes, enabled {}\n", plugin.id, if plugin.enabled { "yes" } else { "no" }));
                let unkept = crate::plugin_host::needs::not_enforced(&plugin.capabilities);
                if !unkept.is_empty() {
                    out.push_str(&format!("  plugin {} declares: {} ({})\n", plugin.id, unkept.join(", "), crate::plugin_host::needs::NOT_ENFORCED));
                }
                if crate::plugin_host::needs::declares_places(&plugin.capabilities) {
                    out.push_str(&format!("  plugin {} places: {} ({})\n", plugin.id, crate::plugin_host::places::words_of_places().join(", "), crate::plugin_host::needs::ENFORCED));
                }
            }
        }
        if let Some(asking) = &self.plugins.asking {
            out.push_str(&format!("  plugins asking: turn on {asking}\n"));
            // The two dim lines of the card, where the plugin has the data for them (`plugin_confirmation`).
            if let Some(plugin) = self.plugins.list.iter().find(|plugin| &plugin.id == asking) {
                // Where the code of the plugin runs, as a word that a script reads and not the card's sentence: Luau code runs in the window (b2707), and a program's card says what it always did.
                if plugin.kind == crate::plugin_proto::PluginKind::Luau {
                    out.push_str("  plugins asking runs: window\n");
                }
                if let Some(words) = &plugin.build_words {
                    out.push_str(&format!("  plugins asking build: {words}\n"));
                }
                if let Some(words) = &plugin.came_from {
                    out.push_str(&format!("  plugins asking from: {words}\n"));
                }
                let unkept = crate::plugin_host::needs::not_enforced(&plugin.capabilities);
                if !unkept.is_empty() {
                    out.push_str(&format!("  plugins asking declares: {} ({})\n", unkept.join(", "), crate::plugin_host::needs::NOT_ENFORCED));
                }
                if crate::plugin_host::needs::declares_places(&plugin.capabilities) {
                    out.push_str(&format!("  plugins asking places: {} ({})\n", crate::plugin_host::places::words_of_places().join(", "), crate::plugin_host::needs::ENFORCED));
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
                words: "plugins plugin small programs commands chips tabs extensions older server app quit end sessions",
                body: self.lead(self.plugins_lead_line()).into_any_element(),
            });
            items.push(Item::Trouble(SharedString::from(plugin_words::OLDER_SERVER)));
            return items;
        }
        items.push(Item::Block {
            label: tr!("Plugins"),
            words: "plugins plugin small programs commands chips tabs extensions new write agent reload all folder",
            // The buttons end where the rows' controls do: the head has the right-hand room of a row, as its words have the left.
            body: div().w_full().flex_none().pr(px(controls::MD)).child(self.plugins_head(window, cx)).into_any_element(),
        });
        if let Some(asking) = self.plugins.asking.clone()
            && let Some(plugin) = self.plugins.list.iter().find(|plugin| plugin.id == asking).cloned()
        {
            items.push(Item::Block {
                label: tr!("Turn on a plugin"),
                words: "plugins turn on enable trust approve code runs account",
                body: self.plugin_confirmation(&plugin, cx).into_any_element(),
            });
        }
        if let Some(removing) = self.plugins.removing.clone()
            && let Some(plugin) = self.plugins.list.iter().find(|plugin| plugin.id == removing).cloned()
        {
            items.push(Item::Block {
                label: tr!("Remove a plugin"),
                words: "plugins remove delete uninstall take away folder approval settings data",
                body: self.plugin_removal(&plugin, cx).into_any_element(),
            });
        }
        if self.plugins.list.is_empty() {
            items.push(Item::Block {
                label: tr!("No plugins yet"),
                words: "plugins none empty folder config cursio plugins new",
                body: self.plugins_empty().into_any_element(),
            });
        } else {
            let list = self.plugins.list.clone();
            let cards: Vec<Div> = list.iter().map(|plugin| self.plugin_card(plugin, window, cx)).collect();
            items.push(Item::Block {
                label: tr!("Installed plugins"),
                words: "plugins installed running off failed needs approval invalid safe mode reload logs switch settings update rollback",
                body: div().w_full().flex_none().flex().flex_col().gap(px(controls::MD)).children(cards).into_any_element(),
            });
        }
        items.push(Item::Block {
            label: tr!("Get plugins"),
            words: "plugins get install url github repository folder catalog check updates outdated",
            body: self.plugins_get_section(window, cx).into_any_element(),
        });
        items
    }

    /// The line about plugins, and the two things that are done to all of them.
    fn plugins_head(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        // Quiet, as `Reload all` beside it is: the one primary of the page is `Install` (one accent, one thing to do first).
        let new = named(
            widgets::button("plugins-new", tr!("New plugin\u{2026}"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_do(PluginDo::New, cx))),
            || "plugins-new".to_string(),
        );
        let reload = named(
            widgets::button("plugins-reload-all", tr!("Reload all"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_do(PluginDo::ReloadAll, cx))),
            || "plugins-reload-all".to_string(),
        );
        let lead = self.lead(self.plugins_lead_line());
        let buttons = div().flex_none().flex().items_center().gap(px(controls::SM)).child(reload).child(new);
        if Self::plugins_stacked(window) {
            // The lead has the whole width, and its buttons are on the line under it.
            div().w_full().flex_none().flex().flex_col().gap(px(controls::SM)).child(lead).child(buttons)
        } else {
            div().w_full().flex_none().flex().items_center().gap(px(controls::MD)).child(div().flex_1().min_w_0().child(lead)).child(buttons)
        }
    }

    /// What the page says when there is no plugin: where they live. That an agent can write one is the lead's line, a line above, so the state does not say it again (his A1163d, "the same thing twice"). It is the empty state of every other
    /// list (`controls::state_block`), and the button that makes one is the head's, a line above it, so the state has none of its own.
    fn plugins_empty(&self) -> controls::StateBlock {
        controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No plugins yet"), &self.theme)
            .hint(tr!("Plugins live in ~/.config/cursio/plugins, a folder for each"))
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
        let luau = plugin.kind == crate::plugin_proto::PluginKind::Luau;
        self.ask_card(tr_f!("Turn on \u{201c}{name}\u{201d}?", name = name))
            .when(changed, |card| {
                let words = if luau { tr!("Its manifest or its code changed since you turned it on.") } else { tr!("Its manifest or its program changed since you turned it on.") };
                card.child(div().text_size(px(12.5)).text_color(theme.warn).child(words))
            })
            .when(!luau, |card| {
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
            // Luau code has no program: it runs inside the window itself, and the card says that instead of where a program runs (b2707).
            .when(luau, |card| {
                card.child(named(
                    div().text_size(px(12.5)).line_height(px(18.0)).text_color(theme.text).child(SharedString::from(tr!(
                        "This plugin is Luau code. It runs inside the Cursio window, with no program of its own, whenever Cursio is open. Turn on only plugins that you wrote or that you trust."
                    ))),
                    || "plugin-confirm-luau".to_string(),
                ))
            })
            // How turning it on builds it, where it came from and what it declares: dim lines, each only where its data is (`o5`, L5 of fix103).
            .when(plugin.build_words.is_some() || plugin.came_from.is_some() || !plugin.capabilities.is_empty() || plugin.checks_turns, |card| {
                let line = |id: &'static str, label: &str, words: &str| {
                    named(div().child(SharedString::from(format!("{label}: {words}"))), move || id.to_string())
                };
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(theme.text_dim)
                        .when_some(plugin.build_words.as_deref(), |lines, words| lines.child(line("plugin-confirm-build", tr!("Build"), words)))
                        .when_some(plugin.came_from.as_deref(), |lines, words| lines.child(line("plugin-confirm-from", tr!("From"), words)))
                        .children(declared_lines(theme, plugin, ["plugin-confirm-declares".to_string(), "plugin-confirm-places".to_string()]))
                        // A plugin that checks the end of a turn says what that lets it do and what it never does (b1508): it may hold Done with a reason, and allows nothing.
                        .when(plugin.checks_turns, |lines| lines.child(named(div().child(crate::turn_check::CHECKS_TURNS_LINE), || "plugin-confirm-checks".to_string()))),
                )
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

    /// One plugin: its tile, name and status, what can be done to it, and (when it is open) its settings.
    fn plugin_card(&self, plugin: &PluginSummary, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = plugin.id.clone();
        let (_, mood) = plugin_words::standing(&plugin.status);
        // The wash of the tile and of the pill is a mark, and the letter and the words on them are read (`mood_colours` says which is which).
        let (tint, ink) = plugin_words::mood_colours(mood, &theme);
        let failed = matches!(plugin.status, PluginStatus::Failed(_));
        let on = matches!(plugin.status, PluginStatus::Running | PluginStatus::Building | PluginStatus::Failed(_));
        let can_flip = !matches!(plugin.status, PluginStatus::Invalid(_) | PluginStatus::SafeMode) && plugin.cannot_turn_on.is_none();
        let (offers_reload, offers_logs) = plugin_words::offers(&plugin.status, self.plugins.logged.contains(&plugin.id));
        let open = self.plugins.open.contains(&plugin.id);
        // A plugin that gives scenes has a card to open even where it declares no setting: its first row is `Scene` (A1145).
        let has_settings = !plugin.settings.is_empty() || super::scene_rows::gives_scenes(&crate::chat_ui::backdrops::all(), &plugin.id);
        let name = plugin_words::shown_name(plugin).to_string();
        let initial: String = name.chars().next().map(|letter| letter.to_uppercase().collect()).unwrap_or_default();

        let tile = div()
            .flex_none()
            .size(px(32.0))
            .shaped(Form::Chip)
            .flex()
            .items_center()
            .justify_center()
            .bg(tint.opacity(0.16))
            .text_size(px(14.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(ink)
            .child(SharedString::from(initial));
        // A plugin that is off has no pill (its switch says it) and a failure's reason is the line under the name, so each is said once.
        let pill = plugin_words::card_says(&plugin.status).map(|(words, _)| {
            div()
                .flex_none()
                .h(px(20.0))
                .px(px(8.0))
                .shaped(Form::Round)
                .flex()
                .items_center()
                .text_size(px(11.5))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(ink)
                .bg(tint.opacity(0.14))
                .child(SharedString::from(words))
        });
        // A plugin that comes with Cursio says so in a quiet chip of its own, before its status: where it comes from is no state of it but the kind of it, which is a rectangle of the ladder.
        let included = plugin.included.then(|| {
            named(
                div()
                    .flex_none()
                    .h(px(20.0))
                    .px(px(8.0))
                    .shaped(Form::Chip)
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .bg(theme.text_faint.opacity(0.14))
                    .child(SharedString::from(tr!("Included"))),
                {
                    let name = format!("plugin-included-{id}");
                    move || name
                },
            )
        });
        let title = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(div().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(name.clone())))
            .when(!plugin.version.is_empty(), |row| {
                row.child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(plugin.version.clone())))
            })
            .children(included)
            .children(pill);
        let head_id = id.clone();
        let head = named(
            div()
                .id(SharedString::from(format!("plugin-card-{id}")))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .when(has_settings, |head| {
                    head.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_toggle_card(&head_id, cx)))
                })
                .child(tile)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(title)
                        .when(!plugin.description.trim().is_empty(), |column| {
                            column.child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(plugin.description.clone())))
                        }),
                )
                .when(has_settings, |head| {
                    head.child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, crate::controls::ICON, theme.text_faint))
                }),
            {
                let name = format!("plugin-card-{id}");
                move || name
            },
        );
        let reload_id = id.clone();
        let reload = named(
            widgets::button(SharedString::from(format!("plugin-reload-btn-{id}")), tr!("Reload"), Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_do(PluginDo::Reload(reload_id.clone()), cx))),
            {
                let name = format!("plugin-reload-{id}");
                move || name
            },
        );
        let logs_id = id.clone();
        let logs = named(
            widgets::button(SharedString::from(format!("plugin-logs-btn-{id}")), tr!("Logs"), Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_do(PluginDo::Logs(logs_id.clone()), cx))),
            {
                let name = format!("plugin-logs-{id}");
                move || name
            },
        );
        let flip_id = id.clone();
        let toggle = named(
            div().id(SharedString::from(format!("plugin-toggle-box-{id}"))).flex().flex_none().child(
                Switch::new(SharedString::from(format!("plugin-toggle-switch-{id}")))
                    .checked(on)
                    .disabled(!can_flip)
                    .on_click(cx.listener(move |this, flipped: &bool, _, cx| this.plugin_flip(&flip_id, *flipped, cx))),
            ),
            {
                let name = format!("plugin-toggle-{id}");
                move || name
            },
        );
        // Reload, Logs and Remove stand beside the switch, and where the window is narrow (`STACK_BELOW`) under the words, in their column,
        // so that the description keeps its width.
        let remove_id = id.clone();
        let remove = named(
            widgets::button(SharedString::from(format!("plugin-remove-btn-{id}")), tr!("Remove"), Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_ask_remove(&remove_id, cx))),
            {
                let name = format!("plugin-remove-{id}");
                move || name
            },
        );
        // A plugin that comes with Cursio has no Remove: its folder is the app's, so only the switch is the person's, and where that leaves no button the row has no empty place for one.
        let buttons = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .when(offers_reload, |buttons| buttons.child(reload))
            .when(offers_logs, |buttons| buttons.child(logs))
            .when(!plugin.included, |buttons| buttons.child(remove));
        let any_button = offers_reload || offers_logs || !plugin.included;
        let (beside, under) = match (any_button, Self::plugins_stacked(window)) {
            (false, _) => (None, None),
            (true, true) => (None, Some(buttons)),
            (true, false) => (Some(buttons), None),
        };
        let mut card = controls::settings_group()
            .gap(px(controls::SM))
            .p(px(controls::MD))
            .shaped(Form::Card)
            .bg(design::fill(&theme, Tone::Raised))
            .border_1()
            .border_color(if failed { theme.danger.opacity(0.7) } else { gpui_kit::transparent_black() })
            .child(div().w_full().flex().items_center().gap(px(controls::MD)).child(head).children(beside).child(toggle));
        // A plugin that comes with Cursio is turned on without a card that asks, so its card says what it declares, as the card that asks would.
        let declared = if plugin.included { declared_lines(theme, plugin, [format!("plugin-declares-{id}"), format!("plugin-places-{id}")]) } else { Vec::new() };
        if !declared.is_empty() {
            card = card.child(div().pl(px(44.0)).flex().flex_col().gap(px(2.0)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).children(declared));
        }
        // What went wrong, whole, under the name (the pill says only that it did); what a plugin that changed has to say.
        if let Some(line) = plugin_words::failure_line(&plugin.status) {
            card = card.child(div().pl(px(44.0)).text_size(px(12.0)).text_color(theme.danger).child(SharedString::from(line)));
        }
        if matches!(plugin.status, PluginStatus::NeedsApproval) {
            // Luau code is not built, so what changed is its code and there is no build to blame (b2707).
            let words = if plugin.kind == crate::plugin_proto::PluginKind::Luau {
                tr!("Its manifest or its code changed since you turned it on. Turn it on again to approve the change.")
            } else {
                tr!("Its manifest or its program changed since you turned it on (a new build changes the program). Turn it on again to approve the change.")
            };
            card = card.child(div().pl(px(44.0)).text_size(px(12.0)).text_color(theme.warn).child(words));
        }
        // Why this Cursio will not turn it on, before the switch is pressed.
        if let Some(words) = plugin.cannot_turn_on.as_deref() {
            card = card.child(named(div().pl(px(44.0)).text_size(px(12.0)).text_color(theme.warn).child(SharedString::from(words.to_string())), {
                let name = format!("plugin-cannot-turn-on-{id}");
                move || name
            }));
        }
        if let Some(under) = under {
            // 44 points is the column of the words; the buttons have 14 of their own before theirs, so that Reload starts where they do.
            card = card.child(div().pl(px(44.0 - 14.0)).child(under));
        }
        if let Some(provenance) = self.plugin_card_provenance(plugin, cx) {
            card = card.child(provenance);
        }
        if open && has_settings {
            // The row `Scene` of a plugin that gives scenes comes first, above the settings that the plugin declares (`Scene parallax` among them).
            let scene = self.plugin_scene_row(&id, Self::plugins_stacked(window), cx);
            let rows: Vec<AnyElement> = scene.into_iter().chain(plugin.settings.iter().map(|setting| self.plugin_setting(&id, setting, window, cx))).collect();
            card = card.child(div().w_full().flex().flex_col().gap(px(controls::SM)).pt(px(controls::SM)).pl(px(44.0)).children(rows));
        }
        card
    }

    /// One setting of a plugin, as the manifest declares it: a switch, a number that steps between its least and its most, a line of
    /// text, or a choice. What it shows is what the host says the value is: a click asks, and the answer is the next list.
    fn plugin_setting(&self, id: &str, setting: &PluginSettingSummary, window: &Window, cx: &mut Context<Self>) -> AnyElement {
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
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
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
                        .w(px(220.0))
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
                let tabs = setting.choices.iter().enumerate().map(|(ix, choice)| {
                    let slug = probe::slug(choice, || ix.to_string());
                    let name = format!("{probe_name}-{slug}");
                    named(Tab::new().label(SharedString::from(choice.clone())).children(controls::chosen_lift(&theme, ix, chosen)), move || name)
                });
                let bar_id = SharedString::from(probe_name.clone());
                let bar = TabBar::new(bar_id)
                    .segmented()
                    .with_size(Size::Small)
                    .when_some(chosen, |bar, chosen| bar.selected_index(chosen))
                    .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                        if let Some(value) = values.get(*ix) {
                            this.plugin_do(PluginDo::Setting { id: plugin.clone(), key: key.clone(), value: Value::String(value.clone()) }, cx);
                        }
                    }))
                    .children(tabs);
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
        let stacked = Self::plugins_stacked(window);
        let words = div()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(title)))
            .children(setting.description.clone().filter(|about| !about.is_empty()).map(|about| {
                div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(about))
            }));
        if stacked {
            // The control goes under its words: beside them, a field of 220 points left the words about 50.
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
