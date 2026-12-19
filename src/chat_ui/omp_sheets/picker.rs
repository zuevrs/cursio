//! The data and the plain functions of the one sheet that lists things to pick from: omp's own `picker` (the SDK's `PickerProps`), as Cursio
//! draws it over a Thread, for the sessions to resume (`resume.rs`) and the models to switch to (`models.rs`). A row has a label, facts in
//! columns, badges and role chips; rows stand in groups; the words typed in the search narrow them; one row is lit. Nothing here knows a
//! window: `view.rs` draws what `shown` says and asks `means` what a key is, so that all of it is tested without one.

use crate::chat_ui::model_marks::Lead;
use crate::palette::fuzzy;

/// How a badge is toned: quiet words (recommended), the new one (the text colour), a warning (beta, over the window of the model) and good news (free).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mood {
    Plain,
    New,
    Warn,
    Good,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Badge {
    pub text: String,
    pub mood: Mood,
    /// What it says when it is pointed at.
    pub tip: String,
}

impl Badge {
    pub(super) fn new(text: &str, mood: Mood, tip: &str) -> Badge {
        Badge { text: text.to_string(), mood, tip: tip.to_string() }
    }
}

/// A role that a model is set for (`smol`, `slow`): it has a solid outline when the person set it and a dashed one when omp chose it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chip {
    pub text: String,
    pub by_hand: bool,
    /// The chip that says the model is the one in use: it is drawn in the good colour. A flag, and not its word, which a role may also be called and which another language says another way (b4888).
    pub current: bool,
}

/// One row of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Item {
    /// What is given back when the row is picked: the file of a session, the `provider/id` of a model.
    pub id: String,
    pub label: String,
    /// How many letters at the start of the label are drawn dim: the provider of a model, `anthropic/`.
    pub dim_to: usize,
    /// A second line under the label (the folder of a session in the view of all of them).
    pub detail: String,
    pub mono: bool,
    /// What the row starts with: the mark of the company that made the model, as the menu's list has it (`model_marks`), the empty place of one,
    /// or nothing.
    pub lead: Lead,
    /// One for each column of the list, empty where the row has none.
    pub facts: Vec<String>,
    /// The places among `facts` that tell good news and are drawn in the good colour: the price of a model that costs nothing. The row says it, and the words are not looked at (b4888).
    pub good_facts: Vec<usize>,
    pub badges: Vec<Badge>,
    pub chips: Vec<Chip>,
    /// The index of its group in `Props::groups`.
    pub group: usize,
    pub tip: String,
    /// What the pane of the preview says of this row, when it is known as the list is made (a model); a session's is read when it is lit.
    pub glance: Option<Glance>,
    /// The one that is open now (a session) or in use (a model): it is marked, and a pick of it is no change.
    pub current: bool,
    /// A row that is listed only while the search begins with `@` (the roles of a model picker), and never otherwise.
    pub role: bool,
    /// Words that the search reads besides the label and the detail, and that are not drawn.
    pub also: String,
    /// How far in the row stands in a tree (the turns of a session that forked): it is drawn that many steps to the right.
    pub depth: usize,
    /// The row is drawn quiet: a turn that was dropped is there to be read, not to be gone to.
    pub faint: bool,
    /// Where the main button opens the row: a session that this Thread cannot go to opens in a new tab (`sessions::Past::opening_from`), and the foot says so while
    /// the row is lit (`fix198`).
    pub opens: crate::sessions::Opening,
}

/// What the pane of the preview says of the lit row: a title, facts that have a name, what was said (a session's first and last words), the
/// roles a model is set for, and a warning where there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Glance {
    pub title: String,
    pub facts: Vec<(String, String)>,
    /// `(who, what)`, in the order it was said.
    pub turns: Vec<(String, String)>,
    pub chips: Vec<Chip>,
    pub warn: String,
    /// The file that this is the preview of could not be read: the pane says so, and it is read again when the light is put on the row (the file may be back).
    pub unreadable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Column {
    pub head: &'static str,
    /// Its width in points; the numbers of a column stand at its right edge.
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Group {
    pub label: String,
}

/// What a button of the foot does, and the key that does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Do {
    /// Pick the lit row (Return).
    Pick,
    /// Pick it in the other way (a new tab for a session, the task model for a model).
    PickOther,
    /// The other view of the same list (this folder, all projects; Tab).
    Scope,
    /// Clear the search, and then close (Esc).
    Close,
    /// Put what `Props::copies` holds at this place on the clipboard (the session's id, its file).
    Copy(usize),
    /// Ask the agent for its own words on what the window tells (the command that opened it is sent to it as typed; they come as a note in the Thread).
    Ask,
    /// Ask omp what its context is made of (`/context`, sent as typed; the reply is the card of the command in the Thread).
    AskContext,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Action {
    pub what: Do,
    pub label: String,
    /// The key in the words of the hint (`Return`, `Tab`, `Esc`); empty where it has none.
    pub key: &'static str,
    /// The main button of the foot: it is last, and it is filled.
    pub primary: bool,
    /// At the left of the foot, apart from the rest.
    pub left: bool,
    /// The button is drawn and is off, and this is why (its tip): a window that omp has and this Thread cannot do all of.
    pub off: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Layout {
    /// A card for each row, a preview at the side (sessions).
    #[default]
    Cards,
    /// A line for each row, the facts in columns, a preview under the list (models).
    Rows,
    /// A line for each row, the facts in columns, no preview (the prompts of the history, the turns of a session).
    Plain,
    /// A short table that only tells: a name and what it is on each line, no row to pick and no search (the small windows of omp's information).
    Info,
}


/// The sizes of Tern's `md` and `lg` sheets, in points: how wide and how high at most, and the margin kept round them in a small pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Size {
    #[default]
    Md,
    Lg,
}

impl Size {
    pub(super) fn width(self) -> f32 {
        match self {
            Size::Md => 680.0,
            Size::Lg => 1120.0,
        }
    }

    pub(super) fn height(self) -> f32 {
        match self {
            Size::Md => 540.0,
            Size::Lg => 760.0,
        }
    }
}

/// Everything the sheet draws: what it is called, what it lists, and what its foot offers.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Props {
    pub title: String,
    pub subtitle: String,
    pub placeholder: String,
    /// The picture at the head, a path in the assets.
    pub icon: &'static str,
    /// What the list is of, in the plural (`sessions`, `models`): the words of the count and of the empty list.
    pub noun: &'static str,
    pub size: Size,
    pub layout: Layout,
    pub columns: Vec<Column>,
    pub groups: Vec<Group>,
    pub items: Vec<Item>,
    pub actions: Vec<Action>,
    /// What an empty list says.
    pub empty: String,
    /// What the list says when words were typed and no row has them; none: `No {noun} match "{words}"`.
    pub no_match: &'static str,
    /// A line of plain words under the head: what the window cannot show, or where to look for it.
    pub note: String,
    /// What the buttons of `Do::Copy(n)` put on the clipboard, at the place `n`.
    pub copies: Vec<String>,
    /// The head has no search: a window that only tells has nothing to look through.
    pub no_search: bool,
}

impl Props {
    pub(super) fn action(&self, what: Do) -> Option<&Action> {
        self.actions.iter().find(|action| action.what == what)
    }
}

/// One line of the list as it is drawn, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// The heading of a group, before its first row.
    Head(usize),
    Item(usize),
}

/// What the words typed in the search leave of the list: the lines to draw, and for each row the places of its label that matched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Shown {
    pub lines: Vec<Line>,
    /// `(item, places)`: the characters of the label that the words matched, for the row to bold.
    pub hits: Vec<(usize, Vec<usize>)>,
    /// How many rows are left.
    pub count: usize,
    pub searching: bool,
}

impl Shown {
    pub(super) fn items(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().filter_map(|line| match line {
            Line::Item(at) => Some(*at),
            Line::Head(_) => None,
        })
    }

    pub(super) fn places(&self, item: usize) -> &[usize] {
        self.hits.iter().find(|(at, _)| *at == item).map_or(&[], |(_, places)| places.as_slice())
    }
}

/// How many rows are drawn at most: a search of one letter finds nearly all of a long list, and a list is not drawn row by row past this
/// (Tern's list of over 200 rows went blank when the lit row moved: a plain column of a bounded number of rows cannot).
pub(super) const MOST_ROWS: usize = 300;

/// What `query` leaves of the list. Nothing typed: every row, in its groups, in the order the list has them, a heading before the first row of
/// each group that has a label. Words typed: the rows whose label, detail or hidden words have all of them (a word is matched letter by
/// letter in order, as the palette matches), best first, with no headings. A row is never listed twice and never drawn over another: the
/// lines are a list of rows, each once.
pub(super) fn shown(props: &Props, query: &str) -> Shown {
    // A search that begins with `@` lists the rows that are roles and nothing else; the rest of it are the words to find among them.
    let query = query.trim_start();
    let at = query.starts_with('@');
    let words: Vec<&str> = query.trim_start_matches('@').split_whitespace().collect();
    if words.is_empty() && !query.starts_with('@') {
        let mut lines = Vec::new();
        let mut count = 0;
        for (group, head) in props.groups.iter().enumerate() {
            let mut first = true;
            for (at, _) in props.items.iter().enumerate().filter(|(_, item)| item.group == group && !item.role) {
                if count == MOST_ROWS {
                    break;
                }
                if first && !head.label.is_empty() {
                    lines.push(Line::Head(group));
                }
                first = false;
                lines.push(Line::Item(at));
                count += 1;
            }
        }
        return Shown { lines, hits: Vec::new(), count, searching: false };
    }
    let mut found: Vec<(i32, usize, Vec<usize>)> = Vec::new();
    for (place, item) in props.items.iter().enumerate().filter(|(_, item)| item.role == at) {
        let mut score = 0;
        let mut places: Vec<usize> = Vec::new();
        let mut all = true;
        for word in &words {
            // The label first, as it is what the person reads; then the words that go with the row.
            if let Some((got, spots)) = fuzzy(word, &item.label) {
                score += got;
                places.extend(spots);
            } else if let Some((got, _)) = fuzzy(word, &format!("{} {}", item.detail, item.also)) {
                score += got - 20;
            } else {
                all = false;
                break;
            }
        }
        if all {
            places.sort_unstable();
            places.dedup();
            found.push((score, place, places));
        }
    }
    // With no words (only the `@`) the roles stand in the order they were given.
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.truncate(MOST_ROWS);
    let count = found.len();
    let lines = found.iter().map(|(_, place, _)| Line::Item(*place)).collect();
    let hits = found.into_iter().map(|(_, place, places)| (place, places)).collect();
    Shown { lines, hits, count, searching: true }
}

/// Which row is lit after the list changed (a word typed, or a new list): the one that was, where it is still there, else the first.
pub(super) fn keep_lit(shown: &Shown, lit: Option<usize>) -> Option<usize> {
    lit.filter(|lit| shown.items().any(|at| at == *lit)).or_else(|| shown.items().next())
}

/// The row that an arrow moves the light to: `by` rows down (up when it is under zero) from the lit one, and it stops at the first and the
/// last row, as a list does that is not a ring. No row is lit yet: the first, or the last going up.
pub(super) fn step(shown: &Shown, lit: Option<usize>, by: isize) -> Option<usize> {
    let rows: Vec<usize> = shown.items().collect();
    if rows.is_empty() {
        return None;
    }
    let from = lit.and_then(|lit| rows.iter().position(|at| *at == lit));
    let to = match from {
        Some(at) => (at as isize + by).clamp(0, rows.len() as isize - 1) as usize,
        None if by < 0 => rows.len() - 1,
        None => 0,
    };
    Some(rows[to])
}

/// What the list shows after rows were added at the end of `Props::items` (the older sessions of a history that was read in two parts), `old` being what it showed before: the rows that were listed keep their
/// places and the new rows stand after them. With no words in the search the groups do it already (an older row comes after the rows that are listed, in their group or in a later one), so the list is `new` as it
/// is. With words the rows are ranked by how well they match, and a new row that matches better than a listed one would come above it, under the person's hand: it comes after the listed rows instead, and the
/// next word typed ranks them all again.
pub(super) fn grown(old: &Shown, new: Shown) -> Shown {
    if !old.searching || !new.searching {
        return new;
    }
    let listed = |at: &usize| new.lines.iter().any(|line| *line == Line::Item(*at));
    let kept: Vec<Line> = old.items().filter(listed).map(Line::Item).collect();
    let fresh: Vec<Line> = new.items().filter(|at| !old.items().any(|was| was == *at)).map(Line::Item).collect();
    let lines: Vec<Line> = kept.into_iter().chain(fresh).collect();
    let count = lines.len();
    Shown { lines, hits: new.hits, count, searching: true }
}

/// How many previews are read in one round, the lit row's and those of the rows round it, and how far from the lit row a row may stand and have its preview read ahead of the arrow. A preview is two short
/// reads of a file (`resume::preview_of`), so a dozen of them are no weight on a disk, and an arrow reaches its neighbours before the next rest; a list that was not walked is not read to its end.
pub(super) const MOST_AHEAD: usize = 12;

/// Which rows have their previews read, and in which order: the lit one first (the pane at the side shows it), then the rows that are on screen, the nearest to the lit one first and the one below it
/// before the one above, and then the rows beyond the screen in the same way, none of them further than `most` places from the lit one and `most` of them at the most. `rows` are the rows as the list stands,
/// in order (`Shown::items`), `lit` is the place of the lit one among them, `on_screen` the places of the rows that the window of the list draws, and `wanted` says whether a row still needs its preview
/// (one that was read takes no place of the `most`).
pub(super) fn read_order(rows: &[usize], lit: usize, on_screen: std::ops::Range<usize>, most: usize, wanted: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut places: Vec<usize> = (0..rows.len()).filter(|place| place.abs_diff(lit) <= most && wanted(rows[*place])).collect();
    places.sort_by_key(|place| (*place != lit, !on_screen.contains(place), place.abs_diff(lit), *place < lit));
    places.into_iter().take(most).map(|place| rows[place]).collect()
}

/// The places, among the rows of `shown` (`Shown::items`), of the rows that stand on the lines `top` to `bottom` of the list: the first and the last line that the window of the list draws. No such row: none.
pub(super) fn on_screen(shown: &Shown, top: usize, bottom: usize) -> std::ops::Range<usize> {
    let mut place = 0;
    let mut seen: Option<(usize, usize)> = None;
    for (line, kind) in shown.lines.iter().enumerate() {
        if matches!(kind, Line::Item(_)) {
            if (top..=bottom).contains(&line) {
                seen = Some((seen.map_or(place, |(first, _)| first), place));
            }
            place += 1;
        }
    }
    seen.map_or(0..0, |(first, last)| first..last + 1)
}

/// What a press of a key means to the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Means {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    /// Return: the main button.
    Pick,
    /// Cmd and Return: the other way of picking.
    PickOther,
    /// Esc with words in the search: they go, and the sheet stays.
    ClearSearch,
    /// Esc with none.
    Close,
    /// Tab: the other view of the list.
    Scope,
    /// Not the sheet's: the field takes it (letters), or it goes on.
    Pass,
}

/// What the key named `key` (GPUI's name of it) means, with the modifiers held down, when the search has words (`searching`). `platform` is the system's secondary
/// modifier (Command on a Mac, Control on a PC: `windows::secondary`), and `control` the one that is the other system's (`windows::other_than_secondary`).
/// Up and Down are the sheet's wherever the keyboard is, since the search is one line and has no use for them; Home and End are the
/// sheet's only when the search is empty (they move the caret of the field otherwise), or with the system's secondary modifier held: that is the chord of the start and the end of the text on a PC (Control and Home or End),
/// as Command and Up or Down are a Mac's.
pub(super) fn means(key: &str, shift: bool, control: bool, platform: bool, alt: bool, searching: bool) -> Means {
    if control || alt {
        return Means::Pass;
    }
    match key {
        "up" if !platform => Means::Up,
        "down" if !platform => Means::Down,
        "up" => Means::First,
        "down" => Means::Last,
        "pageup" => Means::PageUp,
        "pagedown" => Means::PageDown,
        "home" if platform || !searching => Means::First,
        "end" if platform || !searching => Means::Last,
        "enter" if platform => Means::PickOther,
        "enter" if !shift => Means::Pick,
        "tab" if !shift => Means::Scope,
        "escape" if searching => Means::ClearSearch,
        "escape" => Means::Close,
        _ => Means::Pass,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, label: &str, group: usize) -> Item {
        Item { id: id.into(), label: label.into(), group, ..Item::default() }
    }

    fn props(items: Vec<Item>) -> Props {
        Props {
            title: "Resume".into(),
            subtitle: String::new(),
            placeholder: "Search".into(),
            icon: "",
            noun: "sessions",
            size: Size::Lg,
            layout: Layout::Cards,
            columns: Vec::new(),
            groups: vec![Group { label: "Today".into() }, Group { label: "Earlier".into() }, Group { label: String::new() }],
            items,
            actions: Vec::new(),
            empty: "No sessions yet".into(),
            ..Props::default()
        }
    }

    fn ids(props: &Props, shown: &Shown) -> Vec<String> {
        shown.items().map(|at| props.items[at].id.clone()).collect()
    }

    #[test]
    fn with_nothing_typed_every_row_stands_in_its_group_under_the_heading_of_the_group() {
        let p = props(vec![item("a", "Fix the build", 0), item("b", "Add a flag", 1), item("c", "Write docs", 0), item("d", "Old one", 1)]);
        let shown = shown(&p, "");
        assert_eq!(
            shown.lines,
            [Line::Head(0), Line::Item(0), Line::Item(2), Line::Head(1), Line::Item(1), Line::Item(3)],
            "a heading before the first row of each group, rows in the order the list has them"
        );
        assert_eq!((shown.count, shown.searching), (4, false));
        assert!(shown.hits.is_empty());
    }

    #[test]
    fn a_group_with_no_rows_has_no_heading_and_one_with_no_label_has_none_either() {
        let p = props(vec![item("a", "Fix the build", 2), item("b", "Add a flag", 2)]);
        let shown = shown(&p, "   ");
        assert_eq!(shown.lines, [Line::Item(0), Line::Item(1)], "only spaces typed is nothing typed");
    }

    #[test]
    fn words_that_are_typed_leave_the_rows_that_have_all_of_them_best_first_and_flat() {
        let p = props(vec![
            item("a", "Refactor the settings sheet", 0),
            item("b", "Fix the build", 1),
            item("c", "Fix flaky build test", 0),
            item("d", "Write docs", 1),
        ]);
        let shown = shown(&p, "fix build");
        assert_eq!(ids(&p, &shown), ["b", "c"], "the shorter label that begins with the word first");
        assert!(shown.searching && shown.lines.iter().all(|line| matches!(line, Line::Item(_))), "no heading while searching");
        assert_eq!(shown.count, 2);
        // Where the label matched is told, for the row to bold it.
        assert!(!shown.places(1).is_empty() && shown.places(1).windows(2).all(|pair| pair[0] < pair[1]), "in order, each once");
        assert!(shown.places(1).iter().all(|at| *at < "Fix the build".chars().count()), "the places are the label's");
        assert!(shown.places(3).is_empty(), "a row that is not there has none");
    }

    #[test]
    fn a_row_is_found_by_the_words_it_has_besides_its_label() {
        let mut one = item("a", "Fix the build", 0);
        one.detail = "~/work/cursio".into();
        one.also = "01a14ffa-3e4a".into();
        let p = props(vec![one, item("b", "Write docs", 0)]);
        assert_eq!(ids(&p, &shown(&p, "cursio")), ["a"], "its folder");
        assert_eq!(ids(&p, &shown(&p, "01a14ffa")), ["a"], "its hidden words");
        assert!(shown(&p, "zzz").lines.is_empty());
        assert_eq!(shown(&p, "zzz").count, 0);
    }

    #[test]
    fn no_row_is_listed_twice_and_a_long_list_is_cut_at_the_most() {
        let items: Vec<Item> = (0..MOST_ROWS + 50).map(|n| item(&n.to_string(), &format!("session {n}"), 0)).collect();
        let p = props(items);
        for query in ["", "s"] {
            let shown = shown(&p, query);
            let mut seen: Vec<usize> = shown.items().collect();
            assert_eq!(seen.len(), MOST_ROWS, "{query:?}");
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), MOST_ROWS, "{query:?}: each once");
        }
    }

    #[test]
    fn the_light_stays_on_its_row_while_it_is_there_and_goes_to_the_first_when_it_is_not() {
        let p = props(vec![item("a", "Fix the build", 0), item("b", "Add a flag", 0), item("c", "Write docs", 0)]);
        let all = shown(&p, "");
        assert_eq!(keep_lit(&all, None), Some(0), "nothing lit yet: the first");
        assert_eq!(keep_lit(&all, Some(2)), Some(2));
        let some = shown(&p, "docs");
        assert_eq!(keep_lit(&some, Some(2)), Some(2));
        assert_eq!(keep_lit(&some, Some(0)), Some(2), "the row it was on is gone");
        assert_eq!(keep_lit(&shown(&p, "zzz"), Some(0)), None, "nothing is left to light");
    }

    #[test]
    fn the_arrows_move_the_light_row_by_row_over_the_headings_and_stop_at_the_ends() {
        let p = props(vec![item("a", "One", 0), item("b", "Two", 1), item("c", "Three", 1)]);
        let all = shown(&p, "");
        assert_eq!(step(&all, Some(0), 1), Some(1), "the heading between is not a stop");
        assert_eq!(step(&all, Some(1), 1), Some(2));
        assert_eq!(step(&all, Some(2), 1), Some(2), "the list is not a ring");
        assert_eq!(step(&all, Some(0), -1), Some(0));
        assert_eq!(step(&all, Some(2), -2), Some(0));
        assert_eq!(step(&all, Some(0), 10), Some(2), "a page that is longer than the list goes to the end");
        assert_eq!(step(&all, None, 1), Some(0));
        assert_eq!(step(&all, None, -1), Some(2));
        assert_eq!(step(&shown(&p, "zzz"), Some(0), 1), None);
    }

    #[test]
    fn the_keys_mean_what_every_sheet_of_omp_means_by_them() {
        let k = |key: &str| means(key, false, false, false, false, false);
        assert_eq!((k("up"), k("down"), k("enter"), k("tab"), k("escape")), (Means::Up, Means::Down, Means::Pick, Means::Scope, Means::Close));
        assert_eq!((k("pageup"), k("pagedown"), k("home"), k("end")), (Means::PageUp, Means::PageDown, Means::First, Means::Last));
        // One Esc closes; with words in the search the first one clears them.
        assert_eq!(means("escape", false, false, false, false, true), Means::ClearSearch);
        // Home and End are the caret's while there are words in the field.
        assert_eq!(means("home", false, false, false, false, true), Means::Pass);
        assert_eq!(means("end", false, false, false, false, true), Means::Pass);
        assert_eq!(means("up", false, false, false, false, true), Means::Up, "the arrows are the sheet's wherever the keyboard is");
        // Cmd and Return is the other way of picking; Shift and Return, Control and Alt keys are not the sheet's.
        assert_eq!(means("enter", false, false, true, false, false), Means::PickOther);
        assert_eq!(means("enter", true, false, false, false, false), Means::Pass);
        assert_eq!(means("tab", true, false, false, false, false), Means::Pass, "Shift and Tab is not the scope");
        assert_eq!(means("a", false, false, false, false, false), Means::Pass, "a letter is the search's");
        assert_eq!(means("up", false, true, false, false, false), Means::Pass);
        assert_eq!(means("escape", false, false, false, true, false), Means::Pass);
        assert_eq!(means("up", false, false, true, false, false), Means::First);
        assert_eq!(means("home", false, false, true, false, true), Means::First, "the chord of the start of the text is the sheet's with words in the search");
        assert_eq!(means("end", false, false, true, false, true), Means::Last);
        assert_eq!(means("down", false, false, true, false, false), Means::Last);
    }

    #[test]
    fn the_lit_preview_is_read_first_then_the_rows_on_screen_nearest_first_and_then_the_rest() {
        let rows: Vec<usize> = (0..20).collect();
        // The window draws the places 4 to 9; the light is on 6.
        let order = read_order(&rows, 6, 4..10, 20, |_| true);
        assert_eq!(order[0], 6, "the lit row's own preview is first");
        assert_eq!(order[1..6], [7, 5, 8, 4, 9], "then the rows on screen, nearest first, the one below before the one above");
        assert_eq!(order[6..10], [3, 10, 2, 11], "then the rows beyond the screen, nearest first, below before above");
        assert_eq!(order.len(), 20, "every row has a place");
    }

    #[test]
    fn a_round_is_bounded_in_number_and_in_how_far_it_goes_and_a_row_that_was_read_takes_no_place_of_it() {
        let rows: Vec<usize> = (100..140).collect();
        // The light is on the place 20, and the rows with an even number are the ones that have no preview yet.
        let order = read_order(&rows, 20, 16..24, 5, |row| row % 2 == 0);
        assert_eq!(order, [120, 122, 118, 116, 124], "the lit row, then the ones on screen nearest first, then the one beyond the screen: the odd ones that stand between are left out");
        assert_eq!(read_order(&rows, 20, 16..24, MOST_AHEAD, |_| true).len(), MOST_AHEAD, "no more than the most");
        let far = read_order(&rows, 20, 16..24, 3, |row| row == 100 || row == 139);
        assert!(far.is_empty(), "a row that stands further from the lit one than the most is left for when the light comes near it: {far:?}");
        assert_eq!(read_order(&rows, 20, 16..24, 5, |_| false), Vec::<usize>::new(), "nothing is wanted, nothing is read");
    }

    #[test]
    fn the_rows_on_screen_are_the_places_of_the_rows_on_the_lines_that_are_drawn() {
        // Two groups: a heading, three rows, a heading, two rows.
        let shown = Shown {
            lines: vec![Line::Head(0), Line::Item(0), Line::Item(1), Line::Item(2), Line::Head(1), Line::Item(3), Line::Item(4)],
            hits: Vec::new(),
            count: 5,
            searching: false,
        };
        assert_eq!(on_screen(&shown, 0, 2), 0..2, "a heading is no row: the lines 0 to 2 hold the rows at the places 0 and 1");
        assert_eq!(on_screen(&shown, 3, 5), 2..4, "a heading in the middle is passed over");
        assert_eq!(on_screen(&shown, 4, 4), 0..0, "a window that holds a heading only holds no row");
        assert_eq!(on_screen(&shown, 5, 99), 3..5, "a bottom that is past the last line is the end of the list");
        assert_eq!(on_screen(&Shown::default(), 0, 5), 0..0, "no list, no row");
    }

    #[test]
    fn the_order_follows_the_rows_as_they_stand_and_not_their_numbers() {
        // A list that a search left in the order of its scores: the neighbours of the lit row are the rows beside it in THAT order.
        let rows = vec![9, 3, 7, 1, 5];
        assert_eq!(read_order(&rows, 2, 0..5, 5, |_| true), [7, 1, 3, 5, 9]);
    }

    /// What a search shows when it lists the rows `rows`, in this order.
    fn searched_rows(rows: &[usize]) -> Shown {
        Shown { lines: rows.iter().map(|at| Line::Item(*at)).collect(), hits: Vec::new(), count: rows.len(), searching: true }
    }

    #[test]
    fn the_rows_that_matched_keep_their_places_when_rows_are_added_to_the_end_of_a_search() {
        let old = searched_rows(&[2, 0]);
        // The longer list ranks a new row (3) best of all, and another new one (4) between the two that were there.
        let grown = grown(&old, searched_rows(&[3, 0, 4, 2]));
        assert_eq!(grown.items().collect::<Vec<_>>(), [2, 0, 3, 4], "the rows that were listed first, in their order; the new ones after them, in theirs");
        assert_eq!(grown.count, 4);
        assert!(grown.searching);
    }

    #[test]
    fn a_list_with_no_words_is_what_it_is_made_again_and_a_search_that_listed_nothing_takes_the_new_rows() {
        let old = Shown { lines: vec![Line::Head(0), Line::Item(0)], hits: Vec::new(), count: 1, searching: false };
        let new = Shown { lines: vec![Line::Head(0), Line::Item(0), Line::Item(1)], hits: Vec::new(), count: 2, searching: false };
        assert_eq!(grown(&old, new.clone()), new, "the groups already put the older rows after the ones that are listed");
        assert_eq!(grown(&searched_rows(&[]), searched_rows(&[5, 1])).items().collect::<Vec<_>>(), [5, 1], "nothing was listed: the new rows are in the order of their score");
        assert_eq!(grown(&searched_rows(&[4]), searched_rows(&[])).items().count(), 0, "a row that the longer list no longer lists is not kept");
    }

    #[test]
    fn the_lines_of_a_list_that_grew_begin_with_the_lines_it_had() {
        // Two groups of rows that are older and older: what is added at the end of the items stands at the end of a group or in a later one, and no line that was drawn moves.
        let mut props = props(vec![item("a", "A", 0), item("b", "B", 0), item("c", "C", 1)]);
        let before = shown(&props, "");
        props.items.extend([item("d", "D", 1), item("e", "E", 1), item("f", "F", 2)]);
        let after = shown(&props, "");
        assert_eq!(after.lines[..before.lines.len()], before.lines[..], "the lines that stood stand where they stood");
        assert!(after.lines.len() > before.lines.len(), "and the new rows are after them");
    }
}
