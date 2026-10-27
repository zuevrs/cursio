//! The names of the Files panel (b273): a name that is wider than its row has its middle taken out and keeps its extension, and a name that
//! fits is left as it is. The room of a row is arithmetic of the panel's width (`name_room`); what is cut is decided by the width of the
//! text as the window sets it, so these tests have a window (GPUI's test platform with the real fonts).
use super::*;
use gpui_kit::{AppContext as _, Context, Render, TestAppContext};

#[test]
fn a_row_has_what_the_panel_leaves_after_the_box_the_padding_the_arrow_the_icon_and_what_follows() {
    // 6 + 6 of the box, 8 + 8 of the row, 12 of the arrow and 16 of the icon with 4 and 4 between, and the 4 that keep the sum under the room.
    assert_eq!(name_room(260.0, 0, 0.0), 260.0 - 12.0 - 16.0 - 28.0 - 8.0 - 4.0);
    assert_eq!(name_room(260.0, 0, 0.0), 192.0);
    // Each folder the row is in takes 14 more; git's letter and its gap take 18, its dot 14.
    assert_eq!(name_room(260.0, 2, 0.0), 164.0);
    assert_eq!(name_room(260.0, 0, 4.0 + 14.0), 174.0);
    assert_eq!(name_room(260.0, 0, 4.0 + 6.0 + 4.0), 178.0);
    // A panel that is narrower than its own furniture has no room, not a negative one.
    assert_eq!(name_room(40.0, 5, 18.0), 0.0);
}

/// Nothing is drawn by this: the window is only where the text is set.
struct Blank;

impl Render for Blank {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui_kit::test]
fn a_name_wider_than_its_room_is_cut_in_the_middle_to_the_longest_that_fits_and_keeps_its_type(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, _blank) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Blank)).expect("a window")
    });
    cx.update_window(handle, |_, window, _| {
        let name = "quarterly-financial-report-final-version-2-reviewed.pdf";
        let whole = name_width(window, name);
        assert!(whole > 150.0, "the test's name is wider than the room it is given: {whole}");
        for room in [120.0, 150.0, 200.0] {
            let shown = shown_name(window, name, room);
            assert!(shown != name && shown.ends_with(".pdf") && shown.contains('\u{2026}'), "{room}: {shown:?}");
            assert!(name.starts_with(shown.split('\u{2026}').next().unwrap_or_default()), "{room}: {shown:?} begins as the name does");
            assert!(name_width(window, &shown) <= crate::scale::lens(room) + 0.5, "{room}: {shown:?} is {} wide", name_width(window, &shown));
            // The longest: one char more would not fit.
            let longer = crate::graphemes::middle(name, shown.chars().count() + 1);
            assert!(name_width(window, &longer) > crate::scale::lens(room) + 0.5, "{room}: {longer:?} would have fit too");
        }
        // A name that fits is the name, and so is any name in a room that has all it needs.
        assert_eq!(shown_name(window, "main.rs", 120.0), "main.rs");
        assert_eq!(shown_name(window, name, whole + 20.0), name);
        // A room with nothing in it is the mark and no more.
        assert_eq!(shown_name(window, name, 0.0), "\u{2026}");
        // The extension of a hidden file is its name, and a name with none is cut as it is.
        let hidden = ".very-long-configuration-file-name-for-some-tool-or-other";
        let cut = shown_name(window, hidden, 100.0);
        assert!(cut.starts_with('.') && cut.contains('\u{2026}'), "{cut:?}");
        let plain = "a-very-long-folder-name-with-no-dot-in-it-at-all-really";
        let cut = shown_name(window, plain, 100.0);
        assert!(cut.starts_with("a-v") && cut.ends_with("lly") && cut.contains('\u{2026}'), "{cut:?}");
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_row_gives_its_name_the_room_of_its_place_and_cuts_nothing_where_the_panel_is_not_known(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (handle, _blank) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Blank)).expect("a window")
    });
    cx.update_window(handle, |_, window, _| {
        let name = "quarterly-financial-report-final-version-2-reviewed.pdf";
        let at = |window: &Window, width: f32, listed: bool, depth: usize, marked: bool, below: usize| {
            row_name(window, name.to_string(), width, listed, depth, marked, below)
        };
        // A panel whose width is not known cuts nothing, and one that is wide enough shows the name whole.
        assert_eq!(at(window, 0.0, false, 0, false, 0), name);
        assert_eq!(at(window, 900.0, false, 0, false, 0), name);
        // A row of the tree in a panel of 260 points has the room that `name_room` works out, and the name is the longest that fits it.
        let plain = at(window, 260.0, false, 0, false, 0);
        assert_eq!(plain, shown_name(window, name, name_room(260.0, 0, 0.0)));
        assert!(plain != name && plain.ends_with(".pdf") && plain.contains('\u{2026}'), "{plain:?}");
        // What stands after the name takes from its room: the letter of a mark (4 and 14), the dot of the changes below a folder (8 and 6).
        let marked = at(window, 260.0, false, 0, true, 0);
        assert_eq!(marked, shown_name(window, name, name_room(260.0, 0, design::XS + 14.0)));
        let dotted = at(window, 260.0, false, 0, false, 3);
        assert_eq!(dotted, shown_name(window, name, name_room(260.0, 0, 2.0 * design::XS + 6.0)));
        assert!(name_width(window, &marked) <= name_width(window, &dotted) && name_width(window, &dotted) <= name_width(window, &plain));
        // So does each folder that the row is in.
        let deep = at(window, 260.0, false, 4, false, 0);
        assert_eq!(deep, shown_name(window, name, name_room(260.0, 4, 0.0)));
        assert!(name_width(window, &deep) < name_width(window, &plain), "{deep:?} against {plain:?}");
        // A row of the list of the changes has the name's own most, whatever the panel's width: the folders follow the name on that row.
        let listed = shown_name(window, name, LISTED_NAME_MOST);
        assert!(listed != name, "the test's name is wider than the most of a listed name");
        assert_eq!(at(window, 260.0, true, 0, false, 0), listed);
        assert_eq!(at(window, 900.0, true, 3, true, 0), listed);
    })
    .expect("the window is open");
}
