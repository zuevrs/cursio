//! The bar of the find while an answer is being said under it (b6031): each chunk reads the items that are not what they were and looks at the others, and a conversation of twenty thousand rows costs a
//! chunk the same as a short one does, but for the look. What it says is what a pass that reads every item says, in every change that a conversation has.
use super::*;
use crate::chat::{Answer, Ask, AskKind, Shape, Tool, ToolState};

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

fn permission(id: u64, title: &str, call_id: &str) -> Item {
    Item::Ask(Box::new(Ask {
        id,
        what: AskKind::Permission,
        title: title.into(),
        details: vec![Detail::Added(format!("run {title}"))],
        offers: vec!["Allow".into(), "Reject".into()],
        shape: Shape { call: Some(call_id.into()), ..Default::default() },
        answer: None,
    }))
}

/// A conversation of `exchanges` turns: the message, a thought, two calls with what they printed, and the answer.
fn conversation(exchanges: usize) -> Vec<Item> {
    let mut items = Vec::with_capacity(exchanges * 5 + 1);
    for turn in 0..exchanges {
        items.push(user(&format!("Turn {turn}: look at module {turn} and say how the merge of its folds goes")));
        items.push(Item::Thought(format!("Reading module {turn}.")));
        items.push(call(&format!("a{turn}"), &format!("cargo test --lib mod_{turn}"), ToolState::Done, &["running 4 tests", "test smoke ... ok"]));
        items.push(call(&format!("b{turn}"), &format!("Edit src/mod_{turn}.rs"), ToolState::Done, &["+pub fn render_row() {}"]));
        items.push(Item::Said(format!("### Module {turn}\n\nThe layout pass of frame {turn} runs once and the **fold** of the rows is kept.")));
    }
    items
}

/// What a find that is opened on `items` and asked `words` says: every item is read.
fn from_scratch(items: &[Item], words: &str) -> Vec<usize> {
    let mut find = Find::default();
    find.open(items);
    find.ask(items, words);
    find.matches
}

#[test]
fn a_chunk_of_an_answer_that_is_being_said_reads_that_answer_and_not_the_conversation() {
    let mut items = conversation(600);
    items.push(Item::Said("Looking at it.".into()));
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "needle");
    let _ = take_reads();
    for chunk in 0..60 {
        if let Some(Item::Said(text)) = items.last_mut() {
            text.push_str(if chunk == 45 { " and the needle is here" } else { " and more words of it" });
        }
        find.refresh(&items);
        if chunk == 44 {
            assert!(find.matches.is_empty(), "the words are not said yet");
        }
    }
    let reads = take_reads();
    assert!(reads <= 60 * 2, "60 chunks of an answer under {} items read {reads} items", items.len());
    assert_eq!(find.matches, [items.len() - 1], "the answer says the words now, and only it");
    assert_eq!(find.matches, from_scratch(&items, "needle"));

    // What is read when nothing is kept is every item, as every pass did before the verdicts were: the reads above are the kept ones.
    find.verdicts.clear();
    find.refresh(&items);
    assert!(take_reads() >= items.len() - 2, "a pass with no verdicts reads the items one by one");
}

#[test]
fn what_an_item_in_the_middle_says_when_it_changes_or_is_told_again_is_what_a_pass_that_reads_everything_says() {
    let mut items = conversation(40);
    items.push(call("run", "Run both", ToolState::Running, &[]));
    let (first, last) = (0, items.len() - 1);
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "no such file");
    assert_eq!(find.matches, Vec::<usize>::new());
    // A call in the middle ends with the words, and with the same number of lines as any other call has.
    let middle = items.len() - 1;
    items[middle] = call("run", "Run both", ToolState::Failed, &["error: no such file or directory"]);
    find.refresh(&items);
    assert_eq!(find.matches, [middle]);
    // It is told again with other lines of the same number and nearly the same length: the words go.
    items[middle] = call("run", "Run both", ToolState::Failed, &["error: no such fixture or directory"]);
    find.refresh(&items);
    assert_eq!(find.matches, Vec::<usize>::new());
    // A message at the start is changed for another of the same length, and the last item is as it was.
    let said = "Turn 0: look at module 0 and say how the file that is not there goes";
    items[first] = user(said);
    find.ask(&items, "file");
    assert_eq!(find.matches, [first]);
    items[first] = user(&said.replace("file", "fold"));
    find.refresh(&items);
    assert_eq!(find.matches, Vec::<usize>::new(), "the same length and another word");
    assert_eq!(find.matches, from_scratch(&items, "file"));
    assert_eq!(items.len() - 1, last);
}

#[test]
fn a_conversation_that_is_swapped_for_another_of_the_same_shape_is_read_again() {
    let mut items = vec![user("tell me the Parser"), call("a", "ls", ToolState::Done, &["alpha"]), Item::Said("The first one.".into())];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "beta");
    assert!(find.matches.is_empty());
    // The same kinds of item and the same lengths of each, with other words.
    items = vec![user("tell me the Parser"), call("a", "ls", ToolState::Done, &["betas"]), Item::Said("The other one.".into())];
    find.refresh(&items);
    assert_eq!(find.matches, [1], "a call that printed another word of as many letters");
    items[2] = Item::Said("The beta one.".into());
    find.refresh(&items);
    assert_eq!(find.matches, [1, 2], "an answer that says another word, as long as the one it was");
}

#[test]
fn what_the_thread_leaves_out_is_looked_at_each_pass_and_what_it_hides_is_not_found() {
    let mut items = vec![
        user("go"),
        Item::Thought("the needle is a thought".into()),
        call("a", "cargo needle", ToolState::Done, &["ok"]),
        permission(1, "cargo needle", "a"),
        Item::Said("done".into()),
    ];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "needle");
    assert_eq!(find.matches, from_scratch(&items, "needle"));
    let all = find.matches.clone();
    // The Thread is told to leave out its thoughts: the same items are read for what is left.
    find.leave_out_thoughts(true, &items);
    assert!(!find.matches.contains(&1) && find.matches.len() < all.len(), "{:?} of {:?}", find.matches, all);
    find.leave_out_thoughts(false, &items);
    assert_eq!(find.matches, all);
    // The call that a permission is paired with is answered under the bar: the pair is another, and nothing of the items changed but the question.
    if let Item::Ask(ask) = &mut items[3] {
        ask.answer = Some(Answer { ok: true, label: Some("Allow".into()) });
    }
    find.refresh(&items);
    let mut again = Find::default();
    again.open(&items);
    again.ask(&items, "needle");
    assert_eq!(find.matches, again.matches);
}

/// A chunk of an answer under a long conversation, with the verdicts kept and not kept: what is asserted is how many items were read, which no machine changes. The time of a chunk is printed
/// for whoever sets `CURSIO_FIND_EXCHANGES` to the size of a person's long Thread (4,000 exchanges, twenty thousand rows), which takes long in a test build and is not run with the rest.
#[test]
fn streaming_chunks_read_only_what_changed_under_a_long_conversation() {
    let exchanges = std::env::var("CURSIO_FIND_EXCHANGES").ok().and_then(|exchanges| exchanges.parse().ok()).unwrap_or(200);
    let mut items = conversation(exchanges);
    items.push(Item::Said("Looking at it.".into()));
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "merge fold");
    let mut run = |keep: bool| {
        take_reads();
        let began = std::time::Instant::now();
        for chunk in 0..20 {
            if let Some(Item::Said(text)) = items.last_mut() {
                text.push_str(&format!(" chunk {chunk} of the words that the agent says. "));
            }
            if !keep {
                find.verdicts.clear();
            }
            find.refresh(&items);
        }
        (began.elapsed() / 20, take_reads())
    };
    let (kept, reads_kept) = run(true);
    let (read_all, reads_all) = run(false);
    println!("FIND at {} items: {kept:?} for a chunk when the verdicts are kept ({reads_kept} reads in 20 chunks), {read_all:?} when every item is read ({reads_all} reads)", items.len());
    assert!(reads_kept <= 2 * 20, "{reads_kept} reads for 20 chunks");
    assert!(reads_all >= 20 * (items.len() - 2), "{reads_all} reads for 20 chunks of {} items", items.len());

    // The same chunks under the find that is told by the rows which of them changed (`Find::refresh_rows`, as the window does it): the signatures that the kept verdicts are held to are made for the rows that changed.
    let mut rows = crate::chat::Rows::new(items);
    let mut told = Find::default();
    told.open(&rows);
    told.ask(&rows, "merge fold");
    told.refresh_rows(&rows);
    let _ = (take_reads(), take_sigs());
    let began = std::time::Instant::now();
    for chunk in 0..20 {
        if let Some(Item::Said(text)) = rows.last_mut() {
            text.push_str(&format!(" chunk {chunk} of the words that the agent says. "));
        }
        told.refresh_rows(&rows);
    }
    let (marked, reads_marked, sigs_marked) = (began.elapsed() / 20, take_reads(), take_sigs());
    println!("FIND at {} items: {marked:?} for a chunk when the rows say what changed ({reads_marked} reads and {sigs_marked} signatures in 20 chunks)", rows.len());
    assert!(reads_marked <= 2 * 20 && sigs_marked <= 2 * 20, "{reads_marked} reads and {sigs_marked} signatures for 20 chunks");
    assert_eq!(told.matches, from_scratch(&rows, "merge fold"));
}
