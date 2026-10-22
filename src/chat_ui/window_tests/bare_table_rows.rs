//! A table that an agent wrote with no pipe at the start of its rows is drawn as a table (the owner's "таблицы ломаются!", 2026-10-22,
//! `fix28_tables_rows_no_pipe`: a dsh answer whose head was a table and whose rows, that began with bold, were one paragraph with the
//! pipes left in it). What the parser does with such a table is `chat_ui/table_rows/tests.rs`'s; here it is the window: the answer is drawn
//! as the same table with its pipes is, and what was said, which the copy and the find read, is not touched.
//!
//! The kit names no cell of a table and no role, so the proof is the box of the answer: a table is rows of cells, one line each at this
//! width, and the paragraph that holds the same words with the pipes in it wraps over more lines, so its box is another height.

use super::*;
use crate::chat::How;

/// The owner's rows: bold at the start of each, a code word, and one in Russian.
const ROWS: [(&str, &str, &str); 4] = [
    ("**Skill** (SKILL.md)", "Knowledge for the agent", "When the agent writes code with TypeSafe"),
    ("**Rule** (`.mdc`)", "Habits that are always on", "On every message"),
    ("*Hook*", "A script on an event", "Before a tool runs"),
    ("**\u{41d}\u{430}\u{432}\u{44b}\u{43a}**", "\u{417}\u{43d}\u{430}\u{43d}\u{438}\u{44f} \u{434}\u{43b}\u{44f} \u{430}\u{433}\u{435}\u{43d}\u{442}\u{430}", "\u{41a}\u{43e}\u{433}\u{434}\u{430} \u{43f}\u{438}\u{448}\u{435}\u{442} \u{43a}\u{43e}\u{434}"),
];

/// The table as the owner's agent wrote it (a plain head, no pipe at the start of a row, one at the end) or with the pipes of every row.
fn table(piped: bool) -> String {
    let open = if piped { "| " } else { "" };
    let mut text = format!("{open}Kind | What it gives | When |\n{open}--- | --- | --- |\n");
    for (kind, gives, when) in ROWS {
        text.push_str(&format!("{open}{kind} | {gives} | {when} |\n"));
    }
    text
}

/// Two turns that say the same table, the first with no pipe at the start of a row and the second with them: items 1 and 4 are the answers.
fn two_answers() -> Vec<Event> {
    let answer = |table: String| Event::Said { text: format!("The kinds:\n\n{table}\nThat is the whole list.\n"), fresh: true };
    let user = |text: &str| Event::User { text: text.into(), queued: false, files: Vec::new() };
    let done = || Event::Done { how: How::Fine, words: "done".into(), secs: 3 };
    vec![user("what is there"), answer(table(false)), done(), user("and again"), answer(table(true)), done()]
}

/// The last drawn box of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (x, y, w, h)).unwrap_or_else(|| panic!("{name} is drawn"))
}

#[gpui_kit::test]
fn an_answer_whose_rows_have_no_pipe_at_the_start_is_drawn_as_the_table_with_its_pipes_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, two_answers());
    for width in [860.0f32, 600.0, 420.0] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, width);
            assert!(boxes.contains_key("chat-said-1") && boxes.contains_key("chat-said-4"), "both answers are drawn at {width}px: {:?}", boxes.keys().collect::<Vec<_>>());
            let (bare, piped) = (exact("chat-said-1"), exact("chat-said-4"));
            assert!((bare.3 - piped.3).abs() < 0.01, "the table with no pipes is {} high and the one with them {} at {width}px: it is not drawn as a table", bare.3, piped.3);
            assert!((bare.2 - piped.2).abs() < 0.01, "and as wide: {bare:?} {piped:?}");
            // A paragraph that holds the table with its pipes in it is not that high: the table is a head and three rows of one line each at
            // 860, so the answer is taller than its two paragraphs and the table's own head and rows.
            assert!(bare.3 > 19.5 * 2.0 + 4.0 * 24.0, "the answer is more than its two paragraphs: {bare:?}");
        })
        .unwrap();
    }
    cx.update_window(handle, |_, _, cx| {
        // What is handed to the library is the text with the pipes, once, where the answer is cut into parts: one block of prose.
        let blocks = view.read(cx).said_blocks.borrow();
        let said = blocks.get(&1).expect("the answer was cut into blocks");
        let words: Vec<String> = said.blocks.iter().filter(|block| matches!(block, SharedBlock::Prose(_))).map(|block| format!("{block:?}")).collect();
        assert!(words.iter().any(|words| words.contains("| **Skill** (SKILL.md) | Knowledge for the agent")), "the rows begin with a pipe: {words:?}");
        assert!(words.iter().all(|words| !words.contains("\\n**Skill**")), "no row is left without one: {words:?}");
        // What was said is what the agent said: the copy of the answer and the search read it, and they have no pipes added.
        let log = terminal.read(cx).chat().expect("a conversation");
        let Some(crate::chat::Item::Said(text)) = log.items.get(1) else { panic!("item 1 is the answer") };
        assert_eq!(text, &format!("The kinds:\n\n{}\nThat is the whole list.\n", table(false)));
        assert!(text.contains("\n**Skill** (SKILL.md) | Knowledge for the agent"), "{text}");
    })
    .unwrap();
}
