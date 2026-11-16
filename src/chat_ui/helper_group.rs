//! The helpers that one agent started, in ONE card where it started them (b2057). Before it each helper was a row of its own, `Delegated <what it was sent to do>`,
//! with its steps under it: six helpers were six rows that the eye read one by one, each with a Stop of its own. From three helpers on they are one card, made as the Thread's
//! one card is (`thread_card`): a head that says `Started 6 helpers` while any of them works and `Ran 6 helpers` when none does, with how many work and for how long
//! beside it, `1 failed` the moment one fails (also while the others work), `Stop all` and then `Confirm`, a row for each helper (what it was sent to do, what it
//! does now, its tokens, how it stands), and the ones that are over folded under `2 more done` so that the card does not grow with the work. One or two helpers stay
//! the rows that they were.
//!
//! Which calls are in a card is data of the items alone (`groups`): the calls that began a helper, one after the other in a turn, with nothing between them that has
//! a row of its own (what the helpers themselves do is theirs, and a thought that is not shown or a blank is no break). The card is the row of the FIRST of them, and
//! the others have no row (`later_members`, which `list_slots` reads as it reads the calls of a helper: they are inside), so the card stands where the agent began the
//! first helper and grows as the others come. How a helper stands (`Mood`) is read from its call, never guessed: a call that is still at work in what a session told
//! again was never told to end, and the card says `status unavailable` for it. Nothing here is parsed from words where a key could say it: the group is built from our
//! own event, the call that began a helper, and the state, the title and the count of tokens are what that event and the roster say, so that a key that tells more of
//! them (the list of helpers of a session, a task that runs on) fills the same rows.

use super::rich::{self, begins_a_helper};
use super::rows::face_of;
use super::thread_card::{self, Foot, Head, Row, Seat, ThreadCard};
use super::*;

/// How many helpers a card needs. With one or two the rows stay as they were, each with its steps under it and its own Stop.
pub(super) const FROM: usize = 3;
/// How many rows of a card are in sight before the ones that are over fold under `2 more done`: the helpers at work and the ones that failed are always in sight,
/// and the rest fill what is left of this.
pub(super) const IN_SIGHT: usize = 4;
/// How long the helpers must have been at work before the head says for how long, as the line at the end of the Thread says its time.
const TIME_FROM: Duration = Duration::from_secs(10);
/// The most that what a helper was sent to do is, in chars cut at a whole cluster (the box cuts it again where the pane has less room).
const TITLE_MOST: usize = 80;
/// The most that what a helper does now, or why it failed, is, in chars cut at a whole cluster: a bound against a huge text only. Where the row has less room the box
/// ends the words with an ellipsis, so that a reason is never cut in the middle of a word with nothing to say that it goes on.
const DOING_MOST: usize = 160;

// ---- who is in a card --------------------------------------------------------------------------------------------------------

/// The groups of helpers in `items` from `from` up to `until` (the places `from..until`), each as the places of its calls in order, where there are `FROM` or more
/// of them. A group goes on over what the helpers do themselves (the calls that are steps of a call: `tree`), over a thought and over a blank, which have no row
/// between two helpers that is worth a card of its own, and ends at anything else: what the agent says, a call of its own, a question, the end of the turn, what the
/// person says.
pub(super) fn groups(items: &[Item], tree: &chat_tools::Tree, from: usize, until: usize) -> Vec<Vec<usize>> {
    let mut found: Vec<Vec<usize>> = Vec::new();
    let mut now: Vec<usize> = Vec::new();
    let close = |now: &mut Vec<usize>, found: &mut Vec<Vec<usize>>| {
        if now.len() >= FROM {
            found.push(std::mem::take(now));
        } else {
            now.clear();
        }
    };
    for (at, item) in items.iter().enumerate().take(until).skip(from) {
        match item {
            Item::Tool(_) if tree.parent(at).is_some() => {}
            Item::Tool(tool) if begins_a_helper(tool) => now.push(at),
            Item::Thought(_) => {}
            Item::Said(text) if text.trim().is_empty() => {}
            _ => close(&mut now, &mut found),
        }
    }
    close(&mut now, &mut found);
    found
}

/// The places that the turn of the item at `at` takes: from after the last message of the person before it (a message that waits is no turn's beginning) to the next
/// message of the person.
fn turn_of(items: &[Item], at: usize) -> (usize, usize) {
    let is_a_turn_start = |item: &Item| matches!(item, Item::User { queued: false, .. });
    let from = items[..at.min(items.len())].iter().rposition(is_a_turn_start).map_or(0, |user| user + 1);
    let until = items.iter().enumerate().skip(at + 1).find_map(|(place, item)| is_a_turn_start(item).then_some(place)).unwrap_or(items.len());
    (from, until)
}

/// The places of the helpers of the card that the call at `at` is the FIRST of; none where it is no card's first (it is alone, or one of one or two, or a later member
/// of a card, or a step of another call).
pub(super) fn group_of(items: &[Item], tree: &chat_tools::Tree, at: usize) -> Option<Vec<usize>> {
    if !matches!(items.get(at), Some(Item::Tool(tool)) if begins_a_helper(tool)) || tree.parent(at).is_some() {
        return None;
    }
    let (from, until) = turn_of(items, at);
    groups(items, tree, from, until).into_iter().find(|group| group.first() == Some(&at))
}

/// For each item from `from` on (the first of the tail first), whether it is a later member of a card: it has no row, the card is the row of the first of them.
/// `list_slots` reads it as it reads the calls that are steps of another (`Tree::parent`), for a tail that begins at a turn's start.
pub(super) fn later_members(items: &[Item], tree: &chat_tools::Tree, from: usize) -> Vec<bool> {
    let mut later = vec![false; items.len().saturating_sub(from)];
    for group in groups(items, tree, from, items.len()) {
        for place in group.into_iter().skip(1) {
            later[place - from] = true;
        }
    }
    later
}

// ---- how a helper stands -----------------------------------------------------------------------------------------------------

/// How one helper of a card stands, read from its call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mood {
    Working,
    Done,
    Failed,
    /// Stopped: the turn's Stop ended it, or this window sent the stop of that helper.
    Stopped,
    /// A call that is at work in what a session told again, and was never told to end: whether it works is not known, and a guess would be a lie either way.
    Unreadable,
}

impl Mood {
    /// `state` is the call's state as the tree reads it (`Tree::state`), `told_again` whether the call was told again from a session's history, and `stopped` whether
    /// this window sent the stop of that helper.
    pub(super) fn of(state: ToolState, told_again: bool, stopped: bool) -> Mood {
        match state {
            ToolState::Running if stopped => Mood::Stopped,
            ToolState::Running if told_again => Mood::Unreadable,
            ToolState::Running => Mood::Working,
            ToolState::Done => Mood::Done,
            ToolState::Failed => Mood::Failed,
            ToolState::Stopped => Mood::Stopped,
        }
    }
}

/// The rows of a card in sight and the rows that are folded, as places of `moods`: the helpers at work first, then the ones that failed, then the rest, each in the
/// order that the agent began them. Everything that works and everything that failed is in sight; the rest fill what is left of `most` rows (`IN_SIGHT`), and what is
/// left of them is folded under one row.
pub(super) fn arrange(moods: &[Mood], most: usize) -> (Vec<usize>, Vec<usize>) {
    let at = |wanted: fn(Mood) -> bool| -> Vec<usize> { moods.iter().enumerate().filter(|(_, mood)| wanted(**mood)).map(|(place, _)| place).collect() };
    let mut sight = at(|mood| mood == Mood::Working);
    sight.extend(at(|mood| mood == Mood::Failed));
    let rest = at(|mood| !matches!(mood, Mood::Working | Mood::Failed));
    let room = most.saturating_sub(sight.len());
    sight.extend(rest.iter().copied().take(room));
    (sight, rest.into_iter().skip(room).collect())
}

/// What the head of a card says: the title, the small states after it, and the quiet words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HeadWords {
    pub title: String,
    /// `1 failed` (at once, while the others work) and `status unavailable` where a state could not be read.
    pub states: Vec<String>,
    /// How many work and for how long, after a dot: `2 working`, `12s`.
    pub note: Option<String>,
}

impl HeadWords {
    /// What a script reads the head by: every word of it, one after the other.
    pub(super) fn said(&self) -> String {
        let mut said = vec![self.title.clone()];
        said.extend(self.states.iter().cloned());
        said.extend(self.note.iter().cloned());
        said.join(" ")
    }
}

/// The head of a card of `total` helpers, `working` of them at work, `failed` of them failed, `unreadable` of them with a state that could not be read, and the time
/// they have been at work once it is worth saying. The title says it in the past tense of a run that is on or over: `Started 6 helpers` while any works, `Ran 6 helpers` when none does.
pub(super) fn head_words(total: usize, working: usize, failed: usize, unreadable: usize, time: Option<&str>) -> HeadWords {
    let title = if working > 0 { tr_n!(total, "Started {n} helper", "Started {n} helpers") } else { tr_n!(total, "Ran {n} helper", "Ran {n} helpers") };
    let mut states = Vec::new();
    if failed > 0 {
        states.push(tr_f!("{n} failed", n = failed));
    }
    if unreadable > 0 {
        states.push(tr!("status unavailable").to_string());
    }
    let mut note = Vec::new();
    if working > 0 {
        note.push(tr_f!("{n} working", n = working));
    }
    note.extend(time.map(str::to_string));
    HeadWords { title, states, note: (!note.is_empty()).then(|| note.join(" \u{b7} ")) }
}

/// What the row of a helper says at its right edge of how it stands.
fn mood_words(mood: Mood) -> &'static str {
    match mood {
        Mood::Working => tr!("Working"),
        Mood::Done => tr!("Done"),
        Mood::Failed => tr!("Failed"),
        Mood::Stopped => tr!("Stopped"),
        Mood::Unreadable => tr!("status unavailable"),
    }
}

/// `reading src/parse.rs`: what a helper does now in the quiet ink, in lower case so that it reads as a continuation of the name before it (`Reading src/parse.rs` is what
/// its row would say).
fn lowered(words: &str) -> String {
    let mut chars = words.chars();
    match chars.next() {
        Some(first) if first.is_ascii_uppercase() => format!("{}{}", first.to_ascii_lowercase(), chars.as_str()),
        _ => words.to_string(),
    }
}

/// What the helper at `at` does now: the last of its steps that is at work, in the words of that call's row.
fn doing_now(items: &[Item], tree: &chat_tools::Tree, at: usize) -> Option<String> {
    tree.steps(at).iter().rev().find_map(|step| match items.get(*step) {
        Some(Item::Tool(child)) if !chat_tools::is_words(&child.kind) && tree.state(items, *step) == ToolState::Running => {
            let (verb, said) = chat_tools::words(child, ToolState::Running);
            Some(lowered(&if said.is_empty() { verb } else { format!("{verb} {said}") }))
        }
        _ => None,
    })
}

// ---- what a card reads ---------------------------------------------------------------------------------------------------------

/// One helper of a card, as the window reads it.
struct Member {
    at: usize,
    /// The id by which the agent knows the helper where it takes a stop of each (`PARENT:HELPER`), and its kind for the note of that stop.
    sub: String,
    kind: String,
    title: String,
    mood: Mood,
    /// What it does now, how many calls it made, or why it failed: one quiet piece of words, or none.
    doing: String,
    tokens: Option<u64>,
    /// The agent takes the stop of this helper alone.
    alone: bool,
}

/// What a card is made of, read once for a frame.
struct Plan {
    who: String,
    members: Vec<Member>,
    time: Option<Duration>,
    steerable: bool,
}

/// The id by which the agent knows a helper: what follows the last colon of the id of its call (`PARENT:HELPER`), or the id itself.
fn sub_of(tool: &Tool) -> &str {
    tool.id.rsplit_once(':').map_or(tool.id.as_str(), |(_, sub)| sub)
}

/// The card of the call at `ix`, read from the Thread.
fn read_plan(this: &ChatView, ix: usize, cx: &App) -> Option<Plan> {
    let log = this.terminal.read(cx).chat()?;
    let places = group_of(&log.items, &this.tree, ix)?;
    let mut members = Vec::with_capacity(places.len());
    let mut longest = Duration::ZERO;
    for at in places {
        let Some(Item::Tool(tool)) = log.items.get(at) else { continue };
        let sub = sub_of(tool).to_string();
        let state = this.tree.state(&log.items, at);
        let mood = Mood::of(state, at < log.history, this.cancelled_subagents.contains(&sub));
        // A helper that was sent with no words of its own on the call (`Task`) is told by the first line of what it was given to do.
        let title = rich::delegated_title(&tool.title)
            .or_else(|| log.assigned.get(&tool.id).and_then(|text| text.lines().map(str::trim).find(|line| !line.is_empty())).map(str::to_string))
            .unwrap_or_else(|| tr!("a subagent").to_string());
        let doing = match mood {
            Mood::Working => doing_now(&log.items, &this.tree, at).unwrap_or_default(),
            Mood::Done => Some(this.tree.family(&log.items, at).calls).filter(|calls| *calls > 0).map(chat_tools::calls_words).unwrap_or_default(),
            Mood::Failed => rich::why_of(&tool.details).unwrap_or_default(),
            Mood::Stopped | Mood::Unreadable => String::new(),
        };
        let tokens = log.subagents.iter().find(|roster| roster.id == sub).and_then(|roster| roster.glance.as_ref()).map(|glance| glance.tokens).filter(|tokens| *tokens > 0);
        longest = longest.max(this.took.get(&at).map(|took| took.how_long()).unwrap_or_default());
        members.push(Member {
            at,
            alone: log.can_steer_subagents && tool.id.contains(':'),
            kind: tool.agent.clone().unwrap_or_else(|| "subagent".to_string()),
            title: crate::graphemes::head(&title, TITLE_MOST).to_string(),
            doing: crate::graphemes::head(&doing, DOING_MOST).to_string(),
            sub,
            mood,
            tokens,
        });
    }
    (members.len() >= FROM).then(|| Plan { who: log.author_of(ix).to_string(), members, time: (longest >= TIME_FROM).then_some(longest), steerable: log.can_steer_subagents })
}

/// What tells the card that stands at `at` from what it was, for the signature of its row: the row is as tall as every helper in it says (what it was sent to do, how
/// it stands, what it does now), and is measured again when any of them changes. Zero where `at` is no card's first.
pub(super) fn digest(log: &chat::ChatLog, tree: &chat_tools::Tree, at: usize) -> u64 {
    let Some(places) = group_of(&log.items, tree, at) else { return 0 };
    let mut hasher = DefaultHasher::new();
    for place in places {
        let Some(Item::Tool(tool)) = log.items.get(place) else { continue };
        (place, &tool.title, &tool.args, &tool.agent, tree.state(&log.items, place) as u8, tree.signature(&log.items, place)).hash(&mut hasher);
        let sub = sub_of(tool);
        log.subagents.iter().find(|roster| roster.id == sub).and_then(|roster| roster.glance.as_ref()).map(|glance| glance.tokens).hash(&mut hasher);
        log.assigned.get(&tool.id).map(String::len).hash(&mut hasher);
        (place < log.history).hash(&mut hasher);
    }
    hasher.finish()
}

// ---- the card --------------------------------------------------------------------------------------------------------------------

/// The mark of a helper's row: a quiet dot for what works (the line at the end of the Thread is the one place that moves for the work), the check of what is done,
/// a cross for what failed, and a faint dot for what was stopped or cannot be read.
fn mark_of(mood: Mood, theme: Theme) -> AnyElement {
    match mood {
        Mood::Working => widgets::dot(theme.working(), 7.0).into_any_element(),
        Mood::Done => glyph(assets::CHECK, crate::controls::ICON_SMALL, theme.ok).into_any_element(),
        Mood::Failed => glyph(assets::CLOSE, crate::controls::ICON_SMALL, theme.danger).into_any_element(),
        Mood::Stopped | Mood::Unreadable => widgets::dot(theme.text_faint, 7.0).into_any_element(),
    }
}

/// The pile that stands in the room of the head's sign: the front card is the face of the agent and the plain cards behind it say that there are more of them, as the
/// list of tabs says it of the panes of a tab (`mark::stack`). It is as wide as that room (`thread_card::SIGN`, a test says so), so that the title stands where the title
/// of every other head stands: three faces side by side were twice as wide, stood out of the room on both sides and lay over the first letter of the title.
pub(super) const PILE: crate::mark::stack::Shape = crate::mark::stack::Shape { w: 12.0, h: 12.0, peek: 2.0 };

/// The pile of a card of `plan`, in the face of the first helper's own kind where that names an agent that has a mark, else of the agent that started them (they are its
/// helpers). A script knows it as `chat-helpers-pile-N`.
fn stacked(ix: usize, plan: &Plan, theme: Theme) -> AnyElement {
    let who = plan.members.first().filter(|member| crate::mark::auto_logo(&member.kind).is_some()).map_or(plan.who.as_str(), |member| member.kind.as_str());
    let pile = crate::mark::stack::stack(PILE, plan.members.len(), |slot| {
        if slot.depth == 0 {
            widgets::brand_card_in(slot.place, crate::mark::auto_rgb(who), face_of(who), None, true, theme).into_any_element()
        } else {
            crate::mark::stack::blank(slot.place, theme).into_any_element()
        }
    });
    named(pile, move || format!("chat-helpers-pile-{ix}")).into_any_element()
}

/// The words at the right edge of a row: what the helper does now, its tokens in the mono font, and how it stands.
fn figures_of(member: &Member, theme: Theme, mono: &SharedString) -> Div {
    let dim = dim(theme);
    let ink = if member.mood == Mood::Failed { red(theme) } else { dim };
    div()
        .flex_none()
        .max_w(relative(0.6))
        .flex()
        .items_center()
        .gap(px(thread_card::GAP))
        .text_size(px(thread_card::FIGURE))
        .text_color(dim)
        .when(!member.doing.is_empty(), |this| this.child(div().min_w_0().truncate().child(SharedString::from(member.doing.clone()))))
        .children(member.tokens.map(|tokens| div().flex_none().font_family(mono.clone()).child(SharedString::from(crate::acp::omp_rpc::compact_tokens(tokens)))))
        .child(div().flex_none().text_color(ink).child(mood_words(member.mood)))
}

/// The card of the helpers that begin at the call `ix`, where it is the first of `FROM` or more (`group_of`): the Thread's one card (`thread_card::ThreadCard`: the
/// frame, the pitch of the rows and the sizes of the words are the card's, and this says only what is in them). None where the call is no card's first, which is then
/// drawn as the row that it has always been.
pub(super) fn card(ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let plan = view.read_with(cx, |this, cx| read_plan(this, ix, cx)).ok().flatten()?;
    let seat = Seat::Thread;
    let dim = dim(theme);
    let moods: Vec<Mood> = plan.members.iter().map(|member| member.mood).collect();
    let count = |wanted: Mood| moods.iter().filter(|mood| **mood == wanted).count();
    let (working, failed, unreadable) = (count(Mood::Working), count(Mood::Failed), count(Mood::Unreadable));
    let time = plan.time.map(crate::elapsed::took);
    let words = head_words(moods.len(), working, failed, unreadable, time.as_deref());
    let shut_key = format!("helpers-shut-{ix}");
    let shut = view.read_with(cx, |this, _| this.is_open(&shut_key, false)).unwrap_or(false);
    // The ask of `Stop all` is kept for as many helpers as it was asked about: one more that comes asks again.
    let (more_key, stop_key) = (format!("helpers-more-{ix}"), format!("helpers-stop-{ix}-{}", moods.len()));
    let (more_open, moving) = view.read_with(cx, |this, _| this.disclosure(&more_key, false, thread_card::EASE)).unwrap_or((false, None));
    let asked = view.read_with(cx, |this, _| this.is_open(&stop_key, false)).unwrap_or(false);
    let stop_of = |name: &str| view.read_with(cx, |this, cx| this.stop_handle(name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let (sight, folded) = arrange(&moods, IN_SIGHT);

    // `Stop all`, and then `Confirm` in its place: what is stopped is more than one thing, so it is asked once more. Where the agent takes the stop of each helper and
    // every helper at work can be told alone, each is stopped and the turn goes on; where it cannot, the stop is the turn's, as the Stop at the field is.
    let stop_all = (working > 0).then(|| {
        let each: Vec<(String, String)> = plan.members.iter().filter(|member| member.mood == Mood::Working).map(|member| (member.sub.clone(), member.kind.clone())).collect();
        let alone = plan.steerable && plan.members.iter().filter(|member| member.mood == Mood::Working).all(|member| member.alone);
        let (view, key) = (view.clone(), stop_key.clone());
        let (label, name) = if asked { (tr!("Confirm"), format!("chat-helpers-stop-confirm-{ix}")) } else { (tr!("Stop all"), format!("chat-helpers-stop-all-{ix}")) };
        let shown = name.clone();
        named(
            thread_card::action(("helpers-stop", ix), name, label, if asked { red(theme) } else { dim }).on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| {
                    this.toggle(&key, ix, cx);
                    if asked {
                        this.stop_helpers(each.clone(), alone, cx);
                    }
                })
                .ok();
            }),
            move || shown.clone(),
        )
        .into_any_element()
    });

    let row_of = |place: usize| -> Row {
        let member = &plan.members[place];
        let at = member.at;
        let key = format!("helper-open-{at}");
        let open = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
        let toggle = view.clone();
        let name = format!("chat-helper-row-{ix}-{place}");
        let row = Row::new(("helper-row", at))
            .sign(mark_of(member.mood, theme))
            .name(member.title.clone())
            .figures(figures_of(member, theme, mono))
            .lit(open)
            .press(move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
            })
            .stop(stop_of(&name), name.clone())
            .mark(name);
        // What a helper did is under its row when it is pressed open, as it was under the row that a helper had.
        match open.then(|| rich::helper_steps(at, ix, theme, mono, view, cx)).flatten() {
            Some(body) => row.under(named(div().w_full().child(body), move || format!("chat-helper-body-{at}"))),
            None => row,
        }
    };

    let toggle = view.clone();
    let key = shut_key.clone();
    let head = Head::new(("helpers", ix), words.title.clone())
        .sign(stacked(ix, &plan, theme))
        .mark(format!("chat-helpers-says-{}", crate::probe::slug(&words.said(), || "helpers".to_string())))
        .title_mark(format!("chat-helpers-title-{ix}"))
        .actions(stop_all)
        .press(
            move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
            },
            widgets::tip_of(if shut { tr!("Show the helpers") } else { tr!("Hide the helpers") }.to_string(), None, theme),
        );
    let head = words.states.iter().enumerate().fold(head, |head, (n, state)| {
        let ink = if n == 0 && failed > 0 { red(theme) } else { dim };
        head.chip(div().flex_none().text_size(px(thread_card::FIGURE)).text_color(ink).child(SharedString::from(state.clone())))
    });
    let head = match words.note.clone() {
        Some(note) => head.note(note),
        None => head,
    };

    let mut card = ThreadCard::new(seat, theme).named(format!("chat-helpers-{ix}")).head(head);
    if !shut {
        // The ones that are over and do not fit are one row that lists them in place (`Show 8 more` of the card of the files: the same glide).
        let glided = if more_open || moving.is_some() { folded.len() } else { 0 };
        card = card.rows(sight.iter().map(|place| row_of(*place))).glide(folded.iter().take(glided).map(|place| row_of(*place)), moving, ("helpers-more-reveal", ix));
        if !folded.is_empty() && !more_open {
            let all_done = folded.iter().all(|place| moods[*place] == Mood::Done);
            let toggle = view.clone();
            let key = more_key.clone();
            let name = format!("chat-helpers-more-{ix}");
            let words = if all_done { tr_f!("{n} more done", n = folded.len()) } else { tr_f!("{n} more", n = folded.len()) };
            card = card.foot(Foot::new().more(
                Row::new(("helpers-more", ix))
                    .sign(glyph(assets::MORE, crate::controls::ICON_SMALL, theme.text_faint))
                    .name(words)
                    .press(move |_: &ClickEvent, _, cx| {
                        let key = key.clone();
                        toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                    })
                    .stop(stop_of(&name), name.clone())
                    .mark(name),
            ));
        }
    }
    Some(card.element())
}

impl ChatView {
    /// The second press of `Stop all`: where the agent takes the stop of each helper and every helper at work can be told alone (`alone`), each of `each` (the id by which
    /// the agent knows it, and its kind) is stopped and the turn goes on; where it cannot, the stop is the turn's, which ends what the agent began with it, as the Stop at
    /// the field does (`stop`).
    pub(super) fn stop_helpers(&mut self, each: Vec<(String, String)>, alone: bool, cx: &mut Context<Self>) {
        if alone && self.can_steer_subagents(cx) {
            for (id, kind) in each {
                self.cancel_subagent(id, kind, cx);
            }
        } else {
            self.stop(cx);
        }
        cx.notify();
    }
}
