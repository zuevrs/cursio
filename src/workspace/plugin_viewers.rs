//! The lines `Open with TITLE` that the file viewers of running Luau plugins add to the menu of a file (`[[file_viewers]]`, `plugin_host::file_viewers`): in the Files panel (the menu of a row of the tree and
//! the three dots of the peek) and in a Thread (the menu of a file chip), from ONE resolver, so the two ways in offer the same viewers in the same order for the same file. The file's own `Open`
//! stays where it was and is never replaced; a window that shows another Computer, or a project that lives on one, is offered none, for what is read for a viewer is a file of this Mac. What is pressed is checked
//! again when it is chosen (`Workspace::plugin_view_file`), because the plugin can be turned off while a menu stands open.

use super::plugins::OpenerView;
use super::*;
use crate::chat_ui::ViewerLine;
use crate::plugin_host::file_viewers::{self, Offer, Provider};

/// The words of the line for a viewer: `Open with TITLE`, and the plugin's name after the title when two of the lines carry one title (two plugins that both say `Table`, or a viewer and an opener of the
/// menu), so that the lines can be told apart.
pub(crate) fn view_with_label(offer: &Offer, offers: &[Offer], openers: &[OpenerView]) -> String {
    let alike = offers.iter().map(|other| other.title.as_str()).chain(openers.iter().map(|other| other.title.as_str())).filter(|title| title.eq_ignore_ascii_case(&offer.title)).count();
    if alike > 1 { tr_f!("Open with {} \u{b7} {}", offer.title, offer.plugin_name) } else { tr_f!("Open with {}", offer.title) }
}

/// What the scripts call the line of a viewer in the Files panel's menu: `ctl files-view-with-PLUGIN-VIEWER`.
pub(crate) fn view_with_probe(provider: &Provider) -> String {
    format!("files-view-with-{}-{}", provider.plugin, provider.viewer)
}

/// The lines of a file's menu in the Files panel for `offers`, to stand before "Copy path": each opens the file with that viewer (`Workspace::plugin_view_file`).
pub(super) fn view_with_items(offers: &[Offer], openers: &[OpenerView], this: &gpui_kit::WeakEntity<Workspace>, path: &Path, theme: Theme) -> Vec<PopupMenuItem> {
    offers
        .iter()
        .map(|offer| {
            let (label, name) = (view_with_label(offer, offers, openers), view_with_probe(&offer.provider));
            let (this, path, provider) = (this.clone(), path.to_path_buf(), offer.provider.clone());
            crate::controls::menu_item(move |_, _| {
                let name = name.clone();
                probe::named(controls::menu_line(label.clone(), controls::MenuLook::default(), true, theme), move || name)
            })
            .on_click(move |_, window, cx| {
                this.update(cx, |this, cx| this.plugin_view_file(&provider, &path, window, cx)).ok();
            })
        })
        .collect()
}

impl Workspace {
    /// The viewers that offer to draw the file at `path`: none in a window that shows another Computer or a project that is on one.
    pub(super) fn viewer_offers(&self, path: &Path) -> Vec<Offer> {
        if self.machine.is_some() || self.far.is_some() {
            return Vec::new();
        }
        file_viewers::offers_for(&self.plugins, path)
    }

    /// The same, as a Thread is told of them for the menu of a file chip.
    pub(super) fn viewer_lines_for(&self, path: &Path) -> Vec<ViewerLine> {
        let offers = self.viewer_offers(path);
        offers
            .iter()
            .map(|offer| ViewerLine { plugin: offer.provider.plugin.clone(), viewer: offer.provider.viewer.clone(), label: view_with_label(offer, &offers, &[]) })
            .collect()
    }

    /// A line `Open with TITLE` of a viewer was chosen, in either menu: the peek opens on the file and the viewer is asked to draw it (`preview_ask_viewer`, which looks again at whether the plugin still runs and
    /// still takes this file). Nothing is done in a window that shows another Computer.
    pub(super) fn plugin_view_file(&mut self, provider: &Provider, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.far.is_some() {
            return;
        }
        let name = self.plugins.iter().find(|plugin| plugin.id == provider.plugin).map_or_else(|| provider.plugin.clone(), |plugin| plugins::shown_name(plugin).to_string());
        self.preview_ask_viewer(provider, &name, path, window, cx);
    }
}
