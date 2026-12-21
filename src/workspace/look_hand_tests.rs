//! The looks that a person writes by hand (`schemes/NAME.toml`, build101 t3), in the window: a look of a file is a row of the picker that
//! typing finds and Enter chooses; a file with a mistake is a row that says where the mistake is and that changes nothing when it is
//! chosen; the look that the window wears is dressed again when its file is saved, stays what it was while the file has a mistake, and
//! goes back to Cursio's own when the file is taken away, in every window. The list that these tests read is the test's own
//! (`custom::OwnList`): the program's list is not touched, for the tests that run beside these read it.

use super::door_tests::{quiet_workspace, tab_of};
use super::look::theme_rows;
use super::popover_kit::window;
use super::*;
use crate::theme::custom::{self, OwnList};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, WindowOptions};
use std::path::PathBuf;
use crate::testkit::steps::{press_keys as press, settle};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the app's own keys and one tab of one stand-in pane.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// A second window of the same app, beside the first (a test takes the lock of the windows once, so the second is opened without it).
fn open_also(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Workspace>) {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[1], "only", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a second window")
    });
    settle(cx, handle);
    (handle, view)
}

/// The folder of a test's looks, with these files in it.
fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = crate::testkit::import::tests_folder(name);
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

/// What the window wears: the scheme's id and the terminal's background.
fn worn(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (String, String) {
    cx.update(|cx| {
        let theme = view.read(cx).theme;
        (theme.scheme.to_string(), crate::import::hex([theme.term.bg.r, theme.term.bg.g, theme.term.bg.b]))
    })
}

fn palette_words(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
}

/// The picker of looks, as the command `Change theme...` opens it (the shell runs that command in the app; a window of the Workspace alone has no
/// shell, so the same call is made here), then the keys of a person go to its field.
fn open_picker(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_themes(window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn relook(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.relook(window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn keep(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: &'static str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.keep_scheme(id, window, cx))).expect("the window is open");
    settle(cx, handle);
}

fn note(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| view.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone()))
}

/// The id of a look of the list, as the window holds it (a word that lives for the whole run).
fn id_of(id: &str) -> &'static str {
    crate::theme::schemes::find(id).unwrap_or_else(|| panic!("{id} is a look of the list")).id
}

const MIDNIGHT: &str = "name = \"Midnight Test\"\nextends = \"nord\"\nbackground = \"#0b1020\"\naccent = \"#7aa2f7\"\n";

#[gpui_kit::test]
fn a_look_of_a_file_is_a_row_of_the_picker_that_typing_finds_and_enter_chooses(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let dir = folder("win-hand-row", &[("test-win-midnight.toml", MIDNIGHT)]);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    let before = worn(cx, &view);
    // The palette, the command, the picker: the keys of the window.
    open_picker(cx, handle, &view);
    assert!(palette_words(cx, &view).contains("themes"), "{}", palette_words(cx, &view));
    press(cx, handle, "m i d n i g h t");
    let words = palette_words(cx, &view);
    assert!(words.contains("> Midnight Test  [test-win-midnight]"), "the look of the file is the first row, with its id: {words}");
    // Moving to a row shows it, before it is chosen.
    assert_eq!(worn(cx, &view), ("test-win-midnight".to_string(), "#0b1020".to_string()));
    press(cx, handle, "enter");
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "the picker is closed");
    assert_eq!(worn(cx, &view), ("test-win-midnight".to_string(), "#0b1020".to_string()), "chosen, it stays");
    assert_ne!(worn(cx, &view), before);
    assert_eq!(cx.update(|cx| view.read(cx).kept_scheme()), "test-win-midnight");
}

#[gpui_kit::test]
fn a_file_with_a_mistake_is_a_row_that_says_where_and_choosing_it_changes_nothing_but_the_word_of_the_window(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let dir = folder(
        "win-hand-mistake",
        &[("test-win-fine.toml", MIDNIGHT), ("test-win-broken.toml", "name = \"Broken\"\nbackground = \"blue\"\n"), ("Bad Name.toml", MIDNIGHT)],
    );
    own.reload(&dir);
    // The rows, as data: the look that is fine has none of it; the broken file has a row that says where.
    let rows = theme_rows();
    let broken = rows.iter().find(|row| row.title == "test-win-broken").expect("the broken file has a row");
    assert_eq!(broken.choice, Choice::Scheme(crate::import::register_hand_id("test-win-broken").unwrap()));
    assert_eq!(
        broken.detail.as_deref(),
        Some("line 2, column 14: \"blue\" is no color for background; write it as \"#rrggbb\""),
        "the place comes first, because a narrow picker cuts the end of a row"
    );
    let nameless = rows.iter().find(|row| row.title == "Bad Name").expect("a name that is no name has a row");
    assert_eq!(nameless.choice, Choice::Scheme(""), "and no id to choose it by");
    assert!(nameless.detail.as_deref().is_some_and(|detail| detail.contains("is not a name for a look")), "{:?}", nameless.detail);
    assert!(rows.iter().find(|row| row.title == "Midnight Test").is_some_and(|row| row.detail.is_none()));
    // In the window: the row is found by typing, and Enter on it leaves the look as it was and says the mistake.
    let (_guard, handle, view) = open(cx);
    let before = worn(cx, &view);
    open_picker(cx, handle, &view);
    press(cx, handle, "b r o k e n");
    assert!(palette_words(cx, &view).contains("test-win-broken"), "{}", palette_words(cx, &view));
    assert_eq!(worn(cx, &view), before, "a row that is no look shows nothing");
    press(cx, handle, "enter");
    assert_eq!(worn(cx, &view), before);
    assert_eq!(note(cx, &view).as_deref(), Some("test-win-broken.toml: line 2, column 14: \"blue\" is no color for background; write it as \"#rrggbb\""));
}

#[gpui_kit::test]
fn the_look_that_is_worn_is_dressed_again_when_its_file_is_saved_and_a_slip_leaves_it_as_it_was_and_a_removed_file_goes_back_in_every_window(
    cx: &mut TestAppContext,
) {
    let own = OwnList::begin();
    let dir = folder("win-hand-live", &[("test-win-live.toml", "background = \"#101820\"\n")]);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    let (handle_two, view_two) = open_also(cx);
    let id = id_of("test-win-live");
    keep(cx, handle, &view, id);
    keep(cx, handle_two, &view_two, id);
    assert_eq!(worn(cx, &view).1, "#101820");
    // Saved with other colours: both windows are dressed in them, with nothing chosen again.
    std::fs::write(dir.join("test-win-live.toml"), "background = \"#203040\"\n").unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    relook(cx, handle_two, &view_two);
    assert_eq!(worn(cx, &view), (id.to_string(), "#203040".to_string()));
    assert_eq!(worn(cx, &view_two), worn(cx, &view), "two windows wear the same look");
    // Saved with a slip in the middle of an edit: the look is what it was, and the mistake is there for the picker.
    std::fs::write(dir.join("test-win-live.toml"), "background = \"#20304\"\n").unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    assert_eq!(worn(cx, &view), (id.to_string(), "#203040".to_string()), "the colours it had");
    let mistake = custom::mistake_of(id).expect("the mistake is told");
    assert!(mistake.kept && mistake.text.starts_with("line 1, column 14:"), "{mistake:?}");
    let row = theme_rows().into_iter().find(|row| row.choice == Choice::Scheme(id)).expect("the look keeps its own row");
    assert!(
        row.detail.as_deref().is_some_and(|detail| detail.starts_with("line 1, column 14:") && detail.ends_with("the look is as it was (test-win-live.toml)")),
        "{:?}",
        row.detail
    );
    // Mended: the new colours.
    std::fs::write(dir.join("test-win-live.toml"), "background = \"#304050\"\n").unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    assert_eq!(worn(cx, &view).1, "#304050");
    assert!(custom::mistake_of(id).is_none(), "a mended file has no mistake");
    // Taken away: the window goes back to the look of Cursio's own that fits the system, in both.
    std::fs::remove_file(dir.join("test-win-live.toml")).unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    relook(cx, handle_two, &view_two);
    for window in [&view, &view_two] {
        let (scheme, _) = worn(cx, window);
        assert!(scheme == "dark" || scheme == "light", "Cursio's own, and not {scheme}");
    }
}

#[gpui_kit::test]
fn the_picker_that_tries_looks_on_is_left_alone_by_a_file_that_is_saved_and_escape_puts_back_what_was_worn(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let dir = folder("win-hand-trying", &[("test-win-trying.toml", "background = \"#101820\"\n")]);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    let before = worn(cx, &view);
    open_picker(cx, handle, &view);
    press(cx, handle, "t r y i n g");
    let tried = worn(cx, &view);
    assert_eq!(tried, ("test-win-trying".to_string(), "#101820".to_string()), "the look is tried on");
    // The file is saved while the picker is on it: the window is not moved under the person's hand.
    std::fs::write(dir.join("test-win-trying.toml"), "background = \"#405060\"\n").unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    assert_eq!(worn(cx, &view), tried);
    // Escape leaves the picker (a first one that only cleared the field would take a second).
    for _ in 0..3 {
        if cx.update(|cx| view.read(cx).palette.is_none()) {
            break;
        }
        press(cx, handle, "escape");
    }
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "the picker is left");
    assert_eq!(worn(cx, &view), before, "Escape puts back the look that was worn before the picker");
}

#[gpui_kit::test]
fn a_folder_of_looks_that_is_read_with_hostile_names_makes_a_picker_that_draws(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let names = [format!("{family}.toml"), "\u{1f1f7}\u{1f1fa}.toml".to_string(), "caf\u{e9}.toml".to_string(), "\u{644}\u{64a}\u{644}.toml".to_string()];
    let mut files: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "background = \"zzz\"\n")).collect();
    files.push(("test-win-ok.toml", MIDNIGHT));
    let dir = folder("win-hand-hostile", &files);
    own.reload(&dir);
    let rows = theme_rows();
    assert_eq!(rows.iter().filter(|row| row.detail.is_some()).count(), names.len(), "a row for each file that is no look, and none for the good one");
    let (_guard, handle, view) = open(cx);
    open_picker(cx, handle, &view);
    assert!(palette_words(cx, &view).contains("themes"), "{}", palette_words(cx, &view));
}

#[gpui_kit::test]
fn a_picker_that_stands_open_reads_the_folder_again_and_a_look_that_went_is_named(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let dir = folder("win-hand-reread", &[("test-win-first.toml", MIDNIGHT)]);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    open_picker(cx, handle, &view);
    press(cx, handle, "t e s t");
    let words = palette_words(cx, &view);
    assert!(words.contains("Midnight Test") && !words.contains("Second Test"), "{words}");
    // A second file is written while the picker stands open: it has its row, and what was typed is still there.
    std::fs::write(dir.join("test-win-second.toml"), "name = \"Second Test\"\nextends = \"nord\"\nbackground = \"#101020\"\n").unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    let words = palette_words(cx, &view);
    assert!(words.contains("Second Test") && words.contains("Midnight Test"), "the new look has its row: {words}");
    assert!(words.contains("query \"test\""), "what was typed stays: {words}");
    assert_eq!(note(cx, &view), None, "nothing went, so nothing is said");
    // The first file is taken away: its row goes, and the window says which look it was (the picker is what the person is looking at).
    std::fs::remove_file(dir.join("test-win-first.toml")).unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    let words = palette_words(cx, &view);
    assert!(!words.contains("Midnight Test") && words.contains("Second Test"), "the look that went has no row: {words}");
    assert_eq!(note(cx, &view).as_deref(), Some("The look Midnight Test is gone: its file is no longer in the folder of looks."));
    // A window whose picker is shut says nothing of a look that nobody was looking at.
    for _ in 0..3 {
        if cx.update(|cx| view.read(cx).palette.is_none()) {
            break;
        }
        press(cx, handle, "escape");
    }
    cx.update(|cx| view.update(cx, |ws, _| ws.panes.get_mut(&1).expect("the pane").note = None));
    std::fs::remove_file(dir.join("test-win-second.toml")).unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    assert_eq!(note(cx, &view), None, "no picker and not worn: no word");
}

#[gpui_kit::test]
fn a_look_that_the_window_wore_and_that_went_is_named_with_where_the_window_is_back(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let dir = folder("win-hand-worn-gone", &[("test-win-worn.toml", MIDNIGHT)]);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    keep(cx, handle, &view, id_of("test-win-worn"));
    assert_eq!(worn(cx, &view).0, "test-win-worn");
    std::fs::remove_file(dir.join("test-win-worn.toml")).unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    let (scheme, _) = worn(cx, &view);
    let own_name = crate::theme::schemes::find(&scheme).expect("Cursio's own look").name;
    assert!(scheme == "dark" || scheme == "light", "{scheme}");
    assert_eq!(
        note(cx, &view),
        Some(format!("The look Midnight Test is gone: its file is no longer in the folder of looks. The window is back in {own_name}."))
    );
}

#[gpui_kit::test]
fn a_look_the_picker_began_with_that_went_while_it_stood_open_is_not_put_back_and_escape_leaves_cursios_own(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let dir = folder("win-hand-began-gone", &[("test-win-began.toml", "background = \"#101820\"\n")]);
    own.reload(&dir);
    let (_guard, handle, view) = open(cx);
    let id = id_of("test-win-began");
    keep(cx, handle, &view, id);
    open_picker(cx, handle, &view);
    press(cx, handle, "n o r d");
    assert_eq!(worn(cx, &view).0, "nord", "another look is tried on");
    // The look that the picker began with goes while another is tried on: the window is not moved under the person's hand ...
    std::fs::remove_file(dir.join("test-win-began.toml")).unwrap();
    own.reload(&dir);
    relook(cx, handle, &view);
    assert_eq!(worn(cx, &view).0, "nord");
    let said = note(cx, &view).expect("the look that went is named");
    assert!(said.starts_with("The look Test win began is gone"), "{said}");
    // ... and Escape does not leave the look that was only tried on, which nobody chose: it goes where a look that is taken away goes.
    for _ in 0..3 {
        if cx.update(|cx| view.read(cx).palette.is_none()) {
            break;
        }
        press(cx, handle, "escape");
    }
    assert!(cx.update(|cx| view.read(cx).palette.is_none()), "the picker is left");
    let (scheme, _) = worn(cx, &view);
    assert!(scheme == "dark" || scheme == "light", "Cursio's own look, and not {scheme}");
}

/// The picker moves onto the look `id` in this window and stays there: the window wears it and holds the library's one theme for as long as it does.
fn picker_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, id: &'static str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.preview_scheme(id, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// The picker is left with no choice, as Escape leaves it.
fn picker_left(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.end_preview(window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// Whether the library of the process paints in the colours that the window wears: said by painting the window's look and comparing, so that no colour is named here.
fn library_is_worn_by(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    let theme = cx.update(|cx| view.read(cx).theme);
    crate::testkit::look_surfaces::library(cx) == crate::testkit::look_surfaces::library_of(cx, &theme)
}

/// Two windows wear the look of a file. The picker of the first moves off it and back onto it, so that it tries on the look it began with and holds the library, and the file is saved with
/// other colours meanwhile: the second window is dressed in them, and the first, which a picker that tries a look on is left alone by, still wears the colours it had.
fn saved_under_the_picker(cx: &mut TestAppContext, own: &OwnList, folder_name: &str) -> (Scene, (AnyWindowHandle, Entity<Workspace>), &'static str) {
    let dir = folder(folder_name, &[("test-win-under.toml", "background = \"#101820\"\n")]);
    own.reload(&dir);
    let first = open(cx);
    let second = open_also(cx);
    let id = id_of("test-win-under");
    keep(cx, first.1, &first.2, id);
    keep(cx, second.0, &second.1, id);
    picker_on(cx, first.1, &first.2, "nord");
    picker_on(cx, first.1, &first.2, id);
    std::fs::write(dir.join("test-win-under.toml"), "background = \"#203040\"\n").unwrap();
    own.reload(&dir);
    relook(cx, first.1, &first.2);
    relook(cx, second.0, &second.1);
    assert_eq!(worn(cx, &first.2), (id.to_string(), "#101820".to_string()), "a picker that tries a look on is left as it is by the file that is saved");
    assert_eq!(worn(cx, &second.1), (id.to_string(), "#203040".to_string()), "a window that tries nothing is dressed in it");
    (first, second, id)
}

#[gpui_kit::test]
fn a_look_saved_while_the_picker_stands_on_it_is_worn_as_saved_when_the_picker_is_left_and_the_library_is_in_those_colours(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let ((_guard, handle, view), (_, view_two), id) = saved_under_the_picker(cx, &own, "win-hand-under-escape");
    // Escape: the look the picker began with is the one the window wears by its id, and the colours under it are not the ones it has.
    picker_left(cx, handle, &view);
    assert_eq!(worn(cx, &view), (id.to_string(), "#203040".to_string()), "put away, the window wears the look as the file says it now");
    assert_eq!(worn(cx, &view), worn(cx, &view_two), "and so does the other window");
    assert!(library_is_worn_by(cx, &view_two), "the menus, the fields and the warnings of both windows are in those colours, and not in the ones the picker had");
}

#[gpui_kit::test]
fn a_look_saved_while_the_picker_stands_on_it_is_worn_as_saved_when_it_is_chosen_and_the_library_is_in_those_colours(cx: &mut TestAppContext) {
    let own = OwnList::begin();
    let ((_guard, handle, view), (handle_two, view_two), id) = saved_under_the_picker(cx, &own, "win-hand-under-enter");
    // Enter: the window keeps the look and the shell tells the other window of the choice.
    keep(cx, handle, &view, id);
    cx.update_window(handle_two, |_, window, cx| view_two.update(cx, |ws, cx| ws.choose_theme(crate::config::ThemeChoice::from_word(id), window, cx))).expect("the window is open");
    settle(cx, handle_two);
    assert_eq!(worn(cx, &view), (id.to_string(), "#203040".to_string()), "chosen, the window wears the look as the file says it now");
    assert_eq!(worn(cx, &view), worn(cx, &view_two), "and so does the other window");
    assert!(library_is_worn_by(cx, &view_two), "the menus, the fields and the warnings of both windows are in those colours, and not in the ones the picker had");
}
