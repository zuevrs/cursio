//! What the window does with the choice of a background that points at a copy of a plugin that an agent was asked to change, and with the card that lists the copies' scenes. A choice on a copy that
//! cannot give its scene any more is written back in the settings file as it was before the copy was made and nothing else of the file is touched; the copy's note stays until that is written, so a
//! write that fails is tried again by the next look; a choice that the file got after the window read it is not written over; and a card that is tried and put away leaves the file, the plugins that
//! are on, the approvals and the folders of plugins as they were, whether the folder of plugins could be read or not. The copies are folders of words and pictures that a test writes in a place of
//! its own: nothing of any plugin runs and nothing goes over a wire.

use super::*;
use crate::chat_ui::backdrops;
use crate::chat_ui::scene_card::SceneCardEvent;
use crate::config::{Config, State, ThreadBackground};
use crate::plugin_customize::record::{self, Session as Note};
use crate::plugin_customize::start::{self, Started};
use crate::plugin_customize::Places;
use crate::plugin_host::ApprovalStore;
use crate::plugin_proto::{BACKGROUNDS_SINCE, LUAU_SINCE};
use crate::session::Session;
use crate::settings_ui::plugins_page::PluginDo;
use crate::testkit::picture_heads;
use crate::testkit::scratch::Scratch;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The settings file, the folder of plugins beside it and the notes of the copies, a test's own for as long as this is held. The notes are kept in the one folder that every test of the process shares,
/// so they are taken away again when this goes. It is held with the window lock (`opened`), so that no other window test reads where the file is while it is this one's.
struct Place {
    folder: Scratch,
    before: Option<std::ffi::OsString>,
    notes: Vec<String>,
}

impl Place {
    fn held(label: &str, settings: &str) -> Place {
        let folder = Scratch::new(label);
        folder.create();
        std::fs::write(folder.path().join("config.toml"), settings).expect("the settings file of the test");
        let before = std::env::var_os("CURSIO_CONFIG");
        // SAFETY: it is given back when this is dropped, before the window lock is, and the only readers of the name in a window test are the window's own, which ask under the lock.
        unsafe { std::env::set_var("CURSIO_CONFIG", folder.path().join("config.toml")) };
        Place { folder, before, notes: Vec::new() }
    }

    fn file(&self) -> PathBuf {
        self.folder.path().join("config.toml")
    }

    fn plugins(&self) -> PathBuf {
        self.folder.path().join("plugins")
    }

    /// What the settings file says now.
    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap_or_default()
    }

    /// A plugin `id` that gives the scenes `scenes`, each with a picture.
    fn plugin(&self, id: &str, scenes: &[&str]) -> PathBuf {
        let dir = self.plugins().join(id);
        std::fs::create_dir_all(dir.join("img")).expect("the folder of the plugin");
        let mut text = format!("id = \"{id}\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A demo\"\ncapabilities = [\"places\"]\n\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n");
        for scene in scenes {
            text.push_str(&format!("\n[[backgrounds]]\nid = \"{scene}\"\nname = \"{scene}\"\n[[backgrounds.layers]]\npicture = \"img/{scene}.png\"\ndepth = 0\n"));
            std::fs::write(dir.join("img").join(format!("{scene}.png")), picture_heads::png(160, 100)).expect("a picture");
        }
        std::fs::write(dir.join("plugin.toml"), text).expect("the manifest");
        dir
    }

    /// The note that a copy was made with: the plugin it came from and the background that stood then.
    fn note(&mut self, copy: &str, from: &str, background: &str) {
        let places = Places::here();
        record::save(&places.data_dir, &Note { copy: copy.to_string(), from: from.to_string(), background: background.to_string(), made: 1 }).expect("the note is kept");
        self.notes.push(copy.to_string());
    }

    fn note_of(&self, copy: &str) -> Option<Note> {
        record::load(&Places::here().data_dir, copy)
    }

    /// A copy of the plugin `from` that was made the way the window makes one, and that an agent has since given a scene `night` that the original has not.
    fn changed_copy(&mut self, from: &str) -> Started {
        let original = self.plugin(from, &["dawn"]);
        let started = start::change(&Places::here(), &original, from, "Demo", "glyphs").expect("a copy is made");
        self.notes.push(started.id.clone());
        let manifest = started.dir.join("plugin.toml");
        let text = std::fs::read_to_string(&manifest).expect("the manifest of the copy");
        std::fs::write(&manifest, text + NIGHT).expect("the scene is given");
        std::fs::write(started.dir.join("img").join("night.png"), picture_heads::png(160, 100)).expect("a picture");
        started
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        for copy in &self.notes {
            record::forget(&Places::here().data_dir, copy);
        }
        crate::notify::pretend_active(None);
        match self.before.take() {
            // SAFETY: as in `held`.
            Some(path) => unsafe { std::env::set_var("CURSIO_CONFIG", path) },
            // SAFETY: as in `held`.
            None => unsafe { std::env::remove_var("CURSIO_CONFIG") },
        }
    }
}

struct Opened {
    // First, so that the name of the settings file is given back while the window lock is still held.
    place: Place,
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell, over a settings file that says `settings`.
fn opened(cx: &mut TestAppContext, label: &str, settings: &str) -> Opened {
    let guard = crate::probe::lock_window();
    let place = Place::held(label, settings);
    crate::welcome_ui::stand_in_agents(Vec::new());
    // The window is the one that the person is in, so a line that it says stays in the window and no banner is asked of the system.
    crate::notify::pretend_active(Some(true));
    backdrops::set_preview(None);
    backdrops::set_trials(Vec::new());
    backdrops::set_scenes(Vec::new());
    let look = crate::theme::schemes::find("nord").expect("Nord is built in");
    let config = Config::parse(settings).expect("the settings of the test read");
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(look, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { place, _guard: guard, handle, shell }
}

fn ask(cx: &mut TestAppContext, o: &Opened, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
}

/// The window is told that the plugins changed, as the host tells it.
fn plugins_changed(cx: &mut TestAppContext, o: &Opened) {
    cx.update(|cx| {
        let local = o.shell.read(cx).local();
        local.update(cx, |_, cx| cx.emit(WorkspaceEvent::PluginsChanged));
    });
}

/// The lines that the window says to the person from now on.
fn listen(cx: &mut TestAppContext, o: &Opened) -> Rc<RefCell<Vec<String>>> {
    let said = Rc::new(RefCell::new(Vec::new()));
    let log = said.clone();
    cx.update(|cx| {
        let local = o.shell.read(cx).local();
        cx.subscribe(&local, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(line) = event {
                log.borrow_mut().push(line.clone());
            }
        })
        .detach();
    });
    said
}

fn background(cx: &mut TestAppContext, o: &Opened) -> ThreadBackground {
    o.shell.read_with(cx, |shell, _| shell.config.thread_background.clone())
}

fn on_scene(key: &str) -> ThreadBackground {
    ThreadBackground::Scene(key.to_string())
}

/// Every file under `dir` with its bytes, by path.
fn files_under(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if let Ok(bytes) = std::fs::read(&path) {
                out.push((path.strip_prefix(root).unwrap_or(&path).display().to_string(), bytes));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

fn keys(list: &[backdrops::Backdrop]) -> Vec<String> {
    list.iter().map(|entry| entry.key.to_string()).collect()
}

/// The ids that the approvals of this computer hold.
fn approved() -> Vec<String> {
    ApprovalStore::load(&Places::here().data_dir).plugins.keys().cloned().collect()
}

const NIGHT: &str = "\n[[backgrounds]]\nid = \"night\"\nname = \"Night\"\n[[backgrounds.layers]]\npicture = \"img/night.png\"\ndepth = 0\n";

#[gpui_kit::test]
fn a_copy_that_cannot_give_its_scene_gives_the_background_back_and_the_rest_of_the_file_is_as_it_was(cx: &mut TestAppContext) {
    let settings = "# my settings\ntheme = \"nord\"\nthread_background = \"revert-one-copy/night\"\n\n[plugins]\nenabled = [\"revert-one-copy\"]\n";
    let mut o = opened(cx, "revert-one", settings);
    let copy = o.place.plugin("revert-one-copy", &["night"]);
    o.place.note("revert-one-copy", "revert-one", "off");
    let said = listen(cx, &o);

    plugins_changed(cx, &o);
    assert_eq!(background(cx, &o), on_scene("revert-one-copy/night"), "a copy that gives its scene keeps the choice");
    assert!(said.borrow().is_empty(), "and nothing is said");
    assert_eq!(o.place.text(), settings, "and nothing is written");

    std::fs::write(copy.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    plugins_changed(cx, &o);
    let text = o.place.text();
    assert!(text.contains("thread_background = \"off\""), "the choice from before the copy comes back: {text}");
    assert!(!text.contains("revert-one-copy/night"), "{text}");
    for kept in ["# my settings", "theme = \"nord\"", "[plugins]", "enabled = [\"revert-one-copy\"]"] {
        assert!(text.contains(kept), "`{kept}` is what the person wrote and is left as it was: {text}");
    }
    assert_eq!(background(cx, &o), ThreadBackground::Off, "the window wears what the file says");
    assert_eq!(said.borrow().len(), 1, "the person is told once: {:?}", said.borrow());
    assert!(said.borrow()[0].contains("revert-one-copy"), "and which copy it was: {:?}", said.borrow());
    assert!(o.place.note_of("revert-one-copy").is_some(), "a copy that is still there keeps its note");
    assert!(!approved().contains(&"revert-one-copy".to_string()), "nothing was approved on the way");

    plugins_changed(cx, &o);
    assert_eq!(said.borrow().len(), 1, "the next look finds the background settled and says nothing more");
    assert_eq!(o.place.text(), text, "and writes nothing");
}

#[gpui_kit::test]
fn a_choice_that_is_not_on_the_broken_copy_is_left_alone_in_the_window_and_in_the_file(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n\n[plugins]\nenabled = [\"revert-two\", \"revert-two-copy\"]\n";
    let mut o = opened(cx, "revert-two", settings);
    let copy = o.place.plugin("revert-two-copy", &["night"]);
    o.place.plugin("revert-two", &["dawn"]);
    o.place.note("revert-two-copy", "revert-two", "off");
    std::fs::write(copy.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    let said = listen(cx, &o);

    for setting in [ThreadBackground::Glyphs, ThreadBackground::Off, on_scene("revert-two/dawn"), on_scene("another-plugin/night")] {
        cx.update(|cx| o.shell.update(cx, |shell, _| shell.config.thread_background = setting.clone()));
        plugins_changed(cx, &o);
        assert_eq!(background(cx, &o), setting, "the copy has nothing to do with it");
    }
    assert_eq!(o.place.text(), settings, "nothing was written");
    assert!(said.borrow().is_empty(), "nothing was said: {:?}", said.borrow());
    assert!(o.place.note_of("revert-two-copy").is_some(), "and the note stays");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_background_that_cannot_be_written_back_keeps_the_note_and_the_next_look_gives_it_back(cx: &mut TestAppContext) {
    /// The folder of the settings file can be written in again when this goes, so that the scratch place can be taken away after a failed assert.
    struct Shut(PathBuf);
    impl Drop for Shut {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
        }
    }

    let settings = "thread_background = \"revert-three-copy/night\"\n\n[plugins]\nenabled = [\"revert-three-copy\"]\n";
    let mut o = opened(cx, "revert-three", settings);
    // The copy is gone, and only its note says what the background was.
    o.place.note("revert-three-copy", "revert-three", "off");
    let said = listen(cx, &o);

    // The settings file reads as it did, and nothing can be made beside it: a write of it fails.
    let shut = Shut(o.place.file().parent().expect("the folder of the file").to_path_buf());
    std::fs::set_permissions(&shut.0, std::fs::Permissions::from_mode(0o500)).expect("the folder is shut for writing");
    if std::fs::write(shut.0.join("probe"), b"x").is_ok() {
        // A process that may write anywhere (a superuser) cannot show a folder that does not take a file.
        return;
    }
    plugins_changed(cx, &o);
    assert!(o.place.note_of("revert-three-copy").is_some(), "the note is all that says what the background was: it stays while it is not written back");
    assert!(said.borrow().is_empty(), "nothing was given back, so nothing is said: {:?}", said.borrow());
    assert_eq!(o.place.text(), settings, "and the file is as it was");

    std::fs::set_permissions(&shut.0, std::fs::Permissions::from_mode(0o700)).expect("the folder takes a file again");
    plugins_changed(cx, &o);
    assert!(o.place.text().contains("thread_background = \"off\""), "the next look gives it back: {}", o.place.text());
    assert_eq!(background(cx, &o), ThreadBackground::Off);
    assert_eq!(said.borrow().len(), 1, "and says so: {:?}", said.borrow());
    assert!(o.place.note_of("revert-three-copy").is_none(), "a copy that is gone has its note taken away once the background is back");
}

#[gpui_kit::test]
fn a_settings_file_that_does_not_read_is_not_written_over_and_the_next_look_that_reads_it_gives_the_background_back(cx: &mut TestAppContext) {
    let settings = "thread_background = \"revert-nine-copy/night\"\n\n[plugins]\nenabled = [\"revert-nine-copy\"]\n";
    let mut o = opened(cx, "revert-nine", settings);
    o.place.note("revert-nine-copy", "revert-nine", "off");
    let said = listen(cx, &o);

    // A folder stands where the file is: what it holds cannot be told, and nothing can be written to it.
    std::fs::remove_file(o.place.file()).expect("the file goes");
    std::fs::create_dir(o.place.file()).expect("a folder in its place");
    plugins_changed(cx, &o);
    assert!(o.place.note_of("revert-nine-copy").is_some(), "the note stays while the background cannot be written back");
    assert!(said.borrow().is_empty(), "nothing was given back, so nothing is said: {:?}", said.borrow());

    std::fs::remove_dir(o.place.file()).expect("the folder goes");
    std::fs::write(o.place.file(), settings).expect("the file is back");
    plugins_changed(cx, &o);
    assert!(o.place.text().contains("thread_background = \"off\""), "the next look gives it back: {}", o.place.text());
    assert_eq!(said.borrow().len(), 1, "and says so: {:?}", said.borrow());
    assert!(o.place.note_of("revert-nine-copy").is_none(), "a copy that is gone has its note taken away once the background is back");
}

#[gpui_kit::test]
fn a_background_that_the_file_got_after_the_window_read_it_is_not_written_over(cx: &mut TestAppContext) {
    let settings = "thread_background = \"revert-four-copy/night\"\n\n[plugins]\nenabled = [\"revert-four-copy\"]\n";
    let mut o = opened(cx, "revert-four", settings);
    let copy = o.place.plugin("revert-four-copy", &["night"]);
    o.place.note("revert-four-copy", "revert-four", "off");
    std::fs::write(copy.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    let said = listen(cx, &o);

    // The person chose another background in another window, or by hand, and this window has not read the file again.
    let newer = "thread_background = \"glyphs\"\n\n[plugins]\nenabled = [\"revert-four-copy\"]\n";
    std::fs::write(o.place.file(), newer).expect("the newer choice");
    plugins_changed(cx, &o);
    assert_eq!(o.place.text(), newer, "the choice that stands in the file is the person's last, and the copy's note does not take its place");
    assert!(said.borrow().is_empty(), "and nothing was given back: {:?}", said.borrow());
}

#[gpui_kit::test]
fn a_copy_that_is_tried_in_the_card_and_put_away_leaves_the_file_the_plugins_and_the_approvals_as_they_were(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n\n[plugins]\nenabled = [\"revert-five\"]\n";
    let mut o = opened(cx, "revert-five", settings);
    let started = o.place.changed_copy("revert-five");
    let (file, folders, approvals, standard) = (o.place.text(), files_under(&o.place.plugins()), approved(), keys(&backdrops::all()));
    let trial = format!("{}/night", started.id);

    ask(cx, &o, |shell, window, cx| shell.open_scene_card(window, cx));
    cx.run_until_parked();
    let listed = keys(&backdrops::all_for_card());
    let at = listed.iter().position(|key| *key == trial).expect("the card lists the scene of the copy that is not on");
    let card = o.shell.read_with(cx, |shell, _| shell.scene_card_view()).expect("the card is open");
    cx.update(|cx| card.update(cx, |card, cx| card.point_at(at, cx)));
    assert_eq!(backdrops::preview(), Some(on_scene(&trial)), "the Threads wear it while the pointer is on it");
    assert!(backdrops::is_trial(&trial), "and it is looked at, never chosen");
    assert_eq!(o.place.text(), file, "nothing is written for looking");

    cx.update(|cx| card.update(cx, |_, cx| cx.emit(SceneCardEvent::Close)));
    assert_eq!(backdrops::preview(), None, "what was tried is taken off");
    assert!(!backdrops::is_trial(&trial), "no scene of a copy is left in the list");
    assert_eq!(keys(&backdrops::all_for_card()), standard, "the list is the one that was before the card");
    assert_eq!(o.place.text(), file, "the file is as it was");
    assert_eq!(files_under(&o.place.plugins()), folders, "so are the folders of the plugins and the copy");
    assert_eq!(approved(), approvals, "nobody approved anything");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.config.plugins.enabled.clone()), vec!["revert-five".to_string()], "and nothing was turned on");
    assert_eq!(background(cx, &o), ThreadBackground::Glyphs);
    assert!(o.place.note_of(&started.id).is_some(), "the copy is still a copy");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_folder_of_plugins_that_cannot_be_read_gives_the_card_its_own_list_and_the_next_look_gives_the_copy_back(cx: &mut TestAppContext) {
    /// The folder is readable again when this goes, so that the scratch place can be taken away after a failed assert.
    struct Shut(PathBuf);
    impl Drop for Shut {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }

    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "revert-six", settings);
    let started = o.place.changed_copy("revert-six");
    let trial = format!("{}/night", started.id);
    let standard = keys(&backdrops::all());
    let shut = Shut(o.place.plugins());
    std::fs::set_permissions(&shut.0, std::fs::Permissions::from_mode(0o000)).expect("the folder is shut");
    if std::fs::read_dir(&shut.0).is_ok() {
        // A process that may read anything (a superuser) cannot show a folder that does not read.
        return;
    }

    ask(cx, &o, |shell, window, cx| shell.open_scene_card(window, cx));
    cx.run_until_parked();
    let card = o.shell.read_with(cx, |shell, _| shell.scene_card_view()).expect("the card opens all the same");
    assert_eq!(keys(&backdrops::all_for_card()), standard, "a folder that does not read gives the card the list that Cursio has");
    cx.update(|cx| card.update(cx, |_, cx| cx.emit(SceneCardEvent::Close)));
    assert_eq!(backdrops::preview(), None);
    assert_eq!(keys(&backdrops::all_for_card()), standard);
    assert_eq!(o.place.text(), settings, "nothing was written");

    std::fs::set_permissions(&shut.0, std::fs::Permissions::from_mode(0o755)).expect("the folder is open again");
    ask(cx, &o, |shell, window, cx| shell.open_scene_card(window, cx));
    cx.run_until_parked();
    assert!(keys(&backdrops::all_for_card()).contains(&trial), "the next look that reads gives the scene of the copy back");
    let card = o.shell.read_with(cx, |shell, _| shell.scene_card_view()).expect("the card is open");
    cx.update(|cx| card.update(cx, |_, cx| cx.emit(SceneCardEvent::Close)));
    assert_eq!(keys(&backdrops::all_for_card()), standard, "and it goes again with the card");
}

#[gpui_kit::test]
fn what_is_read_for_a_card_that_was_put_away_meanwhile_is_not_given_to_the_list_or_worn(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "revert-seven", settings);
    let started = o.place.changed_copy("revert-seven");
    let standard = keys(&backdrops::all());

    ask(cx, &o, |shell, window, cx| shell.open_scene_card(window, cx));
    let card = o.shell.read_with(cx, |shell, _| shell.scene_card_view()).expect("the card is open");
    cx.update(|cx| card.update(cx, |_, cx| cx.emit(SceneCardEvent::Close)));
    cx.run_until_parked();
    assert_eq!(keys(&backdrops::all_for_card()), standard, "the copy's scene came after the card had gone and is not in the list");
    assert!(!backdrops::is_trial(&format!("{}/night", started.id)));
    assert_eq!(backdrops::preview(), None, "nothing is worn");
    assert_eq!(o.place.text(), settings);
}

#[gpui_kit::test]
fn a_window_that_goes_with_the_card_open_leaves_nothing_tried_or_listed_for_the_windows_that_stay(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "revert-eight", settings);
    let started = o.place.changed_copy("revert-eight");
    let trial = format!("{}/night", started.id);
    let standard = keys(&backdrops::all());

    ask(cx, &o, |shell, window, cx| shell.open_scene_card(window, cx));
    cx.run_until_parked();
    let at = keys(&backdrops::all_for_card()).iter().position(|key| *key == trial).expect("the card lists the scene of the copy that is not on");
    let card = o.shell.read_with(cx, |shell, _| shell.scene_card_view()).expect("the card is open");
    cx.update(|cx| card.update(cx, |card, cx| card.point_at(at, cx)));
    assert_eq!(backdrops::preview(), Some(on_scene(&trial)), "the Threads wear it while the pointer is on it");

    // The window goes, as its red button sends it away, with the card still over it; this test lets go of the shell too, which is all that is left of the window.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.close_window(window, cx))).expect("the window is open");
    cx.run_until_parked();
    let Opened { shell, handle: _, _guard, place } = o;
    let weak = shell.downgrade();
    drop(shell);
    cx.run_until_parked();
    assert!(weak.upgrade().is_none(), "nothing but the window held the shell of it, so its card went with it");
    assert_eq!(backdrops::preview(), None, "what the card tried is not worn on by the windows that stay");
    assert!(!backdrops::is_trial(&trial), "and the scene of a copy that was never turned on is not in their list");
    assert_eq!(keys(&backdrops::all_for_card()), standard);
    drop(place);
}

/// A plugin of Luau code `id` that gives the scenes `scenes`: what `Place::plugin` makes, with the kind that says the code is Luau and the file of code that such a plugin is made of.
fn luau_plugin(place: &Place, id: &str, scenes: &[&str]) -> PathBuf {
    let dir = place.plugin(id, scenes);
    let manifest = dir.join("plugin.toml");
    let text = std::fs::read_to_string(&manifest).expect("the manifest");
    let text = text.replacen("capabilities", "kind = \"luau\"\ncapabilities", 1).replace(BACKGROUNDS_SINCE, LUAU_SINCE);
    std::fs::write(&manifest, text).expect("the manifest of a plugin of code");
    std::fs::write(dir.join("init.luau"), "-- the code of the plugin\n").expect("the code");
    dir
}

#[gpui_kit::test]
fn a_copy_of_luau_code_that_loses_its_code_gives_the_background_back_and_the_original_and_its_settings_stay_as_they_were(cx: &mut TestAppContext) {
    // A copy takes an id that the settings file says nothing of, so the file names the copy only after the copy is made, as the card writes the choice of a scene of it.
    let before = "# my settings\ntheme = \"nord\"\nthread_background = \"off\"\n\n[plugins]\nenabled = [\"revert-nine\"]\n\n[plugin.revert-nine]\nparallax = \"deep\"\n";
    let settings = before.replace("thread_background = \"off\"", "thread_background = \"revert-nine-copy/night\"");
    let mut o = opened(cx, "revert-nine", before);
    let original = luau_plugin(&o.place, "revert-nine", &["dawn"]);
    let started = start::change(&Places::here(), &original, "revert-nine", "Demo", "off").expect("a copy of the code is made");
    o.place.notes.push(started.id.clone());
    assert_eq!(started.id, "revert-nine-copy");
    // The agent gives the copy a scene of its own, which is a change of look and no more; the person chooses it.
    let manifest = started.dir.join("plugin.toml");
    let text = std::fs::read_to_string(&manifest).expect("the manifest of the copy");
    std::fs::write(&manifest, text + NIGHT).expect("the scene is given");
    std::fs::write(started.dir.join("img").join("night.png"), picture_heads::png(160, 100)).expect("a picture");
    std::fs::write(o.place.file(), &settings).expect("the choice is written");
    cx.update(|cx| o.shell.update(cx, |shell, _| shell.config.thread_background = on_scene("revert-nine-copy/night")));
    let (original_before, approvals) = (files_under(&original), approved());
    let said = listen(cx, &o);

    plugins_changed(cx, &o);
    assert_eq!(background(cx, &o), on_scene("revert-nine-copy/night"), "a copy of code that gives its scene keeps the choice");
    assert!(said.borrow().is_empty(), "and nothing is said: {:?}", said.borrow());
    assert_eq!(o.place.text(), settings, "and nothing is written");

    // The agent's change takes the code away: that is no plugin of code any more, and the choice goes back to what stood before the copy was made.
    std::fs::remove_file(started.dir.join("init.luau")).expect("the code goes");
    plugins_changed(cx, &o);
    let text = o.place.text();
    assert!(text.contains("thread_background = \"off\""), "the choice from before the copy comes back: {text}");
    assert!(!text.contains("revert-nine-copy/night"), "{text}");
    for kept in ["# my settings", "theme = \"nord\"", "[plugins]", "enabled = [\"revert-nine\"]", "[plugin.revert-nine]", "parallax = \"deep\""] {
        assert!(text.contains(kept), "`{kept}` is what the person wrote, and the settings of the original are among it: {text}");
    }
    assert_eq!(background(cx, &o), ThreadBackground::Off, "the window wears what the file says");
    assert_eq!(said.borrow().len(), 1, "the person is told once: {:?}", said.borrow());
    assert!(said.borrow()[0].contains("revert-nine-copy"), "and which copy it was: {:?}", said.borrow());
    assert!(o.place.note_of(&started.id).is_some(), "the copy is still a copy and keeps its note");

    // The agent writes the code again: the copy gives its scene again, but the choice was given back and stays given back, and nothing more is said or written.
    std::fs::write(started.dir.join("init.luau"), "-- the code of the plugin\n").expect("the code is written again");
    plugins_changed(cx, &o);
    assert_eq!(background(cx, &o), ThreadBackground::Off, "the person's choice is not taken back to the copy by a reload");
    assert_eq!(said.borrow().len(), 1, "{:?}", said.borrow());
    assert_eq!(o.place.text(), text);
    assert_eq!(files_under(&original), original_before, "the original is as it was");
    assert_eq!(approved(), approvals, "nobody approved anything");
}

/// The approval that the yes of a review writes for a copy, taken away again when this goes: the approvals of a computer are one file that every test of the process shares.
struct Approval(String);

impl Approval {
    fn of(started: &Started) -> Approval {
        let data = Places::here().data_dir;
        std::fs::create_dir_all(data.join("plugins")).expect("the folder of what is kept of plugins");
        let plugin = crate::plugin_host::discover_one(&started.id, &started.dir);
        let mut approvals = ApprovalStore::load(&data);
        approvals.approve(&started.id, plugin.manifest_sha256.as_deref().expect("the manifest has a hash"), "review", 1);
        approvals.save(&data).expect("the approval is kept");
        Approval(started.id.clone())
    }
}

impl Drop for Approval {
    fn drop(&mut self) {
        let data = Places::here().data_dir;
        let mut approvals = ApprovalStore::load(&data);
        approvals.put_back(&self.0, None);
        let _ = approvals.save(&data);
    }
}

/// The card opened and the scene `night` of the changed copy picked in it, as a click does: the key of the scene. What the window does with the pick is what the tests below look at.
fn pick_the_scene_of(cx: &mut TestAppContext, o: &Opened, started: &Started) -> String {
    let trial = format!("{}/night", started.id);
    ask(cx, o, |shell, window, cx| shell.open_scene_card(window, cx));
    cx.run_until_parked();
    let at = keys(&backdrops::all_for_card()).iter().position(|key| *key == trial).expect("the card lists the scene of the copy that is not on");
    let card = o.shell.read_with(cx, |shell, _| shell.scene_card_view()).expect("the card is open");
    cx.update(|cx| card.update(cx, |card, cx| card.choose(at, cx)));
    cx.run_until_parked();
    trial
}

/// The host turns the copy on after the person's yes in the review: the settings name it, it is approved as it stands, and the window is told that the plugins changed. Returns what keeps the approval.
fn host_turns_on(cx: &mut TestAppContext, o: &Opened, started: &Started, settings: &str) -> Approval {
    ask(cx, o, |shell, _, _| shell.note_yes_to_plugin(&PluginDo::Enable(started.id.clone())));
    let approval = Approval::of(started);
    std::fs::write(o.place.file(), format!("{settings}\n[plugins]\nenabled = [\"{}\"]\n", started.id)).expect("the host writes the turn-on");
    cx.update(|cx| o.shell.update(cx, |shell, _| shell.config.plugins.enabled.push(started.id.clone())));
    plugins_changed(cx, o);
    approval
}

#[gpui_kit::test]
fn a_scene_picked_for_a_copy_that_is_not_on_is_chosen_after_the_yes_to_its_review_and_only_then(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "pick-yes", settings);
    let started = o.place.changed_copy("pick-yes");
    let approvals = approved();
    let trial = pick_the_scene_of(cx, &o, &started);

    assert!(o.shell.read_with(cx, |shell, _| shell.scene_card_view()).is_none(), "the card is put away");
    assert_eq!(o.place.text(), settings, "picking a scene of a copy that is not on writes nothing");
    assert_eq!(background(cx, &o), ThreadBackground::Glyphs, "and the background stands as it did");
    assert!(o.shell.read_with(cx, |shell, _| shell.config.plugins.enabled.is_empty()), "the pick turned nothing on");
    assert_eq!(approved(), approvals, "and approved nothing");
    plugins_changed(cx, &o);
    assert_eq!(background(cx, &o), ThreadBackground::Glyphs, "the plugins changing is no answer to the review");

    let _approval = host_turns_on(cx, &o, &started, settings);
    assert_eq!(background(cx, &o), on_scene(&trial), "the scene that was picked is the one that is chosen once the person said yes and the copy is on");
    let text = o.place.text();
    assert!(text.contains(&format!("thread_background = \"{trial}\"")), "and the file says so: {text}");
    assert!(text.contains("[plugins]"), "{text}");
    assert!(o.place.note_of(&started.id).is_some(), "the copy is still a copy and keeps its note, which gives the background back if it fails");

    // The next look finds nothing waiting and writes nothing more.
    plugins_changed(cx, &o);
    assert_eq!(o.place.text(), text);
}

#[gpui_kit::test]
fn a_scene_picked_for_a_copy_is_not_chosen_when_the_review_is_left_and_the_copy_stays_off(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "pick-left", settings);
    let started = o.place.changed_copy("pick-left");
    let approvals = approved();
    let before = files_under(&o.place.plugins());
    let _trial = pick_the_scene_of(cx, &o, &started);

    // The review is left: no yes comes, and the window is told of plugin changes now and then.
    for _ in 0..3 {
        plugins_changed(cx, &o);
    }
    assert_eq!(background(cx, &o), ThreadBackground::Glyphs, "nothing was chosen");
    assert_eq!(o.place.text(), settings, "nothing was written");
    assert!(o.shell.read_with(cx, |shell, _| shell.config.plugins.enabled.is_empty()), "the changed copy was not turned on");
    assert_eq!(approved(), approvals, "nor approved");
    assert_eq!(files_under(&o.place.plugins()), before, "and its folder is as the agent left it");
}

#[gpui_kit::test]
fn a_background_that_the_person_chose_while_the_review_stood_open_is_not_written_over_by_the_pick(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "pick-manual", settings);
    let started = o.place.changed_copy("pick-manual");
    let trial = pick_the_scene_of(cx, &o, &started);

    // Another choice is made while the review stands open (here by the setting that the window wears), and then the yes comes.
    cx.update(|cx| o.shell.update(cx, |shell, _| shell.config.thread_background = ThreadBackground::Off));
    let _approval = host_turns_on(cx, &o, &started, settings);
    assert_eq!(background(cx, &o), ThreadBackground::Off, "the person's choice stands");
    assert!(!o.place.text().contains(&trial), "and the pick is not written: {}", o.place.text());

    // The pick was let go of: a later look does not write it either.
    plugins_changed(cx, &o);
    assert_eq!(background(cx, &o), ThreadBackground::Off);
    assert!(!o.place.text().contains(&trial), "{}", o.place.text());
}

#[gpui_kit::test]
fn a_scene_chosen_after_its_review_whose_copy_then_breaks_gives_back_the_background_that_stood_before_the_copy(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "pick-back", settings);
    let started = o.place.changed_copy("pick-back");
    let trial = pick_the_scene_of(cx, &o, &started);
    let _approval = host_turns_on(cx, &o, &started, settings);
    assert_eq!(background(cx, &o), on_scene(&trial), "the pick is chosen after the yes");
    let said = listen(cx, &o);

    // The agent's next change leaves the copy without a manifest that reads: the choice goes back to what stood before the copy was made, as the note of the copy says, and the person is told once.
    std::fs::write(started.dir.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    plugins_changed(cx, &o);
    assert_eq!(background(cx, &o), ThreadBackground::Glyphs, "the background from before is back");
    let text = o.place.text();
    assert!(text.contains("thread_background = \"glyphs\""), "{text}");
    assert!(!text.contains(&trial), "{text}");
    assert!(text.contains("enabled = [\"pick-back-copy\"]"), "what else the file says stays: {text}");
    assert_eq!(said.borrow().len(), 1, "the person is told once: {:?}", said.borrow());
    assert!(said.borrow()[0].contains("pick-back-copy"), "{:?}", said.borrow());
}

#[gpui_kit::test]
fn a_scene_picked_for_a_copy_is_chosen_too_when_the_file_that_turns_the_copy_on_reaches_the_window_before_the_list_of_plugins(cx: &mut TestAppContext) {
    let settings = "thread_background = \"glyphs\"\n";
    let mut o = opened(cx, "pick-file", settings);
    let started = o.place.changed_copy("pick-file");
    let trial = pick_the_scene_of(cx, &o, &started);
    ask(cx, &o, |shell, _, _| shell.note_yes_to_plugin(&PluginDo::Enable(started.id.clone())));
    let _approval = Approval::of(&started);
    let on = format!("{settings}\n[plugins]\nenabled = [\"{}\"]\n", started.id);
    std::fs::write(o.place.file(), &on).expect("the host writes the turn-on");
    assert_eq!(background(cx, &o), ThreadBackground::Glyphs, "nothing is chosen before the window has read the file");

    // The window reads the file that the host wrote, and the list of plugins has not told it anything yet.
    let read = Config::parse(&on).expect("the settings read");
    ask(cx, &o, |shell, window, cx| shell.apply_config(read, window, cx));
    cx.run_until_parked();
    assert_eq!(background(cx, &o), on_scene(&trial), "the scene that was picked is chosen once the file gives it");
    assert!(o.place.text().contains(&format!("thread_background = \"{trial}\"")), "and the file says so: {}", o.place.text());
}
