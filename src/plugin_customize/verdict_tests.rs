//! What a copy comes to against the plugin that it was made from: nothing changed, only the look, code or access, or no plugin; and that looking at it starts nothing.

use super::copy::make;
use super::support::{Home, Kind, home, plugin};
use super::verdict::{Because, Verdict, judge};
use crate::testkit::picture_heads;
use std::fs;
use std::path::PathBuf;

const CODE: &str = "-- a demo\nfunction ground_for(project) return { scene = \"dawn\" } end\n";

/// A plugin and a copy of it, as an agent finds the copy before it has changed anything.
struct Pair {
    _home: Home,
    original: PathBuf,
    copy_id: String,
    copy: PathBuf,
}

fn pair(name: &str, kind: Kind) -> Pair {
    let home = home(name);
    let original = plugin(&home.places.plugins_dir, "demo", kind, &[("dawn", "img/dawn.png"), ("dusk", "img/dusk.png")]);
    let copied = make(&original, "demo", &home.places).expect("a copy is made");
    Pair { copy_id: copied.id, copy: copied.dir, original, _home: home }
}

impl Pair {
    fn judge(&self) -> Verdict {
        judge(Some(("demo", &self.original)), &self.copy_id, &self.copy)
    }

    /// What an agent does to the copy's manifest.
    fn edit(&self, change: impl FnOnce(String) -> String) {
        let file = self.copy.join("plugin.toml");
        let text = fs::read_to_string(&file).expect("the manifest");
        fs::write(&file, change(text)).expect("the manifest is written");
    }
}

fn kinds() -> [Kind; 2] {
    [Kind::Luau(CODE), Kind::Scenes]
}

const NIGHT: &str = "\n[[backgrounds]]\nid = \"night\"\nname = \"Night\"\n[[backgrounds.layers]]\npicture = \"img/night.png\"\ndepth = 0\n";

#[test]
fn a_copy_that_nobody_has_changed_is_the_same_as_its_original() {
    for kind in kinds() {
        let pair = pair("verdict-same", kind);
        assert_eq!(pair.judge(), Verdict::Same);
        assert!(!pair.judge().offers_preview());
    }
}

#[test]
fn a_new_scene_or_another_picture_is_a_change_of_look_that_the_window_may_show_before_anything_is_on() {
    for kind in kinds() {
        let added = pair("verdict-new-scene", kind);
        added.edit(|text| text + NIGHT);
        fs::write(added.copy.join("img").join("night.png"), picture_heads::png(160, 100)).expect("a picture");
        assert_eq!(added.judge(), Verdict::Visual { scenes: vec!["night".to_string()] });
        assert!(added.judge().offers_preview());
    }
    let painted = pair("verdict-new-picture", Kind::Scenes);
    fs::write(painted.copy.join("img").join("dawn.png"), picture_heads::png(160, 101)).expect("another picture");
    assert_eq!(painted.judge(), Verdict::Visual { scenes: vec!["dawn".to_string()] }, "the manifest is the same and the scene looks otherwise");
}

#[test]
fn a_change_of_words_alone_is_a_change_of_look_with_nothing_to_show_and_so_is_a_scene_taken_away() {
    let worded = pair("verdict-words", Kind::Scenes);
    worded.edit(|text| text.replace("A demo", "Another demo"));
    assert_eq!(worded.judge(), Verdict::Visual { scenes: Vec::new() });
    assert!(!worded.judge().offers_preview(), "there is no scene to put beside the other");
    let cut = pair("verdict-scene-gone", Kind::Scenes);
    cut.edit(|text| text.split("\n[[backgrounds]]\nid = \"dusk\"").next().expect("the part before").to_string());
    assert_eq!(cut.judge(), Verdict::Visual { scenes: Vec::new() });
}

#[test]
fn a_change_of_the_code_waits_for_the_review_and_the_code_is_not_loaded_to_judge_it() {
    let pair = pair("verdict-code", Kind::Luau(CODE));
    // Not even Luau: a file that does not parse would be a fault of the code if the code were read, and it is only a change.
    fs::write(pair.copy.join("init.luau"), "this is not ((( luau").expect("the code is written");
    assert_eq!(pair.judge(), Verdict::Review(vec![Because::Code]));
    assert!(!pair.judge().offers_preview());
}

#[cfg(unix)]
#[test]
fn a_program_that_a_copy_names_is_never_started_to_judge_it() {
    let pair = pair("verdict-program", Kind::Scenes);
    pair.edit(|text| text.replace("capabilities = [\"places\"]\n", "capabilities = [\"places\"]\nrun = [\"sh\", \"marker.sh\"]\n"));
    fs::write(pair.copy.join("marker.sh"), "touch ran.txt\n").expect("a program");
    let verdict = pair.judge();
    match &verdict {
        Verdict::Review(because) => assert!(because.contains(&Because::Code) && because.contains(&Because::Declares), "{because:?}"),
        other => panic!("a program that the original did not have waits for the review: {other:?}"),
    }
    assert!(!pair.copy.join("ran.txt").exists(), "nothing was started");
    assert!(!pair.copy.join("marker.sh.ran").exists());
}

#[test]
fn access_that_the_original_did_not_ask_for_is_named_and_what_a_plugin_puts_in_the_window_waits() {
    let wider = pair("verdict-access", Kind::Scenes);
    wider.edit(|text| text.replace("capabilities = [\"places\"]", "capabilities = [\"places\", \"panes.read\"]"));
    assert_eq!(wider.judge(), Verdict::Review(vec![Because::Access(vec!["panes.read".to_string()])]));
    let declared = pair("verdict-declares", Kind::Scenes);
    declared.edit(|text| text + "\n[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"off\", \"normal\"]\ndefault = \"normal\"\n");
    assert_eq!(declared.judge(), Verdict::Review(vec![Because::Declares]));
}

#[test]
fn a_copy_that_is_no_plugin_as_it_stands_is_broken_in_words_and_is_never_a_change_of_look() {
    // The word that a scene needs is taken away: no scene is read.
    let without = pair("verdict-no-places", Kind::Scenes);
    without.edit(|text| text.replace("capabilities = [\"places\"]", "capabilities = []"));
    match without.judge() {
        Verdict::Broken(why) => assert!(why.iter().any(|line| line.contains("dawn")), "the scene is named: {why:?}"),
        other => panic!("{other:?}"),
    }
    // A manifest that does not read.
    let garbled = pair("verdict-garbled", Kind::Scenes);
    garbled.edit(|text| text + "\nid = [unclosed\n");
    assert!(matches!(garbled.judge(), Verdict::Broken(why) if !why.is_empty()));
    // A picture that is not there.
    let missing = pair("verdict-missing", Kind::Scenes);
    fs::remove_file(missing.copy.join("img").join("dusk.png")).expect("a picture is taken away");
    match missing.judge() {
        Verdict::Broken(why) => assert!(why.iter().any(|line| line.contains("dusk")), "{why:?}"),
        other => panic!("{other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_out_of_the_copy_makes_it_broken() {
    let pair = pair("verdict-link", Kind::Scenes);
    let outside = pair.copy.parent().expect("a folder").join("outside.txt");
    fs::write(&outside, "elsewhere").expect("a file outside");
    std::os::unix::fs::symlink(&outside, pair.copy.join("way-out")).expect("a link out");
    assert!(matches!(pair.judge(), Verdict::Broken(_)));
}

#[test]
fn with_no_original_to_set_it_against_a_good_copy_waits_for_the_review() {
    let pair = pair("verdict-no-original", Kind::Scenes);
    assert_eq!(judge(None, &pair.copy_id, &pair.copy), Verdict::Review(vec![Because::NoOriginal]));
    fs::remove_file(pair.original.join("plugin.toml")).expect("the original's manifest is taken away");
    assert_eq!(pair.judge(), Verdict::Review(vec![Because::NoOriginal]), "an original that does not read is as good as none");
}

/// A plugin that only draws files (`[[file_viewers]]`), called `demo`, and a copy of it, as an agent finds the copy before it has changed anything.
fn viewer_pair(name: &str) -> Pair {
    let home = home(name);
    let original = home.places.plugins_dir.join("demo");
    fs::create_dir_all(&original).expect("the plugin's folder");
    let manifest = format!(
        "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\ncapabilities = [\"file_viewers\"]\n\n[engines]\ncursio = \"{}\"\n\n[[file_viewers]]\nid = \"table\"\ntitle = \"Table\"\nextensions = [\"csv\"]\n",
        crate::plugin_proto::FILE_VIEWERS_SINCE
    );
    fs::write(original.join("plugin.toml"), manifest).expect("the manifest");
    fs::write(original.join("init.luau"), "function view_table(input) return ui.text(input.file.name) end\n").expect("the code");
    let copied = make(&original, "demo", &home.places).expect("a copy is made");
    Pair { copy_id: copied.id, copy: copied.dir, original, _home: home }
}

#[test]
fn a_copy_that_draws_files_waits_for_the_review_when_the_files_it_is_given_or_its_code_change() {
    let untouched = viewer_pair("verdict-viewer-same");
    assert_eq!(untouched.judge(), Verdict::Same);
    let wider = viewer_pair("verdict-viewer-wider");
    wider.edit(|text| text.replace("extensions = [\"csv\"]", "extensions = [\"csv\", \"log\"]"));
    assert_eq!(wider.judge(), Verdict::Review(vec![Because::Declares]), "more kinds of file would be handed to the code");
    assert!(!wider.judge().offers_preview(), "and a viewer has no scene to put beside the other before the review");
    let recoded = viewer_pair("verdict-viewer-code");
    fs::write(recoded.copy.join("init.luau"), "function view_table(input) return ui.text(input.file.text) end\n").expect("the code is written");
    assert_eq!(recoded.judge(), Verdict::Review(vec![Because::Code]));
}
