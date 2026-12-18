//! The sheet as the review of a theme of VS Code (`review.rs`): the fields hold the colours that the file made and the name it gave, the sheet says what came and what was left out, and nothing
//! is written until Save, which makes a look of its own beside the others and changes none of them. What the window of the shell wears meanwhile is read in `shell/theme_editor_tests.rs`.

use super::window_tests::{ask, folder_of_looks, heard, nord, says, sheet_made, Sheet};
use super::*;
use crate::import::vscode;
use crate::theme::schemes;
use gpui_kit::TestAppContext;

/// A theme as the marketplace has them: a comment, a comma before a bracket, a key that a look has no place for and a rule for code that it has none for.
const MOONLIT: &str = r##"
// A dark theme of the VS Code kind.
{
    "name": "Moonlit",
    "type": "dark",
    "colors": {
        "editor.background": "#1f1f1f",
        "editor.foreground": "#cccccc",
        "textLink.foreground": "#4daafc",
        "terminal.ansiRed": "#f14c4c",
        "activityBar.background": "#181818",
    },
    "tokenColors": [ { "scope": "comment", "settings": { "foreground": "#6a9955" } } ],
}
"##;

/// The review of this text over Nord, in a window of its own.
fn review_of(cx: &mut TestAppContext, text: &str) -> Sheet {
    let reading = vscode::read(text, "moonlit").unwrap_or_else(|why| panic!("a theme that reads: {why}"));
    let base = *nord();
    let theme = Theme::from_scheme(&base);
    sheet_made(cx, move |window, cx| ThemeEditorView::review(base, reading, theme, window, cx))
}

fn line_of<'a>(said: &'a str, start: &str) -> &'a str {
    said.lines().find(|line| line.trim_start().starts_with(start)).unwrap_or_else(|| panic!("the sheet says `{start}`:\n{said}"))
}

#[gpui_kit::test]
fn the_fields_hold_what_the_file_gave_and_the_sheet_says_what_it_left_out(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("review-fields");
    let sheet = review_of(cx, MOONLIT);
    let said = says(cx, &sheet);
    assert!(said.contains("  mode: new") && said.contains("  name: Moonlit"), "a theme that is brought in is a new look, under the name the file gave: {said}");
    assert_eq!(line_of(&said, "background:"), "  background: #1f1f1f (worn #1f1f1f)");
    assert_eq!(line_of(&said, "accent:"), "  accent: #4daafc (worn #4daafc)", "the link is the accent");
    assert_eq!(line_of(&said, "ansi red:"), "  ansi red: #f14c4c (worn #f14c4c)");
    assert!(said.contains("  review: Colors read from the file: 4 of 21"), "{said}");
    assert!(said.contains("with no place here"), "what the file has that a look has no place for is counted: {said}");
    assert!(said.contains("Rules that color code by its syntax, not used: 1"), "{said}");
    assert!(said.contains("  changed: yes"), "the colours are not the look the sheet began with, so a way out asks first: {said}");
    assert_eq!(std::fs::read_dir(&dir).expect("the folder").count(), 0, "nothing is written by looking");
    assert!(heard(&sheet).iter().all(|each| !each.starts_with("saved")), "{:?}", heard(&sheet));
    drop(own);
}

#[gpui_kit::test]
fn save_writes_a_look_of_its_own_and_changes_no_other_look(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("review-save");
    let before = *nord();
    let count = schemes::all().len();
    let sheet = review_of(cx, MOONLIT);
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("saved moonlit"), "{:?}", heard(&sheet));
    assert!(dir.join("moonlit.toml").is_file(), "the look is a file of the folder of looks");
    assert!(own.reload(&dir).is_empty(), "and a file the reader takes");
    let kept = schemes::find("moonlit").expect("it is in the list now");
    assert_eq!(kept.name, "Moonlit");
    assert_eq!(edit::Tokens::of(kept).get(Well::Background), edit::read_hex("#1f1f1f").expect("a colour"));
    assert_eq!(edit::Tokens::of(kept).get(Well::Accent), edit::read_hex("#4daafc").expect("a colour"));
    assert_eq!(schemes::all().len(), count + 1, "one look more");
    let still = schemes::find("nord").expect("Nord is built in");
    assert_eq!((still.name, edit::Tokens::of(still).get(Well::Background)), (before.name, edit::Tokens::of(&before).get(Well::Background)), "the look the sheet was over is as it was");
    drop(own);
}

#[gpui_kit::test]
fn a_name_that_a_look_has_is_numbered_and_never_refused(cx: &mut TestAppContext) {
    let (_dir, own) = folder_of_looks("review-name");
    let text = MOONLIT.replace("\"Moonlit\"", "\"Nord\"");
    let sheet = review_of(cx, &text);
    let said = says(cx, &sheet);
    assert!(said.contains("  name: Nord 2") && !said.contains("name says"), "{said}");
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("saved nord-2"), "{:?}", heard(&sheet));
    drop(own);
}

#[gpui_kit::test]
fn colours_that_cannot_be_read_together_are_told_and_the_look_is_still_the_persons_to_save(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("review-hard");
    let text = MOONLIT.replace("\"editor.foreground\": \"#cccccc\"", "\"editor.foreground\": \"#202020\"");
    let sheet = review_of(cx, &text);
    let said = says(cx, &sheet);
    assert!(said.contains("hard to read: yes"), "the text is nearly the colour of the panes: {said}");
    assert!(said.contains("worry: Text is hard to read on this background"), "{said}");
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert!(dir.join("moonlit.toml").is_file(), "a hard pair is told and never refused");
    drop(own);
}

#[gpui_kit::test]
fn a_theme_of_a_light_background_is_a_light_look(cx: &mut TestAppContext) {
    let text = r##"{ "name": "Paper", "type": "light", "colors": { "editor.background": "#ffffff", "editor.foreground": "#333333", "textLink.foreground": "#0066cc" } }"##;
    let sheet = review_of(cx, text);
    let said = says(cx, &sheet);
    assert!(said.contains("  family: light"), "{said}");
    assert!(said.contains("Not in the file, so filled in:"), "what the file did not say is filled in and said: {said}");
}
