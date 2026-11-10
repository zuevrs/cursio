//! The Settings of a Windows window name no Mac (`build208_win_words_and_dead_rows`, w6). The rows are read from the plan that the pages and the search are made from
//! (`SettingsView::searchable_of`, with the pages drawn as Windows draws them), and not from a picture; each title and each line under it is said as Windows says it
//! (`os_words`, the pairs of whole lines) and read by the one reading of the words of a Mac (`win_rules::mac_words_tests`). A row that still names one is in the table
//! there with its reason, or it is a mistake. The words that a row is found by are not read: a person does not see them.

use super::mac_only_rows::PretendWindows;
use super::*;
use crate::os_words::{file_words_as, system_words_as};
use crate::win_rules::mac_words_tests::{SETTINGS_STAYS, mistakes};

/// A row of a page as the search reads it: the title, the line under it, the words that find it and the group it is in.
type Row = (&'static str, String, &'static str, Option<&'static str>);

/// A line as a Windows window says it.
fn said_on_windows(line: &str) -> String {
    file_words_as(true, system_words_as(true, line)).to_string()
}

#[gpui_kit::test]
fn on_windows_no_row_of_the_settings_names_a_mac_but_where_a_reason_is_given(cx: &mut TestAppContext) {
    // The window is held from the first line to the last: the flag that makes the pages Windows' is the one of every window test of the run.
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let _windows = PretendWindows::on();
    let plan: Vec<(Page, Row)> = cx
        .update_window(handle, |_, _, cx| {
            view.update(cx, |view, _| Page::ALL.into_iter().flat_map(|page| view.searchable_of(page).into_iter().map(move |row| (page, row))).collect())
        })
        .expect("the window is open");
    assert!(plan.len() > 100, "the pages have rows to read: {}", plan.len());
    let mut said: Vec<(String, String)> = Vec::new();
    for (page, (title, detail, _words, _group)) in &plan {
        let place = format!("{}: {}", page.title(), said_on_windows(title));
        said.push((place.clone(), said_on_windows(title)));
        said.push((place, said_on_windows(detail)));
    }
    let wrong = mistakes(&said, SETTINGS_STAYS);
    assert!(
        wrong.is_empty(),
        "the Settings of Windows name a Mac: say the row another way (`os_words`, or leave it out: `mac_only::ABSENT`), or add it to SETTINGS_STAYS in win_rules/mac_words_tests.rs with a reason:\n{}",
        wrong.join("\n")
    );
}
