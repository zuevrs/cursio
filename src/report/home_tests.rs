//! A report is sent to somebody else: the folder of the person's home, which holds the name they log in with, is not in it (t4 of the outbound
//! audit). Every path in it that begins with the home folder begins with `~` instead.

use super::*;

#[test]
fn the_home_folder_is_a_tilde_wherever_a_path_begins_with_it_and_nowhere_else() {
    let text = "cd /Users/zed/work && ls /Users/zed; cat \"/Users/zed/a b\" /Users/zed";
    assert_eq!(hide_home(text, "/Users/zed"), "cd ~/work && ls ~; cat \"~/a b\" ~");
    // Another folder whose name begins with the same letters is another person's.
    for kept in ["/Users/zedd/x", "/Users/zed.bak/x", "/Users/zed-2", "/Users/zed_old", "a/Users/zedx", "/Users/ze"] {
        assert_eq!(hide_home(kept, "/Users/zed"), kept);
    }
    // No home, or one that is the root: there is nothing to say.
    assert_eq!(hide_home("/etc/hosts and /", ""), "/etc/hosts and /");
    assert_eq!(hide_home("/etc/hosts and /", "/"), "/etc/hosts and /");
}

#[test]
#[cfg(windows)]
fn a_windows_home_folder_is_a_tilde_wherever_a_path_begins_with_it_whichever_slash_follows() {
    let home = r"C:\Users\Иван";
    let text = r"cd C:\Users\Иван\work && dir C:\Users\Иван; type C:\Users\Иван/a.txt";
    assert_eq!(hide_home(text, home), r"cd ~\work && dir ~; type ~/a.txt");
    assert_eq!(hide_home(text, r"C:\Users\Иван\"), r"cd ~\work && dir ~; type ~/a.txt");
    // Another folder whose name begins with the same letters is another person's.
    for kept in [r"C:\Users\Иванов\x", r"C:\Users\Иван.bak\x", r"C:\Users\Иван-2", r"aC:\Users\Иван\x"] {
        assert_eq!(hide_home(kept, home), kept);
    }
    // A home that is the root of a drive says nothing of anybody.
    assert_eq!(hide_home(r"C:\Windows and C:\", r"C:\"), r"C:\Windows and C:\");
}

/// The home folder of a Windows person is in the files of a report in the spellings of the files: a config that is TOML writes a backslash twice (`"C:\\Users\\Иван"`), a
/// log that prints a path with `{:?}` does too, what git and node say has slashes, a person types the case that comes to mind, and the system's own `canonicalize` ends in
/// `\\?\`. Before the mend only `C:\Users\Иван` as it is written by Windows was taken out, and the name that a person logs in with went on in the others.
/// A Unix has the one spelling of its home folder (`/Users/ivan`, which the tests above take out), and a backslash there is a letter of a name.
#[test]
#[cfg(windows)]
fn a_windows_home_folder_is_a_tilde_in_every_spelling_that_a_file_of_the_person_has_it_in() {
    let home = r"C:\Users\Иван";
    let text = [
        r#"a = "C:\\Users\\Иван\\work""#,
        r#"b = "C:/Users/Иван/work""#,
        r"c = 'c:\users\иван\work'",
        r"d = '\\?\C:\Users\Иван\work'",
        r#"e: Os { path: "C:\\Users\\Иван" }"#,
        r#"f: Os { path: "\\\\?\\C:\\Users\\Иван\\work" }"#,
    ]
    .join("\r\n");
    let want = [r#"a = "~\\work""#, r#"b = "~/work""#, r"c = '~\work'", r"d = '~\work'", r#"e: Os { path: "~" }"#, r#"f: Os { path: "~\\work" }"#].join("\r\n");
    assert_eq!(hide_home(&text, home), want);
    // Another folder whose name begins with the same letters is another person's, in every spelling.
    for kept in [r"C:\\Users\\Иванов\\x", "C:/Users/Иван.bak/x", r"c:\users\иван-2", r"aC:\\Users\\Иван\\x", r"\\?\C:\Users\Иванов"] {
        assert_eq!(hide_home(kept, home), kept);
    }
    // A path is the same path in capitals, and what follows the folder is left as it was written.
    assert_eq!(hide_home(r"C:\USERS\ИВАН\Work", home), r"~\Work");
}

#[test]
fn a_report_that_is_written_holds_no_home_folder_of_the_person_who_wrote_it() {
    // The home that the report hides is the one the program reads (`HOME` on a Unix, `USERPROFILE` on Windows), and the text is written with that one.
    let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
    if home.len() < 4 {
        return;
    }
    let out = temp_in("report-home");
    let parts = Parts {
        files: vec![
            ("config.toml".to_string(), format!("projects = [\"{home}/work\"]\n")),
            ("logs/server.log".to_string(), format!("cursio: cannot open {home}/Library/x: no such file\n")),
        ],
    };
    let report = write(&out, "r", &parts, false).expect("written");
    for name in &report.files {
        let kept = std::fs::read_to_string(report.path.join(name)).unwrap();
        assert!(!kept.contains(&home), "{name} still has the home folder");
        assert!(kept.contains('~'), "{name} says ~ in its place");
    }
}

fn temp_in(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
