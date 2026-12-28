use super::*;
use std::fs;

fn bundle(app: &Path, version: &str) {
    let contents = app.join("Contents");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    fs::create_dir_all(contents.join("_CodeSignature")).unwrap();
    fs::write(contents.join("Info.plist"), format!(
        "<plist><dict><key>CFBundleIdentifier</key><string>{IDENTIFIER}</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"
    )).unwrap();
    fs::write(contents.join("MacOS/cursio"), version).unwrap();
    fs::write(contents.join("_CodeSignature/CodeResources"), format!("seal {version}")).unwrap();
}

#[test]
fn manual_rollback_cannot_race_a_writer_or_reuse_its_receipt() {
    let area = crate::testkit::scratch::Scratch::new("mac-rollback-integrity");
    let root = area.create();
    let app = root.join("Cursio.app");
    let copy = staged(root, &app, "v2").unwrap();
    bundle(&app, "v1");
    bundle(&copy, "v2");
    let digest = |app: &Path| ["MacOS/cursio", "Info.plist", "_CodeSignature/CodeResources"]
        .map(|name| crate::win_install::update_digest(&app.join("Contents").join(name)).unwrap());
    let original = digest(&app);
    let candidate = digest(&copy);
    let placed = replace_keeping(root, &app, "v2").unwrap();
    let writer = restart::turn(root).unwrap();
    assert!(undo(root, &app, "v2", &placed).is_err());
    assert_eq!(digest(&app), candidate);
    assert_eq!(digest(&placed.previous), original);
    drop(writer);
    undo(root, &app, "v2", &placed).unwrap();
    assert!(undo(root, &app, "v2", &placed).is_err());
    assert_eq!(digest(&app), original);
    assert_eq!(digest(&copy), candidate);
}

#[test]
fn a_successful_probe_cannot_approve_changed_bytes_or_discard_the_replacement() {
    let area = crate::testkit::scratch::Scratch::new("mac-probe-integrity");
    let root = area.create();
    let app = root.join("Cursio.app");
    let copy = staged(root, &app, "v2").unwrap();
    bundle(&app, "v1");
    bundle(&copy, "v2");
    let result = check(root, &app, "v2", 1, |program| {
        fs::write(program, b"v3").unwrap();
        Ok(Said { version: "v2".into(), wire: 1 })
    });
    assert!(result.is_err());
    assert_eq!(fs::read(copy.join("Contents/MacOS/cursio")).unwrap(), b"v3");
    assert_eq!(fs::read(app.join("Contents/MacOS/cursio")).unwrap(), b"v1");
}
