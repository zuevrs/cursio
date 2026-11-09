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
