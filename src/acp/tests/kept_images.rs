//! The pictures that an agent gives (b449) are kept in the folder of Cursio's own data and not among the temporary files, which the system clears in
//! time: a Thread that was loaded from a session's history, or one that is still open a week later, points at the file of each picture for as long as it
//! shows it. How the file is named and who may read it is in `tools.rs`; this says where it is.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Made;

/// A picture of one pixel (a PNG), as an agent sends it: in base64.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

/// The agent says a picture, and the file that the window is told of.
fn the_file_of_the_picture_that_the_agent_said() -> std::path::PathBuf {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "image", "data": PIXEL, "mimeType": "image/png"}}));
    let told = talk.heard();
    let text = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("words in {told:?}"));
    let uri = text.strip_prefix("![image](").and_then(|rest| rest.strip_suffix(')')).unwrap_or_else(|| panic!("a picture in {text:?}"));
    crate::osc::file_path(uri.as_bytes()).unwrap_or_else(|| panic!("a file in {uri:?}")).into()
}

#[cfg_attr(windows, ignore = "the address of a file is made from its Windows path as file:// and the percent-coded path, not as file:///C:/..., and the test expects the other")]
#[test]
fn a_picture_that_the_agent_says_is_kept_in_the_folder_of_cursios_data_and_not_among_the_temporary_files() {
    let path = the_file_of_the_picture_that_the_agent_said();
    assert!(path.is_file(), "the picture is kept: {path:?}");
    assert!(path.starts_with(crate::config::data_dir()), "it is in the folder of the data, which the system does not clear: {path:?} (the data are in {:?})", crate::config::data_dir());
}

/// The folder of a picture, made as the product makes the folder of the pictures it keeps: the user's alone (mode 0700). `create_dir_all` makes a folder as the
/// umask says (0755) and `keep_picture` refuses such a folder, so every test of the same process that kept a picture after this one was told `[image]`: the
/// two tests of `tools.rs` that keep one, in the shards of the gate that were dealt this test and one of them together (fix161 t5, b574, and
/// `kept_images_order.rs`, which starts the two orders of them in a process of its own).
#[cfg(unix)]
fn private_folder(dir: &std::path::Path) {
    #[cfg(unix)]
    use std::os::unix::fs::DirBuilderExt as _;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).unwrap();
}

/// What a question may take in as a picture of the agent's own: a file of the folder of the pictures, and one of the folder that held them before the move
/// (an old message may still point at it), and none that lies somewhere else among the temporary files.
#[cfg(unix)]
#[test]
fn a_question_takes_in_a_picture_of_the_folder_of_the_data_and_of_the_old_folder_and_none_from_anywhere_else() {
    let cwd = crate::testkit::scratch::fresh("kept-images-cwd");
    let elsewhere = crate::testkit::scratch::fresh("kept-images-elsewhere");
    let png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[10, 20, 30]).unwrap();
    let mut made = Made::default();
    let places = [
        ("new", crate::kept_pictures::images_dir().join("image-1-kept-question-new.png")),
        ("old", crate::kept_pictures::old_images_dir().join("image-1-kept-question-old.png")),
        ("else", elsewhere.join("image-1-kept-question-else.png")),
    ];
    for (_, path) in &places {
        private_folder(path.parent().unwrap());
        std::fs::write(path, &png).unwrap();
        made.add(path);
    }
    let prompt = places.iter().map(|(alt, path)| format!("![{alt}]({})", path.display())).collect::<Vec<_>>().join("\n");
    let (_, pictures) = super::transcript::extract_pictures(&prompt, &cwd);
    assert_eq!(pictures.iter().map(|picture| picture.alt.as_str()).collect::<Vec<_>>(), ["new", "old"], "the two folders of the pictures are taken in, and no other folder");
}
