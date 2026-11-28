//! What a person keeps of the settings from one opening to the next (his A1145d: a click that missed took the whole page away, and the way back to the row was to be found again).
//! Putting the settings away drops the view, and the next opening makes a new one (`Shell::put_the_settings_away`, `Shell::open_settings_window`), so what a person had done with the page went
//! with it: how far it was scrolled, the words typed in the search, the groups of advanced settings that were opened, `This project`. `SettingsMemory::of` reads those from the view as
//! it is put away, the window keeps the value for the running program (nothing is written: it is a place, not a setting), and `SettingsView::restore` gives it to the next view as it
//! is made. The page that the settings open on is not decided here: that is `last_page_idx`, which stays the one place of it. The page is in the value only as the key of what belongs
//! to it (the scroll and the words), so that a page that the settings open on for another reason (the palette's About Cursio) is not scrolled to the place of the one that was left.

use super::*;
use std::path::PathBuf;

/// What a person keeps of the settings while they are put away and made again.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsMemory {
    /// The page that `scroll` and `search` belong to.
    page: Page,
    /// How far the body of that page was scrolled (the scroller's own number: zero at the top, below it negative).
    scroll: gpui_kit::Point<gpui_kit::Pixels>,
    /// The words that were typed in the search.
    search: String,
    /// The groups of advanced settings that were open, of every page.
    folds: HashSet<&'static str>,
    /// The folder of the project that `This project` was chosen for.
    project: Option<PathBuf>,
}

impl SettingsMemory {
    /// What a person has kept in the settings that are open now, as they are put away. The sheet of Customize keeps nothing: it has no pages and no folds of the settings, and it is
    /// made again each time.
    pub fn of(view: &SettingsView, cx: &gpui_kit::App) -> Option<Self> {
        if view.sheet {
            return None;
        }
        Some(SettingsMemory {
            page: view.page,
            scroll: view.scroll.offset(),
            search: view.search.read(cx).text().to_string(),
            folds: view.expanded_advanced.clone(),
            project: view.front.as_ref().filter(|_| view.scope == project_scope::Scope::This).map(|front| front.root.clone()),
        })
    }
}

impl SettingsView {
    /// What was kept the last time the settings were put away is put back on the view that was just made, before it is drawn (`Shell::make_settings`). A value that does not fit
    /// is dropped and the view starts as it would have: the place and the words only for the page they were on (the scroller itself holds a place within a page that is shorter now),
    /// `This project` only for the project that it meant. The folds are the window's, of whatever page, and what the page's own rule opens (`open_what_is_set`) stays open.
    pub fn restore(&mut self, kept: &SettingsMemory, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet {
            return;
        }
        self.expanded_advanced.extend(kept.folds.iter().copied());
        // The project in front now is the one that was chosen: a choice that was made for another project is not written into this one's table.
        if kept.project.as_ref().is_some_and(|root| self.front.as_ref().is_some_and(|front| front.root == *root)) {
            self.choose_scope(project_scope::Scope::This, cx);
        }
        if kept.page == self.page {
            if !kept.search.is_empty() {
                self.search.update(cx, |field, cx| field.preset(&kept.search, window, cx));
            }
            self.scroll.set_offset(kept.scroll);
        }
        cx.notify();
    }
}
