//! The `hermes` that a person types is a shell script that runs a Python program given on the command line (`python3 -I -c '<7 KB>' "$@"`, SEEN on 0.23.6, 2026-12-05): the process list
//! calls it `python3`, so a pane that ran Hermes' screen was no agent's and had no way back to its Thread. The card names the program by a word of it (`inline_launcher_words`).

use crate::procinfo::friendly_name;
use crate::vendors::{all, by_binary, by_key, named_by_inline_code};

/// The head and the tail of the real launcher (`~/.hermes/hermes-agent/.hermes/bin/hermes` of 0.23.6), the repair of its folders left out between them.
const LAUNCHER: &str = "import os, re, sys\nimport contextlib, hashlib, io, pathlib, shutil, subprocess\nos.environ.pop('PYTHONHOME', None)\nsys.path.insert(0, '/Users/me/.hermes/hermes-agent')\n\ndef _hermes_closure_repair():\n    files = ('hermes_cli/_early_recovery.py', 'hermes_cli/update_lock.py')\n    ...\n\nfrom hermes_cli.main import main\nsys.argv[0] = re.sub(r'(-script\\.pyw|\\.exe)?$', '', sys.argv[0])\nsys.exit(main())\n";

const PYTHON: &str = "/Users/me/.hermes/tools/python-3.14.9+20261021-darwin-arm64/bin/python3";

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_program_given_to_python_that_runs_the_package_of_hermes_is_called_hermes() {
    // What the launcher runs: the isolated mode, the program, then whatever the person typed after `hermes`.
    assert_eq!(friendly_name(&args(&[PYTHON, "-I", "-c", LAUNCHER, "--resume", "local-0123"]), "python3"), "hermes");
    assert_eq!(friendly_name(&args(&[PYTHON, "-I", "-c", LAUNCHER]), "python3"), "hermes", "with nothing typed after it");
    // The name is the one that a person types, which is what finds the card of it and so its Thread.
    let name = named_by_inline_code(LAUNCHER).expect("the launcher is named");
    assert_eq!(name, "hermes");
    assert_eq!(by_binary(name), by_key("hermes"));
}

#[test]
fn any_other_program_on_a_command_line_stays_nobodys() {
    for code in ["print(1)", "import json, sys\nprint(json.load(sys.stdin))\n", "from http.server import test\ntest()", "import hermes_agent_notes", ""] {
        assert_eq!(named_by_inline_code(code), None, "{code:?}");
        assert_eq!(friendly_name(&args(&["/usr/bin/python3", "-c", code]), "python3"), "python3", "{code:?}");
    }
    // The program is looked at only where it is the code of the interpreter: a script that was given first is the name, as before.
    assert_eq!(friendly_name(&args(&[PYTHON, "/Users/me/notes/tool.py", "-c", LAUNCHER]), "python3"), "tool.py");
    // And a `-c` with nothing after it names nothing and does not stop the walk of the arguments with a panic.
    assert_eq!(friendly_name(&args(&[PYTHON, "-I", "-c"]), "python3"), "python3");
}

#[test]
fn only_the_card_of_hermes_names_a_launcher_by_words_of_its_program() {
    let hermes = by_key("hermes").expect("a card for Hermes Agent");
    for &vendor in all() {
        let words = vendor.spec().acp_quirks.inline_launcher_words();
        assert_eq!(!words.is_empty(), vendor == hermes, "{}: {words:?}", vendor.spec().key);
    }
}
