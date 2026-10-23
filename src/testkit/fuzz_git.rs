//! What git prints and what a project's own files say, read with what a person who writes in Russian or Chinese has in a repository: a
//! path, an author, a subject and a target in any script, cut or broken on the way. A reader of a list must not panic and must not
//! lose the entries that were whole. The mutator of `mutate::run` puts text that is not ASCII into the last quarter of its inputs.

use super::mutate::{INPUTS, run};

fn corpus(texts: &[&str]) -> Vec<Vec<u8>> {
    texts.iter().map(|text| text.as_bytes().to_vec()).collect()
}

#[test]
fn the_status_of_git_is_read_whatever_the_paths_are_written_in() {
    let said = corpus(&[
        "# branch.oid 0123456789abcdef0123456789abcdef01234567\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +1 -2\x001 .M N... 100644 100644 100644 aaaa bbbb src/main.rs\0? new file.txt\0",
        "2 R. N... 100644 100644 100644 aaaa bbbb R100 \u{43d}\u{43e}\u{432}\u{43e}\u{435} \u{438}\u{43c}\u{44f}.rs\0\u{441}\u{442}\u{430}\u{440}\u{43e}\u{435} \u{438}\u{43c}\u{44f}.rs\0u UU N... 100644 100644 100644 100644 a b c conflict.rs\0? \u{65e5}\u{672c}\u{8a9e}/\u{30d5}\u{30a1}\u{30a4}\u{30eb}.txt\0",
        "# branch.head \u{43d}\u{43e}\u{432}\u{430}\u{44f}-\u{432}\u{435}\u{442}\u{43a}\u{430}\0# branch.ab +0 -0\0? \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}.txt\0",
    ]);
    run("git status (v2, -z)", &said, INPUTS, 0x6175, |input| {
        let _ = crate::gitops::parse_status(input);
    });
    let text = corpus(&[
        "# branch.head main\n# branch.ab +1 -2\n1 .M N... 100644 100644 100644 aaaa bbbb src/main.rs\n? \u{43d}\u{43e}\u{432}\u{44b}\u{439} \u{444}\u{430}\u{439}\u{43b}.txt\n",
        "2 R. N... 100644 100644 100644 aaaa bbbb R100 b.rs\ta.rs\n? \u{65e5}\u{672c}\u{8a9e}.txt\n",
    ]);
    run("git status (v2, text)", &text, INPUTS, 0x6176, |input| {
        let _ = crate::facts::parse_status_v2(input);
    });
}

#[test]
fn the_status_of_git_for_the_tree_is_read_whatever_the_paths_are_written_in() {
    let said = corpus(&[
        " M src/main.rs\0?? new file.txt\0R  new.rs\0old.rs\0",
        "?? \u{43a}\u{430}\u{442}\u{430}\u{43b}\u{43e}\u{433}/\u{444}\u{430}\u{439}\u{43b}.rs\0 D \u{65e5}\u{672c}\u{8a9e}.txt\0UU \u{1f1f7}\u{1f1fa}.md\0",
    ]);
    run("git status (v1, -z)", &said, INPUTS, 0x6177, |input| {
        let _ = crate::disk::parse_status(input);
    });
}

#[test]
fn a_path_in_russian_or_chinese_is_kept_whole_by_the_readers_of_git() {
    let status = crate::gitops::parse_status("1 .M N... 100644 100644 100644 aaaa bbbb \u{43a}\u{430}\u{442}/\u{444}\u{430}\u{439}\u{43b}.rs\0? \u{65e5}\u{672c}\u{8a9e}/\u{30d5}.txt\0".as_bytes());
    let mut paths: Vec<&str> = status.files.iter().map(|file| file.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["\u{43a}\u{430}\u{442}/\u{444}\u{430}\u{439}\u{43b}.rs", "\u{65e5}\u{672c}\u{8a9e}/\u{30d5}.txt"]);
    let changes = crate::disk::parse_status(" M \u{43a}\u{430}\u{442}/\u{444}.rs\0?? \u{65e5}\u{672c}.txt\0".as_bytes());
    let mut paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["\u{43a}\u{430}\u{442}/\u{444}.rs", "\u{65e5}\u{672c}.txt"]);
    let counts = crate::diff::parse_numstat("3\t1\t\u{43a}\u{430}\u{442}/\u{444}.rs\0-\t-\t\u{65e5}\u{672c}.png\0".as_bytes());
    assert_eq!(counts.len(), 2);
    assert!(counts.contains_key("\u{43a}\u{430}\u{442}/\u{444}.rs") && counts.contains_key("\u{65e5}\u{672c}.png"));
}

#[test]
fn a_diff_and_its_counts_are_read_whatever_they_are_written_in() {
    let patch = corpus(&[
        "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,3 +1,4 @@ fn \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}()\n a\n-\u{431}\n+\u{432}\n+\u{65e5}\u{672c}\u{8a9e}\n \\ No newline at end of file\n",
        "@@ -10 +12,2 @@\n+\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\n-x\n",
        "Binary files a/\u{43a}.png and b/\u{43a}.png differ\n",
    ]);
    run("diff", &patch, INPUTS, 0xd1ff, |input| {
        let diff = crate::diff::parse(&String::from_utf8_lossy(input));
        for hunk in &diff.hunks {
            assert!(hunk.lines.iter().all(|line| line.text.chars().count() <= crate::diff::MOST_SHOWN_LINE + 20));
        }
    });
    let counts = corpus(&["3\t1\tsrc/a.rs\0-\t-\timage.png\0", "10\t0\t\u{43a}\u{430}\u{442}/\u{444}.rs\0\n2\t2\t\u{65e5}\u{672c}.rs\0"]);
    run("numstat", &counts, INPUTS, 0xd1fe, |input| {
        let _ = crate::diff::parse_numstat(input);
    });
}

#[test]
fn the_branches_and_the_log_of_git_are_read_whatever_they_are_written_in() {
    let branches = corpus(&[
        "*\x1frefs/heads/main\x1fmain\x1forigin/main\x1fahead 1, behind 2\x1f0123456789abcdef\x1f1700000000\x1fFix the thing\x1e\n \x1frefs/remotes/origin/HEAD\x1forigin\x1f\x1f\x1f0123\x1f1700000000\x1f\x1e",
        " \x1frefs/heads/\u{444}\u{438}\u{447}\u{430}\x1f\u{444}\u{438}\u{447}\u{430}\x1f\x1f\x1f89abcdef\x1f1700000001\x1f\u{43f}\u{440}\u{430}\u{432}\u{43a}\u{430}: \u{65e5}\u{672c}\u{8a9e} \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\x1e",
    ]);
    run("git branches", &branches, INPUTS, 0xb7a, |input| {
        let _ = crate::gitops::parse_branches(&String::from_utf8_lossy(input));
    });
    let log = corpus(&[
        "0123456789abcdef0123456789abcdef01234567\x1f0123456\x1fA. Author\x1f1700000000\x1fFix the thing\x1e",
        "89abcdef\x1f89abcde\x1f\u{410}\u{432}\u{442}\u{43e}\u{440} \u{418}\u{43c}\u{44f}\x1f1700000001\x1f\u{438}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{43b}\u{435}\u{43d}\u{438}\u{435} \u{65e5}\u{672c}\u{8a9e}\x1e\n",
    ]);
    run("git log", &log, INPUTS, 0x106, |input| {
        let _ = crate::gitops::parse_log(&String::from_utf8_lossy(input));
    });
}

#[test]
fn the_targets_of_a_project_are_read_whatever_they_are_written_in() {
    let makefile = corpus(&[
        "all: build test\nbuild:\n\tcargo build\n.PHONY: all\nCC := gcc\n\u{441}\u{431}\u{43e}\u{440}\u{43a}\u{430}: \u{444}\u{430}\u{439}\u{43b}\n",
        "test: # \u{442}\u{435}\u{441}\u{442}\u{44b}\n\tcargo test\n\u{65e5}\u{672c}\u{8a9e}:\n\techo\n",
    ]);
    run("makefile targets", &makefile, INPUTS, 0x3a4e, |input| {
        let _ = crate::project::parse_makefile_targets(&String::from_utf8_lossy(input));
    });
    let justfile = corpus(&["default:\n    just --list\n\nbuild target='x':\n    cargo build\n", "\u{441}\u{431}\u{43e}\u{440}\u{43a}\u{430}:\n    echo\n[private]\nhelper:\n    echo\n"]);
    run("justfile targets", &justfile, INPUTS, 0x3a4f, |input| {
        let _ = crate::project::parse_justfile_targets(&String::from_utf8_lossy(input));
    });
    let compose = corpus(&["services:\n  web:\n    image: nginx\n  db:\n    image: postgres\n", "services:\n  \u{432}\u{435}\u{431}:\n    image: x\n  \u{65e5}\u{672c}:\n    image: y\n"]);
    run("compose services", &compose, INPUTS, 0x3a50, |input| {
        let _ = crate::project::parse_compose_services(&String::from_utf8_lossy(input));
    });
    let tcp = corpus(&["  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 12345 1 0000000000000000 100 0 0 10 0\n"]);
    run("proc net tcp", &tcp, INPUTS, 0x3a51, |input| {
        let _ = crate::facts::parse_proc_net_tcp(&String::from_utf8_lossy(input));
    });
}
