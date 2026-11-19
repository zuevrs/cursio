//! A diff that names a share or a device of Windows (the fourth pass of the hostile-agent audit): the path of a hunk is what an agent wrote, and the press on `Accept`, `Reject` or `Undo` asked the disk about it (is it
//! a link, where does it lead) before the words of it were held against the folder. For a share that is the network, with the name of the person, to be told after that the path is outside the folder.

use super::*;

/// The hunk that adds the line `two` to a file that has `one` in it, for the file that a call of the agent names `path`.
fn hunk_of(path: &str) -> ToolHunk {
    hunks_from_details(Some(path), &[Detail::Same("one".into()), Detail::Added("two".into())]).remove(0)
}

/// A file of the folder, named by the namespace of devices (`\\.\C:\...`), is a file of this computer that the disk answers for, so that what was done with the path is seen without the network: the hunk was applied to
/// it. A device is no place that a diff may name, whatever file it leads to, and is refused in the words of a path outside the folder; the same file by its drive is applied as before. A Unix has no namespace of devices.
#[cfg(windows)]
#[test]
fn a_hunk_that_names_its_file_by_the_namespace_of_devices_is_refused_and_by_its_drive_is_applied() {
    let dir = crate::testkit::scratch::fresh("hunk-device");
    let file = dir.join("a.txt");
    std::fs::write(&file, "one\n").unwrap();
    let device = format!(r"\\.\{}", file.display());
    assert!(std::path::Path::new(&device).is_file(), "{device} is the file, by the namespace of devices");
    for name in [device.clone(), format!("`{device}`")] {
        for (what, answer) in [("apply", apply_hunk(&dir, None, &hunk_of(&name), false)), ("revert", revert_hunk(&dir, None, &hunk_of(&name)))] {
            let said = answer.expect_err(what);
            assert!(said.contains("outside the folder"), "{what} {name}: {said}");
        }
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\n", "the file is not touched");
    apply_hunk(&dir, None, &hunk_of(&file.display().to_string()), false).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\ntwo\n");
}

/// A share is as far: a path of a host and a share that no computer answers is refused at once, whichever way it is spelled and quoted, and costs no wait (the disk, asked, takes the time that the network takes to say
/// that there is no such host). A Unix has no share: the names are not there, and the answer is the same.
#[test]
fn a_hunk_that_names_a_share_is_refused_at_once() {
    let dir = crate::testkit::scratch::fresh("hunk-share");
    let took = std::time::Instant::now();
    for name in [r"\\evil.example\share\a.txt", "//evil.example/share/a.txt", r"\\?\UNC\evil.example\share\a.txt", r"`\\evil.example\share\a.txt`"] {
        assert!(apply_hunk(&dir, None, &hunk_of(name), false).is_err(), "apply {name}");
        assert!(revert_hunk(&dir, None, &hunk_of(name)).is_err(), "revert {name}");
    }
    assert!(took.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "the names were asked of the disk for {:?}", took.elapsed());
}
