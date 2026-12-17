use super::*;

fn said(text: &str) -> Item {
    Item::Said(text.to_string())
}

fn asked(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn waiting(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: true, files: Vec::new() }
}

fn who() -> Who {
    Who { agent: "claude".into(), session: "s-1".into(), name: "Plan the move".into(), by: "Claude Code".into() }
}

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000)
}

fn thread() -> Vec<Item> {
    vec![
        asked("Plan the move"),
        said("Here is the plan.\n\n- first move the **tables**\n- then move the views\n\nThe order matters."),
        asked("Why that order?"),
        said("The order matters.\n\nThe views read the tables."),
    ]
}

// ---- where a selection is found ----------------------------------------------------------------------------------------------------------

#[test]
fn a_selection_is_found_by_its_letters_whatever_markdown_draws_of_it() {
    let items = thread();
    // The window draws the bullet and not the stars: what is selected has neither of the marks that the text has.
    let found = locate(&items, 1, "first move the tables\nthen move the views", None).expect("found");
    assert_eq!((found.item, found.part, found.whose), (1, 1, Whose::Reply));
    assert_eq!(found.text, "first move the tables\nthen move the views");
    // A word of the person's own is found in their message, and that is whose it is.
    let mine = locate(&items, 2, "that order", None).expect("mine");
    assert_eq!((mine.item, mine.part, mine.whose), (2, 0, Whose::You));
}

#[test]
fn a_selection_is_of_one_message_and_the_one_that_the_pointer_was_let_go_in() {
    let items = thread();
    // The words are in the answer before, not in the one the pointer is in; two messages are no passage.
    assert_eq!(locate(&items, 3, "Here is the plan", None), None);
    assert_eq!(locate(&items, 1, "The order matters. Why that order?", None), None);
    // A message that waits in the queue is not yet said, and no letter is no words.
    let mut more = thread();
    more.push(waiting("later words"));
    assert_eq!(locate(&more, 4, "later words", None), None);
    assert_eq!(locate(&items, 1, " - * \n", None), None);
    assert_eq!(locate(&items, 99, "plan", None), None);
}

#[test]
fn of_two_places_that_say_the_same_the_one_nearer_to_the_pointer_is_taken() {
    let items = vec![asked("go"), said("Same line.\n\nmiddle\n\nSame line.\n\nend")];
    let first = locate(&items, 1, "Same line.", Some(0.0)).expect("first");
    let second = locate(&items, 1, "Same line.", Some(0.8)).expect("second");
    assert_eq!((first.part, second.part), (0, 2));
    // With no estimate the first is taken, and a words that stand once need none.
    assert_eq!(locate(&items, 1, "Same line.", None).expect("none").part, 0);
    assert_eq!(locate(&items, 1, "middle", Some(0.9)).expect("one").part, 1);
}

#[test]
fn the_words_are_found_in_each_paragraph_that_says_them() {
    let items = vec![asked("go"), said("one. two.\n\nthird one.")];
    let near_start = locate(&items, 1, "one", Some(0.0)).expect("start");
    let near_end = locate(&items, 1, "one", Some(1.0)).expect("end");
    assert_eq!((near_start.part, near_end.part), (0, 1));
}

// ---- where it stands, and whether it is still there ----------------------------------------------------------------------------------------

fn pick(items: &[Item], release: usize, words: &str, estimate: Option<f32>) -> Made {
    let located = locate(items, release, words, estimate).expect("located");
    made(items, &located, &who(), now()).expect("made")
}

#[test]
fn two_passages_that_say_the_same_each_go_back_to_their_own_place() {
    let items = vec![asked("go"), said("Same line.\n\nmiddle"), asked("again"), said("Same line.\n\nend")];
    let one = pick(&items, 1, "Same line.", None);
    let other = pick(&items, 3, "Same line.", None);
    assert_ne!(one.record.anchor, other.record.anchor, "the same words in two places are told apart");
    assert_eq!(standing(&items, &one.record, &one.cited), Standing::There { item: 1, part: 0 });
    assert_eq!(standing(&items, &other.record, &other.cited), Standing::There { item: 3, part: 0 });
}

#[test]
fn what_stands_in_the_thread_is_told_as_it_is_honestly() {
    let items = thread();
    let kept = pick(&items, 1, "first move the tables\nthen move the views", None);
    assert_eq!(standing(&items, &kept.record, &kept.cited), Standing::There { item: 1, part: 1 });
    // Something comes before it: it is where it was said, found by what it said, and the Thread grew only at its end.
    let mut longer = thread();
    longer.push(asked("And then?"));
    assert_eq!(standing(&longer, &kept.record, &kept.cited), Standing::There { item: 1, part: 1 });
    // Its answer was cut away: nothing stands where it stood.
    let cut: Vec<Item> = thread().into_iter().take(1).collect();
    assert_eq!(standing(&cut, &kept.record, &kept.cited), Standing::Gone);
    // The words of the paragraph after it were changed: the paragraph is there, the selection that went over both is not whole any more.
    let words = "then move the views\nThe order matters.";
    let two = pick(&items, 1, words, None);
    let mut changed = thread();
    changed[1] = said("Here is the plan.\n\n- first move the **tables**\n- then move the views\n\nThe order is free.");
    assert_eq!(standing(&changed, &two.record, &two.cited), Standing::Changed { item: 1, part: 1 });
}

#[test]
fn the_file_under_a_chip_keeps_the_words_the_comment_and_the_place() {
    let items = thread();
    let first = pick(&items, 1, "The order matters.", None);
    let with = first.commented("  is this the best order?  ");
    assert_eq!(with.cited.comment, "is this the best order?");
    assert_eq!(with.record, first.record);
    let written = with.file_text();
    assert_eq!(made_of(&written), Some(with.clone()));
    assert_eq!(made_of("{\"v\":1}"), None, "words that are no citation's are none");
    // Only the comment changes what the file says of itself: the words and the place are the same.
    assert_ne!(first.file_text(), written);
    assert_eq!(first.commented("").file_text(), first.file_text());
}

#[test]
fn what_a_chip_says_is_the_passage_and_the_comment_and_the_tip_says_all_of_it() {
    let items = thread();
    let kept = pick(&items, 1, "first move the tables\nthen move the views", None).commented("keep this order");
    let words = kept.words();
    assert_eq!(words.label, "first move the tables\u{2026}");
    assert_eq!(words.under, "keep this order");
    assert!(words.tip.contains("then move the views") && words.tip.contains("keep this order"), "{}", words.tip);
    assert_eq!(pick(&items, 3, "The views read the tables.", None).words().under, "");
}

#[test]
fn a_name_of_the_thread_is_what_the_person_said_first() {
    assert_eq!(name_of(&thread()), "Plan the move");
    assert_eq!(name_of(&[said("hello")]), "");
}
