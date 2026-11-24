//! `Show keyboard shortcuts` (Control-Shift-/): the keys of the window as one page to read, over whatever is open. It is the palette's own list, so that it searches (`copy`,
//! `⌘T`, a word of what a key does), scrolls and leaves on Esc as the other lists do, and it is made from the same table as the Keyboard page of Settings
//! (`keymap::table::ROWS`) in the same groups and order, with the keys each command has NOW (`keymap::live`): a key a person changed shows as changed, and a command that
//! has no key is not on the page. A row is for reading: Return only leaves the page, and changing a key is the Keyboard page's (`Change keybinding...` leads there).

use super::*;
use crate::keymap::live;
use crate::keymap::table::{Group, ROWS};
use crate::palette::{Entry, Palette};

/// The rows of the page, each with the heading of its group: every command of the table that has a key now, in the order of the Keyboard page.
pub(super) fn key_help_rows() -> Vec<(Entry, &'static str)> {
    Group::ALL
        .into_iter()
        .flat_map(|group| {
            ROWS.iter().filter(move |row| row.group == group).filter_map(move |row| {
                let keys = live::hint(row.id)?;
                Some((Entry::key_help(row.id, tr!(row.words), keys), tr!(group.words())))
            })
        })
        .collect()
}

impl Workspace {
    /// The command: the page of the keys, over whatever the window shows. The key that opens it closes it again, as the key of the list of commands that were run does.
    pub(super) fn open_key_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_open = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_keys());
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if was_open {
            return;
        }
        let (entries, groups): (Vec<Entry>, Vec<&'static str>) = key_help_rows().into_iter().unzip();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::keys(entries, groups, theme, window, cx));
        self.show_palette(palette, window, cx);
    }
}
