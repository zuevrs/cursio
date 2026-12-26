//! What the next Thread of each agent runs (`next_thread`), asked of the cards, the places and the person's words, and the version that a tab's line came to as it stands for that program (`tied_read_with`,
//! and `agents::read_after_update` with the words and the file that runs said by the test). The copies are stand-ins in folders of the test's own (`testkit::fake_update`), the words are the test's (a
//! function that says what the person's environment holds), and nothing is started but those stand-ins and no environment is read.

use super::agents::{self, OTHER_COPY};
use super::thread_program::{hear, line_of, next_thread, person_says, tied_read_with};
use super::thread_tie::Next;
use crate::agents::copies::same_file;
use crate::config::{AcpAgentConfig, Config};
use crate::testkit::fake_update::Computer;
use crate::vendors::VendorId;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

const CLAUDE_WORD: &str = "CLAUDE_CODE_EXECUTABLE";
const ADAPTER_WORD: &str = "CODEX_PATH";
const RELAY_WORD: &str = "CURSIO_CODEX";

/// What the next Thread of `vendor` runs where the places are `dirs`, the person's environment holds `words` and the file that runs is Cursio's own or not.
fn next(vendor: VendorId, dirs: &[&Path], words: &[(&str, &OsStr)], is_cursio: bool) -> Next {
    next_by(&[], vendor, dirs, words, is_cursio)
}

/// `next` where the person's setup starts the agent by the line `line` (made-up words, as `[agent_program]` or an `[[acp_agent]]` gives them); empty where the card's starts it.
fn next_by(line: &[&str], vendor: VendorId, dirs: &[&Path], words: &[(&str, &OsStr)], is_cursio: bool) -> Next {
    let dirs: Vec<PathBuf> = dirs.iter().map(|dir| dir.to_path_buf()).collect();
    let line: Vec<String> = line.iter().map(|word| word.to_string()).collect();
    let says = |name: &str| words.iter().find(|(word, _)| *word == name).map(|(_, value)| OsString::from(value));
    next_thread(vendor, &dirs, &line, &says, is_cursio)
}

fn found(came: &Next, program: &Path) -> bool {
    matches!(came, Next::Found(run) if same_file(run, program))
}

fn named(came: &Next, program: &Path) -> bool {
    matches!(came, Next::Named(run) if run == program)
}

#[test]
fn a_thread_of_claude_runs_the_copy_that_is_found_and_what_the_person_named_where_they_named_one() {
    let computer = Computer::new("next-claude");
    let (here, theirs) = (computer.install("here", "2.1.2"), computer.install("theirs", "2.1.2"));
    for is_cursio in [false, true] {
        assert!(found(&next(VendorId::Claude, &[here.folder()], &[], is_cursio), here.program()), "no word: the copy that the places have");
        let words = [(CLAUDE_WORD, theirs.program().as_os_str())];
        assert!(named(&next(VendorId::Claude, &[here.folder()], &words, is_cursio), theirs.program()), "a whole place: the program that the person named, which the adapter runs as it is");
        for word in ["", "claude", "bin/claude"] {
            assert_eq!(next(VendorId::Claude, &[here.folder()], &[(CLAUDE_WORD, OsStr::new(word))], is_cursio), Next::Unknown, "the word {word:?} names no program that the launch hands, nor one that Cursio can tell");
        }
        assert_eq!(next(VendorId::Claude, &[], &[], is_cursio), Next::Unknown, "no copy and no word: none is known");
        let words = [(ADAPTER_WORD, theirs.program().as_os_str()), (RELAY_WORD, theirs.program().as_os_str())];
        assert!(found(&next(VendorId::Claude, &[here.folder()], &words, is_cursio), here.program()), "the words of Codex mean nothing to a Thread of Claude Code");
    }
}

#[test]
fn a_thread_of_codex_runs_the_word_of_the_adapter_then_the_word_of_the_relay_then_the_copy_that_is_found() {
    let computer = Computer::new("next-codex");
    let (here, adapters, relays) = (computer.install_codex("here", "0.45.0"), computer.install_codex("adapters", "0.45.0"), computer.install_codex("relays", "0.45.0"));
    let both = [(ADAPTER_WORD, adapters.program().as_os_str()), (RELAY_WORD, relays.program().as_os_str())];
    let relay = [(RELAY_WORD, relays.program().as_os_str())];
    for is_cursio in [false, true] {
        let came = next(VendorId::Codex, &[here.folder()], &both, is_cursio);
        assert!(named(&came, adapters.program()), "CODEX_PATH first, whatever file runs: {came:?}");
    }
    assert!(named(&next(VendorId::Codex, &[here.folder()], &relay, true), relays.program()), "then the relay's word, where the relay is in the adapter's place");
    assert!(found(&next(VendorId::Codex, &[here.folder()], &[], true), here.program()), "then the copy that the places have");
    assert!(found(&next(VendorId::Codex, &[here.folder()], &[(RELAY_WORD, OsStr::new(""))], true), here.program()), "an empty word names none");
    assert_eq!(next(VendorId::Codex, &[here.folder()], &relay, false), Next::Unknown, "a file that is not Cursio's own has no relay: the adapter runs the program of its package");
    assert_eq!(next(VendorId::Codex, &[here.folder()], &[], false), Next::Unknown);
    assert_eq!(next(VendorId::Codex, &[], &[], true), Next::Unknown, "no copy and no word: the relay runs the bare name, which is the adapter's to find");
    assert_eq!(next(VendorId::Codex, &[], &[(CLAUDE_WORD, here.program().as_os_str())], true), Next::Unknown, "the word of Claude Code means nothing to a Thread of Codex");
}

#[test]
fn an_agent_that_the_launch_hands_no_program_of_its_own_has_none_known() {
    let computer = Computer::new("next-others");
    let (claude, codex) = (computer.install("claude", "2.1.2"), computer.install_codex("codex", "0.45.0"));
    let words = [(CLAUDE_WORD, claude.program().as_os_str()), (ADAPTER_WORD, codex.program().as_os_str()), (RELAY_WORD, codex.program().as_os_str())];
    for vendor in crate::vendors::all().iter().filter(|vendor| vendor.spec().acp_quirks.own_program().is_none()) {
        assert_eq!(next(*vendor, &[claude.folder(), codex.folder()], &words, true), Next::Unknown, "{vendor:?}");
    }
}

#[test]
fn a_test_hears_the_words_that_it_says_and_nothing_of_the_environment_that_runs_it() {
    // `PATH` is set in every process that runs a test: an environment that was read would say it.
    assert_eq!(person_says("PATH"), None);
    {
        let _heard = hear(&[(ADAPTER_WORD, OsStr::new("/made/up/codex"))]);
        assert_eq!(person_says(ADAPTER_WORD), Some(OsString::from("/made/up/codex")));
        assert_eq!(person_says("PATH"), None, "what is said replaces what was heard, and nothing else is held");
    }
    assert_eq!(person_says(ADAPTER_WORD), None, "what was heard is let go of with the guard");
}

/// The version that a tab's line came to (`now`, read of the copy that the places have) as it stands for the program that the next Thread of `vendor` runs.
fn tied(vendor: VendorId, dirs: &[&Path], read: Result<&str, &str>, words: &[(&str, &OsStr)], is_cursio: bool) -> Result<String, String> {
    tied_by(&[], vendor, dirs, read, words, is_cursio)
}

/// `tied` where the person's setup starts the agent by the line `line` (made-up words); empty where the card's starts it.
fn tied_by(line: &[&str], vendor: VendorId, dirs: &[&Path], read: Result<&str, &str>, words: &[(&str, &OsStr)], is_cursio: bool) -> Result<String, String> {
    let dirs: Vec<PathBuf> = dirs.iter().map(|dir| dir.to_path_buf()).collect();
    let line: Vec<String> = line.iter().map(|word| word.to_string()).collect();
    let says = |name: &str| words.iter().find(|(word, _)| *word == name).map(|(_, value)| OsString::from(value));
    tied_read_with(vendor, &dirs, &line, read.map(str::to_string).map_err(str::to_string), &says, is_cursio)
}

#[test]
fn a_read_of_the_copy_that_a_thread_runs_stands_and_so_does_a_read_where_nothing_is_known_of_what_runs() {
    let computer = Computer::new("tied-stands");
    let (here, theirs) = (computer.install("here", "2.1.9"), computer.install("theirs", "2.1.3"));
    let dirs = [here.folder()];
    assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.9"), &[], false), Ok("2.1.9".to_string()), "no word: the Thread runs the copy that was read");
    let itself = [(CLAUDE_WORD, here.program().as_os_str())];
    assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.9"), &itself, false), Ok("2.1.9".to_string()), "the word names the copy that was read");
    for word in ["", "claude", "bin/claude"] {
        let words = [(CLAUDE_WORD, OsStr::new(word))];
        assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.9"), &words, false), Ok("2.1.9".to_string()), "the word {word:?} names no program that Cursio can tell the version of");
    }
    assert_eq!(tied(VendorId::Claude, &[], Ok("2.1.9"), &[(CLAUDE_WORD, theirs.program().as_os_str())], false), Ok("2.1.9".to_string()), "where no copy is found there is no copy that was read to put right");
    assert_eq!(tied(VendorId::Claude, &dirs, Err("it did not answer"), &[(CLAUDE_WORD, theirs.program().as_os_str())], false), Err("it did not answer".to_string()), "a read that failed stays as it is");
    for vendor in [VendorId::Omp, VendorId::Pi, VendorId::Cursor] {
        let words = [(CLAUDE_WORD, theirs.program().as_os_str()), (ADAPTER_WORD, theirs.program().as_os_str())];
        assert_eq!(tied(vendor, &dirs, Ok("2.1.9"), &words, true), Ok("2.1.9".to_string()), "{vendor:?} is handed no program of its own");
    }
}

#[test]
fn a_program_that_the_person_named_says_the_version_that_was_read_or_the_end_says_no_version_for_it() {
    let computer = Computer::new("tied-named");
    let (here, theirs) = (computer.install("here", "2.1.9"), computer.install("theirs", "2.1.9"));
    let dirs = [here.folder()];
    let words = [(CLAUDE_WORD, theirs.program().as_os_str())];
    assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.9"), &words, false), Ok("2.1.9".to_string()), "the program that runs says the version that was read: it is the version of the Thread");
    // The line changed the copy that was read and not the one that the Thread runs.
    theirs.says("2.1.3");
    assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.9"), &words, false), Err(OTHER_COPY.to_string()), "the program that runs says another version: no version is told, neither as taken nor as not taken");
    // The line changed the program that runs and not the copy that was read, which says what the row showed: that is not told as an update that did not take either.
    here.says("2.1.3");
    theirs.says("2.1.9");
    assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.3"), &words, false), Err(OTHER_COPY.to_string()), "the program that runs says a version that the copy that was read does not");
    // Neither changed: the same version, so the read stands (a line that did nothing is told as it always was).
    theirs.says("2.1.3");
    assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.3"), &words, false), Ok("2.1.3".to_string()));
    assert!(!format!("{:?}", tied(VendorId::Claude, &dirs, Ok("2.1.9"), &words, false)).contains("theirs"), "the place that the person named is in no word of the answer");
}

#[test]
fn a_program_that_the_person_named_and_that_says_no_version_is_told_as_it_is_and_a_place_is_not_named() {
    let computer = Computer::new("tied-named-unread");
    let (here, theirs) = (computer.install("here", "2.1.9"), computer.install("theirs", "2.1.9"));
    let dirs = [here.folder()];
    let words = [(CLAUDE_WORD, theirs.program().as_os_str())];
    theirs.replace_with("#!/bin/sh\necho hello\n");
    assert_eq!(tied(VendorId::Claude, &dirs, Ok("2.1.9"), &words, false), Err(agents::NO_VERSION.to_string()), "it printed no version");
    theirs.remove();
    let gone = tied(VendorId::Claude, &dirs, Ok("2.1.9"), &words, false);
    assert!(matches!(&gone, Err(why) if why != OTHER_COPY), "a program that is not there is a version that could not be read: {gone:?}");
    assert!(!format!("{gone:?}").contains("theirs"), "the place that the person named is in no word of the answer: {gone:?}");
}

#[test]
fn a_tab_of_codex_is_read_for_the_program_that_its_thread_runs_in_the_order_of_the_launch() {
    let computer = Computer::new("tied-codex");
    let (here, adapters, relays) = (computer.install_codex("here", "0.46.0"), computer.install_codex("adapters", "0.46.0"), computer.install_codex("relays", "0.45.0"));
    let dirs = [here.folder()];
    let relay = [(RELAY_WORD, relays.program().as_os_str())];
    assert_eq!(tied(VendorId::Codex, &dirs, Ok("0.46.0"), &relay, true), Err(OTHER_COPY.to_string()), "the relay runs the program of CURSIO_CODEX, which says another version");
    assert_eq!(tied(VendorId::Codex, &dirs, Ok("0.46.0"), &relay, false), Ok("0.46.0".to_string()), "a file that is not Cursio's own has no relay: nothing is known of what runs");
    let both = [(ADAPTER_WORD, adapters.program().as_os_str()), (RELAY_WORD, relays.program().as_os_str())];
    assert_eq!(tied(VendorId::Codex, &dirs, Ok("0.46.0"), &both, true), Ok("0.46.0".to_string()), "CODEX_PATH comes first, and it says the version that was read");
    adapters.says("0.45.0");
    assert_eq!(tied(VendorId::Codex, &dirs, Ok("0.46.0"), &both, true), Err(OTHER_COPY.to_string()), "and when it does not, no version is told");
    assert_eq!(tied(VendorId::Codex, &dirs, Ok("0.46.0"), &[], true), Ok("0.46.0".to_string()), "with no word the relay runs the copy that was read");
}

#[test]
fn the_end_of_a_tab_is_read_for_the_program_that_a_thread_runs_through_the_words_that_a_test_hears() {
    // `read_after_update` asks the person's environment by name and the file that runs by itself: the test says both, and the stand-ins say the rest.
    let computer = Computer::new("tied-end");
    let (here, theirs) = (computer.install("here", "2.1.9"), computer.install("theirs", "2.1.3"));
    let dirs = vec![here.folder().to_path_buf()];
    let heard = hear(&[(CLAUDE_WORD, theirs.program().as_os_str())]);
    assert_eq!(agents::read_after_update(VendorId::Claude, &dirs, Some("2.1.3"), &[]), Err(OTHER_COPY.to_string()), "the copy that was read says the new version and the program that runs does not");
    theirs.says("2.1.9");
    assert_eq!(agents::read_after_update(VendorId::Claude, &dirs, Some("2.1.3"), &[]), Ok("2.1.9".to_string()), "the program that runs says it too: the update took for the Thread");
    drop(heard);
    theirs.says("2.1.3");
    assert_eq!(agents::read_after_update(VendorId::Claude, &dirs, Some("2.1.3"), &[]), Ok("2.1.9".to_string()), "with no word the Thread runs the copy that was read, as it always was");
}

// ---- a Thread that the person's own line starts -------------------------------------------------------------------------------------------------------------------------------------------

/// A line of the person's own that the card of Claude Code knows (its adapter's package at another version), and one that it does not (a wrapper, which runs what it was written to run).
const KNOWN_CLAUDE_LINE: [&str; 3] = ["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"];
const WRAPPER_LINE: [&str; 2] = ["/made/up/wrapper", "--go"];

/// The same for Codex: the adapter's package at another version, which Cursio's relay stands in front of, and a fork of the adapter, which it does not.
const PACKAGE_CODEX_LINE: [&str; 3] = ["npx", "-y", "@agentclientprotocol/codex-acp@2.12.0"];
const FORK_CODEX_LINE: [&str; 1] = ["/made/up/forks/codex-acp"];

#[test]
fn a_thread_that_a_line_of_the_persons_own_starts_is_asked_the_rules_of_that_line_and_a_line_that_the_card_does_not_know_has_none() {
    let computer = Computer::new("line-claude");
    let (here, theirs) = (computer.install("here", "2.1.9"), computer.install("theirs", "2.1.3"));
    let dirs = [here.folder()];
    let words = [(CLAUDE_WORD, theirs.program().as_os_str())];
    let nothing: [(&str, &OsStr); 0] = [];
    for is_cursio in [false, true] {
        assert!(found(&next_by(&KNOWN_CLAUDE_LINE, VendorId::Claude, &dirs, &[], is_cursio), here.program()), "a line that the card knows, and no word: the copy that the places have, handed to the adapter");
        assert!(named(&next_by(&KNOWN_CLAUDE_LINE, VendorId::Claude, &dirs, &words, is_cursio), theirs.program()), "a line that the card knows, and a word: the program that the adapter runs as it is");
        for said in [&nothing[..], &words[..]] {
            assert_eq!(next_by(&WRAPPER_LINE, VendorId::Claude, &dirs, said, is_cursio), Next::Unknown, "a wrapper is handed no copy and reads no word: what it runs is not known");
        }
    }
}

#[test]
fn a_tab_of_an_agent_that_a_line_of_the_persons_own_starts_is_read_for_that_line() {
    let computer = Computer::new("line-tab");
    let (here, theirs) = (computer.install("here", "2.1.9"), computer.install("theirs", "2.1.3"));
    let dirs = [here.folder()];
    let words = [(CLAUDE_WORD, theirs.program().as_os_str())];
    assert_eq!(tied_by(&KNOWN_CLAUDE_LINE, VendorId::Claude, &dirs, Ok("2.1.9"), &words, false), Err(OTHER_COPY.to_string()), "the adapter that the card knows runs the program that the person named, which says another version");
    assert_eq!(tied_by(&WRAPPER_LINE, VendorId::Claude, &dirs, Ok("2.1.9"), &words, false), Ok("2.1.9".to_string()), "a wrapper's program is not the named one: nothing is known, and the read stands");
    assert_eq!(tied_by(&WRAPPER_LINE, VendorId::Claude, &dirs, Ok("2.1.9"), &[], false), Ok("2.1.9".to_string()), "and with no word it stands too");
    assert_eq!(tied_by(&WRAPPER_LINE, VendorId::Claude, &dirs, Err("it did not answer"), &words, false), Err("it did not answer".to_string()), "a read that failed stays as it is");
}

#[test]
fn a_thread_of_codex_that_a_line_of_the_persons_own_starts_has_the_relay_only_where_the_line_is_the_package() {
    let computer = Computer::new("line-codex");
    let (here, adapters, relays) = (computer.install_codex("here", "0.46.0"), computer.install_codex("adapters", "0.45.0"), computer.install_codex("relays", "0.45.0"));
    let dirs = [here.folder()];
    let both = [(ADAPTER_WORD, adapters.program().as_os_str()), (RELAY_WORD, relays.program().as_os_str())];
    let relay = [(RELAY_WORD, relays.program().as_os_str())];
    let nothing: [(&str, &OsStr); 0] = [];
    for is_cursio in [false, true] {
        for said in [&both[..], &relay[..], &nothing[..]] {
            assert_eq!(next_by(&PACKAGE_CODEX_LINE, VendorId::Codex, &dirs, said, is_cursio), next(VendorId::Codex, &dirs, said, is_cursio), "the package at another version is asked the order of the card's own line");
            assert_eq!(next_by(&FORK_CODEX_LINE, VendorId::Codex, &dirs, said, is_cursio), Next::Unknown, "a fork has no relay in front of it and runs what it carries");
        }
    }
}

#[test]
fn a_session_that_is_gone_back_to_runs_the_program_that_a_new_one_does_and_the_shared_server_is_not_asked() {
    // The line that goes back to a session of Codex is the adapter's line behind `cursio codex-bridge --resume ID --` (`codex_bridge::wrap`), made here of made-up words. The program that the adapter is handed
    // is the same, so the update is told for the same program; what the shared server that holds the session runs is in no word of the line, and nothing asks it.
    let computer = Computer::new("line-resumed");
    let (here, relays) = (computer.install_codex("here", "0.46.0"), computer.install_codex("relays", "0.45.0"));
    let dirs = [here.folder()];
    let relay = [(RELAY_WORD, relays.program().as_os_str())];
    for line in [&PACKAGE_CODEX_LINE[..], &FORK_CODEX_LINE[..]] {
        let own: Vec<String> = line.iter().map(|word| word.to_string()).collect();
        let resumed = crate::codex_bridge::wrap(&own, Some("session-1"));
        assert_ne!(resumed, own, "the line that goes back to a session runs the adapter behind the bridge");
        let behind: Vec<&str> = resumed.iter().map(String::as_str).collect();
        for is_cursio in [false, true] {
            assert_eq!(next_by(&behind, VendorId::Codex, &dirs, &relay, is_cursio), next_by(line, VendorId::Codex, &dirs, &relay, is_cursio), "{line:?}");
        }
    }
}

#[test]
fn a_line_of_the_persons_own_that_starts_the_programs_own_file_by_a_whole_place_runs_that_file_for_any_agent() {
    let computer = Computer::new("line-own-program");
    let here = computer.install("here", "2.1.9");
    let dirs = [here.folder()];
    let place = "/made/up/nightly/gemini";
    assert!(matches!(next_by(&[place, "--acp"], VendorId::Gemini, &dirs, &[], true), Next::Named(run) if run == Path::new(place)), "the file that the line names is the program of the agent");
    for line in [&["gemini", "--acp"][..], &["./gemini"][..], &["/made/up/nightly/not-gemini", "--acp"][..], &["npx", "-y", "some-wrapper"][..], &[][..]] {
        assert_eq!(next_by(line, VendorId::Gemini, &dirs, &[], true), Next::Unknown, "{line:?}: a bare name is looked up by the Thread's own PATH, and another program runs what it was written to run");
    }
    // An agent whose card has an adapter or a relay between a Thread and its program: a line that starts the program itself runs that file, and what the adapter or the relay is handed is not asked.
    let words = [(CLAUDE_WORD, here.program().as_os_str()), (RELAY_WORD, here.program().as_os_str())];
    for (vendor, program) in [(VendorId::Claude, "/made/up/tools/claude"), (VendorId::Codex, "/made/up/tools/codex")] {
        for is_cursio in [false, true] {
            assert!(matches!(next_by(&[program, "--acp"], vendor, &dirs, &words, is_cursio), Next::Named(run) if run == Path::new(program)), "{vendor:?}: the line starts the program itself");
        }
    }
}

#[test]
fn the_line_that_starts_a_thread_is_the_persons_where_the_setup_has_one_for_that_agent_and_none_otherwise() {
    let by_key = |key: &str, line: &str| Config { agent_program: [(key.to_string(), line.to_string())].into(), ..Config::default() };
    let own = |name: &str| Config { own_acp: vec![AcpAgentConfig { name: name.to_string(), command: "/made/up/wrapper".to_string(), args: vec!["--go".to_string()], ..AcpAgentConfig::default() }], ..Config::default() };
    assert!(line_of(VendorId::Claude, &Config::default()).is_empty(), "the person has no line: the card's starts the Thread");
    assert_eq!(line_of(VendorId::Claude, &by_key("claude", "/made/up/wrapper --go")), WRAPPER_LINE);
    assert!(line_of(VendorId::Codex, &by_key("claude", "/made/up/wrapper --go")).is_empty(), "a line is the one of the agent whose key it names");
    assert!(line_of(VendorId::Claude, &by_key("claude", &VendorId::Claude.spec().default_acp_command.expect("a line of its own"))).is_empty(), "the card's own line, said again, is no other line");
    assert!(line_of(VendorId::Claude, &by_key("claude", "a | b")).is_empty(), "a line that is no program and its words is told where it is written, and the agent starts as it did");
    assert_eq!(line_of(VendorId::Claude, &own("Claude Code")), WRAPPER_LINE, "an agent of the person's own that takes the card's name stands in its place");
    assert!(line_of(VendorId::Claude, &own("My own agent")).is_empty(), "an agent of another name is another agent, and no Thread of this one");
}

#[test]
fn the_direct_omp_line_resolves_again_but_a_wrapper_keeps_its_own_rules() {
    let computer = Computer::new("next-omp");
    let folder = computer.root().join("tools");
    std::fs::create_dir(&folder).unwrap();
    let path = crate::testkit::stage::executable(&folder.join("omp"), "#!/bin/sh\necho 19.2.0\n");
    assert!(matches!(next(VendorId::Omp, &[&folder], &[], true), Next::Found(program) if program == path));
    let custom = vec!["wrapper".to_string(), "omp".to_string()];
    assert_eq!(next_thread(VendorId::Omp, &[folder], &custom, &|_| None, true), Next::Unknown);
}
