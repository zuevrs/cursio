//! The scenes of a copy that the card shows beside the original's before the copy is on: only a change of look by data, only for a copy that is off, and nothing of what is broken, gone or code.

use super::start::change;
use super::support::{Home, Kind, home, plugin};
use super::trial::read;
use crate::testkit::picture_heads;
use std::fs;
use std::path::PathBuf;

const NIGHT: &str = "\n[[backgrounds]]\nid = \"night\"\nname = \"Night\"\n[[backgrounds.layers]]\npicture = \"img/night.png\"\ndepth = 0\n";

struct Tried {
    home: Home,
    original: PathBuf,
    copy: PathBuf,
}

fn tried(name: &str, kind: Kind) -> Tried {
    let home = home(name);
    let original = plugin(&home.places.plugins_dir, "demo", kind, &[("dawn", "img/dawn.png")]);
    let started = change(&home.places, &original, "demo", "Demo", "glyphs").expect("a copy is made");
    Tried { copy: started.dir, original, home }
}

impl Tried {
    fn add_night(&self) {
        let file = self.copy.join("plugin.toml");
        let text = fs::read_to_string(&file).expect("the manifest");
        fs::write(&file, text + NIGHT).expect("the manifest is written");
        fs::write(self.copy.join("img").join("night.png"), picture_heads::png(160, 100)).expect("a picture");
    }

    fn shown(&self, turned_on: &[String]) -> Vec<(String, String)> {
        read(&self.home.places, turned_on).into_iter().map(|scene| (scene.plugin, scene.id)).collect()
    }
}

#[test]
fn a_new_scene_of_a_copy_that_is_off_is_shown_and_a_copy_that_has_not_changed_shows_nothing() {
    for kind in [Kind::Luau("-- code\n"), Kind::Scenes] {
        let tried = tried("trial-new-scene", kind);
        assert!(tried.shown(&[]).is_empty(), "nothing has changed");
        tried.add_night();
        assert_eq!(tried.shown(&[]), [("demo-copy".to_string(), "night".to_string())], "only the scene that is new");
    }
}

#[test]
fn a_copy_that_is_turned_on_has_its_scenes_in_the_list_already_and_none_are_shown_twice() {
    let tried = tried("trial-on", Kind::Scenes);
    tried.add_night();
    assert!(tried.shown(&["demo-copy".to_string()]).is_empty());
}

#[test]
fn a_change_of_code_or_access_a_broken_copy_and_a_gone_original_or_copy_show_nothing() {
    let tried_code = tried("trial-code", Kind::Luau("-- code\n"));
    tried_code.add_night();
    fs::write(tried_code.copy.join("init.luau"), "-- other code\nprint(1)\n").expect("the code");
    assert!(tried_code.shown(&[]).is_empty(), "code is looked at by the review and by nothing before");

    let broken = tried("trial-broken", Kind::Scenes);
    broken.add_night();
    fs::write(broken.copy.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    assert!(broken.shown(&[]).is_empty(), "no plugin, no scene");

    let no_original = tried("trial-no-original", Kind::Scenes);
    no_original.add_night();
    fs::remove_dir_all(&no_original.original).expect("the original goes");
    assert!(no_original.shown(&[]).is_empty(), "there is nothing to set it against");

    let no_copy = tried("trial-no-copy", Kind::Scenes);
    fs::remove_dir_all(&no_copy.copy).expect("the copy goes");
    assert!(no_copy.shown(&[]).is_empty(), "a note of a copy that is gone shows nothing");
}
