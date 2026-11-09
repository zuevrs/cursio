//! Tests only: whether this machine lets a program make a symbolic link, for the tests that need one.
//!
//! A Unix always does. A Windows refuses with error 1314 (`ERROR_PRIVILEGE_NOT_HELD`, "A required privilege is not held by the client") unless Developer Mode is on
//! or the program runs as an administrator. A test that needs a link (the set-up of an agent in a throwaway home links the skill, and so does the install of one)
//! asks `allowed` first and, where the machine refuses, says so in one line and returns instead of failing. Where the privilege is there it runs as it always did.

/// The error of a Windows that is told to make a link and may not: `ERROR_PRIVILEGE_NOT_HELD`.
const PRIVILEGE_NOT_HELD: i32 = 1314;

/// Whether `error` is the refusal to make a link for the lack of the privilege (and no other trouble, such as a folder that is not there).
#[cfg(any(windows, test))]
pub fn is_refusal(error: &std::io::Error) -> bool {
    error.raw_os_error() == Some(PRIVILEGE_NOT_HELD)
}

/// Whether this machine lets a program make a link: a Unix always; a Windows is asked once, by making a link to a folder in the test's own temp folder.
/// A trouble that is not the refusal (the folder cannot be made) is not an answer, and the tests go on to say what they find.
fn here() -> bool {
    #[cfg(windows)]
    {
        static ALLOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ALLOWED.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("cursio-link-probe-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            if std::fs::create_dir_all(dir.join("target")).is_err() {
                return true;
            }
            let made = std::os::windows::fs::symlink_dir(dir.join("target"), dir.join("link"));
            let _ = std::fs::remove_dir_all(&dir);
            !made.as_ref().err().is_some_and(is_refusal)
        })
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// True when the test may go on and make its link. Where the machine refuses one it is false, after one line on the error stream that says which test
/// is left undone and why, and the test returns:
///
/// ```ignore
/// if !crate::testkit::links::allowed() { return; }
/// ```
pub fn allowed() -> bool {
    if here() {
        return true;
    }
    let test = std::thread::current().name().map_or_else(|| "a test".to_string(), str::to_string);
    eprintln!("SKIPPED: {test} needs a symbolic link and this machine refuses one (error {PRIVILEGE_NOT_HELD}: Windows makes a link only with Developer Mode on or as an administrator)");
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_error_of_a_missing_privilege_is_the_refusal_to_make_a_link() {
        assert!(is_refusal(&std::io::Error::from_raw_os_error(1314)));
        assert!(!is_refusal(&std::io::Error::from_raw_os_error(5)), "access denied is another trouble");
        assert!(!is_refusal(&std::io::Error::from_raw_os_error(3)), "a folder that is not there is another trouble");
        assert!(!is_refusal(&std::io::Error::other("an error that is no system's")));
    }

    #[test]
    fn a_unix_always_allows_a_link_and_the_answer_of_this_machine_is_the_same_each_time() {
        #[cfg(unix)]
        assert!(here() && allowed());
        assert_eq!(here(), here());
        assert_eq!(allowed(), here());
    }

    /// Where a link is allowed, it is made: the answer is the truth and not a habit of the helper. (Where it is refused there is nothing to try.)
    #[test]
    fn where_a_link_is_allowed_one_is_made() {
        if !allowed() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("cursio-link-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("target")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("target"), dir.join("link")).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(dir.join("target"), dir.join("link")).unwrap();
        assert!(std::fs::symlink_metadata(dir.join("link")).unwrap().file_type().is_symlink());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
