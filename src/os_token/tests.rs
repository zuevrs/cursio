//! What does not need Windows of the token of the standalone server (`b2447`): which way the server is started for each answer to "is this program elevated?", that an elevated
//! program that cannot reduce its token starts nothing instead of starting the server with the token that it has, what the server says when its own token is not one that it
//! runs with, the access list that a reduced token gives what it makes, and the environment of the start. The calls that read and reduce a token are in `win_tests`.

use super::*;

fn no_answer() -> io::Error {
    io::Error::other("the system gave no answer")
}

/// The answers that "is this program elevated?" can have: no, yes, and none that could be had.
fn answers() -> [fn() -> io::Result<bool>; 3] {
    [|| Ok(false), || Ok(true), || Err(no_answer())]
}

#[test]
fn only_a_plain_no_lets_the_server_have_the_token_that_the_program_that_starts_it_has() {
    assert_eq!(way(Ok(false)), Way::AsIs);
    assert_eq!(way(Ok(true)), Way::Reduced, "an elevated program starts the server with a reduced copy of its token");
    assert_eq!(way(Err(no_answer())), Way::Reduced, "and so does one that cannot say what its token is: an answer that was not had is not a no");
}

#[test]
fn a_server_that_finds_its_token_elevated_or_unknown_says_what_to_do_and_does_not_start() {
    refuse_elevated(Ok(false)).unwrap();
    let elevated = refuse_elevated(Ok(true)).unwrap_err();
    assert_eq!(elevated.kind(), io::ErrorKind::PermissionDenied);
    assert!(elevated.to_string().contains("terminal that is not run as an administrator"), "it says what a person does: {elevated}");
    let unknown = refuse_elevated(Err(no_answer())).unwrap_err();
    assert_eq!(unknown.kind(), io::ErrorKind::PermissionDenied);
    assert!(unknown.to_string().contains("without knowing") && unknown.to_string().contains("gave no answer"), "it says that it did not know, and why: {unknown}");
    // The start reduces exactly where the server would end: one that is started by hand, or by a program that is older than this, ends where one that is started by this program is reduced.
    for answer in answers() {
        assert_eq!(refuse_elevated(answer()).is_ok(), way(answer()) == Way::AsIs);
    }
}

/// What `start_by` did for `way`: the starts that it made, in order, and how it ended. The reduced start is the one that `reduced_fails` says.
fn starts(way: Way, reduced_fails: bool) -> (Vec<&'static str>, io::Result<()>) {
    let mut made = Vec::new();
    let ended = start_by(
        way,
        &mut made,
        |made| {
            made.push("as is");
            Ok(())
        },
        |made| {
            made.push("reduced");
            if reduced_fails { Err(io::Error::other("a required privilege is not held by the client")) } else { Ok(()) }
        },
    );
    (made, ended)
}

#[test]
fn a_plain_program_starts_the_server_as_it_is_and_an_elevated_one_starts_it_reduced() {
    let (made, ended) = starts(way(Ok(false)), true);
    assert_eq!(made, ["as is"], "the reduced start is not made, or tried, for a program that is not elevated");
    ended.unwrap();
    let (made, ended) = starts(way(Ok(true)), false);
    assert_eq!(made, ["reduced"], "the start with the token as it is is not made for one that is");
    ended.unwrap();
}

#[test]
fn a_start_that_is_to_be_reduced_and_cannot_be_is_an_error_and_never_the_start_with_the_token_as_it_is() {
    for answer in answers() {
        if way(answer()) == Way::AsIs {
            continue;
        }
        let (made, ended) = starts(way(answer()), true);
        assert_eq!(made, ["reduced"], "the token as it is is not tried when the reduced one cannot be made");
        let error = ended.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        let said = error.to_string();
        assert!(said.contains("a required privilege is not held by the client"), "the cause is said: {said}");
        assert!(said.contains("terminal that is not run as an administrator"), "and what a person does: {said}");
    }
}

/// A SID of the authority of the system (5) with the numbers that are given.
fn sid(numbers: &[u32]) -> Vec<u8> {
    let mut sid = vec![1, numbers.len() as u8, 0, 0, 0, 0, 0, 5];
    sid.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    sid
}

/// One entry of an access list as `aces_of` reads it: its type, its flags, its mask and its SID.
pub(super) type Ace = (u8, u8, u32, Vec<u8>);

/// The entries of an access list as the system keeps it; none where the list is not whole: its size is not what its header says, the entries do not end where the list does, or one of
/// them is cut short.
pub(super) fn aces_of(acl: &[u8]) -> Option<Vec<Ace>> {
    let size = usize::from(u16::from_le_bytes([*acl.get(2)?, *acl.get(3)?]));
    let count = usize::from(u16::from_le_bytes([*acl.get(4)?, *acl.get(5)?]));
    if size != acl.len() || acl[0] != 2 {
        return None;
    }
    let (mut at, mut aces) = (8, Vec::new());
    for _ in 0..count {
        let size = usize::from(u16::from_le_bytes([*acl.get(at + 2)?, *acl.get(at + 3)?]));
        let mask = u32::from_le_bytes(acl.get(at + 4..at + 8)?.try_into().ok()?);
        aces.push((acl[at], acl[at + 1], mask, acl.get(at + 8..at + size)?.to_vec()));
        at += size;
    }
    (at == acl.len()).then_some(aces)
}

#[test]
fn the_access_list_of_a_reduced_token_lets_the_person_and_the_system_do_everything_and_nobody_else_anything() {
    let person = sid(&[21, 1111, 2222, 3333, 1001]);
    let acl = acl_of(&[&person, &SYSTEM_SID], 0x1000_0000);
    assert_eq!(acl.len() % 4, 0, "a list is made of whole words, as the system reads it");
    assert_eq!(aces_of(&acl), Some(vec![(0, 0, 0x1000_0000, person.clone()), (0, 0, 0x1000_0000, SYSTEM_SID.to_vec())]), "one entry that allows for each, in order");
    assert_eq!(aces_of(&acl_of(&[], 1)), Some(Vec::new()), "a list of none allows nobody anything");
    // A list that is cut, or has a byte more, is not taken for a whole one by the reader that these tests use.
    assert_eq!(aces_of(&acl[..acl.len() - 4]), None);
    assert_eq!(aces_of(&[acl.clone(), vec![0]].concat()), None);
}

#[test]
fn the_sids_of_the_system_and_of_the_administrators_are_the_ones_that_the_system_has() {
    // `S-1-5-18`: revision 1, one number, the authority 5 (six bytes, the last of them the number), and 18 (little-endian).
    assert_eq!(SYSTEM_SID.to_vec(), sid(&[18]));
    assert_eq!(SYSTEM_SID.len(), 8 + 4, "a SID is eight bytes and four for each number");
    // `S-1-5-32-544`: the groups that every computer has (32), and the administrators among them (544).
    assert_eq!(ADMINISTRATORS_SID.to_vec(), sid(&[32, 544]));
}

#[test]
fn only_an_enabled_group_that_is_not_for_denying_counts_for_what_a_token_may_do() {
    // The attributes: 1 is mandatory, 2 enabled by default, 4 enabled, 0x10 for denying only.
    assert!(lets_through(0x7), "an ordinary group of a token is mandatory, enabled by default and enabled");
    assert!(!lets_through(0x3), "a group that is not enabled does not count");
    assert!(!lets_through(0x13), "a group of an administrator in the ordinary token of an administrator is for denying only, and is not enabled");
    assert!(!lets_through(0x17), "one that is for denying only counts for no access even if it were enabled");
    assert!(!lets_through(0));
}

fn pair(name: &str, value: &str) -> (OsString, OsString) {
    (OsString::from(name), OsString::from(value))
}

/// The variables as words, in an order that does not depend on the order that the command keeps its own in.
fn words(variables: &[(Vec<u16>, Vec<u16>)]) -> Vec<(String, String)> {
    let mut words: Vec<_> = variables.iter().map(|(name, value)| (String::from_utf16_lossy(name), String::from_utf16_lossy(value))).collect();
    words.sort();
    words
}

#[test]
fn the_program_that_is_started_has_the_environment_of_this_one_with_what_the_command_sets_and_without_what_it_removes() {
    let inherited = [pair("Path", "C:\\bin"), pair("CURSIO_HOME", "old"), pair("DROP_ME", "x"), pair("KEPT", "")];
    let mut command = Command::new("server");
    // The names of the command are written as capitals and small letters differently from this program's: Windows takes them for the same names.
    command.env("cursio_home", "new").env_remove("drop_me").env("ADDED", "yes").env("Ünï", "ö");
    let want = [("ADDED", "yes"), ("KEPT", ""), ("Path", "C:\\bin"), ("cursio_home", "new"), ("Ünï", "ö")].map(|(name, value)| (name.to_string(), value.to_string()));
    assert_eq!(words(&environment_of(&command, inherited)), want, "the old value of a name that is set again is gone, a name that is removed is gone, and an empty value is a value");
}

/// The text of the function `name` in `source`: from its first line to the first line that is a closing brace at the start of a line.
fn function<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("`{name}` is in the file"));
    let rest = &source[start..];
    &rest[..rest.find("\n}\n").map_or(rest.len(), |end| end + 3)]
}

#[test]
fn the_standalone_server_is_started_through_this_module_and_asks_the_same_of_itself() {
    let started = function(include_str!("../server.rs"), "start_daemon");
    assert!(started.contains("os_token::start_detached("), "`start_daemon` starts the server by the start that reduces the token of an elevated program");
    assert!(!started.contains("os_process::spawn_detached"), "and not by the one that gives it the token of whoever is running");
    let main = include_str!("../main.rs");
    let arm = &main[main.find("Some(\"--daemon\") => {").expect("the arm of `--daemon`")..];
    let arm = &arm[..arm.find("Some(\"--stdio\")").expect("the arm that follows it")];
    assert!(arm.contains("os_token::refuse_elevated(os_token::is_elevated())"), "`cursio --daemon` ends before it takes the folder if its own token is elevated");
    assert!(arm.find("refuse_elevated").unwrap() < arm.find("run_daemon").unwrap(), "and it asks before it runs");
}
