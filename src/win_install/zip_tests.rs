//! The zip of a release, opened into the folder of a build (build238, item 2): the zip is made by the test, byte by byte, because no program that makes zips will write the
//! paths of a hostile one. It is opened by the `tar` of the system, so this runs where that reads a zip: Windows and a Mac.

#![cfg(any(windows, target_os = "macos"))]

use super::*;
use crate::testkit::scratch::fresh;

fn le16(number: usize) -> [u8; 2] {
    (number as u16).to_le_bytes()
}

fn le32(number: u32) -> [u8; 4] {
    number.to_le_bytes()
}

/// The CRC-32 of some bytes, as a zip writes it.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A zip with these entries, each stored as it is, under the names exactly as given.
fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let (crc, size, offset) = (crc32(data), data.len() as u32, out.len() as u32);
        out.extend([&le32(0x0403_4b50)[..], &le16(20), &le16(0), &le16(0), &le16(0), &le16(0x21), &le32(crc), &le32(size), &le32(size), &le16(name.len()), &le16(0), name.as_bytes(), data].concat());
        central.extend(
            [
                &le32(0x0201_4b50)[..],
                &le16(20),
                &le16(20),
                &le16(0),
                &le16(0),
                &le16(0),
                &le16(0x21),
                &le32(crc),
                &le32(size),
                &le32(size),
                &le16(name.len()),
                &le16(0),
                &le16(0),
                &le16(0),
                &le16(0),
                &le32(0),
                &le32(offset),
                name.as_bytes(),
            ]
            .concat(),
        );
    }
    let (start, size) = (out.len() as u32, central.len() as u32);
    out.extend(central);
    out.extend([&le32(0x0605_4b50)[..], &le16(0), &le16(0), &le16(entries.len()), &le16(entries.len()), &le32(size), &le32(start), &le16(0)].concat());
    out
}

/// What is in a folder, by name, in order.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

/// The entries of the release zip of `version`, laid out as `release/windows/package.ps1` lays them out.
pub(crate) fn release(version: &str, program: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut entries: Vec<(String, Vec<u8>)> = ["cursio.cmd", "cursio-launch.exe", "current", "Read me first.txt"].iter().map(|name| (name.to_string(), format!("root {name}").into_bytes())).collect();
    entries.push((format!("{version}/{EXE}"), program.to_vec()));
    for name in ["LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt"] {
        entries.push((format!("{version}/{name}"), format!("licence {name}").into_bytes()));
    }
    entries
}

/// The zip of these entries, written as a file of `dir` under `name`.
pub(crate) fn write_zip(dir: &Path, name: &str, entries: &[(String, Vec<u8>)]) -> PathBuf {
    let borrowed: Vec<(&str, &[u8])> = entries.iter().map(|(name, data)| (name.as_str(), data.as_slice())).collect();
    let path = dir.join(name);
    std::fs::write(&path, zip_of(&borrowed)).unwrap();
    path
}

#[test]
fn a_release_zip_opens_into_the_folder_of_its_build_and_a_hostile_or_broken_one_leaves_nothing_behind() {
    let world = fresh("win-install-zip");
    let root = world.join("Programs").join("Cursio");
    let install = Install::at(&root);
    let program: Vec<u8> = (0..70_000u32).map(|at| (at.wrapping_mul(2_654_435_761) >> 24) as u8).collect();

    // The zip of a release: the folder of the build holds the program and the three licence files, and what is at the root of the zip (the launcher, the small program,
    // the pointer, the words) is written nowhere: an update from a window replaces none of them.
    let zip = write_zip(&world, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", &program));
    let exe = install.stage_zip("9.9.9", &zip).expect("a release zip opens");
    assert_eq!(exe, root.join("9.9.9").join(EXE));
    assert_eq!(std::fs::read(&exe).unwrap(), program, "the program is the bytes of the zip");
    assert_eq!(names(&root.join("9.9.9")), [".kept", "LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", "cursio.exe"]);
    assert_eq!(names(&root), ["9.9.9"], "no launcher, no pointer, no words at the root, and the folder of the try is gone");
    assert_eq!(install.versions(), ["9.9.9"]);

    // A build that is there is never written over (it may be running): the zip of the same build is refused and the folder is as it was.
    let again = install.stage_zip("9.9.9", &zip).unwrap_err();
    assert_eq!(again.kind(), io::ErrorKind::AlreadyExists, "{again}");
    assert_eq!(std::fs::read(&exe).unwrap(), program);
    assert_eq!(names(&root), ["9.9.9"]);

    // A path that leaves the folder, an absolute one, a drive, a stream, a back slash, another folder: each refuses the WHOLE zip, with nothing written, not in the
    // folder of the builds and not beside it, where `..` would have put it.
    let before = names(&world);
    for (at, hostile) in ["../escaped.txt", "9.9.8/../../escaped.txt", "/escaped.txt", "C:/escaped.txt", "9.9.8/cursio.exe:stream", "9.9.8\\..\\..\\escaped.txt", "other/cursio.exe", "9.9.8/NUL", "9.9.8/ends.", "9.9.8/\u{e9}.txt"].iter().enumerate() {
        let mut entries = release("9.9.8", &program);
        entries.push((hostile.to_string(), b"hostile".to_vec()));
        let zip = write_zip(&world, &format!("hostile-{at}.zip"), &entries);
        let refused = install.stage_zip("9.9.8", &zip).unwrap_err();
        assert!(refused.to_string().contains("zip"), "{hostile:?}: {refused}");
        assert_eq!(names(&root), ["9.9.9"], "{hostile:?} wrote something into the folder of the builds");
        assert!(!world.join("escaped.txt").exists() && !root.join("escaped.txt").exists(), "{hostile:?} wrote outside its folder");
        std::fs::remove_file(&zip).unwrap();
    }
    assert_eq!(names(&world), before, "nothing else came beside the builds either");

    // A zip that names no program, and one that names the wrong build, are refused as well.
    let no_program: Vec<(String, Vec<u8>)> = release("9.9.8", &program).into_iter().filter(|(name, _)| !name.ends_with(EXE)).collect();
    assert!(install.stage_zip("9.9.8", &write_zip(&world, "no-program.zip", &no_program)).is_err());
    assert!(install.stage_zip("9.9.8", &write_zip(&world, "wrong-build.zip", &release("9.9.7", &program))).is_err());
    assert_eq!(names(&root), ["9.9.9"]);

    // A zip whose names are plain and that cannot be opened to the end (a file, and then a path through that file) is half opened by the system's `tar`: what was written is
    // taken away with the folder of the try, and no folder of a build is left.
    let half = write_zip(&world, "half.zip", &[("9.9.7/cursio.exe".to_string(), program.clone()), ("9.9.7/a".to_string(), b"a file".to_vec()), ("9.9.7/a/b".to_string(), b"under a file".to_vec())]);
    let broken = install.stage_zip("9.9.7", &half).unwrap_err();
    assert!(broken.to_string().starts_with("tar could not unpack the zip"), "the system's tar is what stopped it, after it had written the first two, and it was the writing and not the reading that failed: {broken}");
    assert_eq!(names(&root), ["9.9.9"], "a half opened zip leaves no folder of a build, and no folder of the try");
    assert_eq!(install.versions(), ["9.9.9"]);

    // A zip that is cut short cannot be read to the end: where it is the list that `tar` cannot make, that is said as reading, and where the list is made and the opening fails, as opening.
    let whole = std::fs::read(write_zip(&world, "whole.zip", &release("9.9.6", &program))).unwrap();
    let cut = world.join("cut.zip");
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    let cut_short = install.stage_zip("9.9.6", &cut).unwrap_err().to_string();
    assert!(cut_short.starts_with("tar could not read the zip") || cut_short.starts_with("tar could not unpack the zip"), "{cut_short}");
    assert_eq!(names(&root), ["9.9.9"], "a zip that is cut leaves no folder of a build, and no folder of the try");

    // The build that was kept is untouched by all of it.
    assert_eq!(std::fs::read(&exe).unwrap(), program);
}
