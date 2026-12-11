//! The `Get plugins` section and provenance / update / rollback rows on the Plugins settings page
//! (`src/settings_ui/plugins_page.rs`).

use super::*;
use crate::plugin_install::{InstallOptions, load_all_catalogs};
use crate::plugin_proto::PluginSummary;
use crate::settings_ui::plugins_page::PluginDo;
use crate::workspace::plugins::{self as plugin_words, PluginProgressState};

impl SettingsView {
    /// Updates the non-blocking install / update / rollback / check-updates progress shown on the Plugins page.
    pub fn set_plugin_progress(&mut self, progress: Option<PluginProgressState>, cx: &mut Context<Self>) {
        if self.plugins.progress == progress {
            return;
        }
        // Clear the install field when an install from the field finishes cleanly.
        if let Some(ref p) = progress
            && p.done
            && !p.error
            && p.what.starts_with("install:")
        {
            self.plugins.clear_install_field = true;
        }
        self.plugins.progress = progress;
        cx.notify();
    }

    /// Ensures the `plugins-install-field` `Field` entity exists and loads catalog entries when the Plugins page is open.
    pub(super) fn plugins_get_prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        if self.plugins.install_field.is_none() {
            let field = cx.new(|cx| {
                Field::new(
                    tr!("Git URL, owner/repo, folder, or catalog name"),
                    theme,
                    13.0,
                    window,
                    cx,
                )
            });
            // Install is dim while the field is empty, so the page must be drawn again when the words appear and when they go.
            cx.subscribe(&field, |_, _, _: &FieldEvent, cx| cx.notify()).detach();
            self.plugins.install_field = Some(field);
        }
        if self.plugins.clear_install_field {
            self.plugins.clear_install_field = false;
            if let Some(field) = &self.plugins.install_field {
                field.update(cx, |field, cx| field.preset("", window, cx));
            }
        }
        if !self.plugins.catalogs_loaded {
            self.plugins.catalogs_loaded = true;
            let opts = InstallOptions::from_env_and_config(&self.config, false);
            let (entries, _warnings) = load_all_catalogs(&opts, false);
            self.plugins.catalog_entries = entries;
        }
    }

    fn trigger_install_from_field(&mut self, cx: &mut Context<Self>) {
        let Some(field) = &self.plugins.install_field else {
            return;
        };
        let raw = field.read(cx).text().trim().to_string();
        if raw.is_empty() {
            return;
        }
        self.plugins.progress = Some(PluginProgressState {
            what: format!("install:{raw}"),
            text: tr_f!("Installing {raw}\u{2026}", raw = raw),
            done: false,
            error: false,
        });
        self.plugin_do(
            PluginDo::Install {
                source: raw,
                ref_: None,
            },
            cx,
        );
    }

    /// Types into `plugins-install-field` on the Plugins page (for harness scripts).
    pub fn type_plugin_install(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.plugins_get_prepare(window, cx);
        if let Some(field) = &self.plugins.install_field {
            field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.type_text(text, window, cx);
            });
        }
        cx.notify();
    }

    /// Extra lines for `plugins_describe` reporting source, behind, rollback, progress, and catalog entries.
    pub(super) fn plugins_get_describe(&self, cx: &gpui_kit::App) -> String {
        let mut out = String::new();
        let busy = self.plugins.progress.as_ref().is_some_and(|p| !p.done && p.what.starts_with("install:"));
        let typed = self.plugins.install_field.as_ref().is_some_and(|field| !field.read(cx).text().trim().is_empty());
        out.push_str(&format!(
            "  plugins install: {}\n",
            if busy { "installing" } else if typed { "ready" } else { "dim, nothing typed" }
        ));
        for plugin in &self.plugins.list {
            if let Some(ref src) = plugin.source {
                out.push_str(&format!(
                    "  plugin {} source: {}{}\n",
                    plugin.id,
                    src,
                    if plugin.behind { " (behind)" } else { "" }
                ));
            }
            if let Some(ref rb) = plugin.rolled_back {
                out.push_str(&format!("  plugin {} rolled_back: {rb}\n", plugin.id));
            }
        }
        if let Some(ref prog) = self.plugins.progress
            && !prog.text.is_empty()
        {
            out.push_str(&format!(
                "  plugins progress: {}{}{}\n",
                prog.text,
                if prog.done { " (done)" } else { " (running)" },
                if prog.error { " [error]" } else { "" }
            ));
        }
        for entry in &self.plugins.catalog_entries {
            let installed = self.plugins.list.iter().any(|p| p.id == entry.id);
            out.push_str(&format!(
                "  catalog {}: {}{}\n",
                entry.id,
                entry.name,
                if installed { " (installed)" } else { "" }
            ));
        }
        out
    }

    /// Renders the provenance line (`owner/repo @ abc1234`), `Update` button (when behind),
    /// and rollback banner (`Rolled back from ...` + `Roll back` / `Dismiss`) for one installed plugin card.
    pub(super) fn plugin_card_provenance(&self, plugin: &PluginSummary, cx: &mut Context<Self>) -> Option<Div> {
        let has_source = plugin.source.as_ref().is_some_and(|s| !s.is_empty());
        let has_rollback = plugin.rolled_back.as_ref().is_some_and(|s| !s.is_empty());
        if !has_source && !plugin.behind && !has_rollback {
            return None;
        }
        let theme = self.theme;
        let id = plugin.id.clone();
        let mut col = div().flex().flex_col().gap(px(4.0));

        if has_source || plugin.behind {
            let mut row = div().flex().items_center().gap(px(controls::SM));
            if let Some(ref src) = plugin.source {
                row = row.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(src.clone())),
                );
            }
            if plugin.behind {
                let update_id = id.clone();
                let busy = self
                    .plugins
                    .progress
                    .as_ref()
                    .is_some_and(|p| !p.done && p.what == format!("update:{id}"));
                let label = if busy { tr!("Updating\u{2026}") } else { tr!("Update") };
                let update_btn = named(
                    widgets::button(
                        SharedString::from(format!("plugin-update-btn-{id}")),
                        label,
                        Kind::Secondary,
                        theme,
                    )
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.plugins.progress = Some(PluginProgressState {
                            what: format!("update:{update_id}"),
                            text: tr_f!("Updating {update_id}\u{2026}", update_id = update_id),
                            done: false,
                            error: false,
                        });
                        this.plugin_do(PluginDo::Update(update_id.clone()), cx);
                    })),
                    {
                        let name = format!("plugin-update-{id}");
                        move || name
                    },
                );
                row = row
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text_dim)
                            .child(tr!("Update available")),
                    )
                    .child(update_btn);
            }
            col = col.child(row);
        }

        if let Some(ref rb) = plugin.rolled_back {
            let line = plugin_words::cut(rb, 160);
            let rb_id = id.clone();
            let dismiss_id = id.clone();
            let rollback_btn = named(
                widgets::button(
                    SharedString::from(format!("plugin-rollback-btn-{id}")),
                    tr!("Roll back"),
                    Kind::Quiet,
                    theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.plugin_do(PluginDo::Rollback(rb_id.clone()), cx);
                })),
                {
                    let name = format!("plugin-rollback-{id}");
                    move || name
                },
            );
            let dismiss_btn = named(
                widgets::button(
                    SharedString::from(format!("plugin-rollback-dismiss-btn-{id}")),
                    tr!("Dismiss"),
                    Kind::Quiet,
                    theme,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.plugin_do(PluginDo::DismissRolledBack(dismiss_id.clone()), cx);
                })),
                {
                    let name = format!("plugin-rollback-dismiss-{id}");
                    move || name
                },
            );
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0))
                            .text_color(theme.warn)
                            .child(SharedString::from(line)),
                    )
                    .child(rollback_btn)
                    .child(dismiss_btn),
            );
        }

        Some(col)
    }

    /// How wide the line that a plugin is added from is: wide enough for what its empty field says (a link, `owner/repo`, a folder or a name of the catalogue).
    const ADD_FIELD_WIDTH: f32 = 300.0;

    /// The rows that add a plugin, as one card: the field that takes a link, a folder or a name (what is typed also narrows the catalogue below it, so the one field finds a plugin by its name and
    /// takes a link to one that is not listed), the way to have an agent write one, and the way to the plugins that the agents keep for themselves. The line that says how an install, an update or a check
    /// goes (non-blocking progress, or the error) stands under the card, where a long error has the room it needs.
    pub(super) fn plugins_add_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let busy_install = self.plugins.progress.as_ref().is_some_and(|p| !p.done && p.what.starts_with("install:"));
        let field_box = div().id("plugins-install-field-box");
        let field_el = if let Some(field) = self.plugins.install_field.clone() {
            let state = if field.read(cx).focus.is_focused(window) { controls::FieldState::Focused } else { controls::FieldState::Rest };
            named(
                field_box
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "enter" {
                            this.trigger_install_from_field(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(controls::field_well(&theme, state).child(field)),
                || "plugins-install-field".to_string(),
            )
        } else {
            field_box
        };
        // Nothing to install from: the button is dim and does not take a click, and not a press that does nothing and says nothing.
        let nothing_typed = self.plugins.install_field.as_ref().is_none_or(|field| field.read(cx).text().trim().is_empty());
        let install_btn = named(
            widgets::button("plugins-install-btn", if busy_install { tr!("Installing\u{2026}") } else { tr!("Install") }, Kind::Primary, theme)
                .disabled(busy_install || nothing_typed)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.trigger_install_from_field(cx);
                })),
            || "plugins-install".to_string(),
        );
        let add = self.calm_drawn(tr!("Add a plugin"), None, GET_WORDS, self.field_control_of(Self::ADD_FIELD_WIDTH, field_el, vec![install_btn.into_any_element()]));
        let mut items = vec![add, self.plugins_new_row(cx)];
        // The plugins of the agents are theirs and are kept in Customize: a row that says so and opens it, where the page used to have a sentence.
        let agents = page_leads::after_lead(Page::Plugins, tr!(plugins_page::LEAD)).trim_end_matches('.');
        if !agents.is_empty() {
            let door = named(
                widgets::button("plugins-customize", tr!("Customize agents\u{2026}"), Kind::Quiet, theme).on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenCustomize))),
                || "plugins-customize".to_string(),
            );
            let row = self.calm_drawn(tr!("Agent plugins"), Some((agents.to_string(), theme.text_dim)), CUSTOMIZE_WORDS, door);
            items.push(match row {
                Item::Row(made) => Item::Pointer(made),
                other => other,
            });
        }
        if let Some(ref prog) = self.plugins.progress
            && !prog.text.is_empty()
        {
            let color = if prog.error {
                theme.danger
            } else if prog.done {
                theme.ok
            } else {
                theme.text_dim
            };
            let text = plugin_words::cut(&prog.text, 180);
            let body = div().px(px(controls::MD)).text_size(px(12.0)).text_color(color).child(SharedString::from(text));
            items.push(Item::Block { label: "", #[cfg(test)] words: "", body: named(body, || "plugins-progress".to_string()).into_any_element() });
        }
        items
    }
}

/// The words that find the row that adds a plugin, and the one that points to the plugins of the agents.
pub(super) const GET_WORDS: &str = "plugins plugin add get install url github repository folder catalog catalogue";
pub(super) const CUSTOMIZE_WORDS: &str = "plugins plugin agents agent customize claude codex skills commands hooks";
