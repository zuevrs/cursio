//! Settings in Russian: the name of a row and the line under it are asked for through the table where they are made (`tr!`). A row made with `self.row(...)` is given its words as they are and
//! does not ask the table for them, so a caller that left `tr!` out shows English in the middle of a Russian page, and nothing in the window tells the two apart. This builds every page in a
//! window that speaks Russian, with nothing set and with what a switch turns on, and holds each name and each line up to the table: a text that the table would translate was not asked for,
//! because one that was is a Russian text, which no row has for its key.

use super::*;
use crate::i18n::{self, Lang};

/// What a list of items says of its rows: each name and each line under one, with which of the two it is, the rows behind a `More` too.
fn said_by(items: &[Item], said: &mut Vec<(&'static str, String)>) {
    for item in items {
        match item {
            Item::Row(row) | Item::Pointer(row) => {
                said.push(("name", row.title.to_string()));
                if let Some((detail, _)) = &row.detail {
                    said.push(("line", detail.to_string()));
                }
            }
            Item::Within { title, .. } => said.push(("name", title.to_string())),
            Item::Advanced(more) => said_by(&more.items, said),
            _ => {}
        }
    }
}

#[gpui_kit::test]
fn no_name_or_line_of_a_row_on_any_page_is_an_english_text_that_the_table_would_translate_in_a_window_that_speaks_russian(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let _guard = lock_window();
    let mut said: Vec<(&'static str, String)> = Vec::new();
    let mut pages = 0;
    for config in [Config::default(), super::setting_doors::everything_on()] {
        let (handle, view) = settings_window_held(cx, Page::General, &config);
        for page in Page::ALL {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.go(page, window, cx);
                    said_by(&view.items(page, window, cx), &mut said);
                    pages += 1;
                })
            })
            .expect("the window is open");
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    assert!(pages >= 2 * Page::ALL.len() && said.len() > 300, "every page was built, twice, and said its rows: {pages} pages, {} texts", said.len());
    let mut faults: Vec<String> = Vec::new();
    for (what, text) in &said {
        let asked: &'static str = Box::leak(text.clone().into_boxed_str());
        let answer = i18n::text(asked);
        if answer != text.as_str() {
            faults.push(format!("the {what} {text:?} is a text of the table (it is {answer:?} there), and it is shown as it is"));
        }
    }
    faults.sort();
    faults.dedup();
    assert!(faults.is_empty(), "a name or a line that is not asked for through `tr!`:\n{}", faults.join("\n"));
}
