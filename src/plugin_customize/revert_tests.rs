//! A copy that is looked at and left, and a copy that cannot be read: what the person's files hold afterwards, what is shown while a read fails, and that the next read that works shows it again.
//! The plugins are folders of words and pictures in a place of the test's own; nothing of any plugin runs and nothing goes over a wire.

use super::choice::mend;
use super::record::{self, Session};
use super::start::change;
use super::support::{Home, Kind, home, plugin, snapshot};
use super::trial::read;
use crate::config::ThreadBackground;
use crate::plugin_host::ApprovalStore;
use crate::testkit::picture_heads;
use std::fs;
use std::path::PathBuf;

const NIGHT: &str = "\n[[backgrounds]]\nid = \"night\"\nname = \"Night\"\n[[backgrounds.layers]]\npicture = \"img/night.png\"\ndepth = 0\n";

struct Tried {
    home: Home,
    original: PathBuf,
    copy: PathBuf,
    session: Session,
}

/// A copy that was made as the window makes one, with the Thread's background `glyphs` in its note, and that an agent has given a scene `night`.
fn tried(name: &str) -> Tried {
    let home = home(name);
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &[("dawn", "img/dawn.png")]);
    let started = change(&home.places, &original, "demo", "Demo", "glyphs").expect("a copy is made");
    let manifest = started.dir.join("plugin.toml");
    let text = fs::read_to_string(&manifest).expect("the manifest");
    fs::write(&manifest, text + NIGHT).expect("the scene is given");
    fs::write(started.dir.join("img").join("night.png"), picture_heads::png(160, 100)).expect("a picture");
    let session = record::load(&home.places.data_dir, &started.id).expect("the note");
    Tried { home, original, copy: started.dir, session }
}

impl Tried {
    /// The keys of the scenes that the card would list for the copy now.
    fn shown(&self) -> Vec<String> {
        read(&self.home.places, &[]).into_iter().map(|scene| format!("{}/{}", scene.plugin, scene.id)).collect()
    }

    fn night(&self) -> String {
        format!("{}/night", self.session.copy)
    }

    /// What the choice of the scene `key` becomes now.
    fn mend(&self, key: &str) -> Option<ThreadBackground> {
        mend(&self.home.places, &self.session, &ThreadBackground::Scene(key.to_string()))
    }
}

/// What puts a broken copy right again. It does that when it is dropped too, so that a test that fails with a folder shut does not leave it shut.
struct Mend(Option<Box<dyn FnOnce()>>);

impl Mend {
    fn now(mut self) {
        if let Some(put_right) = self.0.take() {
            put_right();
        }
    }
}

impl Drop for Mend {
    fn drop(&mut self) {
        if let Some(put_right) = self.0.take() {
            put_right();
        }
    }
}

/// Takes the right to read `path` away, and gives `mode` back when it is put right. None where this process reads a shut file all the same (a superuser does), and on a computer with no modes.
#[cfg(unix)]
fn shut(path: PathBuf, mode: u32) -> Option<Mend> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).expect("the path is shut");
    let put_right = Mend(Some(Box::new({
        let path = path.clone();
        move || fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("the path is open again")
    })));
    let reads = if path.is_dir() { fs::read_dir(&path).is_ok() } else { fs::read(&path).is_ok() };
    (!reads).then_some(put_right)
}

#[cfg(not(unix))]
fn shut(_: PathBuf, _: u32) -> Option<Mend> {
    None
}

/// A way that a copy cannot be read, as a person's computer makes one: an agent in the middle of writing its manifest, a picture that was taken away, the copy's folder taken away, a file or a folder that the
/// computer will not let be read.
#[derive(Clone, Copy, Debug)]
enum Fault {
    Torn,
    PictureGone,
    CopyGone,
    ManifestShut,
    FolderShut,
}

impl Fault {
    /// Breaks the copy and says how to put it right; none where this computer cannot show the fault.
    fn on(self, tried: &Tried) -> Option<Mend> {
        let manifest = tried.copy.join("plugin.toml");
        match self {
            Fault::Torn => {
                let text = fs::read_to_string(&manifest).expect("the manifest");
                let cut = text.find("picture = \"").expect("a picture") + "picture = \"img/da".len();
                fs::write(&manifest, &text[..cut]).expect("the manifest is cut in the middle of a word");
                Some(Mend(Some(Box::new(move || fs::write(&manifest, text).expect("the manifest is whole again")))))
            }
            Fault::PictureGone => {
                let file = tried.copy.join("img").join("night.png");
                let bytes = fs::read(&file).expect("the picture");
                fs::remove_file(&file).expect("the picture goes");
                Some(Mend(Some(Box::new(move || fs::write(&file, bytes).expect("the picture is back")))))
            }
            Fault::CopyGone => {
                let aside = tried.home.root().join("aside");
                fs::rename(&tried.copy, &aside).expect("the copy is taken away");
                let copy = tried.copy.clone();
                Some(Mend(Some(Box::new(move || fs::rename(&aside, &copy).expect("the copy is back")))))
            }
            Fault::ManifestShut => shut(manifest, 0o644),
            Fault::FolderShut => shut(tried.home.places.plugins_dir.clone(), 0o755),
        }
    }
}

#[test]
fn looking_at_a_copy_and_leaving_it_writes_no_file_and_grants_nothing() {
    let tried = tried("revert-look");
    let config = tried.home.root().join("config.toml");
    fs::write(&config, "thread_background = \"demo/dawn\"\n\n[plugins]\nenabled = [\"demo\"]\n").expect("the settings file");
    let (plugins, data, settings) = (snapshot(&tried.home.places.plugins_dir), snapshot(&tried.home.places.data_dir), fs::read(&config).expect("the settings"));

    assert_eq!(tried.shown(), [tried.night()], "the scene that the agent gave is there to be looked at");
    assert_eq!(tried.mend(&tried.night()), None, "a copy that reads has nothing taken back from a choice of its scene");
    assert_eq!(tried.mend("demo/dawn"), None, "and the original's scene is not the copy's to take back");

    assert_eq!(snapshot(&tried.home.places.plugins_dir), plugins, "no file of any plugin was written, the original's or the copy's");
    assert_eq!(snapshot(&tried.home.places.data_dir), data, "nor was a note, an approval or a stored word");
    assert_eq!(fs::read(&config).expect("the settings"), settings, "nor the settings file");
    assert!(ApprovalStore::load(&tried.home.places.data_dir).plugins.is_empty(), "and nothing was approved");
}

#[test]
fn a_copy_that_cannot_be_read_shows_nothing_gives_the_choice_back_and_is_shown_again_by_the_next_read_that_works() {
    for fault in [Fault::Torn, Fault::PictureGone, Fault::CopyGone, Fault::ManifestShut, Fault::FolderShut] {
        let tried = tried("revert-fault");
        let original = snapshot(&tried.original);
        assert_eq!(tried.shown(), [tried.night()], "{fault:?}: a copy that reads shows its scene");
        assert_eq!(tried.mend(&tried.night()), None, "{fault:?}: and keeps a choice of it");

        let Some(broken) = fault.on(&tried) else { continue };
        assert!(tried.shown().is_empty(), "{fault:?}: nothing of a copy that cannot be read is shown");
        assert_eq!(tried.mend(&tried.night()), Some(ThreadBackground::Glyphs), "{fault:?}: a choice of it goes back to what the note says it was before the copy");
        assert_eq!(tried.mend("demo/dawn"), None, "{fault:?}: and a choice of the original is not touched");

        broken.now();
        assert_eq!(tried.shown(), [tried.night()], "{fault:?}: the next read that works shows it again");
        assert_eq!(tried.mend(&tried.night()), None, "{fault:?}: and a choice of it stands");
        assert_eq!(snapshot(&tried.original), original, "{fault:?}: the original was not touched by any of it");
    }
}
