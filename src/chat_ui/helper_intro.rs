//! The Thread of a helper says whose helper it is (b2070). An agent that another agent started opens on that agent's prompt, which carries its mark in front of its
//! words (`control::tagged`, read back by `control::untagged`): where the Thread used to open with the person's own box under a small head, it now opens with a quiet
//! line `Helper of Claude Code` and the brief as a card of the Thread's one card (`thread_card`, `Brief from Claude Code`, cut where it is long and opened by its head), and
//! each answer that the helper gives ends with `Delivered to Claude Code` and the time of the answer. Nothing is read from the words of the brief or of the answer: the mark is the
//! one fact, and a Thread whose first words are a person's own has none of this. A later prompt of the same agent keeps the head over its box that it had.

use super::rows::face_of;
// How a sender is called is said once, where the head over a later prompt of the same agent says it (`rows::sender_head`).
pub(super) use super::rows::sender_name;
use super::thread_card::{self, Head, Seat, ThreadCard};
use super::*;

/// The agent that sent the first prompt of the Thread, and where that prompt is, when it carries the mark of one: the Thread is a helper's. The first prompt that a
/// person did not leave waiting is the one that began the Thread. An agent that the person asked for as a tab (`agent start --tab`) has the mark of its starter
/// too, saying so (`Sender::tab`): it is no helper, so it has no Manager here, and its first prompt is drawn as any later prompt of an agent is.
pub(super) fn manager_of(items: &[Item]) -> Option<(usize, String)> {
    let (at, text) = first_prompt(items)?;
    let sender = crate::control::untagged(text).filter(|sender| !sender.tab)?;
    Some((at, sender_name(&sender)))
}

/// The first prompt that a person did not leave waiting, and where it is: the one that began the Thread.
fn first_prompt(items: &[Item]) -> Option<(usize, &str)> {
    items.iter().enumerate().find_map(|(at, item)| match item {
        Item::User { text, queued: false, .. } => Some((at, text.as_str())),
        _ => None,
    })
}

/// Whether the Thread began on the prompt of an agent that started it as a tab for the person: nothing in it says that it is a helper, a later prompt of the same
/// agent included.
fn began_as_a_tab(items: &[Item]) -> bool {
    first_prompt(items).and_then(|(_, text)| crate::control::untagged(text)).is_some_and(|sender| sender.tab)
}

/// Whether the item at `at` is the prompt that opens a helper's Thread.
pub(super) fn opens(items: &[Item], at: usize) -> bool {
    manager_of(items).is_some_and(|(first, _)| first == at)
}

/// The agent that the turn ended by the footer at `footer` was asked by, when its prompt carries the mark of one and the turn ended well: its answer is what was
/// delivered to it. None for a turn that a person asked, and for a turn that did not end well, which delivered nothing.
pub(super) fn delivered_to(items: &[Item], footer: usize) -> Option<String> {
    if !matches!(items.get(footer), Some(Item::Footer { how: How::Fine, .. })) || began_as_a_tab(items) {
        return None;
    }
    let prompt = items[..footer].iter().rposition(|item| matches!(item, Item::User { queued: false, .. }))?;
    let Item::User { text, .. } = &items[prompt] else { return None };
    let sender = crate::control::untagged(text).filter(|sender| !sender.tab)?;
    Some(sender_name(&sender))
}

/// The words in front of the agent's name in the line that opens the Thread: `Helper of`, and then the name as its own chip (`name_chip`), which is a door to the
/// agent's pane where the pane is still in the window.
pub(super) fn helper_of_words() -> &'static str {
    tr!("Helper of")
}

/// The title of the brief's card: `Brief from Claude Code`.
pub(super) fn brief_words(name: &str) -> String {
    tr_f!("Brief from {name}", name = name)
}

/// The last line of an answer: `Delivered to Claude Code`, a dot and the time of the answer (`14:02`), and no more than the first words where the time is not known.
pub(super) fn delivered_words(name: &str, stamp: Option<&str>) -> String {
    let delivered = tr_f!("Delivered to {name}", name = name);
    match stamp {
        Some(stamp) if !stamp.is_empty() => format!("{delivered} \u{b7} {stamp}"),
        _ => delivered,
    }
}

/// The opening of a helper's Thread, in the place of its first prompt: the line that says whose helper it is, and under it the brief, a card of the Thread's one card.
/// A brief of more than three and a half lines is cut where the box of a person's words is (`user_box::user_fold`, `CUT_HEIGHT`), fades into the card's ground, and
/// opens and shuts by a press on the head; open, it is no taller than the words of an open message of his and scrolls its own lines (`open_box`). `words` is the prompt without its mark. A script knows the line as `chat-helper-of-N-claude-code` (the name in it is
/// `chat-sender-N-claude-code`, as the head over a later prompt of the same agent is), the card as `chat-brief-N` and what its head says as
/// `chat-brief-says-brief-from-claude-code`.
pub(super) fn opening(ix: usize, sender: &crate::control::Sender<'_>, words: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let name = sender_name(sender);
    let seat = Seat::Thread;
    let known = crate::probe::slug(&name, || "agent".to_string());
    let line = named(
        div()
            .w_full()
            .h(px(20.0))
            .flex()
            .items_center()
            .gap(px(S1))
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .child(div().flex_none().child(helper_of_words()))
            .child(name_chip(ix, sender, theme, view, cx)),
        move || format!("chat-helper-of-{ix}-{known}"),
    );
    let title = brief_words(&name);
    let says = crate::probe::slug(&title, || "brief".to_string());
    let key = user_box::key(ix);
    let cut = user_box::user_fold(words);
    let shut = cut && !view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
    let ground = seat.ground(theme);
    let held = view.read_with(cx, |this, _| this.his_selected(ix)).ok().flatten();
    let spoken = div()
        .relative()
        .w_full()
        .px(px(thread_card::SIDE))
        .pt(px(S1))
        .pb(px(S2))
        .text_size(px(PROSE))
        .line_height(relative(PROSE_LINE))
        .text_color(theme.text)
        .whitespace_normal()
        .when(shut, |this| this.max_h(px(user_box::CUT_HEIGHT)).overflow_hidden())
        .child(selection::HisWords::new(ix, SharedString::from(words.trim_end().to_string()), held, theme.term.selection, view.clone()))
        .when(shut, |this| {
            let clear = gpui_kit::Hsla { a: 0.0, ..ground };
            this.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(user_box::FADE))
                    .bg(gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(clear, 0.0), gpui_kit::linear_color_stop(ground, 1.0))),
            )
        });
    // A brief that is open and holds more than `user_box::OPEN_MOST` scrolls its own lines inside the card, as the words of an open message of his do (`open_box`), with the wheel its own first
    // and the soft edges where the lines go on; one that is shut again is taken back to its first line (b3793).
    if shut {
        view.read_with(cx, |this, _| this.nested.rest(ix)).ok();
    }
    let scroll = if cut && !shut { view.read_with(cx, |this, _| this.nested.handle(ix)).ok() } else { None };
    let spoken: AnyElement = match scroll {
        Some(handle) => div()
            .relative()
            .w_full()
            .child(open_box::scrolling(ix, spoken.into_any_element(), handle.clone(), view.clone()))
            .child(open_box::edges(ix, handle, ground, None))
            .into_any_element(),
        None => spoken.into_any_element(),
    };
    let mut head = Head::new(("brief", ix), title).mark(format!("chat-brief-says-{says}"));
    if cut {
        let toggle = view.clone();
        head = head.press(
            move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
            },
            widgets::tip_of(if shut { tr!("Show the whole brief") } else { tr!("Show less") }.to_string(), None, theme),
        );
    }
    let card = ThreadCard::new(seat, theme).named(format!("chat-brief-{ix}")).head(head).parts([spoken]).element();
    div().w_full().flex().flex_col().gap(px(S1)).child(line).child(card).into_any_element()
}

/// The agent that the Thread is a helper of, as a face and a name on the line that opens it, known by the name that the head over a prompt of that agent has
/// (`chat-sender-N-claude-code`, `rows::sender_head`) so that what a script and a person did with that head still works: while the agent's pane is in the window it is a
/// button that opens it (`Open Claude Code`, `ChatEvent::FamilyOpen`, the door that every other name of a helper or a lead is), and a pane that is gone leaves the words.
fn name_chip(ix: usize, sender: &crate::control::Sender<'_>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let who = sender_name(sender);
    let probe = format!("chat-sender-{ix}-{}", crate::probe::slug(&who, || "agent".to_string()));
    let pane = sender.pane;
    let chip = div()
        .h(px(20.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(S2))
        .child(widgets::disc(16.0, crate::mark::auto_rgb(&who), face_of(&who), None, theme))
        .child(div().text_size(px(THREAD_META)).font_weight(FontWeight::MEDIUM).text_color(dim(theme)).child(SharedString::from(who.clone())));
    if !view.read_with(cx, |this, cx| this.pane_is_there(pane, cx)).unwrap_or(false) {
        return named(chip, move || probe).into_any_element();
    }
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&probe, cx)).unwrap_or_else(|_| cx.focus_handle());
    let asked = view.clone();
    let button = chip
        .id(("helper-of", ix))
        .cursor_pointer()
        // The name keeps its quiet ink; what shows that it can be pressed is the line under it while the pointer is on it.
        .hover(|style| style.underline())
        .tooltip(widgets::tip_of(tr_f!("Open {name}", name = who), None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            asked.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane))).ok();
        });
    let shown = probe.clone();
    named(crate::controls::key_stop(button, &handle, probe, &theme), move || shown.clone()).into_any_element()
}

/// The last line of a helper's answer: where it went, in the small grey words of the other lines that end a turn, with the arrow that leaves. A script knows it as
/// `chat-delivered-N-claude-code`.
pub(super) fn delivered_line(ix: usize, name: &str, stamp: Option<&str>, theme: Theme) -> AnyElement {
    let known = crate::probe::slug(name, || "agent".to_string());
    named(
        div()
            .w_full()
            .min_h(px(24.0))
            .flex()
            .items_center()
            .gap(px(S1))
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .child(glyph(assets::OPEN, crate::controls::ICON_SMALL, theme.text_faint))
            .child(SharedString::from(delivered_words(name, stamp))),
        move || format!("chat-delivered-{ix}-{known}"),
    )
    .into_any_element()
}
