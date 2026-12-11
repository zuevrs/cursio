//! The approval of a plan, answered in the field (b2058, `N02`). The agent has written a plan and asks to approve it: the card over the field says what the plan is
//! (`Plan ready · 8 steps · 3 risks`) and holds two buttons, `Keep planning` (the question is let go and the agent plans on) and `Implement` with an arrow beside it (the
//! plan is approved; the arrow opens `Implement here`, `Implement in a new Thread` and `Copy plan`). The field under the card takes the rest: Return on an empty field is
//! `Implement`, and words in it tell the agent what to change (the question is let go and the words go on as a steer, as for every question that waits). The plan itself stays
//! a card of the Thread: the plan well of this card where the agent did not say it above, and the line that an answered plan leaves is the one it had.
//!
//! Nothing here changes what is sent: the buttons are the permission's own (`Act::Reject`, `Act::Allow`, `Act::Always`) and keep their names, their keys and their ring; what
//! is new is their words, the head, and the arrow. What is decided is plain functions with tests (`applies`, `facts`, `head`, `dress`).

use super::*;
use crate::chat_ui::plan_door;
use gpui_kit::component::button::Button;
use crate::design::{Form, Shaped};
use crate::graphemes;

/// How wide the arrow beside `Implement` is, in points: a square of the buttons' height, so that it reads as a part of the button and not as a button of its own.
const ARROW_W: f32 = 28.0;

/// What a plan says of itself, for the head of the card: how many steps it has and how many risks it names. A count of nothing is not said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    pub steps: usize,
    pub risks: usize,
}

/// Whether the card of this ask is the approval of a plan that is answered in the field: the agent asks to allow a call that carries a plan (`Shape::plan`), or asks in its
/// own words to accept one (the kind `Plan`: Cursor Agent's `create_plan`, a plan that Antigravity wrote as a file), with buttons, and nothing was answered yet. A sign-in and a
/// question with rows are never it, and a plan that no words were told of is the card it was.
pub(crate) fn applies(ask: &Ask, foot: &Foot) -> bool {
    matches!(ask.what, AskKind::Permission | AskKind::Plan) && ask.answer.is_none() && plan_door::asks_a_plan(ask) && matches!(foot, Foot::Permit { .. })
}

/// How far a line is indented, in spaces (a tab counts as four).
fn indent(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// Whether a line opens or closes a fence of code: what is inside one is no heading and no step.
fn is_fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// The words of a line that is a bullet or a number of a list, the mark taken off. None for any other line.
fn item_words(line: &str) -> Option<&str> {
    let line = line.trim_start();
    for mark in ["- ", "* ", "\u{2022} ", "+ "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return Some(rest.trim());
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 3 {
        return None;
    }
    let rest = &line[digits..];
    rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")).map(str::trim)
}

/// The words of a line that is a heading, with its marks taken off: a line of `#`s, a line of bold words alone, or a short line that ends in a colon. None for any
/// other line, and for an item of a list, whatever it ends in.
fn heading_words(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() || item_words(line).is_some() {
        return None;
    }
    let bare = |words: &str| words.trim().trim_matches('*').trim().trim_end_matches(':').trim().trim_matches('*').trim().to_string();
    if let Some(rest) = line.strip_prefix('#') {
        return Some(bare(rest.trim_start_matches('#')));
    }
    if line.len() > 4 && line.starts_with("**") && (line.ends_with("**") || line.ends_with("**:")) {
        return Some(bare(line));
    }
    (line.ends_with(':') && line.chars().count() <= 40).then(|| bare(line))
}

/// Whether the words of a heading say risks: `Risks`, `Risk`, `Risks and open questions`.
fn says_risks(words: &str) -> bool {
    words.to_lowercase().starts_with("risk")
}

/// Whether the words of a heading say a step: `Step 3`, `Step 3: Split it`, `Phase 2`, `3. Split it`.
fn says_step(words: &str) -> bool {
    let lower = words.to_lowercase();
    let after = lower.strip_prefix("step ").or_else(|| lower.strip_prefix("phase ")).unwrap_or(&lower);
    after.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// How many steps the plan names where its rows are not read (`plan_steps::read` leaves a plan whose steps are headings): the headings that say a step, else the
/// numbered items of the list at the left edge, outside what the risks hold.
fn counted_steps(plan: &str) -> usize {
    let (mut headed, mut numbered) = (0, 0);
    let (mut fenced, mut risks) = (false, false);
    for line in plan.lines() {
        if is_fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if let Some(words) = heading_words(line) {
            risks = says_risks(&words);
            if !risks && says_step(&words) {
                headed += 1;
            }
            continue;
        }
        let digits = line.trim_start().chars().next().is_some_and(|c| c.is_ascii_digit());
        if !risks && digits && indent(line) <= 1 && item_words(line).is_some() {
            numbered += 1;
        }
    }
    if headed > 0 { headed } else { numbered }
}

/// How many risks the plan lists: the items of the list under the first heading that says risks, up to the next heading.
fn counted_risks(plan: &str) -> usize {
    let (mut fenced, mut inside, mut count) = (false, false, 0);
    for line in plan.lines() {
        if is_fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if let Some(words) = heading_words(line) {
            if inside {
                break;
            }
            inside = says_risks(&words);
            continue;
        }
        if inside && indent(line) <= 1 && item_words(line).is_some() {
            count += 1;
        }
    }
    count
}

/// What the plan says of itself. The steps are the rows that the card reads out of it (`plan_steps::read`), or the headings and numbers that say them where it does
/// not read it; the risks are the items under its heading of risks.
pub(crate) fn facts(plan: &str) -> Facts {
    let steps = plan_steps::read(plan).map(|read| read.steps.len()).filter(|count| *count > 0).unwrap_or_else(|| counted_steps(plan));
    Facts { steps, risks: counted_risks(plan) }
}

/// The head of the card: `Plan ready`, and after it, quiet in the same line, how many steps and how many risks the plan has.
pub(crate) fn head(facts: Facts) -> String {
    let mut parts = vec![tr!("Plan ready").to_string()];
    if facts.steps > 0 {
        parts.push(tr_n!(facts.steps, "{n} step", "{n} steps"));
    }
    if facts.risks > 0 {
        parts.push(tr_n!(facts.risks, "{n} risk", "{n} risks"));
    }
    parts.join(" \u{b7} ")
}

/// The card of the ask `ask` (the row `at` of the Thread) as the approval of a plan is asked in the field: its head says the plan, its buttons say what they do. The
/// agent's own words for the buttons (`Yes, and manually approve edits`) are what the line says after the answer, as they were.
pub(crate) fn dress(spec: &mut Spec, ask: &Ask, at: usize) {
    let plan = plan_door::asked_plan_text(ask).unwrap_or_default();
    spec.plan_at = Some(at);
    spec.title = None;
    spec.notes.clear();
    spec.question = head(facts(&plan));
    if let Foot::Permit { allow, reject, .. } = &mut spec.foot {
        allow.label = tr!("Implement").to_string();
        if let Some(reject) = reject {
            reject.label = tr!("Keep planning").to_string();
        }
    }
}

/// How much of what the agent says it does besides is kept on the button, in letters: the rest is in the tip.
const MOST_BESIDES: usize = 30;

/// What the quiet button of the card of a plan says where the agent's own second way to approve it is a yes with something done besides (`Yes, and auto-accept edits`): the
/// card's `Implement`, and after it what the agent says it does besides (`Implement, auto-accept edits`), with the whole of the agent's offer for the tip. The button is no
/// `Always allow`: it sends the offer it sent, but a plan is approved once, and a person who reads `Always allow` there reads a promise about every later call. None where the
/// offer is not a yes with words after it (`Always allow`, `Allow for this session`): the button then says what a quiet button says anywhere else.
pub(super) fn implement_words(always: &Always) -> Option<always_words::Words> {
    // Only the agent's own offer has words to be read: the window's own is a sentence of ours.
    always.offer?;
    let (yes, rest) = always.scope.trim().split_once(char::is_whitespace)?;
    if !yes.trim_end_matches([',', ':', ';', '.', '!']).eq_ignore_ascii_case("yes") {
        return None;
    }
    // `Yes, and auto-accept edits`: the `and` joins the yes to what is done and is not what is done.
    let mut words = rest.split_whitespace().peekable();
    if words.peek().is_some_and(|word| word.trim_end_matches(',').eq_ignore_ascii_case("and")) {
        words.next();
    }
    let rest = words.collect::<Vec<_>>().join(" ");
    let rest = rest.trim_end_matches(['.', '!']);
    if rest.is_empty() {
        return None;
    }
    let kept = graphemes::head(rest, MOST_BESIDES);
    let rest = if kept.len() == rest.len() { rest.to_string() } else { format!("{kept}\u{2026}") };
    Some(always_words::Words { label: tr_f!("Implement, {rest}", rest = rest), tip: always.scope.clone() })
}

/// `Implement` and the arrow beside it, as one thing at the right of the foot: the button is the one that was given, ringed as the keyboard has it.
pub(super) fn split(allow: AnyElement, id: u64, at: usize, theme: Theme, door: WeakEntity<ChatView>, off: bool) -> AnyElement {
    div().flex_none().flex().items_center().gap(px(2.0)).child(allow).child(arrow(id, at, theme, door, off)).into_any_element()
}

/// The arrow: a part of the button in its own fill, with the list under it. A script finds it as `chat-ask-N-implement-more`.
fn arrow(id: u64, at: usize, theme: Theme, door: WeakEntity<ChatView>, off: bool) -> AnyElement {
    let button = Button::new(("ask-implement-more", id as usize))
        .primary()
        .with_size(Size::Small)
        .h(px(controls::CONTROL))
        .w(px(ARROW_W))
        .px(px(0.0))
        .shaped(Form::Control)
        .disabled(off)
        .child(glyph(assets::CHEVRON_DOWN, 12.0, widgets::on_tint(theme.text)));
    let list = widgets::list_button(
        ("ask-implement-menu", id as usize),
        button,
        Anchor::BottomRight,
        menu(id, at, door),
        widgets::tip(tr!("More ways to implement"), None, None, theme),
    );
    named(div().flex_none().child(list), move || format!("chat-ask-{id}-implement-more")).into_any_element()
}

/// The list: `Implement here` (what the button does), `Implement in a new Thread` (a new Thread of this agent with the plan in its field, nothing sent, the question left
/// as it is) and, under a hairline, `Copy plan`. Each row is `chat-ask-N-implement-here|new|copy`.
fn menu(id: u64, at: usize, door: WeakEntity<ChatView>) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |mut menu, _, _| {
        let rows: [(&'static str, &'static str); 3] = [(tr!("Implement here"), "here"), (tr!("Implement in a new Thread"), "new"), (tr!("Copy plan"), "copy")];
        for (label, name) in rows {
            if name == "copy" {
                menu = menu.separator();
            }
            let door = door.clone();
            menu = menu.item(
                crate::controls::menu_item(move |_, _| {
                    named(div().w_full().min_h(px(controls::MENU_ROW)).flex().items_center().text_size(px(12.5)).child(label), move || format!("chat-ask-{id}-implement-{name}"))
                })
                .on_click(move |_, window, cx| {
                    door.update(cx, |this, cx| match name {
                        "here" => this.ask_act(Act::Allow, window, cx),
                        "new" => this.implement_asked_plan(at, cx),
                        _ => this.copy_plan(at, cx),
                    })
                    .ok();
                }),
            );
        }
        menu
    }
}
