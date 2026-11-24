//! The list that a plugin's question offers the person (`ui.pick`, b2918), as the palette draws it.
//!
//! It is a list of the palette as any other is: the rows narrow by what is typed (the title, the quiet line and the plugin's own id), ↑ and ↓ move, a click or ↵ takes a row. What differs is what a take does:
//! it is never run as a command. With one answer a row is the answer. With many (`multiple`) ↵ ticks and unticks the row and the list stays, and the answer is given by the row that ends the list
//! (`Done`, which ↑ from the first row reaches at once) or by ⌘↵ on any row. With `allow_other` the words that are typed stand last as a row of their own, which answers with those words.
//! The window is told the answer as `PaletteEvent::Replied`, and Esc is the usual `Dismiss`: the window turns both into what it tells the server.

use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptItem};
use std::collections::BTreeSet;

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
        let entries: Vec<Entry> = items.iter().enumerate().map(|(at, item)| row_of(at, item, icon_of)).collect();
        let mut palette = Self::build(entries, tr!("Choose one"), None, Some(nothing), theme, window, cx);
        palette.field.update(cx, |field, cx| field.set_placeholder(question, window, cx));
        let ticked: BTreeSet<usize> = if multiple { items.iter().enumerate().filter(|(_, item)| item.selected).map(|(at, _)| at).collect() } else { BTreeSet::new() };
        palette.picking = Some(Picking { ids: items.iter().map(|item| item.id.clone()).collect(), multiple, allow_other, ticked, done });
        if !typed.is_empty() {
            palette.field.update(cx, |field, cx| field.preset(&typed, window, cx));
        }
        palette.rank_with(&typed);
        if !multiple
            && let Some(lit) = items.iter().position(|item| item.selected)
            && let Some(at) = palette.rows.iter().position(|row| row.entry.choice == Choice::PromptItem(lit))
        {
            palette.selected = at;
        }
        palette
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
            // One row is the answer; ⌘↵ in a list of many gives the rows that are ticked, and this one when none is.
            Choice::PromptItem(at) => {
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
