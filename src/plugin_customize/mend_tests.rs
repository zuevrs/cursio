//! What the choice of a background becomes when the copy that it points at stops giving the scene: the choice from before, and only then.

use super::choice::mend;
use super::record::Session;
use super::start::change;
use super::support::{Home, Kind, home, plugin};
use crate::config::ThreadBackground;
use std::fs;
use std::path::PathBuf;

struct Chosen {
    home: Home,
    copy: PathBuf,
    session: Session,
}

fn chosen(name: &str) -> Chosen {
    let home = home(name);
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &[("dawn", "img/dawn.png"), ("dusk", "img/dusk.png")]);
    let started = change(&home.places, &original, "demo", "Demo", "off").expect("a copy is made");
    let session = super::record::load(&home.places.data_dir, &started.id).expect("the note");
    Chosen { home, copy: started.dir, session }
}

fn on_copy(scene: &str) -> ThreadBackground {
    ThreadBackground::Scene(format!("demo-copy/{scene}"))
}

impl Chosen {
    fn mend(&self, now: &ThreadBackground) -> Option<ThreadBackground> {
        mend(&self.home.places, &self.session, now)
    }
}

#[test]
fn a_copy_that_still_gives_the_scene_leaves_the_choice_alone() {
    let chosen = chosen("mend-good");
    assert_eq!(chosen.mend(&on_copy("dawn")), None);
}

#[test]
fn a_choice_that_is_not_on_the_copy_is_never_changed() {
    let chosen = chosen("mend-elsewhere");
    fs::write(chosen.copy.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    for now in [ThreadBackground::Glyphs, ThreadBackground::Off, ThreadBackground::Scene("demo/dawn".to_string()), ThreadBackground::Scene("other/dawn".to_string())] {
        assert_eq!(chosen.mend(&now), None, "{now:?} is the person's, and the copy has nothing to do with it");
    }
}

#[test]
fn a_manifest_that_does_not_read_a_scene_that_is_gone_a_picture_that_is_gone_and_a_copy_that_is_gone_give_the_choice_from_before() {
    let before = ThreadBackground::Off;

    let garbled = chosen("mend-garbled");
    fs::write(garbled.copy.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    assert_eq!(garbled.mend(&on_copy("dawn")), Some(before.clone()));

    let scene_gone = chosen("mend-scene");
    let file = scene_gone.copy.join("plugin.toml");
    let text = fs::read_to_string(&file).expect("the manifest");
    let at = text.find("[[backgrounds]]").expect("the first scene");
    let next = text[at + 1..].find("[[backgrounds]]").map(|place| place + at + 1).expect("the second scene");
    fs::write(&file, format!("{}{}", &text[..at], &text[next..])).expect("the first scene is taken out");
    assert_eq!(scene_gone.mend(&on_copy("dawn")), Some(before.clone()), "the scene that was chosen is not there");
    assert_eq!(scene_gone.mend(&on_copy("dusk")), None, "the one that is there is");

    let picture_gone = chosen("mend-picture");
    fs::remove_file(picture_gone.copy.join("img").join("dawn.png")).expect("the picture goes");
    assert_eq!(picture_gone.mend(&on_copy("dawn")), Some(before.clone()), "a scene whose picture is gone cannot be drawn");

    let copy_gone = chosen("mend-gone");
    fs::remove_dir_all(&copy_gone.copy).expect("the copy goes");
    assert_eq!(copy_gone.mend(&on_copy("dawn")), Some(before));
}
