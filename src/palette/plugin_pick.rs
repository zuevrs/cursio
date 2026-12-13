//! The list that a plugin's question offers the person (`ui.pick`, b2918), as the palette draws it.
//!
//! It is a list of the palette as any other is: the rows narrow by what is typed (the title, the quiet line and the plugin's own id), ↑ and ↓ move, a click or ↵ takes a row. What differs is what a take does:
//! it is never run as a command. With one answer a row is the answer. With many (`multiple`) ↵ ticks and unticks the row and the list stays, and the answer is given by the row that ends the list
//! (`Done`, which ↑ from the first row reaches at once) or by ⌘↵ on any row. With `allow_other` the words that are typed stand last as a row of their own, which answers with those words.
//! The window is told the answer as `PaletteEvent::Replied`, and Esc is the usual `Dismiss`: the window turns both into what it tells the server.

use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptItem};
use std::collections::BTreeSet;

/// The type of the lines over the rows of a list that has lines that are only read (`PromptItem::quiet`), and the room that one line is counted to take when the card is fitted to the window.
const LEDE_SIZE: f32 = 12.0;
const LEDE_LINE: f32 = 18.0;
/// The room of the line under the rows that says what the keys do (`Palette::pick_hint`).
const HINT_ROW: f32 = 30.0;

/// What a list of a plugin's question is made of, as the window gives it to the palette.
pub struct Pick {
    /// What is asked: the field says it while nothing is typed.
    pub question: String,
    /// What is said in place of the rows when the list has none (it can only be typed into).
    pub nothing: String,
    /// The rows, in the plugin's order.
    pub items: Vec<PromptItem>,
    /// Many rows may be taken.
    pub multiple: bool,
    /// Words of the person's own may stand in place of a row.
    pub allow_other: bool,
    /// What the row that ends a list of many says (`Done`, when the plugin gave no word).
    pub done: String,
    /// What is typed in the field to begin with.
    pub typed: String,
    /// The picture that a name of a plugin's icon means.
    pub icon_of: fn(&str) -> &'static str,
}

/// What the palette keeps of a list that a plugin asked.
pub(super) struct Picking {
    /// The plugin's own word for each row, by the place of the row among the items.
    ids: Vec<String>,
    multiple: bool,
    allow_other: bool,
    /// The rows that are ticked, by their place among the items: the answer lists them in the plugin's order, whatever order they were ticked in.
    ticked: BTreeSet<usize>,
    done: String,
    /// The lines that are only read (`PromptItem::quiet`), in the order given: they stand over the rows and are no rows.
    lede: Vec<String>,
    /// The row that ⌘↵ takes (`PromptItem::quick`): its place among the items and its title as the line under the rows says it.
    quick: Option<(usize, String)>,
}

impl Picking {
    /// The ids of the ticked rows, in the plugin's order.
    fn ids_ticked(&self) -> Vec<String> {
        self.ticked.iter().filter_map(|at| self.ids.get(*at).cloned()).collect()
    }
}

/// The row of one item.
fn row_of(at: usize, item: &PromptItem, icon_of: fn(&str) -> &'static str) -> Entry {
    let quiet = item.quiet_line();
    Entry {
        choice: Choice::PromptItem(at),
        title: item.title.clone(),
        detail: (!quiet.is_empty()).then_some(quiet),
        // What the plugin calls it and what it said more of are found by the words as well.
        keywords: format!("{} {} {}", item.id, item.subtitle, item.detail),
        urgent: false,
        tint: None,
        show: Show::Nothing,
        copy: None,
        logo: (!item.icon.is_empty()).then(|| icon_of(&item.icon)),
    }
}

/// The row that takes the words that were typed, for a list that allows them. In a list of many it ends the question with the ticked rows as well.
fn other_row(typed: &str, ticked: usize, many: bool) -> Entry {
    let shown = crate::program_status::shown(typed, 60);
    Entry {
        choice: Choice::PromptOther,
        title: tr_f!("Use \u{201c}{text}\u{201d}", text = shown),
        detail: (many && ticked > 0).then(|| tr_n!(ticked, "with {n} picked", "with {n} picked")),
        keywords: String::new(),
        urgent: false,
        tint: None,
        show: Show::Nothing,
        copy: None,
        logo: None,
    }
}

/// The row that ends a list of many: the answer is the rows that are ticked.
fn done_row(done: &str, ticked: usize) -> Entry {
    Entry {
        choice: Choice::PromptDone,
        title: done.to_string(),
        detail: Some(tr_n!(ticked, "{n} picked", "{n} picked")),
        keywords: String::new(),
        urgent: false,
        tint: None,
        show: Show::Nothing,
        copy: None,
        logo: None,
    }
}

impl Palette {
    /// The list of a plugin's question. The field says what is asked while it is empty; what the plugin ticked to begin with (`selected`) is ticked, or, with one answer, the first such row is
    /// the one that the keys are on.
    pub fn picking(pick: Pick, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Pick { question, nothing, items, multiple, allow_other, done, typed, icon_of } = pick;
        // A line that is only read is no row: the rows keep the places that the items have, so that an answer names the item that was meant.
        let entries: Vec<Entry> = items.iter().enumerate().filter(|(_, item)| !item.quiet).map(|(at, item)| row_of(at, item, icon_of)).collect();
        let mut palette = Self::build(entries, tr!("Choose one"), None, Some(nothing), theme, window, cx);
        palette.field.update(cx, |field, cx| field.set_placeholder(question, window, cx));
        let ticked: BTreeSet<usize> = if multiple { items.iter().enumerate().filter(|(_, item)| item.selected).map(|(at, _)| at).collect() } else { BTreeSet::new() };
        let lede = items.iter().filter(|item| item.quiet).map(|item| item.title.clone()).collect();
        let quick = items.iter().enumerate().find(|(_, item)| item.quick && !item.quiet && !multiple).map(|(at, item)| (at, item.title.to_lowercase()));
        palette.picking = Some(Picking { ids: items.iter().map(|item| item.id.clone()).collect(), multiple, allow_other, ticked, done, lede, quick });
        if !typed.is_empty() {
            palette.field.update(cx, |field, cx| field.preset(&typed, window, cx));
        }
        palette.rank_with(&typed);
        if !multiple
            && let Some(lit) = items.iter().position(|item| item.selected && !item.quiet)
            && let Some(at) = palette.rows.iter().position(|row| row.entry.choice == Choice::PromptItem(lit))
        {
            palette.selected = at;
        }
        palette
    }

    /// The lines of a list that are only read (`PromptItem::quiet`), as the block over its rows: the first in the colour of the text, the rest quieter. None for a list that has none.
    pub(super) fn pick_lede(&self) -> Option<gpui_kit::AnyElement> {
        let lede = &self.picking.as_ref()?.lede;
        if lede.is_empty() {
            return None;
        }
        let theme = self.theme;
        Some(
            div()
                .flex_none()
                .w_full()
                .px(px(controls::LG))
                .py(px(controls::SM))
                .flex()
                .flex_col()
                .text_size(px(LEDE_SIZE))
                .children(lede.iter().enumerate().map(|(at, line)| {
                    div().min_h(px(LEDE_LINE)).text_color(if at == 0 { theme.text } else { theme.text_dim }).child(SharedString::from(line.clone()))
                }))
                .into_any_element(),
        )
    }

    /// What the keys do now in a list that has a quick row, as the line under the rows says it: ↵ takes the row that is lit (in the words of that row), and ⌘↵ takes the quick one, unless that is the row that is lit.
    fn pick_hint_parts(&self) -> Option<Vec<(String, String)>> {
        let (quick, quick_words) = self.picking.as_ref()?.quick.as_ref()?;
        let row = self.rows.get(self.selected)?;
        let Choice::PromptItem(at) = row.entry.choice else {
            return None;
        };
        let mut parts = vec![("\u{21b5}".to_string(), row.entry.title.to_lowercase())];
        if at != *quick {
            parts.push((command_key::split().to_string(), quick_words.clone()));
        }
        Some(parts)
    }

    /// The line under the rows of a list that has a quick row (`pick_hint_parts`): the foot has the keys that every list has, and this one says what the two that answer do.
    pub(super) fn pick_hint(&self) -> Option<gpui_kit::AnyElement> {
        let parts = self.pick_hint_parts()?;
        let theme = self.theme;
        Some(
            div()
                .flex_none()
                .w_full()
                .h(px(HINT_ROW))
                .px(px(controls::LG))
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .children(parts.into_iter().map(|(keys, words)| {
                    div().flex().items_center().gap(px(controls::SM)).child(controls::key_cap(keys, &theme)).child(SharedString::from(words))
                }))
                .into_any_element(),
        )
    }

    /// How much room the lines over the rows and the line under them take, which the list leaves them when the card is fitted to the window (`list_shown`): none for a list that has neither.
    pub(super) fn pick_room(&self) -> f32 {
        let lines = self.picking.as_ref().map_or(0, |picking| picking.lede.len());
        let over = if lines == 0 { 0.0 } else { lines as f32 * LEDE_LINE + 2.0 * controls::SM + 1.0 };
        over + if self.pick_hint_parts().is_some() { HINT_ROW } else { 0.0 }
    }

    /// How many characters the longest line over the rows has: the card is as wide as that line asks, as it is for the longest title of a row.
    pub(super) fn pick_longest_lede(&self) -> usize {
        self.picking.as_ref().and_then(|picking| picking.lede.iter().map(|line| line.chars().count()).max()).unwrap_or(0)
    }

    /// What the lines over the rows say, and what the keys do under them, for `describe`.
    pub(super) fn pick_lede_told(&self) -> String {
        let mut said = String::new();
        for line in self.picking.iter().flat_map(|picking| &picking.lede) {
            said.push_str(&format!("  note: {line}\n"));
        }
        if let Some(parts) = self.pick_hint_parts() {
            let keys: Vec<String> = parts.iter().map(|(keys, words)| format!("{keys} {words}")).collect();
            said.push_str(&format!("  keys: {}\n", keys.join(" \u{b7} ")));
        }
        said
    }

    /// Whether this is the list of a plugin's question: what a test reads.
    #[cfg(test)]
    pub fn is_picking(&self) -> bool {
        self.picking.is_some()
    }

    /// The ids of the rows that are ticked now, in the plugin's order: what a test reads.
    #[cfg(test)]
    pub fn ticked_ids(&self) -> Vec<String> {
        self.picking.as_ref().map(Picking::ids_ticked).unwrap_or_default()
    }

    /// The rows that the list has besides its items, and the ticks on the items, for what is typed: called when the rows were made from the entries.
    pub(super) fn pick_rows(&mut self, query: &str) {
        let Some(picking) = &self.picking else {
            return;
        };
        let (multiple, ticked) = (picking.multiple, picking.ticked.clone());
        for row in &mut self.rows {
            if let Choice::PromptItem(at) = row.entry.choice {
                row.entry.show = if ticked.contains(&at) { Show::On } else { Show::Nothing };
            }
        }
        let typed = query.trim();
        if picking.allow_other && !typed.is_empty() {
            self.rows.push(Row::plain(other_row(typed, ticked.len(), multiple)));
        }
        if multiple && !ticked.is_empty() {
            self.rows.push(Row::plain(done_row(&picking.done, ticked.len())));
        }
    }

    /// A row of a plugin's list was taken. The window is told the answer when there is one, and a tick is no answer: the list is drawn again, with the keys where they were.
    pub(super) fn pick_run(&mut self, choice: Choice, alternate: bool, cx: &mut Context<Self>) {
        let typed = self.field.read(cx).text().trim().to_string();
        let Some(picking) = &mut self.picking else {
            return;
        };
        let answer = match choice {
            Choice::PromptItem(at) if picking.multiple && !alternate => {
                if !picking.ticked.remove(&at) {
                    picking.ticked.insert(at);
                }
                let chosen = self.rows.get(self.selected).map(|row| row.entry.choice.clone());
                let query = self.field.read(cx).text().to_string();
                self.rank_with(&query);
                self.selected = chosen.and_then(|chosen| self.rows.iter().position(|row| row.entry.choice == chosen)).unwrap_or(0);
                self.keep_selected_in_view();
                cx.notify();
                return;
            }
            // One row is the answer; ⌘↵ in a list of many gives the rows that are ticked, and this one when none is. A list that has a quick row gives that one for ⌘↵, whichever row is lit.
            Choice::PromptItem(at) => {
                let at = match &picking.quick {
                    Some((quick, _)) if alternate => *quick,
                    _ => at,
                };
                let mut ids = if picking.multiple { picking.ids_ticked() } else { Vec::new() };
                if ids.is_empty() {
                    ids.extend(picking.ids.get(at).cloned());
                }
                PromptAnswer::Picked { ids, text: None }
            }
            Choice::PromptDone => PromptAnswer::Picked { ids: picking.ids_ticked(), text: None },
            Choice::PromptOther => PromptAnswer::Picked { ids: if picking.multiple { picking.ids_ticked() } else { Vec::new() }, text: Some(typed) },
            _ => return,
        };
        cx.emit(PaletteEvent::Replied(answer));
    }

    /// What the keys do on the row that is lit, for the foot: the words of a list of a plugin's question.
    pub(super) fn pick_keys(&self, choice: &Choice) -> Option<Vec<(&'static str, &'static str)>> {
        const ENTER: &str = "\u{21b5}";
        let picking = self.picking.as_ref()?;
        Some(match choice {
            Choice::PromptItem(_) if picking.multiple => vec![(ENTER, tr_const!("tick")), (command_key::split(), tr_const!("done"))],
            // A list with a quick row says its keys in the line under the rows (`pick_hint`), in the words of its own rows.
            Choice::PromptItem(_) if picking.quick.is_some() => Vec::new(),
            Choice::PromptItem(_) => vec![(ENTER, tr_const!("pick"))],
            Choice::PromptDone => vec![(ENTER, tr_const!("done"))],
            Choice::PromptOther => vec![(ENTER, tr_const!("use it"))],
            _ => return None,
        })
    }

    /// What `describe` says of a row of a plugin's list: the plugin's own word for it, and that it is ticked.
    pub(super) fn pick_told(&self, row: &Row) -> Option<String> {
        let picking = self.picking.as_ref()?;
        let Choice::PromptItem(at) = row.entry.choice else {
            return None;
        };
        let id = picking.ids.get(at)?;
        let mark = if picking.ticked.contains(&at) { "ticked" } else { "" };
        Some(if mark.is_empty() { format!("  [{id}]") } else { format!("  [{id}, {mark}]") })
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "plugin_pick_tests.rs"]
mod tests;
