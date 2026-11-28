//! The room that a lone tab asks of the strip (b4345): the buttons at the right of the bar give way before its name is cut, and the strip folds to the chip of the tabs only when even that room is
//! not left. A strip of several tabs keeps the rule it had (`tabs::CROWDED_WIDTH`, nine letters of a name); a tab that stands alone is the one the person is looking at, and `Claude Code` said
//! `Claude Cod` at 520 points because the two groups of buttons took what its chip needed.

use super::*;

impl Workspace {
    /// The tab that stands alone in the strip (the chips of a Manager's helpers beside it aside), if one does: its place, the width that its chip needs to read its name whole (`tabs::lone_need`: the chip's
    /// own parts and the tab's title, the title capped at the longest name that an agent has by default) and the room that the strip must have for the tab to be drawn at all (`tabs::lone_least`, which is
    /// never under that of a tab in a crowd). Pinned and renamed tabs have their own widths and ask for none.
    pub(super) fn lone_tab_least(&self, window: &Window, items: &[tabs::Item], words: &[(String, Option<String>)]) -> Option<(usize, f32, f32)> {
        let mut shown = items.iter().filter(|item| !matches!(item, tabs::Item::Helpers { .. }));
        let (Some(tabs::Item::Tab(ix)), None) = (shown.next(), shown.next()) else {
            return None;
        };
        let tab = self.tabs.get(*ix)?;
        if tab.pinned || self.renaming.as_ref().is_some_and(|renaming| renaming.tab == tab.id) {
            return None;
        }
        let (name, folder) = words.get(*ix)?;
        let title = super::tab_words::title_width(window, name, folder.as_deref());
        let longest = crate::vendors::all().iter().map(|vendor| super::tab_words::title_width(window, vendor.spec().display_name, None)).fold(0.0, f32::max);
        let stack = mark::stack::width(mark::stack::STRIP, self.float.panes(tab).len());
        // The chip of a tab that stands alone in a strip that hides is the whole of its capsule, two points taller than the others (`strip_capsules::whole_chip`), and its rooms follow its height.
        let chip = if self.strip_in_capsules() { super::strip_capsules::whole_chip(self.chip_height()) } else { self.chip_height() };
        let chrome = super::bar::mark_room_in(chip) + stack + controls::SM + super::bar::CLOSE_GAP + controls::ICON_BUTTON_SMALL + super::bar::close_after_in(chip);
        Some((*ix, tabs::lone_need(chrome, title, longest), tabs::lone_least(chrome, title, longest)))
    }
}
