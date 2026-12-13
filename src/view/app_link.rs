//! The sheet that asks before a link opens another program (`links::apps`, the setting `app_links`, `App links`): a card at the foot of
//! the pane that names the kind of link and the address, and has three answers, `Open`, `Always open this kind` and `Cancel`. It is drawn in the
//! pane that the link is in, as the card of a paste that asks first is (`paste_confirm_view`), and Return and Escape answer it while it is up.
//!
//! `Always open this kind` keeps the link's scheme in the list of trusted kinds (`links::apps::trust`, which the window saves in `state.json`), so
//! that the next link of that kind opens at once while the setting is `Ask first`; Settings, Terminal, `Trusted links` lists the kinds and takes
//! each off again.

use super::*;
use crate::links::apps::{self, Door};
use crate::design::{Form, Shaped};

/// What the sheet says over the address.
pub(crate) const TITLE: &str = tr_const!("Open this link in another program?");
/// The three answers.
pub(crate) const OPEN: &str = tr_const!("Open");
pub(crate) const ALWAYS: &str = tr_const!("Always open this kind");
pub(crate) const CANCEL: &str = tr_const!("Cancel");

/// A link that a press asked to open, waiting for an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingLink {
    /// The address as the program wrote it: what is opened.
    pub(crate) uri: String,
    /// Its scheme in lower case: what the sheet names and `Always open this kind` keeps.
    pub(crate) scheme: String,
}

impl TerminalView {
    /// What a press on a link that is not a file of this Mac does: the web opens (in the browser of the system, or in a tab of Cursio's own Browser when the setting
    /// `web_links` says so: the window does that, as it opens a file, because a pane knows no tabs), and a link to another program does what `links::apps::door` says for
    /// the setting and the trusted kinds (opens, asks in the sheet, or nothing).
    pub(super) fn open_link(&mut self, uri: &str, cx: &mut Context<Self>) {
        match apps::door(self.app_links, &apps::trusted(), uri) {
            Door::Open if links::goes_to_cursio(self.web_links, uri) => {
                cx.emit(TerminalViewEvent::OpenWebLink(uri.trim().to_string()));
            }
            Door::Open => links::open(uri, cx),
            Door::Ask => {
                if let Some(scheme) = apps::scheme_of(uri) {
                    self.pending_link = Some(PendingLink { uri: uri.to_string(), scheme });
                    cx.notify();
                }
            }
            Door::Refuse => {}
        }
    }

    /// What a press on a link does, from the word of the link and the file it names: a path of a file that is there is the window's to open (in the viewer, at its line: it is never given
    /// to `open`, which would hand a plain word to the system), and any other link is `open_link`'s. A Command-click and a pick from the list of the links on the screen come here alike.
    pub(super) fn open_target(&mut self, uri: &str, file: Option<&links::FileAt>, cx: &mut Context<Self>) {
        match file {
            Some(file) => cx.emit(TerminalViewEvent::OpenFile { path: file.path.clone(), line: file.line }),
            None => self.open_link(uri, cx),
        }
    }

    /// Whether a link that `links::link_at` found is one that a press may do something with: a file of this Mac, or an address that is not refused
    /// (the setting `Never` and the schemes that are never opened leave a link as plain text).
    pub(super) fn link_is_live(&self, link: &Link) -> bool {
        link.file.is_some() || apps::door(self.app_links, &apps::trusted(), &link.uri) != Door::Refuse
    }

    /// `Open`, or with `always` `Always open this kind`: the address is opened, and the kind is kept as trusted.
    pub fn confirm_link(&mut self, always: bool, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_link.take() else { return };
        if always && apps::trust(&pending.scheme) {
            cx.emit(TerminalViewEvent::LinkTrusted);
        }
        links::open(&pending.uri, cx);
        cx.notify();
    }

    /// `Cancel`, or Escape: nothing is opened.
    pub fn cancel_link(&mut self, cx: &mut Context<Self>) {
        if self.pending_link.take().is_some() {
            cx.notify();
        }
    }

    /// The sheet, over the foot of the pane, while a link waits for an answer.
    pub(super) fn app_link_sheet(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(pending) = self.pending_link.as_ref() else {
            probe::forget_named("app-link");
            return None;
        };
        let theme = self.theme;
        // The two buttons that are not the answer have no fill at rest: they stand on the sheet, which is what floats, so their edge is that fill's.
        let rim = design::edge_on(&theme, design::fill(&theme, Tone::Floating));
        let kind = SharedString::from(crate::os_words::by_system(|| tr_f!("{}: links open another program on this Mac.", pending.scheme), || tr_f!("{}: links open another program on this PC.", pending.scheme)));
        let address = SharedString::from(apps::shown(&pending.uri));
        let cancel = probe::named(
            crate::controls::fade_fill(
                div()
                    .id("app-link-cancel")
                    .px(px(12.0))
                    .py(px(5.0))
                    .shaped(Form::Chip)
                    .border_1()
                    .border_color(rim)
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .cursor_pointer(),
                theme.pill_hover,
            )
            .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.cancel_link(cx);
                    }),
                )
                .child(tr!(CANCEL)),
            || "app-link-cancel".to_string(),
        );
        let always = probe::named(
            crate::controls::fade_fill(
                div()
                    .id("app-link-always")
                    .px(px(12.0))
                    .py(px(5.0))
                    .shaped(Form::Chip)
                    .border_1()
                    .border_color(rim)
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .cursor_pointer(),
                theme.pill_hover,
            )
            .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.confirm_link(true, cx);
                    }),
                )
                .child(tr!(ALWAYS)),
            || "app-link-always".to_string(),
        );
        let open = probe::named(
            div()
                .id("app-link-open")
                .px(px(12.0))
                .py(px(5.0))
                .shaped(Form::Chip)
                .bg(theme.pick)
                .text_size(px(12.5))
                .text_color(theme.on_pick)
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.confirm_link(false, cx);
                    }),
                )
                .child(tr!(OPEN)),
            || "app-link-open".to_string(),
        );
        let card = div()
            .id("app-link-sheet")
            .w(px(460.0))
            .max_w(gpui_kit::relative(0.92))
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .shaped(Form::Panel)
            .tone(&theme, Tone::Floating)
            .text_size(px(13.0))
            .text_color(theme.text)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().font_weight(FontWeight::BOLD).child(tr!(TITLE)))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(kind))
            .child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .shaped(Form::Chip)
                    .tone(&theme, Tone::Sunken)
                    .font_family(self.font_family.clone())
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .child(probe::named(div().child(address), || "app-link-address".to_string())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(2.0))
                    .child(div().text_size(px(11.0)).text_color(theme.text_faint).child(tr!("Enter to open \u{b7} Esc to cancel")))
                    .child(div().flex().gap(px(8.0)).child(cancel).child(always).child(open)),
            );
        Some(
            div()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(14.0))
                .flex()
                .justify_center()
                .child(probe::named(card, || "app-link-sheet".to_string()))
                .into_any_element(),
        )
    }
}
