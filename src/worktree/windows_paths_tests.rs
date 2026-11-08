//! A path that is typed from the home folder (`~/code`, and `~\code` on Windows) is the place of that name below the home folder, with one kind
//! of separator in it; and a place below the home folder is said back as `~/` and its names with `/` between them.

use super::*;

#[test]
fn a_path_from_the_home_folder_is_the_place_below_it_and_a_place_below_it_is_said_from_it() {
    let home = Path::new(if cfg!(windows) { r"C:\Users\me" } else { "/home/me" });
    let below = |names: &[&str]| names.iter().fold(home.to_path_buf(), |path, name| path.join(name)).to_string_lossy().into_owned();
    assert_eq!(expand("~/code/app", Some(home)), below(&["code", "app"]));
    assert_eq!(expand("~", Some(home)), home.to_string_lossy());
    assert_eq!(expand("code/app", Some(home)), "code/app");
    assert_eq!(expand("~/code", None), "~/code");
    assert_eq!(shown(&home.join("code").join("app"), Some(home)), "~/code/app");
    assert_eq!(shown(home, Some(home)), "~");
}

#[test]
#[cfg(windows)]
fn a_windows_path_from_the_home_folder_is_typed_with_either_slash_and_said_with_slashes() {
    let home = Path::new(r"C:\Users\Иван");
    assert_eq!(expand(r"~\Проекты\app", Some(home)), r"C:\Users\Иван\Проекты\app");
    assert_eq!(expand("~/Проекты/app", Some(home)), r"C:\Users\Иван\Проекты\app");
    assert_eq!(shown(&home.join("Проекты").join("app"), Some(home)), "~/Проекты/app");
}
