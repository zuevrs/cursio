use super::*;

// ---- how the rows are set among each other --------------------------------------------------

/// How an item is shown among the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Shown {
    /// As a row of its own.
    #[default]
    Plain,
    /// As the line of the work of a turn (`Explored 4 files, ran 2 commands`), which opens to show what is in it: this many rows, itself the first of
    /// them. When it is open, the row is the line and, under it, what the item is. Never for work that is a lone call (`is_one_call`); a thought with one call after it is one.
    Run(usize),
    /// One of the rows of a run, which is at this place: shut, unless the line of the run was opened.
    Inside(usize),
    /// Not as a row at all: the question that asks to let it is the row of both (see `paired`), or it is a thought that the Thread is set
    /// not to show (`Thoughts::Off`).
    Hidden,
}

/// Whether a Thread has rows for what the agent thought (the switch `Show thinking` of the settings, `Config::show_thoughts`). `Off` sets
/// the conversation as it would be had the agent never thought: a thought has no row and no place in a run of work (it neither begins a run,
/// nor stays at the end of one, nor cuts one in two), and the rows round it are set as they would be with nothing between them. The
/// thought is still an item of the session, so `On` brings every row back as it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Thoughts {
    #[default]
    On,
    Off,
}

impl Thoughts {
    pub(super) fn of(shown: bool) -> Self {
        if shown { Thoughts::On } else { Thoughts::Off }
    }

    /// Whether the item at `at` has no row and is nothing to the rows round it: a thought, where the Thread is set not to show them, and words
    /// or a thought that are only blanks (`is_blank`), whatever it is set to.
    pub(super) fn leaves_out(self, items: &[Item], at: usize) -> bool {
        is_blank_at(items, at) || (self == Thoughts::Off && matches!(items.get(at), Some(Item::Thought(_))))
    }
}

/// Whether words or a thought are only blanks (a newline, spaces, a tab, a no-break space): nothing is drawn of them, which is also what
/// `turn::said_nothing` says of a turn. A model that answers beside each call with a text block of two newlines (DeepSeek through omp or
/// OpenCode, on every step) sends such an item between every two calls.
pub(super) fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// Whether the item at `at` is words or a thought of blanks only. Such an item has no row, takes no room and cuts no run of work, but stays
/// among the items, which the strip, the find, the checkpoints and the empty turn's line count by; the words of the same message that come
/// after it are added to it, and it is a row at once (`ChatLog::apply`, `Event::Said` that is not fresh).
pub(super) fn is_blank_at(items: &[Item], at: usize) -> bool {
    matches!(items.get(at), Some(Item::Said(text) | Item::Thought(text)) if is_blank(text))
}

/// How the work of a turn is set in the rows (the choice `Calls in a Thread`, `Config::thread_calls`).
pub(super) use crate::config::ThreadCalls as Calls;

/// What an item is, for how much room is left above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    User,
    /// What the agent says.
    Voice,
    /// What the agent does or thinks.
    Work,
    /// A plan or a question.
    Card,
    /// How a turn ended.
    End,
    Note,
}

/// How an item is set in the list: the room above it, whether the head of the agent goes above it, and, for the work of a turn, how it
/// is folded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub(super) gap: f32,
    pub(super) head: bool,
    pub(super) shown: Shown,
    /// For the line of a run and the rows in it: whether it is shut unless the user opened it. It is when the turn is over and the
    /// agent said something after the work; while the turn goes on, or when the work is all there is of it, it is open.
    pub(super) shut: bool,
    /// For the line of a run: how long the agent worked, in seconds, when that is a thing to say of the run (the turn is over and
    /// this is the only run of work in it); the line says what the run did, in words, where it is not.
    pub(super) worked: Option<u64>,
    /// The turn the row is of: the row after the message that the user said which began it. The rows of a turn have the pointer in
    /// common.
    pub(super) turn: usize,
    /// Whether the `"New"` line stands above this row (`unread::carrier`).
    pub(super) fresh: bool,
    /// For the end of a turn that failed and was tried again: how it is folded into the line that counts the tries (`chat::Fold`).
    pub(super) fold: chat::Fold,
    /// For an answer: a row with a place of its own comes after it (`row_after_answer`), and that row has a whole step above it (`mark_strips_over`); an answer that the agent went on from to work
    /// has no copy line at all (`work_follows`). The copy line keeps its room in the answer's own row either way (`message_strip`), so the row's height does not depend on this, but its
    /// signature holds it: a row that gains or loses a row after it is measured again.
    /// For the end of a turn (`Item::Footer`) it says that a row with a place of its own comes after it: the line that it draws (the background tasks that
    /// ended, the card of the files, a turn that said nothing) keeps the room of a copy line under it while none does (`footer_row`): the last row of a
    /// finished turn has that one strip's room after it, whatever it is, and gives it up when a row comes.
    pub(super) over: bool,
}

impl Slot {
    /// A row by itself, as when nothing is known of the ones around it.
    pub(super) const ALONE: Slot = Slot { gap: 0.0, head: false, shown: Shown::Plain, shut: false, worked: None, turn: 0, fresh: false, fold: chat::Fold::Plain, over: false };
}

pub(super) fn kind_of(item: &Item) -> Kind {
    match item {
        Item::User { .. } => Kind::User,
        Item::Said(_) => Kind::Voice,
        Item::Thought(_) | Item::Tool(_) => Kind::Work,
        Item::Plan(_) | Item::Ask(_) => Kind::Card,
        // What stands under the end of a turn belongs to it: the turn after it begins as it does after the end.
        Item::Footer { .. } | Item::Checkpoint { .. } | Item::Undone { .. } | Item::Git(_) => Kind::End,
        // The card of the commands that `/help` made is the window's own, as a note is: it has no head of the agent over it.
        Item::Note { .. } | Item::Report { .. } | Item::Failure(_) | Item::Help(_) => Kind::Note,
    }
}

/// Whether the item at `at` is an ask that waits for the user: it has no row, since the card that asks it is docked over the field
/// (see `ask_card`), and the row it will be is the one line that is left of it once it is answered.
pub(super) fn waits(items: &[Item], at: usize) -> bool {
    matches!(items.get(at), Some(Item::Ask(ask)) if ask.answer.is_none())
}

/// Whether the item at `at` is a message that waits for its turn: it has no row in the conversation, since the line over the field is where
/// it is shown (`queued_strip`), once; its row comes when the agent takes it (`Event::Started`), at the end of what has been said.
pub(super) fn parked(items: &[Item], at: usize) -> bool {
    items.get(at).is_some_and(is_parked)
}

pub(super) fn is_parked(item: &Item) -> bool {
    matches!(item, Item::User { queued: true, .. })
}

/// The last item that has a row: where the conversation ends for the eye, since the messages that wait at the end of the items have none.
pub(super) fn last_drawn(slots: &[Slot]) -> Option<usize> {
    slots.iter().rposition(|slot| !matches!(slot.shown, Shown::Hidden))
}

/// How far under an answer's bottom edge the foot of its copy line stands. The line is as tall as a button (`STRIP`) and stands in the answer's own row, in the flow, with its top 5 points up in
/// the answer's last line box, so that its icon, 16 points high in the middle of the line, is a few points under the last words and a lit button's round fill reaches 5 points into that line box and
/// no further. That is the room the line takes under every answer that has one, whether a row follows it or not: the row after it is a step (`STEP`) from this room, as it is from any row, and
/// nothing moves when a row comes (the end of the last turn keeps the same room under its own line, `footer_row`).
pub(super) const STRIP_HANG: f32 = (STEP + STRIP) / 2.0;

/// Whether the end of a turn at `at` has nothing to show: a footer of a turn that went well and changed no file, and a checkpoint that
/// the footer's `Undo All` speaks for. It is the end that `footer_row` and `checkpoint_row` draw as a line of no height. The slots are made from
/// the items alone, with no folder of the Thread, so a RELATIVE path of the agent's own (its home folder as the Thread's folder) is the person's
/// here: the line of such a turn has its room of an ordinary one, which is the one place that `is_agents_own` is asked without a folder.
fn end_is_bare(items: &[Item], history: usize, slots: &[Slot], at: usize) -> bool {
    match &items[at] {
        Item::Footer { how, .. } => {
            (*how == chat::How::Fine || slots[at].fold == chat::Fold::Earlier)
                && !cards::turn_touches_files(items, at, "")
                && cursor::finished_children(items, history, at) == 0
                // The picture of a page that the turn took, whose row is behind a shut line, is shown at the end of the turn (`page_picture`).
                && super::page_picture::of_turn(items, slots, at).is_none()
                // The line that says where a helper's answer went is a line of its own: the answer keeps its room above it.
                && (slots[at].fold == chat::Fold::Earlier || super::helper_intro::delivered_to(items, at).is_none())
        }
        // The checkpoint of a turn that changed no file has no line (`checkpoint_row` draws it with no height), and every turn of a Thread in a
        // git folder ends with one: taking it for a line of its own left every older answer its room, and the overlay was never there.
        Item::Checkpoint { files, .. } => *files == 0 || turn::checkpoint_yields(items, at, ""),
        _ => false,
    }
}

/// Whether a row with a place of its own comes after the end of a turn at `at`: one that is drawn and is no end of no height (the footer of a turn that has nothing to
/// show, the checkpoint of a turn that changed no file: every turn of a Thread in a git folder has one after its footer).
fn row_after_end(items: &[Item], history: usize, slots: &[Slot], at: usize) -> bool {
    (at + 1..items.len()).any(|next| !matches!(slots[next].shown, Shown::Hidden) && !(kind_of(&items[next]) == Kind::End && end_is_bare(items, history, slots, next)))
}

/// The first row with a place of its own after the answer at `at`, past the ends of a turn that have no line (`end_is_bare`); a visible end (a failed turn's line, the card of the
/// files it changed) is such a row. None where nothing follows the answer (the one that is being written, the last one of a turn that is over), or it is no answer. Every row stands a
/// step (14 points) under the one before it, and under an answer that is the room of its copy line, which is in the answer's own row (`STRIP_HANG`): the same whether a row follows or not, so
/// that no row that was there is moved when one comes, and the line is never under or over a row.
fn row_after_answer(items: &[Item], history: usize, slots: &[Slot], at: usize) -> Option<usize> {
    if !matches!(items.get(at), Some(Item::Said(_))) || matches!(slots[at].shown, Shown::Hidden | Shown::Run(_)) {
        return None;
    }
    for next in at + 1..items.len() {
        if matches!(slots[next].shown, Shown::Hidden) {
            continue;
        }
        if kind_of(&items[next]) != Kind::End || !end_is_bare(items, history, slots, next) {
            return Some(next);
        }
    }
    None
}

/// Whether the agent went on to work right after the answer at `at`: the row that follows it (`row_after_answer`) is a row of work. Such an answer is mid-turn and has no copy line at
/// all (`cards::message_strip`): the line is under the answer that ends its turn, where a person looks for it, and the row of work stands a step from the answer as it stands from
/// every row, which is the beat of Cursor's Thread (a sentence and the line after it are as far apart as the line and the sentence after that). The row that comes is new, so nothing
/// that was in sight moves when the line of the last answer so far goes.
pub(super) fn work_follows(items: &[Item], history: usize, slots: &[Slot], at: usize) -> bool {
    row_after_answer(items, history, slots, at).is_some_and(|next| kind_of(&items[next]) == Kind::Work)
}

/// Says in each slot from the last answer before `from` on whether a row follows its answer (`row_after_answer`), and gives that row a whole step above it. Most rows have one anyway;
/// the two that have less are the end of a turn (`gap_above` sets it flush against what it ends) and a note (a `NOTE` from the row it is about), and the copy line of the answer,
/// which is in the answer's row, would have stood against either (the caption `Continued with ...` of a Thread that went on with another agent had the copy icon of the answer above it
/// touching its words). A row under an answer is a step from it, whatever it is. What is before that answer looks no further than it, and has what it had.
pub(super) fn mark_strips_over(items: &[Item], history: usize, slots: &mut [Slot], from: usize) {
    // A blank has no row and is no answer: the answer that its copy line is about is the one before it.
    let first = items[..from.min(items.len())].iter().rposition(|item| matches!(item, Item::Said(text) if !is_blank(text))).unwrap_or(0);
    for at in first..items.len() {
        let after = row_after_answer(items, history, slots, at);
        slots[at].over = after.is_some();
        // A row inside a run (`Shown::Inside`) keeps the tight room of the run.
        if let Some(next) = after.filter(|&next| slots[next].gap < STEP && !matches!(slots[next].shown, Shown::Inside(_))) {
            slots[next].gap = STEP;
        }
        // The line that ends the last turn is the last thing of the Thread, and the strip over the field reaches 4 points over the 24 that the list keeps under its
        // last row: a line of words has no room of its own under it, and the last answer has its copy line. It keeps that room itself, as the answer does, until a row
        // comes after it (the room goes at the moment that the row comes new, as an answer's does: `row_after_answer`).
        if matches!(items[at], Item::Footer { .. }) {
            slots[at].over = row_after_end(items, history, slots, at);
        }
    }
}

/// Whether the item at `at` is of the work of a turn, which is folded into one line: a thought, or a tool (whatever came of it) that no
/// question stands for. What the agent says, plans or asks is not work: it is read, and stays where it is (but for what it said while
/// it worked in a turn that is over, which the fold takes in: see `turn::folded_narration`). A call that is no tool that ran (`activity::is_tool_that_ran`, the rule that `count_tool` counts by
/// too: the reply to a slash command, a call that never ran) is a card of its own: it is not work, so no fold is made of such calls alone, a line that has nothing to say, and none is a
/// row that the words of a fold leave out.
pub(super) fn works_with(items: &[Item], at: usize, pairs: &govern::PermissionPairs) -> bool {
    match items.get(at) {
        Some(Item::Thought(_)) => true,
        Some(Item::Tool(tool)) => crate::activity::is_tool_that_ran(tool) && !pairs.tool_hidden(items, at),
        _ => false,
    }
}

/// Whether the run `first..end` is a LONE call: one tool, and no other row of work with it, nothing taken in from what the agent said either (b2494, his A987a, Cursor 3.30).
/// Such a run is no fold (Cursor's way, `fix7_thread_look`: a line that says `Ran 1 command` over the one row that says it opens to the same row twice): the call stands as a
/// row of the list. A thought with ONE call after it is a group line, `Ran 1 command` with the thought and the call under it, as Cursor draws it, and no more two rows for one
/// (it was a row each); a thought alone stays a row. `has_row` says which of the run's items have a row of their own: what has none (a call that a question stands for, a
/// thought that is not shown) is not counted.
pub(super) fn is_one_call(items: &[Item], first: usize, end: usize, has_row: impl Fn(usize) -> bool) -> bool {
    let mut calls = 0;
    for at in (first..end).filter(|&at| has_row(at)) {
        match items.get(at) {
            Some(Item::Tool(_)) => calls += 1,
            _ => return false,
        }
    }
    calls == 1
}

/// Whether the run `first..end` has less than two rows of work, which is no run to group (`Calls::Grouped`): a thought that stands alone, or a call
/// that does, is the row it is. `has_row` says which of the run's items have a row of their own. A run of two thoughts, of a thought and a call, or
/// of two calls is one line.
pub(super) fn is_one_row(first: usize, end: usize, has_row: impl Fn(usize) -> bool) -> bool {
    (first..end).filter(|&at| has_row(at)).count() < 2
}

/// The room between the things of a turn, Cursor's numbers (measured from Cursor itself): every step is 14 points, round what the user said (it was
/// 16 under it and 24 over the next) and between an answer and the work before it (12). The copy line of an answer is a row of the answer's own (`STRIP_HANG`), and the row after it is a step from
/// it like any other: a row that `gap_above` sets nearer than that (a note, the end of a turn) has a step under an answer (`mark_strips_over`).
pub(super) const STEP: f32 = 14.0;
/// The room round a note, a line of the window's own words: a little less than a step (it was 8).
pub(super) const NOTE: f32 = 6.0;

/// The room above a row: a step, but for what the agent did, which is a tight list (4 between calls: a row of a call is 24 in the list, its box
/// of 26 stands a point out of it on each side, so calls are 28 apart; Cursor's are 26), a note, which is nearer, and the end of a turn, which is close to what it ends
/// (under an answer whose copy line hangs over the step, either has the whole step: `mark_strips_over`). `starts`: it is the first row of the
/// agent's turn.
pub(super) fn gap_above(before: Option<Kind>, kind: Kind, starts: bool) -> f32 {
    match (before, kind) {
        (None, _) => 0.0,
        (_, Kind::User) => STEP,
        _ if starts => STEP,
        (_, Kind::End) => 0.0,
        (_, Kind::Note) | (Some(Kind::Note), _) => NOTE,
        (Some(Kind::Work), Kind::Work) => S1,
        _ => STEP,
    }
}

/// How each item is set: the work of a turn is a run, one line (a thought, tools: whatever the agent did between what it said), the
/// head of the agent where one is wanted (`heads`: the rows from which the agent's first turn has one, because the agent was
/// another before, or the conversation was there before), and the room above each row. A row that has no place of its own (a tool in a
/// shut run, one that a question stands for, a message that waits for its turn) takes none, and does not change what the ones around it
/// are set by.
#[cfg(test)]
pub(super) fn slots(items: &[Item], heads: &[usize]) -> Vec<Slot> {
    let tree = chat_tools::Tree::of(items);
    slots_with_tree(items, heads, &tree)
}

#[cfg(test)]
pub(super) fn slots_with_tree(items: &[Item], heads: &[usize], tree: &chat_tools::Tree) -> Vec<Slot> {
    slots_from(items, heads, tree, 0, &[], None)
}

/// `slots_when` with the thoughts shown, as the rows were set before a Thread could be set not to show them, and with no history that was
/// told again.
#[cfg(test)]
pub(super) fn slots_from(items: &[Item], heads: &[usize], tree: &chat_tools::Tree, from: usize, prev: &[Slot], read_mark: Option<usize>) -> Vec<Slot> {
    slots_when(Thoughts::On, Calls::Every, 0, items, heads, tree, from, prev, read_mark)
}

/// Whether the turn that a place is in is over, as far as what is after it says.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Over {
    /// It goes on, or nothing says that it has ended.
    No,
    /// It was told again from the history of a session that was gone back to (`ChatLog::history`): it is over, and there is no footer to say
    /// how long it took, so nobody here knows.
    Told,
    /// A footer ends it, which says how long it took, in seconds.
    After(u64),
}

impl Over {
    fn is_over(self) -> bool {
        self != Over::No
    }

    /// How long the turn took, when it is known.
    fn secs(self) -> Option<u64> {
        match self {
            Over::After(secs) => Some(secs),
            Over::No | Over::Told => None,
        }
    }
}

/// The seconds that a turn's footer is read as. The engine measures a turn on the wall clock, so in a picture of a scripted run the number was how long the
/// run's own steps took on that machine: `Worked for 5s` on one draw and `9s` on a draw that waited four seconds more (b730). A golden run reads one told
/// time, as its tools do (`Took::how_long`: every tool took as long as `Dur::SLOW`) and its wall clock does (`sessions::wall_now`: it stands at 16:00).
pub(super) fn footer_secs(told: u64) -> u64 {
    #[cfg(feature = "offscreen")]
    {
        footer_secs_by(told, widgets::deterministic_clock())
    }
    #[cfg(not(feature = "offscreen"))]
    {
        told
    }
}

/// `footer_secs` with the kind of run given, so that a test says what a golden run reads without being one. One second is the least that a line
/// of the Thread says (`worked_words` and the footer's line floor a turn at it), so it is also what a turn that took no time says.
#[cfg(any(feature = "offscreen", test))]
pub(super) fn footer_secs_by(told: u64, golden: bool) -> u64 {
    if golden { 1 } else { told }
}

/// What follows a place in the same turn, for each place of `items` (and the end of them), found from the end back in one pass (a look
/// ahead from each run would read the rest of a long turn once for every run in it): whether the agent said something, which is what a
/// turn is for, and whether the turn is over. The first `history` items were told again from a session's history: its turns are over with
/// no footer to say so, each where the next begins and the last at the end of what was told. A turn that is lived here is over at its
/// footer and not before: a message of the user's in the middle of it (a steer) is not its end.
fn what_follows(items: &[Item], history: usize) -> Vec<(bool, Over)> {
    let count = items.len();
    let history = history.min(count);
    let mut after = vec![(false, Over::No); count + 1];
    if history > 0 && history == count {
        after[count] = (false, Over::Told);
    }
    for (at, item) in items.iter().enumerate().rev() {
        let ends_a_told_turn = history > 0 && at <= history && (at == history || matches!(item, Item::User { queued: false, .. }));
        after[at] = match item {
            Item::Footer { secs, .. } => (false, Over::After(footer_secs(*secs))),
            _ if ends_a_told_turn => (false, Over::Told),
            // Words of blanks are nothing said: work that only a blank follows has no answer, and its run stays open.
            Item::Said(text) if !is_blank(text) => (true, after[at + 1].1),
            Item::User { queued: false, .. } => (false, Over::No),
            _ => after[at + 1],
        };
    }
    after
}

/// `slots_hiding` with every call that has a row, as the rows were set before a Thread could leave calls out.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn slots_when(
    thoughts: Thoughts,
    calls: Calls,
    history: usize,
    items: &[Item],
    heads: &[usize],
    tree: &chat_tools::Tree,
    from: usize,
    prev: &[Slot],
    read_mark: Option<usize>,
) -> Vec<Slot> {
    slots_hiding(HideCalls::Nothing, thoughts, calls, history, items, heads, tree, from, prev, read_mark)
}

/// The message that opens the turn that the row `at` is of: the first message of the person in what `chat::run_of` says the turn is, which is the message itself unless the turn has an earlier
/// one (b5053: a message that the person steers into a turn that goes on is a part of it, and a turn is set from the message that opened it, as its permissions are paired with the calls
/// before the steer). `at` itself where the turn has no message of the person before it.
pub(super) fn turn_opening(items: &[Item], history: usize, at: usize) -> usize {
    let Some(run) = chat::run_of(items, history, at) else { return at };
    items[run.start..=at].iter().position(|item| matches!(item, Item::User { queued: false, .. })).map_or(at, |first| run.start + first)
}

/// Recomputes `slots` from `from` onward when earlier turns are unchanged, for a conversation whose thoughts are shown or are not.
/// `from` must be the start of a turn (a non-queued `Item::User` that opens it, `turn_opening`, or `0`), and the first of the tries of its question (`chat::first_try`):
/// the ends of the tries before it are folded by what comes after them, so they are set again with it. `prev` was set with the same
/// `thoughts` and the same `history` (the count of the first items that were told again from a session that was gone back to, whose turns
/// are over though none has a footer: `ChatLog::history`): a Thread that is told otherwise sets all of it again, from `0`.
/// `hide` is the choice `Hide calls` (`hidden_calls::hides_call`): a call that has no row is nothing to the rows round it, as a thought that is not shown is, so it begins no run
/// of work, goes on inside one and does not stay at the end of one; `answers` leaves the thoughts out too, whatever `thoughts` says. `prev` was set with the same `hide`.
/// The window sets its slots with `slots_hiding_talk`, which this is for a Thread that has no spoken call: what the tests that set slots by hand ask.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn slots_hiding(
    hide: HideCalls,
    thoughts: Thoughts,
    calls: Calls,
    history: usize,
    items: &[Item],
    heads: &[usize],
    tree: &chat_tools::Tree,
    from: usize,
    prev: &[Slot],
    read_mark: Option<usize>,
) -> Vec<Slot> {
    slots_hiding_talk(hide, thoughts, calls, history, items, heads, tree, &[], from, prev, read_mark)
}

/// `slots_hiding` for a Thread that has spoken calls: `talk` are the numbers of the items, from the first and in order, that have no row because a line stands for them, the words of a spoken
/// call (`ChatLog::call_talk`). Such an item is nothing to the rest, as a call that is left out is: it takes no room and leaves none, and the rows round it are what they would be had it never
/// been said. `prev` was set with the same `talk`: a Thread whose `talk` changed sets all of it again, from `0`.
#[allow(clippy::too_many_arguments)]
pub(super) fn slots_hiding_talk(
    hide: HideCalls,
    thoughts: Thoughts,
    calls: Calls,
    history: usize,
    items: &[Item],
    heads: &[usize],
    tree: &chat_tools::Tree,
    talk: &[usize],
    from: usize,
    prev: &[Slot],
    read_mark: Option<usize>,
) -> Vec<Slot> {
    let mut slots = prev.to_vec();
    slots_hiding_in_talk(hide, thoughts, calls, history, items, heads, tree, talk, from, &mut slots, read_mark);
    slots
}

/// Whether the slots before `from` can stand as they are when the ones from `from` on are set again: `from` is the start of a turn that no head or earlier try of a question reaches
/// back over, and the slots that were set before cover it (`prev_len` of them).
fn prefix_stays(items: &[Item], history: usize, heads: &[usize], from: usize, prev_len: usize) -> bool {
    from > 0
        && from <= prev_len
        && from <= items.len()
        && matches!(items.get(from), Some(Item::User { queued: false, .. }))
        && turn_opening(items, history, from) == from
        && heads.iter().all(|&h| h <= from)
        && chat::first_try(items, from) == from
}

/// What `slots_hiding_in` found where it set the slots again: the places it did not touch end where `at` begins, `slots` are the ones that stood from there on, and `fresh_before` the
/// places before `from` that were the fresh one (the first unread row's line) before.
pub(super) struct WasFrom {
    pub at: usize,
    pub slots: Vec<Slot>,
    pub fresh_before: Vec<usize>,
}

/// `slots_hiding`, which sets `slots` where they stand: the slots before `from` are not copied, so that a word that streams into the last answer of a Thread costs its turn and not every
/// row that came before it. What stood from the place it began at is given back (`WasFrom`) for the readers that look at what changed.
/// The window sets its slots with `slots_hiding_in_talk`, which this is for a Thread that has no spoken call.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn slots_hiding_in(
    hide: HideCalls,
    thoughts: Thoughts,
    calls: Calls,
    history: usize,
    items: &[Item],
    heads: &[usize],
    tree: &chat_tools::Tree,
    from: usize,
    slots: &mut Vec<Slot>,
    read_mark: Option<usize>,
) -> WasFrom {
    slots_hiding_in_talk(hide, thoughts, calls, history, items, heads, tree, &[], from, slots, read_mark)
}

/// `slots_hiding_in` for a Thread that has spoken calls (`slots_hiding_talk`).
#[allow(clippy::too_many_arguments)]
pub(super) fn slots_hiding_in_talk(
    hide: HideCalls,
    thoughts: Thoughts,
    calls: Calls,
    history: usize,
    items: &[Item],
    heads: &[usize],
    tree: &chat_tools::Tree,
    talk: &[usize],
    from: usize,
    slots: &mut Vec<Slot>,
    read_mark: Option<usize>,
) -> WasFrom {
    let fresh_before = slots[..from.min(slots.len())].iter().enumerate().filter(|(_, slot)| slot.fresh).map(|(at, _)| at).collect();
    let at = if prefix_stays(items, history, heads, from, slots.len()) { from } else { 0 };
    let was = slots.split_off(at);
    let prefix = std::mem::take(slots);
    *slots = slots_over(hide, thoughts, calls, history, items, heads, tree, talk, from, prefix, read_mark);
    WasFrom { at, slots: was, fresh_before }
}

/// The slots of `items`: those from `from` on are set again, and `prev` are the ones before them, which are as they were when `prefix_stays` (otherwise it is all set again).
#[allow(clippy::too_many_arguments)]
fn slots_over(
    hide: HideCalls,
    thoughts: Thoughts,
    calls: Calls,
    history: usize,
    items: &[Item],
    heads: &[usize],
    tree: &chat_tools::Tree,
    talk: &[usize],
    from: usize,
    prev: Vec<Slot>,
    read_mark: Option<usize>,
) -> Vec<Slot> {
    // Grouped: a run of work is one line from its second row on, shut from the first, and nothing that the agent says is taken into one.
    let grouped = calls == Calls::Grouped;
    let count = items.len();
    // `answers` is the thoughts that have no row, as the switch `Show thinking` makes them.
    let thoughts = if hides_thoughts(hide) { Thoughts::Off } else { thoughts };
    // The words of a spoken call that a line stands for have no row: they are never inside a run of work, and no room is kept for them.
    let in_talk = |at: usize| talk.binary_search(&at).is_ok();
    if prefix_stays(items, history, heads, from, prev.len()) {
        let tail_len = count - from;
        let mut shown = vec![Shown::Plain; tail_len];
        let mut shut = vec![false; tail_len];
        let mut worked = vec![None; tail_len];
        let mut turns = vec![0usize; tail_len];
        let mut began = prev[from - 1].turn;
        if matches!(items.get(from - 1), Some(Item::User { queued: false, .. })) {
            began = from;
        }
        for (offset, item) in items[from..].iter().enumerate() {
            let at = from + offset;
            turns[offset] = began;
            if matches!(item, Item::User { queued: false, .. }) {
                began = at + 1;
            }
        }
        let tail = &items[from..];
        // What of the tail was told again is the first of it, and as many of the first items of all as `history` says.
        let tail_history = history.saturating_sub(from);
        let pairs = govern::PermissionPairs::of_told(tail, tail_history);
        // A thought that has no row is nothing to the rest: it begins no run, it is a step inside one (the run goes on over it) and it does not
        // stay at the end of one, so that the run is what it would be with no thought in it. A call that the choice `Hide calls` leaves out is the same.
        let unseen: Vec<bool> = (0..tail_len).map(|offset| hides_call(hide, tail, offset, &pairs)).collect();
        let left_out = |at: usize| thoughts.leaves_out(items, at) || at.checked_sub(from).and_then(|offset| unseen.get(offset)).copied().unwrap_or(false);
        let nested: Vec<bool> = (from..count).map(|at| tree.parent(at).is_some()).collect();
        let narration = if grouped { Vec::new() } else { turn::folded_narration_hiding(hide, thoughts, tail, &pairs, tail_history) };
        let folds = chat::folds(tail);
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut offset = 0;
        while offset < tail_len {
            let at = from + offset;
            if pairs.tool_hidden(tail, offset)
                || pairs.permission_hidden(tail, offset)
                || nested[offset]
                || waits(items, at)
                || parked(items, at)
                || folds[offset] == chat::Fold::Again
                || crate::chat_states::is_ended_item(items, at)
                || left_out(at)
                || in_talk(at)
            {
                shown[offset] = Shown::Hidden;
            }
            let mut end = offset;
            while end < tail_len
                && ((works_with(tail, end, &pairs) && (end > offset || !(nested[end] || left_out(from + end))))
                    || narration.get(end).copied().unwrap_or(false)
                    || (end > offset && (pairs.permission_hidden(tail, end) || is_blank_at(tail, end))))
            {
                if pairs.permission_hidden(tail, end) {
                    shown[end] = Shown::Hidden;
                }
                end += 1;
            }
            // What has no row of its own and was taken in by the run (a thought that is not shown, a permission that was allowed) does not
            // stay at its end: it is passed over again by the next step, which sets it aside.
            let mut run_end = end;
            while run_end > offset + 1 && (left_out(from + run_end - 1) || pairs.permission_hidden(tail, run_end - 1)) {
                run_end -= 1;
            }
            if run_end > offset {
                runs.push((offset, run_end));
            }
            offset = run_end.max(offset + 1);
        }
        let after = what_follows(tail, tail_history);
        let mut in_turn: HashMap<usize, usize> = HashMap::new();
        for &(first, _) in &runs {
            *in_turn.entry(turns[first]).or_default() += 1;
        }
        for &(first, end) in &runs {
            let (said, over) = after[end];
            let alone = in_turn[&turns[first]] == 1;
            let has_row = |at: usize| shown[at - from] != Shown::Hidden && !nested[at - from] && !left_out(at);
            let one_call = if grouped { is_one_row(from + first, from + end, has_row) } else { is_one_call(items, from + first, from + end, has_row) };
            if !one_call {
                shown[first] = Shown::Run(end - first);
            }
            for offset in first + 1..end {
                if shown[offset] != Shown::Hidden && !nested[offset] && !left_out(from + offset) {
                    if !one_call {
                        shown[offset] = Shown::Inside(from + first);
                    }
                } else {
                    shown[offset] = Shown::Hidden;
                }
            }
            if !one_call {
                // `diff-focus` and `detailed` keep the rows of the work as they are at the end of the turn, for they are the ways that leave the diffs and the output in sight.
                shut[first..end].fill(grouped || (!calls.keeps_work_open() && over.is_over() && said));
                worked[first] = over.secs().filter(|_| alone && !grouped);
            }
        }
        // The slots before `from` stand where they are, and the rest are set after them.
        let mut out = prev;
        out.truncate(from);
        out.reserve(count - from);
        let before_in_prefix = items[..from]
            .iter()
            .zip(&out[..from])
            .rev()
            .find_map(|(item, slot)| (!matches!(slot.shown, Shown::Hidden | Shown::Inside(_))).then(|| kind_of(item)));
        // A head takes every start that is wanted from its row or before it: an agent that was never spoken to has no turn to stand over, so its start and the next
        // agent's go to the ONE head over that agent's first turn. What the rows above used up is therefore every start up to the row of the last head there, and
        // not as many starts as there are heads (which left the third start wanted, and a second head over the next turn of the same agent).
        let last_head = out[..from].iter().rposition(|slot| slot.head);
        let mut before = before_in_prefix;
        let mut wanted = heads.iter().copied().filter(|start| last_head.is_none_or(|row| *start > row)).peekable();
        for (offset, (item, shown)) in items[from..].iter().zip(shown).enumerate() {
            let at = from + offset;
            out.push(match shown {
                Shown::Hidden => Slot { shown, turn: turns[offset], ..Slot::ALONE },
                Shown::Inside(_) => Slot { gap: S1, shown, shut: shut[offset], turn: turns[offset], ..Slot::ALONE },
                _ => {
                    let kind = kind_of(item);
                    let starts = matches!(kind, Kind::Voice | Kind::Work | Kind::Card) && matches!(before, None | Some(Kind::User | Kind::End));
                    let mut head = false;
                    while starts && wanted.next_if(|from_h| *from_h <= at).is_some() {
                        head = true;
                    }
                    let gap = gap_above(before, kind, starts);
                    before = Some(kind);
                    Slot { gap, head, shown, shut: shut[offset], worked: worked[offset], turn: turns[offset], fresh: false, fold: folds[offset], over: false }
                }
            });
        }
        for slot in &mut out[..from] {
            slot.fresh = false;
        }
        if let Some(first) = read_mark.and_then(|mark| unread::first_unread(items, mark)) {
            let at = unread::carrier(items, &out, first);
            if let Some(slot) = out.get_mut(at) {
                slot.fresh = true;
            }
        }
        mark_strips_over(items, history, &mut out, from);
        return out;
    }
    let mut shown = vec![Shown::Plain; count];
    let mut shut = vec![false; count];
    let mut worked = vec![None; count];
    // The turn of each row: where what the user said last ends.
    let mut turns = vec![0usize; count];
    let mut began = 0;
    for (at, item) in items.iter().enumerate() {
        turns[at] = began;
        if matches!(item, Item::User { queued: false, .. }) {
            began = at + 1;
        }
    }
    let pairs = govern::PermissionPairs::of_told(items, history);
    let unseen: Vec<bool> = (0..count).map(|at| hides_call(hide, items, at, &pairs)).collect();
    let left_out = |at: usize| thoughts.leaves_out(items, at) || unseen[at];
    // The calls of child agents are inside the call that began the child: they are no rows of the list, and do not begin a run of work
    // (the call is the work; the run goes on over them).
    let nested: Vec<bool> = (0..count).map(|at| tree.parent(at).is_some()).collect();
    // A question that says again the one before it (`Try again`) has no row: its answer goes under the question that was asked first, and the
    // ends of the tries that failed are one line.
    let folds = chat::folds(items);
    // The runs of work: a thought or a tool, and the next, with nothing else between but what the agent said while it worked, in a turn
    // that is over (the fold takes that in: only the answer stays out of it).
    let narration = if grouped { Vec::new() } else { turn::folded_narration_hiding(hide, thoughts, items, &pairs, history) };
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < count {
        if pairs.tool_hidden(items, at)
            || pairs.permission_hidden(items, at)
            || nested[at]
            || waits(items, at)
            || parked(items, at)
            || folds[at] == chat::Fold::Again
            || crate::chat_states::is_ended_item(items, at)
            || left_out(at)
            || in_talk(at)
        {
            shown[at] = Shown::Hidden;
        }
        let mut end = at;
        while (works_with(items, end, &pairs) && (end > at || !(nested[end] || left_out(end))))
            || narration.get(end).copied().unwrap_or(false)
            || (end > at && (pairs.permission_hidden(items, end) || is_blank_at(items, end)))
        {
            if pairs.permission_hidden(items, end) {
                shown[end] = Shown::Hidden;
            }
            end += 1;
        }
        // What has no row of its own and was taken in by the run (a thought that is not shown, a permission that was allowed) does not stay
        // at its end: it is passed over again by the next step, which sets it aside.
        let mut run_end = end;
        while run_end > at + 1 && (left_out(run_end - 1) || pairs.permission_hidden(items, run_end - 1)) {
            run_end -= 1;
        }
        if run_end > at {
            runs.push((at, run_end));
        }
        at = run_end.max(at + 1);
    }
    let after = what_follows(items, history);
    let mut in_turn: HashMap<usize, usize> = HashMap::new();
    for &(first, _) in &runs {
        *in_turn.entry(turns[first]).or_default() += 1;
    }
    for &(first, end) in &runs {
        let (said, over) = after[end];
        let alone = in_turn[&turns[first]] == 1;
        let has_row = |at: usize| shown[at] != Shown::Hidden && !nested[at] && !left_out(at);
        let one_call = if grouped { is_one_row(first, end, has_row) } else { is_one_call(items, first, end, has_row) };
        if !one_call {
            shown[first] = Shown::Run(end - first);
        }
        for at in first + 1..end {
            if shown[at] != Shown::Hidden && !nested[at] && !left_out(at) {
                if !one_call {
                    shown[at] = Shown::Inside(first);
                }
            } else {
                shown[at] = Shown::Hidden;
            }
        }
        if !one_call {
            shut[first..end].fill(grouped || (!calls.keeps_work_open() && over.is_over() && said));
            worked[first] = over.secs().filter(|_| alone && !grouped);
        }
    }
    let mut before: Option<Kind> = None;
    let mut wanted = heads.iter().copied().peekable();
    let mut slots = Vec::with_capacity(count);
    for (at, (item, shown)) in items.iter().zip(shown).enumerate() {
        slots.push(match shown {
            Shown::Hidden => Slot { shown, turn: turns[at], ..Slot::ALONE },
            Shown::Inside(_) => Slot { gap: S1, shown, shut: shut[at], turn: turns[at], ..Slot::ALONE },
            _ => {
                let kind = kind_of(item);
                let starts = matches!(kind, Kind::Voice | Kind::Work | Kind::Card) && matches!(before, None | Some(Kind::User | Kind::End));
                // A head that is wanted from a row is the first turn of the agent from there that begins.
                let mut head = false;
                while starts && wanted.next_if(|from| *from <= at).is_some() {
                    head = true;
                }
                let gap = gap_above(before, kind, starts);
                before = Some(kind);
                Slot { gap, head, shown, shut: shut[at], worked: worked[at], turn: turns[at], fresh: false, fold: folds[at], over: false }
            }
        });
    }
    if let Some(first) = read_mark.and_then(|mark| unread::first_unread(items, mark)) {
        let at = unread::carrier(items, &slots, first);
        if let Some(slot) = slots.get_mut(at) {
            slot.fresh = true;
        }
    }
    mark_strips_over(items, history, &mut slots, 0);
    slots
}

impl ChatView {
    /// What the line of each run says, one entry for a run, for a test or a script to read (the `chat` dump), as the picture has it (b2112, b2499): a run's line says what was done,
    /// shut or open (`run 3: Explored 1 file, ran 3 commands | failed: 4`), and where the Thread groups its calls and the run is over, how long its calls took after the words
    /// (`run 3: Explored 1 file, ran 3 commands · 14s | failed: 4`, b2111). The line itself does not tell the calls that failed (Cursor's way, `fix7_thread_look`:
    /// nothing about a failure is drawn red, counted in the words of a run or said after them, b4866), so the number is here, and only for a run in which a call failed.
    /// The verb is the past one while the batch is open too (`ChatView::run_line`, `settled`): the present verb that the picture shows is not in the dump, which is read for what was done.
    pub fn runs_describe(&self, cx: &App) -> Vec<String> {
        let Some(log) = self.terminal.read(cx).chat() else {
            return Vec::new();
        };
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(at, slot)| {
                let Shown::Run(count) = slot.shown else {
                    return None;
                };
                let (phrase, failed, _, _) = self.run_line(log, at, count, slot.worked, true);
                let words = phrase.plain();
                Some(format!("run {at}: {words}{}", if failed > 0 { format!(" | failed: {failed}") } else { String::new() }))
            })
            .collect()
    }
}
