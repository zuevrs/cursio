//! The files that an agent asks the window to read (`project::inside`, which `cursio project read` and `ls` go through) when the path is a share or a device of Windows (the fourth pass of the hostile-agent audit):
//! the path is what an agent wrote, and the disk was asked about it (where does it lead) before the words of it were held against the project: for a share that is the network, with the name of the person, to be told
//! after that the path is outside the project. An agent that cannot reach the network itself could have the window do it.

use super::*;

/// A file of the project, named by the namespace of devices (`\\.\C:\...`), is a file of this computer that the disk answers for, so that what was done with the name is seen without the network: it was read. A
/// device is no place that a path of an agent may name, whatever file it leads to, and is refused in the words of a path outside the project; the same file by its name and by its drive is read as before. A
/// Unix has no namespace of devices.
#[cfg(windows)]
#[test]
fn a_file_of_the_project_that_is_named_by_the_namespace_of_devices_is_refused_and_by_its_drive_is_read() {
    let root = crate::testkit::scratch::fresh("project-device");
    std::fs::write(root.join("a.rs"), "fn a() {}\n").unwrap();
    let device = format!(r"\\.\{}", root.join("a.rs").display());
    assert!(Path::new(&device).is_file(), "{device} is the file, by the namespace of devices");
    let said = inside(&root, &device).expect_err("a device is no place of the project");
    assert!(said.contains("outside the project"), "{said}");
    assert!(inside(&root, "a.rs").is_ok());
    assert!(inside(&root, &root.join("a.rs").to_string_lossy()).is_ok(), "by its drive");
}

/// A share is as far: a name of a host and a share that no computer answers is refused at once, whichever way it is spelled (the disk, asked, takes the time that the network takes to say that there is no such
/// host). A Unix has no share: the names are not there, and the answer is the same.
#[test]
fn a_share_that_is_not_the_project_is_refused_at_once() {
    let root = crate::testkit::scratch::fresh("project-share");
    let took = std::time::Instant::now();
    for name in [r"\\evil.example\share\a.rs", "//evil.example/share/a.rs", r"\\?\UNC\evil.example\share\a.rs"] {
        assert!(inside(&root, name).is_err(), "{name}");
    }
    assert!(took.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "the names were asked of the disk for {:?}", took.elapsed());
}
