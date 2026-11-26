//! The rows of the Terminal page that are about links which open another program (build186, l1): `Links that open apps` is the setting
//! (`[terminal] app_links`: ask first, always, never), and `Trusted links` is the list of the kinds that a person answered `Always open this kind`
//! to on the card that a click asks with (`links::apps`, kept in the layout file as `trusted_link_schemes`): one row for each kind, with a Remove,
//! or `No trusted links` when there is none.

use super::*;
use crate::links::apps;

/// What the row of the setting says under its title, and the words a search for it goes by.
pub(super) const APP_LINKS: (&str, &str) = (
    tr_const!("Ask first shows a card with the address; web links and files never ask"),
    "links open apps applications programs scheme url address vscode slack mailto ssh ask first always never confirm card click command terminal pane hyperlink osc 8 safety trusted",
);

/// The words a search for the row of the setting `Open web links in` goes by, beside its name.
pub(super) const WEB_LINKS_WORDS: &str =
    "web links open in browser system default safari chrome cursio tab page address url click pane terminal hyperlink";

/// What a search for the list goes by, beside its name.
pub(super) const TRUSTED_LINKS_WORDS: &str =
    "trusted links kinds schemes always open this kind apps applications vscode slack mailto ssh remove forget stop trusting list";

/// What the empty card says, and what it says to do.
pub(super) const NO_TRUSTED_LINKS: &str = tr_const!("No trusted links");
pub(super) const HOW_TO_TRUST: &str = tr_const!("Choose Always open this kind on the card that a link asks with, and the kind is listed here.");

/// What a row of the list says of a kind: how a link of it begins.
pub(super) fn kind_words(scheme: &str) -> String {
    format!("{scheme}:")
}

impl SettingsView {
    /// The block: its title, and under it the card of the kinds or the card that says there is none. It reads the list as it is each time it
    /// is drawn, so a kind that a pane's card just added is there.
    pub(super) fn trusted_links_block(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let schemes = apps::trusted();
        let list = if schemes.is_empty() {
            self.list_card(vec![div().child(
                controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!(NO_TRUSTED_LINKS), &theme)
                    .hint(tr!(HOW_TO_TRUST))
                    .named("state-trusted-links-empty"),
            )])
        } else {
            self.list_card(self.trusted_link_rows(&schemes, cx))
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(tr!("Trusted links"), tr!("Kinds of link that open another program without asking")))
            .child(named(list, || "trusted-links".to_string()))
    }

    /// A row for each kind: how its links begin, and a Remove at the end of the line.
    fn trusted_link_rows(&self, schemes: &[String], cx: &mut Context<Self>) -> Vec<Div> {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        schemes
            .iter()
            .enumerate()
            .map(|(ix, scheme)| {
                let forget = scheme.clone();
                let slug = crate::probe::slug(scheme, || ix.to_string());
                let (kind_name, remove_name) = (format!("trusted-kind-{slug}"), format!("trusted-link-remove-{slug}"));
                self.list_row()
                    .child(named(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(mono.clone())
                            .text_size(px(12.5))
                            .text_color(theme.text)
                            .child(SharedString::from(kind_words(scheme))),
                        move || kind_name,
                    ))
                    .child(named(
                        widgets::button(("trusted-link-remove", ix), tr!("Remove"), Kind::Quiet, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.forget_trusted_link(&forget, cx))),
                        move || remove_name,
                    ))
            })
            .collect()
    }

    /// The kind is not trusted any more: a link of it asks again (under `Ask first`). The window is told, so that the layout file is written.
    pub(super) fn forget_trusted_link(&mut self, scheme: &str, cx: &mut Context<Self>) {
        if apps::forget(scheme) {
            cx.emit(SettingsEvent::TrustedLinksChanged);
        }
        cx.notify();
    }

    /// What the rows of the links say, for tests and scripts: the setting, and the kinds that are trusted.
    pub(super) fn describe_links(&self) -> String {
        let trusted = apps::trusted();
        format!(
            "  links: open apps {}, trusted {}\n  links: open web in {}\n",
            self.config.terminal.app_links.word(),
            if trusted.is_empty() { "none".to_string() } else { trusted.join(", ") },
            self.config.terminal.web_links.word()
        )
    }
}
