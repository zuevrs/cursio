//! The sheet that edits a colour scheme, alone in a window (`build185_rex_theme_editor`, e3): drawn, its buttons are in the card in the order Revert, Close, Save
//! and a press of Save writes the look as a file of the folder of looks and tells the window its id; a name that is taken is refused over the buttons, in
//! words, with nothing written, and typing takes the words away; a pair of colours that is hard to read is told and does not stop the save; a look of the
//! person's own is saved where it stands. The window of the shell is not there, so nothing is worn and no setting is written.

use super::*;
use crate::theme::custom::OwnList;
use crate::theme::schemes;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) struct Sheet {
    _guard: probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    view: Entity<ThemeEditorView>,
    /// What the sheet asked of the window, in words: `preview`, `close`, `saved ID`.
    heard: Rc<RefCell<Vec<String>>>,
    _listening: Subscription,
}

pub(super) fn nord() -> &'static Scheme {
    schemes::find("nord").expect("Nord is built in")
}

/// The sheet over this look in a window of its own, with what it asks of the window written down.
pub(super) fn sheet_over(cx: &mut TestAppContext, base: &Scheme, in_place: bool) -> Sheet {
    let (base, theme) = (*base, Theme::from_scheme(base));
    sheet_made(cx, move |window, cx| ThemeEditorView::new(base, in_place, theme, window, cx))
}

/// The sheet that `make` makes, in a window of its own, with what it asks of the window written down.
pub(super) fn sheet_made(cx: &mut TestAppContext, make: impl FnOnce(&mut Window, &mut Context<ThemeEditorView>) -> ThemeEditorView + 'static) -> Sheet {
    let guard = probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| make(window, cx))).expect("a window")
    });
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let said = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ThemeEditorEvent, _| {
            said.borrow_mut().push(match event {
                ThemeEditorEvent::Preview(_) => "preview".to_string(),
                ThemeEditorEvent::Close => "close".to_string(),
                ThemeEditorEvent::Saved(id) => format!("saved {id}"),
            });
        })
    });
    Sheet { _guard: guard, handle, view, heard, _listening: listening }
}

pub(super) fn ask(cx: &mut TestAppContext, sheet: &Sheet, what: impl FnOnce(&mut ThemeEditorView, &mut Window, &mut Context<ThemeEditorView>)) {
    sheet.handle.update(cx, |_, window, cx| sheet.view.update(cx, |view, cx| what(view, window, cx))).expect("the window is open");
}

pub(super) fn says(cx: &mut TestAppContext, sheet: &Sheet) -> String {
    sheet.view.read_with(cx, |view, _| view.describe())
}

pub(super) fn heard(sheet: &Sheet) -> Vec<String> {
    sheet.heard.borrow().clone()
}

/// The window drawn, so that every named control has the box it was drawn in.
pub(super) fn draw(cx: &mut TestAppContext, sheet: &Sheet) {
    cx.update_window(sheet.handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        probe::forget();
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A press and a let-go of the left button in the middle of a named control, as it was last drawn.
pub(super) fn press(cx: &mut TestAppContext, sheet: &Sheet, name: &str) {
    draw(cx, sheet);
    let (x, y) = probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(px(x), px(y));
    cx.update_window(sheet.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A folder of looks for this test and the list that reads it, empty.
pub(super) fn folder_of_looks(name: &str) -> (std::path::PathBuf, OwnList) {
    let dir = crate::testkit::import::tests_folder(name);
    let own = OwnList::begin();
    assert!(own.reload(&dir).is_empty(), "an empty folder has no mistake");
    (dir, own)
}

#[gpui_kit::test]
fn the_buttons_are_drawn_in_the_card_and_a_press_of_save_writes_the_look(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("editor-press");
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| {
        view.type_name("Night Shift", window, cx);
        view.type_in(Well::Background, "#101820", window, cx);
        view.type_in(Well::Accent, "#ff8040", window, cx);
    });
    draw(cx, &sheet);
    let at = |name: &str| probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let (card_name, revert, close, save) = (at("theme-editor-name"), at("theme-editor-revert"), at("theme-editor-close"), at("theme-editor-save"));
    assert!(revert.0 < close.0 && close.0 < save.0, "the buttons stand Revert, Close, Save from the left: {revert:?} {close:?} {save:?}");
    assert!(save.1 > card_name.1, "the buttons are under the fields");
    assert!((revert.1 - save.1).abs() < 1.0 && (close.1 - save.1).abs() < 1.0, "the three are on one line");
    press(cx, &sheet, "theme-editor-save");
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("saved night-shift"), "{:?}", heard(&sheet));
    let file = dir.join("night-shift.toml");
    assert!(file.is_file(), "the look is a file of the folder of looks");
    assert!(own.reload(&dir).is_empty(), "and a file the reader takes");
    let kept = schemes::find("night-shift").expect("it is in the list now");
    assert_eq!(kept.name, "Night Shift");
    assert_eq!(edit::Tokens::of(kept).get(Well::Background), edit::read_hex("#101820").expect("a colour"));
    assert_eq!(edit::Tokens::of(kept).get(Well::Accent), edit::read_hex("#ff8040").expect("a colour"));
    drop(own);
}

#[gpui_kit::test]
fn a_name_that_is_taken_is_refused_over_the_buttons_with_nothing_written_and_typing_takes_the_words_away(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("editor-refusal");
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| view.type_name("Nord", window, cx));
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    let said = says(cx, &sheet);
    assert!(said.contains("save says: There is already a scheme called Nord"), "{said}");
    assert!(heard(&sheet).iter().all(|each| !each.starts_with("saved")), "{:?}", heard(&sheet));
    assert_eq!(std::fs::read_dir(&dir).expect("the folder").count(), 0, "a refusal writes nothing");
    draw(cx, &sheet);
    ask(cx, &sheet, |view, window, cx| view.type_name("Nord Two", window, cx));
    assert!(!says(cx, &sheet).contains("save says"), "typing takes the words of the refusal away");
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("saved nord-two"), "{:?}", heard(&sheet));
    drop(own);
}

#[gpui_kit::test]
fn a_colour_that_is_not_finished_is_refused_and_one_that_is_hard_to_read_is_not(cx: &mut TestAppContext) {
    let (dir, own) = folder_of_looks("editor-hard");
    let sheet = sheet_over(cx, nord(), false);
    ask(cx, &sheet, |view, window, cx| {
        view.type_name("Murky", window, cx);
        view.type_in(Well::Cursor, "#80ff4", window, cx);
    });
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    let said = says(cx, &sheet);
    assert!(said.contains("save says: The cursor color is not finished: write it as #rrggbb"), "{said}");
    assert!(!dir.join("murky.toml").exists());
    // The text in the colour of the panes: nobody could read it. The sheet says so in its one line, and the look is saved all the same.
    ask(cx, &sheet, |view, window, cx| {
        view.type_in(Well::Cursor, "#80ff40", window, cx);
        view.type_in(Well::Text, "#2e3440", window, cx);
    });
    let said = says(cx, &sheet);
    assert!(said.contains("hard to read: yes"), "{said}");
    assert!(!said.contains("save says"), "{said}");
    draw(cx, &sheet);
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("saved murky"), "{:?}", heard(&sheet));
    assert!(dir.join("murky.toml").is_file());
    assert!(own.reload(&dir).is_empty());
    drop(own);
}

#[gpui_kit::test]
fn a_look_of_the_persons_own_is_saved_where_it_stands_and_what_was_there_is_kept_beside_it(cx: &mut TestAppContext) {
    let dir = crate::testkit::import::tests_folder("editor-in-place");
    let hand_made = "name = \"Mine Test\"\nextends = \"nord\"\naccent = \"#ff8040\"\n";
    std::fs::write(dir.join("mine-test.toml"), hand_made).expect("a file of a look");
    let own = OwnList::begin();
    assert!(own.reload(&dir).is_empty(), "the file is a look");
    let mine = *schemes::find("mine-test").expect("the look of the file");
    let sheet = sheet_over(cx, &mine, true);
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Cursor, "#00ff00", window, cx));
    ask(cx, &sheet, |view, _, cx| view.press_save(cx));
    assert_eq!(heard(&sheet).last().map(String::as_str), Some("saved mine-test"), "{:?}", heard(&sheet));
    assert_eq!(std::fs::read_to_string(dir.join("mine-test.toml.old")).expect("the old words"), hand_made);
    assert!(own.reload(&dir).is_empty());
    let changed = schemes::find("mine-test").expect("the same look");
    assert_eq!(edit::Tokens::of(changed).get(Well::Cursor), edit::read_hex("#00ff00").expect("a colour"));
    assert_eq!(schemes::all().len(), schemes::all().iter().filter(|look| look.id != "mine-test").count() + 1, "one look and not two");
    drop(own);
}

#[gpui_kit::test]
fn the_field_that_a_script_names_is_the_one_typed_into_and_a_word_that_is_no_field_is_told_and_types_nowhere(cx: &mut TestAppContext) {
    // build185_rex_theme_editor, e4: the harness step `themeeditor WORD TEXT` is `type_field`, so a script types into the sheet as a person does, field by field.
    let sheet = sheet_over(cx, nord(), false);
    let found = Rc::new(RefCell::new(Vec::<bool>::new()));
    let typings = [
        ("name", "Harbour"),
        ("background", "#14232e"),
        ("text", "#d7e0e8"),
        ("accent", "#f2a65a"),
        ("cursor", "#f2a65a"),
        ("selection", "#2a3f52"),
        ("sepia", "#000000"),
    ];
    for (which, text) in typings {
        let seen = found.clone();
        ask(cx, &sheet, |view, window, cx| seen.borrow_mut().push(view.type_field(which, text, window, cx)));
    }
    assert_eq!(*found.borrow(), [true, true, true, true, true, true, false], "every field of the sheet takes the typing and a word that is none does not");
    let said = says(cx, &sheet);
    for line in ["name: Harbour", "background: #14232e", "text: #d7e0e8", "accent: #f2a65a", "cursor: #f2a65a", "selection: #2a3f52"] {
        assert!(said.contains(line), "{line} in\n{said}");
    }
    assert!(!said.contains("#000000"), "a word that is no field types nowhere:\n{said}");
    // Empty text clears the field: the colour is then not finished, and the sheet says so.
    ask(cx, &sheet, |view, window, cx| assert!(view.type_field("accent", "", window, cx)));
    let said = says(cx, &sheet);
    assert!(said.contains("says: Write it as #rrggbb, six digits"), "{said}");
}

#[gpui_kit::test]
fn the_sheet_says_whether_the_colours_make_a_light_or_a_dark_look_and_follows_the_background_as_it_is_typed(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    assert!(says(cx, &sheet).contains("  family: dark\n"), "Nord is a dark look:\n{}", says(cx, &sheet));
    draw(cx, &sheet);
    assert!(probe::drawn_of("theme-editor-family").is_some(), "the word is drawn beside the background");
    for (typed, family) in [("#fdf6e3", "light"), ("#101820", "dark"), ("#f8f4ec", "light")] {
        ask(cx, &sheet, |view, window, cx| view.type_in(Well::Background, typed, window, cx));
        assert!(says(cx, &sheet).contains(&format!("  family: {family}\n")), "{typed} makes a {family} look:\n{}", says(cx, &sheet));
    }
    // Half a colour is no colour yet: the word stays as the last whole one made it.
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Background, "#10", window, cx));
    assert!(says(cx, &sheet).contains("  family: light\n"), "{}", says(cx, &sheet));
    // The text and the other colours do not decide it.
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Text, "#000000", window, cx));
    assert!(says(cx, &sheet).contains("  family: light\n"), "{}", says(cx, &sheet));
}
