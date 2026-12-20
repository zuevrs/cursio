//! What the window that is open does with a settings file that has a mistake in it when something other than its poll asks it to read the file again: an import that was written or taken back
//! (`ImportEvent::Changed`) and a change in the folder of looks (`Shell::schemes_woken`). The settings in use stay, as they do when the poll finds the file; the file stays as the person saved it; the
//! mistake is told once, in the words that the poll tells it in, and the poll does not tell it again; and a file that is mended is taken up. A file that is not there is the defaults, as it was. The way
//! that it happens to a person is an undo that stopped at the colours of a look, said again over a settings file that they have saved with a mistake in it since: the dialog is the real one, in a window of
//! its own that the shell listens to as it listens to the one that it opens, and the undo is a press on its button. The shell is GPUI's test platform over a session that is closed. The settings file, the
//! looks beside it and what is kept for the undo are in folders of the test's own and are written by the test: nothing of the person's is read or written, and no agent is started. The poll's two steps are
//! called as its loop calls them (its timers are not run).

use super::*;
use crate::config::{Config, State, ThemeChoice};
use crate::import::{self, Imported, Source};
use crate::session::Session;
use crate::testkit::atomic_file::kit::{DISK_FULL, WRITE_CUT, WriteCut};
use crate::theme::custom::OwnList;
use crate::theme::{Appearance, SchemeOf as _, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

/// The time of the first import, in seconds; the second is a few seconds after it (the name of the copy that an import makes has the time in it).
const T0: u64 = 1_791_900_000;

/// The settings of a person who has things of their own: a comment, a look that they chose and a font size. The window is set up from them.
const MINE: &str = "# my own settings, kept as they are\ntheme = \"light\"  # the look I like\n\n[font]\nsize = 11\n";

/// The file as the person has it after they changed the look and the size and left the bracket out of a table's name: it is not TOML.
const BROKEN: &str = "# my own settings, kept as they are\ntheme = \"dark\"\n\n[font\nsize = 14\n";

/// And as they have it when they put the bracket back.
const MENDED: &str = "# my own settings, kept as they are\ntheme = \"dark\"\n\n[font]\nsize = 14\n";

/// The words that the poll tells a file with a mistake in it in, as far as they do not depend on where the mistake is.
const MISTAKE_START: &str = "config.toml has a mistake at line ";
const MISTAKE_END: &str = "; the settings in use stay";

/// The background that the first import brings for the look called Night, and the one that the second brings for the same look.
const FIRST: import::Rgb = [0x3b, 0x42, 0x52];
const SECOND: import::Rgb = [0x2e, 0x34, 0x40];

// ---- the files of the test --------------------------------------------------------------------------------------------------

/// The settings file that Cursio reads is this test's own for as long as this is held, with the looks beside it: the window reads the one that `config_path` names. Only a test that holds the window lock
/// holds this, and the window lock is where the window's own reads of the name are made. What is kept for an undo is in the one folder that every test of the process shares, so it is taken away at both ends.
struct Place {
    folder: PathBuf,
    before: Option<std::ffi::OsString>,
}

impl Place {
    fn held(label: &str) -> Place {
        let folder = crate::testkit::import::tests_folder(label);
        // The folder of looks is there before anything is imported, as it is for a person who has looked at their looks.
        std::fs::create_dir_all(folder.join("schemes")).expect("the folder of looks");
        let before = std::env::var_os("CURSIO_CONFIG");
        // SAFETY: it is given back when this is dropped, before the window lock is, and the only readers of the name in a window test are the window's own, which ask under the lock that the test holds.
        unsafe { std::env::set_var("CURSIO_CONFIG", folder.join("config.toml")) };
        forget_what_is_kept();
        Place { folder, before }
    }

    fn config(&self) -> PathBuf {
        self.folder.join("config.toml")
    }

    /// The folder of looks beside the settings file.
    fn schemes(&self) -> PathBuf {
        self.folder.join("schemes")
    }

    /// What the settings file says now.
    fn config_text(&self) -> String {
        std::fs::read_to_string(self.config()).unwrap_or_default()
    }

    /// What the person saves in the settings file. It is saved a minute ago, as far as the file knows: the poll takes up a file that has stood quiet, and leaves one that is being written.
    fn saves(&self, text: &str) {
        std::fs::write(self.config(), text).expect("what the person saves");
        crate::os_fs::set_modified(&self.config(), SystemTime::now() - Duration::from_secs(60)).expect("the file is aged");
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
        crate::config::data_dir().join("import-undo.json")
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
        let _ = std::fs::remove_file(crate::config::data_dir().join(name));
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

/// What a person has who imported the same look twice, with other colours and a larger font the second time: what the second import kept for its undo holds the colours that the look had and the
/// settings as they were before it.
struct World {
    look: PathBuf,
    /// The look as the first import wrote it.
    colours: Vec<u8>,
    /// The settings file as it was before the second import: what its undo puts back.
    config: String,
}

fn imported_twice(place: &Place) -> World {
    std::fs::write(place.config(), MINE).expect("the settings of the test");
    let data = crate::config::data_dir();
    let first = import::apply_in(&place.config(), &data, &night(FIRST, 12.0), T0).expect("the first import goes through");
    let look = first.scheme_file.expect("the colours came as a look");
    let (colours, config) = (std::fs::read(&look).expect("the look"), place.config_text());
    import::apply_in(&place.config(), &data, &night(SECOND, 13.0), T0 + 100).expect("the second import goes through");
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

// ---- the windows ------------------------------------------------------------------------------------------------------------

struct Opened {
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The shell of a window that is set up from `config`, over a session that is closed, wearing the look that the config chooses as the start dresses it (a window that wore another look than its
/// config says would be put right by the first look at the folder of looks, which is not what these tests are about). The test holds the window lock, and the files of the test are in place.
fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    crate::notify::pretend_active(Some(true));
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let look = config.theme.scheme(crate::workspace::theme_pair::system_appearance(cx));
            cx.new(|cx| Shell::new(look, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { handle, shell }
}

/// The settings of a person who has `MINE` in their file, as the window starts from them.
fn mine() -> Config {
    Config::parse(MINE).expect("the settings of the test are whole")
}

fn ask(cx: &mut TestAppContext, o: &Opened, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
}

/// The settings that the window has on.
fn in_use(cx: &mut TestAppContext, o: &Opened) -> Config {
    o.shell.read_with(cx, |shell, _| shell.config.clone())
}

/// The look that the first window wears.
fn worn(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).theme.scheme)
}

/// Whether what is told is the mistake of a file, in the words of the poll.
fn is_the_mistake(line: &str) -> bool {
    line.starts_with(MISTAKE_START) && line.ends_with(MISTAKE_END)
}

/// What the window has said to the person of a mistake in the settings file: the notes of its panes and the line at its foot, as far as they are the poll's words for one.
fn mistakes_told(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, cx| {
        let local = shell.local();
        let window = local.read(cx);
        let mut said = window.notes_for_test();
        said.extend(window.notice_text_for_test());
        said.retain(|line| is_the_mistake(line));
        said
    })
}

/// Whether the window has seen the settings file as it is now, which is when the poll leaves it alone.
fn has_seen_the_file(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.config_seen == config_stamp())
}

/// One turn of the poll's loop, as the loop takes it: the file is looked at, and read when it is due. Its timers are not run.
fn poll(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| {
        if shell.config_file_due(config_stamp()) {
            let text = std::fs::read_to_string(crate::config::config_path());
            shell.config_file_read(text, window, cx);
        }
    });
}

/// The folder of looks is heard to change.
fn woken(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| shell.schemes_woken(window, cx));
}

/// The import dialog in a window of its own, as it is opened with nothing found of other terminals, and the shell listening to it as it listens to the one that it opens (`Shell::open_import`).
fn dialog(cx: &mut TestAppContext, o: &Opened) -> (AnyWindowHandle, Entity<ImportView>) {
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| ImportView::new(Vec::new(), theme, window, cx))).expect("a window")
    });
    ask(cx, o, |shell, window, cx| shell._import_events = Some(cx.subscribe_in(&view, window, Shell::on_import)));
    (handle, view)
}

/// What the dialog tells the shell when the files that the window is set up from are other than they were.
fn changed(cx: &mut TestAppContext, dialog: &Entity<ImportView>) {
    cx.update(|cx| dialog.update(cx, |_, cx| cx.emit(ImportEvent::Changed)));
    cx.run_until_parked();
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

// ---- how a file is read ----------------------------------------------------------------------------------------------------

/// The reading that the poll and the other two share: a file that reads whole is the settings, and one that does not is a line that leaves the settings in use as they are, in the words that the poll
/// has told it in. A value of the wrong kind is a mistake there as it is in the poll, and a file that cannot be read is told too.
#[test]
fn a_file_that_reads_whole_is_the_settings_and_one_that_does_not_is_a_line_that_leaves_the_settings_in_use() {
    let installed: Vec<String> = Vec::new();
    let whole = settings_read::read_settings(Ok(MINE.to_string()), &installed).expect("a file that reads whole");
    assert_eq!((whole.theme, whole.font.size), (ThemeChoice::Light, 11.0));

    for text in [BROKEN, "[font]\nsize = \"big\"\n", "theme = \"light\n"] {
        let said = settings_read::read_settings(Ok(text.to_string()), &installed).expect_err("a file with a mistake in it");
        assert!(is_the_mistake(&said), "{said}");
    }

    let denied = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
    let said = settings_read::read_settings(Err(denied), &installed).expect_err("a file that cannot be read");
    assert!(said.starts_with("cannot read config.toml: ") && said.ends_with(MISTAKE_END), "{said}");
}

// ---- an import that changes a file with a mistake in it -----------------------------------------------------------------------

/// The way that it happens to a person: an undo stops at the colours of a look, with the settings file back, and the window takes the settings up; the person opens the file, changes a thing and
/// leaves a bracket out; the undo said again puts the colours back and leaves the file as it is, and the window is told that files changed. The settings in use stay, the file is what the person
/// saved, the mistake is told once and the poll does not tell it again; the person puts the bracket back, and the poll takes the file up.
#[gpui_kit::test]
fn an_undo_said_again_over_a_mistake_of_the_persons_keeps_the_settings_in_use_and_their_file_and_the_mended_file_is_taken_up(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let place = Place::held("mistake-undo-again");
    let own = OwnList::begin();
    let world = imported_twice(&place);
    own.reload(&place.schemes());
    let o = opened(cx, Config::default());
    let (handle, view) = dialog(cx, &o);

    // The undo that the person says puts the settings file back (two writes: the copy that the writer keeps beside it, then the file) and the disk is full at the colours of the look, the third.
    press_with_cut(cx, handle, "import-undo", 2);
    assert!(was_met(), "the colours of the look are not the third write of an undo");
    assert_eq!(place.config_text(), world.config, "the settings file is back");
    assert_ne!(std::fs::read(&world.look).expect("the look"), world.colours, "the colours are as the second import wrote them");
    let before = in_use(cx, &o);
    assert_eq!(before.font.size, 12.0, "the window took up the settings that were put back, which have the size of the first import");
    assert!(mistakes_told(cx, &o).is_empty(), "a file that reads whole is taken up in silence: {:?}", mistakes_told(cx, &o));
    let worn_before = worn(cx, &o);

    // The person changes the look and the size in their editor and leaves a bracket out. The file is theirs, whatever the undo does next.
    place.saves(BROKEN);
    let copies = place.copies();
    press(cx, handle, "import-undo");
    let words = cx.update(|cx| view.read(cx).describe());
    assert!(words.contains("undone: ") && words.contains("undo: nothing to undo\n"), "the undo said again goes through: {words}");
    assert_eq!(std::fs::read(&world.look).expect("the look"), world.colours, "the look has the colours that it had: {words}");
    assert_eq!(place.config_text(), BROKEN, "what the person saved is theirs, and it is not written over or read as nothing: {words}");
    assert_eq!(place.copies(), copies, "no copy was made of a file that the undo did not touch: {words}");
    assert!(!place.record().exists(), "the undo is done once");

    // The window was told that files changed. It keeps what it has on, and says what is wrong with the file, as the poll would.
    let after = in_use(cx, &o);
    assert!(after == before, "the settings in use stay; the defaults that a file with a mistake in it is read as at the start are not put on an open window: {after:?}");
    assert_eq!(worn(cx, &o), worn_before, "the window is dressed as it was");
    let said = mistakes_told(cx, &o);
    assert_eq!(said.len(), 1, "the mistake is told, once: {said:?}");
    assert!(has_seen_the_file(cx, &o), "it was told here, so the poll leaves this file alone");

    // The bracket is put back. The poll takes the file as it takes any change of it.
    place.saves(MENDED);
    assert!(!has_seen_the_file(cx, &o), "a file that was saved again is a change");
    poll(cx, &o);
    let taken = in_use(cx, &o);
    assert_eq!((taken.theme, taken.font.size), (ThemeChoice::Dark, 14.0), "the file that was mended is what the window has on");
    assert_eq!(place.config_text(), MENDED, "the poll writes nothing");
    assert!(has_seen_the_file(cx, &o));
}

/// A file with a mistake in it is told once, and not read as the defaults; mended, and the dialog said to read again, it is taken up in silence; and what was told is what the poll tells of the same file.
#[gpui_kit::test]
fn a_change_told_over_a_file_with_a_mistake_keeps_the_settings_and_the_retry_over_the_mended_file_takes_it_up(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let place = Place::held("mistake-changed-retry");
    let own = OwnList::begin();
    own.reload(&place.schemes());
    place.saves(BROKEN);
    let o = opened(cx, mine());
    let (_handle, view) = dialog(cx, &o);
    let before = in_use(cx, &o);
    assert_eq!((before.theme, before.font.size), (ThemeChoice::Light, 11.0));

    changed(cx, &view);
    let after = in_use(cx, &o);
    assert!(after == before, "the settings in use stay: {after:?}");
    assert_eq!((after.theme, after.font.size), (ThemeChoice::Light, 11.0), "they are the person's, and not the defaults");
    assert_eq!(place.config_text(), BROKEN, "the file is left as the person saved it");
    let said = mistakes_told(cx, &o);
    assert_eq!(said.len(), 1, "the mistake is told, once: {said:?}");
    assert!(has_seen_the_file(cx, &o), "the poll leaves it alone");

    // What the poll tells of the same file is the same line: the window is made to look at it as if it had not seen it.
    ask(cx, &o, |shell, _, _| shell.config_seen = None);
    poll(cx, &o);
    assert_eq!(mistakes_told(cx, &o), said, "the poll tells the same words");
    assert!(in_use(cx, &o) == before, "and leaves the settings in use as they are");

    // The file is mended, and the dialog is told again that files changed: the settings of the file are taken up.
    place.saves(MENDED);
    changed(cx, &view);
    let taken = in_use(cx, &o);
    assert_eq!((taken.theme, taken.font.size), (ThemeChoice::Dark, 14.0), "the file that was mended is what the window has on");
    assert_eq!(place.config_text(), MENDED);
    assert!(has_seen_the_file(cx, &o), "the poll has nothing more to read");
}

/// No settings file is the defaults, as it was: an undo that takes away the file that an import made (a person who had none) leaves the window with the defaults, and says nothing of a mistake.
#[gpui_kit::test]
fn a_change_told_when_the_settings_file_is_gone_puts_the_defaults_on_the_window_without_a_word(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let place = Place::held("mistake-gone");
    let own = OwnList::begin();
    own.reload(&place.schemes());
    let o = opened(cx, mine());
    let (_handle, view) = dialog(cx, &o);
    assert!(!place.config().exists(), "the folder of the test has no settings file");

    changed(cx, &view);
    let taken = in_use(cx, &o);
    assert_eq!((taken.theme, taken.font.size), (ThemeChoice::Auto, 13.0), "no file says no setting: the defaults are on the window");
    assert!(mistakes_told(cx, &o).is_empty(), "no file is no mistake: {:?}", mistakes_told(cx, &o));
}

// ---- the folder of looks changes --------------------------------------------------------------------------------------------

/// A look that is saved in the folder of looks wakes the window while the settings file has a mistake in it: `theme` is read for the look that it names, and a file that does not read whole names none, so the
/// look in use stays. The file that is mended names another look, and the wake takes that one and nothing else of the file.
#[gpui_kit::test]
fn a_wake_of_the_folder_of_looks_leaves_the_theme_in_use_over_a_file_with_a_mistake_and_takes_only_the_theme_of_a_whole_one(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let place = Place::held("mistake-looks");
    let own = OwnList::begin();
    own.reload(&place.schemes());
    place.saves(BROKEN);
    let o = opened(cx, mine());
    let before = in_use(cx, &o);
    assert_eq!((before.theme, before.font.size), (ThemeChoice::Light, 11.0));
    let worn_before = worn(cx, &o);

    woken(cx, &o);
    let after = in_use(cx, &o);
    assert!(after == before, "the theme in use stays: the settings that a file with a mistake in it is read as at the start are not put on an open window: {after:?}");
    assert_eq!(worn(cx, &o), worn_before, "and the window wears what it wore");
    assert_eq!(place.config_text(), BROKEN, "the file is left as the person saved it");

    place.saves(MENDED);
    woken(cx, &o);
    let taken = in_use(cx, &o);
    assert_eq!(taken.theme, ThemeChoice::Dark, "the theme that the mended file names is taken up");
    assert_eq!(taken.font.size, 11.0, "and nothing else of the file is: the poll takes the rest up, with a word of it");
    assert_eq!(place.config_text(), MENDED);
}

/// A settings file that is gone names no look, as it did: the wake puts the system's look on the window, and keeps the rest of what it has on.
#[gpui_kit::test]
fn a_wake_of_the_folder_of_looks_when_the_settings_file_is_gone_takes_the_default_theme_and_nothing_else(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let place = Place::held("mistake-looks-gone");
    let own = OwnList::begin();
    own.reload(&place.schemes());
    let o = opened(cx, mine());
    assert!(!place.config().exists(), "the folder of the test has no settings file");

    woken(cx, &o);
    let taken = in_use(cx, &o);
    assert_eq!((taken.theme, taken.font.size), (ThemeChoice::Auto, 11.0), "the theme is the default's; the rest is what the window had");
}
