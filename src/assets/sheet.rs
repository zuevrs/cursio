//! The sheet of every icon (build136): each file of `assets/icons/` at the sizes the window draws it in, one row for each, in the colour of
//! the text on the card tone. One picture of it says whether the set is one family at the sizes of use: an icon that cannot be read at 12 or
//! 14 points, one that is heavier or lighter than its neighbours, one whose meaning moved.
//!
//! It is not part of the product. The design gallery gives it in place of its own sheet when `CURSIO_GALLERY` says `icons` (every icon) or
//! `icons-plain` (every icon but the five that read as small animals or machines, which a person who does not want to look at those leaves
//! out); a scene says so in its header line `# env:`, and nothing else does. The weight is `ICON_STROKE`, or what an offscreen run says in
//! `CURSIO_ICON_STROKE` (`assets::weight`), so that one sheet can be drawn at three weights and the pictures set side by side.
//!
//! `icons-files` is the other sheet: the types of file of `files_list::types`, a row for each with its name, drawn at the three sizes a list uses in the quiet ink of `Calm` and
//! in the hue of `Colour`, which is how the pictures of the Files tree are judged against one another.

use super::{ICONS, weight};
use crate::design::{self, LG, Surface as _, Tone, XL};
use crate::probe;
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::{
    AnyElement, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _,
    Styled, div,
};
use crate::design::{Form, Shaped};

/// The sizes of the columns, in points: the three of the ladder (`controls::ICON_SMALL` 12, `ICON` 16, `ICON_LARGE` 20), the 14 that a button
/// of the bar draws its picture at, and 24, the whole box of a button, where the shapes can be judged.
const SIZES: [f32; 5] = [24.0, 20.0, 16.0, 14.0, 12.0];

/// How many columns of rows the sheet has.
const COLUMNS: usize = 5;

/// A row: tall enough for the largest size and its breathing room.
const ROW: f32 = 30.0;

/// The room for the name of a file, and for one size.
const LABEL: f32 = 112.0;
const CELL: f32 = 32.0;

/// The pictures that read as small animals or machines: they come last, below the grid, and `icons-plain` leaves them out.
const APART: &[&str] = &["cursio/bot.svg", "cursio/mark-bot.svg", "cursio/mark-bug.svg", "cursio/mark-ghost.svg", "cursio/program-snake.svg"];

/// The sheet that the environment asks for, when it asks for one.
pub(crate) fn asked_for(theme: &Theme) -> Option<AnyElement> {
    let asked = std::env::var("CURSIO_GALLERY").ok()?;
    match asked.as_str() {
        "icons" => Some(sheet(theme, true)),
        "icons-plain" => Some(sheet(theme, false)),
        "icons-files" => Some(types_sheet(theme)),
        _ => None,
    }
}

/// Every picture of the set in the order of the tables: the grid's, then the five that come apart.
fn pictures(with_apart: bool) -> (Vec<&'static str>, Vec<&'static str>) {
    let all: Vec<&'static str> = ICONS.iter().chain(crate::mark::programs::ICONS).map(|(path, _)| *path).collect();
    let grid = all.iter().copied().filter(|path| !APART.contains(path)).collect();
    let apart = if with_apart { all.iter().copied().filter(|path| APART.contains(path)).collect() } else { Vec::new() };
    (grid, apart)
}

fn sheet(theme: &Theme, with_apart: bool) -> AnyElement {
    let theme = *theme;
    let ground = Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) };
    let (grid, apart) = pictures(with_apart);
    let per_column = grid.len().div_ceil(COLUMNS);
    let said = tr_f!(
        "{} pictures, stroke {} on the grid of 24, drawn at {} points",
        grid.len() + apart.len(),
        weight(),
        SIZES.iter().map(|size| format!("{size}")).collect::<Vec<_>>().join(", ")
    );
    let mut panel = div().flex().flex_col().gap(px(XL)).p(px(XL)).shaped(Form::Panel).tone(&theme, Tone::Card).child(
        div().flex().items_start().gap(px(XL)).children(grid.chunks(per_column).map(|rows| column(&theme, rows)).collect::<Vec<_>>()),
    );
    if !apart.is_empty() {
        panel = panel.child(column(&theme, &apart));
    }
    div()
        .id("design-gallery")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(ground)
        .text_color(theme.text)
        .text_size(px(13.0))
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(LG))
                .p(px(XL))
                .child(div().text_size(px(20.0)).line_height(px(24.0)).font_weight(FontWeight::SEMIBOLD).child(tr!("Icons")))
                .child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(theme.text_faint).child(SharedString::from(said)))
                .child(panel),
        )
        .into_any_element()
}

/// The sizes of the file types' sheet: the 24 where a shape can be judged, the 16 of a row of the Files tree and the 12 of a chip in a Thread.
const TYPE_SIZES: [f32; 3] = [24.0, 16.0, 12.0];

/// How many columns of rows the sheet of the file types has.
const TYPE_COLUMNS: usize = 5;

/// The sheet of the file types: for each row of the table its name, then its picture at each size in `Calm`'s ink and again in the hue of its family (the picture of the small size at 12).
fn types_sheet(theme: &Theme) -> AnyElement {
    use crate::files_list::types::{ROWS, Type, small_picture};
    let theme = *theme;
    let ground = Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) };
    let said = tr_f!("{} types of file, each at {} points in the quiet ink and in the hue of its family", ROWS.len(), TYPE_SIZES.iter().map(|size| format!("{size}")).collect::<Vec<_>>().join(", "));
    // The 12 is the picture that the places at 12 points draw (`files_list::icon_small_of`), the others the one of the tree.
    let cell_of = |row: &Type, size: f32, ink: Hsla| {
        let picture = if size <= 12.0 { small_picture(row) } else { row.picture };
        div().w(px(CELL)).flex_none().flex().justify_center().child(gpui_kit::svg().path(picture).size(px(size)).flex_none().text_color(ink))
    };
    let line = |row: &Type| {
        let hue = crate::file_icon_colour::tint(row.hue, &theme);
        div()
            .flex()
            .items_center()
            .h(px(ROW))
            .child(div().w(px(LABEL)).flex_none().text_size(px(10.0)).text_color(theme.text_faint).child(SharedString::from(row.name)))
            .children(TYPE_SIZES.iter().map(|size| cell_of(row, *size, theme.text_faint)).collect::<Vec<_>>())
            .child(div().w(px(CELL / 2.0)).flex_none())
            .children(TYPE_SIZES.iter().map(|size| cell_of(row, *size, hue)).collect::<Vec<_>>())
    };
    let per_column = ROWS.len().div_ceil(TYPE_COLUMNS);
    let panel = div().flex().flex_col().gap(px(XL)).p(px(XL)).shaped(Form::Panel).tone(&theme, Tone::Card).child(
        div().flex().items_start().gap(px(XL)).children(
            ROWS.chunks(per_column).map(|rows| div().flex().flex_col().flex_none().children(rows.iter().map(&line).collect::<Vec<_>>())).collect::<Vec<_>>(),
        ),
    );
    div()
        .id("design-gallery")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(ground)
        .text_color(theme.text)
        .text_size(px(13.0))
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(LG))
                .p(px(XL))
                .child(div().text_size(px(20.0)).line_height(px(24.0)).font_weight(FontWeight::SEMIBOLD).child(tr!("File types")))
                .child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(theme.text_faint).child(SharedString::from(said)))
                .child(panel),
        )
        .into_any_element()
}

fn column(theme: &Theme, rows: &[&'static str]) -> Div {
    div().flex().flex_col().flex_none().children(rows.iter().map(|path| row(theme, path)).collect::<Vec<_>>())
}

/// A row: the file's name in the faintest words, then the picture at each size.
fn row(theme: &Theme, path: &'static str) -> Div {
    let name = path.trim_start_matches("cursio/").trim_end_matches(".svg");
    div()
        .flex()
        .items_center()
        .h(px(ROW))
        .child(div().w(px(LABEL)).flex_none().text_size(px(10.0)).text_color(theme.text_faint).child(SharedString::from(name)))
        .children(SIZES.iter().map(|size| cell(theme, name, path, *size)).collect::<Vec<_>>())
}

/// One picture at one size, in the colour of the text. A script knows it as `gallery-icons-NAME-SIZE` (`gallery-icons-eye-12`: the `gallery-` the
/// window forgets when the sheet goes away), so that a picture can be cut out of the sheet where it stands and looked at for ink
/// (`icons_sheet_gui.sh`: a file that is missing or drawn in nothing leaves its box blank).
fn cell(theme: &Theme, name: &'static str, path: &'static str, size: f32) -> Div {
    probe::named(
        div().w(px(CELL)).flex_none().flex().justify_center().child(gpui_kit::svg().path(path).size(px(size)).flex_none().text_color(theme.text)),
        || format!("gallery-icons-{name}-{size}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sheet is every file once: the grid and the five that come apart are the whole of the tables, none twice and none left out, and the
    /// plain sheet has none of the five.
    #[test]
    fn the_sheet_has_every_picture_once() {
        let (grid, apart) = pictures(true);
        let mut all: Vec<&str> = grid.iter().chain(apart.iter()).copied().collect();
        let drawn = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), drawn, "a picture is on the sheet twice");
        let wanted = ICONS.len() + crate::mark::programs::ICONS.len();
        assert_eq!(drawn, wanted, "the sheet has {drawn} pictures and the tables {wanted}");
        assert_eq!(apart.len(), APART.len(), "one of the five that come apart is not in the tables");
        assert!(pictures(false).1.is_empty(), "the plain sheet draws none of the five");
    }
}
