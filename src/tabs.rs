//! What the row of tabs needs that has nothing to do with a window: putting
//! the tabs in a new order, naming them, and the picture of one being carried.

use crate::theme::Theme;
use gpui_kit::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};

/// The longest name a tab is given; a tab shows far less, but the name is
/// the user's.
pub const MAX_NAME: usize = 48;

/// Moves the item at `from` to the place `to`, the others making room.
/// Whether anything changed.
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

/// Where the item that was at `ix` is once the one at `from` has been moved
/// to `to`: the tab that was in front stays in front, wherever it went.
pub fn follow(ix: usize, from: usize, to: usize) -> usize {
    if ix == from {
        to
    } else if from < ix && ix <= to {
        ix - 1
    } else if to <= ix && ix < from {
        ix + 1
    } else {
        ix
    }
}

/// What was typed as the name of a tab, tidied: one line, no run of blanks,
/// not too long. A name with nothing in it means "no name": the tab goes
/// back to showing what is running in it.
pub fn clean_name(typed: &str) -> Option<String> {
    let line: Vec<&str> = typed
        .split(|ch: char| ch.is_whitespace() || ch.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let name = line.join(" ");
    if name.is_empty() {
        return None;
    }
    Some(name.chars().take(MAX_NAME).collect())
}

/// A tab being carried to another place in the row.
#[derive(Clone)]
pub struct DraggedTab {
    pub id: u64,
    /// Where it was picked up.
    pub from: usize,
    pub label: SharedString,
}

/// What follows the pointer while a tab is carried.
pub struct TabGhost {
    label: SharedString,
    theme: Theme,
}

impl TabGhost {
    pub fn new(label: SharedString, theme: Theme) -> Self {
        TabGhost { label, theme }
    }
}

impl Render for TabGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .h(px(28.0))
            .px(px(14.0))
            .max_w(px(200.0))
            .flex()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(theme.pill_active_border)
            .bg(theme.pill_active)
            .text_size(px(12.5))
            .text_color(theme.text)
            .overflow_hidden()
            .whitespace_nowrap()
            .opacity(0.92)
            .child(self.label.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_moves_and_the_others_make_room() {
        let mut tabs = vec!['a', 'b', 'c', 'd'];
        assert!(move_item(&mut tabs, 0, 2));
        assert_eq!(tabs, ['b', 'c', 'a', 'd']);
        assert!(move_item(&mut tabs, 3, 0));
        assert_eq!(tabs, ['d', 'b', 'c', 'a']);
        // Nothing to do, or nowhere to go.
        assert!(!move_item(&mut tabs, 1, 1));
        assert!(!move_item(&mut tabs, 1, 4));
        assert!(!move_item(&mut tabs, 9, 0));
        assert_eq!(tabs, ['d', 'b', 'c', 'a']);
    }

    #[test]
    fn the_tab_in_front_stays_in_front_wherever_things_go() {
        for count in 1..=7_usize {
            for from in 0..count {
                for to in 0..count {
                    for ix in 0..count {
                        let mut tabs: Vec<usize> = (0..count).collect();
                        move_item(&mut tabs, from, to);
                        let now = follow(ix, from, to);
                        assert_eq!(
                            tabs[now], ix,
                            "{count} tabs, {from} moved to {to}, was at {ix}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn names_are_tidied() {
        assert_eq!(clean_name("  build  "), Some("build".to_string()));
        assert_eq!(clean_name("a   b\tc"), Some("a b c".to_string()));
        assert_eq!(clean_name("one\ntwo"), Some("one two".to_string()));
        assert_eq!(clean_name("bell\u{7}ring"), Some("bell ring".to_string()));
        // Nothing typed means no name.
        assert_eq!(clean_name(""), None);
        assert_eq!(clean_name("   \t "), None);
        // Cut by characters, not bytes: this must not split a letter.
        let long = "ж".repeat(MAX_NAME + 10);
        let cut = clean_name(&long).unwrap();
        assert_eq!(cut.chars().count(), MAX_NAME);
        assert!(cut.chars().all(|ch| ch == 'ж'));
    }
}
