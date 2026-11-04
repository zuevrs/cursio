//! The About page of the settings: which version of Cursio runs, whether a newer one is out (and the button that opens its download page),
//! and the switch of the daily look for one (`check_updates`). It is the last page of the list. What it says of a newer version is what the
//! window's check found and kept in `update.json` (`update_check.rs`); the page reads that file when the window opens and when the page is
//! opened, and never while it is drawn. The Agents page is told what that file says of the agents the same way (`About::agents`).

use super::*;
use crate::catalogue::Entry;
use crate::update_check::{self, Record};
use crate::welcome::stand::Stand;
use gpui_kit::ClipboardItem;

/// What the switch's row says under its title: what is asked, of whom and when. The Welcome says the same in a line of its own.
pub(super) const LOOK_DETAIL: &str = "Once a day when Cursio starts, it asks GitHub, npm and your agents' download pages which versions are newest";

/// What the row `Settings file` says under its title, and what a search for it is matched against (`build132_rex_small_parity` t2, b649).
pub(super) const SETTINGS_FILE_DETAIL: &str = "The file these settings are kept in; copy where it is to open it in an editor";
pub(super) const SETTINGS_FILE_WORDS: &str = "settings file path copy config toml location where folder cursio editor open find paste clipboard";

/// An agent that has a newer version out, as the Agents page tells it under the agent's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AgentNewer {
    pub(super) vendor: crate::vendors::VendorId,
    /// The version that runs, and the newest.
    pub(super) installed: String,
    pub(super) newest: String,
    /// The line that updates it, which the page's `Update` types into a new tab (none: told, with no button).
    pub(super) line: Option<&'static str>,
}

impl AgentNewer {
    /// The quiet line after the name: `2.1.9 is out, you have 2.1.2`.
    pub(super) fn sentence(&self) -> String {
        format!("{} is out, you have {}", self.newest, self.installed)
    }

    /// The same words as they are drawn: `you have 2.1.2` is held together by non-breaking spaces, so that a row too narrow for the
    /// whole line breaks it after `out,` and never leaves the version alone on a line of its own.
    pub(super) fn drawn(&self) -> String {
        format!("{} is out, you\u{a0}have\u{a0}{}", self.newest, self.installed)
    }
}

/// What the page knows of the versions.
pub(super) struct About {
    /// The version that runs: the one of this build.
    pub(super) installed: String,
    /// The newest version that the check found, when it is newer than the one that runs, and the address of the page that has it.
    pub(super) newer: Option<(String, String)>,
    /// The agents that the check found a newer version of, in the order of the Agents page (the page's own lines).
    pub(super) agents: Vec<AgentNewer>,
    /// Whether the path of the settings file was copied by the page's button since the page was opened: the button says `Copied` then. `read`
    /// starts it again, and the page is read whenever it is opened, so a page that is opened again says `Copy path` again.
    pub(super) path_copied: bool,
}

impl About {
    /// What the file of the check says now. A build that asks nothing (no repository is told), a switch that is off and a file that names
    /// no newer version give no newer one.
    pub(super) fn read(config: &Config) -> About {
        let installed = env!("CARGO_PKG_VERSION").to_string();
        let repo = if config.check_updates() { update_check::release_repo() } else { None };
        let Some(repo) = repo else { return About { installed, newer: None, agents: Vec::new(), path_copied: false } };
        let record = Record::load(&Record::path());
        let newer = record.newer_than(&installed).map(|newest| (newest.to_string(), update_check::latest_url(&repo)));
        let agents = update_check::agents::newer(&record)
            .into_iter()
            .map(|found| AgentNewer { vendor: found.vendor, installed: found.installed, newest: found.newest, line: found.vendor.spec().update_line })
            .collect();
        About { installed, newer, agents, path_copied: false }
    }
}

impl SettingsView {
    /// The newer version and its page, while the switch is on (a switch that was just turned off takes the row at once).
    fn about_newer(&self) -> Option<&(String, String)> {
        self.about.newer.as_ref().filter(|_| self.config.check_updates())
    }

    /// What the Agents page says under the row of this agent, while the switch is on: the agent is the row's by its name (as the page knows
    /// which of the first screen's agents a row is), never one of the person's own and never one that is not here (a record that the last
    /// look made may still name an agent that was taken off since).
    pub(super) fn agent_newer(&self, entry: &Entry, stand: Stand) -> Option<&AgentNewer> {
        if entry.own || stand == Stand::NotInstalled || !self.config.check_updates() {
            return None;
        }
        let vendor = crate::vendors::VendorId::from(super::agents_page::follows(entry)?);
        self.about.agents.iter().find(|one| one.vendor == vendor)
    }

    /// The rows of the page, in one card: the version that runs, a newer one when it was found, and the switch.
    pub(super) fn about_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let version = named(
            div().text_size(px(13.0)).text_color(theme.text_dim).child(SharedString::from(self.about.installed.clone())),
            || "about-version".to_string(),
        );
        let mut items = vec![self.row("Version", "", "about version build number cursio release which", version)];
        if let Some((newest, url)) = self.about_newer().cloned() {
            let update = named(
                widgets::button("about-update", "Update", Kind::Secondary, theme)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| crate::links::open(&url, cx))),
                || "about-update".to_string(),
            );
            let told = Some((SharedString::from(format!("{} \u{2192} {newest}", self.about.installed)), theme.text_dim));
            items.push(self.row_told("A newer version is out", told, "update newer new version download release latest available upgrade", update));
        }
        let look = self.switch("update-check", self.config.check_updates(), Pick::CheckUpdates, cx);
        items.push(self.row(
            "Look for updates",
            LOOK_DETAIL,
            "update updates check look github npm agents agent release version versions newest newer once a day start automatic network ask off on switch",
            look,
        ));
        // The path is not written on the page: it is the person's own folder (and a throwaway one in a script), so a picture of the page would
        // change with the machine. The button puts it on the clipboard.
        let copy = named(
            widgets::button("about-copy-settings-path", if self.about.path_copied { "Copied" } else { "Copy path" }, Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_settings_path(cx))),
            || "about-copy-settings-path".to_string(),
        );
        items.push(self.row("Settings file", SETTINGS_FILE_DETAIL, SETTINGS_FILE_WORDS, copy));
        items
    }

    /// The path of the settings file (`config::config_path`) is put on the clipboard, the same line that the palette's `Copy settings path` copies.
    pub(super) fn copy_settings_path(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(crate::config::config_path_text()));
        self.about.path_copied = true;
        cx.notify();
    }

    /// What a search looks through on the page: the same rows, without building a control.
    pub(super) fn about_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let mut entries = vec![("Version", String::new(), "about version build number cursio release which", None)];
        if let Some((newest, _)) = self.about_newer() {
            entries.push((
                "A newer version is out",
                format!("{} \u{2192} {newest}", self.about.installed),
                "update newer new version download release latest available upgrade",
                None,
            ));
        }
        entries.push((
            "Look for updates",
            LOOK_DETAIL.to_string(),
            "update updates check look github npm agents agent release version versions newest newer once a day start automatic network ask off on switch",
            None,
        ));
        entries.push(("Settings file", SETTINGS_FILE_DETAIL.to_string(), SETTINGS_FILE_WORDS, None));
        entries
    }
}
