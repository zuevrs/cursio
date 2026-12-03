//! What a check of a pull request said, and the end of a log, are a stranger's words: a cut of them falls between whole clusters. A family of
//! emoji is seven `char`s joined, and a cut between the chars puts its first member on a person's screen and on the line of an agent.

use super::{MOST_LOG_BYTES, MOST_SAID_OF_CHECK, checks_summary, log_tail};

/// A family: a man, a woman, a girl and a boy, joined: seven chars and 25 bytes.
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";

/// What `checks_summary` says after `description: ` of a check that says `said`.
fn description_of(said: &str) -> String {
    let printed = serde_json::json!([{ "name": "build", "state": "FAILURE", "description": said }]).to_string();
    let told = checks_summary(&printed, "build", None).expect("a check that is named is told");
    told.lines().find_map(|line| line.strip_prefix("description: ")).expect("a description").to_string()
}

/// The last three chars of a text, so that a failure names how a long text ended and does not print it twice.
fn ending(text: &str) -> String {
    let mut last: Vec<char> = text.chars().rev().take(3).collect();
    last.reverse();
    last.into_iter().collect()
}

/// `got` is `want`; a failure says the lengths and the endings and never the two texts, which are hundreds of letters.
fn same(got: &str, want: &str, what: &str) {
    assert!(
        got == want,
        "{what}: got {} chars ending {:?}, wanted {} chars ending {:?}",
        got.chars().count(),
        ending(got),
        want.chars().count(),
        ending(want)
    );
}

#[test]
fn what_a_check_said_is_cut_between_clusters_and_a_family_that_does_not_fit_is_left_out_whole() {
    // The count falls after the first member of the family: the family is not given as a man.
    let torn = format!("{}{FAMILY}", "a".repeat(MOST_SAID_OF_CHECK - 1));
    same(&description_of(&torn), &"a".repeat(MOST_SAID_OF_CHECK - 1), "the family does not fit, and none of it is said");
    // A family that fits is whole, and so is the text that does not reach the count.
    let whole = format!("{}{FAMILY}", "a".repeat(MOST_SAID_OF_CHECK - 7));
    same(&description_of(&whole), &whole, "a family that fits is said whole");
    let short = format!("2 failing tests {FAMILY}");
    same(&description_of(&short), &short, "a text that does not reach the count is said whole");
    // Words cut by the count stay as they were: the count is of chars.
    same(&description_of(&"b".repeat(MOST_SAID_OF_CHECK + 50)), &"b".repeat(MOST_SAID_OF_CHECK), "plain letters are cut at the count");
}

#[test]
fn a_flag_and_a_letter_with_its_accents_are_not_torn_in_what_a_check_said() {
    // A flag is two chars (regional indicators): half of one is no flag.
    let flag = "\u{1F1E9}\u{1F1EA}";
    let said = format!("{}{flag}", "a".repeat(MOST_SAID_OF_CHECK - 1));
    same(&description_of(&said), &"a".repeat(MOST_SAID_OF_CHECK - 1), "half a flag is not said");
    // An `e` with two accents is three chars and one cluster.
    let accented = format!("{}e\u{301}\u{302}", "a".repeat(MOST_SAID_OF_CHECK - 1));
    same(&description_of(&accented), &"a".repeat(MOST_SAID_OF_CHECK - 1), "a letter without its accents is not said");
}

#[test]
fn a_line_of_a_log_that_is_longer_than_the_room_is_cut_at_the_start_of_a_cluster() {
    // 1,000 families are 25,000 bytes in one line, so 16 KB of them are kept from the middle of a family that the byte count falls in.
    let line = FAMILY.repeat(1_000);
    assert!(line.len() > MOST_LOG_BYTES);
    let kept = log_tail(&line);
    assert!(kept.len() <= MOST_LOG_BYTES && !kept.is_empty());
    let begins: String = kept.chars().take(3).collect();
    assert!(kept.starts_with('\u{1F468}'), "what is kept begins with the first member of a family, not with a joiner or a later member: {begins:?}");
    assert_eq!(kept.chars().count() % 7, 0, "and holds whole families only");
    assert!(kept.ends_with(FAMILY));
}
