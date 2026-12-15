//! What the number on the Dock says of the computers that stay away: an ask that waits on a computer that cannot be reached is not counted, since nobody can answer it from here, and it is
//! counted again when the computer can be reached. A table over a stand-in set of computers; the pure count is `dock_count::counted_asks_of`.

use super::counted_asks_of;

/// The stand-in computers: a name, and whether it can be reached now.
const COMPUTERS: &[(&str, bool)] = &[("build box", true), ("laptop", false), ("nas", false)];

/// The names of those that cannot be reached.
fn away<'a>(computers: &[(&'a str, bool)]) -> Vec<&'a str> {
    computers.iter().filter(|(_, up)| !up).map(|(name, _)| *name).collect()
}

type Row = (&'static str, &'static [(Option<&'static str>, bool)], usize, usize);

/// Each row: what it is about, the asks of the queue as `(the computer it waits on, whether its tab is muted)`, the count with the computers above as they stand, and the count when all of
/// them are up.
const TABLE: &[Row] = &[
    ("no ask, no number", &[], 0, 0),
    ("the asks of this Mac count", &[(None, false), (None, false)], 2, 2),
    ("a computer that is up counts", &[(Some("build box"), false)], 1, 1),
    ("an ask of a computer that stays away is not counted, and is again when it is back", &[(Some("laptop"), false)], 0, 1),
    (
        "this Mac, a computer that is up and two that stay away",
        &[(None, false), (Some("build box"), false), (Some("laptop"), false), (Some("nas"), false), (Some("nas"), false)],
        2,
        5,
    ),
    ("an ask of a muted tab is never counted", &[(None, true), (Some("build box"), true)], 0, 0),
    ("a muted ask of a computer that stays away is counted nowhere", &[(Some("laptop"), true)], 0, 0),
    ("a computer that is not in the set is not known to be away", &[(Some("ghost"), false)], 1, 1),
];

#[test]
fn the_asks_of_a_computer_that_stays_away_are_out_of_the_number_until_it_is_back() {
    let stays_away = away(COMPUTERS);
    assert_eq!(stays_away, ["laptop", "nas"]);
    let all_up: Vec<(&str, bool)> = COMPUTERS.iter().map(|(name, _)| (*name, true)).collect();
    for (name, asks, with_away, back) in TABLE {
        assert_eq!(counted_asks_of(asks.iter().copied(), &stays_away), *with_away, "{name}: with the computers as they stand");
        assert_eq!(counted_asks_of(asks.iter().copied(), &away(&all_up)), *back, "{name}: with every computer back");
    }
}
