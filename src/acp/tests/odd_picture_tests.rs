//! A picture that an agent names in a question, at a path of the Thread's folder that is more than 259 letters long (a `node_modules` deep in a project, on a computer that has not turned
//! `LongPathsEnabled` on). `canonical` keeps the long spelling of such a real path and a shorter folder has none, so the one was never taken for a part of the other, and the picture
//! stayed words in the question.

#[test]
fn a_picture_of_the_threads_folder_at_a_path_of_more_than_259_letters_is_taken_in_named_whole_or_from_the_folder() {
    let odd = crate::testkit::odd::Odd::new("ask-picture-long");
    let folder = odd.path().join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let cwd = crate::os_fs::canonical(&folder).unwrap();
    let deep = odd.deep_in(&cwd, 290);
    let shot = deep.join("shot.png");
    std::fs::write(&shot, crate::term_images::encode_uncompressed_png(1, 1, 2, &[10, 20, 30]).unwrap()).unwrap();
    assert!(shot.to_string_lossy().chars().count() > 259, "{shot:?}");
    let from_the_folder = shot.strip_prefix(&cwd).unwrap().to_string_lossy().replace('\\', "/");
    for (how, target) in [("whole", shot.display().to_string()), ("from the folder", from_the_folder)] {
        let (cleaned, pictures) = crate::acp::transcript::extract_pictures(&format!("Look:\n![shot]({target})"), &cwd);
        assert_eq!(pictures.iter().map(|picture| picture.alt.as_str()).collect::<Vec<_>>(), ["shot"], "a picture of the folder, named {how}; the text left is {cleaned:?}");
    }
}
