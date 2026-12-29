//! What the choice of a background becomes when the copy that it points at stops giving the scene: the choice from before, and only then.

use super::choice::{mend, settle};
use super::record::{self, Session};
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

/// Two copies made one after the other: `demo-copy` of `demo` while the person had no scene, and `demo-copy-copy` of that copy while the choice was its scene `dawn`.
struct Pair {
    home: Home,
    first: PathBuf,
    second: PathBuf,
}

fn pair(name: &str) -> Pair {
    let home = home(name);
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &[("dawn", "img/dawn.png"), ("dusk", "img/dusk.png")]);
    let first = change(&home.places, &original, "demo", "Demo", "off").expect("the first copy is made");
    let second = change(&home.places, &first.dir, &first.id, "Demo", "demo-copy/dawn").expect("the second copy is made");
    assert_eq!((first.id.as_str(), second.id.as_str()), ("demo-copy", "demo-copy-copy"));
    Pair { home, first: first.dir, second: second.dir }
}

impl Pair {
    fn settle(&self, now: &ThreadBackground) -> Option<(ThreadBackground, Vec<String>)> {
        settle(&self.home.places, &record::all(&self.home.places.data_dir), now)
    }
}

fn on_second(scene: &str) -> ThreadBackground {
    ThreadBackground::Scene(format!("demo-copy-copy/{scene}"))
}

#[test]
fn a_choice_that_goes_back_to_a_scene_of_another_copy_goes_back_again_where_that_copy_is_no_good_either() {
    let pair = pair("settle-chain");
    let (first, second) = ("demo-copy".to_string(), "demo-copy-copy".to_string());
    assert_eq!(pair.settle(&on_second("dawn")), None, "both copies give their scenes");
    assert_eq!(pair.settle(&on_copy("dawn")), None);

    fs::write(pair.second.join("plugin.toml"), "id = \n").expect("a manifest that does not read");
    assert_eq!(pair.settle(&on_second("dawn")), Some((on_copy("dawn"), vec![second.clone()])), "the first copy is good, and that is where the choice stops");
    assert_eq!(pair.settle(&on_copy("dawn")), None, "a choice on the first copy has nothing to do with the second");

    fs::remove_dir_all(&pair.first).expect("the first copy goes");
    assert_eq!(
        pair.settle(&on_second("dawn")),
        Some((ThreadBackground::Off, vec![second, first.clone()])),
        "the scene that the choice went back to is gone as well: it goes back again, to what the person had before either copy"
    );
    assert_eq!(pair.settle(&on_copy("dawn")), Some((ThreadBackground::Off, vec![first])));
    assert_eq!(pair.settle(&ThreadBackground::Glyphs), None, "a choice that is no scene of a copy is the person's");
}

#[test]
fn notes_that_lead_round_to_the_choice_that_began_it_write_nothing() {
    // Each note names the other copy's scene, as notes of ids that were made again might, and neither copy is there: no choice is better than the one that stands.
    let home = home("settle-round");
    let note = |copy: &str, background: &str| Session { copy: copy.to_string(), from: "demo".to_string(), background: background.to_string(), made: 1 };
    let sessions = [note("demo-copy", "demo-copy-copy/dawn"), note("demo-copy-copy", "demo-copy/dawn")];
    assert_eq!(settle(&home.places, &sessions, &on_copy("dawn")), None);
    assert_eq!(settle(&home.places, &sessions, &on_second("dawn")), None);
}
