//! The report of the Diagnostics page, read before it is copied. `Preview` makes ONE snapshot of the report (the text that `Copy diagnostics` of the palette puts on the clipboard too: `standing::report_text`, with the
//! home folder written `~` and every key and token taken out), shows all of it in the card, and the button under it copies that very text and no other. A snapshot is made when the person asks for it and
//! never while the page is drawn.
//!
//! A snapshot that stands for something that is no longer so is let go: the look at the computer is made again (the page opened, `Check again`), the plugins are told another way, or the session server stopped
//! hosting them. The card is shut then, and the person has to ask to see the new report. The text that is shown is therefore always the text that a press on `Copy diagnostics` puts on the clipboard.

use super::*;
use crate::doctor::standing::{self, Look, PluginLine};
use gpui_kit::ClipboardItem;

#[cfg(test)]
mod logic_tests;

pub(super) const REPORT_TITLE: &str = tr_const!("Issue report");
const REPORT_ABOUT: &str = tr_const!("Home folder as ~; no keys, tokens or environment.");
const EXACTLY: &str = tr_const!("Exactly this text is copied");
/// What finds the card in a search. The words of its line are here as well, because the card is found as a whole.
pub(super) const REPORT_WORDS: &str =
    "report issue bug problem copy clipboard paste support preview review show sanitized redacted home folder keys tokens environment diagnostics doctor";

/// The tallest the text of the preview stands before it scrolls inside its card: a report is some fifty lines, more than a page of the settings should give to one card.
const TALLEST: f32 = 260.0;

/// The report as it was when `Preview` was pressed, and what it was made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Preview {
    /// What the card shows and what `Copy diagnostics` puts on the clipboard.
    pub(super) text: String,
    /// The look it was made from (`Look::made`), the plugins as the plugin doctor told them, and whether the session server hosted them: a report is stale when any of these has moved.
    made: u64,
    plugins: Vec<PluginLine>,
    hosted: bool,
}

/// The snapshot of the report for this look: the text as `report_text` writes it, which holds nothing of the person's home and no key.
pub(super) fn snapshot(look: &Look, plugins: &[PluginLine], hosted: bool, home: &str) -> Preview {
    Preview { text: standing::report_text(look, plugins, hosted, home), made: look.made, plugins: plugins.to_vec(), hosted }
}

impl SettingsView {
    /// The snapshot, where it still stands for what the page knows: the look it was made from is the look that is held, and the plugins are told as they were.
    pub(super) fn report_shown(&self) -> Option<&Preview> {
        let preview = self.diagnostics.preview.as_ref()?;
        let look = self.diagnostics.seen.as_ref()?;
        (preview.made == look.made && preview.hosted == self.plugins.known && preview.plugins == self.diagnostics.plugins).then_some(preview)
    }

    /// What the report was is not what the page knows any more: the card is shut, and what was copied is of the last report.
    pub(super) fn report_let_go(&mut self) {
        self.diagnostics.preview = None;
        self.diagnostics.copied = false;
    }

    /// `Preview` makes the snapshot and opens the card; `Hide` shuts it. A look that is out waits: its answer would make the snapshot stale at once.
    pub(super) fn report_toggle(&mut self, cx: &mut Context<Self>) {
        if self.report_shown().is_some() {
            self.report_let_go();
            cx.notify();
            return;
        }
        let Some(look) = self.diagnostics.seen.as_ref().filter(|_| !self.diagnostics_is_reading()) else { return };
        let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
        self.diagnostics.preview = Some(snapshot(look, &self.diagnostics.plugins, self.plugins.known, &home));
        self.diagnostics.copied = false;
        cx.notify();
    }

    /// `Copy diagnostics`: the text that the card shows, as it stands, goes on the clipboard. Nothing is made again, so what was read is what was sent.
    pub(super) fn report_copy(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.report_shown() else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(preview.text.clone()));
        self.diagnostics.copied = true;
        cx.notify();
    }

    /// The card of the report: its row with `Preview` (or `Hide`) and, while the snapshot is open, all of its text, and under it what the button copies.
    pub(super) fn report_item(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let shown = self.report_shown();
        let waits = shown.is_none() && (self.diagnostics.seen.is_none() || self.diagnostics_is_reading());
        let button = named(
            widgets::button_of("diagnostics-report-preview", &[tr!("Preview"), tr!("Hide")], usize::from(shown.is_some()), Kind::Secondary, theme)
                .disabled(waits)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.report_toggle(cx))),
            || "diagnostics-report-preview".to_string(),
        );
        let told = Some((SharedString::from(tr!(REPORT_ABOUT)), theme.text_dim));
        let head = match self.row_told(tr!(REPORT_TITLE), told, REPORT_WORDS, button) {
            Item::Row(row) => self.row_line(row, false),
            _ => div().into_any_element(),
        };
        let body = shown.map(|preview| self.report_text_and_foot(preview, cx));
        Item::Card { label: tr!(REPORT_TITLE), #[cfg(test)] words: REPORT_WORDS, body: controls::settings_card(&theme).child(head).children(body).into_any_element() }
    }

    /// The text of the snapshot, a line each, in a box that scrolls where it is tall, and the foot: what the button does, and the button.
    fn report_text_and_foot(&self, preview: &Preview, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let lines = preview.text.lines().map(|line| {
            let line = if line.is_empty() { div().h(px(8.0)) } else { div().child(SharedString::from(line.to_string())) };
            line.w_full().flex_none()
        });
        let text = named(
            div()
                .id("diagnostics-report-text")
                .w_full()
                .max_h(px(TALLEST))
                .overflow_y_scroll()
                .px(px(controls::MD))
                .py(px(controls::SM))
                .flex()
                .flex_col()
                .font_family(mono)
                .text_size(px(11.5))
                .line_height(px(17.0))
                .text_color(theme.text_dim)
                .children(lines),
            || "diagnostics-report-text".to_string(),
        );
        let copy = named(
            widgets::button_of("diagnostics-copy-report", &[tr!("Copy diagnostics"), tr!("Copied")], usize::from(self.diagnostics.copied), Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.report_copy(cx))),
            || "diagnostics-copy-report".to_string(),
        );
        let foot = div()
            .w_full()
            .flex_none()
            .px(px(controls::MD))
            .pt(px(controls::SM))
            .pb(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(theme.text_dim).child(tr!(EXACTLY)))
            .child(copy);
        div().w_full().flex().flex_col().child(text).child(foot)
    }
}
