//! What a press on the switch of a whole part of the preview ticks when the rows of the part do not stand in one
//! order. Two rows that want one key are both left to the person, whichever stands first, and each says that the
//! other wants it; rows that were ticked before stay ticked; and what is written is what the preview said. The
//! files are of a Mac and of a PC, the PC is the one that `as_a_pc` makes, and every key, font and number is made up
//! for the test: nothing is registered, installed or run, and the files are in a folder of the test's own.

use super::allow::Section;
use super::apply;
use super::fixtures_tests::{Place, doc_text};
use super::preview::{Preview, Row, What};
use crate::config_edit::{Change, Setting};
use crate::keymap::chord::Chord;
use crate::testkit::pc_keys::as_a_pc;
use toml::Value;

/// The settings file of the person on the PC: valid, with words of their own, and with two keys that the files below
/// do not take away.
const THIS_PC: &str = r#"# my own words
theme = "auto"
ui_scale = 100

[font]
family = "Cascadia Code"
size = 12

[keys]
# my tab keys
tab-2 = ["alt-j"]
next-pane = ["alt-k"]
"#;

/// What a person on a Mac hands over: a font that a PC lacks, Command and Control that are one key on Windows (Next
/// tab has the Command one and Previous tab the Control one), keys that Windows keeps, the key that the PC's own file
/// gives Go to tab 2, a key that Find previous has on a PC already, and two things that a file cannot carry: a
/// setting that is not one, and the key of a command that does not travel.
const FROM_A_MAC: &str = r#"[appearance]
ui_scale = 110
sparkle = 1

[terminal]
font_family = "SF Mono"
font_size = 13.5

[keys]
next-tab = ["primary-shift-y"]
previous-tab = ["control-shift-y"]
split-right = ["alt-shift-y"]
find = ["alt-f4"]
copy = ["primary-alt-q"]
find-next = ["primary-control-g"]
toggle-activity = ["alt-j"]
find-previous = ["alt-shift-g"]
quit = ["primary-q"]
"#;

/// The lines of a file of a Mac, by heading: a font in another case than the PC has, a key that comes by changing
/// Command for Control, one that has a PC's own key, and two that cannot be carried.
const PARTS: [(&str, &[&str]); 3] = [
    ("appearance", &["ui_scale = 110", "sparkle = 1"]),
    ("terminal", &["font_family = \"cascadia mono\"", "font_size = 13.5"]),
    (
        "keys",
        &[
            "next-tab = [\"primary-shift-y\"]",
            "previous-tab = [\"control-shift-y\"]",
            "split-right = [\"alt-shift-y\"]",
            "toggle-activity = [\"alt-j\"]",
            "quit = [\"primary-q\"]",
        ],
    ),
];

/// What a preview says of a row that does not depend on where the row stands: the name of its setting or command,
/// whether it is ticked, and who has the key that it would take.
type Seen = (&'static str, bool, Vec<String>);

/// What a preview says of all its rows, in the order of their names.
type Picture = Vec<Seen>;

/// The families that the PC has.
fn fonts() -> Vec<String> {
    ["Cascadia Code", "Cascadia Mono", "Consolas", "Segoe UI"].map(String::from).to_vec()
}

/// The name of the setting or command of a row.
fn id_of(row: &Row) -> &'static str {
    match &row.what {
        What::Setting { field, .. } => field.id,
        What::Keys { command, .. } => command.id,
    }
}

/// The place of the row for a setting (by the name the file gives it) or a command (by its id).
fn index_of(preview: &Preview, id: &str) -> usize {
    preview.rows.iter().position(|row| id_of(row) == id).unwrap_or_else(|| {
        let titles: Vec<&String> = preview.rows.iter().map(|row| &row.title).collect();
        panic!("no row {id} among {titles:?}")
    })
}

fn row_of<'a>(preview: &'a Preview, id: &str) -> &'a Row {
    &preview.rows[index_of(preview, id)]
}

/// The ids of the rows that are ticked, in the order of their names.
fn ticked_ids(preview: &Preview) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = preview.selected().map(id_of).collect();
    ids.sort_unstable();
    ids
}

/// The keys that the preview would write for a command, or none when it writes nothing for it.
fn keys_written(preview: &Preview, id: &str) -> Option<Vec<Chord>> {
    preview.changes().into_iter().find_map(|change| match change {
        Change::Set { table: "keys", key, value: Setting::List(words) } if key == id => {
            Some(words.iter().filter_map(|word| Chord::parse(word)).collect())
        }
        _ => None,
    })
}

/// A list of the keys that a test names.
fn keys(words: &[&str]) -> Vec<Chord> {
    words.iter().map(|word| Chord::parse(word).expect("a key")).collect()
}

fn table_of(text: &str) -> toml::Table {
    toml::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)).expect("the file is TOML")
}

fn at(text: &str, table: &str, key: &str) -> Option<Value> {
    let all = table_of(text);
    if table.is_empty() { all.get(key).cloned() } else { all.get(table)?.as_table()?.get(key).cloned() }
}

fn chords(text: &str, id: &str) -> Vec<Chord> {
    match at(text, "keys", id) {
        Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).filter_map(Chord::parse).collect(),
        Some(Value::String(word)) => Chord::parse(&word).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// What the file says is wrong with its keys, a line each.
fn problems(text: &str) -> Vec<String> {
    let (config, _) = crate::config::Config::parse_keeping_the_good_keys(text).expect("the file reads");
    crate::keymap::edit::problems(&config.keys)
}

/// What a preview says of its rows, in the order of their names.
fn picture(preview: &Preview) -> Picture {
    let mut all: Picture = preview.rows.iter().map(|row| (id_of(row), row.ticked, row.meets.clone())).collect();
    all.sort();
    all
}

/// What a row is called and what it would give.
fn titled(row: &Row) -> (&str, &str) {
    (&row.title, &row.next)
}

/// The ids in a picture that are ticked.
fn ticked_in(said: &[Seen]) -> Vec<&'static str> {
    said.iter().filter(|(_, ticked, _)| *ticked).map(|(id, _, _)| *id).collect()
}

/// Everything that a preview says, row by row, as one text to compare. What the file has that is not taken is
/// compared as a set: the order that it is said in is not what these tests are about.
fn said_by(preview: &Preview) -> String {
    let rows: Vec<_> = preview
        .rows
        .iter()
        .map(|row| (&row.title, &row.now, &row.next, &row.notes, &row.blocked, row.ticked, &row.meets))
        .collect();
    let mut left: Vec<String> = preview.unsupported.iter().map(|one| format!("{one:?}")).collect();
    left.sort();
    format!("{rows:?} same {} left {left:?}", preview.same)
}

/// A press on the switch of the part of the keys.
fn press_all_the_keys(preview: &mut Preview) {
    preview.set_section(Section::Keys, true);
}

/// Every order in which `n` things can stand, as the places of the things in it: `[0, 1, 2]` is the order that they
/// are in.
fn orders(n: usize) -> Vec<Vec<usize>> {
    fn walk(rest: &mut Vec<usize>, done: &mut Vec<usize>, all: &mut Vec<Vec<usize>>) {
        if rest.is_empty() {
            all.push(done.clone());
            return;
        }
        for at in 0..rest.len() {
            let one = rest.remove(at);
            done.push(one);
            walk(rest, done, all);
            done.pop();
            rest.insert(at, one);
        }
    }
    let mut all = Vec::new();
    walk(&mut (0..n).collect(), &mut Vec::new(), &mut all);
    all
}

/// The preview with the rows of the keys that can be ticked standing in another order: the row that stood in the
/// place `places[order[i]]` stands in the place `places[i]`. Each row says what it said.
fn with_keys_in_order(preview: &Preview, order: &[usize]) -> Preview {
    let places: Vec<usize> = (0..preview.rows.len())
        .filter(|&at| preview.rows[at].section == Section::Keys && preview.rows[at].can_tick())
        .collect();
    assert_eq!(places.len(), order.len(), "one place in the order for each row of the keys that can be ticked");
    let mut moved = preview.clone();
    for (place, from) in places.iter().zip(order) {
        moved.rows[*place] = preview.rows[places[*from]].clone();
    }
    moved
}

/// What the preview says after `press`, with the rows of the keys that can be ticked standing in each of `orders`.
/// It is one picture for all of them, and that is the one returned.
fn after_in_every_order(preview: &Preview, orders: &[Vec<usize>], press: impl Fn(&mut Preview)) -> Picture {
    let pictures: Vec<Picture> = orders
        .iter()
        .map(|order| {
            let mut moved = with_keys_in_order(preview, order);
            press(&mut moved);
            picture(&moved)
        })
        .collect();
    for (order, said) in orders.iter().zip(&pictures) {
        assert_eq!(said, &pictures[0], "the rows stood in the order {order:?}");
    }
    pictures.into_iter().next().expect("there is an order")
}

/// The text of a file of a Mac that says `parts` under their headings, with the headings and the lines of each turned
/// `turn` places, and the other way round when `back`.
fn file_in_order(parts: &[(&str, &[&str])], turn: usize, back: bool) -> String {
    let mut parts: Vec<&(&str, &[&str])> = parts.iter().collect();
    let by = turn % parts.len();
    parts.rotate_left(by);
    if back {
        parts.reverse();
    }
    let blocks: Vec<String> = parts
        .into_iter()
        .map(|(heading, lines)| {
            let mut lines = lines.to_vec();
            let by = turn % lines.len();
            lines.rotate_left(by);
            if back {
                lines.reverse();
            }
            format!("[{heading}]\n{}\n", lines.join("\n"))
        })
        .collect();
    blocks.join("\n")
}

#[test]
fn the_orders_that_the_tests_try_are_every_order_once() {
    for (n, count) in [(0, 1), (1, 1), (2, 2), (3, 6), (4, 24)] {
        let all = orders(n);
        assert_eq!(all.len(), count, "{n} rows");
        let mut once = all.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), count, "{n} rows: an order is there twice");
        for order in &all {
            let mut places = order.clone();
            places.sort_unstable();
            assert!(places.iter().copied().eq(0..n), "{order:?} is not an order of {n} rows");
        }
    }
}

#[test]
fn two_rows_for_one_key_are_both_left_by_a_press_on_all_of_them_whichever_stands_first() {
    as_a_pc(|| {
        // Split right and Split down both want Alt+Shift+Y; Next pane wants a key that nothing has.
        let doc = doc_text(
            r#"[keys]
split-right = ["alt-shift-y"]
split-down = ["alt-shift-y"]
next-pane = ["alt-m"]
"#,
            "windows",
        );
        let mut cleared = Preview::build(&doc, Some(THIS_PC), None).expect("builds");
        assert!(cleared.rows.iter().all(Row::can_tick), "each of them may be ticked by the person");
        cleared.set_section(Section::Keys, false);
        assert!(cleared.selected().next().is_none());

        // Next pane is ticked, and the other two are not: neither of them is given the key because it came first,
        // and each of them says that the other wants it.
        let said = after_in_every_order(&cleared, &orders(3), press_all_the_keys);
        let mut expected: Picture = vec![
            ("next-pane", true, vec![]),
            ("split-right", false, vec!["Split down".to_string()]),
            ("split-down", false, vec!["Split right".to_string()]),
        ];
        expected.sort();
        assert_eq!(said, expected);

        // A key that the person gave one of them is theirs: a press on all of them keeps it, in any order, and the
        // other row says who has it.
        let three = [vec![0, 1, 2], vec![1, 0, 2], vec![2, 1, 0]];
        for (mine, mine_title, other) in
            [("split-right", "Split right", "split-down"), ("split-down", "Split down", "split-right")]
        {
            let mut picked = cleared.clone();
            let place = index_of(&picked, mine);
            picked.toggle(place);
            assert!(picked.rows[place].ticked, "{mine}");
            let said = after_in_every_order(&picked, &three, press_all_the_keys);
            let mut expected: Picture =
                vec![("next-pane", true, vec![]), (mine, true, vec![]), (other, false, vec![mine_title.to_string()])];
            expected.sort();
            assert_eq!(said, expected, "{mine} was the person's");
        }

        // What is written is what the preview said, and the file is as clean as it was.
        let place = Place::new(Some(THIS_PC));
        let mut preview = Preview::build(&doc, place.text().as_deref(), None).expect("builds");
        preview.set_section(Section::Keys, false);
        let right = index_of(&preview, "split-right");
        preview.toggle(right);
        preview.set_section(Section::Keys, true);
        assert_eq!(ticked_ids(&preview), ["next-pane", "split-right"]);
        assert_eq!(keys_written(&preview, "split-right"), Some(keys(&["alt-shift-y"])));
        assert_eq!(keys_written(&preview, "split-down"), None);
        let applied = apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        assert_eq!(applied.rows, 2);
        let now = place.text().expect("the file is there");
        assert_eq!(chords(&now, "split-right"), keys(&["alt-shift-y"]));
        assert_eq!(chords(&now, "next-pane"), keys(&["alt-m"]));
        assert_eq!(at(&now, "keys", "split-down"), None);
        assert_eq!(chords(&now, "tab-2"), keys(&["alt-j"]), "a key of their own that the file does not name stays");
        let before = problems(THIS_PC);
        let after = problems(&now);
        assert!(after.iter().all(|line| before.contains(line)), "the import left a problem in the file: {after:?}");
    });
}

#[test]
fn command_and_control_that_are_one_key_on_a_pc_are_left_to_the_person_by_either_word_in_either_order() {
    as_a_pc(|| {
        // Each of the two commands may be given the key by either word, and on a PC the four ways say one key.
        let words = [("primary", "primary"), ("primary", "control"), ("control", "primary"), ("control", "control")];
        for (next_word, previous_word) in words {
            let file = format!(
                "[keys]\nnext-tab = [\"{next_word}-shift-y\"]\nprevious-tab = [\"{previous_word}-shift-y\"]\n"
            );
            let mut cleared = Preview::build(&doc_text(&file, "mac"), Some(THIS_PC), None).expect("builds");
            assert!(cleared.rows.iter().all(Row::can_tick), "{next_word} {previous_word}");
            cleared.set_section(Section::Keys, false);
            let said = after_in_every_order(&cleared, &orders(2), press_all_the_keys);
            let expected: Picture = vec![
                ("next-tab", false, vec!["Previous tab".to_string()]),
                ("previous-tab", false, vec!["Next tab".to_string()]),
            ];
            assert_eq!(said, expected, "{next_word} and {previous_word}: neither is given the key, and each says that the other wants it");
        }

        // The person gives one of them the key: it is theirs in either order, and the other says whose it is.
        let file = "[keys]\nnext-tab = [\"primary-shift-y\"]\nprevious-tab = [\"control-shift-y\"]\n";
        let mut cleared = Preview::build(&doc_text(file, "mac"), Some(THIS_PC), None).expect("builds");
        cleared.set_section(Section::Keys, false);
        let tabs = [("next-tab", "previous-tab", "Next tab"), ("previous-tab", "next-tab", "Previous tab")];
        for (mine, other, mine_title) in tabs {
            let mut picked = cleared.clone();
            let place = index_of(&picked, mine);
            picked.toggle(place);
            assert!(picked.rows[place].ticked, "{mine}");
            let said = after_in_every_order(&picked, &orders(2), press_all_the_keys);
            let mut expected: Picture = vec![(mine, true, vec![]), (other, false, vec![mine_title.to_string()])];
            expected.sort();
            assert_eq!(said, expected, "{mine} was the person's");
        }
    });
}

#[test]
fn a_press_on_all_the_keys_of_a_mixed_file_gives_the_same_ticks_in_any_order_and_writes_what_was_said() {
    as_a_pc(|| {
        let installed = fonts();
        let doc = doc_text(FROM_A_MAC, "mac");
        let first = Preview::build(&doc, Some(THIS_PC), Some(installed.as_slice())).expect("builds");
        assert_eq!(ticked_ids(&first), ["font_size", "previous-tab", "split-right", "ui_scale"]);
        assert_eq!(first.unsupported.len(), 2, "the setting that is not one and the command that does not travel");
        let can_tick = |row: &&Row| row.section == Section::Keys && row.can_tick();
        assert_eq!(first.rows.iter().filter(can_tick).count(), 4);
        // A few of the orders of the four rows of the keys that can be ticked, and the reverse of the first.
        let mut some: Vec<Vec<usize>> = orders(4).into_iter().step_by(7).collect();
        some.push(vec![3, 2, 1, 0]);

        // At the first look Previous tab and Split right are ticked and the others have a reason: a press on all of
        // them adds nothing, whichever order the rows are in.
        assert_eq!(after_in_every_order(&first, &some, press_all_the_keys), picture(&first));

        // With the keys cleared, the press ticks Split right. The key that Go to tab 2 has is not taken, and Next tab
        // and Previous tab want one key, so neither of them is given it and each says that the other wants it.
        let mut cleared = first.clone();
        cleared.set_section(Section::Keys, false);
        assert_eq!(ticked_ids(&cleared), ["font_size", "ui_scale"]);
        let said = after_in_every_order(&cleared, &some, press_all_the_keys);
        assert_eq!(ticked_in(&said), ["font_size", "split-right", "ui_scale"]);
        let said_of = |id: &str| -> Seen {
            said.iter().find(|(each, _, _)| *each == id).unwrap_or_else(|| panic!("no row {id}")).clone()
        };
        assert_eq!(said_of("toggle-activity"), ("toggle-activity", false, vec!["Go to tab 2".to_string()]));
        assert_eq!(said_of("next-tab"), ("next-tab", false, vec!["Previous tab".to_string()]));
        assert_eq!(said_of("previous-tab"), ("previous-tab", false, vec!["Next tab".to_string()]));

        // The person takes the font that the PC lacks, and applies: the file has what the rows said and what the
        // person had, and a second look finds what was left.
        let mut preview = cleared.clone();
        preview.set_section(Section::Keys, true);
        let font = index_of(&preview, "font_family");
        preview.toggle(font);
        assert_eq!(ticked_ids(&preview), ["font_family", "font_size", "split-right", "ui_scale"]);
        let place = Place::new(Some(THIS_PC));
        let said_font = row_of(&preview, "font_family").next.clone();
        let applied = apply::apply_in(&place.config, &place.data, &preview).expect("applies");
        assert_eq!(applied.rows, 4);
        let now = place.text().expect("the file is there");
        assert_eq!(at(&now, "", "ui_scale"), Some(Value::Integer(110)));
        assert_eq!(at(&now, "font", "size"), Some(Value::Float(13.5)));
        assert_eq!(at(&now, "font", "family"), Some(Value::String(said_font)));
        assert_eq!(chords(&now, "split-right"), keys(&["alt-shift-y"]));
        for id in ["next-tab", "previous-tab", "toggle-activity", "find", "copy", "find-next", "quit"] {
            assert_eq!(at(&now, "keys", id), None, "{id}");
        }
        assert_eq!(at(&now, "", "sparkle"), None);
        assert_eq!(chords(&now, "tab-2"), keys(&["alt-j"]));
        assert_eq!(chords(&now, "next-pane"), keys(&["alt-k"]));
        for kept in ["# my own words", "# my tab keys"] {
            assert!(now.contains(kept), "{kept} was lost:\n{now}");
        }
        let before = problems(THIS_PC);
        let after = problems(&now);
        assert!(after.iter().all(|line| before.contains(line)), "the import left a problem in the file: {after:?}");

        let again = Preview::build(&doc, Some(now.as_str()), Some(installed.as_slice())).expect("builds");
        assert_eq!(again.same, first.same + 4);
        let left: Vec<(&str, &str)> = preview.rows.iter().filter(|row| !row.ticked).map(titled).collect();
        let rows: Vec<(&str, &str)> = again.rows.iter().map(titled).collect();
        assert_eq!(rows, left);
    });
}

#[test]
fn the_order_of_the_lines_of_a_file_changes_nothing_in_what_is_previewed_or_written() {
    as_a_pc(|| {
        let installed = fonts();
        let mut looks: Vec<(String, String)> = Vec::new();
        let mut written: Vec<String> = Vec::new();
        // The headings and the lines as they are, and turned and the other way round.
        for (turn, back) in [(0, false), (1, true)] {
            let doc = doc_text(&file_in_order(&PARTS, turn, back), "mac");
            let place = Place::new(Some(THIS_PC));
            let mut preview =
                Preview::build(&doc, place.text().as_deref(), Some(installed.as_slice())).expect("builds");
            let first = said_by(&preview);
            assert_eq!(preview.unsupported.len(), 2, "{turn} {back}");
            // The person gives Next tab the key (Previous tab lets it go first), then presses on all the keys and on
            // all of the Terminal.
            let (next, previous) = (index_of(&preview, "next-tab"), index_of(&preview, "previous-tab"));
            preview.toggle(previous);
            preview.toggle(next);
            preview.set_section(Section::Keys, true);
            preview.set_section(Section::Terminal, true);
            let ticked = ["font_family", "font_size", "next-tab", "split-right", "ui_scale"];
            assert_eq!(ticked_ids(&preview), ticked, "{turn} {back}");
            looks.push((first, said_by(&preview)));
            apply::apply_in(&place.config, &place.data, &preview).expect("applies");
            written.push(place.text().expect("the file is there"));
        }
        assert_eq!(looks[0].0, looks[1].0, "the first look is of what the file says, not of where it says it");
        assert_eq!(looks[0].1, looks[1].1, "and so is the look after the person's ticks and presses");
        assert_eq!(table_of(&written[0]), table_of(&written[1]), "and so is what is written");
        let now = &written[0];
        assert_eq!(chords(now, "next-tab"), keys(&["ctrl-shift-y"]));
        assert_eq!(at(now, "keys", "previous-tab"), None);
        assert_eq!(chords(now, "split-right"), keys(&["alt-shift-y"]));
        assert_eq!(at(now, "keys", "toggle-activity"), None);
        assert_eq!(at(now, "keys", "quit"), None);
    });
}

/// A file that gives Split right, Split down and Split left one key, and Next pane a key that nothing has.
const THREE_FOR_ONE_KEY: &str = r#"[keys]
split-right = ["alt-shift-y"]
split-down = ["alt-shift-y"]
split-left = ["alt-shift-y"]
next-pane = ["alt-m"]
"#;

#[test]
fn rows_that_a_press_left_for_one_key_name_each_other_until_the_person_ticks_one_of_them_or_clears_the_part() {
    as_a_pc(|| {
        let doc = doc_text(
            r#"[terminal]
font_size = 13.5

[keys]
split-right = ["alt-shift-y"]
split-down = ["alt-shift-y"]
next-pane = ["alt-m"]
"#,
            "windows",
        );
        let mut preview = Preview::build(&doc, Some(THIS_PC), None).expect("builds");
        let keys_said = |preview: &Preview| -> Picture {
            picture(preview).into_iter().filter(|(id, _, _)| *id != "font_size").collect()
        };
        preview.set_section(Section::Keys, false);
        assert!(preview.rows.iter().filter(|row| row.section == Section::Keys).all(|row| !row.ticked && row.meets.is_empty()), "a part that is cleared says nothing of its rows");

        press_all_the_keys(&mut preview);
        assert_eq!(ticked_ids(&preview), ["font_size", "next-pane"]);
        assert_eq!(row_of(&preview, "split-right").meets, ["Split down"]);
        assert_eq!(row_of(&preview, "split-down").meets, ["Split right"]);
        assert!(row_of(&preview, "next-pane").meets.is_empty());

        // A second press says the same and gives neither the key.
        let once = keys_said(&preview);
        press_all_the_keys(&mut preview);
        assert_eq!(keys_said(&preview), once);

        // A press on another part leaves what was said of the keys as it was.
        preview.set_section(Section::Terminal, false);
        preview.set_section(Section::Terminal, true);
        assert_eq!(ticked_ids(&preview), ["font_size", "next-pane"]);
        assert_eq!(keys_said(&preview), once);

        // The person gives Split right the key: it has nothing in its way, and Split down says whose the key is.
        let (right, down) = (index_of(&preview, "split-right"), index_of(&preview, "split-down"));
        preview.toggle(right);
        assert!(preview.rows[right].ticked && preview.rows[right].meets.is_empty());
        assert!(!preview.rows[down].ticked);
        assert_eq!(preview.rows[down].meets, ["Split right"]);

        // They let it go again: the key is no one's, and neither row says that the other wants it, as a row that a
        // person unticked by hand never does.
        preview.toggle(right);
        assert!(!preview.rows[right].ticked && !preview.rows[down].ticked);
        assert!(preview.rows[right].meets.is_empty() && preview.rows[down].meets.is_empty(), "{:?}", keys_said(&preview));
        assert_eq!(ticked_ids(&preview), ["font_size", "next-pane"]);

        // A press says it again, and a press on none takes what was said away with the ticks.
        press_all_the_keys(&mut preview);
        assert_eq!(keys_said(&preview), once);
        preview.set_section(Section::Keys, false);
        assert!(preview.rows.iter().filter(|row| row.section == Section::Keys).all(|row| !row.ticked && row.meets.is_empty()), "{:?}", keys_said(&preview));
        assert_eq!(ticked_ids(&preview), ["font_size"]);
        preview.toggle(right);
        assert!(preview.rows[right].ticked && preview.rows[down].meets == ["Split right"], "the key is the person's again");
    });
}

#[test]
fn three_rows_for_one_key_are_all_left_and_each_names_the_other_two_whichever_stands_first() {
    as_a_pc(|| {
        let doc = doc_text(THREE_FOR_ONE_KEY, "windows");
        let mut cleared = Preview::build(&doc, Some(THIS_PC), None).expect("builds");
        cleared.set_section(Section::Keys, false);
        // Each names the others in the order of the keymap's table, whichever order the rows stand in.
        let said = after_in_every_order(&cleared, &orders(4), press_all_the_keys);
        let mut expected: Picture = vec![
            ("next-pane", true, vec![]),
            ("split-right", false, vec!["Split down".to_string(), "Split left".to_string()]),
            ("split-down", false, vec!["Split right".to_string(), "Split left".to_string()]),
            ("split-left", false, vec!["Split right".to_string(), "Split down".to_string()]),
        ];
        expected.sort();
        assert_eq!(said, expected);

        // The person gives Split down the key: the other two say that it is its, and neither says the other wants it.
        let mut picked = cleared.clone();
        press_all_the_keys(&mut picked);
        let down = index_of(&picked, "split-down");
        picked.toggle(down);
        assert_eq!(ticked_ids(&picked), ["next-pane", "split-down"]);
        assert_eq!(row_of(&picked, "split-right").meets, ["Split down"]);
        assert_eq!(row_of(&picked, "split-left").meets, ["Split down"]);
        // A press on all of them keeps that, in any order.
        let order = [vec![0, 1, 2, 3], vec![3, 2, 1, 0], vec![2, 0, 3, 1]];
        let again = after_in_every_order(&picked, &order, press_all_the_keys);
        assert_eq!(again, picture(&picked));
    });
}

#[test]
fn a_row_that_a_key_of_this_computer_keeps_out_names_that_command_and_not_a_row_that_wants_the_key() {
    as_a_pc(|| {
        // The PC's own file gives Go to tab 2 Alt+J: Show agents only and Split right both want it, and it is not theirs.
        let doc = doc_text("[keys]\ntoggle-activity = [\"alt-j\"]\nsplit-right = [\"alt-j\"]\nnext-pane = [\"alt-m\"]\n", "windows");
        let mut cleared = Preview::build(&doc, Some(THIS_PC), None).expect("builds");
        cleared.set_section(Section::Keys, false);
        let said = after_in_every_order(&cleared, &orders(3), press_all_the_keys);
        let mut expected: Picture = vec![
            ("next-pane", true, vec![]),
            ("split-right", false, vec!["Go to tab 2".to_string()]),
            ("toggle-activity", false, vec!["Go to tab 2".to_string()]),
        ];
        expected.sort();
        assert_eq!(said, expected);
    });
}

#[test]
fn rows_that_want_one_key_leave_the_rows_that_want_none_of_theirs_and_a_row_that_only_the_left_ones_were_in_the_way_of() {
    as_a_pc(|| {
        // Update when idle owns Alt+Shift+U on Windows, so the second chord must be free of that unrelated conflict.
        // Split right is the person's and has Alt+Shift+Y. Split down wants it too, and Alt+Shift+7 that Split left wants: Split down is left
        // for the person's key, and Split left, which only Split down was in the way of, is ticked with the key that nothing else has. Split
        // down then says both of them, as each has a key that it wants.
        let doc = doc_text(
            r#"[keys]
split-right = ["alt-shift-y"]
split-down = ["alt-shift-y", "alt-shift-7"]
split-left = ["alt-shift-7"]
next-pane = ["alt-m"]
"#,
            "windows",
        );
        let place = Place::new(Some(THIS_PC));
        let mut cleared = Preview::build(&doc, place.text().as_deref(), None).expect("builds");
        cleared.set_section(Section::Keys, false);
        let right = index_of(&cleared, "split-right");
        cleared.toggle(right);
        let said = after_in_every_order(&cleared, &orders(4), press_all_the_keys);
        let mut expected: Picture = vec![
            ("next-pane", true, vec![]),
            ("split-right", true, vec![]),
            ("split-down", false, vec!["Split right".to_string(), "Split left".to_string()]),
            ("split-left", true, vec![]),
        ];
        expected.sort();
        assert_eq!(said, expected);

        // What is written is what was ticked, and what was left is not written.
        let mut preview = cleared.clone();
        press_all_the_keys(&mut preview);
        assert_eq!(ticked_ids(&preview), ["next-pane", "split-left", "split-right"]);
        assert_eq!(apply::apply_in(&place.config, &place.data, &preview).expect("applies").rows, 3);
        let now = place.text().expect("the file is there");
        assert_eq!(chords(&now, "split-right"), keys(&["alt-shift-y"]));
        assert_eq!(chords(&now, "split-left"), keys(&["alt-shift-7"]));
        assert_eq!(at(&now, "keys", "split-down"), None);
        let before = problems(THIS_PC);
        let after = problems(&now);
        assert!(after.iter().all(|line| before.contains(line)), "the import left a problem in the file: {after:?}");
    });
}

#[test]
fn the_switch_of_a_part_is_on_when_each_row_that_can_be_ticked_is_ticked_or_says_what_is_in_its_way() {
    as_a_pc(|| {
        let doc = doc_text(
            r#"[keys]
split-right = ["alt-shift-y"]
split-down = ["alt-shift-y"]
toggle-activity = ["alt-j"]
next-pane = ["alt-m"]
previous-pane = ["alt-n"]
"#,
            "windows",
        );
        let mut preview = Preview::build(&doc, Some(THIS_PC), None).expect("builds");
        // The rows of the first look: one of the two for Alt+Shift+Y is given it, and the other says so; Show agents only says whose key it wants.
        assert!(preview.part_is_ticked(Section::Keys));
        preview.set_section(Section::Keys, false);
        assert!(!preview.part_is_ticked(Section::Keys), "nothing is ticked");
        // A press on the switch ticks what can be ticked and leaves the rest with what is in its way: the switch is on, and a press on it again clears the part.
        press_all_the_keys(&mut preview);
        assert_eq!(ticked_ids(&preview), ["next-pane", "previous-pane"]);
        assert!(preview.part_is_ticked(Section::Keys));
        preview.set_section(Section::Keys, false);
        assert!(!preview.part_is_ticked(Section::Keys) && preview.selected().next().is_none());
        // A row that the person unticked has nothing in its way, so the switch is off until it is ticked again.
        press_all_the_keys(&mut preview);
        let pane = index_of(&preview, "next-pane");
        preview.toggle(pane);
        assert!(!preview.part_is_ticked(Section::Keys));
        preview.toggle(pane);
        assert!(preview.part_is_ticked(Section::Keys));
        // Nothing that can be ticked is ticked, though every row says what is in its way: the press has done nothing, and the switch is off.
        let rivals = doc_text("[keys]\nsplit-right = [\"alt-shift-y\"]\nsplit-down = [\"alt-shift-y\"]\n", "windows");
        let mut only = Preview::build(&rivals, Some(THIS_PC), None).expect("builds");
        only.set_section(Section::Keys, false);
        press_all_the_keys(&mut only);
        assert!(only.selected().next().is_none() && only.rows.iter().all(|row| !row.meets.is_empty()));
        assert!(!only.part_is_ticked(Section::Keys));
        // A part that has no row that can be ticked is as it was: on.
        assert!(only.part_is_ticked(Section::Terminal));
    });
}
