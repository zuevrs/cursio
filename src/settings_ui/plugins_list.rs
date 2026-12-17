//! The two lists of the Plugins page: the plugins that are installed and the catalogue of the ones that may be. A plugin is one line: its name, one line under it (what went wrong, what to do, or
//! what it does), the word of a state that needs a look, and its switch. A catalogue entry is one line: its name, what it does, and the one button that says what can be done with it
//! (`Install`, `Update`; a plugin that is here and up to date says `Installed` in a word instead). A press on a line anywhere but its switch or its button opens what else there is to say of it
//! under the line: the whole of what it does, its buttons, its settings. Both lists are cards of the shell (`calm_list`), so a list that grows is one thing of the page and not a row for each plugin.

use super::diagnostics_page::kept;
use super::*;
use crate::design::{Form, Shaped};
use crate::plugin_install::CatalogEntry;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::settings_ui::plugins_page::{PluginDo, Removal};
use crate::workspace::plugins::{self as plugin_words, PluginProgressState};

/// The words that find the list of the installed plugins, and the line that does.
pub(super) const INSTALLED_TITLE: &str = tr_const!("Installed plugins");
pub(super) const INSTALLED_WORDS: &str =
    "plugins installed running off failed needs approval invalid safe mode reload logs switch settings update rollback review access permissions source version declares";

/// The catalogue's title and the words that find it.
pub(super) const CATALOGUE_TITLE: &str = tr_const!("Catalog");
pub(super) const CATALOGUE_WORDS: &str = "plugins catalogue catalog install installed update get";

/// What a line of an installed plugin says under its name where the plugin's code changed after it was turned on.
const CHANGED: &str = tr_const!("Changed since you turned it on");

/// The key under which a catalogue line is open in `PluginsPage::open`: it never clashes with the id of an installed plugin that has the same name.
fn catalogue_key(id: &str) -> String {
    format!("catalog:{id}")
}

/// What the line of a catalogue entry has at its right: the button of the next thing to do, or, where there is none because the plugin is here and up to date, the state as a word. A button that
/// cannot be pressed reads as one that is broken, and a state is not a thing to press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Offer {
    Install,
    Update,
    Installing,
    Updating,
    Here,
}

/// What an entry offers, from whether the plugin is here, whether a newer one is out and whether a job for it runs now (which says first).
pub(super) fn offer(installed: bool, behind: bool, installing: bool, updating: bool) -> Offer {
    if installing {
        Offer::Installing
    } else if updating {
        Offer::Updating
    } else if behind {
        Offer::Update
    } else if installed {
        Offer::Here
    } else {
        Offer::Install
    }
}

/// Whether the line under a plugin's name was cut where it is drawn there (`calm::cut_hint`, which gives a language with longer words more room): the open line says it whole only then.
fn cut_under_the_name(line: &str) -> bool {
    calm::cut_hint(line) != line
}

impl SettingsView {
    /// The installed plugins as one card of lines.
    pub(super) fn plugins_installed(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        let lines = self.plugins.list.iter().map(|plugin| self.plugin_line(plugin, window, cx)).collect();
        self.calm_list(tr!(INSTALLED_TITLE), INSTALLED_WORDS, lines)
    }

    /// The one line under a plugin's name: what went wrong, in the colour of a fault; that its code changed; why this Cursio will not turn it on; else what it does.
    fn plugin_hint(&self, plugin: &PluginSummary) -> Option<(SharedString, Hsla)> {
        let theme = self.theme;
        if let Some(line) = plugin_words::failure_line(&plugin.status) {
            return Some((SharedString::from(line), theme.danger));
        }
        if matches!(plugin.status, PluginStatus::NeedsApproval) {
            return Some((SharedString::from(tr!(CHANGED)), theme.warn));
        }
        if let Some(words) = plugin.cannot_turn_on.as_deref() {
            return Some((SharedString::from(plugin_words::cut(words, calm::HINT_CHARS_MOST)), theme.warn));
        }
        // A plugin that waits for a look says that it is not on, where it came from and what it says it uses, in place of what it does: its open line and its card say that.
        if plugins_review::needs_review(plugin) {
            return Some((SharedString::from(plugin_words::cut(&plugins_review::row_hint(plugin), calm::HINT_CHARS_MOST)), theme.text_dim));
        }
        let description = plugin.description.trim();
        (!description.is_empty()).then(|| (SharedString::from(plugin_words::cut(description, calm::HINT_CHARS_MOST)), theme.text_dim))
    }

    /// One installed plugin: the line, and under it, while it is open, what else there is to say and do.
    fn plugin_line(&self, plugin: &PluginSummary, window: &Window, cx: &mut Context<Self>) -> calm::ListLine {
        let theme = self.theme;
        let id = plugin.id.clone();
        let (_, mood) = plugin_words::standing(&plugin.status);
        let (_, ink) = plugin_words::mood_colours(mood, &theme);
        let on = matches!(plugin.status, PluginStatus::Running | PluginStatus::Building | PluginStatus::Failed(_));
        let can_flip = !matches!(plugin.status, PluginStatus::Invalid(_) | PluginStatus::SafeMode) && plugin.cannot_turn_on.is_none();
        let open = self.plugins.open.contains(&plugin.id);
        let name = plugin_words::shown_name(plugin).to_string();
        // A plugin that runs says so with its switch, and one that is off says so with it too: the word is for what needs a look.
        let word = plugin_words::card_says(&plugin.status).filter(|_| !matches!(plugin.status, PluginStatus::Running)).map(|(words, _)| {
            named(div().flex_none().whitespace_nowrap().text_size(px(12.0)).text_color(ink).child(SharedString::from(words)), {
                let name = format!("plugin-status-{id}");
                move || name
            })
        });
        let newer = plugin.behind.then(|| {
            named(div().flex_none().whitespace_nowrap().text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Update available")), {
                let name = format!("plugin-newer-{id}");
                move || name
            })
        });
        let flip_id = id.clone();
        // The switch would turn a plugin that was never looked at on in one press, so a plugin that waits for a look has the way to the card that says what it is and what it asks instead (`plugins_review`);
        // the name that a script clicks stays the same, and the card is what the press opens.
        let review = plugins_review::needs_review(plugin);
        let toggle = named(
            // The press on the switch is the switch's: it does not open the line.
            div()
                .id(SharedString::from(format!("plugin-toggle-box-{id}")))
                .flex()
                .flex_none()
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                .child(if review {
                    widgets::button(SharedString::from(format!("plugin-review-btn-{id}")), tr!("Review access"), Kind::Secondary, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_flip(&flip_id, true, cx)))
                        .into_any_element()
                } else {
                    Switch::new(SharedString::from(format!("plugin-toggle-switch-{id}")))
                        .checked(on)
                        .disabled(!can_flip)
                        .on_click(cx.listener(move |this, flipped: &bool, _, cx| this.plugin_flip(&flip_id, *flipped, cx)))
                        .into_any_element()
                }),
            {
                let name = format!("plugin-toggle-{id}");
                move || name
            },
        );
        let control = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .children(word)
            .children(newer)
            .child(toggle)
            .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint));
        let (this, key) = (cx.entity(), plugin.id.clone());
        let flip: Flip = Rc::new(move |_: &ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
            let key = key.clone();
            this.update(cx, |this, cx| this.plugin_toggle_card(&key, cx))
        });
        let line = match self.row_told(kept(&name), self.plugin_hint(plugin), INSTALLED_WORDS, control) {
            Item::Row(row) => calm::calmed(Item::Row(super::Row { calm: true, flip: Some(flip), ..row })),
            other => other,
        };
        let under = open.then(|| {
            named(self.plugin_detail(plugin, window, cx), {
                let name = format!("plugin-detail-{id}");
                move || name
            })
            .into_any_element()
        });
        calm::ListLine::new(line).probe(format!("plugin-card-{id}")).under(under)
    }

    /// What stands under an open plugin: what it does, whole, where it comes from and which version, why it is not on, its buttons, and its settings.
    fn plugin_detail(&self, plugin: &PluginSummary, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = plugin.id.clone();
        let stacked = Self::plugins_stacked(window);
        let (offers_reload, offers_logs) = plugin_words::offers(&plugin.status, self.plugins.logged.contains(&plugin.id));
        let has_settings = !plugin.settings.is_empty() || super::scene_rows::gives_scenes(&crate::chat_ui::backdrops::all(), &plugin.id) || Self::offers_surfaces(plugin);
        let mut detail = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .px(px(controls::MD))
            .pb(px(controls::MD))
            .text_size(px(12.0))
            .line_height(px(17.0))
            .text_color(theme.text_dim);
        if !plugin.description.trim().is_empty() {
            detail = detail.child(SharedString::from(plugin.description.clone()));
        }
        // A plugin that comes with Cursio says so in a quiet chip of its own: where it comes from is no state of it but the kind of it.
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
                    .font_weight(crate::theme::medium())
                    .text_color(theme.text_dim)
                    .bg(theme.text_faint.opacity(0.14))
                    .child(SharedString::from(tr!("Included"))),
                {
                    let name = format!("plugin-included-{id}");
                    move || name
                },
            )
        });
        // No record names where the plugin came from (it was put in the folder by hand, or by an install that kept none): said as it is, and never guessed.
        let unrecorded = (plugins_review::Origin::of(plugin) == plugins_review::Origin::NotRecorded).then(|| {
            named(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(tr!("Source not recorded"))), {
                let name = format!("plugin-unrecorded-{id}");
                move || name
            })
        });
        if !plugin.version.is_empty() || included.is_some() || unrecorded.is_some() {
            detail = detail.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .when(!plugin.version.is_empty(), |row| row.child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(plugin.version.clone()))))
                    .children(included)
                    .children(unrecorded),
            );
        }
        // What a plugin declares is said under its name for every plugin, so that it is known before the plugin is turned on and after, and not only on the card that asks; a plugin that comes with Cursio is turned on
        // with no card, so here is the one place that says it.
        let mut declared = plugins_page::declared_lines(
            theme,
            plugin,
            [format!("plugin-declares-{id}"), format!("plugin-places-{id}"), format!("plugin-files-{id}"), format!("plugin-messages-{id}"), format!("plugin-blocks-{id}")],
        );
        declared.extend(plugins_page::access_line(theme, plugin, format!("plugin-access-{id}")));
        if !declared.is_empty() {
            detail = detail.child(div().flex().flex_col().gap(px(2.0)).children(declared));
        }
        // What went wrong stands under the name already, and here whole only when that line had to be cut; then what a plugin that changed has to say, and why this Cursio will not turn it on.
        if let Some(line) = plugin_words::failure_line(&plugin.status).filter(|line| cut_under_the_name(line)) {
            detail = detail.child(div().text_color(theme.danger).child(SharedString::from(line)));
        }
        if matches!(plugin.status, PluginStatus::NeedsApproval) {
            // Luau code is not built, so what changed is its code and there is no build to blame.
            let words = if plugin.kind == crate::plugin_proto::PluginKind::Luau {
                tr!("Its manifest or its code changed since you turned it on. Turn it on again to approve the change.")
            } else {
                tr!("Its manifest or its program changed since you turned it on (a new build changes the program). Turn it on again to approve the change.")
            };
            detail = detail.child(div().text_color(theme.warn).child(words));
        }
        if let Some(words) = plugin.cannot_turn_on.as_deref() {
            detail = detail.child(named(div().text_color(theme.warn).child(SharedString::from(words.to_string())), {
                let name = format!("plugin-cannot-turn-on-{id}");
                move || name
            }));
        }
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
        let change_id = id.clone();
        let change = named(
            widgets::button(SharedString::from(format!("plugin-change-btn-{id}")), tr!("Change with an agent"), Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_do(PluginDo::Change(change_id.clone()), cx))),
            {
                let name = format!("plugin-change-{id}");
                move || name
            },
        );
        // A plugin that comes with Cursio has no Remove: its folder is the app's, so only the switch is the person's.
        let remove_id = id.clone();
        // A removal that was said yes to waits on the button that asked for it, and says why the plugin stayed under its buttons.
        let removal = self.plugins.removals.get(&id);
        let removing = removal == Some(&Removal::Working);
        let remove = named(
            widgets::button(SharedString::from(format!("plugin-remove-btn-{id}")), if removing { tr!("Removing\u{2026}") } else { tr!("Remove") }, Kind::Quiet, theme)
                .disabled(removing)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_ask_remove(&remove_id, cx))),
            {
                let name = format!("plugin-remove-{id}");
                move || name
            },
        );
        // A plugin whose folder is not known (a server from before it said so) cannot be copied for an agent.
        let offers_change = !plugin.dir.is_empty();
        if offers_reload || offers_logs || offers_change || !plugin.included {
            detail = detail.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .when(offers_reload, |buttons| buttons.child(reload))
                    .when(offers_logs, |buttons| buttons.child(logs))
                    .when(offers_change, |buttons| buttons.child(change))
                    .when(!plugin.included, |buttons| buttons.child(remove)),
            );
        }
        if let Some(Removal::Stayed(why)) = removal {
            detail = detail.child(named(div().text_color(theme.danger).child(SharedString::from(why.clone())), {
                let name = format!("plugin-remove-stayed-{id}");
                move || name
            }));
        }
        if let Some(provenance) = self.plugin_card_provenance(plugin, cx) {
            detail = detail.child(provenance);
        }
        if has_settings {
            // The row `Scene` of a plugin that gives scenes comes first, above the settings that the plugin declares (`Scene parallax` among them).
            let scene = self.plugin_scene_row(&id, stacked, cx);
            // What the plugin offers to put in the window (its list at the side, its sections of the Board) is the person's choice here, under the scene and above the settings that the plugin declares.
            let offers = self.plugin_surface_rows(plugin, stacked, cx);
            let rows: Vec<AnyElement> =
                scene.into_iter().chain(offers).chain(plugin.settings.iter().map(|setting| self.plugin_setting(&id, setting, window, cx))).collect();
            detail = detail.child(div().w_full().flex().flex_col().gap(px(controls::SM)).pt(px(controls::XS)).children(rows));
        }
        detail
    }

    /// The catalogue as one card of lines, narrowed to what is typed in the field above it (the name, the id or the words of an entry hold it); nothing while no entry is left.
    pub(super) fn plugins_catalogue(&self, cx: &mut Context<Self>) -> Option<Item> {
        let typed = self.plugins.install_field.as_ref().map(|field| field.read(cx).text().trim().to_lowercase()).unwrap_or_default();
        let held = |entry: &&CatalogEntry| typed.is_empty() || [&entry.id, &entry.name, &entry.description].iter().any(|text| text.to_lowercase().contains(&typed));
        let shown: Vec<&CatalogEntry> = self.plugins.catalog_entries.iter().filter(held).collect();
        if shown.is_empty() {
            return None;
        }
        let lines = shown.into_iter().map(|entry| self.catalogue_line(entry, cx)).collect();
        Some(self.calm_list(tr!(CATALOGUE_TITLE), CATALOGUE_WORDS, lines))
    }

    /// One entry of the catalogue: its name, what it does under it, and the one button (or, for a plugin that is here and up to date, the word that says so).
    fn catalogue_line(&self, entry: &CatalogEntry, cx: &mut Context<Self>) -> calm::ListLine {
        let theme = self.theme;
        let id = entry.id.clone();
        let have = self.plugins.list.iter().find(|plugin| plugin.id == id);
        let installed = have.is_some();
        let behind = have.is_some_and(|plugin| plugin.behind);
        let working = |what: String| self.plugins.progress.as_ref().is_some_and(|progress| !progress.done && progress.what == what);
        let installing_this = working(format!("install:{id}")) || working(format!("install:{}", entry.source));
        let updating_this = working(format!("update:{id}"));
        let offer = offer(installed, behind, installing_this, updating_this);
        let (source, reference, btn_id) = (entry.source.clone(), entry.reference.clone(), id.clone());
        // A plugin that is here and up to date has its state said in a word, as the list of installed plugins says `Update available`; the button is for what can be done.
        let act: AnyElement = if offer == Offer::Here {
            named(div().flex_none().whitespace_nowrap().text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Installed")), {
                let name = format!("catalog-installed-{id}");
                move || name
            })
            .into_any_element()
        } else {
            let label = match offer {
                Offer::Installing => tr!("Installing\u{2026}"),
                Offer::Updating => tr!("Updating\u{2026}"),
                Offer::Update => tr!("Update"),
                Offer::Install | Offer::Here => tr!("Install"),
            };
            let button = named(
                widgets::button(SharedString::from(format!("catalog-install-btn-{id}")), label, Kind::Secondary, theme)
                    .disabled(matches!(offer, Offer::Installing | Offer::Updating))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if behind {
                            this.plugins.progress = Some(PluginProgressState {
                                what: format!("update:{btn_id}"),
                                text: tr_f!("Updating {update_id}\u{2026}", update_id = btn_id),
                                done: false,
                                error: false,
                            });
                            this.plugin_do(PluginDo::Update(btn_id.clone()), cx);
                        } else {
                            this.plugins.progress = Some(PluginProgressState {
                                what: format!("install:{btn_id}"),
                                text: tr_f!("Installing {btn_id}\u{2026}", btn_id = btn_id),
                                done: false,
                                error: false,
                            });
                            this.plugin_do(PluginDo::Install { source: source.clone(), ref_: reference.clone() }, cx);
                        }
                    })),
                {
                    let name = format!("catalog-install-{id}");
                    move || name
                },
            );
            // The press on the button is the button's: it does not open the line.
            div().flex_none().on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation()).child(button).into_any_element()
        };
        let key = catalogue_key(&id);
        let open = self.plugins.open.contains(&key);
        let control = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(act)
            .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint));
        let hint = (!entry.description.trim().is_empty()).then(|| (SharedString::from(plugin_words::cut(&entry.description, calm::HINT_CHARS_MOST)), theme.text_dim));
        let (this, flip_key) = (cx.entity(), key);
        let flip: Flip = Rc::new(move |_: &ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
            let key = flip_key.clone();
            this.update(cx, |this, cx| this.plugin_toggle_card(&key, cx))
        });
        let line = match self.row_told(kept(&entry.name), hint, CATALOGUE_WORDS, control) {
            Item::Row(row) => calm::calmed(Item::Row(super::Row { calm: true, flip: Some(flip), ..row })),
            other => other,
        };
        // Under an open line: what the plugin does, whole, and where it is got from.
        let under = open.then(|| {
            named(
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(controls::XS))
                    .px(px(controls::MD))
                    .pb(px(controls::MD))
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(entry.description.clone()))
                    .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(crate::plugin_proto::short_source_url(&entry.source, None))))
                    // Installing and turning on are two steps: what is installed waits off, and its row in the list above is where it is looked at and turned on.
                    .when(!installed, |lines| {
                        lines.child(named(div().text_size(px(11.5)).text_color(theme.text_faint).child(tr!("Installing it does not turn it on.")), {
                            let name = format!("catalog-note-{id}");
                            move || name
                        }))
                    }),
                {
                    let name = format!("catalog-detail-{id}");
                    move || name
                },
            )
            .into_any_element()
        });
        calm::ListLine::new(line).probe(format!("catalog-line-{id}")).under(under)
    }

    /// The rows behind `More` of the page: reading every plugin again, and looking at where each came from for a newer one.
    pub(super) fn plugins_more_rows(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let busy_check = self.plugins.progress.as_ref().is_some_and(|progress| !progress.done && progress.what == "outdated");
        let reload = named(
            widgets::button("plugins-reload-all", tr!("Reload"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_do(PluginDo::ReloadAll, cx))),
            || "plugins-reload-all".to_string(),
        );
        let check = named(
            widgets::button("plugins-check-updates-btn", if busy_check { tr!("Checking\u{2026}") } else { tr!("Check") }, Kind::Secondary, self.theme)
                .disabled(busy_check)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.plugins.progress =
                        Some(PluginProgressState { what: "outdated".to_string(), text: tr!("Checking for updates\u{2026}").to_string(), done: false, error: false });
                    this.plugin_do(PluginDo::CheckUpdates, cx);
                })),
            || "plugins-check-updates".to_string(),
        );
        // What a person who writes a plugin needs (the places a plugin may fill, the data they take) is the page of the docs, not a page of Settings.
        let authors = named(
            widgets::button("plugins-authors-btn", tr!("Open"), Kind::Secondary, self.theme).on_click(cx.listener(|_, _: &ClickEvent, _, cx| crate::guide::open_doc(AUTHORS_FILE, cx))),
            || "plugins-authors".to_string(),
        );
        vec![
            self.calm_row(calm::Row::new(tr!("Reload all")).hint(tr!("Reads every plugin from its folder again")).words(RELOAD_WORDS), reload),
            self.calm_row(calm::Row::new(tr!("Check for updates")).hint(tr!("Looks at where each plugin came from")).words(CHECK_WORDS), check),
            self.calm_row(calm::Row::new(tr!("For plugin authors")).hint(tr!("How a plugin is written and what it may fill")).words(AUTHORS_WORDS), authors),
        ]
    }

    /// The row that asks an agent to write a plugin: the second way to add one, under the field that takes a link.
    pub(super) fn plugins_new_row(&self, cx: &mut Context<Self>) -> Item {
        let new = named(
            widgets::button("plugins-new", tr!("Create"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugin_do(PluginDo::New, cx))),
            || "plugins-new".to_string(),
        );
        self.calm_row(calm::Row::new(tr!("Write one")).hint(tr!("An agent writes it for you")).words(NEW_WORDS), new)
    }
}

/// The words that find the rows of the page that are not lists.
pub(super) const NEW_WORDS: &str = "plugins plugin new write agent create";
pub(super) const RELOAD_WORDS: &str = "plugins reload all folder read again";
pub(super) const CHECK_WORDS: &str = "plugins check updates outdated newer repository";
pub(super) const AUTHORS_WORDS: &str = "plugins plugin authors author write writing docs documentation guide places place limits permission capabilities manifest luau api";
/// The page of the docs that tells a plugin's author everything: the manifest, the code's entry points and the places of the window a plugin may fill.
pub(super) const AUTHORS_FILE: &str = "docs/plugins.md";

#[cfg(test)]
mod cut_under_the_name_tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::testkit::i18n::forced::speak;

    /// A failure is told under the plugin's name, cut by `cut_hint` for the language of the window, and again whole in the open line only where that cut took something away.
    #[test]
    fn the_open_line_of_a_plugin_tells_what_failed_again_only_where_the_line_under_its_name_was_cut() {
        for lang in [Lang::En, Lang::Ru] {
            let _speaking = speak(lang);
            for letters in 1..=3 * calm::HINT_CHARS_MOST {
                let line = "x".repeat(letters);
                let cut = calm::cut_hint(&line).ends_with('\u{2026}');
                assert_eq!(cut_under_the_name(&line), cut, "{lang:?}, a line of {letters} letters: the line under the name was cut: {cut}");
            }
        }
    }
}
