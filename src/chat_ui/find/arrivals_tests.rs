//! The bar of the find while words arrive under it, held against a plain search of what the rows say. The other tests of this folder hold the bar against a find that reads the rows over from the first, so a
//! fault that both of them share (a row that is known by less than it says) is in neither. Here: an answer that comes a few letters at a time (a word is cut at the end of a piece), a call that ends, a
//! message and a thought that come, words that are typed while the pieces come, words that are taken back, a Thread that is told again, and a card of git that the window changes where it stands.
//! What is counted is rows and places, which no machine changes.
use super::*;
use crate::chat::{ChatLog, CiLine, Event, GitCard, GitRow, How, PreviewRow, Pull, PullState, Rows, Tool, ToolState};
use crate::gitops::turn::{Made, Turn};
use crate::testkit::mutate::Rng;
use crate::testkit::small::log_of;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn call(id: &str, title: &str, state: ToolState, printed: &[&str]) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: "execute".into(),
        state,
        details: printed.iter().map(|text| Detail::Output(text.to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

/// What the words of the tests are made of: parts of the word that is looked for, whole ones, one that holds it twice and one that begins with capitals, letters that are no letters of it, and a break of a line
/// or of a paragraph. No mark of Markdown, no digit and no space that begins a line, so that a row says, in plain words, what it is made of.
const PIECES: [&str; 20] =
    ["nee", "dle", "needle", "Needle", "NEEDLE", "need", "noodle", "needleneedle", "kneedle", "ne", "e", "n", "of ", "the ", "stra\u{df}e ", "\u{dc}n\u{ef} ", ".\n\n", "\n", ", ", ". "];

/// What is looked for, as it is typed: a whole word, a part that begins a word, one that ends it, two letters and one.
const NEEDLES: [&str; 5] = ["needle", "Need", "dle", "ne", "e"];

/// `pieces` of the parts above, one after the other.
fn prose(rng: &mut Rng, pieces: usize) -> String {
    (0..pieces).map(|_| PIECES[rng.below(PIECES.len())]).collect()
}

/// A Thread of `turns` turns: a message, a thought, a call with what it printed, an answer and the end of the turn.
fn earlier(rng: &mut Rng, turns: usize) -> Vec<Item> {
    let mut items = Vec::new();
    for turn in 0..turns {
        items.push(user(&prose(rng, 6)));
        items.push(Item::Thought(prose(rng, 5)));
        let (first, second, title) = (prose(rng, 4), prose(rng, 3), prose(rng, 2));
        items.push(call(&format!("a{turn}"), &format!("cargo test {title}"), ToolState::Done, &[first.as_str(), second.as_str()]));
        items.push(Item::Said(prose(rng, 24)));
        items.push(Item::Footer { how: How::Fine, words: "done".into(), secs: 2 });
    }
    items
}

/// How many places a plain search of `needle` (in small letters) finds in the words of the row, and none where the row does not say them. An answer is lit place by place, so each place counts, none inside
/// another; every other row is lit as a whole and is one place. Only the kinds that these tests make are known here, and the end of a turn that went well says nothing.
fn literal(item: &Item, needle: &str) -> Option<usize> {
    let count = |text: &str| text.to_lowercase().matches(needle).count();
    match item {
        Item::Said(text) => Some(count(text)).filter(|&places| places > 0),
        Item::User { text, .. } | Item::Thought(text) | Item::Note { text, .. } => (count(text) > 0).then_some(1),
        Item::Tool(tool) => {
            let printed = tool.details.iter().filter_map(|detail| match detail {
                Detail::Output(text) => Some(text.as_str()),
                _ => None,
            });
            let said: usize = [Some(tool.title.as_str()), tool.purpose.as_deref(), tool.args.as_deref()].into_iter().flatten().chain(printed).map(count).sum();
            (said > 0).then_some(1)
        }
        _ => None,
    }
}

/// The rows that say `needle` and the places that each says it in, by a plain search.
fn literal_rows(rows: &[Item], needle: &str) -> (Vec<usize>, Vec<usize>) {
    let needle = needle.to_lowercase();
    rows.iter().enumerate().filter_map(|(at, item)| literal(item, &needle).map(|places| (at, places))).unzip()
}

/// What a row says to the plain search, in a line that a failure can show: the words themselves, so that a difference can be read off the failure.
fn said_of(item: &Item) -> String {
    match item {
        Item::Said(text) | Item::Thought(text) => format!("{text:?}"),
        Item::User { text, .. } => format!("a message {text:?}"),
        Item::Tool(tool) => {
            let printed: Vec<&str> = tool.details.iter().filter_map(|detail| if let Detail::Output(text) = detail { Some(text.as_str()) } else { None }).collect();
            format!("a call {:?} that printed {printed:?}", tool.title)
        }
        _ => "a row that says nothing here".to_string(),
    }
}

/// Where a pass that was left for the next turn stands, in a line that a failure can show.
fn where_it_is(find: &Find) -> String {
    match find.pass.as_ref().map(|pass| &pass.kind) {
        Some(Reading::All { at, held, .. }) => format!("a pass over every row, at row {at}, holding {held}"),
        Some(Reading::Narrowed { from, tail, .. }) => format!("a pass over the rows of shorter words, from {from}, its tail at {tail}"),
        None => "no pass".to_string(),
    }
}

/// The rows that the bar and a plain search count differently, each with what the two say of it.
fn differences(find: &Find, rows: &[Item], found: &[usize], places: &[usize]) -> String {
    let counted: HashMap<usize, usize> = find.matches.iter().copied().zip(find.counts.iter().map(|counted| counted.n)).collect();
    let plain: HashMap<usize, usize> = found.iter().copied().zip(places.iter().copied()).collect();
    (0..rows.len())
        .filter(|at| counted.get(at) != plain.get(at))
        .map(|at| format!("row {at}: the bar counts {:?}, a plain search {:?}: {}", counted.get(&at), plain.get(&at), said_of(&rows[at])))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the bar says is what a plain search finds: the rows, the places in each, how many there are all together, and a walk that stands on one of them.
fn check(find: &Find, rows: &[Item], needle: &str, why: &str) {
    let (found, places) = literal_rows(rows, needle);
    let counted: Vec<usize> = find.counts.iter().map(|counted| counted.n).collect();
    if find.matches != found || counted != places {
        panic!("what the bar counts of `{needle}` is not what a plain search finds ({why}):\n{}", differences(find, rows, &found, &places));
    }
    let total: usize = places.iter().sum();
    assert_eq!(find.places(), total, "the places all together: {why}");
    if total == 0 {
        assert_eq!(find.label(), "No matches", "{why}");
        assert_eq!(find.item(), None, "{why}");
    } else {
        assert!(find.current < found.len(), "the walk is on a row that says it: {why}");
        assert!(find.inner < places[find.current], "and on a place of that row: {why}");
        assert_eq!(find.before[find.current], places[..find.current].iter().sum::<usize>(), "the places before it: {why}");
        assert_eq!(find.label(), format!("{} of {total}", find.place() + 1), "{why}");
    }
}

/// Where the walk is to be after the rows or the words changed: on the row that it was on while that still says the words, else on the first that comes after it, else on the last.
fn stays_on(found: &[usize], was: Option<usize>) -> usize {
    match was {
        Some(was) => found.partition_point(|&at| at < was).min(found.len().saturating_sub(1)),
        None => 0,
    }
}

/// One arrival under the bar, of a kind that the agent or the person makes: a piece of the answer that is being said, a call that begins or ends, a message, a thought. What it was.
/// Calls that `overlap` begin and end each at its own time, and the one that ends may stand far back among the rows; the others are one after the other, as the calls of a turn mostly
/// go, and the one that ends is among the last rows.
fn arrive(rng: &mut Rng, rows: &mut Rows, saying: &mut bool, step: usize, overlap: bool) -> &'static str {
    let running = rows.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.state == ToolState::Running));
    let kind = match (rng.below(8), running.is_some(), overlap) {
        (4, true, false) => 5,
        (5, false, false) => 4,
        (kind, _, _) => kind,
    };
    match kind {
        0..=3 => {
            let pieces = 1 + rng.below(2);
            let piece = prose(rng, pieces);
            if *saying && matches!(rows.last(), Some(Item::Said(_))) {
                if let Some(Item::Said(text)) = rows.last_mut() {
                    text.push_str(&piece);
                }
            } else {
                rows.push(Item::Said(piece));
                *saying = true;
            }
            "a piece of the answer"
        }
        4 => {
            let title = prose(rng, 2);
            rows.push(call(&format!("c{step}"), &format!("cargo test {title}"), ToolState::Running, &[]));
            *saying = false;
            "a call begins"
        }
        5 => {
            let (first, second) = (prose(rng, 4), prose(rng, 3));
            if let Some(Item::Tool(tool)) = running.and_then(|at| rows.get_mut(at)) {
                tool.state = ToolState::Done;
                tool.details = vec![Detail::Output(first), Detail::Output(second)];
            }
            "a call ends"
        }
        6 => {
            rows.push(user(&prose(rng, 5)));
            *saying = false;
            "a message"
        }
        _ => {
            rows.push(Item::Thought(prose(rng, 5)));
            *saying = false;
            "a thought"
        }
    }
}

#[test]
fn what_the_bar_counts_after_each_arrival_is_what_a_plain_search_of_the_rows_finds_and_the_walk_keeps_its_place() {
    for seed in 1..=12_u64 {
        let mut rng = Rng::new(seed);
        let mut rows = Rows::new(earlier(&mut rng, 4));
        let mut needle = NEEDLES[rng.below(NEEDLES.len())];
        let mut find = Find::default();
        find.open(&rows);
        find.ask(&rows, needle);
        check(&find, &rows, needle, &format!("seed {seed}, before anything came"));
        let mut saying = false;
        for step in 0..180 {
            let (was, inner_was, place_was) = (find.item(), find.inner_place(), find.place());
            let what = match rng.below(10) {
                0 => {
                    needle = NEEDLES[rng.below(NEEDLES.len())];
                    find.ask(&rows, needle);
                    "other words"
                }
                1 => {
                    let forward = rng.below(2) == 0;
                    let total = find.places();
                    assert_eq!(find.step(forward), total > 0, "seed {seed}, step {step}: there is a place to go to where the rows say the words");
                    if total > 0 {
                        let expected = if forward { (place_was + 1) % total } else { (place_was + total - 1) % total };
                        assert_eq!(find.place(), expected, "seed {seed}, step {step}: the walk goes to the next place, round at the ends");
                    }
                    "a step"
                }
                _ => {
                    let what = arrive(&mut rng, &mut rows, &mut saying, step, true);
                    find.refresh_rows(&rows);
                    what
                }
            };
            let why = format!("seed {seed}, step {step}, after {what} ({} rows, looking for `{needle}`)", rows.len());
            check(&find, &rows, needle, &why);
            if what != "a step" {
                // The row that was looked at stays the one while it still says the words, and its place with it.
                let (found, places) = literal_rows(&rows, needle);
                let current = stays_on(&found, was);
                assert_eq!(find.current, current, "{why}: the walk stays on its row");
                let same = was.is_some() && found.get(current).copied() == was;
                let inner = if same { inner_was.min(places[current].saturating_sub(1)) } else { 0 };
                assert_eq!(find.inner_place(), if found.is_empty() { 0 } else { inner }, "{why}: and on its place");
            }
        }
    }
}

#[test]
fn pieces_that_arrive_between_the_turns_of_a_search_are_in_what_the_search_finds() {
    for (seed, most) in [(1_u64, 1), (2, 2), (3, 3), (4, 5), (5, 8)] {
        let mut rng = Rng::new(seed);
        let mut rows = Rows::new(earlier(&mut rng, 10));
        let mut saying = false;
        let mut find = Find::default();
        find.set_budget(Budget::Items(most));
        find.see_rows(&rows);
        find.open(&rows);
        for needle in NEEDLES {
            // The words are typed, and a piece or another row comes between each two turns of the search.
            find.see_rows(&rows);
            find.ask(&rows, needle);
            let mut turns = 0;
            while find.is_pending() {
                assert_eq!(find.label(), "", "seed {seed}, `{needle}`: while the rows are read the bar says no count");
                assert_eq!(find.item(), None, "and looks at no row");
                arrive(&mut rng, &mut rows, &mut saying, turns, false);
                find.go_on_rows(&rows);
                turns += 1;
                assert!(turns < 10_000, "seed {seed}, `{needle}`: the search does not end: {} rows, {}", rows.len(), where_it_is(&find));
            }
            check(&find, &rows, needle, &format!("seed {seed}, budget {most}, `{needle}`, after {turns} turns"));
            // Pieces that come after the search is over are looked at as they come, in turns as well.
            for later in 0..6 {
                arrive(&mut rng, &mut rows, &mut saying, 1_000 + later, false);
                find.refresh_rows(&rows);
                let mut more = 0;
                while find.is_pending() {
                    find.go_on_rows(&rows);
                    more += 1;
                    assert!(more < 10_000, "seed {seed}, `{needle}`: a pass that was left does not end: {} rows, {}", rows.len(), where_it_is(&find));
                }
                check(&find, &rows, needle, &format!("seed {seed}, budget {most}, `{needle}`, {later} arrivals after the search"));
            }
        }
    }
}

#[test]
fn words_typed_one_letter_at_a_time_while_an_answer_grows_are_found_as_a_plain_search_finds_them() {
    let typed = ["n", "ne", "nee", "need", "needl", "needle", "needl", "need", "ne", "n", "nee"];
    for seed in [21_u64, 22, 23] {
        let mut rng = Rng::new(seed);
        let mut rows = Rows::new(earlier(&mut rng, 6));
        rows.push(Item::Said(String::new()));
        let mut find = Find::default();
        find.open(&rows);
        for round in 0..3 {
            for words in typed {
                // A letter, and the answer grows by a piece before the next one is typed: what was narrowed from the shorter words is not what the rows say any more.
                find.see_rows(&rows);
                find.ask(&rows, words);
                check(&find, &rows, words, &format!("seed {seed}, round {round}, typed `{words}`"));
                let pieces = 1 + rng.below(3);
                let piece = prose(&mut rng, pieces);
                if let Some(Item::Said(text)) = rows.last_mut() {
                    text.push_str(&piece);
                }
                find.refresh_rows(&rows);
                check(&find, &rows, words, &format!("seed {seed}, round {round}, `{words}`, after the piece `{piece}`"));
            }
        }
    }
}

#[test]
fn words_taken_back_while_the_answer_grows_leave_nothing_lit_and_no_step_owed_to_the_words_that_follow() {
    let mut rng = Rng::new(7);
    let mut rows = Rows::new(earlier(&mut rng, 12));
    let mut saying = false;
    let mut find = Find::default();
    find.set_budget(Budget::Items(4));
    find.see_rows(&rows);
    find.open(&rows);
    find.ask(&rows, "needle");
    assert!(find.is_pending(), "sixty rows are more than a turn reads");
    // Enter three times while the rows are read: three steps that are owed to matches that are not known yet.
    for _ in 0..3 {
        assert!(find.step(true));
    }
    assert_eq!(find.owed, 3);
    // The words are taken back (the field is emptied) while the answer goes on.
    arrive(&mut rng, &mut rows, &mut saying, 0, false);
    find.see_rows(&rows);
    find.ask(&rows, "");
    assert!(!find.is_pending(), "words that are none are read at once");
    assert_eq!((find.owed, find.count(), find.places(), find.item(), find.label()), (0, 0, 0, None, String::new()), "nothing is lit, counted or owed");
    // The pieces that come after read no row for words that ask nothing, and light nothing.
    let _ = take_reads();
    for step in 1..30 {
        arrive(&mut rng, &mut rows, &mut saying, step, false);
        find.refresh_rows(&rows);
        assert!(!find.is_pending() && find.matches.is_empty(), "step {step}: nothing is asked, so nothing is looked for");
        assert_eq!((find.label(), find.item()), (String::new(), None));
    }
    assert_eq!(take_reads(), 0, "no row was read for words that are none");
    // The words come again: they are looked for from the first row, and the walk is on the first place, as the three steps were for the words before.
    find.see_rows(&rows);
    find.ask(&rows, "needle");
    let mut turns = 0;
    while find.is_pending() {
        arrive(&mut rng, &mut rows, &mut saying, 100 + turns, false);
        find.go_on_rows(&rows);
        turns += 1;
        assert!(turns < 10_000, "the words that came back are not read to the end: {} rows, {}", rows.len(), where_it_is(&find));
    }
    check(&find, &rows, "needle", "after the words came back");
    assert_eq!((find.current, find.inner_place(), find.owed), (0, 0, 0), "none of the steps that were owed to the words taken back is taken");
}

#[test]
fn a_thread_that_is_told_again_while_its_rows_are_read_is_read_from_its_first_row_and_a_find_that_was_at_rest_is_not_misled() {
    let old = earlier(&mut Rng::new(3), 20);
    let new = earlier(&mut Rng::new(4), 6);
    // The rows are read in turns, and the session is told again from its beginning (`Event::Reset`): other rows, fewer, in a `Rows` of their own.
    let rows = Rows::new(old.clone());
    let mut find = Find::default();
    find.set_budget(Budget::Items(5));
    find.see_rows(&rows);
    find.open(&rows);
    find.ask(&rows, "needle");
    assert!(find.is_pending());
    for _ in 0..3 {
        find.go_on_rows(&rows);
    }
    assert!(find.is_pending(), "a part of the rows was read");
    let told_again = Rows::new(new.clone());
    let mut turns = 0;
    while find.is_pending() {
        find.go_on_rows(&told_again);
        turns += 1;
        assert!(turns < 1_000);
    }
    check(&find, &told_again, "needle", "the rows of the session that was told again");
    assert!(find.matches.iter().all(|&at| at < told_again.len()), "no place of the rows that are gone is kept");
    // A find that is at rest over the old rows is told the new ones: it says what they say, whatever the old ones said.
    let mut resting = Find::default();
    resting.open(&rows);
    resting.ask(&rows, "needle");
    resting.refresh_rows(&rows);
    resting.refresh_rows(&told_again);
    check(&resting, &told_again, "needle", "a find at rest, over rows that are another Thread's");
    // And rows that are the same Thread told again, word for word, are what they were.
    let same = Rows::new(old.clone());
    resting.refresh_rows(&rows);
    resting.refresh_rows(&same);
    check(&resting, &same, "needle", "the same rows, told again");
}

fn the_pull_request() -> Pull {
    Pull { number: 37, title: "Fix the parser span".into(), state: PullState::Open, url: "https://example.test/pull/37".into() }
}

/// What a turn did in git, as a card: one commit, and no pull request yet.
fn card_of_git() -> GitRow {
    let made = Made { oid: "3".repeat(40), short: "3f9a2c1".into(), subject: "Repair the tokenizer".into(), files: 2, added: 4, removed: 1 };
    GitRow::Turn(GitCard {
        root: "/work/app".into(),
        branch: Some("alpha".into()),
        turn: Turn { branch: Some("alpha".into()), commits: vec![made], more: 0, files: 2, added: 4, removed: 1 },
        pull: None,
        pushing: false,
        rejected: None,
    })
}

#[test]
fn a_card_of_git_that_the_window_changes_where_it_stands_is_read_again_by_the_bar_that_is_open() {
    let done = Event::Done { how: How::Fine, words: "done".into(), secs: 3 };
    let mut log = log_of(vec![Event::User { text: "ship it".into(), queued: false, files: Vec::new() }, Event::Started, done]);
    assert!(log.put_under_turn(1, card_of_git()));
    let card = log.items.len() - 1;
    assert!(matches!(log.items[card], Item::Git(_)));
    let mut find = Find::default();
    find.open(&log.items);
    // Each is asked, and the bar is told that the Thread changed as the window tells it: the rows are read again from the first row that changed.
    for (words, change) in [
        ("fix the parser span", "the branch gets its pull request"),
        ("remote hung up", "a push of the window's own is refused"),
        ("pushing", "a push is going on"),
    ] {
        find.ask(&log.items, words);
        find.refresh_rows(&log.items);
        assert!(find.matches.is_empty(), "`{words}` is not in the card yet");
        let edited = log.git_cards_edit(|card, _| {
            match change {
                "the branch gets its pull request" => card.pull = Some(the_pull_request()),
                "a push of the window's own is refused" => card.rejected = Some("remote hung up".into()),
                _ => card.pushing = true,
            }
            true
        });
        assert!(edited);
        find.refresh_rows(&log.items);
        assert_eq!(find.matches, [card], "{change}: the card says `{words}` now");
        assert_eq!(find.matches, matches(&log.items, words), "and a find that reads every row says the same");
    }
    // The commit that the card had says what it said, all the time.
    find.ask(&log.items, "repair the tokenizer");
    find.refresh_rows(&log.items);
    assert_eq!(find.matches, [card]);
}

#[test]
fn a_line_of_checks_that_the_setting_hides_or_shows_under_an_open_bar_is_found_or_not_as_it_stands() {
    let done = Event::Done { how: How::Fine, words: "done".into(), secs: 3 };
    let mut log = log_of(vec![Event::User { text: "ship it".into(), queued: false, files: Vec::new() }, Event::Started, done]);
    let checks = CiLine { root: "/work/app".into(), number: 37, sha: "9ab8c7d".into(), total: 14, failed: 2, at: 0, hidden: false };
    assert!(log.put_ci(checks));
    let mut find = Find::default();
    find.open(&log.items);
    find.ask(&log.items, "9ab8c7d");
    find.refresh_rows(&log.items);
    assert_eq!(find.count(), 1, "the line of checks says the commit that they ran at");
    assert!(log.hide_ci(true));
    find.refresh_rows(&log.items);
    assert_eq!(find.count(), 0, "a line that the setting hides has no row, and says nothing");
    assert_eq!(find.matches, matches(&log.items, "9ab8c7d"));
    assert!(log.hide_ci(false));
    find.refresh_rows(&log.items);
    assert_eq!(find.count(), 1, "and the line says it again when the setting shows it");
    assert_eq!(find.matches, matches(&log.items, "9ab8c7d"));
}

#[test]
fn a_piece_of_an_answer_under_turns_that_end_in_cards_reads_the_answer_and_no_card() {
    let mut rows = Rows::new(Vec::new());
    for turn in 0..300 {
        rows.push(user(&format!("Turn {turn}: say how the cards go")));
        rows.push(Item::Said(format!("Card {turn} is made once and nothing more is said of it.")));
        rows.push(Item::Footer { how: How::Fine, words: "done".into(), secs: 2 });
        rows.push(Item::Checkpoint { turn, scope: "s".into(), root: "/work/app".into(), files: 2 });
        rows.push(Item::Git(Box::new(card_of_git())));
    }
    rows.push(Item::Said("Looking at it.".into()));
    let mut find = Find::default();
    find.open(&rows);
    find.ask(&rows, "needle");
    find.refresh_rows(&rows);
    let _ = (take_sigs(), take_reads());
    for chunk in 0..40 {
        if let Some(Item::Said(text)) = rows.last_mut() {
            text.push_str(if chunk == 30 { " and the needle is here" } else { " and more words of it" });
        }
        find.refresh_rows(&rows);
    }
    let (sigs, reads) = (take_sigs(), take_reads());
    assert!(sigs <= 40 * 2 && reads <= 40 * 2, "40 pieces under {} rows gave a signature to {sigs} and read {reads}: the cards are not looked at again", rows.len());
    assert_eq!(find.matches, [rows.len() - 1]);
}

#[test]
fn the_rows_that_take_the_place_of_a_preview_are_what_a_bar_that_is_open_reads() {
    let row = |user: bool, text: &str| PreviewRow { user, text: text.into(), at: None };
    let mut log = log_of(vec![Event::Preview { rows: vec![row(true, "Where is the needle?"), row(false, "The needle is in the first file.")] }]);
    assert!(log.previewing(), "the rows that the session had before are shown first");
    let mut find = Find::default();
    find.open(&log.items);
    find.ask(&log.items, "needle");
    find.refresh_rows(&log.items);
    assert_eq!(find.matches, [0, 1]);
    // What the session tells while the preview stands is kept behind it: the rows that are shown are the same, and so is what the bar says.
    log.apply(Event::User { text: "Show me the folder".into(), queued: false, files: Vec::new() });
    log.apply(Event::Said { text: "It holds a haystack and a needle.".into(), fresh: true });
    find.refresh_rows(&log.items);
    assert_eq!(find.matches, [0, 1], "nothing that is kept behind the preview is counted");
    // The agent is up: the session as it told it takes the place of the rows, whole, and the bar reads the rows that are there.
    log.apply(Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: None });
    assert!(!log.previewing());
    find.refresh_rows(&log.items);
    assert_eq!(find.matches, matches(&log.items, "needle"));
    assert_eq!(find.matches, [1], "the message of the session does not say it, the answer does");
    assert_eq!((find.places(), find.label()), (1, "1 of 1".to_string()));
}

/// What the agent tells for `turns` turns: a message, an answer that says `needle` in one turn of five, and the end of the turn.
fn told_thread(turns: usize) -> Vec<Event> {
    let mut told = Vec::new();
    for turn in 0..turns {
        told.push(Event::User { text: format!("Message {turn}: the merge of frame {turn}"), queued: false, files: Vec::new() });
        told.push(Event::Started);
        let said = if turn % 5 == 2 { format!("Answer {turn}: the needle is in the merge.") } else { format!("Answer {turn}: the merge is cheap.") };
        told.push(Event::Said { text: said, fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// What the window does at each frame while a turn goes on under a pull request whose checks are done: it asks every card of git whether it has news, and the line of checks whether the
/// setting hides it. Where no card has news and no line is as the setting does not want it, neither says that anything changed.
fn the_window_looks_at_the_cards(log: &mut ChatLog) {
    assert!(!log.git_cards_edit(|_, _| false), "no card has news");
    assert!(!log.hide_ci(false), "no line is hidden that the setting shows");
}

/// The place of the first card of a turn, and of the first line of checks, among the rows.
fn places_of_git(log: &ChatLog) -> (usize, usize) {
    let of = |wanted: fn(&GitRow) -> bool| log.items.iter().position(|item| matches!(item, Item::Git(row) if wanted(row))).expect("the row is there");
    (of(|row| matches!(row, GitRow::Turn(_))), of(|row| matches!(row, GitRow::Ci(_))))
}

#[test]
fn a_look_of_the_window_at_the_cards_of_git_that_changes_none_leaves_every_row_as_it_was() {
    let mut log = log_of(told_thread(150));
    let footer = log.items.len() - 1;
    assert!(log.put_under_turn(footer, card_of_git()));
    assert!(log.put_ci(CiLine { root: "/work/app".into(), number: 37, sha: "9ab8c7d".into(), total: 14, failed: 2, at: 0, hidden: false }));
    let (card, line) = places_of_git(&log);
    let mark = log.items.mark();
    for _ in 0..3 {
        the_window_looks_at_the_cards(&mut log);
    }
    assert_eq!(log.items.first_changed_since(mark), usize::MAX, "no row was handed out to be changed where none is, so no reader of the rows is sent back to look at them");
    // Where something does change, the readers are told where: the card that changed, and no row before it.
    let mark = log.items.mark();
    assert!(log.git_cards_edit(|card, _| {
        card.pushing = true;
        true
    }));
    assert_eq!(log.items.first_changed_since(mark), card, "the card that was changed is the first row that changed");
    let mark = log.items.mark();
    assert!(log.hide_ci(true));
    assert_eq!(log.items.first_changed_since(mark), line, "so is the line of checks that the setting hides");
    assert!(log.items.iter().any(|item| matches!(item, Item::Git(row) if matches!(&**row, GitRow::Ci(line) if line.hidden))), "and it is hidden");
    assert!(log.items.iter().any(|item| matches!(item, Item::Git(row) if matches!(&**row, GitRow::Turn(card) if card.pushing))), "the card says that the push goes on");
}

#[test]
fn a_pass_that_is_left_for_the_next_turn_goes_on_where_it_was_while_the_window_looks_at_the_cards_of_git() {
    let mut log = log_of(told_thread(150));
    let footer = log.items.len() - 1;
    assert!(log.put_under_turn(footer, card_of_git()));
    let rows = log.items.len();
    let mut find = Find::default();
    find.set_budget(Budget::Items(10));
    find.see_rows(&log.items);
    find.open(&log.items);
    find.ask(&log.items, "needle");
    assert!(find.is_pending(), "{rows} rows are more than a turn of ten reads");
    let _ = take_reads();
    let mut turns = 0;
    while find.is_pending() {
        the_window_looks_at_the_cards(&mut log);
        find.go_on_rows(&log.items);
        turns += 1;
        assert!(turns <= rows / 10 + 3, "{turns} turns of ten rows have not read {rows} rows: {}", where_it_is(&find));
    }
    assert_eq!(find.matches, matches(&log.items, "needle"));
    assert_eq!(find.count(), 30, "the thirty answers that say it");
    assert!(take_reads() <= rows, "no row was read twice");
}
