//! The list of `Insert recent path...` as a place to browse, as the path browser of Rex Beta's Insert Path is: the paths that were put into a pane through the list before come first, with a clock
//! (Command-Delete takes one out of them), and a path typed in the field (`/`, `~`, a drive) is looked into: the list shows what is in the folder that it names, those names that begin with the
//! name typed last, folders first, and Tab completes the one that is lit as far as it goes and goes into a folder. What a look finds, and what it says when it finds nothing, is
//! `recent_paths::browse`; this is the palette's side of it.
//!
//! A look is made each time the field changes (`refilter`), and the rows belong to the text that was looked at: a list that is given new entries while the text is the same keeps its look. The folder
//! is read off the window's thread (`read_later`), so a mount that does not answer holds no key: what was typed stays in the field, the rows of the look before stay on the list, and the rows of the
//! new text come when the read ends. Tab waits for them rather than take a row that belongs to other text.

use super::*;
use crate::read_later;
use crate::recent_paths::browse::{self, Look, Trouble};

/// What the list of paths knows besides its entries.
pub(super) struct PathPage {
    /// The home folder, which `~` is; none where there is no way to it.
    home: Option<PathBuf>,
    /// The paths that were put into a pane through the list before: the rows that have a clock, and the only ones that Command-Delete takes away.
    used: Vec<PathBuf>,
    /// The list is of folders to go to (`Go to folder in new tab...`): only the folders of a look are rows, and each opens a new tab.
    opens_tab: bool,
    /// What was typed, and what looking at it found, for as long as it is a path.
    looked: Option<(String, Look)>,
    /// The text whose folder is being read now, and the read itself: it is let go of when the text moves on, and what it finds then lands on nothing.
    reading: Option<(String, gpui_kit::Task<()>)>,
    /// When that read began: a folder that takes longer than `controls::SLOW_AFTER` to answer is said to (`path_wait_block`).
    watch: Option<controls::SlowWatch>,
}

impl Entry {
    /// A name in a folder that a typed path was looked into: its name (with a slash for a folder), and under it what `detail` says; the whole path is what Return types and Shift and Return copy, as
    /// in the rows of the recent paths.
    pub fn browsed_path(path: &Path, is_folder: bool, detail: Option<String>) -> Entry {
        Entry { detail, keywords: String::new(), ..Entry::recent_path(path, "", is_folder) }
    }

    /// A folder in a folder that a typed path was looked into, in the list of `Go to folder in new tab...`: made as `browsed_path` makes a folder, and Return opens a new tab in it.
    pub fn browsed_folder(path: &Path, detail: Option<String>) -> Entry {
        Entry { choice: Choice::OpenFolder(path.to_path_buf()), ..Entry::browsed_path(path, true, detail) }
    }

    /// A path that was put into a pane through the list before: made as the other rows are, with a clock where a folder or a file has its picture. A folder still ends its name with a slash.
    pub fn used_path(path: &Path, holder: &str, is_folder: bool) -> Entry {
        Entry { logo: Some(assets::HISTORY), ..Entry::recent_path(path, holder, is_folder) }
    }
}

impl Palette {
    /// Lets the list browse: `home` is what `~` is, and `used` the paths that were put into a pane through it before.
    pub fn browsing(mut self, home: Option<PathBuf>, used: Vec<PathBuf>) -> Self {
        self.paths = Some(PathPage { home, used, opens_tab: false, looked: None, reading: None, watch: None });
        self
    }

    /// Lets the list browse for folders to open in a new tab (`Go to folder in new tab...`): `home` is what `~` is, a path typed in the field is looked into for its folders alone, and no row has a clock.
    pub fn browsing_folders(mut self, home: Option<PathBuf>) -> Self {
        self.paths = Some(PathPage { home, used: Vec::new(), opens_tab: true, looked: None, reading: None, watch: None });
        self
    }

    /// The paths that were put into a pane before are these now (one was taken out): the rows are made again by `set_entries`.
    pub fn set_used_paths(&mut self, used: Vec<PathBuf>) {
        if let Some(page) = self.paths.as_mut() {
            page.used = used;
        }
    }

    /// Looks at what is typed, if the list browses: the folder is read off the window's thread, and the look is kept with the text it was of when it comes (`path_looked`). A text that is no path
    /// is looked at no more; the same text as the one that was looked at, or is being looked at, is not read again; a read of a text that was left behind is let go of.
    pub(super) fn look_in_paths(&mut self, cx: &mut Context<Self>) {
        let typed = self.query(cx);
        let Some(page) = self.paths.as_mut() else {
            return;
        };
        let Some(plan) = browse::plan(typed.trim_start(), page.home.as_deref()) else {
            page.looked = None;
            page.reading = None;
            return;
        };
        let plan = if page.opens_tab { plan.folders_only() } else { plan };
        if page.reading.as_ref().is_some_and(|(asked, _)| *asked != typed) {
            page.reading = None;
        }
        if page.reading.is_some() || page.looked.as_ref().is_some_and(|(seen, _)| *seen == typed) {
            return;
        }
        let asked = typed.clone();
        let read = cx.spawn(async move |this, cx| {
            let look = read_later::off_the_window(cx.background_executor(), move || plan.look()).await;
            this.update(cx, |palette, cx| palette.path_looked(asked, look, cx)).ok();
        });
        page.reading = Some((typed, read));
        page.watch = Some(controls::SlowWatch::begin(cx));
    }

    /// `Try again` of a folder that takes too long to answer: the read that stands still is let go of, and the folder of what is typed is asked for once more.
    fn path_read_again(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.paths.as_mut() {
            page.reading = None;
            page.watch = None;
        }
        self.look_in_paths(cx);
        cx.notify();
    }

    /// The folder of `typed` was read: the rows are made of the look, and the light is on the first of them, as it is on a list after a key. A look of text that was left behind is nothing.
    fn path_looked(&mut self, typed: String, look: Look, cx: &mut Context<Self>) {
        let Some(page) = self.paths.as_mut().filter(|page| page.reading.as_ref().is_some_and(|(asked, _)| *asked == typed)) else {
            return;
        };
        page.reading = None;
        page.looked = Some((typed, look));
        self.rank_with(&self.query(cx));
        self.selected = self.best.unwrap_or(0);
        self.reveal = true;
        self.moved(cx);
        cx.notify();
    }

    /// The look at `query`, when the list has made one of that very text.
    fn look_at(&self, query: &str) -> Option<&Look> {
        self.paths.as_ref()?.looked.as_ref().filter(|(typed, _)| typed == query).map(|(_, look)| look)
    }

    /// Whether the folder of `query` is being read still.
    fn reading_path(&self, query: &str) -> bool {
        self.paths.as_ref().and_then(|page| page.reading.as_ref()).is_some_and(|(asked, _)| asked == query)
    }

    /// The look that the list shows for `query`: the look of that very text, or, while its folder is being read, the one that was there before it, so that the list does not empty with every key.
    /// `Some(None)` is a text that is being read with no look before it; none is a text that is no path here.
    fn shown_look(&self, query: &str) -> Option<Option<&Look>> {
        if let Some(look) = self.look_at(query) {
            return Some(Some(look));
        }
        self.reading_path(query).then(|| self.paths.as_ref().and_then(|page| page.looked.as_ref()).map(|(_, look)| look))
    }

    /// The rows for a typed path: the folder itself first when the text ends with a separator (to insert the folder that was gone into), then its names. None when the text is no path or the list
    /// does not browse; no rows at all when the look found nothing (`path_words` says why).
    pub(super) fn path_rows(&self, query: &str) -> Option<Vec<Row>> {
        let Some(look) = self.shown_look(query)? else {
            return Some(Vec::new());
        };
        let Ok(children) = &look.rows else {
            return Some(Vec::new());
        };
        let typed_letters: Vec<usize> = (0..look.leaf.chars().count()).collect();
        let opens_tab = self.paths.as_ref().is_some_and(|page| page.opens_tab);
        // A list of folders to go to has the folders for rows, and each opens a tab; the list of recent paths has the files too, and each is typed into the pane.
        let entry_of = |path: &Path, is_folder: bool, detail: Option<String>| {
            if opens_tab { Entry::browsed_folder(path, detail) } else { Entry::browsed_path(path, is_folder, detail) }
        };
        let mut rows = Vec::new();
        if look.names_the_folder() {
            rows.push(Row::plain(entry_of(&look.folder, true, Some(tr!("This folder").to_string()))));
        }
        rows.extend(children.iter().map(|child| {
            let entry = entry_of(&look.folder.join(&child.name), child.is_dir, None);
            Row { matched: typed_letters.clone(), ..Row::plain(entry) }
        }));
        Some(rows)
    }

    /// What is said when the look at `query` found nothing to list, in the three ways that there are.
    pub(super) fn path_words(&self, query: &str) -> Option<String> {
        let Some(look) = self.shown_look(query)? else {
            return Some(tr!("Reading\u{2026}").to_string());
        };
        Some(match look.rows.as_ref().err()? {
            Trouble::Nothing { named } => tr_f!("Nothing named {name}", name = named.as_str()),
            Trouble::Denied => tr!("You don't have permission to view this folder").to_string(),
            Trouble::Failed => tr!("The files did not load").to_string(),
        })
    }

    /// The watch of the read that the list waits for at `query` when it has no look of that text to show and none before it: the rows of an earlier look stay on the list while a folder is
    /// read, and only a text that has none says that it reads.
    fn path_watch(&self, query: &str) -> Option<&controls::SlowWatch> {
        let page = self.paths.as_ref()?;
        matches!(self.shown_look(query), Some(None)).then_some(page.watch.as_ref()).flatten()
    }

    /// Whether the folder of `query` has been read for longer than it should (`controls::SLOW_AFTER`): the list says so and has `Try again`.
    pub(super) fn path_is_slow(&self, query: &str) -> bool {
        self.path_watch(query).is_some_and(controls::SlowWatch::is_slow)
    }

    /// The block that stands in the list while the folder of `query` is read and there is nothing to list yet: the spinner and `Reading...`, and once the read is slow the line that says so
    /// and `Try again`. None when the list has something to show or does not wait for a folder.
    pub(super) fn path_wait_block(&self, query: &str, cx: &mut Context<Self>) -> Option<controls::StateBlock> {
        if !matches!(self.shown_look(query), Some(None)) {
            return None;
        }
        let again = || controls::Way::retry("palette-path-again", cx.listener(|this, _: &ClickEvent, _, cx| this.path_read_again(cx)));
        Some(controls::waiting_block(self.path_watch(query), controls::Room::Page, tr!("Reading\u{2026}"), again, &self.theme))
    }

    /// Whether a typed path is looked into now (the foot says what Tab does then).
    pub(super) fn browsing_paths(&self) -> bool {
        self.paths.as_ref().is_some_and(|page| page.looked.is_some())
    }

    /// Whether the rows that are listed are those of a look at `query`, or of the look before it while its folder is read: Tab completes them, where in other lists it takes the row that is lit, and
    /// while the folder is read it completes nothing (`path_completion` has no look of that text yet) and takes no row of the text before.
    pub(super) fn browsing_now(&self, query: &str) -> bool {
        self.look_at(query).is_some() || self.reading_path(query)
    }

    /// What the text becomes when the row that is lit is completed: the way as it was typed up to its last separator and the name of the row, with a separator after a folder so that the next look is
    /// into it. None where the lit row is not a name of the folder (the folder itself, or no row).
    pub(super) fn path_completion(&self, query: &str) -> Option<String> {
        let look = self.look_at(query)?;
        let children = look.rows.as_ref().ok()?;
        let at = self.selected.checked_sub(usize::from(look.names_the_folder()))?;
        children.get(at).map(|child| look.spelled(child))
    }

    /// The path of the row that is lit when it was put into a pane through the list before.
    pub(super) fn forgettable_path(&self) -> Option<PathBuf> {
        let page = self.paths.as_ref()?;
        let Choice::RecentPath(path) = &self.rows.get(self.selected)?.entry.choice else {
            return None;
        };
        page.used.contains(path).then(|| path.clone())
    }

    /// ⌘⌫ with nothing typed (typed words keep the field's own ⌘⌫, which clears them) on the row of a path that was put into a pane before: the window is asked to take it out of those. True when the
    /// key is used up; on any other row, in a line that is asked for, or with the palette out of focus it is left to the field.
    pub(super) fn path_taken(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask.is_some() || !self.focus_handle(cx).contains_focused(window, cx) || !self.query(cx).is_empty() {
            return false;
        }
        let Some(path) = self.forgettable_path() else {
            return false;
        };
        cx.emit(PaletteEvent::ForgetPath(path));
        true
    }

    /// The rows as a window test reads them: the title, the line under it and the picture, in order.
    #[cfg(test)]
    pub(crate) fn rows_told(&self) -> Vec<(String, Option<String>, Option<&'static str>)> {
        self.rows.iter().map(|row| (row.entry.title.clone(), row.entry.detail.clone(), row.entry.logo)).collect()
    }
}
