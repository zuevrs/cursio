//! Where a door to a row of the settings stands among the commands that the same words find (`Choice::SettingRow`, b3180).
//!
//! A row of a settings page can be called by words that a command's name only begins with (a door `Go to the waiting` and the command `Go to the waiting agent on any computer`). Typed whole, the row's title is all of the
//! words and the command's only begins with them, so the ranker put the door first, and Return on it opened Settings when the person had asked for the command. A command whose
//! name begins with every word typed now stands above the doors that the same words found, and the door is the next line.

use super::*;

/// `goto::rank_keyed` for the entries at `at` (a group of the one search, or a narrowed list), with the doors put under the commands that begin with the words (`commands_first`).
/// It also gives the score of the best row as the ranker had it: that is what places a group among the others, and the order inside a group is no reason to move the group.
pub(super) fn rank_kind(entries: &[Entry], at: &[usize], query: &str, most: usize, reach: goto::Reach) -> (goto::Ranked, i32) {
    let has_doors = at.iter().any(|&place| is_door(&entries[place]));
    // A command that begins with the words may stand below more doors than the group has room for, so where there are doors the whole order is made and then cut.
    let mut ranked = goto::rank_keyed(query, at.iter().map(|&place| keyed(&entries[place])), if has_doors { usize::MAX } else { most }, reach);
    let top = ranked.best.first().map_or(0, |found| found.score);
    if has_doors {
        commands_first(&mut ranked.best, entries, at, query);
        ranked.best.truncate(most);
    }
    (ranked, top)
}

fn is_door(entry: &Entry) -> bool {
    matches!(entry.choice, Choice::SettingRow { .. })
}

/// The rows below the first door that are no doors and whose title, as it is shown or as the code wrote it in English, begins with every word typed move up to the place of that door,
/// in the order they had. The doors and the rest keep theirs, and a door that already stood under such a command stays where it was.
fn commands_first(found: &mut Vec<goto::Match>, entries: &[Entry], at: &[usize], query: &str) {
    let wanted = goto::Wanted::new(query);
    if wanted.is_empty() {
        return;
    }
    let Some(first_door) = found.iter().position(|one| is_door(&entries[at[one.at]])) else {
        return;
    };
    let begins = |one: &goto::Match| {
        let entry = &entries[at[one.at]];
        let (cand, english) = keyed(entry);
        !is_door(entry) && (wanted.is_begun_by(cand.title) || (!english.is_empty() && wanted.is_begun_by(english)))
    };
    let below = found.split_off(first_door);
    let (begun, rest): (Vec<goto::Match>, Vec<goto::Match>) = below.into_iter().partition(begins);
    found.extend(begun);
    found.extend(rest);
}
