//! Where the news in a conversation began since the reader last watched its end, or last spoke.
//!
//! The jump chip at the foot (`motion::unread_after`) counts only `Item::Said` (and any taken queued message) that arrived while scrolled
//! up. The `"New"` line in the transcript marks the first piece of agent work (`Said`, `Thought`, `Tool`, `Plan`, `Ask`) at or after
//! `read_mark`, carried by the fold line of a shut run when that item is folded inside it, or by the item's own row when the run is open.

use super::{Item, Shown, Slot, motion};

/// Whether an item is news from the agent (`Said`, `Thought`, `Tool`, `Plan`, `Ask`), and not the reader's own words or the
/// scaffolding around a turn (`User`, `Note`, `Checkpoint`, `Footer`, `Undone`).
pub(super) fn news(item: &Item) -> bool {
    matches!(
        item,
        Item::Said(_) | Item::Thought(_) | Item::Tool(_) | Item::Plan(_) | Item::Ask(_)
    )
}

/// The index of the first `news` item at or after `mark`.
pub(super) fn first_unread(items: &[Item], mark: usize) -> Option<usize> {
    items.get(mark..)?.iter().position(news).map(|offset| mark + offset)
}

/// The new read mark: `len` when `came == motion::Came::You` or `at_end && window_active` (the reader is watching the end of this
/// chat), and `mark` otherwise.
pub(super) fn mark_after(mark: usize, len: usize, at_end: bool, window_active: bool, came: motion::Came) -> usize {
    if came == motion::Came::You || (at_end && window_active) {
        len
    } else {
        mark
    }
}

/// The slot that carries the `"New"` line: the line of the run (`run_first`) when `first` is in a shut run (`Shown::Inside(run_first)`
/// with `slot.shut`), and `first` itself otherwise (including when `first` is in an open run). When `first` itself is `Shown::Hidden`
/// (a tool whose permission question stands for both, or a child call), the next visible `news` slot carries it.
pub(super) fn carrier(items: &[Item], slots: &[Slot], first: usize) -> usize {
    let at = (first..items.len())
        .find(|&at| news(&items[at]) && !matches!(slots.get(at).map(|s| s.shown), Some(Shown::Hidden)))
        .unwrap_or(first);
    match slots.get(at) {
        Some(slot) if slot.shut => match slot.shown {
            Shown::Inside(run_first) => run_first,
            Shown::Plain | Shown::Run(_) | Shown::Hidden => at,
        },
        _ => at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Ask, AskKind, How, Shape, Step, StepStatus, Tool, ToolState};

    fn sample_tool(id: &str) -> Item {
        Item::Tool(Tool {
            id: id.into(),
            title: format!("Read {id}"),
            kind: "read".into(),
            state: ToolState::Done,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    fn sample_ask() -> Item {
        Item::Ask(Box::new(Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: Vec::new(),
            offers: vec!["Allow".into(), "Reject".into()],
            shape: Shape::default(),
            answer: None,
        }))
    }

    fn footer() -> Item {
        Item::Footer {
            how: How::Fine,
            words: "done".into(),
            secs: 1,
        }
    }

    #[test]
    fn news_distinguishes_agent_work_from_turn_scaffolding() {
        let cases: &[(Item, bool, &str)] = &[
            (Item::Said("hello".into()), true, "Said is agent news"),
            (Item::Thought("thinking".into()), true, "Thought is agent news"),
            (sample_tool("src/lib.rs"), true, "Tool is agent news"),
            (
                Item::Plan(vec![Step {
                    what: "step".into(),
                    status: StepStatus::Done,
                }]),
                true,
                "Plan is agent news",
            ),
            (sample_ask(), true, "Ask is agent news"),
            (
                Item::User {
                    text: "hi".into(),
                    queued: false,
                    files: Vec::new(),
                },
                false,
                "User is the reader's own words",
            ),
            (
                Item::Note {
                    text: "note".into(),
                    bad: false,
                },
                false,
                "Note is scaffolding",
            ),
            (
                Item::Checkpoint {
                    turn: 1,
                    scope: "s".into(),
                    root: "/tmp".into(),
                    files: 1,
                },
                false,
                "Checkpoint is scaffolding",
            ),
            (footer(), false, "Footer is scaffolding"),
            (
                Item::Undone {
                    turn: 1,
                    scope: "s".into(),
                    again: false,
                    words: "undone".into(),
                    root: "/tmp".into(),
                    around: None,
                },
                false,
                "Undone is scaffolding",
            ),
        ];
        for (item, expected, label) in cases {
            assert_eq!(news(item), *expected, "{label}");
        }
    }

    #[test]
    fn mark_and_first_unread_table_across_history_turns_and_scroll_states() {
        let history = vec![
            Item::User {
                text: "First question".into(),
                queued: false,
                files: Vec::new(),
            },
            Item::Thought("Looking".into()),
            sample_tool("a.rs"),
            Item::Said("First answer.".into()),
            footer(),
        ];
        // Replayed history: when the view is built, the mark starts at the length of the log and gives no line.
        let initial_mark = history.len();
        assert_eq!(first_unread(&history, initial_mark), None);

        struct StepCase {
            name: &'static str,
            append: Vec<Item>,
            at_end: bool,
            window_active: bool,
            expected_mark: usize,
            expected_first: Option<usize>,
        }

        let steps = [
            StepCase {
                name: "news while watched at the end moves the mark and shows no line",
                append: vec![Item::Thought("More".into()), Item::Said("Watched answer.".into()), footer()],
                at_end: true,
                window_active: true,
                expected_mark: 8,
                expected_first: None,
            },
            StepCase {
                name: "news while scrolled up keeps the mark and places the line at the first agent item",
                append: vec![
                    Item::Note {
                        text: "scaffolding".into(),
                        bad: false,
                    },
                    Item::Thought("Unread thought".into()),
                    sample_tool("b.rs"),
                    Item::Said("Unread answer.".into()),
                    footer(),
                ],
                at_end: false,
                window_active: true,
                expected_mark: 8,
                expected_first: Some(9),
            },
            StepCase {
                name: "news while in another window keeps the mark even at the bottom",
                append: vec![Item::Said("Second unread answer.".into())],
                at_end: true,
                window_active: false,
                expected_mark: 8,
                expected_first: Some(9),
            },
            StepCase {
                name: "a turn of the reader's own moves the mark and clears the line even while scrolled up",
                append: vec![Item::User {
                    text: "My next turn".into(),
                    queued: false,
                    files: Vec::new(),
                }],
                at_end: false,
                window_active: false,
                expected_mark: 15,
                expected_first: None,
            },
        ];

        let mut items = history;
        let mut mark = initial_mark;
        for step in steps {
            let seen = items.len();
            items.extend(step.append);
            let (came, _, _) = motion::arrived_drawn(&items, seen, 0, 0);
            mark = mark_after(mark, items.len(), step.at_end, step.window_active, came);
            assert_eq!(mark, step.expected_mark, "{}", step.name);
            assert_eq!(first_unread(&items, mark), step.expected_first, "{}", step.name);
        }
    }

    #[test]
    fn carrier_uses_run_line_when_shut_and_item_row_when_open() {
        let items = vec![
            Item::User {
                text: "Check files".into(),
                queued: false,
                files: Vec::new(),
            },
            Item::Thought("Inspecting".into()),
            sample_tool("src/main.rs"),
            Item::Said("All clean.".into()),
            footer(),
        ];
        let shut_slots = vec![
            Slot::ALONE,
            Slot {
                shown: Shown::Run(2),
                shut: true,
                ..Slot::ALONE
            },
            Slot {
                shown: Shown::Inside(1),
                shut: true,
                ..Slot::ALONE
            },
            Slot::ALONE,
            Slot::ALONE,
        ];
        let open_slots = vec![
            Slot::ALONE,
            Slot {
                shown: Shown::Run(2),
                shut: false,
                ..Slot::ALONE
            },
            Slot {
                shown: Shown::Inside(1),
                shut: false,
                ..Slot::ALONE
            },
            Slot::ALONE,
            Slot::ALONE,
        ];

        let cases: &[(&[Slot], usize, usize, &str)] = &[
            (&shut_slots, 1, 1, "first unread at the head of a shut run is carried by the run head"),
            (&shut_slots, 2, 1, "first unread inside a shut run is carried by run_first"),
            (&open_slots, 1, 1, "first unread at the head of an open run is carried by itself"),
            (&open_slots, 2, 2, "first unread inside an open run is carried by itself"),
            (&shut_slots, 3, 3, "plain Said row outside a run is carried by itself"),
        ];
        for (slots, first, expected, label) in cases {
            assert_eq!(carrier(&items, slots, *first), *expected, "{label}");
        }
    }

    #[test]
    fn unread_chip_count_and_new_line_agree_by_construction() {
        let mut items = vec![
            Item::User {
                text: "Turn 1".into(),
                queued: false,
                files: Vec::new(),
            },
            Item::Said("Answer 1".into()),
            footer(),
        ];
        let mut mark = items.len();
        let mut unread = 0usize;

        // While scrolled up, a Thought and Tool arrive before any Said:
        // unread counts Said only (still 0), while the line already marks the start of the unread run at index 3.
        let seen = items.len();
        items.push(Item::Thought("Planning turn 2".into()));
        items.push(sample_tool("src/lib.rs"));
        let (came, arrived, _) = motion::arrived_drawn(&items, seen, 0, 0);
        let goes = motion::goes_to_end(came, None);
        unread = motion::unread_after(unread, arrived, !goes);
        mark = mark_after(mark, items.len(), false, true, came);
        assert_eq!(unread, 0);
        assert_eq!(first_unread(&items, mark), Some(3));

        // Now two Said items arrive while still scrolled up:
        // unread > 0, and the chip's count equals the number of Said items after `mark`, while `first_unread` still marks index 3.
        let seen = items.len();
        items.push(Item::Said("First unread paragraph.".into()));
        items.push(Item::Said("Second unread paragraph.".into()));
        items.push(footer());
        let (came, arrived, _) = motion::arrived_drawn(&items, seen, 0, 0);
        let goes = motion::goes_to_end(came, None);
        unread = motion::unread_after(unread, arrived, !goes);
        mark = mark_after(mark, items.len(), false, true, came);
        assert!(unread > 0);
        let said_after_mark = items[mark..].iter().filter(|item| matches!(item, Item::Said(_))).count();
        assert_eq!(unread, said_after_mark);
        assert_eq!(first_unread(&items, mark), Some(3));
    }
}
