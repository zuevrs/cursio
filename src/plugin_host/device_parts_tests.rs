//! A picture path that has a part that Windows keeps for a device is refused as `library::check_name` refuses it (b4886).

use super::backgrounds::picture_path_problem_on;
use super::*;

#[test]
fn a_picture_whose_path_has_a_part_that_windows_keeps_for_a_device_is_refused_there_and_only_there() {
    for path in ["CON.png", "con.png", "pictures/nul.webp", "aux/sky.png", "pictures/COM1.jpg", "lpt9.png", "pictures/Prn.txt.png"] {
        let why = picture_path_problem_on(path, true).unwrap_or_else(|| panic!("{path} is a device of Windows and no file"));
        assert!(why.contains("Windows keeps for a device"), "{path}: {why}");
        assert_eq!(picture_path_problem_on(path, false), None, "{path}: another system can have a file of that name");
    }
    // Names that only begin like one are plain names, and so are the ones with the digit out of range.
    for path in ["console.png", "pictures/null.png", "com10.png", "com.png", "auxiliary/sky.png", "sky.png"] {
        assert_eq!(picture_path_problem_on(path, true), None, "{path}");
    }
    // The rule that was there stands whichever system: the way a path is written.
    assert_eq!(picture_path_problem_on("../sky.png", true), Some("must not use `.` or `..`: a picture lies below the plugin's folder"));
    assert_eq!(backgrounds::picture_path_problem("pictures/sky.png"), None);
}
