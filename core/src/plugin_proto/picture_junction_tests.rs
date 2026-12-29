//! A link that leads out of a plugin's folder is no picture of it on Windows either, where a folder is linked by a junction (which no right is asked for) and not by the symbolic link of
//! a Unix that `picture_tests.rs` makes: the link is followed before the places are compared, and a plugin folder that is itself a link (the folders of an agent kept in the person's
//! dotfiles) holds the pictures of the folder that it leads to.

use super::*;
use crate::testkit::odd::Odd;
use serde_json::json;

fn png() -> Vec<u8> {
    crate::term_images::encode_uncompressed_png(2, 2, 6, &[200u8; 16]).expect("a PNG")
}

fn take_src(src: &str, plugin: &Path, kept: &Path) -> Result<Picture, Refusal> {
    let spec = json!({ "src": src });
    take(spec.as_object().expect("an object"), plugin, kept, &mut Budget::default())
}

#[test]
fn a_junction_that_leads_out_of_the_plugins_folder_is_no_picture_of_it_and_one_that_stays_inside_is_as_good_as_the_file() {
    let odd = Odd::new("picture-junction");
    let plugin = odd.path().join("plugin");
    let kept = odd.path().join("kept");
    std::fs::create_dir_all(plugin.join("real")).unwrap();
    std::fs::write(plugin.join("real").join("a.png"), png()).unwrap();
    let Some((_, outside)) = odd.link_to_outside(&plugin) else { return };
    std::fs::write(outside.join("secret.png"), png()).unwrap();
    match take_src("to-outside/secret.png", &plugin, &kept) {
        Err(Refusal::Bad(why)) => assert!(why.contains("outside"), "{why}"),
        other => panic!("a picture that a junction leads out of the folder for: {other:?}"),
    }
    assert!(!kept.exists() || std::fs::read_dir(&kept).unwrap().count() == 0, "a refused picture keeps nothing");
    // One that stays inside is as good as the file.
    if !odd.link(&plugin.join("real"), &plugin.join("alias")) {
        return;
    }
    let got = take_src("alias/a.png", &plugin, &kept).expect("a picture that a junction inside the folder leads to");
    assert_eq!((got.width, got.height), (2, 2));
}

#[test]
fn a_plugin_folder_that_is_itself_a_junction_holds_the_pictures_of_the_folder_it_leads_to() {
    let odd = Odd::new("picture-junction-folder");
    let real = odd.path().join("dotfiles-plugin");
    std::fs::create_dir_all(real.join("img")).unwrap();
    std::fs::write(real.join("img").join("logo.png"), png()).unwrap();
    let linked = odd.path().join("plugin");
    if !odd.link(&real, &linked) {
        return;
    }
    let got = take_src("img/logo.png", &linked, &odd.path().join("kept")).expect("a picture of the folder that the link leads to");
    assert_eq!((got.width, got.height), (2, 2));
}
