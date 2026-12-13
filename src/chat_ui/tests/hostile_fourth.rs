//! The files that the field offers (`derive_suggestions`) when a call names a share or a device of Windows (the fourth pass of the hostile-agent audit): at every update of the Thread the disk is
//! asked whether each file that a call named is there, and a path that an agent wrote is no reason to go to the network with the name of the person, or to wait for it on the thread of the window.

use super::*;

/// A log of the folder with one read for each of the paths, which are what its call names in its details.
fn log_of(folder: &Path, paths: &[String]) -> chat::ChatLog {
    let mut log = chat::ChatLog { cwd: folder.to_string_lossy().into_owned(), ..Default::default() };
    for (ix, path) in paths.iter().enumerate() {
        let id = format!("t{ix}");
        log.apply(chat::Event::ToolBegan { id: id.clone(), title: "Read".into(), kind: "read".into(), parent: None, agent: None, args: None });
        log.apply(chat::Event::ToolEnded { id, title: "Read".into(), ok: true, details: vec![Detail::File(path.clone())], stopped: false });
    }
    log
}

/// A file of this computer that is there under another name: `win.ini` of the folder of Windows, in the namespace of devices (`\\.\C:\WINDOWS\win.ini`), which a share and a pipe are in as well. The disk says yes
/// to it, so that what the window did with it is seen without the network: it was asked, and offered. A Unix has no namespace of devices, and a path of that look is a name that is not there.
#[cfg(windows)]
#[test]
fn a_file_that_is_named_by_the_namespace_of_devices_is_not_asked_for_and_not_offered() {
    let root = std::env::var("SystemRoot").expect("a Windows has its own folder");
    let device = format!(r"\\.\{root}\win.ini");
    assert!(Path::new(&device).is_file(), "{device} is win.ini by the namespace of devices");
    let folder = crate::testkit::scratch::fresh_project("suggest-device");
    let (files, _) = derive_suggestions(&log_of(&folder, std::slice::from_ref(&device)));
    assert!(files.is_empty(), "a path of the namespace of devices is not offered, as the disk is not asked about it: {files:?}");
    // The same file in the spelling of a drive, and in the long one, is a file of this computer and is offered, as before (one at a time: the two are one file for the field).
    for kept in [format!(r"{root}\win.ini"), format!(r"\\?\{root}\win.ini")] {
        let (files, _) = derive_suggestions(&log_of(&folder, std::slice::from_ref(&kept)));
        assert_eq!(files.as_slice(), std::slice::from_ref(&kept));
    }
}

/// A share of the network is as far, and nothing is asked of the folder that is not one: a path of two names after `\\` that no computer answers is not offered, and costs no wait (the test would hang for the
/// time of the network's own time-out if the disk were asked, and it is said at once by the words of the path).
#[test]
fn a_path_of_a_share_that_is_not_the_folder_of_the_thread_is_not_offered() {
    let folder = crate::testkit::scratch::fresh_project("suggest-share");
    let paths: Vec<String> = [r"\\evil.example\share\a.rs", "//evil.example/share/a.rs", r"\\?\UNC\evil.example\share\a.rs"].iter().map(|path| path.to_string()).collect();
    let took = std::time::Instant::now();
    let (files, _) = derive_suggestions(&log_of(&folder, &paths));
    assert!(files.is_empty(), "{files:?}");
    // A Unix has no share: the names are not there. What is told is that the answer was given without waiting on a network that is not there.
    assert!(took.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "the paths were asked of the disk for {:?}", took.elapsed());
}
