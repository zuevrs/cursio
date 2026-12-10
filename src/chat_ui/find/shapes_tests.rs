//! The find bar over the Threads that a person meets: one of twenty thousand rows (counted, walked and gone round without a miss), one that goes on while the bar stays on its match, and an answer
//! with a table in it (found by the words of its cells, not by the marks of its rows).
use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

#[test]
fn a_thread_of_twenty_thousand_rows_is_counted_walked_and_gone_round_without_a_miss() {
    let items: Vec<Item> = (0..20_000).map(|n| Item::Said(format!("row {n} says {}", if n % 7 == 0 { "needle" } else { "hay" }))).collect();
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "needle");
    // Rows 0, 7, 14 and so on to 19,999.
    assert_eq!(find.count(), 2858);
    assert_eq!((find.item(), find.label()), (Some(0), "1 of 2858".to_string()));
    for _ in 0..2857 {
        assert!(find.step(true));
    }
    assert_eq!((find.item(), find.label()), (Some(19_999), "2858 of 2858".to_string()), "the last match is the last row that says the words");
    assert!(find.step(true));
    assert_eq!(find.item(), Some(0), "the walk goes round at the end");
    assert!(find.step(false));
    assert_eq!(find.item(), Some(19_999), "and round the other way at the start");
}

#[test]
fn the_match_that_is_looked_at_stays_where_it_is_while_rows_come_after_it_and_the_agent_goes_on_writing() {
    let mut items = vec![user("start"), Item::Said("one needle".into()), user("more"), Item::Said("two needle".into()), Item::Said("plain".into())];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "needle");
    assert_eq!(find.count(), 2);
    find.step(true);
    assert_eq!(find.item(), Some(3), "the second match is the one that is looked at");
    // The last answer grows into a match and rows come after it: the bar stays on the second match, which is not the last now.
    items[4] = Item::Said("plain, and a third needle".into());
    items.push(user("later"));
    items.push(Item::Said("a fourth needle".into()));
    find.refresh(&items);
    assert_eq!((find.count(), find.item(), find.label()), (4, Some(3), "2 of 4".to_string()));
    // The last answer goes on being written: nothing moves.
    items[6] = Item::Said("a fourth needle, said at length".into());
    find.refresh(&items);
    assert_eq!((find.count(), find.item()), (4, Some(3)));
}

#[test]
fn an_answer_with_a_table_is_found_by_the_words_of_its_cells_and_not_by_the_marks_of_its_rows() {
    let items = vec![Item::Said("| command | meaning |\n|---|---|\n| `ls \\| wc` | count |\n| - | - |".into())];
    assert_eq!(matches(&items, "ls | wc"), vec![0], "the cell as the table shows it");
    assert!(matches(&items, "\\|").is_empty(), "the backslash that keeps the bar in its cell is no word");
    assert!(matches(&items, "---").is_empty(), "the line under the head is no word of the table");
    assert_eq!(matches(&items, "-\t-"), vec![0], "a row of dashes under the head is data, and its cells are found");
}
