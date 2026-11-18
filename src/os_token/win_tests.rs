//! The token of this program and the start of a program with a reduced copy of it, on the system itself (`b2447`). A reduced copy is made of the token that the test program has, so
//! what these show depends on what that is: from a terminal that is not run as an administrator the copy is of an ordinary token, and from one that is it is the real thing, a token
//! that is elevated made into one that is not. The test that starts a program prints what its own token is (`parent elevated=...`, with `--nocapture`), so that a run says which of the
//! two it was.
//!
//! The program that is started is THIS test program, started again with `--exact` and told by its environment what to do (`CURSIO_TEST_TOKEN_CHILD`), as the server tests do. It is ended
//! (and waited for) when the test ends, however it ends.

use super::tests::aces_of;
use super::win::{HIGH, MEDIUM, TO_COPY, TOKEN_QUERY, Token, is_elevated, is_elevated_program, reduced_from, reduced_token, spawn_with};
use super::{ADMINISTRATORS_SID, SYSTEM_SID, Spawned, Way, lets_through, spawn_reduced, start_detached_as};
use crate::testkit::scratch::Scratch;
use std::io::Read as _;
use std::process::Command;
use std::time::{Duration, Instant};

/// Set in the child that is to say what its token is: the folder that it is started in.
const CHILD: &str = "CURSIO_TEST_TOKEN_CHILD";
const CHILD_TEST: &str = "os_token::win_tests::a_child_says_what_its_token_is_when_the_test_that_started_it_asks";

/// What a program says of its own token: whether it is elevated, its level of integrity by name, its privileges, and whether what it makes is the person's. It is the line that the
/// child says, and what the server of a test says of its own token (`server::windows_tests`).
pub(crate) fn token_report() -> String {
    let token = Token::of_this_program(TOKEN_QUERY).expect("the token of this program is opened");
    format!(
        "elevated={} integrity={} privileges={:?} owner_is_person={}",
        token.elevated().expect("whether the token is elevated is read"),
        level_name(token.integrity().expect("the level of integrity is read")),
        token.privileges().expect("the privileges are read"),
        token.owner().expect("the owner is read") == token.user().expect("the person is read"),
    )
}

/// The name of a level of integrity.
fn level_name(level: u32) -> String {
    match level {
        0x1000 => "low".to_string(),
        MEDIUM => "medium".to_string(),
        HIGH => "high".to_string(),
        0x4000 => "system".to_string(),
        other => format!("{other:#x}"),
    }
}

/// What a child that is this test program says and does when `CURSIO_TEST_TOKEN_CHILD` is set: its token, whether it has nothing to read, whether it is in the folder that it was told,
/// what the command gave it in the environment and took out of it. It does nothing in a plain run of the tests.
#[test]
fn a_child_says_what_its_token_is_when_the_test_that_started_it_asks() {
    let Some(folder) = std::env::var_os(CHILD) else {
        return;
    };
    let nothing_to_read = matches!(std::io::stdin().read(&mut [0_u8; 1]), Ok(0));
    let in_its_folder = std::env::current_dir().is_ok_and(|here| here.as_os_str().eq_ignore_ascii_case(&folder));
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!(
        "\nTOKEN {} stdin_empty={nothing_to_read} in_its_folder={in_its_folder} note={} no_username={}",
        token_report(),
        std::env::var("CURSIO_TEST_TOKEN_NOTE").unwrap_or_default(),
        std::env::var_os("USERNAME").is_none(),
    );
}

/// A program that a test started: ended when this is dropped, so that a test that fails leaves no program behind it.
struct Ending(u32);

impl Drop for Ending {
    fn drop(&mut self) {
        let _ = crate::os_process::kill_hard(self.0 as i32);
    }
}

#[test]
fn a_reduced_token_is_not_elevated_has_the_ordinary_level_and_one_privilege_and_what_it_makes_is_the_persons_and_the_systems() {
    let own = Token::of_this_program(TOKEN_QUERY).unwrap();
    println!("parent {}", token_report());
    let reduced = reduced_token().expect("a reduced copy of the token of this program is made");
    assert!(!reduced.elevated().unwrap(), "the copy is not elevated, whatever the token that it was made of is");
    assert_eq!(reduced.integrity().unwrap(), own.integrity().unwrap().min(MEDIUM), "its level is the ordinary one, or lower where the token was lower: it is never raised");
    let privileges = reduced.privileges().unwrap();
    assert!(privileges.iter().all(|privilege| *privilege == 23), "no privilege is left but `SeChangeNotifyPrivilege`: {privileges:?}");
    let groups = reduced.groups().unwrap();
    assert!(!groups.is_empty(), "the groups of the copy are read");
    assert!(!groups.iter().any(|(sid, attributes)| sid == &ADMINISTRATORS_SID && lets_through(*attributes)), "the group of the administrators, where there is one, can only deny");

    let person = reduced.user().unwrap();
    assert_eq!(person, own.user().unwrap(), "it is the token of the same person");
    assert_eq!(reduced.owner().unwrap(), person, "what a program with it makes is owned by the person, not by the administrators that it can only deny");
    let want = vec![(0, 0, 0x1000_0000, person), (0, 0, 0x1000_0000, SYSTEM_SID.to_vec())];
    assert_eq!(aces_of(&reduced.default_dacl().unwrap()), Some(want), "and may be opened by the person and the system, so that the server can open its own panes' programs and the person's programs can open the server");
}

/// The SID of everyone (`S-1-1-0`): a group that every token has, and that counts for access in an ordinary one.
const EVERYONE: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];

#[test]
fn a_group_that_is_named_when_the_copy_is_made_is_read_back_as_one_that_can_only_deny() {
    // The group of the administrators is in the token of an administrator and in no other, so the call that names it is tried here on a group that every token has.
    let own = Token::of_this_program(TO_COPY).unwrap();
    let group = |token: &Token| token.groups().unwrap().into_iter().find(|(sid, _)| sid == &EVERYONE).map(|(_, attributes)| attributes);
    let before = group(&own).expect("every token has the group of everyone");
    assert!(lets_through(before), "the group of everyone counts for what the token may do: {before:#x}");

    // The SID lies at an address that is not a multiple of four, as a constant array of bytes may: the system refuses a SID there as an invalid access to memory, so the call has to give it
    // a copy that is aligned.
    let mut memory = vec![0_u8; EVERYONE.len() + 4];
    let skew = (0..4).find(|skew| (memory.as_ptr() as usize + skew) % 4 == 1).unwrap();
    memory[skew..skew + EVERYONE.len()].copy_from_slice(&EVERYONE);
    let odd = &memory[skew..skew + EVERYONE.len()];
    assert_ne!(odd.as_ptr() as usize % 4, 0);

    let copy = reduced_from(&own, &[odd]).expect("the copy is made with the group named");
    let after = group(&copy).expect("the copy has the group still");
    assert!(!lets_through(after), "named, the group can only deny in the copy: {after:#x}");
    let plain = reduced_from(&own, &[]).expect("a copy that names no group is made as well");
    assert!(group(&plain).is_some_and(lets_through), "a group that is not named is as it was");
}

#[test]
fn the_level_of_integrity_of_a_copy_is_lowered_to_the_level_that_is_asked_and_read_back() {
    // The level that an ordinary program may lower its own to, which is the call that a copy of an elevated token needs (from high to the ordinary level), tried on a level that
    // any program can reach.
    const LOW: u32 = 0x1000;
    let own = Token::of_this_program(TO_COPY).unwrap();
    let copy = reduced_from(&own, &[]).unwrap();
    let before = copy.integrity().unwrap();
    assert!(before > LOW, "a program that is started by a person for this test has a level above the low one: {before:#x}");
    copy.lower_integrity_to(LOW).expect("the level of the copy is lowered");
    assert_eq!(copy.integrity().unwrap(), LOW);
    assert_eq!(own.integrity().unwrap(), before, "and the token that it was made of is as it was");
}

/// Starts this test program again as the child that says what its token is, by the start that `spawn` makes (given the command and the log), waits for it to end, and gives the line that
/// it said on the log that it was given.
fn what_a_child_says(spawn: impl FnOnce(&Command, &std::fs::File) -> std::io::Result<Spawned>) -> String {
    let scratch = Scratch::new("token-child");
    let home = scratch.create();
    // A folder that has a space and a name that is not ASCII, as the folder of a person may.
    let folder = home.join("Анна Ли");
    std::fs::create_dir(&folder).unwrap();
    let log_path = home.join("child.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"]).env(CHILD, &folder).env("CURSIO_TEST_TOKEN_NOTE", "ünï-ö").env_remove("USERNAME").current_dir(&folder);

    let started = spawn(&command, &log).expect("a program is started with a reduced token");
    let _ending = Ending(started.id());
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
    while crate::os_process::seen(started.id() as i32) != Some(false) {
        assert!(Instant::now() < until, "waited for the program to end");
        std::thread::sleep(Duration::from_millis(25));
    }
    // The program says that it has ended a moment before the system lets go of the folder that it ran in, and a folder that a program is in cannot be removed: the test waits for it to
    // be free (the last thing that it needs the folder for), so that the folder of the test is taken away with the test and not left in the temporary folder.
    let free = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while std::fs::remove_dir(&folder).is_err() && Instant::now() < free {
        std::thread::sleep(Duration::from_millis(25));
    }

    let said = std::fs::read_to_string(&log_path).unwrap();
    said.lines().find(|line| line.starts_with("TOKEN ")).unwrap_or_else(|| panic!("the program said what its token is, on the log that it was given: {said}")).to_string()
}

#[test]
fn a_program_that_is_started_with_a_copy_whose_level_was_lowered_is_started_without_a_privilege_to_assign_it_and_has_that_level() {
    // What an elevated program's copy goes through (its level is lowered, and what it makes is the person's) and is then given to a new program, which the system allows for a copy of the
    // token that the program has without `SeAssignPrimaryTokenPrivilege`: tried here on a level that any program can lower its copy to.
    let line = what_a_child_says(|command, log| {
        let copy = reduced_from(&Token::of_this_program(TO_COPY)?, &[])?;
        copy.lower_integrity_to(0x1000)?;
        copy.belong_to_the_person()?;
        spawn_with(&copy, command, log)
    });
    let words: Vec<&str> = line.split(' ').collect();
    for part in ["elevated=false", "integrity=low", "owner_is_person=true", "in_its_folder=true"] {
        assert!(words.contains(&part), "`{part}` is not in what the program said: {line}");
    }
}

#[test]
fn a_program_that_is_started_with_a_reduced_token_has_that_token_and_the_folder_the_environment_and_the_handles_it_was_given() {
    let line = what_a_child_says(spawn_reduced);
    let words: Vec<&str> = line.split(' ').collect();
    let own = Token::of_this_program(TOKEN_QUERY).unwrap().integrity().unwrap();
    let level = format!("integrity={}", level_name(own.min(MEDIUM)));
    for part in ["elevated=false", level.as_str(), "owner_is_person=true", "stdin_empty=true", "in_its_folder=true", "note=ünï-ö", "no_username=true"] {
        assert!(words.contains(&part), "`{part}` is not in what the program said: {line}");
    }
    let privileges = words.iter().find_map(|word| word.strip_prefix("privileges=")).unwrap_or("none said");
    assert!(privileges == "[23]" || privileges == "[]", "no privilege is left but `SeChangeNotifyPrivilege`: {privileges}");
}

#[test]
fn a_reduced_start_of_a_program_that_is_not_there_is_an_error_that_says_what_to_do_and_starts_nothing() {
    let scratch = Scratch::new("token-missing");
    let home = scratch.create();
    let log = std::fs::File::create(home.join("log")).unwrap();
    let mut command = Command::new(home.join("no-such-program.exe"));
    let error = start_detached_as(Way::Reduced, &mut command, &log).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    let said = error.to_string();
    assert!(said.contains("it is not there"), "the cause is said: {said}");
    assert!(said.contains("terminal that is not run as an administrator"), "and what a person does: {said}");
}

#[test]
fn whether_a_program_is_elevated_can_be_asked_by_its_number_and_a_number_that_is_no_program_is_an_error_and_not_a_no() {
    let own = std::process::id();
    assert_eq!(is_elevated_program(own).expect("the token of this program is read by its number"), is_elevated().unwrap(), "it says what the token of this program says of itself");
    // A number that no program has cannot be opened (the system gives them in multiples of four, and none is this large, or zero): an answer that was not had is not a no.
    for number in [0, 0x7fff_fffc, u32::MAX - 3, u32::MAX] {
        let error = is_elevated_program(number).expect_err("a number that is no program's");
        println!("{number:#x}: {error}");
    }
}

#[test]
fn whether_this_program_is_elevated_can_be_asked() {
    // The answer is a yes or a no whatever the terminal is; `start_detached` reads it on every start, and a failure of the question is a reduced start and not a start as it is.
    is_elevated().expect("the token of this program says whether it is elevated");
}
