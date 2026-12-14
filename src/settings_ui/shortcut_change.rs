//! The quiet line of the Keyboard page about default keys that an update changed (`keymap::shipped`, his A1404: keep what he set).
//!
//! While some wait for an answer the page opens with one strip (`banner.rs`): `N shortcuts changed in the last update`, the list of them with the key each had and the key it has side by
//! side, a key that the new default shares with a command the person set marked, and the two buttons that the line at the foot of the window has (`Keep previous`, `Use new`). It does not go
//! away until it is answered, and it never comes back as a pop-up. After an answer the strip says what was done, with Undo, until another edit of those commands makes Undo unsafe. The answer
//! is the same as the foot line's (`keymap::shipped::answer`); the keys are written as the rest of the page writes them (`pick`).

use super::banner::Banner;
use super::*;
use crate::keymap::edit::Token;
use crate::keymap::moved::Keyboard;
use crate::keymap::shipped::{self, Answer, Change};

/// The most commands that the strip lists; the rest is counted, so that an update that changed forty keys does not make a page of them.
const LIST_MOST: usize = 6;

/// How wide the name of a command is in the list, so that the old keys of every row start at one place.
const NAME_WIDTH: f32 = 168.0;

impl SettingsView {
    /// The strip at the top of the page while changes wait for an answer, or says what the last answer did and offers Undo. None otherwise, and in a window that keeps its data apart.
    pub(super) fn shortcut_change_banner(&self, cx: &mut Context<Self>) -> Option<Item> {
        let theme = self.theme;
        let waiting = shipped::waiting(&self.config.keys);
        if !waiting.is_empty() {
            let more = waiting.len().saturating_sub(LIST_MOST);
            let mut rows: Vec<AnyElement> = waiting.iter().take(LIST_MOST).map(|change| self.shortcut_row(change)).collect();
            if more > 0 {
                rows.push(div().text_size(px(13.0)).line_height(px(18.0)).text_color(theme.text_dim).child(SharedString::from(tr_f!("and {} more", more))).into_any_element());
            }
            let keep = named(
                widgets::button("keys-shortcut-keep", tr!("Keep previous"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.shortcut_answer(Answer::Keep, cx))),
                || "keys-shortcut-keep".to_string(),
            );
            let new = named(
                widgets::button("keys-shortcut-use", tr!("Use new"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.shortcut_answer(Answer::Use, cx))),
                || "keys-shortcut-use".to_string(),
            );
            return Some(Item::Banner(Banner {
                name: "shortcut-change",
                ink: theme.text,
                title: shipped::count_words(waiting.len()).into(),
                words: Vec::new(),
                rows,
                actions: vec![keep.into_any_element(), new.into_any_element()],
            }));
        }
        let done = shipped::undoable(&self.config.keys)?;
        let undo = named(
            widgets::button("keys-shortcut-undo", tr!("Undo"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.shortcut_undo(cx))),
            || "keys-shortcut-undo".to_string(),
        );
        Some(Item::Banner(Banner {
            name: "shortcut-answered",
            ink: theme.text,
            title: shipped::answered_words(done.how).into(),
            words: Vec::new(),
            rows: Vec::new(),
            actions: vec![undo.into_any_element()],
        }))
    }

    /// One command of the list: its name, the keys it had and the keys it has, side by side, and where the new key is also a key that the person set for another command, a mark that says which.
    fn shortcut_row(&self, change: &Change) -> AnyElement {
        let theme = self.theme;
        let name = change.row().map_or(change.id, |row| row.title());
        let caps = |words: &[String]| {
            let keys: Vec<AnyElement> = words
                .iter()
                .filter_map(|word| Token::parse(word))
                .map(|token| controls::keys_over(&token.glyphs(), theme.text_faint, design::hover(&theme, Tone::Ground)).into_any_element())
                .collect();
            div().flex_none().flex().items_center().gap(px(controls::SM)).children(keys)
        };
        let new = if change.new.is_empty() { div().text_size(px(13.0)).text_color(theme.text_dim).child(tr!("No key")) } else { caps(&change.new) };
        let marks: Vec<AnyElement> = change
            .shared
            .iter()
            .map(|shared| {
                let key = Token::parse(&shared.key).map(|token| token.glyphs()).unwrap_or_default();
                let other = crate::keymap::table::row_of(shared.with).map_or(shared.with, |row| row.title());
                let mark = div().text_size(px(12.0)).text_color(theme.warn).child(SharedString::from(tr_f!("{key} is also {command}", key = key, command = other)));
                named(mark, || format!("shortcut-change-shared-{}-{}", change.id, shared.with)).into_any_element()
            })
            .collect();
        // The mark of a shared key stands under the keys of its own command, one step in from the name, so that it reads as a line of that command and not as one of the next.
        let line = div()
            .w_full()
            .min_h(px(controls::HIT))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(controls::SM))
            .child(div().w(px(NAME_WIDTH)).flex_none().truncate().text_size(px(13.0)).text_color(theme.text).child(name))
            .child(caps(&change.old))
            .child(div().flex_none().text_size(px(13.0)).text_color(theme.text_faint).child("\u{2192}"))
            .child(new);
        let marks = marks.into_iter().map(|mark| div().w_full().pl(px(NAME_WIDTH + controls::SM)).pb(px(controls::XS)).child(mark));
        named(div().w_full().flex().flex_col().child(line).children(marks), || format!("shortcut-change-row-{}", change.id)).into_any_element()
    }

    /// `Keep previous` or `Use new` on the page: the answer is the foot line's (`shipped::answer`), and the keys that it writes are written as the page writes any key.
    fn shortcut_answer(&mut self, how: Answer, cx: &mut Context<Self>) {
        let Some(done) = shipped::answer(how, &shipped::path(), env!("CARGO_PKG_VERSION"), Keyboard::here(), &self.config.keys) else { return };
        if !done.lines.is_empty() {
            self.pick(Pick::Keys(done.lines), cx);
        }
        cx.notify();
    }

    /// Undo of the answer: the keys are as the file had them and the changes wait again.
    fn shortcut_undo(&mut self, cx: &mut Context<Self>) {
        let Some(before) = shipped::undo(&shipped::path(), &self.config.keys) else { return };
        if !before.is_empty() {
            self.pick(Pick::Keys(before), cx);
        }
        cx.notify();
    }
}
