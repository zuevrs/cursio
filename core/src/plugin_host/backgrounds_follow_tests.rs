//! What a plugin that gives scenes may declare for `parallax` in its `[[settings]]` (b2700): how far the layers follow the pointer is a choice among the four steps of the window (`plugin_scenes::Follow`),
//! and the window reads it itself, from the manifest and the person's file, so a plugin with no `run` may have it and no other setting. Nothing here starts a program.

use super::*;
use crate::plugin_scenes::{Follow, FollowSetting};

const DAWN: &str = "[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\nparallax = { x = 12, y = 6 }\n\n[[backgrounds.layers]]\npicture = \"sky.png\"\ndepth = 0\n\n[[backgrounds.layers]]\npicture = \"trees.png\"\ndepth = 2\n";

/// The setting as a plugin writes it for the four steps, `normal` the one it begins as.
const STEPS: &str = "[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"off\", \"subtle\", \"normal\", \"deep\"]\ndefault = \"normal\"\n";

fn engines() -> String {
    format!("[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n")
}

/// A manifest with no program that gives the scene `DAWN`, then `extra`.
fn data_only(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{}{DAWN}{extra}", engines())
}

/// The same with a program.
fn with_run(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{}{DAWN}{extra}", engines())
}

fn parsed(raw: &str) -> PluginManifest {
    parse_manifest(raw, "demo").unwrap_or_else(|why| panic!("{raw:?}: {why}"))
}

fn refused(raw: &str) -> String {
    parse_manifest(raw, "demo").expect_err(raw)
}

/// The line of the setting's key in `raw`, the one a refusal names.
fn line_of_key(raw: &str) -> usize {
    raw.lines().position(|line| line == "key = \"parallax\"").expect("the setting is in the manifest") + 1
}

#[test]
fn a_plugin_with_no_run_may_declare_how_far_the_layers_follow_and_no_other_setting() {
    let manifest = parsed(&data_only(STEPS));
    assert!(manifest.is_data_only() && manifest.settings.len() == 1, "no program, and one setting that the window answers itself");
    let setting = FollowSetting::of(&manifest.settings[0]).expect("a choice of steps the window knows");
    assert_eq!((setting.steps, setting.begins_as), (Follow::ALL.to_vec(), Follow::Normal));
    // Another setting would need a program to answer it, and is refused as it always was, with `parallax` beside it or not.
    let team = "[[settings]]\nkey = \"team\"\nkind = \"text\"\ntitle = \"Team\"\ndefault = \"ENG\"\n";
    for extra in [team.to_string(), format!("{STEPS}{team}")] {
        let said = refused(&data_only(&extra));
        assert!(said.contains("a plugin with no `run` is data only, and `settings` would need a program to answer them"), "{said}");
        assert!(parse_manifest(&with_run(&extra), "demo").is_ok(), "the same file with a program is read");
    }
}

#[test]
fn the_setting_of_a_plugin_that_gives_scenes_is_a_choice_of_some_of_the_four_steps_each_once() {
    // Not a choice: a text would be a setting that nothing answers.
    let text = STEPS.replace("kind = \"choice\"", "kind = \"text\"").replace("choices = [\"off\", \"subtle\", \"normal\", \"deep\"]\n", "");
    let raw = with_run(&text);
    let said = refused(&raw);
    assert!(said.starts_with(&format!("line {}:", line_of_key(&raw))) && said.contains("`parallax`") && said.contains("kind = \"choice\""), "{said}");
    // A word that is no step.
    let raw = with_run(&STEPS.replace("\"subtle\"", "\"sideways\""));
    let said = refused(&raw);
    assert!(said.starts_with(&format!("line {}:", line_of_key(&raw))) && said.contains("`sideways`") && said.contains("off, subtle, normal, deep"), "{said}");
    // A step twice.
    let raw = with_run(&STEPS.replace("\"subtle\"", "\"off\""));
    let said = refused(&raw);
    assert!(said.starts_with(&format!("line {}:", line_of_key(&raw))) && said.contains("`off`") && said.contains("once"), "{said}");
    // Some of the steps is a plugin that offers fewer: its own order, and it begins where its default says.
    let two = STEPS.replace("[\"off\", \"subtle\", \"normal\", \"deep\"]", "[\"deep\", \"off\"]").replace("default = \"normal\"", "default = \"deep\"");
    let setting = FollowSetting::of(&parsed(&data_only(&two)).settings[0]).expect("two steps");
    assert_eq!((setting.steps, setting.begins_as), (vec![Follow::Deep, Follow::Off], Follow::Deep));
}

#[test]
fn a_plugin_that_gives_no_scene_has_a_setting_called_parallax_like_any_other() {
    let raw = "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n[[settings]]\nkey = \"parallax\"\nkind = \"text\"\ntitle = \"Parallax\"\ndefault = \"x\"\n";
    let manifest = parsed(raw);
    assert!(FollowSetting::of(&manifest.settings[0]).is_none(), "a text is no choice of steps, and without a scene nothing reads it");
}
