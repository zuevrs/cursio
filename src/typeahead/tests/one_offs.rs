//! "Is what would be offered a one-off?": an id, a hash, a number, an address or a message in the part that is not typed yet.

use crate::typeahead::tail::one_off_after;

fn one_off(typed: &str, line: &str) -> bool {
    assert!(line.starts_with(typed), "{typed:?} is not the beginning of {line:?}");
    one_off_after(typed, line)
}

#[test]
fn an_id_a_hash_a_number_an_address_and_a_message_are_one_offs() {
    for (typed, line) in [
        ("omp", "omp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf"),
        ("run ", "run --id=0192e2b0-8c1a-7d4e-9f3b-5a6c7d8e9f01"),
        ("git show ", "git show 3f2a9c1"),
        ("git checkout ", "git checkout 3f2a9c1d4e5b6a7988990011223344556677889a"),
        ("docker logs ", "docker logs 4f3c2b1a9d8e"),
        ("kill ", "kill 482139"),
        ("curl ", "curl https://example.com/x"),
        ("open ", "open www.example.com"),
        ("git commit -m ", "git commit -m \"fix the typo in the readme\""),
        ("git commit -m ", "git commit -m 'fix the typo in the readme'"),
    ] {
        assert!(one_off(typed, line), "{line}");
    }
}

#[test]
fn what_people_type_again_is_not_a_one_off() {
    for (typed, line) in [
        ("git ", "git checkout main"),
        ("git commit -m ", "git commit -m \"wip\""),
        ("kill ", "kill 4821"),
        ("python3 -m http.server ", "python3 -m http.server 8000"),
        ("node ", "node v18.17.1"),
        ("ssh ", "ssh root@192.168.1.5"),
        ("echo ", "echo deadbeef"),
        ("git checkout ", "git checkout feature-1234abc"),
        ("omp", "omp --continue"),
        ("cargo test ", "cargo test --locked --release --features offscreen suggest::"),
        ("cd ", "cd ~/projects/cursio"),
    ] {
        assert!(!one_off(typed, line), "{line}");
    }
}

#[test]
fn a_hash_has_both_digits_and_letters_so_a_word_of_letters_is_a_name() {
    assert!(one_off("echo ", "echo cafe1234"));
    assert!(!one_off("echo ", "echo facade"));
    assert!(!one_off("echo ", "echo 1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef0"), "longer than any hash");
}

#[test]
fn a_word_that_is_begun_by_hand_is_being_typed_and_is_finished_from_what_is_known() {
    let line = "omp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf";
    assert!(one_off("omp --resume ", line));
    assert!(!one_off("omp --resume 0", line));
    assert!(!one_off("omp --resume 01a1", line));
    let message = "git commit -m \"fix the typo in the readme\"";
    assert!(one_off("git commit -m ", message));
    assert!(!one_off("git commit -m \"fix", message));
    assert!(!one_off("git commit -m \"", message));
    // But a one-off after the word that is typed is still one.
    assert!(one_off("git checkout -b f", "git checkout -b feature --track 3f2a9c1"));
}
