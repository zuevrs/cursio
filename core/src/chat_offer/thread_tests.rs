//! The earlier Threads of the project in the list of an `@` (`build58_at_past_thread`): what a row says, that no word of it goes into the
//! field, and where a head stands over the rows.

use super::*;

fn earlier(name: &str, product: Product, said_only: bool) -> Offer {
    Offer::Thread(Earlier { product, id: "a1".to_string(), name: name.to_string(), ago: "2d ago".to_string(), said_only })
}

fn file(path: &str) -> Offer {
    Offer::File(path.to_string())
}

#[test]
fn a_row_of_an_earlier_thread_says_its_name_its_agent_and_how_long_ago_and_puts_no_word_in_the_field() {
    let row = earlier("Fix the login bug", Product::Claude, false);
    assert_eq!(row.title(), "Fix the login bug");
    assert_eq!(row.note(), "Claude Code \u{b7} 2d ago");
    assert_eq!(row.text(), "", "the chip stands for it, so no word of it is left in the field");
    assert_eq!(row.section(), Some(Section::Threads));
    assert_eq!(Section::Threads.words(), "Threads");
    // An agent that keeps its Threads out of reach is as much a row as any other: only the chip tells the difference.
    let said = earlier("What Cursor said", Product::Cursor, true);
    assert_eq!((said.title().as_str(), said.note().as_str()), ("What Cursor said", "Cursor Agent \u{b7} 2d ago"));
}

#[test]
fn a_head_stands_over_the_threads_of_an_at_even_when_they_are_the_only_part_and_over_no_files() {
    let threads = vec![earlier("one", Product::Claude, false), earlier("two", Product::Codex, false)];
    let files = vec![file("src/lib.rs"), Offer::Folder("src/".to_string())];
    assert!(!Section::parted(&[]));
    assert!(!Section::parted(&files), "files have no head of their own, as before");
    assert!(Section::parted(&threads), "a row with a logo and an agent's name is no file: it has a head even alone");
    let both: Vec<Offer> = files.iter().chain(&threads).cloned().collect();
    assert!(Section::parted(&both), "and under the files too");
}

#[test]
fn the_parts_of_the_slash_menu_keep_their_rule_a_head_only_where_there_is_more_than_one_part() {
    let one = |name: &str| Offer::Command(Command { name: name.into(), about: String::new(), hint: None });
    assert!(!Section::parted(&[one("compact"), one("review")]), "one part has none");
    let away = Offer::TerminalOnly(Away { name: "login", terminal: false, door: "" });
    assert!(Section::parted(&[one("compact"), away]), "two parts have a head each");
}
