//! Looking at a whole theme file before anything is written: what is taken, what is made of it, and every way in which a file is refused, each told by its kind.

use super::*;
use crate::plugin_scenes::{Density, Effect, Follow, Pace, Step, Strength};
use crate::thread_theme::support::{file_of, png, png_declaring, resource, scene, small_file, small_file_with};

fn checked(text: &str) -> Checked {
    check(text.as_bytes()).unwrap_or_else(|refusal| panic!("the file is taken: {refusal}"))
}

fn refused(text: &str) -> Refusal {
    check(text.as_bytes()).expect_err("the file is refused")
}

fn reason(text: &str) -> Reason {
    refused(text).reason
}

/// A file of one scene over `picture`, with that one picture held as it is given (named for itself).
fn file_with_picture(name: &str, bytes: &[u8]) -> String {
    file_of("", &[scene("dawn", name, ""), resource(name, bytes)])
}

#[test]
fn a_whole_file_is_taken_and_its_pictures_are_given_the_names_a_copy_will_have() {
    let taken = checked(&small_file());
    assert_eq!(taken.name, "Demo theme");
    assert_eq!(taken.scenes.len(), 1);
    assert_eq!(taken.scenes[0].layers[0].picture, "img/1.png");
    assert_eq!(taken.pictures.len(), 1);
    assert_eq!(taken.pictures[0].name, "img/1.png");
    assert_eq!(image_dimensions(&taken.pictures[0].bytes), Some((4, 3)));
    assert!(taken.left_out.is_empty() && taken.settings.is_empty());
    assert_eq!(taken.picture_bytes(), taken.pictures[0].bytes.len() as u64);
}

#[test]
fn pictures_are_numbered_by_first_use_whatever_their_names_and_their_order_in_the_file_were() {
    let (one, two) = (png(4, 3, 40), png(5, 3, 80));
    // The file holds the second picture first and names them as a maker's own folders did; the first scene uses `one`, then `two`, then `one` again.
    let text = file_of(
        "",
        &[
            format!(
                "[[scenes]]\nid = \"dawn\"\nname = \"Dawn\"\n[[scenes.layers]]\npicture = \"img/zzz.png\"\ndepth = 0\n[[scenes.layers]]\npicture = \"img/aaa.png\"\ndepth = 1\n[[scenes.layers]]\npicture = \"img/zzz.png\"\ndepth = 2\n"
            ),
            resource("img/aaa.png", &two),
            resource("img/zzz.png", &one),
        ],
    );
    let taken = checked(&text);
    let names: Vec<&str> = taken.scenes[0].layers.iter().map(|layer| layer.picture.as_str()).collect();
    assert_eq!(names, ["img/1.png", "img/2.png", "img/1.png"]);
    assert_eq!(taken.pictures.iter().map(|picture| picture.name.as_str()).collect::<Vec<_>>(), ["img/1.png", "img/2.png"]);
    assert_eq!(image_dimensions(&taken.pictures[0].bytes), Some((4, 3)));
    assert_eq!(image_dimensions(&taken.pictures[1].bytes), Some((5, 3)));
    assert!(taken.pictures.iter().all(|picture| !picture.name.contains("aaa") && !picture.name.contains("zzz")), "nothing of the file's own names is kept");
}

#[test]
fn the_choices_of_the_window_are_kept_as_a_plugin_declares_them_and_no_other() {
    let steps = "[[settings]]\nkey = \"parallax\"\nlabel = \"Parallax\"\ndefault = \"normal\"\nchoices = [\"off\", \"subtle\", \"normal\", \"deep\"]\n";
    let taken = checked(&small_file_with(steps));
    assert_eq!(taken.settings.len(), 1);
    assert_eq!((taken.settings[0].key.as_str(), taken.settings[0].kind), ("parallax", SettingKind::Choice));
    assert_eq!(taken.settings[0].choices, ["off", "subtle", "normal", "deep"]);
    // A setting that a program would have to answer is one that a theme cannot have: it is a refusal of the code kind, and no other.
    for key in ["colour", "run_command", "token", "parallax2"] {
        let own = format!("[[settings]]\nkey = \"{key}\"\nlabel = \"X\"\ndefault = \"a\"\nchoices = [\"a\", \"b\"]\n");
        assert_eq!(reason(&small_file_with(&own)), Reason::Code, "{key}");
    }
    // The window's own words are the ones that a setting may be: the guard that this list is the window's and not a copy that drifted.
    let window = [Follow::SETTING, Pace::SETTING, Effect::SETTING, Strength::SETTING, Density::SETTING];
    assert_eq!(window, WINDOW_CHOICES, "a theme carries exactly the choices that the window answers for a scene by itself");
}

#[test]
fn a_setting_that_is_badly_made_is_refused_as_a_scene_fault() {
    let bad = |rows: &str| small_file_with(rows);
    let twice = "[[settings]]\nkey = \"parallax\"\nlabel = \"A\"\ndefault = \"off\"\nchoices = [\"off\"]\n[[settings]]\nkey = \"parallax\"\nlabel = \"B\"\ndefault = \"off\"\nchoices = [\"off\"]\n";
    assert_eq!(reason(&bad(twice)), Reason::Scene);
    for rows in [
        "[[settings]]\nkey = \"parallax\"\nlabel = \"\"\ndefault = \"off\"\nchoices = [\"off\"]\n",
        "[[settings]]\nkey = \"parallax\"\nlabel = \"P\"\ndefault = \"deep\"\nchoices = [\"off\"]\n",
        "[[settings]]\nkey = \"parallax\"\nlabel = \"P\"\ndefault = \"off\"\nchoices = []\n",
        "[[settings]]\nkey = \"parallax\"\nlabel = \"P\"\ndefault = \"off\"\nchoices = [\"off\", \"not a word!\"]\n",
        // A choice that is a plain word and is no step of the window's: the reader that every plugin goes through says so.
        "[[settings]]\nkey = \"parallax\"\nlabel = \"P\"\ndefault = \"off\"\nchoices = [\"off\", \"sideways\"]\n",
    ] {
        assert_eq!(reason(&bad(rows)), Reason::Scene, "{rows}");
    }
}

#[test]
fn what_the_maker_said_was_left_out_is_kept_as_short_words_and_nothing_else_is() {
    let taken = checked(&small_file_with("left_out = [\"code\", \"chip\", \"code\", \"zzz:new-thing.v2\"]\n"));
    assert_eq!(taken.left_out, ["code", "chip", "zzz:new-thing.v2"], "each once, in order, and a word this Cursio does not know is let by");
    for words in ["\"Chip!\"", "\"\"", "\"has space\"", "\"UPPER\"", "\"/etc/passwd\"", "\"line\\nbreak\""] {
        assert_eq!(reason(&small_file_with(&format!("left_out = [{words}]\n"))), Reason::Corrupt, "{words}");
    }
    let many: Vec<String> = (0..33).map(|number| format!("\"code{number}\"")).collect();
    assert_eq!(reason(&small_file_with(&format!("left_out = [{}]\n", many.join(", ")))), Reason::TooBig);
}

#[test]
fn the_name_of_a_theme_is_a_name_that_a_person_can_read() {
    let named = |name: &str| small_file().replace("name = \"Demo theme\"", &format!("name = \"{name}\""));
    assert_eq!(checked(&named("  Dawn over a lake  ")).name, "Dawn over a lake");
    assert_eq!(reason(&named("")), Reason::Scene);
    assert_eq!(reason(&named("   ")), Reason::Scene);
    assert_eq!(reason(&named("two\\nlines")), Reason::Scene);
    assert_eq!(reason(&named("bell\\u0007")), Reason::Scene);
    assert_eq!(reason(&named(&"x".repeat(81))), Reason::Scene);
    assert!(check(named(&"x".repeat(80)).as_bytes()).is_ok());
}

#[test]
fn a_picture_name_that_leads_out_of_the_folder_it_would_go_in_is_refused_whether_it_is_held_or_used() {
    let picture = png(4, 3, 120);
    for name in [
        "../outside.png",
        "img/../../outside.png",
        "/etc/passwd.png",
        "C:evil.png",
        "img\\evil.png",
        "img/evil.svg",
        "img/evil.png.exe",
        "evil",
        "img//double.png",
        &format!("img/{}.png", "n".repeat(130)),
    ] {
        // Held under that name, and used by a layer under that name.
        assert_eq!(reason(&file_with_picture(name, &picture)), Reason::UnsafePath, "{name}");
        // Held under a plain name and used by a layer under that one.
        let used = file_of("", &[scene("dawn", name, ""), resource("img/fine.png", &picture)]);
        assert_eq!(reason(&used), Reason::UnsafePath, "{name}");
    }
}

#[test]
fn a_picture_that_is_held_and_used_by_no_layer_is_refused_and_so_is_one_that_is_used_and_not_held() {
    let picture = png(4, 3, 120);
    let unused = file_of("", &[scene("dawn", "img/a.png", ""), resource("img/a.png", &picture), resource("img/b.png", &png(5, 5, 9))]);
    let refusal = refused(&unused);
    assert_eq!(refusal.reason, Reason::Corrupt);
    assert!(refusal.detail.contains("img/b.png"), "{}", refusal.detail);
    let missing = file_of("", &[scene("dawn", "img/a.png", ""), resource("img/b.png", &picture)]);
    let refusal = refused(&missing);
    assert_eq!(refusal.reason, Reason::Corrupt);
    assert!(refusal.detail.contains("img/a.png"), "{}", refusal.detail);
    let twice = file_of("", &[scene("dawn", "img/a.png", ""), resource("img/a.png", &picture), resource("IMG/A.PNG", &picture)]);
    assert_eq!(reason(&twice), Reason::Corrupt, "two names that one disk sees as one");
}

#[test]
fn what_a_picture_says_of_itself_must_be_so() {
    let picture = png(4, 3, 120);
    let good = file_with_picture("img/a.png", &picture);
    let swap = |from: &str, to: &str| good.replacen(from, to, 1);
    let sum = crate::sha256::hex(&picture);
    // A checksum that is not the picture's, one that is not even a checksum, a size that is not its size.
    let flipped = format!("{}{}", &sum[..63], if sum.ends_with('0') { '1' } else { '0' });
    assert_eq!(reason(&swap(&sum, &flipped)), Reason::Corrupt);
    assert_eq!(reason(&swap(&sum, "abc")), Reason::Corrupt);
    assert_eq!(reason(&swap(&format!("bytes = {}", picture.len()), &format!("bytes = {}", picture.len() + 1))), Reason::Corrupt);
    // Bytes that are not base64, and bytes that are another picture than the one that was summed.
    let data = crate::mcp::base64(&picture);
    assert_eq!(reason(&swap(&data, "!!!not base64!!!")), Reason::Corrupt);
    assert_eq!(reason(&swap(&data, &crate::mcp::base64(&png(4, 3, 121)))), Reason::Corrupt);
}

#[test]
fn a_picture_that_is_none_is_refused_whatever_it_is_called() {
    let truncated = {
        let whole = png(4, 3, 120);
        whole[..whole.len() - 20].to_vec()
    };
    let wrong_checksum = {
        let mut broken = png(4, 3, 120);
        let at = broken.len() / 2;
        broken[at] ^= 0x55;
        broken
    };
    for (what, bytes) in [
        ("a sentence", b"This is not a picture at all.".to_vec()),
        ("a script", b"#!/bin/sh\nrm -rf ~\n".to_vec()),
        ("an empty file", Vec::new()),
        ("a cut PNG", truncated),
        ("a PNG with a wrong checksum", wrong_checksum),
        ("a GIF", b"GIF89a\x01\x00\x01\x00\x00\x00\x00;".to_vec()),
    ] {
        assert_eq!(reason(&file_with_picture("img/a.png", &bytes)), Reason::BadPicture, "{what}");
    }
    // One kind of picture under the name of another.
    assert_eq!(reason(&file_with_picture("img/a.webp", &png(4, 3, 120))), Reason::BadPicture);
    assert_eq!(reason(&file_with_picture("img/a.jpg", &png(4, 3, 120))), Reason::BadPicture);
}

#[test]
fn a_picture_that_would_weigh_more_than_a_scene_may_is_refused_by_what_its_header_says_and_is_never_drawn() {
    let wide = png_declaring(5000, 5000);
    assert!(wide.len() < 200, "the picture itself is a few bytes: it is only said to be large");
    assert_eq!(reason(&file_with_picture("img/a.png", &wide)), Reason::BadPicture);
    assert_eq!(reason(&file_with_picture("img/a.png", &png_declaring(100_000, 100_000))), Reason::BadPicture);
    assert_eq!(reason(&file_with_picture("img/a.png", &png_declaring(0, 0))), Reason::BadPicture);
    // A size that is within a scene's limit is taken.
    assert!(check(file_with_picture("img/a.png", &png_declaring(2000, 2000)).as_bytes()).is_ok());
}

#[test]
fn what_a_file_holds_too_much_of_is_refused_by_what_it_says_and_before_it_is_decoded() {
    let picture = png(4, 3, 120);
    // A size that the file claims for a picture is looked at before one byte of its data is turned into a picture.
    let claims = file_with_picture("img/a.png", &picture).replacen(&format!("bytes = {}", picture.len()), "bytes = 3000000", 1);
    assert_eq!(reason(&claims), Reason::TooBig);
    // More pictures than a file may hold.
    let many: Vec<String> = (0..=file::MOST_PICTURES).map(|number| resource(&format!("img/p{number}.png"), &picture)).collect();
    assert_eq!(reason(&file_of("", &many)), Reason::TooBig);
    // More scenes than a file may hold.
    let scenes: Vec<String> = (0..=file::MOST_SCENES).map(|number| scene(&format!("s{number}"), "img/a.png", "")).collect();
    let mut parts = scenes;
    parts.push(resource("img/a.png", &picture));
    assert_eq!(reason(&file_of("", &parts)), Reason::TooBig);
}

#[test]
fn a_scene_that_breaks_the_rules_of_scenes_is_refused_as_any_plugin_would_be() {
    let picture = png(4, 3, 120);
    let one = |scene_text: String| file_of("", &[scene_text, resource("img/a.png", &picture)]);
    let layer = |more: &str| scene("dawn", "img/a.png", more);
    // Numbers outside what the window draws.
    assert_eq!(reason(&one(layer("opacity = 2.0\n"))), Reason::Scene);
    assert_eq!(reason(&one(layer("").replace("depth = 0", "depth = 1000000"))), Reason::Scene);
    assert_eq!(reason(&one(layer("").replace("name = \"Scene dawn\"\n", "name = \"Scene dawn\"\nparallax = { x = 1000000, y = 0 }\n"))), Reason::Scene);
    // Names and ids that are no plain ones.
    assert_eq!(reason(&one(layer("").replace("id = \"dawn\"", "id = \"Not A Plain Id\""))), Reason::Scene);
    assert_eq!(reason(&one(layer("").replace("name = \"Scene dawn\"", "name = \"\""))), Reason::Scene);
    // A scene with no layer is no scene, and a file with no scene is no theme.
    assert_eq!(reason(&file_of("", &["[[scenes]]\nid = \"dawn\"\nname = \"Dawn\"\n".to_string()])), Reason::Scene);
    assert_eq!(reason(&file_of("", &[resource("img/a.png", &picture)])), Reason::Scene);
    // The same id twice.
    let twice = file_of("", &[layer(""), layer(""), resource("img/a.png", &picture)]);
    assert_eq!(reason(&twice), Reason::Scene);
}

#[test]
fn nothing_of_what_a_file_holds_but_the_look_reaches_the_theme_that_is_made() {
    let taken = checked(&small_file());
    // The manifest that a copy gets is made from the checked values, so it can have no key of the file's own: it is the one that `manifest::render` writes.
    let text = manifest::render("demo-theme", &taken.name, &taken.scenes, &taken.settings).expect("a manifest");
    let manifest = crate::plugin_host::parse_manifest(&text, "demo-theme").expect("the production reader takes it");
    assert!(manifest.is_data_only() && !manifest.is_luau());
    assert_eq!(manifest.capabilities, ["places"]);
    assert!(manifest.unknown.is_empty() && manifest.commands.is_empty() && manifest.run.is_empty() && manifest.build.is_none());
    assert_eq!(manifest.backgrounds, taken.scenes);
}

#[test]
fn the_same_file_is_taken_the_same_way_every_time() {
    let text = small_file();
    let (a, b) = (checked(&text), checked(&text));
    assert_eq!(a, b);
}
