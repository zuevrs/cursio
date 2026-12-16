//! The room that a lone tab asks of the strip (b4345): the buttons at the right of the bar give way before its name is cut, and the strip folds to the chip of the tabs only when even that room is
//! not left. A strip of several tabs keeps the rule it had (`tabs::CROWDED_WIDTH`, nine letters of a name); a tab that stands alone is the one the person is looking at, and `Claude Code` said
//! `Claude Cod` at 520 points because the two groups of buttons took what its chip needed.

use super::*;

impl Workspace {
    /// The tab that stands alone in the strip (`tabs::alone_tab`: a Manager with the chip of its helpers after it is a group, not a lone tab), if one does: its place, the width that its chip needs to read
    /// its name whole (`tabs::lone_need`: the chip's own parts and the tab's title, the title capped at the longest name that an agent has by default) and the room that the strip must have for the tab to
    /// be drawn at all (`tabs::lone_least`, which is never under that of a tab in a crowd). Pinned and renamed tabs have their own widths and ask for none.
    pub(super) fn lone_tab_least(&self, window: &Window, items: &[tabs::Item], words: &[(String, Option<String>)]) -> Option<(usize, f32, f32)> {
        let ix = tabs::alone_tab(items)?;
        let tab = self.tabs.get(ix)?;
        if tab.pinned || self.renaming.as_ref().is_some_and(|renaming| renaming.tab == tab.id) {
            return None;
        }
        let (name, folder) = words.get(ix)?;
        let title = super::tab_words::title_width(window, name, folder.as_deref());
        let longest = crate::vendors::all().iter().map(|vendor| super::tab_words::title_width(window, vendor.spec().display_name, None)).fold(0.0, f32::max);
        let chrome = self.chip_chrome(tab);
        Some((ix, tabs::lone_need(chrome, title, longest), tabs::lone_least(chrome, title, longest)))
    }

    /// What the chip of a tab is made of besides its name, in design points: the room before its tile, the stack of cards for its panes, the gap after it, the x and the room after the x. The chip of a
    /// tab in a strip that hides is the plate of its capsule (`chip_height`, `strip_capsules::plate_in`), and its rooms follow its height.
    fn chip_chrome(&self, tab: &Tab) -> f32 {
        let stack = mark::stack::width(mark::stack::STRIP, self.float.panes(tab).len());
        let chip = self.chip_height();
        super::bar::mark_room_in(chip) + stack + controls::SM + super::bar::CLOSE_GAP + controls::ICON_BUTTON_SMALL + super::bar::close_after_in(chip)
    }

    /// How wide a tab of a crowd is at least in this strip (`tabs::crowd_least`): what the longest title in it needs where every one of them is short, and nine letters of a name (`CROWDED_WIDTH`)
    /// where one is long, where a chip other than a plain tab's stands among them (the chip of folded tabs or of a Manager's helpers is made for a cell of that width), or where a name is being typed.
    pub(super) fn crowd_least(&self, window: &Window, items: &[tabs::Item], words: &[(String, Option<String>)]) -> f32 {
        let mut needs: Vec<f32> = Vec::with_capacity(items.len());
        for item in items {
            let tabs::Item::Tab(ix) = item else { return tabs::CROWDED_WIDTH };
            let Some(tab) = self.tabs.get(*ix) else { return tabs::CROWDED_WIDTH };
            if tab.pinned {
                continue;
            }
            if self.renaming.as_ref().is_some_and(|renaming| renaming.tab == tab.id) {
                return tabs::CROWDED_WIDTH;
            }
            let Some((name, folder)) = words.get(*ix) else { return tabs::CROWDED_WIDTH };
            needs.push((self.chip_chrome(tab) + super::tab_words::title_width(window, name, folder.as_deref())).ceil());
        }
        tabs::crowd_least(&needs)
    }
}
