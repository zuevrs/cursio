//! The connections of the Diagnostics page (b1708; Rex's Open Diagnostics lists its connections): how each session server that this window talks to stands, and for how long it has
//! stood so. One row is a session of this process: this Mac's server (the standalone one that holds the panes, or the window's own) and each Computer that is open over ssh. The
//! sessions tell it themselves (`session::links_now`); this file is the words about it and the order it is listed in.

use crate::session::Condition;
use std::time::Duration;

/// How one session stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The Computer's name in the person's config; none for this Mac.
    pub computer: Option<String>,
    /// Whether the server outlives the window (the standalone one), or goes with it.
    pub persistent: bool,
    pub condition: Condition,
    /// How long the link has stood in this condition.
    pub held: Duration,
    /// How long the computer takes to answer, as the window last measured it; none for this Mac and for a measure that is old.
    pub round_trip: Option<Duration>,
    /// The link is up and the computer has not answered a question for a few seconds.
    pub quiet: bool,
    /// How many panes of this window the server holds.
    pub panes: usize,
}

/// The rows as the page lists them: this Mac first, then each Computer by name, and a name that is shown twice (two sessions of one Computer) in the order they came.
pub fn listed(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by(|a, b| a.computer.is_some().cmp(&b.computer.is_some()).then_with(|| a.computer.cmp(&b.computer)));
    rows
}

/// The name of a row: the Computer's, or this Mac's own.
pub fn name(row: &Row) -> String {
    row.computer.clone().unwrap_or_else(|| crate::this_computer::in_a_list().to_string())
}

/// How the link stands as a name, for the dump and the tests: it is no text of the window and is not translated.
pub fn key(row: &Row) -> &'static str {
    match &row.condition {
        Condition::Up if row.quiet => "up-quiet",
        Condition::Up => "up",
        Condition::Mending { .. } => "mending",
        Condition::Stuck { .. } => "stuck",
    }
}

/// How the link stands, in a word or three: `Up`, `Mending, try 2`, `Stuck`. A link that is up and does not answer says so.
pub fn state_word(row: &Row) -> String {
    match &row.condition {
        Condition::Up if row.quiet => tr!("Up, not answering").to_string(),
        Condition::Up => tr!("Up").to_string(),
        Condition::Mending { tries } => tr_f!("Mending, try {tries}", tries = tries),
        Condition::Stuck { .. } => tr!("Stuck").to_string(),
    }
}

/// The line of the menu bar's list that tells how this Mac's server stands, `Server: Up` or `Server: Mending, try 2`: the state in the words of the Diagnostics page, which the line opens.
/// A Computer that is stuck is not this line's business, and a window that has no session for this Mac yet says that it has none. The Mac's menu bar has the list.
#[cfg(any(target_os = "macos", test))]
pub fn menu_line(rows: &[Row]) -> String {
    match rows.iter().find(|row| row.computer.is_none()) {
        Some(row) => tr_f!("Server: {state}", state = state_word(row)),
        None => tr!("Server: not started").to_string(),
    }
}

/// What is said when the pointer rests on that line: the row's own detail (how long it has stood so, what holds the panes), and none while there is no row.
#[cfg(any(target_os = "macos", test))]
pub fn menu_tip(rows: &[Row]) -> String {
    rows.iter().find(|row| row.computer.is_none()).map(detail).unwrap_or_default()
}

/// How a state is told in colour: a link that is up is good, one that is being mended or is stuck needs a look.
pub fn needs_a_look(row: &Row) -> bool {
    !matches!(row.condition, Condition::Up) || row.quiet
}

/// What is said under the name: how long it has stood so, how long an answer takes, what holds the panes, and for a link that is stuck what is wrong.
pub fn detail(row: &Row) -> String {
    let held = crate::elapsed::span_fine(row.held.as_secs());
    let mut lines = vec![match &row.condition {
        Condition::Up => tr_f!("Up for {held}", held = held),
        Condition::Mending { .. } => tr_f!("Broken for {held}, being picked up again", held = held),
        Condition::Stuck { .. } => tr_f!("Stuck for {held}", held = held),
    }];
    if let Condition::Stuck { said, .. } = &row.condition {
        lines.push(said.clone());
    }
    if let Some(trip) = row.round_trip {
        lines.push(tr_f!("Answers in {time}", time = crate::elapsed::millis(trip.as_millis() as u64)));
    }
    lines.push(if row.persistent {
        tr_n!(row.panes, "{n} pane, kept by a server that outlives the window", "{n} panes, kept by a server that outlives the window")
    } else {
        tr_n!(row.panes, "{n} pane, kept by a server that goes with the window", "{n} panes, kept by a server that goes with the window")
    });
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(computer: Option<&str>, condition: Condition) -> Row {
        Row { computer: computer.map(str::to_string), persistent: true, condition, held: Duration::from_secs(75), round_trip: None, quiet: false, panes: 2 }
    }

    #[test]
    fn this_mac_is_listed_first_and_the_computers_by_name() {
        let rows = vec![row(Some("studio"), Condition::Up), row(None, Condition::Up), row(Some("build"), Condition::Up), row(Some("studio"), Condition::Mending { tries: 1 })];
        let names: Vec<Option<String>> = listed(rows).into_iter().map(|row| row.computer).collect();
        assert_eq!(names, vec![None, Some("build".to_string()), Some("studio".to_string()), Some("studio".to_string())]);
    }

    #[test]
    fn a_stable_listing_keeps_two_sessions_of_one_computer_in_the_order_they_came() {
        let rows = vec![row(Some("studio"), Condition::Mending { tries: 3 }), row(Some("studio"), Condition::Up)];
        let conditions: Vec<Condition> = listed(rows).into_iter().map(|row| row.condition).collect();
        assert_eq!(conditions, vec![Condition::Mending { tries: 3 }, Condition::Up]);
    }

    #[test]
    fn a_row_says_how_the_link_stands_in_words_of_its_own_and_whether_it_needs_a_look() {
        let up = row(None, Condition::Up);
        let mending = row(Some("a"), Condition::Mending { tries: 2 });
        let stuck = row(Some("a"), Condition::Stuck { short: "build", said: "the builds differ".to_string() });
        let mut quiet = row(Some("a"), Condition::Up);
        quiet.quiet = true;
        let words: std::collections::BTreeSet<String> = [&up, &quiet, &mending, &stuck].into_iter().map(state_word).collect();
        assert_eq!(words.len(), 4, "each way a link can stand has words of its own: {words:?}");
        assert!(state_word(&mending).contains('2'), "the number of the try is said: {}", state_word(&mending));
        assert_eq!([key(&up), key(&quiet), key(&mending), key(&stuck)], ["up", "up-quiet", "mending", "stuck"]);
        assert!(!needs_a_look(&up));
        assert!(needs_a_look(&mending) && needs_a_look(&stuck));
        assert!(needs_a_look(&quiet), "a link that does not answer is not a good one");
    }

    #[test]
    fn the_detail_says_how_long_the_link_has_stood_how_long_it_takes_to_answer_and_what_holds_the_panes() {
        let mut up = row(Some("studio"), Condition::Up);
        up.round_trip = Some(Duration::from_millis(42));
        let lines: Vec<String> = detail(&up).lines().map(str::to_string).collect();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].contains(&crate::elapsed::span_fine(75u64)), "{}", lines[0]);
        assert!(lines[1].contains(&crate::elapsed::millis(42u64)), "{}", lines[1]);
        assert!(lines[2].contains('2'), "the number of the panes is said: {}", lines[2]);
        let mut own = row(None, Condition::Up);
        own.persistent = false;
        own.panes = 1;
        let lines: Vec<String> = detail(&own).lines().map(str::to_string).collect();
        assert_eq!(lines.len(), 2, "no answer time where none is measured: {lines:?}");
        assert!(lines[1].contains('1'), "{}", lines[1]);
        let kept: Vec<String> = detail(&row(None, Condition::Up)).lines().map(str::to_string).collect();
        assert_ne!(kept.last(), lines.last(), "a server that outlives the window and one that goes with it are told apart");
    }

    #[test]
    fn a_link_that_is_stuck_says_what_is_wrong_in_the_servers_own_words() {
        let stuck = row(Some("studio"), Condition::Stuck { short: "build", said: "the server is of another build".to_string() });
        let lines: Vec<String> = detail(&stuck).lines().map(str::to_string).collect();
        assert_eq!(lines[1], "the server is of another build");
        assert!(lines[0].contains(&crate::elapsed::span_fine(75u64)), "{}", lines[0]);
    }

    #[test]
    fn the_menu_line_tells_how_this_macs_server_stands_whatever_a_computer_does() {
        let mut quiet = row(None, Condition::Up);
        quiet.quiet = true;
        let stuck = Condition::Stuck { short: "build", said: "the builds differ".to_string() };
        let lines: Vec<String> = [row(None, Condition::Up), quiet, row(None, Condition::Mending { tries: 2 }), row(None, stuck.clone())]
            .iter()
            .map(|this_mac| menu_line(std::slice::from_ref(this_mac)))
            .collect();
        let told: std::collections::BTreeSet<&String> = lines.iter().collect();
        assert_eq!(told.len(), 4, "each way the server can stand has a line of its own: {lines:?}");
        assert!(lines[2].contains('2'), "the number of the try is said: {}", lines[2]);
        // A Computer that is stuck, or being mended, does not change the line about this Mac's server, wherever it is listed.
        let others = [row(Some("studio"), stuck), row(Some("build"), Condition::Mending { tries: 1 }), row(None, Condition::Up)];
        assert_eq!(menu_line(&others), lines[0]);
        assert_eq!(menu_tip(&others), detail(&row(None, Condition::Up)));
    }

    #[test]
    fn with_no_session_for_this_mac_the_line_says_so_and_has_no_tip() {
        let computers_only = [row(Some("studio"), Condition::Up)];
        let none = menu_line(&[]);
        assert_eq!(menu_line(&computers_only), none);
        assert_ne!(none, menu_line(&[row(None, Condition::Up)]), "not started is not up");
        assert_eq!((menu_tip(&[]), menu_tip(&computers_only)), (String::new(), String::new()));
    }

    #[test]
    fn the_name_of_this_mac_is_the_computers_own_word_and_a_computer_is_named_as_the_person_named_it() {
        assert_eq!(name(&row(Some("my box"), Condition::Up)), "my box");
        assert_eq!(name(&row(None, Condition::Up)), crate::this_computer::in_a_list());
    }
}
