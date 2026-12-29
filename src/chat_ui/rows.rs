use crate::whole_letters::WholeLetters as _;
use super::*;
use crate::design::{Form, Lit, Shaped};

/// What a tool took, as the window saw it: from when it was seen at work to when it was seen done, less the time that a person took to say yes
/// to it. A tool that was never seen at work (a conversation that was taken up again) has none, and nothing is said of its time.
#[derive(Clone, Copy, Debug)]
pub(super) struct Took {
    /// What tool it was told of, so that a conversation that begins again does not lend its times to the one that follows.
    pub(super) id: u64,
    pub(super) began: Instant,
    pub(super) took: Option<Duration>,
    /// How long the agent waited for the person's yes to this call, of the times that it asked and was answered: the tool was not at work in
    /// them, and a row that said `30s` for a command that ran for one second said what the person's coffee took (b719).
    pub(super) waited: Duration,
    /// Since when the call is asked and not yet answered, while it is.
    pub(super) asking: Option<Instant>,
}

impl Took {
    /// A tool that is seen at work from `began`, and is asked about when `asked`.
    pub(super) fn begun(id: u64, began: Instant, asked: bool) -> Took {
        Took { id, began, took: None, waited: Duration::ZERO, asking: asked.then_some(began) }
    }

    /// How long it was at work by `now`: the time since it began, less the waits for a yes (the one that is going on too).
    pub(super) fn at_work(&self, now: Instant) -> Duration {
        let open = self.asking.map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        now.saturating_duration_since(self.began).saturating_sub(self.waited + open)
    }

    /// How long it has been at work, or was.
    pub(super) fn how_long(&self) -> Duration {
        #[cfg(feature = "offscreen")]
        if widgets::deterministic_clock() {
            // A golden picture is the same every time: every tool in it took as long as `Dur::SLOW`.
            return widgets::Dur::SLOW;
        }
        self.took.unwrap_or_else(|| self.at_work(Instant::now()))
    }
}

/// Takes note of the tools and thoughts that are at work, and of those that stopped being at work since the last look, by their place.
pub(super) fn note_times(took: &mut HashMap<usize, Took>, items: &[Item]) {
    note_times_from(took, items, 0);
}

pub(super) fn note_times_from(took: &mut HashMap<usize, Took>, items: &[Item], from: usize) {
    note_times_at(took, items, from, Instant::now());
}

/// The places of the calls that wait for a person's yes: the ones whose permission is asked and not answered.
fn asked_calls(items: &[Item]) -> Vec<usize> {
    // The agent that is waited for has nothing more to say, so an ask that is open is near the end: a Thread with none is not read through
    // for it twice (the pairing is made only where there is one).
    let open_here = items.iter().rev().take_while(|item| !matches!(item, Item::User { .. })).any(|item| matches!(item, Item::Ask(ask) if ask.answer.is_none()));
    if !open_here {
        return Vec::new();
    }
    // A turn ends at its footer, and a message that was steered into it is a part of it (b5053): the ask that comes after the steer still finds the running call before it. What was told again
    // from a session has no call that runs (`Event::Resumed` settles them), so it is not told apart here.
    let pairs = super::govern::PermissionPairs::of_told(items, 0);
    let open = |ask: usize| matches!(items.get(ask), Some(Item::Ask(ask)) if ask.answer.is_none());
    (0..items.len())
        .filter(|&at| matches!(&items[at], Item::Tool(tool) if tool.state == ToolState::Running) && pairs.ask_for_tool(at).is_some_and(open))
        .collect()
}

/// `note_times_from` at a time that is given, so that a test of the clock need not wait for it.
pub(super) fn note_times_at(took: &mut HashMap<usize, Took>, items: &[Item], from: usize, now: Instant) {
    let count = items.len();
    let start = from.min(count);
    let asked = asked_calls(items);
    // The calls that are seen at work already: a yes that is waited for opens a wait, and the answer to it closes it.
    for (at, seen) in took.iter_mut().filter(|(_, seen)| seen.took.is_none()) {
        match (seen.asking, asked.contains(at)) {
            (None, true) => seen.asking = Some(now),
            (Some(since), false) => {
                seen.waited += now.saturating_duration_since(since);
                seen.asking = None;
            }
            _ => {}
        }
    }
    for (offset, item) in items[start..].iter().enumerate() {
        let at = start + offset;
        let (id, running) = match item {
            Item::Tool(tool) => {
                let mut hasher = DefaultHasher::new();
                tool.id.hash(&mut hasher);
                (hasher.finish(), tool.state == ToolState::Running)
            }
            Item::Thought(_) => {
                let mut hasher = DefaultHasher::new();
                ("thought", at).hash(&mut hasher);
                (hasher.finish(), at + 1 == count)
            }
            _ => continue,
        };
        match took.get_mut(&at).filter(|seen| seen.id == id) {
            Some(seen) => {
                if !running && seen.took.is_none() {
                    seen.took = Some(seen.at_work(now));
                }
            }
            None if running => {
                took.insert(at, Took::begun(id, now, asked.contains(&at)));
            }
            None => {
                took.remove(&at);
            }
        }
    }
}

/// A thought that took less than this is said to have been brief, and not given a time: Cursor's thinking line says `Thought briefly` for under half a second.
pub(super) const BRIEFLY: Duration = Duration::from_millis(500);

/// What the header of a thought row says, as Cursor's thinking line says it: `Thinking` alone while the agent thinks (no seconds that run, no dots, and no title after it: the title
/// that the thought gives itself is what the row says once the thought is over, where Cursor's live branch is the one word), and once the thought is over the title FIRST and how long it took
/// after it, `Mapping the loader 4s` (see `turn::thought_title`). A thought with no title says `Thought 10s`, or `Thought briefly` when it took less than `BRIEFLY`. Under that time a titled
/// thought is its title alone, for the title says what it was, and one whose time is not known is the title, or `Thought`. Nothing else says these words.
pub(super) fn thought_words(thinking: bool, took: Option<Duration>, title: Option<&str>) -> String {
    if thinking {
        return tr!("Thinking").to_string();
    }
    let time = thought_time(took);
    match (title, time, took) {
        (Some(title), Some(time), _) => format!("{title} {time}"),
        (Some(title), None, _) => title.to_string(),
        (None, Some(time), _) => tr_f!("Thought {time}", time = time),
        (None, None, Some(_)) => tr!("Thought briefly").to_string(),
        (None, None, None) => tr!("Thought").to_string(),
    }
}

/// How long a thought took, as the time that its row says: none for one that took less than `BRIEFLY` and for one whose time is not known.
fn thought_time(took: Option<Duration>) -> Option<String> {
    took.filter(|took| *took >= BRIEFLY).map(|took| crate::elapsed::took_secs(took.as_secs().max(1)))
}

/// The words of `thought_words` in the two levels that the row sets them in, as a row of a tool sets its verb and what the verb was done to: what the thought is doing or is
/// called (`Thinking`, `Thought`, or its title) and, after it, what it took (`4s`, `briefly`); a thought at work is the one word and has no second level.
/// They are cut from the words that `thought_words` says, so that the row and the live line can never say two things.
pub(super) fn thought_parts(thinking: bool, took: Option<Duration>, title: Option<&str>) -> (String, Option<String>) {
    let words = thought_words(thinking, took, title);
    // Where the second level begins: after the first word of a thought with no title that is over, and where the time begins in the words of a thought that has both a
    // title and a time, which is their last.
    let from = match (thinking, title, thought_time(took), took) {
        (false, None, Some(_), _) | (false, None, None, Some(_)) => words.find(' ').map(|space| space + 1),
        (false, Some(_), Some(time), _) => words.len().checked_sub(time.len()),
        _ => None,
    };
    match from {
        Some(at) => (words[..at].trim_end().to_string(), Some(words[at..].to_string())),
        None => (words, None),
    }
}

/// What a run of items did, counted: its tools that are not steps of a child agent (`child` says, by the place of an item among all
/// of them, which are; `first` is the place of the first of `items`) and its thoughts. The words of the count are the model's
/// (`activity::fold_phrase`): the rail, the Board and the tabs say what a whole turn did with the same ones.
pub(super) fn run_tally(items: &[Item], first: usize, child: impl Fn(usize) -> bool) -> activity::Tally {
    let mut tally = activity::Tally::default();
    for (at, item) in items.iter().enumerate() {
        match item {
            Item::Tool(_) if child(first + at) => {}
            Item::Tool(tool) => activity::count_tool(&mut tally, tool),
            Item::Thought(_) => tally.note(activity::Verb::Think),
            _ => {}
        }
    }
    tally
}

/// The messages that the agent said in the turn that the footer at `footer` ends, each with its place among the items.
fn turn_said(items: &[Item], footer: usize) -> Vec<(usize, &str)> {
    let end = footer.min(items.len());
    let start = items[..end].iter().rposition(|item| matches!(item, Item::User { .. })).map_or(0, |at| at + 1);
    items[start..end]
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            Item::Said(text) => Some((start + at, text.as_str())),
            _ => None,
        })
        .collect()
}

/// What the agent said in the turn that the footer at `footer` ends, as the Markdown that it wrote: its messages, with a blank line between them,
/// and the place of the last of them (which names the button). Nothing when the turn said nothing. What another agent is sent to read of the turn (`reviewer`) is this form.
pub(super) fn turn_answer(items: &[Item], footer: usize) -> Option<(usize, String)> {
    let said = turn_said(items, footer);
    let last = said.last()?.0;
    Some((last, said.iter().map(|(_, text)| *text).collect::<Vec<_>>().join("\n\n")))
}

/// The place of the last message that the agent said in the turn that the footer at `footer` ends, which names the button that copies the turn's answer. Nothing when the turn said nothing.
pub(super) fn turn_answer_place(items: &[Item], footer: usize) -> Option<usize> {
    turn_said(items, footer).last().map(|(at, _)| *at)
}

/// What Copy at the end of a turn puts on the clipboard: what the agent said in the turn as the window shows it, the words that Copy under each message gives (`chat_msgs::copy_text`), with a
/// blank line between the messages. A message of nothing but blanks has no words and is left out.
pub(super) fn turn_answer_words(items: &[Item], footer: usize) -> String {
    turn_said(items, footer).into_iter().filter(|(_, text)| !text.trim().is_empty()).map(|(_, text)| chat_msgs::plain_of(text)).collect::<Vec<_>>().join("\n\n")
}
// ---- what a row is --------------------------------------------------------------------------

/// What tells a row apart from what it was: when it is different, it is measured again.
pub(super) fn signature(item: &Item) -> u64 {
    let mut hasher = DefaultHasher::new();
    match item {
        Item::User { text, queued, files } => (0u8, text, queued, files).hash(&mut hasher),
        Item::Said(text) => (1u8, text).hash(&mut hasher),
        // The words themselves, as a said row has: a thought that is changed to others of the same length is a row measured again.
        Item::Thought(text) => (2u8, text).hash(&mut hasher),
        Item::Tool(tool) => (
            3u8,
            &tool.title,
            // The row says what the call is for in the place of its command line, and the words come while the call runs: a row of other words is measured again.
            &tool.purpose,
            match tool.state {
                ToolState::Running => 0u8,
                ToolState::Done => 1,
                ToolState::Failed => 2,
                ToolState::Stopped => 3,
            },
            tool.details.len(),
            tool.whole.len(),
        )
            .hash(&mut hasher),
        Item::Plan(steps) => {
            4u8.hash(&mut hasher);
            for step in steps {
                (&step.what, step.status as u8).hash(&mut hasher);
            }
        }
        Item::Ask(ask) => (
            5u8,
            ask.id,
            ask.answer.is_some(),
            ask.details.len(),
            ask.offers.len(),
            ask.title.len(),
            ask.shape.multi,
            ask.shape.notes.len(),
            ask.shape.free.is_some(),
        )
            .hash(&mut hasher),
        Item::Footer { how, words, secs } => (6u8, *how as u8, words, secs).hash(&mut hasher),
        Item::Note { text, bad } => (7u8, text, bad).hash(&mut hasher),
        Item::Checkpoint { turn, files, .. } => (8u8, turn, files).hash(&mut hasher),
        Item::Undone { turn, again, words, around, .. } => (9u8, turn, again, words, around.is_some()).hash(&mut hasher),
        Item::Report { pane, name, state, said, .. } => (10u8, pane, name, *state as u8, said).hash(&mut hasher),
        Item::Failure(failure) => (11u8, &failure.id, failure.revision, &failure.title, &failure.details, failure.kind as u8, failure.error, &failure.actions.iter().map(|action| *action as u8).collect::<Vec<_>>()).hash(&mut hasher),
        Item::Git(row) => (11u8, &**row).hash(&mut hasher),
        Item::Help(card) => (12u8, &**card).hash(&mut hasher),
    }
    hasher.finish()
}

/// What tells each row of the conversation apart from what it was: what it says, and how it is set among the others (a head above
/// it, a fold that it is the line of, the room above it). The end of the turn that can be tried again has a button that no other has,
/// and is measured again when it has not.
#[cfg(test)]
pub(super) fn signatures(log: &chat::ChatLog, slots: &[Slot]) -> Vec<u64> {
    signatures_from(log, slots, 0)
}

/// The same for the items from `from` on, which are the ones that are built into rows (see `ChatView::from`). `slots` is of all the
/// items, so that how a row is set does not depend on how many rows before it are built.
#[cfg(test)]
pub(super) fn signatures_from(log: &chat::ChatLog, slots: &[Slot], from: usize) -> Vec<u64> {
    let tree = chat_tools::Tree::of(&log.items);
    signatures_from_with_tree(log, slots, from, &tree)
}

#[cfg(test)]
std::thread_local! {
    static SIGNATURE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_signature_calls() {
    SIGNATURE_CALLS.with(|c| c.set(0));
}

#[cfg(test)]
pub(crate) fn signature_calls() -> usize {
    SIGNATURE_CALLS.with(|c| c.get())
}

pub(super) fn signature_at(
    log: &chat::ChatLog,
    slots: &[Slot],
    tree: &chat_tools::Tree,
    at: usize,
    item: &Item,
    again: Option<usize>,
    last_plan: Option<usize>,
) -> u64 {
    #[cfg(test)]
    SIGNATURE_CALLS.with(|c| c.set(c.get() + 1));
    let mut hasher = DefaultHasher::new();
    // A thought that has no row says nothing to the list: how long it grows changes no height.
    let unseen = matches!((item, slots.get(at).map(|slot| slot.shown)), (Item::Thought(_), Some(Shown::Hidden)));
    if unseen {
        0u8.hash(&mut hasher);
    } else {
        signature(item).hash(&mut hasher);
    }
    slots.get(at).map(|slot| (slot.head, slot.gap.to_bits(), slot.shown, slot.shut, slot.worked, slot.fresh, slot.fold, slot.over)).hash(&mut hasher);
    // A message that a plugin draws is another row than one that Cursio draws, and is measured again when its tree comes (`message_book`); one that no plugin draws hashes what it always did.
    if let Some(drawn) = super::message_book::marker(log, at, slots.get(at).is_none_or(|slot| matches!(slot.shown, Shown::Plain))) {
        drawn.hash(&mut hasher);
    }
    // A message that was said before the agent was up has the mark that says it waits, a line more in its row, until the agent has it. A row with no mark
    // hashes what it hashed before, so a conversation that has none is signed as it always was.
    if let Item::User { queued: false, .. } = item
        && let Some(mark) = log.early_mark(at)
    {
        mark.hash(&mut hasher);
    }
    // The card of what a turn changed is part of the row that ends the turn.
    if matches!(item, Item::Footer { .. }) {
        turn_counts(&log.items, at, &super::govern::folder_of(&log.cwd)).hash(&mut hasher);
        // So is the picture of a page that the turn took, when the row of its call is behind a shut line; a turn with none hashes what it always did.
        if let Some(address) = super::page_picture::of_turn(&log.items, slots, at) {
            address.hash(&mut hasher);
        }
        cursor::finished_children(&log.items, log.history, at).hash(&mut hasher);
        // The one line of a turn that said nothing (`empty_turn_line`) is part of the row too.
        turn::empty_turn_words(log, at).hash(&mut hasher);
    }
    (again == Some(at)).hash(&mut hasher);
    // The plan of the turn that goes on is open while it has steps to take, and the ones before it, and this one when its turn ends, are shut.
    if matches!(item, Item::Plan(_)) {
        (last_plan == Some(at)).hash(&mut hasher);
    }
    // The two buttons under a plan that was decided (`plan_door`) are a line that the row has or has not: its height is part of the row's.
    if matches!(item, Item::Plan(_) | Item::Ask(_)) {
        (plan_door::door_at(log, at) != plan_door::Door::Shut).hash(&mut hasher);
    }
    // A call that started a child is as tall as what it holds, and as the turn it is of: its row is measured again when they change.
    if let Item::Tool(tool) = item {
        if chat_tools::starts_child(tool) {
            tree.signature(&log.items, at).hash(&mut hasher);
            // The card that rests on its row has what the child was sent to do: a row that was made before that was told is made again when it comes.
            log.assigned.get(&tool.id).map(String::len).hash(&mut hasher);
            // The line of facts is the first line of what a helper's card opens to: a row that was measured open before the facts came is measured again.
            (log.helper_facts(tool, false).is_some(), log.helper_facts(tool, true).is_some()).hash(&mut hasher);
        }
        (tree.state(&log.items, at) as u8).hash(&mut hasher);
    }
    hasher.finish()
}

pub(super) fn signatures_from_with_tree(log: &chat::ChatLog, slots: &[Slot], from: usize, tree: &chat_tools::Tree) -> Vec<u64> {
    let again = log.retry().map(|retry| retry.row);
    let last_plan = log.plan_at_work();
    log.items
        .iter()
        .enumerate()
        .skip(from)
        .map(|(at, item)| signature_at(log, slots, tree, at, item, again, last_plan))
        .collect()
}

/// The signatures of the rows as they were before a look, as far as the look needs them: how many there were, and the rows themselves from the place that was made again on. The rows before
/// that place were not touched, so they are not held twice: a word of an answer that is written in a Thread of thousands of turns copies nothing of the turns before.
pub(super) struct WasSigns {
    /// The rows before this place are still the first of the list.
    shared: usize,
    /// The rows that stood from `shared` on.
    tail: Vec<u64>,
}

impl WasSigns {
    /// All the rows that stood were made again.
    pub(super) fn whole(old: Vec<u64>) -> Self {
        Self { shared: 0, tail: old }
    }

    pub(super) fn len(&self) -> usize {
        self.shared + self.tail.len()
    }

    /// How many of the first rows are the same in `now` as they were.
    pub(super) fn kept(&self, now: &[u64]) -> usize {
        let shared = self.shared.min(now.len());
        shared + self.tail.iter().zip(now.iter().skip(self.shared)).take_while(|(then, now)| then == now).count()
    }
}

/// Makes the signatures again from the first of the last turn (`turn_cut`) on, in the list that is there (`sigs`, the rows from `from`): the rows before the cut are as they were and stay where they
/// are. What stood from the cut on is given back, for the look to tell what came and what went. Where the cut is not in the list, all of it is made again.
pub(super) fn signatures_updated(
    log: &chat::ChatLog,
    slots: &[Slot],
    from: usize,
    tree: &chat_tools::Tree,
    turn_cut: usize,
    sigs: &mut Vec<u64>,
    last_plan: Option<usize>,
) -> WasSigns {
    let keep = turn_cut.saturating_sub(from);
    if keep == 0 || sigs.len() <= keep {
        let whole = signatures_from_with_tree(log, slots, from, tree);
        return WasSigns::whole(std::mem::replace(sigs, whole));
    }
    let again = log.retry().map(|retry| retry.row);
    let tail = sigs.split_off(keep);
    sigs.reserve(log.items.len().saturating_sub(turn_cut));
    for (offset, item) in log.items[turn_cut..].iter().enumerate() {
        let at = turn_cut + offset;
        sigs.push(signature_at(log, slots, tree, at, item, again, last_plan));
    }
    WasSigns { shared: keep, tail }
}

/// What a queued message says in its line: the first line of its words, or how many files it carries when it has no words.
pub(super) fn queued_summary(text: &str, files: usize) -> String {
    if !text.trim().is_empty() {
        text.lines().next().unwrap_or_default().trim().to_string()
    } else {
        tr_n!(files, "{n} attached file", "{n} attached files")
    }
}

/// What the line of a queued message says of the files that go along with its words: the message had them in its card of the conversation,
/// which it has no more while it waits. A message of files alone says how many in its summary.
pub(super) fn queued_files(text: &str, files: usize) -> Option<String> {
    (files > 0 && !text.trim().is_empty()).then(|| tr_n!(files, "{n} file", "{n} files"))
}

/// How many of the last rows are messages that wait for their turn: only those can be taken back.
pub(super) fn waiting_at_end(log: &chat::ChatLog) -> usize {
    log.items.iter().rev().take_while(|item| matches!(item, Item::User { queued: true, .. })).count()
}

/// What the menu beside the copy of a message offers: the words, or the Markdown.
/// Centres `inner` in the conversation column (`max_w(px(column_cap()))`), so that the rows of the list and the composer below them share one width.
pub(super) fn in_column(inner: Div) -> Div {
    div().w_full().flex().justify_center().child(inner.w_full().max_w(px(column_cap())).min_w_0())
}

/// The first row of a long conversation while its earlier rows are not built: how many there are, the way to the next of them and,
/// when they are not too many to be all drawn at once, the way to all of them.
pub(super) fn earlier_row(earlier: Option<chat_msgs::Earlier>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let Some(earlier) = earlier else { return div().into_any_element() };
    let fill = mix(theme.chip, theme.text, 0.07);
    let pill = |id: &'static str, words: String, all: bool| {
        let view = view.clone();
        named(
            div()
                .id(id)
                .h(px(PILL))
                .px(px(S3))
                .flex_none()
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .bg(fill)
                .cursor_pointer()
                .map(|pill| crate::controls::fade_fill(pill, theme.pill_hover))
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .child(SharedString::from(words))
                .on_click(move |_: &ClickEvent, _, cx| {
                    view.update(cx, |this, cx| this.show_earlier(all, cx)).ok();
                }),
            move || id.to_string(),
        )
    };
    in_column(
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(S2))
            .pb(px(S3))
            // Also known by how many rows are left out, which is what a script reads to see that the window moved.
            .child(named(pill("chat-earlier", earlier.words(), false), move || format!("chat-earlier-of-{}", earlier.hidden)))
            .when(earlier.all, |this| this.child(pill("chat-earlier-all", tr!("Show all").to_string(), true))),
    )
    .into_any_element()
}

/// What is written of how a conversation ended is a mark and some words. The mark of a failure is the vivid red of a mark (`Theme::failed_mark`), as the check of what went well is a vivid green.
pub(super) fn ended(how: How, theme: Theme) -> (&'static str, gpui_kit::Hsla) {
    match how {
        How::Fine => (assets::CHECK, theme.ok),
        // look-allow: the footer of a turn that was stopped says which mark it is for, and `stop_mark` draws it
        How::Stopped => (assets::SQUARE, theme.warn),
        How::Failed => (assets::ALERT, theme.failed_mark()),
    }
}

/// The head of an agent's turn, once for the turn: its face and its name. It is known by the place of the row it stands over and by the
/// name it says (`chat-head-4-claude-code`), which is what a script and a test read to tell whose turn it heads.
pub(super) fn head_row(ix: usize, who: &str, theme: Theme) -> AnyElement {
    let name = if who.is_empty() { tr!("Agent") } else { who };
    let known = crate::probe::slug(name, || "agent".to_string());
    head_of(who, theme, false, move || format!("chat-head-{ix}-{known}"))
}

/// How the sender of a prompt that another agent sent is called: as its pane is (`lead`), or `pane 2` where the pane has no name.
pub(super) fn sender_name(sender: &crate::control::Sender<'_>) -> String {
    sender.called()
}

/// The head of a prompt that another agent sent (`control::tagged`, read back by `control::untagged`), over the card of its words: the sender's face and its
/// name, made as the head of an agent's turn is, so that the Thread of a helper says whose prompt it is reading and a person's own message has none. The
/// sender is named as its pane is (`lead`), or `pane 2` where the pane has no name; the head says no more than the mark does (it does not say that the sender
/// is a Manager, which the mark does not say). It stands at the right, over the card, as the card itself does. A script knows it as `chat-sender-4-lead`.
/// While the sender's pane is still in the window the head is a button that opens it (`Open lead`, `ChatEvent::FamilyOpen`, the door that every other name
/// of a helper or a lead is); a pane that is gone leaves the words alone, as a head has always been.
pub(super) fn sender_head(ix: usize, sender: &crate::control::Sender<'_>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let who = sender_name(sender);
    let known = crate::probe::slug(&who, || "agent".to_string());
    let probe = format!("chat-sender-{ix}-{known}");
    let pane = sender.pane;
    if !view.read_with(cx, |this, cx| this.pane_is_there(pane, cx)).unwrap_or(false) {
        return named(head_div(&who, theme, true), move || probe).into_any_element();
    }
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&probe, cx)).unwrap_or_else(|_| cx.focus_handle());
    let asked = view.clone();
    let button = head_div(&who, theme, true)
        .id(("chat-sender", ix))
        .cursor_pointer()
        // The name keeps its quiet ink; what shows that it can be pressed is the line under it while the pointer is on the head.
        .hover(|style| style.underline())
        .tooltip(widgets::tip_of(tr_f!("Open {who}", who = who), None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            asked.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane))).ok();
        });
    let shown = probe.clone();
    named(crate::controls::key_stop(button, &handle, probe, &theme), move || shown.clone()).into_any_element()
}

/// The face that a name has: the agent's own mark where the name says which agent it is, its initials where it does not.
pub(super) fn face_of(who: &str) -> widgets::Face {
    match crate::mark::auto_logo(who) {
        Some(logo) => widgets::Face::Logo(logo),
        None => widgets::Face::Initials(crate::rail::monogram(who)),
    }
}

/// A face and a name on one line, the head of whoever speaks over the rows under it: at the left over an agent's turn, at the right (`right`) over the
/// card of a prompt that another agent sent.
fn head_of(who: &str, theme: Theme, right: bool, probe_name: impl FnOnce() -> String) -> AnyElement {
    named(head_div(who, theme, right), probe_name).into_any_element()
}

/// The line of a head, before it is given a name for a script or a press: the face, and the name beside it.
fn head_div(who: &str, theme: Theme, right: bool) -> Div {
    let name = if who.is_empty() { tr!("Agent") } else { who };
    div()
        .w_full()
        .h(px(20.0))
        .flex()
        .items_center()
        .when(right, |this| this.justify_end())
        .gap(px(S2))
        .child(widgets::disc(16.0, crate::mark::auto_rgb(who), face_of(who), None, theme))
        .child(div().text_size(px(THREAD_SMALL)).font_weight(crate::theme::medium()).text_color(dim(theme)).child(SharedString::from(name.to_string())))
}

/// Whether the item at `at` is a call that is only half told: one of the agent's own (no child's), still going, with nothing after it but notes of the window's own. Such a call is the end
/// of what the agent has said, and the link that was telling the rest of it is down (`ChatView::half_told_while_down`).
pub(super) fn half_told_at(items: &[Item], at: usize) -> bool {
    matches!(items.get(at), Some(Item::Tool(tool)) if tool.state == ToolState::Running && tool.parent.is_none())
        && items[at + 1..].iter().all(|item| matches!(item, Item::Note { .. }))
}

impl ChatView {
    /// Whether the row of the item at `ix` is a call that is only half told while the link to the session is down or being mended (`Reconnecting` and `Disconnected` are what the field says
    /// then): it is not drawn, so that the Thread does not show a call that goes on beside the words that say that nothing is going on.
    pub(super) fn half_told_while_down(&self, ix: usize, cx: &App) -> bool {
        let term = self.terminal.read(cx);
        term.link_is_said() && term.chat().is_some_and(|log| half_told_at(&log.items, ix))
    }
}

/// One thing of the conversation, as a row of the list: in the column, with the room above it that its place asks for and, where it
/// begins a turn of the agent that has one, the head of the turn (see `slots`).
pub(super) fn row(item: &Item, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, window: &mut Window, cx: &mut App) -> AnyElement {
    let slot = view.read_with(cx, |this, _| this.slots.get(ix).copied()).ok().flatten().unwrap_or(Slot::ALONE);
    // Whether the work that this row is of, or the line of, is shown, and the move that its opening or shutting is in: the line and the
    // rows under it are one disclosure, and move as one.
    let shown_run = |first: usize, cx: &App| {
        view.read_with(cx, |this, _| {
            let open = this.run_open(first, slot.shut);
            (open, this.looked(&format!("fold-{first}"), open, widgets::Tempo::OPEN))
        })
        .unwrap_or((!slot.shut, None))
    };
    let (run_is_open, moving) = match slot.shown {
        Shown::Run(_) => shown_run(ix, cx),
        Shown::Inside(first) => shown_run(first, cx),
        // What the agent says while a turn goes on is read where it stands. If the turn ends and the fold takes the words in, the run that
        // they begin was open a moment ago with them in it, so they are looked at as the first row of such a run: it then shuts in the one
        // move that every run shuts in, and the words do not leave in one frame (`turn::folded_narration`; `looked` does nothing where
        // motion is not wanted).
        Shown::Plain if matches!(item, Item::Said(_)) => {
            view.read_with(cx, |this, cx| {
                if this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some()) {
                    this.looked(&format!("fold-{ix}"), true, widgets::Tempo::OPEN);
                }
            })
            .ok();
            (false, None)
        }
        _ => (false, None),
    };
    // The line over a run is not there while the row that it would be over stands alone (a call, a thought that is open of itself, the words that the turn is still saying): it comes when a second
    // thing joins the run, and over the words that the fold takes in when the turn ends. It comes by growing from nothing as the rows under it shut or stand, and not at its whole height in the
    // frame in which it comes, which put the first row down by the height of the line and the rows under it after it (a jump of 25 to 38 points that the ease of the shut then took back). A line
    // that was there before, and a window that does not move, have it whole (`looked` says no move then).
    let line_arrives = match slot.shown {
        // The line comes by growing where the row under it stands or goes by a move of its own (`run_is_open`, `moving`). A call that is the line's first and goes at once, as it does where the run is
        // one shut line from its second row on (`Calls::Grouped`), leaves no row to grow with it, and the line that grew from nothing took the row's height from 38 points to 14 and back (a dip of 24
        // that the rows over it went down by and up again): there the line takes the place of the row, whole, in the frame in which the second call comes.
        Shown::Run(count) if !turn::is_bare(count, run_is_open, slot.shut, slot.worked) => {
            view.read_with(cx, |this, _| this.looked(&format!("line-{ix}"), true, widgets::Tempo::OPEN)).ok().flatten().filter(|_| run_is_open || moving.is_some())
        }
        Shown::Run(_) | Shown::Plain => {
            if matches!(item, Item::Said(_) | Item::Thought(_) | Item::Tool(_)) {
                view.read_with(cx, |this, _| this.looked(&format!("line-{ix}"), false, widgets::Tempo::OPEN)).ok();
            }
            None
        }
        _ => None,
    };
    // Among the rows of a run that is shut, and where a question stands for the tool, there is no row (but for the time that the run takes
    // to shut).
    let hidden = match slot.shown {
        Shown::Hidden => true,
        Shown::Inside(_) => !run_is_open && moving.is_none(),
        _ => false,
    };
    // A message that waits for its turn is the line over the field and no row of the conversation, whatever the slot says of it; an
    // end-of-agent note belongs to the bottom band.
    let ended_note = matches!(item, Item::Note { text, bad: true } if crate::chat_states::is_ended_note(text));
    // A call that is only half told at the end of the Thread has no row while the link is down: the words that say the link is mended stand alone, and the call is drawn again
    // when the link is back and the agent tells it whole (Cursor does the same: the half of a call that was cut off is not shown).
    let half_told = view.read_with(cx, |this, cx| this.half_told_while_down(ix, cx)).unwrap_or(false);
    if hidden || is_parked(item) || ended_note || half_told {
        if matches!(item, Item::Said(_)) {
            forget_named(&format!("chat-said-{ix}"));
            forget_named(&format!("msg-row-{ix}"));
        }
        // A message that a line stands for (the words of a spoken call, `call_fold.rs`) has no row either, and leaves no name behind for a script to press.
        if matches!((item, slot.shown), (Item::User { .. }, Shown::Hidden)) {
            for name in ["msg-row", "msg-box", "msg-card", "msg-fold"] {
                crate::probe::forget_exact(&format!("{name}-{ix}"));
            }
        }
        // A thought that has no row (the Thread is set not to show them) leaves no name behind for a script to press.
        if matches!((item, slot.shown), (Item::Thought(_), Shown::Hidden)) {
            for name in ["chat-thought", "chat-thought-chevron", "chat-thought-body", "chat-thought-line"] {
                forget_named(&format!("{name}-{ix}"));
            }
        }
        return div().into_any_element();
    }
    let open_run = matches!(slot.shown, Shown::Run(_)) && run_is_open;
    // What can be done with a message is its buttons, which fade in while the pointer is over the message (its whole column: `pointer_here` tells it) or
    // the keyboard is among them: in the corner of what the user said, and in a row under the agent's answer.
    let own = |cx: &mut App| -> AnyElement {
        let element = match item {
            Item::User { text, files, .. } => {
                // The first message of a Thread that went on in its own pane with another agent is a small card, not a box of the person's words.
                let carried = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| carried::facts_of(&log.items, ix))).ok().flatten();
                match carried {
                    Some(facts) => carried::card(&facts, text, ix, theme, view, cx),
                    None => {
                        let row = user_row(text, files, ix, item, theme, view, cx);
                        // A message that was said before the agent was up has the quiet mark under its words, until the agent has it.
                        let mark = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| log.early_mark(ix))).ok().flatten();
                        match mark {
                            Some(mark) => super::held::with_mark(row, mark, ix, theme),
                            None => row,
                        }
                    }
                }
            }
            Item::Said(text) => {
                // What the agent is saying now, as the last thing of a turn that goes on, may end in a block that is not closed: it is shown as written.
                let writing = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() && ix + 1 == log.items.len())).unwrap_or(false);
                said_row(text, ix, writing, theme, mono, view, cx)
            }
            Item::Thought(text) => thought_row(text, ix, theme, view, cx),
            Item::Tool(tool) => tool_row(tool, ix, ix, theme, mono, view, cx),
            Item::Plan(steps) => plan_row(steps, ix, theme, view, cx),
            Item::Ask(ask) => ask_dock::row(ask, ix, theme, view, cx),
            Item::Footer { how, words, secs } => footer_row(ix, *how, words, super::list_slots::footer_secs(*secs), slot.fold, theme, mono, view, cx),
            Item::Note { text, bad } => notes::row(ix, text, *bad, theme, view, window, cx),
            Item::Report { pane, name, state, said, .. } => notes::report_row(ix, *pane, name, *state, said, theme, view, window, cx),
            Item::Failure(failure) => notes::failure_row(ix, failure, theme, mono, view, cx),
            Item::Checkpoint { turn, scope, root, files } => {
                // The line at the end of a turn that changed files has the way back (`Undo All`, through this very checkpoint): a second
                // line with another one would say it twice, so this one has no height (the item is still there for the line to use).
                let (yields, beside) = view
                    .read_with(cx, |this, cx| {
                        this.terminal.read(cx).chat().map_or((false, None), |log| {
                            let folder = super::govern::folder_of(&log.cwd);
                            let yields = turn::checkpoint_yields(&log.items, ix, &folder);
                            // A line that puts back files that the card does not list says how many, beside the card (`checkpoint_beside`).
                            (yields, if yields { None } else { turn::checkpoint_beside(&log.items, ix, &folder) })
                        })
                    })
                    .unwrap_or((false, None));
                // A line with no height says nothing to a reader either.
                if yields {
                    return div().w_full().h(px(0.0)).into_any_element();
                }
                undo::checkpoint_row(ix, crate::chat_checkpoint::Turn { root: root.into(), scope: scope.clone(), n: *turn }, *files, beside, theme, view, cx)
            }
            Item::Undone { words, .. } => undo::undone_row(words, theme),
            Item::Git(row) => git_turn_card::draw(ix, row, theme, mono, view, cx),
            Item::Help(card) => help_card::draw(ix, card, theme, mono, view, cx),
        };
        // What a screen reader reads of the row is its name (`screen_reader`); where none reads, this is the element as it was.
        super::screen_reader::voiced(element, item, ix, view, window, cx)
    };
    // Where motion is wanted, a row that has just come fades in.
    let arrival = view.read_with(cx, |this, _| this.arrival(ix)).ok().flatten();
    // The line of a run is the row of its first thing; when the run is open, the thing itself is under the line, `STEP` below it and not set in (b2486, Cursor's
    // group: the words of its rows begin where the words of the line do, and the rows of the group are `S1` apart).
    let body: AnyElement = match slot.shown {
        // A run of one that is open of itself (a turn that goes on, no line of how long it took) is its row and nothing over it: a line
        // that says what the row says would say it twice (a thought that is being thought would be `Thought` over `Thinking`). A run of
        // one CALL is no run at all (`list_slots::is_one_call`): it comes here as a plain row.
        Shown::Run(count) if turn::is_bare(count, open_run, slot.shut, slot.worked) => own(cx),
        Shown::Run(count) => {
            let line = fold_row(ix, count, open_run, moving, slot.worked, theme, view, cx);
            let line = match line_arrives {
                Some(arriving) => reveal_whole(line, ("chat-fold-line", ix), Some(arriving), widgets::Tempo::OPEN),
                None => line,
            };
            let inner = if open_run || moving.is_some() {
                // The room over the first row is the top of what opens, so that it grows with the row as the run opens and goes with it as it shuts; and the room at its left is the
                // inset that every row under the line has (`RUN_INSET`).
                Some(reveal_whole(div().relative().w_full().pt(px(super::list_slots::STEP)).pl(px(RUN_INSET)).child(own(cx)), ("chat-open", ix), moving, widgets::Tempo::OPEN))
            } else {
                if matches!(item, Item::Said(_)) {
                    forget_named(&format!("chat-said-{ix}"));
                    forget_named(&format!("msg-row-{ix}"));
                }
                None
            };
            div().w_full().flex().flex_col().child(line).children(inner).into_any_element()
        }
        _ => own(cx),
    };
    // The head is the one of the agent that said the turn, which is not the agent the Thread is with now where it went on with another.
    let head = slot.head.then(|| {
        let who = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| log.author_of(ix).to_string())).ok().flatten().unwrap_or_default();
        head_row(ix, &who, theme)
    });
    // The words that a fold has taken in have no buttons on the line of the fold.
    let strip = if matches!(item, Item::Said(_)) && !matches!(slot.shown, Shown::Run(_)) { message_strip(ix, item, theme, view, cx) } else { None };
    // The clear layer that tells the Thread whether the pointer is on this message, for the buttons that fade in with it (`cards::Pointed`): the row of buttons under an answer and the
    // corner of what the user said.
    let pointer = (strip.is_some() || matches!(item, Item::User { .. })).then(|| pointer_here(ix, view));
    // The cards of the reviews that other agents made of the turn this answer ends stand under its buttons (`reviewer::card`).
    let reviews = if matches!(item, Item::Said(_)) && !matches!(slot.shown, Shown::Run(_)) { super::reviewer::review_cards(ix, theme, view, cx) } else { Vec::new() };
    let top_gap = if slot.fresh { 0.0 } else { slot.gap };
    // A row that says what Command-F looks for is lit (see `find_light`), and so is the message that a search of the words took the Thread to.
    let lit = view.read_with(cx, |this, _| this.find.row_hit(ix).or_else(|| this.hit_light(ix))).ok().flatten().map(|hit| find_light(hit, top_gap, ix, theme));
    // A message that this window saw come (`when`) is one that may begin a new day: an answer in its plain place, and what the user said. Its time
    // is not drawn over its top edge (`build126`, t5): the buttons under an answer and the corner of his box say it, once.
    let stamped = (matches!(item, Item::Said(_)) && matches!(slot.shown, Shown::Plain)) || matches!(item, Item::User { queued: false, .. });
    // The words of every row begin at the text edge, `TEXT_IN` in from the column's edge, where the words of his box and of the field begin; his own box
    // (and the card of a Thread that went on with another agent) is the one thing that stands at the column's edge, and is no row of words.
    let text_in = if matches!(item, Item::User { .. }) { 0.0 } else { user_box::TEXT_IN };
    // The rows under the line of an opened run stand `RUN_INSET` in from its words (the first of them is set in where it is drawn, under the line).
    let inset = if matches!(slot.shown, Shown::Inside(_)) { RUN_INSET } else { 0.0 };
    let outer = in_column(
        div()
            .relative()
            .pt(px(top_gap))
            .flex()
            .flex_col()
            .gap(px(S2))
            .pl(px(text_in + inset))
            .children(pointer)
            .children(head)
            .child(body)
            .children(strip)
            .children(reviews)
            .children(lit),
    );
    // What the agent ends a turn with, what it asks, and what the user said come up from a little below as they clear (see `motion::arrive`;
    // a message that the agent took from the queue comes up from the line over the field as that line goes). Every other row comes whole, in the
    // frame in which it comes (`rises` says which rise): a thought, an answer, a plan, a call, the line of a run, a note. The end of the list
    // gets there by the glide (`glide`), and the words of an answer are paced by `reveal`.
    let come = if rises(item) { motion::arrive(outer, arrival) } else { outer.into_any_element() };
    // The line of a run is as it is when the run opens: it is the rows under it that come, each as the line of the run opens or shuts them.
    let row = match slot.shown {
        Shown::Inside(_) => reveal_whole(come, ("chat-fold-row", ix), moving, widgets::Tempo::OPEN),
        _ => come,
    };
    // The first message of a new day has the quiet line of that day over it (`when::with_day_line`), over the New line where it has one.
    let day = if stamped { view.read_with(cx, |this, cx| this.day_words_of(ix, cx)).ok().flatten() } else { None };
    // No row of a run is set in (b2486), so neither of the lines over a row is: they stand across the column.
    when::with_day_line(with_new_line(row, slot.fresh, slot.gap, theme), ix, day, slot.gap, theme)
}

/// How far the rows of an opened line of work stand in from the words of the line: 3 points, which is what Cursor's panel has (its `Collapsible` sets the panel `margin-inline-start` 3),
/// so that the rows read as under the line and not as a part of it.
pub(super) const RUN_INSET: f32 = 3.0;

/// How high the `"New"` divider line is above the first unread item.
pub(super) const NEW_LINE_ROW: f32 = 28.0;

/// How much of the accent the rule of the New line has: the word is the accent whole, and its rule a little over a third of it, so that
/// the line is found and what follows it is not pushed away (Cursor's: the rule is the weakest part of it).
pub(super) const NEW_RULE: f32 = 0.35;

/// What the New line is drawn in: the word (the accent, where it can be read on the pane, else the plain text) and its rule (the accent at
/// `NEW_RULE`). One place, so that a test says what the colours are.
pub(super) fn new_line_inks(theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    // accent: transient — the cue that something new came while the reader was above it, the colour of the pill that says `1 new`
    let ink = theme.accent;
    (legible(ink, theme), ink.opacity(NEW_RULE))
}

/// The `"New"` line above the first unread item (or the fold of its shut run), as Cursor draws it: 28 points high, the word `"New"` in the
/// middle of a rule that runs to both edges of the column, the word in the accent and the rule in the same at `NEW_RULE` of its
/// strength, with no motion. It stands only while something came that is not in sight, so the accent is spent for that moment alone.
pub(super) fn new_line_row(theme: Theme) -> AnyElement {
    let (word, rule) = new_line_inks(theme);
    let rule = move || div().flex_1().min_w_0().h(px(1.0)).bg(rule);
    named(
        div()
            .w_full()
            .h(px(NEW_LINE_ROW))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(rule())
            .child(named(
                div().flex_none().text_size(px(THREAD_META)).font_weight(crate::theme::medium()).line_height(relative(1.0)).text_color(word).child(tr!("New")),
                || "chat-new-line-word".to_string(),
            ))
            .child(rule()),
        || "chat-new-line".to_string(),
    )
    .into_any_element()
}

pub(super) fn with_new_line(row: AnyElement, fresh: bool, gap: f32, theme: Theme) -> AnyElement {
    if !fresh {
        return row;
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .pt(px(gap))
        .child(in_column(div().w_full().child(new_line_row(theme))))
        .child(row)
        .into_any_element()
}

/// What lights the row of an item that says the words that Command-F looks for: a faint wash of the accent on each, and on the one that is
/// looked at a ring of it a pixel wide. It lies over the row and takes no room, so that no row changes its height for it (the list has
/// measured them), and it takes no click. `top` is the room above the row, which is not part of it.
pub(super) fn find_light(hit: find::Hit, top: f32, ix: usize, theme: Theme) -> AnyElement {
    find_light_as(hit, top, theme, move || format!("chat-find-hit-{ix}"))
}

/// The same light for a line that is no row of the list (a step of the plan's card over the field): the ring of the one that is looked at is known by the name that `ring` makes.
pub(super) fn find_light_as(hit: find::Hit, top: f32, theme: Theme, ring: impl FnOnce() -> String) -> AnyElement {
    let current = hit == find::Hit::Current;
    let light = find_light_div(current, top, theme);
    if current { named(light, ring) } else { light }.into_any_element()
}

#[inline(never)]
fn find_light_div(current: bool, top: f32, theme: Theme) -> Div {
    let light = div()
        .absolute()
        .top(px(top))
        .bottom_0()
        .left(px(-S2))
        .right(px(-S2))
        .shaped(Form::Card)
        // accent: transient — the hit that find is on and the tint of the other hits
        .bg(theme.accent.opacity(if current { 0.10 } else { 0.05 }));
    if current {
        // accent: transient — the edge of the hit that find is on
        light.border_1().border_color(theme.accent.opacity(0.8))
    } else {
        light
    }
}

/// How long a row that came, or rows that were opened, are told to move in: twice what the longest of their moves takes
/// (`Dur::NORMAL`), so that it is over when the row is looked at as an ordinary one.
pub(super) const ARRIVED: Duration = widgets::Dur::SLOWER;

/// Notes the rows that came with the last look at the conversation (those after the `before` that were there), for them to fade in,
/// with what each was when it came; and forgets those that came longer ago than `ARRIVED`. A row that is scrolled back to later, or
/// is set otherwise as the agent goes on writing it, is not one that came: it does not fade again.
pub(super) fn note_arrivals(arrived: &mut HashMap<usize, (u64, Instant)>, before: usize, sigs: &[u64], now: Instant) {
    arrived.retain(|_, (_, at)| now.saturating_duration_since(*at) < ARRIVED);
    for (at, sig) in sigs.iter().enumerate().skip(before) {
        arrived.insert(at, (*sig, now));
    }
}

/// Notes the rows of messages that waited for their turn and were taken by the agent: they had no row (see `parked`) at the last look, and
/// have one now (`was` are the slots as they were, `slots` as they are). Each comes as a row that came, in its place among the rows that
/// are built, which begin at `from` (`sigs` are of those), as the line of it in the queue goes.
/// Built for the tests alone: the list calls `note_taken_from`.
#[cfg(test)]
pub(super) fn note_taken(arrived: &mut HashMap<usize, (u64, Instant)>, items: &[Item], was: &[Slot], slots: &[Slot], from: usize, sigs: &[u64], now: Instant) {
    note_taken_from(arrived, items, was, 0, slots, from, sigs, now)
}

/// `note_taken`, where `was` are the slots as they were from the place `was_at` on: the ones before it were not set again, and are as they are.
#[allow(clippy::too_many_arguments)]
pub(super) fn note_taken_from(
    arrived: &mut HashMap<usize, (u64, Instant)>,
    items: &[Item],
    was: &[Slot],
    was_at: usize,
    slots: &[Slot],
    from: usize,
    sigs: &[u64],
    now: Instant,
) {
    for (offset, (old, new)) in was.iter().zip(slots.iter().skip(was_at)).enumerate().skip(from.saturating_sub(was_at)) {
        let at = was_at + offset;
        let taken = matches!(old.shown, Shown::Hidden) && !matches!(new.shown, Shown::Hidden) && matches!(items.get(at), Some(Item::User { queued: false, .. }));
        if let Some(sig) = sigs.get(at - from).filter(|_| taken) {
            arrived.insert(at - from, (*sig, now));
        }
    }
}

/// What tells one fade from another that is in the same place: the place of the row, and what it was (or how many were opened) when
/// the fade began. The library keeps an animation for as long as its id is that of what is painted.
pub(super) fn fade_key(place: usize, was: u64) -> usize {
    let mut hasher = DefaultHasher::new();
    (place, was).hash(&mut hasher);
    hasher.finish() as usize
}

/// Whether the row of `item` comes up from a little below as it clears (`motion::arrive`): what the agent ends a turn with, what it asks and what
/// the user said. Every other row comes whole, in the frame in which it comes.
pub(super) fn rises(item: &Item) -> bool {
    matches!(item, Item::Footer { .. } | Item::Ask(_) | Item::User { .. })
}

/// The copy and the time at the end of a turn, clear until the pointer is on the line that holds them, and in the line's own room all the while, so that nothing moves when
/// they show (his A933g: under the last answer of a turn that did not end well they were drawn all the time). They come in over `COME` (100 ms) and go out over the same, as the buttons
/// under an answer do (`cards::pointed_fade`), where the hover of a group lit them in one frame and put them out in one; with motion off they are there or not in the frame that the
/// pointer comes or goes. `on` is whether the pointer is on the line, as the Thread holds it (`ChatView::strip_hover`, at the place of the line's own row, which the layer that
/// `footer_row` puts over the line tells: `cards::pointer_here`).
pub(super) fn pointed_with_the_line(actions: Div, ix: usize, on: bool) -> PointedLine {
    PointedLine { ix, on, actions: actions.id(("chat-footer-actions", ix)) }
}

/// What `pointed_with_the_line` gives: the fade is asked for when the line is drawn, where the window is (`cards::pointed_fade` keeps its own state from one frame to the next).
#[derive(IntoElement)]
pub(super) struct PointedLine {
    ix: usize,
    on: bool,
    actions: gpui_kit::Stateful<Div>,
}

impl gpui_kit::RenderOnce for PointedLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        super::cards::pointed_fade(("chat-footer-fade", self.ix).into(), self.on, self.actions, window, cx)
    }
}

/// What the closing line of a turn says in words, for Find: how long a turn that was stopped ran and what stopped it (`Stopped after 3m 12s`), and why a turn that failed did (the sentence of its line, how long
/// it ran, and what the program said behind the line's `more`). A turn that ended well has no words: what it draws is the answer's own buttons.
pub(super) fn footer_find_words(how: How, words: &str, secs: u64) -> String {
    match how {
        How::Fine => String::new(),
        How::Stopped => chat_states::stopped_line_words_after(words, secs),
        How::Failed => {
            let plain = chat_states::plain_error_for(words, None, None, crate::limits::now());
            let sentence = match chat_states::after_words(secs) {
                Some(after) => format!("{} {after}", plain.line),
                None => plain.line,
            };
            if plain.details.is_empty() { sentence } else { format!("{sentence}\n{}", plain.details) }
        }
    }
}

/// The end of a turn, as a quiet line under the answer: how it ended when it did not end well, with the way to try again, then the way to
/// copy what the agent said in the turn and the time it was said (`clock_words`: the day too, when it is not today's). Those two show when the pointer is on the line, on the
/// last answer too (his A933g: they stood there all the time). A turn that ended well and is not to be tried again has neither: the buttons under its
/// last answer have the copy and the time (`message_strip`), and a second pair here would only say it twice. What is left of it is the
/// card of what it changed, or a row with no height when it changed nothing. Over the card stands the last picture that the turn took of a page, when its
/// call is behind a shut line (`page_picture`). A script knows the row as `chat-footer-N`.
///
/// The end of a turn that failed and was tried again has no error of its own: the last of them is one line that says how many tries failed
/// (`Failed 2 times`, `chat-error-count-N`), and the newest try, under it, has its error in full (`fold`: see `chat::Fold`). What each of
/// those turns changed is still the card above its line.
#[allow(clippy::too_many_arguments)]
pub(super) fn footer_row(ix: usize, how: How, words: &str, secs: u64, fold: chat::Fold, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (icon, color) = ended(how, theme);
    // Only the end of the last turn can be tried again, and only when it did not end well.
    let (again, answer, stamp, edits, finished, carded, expanded, kept) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat();
            let stamp = this
                .stamps
                .get(&ix)
                .copied()
                .or_else(|| log.and_then(|log| log.told_time(ix)))
                .map(|at| clock_words(at, when::wall(), &crate::sessions::utc_offset));
            let edits = log.map(|log| super::cards::turn_edits_kept(&log.items, ix, &super::govern::folder_of(&log.cwd))).unwrap_or_default();
            let finished = log.map_or(0, |log| cursor::finished_children(&log.items, log.history, ix));
            let expanded = this.is_open(&format!("err-{ix}"), false);
            let again = log.and_then(|log| log.retry()).is_some_and(|retry| retry.row == ix);
            // The newest failed turn has its way out in a card over the field (`ChatView::error_card`), which also carries what the program said, until its cross puts it away.
            // A view that draws no foot (the card of a side) has no card, and the way out stays on the line (`line_ways`).
            let carded = again && this.draws_foot.get() && !this.error_dismissed.as_ref().is_some_and(|(row, said)| *row == ix && said == words);
            // The end of the last turn has the room of a copy line under it, where the last answer has one (`mark_strips_over`).
            let kept = this.slots.get(ix).is_some_and(|slot| !slot.over);
            (again, log.and_then(|log| turn_answer_place(&log.items, ix)), stamp, edits, finished, carded, expanded, kept)
        })
        .unwrap_or_default();
    // What the turn changed is a card above the line, when it changed files; and what its background tasks came to is a line of words. The card is a plate of the column: it stands
    // `OUTDENT` out of the words, from the column's edge to its edge, as the box of his message and the field do, with its own words at the words' edge.
    let card = (!edits.is_empty()).then(|| div().ml(px(-user_box::OUTDENT)).child(edits_card(ix, &edits, theme, mono, view, cx)).into_any_element());
    let tasks = cursor::finished_words(finished).map(|words| cursor::finished_line(ix, words, theme));
    // The last picture that the turn took of a page stands first, under the answer, where the row of its call is behind a shut line (`page_picture`); a line that the person opened shows the
    // row of the call with its picture, and the end of the turn does not show it again.
    let page = view
        .read_with(cx, |this, cx| {
            this.terminal.read(cx).chat().and_then(|log| super::page_picture::of_turn_now(&log.items, &this.slots, ix, |first, shut| this.run_open(first, shut)).map(str::to_string))
        })
        .ok()
        .flatten()
        .map(|address| super::page_picture::row(ix, &address, theme, view));
    // Files that it changed which its plan does not speak of are a banner over the card, on the last turn only (see `govern`).
    let drift = if edits.is_empty() {
        None
    } else {
        view.read_with(cx, |this, cx| this.strays_of(ix, cx)).ok().flatten().and_then(|strays| govern::drift_banner(ix, &strays, theme, mono, view))
    };
    if (how == How::Fine && !again) || fold == chat::Fold::Earlier {
        // A turn that ended well and said nothing at all has the one quiet line that says so, the only thing under the person's message that tells it
        // ended (b820): without it a turn that the agent left empty and a turn that was lost look alike.
        let nothing = (how == How::Fine && fold != chat::Fold::Earlier)
            .then(|| view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| turn::empty_turn_words(log, ix))).ok().flatten())
            .flatten()
            .map(|words| empty_turn_line(ix, words, theme));
        // The answer of a helper ends with where it went (`Delivered to Claude Code`), where the prompt that asked for it was an agent's.
        let delivered = (how == How::Fine && fold != chat::Fold::Earlier)
            .then(|| view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| helper_intro::delivered_to(&log.items, ix))).ok().flatten())
            .flatten()
            .map(|name| helper_intro::delivered_line(ix, &name, stamp.as_deref(), theme));
        let row = if page.is_none() && card.is_none() && tasks.is_none() && drift.is_none() && nothing.is_none() && delivered.is_none() {
            div().w_full().h(px(0.0))
        } else {
            div().w_full().flex().flex_col().gap(px(S2)).pb(px(if kept { STRIP_HANG } else { 0.0 })).children(page).children(drift).children(card).children(tasks).children(nothing).children(delivered)
        };
        return named(row, move || format!("chat-footer-{ix}")).into_any_element();
    }
    let group: SharedString = format!("footer-{ix}").into();
    let actions = div()
        .flex()
        .items_center()
        .gap(px(S1))
        .when_some(answer, |this, at| {
            // The words are made when the button is pressed and not at every frame that draws the line: what the turn said is read as the window shows it, which is a pass over its Markdown.
            let door = view.clone();
            let copy = Clipboard::new(("copy-said", at))
                .value_fn(move |_, cx| {
                    let words = door.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| turn_answer_words(&log.items, ix))).ok().flatten();
                    SharedString::from(words.unwrap_or_default())
                })
                .tooltip(tr!("Copy the answer"));
            this.child(named(div().child(copy), move || format!("chat-copy-{at}")))
        })
        .when_some(stamp, |this, stamp| this.child(div().px(px(S1)).text_color(theme.text_faint).child(SharedString::from(stamp))));
    // The buttons and the time keep their place and are only faint until the pointer comes, under the last answer as under an older one (his A933g: the last answer's were
    // drawn): their room is the line's own, no taller, and it is kept so that the list does not jump as the pointer goes over it (t6 of build126: a reserve that stops a jump,
    // left on purpose). They fade in with the pointer on the line, as the buttons under an answer do (`PointedLine`).
    let on = view.read_with(cx, |this, _| this.strip_hover == Some(ix)).unwrap_or(false);
    let actions = pointed_with_the_line(actions, ix, on).into_any_element();
    let line = if let (How::Failed, chat::Fold::Failures(times)) = (how, fold) {
        // The tries that failed before the one under it: one line, and what the newest of them said is its own line below.
        named(
            div()
                .group(group)
                .w_full()
                .min_h(px(24.0))
                .flex()
                .items_center()
                .gap(px(S2))
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .child(glyph(icon, 12.0, color))
                .child(div().min_w_0().child(SharedString::from(chat_states::words::failed_times(times))))
                .child(actions),
            move || format!("chat-error-count-{ix}"),
        )
        .into_any_element()
    } else if how == How::Failed {
        let ways = again.then(|| line_ways(ix, words, theme, view, cx)).flatten();
        div().group(group).child(turn_error_line(ix, words, secs, again, carded, ways, expanded, actions, theme, mono, view, cx)).into_any_element()
    } else if how == How::Stopped {
        // The end of a turn says how long the turn ran (b2035): `Stopped after 3m 12s`.
        let stop_words = chat_states::stopped_line_words_after(words, secs);
        // After his own Stop the last line offers `Continue` beside `Try again` (b2045): the agent goes on from where it stopped. At rest the line is the mark and its words, so the
        // two buttons keep their room and are seen where the pointer is on the line and where the keyboard is among them, as the buttons of an older answer are (his A933g, A942).
        let ways = again.then(|| {
            let among = view.read_with(cx, |this, cx| this.group_handle(&format!("chat-stopped-ways-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
            let ways = div()
                .id(("chat-stopped-ways", ix))
                .track_focus(&among)
                .opacity(0.0)
                .group_hover(group.clone(), |style| style.opacity(1.0))
                .in_focus(|style| style.opacity(1.0))
                .flex()
                .items_center()
                .gap(px(S2))
                .child(retry_button(theme, view, cx))
                .child(continue_button(theme, view, cx));
            // Known as `chat-retry-ways-N`, which a frame forgets with `chat-retry` when the line is no longer the last (`ChatView::draw`).
            named(ways, move || format!("chat-retry-ways-{ix}"))
        });
        named(
            div()
                .w_full()
                .min_h(px(24.0))
                .group(group)
                .flex()
                // A pane that has no room for the words, the ways and the time on one line gives the ways and the time a line of their own under the words, at the right, whole:
                // they are never cut at the pane's edge (a 340-point Thread had them past it).
                .flex_wrap()
                .items_center()
                .gap_x(px(S2))
                .gap_y(px(S1))
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                // The mark is in the box that the mark of every line of the turn's end has (12), its square centred in it, so that it stands where the words over it do.
                .child(div().flex_none().w(px(12.0)).h(px(12.0)).flex().items_center().justify_center().child(crate::controls::stop_mark(color).flex_none()))
                // The words are one line and are never cut: the buttons that come with the pointer keep their room at rest and had it from the words ("Stopped" over "after 1s"
                // with most of the column free). What is left of the line is the ways' and the time's, at its right edge.
                .child(div().flex_none().whitespace_nowrap().child(SharedString::from(stop_words)))
                .child(div().ml_auto().flex().items_center().gap(px(S2)).children(ways).child(actions)),
            move || format!("chat-stopped-line-{ix}"),
        )
        .into_any_element()
    } else {
        div()
            .w_full()
            .min_h(px(24.0))
            .group(group)
            .flex()
            .items_center()
            .gap(px(S2))
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .when(how != How::Fine, |this| {
                this.child(glyph(icon, 12.0, color)).child(div().min_w_0().child(SharedString::from(format!("{words} \u{b7} {}", crate::elapsed::took_secs(secs.max(1))))))
            })
            .when(again, |this| this.child(retry_button(theme, view, cx)))
            .child(actions)
            .into_any_element()
    };
    // A clear layer over the line tells the Thread whether the pointer is on it (`cards::pointer_here`), where the hover of the line's group did: the copy and the time fade with it.
    let line = div().relative().w_full().flex().flex_col().child(pointer_here(ix, view)).child(line);
    named(div().w_full().flex().flex_col().gap(px(S2)).children(page).children(drift).children(card).children(tasks).child(line), move || format!("chat-footer-{ix}")).into_any_element()
}

/// The one quiet line of a turn that the agent ended with nothing said (`turn::said_nothing`): the agent's name and what did not happen, in the small
/// grey words of the other lines that end a turn. It is a line of the footer's row, and so no row of the list that Find and the selection read, as the
/// other quiet lines of a footer are not (Find reads the closing line of a failed or a stopped turn: `footer_find_words`). A script knows it as `chat-empty-turn-N`.
fn empty_turn_line(ix: usize, words: String, theme: Theme) -> AnyElement {
    named(
        div().w_full().min_h(px(24.0)).flex().items_center().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(words)),
        move || format!("chat-empty-turn-{ix}"),
    )
    .into_any_element()
}

/// How long the agent worked, as the line of its work says it: `Worked for 6m 34s`.
pub(super) fn worked_words(secs: u64) -> String {
    tr_f!("Worked for {}", crate::elapsed::took_secs(secs.max(1)))
}

/// What the buttons of a message say of the moment `at` it was said, by the 24-hour clock of the person: the time of day, `14:53`, when that moment is of
/// today, and when it is of an earlier day the day before it: `Yesterday, 14:53` for the day before today (the word that the line between two days has for it), and
/// `Nov 8, 14:53` for an older one (the year after the day when it is not this year's, `Nov 8, 2025, 14:53`: the words of `when::date_words`, which that line says its
/// date in), so that an answer of last week and one of today do not look alike.
/// A moment that is not yet (a clock that is behind) has its clock alone. `now` is the wall clock of the window (`when::wall`, never read here, so that
/// a test says what day it is) and `offset_of` says how far ahead of UTC the clock stands at a moment, asked at `at` for its clock and its day and at
/// `now` for today, so that the day is the person's own and a night in which the clock was set back is two days.
pub(super) fn clock_words(at: SystemTime, now: SystemTime, offset_of: &dyn Fn(SystemTime) -> i64) -> String {
    let local = when::local_secs(at, offset_of);
    let into_day = local.rem_euclid(crate::zone::DAY);
    let clock = format!("{:02}:{:02}", into_day / 3600, into_day % 3600 / 60);
    let (day, today) = (local.div_euclid(crate::zone::DAY), when::day_of(now, offset_of));
    match today - day {
        // Today, or a moment that is not yet: the clock alone.
        ..=0 => clock,
        1 => format!("{}, {clock}", tr!("Yesterday")),
        _ => format!("{}, {clock}", when::date_words(day, today)),
    }
}

/// The steps of the window's one ladder of times (`elapsed::span`), in seconds, which `ago_next` reads to say when the label under an answer changes.
const AGO_MINUTE: u64 = 60;
const AGO_HOUR: u64 = 60 * AGO_MINUTE;
const AGO_DAY: u64 = 24 * AGO_HOUR;
const AGO_WEEK: u64 = 7 * AGO_DAY;
const AGO_TWO_WEEKS: u64 = 2 * AGO_WEEK;
const AGO_MONTH: u64 = 30 * AGO_DAY;
const AGO_TWO_MONTHS: u64 = 2 * AGO_MONTH;
const AGO_YEAR: u64 = 365 * AGO_DAY;

/// How long ago an answer was said, as the strip under it says it: the window's one spelling of a time (`elapsed::ago`: `just now` under a minute, `5m ago`, `3h ago`, `yesterday`, `3d ago`,
/// `3w ago`, `4mo ago`, `1y ago`, so that the same moment reads the same here as in the Sessions panel and the search) with a capital first letter, since the strip is set as a sentence is, as
/// Cursor's label is. `secs` is how many seconds went by since; a moment that is not yet (a clock that is behind) is `Just now` too.
pub(super) fn ago_words(secs: u64) -> String {
    let words = crate::elapsed::ago(secs);
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// How many seconds after the moment the answer was said the words of `ago_words` next change, for the wake that draws them again then (nothing else draws a frame at that moment: a window
/// that is at rest does not move). Always after `secs`.
pub(super) fn ago_next(secs: u64) -> u64 {
    // The words are the same until the next whole unit that they count in, or until the ladder changes its unit where that comes first: the weeks end where the months begin and the months
    // where the years do, which are not whole weeks and whole months from the start.
    let unit = match secs {
        0..AGO_HOUR => AGO_MINUTE,
        AGO_HOUR..AGO_DAY => AGO_HOUR,
        AGO_DAY..AGO_TWO_WEEKS => AGO_DAY,
        AGO_TWO_WEEKS..AGO_TWO_MONTHS => AGO_WEEK,
        AGO_TWO_MONTHS..AGO_YEAR => AGO_MONTH,
        _ => AGO_YEAR,
    };
    let after = (secs / unit).saturating_add(1).saturating_mul(unit);
    [AGO_TWO_MONTHS, AGO_YEAR].into_iter().find(|step| *step > secs).map_or(after, |step| after.min(step))
}

/// What the user said, across the column from its left edge to its right one, as a card with the box's fill (`user_box::ground`, one solid colour) and NO edge (his A930b:
/// build306 took the whole box off and he said that the card stays, with its fill and without the line round it; the box that edits and the files changed
/// keep theirs, and the pinned prompt has none now either, `cursor::pinned_card`): his words stand `user_box::TEXT_IN` in from that edge, which is the text edge of every row, left-aligned, in the prose's ink, with what went along above
/// them. The row keeps the room that the box's padding gave (`msg-box-N` is that row), so that no height moved. The pointer on a message that can be edited fills the card
/// with `user_box::card_pointed` (the wash over the fill, solid), and a press opens the box that edits it (`edit_row`, which is a card). A message of pictures alone has no
/// card. A message that waits for its turn is the line over the field until the agent takes it (see `parked`). The buttons of the message are in the corner at the bottom
/// right, over the end of the last line of the words, which keep no room for them: the box is its words and its padding, and the corner has a ground of its own (`cards::Backing`); what is asked about taking the message back is under it. Words of more than three and a half lines
/// are cut (`user_box::Cut`), and the cut ends on the card's fill either way: where the pane has a colour of its own the half line fades into the fill and a press opens the
/// message (`msg-fold-N` is the message); where the pane lets the desktop through (every plain look and the glass) the cut is at the whole third line and `Show more` stands
/// under it in the card (`msg-fold-N` is that button, which opens the message in its place and says `Show less` then). Open, in either look, the words are as tall as they are up
/// to `user_box::OPEN_MOST` and scroll their own lines past it (`open_box`, `msg-open-N`: the wheel is the box's first, its soft edges are `msg-open-fade-N-above` and `-below`),
/// and `Show less` stands in the foot under them.
#[allow(clippy::too_many_arguments)]
/// The words of a message that pictures stand in, as the box of the message holds them: each piece of words is his words as the others are (selected by itself), and a picture that its label
/// names stands between the pieces, where it was put. Pictures that follow one another stand in one row. The room that a break in the words leaves at the picture is the picture's: the blank
/// lines at the edges of a piece that touches one are let go of.
fn words_with_pictures(ix: usize, pieces: &[crate::inline_media::Piece<'_>], thumb: &dyn Fn(usize) -> AnyElement, theme: Theme, view: &WeakEntity<ChatView>, cx: &mut App) -> AnyElement {
    use crate::inline_media::Piece;
    let gap = px(media_row::GAP);
    let mut column = div().w_full().flex().flex_col().gap(gap);
    let mut row: Vec<AnyElement> = Vec::new();
    let mut piece_no = 0;
    let flush = |column: Div, row: &mut Vec<AnyElement>| {
        if row.is_empty() { column } else { column.child(div().flex().flex_row().flex_wrap().gap(gap).children(std::mem::take(row))) }
    };
    for (at, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::File(file) => row.push(thumb(*file)),
            Piece::Words(words) => {
                column = flush(column, &mut row);
                let after_picture = at > 0 && matches!(pieces[at - 1], Piece::File(_));
                let before_picture = matches!(pieces.get(at + 1), Some(Piece::File(_)));
                let words = if after_picture { words.trim_start() } else { words };
                let words = if before_picture { words.trim_end() } else { words };
                if words.trim().is_empty() {
                    continue;
                }
                let held = view.read_with(cx, |this, _| this.his_selected_in(ix, piece_no)).ok().flatten();
                column = column.child(selection::HisWords::new(ix, SharedString::from(words.to_string()), held, theme.term.selection, view.clone()).in_piece(piece_no));
                piece_no += 1;
            }
        }
    }
    flush(column, &mut row).into_any_element()
}

pub(super) fn user_row(text: &str, files: &[String], ix: usize, item: &Item, theme: Theme, view: &WeakEntity<ChatView>, cx: &mut App) -> AnyElement {
    // A prompt that another agent sent carries its mark in front of its words (`control::tagged`): the head says who sent it, and the card has the words.
    let sender = crate::control::untagged(text);
    let text = sender.as_ref().map_or(crate::control::request_words(text), |sender| sender.words);
    // Open for editing, the box is the one that edits (`edit_row`): in the message's own place and width.
    let editing = view
        .read_with(cx, |this, cx| {
            this.editing.as_ref().filter(|edit| edit.ix == ix).map(|edit| (edit.field.clone(), edit.files.clone(), edit.keyed, this.edit_has_words(cx)))
        })
        .ok()
        .flatten();
    if let Some(editing) = editing {
        // The chip of the model in its row of controls is the field's own, made by the Thread, which keeps what its menu needs (`ChatView::edit_model_chip`).
        let model = view.update(cx, |this, cx| this.edit_model_chip(cx)).ok().flatten();
        return edit_row(ix, item, editing, model, theme, view, cx);
    }
    // The first prompt of a helper's Thread, which another agent sent: the line that says whose helper it is, and the brief as a card of the Thread's one card.
    if let Some(sender) = sender.as_ref()
        && files.is_empty()
        && view.read_with(cx, |this, cx| this.terminal.read(cx).chat().is_some_and(|log| helper_intro::opens(&log.items, ix))).unwrap_or(false)
    {
        return helper_intro::opening(ix, sender, text, theme, view, cx);
    }
    let facts = strip_facts(ix, item, view, cx).filter(|facts| !facts.actions.is_empty());
    let can_edit = facts.as_ref().is_some_and(|facts| facts.can_edit);
    let questions = facts.as_ref().and_then(|facts| revert_questions(ix, facts.confirm.clone(), facts.asking.clone(), facts.then, facts.back_note, theme, view));
    let corner = facts.as_ref().map(|facts| message_corner(ix, facts, questions.is_some(), theme, view, cx));
    // Files alone have no card to hold the corner: it is under their cards, at the right.
    let has_words = !text.trim().is_empty();
    // Words of more than `user_box::TOO_LONG` characters are not laid out (b3260): the card says so in one line, is not cut, and is not edited (`edit_box::editable`, which `can_edit` is).
    let too_long = has_words && user_box::too_long(text);
    let (in_card, under) = if has_words { (corner, None) } else { (None, corner) };
    let cut = has_words && !too_long && user_box::user_fold(text);
    let shut = cut && !view.read_with(cx, |this, _| this.is_open(&user_box::key(ix), false)).unwrap_or(false);
    let open = cut && !shut;
    // The card has the box's fill, one solid colour, and no edge: the words stand on it. The pointer on a message that can be edited fills it with the tone that the one wash
    // of the window makes of that fill (`card_pointed`, which replaces the fill and does not lie on it): the one sign that a press edits it. How a cut message ends depends
    // on the pane (`user_box::cut_of`), and both ways end on this fill.
    let ground = user_box::ground(&theme);
    let wash = user_box::card_pointed(&theme);
    let how_cut = user_box::cut_of(&theme);
    // The foot (`Show more` or `Show less` and the corner in a row under the words) is how a cut message stands where the pane lets the desktop through, and how every open one does: the
    // words of an open message are a box that scrolls (`open_box`), and the corner cannot stand at the end of the last line of words that scroll under it.
    let foot = cut && (how_cut == user_box::Cut::Foot || open);
    let (fade_from, fade_to) = user_box::fade(&theme);
    let (lit_from, lit_to) = user_box::fade_lit(&theme);
    let card_group = SharedString::from(format!("msg-card-{ix}"));
    // What went along: the pictures are ONE row of small squares at the top of the box, above its words (and in a box of their own where there are
    // no words); the other files are cards above the box, at the same edge.
    let paths: Vec<&str> = files.iter().map(String::as_str).collect();
    let called = pasted_names(&paths, &pasted_dir());
    let pastes = paste_chip::names(&paths);
    let stand = media_row::places(files.iter().map(|path| media_row::look_of(path, false)));
    // Each of the two rows of files holds the files that have room in it, in the order that they went along in, and ends in `More N` where it has not room for all: the chip opens the
    // complete list of the message (`attach_row`). Only the files that stand in a row are built.
    let (pictures_room, cards_room) = view
        .read_with(cx, |this, _| (this.attach_room(attach_row::Kind::SentPictures), this.attach_room(attach_row::Kind::SentCards)))
        .unwrap_or((attach_row::guess_of(attach_row::Kind::SentPictures, COLUMN), attach_row::guess_of(attach_row::Kind::SentCards, COLUMN)));
    let more_of = |kind: attach_row::Kind, hidden: usize, cx: &mut App| {
        let strip = attach_row::Strip { kind, ix };
        let stop = view.read_with(cx, |this, cx| this.stop_handle(&strip.chip_name(), cx)).unwrap_or_else(|_| cx.focus_handle());
        attach_row::more_chip(strip, hidden, stop, theme, view)
    };
    // The pictures that the words place stand in them, each where its label is (`inline_media`); the row of thumbnails over the words holds the others.
    let inline = if has_words && !too_long { media_row::inline_pieces(text, files) } else { None };
    let placed_here: Vec<usize> = inline.iter().flatten().filter_map(|piece| if let crate::inline_media::Piece::File(at) = piece { Some(*at) } else { None }).collect();
    let loose: Vec<usize> = stand.thumbs.iter().copied().filter(|at| !placed_here.contains(at)).collect();
    // One thumbnail of a message that was sent: what the person sent has the menu of a picture at the right button and the viewer at a double click.
    let sent_thumb = |at: usize| -> AnyElement {
        let name = format!("user-file-{}", ix * 100 + at);
        let thumb = media_row::thumbnail(&files[at], called[at].as_deref(), None, ("user-file-chip", ix * 100 + at), &name, None, None, theme);
        let (held, unseen) = (ThreadPicture::file(PathBuf::from(&files[at]), called[at].as_deref().unwrap_or("")), std::rc::Rc::new(std::cell::Cell::new(false)));
        let thumb = picture_menu::looked_at(picture_menu::handed(thumb, held.clone(), view, &unseen), held, view, &unseen);
        named(thumb, move || name).into_any_element()
    };
    let thumbs_row = (!loose.is_empty()).then(|| {
        let plan = attach_row::plan(&vec![media_row::THUMB; loose.len()], pictures_room);
        let thumbs = loose.iter().take(plan.shown).map(|&at| sent_thumb(at));
        let more = (plan.hidden > 0).then(|| more_of(attach_row::Kind::SentPictures, plan.hidden, cx));
        named(attach_row::line(attach_row::Kind::SentPictures, thumbs.collect(), more, false, view), move || format!("user-file-row-{ix}"))
    });
    let (words_row, alone_row) = if has_words { (thumbs_row, None) } else { (None, thumbs_row) };
    let card = has_words.then(|| {
        // The corner stands over the end of the last line of the words, which keep no room for it; under a message cut at its whole third line it stands in the
        // foot, beside `Show more`. The blank lines at the end of the words are let go, so that the corner is on the last line of words.
        let (corner_in_foot, corner_at_end) = if foot { (in_card, None) } else { (None, in_card) };
        let said = if too_long { tr!("Message is too long to display") } else { text };
        let words = if corner_at_end.is_some() { said.trim_end().to_string() } else { said.to_string() };
        // The words that are laid out are his, selected as the agent's are; the notice of a message that is not laid out is the window's, quiet, and nothing to select or to copy.
        let pieces = if too_long { None } else { media_row::inline_pieces(&words, files) };
        let set: AnyElement = if too_long {
            named(div().w_full().text_color(dim(theme)).child(SharedString::from(words)), move || format!("msg-toolong-{ix}")).into_any_element()
        } else if let Some(pieces) = pieces {
            words_with_pictures(ix, &pieces, &sent_thumb, theme, view, cx)
        } else {
            selection::HisWords::new(ix, SharedString::from(words), view.read_with(cx, |this, _| this.his_selected(ix)).ok().flatten(), theme.term.selection, view.clone()).into_any_element()
        };
        // What a plugin made of the words, when one draws what the person said and its tree is there: the tree, with the words as Cursio sets them where it places `body`. The card, its corner and its keys stay.
        let set = match if too_long { None } else { super::message_book::user_tree(text, files, ix, view, cx) } {
            Some(tree) => {
                let mono = view.read_with(cx, |this, _| this.mono.clone()).unwrap_or_default();
                let drawn = super::message_tree::draw(&tree, super::message_tree::Slots { body: Some(set), blocks: Vec::new() }, theme, &mono);
                named(div().w_full().flex().flex_col().child(drawn), move || format!("chat-plugin-user-{ix}")).into_any_element()
            }
            None => set,
        };
        let spoken = div()
            .w_full()
            .text_size(px(PROSE))
            .line_height(relative(PROSE_LINE))
            .text_color(theme.text)
            .whitespace_normal()
            .when(shut, |this| this.max_h(px(how_cut.height())).overflow_hidden())
            .child(set);
        // An open message that holds more than `user_box::OPEN_MOST` scrolls its own lines (`open_box`), with the wheel its own first; one that is shut again is taken back to its first line.
        if shut {
            view.read_with(cx, |this, _| this.nested.rest(ix)).ok();
        }
        let scroll = if open { view.read_with(cx, |this, _| this.nested.handle(ix)).ok() } else { None };
        let spoken: AnyElement = match &scroll {
            Some(handle) => open_box::scrolling(ix, spoken.into_any_element(), handle.clone(), view.clone()),
            None => spoken.into_any_element(),
        };
        // Its soft edges end in the card's fill, and in the fill as the wash lights it where the pointer lights the card (a message that can be edited).
        let open_edges = scroll.map(|handle| open_box::edges(ix, handle, ground, can_edit.then_some(wash)));
        // The words that run on past the cut are not cut off at its edge but let go of: they fade into the card's fill, and into the fill as the wash lights it while the
        // card is pointed at, so that the fade is never a band in it.
        let fade = div()
            .id(("msg-fade", ix))
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(S2))
            .h(px(user_box::FADE))
            .bg(gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(fade_from, 0.0), gpui_kit::linear_color_stop(fade_to, 1.0)))
            .when(can_edit, |this| {
                this.group_hover(card_group.clone(), move |style| {
                    style.bg(gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(lit_from, 0.0), gpui_kit::linear_color_stop(lit_to, 1.0)))
                })
            });
        // The foot of a message cut at its whole third line: `Show more` at the text edge and the corner at the right, in the room the half line gave up.
        let foot_row = foot.then(|| {
            div()
                .absolute()
                .left(px(user_box::TEXT_IN - S2))
                .right(px(CORNER_RIGHT))
                .bottom(px(0.0))
                .h(px(STRIP))
                .flex()
                .items_center()
                .justify_between()
                .child(fold_label(ix, shut, theme, view))
                .children(corner_in_foot)
        });
        let card = div()
            .id(("msg-user", ix))
            .group(card_group.clone())
            .relative()
            .w_full()
            .px(px(user_box::TEXT_IN))
            .pt(px(S2))
            .pb(px(if foot { user_box::FOOT_ROOM } else { S2 }))
            // The box's shape and fill with no line round it: the box that edits and the files changed keep theirs, a past message does not and neither does the pinned prompt (the same shape). Its corner is a `Card`'s.
            .shaped(Form::Card)
            .bg(ground)
            .children(words_row.map(|row| row.pb(px(S2))))
            .child(spoken)
            .when(shut && !foot, |this| this.child(fade))
            .children(open_edges)
            .children(foot_row)
            .children(corner_at_end.map(|corner| div().absolute().right(px(CORNER_RIGHT)).bottom(px(CORNER_BOTTOM)).child(corner)));
        // A press on a message that can be edited opens the edit (a press that moved, or that selected words, is not one); a cut one that cannot
        // (the agent works) opens and shuts as it did. The press target of a cut message is `msg-fold-N` either way, except under a foot, where it is
        // the button of the foot (which opens and shuts the message in its place, for a message that can be edited as well).
        let card = if can_edit {
            let on = view.clone();
            let pressed = card
                .cursor_text()
                .hover(move |style| style.bg(wash))
                .on_click(move |event: &ClickEvent, window, cx| {
                    let (down, up) = press_and_release(event);
                    let selected = gpui_kit::base::TextSelection::has_selection(window, cx);
                    on.update(cx, |this, cx| {
                        if edit_box::is_a_click(down, up, selected || this.his_selects()) {
                            this.open_edit(ix, window, cx);
                        }
                    })
                    .ok();
                });
            if cut && !foot { named(pressed, move || format!("msg-fold-{ix}")) } else { pressed }
        } else if cut {
            let (on, key) = (view.clone(), user_box::key(ix));
            let pressed = card.cursor_pointer().on_click(move |_: &ClickEvent, _, cx| {
                on.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
            });
            if foot { pressed } else { named(pressed, move || format!("msg-fold-{ix}")) }
        } else {
            card
        };
        let on_menu = view.clone();
        let card = card.on_mouse_down(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseDownEvent, window, cx| {
            cx.stop_propagation();
            on_menu.update(cx, |this, cx| this.open_msg_menu(ix, event.position, window, cx)).ok();
        });
        let stop = view.read_with(cx, |this, cx| this.stop_handle(&format!("msg-row-{ix}"), cx)).ok();
        let card = match stop {
            Some(stop) => crate::controls::key_stop(card, &stop, format!("msg-row-{ix}"), &theme),
            None => card,
        };
        div().w_full().child(named(named(card, move || format!("msg-row-{ix}")), move || format!("msg-box-{ix}")))
    });
    // The files that are cards are above the words, at the same edge. What the window kept for the message (a mention, a picked element)
    // weighs what it did in the field: read once (`kept_weight`), and not at each frame, which builds this row again.
    let card_plan = attach_row::plan(&vec![attach_row::card_width(false); stand.cards.len()], cards_room);
    let cards = stand.cards.iter().take(card_plan.shown).enumerate().map(|(place, &at)| {
        let name = format!("user-file-{}", ix * 100 + at);
        let (size, lines) = kept_weight(&files[at]);
        let card = view_passages::sent_card(&files[at], ("user-file", ix * 100 + at), theme)
            .unwrap_or_else(|| file_card(&files[at], pastes[at].as_deref(), size, lines, ("user-file", ix * 100 + at), theme))
            .when_some(card_plan.squeeze.filter(|_| place == 0), |card, width| card.w(px(width)));
        // A quote of an earlier Thread shows that Thread at the passage when it is pressed (or taken by Tab and pressed by Return).
        let chip = view_passages::quote_door(file_chip(card, ("user-file-chip", ix * 100 + at)), &files[at], ix * 100 + at, view, cx, theme);
        // The same for a passage of this Thread that was cited: it shows where it was said.
        let chip = view_cite::sent_door(chip, &files[at], ix * 100 + at, view, cx, theme);
        // And words that were selected in a Terminal: they show the lines in the Terminal that they were taken from, where it still has them.
        let chip = view_excerpt::sent_door(chip, &files[at], ix * 100 + at, view, cx, theme);
        named(chip, move || name).into_any_element()
    });
    let cards = cards.collect();
    let cards_more = (card_plan.hidden > 0).then(|| more_of(attach_row::Kind::SentCards, card_plan.hidden, cx));
    // A picture that stands alone, with no words, is its row of thumbnails and no box (his A909a), in the room that the padding of a box gave, and nothing to
    // press (a message of words is pressed to be edited, and there are no words to edit).
    let alone = alone_row.map(|row| {
        let pictures = div().id(("msg-pictures", ix)).w_full().px(px(user_box::TEXT_IN)).py(px(S2)).child(row);
        div().w_full().child(named(pictures, move || format!("msg-pictures-{ix}")))
    });
    // A message that was taken into the turn while it went on says so, quietly, under its box: it is the person's row as any other, and never a second one
    // (`ChatLog::was_steered`). Its words are in the ink of what a line of work was done to (`line_inks`): a note on his message is no louder than the lines of the agent's work.
    let steered = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().is_some_and(|log| log.was_steered(ix))).unwrap_or(false).then(|| {
        named(
            div()
                .id(("msg-steered", ix))
                .flex()
                .items_center()
                .gap(px(S1))
                .text_size(px(THREAD_META))
                .text_color(line_inks(theme).details)
                .child(glyph(assets::STEER, crate::controls::ICON_SMALL, theme.text_faint))
                .child(tr!("Steered")),
            move || format!("msg-steered-{ix}"),
        )
    });
    let row = div()
        .w_full()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(S2))
        .children(sender.as_ref().map(|sender| sender_head(ix, sender, theme, view, cx)))
        .when(!stand.cards.is_empty(), |this| this.child(attach_row::line(attach_row::Kind::SentCards, cards, cards_more, true, view)))
        .children(card)
        .children(alone)
        .children(steered)
        .children(under)
        .children(questions.map(|questions| div().w_full().child(questions)))
        .into_any_element();
    // While another message is edited, or going back is asked about a message before this one, the message keeps half of its ink, and all of it under the pointer (`user_state`, b3261).
    let dim = view
        .read_with(cx, |this, _| {
            let back = this.revert_ask.as_ref().map(|ask| ask.ix).or_else(|| this.revert_confirm.as_ref().map(|(at, _, _)| *at));
            user_state::dimmed(ix, this.editing.as_ref().map(|edit| edit.ix), back).then_some(this.strip_hover == Some(ix))
        })
        .ok()
        .flatten();
    match dim {
        Some(lit) => user_state::Dim::new(ix, lit, row).into_any_element(),
        None => row,
    }
}

/// `Show more` under a message that is cut at its whole third line (`user_box::Cut::Foot`), and `Show less` under one that is open: the Thread's small dim words, a button of
/// the row of its own (`msg-fold-N`), as high as a button is (`STRIP`) and a word lit by the wash while the pointer is on it. It opens and shuts the message in its place,
/// also where the message can be edited (a press on the words is what edits it), and the press is its own: it does not reach the message under it.
fn fold_label(ix: usize, shut: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let (on, key) = (view.clone(), user_box::key(ix));
    let words = if shut { tr!("Show more") } else { tr!("Show less") };
    let button = div()
        .id(("msg-more", ix))
        .flex_none()
        .h(px(STRIP))
        .px(px(S2))
        .flex()
        .items_center()
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .cursor_pointer()
        .map(|button| crate::controls::fade_fill_inked(button, design::wash(&theme), theme.text))
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            on.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        })
        .child(words);
    named(button, move || format!("msg-fold-{ix}")).into_any_element()
}

/// Where a press of the pointer began and where it was let go, in window points: what tells a click from a drag (`edit_box::is_a_click`).
/// A touch or a key that clicks has gone nowhere.
pub(super) fn press_and_release(event: &ClickEvent) -> ((f32, f32), (f32, f32)) {
    match event {
        ClickEvent::Mouse(click) => (
            (f32::from(click.down.position.x), f32::from(click.down.position.y)),
            (f32::from(click.up.position.x), f32::from(click.up.position.y)),
        ),
        _ => ((0.0, 0.0), (0.0, 0.0)),
    }
}

/// What the kit's text area pads its words by, across and down (`Size::Medium`): the box that edits his message lets the area out over its own
/// padding by this, so that the words are where they were in the message.
pub(super) const EDIT_PAD_X: f32 = 10.0;
pub(super) const EDIT_PAD_Y: f32 = 8.0;

/// His message while it is edited where it stands (`ChatView::open_edit`): in the place and the width of the box that it was, as the TWIN of the field under the
/// conversation (his A1037b): the field's own fill, corner (`design::Form::Composer`) and resting edge, and while the keyboard is in its words the field's own keyed edge
/// (`Theme::form_border` and `form_border_lit`: one definition makes both, so they cannot differ), its words a text area that grows to ten rows and scrolls after them where the words
/// stood in the message, the files that go along as chips above the words (each with the `x` that takes it off), and under the words ONE row of the field's own
/// controls: the `+` that adds files to this message, the chip of the model that the answer will be asked of (`model`: the field's own chip and menu; none where the
/// agent says nothing of its model), the voice where the field has it, and at the right the round arrow that says it again (Return; Shift and Return begin a new line),
/// muted while there is nothing to say. There is no Cancel: Escape closes the box, and so does a press away from it where its words are as the message was said
/// (`ChatView::edit_left_by_a_press`). Where the files of the turns after it were kept, the question about them is under the box (see `revert_bar`). A script knows the box as
/// `msg-edit-box-N`, its edge while the keyboard is in it as `msg-edit-ring-N`, its controls as `msg-edit-attach-N`, `msg-edit-model-N`, `msg-edit-voice-N` and
/// `msg-edit-send-N`, and a chip as `msg-edit-file-N-M`.
pub(super) fn edit_row(
    ix: usize,
    item: &Item,
    editing: (Entity<TextareaState>, Vec<String>, bool, bool),
    model: Option<AnyElement>,
    theme: Theme,
    view: &WeakEntity<ChatView>,
    cx: &App,
) -> AnyElement {
    let (field, files, keyed, has_words) = editing;
    let facts = strip_facts(ix, item, view, cx);
    let questions = facts.as_ref().and_then(|facts| revert_questions(ix, facts.confirm.clone(), facts.asking.clone(), facts.then, facts.back_note, theme, view));
    let paths: Vec<&str> = files.iter().map(String::as_str).collect();
    let called = pasted_names(&paths, &pasted_dir());
    let pastes = paste_chip::names(&paths);
    // The files are ONE row, in the order that they went along in: the pictures are small squares, each with the x on its corner that takes it off, and the other files are cards, each with
    // its own x. What the row has no room for is not drawn, and the chip at its end says how many (`attach_row`).
    let looks: Vec<media_row::Shape> = files.iter().map(|path| media_row::look_of(path, false)).collect();
    let room = view.read_with(cx, |this, _| this.attach_room(attach_row::Kind::Edit)).unwrap_or_else(|_| attach_row::guess_of(attach_row::Kind::Edit, COLUMN));
    let plan = attach_row::plan(&attach_row::widths(&looks, true), room);
    let thumb = |at: usize| -> AnyElement {
        let (on, name) = (view.clone(), format!("msg-edit-file-{ix}-{at}"));
        let stop = view.read_with(cx, |this, cx| this.stop_handle(&format!("{name}-remove"), cx)).unwrap_or_else(|_| cx.focus_handle());
        let removal = media_row::Removal::new(stop, move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            on.update(cx, |this, cx| this.edit_drop(at, cx)).ok();
        });
        let thumb = media_row::thumbnail(&files[at], called[at].as_deref(), None, ("msg-edit-file-chip", ix * 100 + at), &name, Some(removal), None, theme);
        named(thumb, move || name).into_any_element()
    };
    let chip = |at: usize, squeeze: Option<f32>| -> AnyElement {
        let (on, show, pasted) = (view.clone(), view.clone(), pastes[at].is_some());
        let (size, lines) = kept_weight(&files[at]);
        let chip = file_card(&files[at], pastes[at].as_deref(), size, lines, ("msg-edit-file", ix * 100 + at), theme).on_remove(move |_: &ClickEvent, _, cx| {
            // The x lies over the corner of the press of a pasted text (below), and is not that press too.
            if pasted {
                cx.stop_propagation();
            }
            on.update(cx, |this, cx| this.edit_drop(at, cx)).ok();
        });
        // A text that was pasted comes back into the words of the box when it is pressed, as it does in the field.
        let chip = if pasted {
            chip.on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                show.update(cx, |this, cx| this.edit_show_paste(at, window, cx)).ok();
            })
        } else {
            chip
        };
        let chip = chip.when_some(squeeze, |chip, width| chip.w(px(width)));
        named(file_chip(chip, ("msg-edit-file-chip", ix * 100 + at)), move || format!("msg-edit-file-{ix}-{at}")).into_any_element()
    };
    let shown: Vec<AnyElement> = (0..plan.shown)
        .map(|at| match looks[at] {
            media_row::Shape::Thumb => thumb(at),
            media_row::Shape::Card => chip(at, plan.squeeze.filter(|_| at == 0)),
        })
        .collect();
    let more = (plan.hidden > 0).then(|| {
        let strip = attach_row::Strip { kind: attach_row::Kind::Edit, ix };
        let stop = view.read_with(cx, |this, cx| this.stop_handle(&strip.chip_name(), cx)).unwrap_or_else(|_| cx.focus_handle());
        attach_row::more_chip(strip, plan.hidden, stop, theme, view)
    });
    let files_line = (!shown.is_empty()).then(|| named(attach_row::line(attach_row::Kind::Edit, shown, more, false, view), move || format!("msg-edit-file-row-{ix}")));
    // A press on a button of the box does not take the keyboard from the words, nor begin a selection.
    let keep_words = |_: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut App| {
        window.prevent_default();
        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
    };
    // The controls under the words are the field's own, one row (his A1037b, his picture 2): the `+`, the chip of the model, the voice and the round arrow. Each is a stop of the Tab
    // key as the field's are, and none takes the keyboard from the words when it is pressed.
    let stop_of = |name: String| view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let signs = field::working::signs(theme, false);
    let local = view.read_with(cx, |this, _| this.local).unwrap_or(false);
    // The `+` adds files to this message, where the field can attach (a Thread on this computer): the disc of the field's `+` (`attach_fills`, `field::PLUS_CIRCLE`) in a box of
    // `slots::HEIGHT`, with the same picture, and a press asks for the files with the system's own dialog (`ChatView::edit_pick_files`).
    let attach = local.then(|| {
        let (on, group) = (view.clone(), SharedString::from(format!("msg-edit-attach-group-{ix}")));
        let fills = attach_fills(&theme);
        let disc = div()
            .id(("msg-edit-attach-circle", ix))
            .flex_none()
            .size(px(field::PLUS_CIRCLE))
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Press)
            // A bare sign at rest, as the field's `+` is: the fill comes with the pointer, and the key's own ring (`key_stop`) says where the keyboard is.
            .bg(gpui_kit::transparent_black())
            .group_hover(group.clone(), move |style| style.bg(fills.hover))
            .group_active(group.clone(), move |style| style.bg(fills.pressed))
            .child(glyph(assets::PLUS, crate::controls::ICON, signs.0));
        let button = div()
            .id(("msg-edit-attach", ix))
            .group(group)
            .relative()
            .size(px(slots::HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Press)
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, keep_words)
            .child(disc)
            .role(gpui_kit::Role::Button)
            .aria_label(tr!("Attach files"));
        let button = crate::controls::key_stop(button, &stop_of(format!("msg-edit-attach-{ix}")), format!("msg-edit-attach-{ix}"), &theme)
            .tooltip(widgets::tip(tr!("Attach files"), None, None, theme))
            .on_click(move |_: &ClickEvent, _, cx| {
                on.update(cx, |this, cx| this.edit_pick_files(cx)).ok();
            });
        named(div().flex_none().size(px(slots::HEIGHT)).child(button), move || format!("msg-edit-attach-{ix}"))
    });
    // The chip of the model is the field's own, and what it opens is the field's own menu: a choice there sets the model of the Thread, and the answer is asked of it. It stands next to the
    // `+` and may be cut with an ellipsis where the room is short (`chip_words`), and never pushes the arrow out of the box.
    let model = model.map(|chip| named(div().min_w_0().flex().items_center().child(chip), move || format!("msg-edit-model-{ix}")));
    // The voice where the field has it (dictation is on), and nowhere else; what it hears is typed where the keyboard is, which is in the words.
    let voice = dictation_is_on().then(|| {
        named(
            round_button(("msg-edit-voice", ix), assets::MIC, Theme { text_dim: signs.1, ..theme }, slots::HEIGHT)
                .stop(format!("msg-edit-voice-{ix}"))
                .tooltip(widgets::tip(tr!("Dictate"), None, dictation_key_words(), theme))
                .on_click(|_: &ClickEvent, _, _| crate::summon::send(crate::summon::Command::Dictate)),
            move || format!("msg-edit-voice-{ix}"),
        )
    });
    // The round arrow that says the words again, the field's own Send (`send_colours`, `field::SEND_CIRCLE` in a box of `SEND`): lit with something to say, muted with nothing (a press on
    // the muted one does nothing, and says why in its tip as the field's arrow does: the keys and the reason are `send_ways`', so what the settings choose for them is what it says here).
    let Ok(facts) = view.read_with(cx, |this, cx| this.send_facts(cx)) else { return div().into_any_element() };
    let send = {
        let (on, group) = (view.clone(), SharedString::from(format!("msg-edit-send-group-{ix}")));
        let colours = send_colours(theme, has_words, false);
        let (tip, ways) = (send_ways::tip(facts), send_ways::ways(facts));
        let rows: Vec<widgets::TipRow> = tip.rows.into_iter().map(|(words, key)| (SharedString::from(words), key.map(SharedString::from))).collect();
        let circle = div()
            .id(("msg-edit-send-circle", ix))
            .flex_none()
            .size(px(field::SEND_CIRCLE))
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Press)
            .bg(colours.fill)
            .group_hover(group.clone(), move |style| style.bg(colours.hover))
            .group_active(group.clone(), move |style| style.bg(colours.press))
            .child(glyph(assets::SEND, crate::controls::ICON_SMALL, colours.text));
        let button = div()
            .id(("msg-edit-send", ix))
            .group(group)
            .relative()
            .size(px(SEND))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Press)
            .when(has_words, |this| this.cursor_pointer())
            .on_mouse_down(MouseButton::Left, keep_words)
            .child(circle)
            .role(gpui_kit::Role::Button)
            .aria_label(ways.plain.word());
        let button = crate::controls::key_stop(button, &stop_of(format!("msg-edit-send-stop-{ix}")), format!("msg-edit-send-{ix}"), &theme)
            .tooltip(widgets::tip_rows_of(rows, tip.hint.map(SharedString::from), theme))
            .when(has_words, |this| {
                this.on_click(move |_: &ClickEvent, window, cx| {
                    on.update(cx, |this, cx| this.send_edit(window, cx)).ok();
                })
            });
        named(div().flex_none().size(px(SEND)).flex().items_center().justify_center().child(button), move || format!("msg-edit-send-{ix}"))
    };
    // The row is the field's bar: the controls stand `field::SIDE_CONTROLS` from the box's edge, as they do in the field's stacked card (the words stand `S3` in, and the row is let out
    // over that padding by the difference), the model next to the `+` and the voice and the arrow at the right.
    let controls = div()
        .flex()
        .items_center()
        .gap(px(S1))
        .mx(px(-(S3 - field::SIDE_CONTROLS)))
        .children(attach)
        .children(model)
        .child(div().flex_1().min_w_0())
        .children(voice)
        .child(send);
    // The edge of the field's card: an overlay of its own that takes no room, as the field's is, in the edge of every field (`Theme::form_border`), and one step firmer while the pointer
    // is on the box and while the keyboard is in the words (`Theme::form_border_lit`); known by name only then, so that a script can see that the keyboard has the box.
    let (rest, lit) = (theme.form_border(), theme.form_border_lit());
    let edge = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .shaped(Form::Composer)
        .border_1()
        .border_color(if keyed { lit } else { rest })
        .lit_border_on_hover(lit);
    let edge = if keyed { named(edge, move || format!("msg-edit-ring-{ix}")) } else { edge };
    let (on_escape, on_paste, on_paste_as_text, on_released, on_away) = (view.clone(), view.clone(), view.clone(), view.clone(), view.clone());
    let card = div()
        .id(("msg-edit", ix))
        .relative()
        .w_full()
        .px(px(S3))
        .py(px(S2))
        .flex()
        .flex_col()
        .gap(px(S2))
        .shaped(Form::Composer)
        // The box is the field's twin: the field's own fill and corner, and its edge, which is the overlay below (the field's resting edge, and one step firmer while the keyboard is in
        // the words), where it was the tone and the edge of his message and the ring of 3 : 1 while the keyboard was in it.
        .bg(crate::design::block_fill(&theme))
        // Escape closes the box and stops there: it is not the stop of the agent.
        .capture_action(move |_: &Escape, window, cx| {
            // A list of the files that is open is put away first, and the box stays.
            on_escape
                .update(cx, |this, cx| {
                    if !this.close_attach_list(window, cx) {
                        this.close_edit(Some(window), cx);
                    }
                })
                .ok();
            cx.stop_propagation();
        })
        // A press away from the box leaves it where its words are as they were said, and not where they were changed (there is no Cancel): the press is noted where it begins
        // (a press inside is not one), and acts where it is let go, after what it pressed has had its say (`ChatView::edit_left_by_a_press`).
        .capture_any_mouse_down(|_: &gpui_kit::MouseDownEvent, _, _| super::view_edit::press_began_away(false))
        .on_mouse_down_out(move |event: &gpui_kit::MouseDownEvent, _, cx| {
            if event.button == MouseButton::Left {
                // This listener runs before the menu's own (a menu is drawn after the card): a press that finds a menu of the footer open is the one that shuts it, and is the menu's. The list of
                // the files of this box is the same: it hangs over the Thread, outside the box, and a press on it is the list's.
                let menu = on_away.read_with(&*cx, |this, _| this.placing.menu || this.attach.open.is_some()).unwrap_or(false);
                super::view_edit::press_began_away(!menu);
            }
        })
        .on_mouse_up_out(MouseButton::Left, move |_: &gpui_kit::MouseUpEvent, window, cx| {
            on_released.update(cx, |this, cx| this.edit_left_by_a_press(window, cx)).ok();
        })
        // A long paste is a chip here only where the box holds chips of files already (`paste_chip`), and ⇧⌘V is always text. The flag of
        // ⇧⌘V is taken first, so that it never waits for another paste.
        .capture_action(move |_: &Paste, window, cx| {
            let as_text = paste_chip::taken_as_text();
            if !as_text && on_paste.update(cx, |this, cx| this.paste_chip_in_edit(window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        })
        .on_action(move |_: &crate::actions::PasteAsText, window, cx| {
            on_paste_as_text.update(cx, |this, cx| this.paste_as_text(window, cx)).ok();
        })
        .children(files_line)
        // The text area keeps a padding of its own around its words (`Size::Medium`: 10 across and 8 down); it is let out over the box's padding
        // by as much, so that the words stand where they stood in the card and do not move when the box opens. Its line is the prose's, as the
        // card's was: left to itself the text area sets a line of about 20, and a message of several lines would stand a few points higher on
        // each line than it stood in the card (the line was 22 at the classic numbers and 24 at the glass ones, so the gap had grown).
        .child(named(
            div()
                .min_w_0()
                .mx(px(-EDIT_PAD_X))
                .my(px(-EDIT_PAD_Y))
                .whole_letters_of(&field)
                .child(Textarea::new(&field).appearance(false).bordered(false).text_size(px(PROSE)).line_height(px(PROSE_LINE_DRAWN))),
            // The place of the text area, which its own padding (`EDIT_PAD_X` across, `EDIT_PAD_Y` down) puts the words in from: a script and the pin of where the words stand read it.
            move || format!("msg-edit-words-{ix}"),
        ))
        .child(controls)
        .child(edge);
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(S2))
        .child(div().w_full().child(named(card, move || format!("msg-edit-box-{ix}"))))
        .children(questions.map(|questions| div().w_full().child(questions)))
        .into_any_element()
}

/// Cuts the capped words of a thought into what sits above the last line (`before`, empty when the thought is a single line so far),
/// whether a paragraph gap separates `before` from the last line (`para_gap`), the last line itself (`last`), and the byte length of
/// the settled prefix before `last` (`prefix_len`, which stays constant while `last` grows mid-line and advances only when a new line
/// begins after a newline, so a line fades once as a whole and never blinks when a chunk cuts a word and re-wraps it).
pub(super) fn split_thought_tail(words: &str) -> (&str, bool, &str, usize) {
    let trimmed = words.trim_end_matches('\n');
    match trimmed.rfind('\n') {
        Some(nl) => {
            let raw_before = &trimmed[..=nl];
            let before = raw_before.trim_end_matches('\n');
            let para_gap = !before.is_empty() && raw_before.ends_with("\n\n");
            let last = &trimmed[nl + 1..];
            (before, para_gap, last, raw_before.len())
        }
        None => ("", false, trimmed, 0),
    }
}

/// Whether a thought has words to open to when its line is pressed: the ones under its title, which the line already says (`turn::thought_body`). A thought of its title alone has none.
pub(super) fn thought_has_words(text: &str) -> bool {
    !capped_lines(turn::thought_body(text)).trim().is_empty()
}

/// A line that stands for what an agent thought, and ONE line at every time of it (`build120_thread_calm`, his form `thread_calm` Q1 A, as T3
/// Code, Synara and MonoCode show it): `Thinking` while it is thought, its title and the seconds (`Mapping the loader 4s`, `Thought 10s` where it had no title) when it ends, and its words behind a press, in the move
/// that every row opens in. Nothing of it is open of itself, so nothing folds when it ends, and a reader who opened it keeps it open until he
/// shuts it. The Find still reads the words of a shut thought and opens the one that is the match (`found_open`).
pub(super) fn thought_row(text: &str, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let more = thought_has_words(text);
    let key = format!("thought-{ix}");
    let (open, moving, thinking, took) = view
        .read_with(cx, |this, cx| {
            let active = this
                .terminal
                .read(cx)
                .chat()
                .is_some_and(|log| log.working.is_some() && ix + 1 == log.items.len());
            let took = this.took.get(&ix).map(|took| took.how_long());
            if !more {
                return (false, None, active, took);
            }
            let (open, moving) = this.disclosure(&key, false, widgets::Tempo::OPEN);
            (open, moving, active, took)
        })
        .unwrap_or((false, None, false, None));
    let toggle = view.clone();
    // The words are in two levels, as the line of a tool has its verb and what it was done to: what the thought is doing or is called, in the quiet ink of the line and
    // swept while it is at work, and after it, one word space away, what it took or the title that it gave itself, one step quieter (`line_inks`).
    let (lead, then) = thought_parts(thinking, took, turn::thought_title(text).as_deref());
    let (at_rest, lit_inks) = (line_inks(theme), line_inks_lit(theme));
    // The words of the thought once it is opened are in the third grey, as the rows of work have what they were done to.
    let thing = rich::thing_ink(theme);
    // `Thinking` while the agent thinks is the quietest word of the Thread, as Cursor's live row is (the live line says its words in the same ink); the line that a thought leaves is in the
    // ink of a line of work.
    let lead_ink = if thinking { at_rest.details } else { at_rest.action };
    #[cfg(test)]
    crate::agent_row::note_inks(&format!("chat-thinking-label-verb-{ix}"), lead_ink, None);
    let lead: AnyElement = if thinking && widgets::moves() {
        widgets::Shimmer::new(lead).id(("thought-shimmer", ix)).into_any_element()
    } else {
        SharedString::from(lead).into_any_element()
    };
    // What gives way when the line is narrower than its words is the title (at work, where the words that lead are one, `Thinking`) and the title again once it is over (the time
    // after it stays whole); it gives way with an ellipsis at its end. The label is made once the pointer is known: a row that opens has no fill under the pointer, so what says
    // that it opens is its words, which go one step up while it is pointed at (`lit`, `line_inks_lit`).
    let label = move |lit: bool| -> AnyElement {
        let after = if lit { lit_inks.details } else { at_rest.details };
        let verb_part = named(div().min_w_0().truncate().when(thinking, |this| this.flex_none()).child(lead), move || format!("chat-thinking-label-verb-{ix}"));
        let thing_part = then.map(|then| {
            #[cfg(test)]
            crate::agent_row::note_inks(&format!("chat-thinking-label-thing-{ix}"), after, None);
            named(div().min_w_0().truncate().when(!thinking, |this| this.flex_none()).text_color(after).child(SharedString::from(then)), move || format!("chat-thinking-label-thing-{ix}"))
        });
        named(div().min_w_0().flex().items_center().gap(px(S1)).overflow_hidden().child(verb_part).children(thing_part), move || format!("chat-thinking-label-{ix}")).into_any_element()
    };
    let show_body = more && (open || moving.is_some());
    if !more {
        forget_named(&format!("chat-thought-chevron-{ix}"));
    }
    if !show_body {
        forget_named(&format!("chat-thought-body-{ix}"));
        forget_named(&format!("chat-thought-line-{ix}"));
    }
    // Hangs out to the left by the room that it has round its words, as the line of a run and a tool do (see `fold_row`). No fill at rest, and
    // none under the pointer either: the words go one step up while it is pointed at (`label`).
    // The line is as wide as the rows of the tools, with its chevron right after its words as theirs are (one word space, `S1`, from the last of them; at the end of the line
    // where the words fill it), and the chevron is as theirs: in the line all the time and drawn only while the pointer is on the line or the thought is open (b2487, `rich::line_chevron`).
    let stop = view.read_with(cx, |this, cx| this.stop_handle(&format!("thought-open-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
    let header = rich::OnLine::new(("thought-hover", ix), move |pointed, layer, window, cx| {
        let pointed = pointed || rich::keyboard_on(&stop, window);
        let header = div()
            .id(("thought", ix))
            .relative()
            .flex_1()
            .min_w_0()
            .min_h(px(rich::TOOL_BOX))
            // As a row of a tool: the box is `TOOL_BOX` high to press, and the line takes 24 of the list's room.
            .my(px(-1.0))
            .flex()
            .items_center()
            // The words and the chevron after them are one word space apart, as they are in the line of a run.
            .gap(px(S1))
            // The words stand where the words of the prose and of every other row do (b2486): no picture is before them and nothing sets them in, so the room round
            // them is the `OUTDENT` that the line hangs out by to the left.
            .px(px(user_box::OUTDENT))
            .ml(px(-user_box::OUTDENT))
            .shaped(Form::Chip)
            .text_size(px(THREAD_ROW))
            // The line is given, as a row of a tool's is: 15 on 24, whatever the line that the words would inherit.
            .line_height(px(rich::TOOL_LINE))
            // A row that opens takes no fill under the pointer: the hand, the chevron that comes in and the step of the words are what say that it opens (`label`).
            .text_color(if pointed && more { lit_inks.action } else { lead_ink })
            .when(more, |this| this.cursor_pointer())
            .child(layer)
            // The words are named `chat-thinking-label-N` and not `chat-thought-label-N` (nor are their parts `chat-thought-…`): the layout lint of the scripts takes every
            // `chat-thought-` box that ends in a number for a row of the list, and these stand inside their row.
            .child(label(pointed && more))
            .when(more, |this| {
                let line = this
                    .child(rich::line_chevron(open, moving, ("thought-chevron", ix), "thought-chevron-fade", format!("chat-thought-chevron-{ix}"), pointed, theme, window, cx))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        let key = key.clone();
                        toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                    });
                crate::controls::key_stop(line, &stop, format!("thought-open-{ix}"), &theme)
            });
        named(header, move || format!("chat-thought-{ix}")).into_any_element()
    });
    // The gap between the line and its body is the top of the body, so that it goes with the body when the body folds.
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(div().flex().child(header))
        .when(show_body, |this| {
            let door = view.clone();
            let build_view = move |id: gpui_kit::ElementId, words: String| {
                let (pictures_door, links_door) = (door.clone(), door.clone());
                TextView::markdown(id, words)
                    .style(prose_style(theme))
                    .markdown_block_parser(pictures::parse_block)
                    .markdown_block_renderer(pictures::BLOCK, move |node, _, _| pictures::block(node, theme, &pictures_door))
                    .text_color(thing)
                    .on_link_click(move |url, event, window, cx| {
                        if !link_menu::asked(&links_door, url, event, window, cx) { link_ask::press(&links_door, url, window, cx) }
                    })
            };
            let capped = capped_lines(turn::thought_body(text));
            let (before, para_gap, last, prefix_len) = split_thought_tail(&capped);
            let last_line = named(
                div().w_full().child(in_pieces(("thinking-last", ix), last, &build_view)),
                move || format!("chat-thought-line-{ix}"),
            );
            let last_el = widgets::eased(
                thinking && widgets::moves(),
                last_line,
                ("thought-chunk", fade_key(ix, prefix_len as u64)),
                widgets::Tempo::CHUNK_IN.time,
                |line: Div, done| line.opacity(motion::chunk_alpha(widgets::Tempo::CHUNK_IN.time.mul_f32(done))),
            );
            let pieces = if before.is_empty() {
                last_el
            } else {
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(para_gap, |col| col.gap(px(BLOCK_GAP)))
                    .child(in_pieces(("thinking", ix), before, &build_view))
                    .child(last_el)
                    .into_any_element()
            };
            // What the thought said is the quietest ink of the words (`rich::thing_ink`), a step under the line that it opens from.
            #[cfg(test)]
            crate::agent_row::note_inks(&format!("chat-thinking-label-text-{ix}"), thing, None);
            let content = div()
                .pt(px(S1))
                // The words of the body stand `RUN_INSET` in from the words of the line above them, as the rows under the line of a run do: one panel that a line opens (Cursor's `Collapsible`
                // is the one panel of a run and of a thought) keeps the same few points from its start.
                .pl(px(RUN_INSET))
                .text_size(px(CODE))
                .text_color(thing)
                .line_height(relative(PROSE_LINE))
                // A text view that has a style of its own no longer takes the colour of what it sits in, so it is told.
                .child(pieces);
            // The reader opens or shuts it as every disclosure moves.
            let body = motion::reveal(content, ("thought-body", ix), moving, widgets::Tempo::OPEN);
            this.child(named(div().relative().w_full().child(body), move || format!("chat-thought-body-{ix}")))
        })
        .into_any_element()
}

/// The language of the file that a `read` tool printed, from the path in its title ("Read src/main.rs"). It is none for any other kind of
/// tool, and for a title with no path in it of a language that is known: then what it printed is plain, as before.
pub(super) fn read_lang(tool: &Tool) -> Option<highlight::Lang> {
    if tool.kind != "read" {
        return None;
    }
    let bare = |c: char| matches!(c, '`' | '\'' | '"' | ',' | ':' | ';' | '(' | ')');
    tool.title.split_whitespace().find_map(|word| highlight::Lang::from_path(std::path::Path::new(word.trim_matches(bare))))
}

/// How many bytes at the start of a printed line are the number that the tool put before the file's own line ("  12\t...", "12\u{2192}..."),
/// as `cat -n` prints a file. They are not code: they are left as they are and the colours begin after them.
pub(super) fn number_width(line: &str) -> usize {
    let digits = line.trim_start_matches(' ');
    let count = digits.bytes().take_while(u8::is_ascii_digit).count();
    match digits[count..].chars().next() {
        Some(sign @ ('\t' | '\u{2192}')) if count > 0 => line.len() - digits.len() + count + sign.len_utf8(),
        _ => 0,
    }
}

/// The lines of a file that a tool printed, in colour: one `highlight::Highlighter` goes through them in order, so that a comment or
/// a string that goes on over a line is still one, with the colours fitted to the ground of the card that shows them.
pub(super) struct Reading {
    lines: highlight::Highlighter,
    palette: highlight::Palette,
}

impl Reading {
    pub(super) fn new(lang: highlight::Lang, theme: Theme) -> Reading {
        Reading { lines: highlight::Highlighter::new(lang), palette: highlight::palette_on(&theme, over(theme.chip, pane(theme))) }
    }

    /// A printed line as an element, with the colours of its words (those after the number that the tool put before it, if it did).
    pub(super) fn line(&mut self, text: &str) -> AnyElement {
        let skip = number_width(text);
        let spans = self.lines.line(&text[skip..]);
        let runs: Vec<_> = spans
            .iter()
            .filter(|span| !self.palette.is_text(span.kind))
            .map(|span| (span.range.start + skip..span.range.end + skip, HighlightStyle { color: Some(self.palette.color(span.kind)), ..Default::default() }))
            .collect();
        StyledText::new(SharedString::from(text.to_string())).with_highlights(runs).into_any_element()
    }
}

/// What the agent did, as one light line: a quiet picture of what kind of thing it was, its verb, what it was done to, what came of it where
/// that is a count, and how long it took, with nothing red for a call that failed (Cursor's way); what it printed or changed opens on a press. The kinds of tool that
/// have a look of their own are set in `rich`, and the others (`rich::plain_row`) as those are.
pub(super) fn tool_row(tool: &Tool, ix: usize, root: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    rich::row(tool, (ix, root, 0), theme, mono, view, cx).unwrap_or_else(|| rich::plain_row(tool, (ix, root), theme, mono, view, cx))
}

/// What the line of a folded run says, and how many of its calls did not go well. The line does not say that (Cursor's way,
/// `fix7_thread_look`: a failure is not drawn red and is not counted in the words of a run); the number is for the dump of the Thread
/// (`ChatView::runs_describe`), where a window test and a script read it. The closed line says nothing of a failure at all (b4866: it said that the last command of the
/// turn failed, and a lone command that failed said nothing; Cursor's line says neither). The Thread itself asks for the line through
/// `ChatView::run_line`; this is the same words for the tests of the words.
///
/// A run's line says what was done, shut or open (`Explored 1 file, ran 3 commands +2 -1`), as Cursor 3.30 words each batch of a finished turn (b2499): the time of the
/// whole turn is no longer the closed line (`Worked for 3s`, b2039), it is the title of the stamp under the answer, and the line ends at its stat. `worked` is the time of the
/// turn and is what a run says only where it has no words to say (a line has to say something). `took_secs` is the sum of the calls' own times (`Took::how_long`) and is the
/// time of a thought where the run is thoughts only.
#[cfg(test)]
pub(super) fn fold_words_of_run(
    items: &[Item],
    ix: usize,
    count: usize,
    worked: Option<u64>,
    took_secs: Option<u64>,
    child: impl Fn(usize) -> bool,
) -> (String, u32) {
    let (phrase, failed) = fold_phrase_of_run(items, ix, count, false, worked, took_secs, child);
    (phrase.plain(), failed)
}

/// `fold_words_of_run` in its parts (`activity::Phrase`: the action, the details and the stat), for the line that sets each in its own
/// ink. `batch_open` says that the batch that the run is of is still open (`batch_open`), and the verb that leads is the present one then (`Running 69 commands`): the
/// words are the same and the verb turns to the past, in place, when the batch settles (b2489). The words of the tests count every file, as the places that have no room
/// for a name do (`fold_phrase_of_run_as`).
#[cfg(test)]
pub(super) fn fold_phrase_of_run(
    items: &[Item],
    ix: usize,
    count: usize,
    batch_open: bool,
    worked: Option<u64>,
    took_secs: Option<u64>,
    child: impl Fn(usize) -> bool,
) -> (activity::Phrase, u32) {
    fold_phrase_of_run_as(items, ix, count, batch_open, worked, took_secs, activity::Files::Counted, child)
}

/// `fold_phrase_of_run` for a Thread that has room for names: where `files` is `Named` a run that changed one file says it by its name (`Edited foo.rs`) and a run that began with
/// one file that was read says that (`Explored foo.rs`); a run of more files counts them (b3958).
#[allow(clippy::too_many_arguments)]
pub(super) fn fold_phrase_of_run_as(
    items: &[Item],
    ix: usize,
    count: usize,
    batch_open: bool,
    worked: Option<u64>,
    took_secs: Option<u64>,
    files: activity::Files,
    child: impl Fn(usize) -> bool,
) -> (activity::Phrase, u32) {
    let rest = items.get(ix..).unwrap_or(&[]);
    let slice = &rest[..count.min(rest.len())];
    let mut tally = run_tally(slice, ix, &child);
    let last = (ix + count).saturating_sub(1);
    if turn::ended_the_turn(items, last) && !child(last) {
        tally.failed = tally.failed.saturating_sub(1);
    }
    if tally.only_thinking() && tally.thoughts > 0 {
        let title = slice.iter().rev().find_map(|item| match item {
            Item::Thought(text) => turn::thought_title(text),
            _ => None,
        });
        // A time of 0 is a time that is known: the thoughts ended in under a second, and the line says so (`Thought briefly`, b4871).
        let secs = worked.filter(|&s| s > 0).or(took_secs);
        // A title or a time is what the line says; where neither is known it is the count of the thoughts that any run is worded by, never the bare word `Thought`.
        if title.is_some() || secs.is_some() {
            return (activity::Phrase::said(activity::thought_fold_line(secs, title.as_deref())), tally.failed);
        }
        return (activity::fold_phrase(None, &tally, false), tally.failed);
    }
    let phrase = activity::fold_phrase_as(None, &tally, batch_open, files);
    let phrase = if phrase.is_empty() { worked.map(|secs| activity::Phrase::said(worked_words(secs))).unwrap_or(phrase) } else { phrase };
    (phrase, tally.failed)
}

/// Whether the batch that the run before `end` is of is still open: the agent is at work, and nothing follows the run but what belongs to it (the calls of a helper)
/// or waits for the end of the turn (a message that is queued). What the agent says, what a person says, a question and the end of the turn end a batch (as they
/// do in Cursor), so the line of a run that something follows says what it did, in the past, while the line of the batch that goes on says what it does (`Running 69
/// commands`) and turns to the past in place when it ends.
pub(super) fn batch_open(items: &[Item], end: usize, working: bool, child: impl Fn(usize) -> bool) -> bool {
    working && (end..items.len()).all(|at| child(at) || matches!(items[at], Item::User { queued: true, .. }))
}

/// Whether the run that ends before `end` is of the turn that the agent is still at (`working`): no message of a person and no end of a turn comes after
/// it. Only the line of such a run changes its numbers under the eye; the line of a turn that is over, or of an earlier one, says what it said.
fn run_at_work(items: &[Item], end: usize, working: bool) -> bool {
    working && !items.get(end..).unwrap_or(&[]).iter().any(|item| matches!(item, Item::User { queued: false, .. } | Item::Footer { .. }))
}

impl ChatView {
    /// What the line of the run `ix..ix + count` says (the parts of the batch line, `activity::Phrase`), how many of its calls went badly, whether the run is of the turn
    /// that the agent is still at, and whether the batch it is of is still open: the line that `fold_row` draws and the one that `runs_describe` tells, so that the dump is
    /// the line. `settled` asks for the words with the past verb whether the batch is open or not (`Explored 40 files`): that is how the dump has always told a run, so that
    /// a test or a script that reads it finds what was done in the same words while the agent is at work and after; the present verb (b2489) is a thing of the picture alone.
    pub(super) fn run_line(&self, log: &chat::ChatLog, ix: usize, count: usize, worked: Option<u64>, settled: bool) -> (activity::Phrase, u32, bool, bool) {
        // The words count what the rows of the run are: a call that the choice `Hide calls` leaves out is not one of them, and what comes after the run that has no row is no more than
        // a step of the same work (b2782).
        let counted_out = |at: usize| self.is_not_counted(&log.items, at);
        let took: Duration = (ix..ix + count).filter_map(|at| self.took.get(&at).map(Took::how_long)).sum();
        let working = log.working.is_some();
        let at_work = run_at_work(&log.items, ix + count, working);
        let batch = batch_open(&log.items, ix + count, working, counted_out);
        // Whether the window saw a row of the run at work and the run is over: only then is a time of 0 a short one and not a time that is not known (`Thought briefly`, b4871).
        let timed = !at_work && (ix..ix + count).any(|at| self.took.contains_key(&at));
        // A Thread that has room names the one file that a batch is about (`Edited foo.rs`, as Cursor's line does); a narrow one counts it (`Edited 1 file`), as every place without room for a name does (b3958).
        let files = if self.narrow_class() == narrow::Class::Wide { activity::Files::Named } else { activity::Files::Counted };
        let (mut phrase, failed) = fold_phrase_of_run_as(&log.items, ix, count, batch && !settled, worked, timed.then_some(took.as_secs()), files, counted_out);
        // The line of helpers says how they stand where `Starting 6 agents` would not be true of them (`Standing::words`).
        if let Some(words) = self.helpers_standing(log, ix, count, &phrase, counted_out) {
            // What follows the count of the agents in the line (`, 4 steps`) stays after the words.
            let rest = phrase.details.split_once(", ").map(|(_, rest)| format!(", {rest}")).unwrap_or_default();
            phrase.action = String::new();
            phrase.details = format!("{words}{rest}");
            phrase.chip = None;
        }
        (phrase, failed, at_work, batch)
    }
}

/// The inks of the words of a quiet line of work (a batch line, a thought's line, the line of the status), in the two levels of Cursor's `muted` group: the ACTION is the verb's ink and the DETAILS, what it
/// was done to, are one step quieter (`muted_inks`), both under the greys that the rows of work have when a line opens (`dim`, `rich::thing_ink`), so that the work of a turn reads as grey lines between
/// the agent's own words and not as words of its own; the stat of the edits is the green of a change that was made and the red of one that was taken away. A line that begins with what is told of
/// the turn as it is (`head`) has no verb and no thing, and is in the action's ink.
pub(super) struct LineInks {
    pub(super) action: gpui_kit::Hsla,
    pub(super) details: gpui_kit::Hsla,
    pub(super) head: gpui_kit::Hsla,
    pub(super) plus: gpui_kit::Hsla,
    pub(super) minus: gpui_kit::Hsla,
}

/// How much of the text's ink over the pane the verb of a quiet line keeps, and how much what it was done to keeps: Cursor's tertiary and quaternary inks, 62 and 36 per cent of its text over its
/// pane (`Collapsible`, tone `muted`), the same two shares in a dark look and in a light one (his A1024: the greys are Cursor's, and the strict reading is the setting `text_contrast`).
const ACTION_SHARE: f32 = 0.62;
const DETAILS_SHARE: f32 = 0.36;

/// The two greys of a quiet line: the shares of Cursor's (`ACTION_SHARE`, `DETAILS_SHARE`) of the look's text over the pane. They read less than 4.5 to 1 (Cursor's 36 per cent read 3.2 to 1 on its dark
/// pane), so where the person has asked for the higher contrast (`Theme::strict_words`) the line keeps the floor that every word had before: the action stands half way between the Thread's second
/// grey (`dim`) and its third (`rich::thing_ink`), and the details at the third and as far under it as still reads 4.5 to 1 on the pane (`READABLE`); a look whose third grey is at the floor already has none to go.
fn muted_inks(theme: Theme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let on = pane(theme);
    if !theme.strict_words {
        return (mix(on, theme.text, ACTION_SHARE), mix(on, theme.text, DETAILS_SHARE));
    }
    let (second, third) = (dim(theme), rich::thing_ink(theme));
    let details = (0..=10).map(|step| mix(third, on, step as f32 / 20.0)).take_while(|ink| contrast(*ink, on) >= READABLE).last().unwrap_or(third);
    (mix(second, third, 0.5), details)
}

pub(super) fn line_inks(theme: Theme) -> LineInks {
    let (action, details) = muted_inks(theme);
    LineInks { action, details, head: action, plus: diff_plus(theme), minus: diff_minus(theme) }
}

/// The same inks while the row that opens is pointed at (`fold_row`, `thought_row`). The row has no fill under the pointer, so what says that it opens is its words, one step up the Thread's greys: the
/// verb and the head of the line in the second grey, what follows them in the third; the counts of the edits keep theirs.
pub(super) fn line_inks_lit(theme: Theme) -> LineInks {
    let second = dim(theme);
    LineInks { action: second, head: second, details: rich::thing_ink(theme), ..line_inks(theme) }
}

/// The words of a batch line as Cursor sets them (b2488, b2489): the action, then the details, then the stat of the edits, each in its own ink and the stat
/// never cut (`Edited 4 files, explored 4 files, ran 95 commands +26`); the details are what a narrow pane cuts. A line that begins with what is told of the
/// turn as it is (`Worked for 1s`, the title of a thought) is one quiet ink, as it always was, with the stat after it.
/// `rolls`: the agent is still at the turn, and the numbers of the line count up as it works (`motion::Rolling`, which rolls only where a number moved; the probe
/// of its box is `chat-runwords-N`, those of the stat's digits `chat-runplus-N` and `chat-runminus-N`). `sweeps`: the batch is open, and its verb, the
/// present one, is swept as the verb of a tool that runs is; the box of the verb is `chat-runverb-N`, and for as long as it is swept it has a second name,
/// `chat-runverb-N-at-work`, as a count that rolls has `-rolling`. When the batch settles the verb is the past one in the same place, and still.
fn batch_words(phrase: &activity::Phrase, ix: usize, rolls: bool, sweeps: bool, lit: bool, theme: Theme) -> AnyElement {
    let inks = if lit { line_inks_lit(theme) } else { line_inks(theme) };
    let count = |text: String, ink: gpui_kit::Hsla, key: &'static str, probe: &'static str| -> AnyElement {
        if rolls {
            motion::Rolling::new((key, ix), text, THREAD_ROW, ink).count().probe(format!("{probe}-{ix}")).into_any_element()
        } else {
            div().min_w_0().truncate().text_color(ink).child(SharedString::from(text)).into_any_element()
        }
    };
    let mut line = div().flex().items_center().min_w_0().gap(px(S1));
    if phrase.head.is_some() {
        #[cfg(test)]
        crate::agent_row::note_inks(&format!("chat-runhead-{ix}"), inks.head, None);
        line = line.child(count(phrase.words(), inks.head, "chat-run-words", "chat-runwords"));
    } else {
        if !phrase.action.is_empty() {
            let verb: AnyElement = if sweeps && widgets::moves() {
                widgets::Shimmer::new(phrase.action.clone()).id(("run-shimmer", ix)).into_any_element()
            } else {
                SharedString::from(phrase.action.clone()).into_any_element()
            };
            #[cfg(test)]
            crate::agent_row::note_inks(&format!("chat-runverb-{ix}"), inks.action, None);
            let verb = named(div().flex_none().text_color(inks.action).child(verb), move || format!("chat-runverb-{ix}"));
            line = line.child(if sweeps { named(verb, move || format!("chat-runverb-{ix}-at-work")).into_any_element() } else { verb.into_any_element() });
        }
        if !phrase.details.is_empty() {
            #[cfg(test)]
            crate::agent_row::note_inks(&format!("chat-rundetails-{ix}"), inks.details, None);
            // The chip of the tools stands inside the details, before the words that count them, and takes the place of nothing: the words are the same with it and without. A narrow pane cuts the
            // line once, at its end, as it did before the chip: the words after the chip give way first, the words before it keep their length for as long as the room is as long as they are (and
            // are cut, with their own ellipsis, only where it is not), and the chip goes with whatever is cut off. Two ellipses on one line read as two things that were left out.
            let chip_at = phrase.chip.filter(|&at| at < phrase.details.len() && phrase.details.is_char_boundary(at));
            line = line.child(match chip_at {
                Some(at) => {
                    let (before, after) = phrase.details.split_at(at);
                    let mut details = div().flex().items_center().min_w_0().overflow_hidden().gap(px(S1));
                    if !before.trim().is_empty() {
                        details = details
                            .child(div().flex().flex_shrink_0().min_w_0().max_w_full().child(count(before.trim_end().to_string(), inks.details, "chat-run-words", "chat-runwords")));
                    }
                    details
                        .child(named(tool_chip(theme), move || format!("chat-runtools-{ix}")))
                        .child(div().flex().min_w_0().child(count(after.to_string(), inks.details, "chat-run-words-after", "chat-runwords-after")))
                        .into_any_element()
                }
                None => count(phrase.details.clone(), inks.details, "chat-run-words", "chat-runwords"),
            });
        }
    }
    // The stat of the edits ends the line: the two sides as a pair that is never cut, `STAT_GAP` after the words.
    if phrase.stat().is_some() {
        let mut stat = div().flex().flex_none().items_center().gap(px(S1)).ml(px(STAT_GAP - S1));
        if let Some(plus) = phrase.plus() {
            stat = stat.child(div().flex_none().child(count(plus, inks.plus, "chat-run-plus", "chat-runplus")));
        }
        if let Some(minus) = phrase.minus() {
            stat = stat.child(div().flex_none().child(count(minus, inks.minus, "chat-run-minus", "chat-runminus")));
        }
        line = line.child(stat);
    }
    line.into_any_element()
}

/// The chip that stands before the count of the tools in a line of work (`Explored 2 searches, [chip] 1 tool`): a rounded square 16 points on a side with the glyph of a tool 12 points in it, in the
/// full ink of the text. It is what Cursor draws before the count of the tools of a server (`McpToolCallIcon`: size 16, glyph 12), and the one mark on a line of work that is not grey.
fn tool_chip(theme: Theme) -> Div {
    div()
        .flex_none()
        .size(px(crate::controls::ICON))
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        .bg(theme.chip)
        .child(glyph(assets::WRENCH, crate::controls::ICON_SMALL, theme.text))
}

/// How far the stat of a line stands from the words before it: 9.5 points, which is what Cursor's line has (19 pixels at two to the point in the owner's picture of its
/// work lines), where the words of the line stand `S1` apart. The line of a batch and the row of one edit (`rich::row_counts`) end at their stat alike.
pub(super) const STAT_GAP: f32 = 9.5;

/// The work of a turn, as one quiet line: what it did (`Edited 2 files, ran 4 commands +18 -3`, in Cursor's words and parts: `batch_words`), ending at the stat of its edits;
/// only a run that has no words of its own says how long the agent worked (`Worked for 6m 34s`, `worked_words`), for the time of the whole turn is the title of the stamp
/// under the answer (b2499). It opens to show the rows that are in it.
/// `count` rows are in it, the one that the line is of the first of them.
#[allow(clippy::too_many_arguments)]
pub(super) fn fold_row(ix: usize, count: usize, open: bool, moving: Option<motion::Moving>, worked: Option<u64>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    // `batch`: the batch that the run is of is still open, so its verb is the present one and is swept (b2489).
    let (phrase, at_work, batch) = view
        .read_with(cx, |this, cx| {
            this.terminal
                .read(cx)
                .chat()
                .map(|log| {
                    let (phrase, _, at_work, batch) = this.run_line(log, ix, count, worked, false);
                    (phrase, at_work, batch)
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let toggle = view.clone();
    let stop = view.read_with(cx, |this, cx| this.stop_handle(&format!("chat-fold-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
    rich::OnLine::new(("fold-hover", ix), move |pointed, layer, window, cx| {
        let pointed = pointed || rich::keyboard_on(&stop, window);
        // The line has room round its words for the fill that comes when it is pointed at, and hangs out to the left by as much, so that
        // its words start where the words of the answer and the face over them start.
        // It may be narrower than its words (they are cut short with an ellipsis): a flex item is never narrower than what it holds unless it says so (`min_w_0`).
        let line = div()
            .id(("fold", ix))
            // A reader says what the line says, and that a press opens or shuts the rows under it (`screen_reader`).
            .role(gpui_kit::Role::Button)
            .aria_label(SharedString::from(phrase.plain()))
            .aria_expanded(open)
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(S1))
            .px(px(user_box::OUTDENT))
            .ml(px(-user_box::OUTDENT))
            // The box that is pressed is `TOOL_BOX` high and the line takes 24 of the list's room, as a row of a tool does.
            .h(px(rich::TOOL_BOX))
            .my(px(-1.0))
            .shaped(Form::Card)
            // No fill under the pointer: the hand, the chevron and the step of the words (`batch_words`) say that the line opens.
            .cursor_pointer()
            .text_size(px(THREAD_ROW))
            // 15 on 24, the line of a row of a tool, given and not left to the line that the words would inherit.
            .line_height(px(rich::TOOL_LINE))
            .text_color(dim)
            .child(layer)
            // The words of a run that the agent is still adding to count up as it works: they are a count (`motion::Rolling`), which rolls to the next number
            // and never to the same one. The line of a run whose turn is over (or is of an earlier turn) says what it said: there is nothing for it to roll to.
            .child(batch_words(&phrase, ix, at_work, batch, pointed, theme))
            // The chevron is in the line all the time, and is drawn only while the pointer is on the line or the run is open (b2487, `rich::line_chevron`).
            .child(rich::line_chevron(open, moving, ("fold-chevron", ix), "fold-chevron-fade", format!("chat-runchevron-{ix}"), pointed, theme, window, cx))
            .on_click(move |_: &ClickEvent, _, cx| {
                toggle.update(cx, |this, cx| this.toggle_fold(ix, count, cx)).ok();
            });
        // A line that a press opens is a stop of the Tab key, Enter and Space open it, and the ring is drawn for the keyboard only.
        let line = crate::controls::key_stop(line, &stop, format!("chat-fold-{ix}"), &theme);
        let line = named(line, move || format!("chat-fold-{ix}"));
        // What a reader finds on the line is read by the tests of the window (`screen_reader`).
        #[cfg(test)]
        let line = gpui_kit::TestSupportExt::test_support(line);
        div().w_full().min_w_0().flex().child(line).into_any_element()
    })
    .into_any_element()
}

/// What opens or shuts, as `motion::reveal` draws it, but whole in the frame in which a move begins: the kit's `MotionReveal` has no height
/// until it has been drawn once (its box is 0 high, and the body is clipped to nothing), so rows that were never in a reveal, which is what
/// the rows of a turn are when its end shuts them, were gone for one frame, came back whole in the next and went on from there. Here the box
/// is as tall as the body in that frame, and the height of the body is kept from then on.
struct Shrinking {
    id: gpui_kit::ElementId,
    /// How much of the body shows: 1 for all of it, 0 for none. For a body that has a cut (`fold`) it is how far on the road from the cut to the whole of it the box is.
    way: f32,
    /// The height that the body is cut to where it is shut (b3411): the box is never lower than that, and goes between it and the whole of the body (`fold_whole`, `reach`).
    fold: Option<f32>,
    child: Option<AnyElement>,
}

impl Shrinking {
    /// How tall the body was when it was laid out last, when it was.
    fn natural(&self, window: &mut Window) -> Option<f32> {
        window.with_global_id(self.id.clone(), |id, window| {
            window.with_element_state(id, |state: Option<Option<f32>>, _| {
                let natural = state.flatten();
                (natural, natural)
            })
        })
    }

    /// Keeps how tall the body is, and says whether that is not what was kept.
    fn remember(&self, window: &mut Window, natural: f32) -> bool {
        window.with_global_id(self.id.clone(), |id, window| {
            window.with_element_state(id, |state: Option<Option<f32>>, _| (state.flatten() != Some(natural), Some(natural)))
        })
    }
}

impl IntoElement for Shrinking {
    type Element = Shrinking;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl gpui_kit::Element for Shrinking {
    type RequestLayoutState = (AnyElement, gpui_kit::LayoutId);
    type PrepaintState = ();

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui_kit::LayoutId, Self::RequestLayoutState) {
        let natural = self.natural(window);
        let mut child = self.child.take().expect("a reveal is laid out once");
        let inside = child.request_layout(window, cx);
        let mut style = gpui_kit::Style::default();
        style.size.width = gpui_kit::relative(1.0).into();
        match natural {
            Some(natural) => style.size.height = px(reach(self.fold, natural, self.way)).into(),
            None if self.way <= 0.0 => style.size.height = px(self.fold.unwrap_or(0.0)).into(),
            None => {}
        }
        (window.request_layout(style, [inside], cx), (child, inside))
    }

    fn prepaint(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, bounds: gpui_kit::Bounds<gpui_kit::Pixels>, (child, inside): &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) {
        let natural = f32::from(window.layout_bounds(*inside).size.height);
        if self.remember(window, natural) {
            window.request_animation_frame();
        }
        window.with_content_mask(Some(gpui_kit::ContentMask { bounds }), |window| child.prepaint(window, cx));
    }

    fn paint(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, bounds: gpui_kit::Bounds<gpui_kit::Pixels>, (child, _): &mut Self::RequestLayoutState, _prepaint: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        window.with_content_mask(Some(gpui_kit::ContentMask { bounds }), |window| child.paint(window, cx));
    }
}

/// `motion::reveal`, with the body whole in the frame in which a shut begins (see `Shrinking`): it grows from nothing to its height as it
/// opens, goes back to nothing as it shuts, and comes clear as it grows, over `tempo`; as it is where nothing moves.
pub(super) fn reveal_whole(body: impl IntoElement + 'static, place: (&'static str, usize), moving: Option<motion::Moving>, tempo: widgets::Tempo) -> AnyElement {
    let Some(moving) = moving else {
        return body.into_any_element();
    };
    reveal_moving(body.into_any_element(), place, moving, tempo)
}

#[inline(never)]
fn reveal_moving(body: AnyElement, place: (&'static str, usize), moving: motion::Moving, tempo: widgets::Tempo) -> AnyElement {
    let key = (place.0, fade_key(place.1, u64::from(moving.epoch)));
    widgets::eased(true, body, key, tempo.time, move |body: AnyElement, done| {
        if done >= 1.0 {
            return if moving.open { body } else { div().into_any_element() };
        }
        let way = moving.way(done, tempo.curve);
        let shown = crate::probe::with_opacity(way, (0.0, 0.0), div().w_full().opacity(way).child(body));
        Shrinking { id: gpui_kit::ElementId::from(place), way, fold: None, child: Some(shown.into_any_element()) }.into_any_element()
    })
}

/// How tall what shows of a body is (b3411), of the `natural` height that it has: `way` of it; or, for a fold that has its cut, `way` of the road from the cut to the whole of it, and never less than the cut.
pub(super) fn reach(fold: Option<f32>, natural: f32, way: f32) -> f32 {
    match fold {
        Some(cut) => cut + (natural.max(cut) - cut) * way,
        None => natural * way,
    }
}

/// How far on the road from the cut to the whole of the words a fold is (b3411), `done` of the way through its move: 0 at the cut and 1 at the whole, from where the move began (`Moving::from`: a fold that is
/// turned round on its way goes on from where it is) to the end, which is the whole where it opens and the cut where it shuts. With no move (`moving` is none, as where motion is not wanted) it is where it rests.
pub(super) fn fold_way(moving: Option<motion::Moving>, open: bool, done: f32) -> f32 {
    moving.map_or(f32::from(u8::from(open)), |moving| moving.way(done, widgets::Tempo::OPEN.curve))
}

/// How a fold is at one moment: what `fold_whole` asks the box that holds the body to be drawn as.
pub(super) enum Folded {
    /// Cut at its height, with the fade over the words that run on.
    Shut,
    /// All of it.
    Whole,
    /// On its way between the two, this far on the road from the cut to the whole (`fold_way`): the fade is as clear as the road that is left.
    Between(f32),
}

/// A body that is cut at `cut` while it is shut, whole while it is open, and, while `moving` says that its fold is on the move (`Disclosures::look`), between the two as `Tempo::OPEN` takes it (b3411). `held` draws
/// what holds the body in each state (`Folded`): the box is the same box in all of them, so that what is cut, what moves and what is whole are one thing at three heights, and the end of a move is the state that it rests in.
pub(super) fn fold_whole(body: AnyElement, place: (&'static str, usize), moving: motion::Moving, cut: f32, held: impl Fn(AnyElement, Folded) -> AnyElement + 'static) -> AnyElement {
    let tempo = widgets::Tempo::OPEN;
    let key = (place.0, fade_key(place.1, u64::from(moving.epoch)));
    widgets::eased(true, body, key, tempo.time, move |body: AnyElement, done| {
        if done >= 1.0 {
            return held(body, if moving.open { Folded::Whole } else { Folded::Shut });
        }
        let way = fold_way(Some(moving), moving.open, done);
        held(Shrinking { id: gpui_kit::ElementId::from(place), way, fold: Some(cut), child: Some(body) }.into_any_element(), Folded::Between(way))
    })
}

/// How many lines were added and how many taken away, when what is shown of a change tells all of it (a change of which some is not in sight
/// and is not counted, `Detail::More`, has no count to give; what a cut change leaves out is counted in the words that say so, `Detail::Cut`,
/// so a rewrite of 3,000 lines is `+3,000 −3,000` and not what its first lines are).
pub(super) fn change_counts(lines: &[Detail]) -> Option<(usize, usize)> {
    let edits = lines.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    (edits && !lines.iter().any(|detail| matches!(detail, Detail::More(_)))).then(|| {
        lines.iter().fold((0usize, 0usize), |(added, removed), detail| match detail {
            Detail::Added(_) => (added + 1, removed),
            Detail::Removed(_) => (added, removed + 1),
            Detail::Cut { added: more, removed: fewer, .. } => (added + more, removed + fewer),
            _ => (added, removed),
        })
    })
}

/// What a card shows of what a tool did: all of it but the code that a command ended with (see `Detail::Exit`), which the card of a command puts back as a line of its own at its foot, under what
/// scrolls (`rich::exit_code`; the row says nothing of it, never red: Cursor's way is that a failure is not drawn red), and what the call printed is what its card says of why.
pub(super) fn lines_of(details: &[Detail]) -> &[Detail] {
    match details.split_last() {
        Some((Detail::Exit(_), lines)) => lines,
        _ => details,
    }
}

/// What a count of changed lines is drawn as, piece by piece: `+4` in the green of the lines added and `-3` in the red of the lines taken
/// away, each only when it counts any. A file that only gained lines has no red `-0` after it, one that only lost lines has no green `+0`
/// before it, and a count of nothing (a file that was only renamed or had its mode changed) is no piece at all. The sign of the lines taken away is the plain hyphen that the closed
/// line of a batch has always had (`activity::Phrase::minus`), as Cursor writes it: it was a real minus here, seven points wide where the hyphen of the line over it is five, so one
/// figure was written two ways between the closed line and the opened row.
pub(super) fn count_pieces((added, removed): (usize, usize), theme: Theme) -> Vec<(String, gpui_kit::Hsla)> {
    let plus = (added > 0).then(|| (format!("+{}", crate::diff::thousands(added)), diff_plus(theme)));
    let minus = (removed > 0).then(|| (format!("-{}", crate::diff::thousands(removed)), diff_minus(theme)));
    plus.into_iter().chain(minus).collect()
}

/// `+3 −2`, in the colours of the lines it counts: the one place that draws a count of changed lines, for the row of a tool, the head of
/// a card and the rows of its list alike. `gap` is what stands between the two pieces, and `mono` the font of the numbers where they are
/// not the font of the line they stand in. A count of nothing is an empty box that takes no room.
pub(super) fn counts_line(counts: (usize, usize), gap: f32, theme: Theme, mono: Option<&SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .gap(px(gap))
        .text_size(px(THREAD_META))
        .when_some(mono, |this, mono| this.font_family(mono.clone()))
        .children(count_pieces(counts, theme).into_iter().map(|(words, ink)| div().text_color(ink).child(SharedString::from(words))))
}

/// `+3 −2` at the end of a row of a tool, or in the head of a card.
pub(super) fn counts_chip(counts: (usize, usize), theme: Theme, mono: &SharedString) -> Div {
    counts_line(counts, S1, theme, Some(mono))
}

/// The lines of what a step printed or changed, as a code view shows them. A change is a diff block: the file is its head, the lines it
/// added are green and the lines it took away red. It is a card like the others.
pub(super) fn details_most(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString) -> Div {
    details_lit(lines, most, theme, mono, None)
}

/// `details_most`, where what a tool printed is the text of a file of a known language: its lines are in the colours of that language.
pub(super) fn details_lit(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString, lang: Option<highlight::Lang>) -> Div {
    details_ink(lines, most, theme, mono, lang, None)
}

/// `details_lit`, where the lines that a command said in colour are drawn in it: `ink` is the row of the card and the table of lines (`ChatLog::inks`). A line of what it printed that
/// says the same words as a line of the table is drawn with the runs of that line, in the colours of `ink::highlights`; the others are as they were. Each such line is named
/// `chat-ink-ROW-N` (N counts the lines that are shown), which is how a test or a script knows that the colours are drawn.
pub(super) fn details_ink(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString, lang: Option<highlight::Lang>, ink: Option<(usize, &[Inked])>) -> Div {
    // A card of a row (it knows its place) moves its long lines along instead of cutting them (`well_scroll_id`).
    details_placed(lines, most, theme, mono, lang, ink, None, ink.map(|(row, _)| well_scroll_id(row, 0)))
}

/// The number under which the lines of a well that moves sideways keep their scroll (`code_fade::SideScroll`), apart from the numbers of the blocks of code: `row` is the row of the card
/// and `part` which of its wells (a change that came as hunks has one for each).
pub(super) fn well_scroll_id(row: usize, part: usize) -> usize {
    (1 << 40) + row * 64 + part.min(63)
}

/// `details_ink`, for the lines of a change that came with an exact patch, which says where in its file they are: `starts` is the line of the first of them in the file as it was and as it
/// is (`ToolHunk::starts`; a `Detail::At` among the lines says it as well), and each row has its two numbers in a gutter before its sign (`gutter`). With no place told there is no gutter,
/// and the rows are as they always were. `scroll` is the number that the lines keep their place under where they are to be moved along with the wheel or a swipe when one is longer than the
/// well (`well_scroll_id`): the well is then as wide as its longest line, every row and its fill with it, and the well's own two edges stay where they were. None: a long line is cut at its end,
/// where the settings do not say that it wraps.
#[allow(clippy::too_many_arguments)]
pub(super) fn details_placed(
    lines: &[Detail],
    most: usize,
    theme: Theme,
    mono: &SharedString,
    lang: Option<highlight::Lang>,
    ink: Option<(usize, &[Inked])>,
    starts: Option<(usize, usize)>,
    scroll: Option<usize>,
) -> Div {
    let dim = dim(theme);
    let well = well_ground(theme);
    // The place of a change in its file (`Detail::At`) is no row: what a card takes of its lines is counted without it.
    let rows = lines.iter().filter(|line| !matches!(line, Detail::At(_))).count();
    let shown = lines.iter().filter(|line| !matches!(line, Detail::At(_))).take(most);
    // The number of each row, which is none for all of them where no place was told.
    let numbered = super::gutter::numbers(lines, starts);
    let columns = super::gutter::digits(&numbered);
    let mut reading = lang.map(|lang| Reading::new(lang, theme));
    // A line that is longer than the room wraps to the next row where the settings say so (`wrap_code`), and goes on past the edge of the well where it has a place for its scroll.
    let wrap = wrap_lines();
    let slides = !wrap && scroll.is_some();
    let (row, coloured): (usize, HashMap<&str, &Inked>) = ink.map_or_else(|| (0, HashMap::new()), |(row, table)| (row, table.iter().map(|line| (line.text.as_str(), line)).collect()));
    // One row of the well. A row that is a line that was printed has no mark of its own: the rule down the left edge of the lines is one box for the whole
    // run of them (`ruled`), where each line used to carry a `│` of the font, which stood in the line's own height and left a gap between two lines.
    let mut row_of = |place: usize, line: &Detail| -> Div {
            if let Detail::File(path) = line {
                // The head of a change: which file it is of, the room of a line under it and no rule.
                return div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .px(px(S3))
                    .pb(px(S2))
                    .text_color(dim)
                    .child(glyph(crate::files_list::icon_small_of(path, false), 12.0, dim))
                    .child(div().flex_1().min_w_0().truncate().child(SharedString::from(path.clone())));
            }
            let (mark, text, mut color, fill, sign) = match line {
                // The mark of a line that was printed is the rule of its run (`ruled`), in the colour that `sign` says: `dim`.
                Detail::Output(text) => ("", text.clone(), dim, None, dim),
                Detail::File(path) => ("~", path.clone(), theme.text, None, dim),
                Detail::Added(text) => ("+", text.clone(), theme.text, Some(theme.diff_fill(well, true, DIFF_TINT)), theme.diff_add()),
                Detail::Removed(text) => ("\u{2212}", text.clone(), theme.text, Some(theme.diff_fill(well, false, DIFF_TINT)), theme.diff_del()),
                Detail::Same(text) => (" ", text.clone(), dim, None, dim),
                Detail::Skip(_) | Detail::More(_) | Detail::Left(_) | Detail::Cut { .. } => ("\u{2026}", gap_words(line).unwrap_or_default(), dim, None, dim),
                // The code that a command ended with is a line of what it printed, in the colour of the rest of it (Cursor's way: no red).
                Detail::Exit(code) => (" ", tr_f!("exit {code}", code = code), dim, None, dim),
                // Left out of `shown` above; it has no row.
                Detail::At(_) => ("", String::new(), dim, None, dim),
            };
            // What a file's own lines say is read in the colour of the text, and its words in theirs.
            let body: AnyElement = match (line, reading.as_mut()) {
                (Detail::Output(_), Some(reading)) => {
                    color = reading.palette.text;
                    reading.line(&text)
                }
                (Detail::Output(words), None) if coloured.contains_key(words.as_str()) => {
                    let runs = super::ink::highlights(coloured[words.as_str()], &theme, well);
                    named(div().child(StyledText::new(SharedString::from(text)).with_highlights(runs)), move || format!("chat-ink-{row}-{place}")).into_any_element()
                }
                _ => SharedString::from(text).into_any_element(),
            };
            let cells = (columns > 0).then(|| super::gutter::cells(numbered.get(place).copied().flatten(), columns, dim));
            div()
                .w_full()
                .flex()
                .gap(px(S2))
                .px(px(S3))
                .when_some(fill, |this, fill| this.bg(fill))
                .text_color(color)
                .children(cells.into_iter().flatten())
                .child(div().w(px(S3)).flex_none().text_color(sign).when(!matches!(line, Detail::Output(_)), |this| this.child(mark)))
                .child(div().when(slides, |this| this.flex_none().whitespace_nowrap()).when(!slides, |this| this.flex_1().min_w_0().when(!wrap, |this| this.truncate())).child(body))
                // What was added and what was taken away keep their colours whatever the look is (`window_spots`).
                .children(fill.and_then(|_| crate::window_spots::mark(crate::theme::custom::spots::Owner::Kept)))
    };
    // The rows go into blocks: a run of the lines that were printed is one block with its rule, every other row (a head, a line added or taken away, a
    // gap) stands by itself.
    let mut blocks: Vec<AnyElement> = Vec::new();
    let mut printed: Vec<AnyElement> = Vec::new();
    let mut runs = 0usize;
    for (place, line) in shown.enumerate() {
        let element = row_of(place, line).into_any_element();
        if matches!(line, Detail::Output(_)) {
            printed.push(element);
            continue;
        }
        if !printed.is_empty() {
            blocks.push(ruled(std::mem::take(&mut printed), row, runs, dim));
            runs += 1;
        }
        blocks.push(element);
    }
    if !printed.is_empty() {
        blocks.push(ruled(printed, row, runs, dim));
    }
    // The rows are one box as wide as the longest of them and at least as wide as the well, which the wheel and a swipe move along.
    if let (true, Some(id)) = (slides, scroll) {
        let lines = div().flex().flex_col().min_w_full().flex_none().children(blocks).into_any_element();
        blocks = vec![super::code_fade::SideScroll::new(id, lines, well).into_any_element()];
    }
    // A well: the block's one surface (`well_ground`), with no frame of its own (`rim` is laid over it by the card that stands it on the pane). The lines that were added and taken away are the well
    // with a little of green and of red in it (solid, not a tint laid over it).
    div()
        .w_full()
        .relative()
        .flex()
        .flex_col()
        .py(px(S2))
        .shaped(Form::Card)
        .overflow_hidden()
        .bg(well)
        .font_family(mono.clone())
        .text_size(px(code_text_size()))
        .line_height(relative(well::LINE_RATIO))
        .children(blocks)
        .when(rows > most, |this| {
            this.child(div().px(px(S3 + S3 + S2)).text_color(dim).child(SharedString::from(format!("\u{2026} {}", gap_words(&Detail::More(rows - most)).unwrap_or_default()))))
        })
}

/// A run of the lines that a command printed, one under the other, with ONE rule down its left edge, from the top of its first line to the bottom of its last
/// (`b2030`): a box of its own in the quiet colour of the lines, where each line carried a `│` of the font that stood in the line's own height. Named
/// `chat-well-rule-ROW-RUN` (the run is counted from the top of the well; not `chat-rule-`, which is the thematic break of an answer), which is how a test
/// or a script knows that it is one box.
fn ruled(rows: Vec<AnyElement>, row: usize, run: usize, ink: gpui_kit::Hsla) -> AnyElement {
    let rule = named(div().absolute().top_0().bottom_0().left(px(S3 + S1)).w(px(1.0)).bg(ink), move || format!("chat-well-rule-{row}-{run}"));
    div().relative().w_full().flex().flex_col().child(rule).children(rows).into_any_element()
}

/// What a command printed, as the box of its card (`rich::shell_card`) holds it, the way Cursor's card does: the lines one under the other in the quiet ink `quiet`, in the font of code that the box sets,
/// always wrapped to the next row where one is longer than the box (Cursor's `white-space: pre-wrap`: nothing that was printed is cut, and the setting `wrap_code` does not ask), with no ground of their own, no rule down their edge and no column for signs (the box has the ground, and a
/// line stands at its left edge, under the `$`). A line that is no output, the code that a command ended with or the lines that a print left out, is a line of the same ink. `ink` is the row of the
/// card and the table of the lines that the command said in colour (`ChatLog::inks`): a line that says the same words as one of the table is drawn in the runs of that line, read on `ground`, and is
/// named `chat-ink-ROW-N` as `details_ink` names it, which is how a test or a script knows that the colours are drawn. `way` is what stands after the words of the row of the lines that the card leaves out
/// (`Detail::Left`): the way to read them (`middle_control`), where the card has one.
pub(super) fn printed_ink(lines: &[Detail], most: usize, theme: Theme, quiet: gpui_kit::Hsla, ground: gpui_kit::Hsla, ink: Option<(usize, &[Inked])>, mut way: Option<AnyElement>) -> Div {
    let (row, coloured): (usize, HashMap<&str, &Inked>) = ink.map_or_else(|| (0, HashMap::new()), |(row, table)| (row, table.iter().map(|line| (line.text.as_str(), line)).collect()));
    let shown = lines.iter().filter(|line| !matches!(line, Detail::At(_))).take(most);
    let rows = shown.enumerate().map(|(place, line)| {
        let text = match line {
            Detail::Output(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => text.clone(),
            Detail::File(path) => path.clone(),
            Detail::Exit(code) => tr_f!("exit {code}", code = code),
            Detail::Skip(_) | Detail::More(_) | Detail::Left(_) | Detail::Cut { .. } => gap_words(line).unwrap_or_default(),
            Detail::At(_) => String::new(),
        };
        let body: AnyElement = match line {
            Detail::Output(words) if coloured.contains_key(words.as_str()) => {
                let runs = super::ink::highlights(coloured[words.as_str()], &theme, ground);
                named(div().child(StyledText::new(SharedString::from(text)).with_highlights(runs)), move || format!("chat-ink-{row}-{place}")).into_any_element()
            }
            _ => SharedString::from(text).into_any_element(),
        };
        // An empty line is a line high all the same.
        let row = div().w_full().min_h(px(well::line())).px(px(S3));
        match if matches!(line, Detail::Left(_)) { way.take() } else { None } {
            Some(way) => row.flex().items_center().gap(px(S2)).child(body).child(way).into_any_element(),
            None => row.child(body).into_any_element(),
        }
    });
    div().w_full().flex().flex_col().text_color(quiet).children(rows)
}

#[inline(never)]
fn tool_line_button(id: (&'static str, usize), theme: Theme) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px(px(S2))
        .py(px(S1))
        .shaped(Form::Chip)
        .cursor_pointer()
        .text_size(px(THREAD_META))
        // accent: press — the word button that shows more lines of a tool
        .text_color(legible(theme.accent, theme))
}

/// The way to the next lines of those that a card leaves out between its first lines and its last (`filed_output::Place`), in the row of the gap that says how many they are: the accent word of the other
/// ways to more lines (`all_control`, and the control of a block of code). `id` is the call, `root` the row of the list that is measured again when lines come in, and `words` say how many the press reads.
/// A script finds it by `chat-tool-middle-ROW`.
pub(super) fn middle_control(ix: usize, root: usize, id: String, words: String, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let press = view.clone();
    let control = crate::controls::fade_fill(tool_line_button(("tool-middle", ix), theme), theme.pill_hover)
        .child(SharedString::from(words))
        .on_click(move |_: &ClickEvent, _, cx| {
            let id = id.clone();
            press.update(cx, |this, cx| this.read_middle(id, root, cx)).ok();
        });
    named(control, move || format!("chat-tool-middle-{ix}")).into_any_element()
}

/// Whether the full view of a tool card (`whole` when told, else `shown`) has at least one line that the card at rest
/// (the first `cut` entries of `shown`) does not already show.
pub(super) fn opens_to_more(shown: &[Detail], whole: &[Detail], cut: usize) -> bool {
    let shown = lines_of(shown);
    let full = if whole.is_empty() { shown } else { lines_of(whole) };
    let at_rest = chat::count_lines(&shown[..shown.len().min(cut)]).0;
    let in_full = chat::count_lines(full).0;
    in_full > at_rest
}

/// What a row that stands for lines that are not shown says: `12 unchanged lines` for the lines that are the same on both sides between two
/// changes, `12 more lines` for the end that a card cuts, `5 lines left out` for the lines of a print between its first lines and its last and
/// `2,981 lines not shown` for the lines of a change that a stretch of lines is cut short of. None for any other row. The number is written as
/// every count is, with its thousands told apart (`diff::thousands`), and a count of one is a singular (`1 unchanged line`).
pub(super) fn gap_words(line: &Detail) -> Option<String> {
    match line {
        Detail::Skip(count) => Some(tr_n!(*count, "{n} unchanged line", "{n} unchanged lines", n = crate::diff::thousands(*count))),
        Detail::More(count) => Some(tr_n!(*count, "{n} more line", "{n} more lines", n = crate::diff::thousands(*count))),
        Detail::Left(count) => Some(tr_n!(*count, "{n} line left out", "{n} lines left out", n = crate::diff::thousands(*count))),
        Detail::Cut { .. } => line.cut_words(),
        _ => None,
    }
}

/// What the way to the whole of what a tool printed says: how many lines it opens to, of how many that were printed
/// when it cannot hold them all.
pub(super) fn all_words(kept: usize, left: usize) -> String {
    if left == 0 {
        tr_f!("Show all {} lines", crate::diff::thousands(kept))
    } else {
        tr_f!("Show {} of {} lines", crate::diff::thousands(kept), crate::diff::thousands(kept + left))
    }
}

/// The way to the whole of what a tool printed or changed, under the lines that its card shows of it, and the way back. A script
/// finds it by a name that says which way it goes, so that the name of the way that is not offered is not there.
pub(super) fn all_control(ix: usize, root: usize, shown: bool, all: bool, words: String, theme: Theme, view: &WeakEntity<ChatView>) -> Option<AnyElement> {
    let (way, other) = if all { ("less", "all") } else { ("all", "less") };
    forget_named(&format!("chat-tool-{other}-{ix}"));
    if !shown {
        forget_named(&format!("chat-tool-{way}-{ix}"));
        return None;
    }
    let key = format!("all-{ix}");
    let toggle = view.clone();
    let control = tool_line_button(("tool-all", ix), theme)
        .lit_shaped(&theme, Lit::Row)
        .child(SharedString::from(words))
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, root, cx)).ok();
        });
    // The card hangs out to the left by `OUTDENT` and its words stand that far in; the control has `S2` of its own round its words, so the room before it is what is left, and its words are in line with them.
    Some(div().w_full().flex().px(px(super::user_box::OUTDENT - S2)).child(named(control, move || format!("chat-tool-{way}-{ix}"))).into_any_element())
}

/// Whether a step of a plan is drawn as the one at work: the agent says it is at it, and the plan is the one of the turn that goes on
/// (`plan_at_work`). A step that was at work when its turn ended, or when the session was told again, is not at work now: it is drawn as the
/// steps that were not taken, as the strip over the field does not stay for it either.
pub(super) fn step_is_at_work(status: StepStatus, plan_at_work: bool) -> bool {
    status == StepStatus::Doing && plan_at_work
}

/// What it means to do, as a list that is ticked off: a card with a head that says how far it has come (a ring, and `2/3`), which
/// shuts and opens. It is shut once all of it is done, when what is left of it is its head.
pub(super) fn plan_row(steps: &[Step], ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
    let percent = done as f64 * 100.0 / steps.len().max(1) as f64;
    let key = format!("plan-{ix}");
    // The plan of the turn that goes on is the one at work: it is open while it has steps to take. The plans before it, and this one once its turn
    // has ended, are a line each (a person can still open them).
    let latest = view
        .read_with(cx, |this, cx| {
            this.terminal.read(cx).chat().is_some_and(|log| {
                let last_plan = if this.render_summary.told == log.told && this.render_summary.len == log.items.len() {
                    this.render_summary.last_plan
                } else {
                    log.plan_at_work()
                };
                last_plan == Some(ix)
            })
        })
        .unwrap_or(true);
    let more = !steps.is_empty();
    // The steps shut of themselves when the last of them is done, and a press opens and shuts them: either way it is a move of `Tempo::OPEN`, as the card of a call or a thought opens, and not
    // the card going from its height to its line in one frame (92 points that every row under it, or over it where the list follows its end, went by at once).
    let (open, moving) = if more { view.read_with(cx, |this, _| this.disclosure(&key, latest && done < steps.len(), widgets::Tempo::OPEN)).unwrap_or((true, None)) } else { (false, None) };
    let toggle = view.clone();
    let head = div()
        .id(("plan", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S2))
        .child(widgets::ring(percent, 16.0, if !steps.is_empty() && done == steps.len() { theme.ok } else { theme.text_dim }))
        // `Plan` and how far it has gone are one line in one size (`THREAD_ROW`): the count was `THREAD_META` beside a word of `THREAD_ROW` and stood on a line of
        // its own; the quiet ink tells it from the word. Named `chat-line-…` for the test that reads that they share a top and a height. The line is the one of a row of work
        // (`rich::TOOL_LINE`, 24), given and not left to the line that the words inherit: at 14 that was the 22.4 of the prose's 1.6, drawn 22.5, half a point off the whole points.
        .child(named(
            div().text_size(px(THREAD_ROW)).line_height(px(rich::TOOL_LINE)).font_weight(crate::theme::medium()).text_color(theme.text).child(tr!("Plan")),
            move || format!("chat-line-plan-title-{ix}"),
        ))
        .child(named(
            div().text_size(px(THREAD_ROW)).line_height(px(rich::TOOL_LINE)).text_color(dim).child(SharedString::from(format!("{done}/{}", steps.len()))),
            move || format!("chat-line-plan-count-{ix}"),
        ))
        .child(div().flex_1())
        .when(more, |this| {
            // A head that opens takes no wash under the pointer (the hand and the chevron, which is always there, say that it opens).
            this.cursor_pointer()
                .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 12.0, theme.text_faint))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                })
        });
    let card = div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .shaped(Form::Card)
        .bg(theme.chip)
        .border_1()
        .border_color(theme.outline_of(crate::theme::over(theme.chip, super::code_blocks::pane(theme))))
        .child(named(head, move || format!("chat-plan-{ix}")))
        .when(open || moving.is_some(), |this| {
            this.child(reveal_whole(named(div().flex().flex_col().gap(px(S1)).px(px(S3)).pb(px(S3)).children(steps.iter().map(|step| {
                let at_work = step_is_at_work(step.status, latest);
                let (mark, color): (AnyElement, _) = match step.status {
                    StepStatus::Done => (glyph(assets::CHECK, 12.0, theme.ok).into_any_element(), dim),
                    _ if at_work => (widgets::dot(theme.working(), 7.0).into_any_element(), theme.text),
                    _ => (div().size(px(7.0)).shaped(Form::Round).border_1().border_color(theme.text_faint).into_any_element(), dim),
                };
                div()
                    .flex()
                    .items_start()
                    .gap(px(S2))
                    .text_size(px(THREAD_ROW))
                    .text_color(color)
                    .when(at_work, |this| this.font_weight(crate::theme::medium()))
                    .child(div().w(px(16.0)).h(px(20.0)).flex_none().flex().items_center().justify_center().child(mark))
                    .child(div().flex_1().min_w_0().child(SharedString::from(step.what.clone())))
            })), move || format!("chat-plan-steps-{ix}")), ("chat-plan-body", ix), moving, widgets::Tempo::OPEN))
        })
        .into_any_element();
    // A plan that its turn left has the door to the work under its card (`plan_door`): `Copy plan` and `Implement in a new Thread`.
    let held = match plan_door::under(ix.to_string(), ix, user_box::TEXT_IN, theme, view, cx) {
        Some(door) => div().w_full().flex().flex_col().gap(px(S1)).child(card).child(door).into_any_element(),
        None => card,
    };
    // The card and its door hang out to the left by `OUTDENT`, as every plate of the Thread does (the box of his words, a command's card, the card of changed files): the card's edge is
    // in line with theirs, and the ring, the words of its head and the door's stand in the column of the prose.
    div().ml(px(-user_box::OUTDENT)).child(held).into_any_element()
}

#[cfg(test)]
mod hostile_tests;
