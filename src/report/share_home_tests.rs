//! The home folder of a person whose account lives on a share (`\\devbox\home\Иван`): the system spells it `\\?\UNC\devbox\home\Иван` where it makes a path whole, and a file that
//! is TOML or a log that prints with `{:?}` writes each backslash twice. The name that the person logs in with is in all of them, and a report is sent to somebody else.

use super::*;

#[test]
#[cfg(windows)]
fn the_home_folder_of_a_share_is_a_tilde_in_every_spelling_that_a_file_of_the_person_has_it_in() {
    let home = r"\\devbox\home\Иван";
    let text = [
        r"a = '\\devbox\home\Иван\work'",
        r"b = '\\?\UNC\devbox\home\Иван\work'",
        r#"c: Os { path: "\\\\?\\UNC\\devbox\\home\\Иван\\work" }"#,
        r#"d = "//devbox/home/Иван/work""#,
        r#"e = "//?/UNC/devbox/home/Иван/work""#,
    ]
    .join("\r\n");
    let want = [r"a = '~\work'", r"b = '~\work'", r#"c: Os { path: "~\\work" }"#, r#"d = "~/work""#, r#"e = "~/work""#].join("\r\n");
    assert_eq!(hide_home(&text, home), want);
    // Another folder whose name begins with the same letters, another share, and the same names deeper in a path that is no share's, are not the person's.
    for kept in [r"\\?\UNC\devbox\home\Иванов\x", r"\\?\UNC\devbox\home\Иван.bak\x", r"\\?\UNC\other\home\Иван\x", r"C:\mount\devbox\home\Иван\x"] {
        assert_eq!(hide_home(kept, home), kept);
    }
}
