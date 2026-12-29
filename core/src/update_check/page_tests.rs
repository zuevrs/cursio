//! The page of a release (`release_url`) and the version that ran last (`Record::last_run_version`): the address is built from the version
//! by ONE function, and a file from before this field, a file with a field of another kind and a file with the field are all read.

use super::*;

#[test]
fn the_page_of_a_release_is_the_repository_the_tag_and_nothing_asked_of_the_network() {
    assert_eq!(release_url("cursio-dev/cursio", "0.1.0-alpha.2"), "https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.2");
    assert_eq!(release_url("cursio-dev/cursio", "1.2.3"), "https://github.com/cursio-dev/cursio/releases/tag/v1.2.3");
    // The tag is built by one function, and a tag that was read is built back as it was.
    assert_eq!(update_version::tag_of("0.1.0-alpha.2"), "v0.1.0-alpha.2");
    assert_eq!(update_version::tag_of("v0.1.0-alpha.2"), "v0.1.0-alpha.2", "a version that already has its v is not given a second");
    assert_eq!(update_version::tag_of(" 0.1.0 "), "v0.1.0");
    for tag in ["v0.1.0-alpha.2", "v1.0.0", "v10.20.30-rc.1"] {
        assert_eq!(update_version::tag_of(&update_version::from_tag(tag).unwrap()), tag);
    }
    // The page that the update row opens is the other one, and stays as it was.
    assert_eq!(latest_url("cursio-dev/cursio"), "https://github.com/cursio-dev/cursio/releases/latest");
}

#[test]
fn the_version_that_ran_last_is_kept_read_back_and_missing_from_a_file_of_the_build_before() {
    let dir = crate::testkit::scratch::fresh("update-check-last-run");
    let path = dir.join("update.json");
    assert_eq!(Record::default().last_run_version, "", "a record of nothing says none");
    let mut record = Record { answered: 5, newest: "0.1.0-alpha.2".into(), ..Record::default() };
    record.last_run_version = "0.1.0-alpha.1".into();
    record.save(&path);
    assert_eq!(Record::load(&path).last_run_version, "0.1.0-alpha.1");
    // A file written before the field existed is read, with the field empty and everything else kept.
    std::fs::write(&path, br#"{"answered":7,"newest":"0.1.0-alpha.3","failed":[],"shown":"0.1.0-alpha.3"}"#).unwrap();
    let old = Record::load(&path);
    assert_eq!((old.answered, old.newest.as_str(), old.shown.as_str(), old.last_run_version.as_str()), (7, "0.1.0-alpha.3", "0.1.0-alpha.3", ""));
    // A field that is not a word is a file that cannot be read: it is a record of nothing (and is kept beside as `update.json.bad`).
    std::fs::write(&path, br#"{"answered":7,"last_run_version":42}"#).unwrap();
    assert_eq!(Record::load(&path), Record::default());
}
