//! The pictures that the row of a read names (`read::judge`) when the name is a share or a device of Windows (the fourth pass of the hostile-agent audit): the title is what an agent wrote, and the word of the
//! module is that nothing is read from another computer, but the check of the file went to the network all the same, at each frame of a row that is open, and on the thread of the window.

use super::read::{Verdict, judge};
use super::*;

fn scratch(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("pictures-hostile-{name}"))
}

// Only the test of the namespace of devices, which a Windows has, writes a picture this way (a Unix build said `never used`).
#[cfg(windows)]
fn picture_at(path: &Path) {
    std::fs::write(path, crate::term_images::encode_uncompressed_png(30, 30, 6, &[200u8; 30 * 30 * 4]).unwrap()).unwrap();
}

/// A picture of the folder, named by the namespace of devices (`\\.\C:\...`), is a file of this computer that the disk answers for, so that what the row did with it is seen without the network: it was drawn. A
/// device is no place that a title may name (the row is to ask nothing of it), and the same file by its drive and by the long spelling is drawn as before. A Unix has no namespace of devices.
#[cfg(windows)]
#[test]
fn a_picture_named_by_the_namespace_of_devices_is_not_asked_for_and_the_same_one_by_a_drive_is_drawn() {
    let folder = scratch("device");
    picture_at(&folder.join("shot.png"));
    let plain = folder.join("shot.png").display().to_string();
    let device = format!(r"\\.\{plain}");
    assert!(Path::new(&device).is_file(), "{device} is the picture, by the namespace of devices");
    assert_eq!(judge(&device, Some(&folder), None, true, &|_| false), Verdict::Unavailable);
    assert_eq!(judge(&device, Some(&folder), None, true, &|_| true), Verdict::Unavailable, "nor where the place is one of the agent's own");
    for kept in [plain.clone(), format!(r"\\?\{plain}")] {
        assert!(matches!(judge(&kept, Some(&folder), None, true, &|_| false), Verdict::Draw(_)), "{kept}");
    }
}

/// A share of the network is as far: a name of a host and a share that no computer answers is `Unavailable` at once, whichever way it is spelled, and costs no wait (the disk, asked, takes the time that the network
/// takes to say that there is no such host, and the test is to say so at once). A Unix has no share: the names are not there, and the answer is the same.
#[test]
fn a_picture_named_by_a_share_that_is_not_the_folder_of_the_thread_is_not_asked_for() {
    let folder = scratch("share");
    let took = std::time::Instant::now();
    for name in [r"\\evil.example\share\shot.png", "//evil.example/share/shot.png", r"\\?\UNC\evil.example\share\shot.png"] {
        assert_eq!(judge(name, Some(&folder), None, true, &|_| true), Verdict::Unavailable, "{name}");
    }
    assert!(took.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "the names were asked of the disk for {:?}", took.elapsed());
}
