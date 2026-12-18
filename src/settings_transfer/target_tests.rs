//! Which file a way back is for: the place that a write to a settings file reaches, and when a record of a transfer belongs to a file. Every folder here is made for the test, and nothing is read from the person's own.

use super::target;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A folder of the test's own, with a settings file in it.
fn world() -> PathBuf {
    let real = crate::testkit::scratch::fresh("settings-target").join("real");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("config.toml"), "theme = \"dark\"\n").unwrap();
    real
}

/// Another name for the folder `real`: a link that leads to it.
fn alias_of(real: &Path) -> PathBuf {
    let alias = real.with_file_name("alias");
    crate::os_fs::link_folder(real, &alias).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
    alias
}

/// A file name that is not Unicode.
pub(super) fn not_unicode() -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        OsString::from_vec(b"config-\xff.toml".to_vec())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        OsString::from_wide(&[0x63, 0xd800, 0x2e, 0x74])
    }
}

/// `place` below another root: the drive after `C:` on Windows, a mount that nothing else is under elsewhere.
fn on_another_volume(place: &str) -> String {
    if cfg!(windows) {
        let other = if place.starts_with(['Z', 'z']) { 'Y' } else { 'Z' };
        format!("{other}{}", &place[1..])
    } else {
        format!("/another-volume{place}")
    }
}

#[test]
fn every_name_of_a_file_is_one_place_and_another_file_is_another() {
    let real = world();
    let alias = alias_of(&real);
    let here = target::identity(&real.join("config.toml")).expect("a file that is there has a place");
    // A link to its folder, a `..` that is worked out from where the folders really are, and a `.` that is nothing.
    std::fs::create_dir(real.join("deeper")).unwrap();
    for name in [alias.join("config.toml"), real.join("deeper").join("..").join("config.toml"), real.join(".").join("config.toml")] {
        assert_eq!(target::identity(&name).as_deref(), Some(here.as_str()), "{}", name.display());
    }
    // Another file in the same folder, and the same name in another folder, are other places.
    std::fs::write(real.join("other.toml"), "").unwrap();
    for name in [real.join("other.toml"), real.join("deeper").join("config.toml"), alias.join("deeper").join("config.toml")] {
        assert_ne!(target::identity(&name).as_deref(), Some(here.as_str()), "{}", name.display());
    }
}

#[test]
fn a_file_that_is_not_there_has_the_place_it_would_have_and_none_of_another_file() {
    let real = world();
    let alias = alias_of(&real);
    let would = target::identity(&real.join("new.toml")).expect("its folder is there");
    assert_eq!(target::identity(&alias.join("new.toml")).as_deref(), Some(would.as_str()), "through a link to the folder");
    assert_ne!(target::identity(&real.join("config.toml")).as_deref(), Some(would.as_str()), "a file that is there is another place");
    // Below folders that are not there either, the names are put back as they were said, under the first folder that is there.
    let deep = target::identity(&real.join("a").join("b").join("config.toml")).expect("the first folder that is there gives the place");
    assert_eq!(target::identity(&alias.join("a").join("b").join("config.toml")).as_deref(), Some(deep.as_str()));
    assert_ne!(target::identity(&real.join("a").join("c").join("config.toml")).as_deref(), Some(deep.as_str()));
    assert!(!real.join("new.toml").exists() && !real.join("a").exists(), "nothing is made to find a place");
}

#[test]
fn a_name_that_is_not_whole_is_the_place_it_reaches_from_where_the_program_is() {
    let said = Path::new("no-such-folder-of-the-tests").join("config.toml");
    let whole = std::env::current_dir().expect("the program is in a folder").join(&said);
    assert!(target::identity(&said).is_some());
    assert_eq!(target::identity(&said), target::identity(&whole));
}

#[test]
fn the_same_folders_and_name_on_another_volume_are_another_file() {
    let file = world().join("config.toml");
    let here = target::identity(&file).expect("a place");
    assert!(target::belongs_to(&serde_json::json!({ "target": here }), &file));
    assert!(!target::belongs_to(&serde_json::json!({ "target": on_another_volume(&here) }), &file), "only the volume differs, and that is another file");
}

#[test]
fn a_name_that_is_not_unicode_has_no_place_and_no_record_is_for_it() {
    let real = world();
    let odd = real.join(not_unicode());
    assert_eq!(target::identity(&odd), None);
    let record = serde_json::json!({ "target": target::identity(&real.join("config.toml")) });
    assert!(!target::belongs_to(&record, &odd), "a place that cannot be told is not any place");
}

#[test]
fn a_record_belongs_to_the_file_it_names_and_to_no_other() {
    let real = world();
    let file = real.join("config.toml");
    std::fs::write(real.join("other.toml"), "").unwrap();
    let (mine, theirs) = (target::identity(&file).unwrap(), target::identity(&real.join("other.toml")).unwrap());
    assert!(target::belongs_to(&serde_json::json!({ "target": mine }), &file));
    assert!(!target::belongs_to(&serde_json::json!({ "target": theirs }), &file));
    // A place that is not text, no place at all, and what is not a record: none is the file's.
    let odd = [
        serde_json::json!({ "target": 7 }),
        serde_json::json!({ "target": null }),
        serde_json::json!({ "target": [mine.clone()] }),
        serde_json::json!({ "target": "" }),
        serde_json::json!({ "version": 1 }),
        serde_json::json!([]),
        serde_json::json!("x"),
    ];
    for record in odd {
        assert!(!target::belongs_to(&record, &file), "{record}");
    }
    // What the record says of its place is not overruled by the older word for it.
    let both = serde_json::json!({ "target": theirs, "config": file.to_str().unwrap() });
    assert!(!target::belongs_to(&both, &file));
}

#[test]
fn a_record_of_an_earlier_cursio_is_for_the_file_whose_whole_path_it_names() {
    let real = world();
    let alias = alias_of(&real);
    let file = real.join("config.toml");
    let path = file.to_str().unwrap().to_string();
    let old = |config: &str| serde_json::json!({ "version": 1, "config": config, "after": "0", "items": [] });
    assert!(target::belongs_to(&old(&path), &file));
    assert!(target::belongs_to(&old(&path), &alias.join("config.toml")), "the same file by another name");
    assert!(!target::belongs_to(&old(real.join("other.toml").to_str().unwrap()), &file));
    // A path that is not whole names no place, whichever file it is read from, and nor does one that has the letter of a lossy reading in it.
    for said in ["config.toml", "", "~/config.toml"] {
        assert!(!target::belongs_to(&old(said), &file), "{said:?}");
    }
    assert!(!target::belongs_to(&old(&format!("{path}\u{fffd}")), &file));
}

#[cfg(windows)]
#[test]
fn windows_does_not_tell_the_case_or_the_slash_of_a_name_apart() {
    let real = world();
    let file = real.join("config.toml");
    let record = serde_json::json!({ "target": target::identity(&file) });
    // The whole path in capitals and with `/` between the folders is the same file on NTFS.
    let loud = PathBuf::from(file.to_string_lossy().to_uppercase().replace('\\', "/"));
    assert!(target::belongs_to(&record, &loud));
    // And so is a file that is not there yet, whatever the case of the name that is not there.
    let new = serde_json::json!({ "target": target::identity(&real.join("new.toml")) });
    assert!(target::belongs_to(&new, &real.join("NEW.TOML")));
}
