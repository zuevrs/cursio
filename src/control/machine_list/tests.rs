//! What `cursio machine list` says: the document, the lines for a person, and the probe, against stand-ins for ssh (a small `sh` program each, never a
//! real ssh and never a real Cursio). Nothing here opens a pseudo-terminal or a window.

use super::*;
use crate::cli_contract_tests::shapes_tests::conforms;
#[cfg(unix)]
use crate::computers_tests::{Stand, computer};
#[cfg(unix)]
use std::time::Instant;

fn shape() -> Value {
    serde_json::from_str(include_str!("../../cli_contract_tests/shapes/machine-list.json")).expect("the shape file of `machine list`")
}

fn named(name: &str, host: &str, command: Option<&str>) -> MachineConfig {
    MachineConfig { name: name.to_string(), host: host.to_string(), command: command.map(str::to_string), ssh_args: Vec::new(), watch: false }
}

/// What a Computer is that has a host, a program of its own and an ssh option that a Manager has no use for and that are not its to read.
fn two() -> Vec<MachineConfig> {
    let mut devbox = named("devbox", "me@devbox.example.com", None);
    devbox.ssh_args = vec!["-p".into(), "2222".into()];
    devbox.watch = true;
    vec![devbox, named("lab", "root@10.1.2.3", Some("/opt/cursio/bin/cursio --token SECRET-WORD"))]
}

#[test]
fn a_list_with_no_computer_says_so_in_both_forms() {
    assert_eq!(machine_list_json(&[], None), json!([]));
    assert_eq!(machine_list_json(&[], Some(&[])), json!([]));
    assert_eq!(machine_list_text(&[], None), "no Computer is set up: see [[machine]] in the config\n");
}

#[test]
fn each_computer_is_a_name_and_a_kind_and_nothing_of_how_it_is_reached() {
    let machines = two();
    let document = machine_list_json(&machines, None);
    assert_eq!(
        document,
        json!([
            {"name": "devbox", "kind": "ssh", "watch": true, "ready": null, "why": null},
            {"name": "lab", "kind": "program", "watch": false, "ready": null, "why": null},
        ])
    );
    // Not the host, not the text of the program, not an option of ssh: a Manager that reads the list has no use for them and a log may keep them.
    for text in [document.to_string(), machine_list_text(&machines, None)] {
        for secret in ["example.com", "10.1.2.3", "/opt/cursio", "SECRET-WORD", "2222", "--token"] {
            assert!(!text.contains(secret), "`{secret}` is in {text}");
        }
    }
    assert_eq!(machine_list_text(&machines, None), "devbox  ssh\nlab  program\n");
}

#[test]
fn the_keys_are_the_same_whether_nobody_asked_or_every_answer_is_there() {
    let machines = two();
    let answers = [Answer::ready(), Answer::not("ssh could not reach it")];
    let documents = [machine_list_json(&machines, None), machine_list_json(&machines, Some(&answers)), machine_list_json(&[], None)];
    for document in &documents {
        let faults = conforms(&shape(), document);
        assert!(faults.is_empty(), "cursio machine list --json against shapes/machine-list.json: {faults:#?}\nthe document: {document:#}");
    }
    assert_eq!(documents[1][0]["ready"], json!(true));
    assert_eq!(documents[1][0]["why"], Value::Null);
    assert_eq!(documents[1][1]["ready"], json!(false));
    assert_eq!(documents[1][1]["why"], json!("ssh could not reach it"));
    assert_eq!(
        machine_list_text(&machines, Some(&answers)),
        "devbox  ssh  ready\nlab  program  not ready: ssh could not reach it\n"
    );
}

#[test]
fn a_name_is_cut_whole_and_a_line_break_in_it_is_one_space() {
    // A family of emoji is one cluster: the cut falls after the sixtieth char at the last whole one, never inside it.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let long = format!("{}{family}{family}", "a".repeat(58));
    let said = machine_list_json(&[named(&long, "me@x", None)], None)[0]["name"].as_str().unwrap().to_string();
    assert_eq!(said.chars().count(), 58, "{said:?}: the family does not fit and is left out whole");
    assert!(said.chars().all(|c| c == 'a'));
    let broken = machine_list_json(&[named("two\nlines\tand a tab", "me@x", None)], None)[0]["name"].as_str().unwrap().to_string();
    assert_eq!(broken, "two lines and a tab");
    assert_eq!(machine_list_text(&[named("two\nlines", "me@x", None)], None), "two lines  ssh\n");
}

#[test]
fn a_name_has_no_mark_in_it_that_turns_the_line_round() {
    // The nine marks of "Trojan Source" make the end of a line read as its beginning; the names are what a Manager reads and a person looks at, so they are said as they read from the left.
    let name = "dev\u{202e}box\u{2066}1\u{2069}";
    assert_eq!(machine_list_json(&[named(name, "me@x", None)], None)[0]["name"], json!("devbox1"));
    assert_eq!(machine_list_text(&[named(name, "me@x", None)], None), "devbox1  ssh\n");
    // They are not counted in the length that a name may have.
    let long = format!("{}{}", "\u{202e}a".repeat(NAME_MOST), "\u{202e}b");
    assert_eq!(machine_list_json(&[named(&long, "me@x", None)], None)[0]["name"], json!("a".repeat(NAME_MOST)));
}

/// The answer of a Computer whose ssh is `script`, in the time a stand-in is given.
#[cfg(unix)]
fn asked(stand: &Stand, name: &str, script: &str) -> Answer {
    let ssh = stand.ssh(name, script);
    probe_with(&ssh, &computer(None), Duration::from_secs(20))
}

#[cfg(unix)]
#[test]
fn a_cursio_that_answers_is_ready_and_each_way_that_it_does_not_has_its_own_words() {
    let stand = Stand::new("machine-list-answers");
    let table: [(&str, &str, Option<&str>); 9] = [
        ("a Cursio that says its build", "echo abc123; exit 0", None),
        ("an old Cursio that does not know the flag", "echo 'cursio: --build is not an option' >&2; exit 2", None),
        ("a login that is refused", "echo 'me@devbox.example.com: Permission denied (publickey).' >&2; exit 255", Some("ssh needs a key: no password is asked")),
        ("a host that is not trusted yet", "echo 'Host key verification failed.' >&2; exit 255", Some("ssh does not know its host key yet")),
        (
            "a key that is not the one on record",
            "echo '@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @' >&2; exit 255",
            Some("its host key is not the one ssh has on record"),
        ),
        ("a far shell with no Cursio", "echo 'sh: 1: exec: cursio: not found' >&2; exit 127", Some("Cursio is not installed there, or not where its entry looks")),
        ("a far shell that says nothing", "exit 127", Some("Cursio is not installed there, or not where its entry looks")),
        ("an ssh that ends with no word", "exit 255", Some("ssh could not reach it")),
        ("a name that is not known", "echo 'ssh: Could not resolve hostname devbox.example.com: Name or service not known' >&2; exit 255", Some("ssh could not reach it")),
    ];
    for (at, (what, script, why)) in table.iter().enumerate() {
        let answer = asked(&stand, &format!("ssh-{at}"), script);
        assert_eq!(answer.ready, why.is_none(), "{what}: {answer:?}");
        assert_eq!(answer.why.as_deref(), *why, "{what}");
    }
}

#[cfg(unix)]
#[test]
fn what_the_far_end_said_is_never_in_what_is_told() {
    let stand = Stand::new("machine-list-never-said");
    for (at, script) in [
        "echo 'FAR-WORDS devbox.example.com Permission denied (publickey).' >&2; exit 255",
        "echo 'FAR-WORDS Host key verification failed.' >&2; exit 255",
        "echo 'FAR-WORDS not found' >&2; exit 127",
        "echo 'FAR-WORDS' >&2; echo 'FAR-WORDS'; exit 3",
        "echo 'FAR-WORDS' >&2; exit 255",
    ]
    .iter()
    .enumerate()
    {
        let answer = asked(&stand, &format!("ssh-{at}"), script);
        let told = format!("{} {}", machine_list_json(&[computer(None)], Some(std::slice::from_ref(&answer))), machine_list_text(&[computer(None)], Some(&[answer])));
        assert!(!told.contains("FAR-WORDS") && !told.contains("devbox.example.com"), "{script}: {told}");
    }
}

#[cfg(unix)]
#[test]
fn a_computer_that_does_not_answer_is_ended_when_the_patience_is_over_and_says_so() {
    let stand = Stand::new("machine-list-silent");
    let ssh = stand.ssh("ssh", "exec sleep 60");
    let began = Instant::now();
    let answer = probe_with(&ssh, &computer(None), Duration::from_secs(2));
    assert_eq!(answer, Answer::not("no answer in 2 seconds"));
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(20), Duration::from_secs(60)), "it was waited for {:?}", began.elapsed());
}

#[cfg(unix)]
#[test]
fn the_computers_are_asked_at_the_same_time_not_one_after_the_other() {
    // Each stand-in says it is there and waits until the other one has said so: asked one after the other, the first would wait out its patience
    // and be ended, so it is not a clock that this proves.
    let stand = Stand::new("machine-list-together");
    let script = "D=$(dirname \"$0\"); host=; while [ $# -gt 0 ]; do if [ \"$1\" = \"--\" ]; then host=$2; break; fi; shift; done\n\
                  case \"$host\" in\n\
                    one@host) mine=\"$D/one\"; other=\"$D/two\" ;;\n\
                    two@host) mine=\"$D/two\"; other=\"$D/one\" ;;\n\
                    *) exit 255 ;;\n\
                  esac\n\
                  : > \"$mine\"\n\
                  n=0; while [ ! -e \"$other\" ] && [ $n -lt 400 ]; do sleep 0.05; n=$((n+1)); done\n\
                  [ -e \"$other\" ] && echo abc123 && exit 0\n\
                  exit 255";
    let ssh = stand.ssh("ssh", script);
    let machines = [named("one", "one@host", None), named("two", "two@host", None)];
    let answers = probe_all_with(&ssh, &machines, Duration::from_secs(15), PROBE_MOST);
    assert_eq!(answers, vec![Answer::ready(), Answer::ready()]);
}

#[cfg(unix)]
#[test]
fn the_question_is_one_that_starts_nothing_and_goes_without_a_password() {
    let stand = Stand::new("machine-list-question");
    let ssh = stand.ssh("ssh", "D=$(dirname \"$0\"); printf '%s\\n' \"$@\" > \"$D/said\"; echo abc123");
    let answer = probe_with(&ssh, &computer(None), Duration::from_secs(20));
    assert_eq!(answer, Answer::ready());
    let said = std::fs::read_to_string(std::path::Path::new(&ssh).with_file_name("said")).expect("what ssh was given");
    assert!(said.lines().any(|line| line == "BatchMode=yes"), "no password may be asked: {said}");
    assert!(said.contains("'--build'"), "the question is the build: {said}");
    assert!(!said.contains("--stdio"), "no session server is asked for: {said}");
    assert!(!said.contains("agent") && !said.contains("spawn"), "{said}");
}

#[cfg(unix)]
#[test]
fn a_host_that_ssh_would_read_as_an_option_is_never_given_to_it() {
    let stand = Stand::new("machine-list-option");
    let ssh = stand.ssh("ssh", "D=$(dirname \"$0\"); : > \"$D/ran\"; exit 0");
    for host in ["-oProxyCommand=touch /tmp/never", "me@devbox with space", ""] {
        let answer = probe_with(&ssh, &named("odd", host, None), Duration::from_secs(20));
        assert_eq!(answer, Answer::not("its host is not a name ssh can take"), "{host:?}");
    }
    assert!(!std::path::Path::new(&ssh).with_file_name("ran").exists(), "ssh was started for a host that is no place");
}

#[cfg(unix)]
#[test]
fn the_answers_are_in_the_order_of_the_list_and_only_the_first_few_are_asked() {
    let stand = Stand::new("machine-list-many");
    let ssh = stand.ssh("ssh", "echo abc123");
    // Three are asked of five: the bound is a number that the function is given, so that no test starts two dozen programs at once.
    let machines: Vec<MachineConfig> = (0..5).map(|at| named(&format!("m{at}"), &format!("me@host{at}"), None)).collect();
    let answers = probe_all_with(&ssh, &machines, Duration::from_secs(30), 3);
    assert_eq!(answers.len(), machines.len());
    assert!(answers[..3].iter().all(|answer| answer.ready), "{answers:?}");
    let left = Answer::not("not asked: only the first 3 are");
    assert!(answers[3..].iter().all(|answer| *answer == left), "{answers:?}");
    let told = machine_list_json(&machines, Some(&answers));
    assert_eq!(told.as_array().map(Vec::len), Some(machines.len()));
    assert_eq!(told[3]["ready"], json!(false));
    assert_eq!(told[0]["ready"], json!(true));
    // And the bound that the command line has is a few dozen at most.
    assert!((8..=32).contains(&PROBE_MOST), "{PROBE_MOST}");
}
