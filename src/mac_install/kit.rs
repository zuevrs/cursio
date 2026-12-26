//! Tests only: the stand-ins that the tests of the update of a Mac share. `hdiutil` puts the files of a folder at the mount point and takes them away at the detach, `ditto` copies, and an image is a folder next
//! to a file that stands for the dmg. Every call is written to a log that the test reads, and what a stand-in refuses or leaves half done is the test's own. Nothing here opens a real image or starts a program
//! of the system but `sh` and the tools that a script of `sh` needs.

use crate::testkit::stage::executable;
use std::path::{Path, PathBuf};

/// A string as one word of a script of `sh`.
pub(crate) fn sq(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

/// How a stand-in `hdiutil` behaves.
#[derive(Clone, Copy)]
pub(crate) struct Hdiutil {
    /// The attach is refused, with the words of a system that cannot read the file.
    pub(crate) refuses: bool,
    /// How many of the tries to detach (a `-force` one excepted) say that the image is busy.
    pub(crate) busy: u32,
}

/// How a stand-in `ditto` behaves.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Ditto {
    Copies,
    /// Leaves half of the app and says that the disk is full.
    Full,
    /// Leaves half of the app and says something else.
    Fails,
}

/// A stand-in `hdiutil`: `attach ... -mountpoint MOUNT DMG` puts the files of the folder `DMG.contents` at MOUNT, and `detach MOUNT` takes them away again (the folder stays, as a mount point does). Every call is
/// written to `log`.
pub(crate) fn hdiutil(path: &Path, log: &Path, how: Hdiutil) -> PathBuf {
    let (counter, log) = (path.with_extension("count"), sq(log));
    let refuses = if how.refuses { "echo 'hdiutil: attach failed - no mountable file systems' >&2; exit 1" } else { "true" };
    executable(
        path,
        format!(
            "#!/bin/sh\necho \"hdiutil $*\" >> {log}\nverb=$1\nshift\ncase \"$verb\" in\nattach)\n  {refuses}\n  mount=; dmg=\n  while [ $# -gt 0 ]; do\n    \
             case \"$1\" in -mountpoint) mount=$2; shift ;; -*) ;; *) dmg=$1 ;; esac\n    shift\n  done\n  cp -R \"$dmg.contents/.\" \"$mount/\" || exit 1\n  ;;\n\
             detach)\n  force=no; for a in \"$@\"; do [ \"$a\" = -force ] && force=yes; done\n  n=$(cat {counter} 2>/dev/null || echo 0); n=$((n+1)); echo $n > {counter}\n  \
             if [ $force = no ] && [ $n -le {busy} ]; then echo 'hdiutil: could not unmount - resource busy' >&2; exit 16; fi\n  find \"$1\" -mindepth 1 -delete\n  ;;\nesac\n",
            counter = sq(&counter),
            busy = how.busy,
        ),
    )
}

pub(crate) fn ditto(path: &Path, log: &Path, how: Ditto) -> PathBuf {
    let log = sq(log);
    let tail = match how {
        Ditto::Copies => "cp -R \"$1\" \"$2\"".to_string(),
        Ditto::Full => "mkdir -p \"$2\" && echo half > \"$2/half\"; echo 'ditto: /private/x: No space left on device' >&2; exit 1".to_string(),
        Ditto::Fails => "mkdir -p \"$2\" && echo half > \"$2/half\"; echo \"ditto: Cannot get the real path for source\" >&2; exit 1".to_string(),
    };
    executable(path, format!("#!/bin/sh\necho \"ditto $*\" >> {log}\n{tail}\n"))
}

/// What an image holds: the apps named in `apps`, each with a plist and a program; the usual link to `/Applications`, and the folders that the system puts in a volume.
pub(crate) fn image_with(dmg: &Path, apps: &[&str]) {
    let contents = PathBuf::from(format!("{}.contents", dmg.display()));
    std::fs::create_dir_all(&contents).unwrap();
    for app in apps {
        let program = contents.join(app).join("Contents").join("MacOS").join("cursio");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, format!("the program of {app}")).unwrap();
        std::fs::write(contents.join(app).join("Contents").join("Info.plist"), "the plist").unwrap();
    }
    std::os::unix::fs::symlink("/Applications", contents.join("Applications")).unwrap();
    std::fs::create_dir_all(contents.join(".fseventsd")).unwrap();
    std::fs::write(contents.join(".fseventsd").join("note"), b"x").unwrap();
    std::fs::create_dir_all(contents.join(".hidden.app").join("Contents")).unwrap();
    std::fs::write(dmg, b"not really a disk image").unwrap();
}

/// An app for the tests that go the whole way: the plist that `bundle.sh` writes (`version`, the identifier of Cursio) and a program that answers `--version` and `--wire` as a build does, with
/// `wire` for its language.
pub(crate) fn put_app(folder: &Path, name: &str, version: &str, wire: u32) {
    let app = folder.join(name);
    std::fs::create_dir_all(app.join("Contents").join("MacOS")).unwrap();
    std::fs::write(
        app.join("Contents").join("Info.plist"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n    <key>CFBundleIdentifier</key><string>{}</string>\n    <key>CFBundleExecutable</key><string>cursio</string>\n    \
             <key>CFBundleShortVersionString</key><string>{version}</string>\n    <key>CFBundleVersion</key><string>{version}</string>\n</dict>\n</plist>\n",
            super::IDENTIFIER
        ),
    )
    .unwrap();
    executable(
        &app.join("Contents").join("MacOS").join("cursio"),
        format!("#!/bin/sh\ncase \"$1\" in\n  --version) echo 'cursio {version}' ;;\n  --wire) echo {wire} ;;\nesac\n"),
    );
}

/// The image boundary is a folder beside the signed three-byte fixture. Only the fake bundle's programs run.
pub(crate) fn restart_after_failure(root: &Path, dmg: &Path, version: &str, fetch_again: impl Fn()) {
    use super::{Programs, check, pending_file, relaunch, replace_keeping, stage, staged, still_stands, take_note};
    use crate::update_tried;
    use crate::win_install::says::{self, Language};
    use std::fs;
    use std::time::{Duration, Instant};

    let base = root.parent().unwrap();
    let app = base.join("Test Apps").join("Cursio.app");
    let program = |place: &Path| place.join("Contents/MacOS/cursio");
    let old = "9.9.8";
    put_app(app.parent().unwrap(), "Cursio.app", old, 7);
    let source = PathBuf::from(format!("{}.contents", dmg.display()));
    put_app(&source, "Cursio.app", version, 7);
    let log = base.join("copies");
    let opened = base.join("opened");
    let done = base.join("done");
    let mut tools = Programs {
        hdiutil: hdiutil(&base.join("attach"), &log, Hdiutil { refuses: false, busy: 0 }),
        ditto: ditto(&base.join("copy"), &log, Ditto::Full),
        open: executable(&base.join("open"), format!("#!/bin/sh\n\"$2/Contents/MacOS/cursio\" --version >> {}\n", sq(&opened))),
        sh: executable(&base.join("helper"), format!("#!/bin/sh\n/bin/sh \"$@\" && echo ok > {}\n", sq(&done))),
        detach_pause: Duration::from_millis(1),
    };
    let copy = staged(root, &app, version).unwrap();
    assert!(stage(&tools, root, &app, version, dmg).is_err());
    assert!(!copy.exists());
    assert_eq!(says::version_of(&program(&app)).unwrap(), old);
    tools.ditto = ditto(&base.join("copy-ok"), &log, Ditto::Copies);
    stage(&tools, root, &app, version, dmg).unwrap();
    executable(&program(&copy), "#!/bin/sh\necho cursio 9.9.7\n".to_string());
    assert!(check(root, &app, version, 7, says::ask).is_err());
    assert!(!copy.exists());

    let tried = root.join("tried");
    let other = base.join("Another assistant");
    put_app(&other, "Cursio.app", version, 7);
    let sibling = other.join("Cursio.app");
    let other_tried = other.join("tried");
    update_tried::mark_at(&other_tried, old);
    let wait = |file: &Path| {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while !fs::read_to_string(file).is_ok_and(|s| s.ends_with('\n')) {
            assert!(Instant::now() < until, "{}", file.display());
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    for retry in [false, true] {
        assert_eq!(stage(&tools, root, &app, version, dmg).unwrap(), copy);
        assert_eq!(check(root, &app, version, 7, says::ask).unwrap().language, Language::Same);
        still_stands(&app, old).unwrap();
        let replaced = replace_keeping(root, &app, version).unwrap();
        update_tried::mark_at(&tried, version);
        let mut child = std::process::Command::new("/usr/bin/true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        relaunch::spawn(&tools, pid, root, &app, version, &replaced, if retry { 10 } else { 0 }).unwrap();
        if retry {
            wait(&opened);
            let running = says::ask(&program(&app)).unwrap();
            assert_eq!((running.version.as_str(), running.wire), (version, 7));
            assert!(!relaunch::acknowledge(root, version, || super::running::bundle_of(&program(&sibling))));
            assert!(!super::came_up(root, version));
            assert!(!relaunch::acknowledge(root, old, || Some(app.clone())));
            assert!(relaunch::acknowledge(root, &running.version, || super::running::bundle_of(&program(&app))));
            update_tried::reached_at(&tried, &running.version);
        }
        wait(&done);
        assert!(!pending_file(root).exists());
        if !retry {
            assert_eq!(fs::read_to_string(&opened).unwrap(), format!("cursio {version}\ncursio {old}\n"));
            assert_eq!(relaunch::note_for(root, || Some(app.clone())).unwrap().0, version);
            assert_eq!(says::version_of(&program(&app)).unwrap(), old);
            update_tried::reached_at(&tried, old);
            assert!(update_tried::blocks(update_tried::read_at(&tried).as_deref(), version));
            fs::remove_file(&opened).unwrap();
            fs::remove_file(&done).unwrap();
            fetch_again();
        } else {
            assert_eq!(fs::read_to_string(&opened).unwrap(), format!("cursio {version}\n"));
            assert_eq!(says::version_of(&program(&replaced.previous)).unwrap(), old);
            assert_eq!(update_tried::read_at(&tried), None);
            assert_eq!(update_tried::read_at(&other_tried).as_deref(), Some(old));
            assert_eq!(take_note(root), None);
        }
    }
}
