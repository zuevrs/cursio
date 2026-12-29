use super::*;
use std::fs;

#[test]
fn refusal_holds_the_writer_and_restores_both_records_and_the_original_executable() {
    let area = crate::testkit::scratch::Scratch::new("win-rollback-integrity");
    let root = area.create();
    for version in ["r1", "r2", "r3"] {
        fs::create_dir(root.join(version)).unwrap();
        fs::write(root.join(version).join(EXE), format!("signed build {version}")).unwrap();
    }
    fs::write(root.join(STUB), b"launcher").unwrap();
    fs::write(root.join(CURRENT), b"r2\r\n").unwrap();
    fs::write(root.join(PREVIOUS), b"r2\r\nr1\r\n").unwrap();
    let exe = root.join("r2").join(EXE);
    let original = update_digest(&exe).unwrap();
    let install = beside::install_around(&exe).unwrap();
    let before = beside::pointers(&install);
    let (restart, _) = beside::begin_restart(&install, "r3").unwrap();
    assert!(matches!(Install::at(root).writer(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    assert!(beside::begin_restart(&install, "r3").is_err());
    assert_eq!(install.current().as_deref(), Some("r3"));
    restart.give_back().unwrap();
    restart.give_back().unwrap();
    assert_eq!(beside::pointers(&install), before);
    assert_eq!(update_digest(&exe).unwrap(), original);
    drop(restart);
    assert!(install.writer().is_ok());
}

#[test]
fn same_length_corruption_changes_the_archive_digest() {
    let area = crate::testkit::scratch::Scratch::new("win-update-digest");
    let zip = area.create().join("release.zip");
    let mut bytes = vec![3; 65537];
    fs::write(&zip, &bytes).unwrap();
    let before = update_digest(&zip).unwrap();
    bytes[65536] = 4;
    fs::write(&zip, bytes).unwrap();
    assert_ne!(update_digest(&zip).unwrap(), before);
}
