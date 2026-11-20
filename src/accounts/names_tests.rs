//! The names of accounts that a system reads as another folder than the one they say: an account is a folder under `<base>/<agent>/<name>` that holds the agent's login, and
//! a removal takes the whole folder. Every file is in a folder of the test's own.

use super::*;

#[test]
fn windows_reads_a_name_that_ends_with_a_dot_as_the_folder_without_it_and_a_device_as_no_folder() {
    for name in ["...", "....", "work.", "work..", "a.b.", "NUL", "nul", "Con", "com1", "LPT9", "nul.txt", "aux.x"] {
        let said = valid_profile_name_on(name, true).unwrap_err();
        assert!(said.contains("Windows"), "{name}: {said}");
        assert!(valid_profile_name_on(name, false).is_ok(), "{name} is a name where the system keeps it as it is");
    }
    for name in ["work", "a.b", ".hidden", "x-1", "x_1", "com10", "console", "nully", "lpt", "com", "c0m1"] {
        assert_eq!(valid_profile_name_on(name, true), Ok(name), "{name} is an ordinary name there too");
    }
}

/// On Windows `...` is the folder that holds the accounts of the agent (the system drops the dots at the end of a name), and `work.` is the folder `work`: an account of
/// such a name that was added and then removed took every account of the agent with it, and one that was added shared the login of another.
#[cfg(windows)]
#[test]
fn an_account_called_by_dots_cannot_be_made_and_so_cannot_take_the_others_with_it() {
    let base = crate::atomic_file::kit::folder("accounts-dots");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    let login = profile_dir_in(&base, Product::Claude, "work").join("login.txt");
    std::fs::write(&login, "kept").unwrap();
    for name in ["...", "work."] {
        add_in(&base, Product::Claude, name, 101).unwrap_err();
        add_in_a_click(&base, Product::Claude, name, 101).unwrap_err();
        use_profile_in(&base, Product::Claude, name, 101).unwrap_err();
        remove_in_a_click(&base, Product::Claude, name).unwrap_err();
    }
    assert_eq!(std::fs::read_to_string(&login).unwrap(), "kept", "the login of the account that is there is where it was");
    let names: Vec<String> = list_in(&base, Some(Product::Claude), 101).into_iter().map(|info| info.profile).collect();
    assert_eq!(names, ["work"]);
    let _ = std::fs::remove_dir_all(&base);
}
