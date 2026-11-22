//! The short list of keys on the first card (t4 of `build103_rex_p3a_moving_in_keys_and_agent`): after a person has moved in from another terminal and some of
//! its keys are in `[keys]` now, the card lists up to five of them, each beside the command it runs in Cursio, and says where the rest are. It is only this
//! card and it is quiet: nothing is shown to a person who moved no key, and nothing on the card is a button. The words are a draft.
//!
//! The keys are looked for in the background when the card opens (`keys_apply::moved_here`: the files of the other terminals are read and set against
//! the config, nothing is written). A card of a test reads nothing of this Mac; a test gives it a list (`set_moved`).

use super::*;
use crate::import::keys_apply::{self, Moved};

/// The most keys the card lists.
pub(crate) const MOST: usize = 5;

/// What the list is called (a draft). It and the note below are the English keys of their texts, which the card asks for where it draws them.
pub(crate) const TITLE: &str = tr_const!("Keys you brought along");

/// Where the rest are (a draft).
pub(crate) const NOTE: &str = tr_const!("The rest are in Settings, Keyboard.");

impl WelcomeView {
    /// The card looks for the keys of the person's other terminals that are Cursio's now, in the background; the list comes when the read has ended.
    pub(super) fn look_for_moved_keys(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let read = cx.background_executor().spawn(async { keys_apply::moved_here(MOST) });
        self._moving = Some(cx.spawn(async move |this, cx| {
            let moved = read.await;
            let _ = this.update(cx, |this, cx| this.set_moved(moved, cx));
        }));
    }

    /// The keys that the card lists, at the most `MOST`; none takes the list away.
    pub(crate) fn set_moved(&mut self, mut moved: Vec<Moved>, cx: &mut Context<Self>) {
        moved.truncate(MOST);
        if self.moved != moved {
            self.moved = moved;
            cx.notify();
        }
    }

    /// What the list says, for tests and scripts: the title, a line for each key (theirs, the command, and the key as Cursio shows it) and where the rest are.
    pub(super) fn describe_moved(&self) -> String {
        if self.moved.is_empty() {
            return String::new();
        }
        let mut out = format!("  keys: {TITLE}\n");
        for key in &self.moved {
            out.push_str(&format!("    {} -> {} ({})\n", key.theirs, key.command, key.glyphs));
        }
        out.push_str(&format!("    {NOTE}\n"));
        out
    }

    /// The list under "What exactly?", or nothing when no key was moved.
    pub(super) fn moved_block(&self) -> Option<AnyElement> {
        if self.moved.is_empty() {
            return None;
        }
        let theme = self.theme;
        let mut list = div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .pt(px(self.gap(8.0, 16.0)))
            .child(div().pb(px(4.0)).text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr!(TITLE)));
        for (ix, key) in self.moved.iter().enumerate() {
            list = list.child(named(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .py(px(2.0))
                    .child(div().flex_none().w(px(112.0)).overflow_hidden().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(key.theirs.clone())))
                    .child(div().flex_none().text_size(px(12.5)).text_color(theme.text_faint).child("\u{2192}"))
                    .child(div().flex_1().min_w_0().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(key.command.clone())))
                    .child(div().flex_none().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(key.glyphs.clone()))),
                move || format!("welcome-key-{ix}"),
            ));
        }
        let note = div().pt(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!(NOTE));
        Some(named(list.child(note), || "welcome-keys".to_string()).into_any_element())
    }
}
