//! The card `Report` of the Diagnostics page (`diagnostics_report.rs`), in a window: the report is read on the page before it is copied, the text on the page is the text that the button puts on the
//! clipboard, and a report that stands for what is no longer so is shut. The facts are the test's own (a look that it says, plugins that it lists), with a key and a home folder in the words of a
//! failing plugin that must not come out; nothing asks the session server or reads the computer.

use super::diagnostics::{clipboard, found, home, plugin, plugins_are};
use super::*;
use crate::doctor::standing::PluginLine;
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::testkit::doctor::standing::sample_look_at;
use gpui_kit::ClipboardItem;

const KEY: &str = "sk-ant-sentinel0123456789abcdefghij";

/// A plugin that stopped, whose reason (what a program said when it stopped) holds a path under the home and a key after a flag.
fn leaky() -> PluginSummary {
    plugin("leaky", "", PluginStatus::Failed(format!("spawn {}/bin/tool --api-key {KEY}", home())))
}

fn text_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).report_shown().map(|preview| preview.text.clone()))
}

fn open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    drawn(cx, handle);
    super::cursor_rows::into_view(cx, handle, view, "diagnostics-report-preview");
    click(cx, handle, "diagnostics-report-preview");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn nothing_is_read_before_the_look_is_in_and_nothing_is_copied_before_the_report_is_on_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    let boxes = open(cx, handle, &view);
    assert!(boxes.has("diagnostics-report-preview"), "the card is there from the first frame");
    assert_eq!(text_of(cx, &view), None, "a press before the look is in makes no report");
    assert!(!boxes.has("diagnostics-report-text") && !boxes.has("diagnostics-copy-report"), "and nothing stands under it");
    found(cx, handle, &view, sample_look_at(&home()));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("diagnostics-report-preview") && !boxes.has("diagnostics-copy-report"), "the look is in and the report is still not on the page until it is asked for");
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "a page that is only drawn copies nothing");
}

#[gpui_kit::test]
fn the_report_is_on_the_page_whole_and_clean_before_a_press_copies_the_same_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    plugins_are(cx, handle, &view, vec![leaky(), plugin("tidy", "Tidy", PluginStatus::Running)], true);
    found(cx, handle, &view, sample_look_at(&home()));
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    let boxes = open(cx, handle, &view);
    assert!(boxes.has("diagnostics-report-text") && boxes.has("diagnostics-copy-report"), "the text, and under it the button that copies it: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("diagnostics-report-text").bottom() <= boxes.at("diagnostics-copy-report").y + 0.5, "the button is under the text that it copies");
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "reading the report copies nothing");
    let shown = text_of(cx, &view).expect("the report is on the page");
    assert!(!shown.contains(KEY) && !shown.contains("sentinel0123456789"), "a key that a program said is not on the page: {shown}");
    if home().len() > 1 {
        assert!(!shown.contains(&home()), "the home folder is written `~`: {shown}");
    }
    assert!(shown.contains("leaky") && shown.contains("tidy"), "and what the plugins said is: {shown}");
    assert!(said(cx, &view).contains("  diagnostics report: previewed\n"), "{}", said(cx, &view));
    // The press copies what was read, once, and says so; it does not make another report.
    click(cx, handle, "diagnostics-copy-report");
    drawn(cx, handle);
    assert_eq!(clipboard(cx), Some(shown.clone()), "exactly the text of the page");
    assert!(said(cx, &view).contains("  diagnostics report: copied\n"));
    // `Hide` shuts the card; the button that copies goes with the text.
    click(cx, handle, "diagnostics-report-preview");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("diagnostics-report-text") && !boxes.has("diagnostics-copy-report"), "the card is shut");
    assert!(said(cx, &view).contains("  diagnostics report: ready\n"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_look_made_again_shuts_the_report_that_stood_for_the_look_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    found(cx, handle, &view, sample_look_at(&home()));
    open(cx, handle, &view);
    let first = text_of(cx, &view).expect("the report is on the page");
    // `Check again` begins a look: what was read stood for the look before it.
    super::cursor_rows::into_view(cx, handle, &view, "diagnostics-check-again");
    click(cx, handle, "diagnostics-check-again");
    let boxes = drawn(cx, handle);
    assert_eq!(text_of(cx, &view), None, "the report that was open is shut");
    assert!(!boxes.has("diagnostics-copy-report"), "and nothing on the page can copy it");
    // The look that comes in is another one: the report is made from it when it is asked for again, and is not the old text.
    let mut again = sample_look_at(&home());
    again.made += 60;
    again.system = "another computer".to_string();
    found(cx, handle, &view, again);
    open(cx, handle, &view);
    let second = text_of(cx, &view).expect("the report is on the page again");
    assert_ne!(first, second, "the new report is made from the new look");
    // A look that arrives while the card is open shuts it as well.
    found(cx, handle, &view, sample_look_at(&home()));
    assert_eq!(text_of(cx, &view), None, "a look that came in shuts the report");
}

#[gpui_kit::test]
fn plugins_that_change_under_an_open_report_shut_it_and_a_copy_never_sends_the_old_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    plugins_are(cx, handle, &view, vec![plugin("tidy", "Tidy", PluginStatus::Running)], true);
    found(cx, handle, &view, sample_look_at(&home()));
    open(cx, handle, &view);
    assert!(text_of(cx, &view).is_some_and(|text| text.contains("tidy")));
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    plugins_are(cx, handle, &view, vec![plugin("tidy", "Tidy", PluginStatus::Running), leaky()], true);
    let boxes = drawn(cx, handle);
    assert_eq!(text_of(cx, &view), None, "the list of plugins is another: the report is not the one that was read");
    assert!(!boxes.has("diagnostics-copy-report"), "its button is gone with it");
    // Whatever asks for the copy now gets nothing: the old text is not on the page and does not go to the clipboard.
    cx.update(|cx| view.update(cx, |view, cx| view.report_copy(cx)));
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"));
    // Read again, it holds the plugin that came.
    open(cx, handle, &view);
    assert!(text_of(cx, &view).is_some_and(|text| text.contains("leaky")), "{:?}", text_of(cx, &view));
    // A session server that stops hosting the plugins shuts it again: what the plugins were is not known now.
    plugins_are(cx, handle, &view, Vec::new(), false);
    drawn(cx, handle);
    assert_eq!(text_of(cx, &view), None);
}

#[gpui_kit::test]
fn the_text_of_the_report_is_the_same_text_that_the_lines_of_the_plugins_make_in_the_dump(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    let list = vec![leaky()];
    plugins_are(cx, handle, &view, list.clone(), true);
    let look = sample_look_at(&home());
    found(cx, handle, &view, look.clone());
    open(cx, handle, &view);
    let lines: Vec<PluginLine> = list.iter().map(PluginLine::of).collect();
    assert_eq!(text_of(cx, &view), Some(crate::doctor::standing::report_text(&look, &lines, true, &home())), "one report, made by the doctor's own writer");
}
