//! The line under a row that its name cannot say the states of is drawn, and is not left to a tooltip (`calm::drawn_named`): every title that a page's table names is a row of that page, with
//! its line drawn in one short sentence. The tables are the Appearance and the Terminal page's (`terminal_page::DRAWN_APPEARANCE`, `DRAWN_TERMINAL`), the Notifications page's and the Keyboard
//! page's. A title that a page stopped having is found here, and not by somebody looking at a picture.

use super::*;
use crate::settings_ui::{calm, mac_only};
use crate::settings_ui::{keyboard_page, notifications_page, terminal_page};

/// Every row that a page lists, the rows inside its folds (shut or open) as well, and a line that takes a person to another page, which is a row of its own kind.
fn rows_of<'a>(items: &'a [Item], out: &mut Vec<&'a super::super::Row>) {
    for item in items {
        match item {
            Item::Row(row) | Item::Pointer(row) => out.push(row),
            Item::Advanced(more) => rows_of(&more.items, out),
            _ => {}
        }
    }
}

#[gpui_kit::test]
fn the_rows_that_a_table_names_are_rows_of_their_page_drawn_with_their_line_and_not_a_tooltip(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let tables: [(Page, &[&str]); 4] = [
        (Page::Appearance, &terminal_page::DRAWN_APPEARANCE),
        (Page::Terminal, &terminal_page::DRAWN_TERMINAL),
        (Page::Notifications, &notifications_page::DRAWN_ROWS),
        (Page::Shortcuts, &keyboard_page::DRAWN_ROWS),
    ];
    let mut wrong = Vec::new();
    let mut seen: Vec<(Page, &str)> = Vec::new();
    // A row that hangs on a switch that is off is not drawn, so the page is looked at with nothing set and with everything on.
    for config in [Config::default(), super::setting_doors::everything_on()] {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for (page, titles) in tables {
            let items = cx
                .update_window(handle, |_, window, cx| {
                    view.update(cx, |view, cx| {
                        view.go(page, window, cx);
                        view.items(page, window, cx)
                    })
                })
                .expect("the window is open");
            let mut rows = Vec::new();
            rows_of(&items, &mut rows);
            for title in titles {
                let name = tr!(*title);
                let Some(row) = rows.iter().find(|row| row.title == name) else { continue };
                seen.push((page, *title));
                let said = row.detail.as_ref().map_or(0, |(detail, _)| detail.chars().count());
                if !row.calm || row.tipped || said == 0 || said > calm::HINT_CHARS_MOST {
                    wrong.push(format!("{} / {name}: calm {}, tipped {}, {said} letters under it", page.name(), row.calm, row.tipped));
                }
            }
        }
    }
    let missing: Vec<String> = tables
        .iter()
        .flat_map(|(page, titles)| titles.iter().map(move |title| (*page, *title)))
        .filter(|entry| !seen.contains(entry))
        // A row that only a Mac has is no row of a page on a system that is not one.
        .filter(|(page, title)| !mac_only::absent_on(mac_only::hides_rows(), *page, tr!(*title)))
        .map(|(page, title)| format!("{} / {title}", page.name()))
        .collect();
    assert!(missing.is_empty(), "these titles of the tables are no row of their page: {missing:?}");
    assert!(wrong.is_empty(), "a row of the tables is not drawn with its line: {wrong:#?}");
}
