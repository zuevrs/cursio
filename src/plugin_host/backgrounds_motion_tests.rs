//! What a plugin that gives scenes may say of how its layers move and of the choices that the window answers for it besides `parallax`: `motion`, `effect`, `effect_strength` and `effect_characters`. A layer
//! has an opacity at rest and a table of keys (`plugin_proto::LayerMotion`), read from the manifest and held to its limits when the plugin is turned on, in the words of the other tables. Nothing here starts a
//! program: a scene's motion is data, and the window works it out.

use super::*;
use crate::plugin_scenes::steps::{Density, Effect, Offer, Pace, Step, Strength};

fn engines() -> String {
    format!("[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n")
}

/// A scene of two layers, the second with `extra` written after its depth.
fn scene(extra: &str) -> String {
    format!(
        "[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\nparallax = {{ x = 12, y = 6 }}\n\n[[backgrounds.layers]]\npicture = \"sky.png\"\ndepth = 0\n\n[[backgrounds.layers]]\npicture = \"cloud.png\"\ndepth = 1\n{extra}"
    )
}

/// A manifest with no program that gives `scene`, then `more`.
fn data_only(scene: &str, more: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{}{scene}{more}", engines())
}

fn parsed(raw: &str) -> PluginManifest {
    parse_manifest(raw, "demo").unwrap_or_else(|why| panic!("{raw:?}: {why}"))
}

fn refused(raw: &str) -> String {
    parse_manifest(raw, "demo").expect_err(raw)
}

/// A table of a loop of `period` seconds that drifts the picture a twentieth of its width and back, written as a plugin does, on one line.
fn drift(period: &str) -> String {
    format!("motion = {{ period = {period}, ease = \"smooth\", alternate = true, keys = [ {{ at = 0.0, x = 0.0 }}, {{ at = 1.0, x = 0.05 }} ] }}\n")
}

fn choice(key: &str, choices: &str, default: &str) -> String {
    format!("\n[[settings]]\nkey = \"{key}\"\nkind = \"choice\"\ntitle = \"{key}\"\nchoices = [{choices}]\ndefault = \"{default}\"\n")
}

#[test]
fn a_layer_may_have_an_opacity_at_rest_and_a_table_of_keys_and_the_manifest_says_what_it_read() {
    let manifest = parsed(&data_only(&scene(&format!("opacity = 0.0\n{}", drift("40.0"))), ""));
    let layer = &manifest.backgrounds[0].layers[1];
    assert_eq!(layer.opacity, Some(0.0));
    let motion = layer.motion.as_ref().expect("the table");
    assert_eq!((motion.period, motion.ease, motion.alternate, motion.phase), (40.0, crate::plugin_proto::MotionEase::Smooth, true, 0.0));
    assert_eq!(motion.keys.len(), 2);
    assert_eq!((motion.keys[1].at, motion.keys[1].x, motion.keys[1].y, motion.keys[1].opacity), (1.0, 0.05, 0.0, None));
    assert!(manifest.backgrounds[0].layers[0].motion.is_none() && manifest.backgrounds[0].layers[0].opacity.is_none(), "a layer that says nothing stays as it was and shows whole");
}

#[test]
fn a_table_that_the_window_could_not_work_out_is_refused_with_its_scene_and_its_picture_and_the_line() {
    let cases = [
        (drift("1.0"), "period"),
        (drift("90000.0"), "period"),
        ("motion = { period = 40.0, keys = [ { at = 0.0 } ] }\n".to_string(), "keys"),
        ("motion = { period = 40.0, keys = [ { at = 0.1 }, { at = 1.0, x = 0.05 } ] }\n".to_string(), "first key at 0"),
        ("motion = { period = 40.0, keys = [ { at = 0.0 }, { at = 0.8, x = 0.9 }, { at = 0.4 }, { at = 1.0 } ] }\n".to_string(), "order"),
        ("motion = { period = 40.0, keys = [ { at = 0.0 }, { at = 1.0, x = 3.0 } ], alternate = true }\n".to_string(), "further than"),
        ("motion = { period = 40.0, keys = [ { at = 0.0 }, { at = 1.0, x = 0.05 } ] }\n".to_string(), "does not end where it began"),
        ("motion = { period = 40.0, ease = \"steps\", alternate = true, keys = [ { at = 0.0 }, { at = 1.0, x = 0.05 } ] }\n".to_string(), "steps"),
        ("opacity = 1.5\n".to_string(), "opacity of 1.5"),
    ];
    for (extra, word) in cases {
        let raw = data_only(&scene(&extra), "");
        let said = refused(&raw);
        let line = raw.lines().position(|line| line == "picture = \"cloud.png\"").expect("the layer") + 1;
        assert!(said.starts_with(&format!("line {line}:")) && said.contains("background `dawn`") && said.contains("`cloud.png`") && said.contains(word), "{word}: {said}");
    }
    let too_many: String = (0..=crate::plugin_proto::MAX_MOTION_KEYS).map(|n| format!("{{ at = {} }}", n as f32 / crate::plugin_proto::MAX_MOTION_KEYS as f32)).collect::<Vec<_>>().join(", ");
    let said = refused(&data_only(&scene(&format!("motion = {{ period = 40.0, keys = [ {too_many} ] }}\n")), ""));
    assert!(said.contains("keys") && said.contains(&format!("from 2 to {}", crate::plugin_proto::MAX_MOTION_KEYS)), "{said}");
}

#[test]
fn a_plugin_with_no_run_may_declare_the_choices_of_the_motion_and_the_effect_and_no_other_setting() {
    let all = [
        choice("motion", "\"off\", \"calm\", \"normal\"", "normal"),
        choice("effect", "\"none\", \"dither\", \"ascii\", \"halftone\", \"scanlines\"", "none"),
        choice("effect_strength", "\"subtle\", \"medium\", \"strong\"", "medium"),
        choice("effect_characters", "\"sparse\", \"medium\", \"dense\"", "medium"),
    ]
    .concat();
    let manifest = parsed(&data_only(&scene(&drift("40.0")), &all));
    assert!(manifest.is_data_only() && manifest.settings.len() == 4, "no program, and four settings that the window answers itself");
    let pace = Offer::<Pace>::in_settings(&manifest.settings).expect("the motion");
    assert_eq!((pace.steps, pace.begins_as), (Pace::ALL.to_vec(), Pace::Normal));
    assert_eq!(Offer::<Effect>::in_settings(&manifest.settings).expect("the effect").steps, Effect::ALL.to_vec());
    assert_eq!(Offer::<Strength>::in_settings(&manifest.settings).expect("the strength").begins_as, Strength::Medium);
    assert_eq!(Offer::<Density>::in_settings(&manifest.settings).expect("the characters").begins_as, Density::Medium);
    // Any other setting would need a program to answer it, with these beside it or not.
    let team = "\n[[settings]]\nkey = \"team\"\nkind = \"text\"\ntitle = \"Team\"\ndefault = \"ENG\"\n";
    let said = refused(&data_only(&scene(""), &format!("{all}{team}")));
    assert!(said.contains("a plugin with no `run` is data only, and `settings` would need a program to answer them"), "{said}");
}

#[test]
fn the_setting_of_the_motion_is_a_choice_of_some_of_its_steps_each_once() {
    let text = "\n[[settings]]\nkey = \"motion\"\nkind = \"text\"\ntitle = \"Motion\"\ndefault = \"normal\"\n";
    let said = refused(&data_only(&scene(""), text));
    assert!(said.contains("`motion`") && said.contains("kind = \"choice\"") && said.contains("how fast the scene's own motion goes"), "{said}");
    let bogus = choice("motion", "\"off\", \"fast\"", "off");
    let said = refused(&data_only(&scene(""), &bogus));
    assert!(said.contains("the choice `fast`, which is no step") && said.contains("off, calm, normal"), "{said}");
    let twice = choice("effect", "\"none\", \"ascii\", \"none\"", "none");
    let said = refused(&data_only(&scene(""), &twice));
    assert!(said.contains("the choice `none` more than once"), "{said}");
    // Some of the steps are a plugin's own narrowing: a scene that must not be slowed offers two.
    assert!(parse_manifest(&data_only(&scene(""), &choice("motion", "\"off\", \"normal\"", "normal")), "demo").is_ok());
}

#[test]
fn a_layer_may_hold_more_than_the_window_shows_and_a_bleed_beyond_the_limits_is_refused() {
    let manifest = parsed(&data_only(&scene(&format!("bleed = 0.1\n{}", drift("40.0"))), ""));
    assert_eq!(manifest.backgrounds[0].layers[1].bleed, Some(0.1));
    assert_eq!(manifest.backgrounds[0].layers[0].bleed, None, "a layer that says nothing holds what the window shows and no more");
    for (bleed, ok) in [("0.0", true), ("0.5", true), ("0.51", false), ("-0.1", false)] {
        let raw = data_only(&scene(&format!("bleed = {bleed}\n")), "");
        match parse_manifest(&raw, "demo") {
            Ok(_) => assert!(ok, "a bleed of {bleed} is refused"),
            Err(why) => {
                assert!(!ok, "a bleed of {bleed} is read: {why}");
                assert!(why.contains("bleed") && why.contains("cloud.png") && why.contains("line "), "{why}");
            }
        }
    }
}
