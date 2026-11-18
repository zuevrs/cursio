//! A junction that leads back to a folder above the project is walked into by git for Windows as a folder is, until the paths are too long to go on: more than a hundred names for the two
//! files of a small project, and a second or more of git's time for each snapshot of it (b2465). The first survey of a folder finds the link (`Ways`) from the names that come; the survey
//! after it tells git to leave the link out of what it lists (`links_to_skip`), so the walk is not made again, and has the link among its own all the same, for `make_tree` keeps git from
//! adding what is behind it.

use super::*;

#[test]
fn the_question_to_git_has_a_pathspec_of_the_folder_and_a_literal_exclusion_for_each_link_that_is_text_and_fits() {
    assert!(skip_words(&[]).is_empty(), "no link, no pathspec: the question is the one it was");
    let links = [b"a link".to_vec(), b"b/c*[d]".to_vec()];
    assert_eq!(skip_words(&links), ["--", ".", ":(exclude,literal)a link", ":(exclude,literal)b/c*[d]"], "a name is a name, and no pattern");
    // A name that is not text cannot be a word of the question: git walks into that link as it did, and finds it again.
    assert_eq!(skip_words(&[vec![0xff, b'x'], b"ok".to_vec()]), ["--", ".", ":(exclude,literal)ok"]);
    assert!(skip_words(&[vec![0xff, b'x']]).is_empty());
    // A question has no more than a line of a command has room for: the links that come first are left out, and the others are walked into.
    let long = vec![b'a'; SKIPPED_MOST / 2 + 1];
    assert_eq!(skip_words(&[long.clone(), long]).len(), 3, "one link and its two words of the pathspec");
}

#[cfg(windows)]
#[test]
fn a_junction_that_leads_back_up_is_walked_by_the_first_survey_and_is_left_out_of_what_git_lists_for_the_next() {
    use super::odd_names_tests::project;
    use crate::testkit::odd::Odd;
    for repository in [true, false] {
        let odd = Odd::new("link-memory");
        let Some(dir) = project(&odd, repository) else { return };
        odd.file(&dir, "a.txt", "a\n");
        odd.file(&dir, "b.txt", "b\n");
        let Some(link) = odd.link_to_parent(&dir) else { return };
        let open = || Repo::open_or_shadow(&dir, &Limits::default()).expect("the folder is kept");

        let first = survey(&open()).unwrap();
        assert_eq!(first.links.len(), 1, "the first survey finds the link, from the names that git lists behind it (repository: {repository})");
        assert!(first.walked > 2, "git walks into the junction as into a folder, and lists what it finds: {} names (repository: {repository})", first.walked);

        let second = survey(&open()).unwrap();
        assert_eq!(second.walked, 2, "the next survey of the folder (here by a repository that was opened again) has git list the two files and walk nothing behind the link (repository: {repository})");
        assert_eq!(second.links, first.links, "the link is still one of the survey's, for the snapshot that is made of it (repository: {repository})");

        // A link that is taken away is forgotten: the folder that is in its place is walked, and its file is one of the project's.
        crate::os_fs::remove_link(&link).unwrap();
        std::fs::create_dir(&link).unwrap();
        odd.file(&link, "c.txt", "c\n");
        let third = survey(&open()).unwrap();
        assert!(third.links.is_empty(), "no link is left to leave out (repository: {repository}): {:?}", third.links);
        assert_eq!(third.walked, 3, "a folder that was a link is walked as the folder it is (repository: {repository})");
    }
}
