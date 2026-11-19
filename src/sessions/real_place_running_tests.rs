//! The folders of a project that the agents that run may say they are in, and the one that the system says the project is in, which is not asked for a folder that names a device
//! or a share of Windows (b2834 c; `sessions::real_place`). The folder here is a device's spelling of a folder of this computer, so that nothing but this computer is asked.

use super::*;

#[test]
fn the_roots_of_a_project_that_is_spelled_as_a_device_are_that_spelling_and_not_the_place_that_the_system_says_it_is() {
    let scratch = crate::testkit::scratch::Scratch::new("running-roots");
    let real = crate::os_fs::canonical(scratch.create()).unwrap();
    // `\\?\C:\...` is a spelling of the folder that names a device on Windows; a Unix has no such name, and `//tmp/...` is the same folder there.
    let spelled = if cfg!(windows) { PathBuf::from(format!(r"\\?\{}", real.display())) } else { PathBuf::from(format!("/{}", real.display())) };
    let roots = roots_of(&spelled);
    if cfg!(windows) {
        assert_eq!(roots, vec![spelled], "the system was asked where the folder is");
    } else {
        assert!(roots.contains(&real), "a Unix asks, as it always did: {roots:?}");
    }
    assert!(roots_of(&real).contains(&real));
}
