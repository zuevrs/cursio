//! A CSV or a TSV in the viewer: the rows of the file as a table (`Shown::Table`), its head kept at the top while the rows scroll, the numbers
//! at the right edge of their column, and a long cell cut with an ellipsis whose tip has all of it. What the file is made into is `crate::table_file`
//! (no window in it); here is what the viewer does with that: which files are read as tables, the sizes of the grid, the words under it, and
//! the drawing.
//!
//! The way back to the file's own text is always at the foot (`Show as text`), and the text of such a file has the way to the table (`Show as
//! table`): what the person asked for is `Form`, and the file is read again for the other one, which is what keeps the picture as it is now when the
//! file changed in between.

use super::*;
use crate::table_file::{self, Delimiter, Table};

/// The icon of a table: the page with a grid that the Files tree has for such a file (`assets::FILE_TABLE`).
pub(super) const TABLE_ICON: &str = assets::FILE_TABLE;

/// The room at each side of a cell's text, in points.
pub(super) const PAD: f32 = 10.0;
/// How wide a cell of the mono font is, in ems: a little more than the 0.6 that Menlo, SF Mono and the like have, so that the text of the widest cell
/// of a column never reaches into the next one. The gutter of the text has the same.
const ADVANCE: f32 = 0.62;

/// What the person asked a file that may be a table to be shown as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Form {
    /// What it is: a table when its name says it is one (or, for a `.txt`, when its first rows are certain), else its text.
    #[default]
    Natural,
    /// Its own text, with the numbers of its lines.
    Text,
}

/// The table that what was glanced at of a file makes, when the file is one: a `.csv` or a `.tsv` is, and a `.txt` is when its first rows are
/// certain to be. This is the way for a file of another computer (its text comes over the connection, as far as `disk::glance` reads it) and
/// for a `.txt`.
pub(super) fn table_of_glance(glance: &Glance, path: &Path) -> Option<Shown> {
    let text = glance.text.as_deref()?;
    let is_one = table_file::is_table_name(path) || (table_file::is_maybe_table_name(path) && table_file::looks_like_table(text));
    is_one.then(|| Shown::Table {
        table: Arc::new(table_file::table_of(text, !glance.cut, Delimiter::by_name(path))),
        read: text.len() as u64,
    })
}

/// A file of this computer that is named as a table, read by its head (`table_file::READ_MOST`, far more than the text view reads, and cut by
/// no line of the file): its size and what is shown of it. None for a file that is not named as one, which the glance reads as any file.
pub(super) fn read_table(root: &Path, rel: &str, path: &Path) -> Option<Result<(u64, Shown), String>> {
    if !table_file::is_table_name(path) {
        return None;
    }
    Some(table_file::read_head(root, rel, table_file::READ_MOST).map(|(size, bytes)| match bytes {
        None => (size, Shown::Binary),
        Some(bytes) => {
            let table = table_file::table_of_bytes(&bytes, size, Delimiter::by_name(path));
            (size, Shown::Table { table: Arc::new(table), read: bytes.len() as u64 })
        }
    }))
}

/// The sizes of the grid for a text size: how tall a row and the head are, and how wide each column is, in points.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Metrics {
    pub row: f32,
    pub head: f32,
    pub columns: Vec<f32>,
    pub total: f32,
}

impl Metrics {
    pub(super) fn of(table: &Table, size: f32) -> Metrics {
        let row = (size * 1.7).round();
        let columns: Vec<f32> = table.widths.iter().map(|cells| (*cells as f32 * size * ADVANCE).ceil() + 2.0 * PAD).collect();
        let total = columns.iter().sum();
        Metrics { row, head: row + 4.0, columns, total }
    }
}

/// What the foot says of what the table does not show, in one line: the rows and columns that were not kept, and how much of a big file was
/// read. None when everything of the file is shown.
pub(super) fn told(table: &Table, read: u64) -> Option<String> {
    let mut parts = Vec::new();
    if table.more_rows > 0 {
        let rows = diff::thousands(table.more_rows);
        parts.push(tr_n!(table.more_rows, "and {rows} more row", "and {rows} more rows", rows = rows));
    }
    if table.more_columns > 0 {
        let columns = diff::thousands(table.more_columns);
        match parts.pop() {
            Some(rows) => {
                let more = tr_n!(table.more_columns, "{columns} more column", "{columns} more columns", columns = columns);
                parts.push(format!("{rows}, {more}"))
            }
            None => parts.push(tr_n!(table.more_columns, "and {columns} more column", "and {columns} more columns", columns = columns)),
        }
    }
    if !table.whole {
        parts.push(tr_f!("Only the first {read} of the file are read", read = crate::figures::size_words(read)));
    }
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// What the head of the card says of a table: the size of the file, how many rows and columns it has (of what was read, when that is a head).
pub(super) fn details(table: &Table, size: u64) -> String {
    let rows = table.rows_total();
    let columns = table.columns + table.more_columns;
    // The rows and the columns are counted each in its own sentence, and the dot between the parts is only the line's punctuation.
    let rows_said = if table.whole {
        tr_n!(rows, "{count} row", "{count} rows", count = diff::thousands(rows))
    } else {
        tr_n!(rows, "first {count} row", "first {count} rows", count = diff::thousands(rows))
    };
    let columns_said = tr_n!(columns, "{count} column", "{count} columns", count = diff::thousands(columns));
    format!("{} \u{b7} {rows_said} \u{b7} {columns_said}", crate::figures::size_words(size))
}

/// A row for the harness: its first twelve cells, each cut to twenty-four letters, between bars.
fn row_said(cells: &[String]) -> String {
    cells.iter().take(12).map(|cell| crate::graphemes::head(cell, 24)).collect::<Vec<_>>().join(" | ")
}

/// What the harness says of a table: the delimiter, whether it has a head, what is kept and what is not, the widths and the alignment of the columns,
/// the head and the first row, and the words of the foot.
pub(super) fn describe(table: &Table, read: u64, out: &mut String) {
    out.push_str(&format!(
        "preview table: {} delimiter, {}, {} columns, {} rows, {} more rows, {} more columns, {}\n",
        table.delimiter.word(),
        if table.head.is_some() { "head" } else { "no head" },
        table.columns,
        table.rows.len(),
        table.more_rows,
        table.more_columns,
        if table.whole { "whole" } else { "cut" }
    ));
    let widths: Vec<String> = table.widths.iter().map(usize::to_string).collect();
    out.push_str(&format!("preview table widths: {}\n", widths.join(" ")));
    let numbers: Vec<&str> = table.numbers.iter().map(|number| if *number { "right" } else { "left" }).collect();
    out.push_str(&format!("preview table alignment: {}\n", numbers.join(" ")));
    if let Some(head) = table.head.as_ref() {
        out.push_str(&format!("preview table head: {}\n", row_said(head)));
    }
    if let Some(first) = table.rows.first() {
        out.push_str(&format!("preview table row 1: {}\n", row_said(first)));
    }
    if let Some(words) = told(table, read) {
        out.push_str(&format!("preview table says: {words}\n"));
    }
}

/// A cell as it is drawn: its text on one line (a line break or a tab is a space, another control character is the replacement character, which
/// is what keeps a cell in the one row that it has) and cut to its column. `whole_in_tip` says that the tip has more than what is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Drawn {
    pub text: String,
    pub whole_in_tip: bool,
}

pub(super) fn draw(cell: &str, cells: usize) -> Drawn {
    let flat = cell.chars().any(char::is_control);
    let line: std::borrow::Cow<str> = if flat {
        cell.chars().map(|ch| if matches!(ch, '\n' | '\r' | '\t') { ' ' } else if ch.is_control() { '\u{fffd}' } else { ch }).collect::<String>().into()
    } else {
        cell.into()
    };
    match table_file::fit(&line, cells) {
        Some(cut) => Drawn { text: cut, whole_in_tip: true },
        None => Drawn { text: line.into_owned(), whole_in_tip: flat },
    }
}

/// One cell of the grid: `cells` wide in the mono font, its text set at the right edge when the column is of numbers, and a tip with the whole of
/// the text when it was cut (`id` says which cell it is, for the tip).
fn cell(text: &str, cells: usize, width: f32, right: bool, id: (&'static str, usize), theme: Theme) -> gpui_kit::AnyElement {
    let drawn = draw(text, cells);
    let base = div().w(px(width)).flex_none().px(px(PAD)).overflow_hidden().whitespace_nowrap().when(right, |cell| cell.flex().justify_end());
    if drawn.whole_in_tip {
        base.id(id).tooltip(widgets::tip_of(text.to_string(), None, theme)).child(SharedString::from(drawn.text)).into_any_element()
    } else {
        base.child(SharedString::from(drawn.text)).into_any_element()
    }
}

impl Workspace {
    /// A table of a file, over the card: the head and the rows in one place that goes sideways when the columns are wider than it, the
    /// rows scrolling under the head, and the foot that says what is not shown and has the way to the text.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn preview_table(&self, preview: &Preview, table: &Arc<Table>, read: u64, area_w: f32, size: f32, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let metrics = Metrics::of(table, size);
        let foot = self.preview_table_foot(table, read, window, cx);
        if table.rows.is_empty() && table.head.is_none() {
            return div().flex_1().min_h_0().flex().flex_col().child(div().flex_1().child(said(tr!("The file is empty."), theme))).child(foot).into_any_element();
        }
        let head = table.head.as_ref().map(|head| {
            let cells: Vec<gpui_kit::AnyElement> = (0..table.columns)
                .map(|column| {
                    let text = head.get(column).map_or("", String::as_str);
                    let one = cell(text, table.widths[column], metrics.columns[column], table.numbers[column], ("preview-table-head-cell", column), theme);
                    probe::named(div().flex_none().child(one), move || format!("preview-table-head-{column}")).into_any_element()
                })
                .collect();
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(metrics.head))
                        .flex()
                        .items_center()
                        .font_family(mono.clone())
                        .text_size(px(size))
                        .font_weight(crate::theme::medium_in(&mono, cx.text_system()))
                        .text_color(theme.text_dim)
                        .children(cells),
                )
                .child(design::divider(&theme, Tone::Floating))
        });
        let (rows, widths) = (table.clone(), Arc::new(metrics.clone()));
        let (font, row_h) = (mono.clone(), metrics.row);
        let list = uniform_list("preview-table-rows", table.rows.len(), move |range, _, _| {
            range
                .map(|ix| {
                    let cells: Vec<gpui_kit::AnyElement> = (0..rows.columns)
                        .map(|column| {
                            let one = cell(rows.cell(ix, column), rows.widths[column], widths.columns[column], rows.numbers[column], ("preview-table-cell", ix * table_file::MOST_COLUMNS + column), theme);
                            if ix == 0 {
                                probe::named(div().flex_none().child(one), move || format!("preview-table-cell-0-{column}")).into_any_element()
                            } else {
                                one
                            }
                        })
                        .collect();
                    div().h(px(row_h)).flex().items_center().font_family(font.clone()).text_size(px(size)).text_color(theme.text).children(cells)
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&preview.scroll)
        .flex_1()
        .min_h_0()
        .w_full();
        // The grid is as wide as its columns and no narrower than the card; the area round it goes sideways when it is wider.
        let grid = div().h_full().w(px(metrics.total.max(area_w))).flex().flex_col().children(head).child(div().flex_1().min_h_0().flex().flex_col().py(px(4.0)).child(list));
        // The swipe of the tab list is not begun over a table that is wider than the card: the fingers are the table's (`sideways`).
        crate::sideways::offer(window, &preview.across);
        let across = div().id("preview-table-across").size_full().overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&preview.across).child(grid);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(probe::named(widgets::scrolling_both(across, &preview.across), || "preview-table".to_string()))
            .child(foot)
            .into_any_element()
    }

    /// The foot under a table: what it does not show (the rows and columns that were not kept, how much of a big file was read), in the words of
    /// the foot of the text, and the way to the file's own text next to them.
    fn preview_table_foot(&self, table: &Table, read: u64, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = "preview-table-as-text";
        let act = cx.listener(|this, _: &ClickEvent, _, cx| this.preview_show_as(Form::Text, cx));
        let button = probe::named(
            pill(id, assets::FILE_TEXT, tr!("Show as text"), theme)
                .tooltip(widgets::tip(tr!("Show as text"), Some(tr!("The file as it is written, with the numbers of its lines")), None, theme))
                .on_click(act),
            move || id.to_string(),
        )
        .into_any_element();
        let button = self.card_stop_over(id, button, crate::design::Form::Chip.corner(), window, cx, |this, _, cx| this.preview_show_as(Form::Text, cx)).flex_none();
        let words = told(table, read).map(|words| probe::named(div().child(SharedString::from(words)), || "preview-table-told".to_string()));
        probe::named(
            div()
                .flex_none()
                .px(px(14.0))
                .py(px(7.0))
                .text_size(px(11.5))
                .text_color(theme.text_faint)
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(10.0))
                .gap_y(px(6.0))
                .children(words)
                .child(button),
            || "preview-table-foot".to_string(),
        )
        .into_any_element()
    }

    /// The way from the text of a file that is a table to the table: the pill that goes at the foot of its text.
    pub(super) fn preview_table_button(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = "preview-text-as-table";
        let act = cx.listener(|this, _: &ClickEvent, _, cx| this.preview_show_as(Form::Natural, cx));
        let button = probe::named(
            pill(id, TABLE_ICON, tr!("Show as table"), theme)
                .tooltip(widgets::tip(tr!("Show as table"), Some(tr!("The rows and columns of the file, with its head at the top")), None, theme))
                .on_click(act),
            move || id.to_string(),
        )
        .into_any_element();
        self.card_stop_over(id, button, crate::design::Form::Chip.corner(), window, cx, |this, _, cx| this.preview_show_as(Form::Natural, cx)).flex_none().into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        table_file::table_of(text, true, Delimiter::Comma)
    }

    fn glance(text: &str, cut: bool) -> Glance {
        Glance { size: text.len() as u64, text: Some(text.to_string()), lines: text.lines().count(), cut }
    }

    #[test]
    fn what_a_table_does_not_show_is_told_in_one_line() {
        let mut rows = String::from("n,v\n");
        for row in 0..43_213 {
            rows.push_str(&format!("{row},x\n"));
        }
        assert_eq!(told(&table(&rows), 0).as_deref(), Some("and 41,213 more rows"));
        assert_eq!(told(&table("a,b\n1,2\n"), 0), None, "a file that is shown whole says nothing");
        let wide = (0..60).map(|column| format!("c{column}")).collect::<Vec<_>>().join(",");
        assert_eq!(told(&table(&format!("{wide}\n{}\n", vec!["1"; 60].join(","))), 0).as_deref(), Some("and 10 more columns"));
        let mut both = format!("{wide}\n");
        for _ in 0..2_001 {
            both.push_str(&vec!["1"; 51].join(","));
            both.push('\n');
        }
        assert_eq!(told(&table(&both), 0).as_deref(), Some("and 1 more row, 10 more columns"));
        let cut = table_file::table_of("a,b\n1,2\n3,4\n", false, Delimiter::Comma);
        assert_eq!(told(&cut, 20 << 20).as_deref(), Some("Only the first 20 MB of the file are read"));
    }

    #[test]
    fn the_head_of_the_card_says_the_size_and_how_many_rows_and_columns() {
        assert_eq!(details(&table("a,b\n1,2\n3,4\n"), 12), "12 B \u{b7} 2 rows \u{b7} 2 columns");
        assert_eq!(details(&table("a\n"), 2), "2 B \u{b7} 1 row \u{b7} 1 column");
        assert_eq!(details(&table_file::table_of("a,b\n1,2\n3,4\n", false, Delimiter::Comma), 30_000_000), "29 MB \u{b7} first 2 rows \u{b7} 2 columns");
    }

    #[test]
    fn the_grid_is_as_wide_as_its_columns_and_a_row_is_as_tall_as_the_text_asks() {
        let found = table("name,count\napple,3\nwatermelon,12\n");
        let metrics = Metrics::of(&found, 12.0);
        assert_eq!(metrics.row, 20.0);
        assert_eq!(metrics.head, 24.0);
        // 10 cells of 12 x 0.62 points, rounded up, with the room at both sides.
        assert_eq!(metrics.columns, vec![(10.0_f32 * 12.0 * ADVANCE).ceil() + 2.0 * PAD, (5.0_f32 * 12.0 * ADVANCE).ceil() + 2.0 * PAD]);
        assert_eq!(metrics.total, metrics.columns.iter().sum::<f32>());
        assert_eq!(Metrics::of(&table(""), 12.0).columns, Vec::<f32>::new());
    }

    #[test]
    fn a_cell_is_drawn_on_one_line_and_cut_to_its_column_with_the_whole_of_it_in_the_tip() {
        assert_eq!(draw("short", 10), Drawn { text: "short".into(), whole_in_tip: false });
        assert_eq!(draw("a longer cell than ten", 10), Drawn { text: "a longer \u{2026}".into(), whole_in_tip: true });
        // A line break or a tab keeps the cell in its row: it is drawn as a space, and the tip has the cell as it is.
        assert_eq!(draw("two\nlines", 20), Drawn { text: "two lines".into(), whole_in_tip: true });
        assert_eq!(draw("a\tb\r\nc", 20), Drawn { text: "a b  c".into(), whole_in_tip: true });
        assert_eq!(draw("bell\u{7}!", 20).text, "bell\u{fffd}!");
        assert_eq!(draw("", 3), Drawn { text: String::new(), whole_in_tip: false });
    }

    #[test]
    fn a_cell_of_any_text_is_drawn_without_a_panic_and_within_its_width() {
        crate::testkit::hostile::each_cut(10, |text, width| {
            let drawn = draw(text, width.max(1));
            assert!(!drawn.text.chars().any(|ch| matches!(ch, '\n' | '\r' | '\t')), "{:?}", drawn.text);
            assert!(table_file::width_of(&drawn.text) <= width.max(1) || !drawn.whole_in_tip, "{:?} in {width}", drawn.text);
        });
    }

    #[test]
    fn a_csv_and_a_tsv_are_tables_and_a_txt_is_one_only_when_its_tabs_are_certain() {
        let shown = |text: &str, name: &str, cut: bool| table_of_glance(&glance(text, cut), Path::new(name));
        assert!(matches!(shown("a,b\n1,2\n", "/p/data.csv", false), Some(Shown::Table { .. })));
        assert!(matches!(shown("a\tb\n1\t2\n", "/p/data.tsv", false), Some(Shown::Table { .. })));
        assert!(matches!(shown("id\tname\n1\tann\n2\tbob\n3\tcy\n", "/p/list.txt", false), Some(Shown::Table { .. })));
        assert!(shown("Dear all,\nthe meeting is at noon, bring coffee,\nthanks, bye\n", "/p/note.txt", false).is_none(), "prose in a .txt is text");
        assert!(shown("a,b,c\n1,2,3\n4,5,6\n7,8,9\n", "/p/commas.txt", false).is_none(), "commas in a .txt are not certain");
        assert!(shown("a,b\n1,2\n", "/p/code.rs", false).is_none() && shown("a,b\n", "/p/README.md", false).is_none());
        assert!(table_of_glance(&Glance { size: 3, text: None, lines: 0, cut: false }, Path::new("/p/data.csv")).is_none());
        // What was glanced at is a head when the glance was cut, and the table says so.
        match shown("a,b\n1,2\n3,4\n", "/p/big.csv", true) {
            Some(Shown::Table { table, read }) => assert!(!table.whole && read == 12),
            _ => panic!("a cut csv is a table"),
        }
    }

    #[test]
    fn a_csv_of_this_computer_is_read_by_its_head_and_what_is_not_text_is_not_a_table() {
        let dir = std::env::temp_dir().join(format!("cursio-table-view-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.csv"), "x,y\n1,2\n").unwrap();
        std::fs::write(dir.join("b.csv"), b"x,y\n\0\0\n").unwrap();
        std::fs::write(dir.join("c.md"), "# hi\n").unwrap();
        match read_table(&dir, "a.csv", &dir.join("a.csv")) {
            Some(Ok((8, Shown::Table { table, read: 8 }))) => assert_eq!((table.columns, table.rows.len()), (2, 1)),
            _ => panic!("a csv is a table"),
        }
        assert!(matches!(read_table(&dir, "b.csv", &dir.join("b.csv")), Some(Ok((_, Shown::Binary)))));
        assert!(matches!(read_table(&dir, "gone.csv", &dir.join("gone.csv")), Some(Err(why)) if why.starts_with("It cannot be read: ")));
        assert!(read_table(&dir, "c.md", &dir.join("c.md")).is_none(), "any other file is read as it was");
        assert!(read_table(&dir, "../a.csv", &dir.join("../a.csv")).is_some_and(|read| read.is_err()), "a path that leaves the folder is not read");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
