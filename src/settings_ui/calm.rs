//! The calm shape of the settings: ONE shape of a row, a group and a fold that every page is built from, the list of pages in its two clusters and its
//! fold `Advanced`, and the words that a row may say, counted.
//!
//! The rule of the zone: a person opens Settings and within a second finds the thing; a page shows what a person changes, one line for each setting:
//! a name of at most three words and its control, and under the name one muted line only where the name cannot carry it (at most 90 characters, cut with
//! an ellipsis in a wide window, and told in at most two lines in a narrow one), at most seven rows before `More`, nothing set in two places. Nothing a person can do is taken away by it: a row moves,
//! joins another, folds behind `More` or says less, and is never deleted unless it was dead.
//!
//! The numbers are ONE set. Rex Beta's rows are 39 and 43 points and Cursor's 42 and 61 with a hint; ours were 52 and 59 with hints that took up to six
//! lines, which is what made every page a wall. A row here is 36 plain and 44 with a hint, whatever the page.
//!
//! The controls of a row are the ones of `controls.rs` and nothing of its own. The list, the search and the frame of the page (the head, the width of the
//! column, the scroll) are the shell's and not a page's: a page is its rows (`handoff_pages.md` of the pack says how one is moved onto this).

use super::*;
use crate::design::Lit;

/// How long the chevron of a fold takes to turn between down and up: the time of the chevron of the lists that fold in the window's own lists.
const FOLD_TURN: std::time::Duration = std::time::Duration::from_millis(180);

// ---- the words a row may say ---------------------------------------------------------------------------------------

/// The most words a row's name has. A name that needs more says what the control does and not what the setting is: the hint is where that goes. (The limits that only the lint
/// reads are compiled for the tests: the pages themselves are held to them by `window_tests/calm_words.rs`.)
#[cfg(test)]
pub(super) const NAME_WORDS_MOST: usize = 3;
/// The most characters a hint has: one line at the width of the column, beside a control, with room to spare.
pub(super) const HINT_CHARS_MOST: usize = 90;
/// The most rows a page shows before its fold `More`: more than seven is a list to read, not a page to glance at. (The Updates page, whose number of rows is the number of agents that are here,
/// counts them as it draws them; the pages with a plan are held to it by `window_tests/calm_words.rs`.)
pub(super) const ROWS_BEFORE_MORE: usize = 7;
/// The most words a page's one line under its title has.
#[cfg(test)]
pub(super) const PURPOSE_WORDS_MOST: usize = 10;
/// The most words the title of a group has.
#[cfg(test)]
pub(super) const GROUP_WORDS_MOST: usize = 2;
/// The most synonyms a row is found by besides its name (the fourth column of `rows.tsv`).
#[cfg(test)]
pub(super) const SYNONYMS_MOST: usize = 6;

/// How many words a text has, counted as a person counts them: a run of letters or digits between spaces is one, a sign standing alone (`·`, `-`, `/`) is none.
#[cfg(test)]
pub(super) fn words_of(text: &str) -> usize {
    text.split_whitespace().filter(|word| word.chars().any(char::is_alphanumeric)).count()
}

/// What is wrong with the words of a row, each with how far over the limit it is.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// The name has this many words.
    Name(usize),
    /// The hint has this many characters.
    Hint(usize),
}

/// The faults of the words of a row: none when the name is short enough and the hint is one line.
#[cfg(test)]
pub(super) fn faults_of(name: &str, hint: &str) -> Vec<Fault> {
    let mut faults = Vec::new();
    let words = words_of(name);
    if words > NAME_WORDS_MOST {
        faults.push(Fault::Name(words));
    }
    let chars = hint.chars().count();
    if chars > HINT_CHARS_MOST {
        faults.push(Fault::Hint(chars));
    }
    faults
}

/// How many letters a hint may have before it is cut. English holds to the number of the rule, which the lint keeps the pages to; a language whose words are longer (Russian runs half as long
/// again) is given that much more, so that its sentence is told whole and ends where the room does, and not in the middle of a word at a count of letters.
fn hint_limit() -> usize {
    if crate::i18n::english() { HINT_CHARS_MOST } else { HINT_CHARS_MOST + HINT_CHARS_MOST / 2 }
}

/// The hint as it is drawn: whole when it fits, otherwise cut at the limit at the end of a whole letter (`graphemes`) with an ellipsis. This is the
/// safety for a text that a page made longer than the rule (the lint is what keeps the pages to it).
pub(super) fn cut_hint(hint: &str) -> String {
    let most = hint_limit();
    if hint.chars().count() <= most {
        return hint.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(hint, most - 1).trim_end())
}

// ---- what a page is built from -------------------------------------------------------------------------------------

/// What a row says apart from its control: the name at the left, the one muted line under it where the name cannot carry it (empty for none), and the words
/// that find the row beyond its name.
#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    pub(super) name: &'static str,
    pub(super) hint: &'static str,
    pub(super) words: &'static str,
}

impl Row {
    /// A row with a name and nothing under it.
    pub(super) const fn new(name: &'static str) -> Self {
        Row { name, hint: "", words: "" }
    }

    /// The one line under the name.
    pub(super) const fn hint(self, hint: &'static str) -> Self {
        Row { hint, ..self }
    }

    /// The words that find the row besides its name.
    pub(super) const fn words(self, words: &'static str) -> Self {
        Row { words, ..self }
    }

}

#[cfg(test)]
impl Row {
    /// What is wrong with what the row says.
    pub(super) fn faults(&self) -> Vec<Fault> {
        faults_of(self.name, self.hint)
    }
}

/// A title over a card of rows: at most two words, and none where the page is one card. The Rail page, the first one made on this shape, is one card and has none; the pages that
/// have two or three cards take this.
#[derive(Clone, Copy, Debug)]
pub(super) struct Group {
    pub(super) title: &'static str,
}

impl Group {
    /// The card of a page that has only the one, with no title over it.
    pub(super) const fn untitled() -> Self {
        Group { title: "" }
    }
}

#[cfg(test)]
impl Group {
    /// Whether the title is short enough.
    pub(super) fn fits(&self) -> bool {
        words_of(self.title) <= GROUP_WORDS_MOST
    }
}

/// The fold at the foot of a page that holds what is seldom wanted: `Advanced` and the number of rows behind it, shut until it is opened, and open again the next time
/// the page is (the settings keep the folds that were open: `memory.rs`). `id` is what the scripts call it, `settings-advanced-{id}`, and what the memory keeps.
#[derive(Clone, Copy, Debug)]
pub(super) struct MoreFold {
    pub(super) id: &'static str,
}

impl MoreFold {
    /// What the line of the fold says: the word and what it holds. It is the word that the list of pages has for its own fold (`Advanced`), so one name stands for the same thing in both.
    pub(super) fn label(count: usize) -> String {
        if count == 0 { tr!("Advanced").to_string() } else { format!("{} ({count})", tr!("Advanced")) }
    }

    /// What the line of a fold that has a name of its own says, for a page whose seldom-wanted rows are too many for one `More`: `Sounds (4)`.
    pub(super) fn titled(title: &'static str, count: usize) -> String {
        format!("{} ({count})", tr!(title))
    }
}

/// How many rows a list of items has: what a fold says it holds. A block or a card that stands in it is one row to the person who opens it.
pub(super) fn rows_in(items: &[Item]) -> usize {
    // A block with no label is the name of a group of rows (`long_pages::section`) or a picture that goes with them: it is not counted.
    items
        .iter()
        .filter(|item| match item {
            Item::Row(_) | Item::Pointer(_) => true,
            Item::Block { label, .. } | Item::Card { label, .. } => !label.is_empty(),
            _ => false,
        })
        .count()
}

/// Rows that a page made the way pages made rows before (`row`, `row_told`, `row_tall`, `row_mac_only`, `differing`), drawn in the calm shape (`calmed` does the same for one row and cuts its hint): one line, the name at the left and the control at
/// the right. What such a row says in the quiet ink stays a tip on its name, as it was; a hint is drawn only where a page makes the row with `calm_row` and a hint of its own.
pub(super) fn calmed_all(items: Vec<Item>) -> Vec<Item> {
    items
        .into_iter()
        .map(|item| match item {
            Item::Row(made) => Item::Row(super::Row { calm: true, ..made }),
            Item::Pointer(made) => Item::Pointer(super::Row { calm: true, ..made }),
            other => other,
        })
        .collect()
}

/// The same, with the words under the name drawn: for a row whose words are a state that a person has to read (what macOS answered, what a project says) or the one line that says what a
/// page is for.
pub(super) fn drawn(items: Vec<Item>) -> Vec<Item> {
    items
        .into_iter()
        .map(|item| match item {
            Item::Row(made) => Item::Row(super::Row { calm: true, tipped: false, ..made }),
            Item::Pointer(made) => Item::Pointer(super::Row { calm: true, tipped: false, ..made }),
            other => other,
        })
        .collect()
}

/// `drawn` for one row that is told apart by how it stands: the words under its name are drawn where its word cannot say why (a failure, a wait, a state that has no reason in its name), and stay a tip where it can.
pub(super) fn drawn_if(item: Item, drawn: bool) -> Item {
    match item {
        Item::Row(made) if drawn => Item::Row(super::Row { calm: true, tipped: false, ..made }),
        other => other,
    }
}

/// `drawn` for the rows that a page names by their titles, wherever they stand in it (in a fold too): the rows whose names cannot say what each of their states does, so that the line under
/// the name is read and not left as a tip. The titles are those of the page's own table of such rows, said in the window's language as the rows say them; a title that no row has is no harm
/// here (a row that hangs on a switch is not there while the switch is off), and a test holds every title of the tables to a row of its page. A line that takes a person to another page
/// (`Item::Pointer`) is a row for this: the button of such a line is a place and not a value, so what it says under its name is what tells the two apart.
pub(super) fn drawn_named(items: Vec<Item>, titles: &[&'static str]) -> Vec<Item> {
    let named = |title: &str| titles.iter().any(|name| tr!(*name) == title);
    items
        .into_iter()
        .map(|item| match item {
            Item::Row(made) if named(made.title) => Item::Row(super::Row { calm: true, tipped: false, ..made }),
            Item::Pointer(made) if named(made.title) => Item::Pointer(super::Row { calm: true, tipped: false, ..made }),
            Item::Advanced(mut more) => {
                more.items = drawn_named(std::mem::take(&mut more.items), titles);
                Item::Advanced(more)
            }
            other => other,
        })
        .collect()
}

/// THE RULE OF DEPENDENT ROWS, in this one place: the rows that hang on the main switch of a group are drawn while the switch is on and are not drawn at all while it is off.
/// A row that is dimmed asks a person to guess why it does nothing and where the switch is that wakes it, and it still takes its room; a row that is not drawn asks nothing, and the
/// switch says what turning it on brings. A page names the switch and the rows through here and never decides it for itself, and never draws a dimmed copy of them. The rows are made
/// only where they are drawn, and the table of the search takes the same answer, so that a search never goes to a row that is not there. A row of a long page that hangs on a setting
/// elsewhere on it is left out by the table of `hung.rs` instead, for the page builds those in one list.
pub(super) fn dependents(on: bool, rows: impl FnOnce() -> Vec<Item>) -> Vec<Item> {
    if on { rows() } else { Vec::new() }
}

/// One line of a calm list (`SettingsView::calm_list`): the row, what stands under it while it is open, and the name that a script finds the line by.
pub(super) struct ListLine {
    pub(super) row: Item,
    pub(super) under: Option<AnyElement>,
    pub(super) probe: Option<String>,
}

impl ListLine {
    /// A line with nothing under it.
    pub(super) fn new(row: Item) -> Self {
        ListLine { row, under: None, probe: None }
    }

    /// What stands under the line while it is open (`None` while it is shut).
    pub(super) fn under(self, under: Option<AnyElement>) -> Self {
        ListLine { under, ..self }
    }

    /// The name that the box of the line is known by to the scripts.
    pub(super) fn probe(self, probe: impl Into<String>) -> Self {
        ListLine { probe: Some(probe.into()), ..self }
    }
}

// ---- the numbers (one set) -----------------------------------------------------------------------------------------

/// A row with a name and a control: 36 points. The control is 28 high (`controls::CONTROL`), so there are four above and below it.
pub(super) const ROW: f32 = 36.0;
/// A row with a hint under its name: the name's 17 and the hint's 16, and five points of room above and below.
pub(super) const ROW_HINT: f32 = 44.0;
/// The name of a row and the hint under it.
pub(super) const NAME_SIZE: f32 = 13.0;
pub(super) const NAME_LINE: f32 = 17.0;
pub(super) const HINT_SIZE: f32 = 12.0;
pub(super) const HINT_LINE: f32 = 16.0;
/// How many lines a hint may take where the rows wrap (a narrow window, or a column too short for a row's words and its control): two, and never more, so that a page is not a wall of words.
/// Where the rows do not wrap a hint is one line.
pub(super) const HINT_LINES_NARROW: usize = 2;
/// What a letter of a hint takes, in points: more than the average of its 12 points, so that the room asked for is enough for words that are wide.
const HINT_LETTER: f32 = 6.0;
/// The room that a line of a hint loses to the word that did not fit and began the next.
const HINT_SLACK: f32 = 24.0;
/// The most room that a hint asks for beside its control: the longest hint (`HINT_CHARS_MOST`) in two lines is less than this, and a control is never sent under a row's words for more.
const HINT_ROOM_MOST: f32 = 300.0;

/// How much room the words of a row need, in a narrow window, before its control may stand beside them: enough for the hint of `chars` letters in `HINT_LINES_NARROW` lines. A control that would
/// leave the words less goes under them, so a hint is told whole, as it is where the window is wide, and is cut with an ellipsis only when it is longer than the rule lets it be.
pub(super) fn hint_room(chars: usize) -> f32 {
    (chars as f32 * HINT_LETTER / HINT_LINES_NARROW as f32 + HINT_SLACK).clamp(ROW_WORDS_LEAST, HINT_ROOM_MOST)
}
/// The line between two rows of a card is this far from each side of it, as it is where Rex Beta and Cursor have it.
pub(super) const RULE_INSET: f32 = controls::MD;
/// How wide the line to type of a row is (`calm_field`): one width for the Terminal command, the words that send, the prefix of a branch and the commands of a Worktree.
pub(super) const FIELD_WIDTH: f32 = 220.0;
/// The room the line under the name of such a row asks for before its field may stand beside it: more than a page of 680 leaves beside a field with `Use` and `Reset` (about 280), so the field goes
/// under the words at every width and the line is never cut.
pub(super) const FIELD_WORDS_ROOM: f32 = 360.0;
/// The title of a group: 13 points on a line of 18, semibold; the room under it before the card is the one of every label of the settings (`rhythm::LABEL_TO_CARD`).
pub(super) const GROUP_SIZE: f32 = 13.0;
pub(super) const GROUP_LINE: f32 = 18.0;
/// The room between one group and the next.
pub(super) const GROUP_GAP: f32 = controls::XL;
/// How wide the column of a page may be, with the page centred in the room that is left: Cursor's 42.5rem. A wider column only puts the name and its control
/// farther apart.
pub(super) const PAGE_MOST: f32 = 680.0;
/// How many lines the head of a page gives the sentence under its title: one.
pub(super) const PURPOSE_LINES: u32 = 1;

/// The room that a window wider than the column of a page (`PAGE_MOST`) leaves at EACH side of it, in whole points, for a page `page_width` points across: none on the sheet of Customize (it has its
/// own card) and none where the page is no wider than the column and its two margins. The scrolling body takes it as padding, and so does every strip that stands outside the scroller (the head, the
/// choice of project, the foot of a form, what went wrong), so that they all stand in the one column of the rows and are never left at the edge of a window that is wider than it.
pub(super) fn side_room(page_width: f32, sheet: bool) -> f32 {
    if sheet { 0.0 } else { ((page_width - 2.0 * controls::XL - PAGE_MOST) / 2.0).max(0.0).floor() }
}

/// How much shorter a row is where the density asked for is the compact one: half of what a settings row loses there.
fn density_cut() -> f32 {
    let comfortable = 52.0;
    ((comfortable - crate::scale::row_height(crate::scale::Row::Setting)) / 2.0).max(0.0)
}

/// How tall a row is: with a hint or without.
pub(super) fn row_height(hint: bool) -> f32 {
    (if hint { ROW_HINT } else { ROW }) - density_cut()
}

// ---- the list of pages -----------------------------------------------------------------------------------------------

/// Where a page stands in the list: what a person sets up for themselves, the work that Cursio does for them, and what is behind the fold `Advanced`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cluster {
    Own,
    Work,
    Advanced,
}

impl Page {
    /// The cluster the page is listed in. The first two are the nine entries; the pages of the third are behind `Advanced` and are moved, a pack at a time, into the nine.
    pub(super) fn cluster(self) -> Cluster {
        match self {
            Page::General | Page::Appearance | Page::Terminal | Page::Shortcuts | Page::Notifications => Cluster::Own,
            Page::Agents | Page::Projects | Page::Computers | Page::Schedules => Cluster::Work,
            _ => Cluster::Advanced,
        }
    }
}

/// Every page, in the order the list shows them. Customize is last and has no row: it is a sheet of its own.
pub(super) const LIST: [Page; Page::ALL.len()] = [
    Page::General,
    Page::Appearance,
    Page::Terminal,
    Page::Shortcuts,
    Page::Notifications,
    Page::Agents,
    Page::Projects,
    Page::Computers,
    Page::Schedules,
    Page::Dictation,
    Page::Rail,
    Page::Tools,
    Page::Subscriptions,
    Page::Accounts,
    Page::Plugins,
    Page::Permissions,
    Page::PcSetup,
    Page::Diagnostics,
    Page::Updates,
    Page::About,
    Page::Customize,
];

/// The pages that have a row in the list, in its order, with the fold shut (the nine) or open (all of them): what the arrow keys walk.
pub(super) fn shown(open: bool) -> Vec<Page> {
    LIST.into_iter().filter(|page| page.listed() && (open || page.cluster() != Cluster::Advanced)).collect()
}

/// What stands in the list of pages, from the top: a page, the gap that tells one cluster from the next, or the line of the fold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Child {
    Page(Page),
    Gap,
    Fold,
}

/// The children of the list, top to bottom: the two clusters with a gap between them, a gap and the line of the fold, and under it, while the fold is open, the pages behind it.
pub(super) fn children(open: bool) -> Vec<Child> {
    let mut list = Vec::new();
    for cluster in [Cluster::Own, Cluster::Work] {
        if !list.is_empty() {
            list.push(Child::Gap);
        }
        list.extend(LIST.iter().filter(|page| page.listed() && page.cluster() == cluster).map(|page| Child::Page(*page)));
    }
    list.push(Child::Gap);
    list.push(Child::Fold);
    if open {
        list.extend(LIST.iter().filter(|page| page.listed() && page.cluster() == Cluster::Advanced).map(|page| Child::Page(*page)));
    }
    list
}

/// Where a page is among the children of the list, so that the list can be scrolled to it.
pub(super) fn child_of(page: Page, open: bool) -> usize {
    children(open).iter().position(|child| *child == Child::Page(page)).unwrap_or(0)
}

/// Whether the fold of the list is open for this page: it was opened, or the page is behind it. A page that is shown is never hidden by a shut fold.
pub(super) fn fold_open_for(page: Page, was_open: bool) -> bool {
    was_open || page.cluster() == Cluster::Advanced
}

/// Where a key of the list goes from the page that is open, by the one rule of the arrows (`controls::walk`) over the pages that are shown; the one thing it adds is the fold: Down or End
/// from the last of the nine, while the fold is shut, goes on into the fold and opens it, so that a hand that stays on the keyboard reaches every page. `None` is a key that is not the
/// list's. The answer is the page and whether the fold is open after it.
pub(super) fn walk(from: Page, key: &str, open: bool, held: bool) -> Option<(Page, bool)> {
    let visible = shown(open);
    let at = visible.iter().position(|page| *page == from).unwrap_or(0);
    if !open && !held && at + 1 == visible.len() && matches!(key, "down" | "end") {
        let mut behind = shown(true).into_iter().filter(|page| page.cluster() == Cluster::Advanced);
        let into = if key == "down" { behind.next() } else { behind.next_back() };
        if let Some(into) = into {
            return Some((into, true));
        }
    }
    controls::walk(key, at, visible.len(), held).map(|to| (visible[to], open))
}

// ---- how it is drawn -----------------------------------------------------------------------------------------------

/// The line between two rows of a card.
pub(super) fn rule(theme: &Theme) -> Div {
    div().absolute().top_0().left(px(RULE_INSET)).right(px(RULE_INSET)).h(px(1.0)).bg(design::line(theme, Tone::Card))
}

/// The title of a group of rows, over its card. Its box is known to the scripts as `settings-header-NAME`, as the label it replaces was.
pub(super) fn group_title(title: &'static str, theme: &Theme) -> Div {
    let slug = crate::probe::slug(crate::i18n::source(title), || "section".to_string());
    div().w_full().flex_none().px(px(controls::MD)).child(crate::probe::named(
        div()
            .h(px(GROUP_LINE))
            .flex()
            .items_center()
            .text_size(px(GROUP_SIZE))
            .line_height(px(GROUP_LINE))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(theme.text)
            .child(title),
        move || format!("settings-header-{slug}"),
    ))
}

/// The title of a part of a fold: a quiet word over the rows that belong together, inside the one card that the fold is (a fold has no cards of its own, so a title is how a long
/// fold stays a few short parts). It is a block with no label (a search does not list it), which the card gives the room of a form over and under; the title takes back most of
/// the room under it, so that it stands with the rows it names. Its box is known to the scripts as `settings-part-NAME`.
pub(super) fn part_title(title: &'static str, theme: &Theme) -> Item {
    let slug = crate::probe::slug(crate::i18n::source(title), || "part".to_string());
    let body = crate::probe::named(
        div()
            .mx(px(controls::MD))
            .mb(px(-(controls::MD - controls::XS)))
            .text_size(px(HINT_SIZE))
            .line_height(px(HINT_LINE))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(theme.text_dim)
            .child(title),
        move || format!("settings-part-{slug}"),
    );
    Item::Block { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
}

/// A row that a helper made before the calm rows existed, drawn in the calm shape: the hint is cut to the limit (a status that a program words is not held to it by the page that says
/// it) and the row is the one family of rows. A page that builds its own rows makes them with `calm_row`.
pub(super) fn calmed(item: Item) -> Item {
    let cut = |row: super::Row| super::Row {
        detail: row.detail.map(|(text, colour)| (SharedString::from(cut_hint(&text)), colour)),
        calm: true,
        ..row
    };
    match item {
        Item::Row(row) => Item::Row(cut(row)),
        Item::Pointer(row) => Item::Pointer(cut(row)),
        other => other,
    }
}

impl SettingsView {
    /// A row of the calm shape: its name and control, and the one line under the name where the name cannot carry it. A row is the same wherever a page puts it.
    pub(super) fn calm_row(&self, row: Row, control: impl IntoElement + 'static) -> Item {
        let hint = (!row.hint.is_empty()).then(|| (SharedString::from(cut_hint(tr!(row.hint))), self.theme.text_dim));
        match self.row_told(tr!(row.name), hint, row.words, control) {
            Item::Row(made) => Item::Row(super::Row { calm: true, tipped: false, ..made }),
            other => other,
        }
    }

    /// A calm row whose line under the name is made when the page is drawn (a version, a time, how a thing stands): the row of `calm_row`, with its line given as text and in an ink,
    /// and cut at the limit like every other. Nothing under the name when the line is empty.
    pub(super) fn calm_told(&self, name: &'static str, hint: Option<(String, Hsla)>, words: &'static str, control: impl IntoElement + 'static) -> Item {
        let told = hint.filter(|(text, _)| !text.is_empty()).map(|(text, ink)| (SharedString::from(cut_hint(&text)), ink));
        match self.row_told(tr!(name), told, words, control) {
            Item::Row(made) => Item::Row(super::Row { calm: true, ..made }),
            other => other,
        }
    }

    /// A calm row whose hint says how the setting stands now (a sentence that changes with it) and not a constant of the page: the same row, the line cut to the limit.
    pub(super) fn calm_says(&self, name: &'static str, hint: Option<SharedString>, words: &'static str, control: impl IntoElement + 'static) -> Item {
        let hint = hint.filter(|hint| !hint.is_empty()).map(|hint| (SharedString::from(cut_hint(&hint)), self.theme.text_dim));
        match self.row_told(tr!(name), hint, words, control) {
            Item::Row(made) => Item::Row(super::Row { calm: true, ..made }),
            other => other,
        }
    }

    /// A calm row whose line under the name is made when the page is drawn and is READ, not a tip on the name: what a setting that holds a line to type does as it stands (what a new Terminal
    /// pane runs, what a refused prefix says). The line is cut at the limit like every other, and nothing stands under the name where it is empty. The name is given as `row` takes it, said in the
    /// person's language already.
    pub(super) fn calm_drawn(&self, name: &'static str, hint: Option<(String, Hsla)>, words: &'static str, control: impl IntoElement + 'static) -> Item {
        let told = hint.filter(|(text, _)| !text.is_empty()).map(|(text, ink)| (SharedString::from(cut_hint(&text)), ink));
        match self.row_told(name, told, words, control) {
            Item::Row(made) => Item::Row(super::Row { calm: true, tipped: false, ..made }),
            other => other,
        }
    }

    /// A calm row that holds a line to type: the name with its line under it, and the field with its acts under that, so that the line is read whole at every width. Beside the
    /// field a hint had 280 points on the widest page and was cut after half a sentence (`FIELD_WORDS_ROOM` is more than the room that is left there, so the field never stands beside it).
    pub(super) fn calm_field(&self, name: &'static str, hint: Option<(String, Hsla)>, words: &'static str, field: Stateful<Div>, acts: Vec<AnyElement>) -> Item {
        words_room(self.calm_drawn(name, hint, words, self.field_control_of(FIELD_WIDTH, field, acts)), FIELD_WORDS_ROOM)
    }

    /// The same for a line to type that needs more than a command's width (what a plugin is added from: a link, a folder or a name).
    pub(super) fn field_control_of(&self, width: f32, field: Stateful<Div>, acts: Vec<AnyElement>) -> Div {
        div().flex().items_center().gap(px(controls::SM)).child(div().w(px(width)).flex_none().child(field.w_full())).children(acts)
    }

    /// A group of calm rows under a title of at most two words; a group with no title is the page's one card, which the next item follows without a break.
    pub(super) fn calm_group(&self, group: Group, rows: Vec<Item>) -> Vec<Item> {
        if group.title.is_empty() {
            return rows;
        }
        let mut items = vec![Item::Heading(tr!(group.title))];
        items.extend(rows);
        items.push(Item::Break);
        items
    }

    /// A list of things (computers, automations, plugins, the steps of a set-up) as ONE card of calm lines with a rule between them, where what a line opens stands under it inside the card.
    /// The card is one thing of the page, so a list that grows is no row-count offender and a search lists it by its `label`; the lines are the shell's own (`calm_line`: 36 high, 44 with a hint).
    /// A line that a search went to by its own title (the page tells the search of it as `Item::Within`, which only takes the page to this card) is lit where it stands; the card is lit for its `label`.
    pub(super) fn calm_list(&self, label: &'static str, _words: &'static str, lines: Vec<ListLine>) -> Item {
        let theme = self.theme;
        let mut card = controls::settings_card(&theme);
        for (at, line) in lines.into_iter().enumerate() {
            let Item::Row(row) = line.row else { continue };
            let lit = row.title != label && self.flash.as_ref().is_some_and(|flash| flash.page == self.page && flash.title == row.title);
            let drawn_line = self.calm_line(row, lit);
            let drawn_line = match line.probe {
                Some(probe) => named(div().w_full().child(drawn_line), move || probe).into_any_element(),
                None => drawn_line,
            };
            let piece = div().w_full().flex_none().relative().when(at > 0, |piece| piece.child(rule(&theme))).child(drawn_line);
            card = card.child(piece).children(line.under);
        }
        Item::Card { label, #[cfg(test)] words: _words, body: card.into_any_element() }
    }

    /// The fold `More` at the foot of a page: the rows behind it, with their number on its line.
    pub(super) fn calm_more(&self, fold: MoreFold, rows: Vec<Item>, cx: &mut Context<Self>) -> Item {
        self.calm_more_with(fold, None, rows, cx)
    }

    /// The same for a page whose keyboard walk reaches the line of `More` (`stop` is the name of its stop of the Tab key): Enter and Space open it and shut it, and the keyboard stays on it.
    pub(super) fn calm_more_stop(&self, fold: MoreFold, stop: &str, rows: Vec<Item>, cx: &mut Context<Self>) -> Item {
        self.calm_more_with(fold, Some(stop), rows, cx)
    }

    /// A fold with a name of its own (`Sounds (4)`), for a page whose seldom-wanted rows are too many for one `More (14)`: the same fold, the same memory of being open, and a search that goes to
    /// a row in it opens it.
    pub(super) fn calm_fold(&self, fold: MoreFold, title: &'static str, rows: Vec<Item>, cx: &mut Context<Self>) -> Item {
        let label = MoreFold::titled(title, rows_in(&rows));
        self.calm_fold_of(fold, label, None, rows, cx)
    }

    fn calm_more_with(&self, fold: MoreFold, stop: Option<&str>, rows: Vec<Item>, cx: &mut Context<Self>) -> Item {
        let label = MoreFold::label(rows_in(&rows));
        self.calm_fold_of(fold, label, stop, rows, cx)
    }

    fn calm_fold_of(&self, fold: MoreFold, label: String, stop: Option<&str>, rows: Vec<Item>, cx: &mut Context<Self>) -> Item {
        let open = self.expanded_advanced.contains(fold.id);
        let header = self.calm_more_line(fold, label, open, stop, cx);
        Item::Advanced(Advanced { id: fold.id, open, header, items: rows })
    }

    /// The same fold for what is not rows (a block of its own for each thing): the line says how many things there are, which the caller counts.
    pub(super) fn calm_more_of(&self, fold: MoreFold, count: usize, items: Vec<Item>, cx: &mut Context<Self>) -> Item {
        self.calm_fold_of(fold, MoreFold::label(count), None, items, cx)
    }

    /// The last line of a list that keeps the agents that are not installed out of sight: how many there are, in the quiet ink (`Not installed: 6`), and the one button that lists them or folds them again.
    /// The list of the Agents page and the list of the Tools page end in this same line, so it is drawn here and nowhere else: `words` and `toggle` are what the scripts call its text and its button, and
    /// `press` is what the button does (each list keeps its own memory of being open).
    pub(super) fn calm_missing_line(&self, count: usize, shown: bool, words: &'static str, toggle: &'static str, press: impl Fn(&mut Self, &mut Context<Self>) + 'static, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .w_full()
            .flex_none()
            .h(px(row_height(false)))
            .px(px(controls::MD))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .child(named(
                div().min_w_0().text_size(px(HINT_SIZE)).line_height(px(HINT_LINE)).text_color(theme.text_faint).child(SharedString::from(tr_f!("Not installed: {count}", count = count))),
                move || words.to_string(),
            ))
            .child(named(
                widgets::button(toggle, if shown { tr!("Hide") } else { tr!("Show") }, Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| press(this, cx))),
                move || toggle.to_string(),
            ))
    }

    /// The chevron at the end of the line of a fold: down while it is shut and up while it is open. The fold that was pressed last turns between the two for `FOLD_TURN` (where motion is
    /// wanted) and ends on the picture that stands for the state; every other fold, and every fold of a page that has just opened, is drawn still.
    pub(super) fn fold_chevron(&self, id: &'static str, open: bool) -> AnyElement {
        let theme = self.theme;
        let (turned, epoch) = self.fold_turned;
        if turned != id || !widgets::moves() {
            return glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_dim).into_any_element();
        }
        let key = (ElementId::from(SharedString::from(format!("fold-chevron-{id}"))), epoch.to_string());
        widgets::eased(true, glyph(assets::CHEVRON_DOWN, controls::ICON, theme.text_dim), key, FOLD_TURN, move |svg, done| {
            let along = widgets::Tempo::TURN.curve.at(done.clamp(0.0, 1.0));
            svg.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(0.5 * if open { along } else { 1.0 - along })))
        })
    }

    /// The line of a fold: `More (3)` and the chevron that says whether it is open. It is as tall as a row of one line and the press is anywhere on it.
    fn calm_more_line(&self, fold: MoreFold, label: String, open: bool, stop: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = fold.id;
        let line = div()
            .id(SharedString::from(format!("settings-advanced-{id}")))
            .relative()
            .w_full()
            .flex_none()
            .h(px(row_height(false)))
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .when(open, |line| line.shaped_top(Form::Panel))
            .when(!open, |line| line.shaped(Form::Panel))
            .cursor_pointer()
            .lit_shaped(&theme, Lit::Row)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_advanced(id, window, cx)))
            .when(open, |line| line.child(div().absolute().bottom_0().left(px(RULE_INSET)).right(px(RULE_INSET)).h(px(1.0)).bg(design::line(&theme, Tone::Card))))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(NAME_SIZE))
                    .line_height(px(NAME_LINE))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .child(SharedString::from(label)),
            )
            .child(self.fold_chevron(id, open));
        let line = match stop {
            Some(name) => self.row_stop(line, name, cx),
            None => line,
        };
        named(line, move || format!("settings-advanced-{id}")).into_any_element()
    }

    /// One setting as a calm row: its name at the left with the hint under it on one line, its control at the right. The row is 36 high, 44 with a hint, and does not grow with its words
    /// where the window is wide: a hint that is too long is cut there. In a narrow window the control goes under the name as the rows have always done (a row that asks for room for its words,
    /// `words_room`, does the same wherever its line is too short for both), and a hint that does not fit a line takes a second one and is cut only at the second (`hint_room`).
    pub(super) fn calm_line(&self, row: super::Row, lit: bool) -> AnyElement {
        let theme = self.theme;
        // The words of a row made the old way are in the quiet ink and are a tip on its name; the hint of a row that `calm_row` makes is drawn.
        let told = row.detail.is_some() && !row.tipped;
        let tip = if row.tipped { row.detail.as_ref().map(|(detail, _)| detail.to_string()) } else { None };
        // A control with a picture to choose by, or chips that wrap, makes its row as tall as it is.
        let tall = row.fit != super::RowFit::Line;
        // A row that asks for room for its words (`words_room`) puts its control under them where the line is too short for both; any other row does it only where the window is narrow. The
        // room is for words that are drawn: where the hint is a tip on the name, the control stays at the right of the row, as it does in every other.
        let narrow_rows = self.rows_wrap.get() || self.rows_in_column.get();
        // Where the rows wrap, the words of a row that tells a hint keep the room for it in two lines before its control stands beside them (`hint_room`), and the hint takes the second line it needs and is
        // not cut at the first.
        let hint_chars = row.detail.as_ref().filter(|_| told).map_or(0, |(detail, _)| detail.chars().count());
        let words_least = row.words_least.filter(|_| told).or_else(|| (narrow_rows && told).then(|| hint_room(hint_chars)));
        let wrap = narrow_rows || words_least.is_some();
        let (title, flip, pointed) = (row.title, row.flip.clone(), row.pointed.clone());
        // A row whose whole line is a press (a switch's) is lit as one thing, its switch inside, and so stands in from the card by the room of a lit row.
        let room = if flip.is_some() { Lit::Row.room() } else { row.room };
        let (dim, mark) = match row.differs {
            project_scope::Differs::Never => (self.in_project(), None),
            project_scope::Differs::May => (false, None),
            project_scope::Differs::Does(mark) => (false, Some(mark)),
        };
        let look = dim.then(|| project_scope::dimmed(&theme, row.detail.as_ref().map_or(theme.text_dim, |(_, color)| *color)));
        let name = named(
            div()
                .text_size(px(NAME_SIZE))
                .line_height(px(NAME_LINE))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(look.map_or(theme.text, |look| look.title.0))
                .when_some(look.filter(|look| look.title.1 < 1.0), |name, look| name.opacity(look.title.1))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(row.title),
            || format!("settings-row-{}", probe::slug(crate::i18n::source(row.title), || "row".to_string())),
        );
        let name = match tip {
            Some(words) => name.id(SharedString::from(format!("settings-tip-{title}"))).tooltip(widgets::tip_of(words, None, theme)).into_any_element(),
            None => name.into_any_element(),
        };
        let heading = if dim || mark.is_some() {
            div()
                .flex()
                .items_center()
                .gap_x(px(controls::SM))
                .child(div().min_w_0().child(name))
                .when(dim, |head| {
                    head.child(named(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .text_color(look.map_or(theme.text_faint, |look| look.note.0))
                            .when_some(look.filter(|look| look.note.1 < 1.0), |note, look| note.opacity(look.note.1))
                            .child(tr!(project_scope::SAME_FOR_EVERY_PROJECT)),
                        move || format!("settings-same-{}", probe::slug(crate::i18n::source(title), || "row".to_string())),
                    ))
                })
                .children(mark)
                .into_any_element()
        } else {
            name
        };
        let detail_name = row.detail_name;
        let line = div()
            .w_full()
            .flex_none()
            .relative()
            .when(lit, |line| line.child(self.wash(0.0, Form::Control.corner())))
            .when(!wrap && !tall, |line| line.h(px(row_height(told))))
            .when(wrap || tall, |line| line.min_h(px(row_height(told))).py(px(controls::XS)))
            .when(wrap, |line| line.flex_wrap().gap_y(px(controls::XS)))
            .px(px(controls::MD - room))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(
                div()
                    .flex_1()
                    .when(wrap, |words| words.min_w(px(words_least.unwrap_or(ROW_WORDS_LEAST))))
                    .when(!wrap, |words| words.min_w_0())
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(heading)
                    .when_some(row.detail.filter(|_| !row.tipped), |column, (detail, color)| {
                        // A hint that takes a second line never leaves its last word alone there.
                        let detail = if narrow_rows { SharedString::from(crate::chat_states::keep_last_two(&detail)) } else { detail };
                        let words = div()
                            .w_full()
                            .overflow_hidden()
                            .when(!narrow_rows, |words| words.whitespace_nowrap().text_ellipsis())
                            .when(narrow_rows, |words| words.line_clamp(HINT_LINES_NARROW).text_ellipsis())
                            .text_size(px(HINT_SIZE))
                            .line_height(px(HINT_LINE))
                            .text_color(look.map_or(color, |look| look.detail.0))
                            .when_some(look.filter(|look| look.detail.1 < 1.0), |words, look| words.opacity(look.detail.1))
                            .child(detail);
                        match detail_name {
                            Some(name) => column.child(named(words, move || name.to_string())),
                            None => column.child(words),
                        }
                    }),
            )
            .child(
                div()
                    .when(flip.is_some(), controls::own_press)
                    .when(!tall, |control| control.flex_none())
                    .when(tall, |control| control.max_w_full().min_w_0())
                    .flex()
                    .items_center()
                    .when_some(look, |control, look| control.opacity(look.control))
                    .child(row.control)
                    .when(probing_controls(), |control| {
                        named(control, move || format!("settings-control-{}", probe::slug(crate::i18n::source(title), || "row".to_string())))
                    }),
            );
        match flip {
            Some(flip) => div()
                .w_full()
                .flex_none()
                .px(px(room))
                .child(
                    div()
                        .id(SharedString::from(format!("settings-row-{title}")))
                        .w_full()
                        .cursor_pointer()
                        .lit(&theme, Lit::Row)
                        .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
                        .child(line),
                )
                .into_any_element(),
            None => match pointed {
                Some(pointed) => line
                    .id(SharedString::from(format!("settings-pointed-{title}")))
                    .on_hover(move |on: &bool, window, cx| pointed(*on, window, cx))
                    .into_any_element(),
                None => line.into_any_element(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_counted_as_a_person_counts_them() {
        assert_eq!(words_of("Tile keys"), 2);
        assert_eq!(words_of("Fence OpenCode, omp and Pi"), 5);
        assert_eq!(words_of("Tabs \u{b7} Panes - and more"), 4, "a sign standing alone is no word");
        assert_eq!(words_of(""), 0);
    }

    #[test]
    fn a_name_of_four_words_and_a_hint_over_the_line_are_faults_and_the_limits_themselves_are_not() {
        assert!(faults_of("Undo an answer", "").is_empty());
        assert_eq!(faults_of("Show agents that run outside", ""), vec![Fault::Name(5)]);
        assert!(faults_of("A B C", &"x".repeat(HINT_CHARS_MOST)).is_empty());
        assert_eq!(faults_of("A", &"x".repeat(HINT_CHARS_MOST + 1)), vec![Fault::Hint(HINT_CHARS_MOST + 1)]);
        let both = Row::new("One two three four").hint("Short").faults();
        assert_eq!(both, vec![Fault::Name(4)]);
    }

    #[test]
    fn a_long_hint_is_cut_with_an_ellipsis_at_the_end_of_a_whole_letter() {
        assert_eq!(cut_hint("Short"), "Short");
        let long = "word ".repeat(40);
        let cut = cut_hint(&long);
        assert!(cut.chars().count() <= HINT_CHARS_MOST, "{cut}");
        assert!(cut.ends_with('\u{2026}'));
        let family = format!("{}{}", "a".repeat(HINT_CHARS_MOST - 2), "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} and more");
        assert!(!cut_hint(&family).contains('\u{200d}') || cut_hint(&family).matches('\u{1f468}').count() == 1, "a family of emoji is kept whole or left out");
    }

    #[test]
    fn a_language_with_longer_words_is_given_more_letters_before_its_hint_is_cut() {
        let longer = "\u{44f}".repeat(HINT_CHARS_MOST + 40);
        assert!(cut_hint(&longer).chars().count() <= HINT_CHARS_MOST, "English holds the number of the rule");
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        assert_eq!(cut_hint(&longer), longer, "a Russian sentence that is half as long again is told whole");
        let far_over = "\u{44f}".repeat(3 * HINT_CHARS_MOST);
        assert!(cut_hint(&far_over).chars().count() <= HINT_CHARS_MOST + HINT_CHARS_MOST / 2, "and one far over is still cut");
    }

    #[test]
    fn a_group_title_has_two_words_at_most() {
        assert!(Group { title: "Tab icons" }.fits());
        assert!(!Group { title: "What a tab shows" }.fits());
    }

    #[test]
    fn the_list_has_every_page_once_and_the_nine_entries_are_in_two_clusters() {
        let mut seen: Vec<Page> = LIST.to_vec();
        seen.sort_by_key(|page| Page::ALL.iter().position(|known| known == page));
        assert_eq!(seen, Page::ALL.to_vec(), "LIST is Page::ALL in another order");
        let nine: Vec<Page> = shown(false);
        assert_eq!(nine.len(), 9);
        assert!(nine.iter().all(|page| page.cluster() != Cluster::Advanced));
        assert_eq!(nine[0], Page::General);
        assert_eq!(nine[5], Page::Agents);
    }

    #[test]
    fn the_fold_holds_every_other_listed_page_and_the_sheet_of_customize_is_in_no_list() {
        let behind: Vec<Page> = shown(true).into_iter().filter(|page| page.cluster() == Cluster::Advanced).collect();
        assert_eq!(shown(true).len(), shown(false).len() + behind.len());
        assert!(behind.contains(&Page::About) && behind.contains(&Page::Rail) && behind.contains(&Page::Diagnostics));
        assert!(!shown(true).contains(&Page::Customize));
    }

    #[test]
    fn the_children_of_the_list_have_a_gap_between_the_clusters_and_the_fold_line_after_them() {
        let shut = children(false);
        assert_eq!(shut.iter().filter(|child| matches!(child, Child::Gap)).count(), 2);
        assert_eq!(shut.last(), Some(&Child::Fold), "shut, the fold line is the last thing in the list");
        let open = children(true);
        let fold_at = open.iter().position(|child| *child == Child::Fold).unwrap();
        assert!(open[fold_at + 1..].iter().all(|child| matches!(child, Child::Page(page) if page.cluster() == Cluster::Advanced)));
        assert_eq!(open.iter().filter(|child| matches!(child, Child::Page(_))).count(), shown(true).len());
    }

    #[test]
    fn a_page_behind_the_fold_opens_it_and_the_list_scrolls_to_where_the_page_is() {
        assert!(fold_open_for(Page::About, false));
        assert!(!fold_open_for(Page::General, false));
        assert!(fold_open_for(Page::General, true));
        let at = child_of(Page::General, false);
        assert_eq!(children(false)[at], Child::Page(Page::General));
        assert_eq!(children(true)[child_of(Page::Rail, true)], Child::Page(Page::Rail));
    }

    #[test]
    fn the_arrows_walk_the_nine_and_open_the_fold_from_the_last_of_them() {
        let nine = shown(false);
        let last = *nine.last().unwrap();
        assert_eq!(walk(Page::General, "down", false, false), Some((nine[1], false)));
        assert_eq!(walk(Page::General, "up", false, false), Some((last, false)), "up from the first comes round, as the arrows always do");
        let (into, opened) = walk(last, "down", false, false).expect("the last page of the nine goes on into the fold");
        assert!(opened && into.cluster() == Cluster::Advanced, "{into:?}");
        assert_eq!(walk(into, "up", true, false), Some((last, true)));
        assert_eq!(walk(Page::Agents, "home", false, false), Some((Page::General, false)));
        assert_eq!(walk(Page::Agents, "end", false, false), Some((last, false)), "End goes to the last page that is shown");
        assert_eq!(walk(last, "end", false, false), Some((Page::About, true)), "and from there into the fold, which it opens");
        assert_eq!(walk(last, "down", false, true), Some((last, false)), "a key that is held stops at the end and opens nothing");
        assert_eq!(walk(Page::General, "x", false, false), None);
    }

    #[test]
    fn the_fold_says_how_many_rows_it_holds() {
        // MENDED to the new fact: the fold of a page says `Advanced`, as the fold of the list of pages does, and not `More`.
        assert_eq!(MoreFold::label(3), "Advanced (3)");
        assert_eq!(MoreFold::titled("Sounds", 4), "Sounds (4)");
    }

    #[test]
    fn the_rows_under_a_switch_that_is_off_are_not_there_and_under_one_that_is_on_all_are() {
        let rows = || vec![Item::Heading("one"), Item::Heading("two")];
        assert!(dependents(false, rows).is_empty(), "a switch that is off leaves nothing under it");
        assert_eq!(dependents(true, rows).len(), 2);
        let mut asked = false;
        let _ = dependents(false, || {
            asked = true;
            Vec::new()
        });
        assert!(!asked, "what is not drawn is not even made");
    }
}
