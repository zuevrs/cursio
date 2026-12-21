//! The sheet as the review of a theme of VS Code (`review.rs`): the fields hold the colours that the file made and the name it gave, the sheet says what came and what was left out, and nothing
//! is written until Save, which makes a look of its own beside the others and changes none of them. What the window of the shell wears meanwhile is read in `shell/theme_editor_tests.rs`.

use super::window_tests::{ask, folder_of_looks, heard, nord, says, sheet_made, Sheet};
use super::*;
use crate::import::vscode;
use crate::testkit::look_surfaces::{Surfaces, surfaces};
use crate::theme::schemes;
use alacritty_terminal::vte::ansi::Rgb;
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

// ---- one file on the window, the code and the Terminal together ----

/// One theme file for the window, the code and the Terminal, written as the marketplace writes them: an address in a string, comments of both kinds and a comma before a bracket. It says a ground, a text
/// colour, a cursor and a link (the accent), the black, the magenta and the bright white of the Terminal, a ground of the Terminal's own (a look has one ground for the window and the Terminal both), a word
/// where a colour should be, keys for parts of VS Code that a look has none of, rules that colour code, and a file to build on.
const HARBOR: &str = r##"
// Harbor Night, as one file.
{
    "$schema": "vscode://schemas/color-theme",
    "name": "Harbor Night",
    "type": "dark",
    "include": "./harbor_base.json",
    "colors": {
        "editor.background": "#14161f",
        "editor.foreground": "#c8cad3",
        "editorCursor.foreground": "#ffcc66",
        "textLink.foreground": "#5fb3ff",
        /* the Terminal */
        "terminal.background": "#0c0e14",
        "terminal.ansiBlack": "#0c0e14",
        "terminal.ansiMagenta": "#d78bff",
        "terminal.ansiBrightWhite": "#ffffff",
        "terminal.ansiCyan": "cyan",
        "tab.activeBackground": "#1b1e2b",
        "statusBar.background": "#10121a",
    },
    "tokenColors": [ { "scope": "keyword", "settings": { "foreground": "#c792ea" } }, ],
}
"##;

/// The file that `HARBOR` names to build on: a light theme in loud colours, so that a reading that followed the name would show in the look.
const HARBOR_BASE: &str = r##"{ "type": "light", "colors": { "editor.background": "#ffffff", "editor.foreground": "#000000", "textLink.foreground": "#ff0000", "terminal.ansiMagenta": "#00ff00" } }"##;

/// `HARBOR` with its text colour, its link and its magenta of other colours, and nothing else changed.
fn harbor_changed() -> String {
    HARBOR.replace("\"#c8cad3\"", "\"#f0f2f8\"").replace("\"#5fb3ff\"", "\"#ff9f40\"").replace("\"#d78bff\"", "\"#ff4fd8\"")
}

/// The theme file `text`, put in a folder beside the file that it names and chosen as the settings and the palette choose one: read, and nothing written or opened.
fn chosen_beside_its_base(files: &std::path::Path, text: &str) -> vscode::Reading {
    std::fs::write(files.join("harbor_base.json"), HARBOR_BASE).expect("a file to be named and not opened");
    let path = files.join("harbor-night.jsonc");
    std::fs::write(&path, text).expect("the theme file");
    match crate::import::theme_file::choose(&path) {
        Ok(crate::import::theme_file::Chosen::Review(reading)) => reading,
        other => panic!("JSON with comments is a theme of VS Code, to be looked at before anything is kept: {other:?}"),
    }
}

/// The sheet over Nord with this reading in it, in a window of its own.
fn review_reading(cx: &mut TestAppContext, reading: vscode::Reading) -> Sheet {
    let base = *nord();
    let theme = Theme::from_scheme(&base);
    sheet_made(cx, move |window, cx| ThemeEditorView::review(base, reading, theme, window, cx))
}

/// What the window draws the Terminal, the code and the chrome with for the colours that the sheet shows now: the sheet's own preview, which is what the shell hands to the window to wear.
fn drawn_with(cx: &mut TestAppContext, sheet: &Sheet) -> Surfaces {
    let mut shown = None;
    ask(cx, sheet, |view, _, _| shown = Some(view.preview()));
    surfaces(&Theme::from_scheme(&shown.expect("the sheet has colours to show")))
}

/// One file, chosen by hand and looked at in the sheet, is what the Terminal, the code and the window are drawn with all at once, and what the file had that a look has no place for is named:
/// the keys that are no colour by their names, the key of the Terminal's own ground and the groups of the window's parts that a look has none of, and the file that it names, which is never opened.
/// The window, the code and the Terminal are read where they are drawn from (`look_surfaces`): the sheet's preview, which the shell hands to the window, made into the window's theme.
#[gpui_kit::test]
fn one_theme_file_is_worn_by_the_window_the_code_and_the_terminal_together_and_what_it_lost_is_named(cx: &mut TestAppContext) {
    let (looks, own) = folder_of_looks("review-surfaces-looks");
    let files = crate::testkit::import::tests_folder("review-surfaces-files");
    let reading = chosen_beside_its_base(&files, HARBOR);
    assert_eq!(std::fs::read_dir(&files).expect("the folder").count(), 2, "choosing the file wrote nothing beside the two that were put there");
    assert_eq!(std::fs::read_to_string(files.join("harbor-night.jsonc")).expect("the file"), HARBOR, "and left the file as it was");
    // What the file gave, as data: seven of the twenty-one colours are its own, and nothing of the file that it names is in the look.
    let report = &reading.report;
    assert_eq!((report.taken.len(), report.filled.len()), (7, 14), "the ground, the text, the cursor, the link, and the black, the magenta and the bright white of the Terminal");
    assert_eq!((reading.look.accent, reading.look.ansi[5]), ([0x5f, 0xb3, 0xff], [0xd7, 0x8b, 0xff]), "the link and the magenta are the file's and not those of the light theme that it names");
    assert_eq!(report.not_followed, ["include ./harbor_base.json"]);
    assert_eq!(report.unreadable, ["terminal.ansiCyan"], "a word where a colour should be is told by its key");
    let lost: Vec<(&str, usize)> = report.left.iter().map(|group| (group.name.as_str(), group.count)).collect();
    assert_eq!(lost, [("statusBar", 1), ("tab", 1), ("terminal", 1)], "the Terminal's own ground has no place of its own, and the word that is no colour is not counted among what has none");

    let was = surfaces(&Theme::from_scheme(nord()));
    let sheet = review_reading(cx, reading.clone());
    let wore = drawn_with(cx, &sheet);
    // The sheet says what the report holds, line by line, and nothing is written by looking at it.
    let said = says(cx, &sheet);
    for line in super::review::lines(report) {
        assert!(said.contains(&format!("review: {line}")), "the sheet does not say `{line}`:\n{said}");
    }
    assert!(said.contains("./harbor_base.json") && said.contains("terminal.ansiCyan"), "the file that is named and the key that is no colour are told by name: {said}");
    assert_eq!(std::fs::read_dir(&looks).expect("the folder of looks").count(), 0, "nothing is written by looking");
    // The windows are opened one at a time: a second one under the first waits for the lock that the first holds.
    drop(sheet);

    // The Terminal is drawn on the file's ground, in its text colour, with its cursor and its black and bright white (the two ends of the palette that are not moved to be read).
    let (ground, text, cursor) = (Rgb { r: 0x14, g: 0x16, b: 0x1f }, Rgb { r: 0xc8, g: 0xca, b: 0xd3 }, Rgb { r: 0xff, g: 0xcc, b: 0x66 });
    let (black, white) = (Rgb { r: 0x0c, g: 0x0e, b: 0x14 }, Rgb { r: 0xff, g: 0xff, b: 0xff });
    assert_eq!((wore.terminal.0, wore.terminal.1, wore.terminal.2), (ground, text, cursor), "the Terminal wears the file");
    assert_eq!((wore.terminal.4[0], wore.terminal.4[15]), (black, white));
    // The window's accent is the file's link, and the Terminal, the code and the chrome are all something else than what they were under Nord.
    assert_eq!(wore.chrome[6], to_hsla(Rgb { r: 0x5f, g: 0xb3, b: 0xff }), "the window's accent is the file's link");
    assert_ne!(wore.terminal, was.terminal, "the Terminal is not what it was");
    assert_ne!(wore.code, was.code, "nor is the code");
    assert_ne!(wore.chrome, was.chrome, "nor is the chrome");

    // The same file with a text colour, a link and a magenta of other colours: each moves the surfaces that are drawn with it and leaves the others where they were.
    let other = review_reading(cx, chosen_beside_its_base(&files, &harbor_changed()));
    let moved = drawn_with(cx, &other);
    assert_ne!(moved.terminal.1, wore.terminal.1, "the text colour is the Terminal's");
    assert_ne!(moved.chrome[4], wore.chrome[4], "and the window's");
    assert_ne!(moved.code.text, wore.code.text, "and the code's");
    assert_ne!(moved.chrome[6], wore.chrome[6], "the link is the window's accent");
    assert_ne!(moved.code.keyword, wore.code.keyword, "and the colour of the code's keywords");
    assert_eq!(
        (moved.terminal.0, moved.terminal.2, moved.terminal.4[0], moved.terminal.4[15]),
        (wore.terminal.0, wore.terminal.2, wore.terminal.4[0], wore.terminal.4[15]),
        "the Terminal's ground, cursor, black and bright white are the file's still"
    );
    assert_eq!(moved.chrome[..4], wore.chrome[..4], "the grounds of the window are the file's still");
    let (mut palette, was_palette) = (moved.terminal.4, wore.terminal.4);
    assert_ne!(palette[5], was_palette[5], "the magenta is the Terminal's");
    assert_ne!(moved.code.kind, wore.code.kind, "and the colour of the code's types");
    palette[5] = was_palette[5];
    assert_eq!(palette, was_palette, "and no other colour of the palette moved with it");
    drop(other);
    drop(own);
}
