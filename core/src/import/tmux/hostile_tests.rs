//! A `~/.tmux.conf` is a person's file of many years: bytes that are not text, a key bound to a letter of any script, a quote that never closes, a
//! brace block without its end, a line that goes on with a backslash to the end of the file, a command with nothing after its flags. Reading it for
//! the keys it binds says what it can and lists the rest, and never panics.

use super::*;
use crate::testkit::mutate::{self, INPUTS};

/// Files as people keep them.
const FILES: &[&str] = &[
    "set -g prefix C-a\nunbind C-b\nbind C-a send-prefix\nbind | split-window -h\nbind - split-window -v\n",
    "bind -n M-Left select-pane -L\nbind -n M-Right select-pane -R\nbind-key -r C-Up resize-pane -U 5\nbind -T copy-mode-vi v send -X begin-selection\n",
    "bind r source-file ~/.tmux.conf \\; display 'reloaded'\nbind x if-shell \"test -f x\" \"kill-pane\" \"display no\"\n",
    "bind -N 'a note' z resize-pane -Z\nbind -Tprefix q display-panes\nbind MouseDown1Pane select-pane -t =\n",
    "bind-key c new-window -c \"#{pane_current_path}\"\nbind '\"' split-window\nbind % split-window -h\nbind \\; last-pane\n",
    "# a comment only\nset -g mouse on\nset-option -g prefix2 C-s\nbind-key -n C-S-Left previous-window\n",
    "bind-key {\n  split-window -h\n}\nbind k {\n kill-pane\n",
    "bind я split-window\nbind 日 new-window\nbind \"é\" kill-pane\nbind M-я next-window\nbind C-я previous-window\n",
    "bind\nbind -n\nbind -T\nbind -N\nbind -T x\nbind -nr -T\nunbind\nunbind -a\nset\nset -g\nset -g prefix\nsetw\n",
    "bind a \\\nbind b \\\n",
    "bind \"unclosed split-window\nbind 'also unclosed split-window\nbind c \"split-window -h \\\"\n",
];

fn corpus() -> Vec<Vec<u8>> {
    FILES.iter().map(|file| file.as_bytes().to_vec()).collect()
}

#[test]
fn a_tmux_conf_that_a_stranger_wrote_is_read_for_its_keys_and_never_panics() {
    let given = mutate::run("tmux.conf", &corpus(), INPUTS, 0x7a0c, |input| {
        let _ = keys(&String::from_utf8_lossy(input));
    });
    assert!(given >= INPUTS);
}

#[test]
fn a_key_of_any_script_and_any_length_is_a_stroke_or_a_reason_and_no_panic() {
    for key in ["", "C-", "M-", "C-M-", "S-", "C-S-M-", "я", "C-я", "M-日", "C-é", "\u{301}", "👨\u{200d}👩", "F13", "F99", "KP0", "C-C-C-C-a", "-", "--", "\0", "\r"] {
        let _ = stroke_of(key);
        let _ = keys(&format!("bind {key} new-window\nbind -n {key} kill-pane\nset -g prefix {key}\nbind {key} send-prefix\n"));
        let _ = keys(&format!("set -g prefix {key}\nset -g prefix2 {key}\nunbind {key}\n"));
    }
}

#[test]
fn a_file_of_many_thousand_lines_or_one_line_of_a_million_letters_is_read_in_a_time_it_deserves() {
    let many: String = (0..20_000).map(|n| format!("bind F{n} new-window\n")).collect();
    mutate::within_cpu("twenty thousand bindings", 1, || keys(&many));
    let long = format!("bind a split-window {}\n", "я ".repeat(500_000));
    mutate::within_cpu("a command of a million words", 1, || keys(&long));
    let quotes = format!("bind a {}\n", "\"".repeat(100_000));
    mutate::within_cpu("a hundred thousand quotes", 1, || keys(&quotes));
}
