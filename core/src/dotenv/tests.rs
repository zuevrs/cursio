//! The dotenv file of `request_secret` (`dotenv`): which names and files are asked for, how a value is written and read back, which lines of the file are
//! changed and which stay as they were, and what the file is for the system (private, whole, a link kept). The values here are made up.

use super::*;
use std::path::PathBuf;

/// A value that nothing else in a run looks like.
const SECRET: &str = "sk-test-Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-dotenv-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// How a loader reads the lines of a file: the first word of each `NAME=value` line, and the value as the three ways that `written` makes it are read (as it
/// stands; between single quotes, as they are; between double quotes, with a backslash before a backslash or a double quote). The tests that write a value read
/// it back with this and nothing else.
fn read_back(text: &str) -> Vec<(String, String)> {
    let mut read = Vec::new();
    for line in text.lines() {
        let Some((_, name)) = sets(line) else { continue };
        let value = line.trim_start().trim_start_matches("export").trim_start()[name.len()..].trim_start()[1..].trim_start();
        let value = if let Some(inner) = value.strip_prefix('\'') {
            inner.strip_suffix('\'').expect("a closing quote").to_string()
        } else if let Some(inner) = value.strip_prefix('"') {
            let inner = inner.strip_suffix('"').expect("a closing quote");
            let mut out = String::new();
            let mut letters = inner.chars();
            while let Some(letter) = letters.next() {
                out.push(if letter == '\\' { letters.next().expect("a letter after a backslash") } else { letter });
            }
            out
        } else {
            value.to_string()
        };
        read.push((name.to_string(), value));
    }
    read
}

#[test]
fn a_name_is_letters_digits_and_underscores_and_does_not_begin_with_a_digit() {
    for good in ["OPENAI_API_KEY", "_x", "a", "Mixed_Case9", &"N".repeat(MOST_NAME)] {
        assert!(is_name(good), "{good}");
    }
    for bad in ["", "1KEY", "A-B", "A B", "A=B", "A\nB", "A.B", "KEY ", " KEY", "\u{e9}", "A$", &"N".repeat(MOST_NAME + 1)] {
        assert!(!is_name(bad), "{bad:?}");
    }
}

#[test]
fn only_dotenv_files_of_the_folder_are_named_and_the_ones_made_to_be_shared_are_refused() {
    for good in [".env", ".env.local", ".env.test", ".env.production", ".env.dev-2", ".env.my_app"] {
        assert_eq!(refuses_file(good), None, "{good}");
    }
    for bad in ["", "env", ".envrc", ".env.", "../.env", "a/.env", "/etc/passwd", ".env/", ".env.a b", ".env.a/b", ".env.\n", ".environment", ".ENV", &format!(".env.{}", "x".repeat(33))] {
        assert!(refuses_file(bad).is_some(), "{bad:?}");
    }
    for shared in [".env.example", ".env.EXAMPLE", ".env.sample", ".env.template", ".env.dist"] {
        assert!(refuses_file(shared).is_some_and(|words| words.contains("shared")), "{shared}");
    }
}

#[test]
fn a_value_is_cleaned_of_the_line_end_it_was_copied_with_and_refused_where_it_is_not_one_line() {
    assert_eq!(cleaned("abc\n"), "abc");
    assert_eq!(cleaned("abc\r\n"), "abc");
    assert_eq!(cleaned("  abc  "), "  abc  ", "spaces may be part of a password and are the person's");
    for good in ["a", SECRET, "with space", "quote'd", "a\"b", "back\\slash", &"x".repeat(MOST_VALUE)] {
        assert_eq!(refuses_value(good), None, "{}", good.len());
    }
    for (bad, why) in [("", "empty"), ("a\nb", "line"), ("a\rb", "line"), ("a\0b", "line"), (&*"x".repeat(MOST_VALUE + 1), "long")] {
        assert!(refuses_value(bad).is_some_and(|words| words.contains(why)), "{}", bad.len());
    }
    // What is said never carries the value.
    for bad in [format!("{SECRET}\nmore"), format!("{SECRET}\0")] {
        assert!(!refuses_value(&bad).unwrap().contains(SECRET));
    }
}

#[test]
fn a_new_name_is_added_at_the_end_and_every_other_line_stays_as_it_was() {
    let before = "# the database\nDATABASE_URL=postgres://localhost/app\n\n  # indented comment\nexport REGION=eu-west-1\nPORT = 8080\n";
    let after = with_values(before, &[("OPENAI_API_KEY", SECRET)]);
    assert_eq!(after, format!("{before}OPENAI_API_KEY={SECRET}\n"));
    // Two names, in the order given.
    let two = with_values(before, &[("B_KEY", "bee"), ("A_KEY", "ay")]);
    assert_eq!(two, format!("{before}B_KEY=bee\nA_KEY=ay\n"));
}

#[test]
fn a_file_that_is_not_there_or_is_empty_is_made_of_the_lines_asked_for() {
    assert_eq!(with_values("", &[("A_KEY", "one"), ("B_KEY", "two")]), "A_KEY=one\nB_KEY=two\n");
    assert_eq!(with_values("\n", &[("A_KEY", "one")]), "\nA_KEY=one\n", "a file of one blank line keeps it");
    assert_eq!(with_values("", &[]), "", "nothing asked for is nothing written");
}

#[test]
fn a_name_that_has_a_line_is_changed_where_it_stands_each_time_and_a_name_beside_it_is_left() {
    let before = "FIRST=1\nTOKEN=old-one\nexport TOKEN='old two'\n  TOKEN = old-three\n# TOKEN=a comment is no line\nTOKEN_2=keep\nMY_TOKEN=keep\nTOKENS=keep\nLAST=9\n";
    let after = with_values(before, &[("TOKEN", "new")]);
    assert_eq!(
        after,
        "FIRST=1\nTOKEN=new\nexport TOKEN=new\n  TOKEN=new\n# TOKEN=a comment is no line\nTOKEN_2=keep\nMY_TOKEN=keep\nTOKENS=keep\nLAST=9\n",
        "every line that set it was changed in place (its indent and `export` kept), and no copy of an old value is left"
    );
    assert!(!after.contains("old"));
}

#[test]
fn a_line_that_has_the_mark_of_a_windows_editor_in_front_is_the_line_it_is_and_keeps_the_mark() {
    // Three bytes in front of the first name (Notepad's, and PowerShell 5.1 with `-Encoding UTF8`): a loader reads past them, so the line sets its name. A
    // Mac reads the file as it is (`os_fs::read_text`), so the line must be changed where it stands and not left above a new line at the end.
    let before = "\u{feff}TOKEN=old-one\nOTHER=1\n";
    let after = with_values(before, &[("TOKEN", "new")]);
    assert_eq!(after, "\u{feff}TOKEN=new\nOTHER=1\n", "the line is changed where it stands, and the mark stays in front of it");
    assert!(!after.contains("old"), "no copy of the old value is left");
    assert_eq!(with_values("\u{feff}export A=1\r\nB=2\r\n", &[("A", "2")]), "\u{feff}export A=2\r\nB=2\r\n", "`export` after the mark, and CRLF");
    assert_eq!(with_values("\u{feff}  TOKEN = old\n", &[("TOKEN", "new")]), "\u{feff}  TOKEN=new\n", "an indent after the mark is kept too");
    assert_eq!(with_values("\u{feff}# A=1\nB=2\n", &[("A", "3")]), "\u{feff}# A=1\nB=2\nA=3\n", "a comment after the mark is still no line");
}

#[test]
fn what_has_no_final_line_end_has_none_after_a_change_in_place_and_one_after_an_addition() {
    assert_eq!(with_values("A=1\nB=2", &[("A", "x")]), "A=x\nB=2");
    assert_eq!(with_values("A=1\nB=2", &[("C", "x")]), "A=1\nB=2\nC=x\n");
}

#[test]
fn a_file_with_crlf_has_crlf_after_and_a_mixed_one_keeps_each_line_end() {
    let crlf = "A=1\r\nB=2\r\n";
    assert_eq!(with_values(crlf, &[("B", "x"), ("C", "y")]), "A=1\r\nB=x\r\nC=y\r\n");
    let mixed = "A=1\r\nB=2\nC=3\r\n";
    assert_eq!(with_values(mixed, &[("A", "x"), ("B", "y"), ("C", "z"), ("D", "w")]), "A=x\r\nB=y\nC=z\r\nD=w\n");
}

#[test]
fn a_value_reads_back_whole_whatever_it_holds() {
    let hostile = [
        SECRET,
        "plain",
        "with space",
        " leading and trailing ",
        "has # a hash",
        "$HOME and ${X} and `tick`",
        "it's",
        "say \"hi\"",
        "back\\slash",
        "both ' and \" and \\ and $",
        "a=b=c",
        "caf\u{e9} \u{1F468}\u{200D}\u{1F469} \u{5e0}\u{5d5}\u{5e8}",
        "-",
        "'",
        "\"",
        "\\",
        "export",
        "#",
        "ends with a quote'",
    ];
    for value in hostile {
        let text = with_values("KEEP=1\n", &[("THE_KEY", value)]);
        let read = read_back(&text);
        assert_eq!(read, [("KEEP".to_string(), "1".to_string()), ("THE_KEY".to_string(), value.to_string())], "{text}");
        // And again over its own line.
        let again = with_values(&text, &[("THE_KEY", "second")]);
        assert_eq!(read_back(&again)[1].1, "second");
    }
}

#[test]
fn the_file_is_written_private_whole_and_with_the_lines_of_others_kept() {
    let dir = folder("write");
    std::fs::write(dir.join(".env"), "# mine\nDATABASE_URL=postgres://localhost/app\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join(".env"), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let written = write(&dir, ".env", &[("OPENAI_API_KEY".to_string(), SECRET.to_string()), ("OTHER_KEY".to_string(), "two".to_string())]).unwrap();
    assert_eq!(written, Written { names: vec!["OPENAI_API_KEY".into(), "OTHER_KEY".into()], lines: 4 });
    assert_eq!(std::fs::read_to_string(dir.join(".env")).unwrap(), format!("# mine\nDATABASE_URL=postgres://localhost/app\nOPENAI_API_KEY={SECRET}\nOTHER_KEY=two\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join(".env")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the person alone, though the file it replaced was 0644");
    }
    // Nothing but the file is left in the folder (no staging file, no copy of the old one).
    let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, [".env"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_there_is_made_private_from_its_first_byte() {
    let dir = folder("made");
    let written = write(&dir, ".env.local", &[("A_KEY".to_string(), SECRET.to_string())]).unwrap();
    assert_eq!(written.lines, 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.join(".env.local")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_a_link_stays_a_link_and_the_file_it_points_at_is_the_one_written() {
    let dir = folder("link");
    std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
    std::fs::write(dir.join("dotfiles/env"), "KEPT=1\n").unwrap();
    crate::os_fs::symlink(dir.join("dotfiles/env"), dir.join(".env")).unwrap();
    write(&dir, ".env", &[("A_KEY".to_string(), "v".to_string())]).unwrap();
    assert!(std::fs::symlink_metadata(dir.join(".env")).unwrap().file_type().is_symlink(), "the link is still a link");
    assert_eq!(std::fs::read_to_string(dir.join("dotfiles/env")).unwrap(), "KEPT=1\nA_KEY=v\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_as_text_is_left_as_it_is_and_the_words_never_carry_a_value() {
    let dir = folder("unreadable");
    let bytes = [0x4b, 0x3d, 0xff, 0xfe, 0x0a];
    std::fs::write(dir.join(".env"), bytes).unwrap();
    let error = write(&dir, ".env", &[("A_KEY".to_string(), SECRET.to_string())]).unwrap_err();
    assert!(error.contains(".env") && error.contains("left as it is"), "{error}");
    assert!(!error.contains(SECRET), "{error}");
    assert_eq!(std::fs::read(dir.join(".env")).unwrap(), bytes, "what it held is still there");
    // A folder where the file should be is an error in words too.
    let folder_there = folder("is-a-folder");
    std::fs::create_dir_all(folder_there.join(".env")).unwrap();
    let error = write(&folder_there, ".env", &[("A_KEY".to_string(), SECRET.to_string())]).unwrap_err();
    assert!(error.contains(".env") && !error.contains(SECRET), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&folder_there);
}

#[test]
fn only_a_folder_inside_the_users_own_is_known_to_be_private() {
    let profile = folder("profile");
    let inside = profile.join("work").join("project");
    std::fs::create_dir_all(&inside).unwrap();
    let elsewhere = folder("elsewhere");
    assert_eq!(refuses_place_in(&inside, Some(&profile)), None);
    assert_eq!(refuses_place_in(&profile, Some(&profile)), None, "the user's own folder is inside itself");
    let outside = refuses_place_in(&elsewhere, Some(&profile)).expect("a folder outside the user's own is refused");
    assert!(outside.contains("only your account can read it"), "{outside}");
    assert!(refuses_place_in(&inside, None).is_some(), "an unknown user's folder is no place that is known to be private");
    assert!(refuses_place_in(&profile.join("gone"), Some(&profile)).is_some(), "a folder that is not there is not looked at as inside");
}

#[cfg(unix)]
#[test]
fn a_link_from_the_users_folder_to_a_place_outside_it_is_that_place() {
    let profile = folder("linked_profile");
    let elsewhere = folder("linked_elsewhere");
    std::os::unix::fs::symlink(&elsewhere, profile.join("project")).unwrap();
    assert!(refuses_place_in(&profile.join("project"), Some(&profile)).is_some());
}

#[cfg(not(windows))]
#[test]
fn on_a_mac_the_mode_of_the_file_is_the_whole_of_it_and_no_place_is_refused() {
    assert_eq!(refuses_place(&folder("any_place")), None);
}
