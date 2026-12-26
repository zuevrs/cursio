//! Which mode a Thread starts omp in (fix187 t2, backlog b772): the card says that omp HAS a second mode (`VendorSpec::rpc_ui`), the program's own
//! `--help` says whether THIS omp lists it, and the line of the Thread is made from the two. `default_acp_command` stays `omp --mode rpc` (it is what
//! the config shows and what an old omp is started with). Pure: no program is run (the reader of `--help` is given to the function that asks it).

use crate::acp::omp_mode::{self, choose, help_lists};
#[cfg(unix)]
use crate::acp::omp_mode::lists_kept;
use crate::vendors::{VendorId, rpc_ui::RpcUi};

fn line(words: &str) -> Vec<String> {
    words.split_whitespace().map(str::to_string).collect()
}

fn omp_fact() -> RpcUi {
    VendorId::Omp.spec().rpc_ui.expect("omp's card says that omp has a second mode")
}

/// The flags of `omp --help` as omp 18.13.3 printed them (the lines that matter).
const HELP_WITH: &str = "\
omp v18.13.3

USAGE
  $ omp [COMMAND]

FLAGS
      --model=<value>                   Model to use (fuzzy match: \"opus\", \"gpt-5.2\", or \"openai/gpt-5.2\")
      --cwd=<value>                     Directory to start in (overrides the launch cwd)
      --mode=<value>                    Output mode: text (default), json, rpc, or rpc-ui
      --config=<value>                  Load an extra config.yml-style overlay for this run (repeatable)
  -p, --print                           Non-interactive mode: process prompt and exit
      --no-ui                           With --mode rpc or rpc-ui: run extensions headless (rpc-ui tool UI remains enabled)
      --models=<value>                  Comma-separated model patterns for Ctrl+P cycling

EXAMPLES
  omp --model opus \"Help me refactor this code\"
";

/// The same lines of a version that has only the plain mode (what omp printed before the second one).
const HELP_WITHOUT: &str = "\
omp v17.2.0

FLAGS
      --mode=<value>                    Output mode: text (default), json, or rpc
      --no-ui                           With --mode rpc: run extensions headless
";

/// The same lines as omp 19.4.8 prints them (its `commands/launch-help.ts`): `acp` joined the list of modes, and `rpc-ui` is still named on the line of the flag.
const HELP_19_4_8: &str = "\
omp v19.4.8

FLAGS
      --cwd=<value>                     Directory to start in (overrides the launch cwd)
      --mode=<value>                    Output mode: text (default), json, rpc, acp, or rpc-ui
      --no-ui                           With --mode rpc or rpc-ui: run extensions headless (rpc-ui tool UI remains enabled)
";

#[test]
fn only_omps_card_has_a_second_mode_and_it_says_which_flag_and_words_name_it() {
    let fact = omp_fact();
    assert_eq!((fact.flag, fact.plain, fact.word), ("--mode", "rpc", "rpc-ui"));
    // The words that the engine reads a start line by (`omp_mode`) are the card's own: one fact, said twice, and a pin that they agree.
    assert_eq!((omp_mode::FLAG, omp_mode::RPC, omp_mode::RPC_UI), (fact.flag, fact.plain, fact.word));
    // The default line that the config shows is the plain one: the choice is made at the start, not in the config.
    assert_eq!(VendorId::Omp.spec().default_acp_command, Some("omp --mode rpc"));
    for id in VendorId::ALL {
        if id != VendorId::Omp {
            assert_eq!(id.spec().rpc_ui, None, "{id:?} has no second mode of its protocol");
        }
    }
}

#[test]
fn the_help_that_lists_the_mode_on_the_line_of_its_flag_has_it_and_no_other_help_does() {
    let fact = omp_fact();
    assert!(help_lists(HELP_WITH, &fact));
    assert!(!help_lists(HELP_WITHOUT, &fact));
    // The word in the description of ANOTHER flag is not the mode of this one (`--no-ui` names `rpc-ui`), nor is a similar flag, nor an example.
    assert!(!help_lists("      --no-ui     With --mode rpc or rpc-ui: run extensions headless\n", &fact));
    assert!(!help_lists("      --models=<value>   Patterns, as rpc-ui\n", &fact));
    assert!(!help_lists("FLAGS\n      --mode=<value>   Output mode: text, json, or rpc\n\nEXAMPLES\n  omp --mode rpc-ui\n", &fact));
    // The word is a whole word: a mode that begins with it is another.
    assert!(!help_lists("      --mode=<value>   Output mode: text, json, rpc, or rpc-uix\n", &fact));
    // A description that goes on in the lines under the flag is the flag's.
    assert!(help_lists("      --mode=<value>   Output mode: text (default), json,\n                       rpc, or rpc-ui\n", &fact));
    // The flag after a short one, and in the form with a blank.
    assert!(help_lists("  -m, --mode <value>   Mode: rpc-ui\n", &fact));
    // Nothing, and what is no help.
    for text in ["", "\n\n", "Error: unknown option --help", "rpc-ui"] {
        assert!(!help_lists(text, &fact), "{text:?}");
    }
}

#[test]
fn the_help_that_lists_acp_among_the_modes_still_lists_the_mode_and_a_line_of_acp_is_left_alone() {
    let fact = omp_fact();
    assert!(help_lists(HELP_19_4_8, &fact), "omp 19.4.8's own wording");
    assert!(help_lists(HELP_WITH, &fact), "and the wording before it");
    // `acp` is a mode of its own, not this one: a list that has it and not `rpc-ui` is no list of this mode.
    assert!(!help_lists("      --mode=<value>   Output mode: text (default), json, rpc, or acp\n", &fact));
    // A start line that names it (omp's own `--mode acp`, as `omp acp`) is another program of omp's and is never turned into the plain or the UI mode.
    let card = VendorId::Omp.spec();
    for spelling in ["omp --mode acp", "omp --mode=acp --no-tools"] {
        assert_eq!(choose(card, &line(spelling), &|_, _| true), line(spelling), "{spelling}");
    }
}

#[test]
fn a_card_that_has_the_mode_gives_the_line_in_it_where_the_program_lists_it_and_the_old_line_where_it_does_not() {
    let card = VendorId::Omp.spec();
    let yes = |_: &str, _: &RpcUi| true;
    let no = |_: &str, _: &RpcUi| false;
    assert_eq!(choose(card, &line("omp --mode rpc"), &yes), line("omp --mode rpc-ui"));
    assert_eq!(choose(card, &line("omp --mode rpc"), &no), line("omp --mode rpc"));
    // Everything else on the line stays where it was, and so does the session that it names.
    assert_eq!(choose(card, &line("omp --mode rpc --resume abc --model x"), &yes), line("omp --mode rpc-ui --resume abc --model x"));
    assert_eq!(choose(card, &line("/opt/bin/omp --cwd=/w --mode rpc"), &yes), line("/opt/bin/omp --cwd=/w --mode rpc-ui"));
    // The joined spelling is made two words, as `resolve` makes it.
    assert_eq!(choose(card, &line("omp --mode=rpc"), &yes), line("omp --mode rpc-ui"));
}

#[test]
fn a_card_that_does_not_have_the_mode_never_changes_the_line() {
    let yes = |_: &str, _: &RpcUi| true;
    for id in VendorId::ALL {
        if id != VendorId::Omp {
            assert_eq!(choose(id.spec(), &line("omp --mode rpc"), &yes), line("omp --mode rpc"), "{id:?}");
        }
    }
}

#[test]
fn a_line_that_is_not_the_plain_mode_of_a_program_of_the_card_is_left_as_it_is() {
    let card = VendorId::Omp.spec();
    let yes = |_: &str, _: &RpcUi| true;
    // The person's own `rpc-ui`, and a line that is no protocol at all.
    for spelling in ["omp --mode rpc-ui", "omp --mode=rpc-ui --no-tools", "omp acp", "omp --mode json", "omp"] {
        assert_eq!(choose(card, &line(spelling), &yes), line(spelling), "{spelling}");
    }
    // A program that is not omp (a stand-in of a test, a wrapper of the person's own) is not asked and not changed.
    for spelling in ["python3 stand-in.py --mode rpc", "./my-omp --mode rpc", "node omp.js --mode rpc"] {
        assert_eq!(choose(card, &line(spelling), &|_, _| panic!("{spelling}: a program that is not omp's is not asked")), line(spelling), "{spelling}");
    }
}

// fix209 (item 5): the answer is kept in a FILE now, so that the next process has it (a Thread is a process of its own); this test was `lists_once` with a
// map in memory, and says the same of the life of what is kept: once for a file, again for another file, never for a help that could not be read.
#[cfg(unix)]
#[test]
fn the_help_of_a_file_is_read_once_and_again_when_the_file_is_not_the_same_or_could_not_be_read() {
    let fact = omp_fact();
    let dir = crate::testkit::scratch::fresh("omp-help-once");
    let kept = dir.join("help.json");
    let program = dir.join("omp");
    std::fs::write(&program, b"#!/bin/sh\n").unwrap();
    let mut asked = 0;
    let mut ask = |text: Option<&str>| {
        asked += 1;
        text.map(str::to_string)
    };
    assert!(lists_kept(&kept, &program, &fact, || ask(Some(HELP_WITH))));
    assert!(lists_kept(&kept, &program, &fact, || ask(Some(HELP_WITHOUT))), "the answer kept for the file is the one given");
    assert_eq!(asked, 1, "the help of one file is asked once");
    // The file is replaced (an update): it is asked again, and the new answer is kept.
    std::fs::write(&program, b"#!/bin/sh\n# a newer omp\n").unwrap();
    let mut asked_again = 0;
    assert!(!lists_kept(&kept, &program, &fact, || {
        asked_again += 1;
        Some(HELP_WITHOUT.to_string())
    }));
    assert_eq!(asked_again, 1);
    // A help that could not be read is no answer: it says no, and nothing is kept.
    let other = dir.join("omp2");
    std::fs::write(&other, b"#!/bin/sh\n").unwrap();
    assert!(!lists_kept(&kept, &other, &fact, || None));
    assert!(lists_kept(&kept, &other, &fact, || Some(HELP_WITH.to_string())), "it is asked again, not remembered as no");
    // A program that is not there cannot be told apart from another, so nothing is kept for it either.
    let missing = dir.join("not-there");
    assert!(!lists_kept(&kept, &missing, &fact, || Some(HELP_WITHOUT.to_string())));
    assert!(lists_kept(&kept, &missing, &fact, || Some(HELP_WITH.to_string())));
}

#[cfg(unix)]
#[test]
fn a_new_process_is_not_given_omps_help_to_read_again_while_omp_is_the_file_it_was() {
    // Each Thread is a process of its own (`cursio acp`): the second start below has nothing in memory, only the file. Before fix209 it ran `omp --help` too,
    // a whole start of omp in line before the start of omp that mattered.
    let fact = omp_fact();
    let dir = crate::testkit::scratch::fresh("omp-help-process");
    let (kept, program) = (dir.join("help.json"), dir.join("omp"));
    std::fs::write(&program, b"#!/bin/sh\n").unwrap();
    assert!(lists_kept(&kept, &program, &fact, || Some(HELP_WITH.to_string())), "the first start reads the help");
    assert!(kept.is_file(), "and keeps what it found in a file, not only in its memory");
    assert!(lists_kept(&kept, &program, &fact, || panic!("the next start asked omp for its help again")));
    // An omp that does not list the mode is kept as well: a start of an old omp does not ask either.
    let old = dir.join("omp-old");
    std::fs::write(&old, b"#!/bin/sh\n# old\n").unwrap();
    assert!(!lists_kept(&kept, &old, &fact, || Some(HELP_WITHOUT.to_string())));
    assert!(!lists_kept(&kept, &old, &fact, || panic!("an old omp's help was asked for again")));
    // The file is Cursio's own, and one that cannot be read is no answer and no error: the help is read, and the file is made whole.
    std::fs::write(&kept, b"{ not json").unwrap();
    assert!(lists_kept(&kept, &program, &fact, || Some(HELP_WITH.to_string())));
    assert!(lists_kept(&kept, &program, &fact, || panic!("the file was made whole, and is read")));
}

#[cfg(unix)]
#[test]
fn switching_a_launcher_link_invalidates_help_even_with_equal_file_stamps() {
    use std::fs::{self, File, FileTimes};
    use std::os::unix::fs::symlink;
    let fact = omp_fact();
    let dir = crate::testkit::scratch::fresh("omp-help-link");
    let kept = dir.join("help.json");
    let link = dir.join("omp");
    let stamp = FileTimes::new().set_modified(std::time::SystemTime::now());
    for (name, help, lists) in [("before", HELP_WITHOUT, false), ("after", HELP_WITH, true)] {
        let target = dir.join(name);
        fs::write(&target, b"#!/bin/sh\n").unwrap();
        File::options().write(true).open(&target).unwrap().set_times(stamp).unwrap();
        symlink(&target, &link).unwrap();
        assert_eq!(lists_kept(&kept, &link, &fact, || Some(help.to_owned())), lists);
        assert_eq!(lists_kept(&kept, &link, &fact, || panic!("duplicate probe")), lists);
        fs::remove_file(&link).unwrap();
    }
}
