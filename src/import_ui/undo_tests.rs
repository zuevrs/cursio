//! The dialog and the window that is open under it when an undo or an import stops part way. An undo puts the settings file back first and the colours that a look had after it, so a disk that
//! fills up between the two leaves the settings back and the look as the import made it. The window that is open is told (`ImportEvent::Changed`), as it is for an undo that goes through; the dialog
//! still offers the undo, and the undo said again finishes the look and leaves the settings file as it is by then, with what the person saved meanwhile. A try that stopped before it changed a
//! file tells the window nothing. The settings file, the looks beside it and what is kept for the undo are in folders of the test's own and are written by the test: nothing of the person's is read or
//! written, and every press is a click on the control that a script knows by its name.

use super::*;
use crate::config::data_dir;
use crate::probe::lock_window;
use crate::testkit::atomic_file::kit::{DISK_FULL, WRITE_CUT, WriteCut};
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The time of the first import, in seconds; the later ones are a few seconds after it (the name of the copy that an import makes has the time in it).
const T0: u64 = 1_791_900_000;

/// The settings of a person who has things of their own: a comment, a look that they chose and a font size.
const MINE: &str = "# my own settings, kept as they are\ntheme = \"light\"  # the look I like\n\n[font]\nsize = 11\n";

/// The background that the first import brings for the look called Night, and the one that the second brings for the same look.
const FIRST: import::Rgb = [0x3b, 0x42, 0x52];
const SECOND: import::Rgb = [0x2e, 0x34, 0x40];

// ---- the files of the test --------------------------------------------------------------------------------------------------

/// The settings file that Cursio reads is this test's own for as long as this is held, with the looks beside it: the dialog writes and reads the one that `config_path` names. Only a test that holds
/// the window lock holds this, and the window lock is where the window's own reads of the name are made (the other window tests that point it somewhere hold it too). What is kept for an undo is in
/// the one folder that every test of the process shares, so it is taken away at both ends.
struct Place {
    folder: PathBuf,
    before: Option<std::ffi::OsString>,
}

impl Place {
    fn held(label: &str) -> Place {
        let folder = crate::testkit::import::tests_folder(label);
        let before = std::env::var_os("CURSIO_CONFIG");
        // SAFETY: it is given back when this is dropped, before the window lock is, and the only readers of the name in a window test are the window's own, which ask under the lock that the test holds.
        unsafe { std::env::set_var("CURSIO_CONFIG", folder.join("config.toml")) };
        forget_what_is_kept();
        Place { folder, before }
    }

    fn config(&self) -> PathBuf {
        self.folder.join("config.toml")
    }

    /// What the settings file says now.
    fn config_text(&self) -> String {
        std::fs::read_to_string(self.config()).unwrap_or_default()
    }

    /// Each look of the folder beside the settings file, by name, with what is in it.
    fn looks(&self) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(self.folder.join("schemes"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".toml"))
            .filter_map(|entry| Some((entry.file_name().to_string_lossy().into_owned(), std::fs::read(entry.path()).ok()?)))
            .collect()
    }

    /// The copies of the settings file that were made beside it, by name, with what is in them: one that is made again, or one that is written over, is a write that was made twice.
    fn copies(&self) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(&self.folder)
            .expect("the folder of the test")
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("config.toml.cursio-backup"))
            .filter_map(|entry| Some((entry.file_name().to_string_lossy().into_owned(), std::fs::read(entry.path()).ok()?)))
            .collect()
    }

    /// What is kept for the undo.
    fn record(&self) -> PathBuf {
        data_dir().join("import-undo.json")
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        forget_what_is_kept();
        match self.before.take() {
            // SAFETY: as in `held`.
            Some(path) => unsafe { std::env::set_var("CURSIO_CONFIG", path) },
            // SAFETY: as in `held`.
            None => unsafe { std::env::remove_var("CURSIO_CONFIG") },
        }
    }
}

/// What an import keeps for its undo, and what it keeps of a look that it writes over, in the folder that the tests of the process share: no test leaves one for the next.
fn forget_what_is_kept() {
    for name in ["import-undo.json", "import-pending.json"] {
        let _ = std::fs::remove_file(data_dir().join(name));
    }
}

/// What Windows Terminal says of a scheme called Night: the colours of its background and text, and a font size. The same scheme with other colours is the same look, written again.
fn night(background: import::Rgb, size: f32) -> Imported {
    let mut imported = Imported::new(Source::WindowsTerminal);
    imported.palette_name = Some("Night".into());
    imported.font_size = Some(size);
    imported.set_colours(import::Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some(background), ..import::Colours::default() });
    imported.finish()
}

/// What a person has who imported the same look twice, with other colours and a larger font the second time: the second import wrote over the look, and what it kept for its undo holds the colours
/// that the look had and the settings as they were before it.
struct World {
    look: PathBuf,
    /// The look as the first import wrote it.
    colours: Vec<u8>,
    /// The settings file as it was before the second import: what its undo puts back.
    config: String,
}

fn imported_twice(place: &Place) -> World {
    std::fs::write(place.config(), MINE).expect("the settings of the test");
    let first = import::apply_in(&place.config(), &data_dir(), &night(FIRST, 12.0), T0).expect("the first import goes through");
    let look = first.scheme_file.expect("the colours came as a look");
    let (colours, config) = (std::fs::read(&look).expect("the look"), place.config_text());
    import::apply_in(&place.config(), &data_dir(), &night(SECOND, 13.0), T0 + 100).expect("the second import goes through");
    assert_ne!(std::fs::read(&look).expect("the look"), colours, "the second import wrote other colours over the look");
    World { look, colours, config }
}

/// The next write of this thread lets `skip` writes go through, and is then cut: the new file keeps a few bytes and the disk says that it is full.
fn cut_after(skip: usize) {
    WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip, kept: 5, code: DISK_FULL })));
}

/// Whether a write met the cut (and took it): a cut that no write reached shows nothing, and is taken off so that no later write meets it.
fn was_met() -> bool {
    WRITE_CUT.with(std::cell::Cell::take).is_none()
}

// ---- the dialog ---------------------------------------------------------------------------------------------------------------

/// The first window of a test: the dialog is opened with nothing found of other terminals, and what is read is handed to it by the test.
fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<ImportView>) {
    cx.update(gpui_kit::init);
    open_also(cx)
}

/// A window of the same app, beside the others: the dialog as it is opened again.
fn open_also(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<ImportView>) {
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| ImportView::new(Vec::new(), theme, window, cx))).expect("a window")
    })
}

/// What the dialog shows as read from another terminal's file, the file being the test's own: the same import that a read of it would have come to.
fn previewing(cx: &mut TestAppContext, view: &Entity<ImportView>, imported: Imported) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.read = Some(Read { source: imported.source, path: PathBuf::from("settings.json"), result: Ok(imported) });
            cx.notify();
        })
    });
}

fn said(cx: &mut TestAppContext, view: &Entity<ImportView>) -> String {
    cx.update(|cx| view.read(cx).describe())
}

/// What the dialog asked of the window, in words.
fn listen(cx: &mut TestAppContext, view: &Entity<ImportView>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ImportEvent, _| {
            told.borrow_mut().push(
                match event {
                    ImportEvent::Close => "close",
                    ImportEvent::Changed => "changed",
                    ImportEvent::AskAgent { .. } => "ask an agent",
                    ImportEvent::SetUpAgents => "set up agents",
                }
                .to_string(),
            );
        })
    });
    (heard, listening)
}

/// Draws the window twice, so that what it knows is where things are now.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A press and a let-go at the middle of the control that a script knows by `name`, which the last frame drew.
fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    frames(cx, handle);
    click(cx, handle, name);
}

/// A press while the disk fills up at the write that `skip` writes come before (`cut_after`). The window is drawn first and the cut is made after that, so that nothing but the press can meet it.
fn press_with_cut(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, skip: usize) {
    frames(cx, handle);
    cut_after(skip);
    click(cx, handle, name);
}

// ---- an undo that stops at the colours of the look ------------------------------------------------------------------------------

/// The writer stages the settings, saves the older backup under a second name and writes the new backup. The fourth write restores the colours and meets the full disk. The
/// settings are back and the look is as the second import made it; the window that is open is told, the dialog says what did not go and still offers the undo; the person closes the dialog and
/// saves a setting of their own; the dialog is opened again and the undo said again puts the colours back and does not put the settings file that is back over what was saved.
#[gpui_kit::test]
fn an_undo_that_put_the_settings_back_and_stopped_at_the_colours_tells_the_window_and_said_again_finishes_it(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let place = Place::held("undo-window-stuck");
    let world = imported_twice(&place);
    let (handle, view) = open(cx);
    let (told, _listening) = listen(cx, &view);
    let words = said(cx, &view);
    assert!(words.contains("undo: can be done\n"), "{words}");

    // The writer now also saves the older backup before replacing it.
    press_with_cut(cx, handle, "import-undo", 3);
    assert!(was_met(), "the colours of the look are not the fourth write of an undo");
    let words = said(cx, &view);
    assert_eq!(place.config_text(), world.config, "the settings file is back: {words}");
    assert_ne!(std::fs::read(&world.look).expect("the look"), world.colours, "the colours are what the second import wrote: {words}");
    assert!(words.contains("failed: ") && words.contains("is as it was."), "what went and what did not are said: {words}");
    assert!(words.contains("undo: can be done\n"), "what the undo said again needs is kept, and it is offered: {words}");
    assert!(place.record().is_file());
    assert_eq!(*told.borrow(), ["changed"], "the window that is open is told that the settings are back, once: {words}");

    // The dialog is put away, and the person saves a setting of their own before it is opened again.
    press(cx, handle, "import-close");
    assert_eq!(*told.borrow(), ["changed", "close"]);
    let saved = format!("{}\n# a line of the person's own, saved after the undo stopped\n", place.config_text());
    std::fs::write(place.config(), &saved).expect("what the person saves");
    let kept = place.copies();

    let (handle, view) = open_also(cx);
    let (again, _listening) = listen(cx, &view);
    let words = said(cx, &view);
    assert!(words.contains("undo: can be done\n") && !words.contains("failed: "), "an undo that was not finished is there when the dialog is opened again: {words}");
    press(cx, handle, "import-undo");
    let words = said(cx, &view);
    assert!(words.contains("undone: ") && words.contains("undo: nothing to undo\n"), "{words}");
    assert_eq!(*again.borrow(), ["changed"], "the window is told that the look is back, once: {words}");
    assert_eq!(place.config_text(), saved, "what the person saved is theirs, and the settings file that was put back is not put over it: {words}");
    assert_eq!(std::fs::read(&world.look).expect("the look"), world.colours, "the look has the colours that it had: {words}");
    assert_eq!(place.copies(), kept, "no copy was made of a settings file that is back, nor of what was saved: {words}");
    assert!(!place.record().exists(), "the undo is done once");
}

/// The undo stopped at the colours and the person took the settings file away before saying it again: it stays away. The undo has nothing to put back there, and puts the colours back.
#[gpui_kit::test]
fn a_settings_file_that_is_gone_when_the_undo_is_said_again_stays_gone_and_the_window_is_told_each_time(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let place = Place::held("undo-window-gone");
    let world = imported_twice(&place);
    let (handle, view) = open(cx);
    let (told, _listening) = listen(cx, &view);

    // The writer now also saves the older backup before replacing it.
    press_with_cut(cx, handle, "import-undo", 3);
    assert!(was_met(), "the colours of the look are not the fourth write of an undo");
    assert_eq!(*told.borrow(), ["changed"]);
    std::fs::remove_file(place.config()).expect("the settings file goes");

    press(cx, handle, "import-undo");
    let words = said(cx, &view);
    assert!(words.contains("undone: ") && words.contains("undo: nothing to undo\n"), "{words}");
    assert!(!place.config().exists(), "a settings file that a person took away is not made again by an undo that put it back before: {words}");
    assert_eq!(std::fs::read(&world.look).expect("the look"), world.colours, "the look has the colours that it had: {words}");
    assert_eq!(*told.borrow(), ["changed", "changed"], "the window is told when the settings were put back and again when the look was: {words}");
}

// ---- a try that stops before it changes a file ----------------------------------------------------------------------------------

/// An undo that the disk stops at each of its writes in turn: the window is told when a file that it is set up from is other than it was and only then. The settings file that was put back
/// and the colours that were not is the one that tells; a stop before the settings file was written leaves both as they were and the window has nothing to read again. Whichever it is, the
/// dialog says that it did not go and still offers the undo.
#[gpui_kit::test]
fn an_undo_that_the_disk_stops_at_any_write_tells_the_window_only_when_a_file_is_other_than_it_was(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let (mut stopped, mut told, mut silent) = (0, 0, 0);
    for skip in 0..6 {
        let place = Place::held(&format!("undo-window-cut-{skip}"));
        imported_twice(&place);
        let (config, looks) = (place.config_text(), place.looks());
        let (handle, view) = if skip == 0 { open(cx) } else { open_also(cx) };
        let (heard, _listening) = listen(cx, &view);

        press_with_cut(cx, handle, "import-undo", skip);
        if !was_met() {
            // The undo has no more writes than that, and went through.
            assert_eq!(*heard.borrow(), ["changed"], "write {skip}: an undo that went through tells the window");
            break;
        }
        stopped += 1;
        let moved = place.config_text() != config || place.looks() != looks;
        let words = said(cx, &view);
        assert!(words.contains("failed: ") && words.contains("undo: can be done\n"), "write {skip}: {words}");
        assert_eq!(heard.borrow().len(), usize::from(moved), "write {skip}: the window is told when a file that it is set up from is other than it was ({moved}), and only then: {words}");
        if moved {
            told += 1;
        } else {
            silent += 1;
        }
    }
    assert!(stopped >= 3, "the copy that the writer keeps, the settings file and the colours of the look are three writes of an undo that was cut: {stopped}");
    assert!(told >= 1 && silent >= 1, "one of the stops changed a file and one did not: {told} told, {silent} silent");
}

/// An import that the disk stops at each of its writes in turn: it puts back what it wrote, so the files are as they were and the window is told nothing; the dialog says that it did not go, still
/// has what was read, and the import said again goes through and tells the window once.
#[gpui_kit::test]
fn an_import_that_the_disk_stops_tells_the_window_only_when_a_file_is_other_than_it_was_and_said_again_goes_through(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let (mut stopped, mut silent) = (0, 0);
    for skip in 0..6 {
        let place = Place::held(&format!("import-window-cut-{skip}"));
        std::fs::write(place.config(), MINE).expect("the settings of the test");
        import::apply_in(&place.config(), &data_dir(), &night(FIRST, 12.0), T0).expect("the first import goes through");
        let (config, looks) = (place.config_text(), place.looks());
        let (handle, view) = if skip == 0 { open(cx) } else { open_also(cx) };
        let (heard, _listening) = listen(cx, &view);
        previewing(cx, &view, night(SECOND, 13.0));
        let words = said(cx, &view);
        assert!(words.contains("import: can be done\n") && words.contains("undo: can be done\n"), "write {skip}: {words}");

        press_with_cut(cx, handle, "import-apply", skip);
        if !was_met() {
            // The import has no more writes than that, and went through.
            assert_eq!(*heard.borrow(), ["changed"], "write {skip}: an import that went through tells the window");
            break;
        }
        stopped += 1;
        let moved = place.config_text() != config || place.looks() != looks;
        let words = said(cx, &view);
        assert!(words.contains("failed: ") && words.contains("import: can be done\n"), "write {skip}: the import is offered again: {words}");
        assert_eq!(heard.borrow().len(), usize::from(moved), "write {skip}: the window is told when a file that it is set up from is other than it was ({moved}), and only then: {words}");
        if !moved {
            silent += 1;
        }

        press(cx, handle, "import-apply");
        let words = said(cx, &view);
        assert!(words.contains("imported: ") && words.contains("import: not offered\n"), "write {skip}: the import said again goes through: {words}");
        assert_eq!(heard.borrow().len(), usize::from(moved) + 1, "write {skip}: the import that goes through tells the window: {words}");
    }
    assert!(stopped >= 4, "the look, what is kept of it, the settings file and the record are four writes of an import that was cut: {stopped}");
    assert!(silent >= 1, "an import that is stopped puts back what it wrote, and leaves the files as they were: {silent}");
}
