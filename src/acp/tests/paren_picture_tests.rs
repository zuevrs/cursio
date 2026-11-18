//! A picture that an agent names in a question at a path that has a `(` or a `)` in it (b2468): a folder that is called `project (copy)` (the way a file manager names a copy), the `Program Files (x86)`
//! of a Windows, a file called `shot (1).png` (the way a browser names a second download). The target of a Markdown image may have pairs of parentheses in it, and the words of the question that
//! name the picture are taken in with the picture. The target ended at the first `)` and was refused when it had a `(` in it, so the picture stayed words in the question.

use crate::acp::transcript::extract_pictures;

fn alts(pictures: &[crate::chat::AskPicture]) -> Vec<&str> {
    pictures.iter().map(|picture| picture.alt.as_str()).collect()
}

#[test]
fn a_picture_at_a_path_with_parentheses_in_it_is_taken_in_named_whole_from_the_folder_or_in_angle_brackets_and_what_follows_it_stays() {
    let folder = crate::testkit::scratch::fresh("ask-pic-paren").join("project (copy)");
    std::fs::create_dir_all(&folder).unwrap();
    let png = crate::term_images::encode_uncompressed_png(1, 1, 2, &[10, 20, 30]).unwrap();
    std::fs::write(folder.join("shot (1).png"), &png).unwrap();
    std::fs::write(folder.join("plain.png"), &png).unwrap();
    let cwd = crate::os_fs::canonical(&folder).unwrap();
    let whole = cwd.join("shot (1).png").display().to_string();
    for (how, target) in [("whole", whole), ("from the folder", "shot (1).png".to_string()), ("in angle brackets", "<shot (1).png>".to_string())] {
        let (cleaned, pictures) = extract_pictures(&format!("Look:\n![shot]({target}) (the first one)\nThen:\n![plain](plain.png)"), &cwd);
        assert_eq!(alts(&pictures), ["shot", "plain"], "{how}: {cleaned:?}");
        assert!(cleaned.contains("(the first one)") && !cleaned.contains("!["), "{how}: what follows the picture stays and the picture's words go: {cleaned:?}");
    }
    // A `(` that is never closed on its line is no picture, and the pictures after it are taken in as they were.
    let (cleaned, pictures) = extract_pictures("![a](x (y.png\nand ![plain](plain.png)", &cwd);
    assert_eq!(alts(&pictures), ["plain"]);
    assert!(cleaned.contains("![a](x (y.png"), "{cleaned:?}");
    // A path with parentheses in it that names no picture (nothing is there) is refused as before, and its words stay.
    let (cleaned, pictures) = extract_pictures(&format!("![gone]({})", cwd.join("gone (2).png").display()), &cwd);
    assert!(pictures.is_empty(), "{pictures:?}");
    assert!(cleaned.contains("gone (2).png"), "{cleaned:?}");
}
