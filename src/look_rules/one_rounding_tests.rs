//! One rounding (design60, the owner's A900d of 2026-11-15, from the window's lights: the capsule round them, the plate of two icons beside it and the tile of the agent
//! are frames of one family, and the Thread's frames were of another: «рамки одного раунда, у чата другие и во многих местах могут быть разные»).
//!
//! `design.rs` says the rule in three parts and this file holds the code to the last two (the first is `look_rules.rs`, where a corner that is not a form's is a failure, and `capsule_tests.rs`):
//!
//! - a corner is a FORM of the family (`design::Form`): a capsule form for a dot, a disc, a switch or a plate, and a rectangle by what the shape is (a chip, a control, a card, a panel, a popup);
//! - a frame inside a padded frame is concentric with it (`Form::within`, said at the call as `.shaped_in(Form::.., holder, pad)`);
//! - one rim: a neutral edge is the RING of the token (`Surface::edge`, `Surface::edged` of `design::edge`, `design::edge_on`, `Theme::outline_of`): one point inside the box that takes no room, never a
//!   border of the frame's own and never an alpha laid over the box (`Theme::card_border`, `overlay_border`).
//!
//! What a grep can see is held by tables that only get shorter, as `capsule_tests.rs` and `frame_tests.rs` hold theirs: a frame that draws its neutral rim as a border of its own (in the
//! token's colour or in an alpha), and a frame inside a padded frame that is not concentric with it. A row that says more than its file has fails, and so does a file with no row. What a grep cannot see (a frame that a helper
//! builds and a caller puts into another) is pinned as data where it was mended: the plates of the top row (`chrome_pill_plates`).
//!
//! It reads the program of a file as `look_rules.rs` does (comments, strings and `#[cfg(test)]` items are blanked first), a builder chain at a time.

use super::*;
use crate::design::{self, Form};
use std::collections::{BTreeMap, BTreeSet};

/// Under this many points on its smaller side a frame is a dot, a bar or a track, and a pill whatever it holds.
const DOT_UNDER: f32 = 8.0;

/// How far apart the edges of two frames may stand for the eye to read their corners as a pair: the 8 that a card keeps in its tray. Frames farther apart than this (a field in a pane,
/// with 16 round it) are read apart and each takes the corner of what it is.
const REACH: f32 = 8.0;

/// A call of a builder chain: its name, and where its brackets stand (`open == close` for a name with none, a field or a variable that the chain begins with).
#[derive(Debug, Clone)]
struct Call {
    name: String,
    open: usize,
    close: usize,
}

/// A builder chain, `div().id(..).p(px(4.0)).rounded(px(10.0))...`: where it begins and ends and the calls of it in order.
#[derive(Debug, Clone)]
struct Chain {
    start: usize,
    end: usize,
    calls: Vec<Call>,
}

impl Chain {
    fn call(&self, name: &str) -> Option<&Call> {
        self.calls.iter().find(|call| call.name == name && call.open < call.close)
    }

    fn has(&self, name: &str) -> bool {
        self.calls.iter().any(|call| call.name == name)
    }

    fn argument(&self, text: &str, name: &str, n: usize) -> Option<String> {
        self.call(name).and_then(|call| argument(text, call.open, n))
    }
}

fn ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The program with the inside of each comment, string and character literal blanked (same length, newlines kept), so that a bracket or a dot in words is not read as code.
fn masked(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let n = bytes.len();
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        for byte in &mut out[from..to.min(n)] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    };
    let mut at = 0;
    while at < n {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                let end = text[at..].find('\n').map_or(n, |line| at + line);
                blank(&mut out, at, end);
                at = end;
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                let end = text[at + 2..].find("*/").map_or(n, |close| at + 2 + close + 2);
                blank(&mut out, at, end);
                at = end;
            }
            b'"' => {
                let mut end = at + 1;
                while end < n && bytes[end] != b'"' {
                    end += if bytes[end] == b'\\' { 2 } else { 1 };
                }
                blank(&mut out, at + 1, end);
                at = end + 1;
            }
            // `'x'` and `'\x'` are characters (a bracket may be one); `'a` is a lifetime and is left alone.
            b'\'' if bytes.get(at + 2) == Some(&b'\'') => {
                blank(&mut out, at + 1, at + 2);
                at += 3;
            }
            b'\'' if bytes.get(at + 1) == Some(&b'\\') && bytes.get(at + 3) == Some(&b'\'') => {
                blank(&mut out, at + 1, at + 3);
                at += 4;
            }
            _ => at += 1,
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// The bracket that opens the one that closes at `close`.
fn opening(bytes: &[u8], close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for at in (0..=close).rev() {
        match bytes[at] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the chain that has a call at `dot` (a `.`) begins: walked back over the calls before it to the name that the chain starts with.
fn chain_start(text: &str, dot: usize) -> usize {
    let bytes = text.as_bytes();
    let mut dot = dot;
    loop {
        let mut at = dot;
        while at > 0 && bytes[at - 1].is_ascii_whitespace() {
            at -= 1;
        }
        if at == 0 {
            return dot;
        }
        if bytes[at - 1] == b')' {
            let Some(open) = opening(bytes, at - 1) else { return dot };
            let mut name = open;
            while name > 0 && (ident(bytes[name - 1]) || bytes[name - 1] == b':') {
                name -= 1;
            }
            let mut before = name;
            while before > 0 && bytes[before - 1].is_ascii_whitespace() {
                before -= 1;
            }
            if before > 0 && bytes[before - 1] == b'.' {
                dot = before - 1;
                continue;
            }
            return name;
        }
        if ident(bytes[at - 1]) {
            let mut name = at;
            while name > 0 && (ident(bytes[name - 1]) || bytes[name - 1] == b':' || bytes[name - 1] == b'.') {
                name -= 1;
            }
            return name;
        }
        return dot;
    }
}

/// The chain that begins at `start`: its calls in order, as far as the dots go.
fn chain_from(text: &str, start: usize) -> Chain {
    let bytes = text.as_bytes();
    let (mut at, mut calls, mut end) = (start, Vec::new(), start);
    loop {
        let from = at;
        while at < bytes.len() && (ident(bytes[at]) || bytes[at] == b':') {
            at += 1;
        }
        if at == from {
            break;
        }
        let name = text[from..at].rsplit("::").next().unwrap_or("").to_string();
        if bytes.get(at) == Some(&b'(') {
            let Some(close) = closing(text, at) else { break };
            calls.push(Call { name, open: at, close });
            at = close + 1;
        } else {
            calls.push(Call { name, open: at, close: at });
        }
        end = at;
        let mut next = at;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        if bytes.get(next) != Some(&b'.') {
            break;
        }
        at = next + 1;
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
    }
    Chain { start, end, calls }
}

/// What a frame is, as far as its chain says it.
#[derive(Debug, Clone)]
struct Frame {
    /// The line (from 1) of the call that gives it its corner.
    line: usize,
    chain: Chain,
    /// The forms the frame may be (more than one where it is chosen). None where it is handed in, one-sided or a corner that is not a form's.
    forms: Option<Vec<Form>>,
    /// The frame says its corner through `shaped_in`, so that it is concentric with its holder by construction.
    concentric: bool,
    height: Option<f32>,
    /// The room on each side, left, right, top and bottom, where every one of them is known.
    pad: Option<[f32; 4]>,
    /// The border of all four sides is drawn, and the colour it is drawn in as it is written.
    border: Option<String>,
    /// A ring of the edge (`edge`, `edged`, `elevated`) is drawn.
    ring: bool,
    clips: bool,
}

/// The number that an argument is worth where it is written as one: a literal in `px(..)`, or one of the design's spacing names. None where it is anything else (a sum, a variable, a call).
fn number_of(expr: &str) -> Option<f32> {
    let expr = expr.trim();
    let inner = expr.strip_prefix("px(").and_then(|rest| rest.strip_suffix(')')).unwrap_or(expr).trim();
    if let Ok(number) = inner.trim_end_matches("f32").trim().parse::<f32>() {
        return Some(number);
    }
    match inner.rsplit("::").next()? {
        "XS" => Some(design::XS),
        "SM" => Some(design::SM),
        "MD" => Some(design::MD),
        "LG" => Some(design::LG),
        "XL" => Some(design::XL),
        _ => None,
    }
}

/// The form that a name says (`Card` of `Form::Card`).
fn form_named(name: &str) -> Option<Form> {
    Some(match name {
        "Round" => Form::Round,
        "Press" => Form::Press,
        "Switch" => Form::Switch,
        "Plate" => Form::Plate,
        "Chip" => Form::Chip,
        "Control" => Form::Control,
        "Composer" => Form::Composer,
        "Mark" => Form::Mark,
        "Tile" => Form::Tile,
        "Card" => Form::Card,
        "Panel" => Form::Panel,
        "Popup" => Form::Popup,
        _ => return None,
    })
}

/// Every form that an argument names (`if big { Form::Panel } else { Form::Card }` names two), or None where it names none.
fn forms_in(expr: &str) -> Option<Vec<Form>> {
    let forms: Vec<Form> = expr
        .match_indices("Form::")
        .filter_map(|(at, name)| {
            let rest = &expr[at + name.len()..];
            form_named(&rest[..rest.find(|c: char| !c.is_alphanumeric()).unwrap_or(rest.len())])
        })
        .collect();
    (!forms.is_empty()).then_some(forms)
}

/// The corner of a form in points, and of a capsule form `None` (it has no corner of the rungs).
fn points_of(form: Form) -> Option<f32> {
    (!form.corner().is_capsule()).then(|| form.corner().points())
}

/// Every frame of a file: each chain that says a corner (`.shaped(..)`, `.shaped_in(..)`, `.rounded_by(..)`, `.elevated(..)`), once.
fn frames_of(program: &str) -> Vec<Frame> {
    let text = masked(program);
    let mut starts = BTreeSet::new();
    for call in [".shaped(", ".shaped_in(", ".shaped_top(", ".shaped_bottom(", ".shaped_left(", ".shaped_right(", ".rounded_by(", ".elevated("] {
        for (at, _) in text.match_indices(call) {
            starts.insert(chain_start(&text, at));
        }
    }
    let mut frames = Vec::new();
    for start in starts {
        let chain = chain_from(&text, start);
        let number = |name: &str| chain.argument(&text, name, 0).and_then(|expr| number_of(&expr));
        let (forms, concentric) = if chain.call("shaped").is_some() {
            (chain.argument(&text, "shaped", 0).and_then(|expr| forms_in(&expr)), false)
        } else if chain.call("shaped_in").is_some() {
            (chain.argument(&text, "shaped_in", 0).and_then(|expr| forms_in(&expr)), true)
        } else {
            let step = chain.argument(&text, "elevated", 1);
            (step.map(|step| vec![if step.contains("POP") || step.contains("list(") { Form::Popup } else { Form::Panel }]), false)
        };
        let height = number("h").or_else(|| number("size"));
        let pad = (|| {
            // `Some(None)` is not said, `None` is said and not known.
            let said = |name: &str| -> Option<Option<f32>> {
                match chain.call(name) {
                    Some(_) => number(name).map(Some),
                    None => Some(None),
                }
            };
            let (all, across, down) = (said("p")?, said("px")?, said("py")?);
            let (left, right, top, bottom) = (said("pl")?, said("pr")?, said("pt")?, said("pb")?);
            Some([
                left.or(across).or(all).unwrap_or(0.0),
                right.or(across).or(all).unwrap_or(0.0),
                top.or(down).or(all).unwrap_or(0.0),
                bottom.or(down).or(all).unwrap_or(0.0),
            ])
        })();
        let border = chain.call("border_1").map(|_| chain.argument(&text, "border_color", 0).unwrap_or_default());
        let ring = ["edge", "edged", "elevated", "edge_ring"].iter().any(|name| chain.has(name));
        let clips = chain.has("overflow_hidden");
        let at = chain.calls.iter().find(|call| call.name.starts_with("shaped") || call.name == "rounded_by" || call.name == "elevated").map_or(start, |call| call.open);
        frames.push(Frame { line: line_of(&text, at), chain, forms, concentric, height, pad, border, ring, clips });
    }
    frames
}

/// The frame that each frame stands in directly: the smallest frame of the file with a corner that has the chain of this one inside an argument of one of its calls, with no other
/// builder chain between them (a wrapper's room would not be known). `None` where there is none or where something stands between.
fn parents(text: &str, frames: &[Frame]) -> Vec<Option<usize>> {
    let text = masked(text);
    let mut wrappers = Vec::new();
    for (at, _) in text.match_indices("div()") {
        if !text[..at].ends_with(ident_end) {
            wrappers.push(chain_from(&text, at));
        }
    }
    let inside = |outer: &Chain, start: usize| outer.calls.iter().any(|call| call.open < start && start < call.close);
    frames
        .iter()
        .enumerate()
        .map(|(index, frame)| {
            let start = frame.chain.start;
            let parent = frames
                .iter()
                .enumerate()
                .filter(|(other, outer)| *other != index && inside(&outer.chain, start))
                .min_by_key(|(_, outer)| outer.chain.end - outer.chain.start)
                .map(|(other, _)| other)?;
            let outer = &frames[parent].chain;
            let between = wrappers.iter().any(|wrapper| {
                wrapper.start != outer.start && inside(outer, wrapper.start) && wrapper.start < start && inside(wrapper, start)
            });
            (!between).then_some(parent)
        })
        .collect()
}

/// Whether a byte ends a longer name, so that `.div()` or `my_div()` is no `div()`.
fn ident_end(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.' || c == ':'
}

/// The colours of a NEUTRAL rim, the line that only tells a box from what it stands on: the token's own functions and the outline of a fill, and the alphas laid over a box (the two fields of
/// `Theme` that are `opacity` of white or of black, and the component library's own). A state's colour (`warn`, `accent`, `danger`, `focus`, a hover or a drop) says what it says and is no neutral rim.
const NEUTRAL_RIMS: &[&str] = &["edge(", "edge_on(", "outline_of(", "card_border", "overlay_border", "colors.border", "theme.border"];

/// Every frame of the program that draws a neutral rim as a border of all four sides, as (path, line): not a dot or a ring under `DOT_UNDER` points, and not a dashed outline (a ring cannot be dashed).
/// The ring of `Surface::edge` is the one way a rim is drawn: it takes no room, so what the frame holds stands where it stood and the box that is seen is the box a script reads.
fn own_rims(programs: &[(String, String)]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (path, text) in programs {
        for frame in frames_of(text) {
            let small = frame.height.is_some_and(|height| height < DOT_UNDER);
            if !small && !frame.chain.has("border_dashed") && frame.border.as_deref().is_some_and(|colour| NEUTRAL_RIMS.iter().any(|rim| colour.contains(rim))) {
                found.push((path.clone(), frame.line));
            }
        }
    }
    found
}

/// Every frame that draws its rim twice: a border of all four sides and the ring of the edge on the one box.
fn doubled_rims(programs: &[(String, String)]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (path, text) in programs {
        found.extend(frames_of(text).into_iter().filter(|frame| frame.border.is_some() && frame.ring).map(|frame| (path.clone(), frame.line)));
    }
    found
}

/// Every frame inside a padded frame whose corner is not the one `Form::within` gives: where the room between them is known, is more than none and no more than `REACH`, the frame says
/// a plain form (not `shaped_in`, which is concentric by construction) and the outer frame is not a capsule and does not clip what is in it.
fn not_concentric(programs: &[(String, String)]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (path, text) in programs {
        let frames = frames_of(text);
        for (index, parent) in parents(text, &frames).into_iter().enumerate() {
            let (Some(parent), frame) = (parent.map(|parent| &frames[parent]), &frames[index]) else { continue };
            let (Some(outer), Some(inner), Some(pad)) = (&parent.forms, &frame.forms, parent.pad) else { continue };
            let room = pad.into_iter().fold(f32::MAX, f32::min);
            if parent.clips || frame.concentric || room <= 0.0 || room > REACH {
                continue;
            }
            // A capsule holds anything round in it, and a capsule in a card is a disc and not a nest.
            let (Some(outers), Some(inners)) = (outer.iter().map(|form| points_of(*form)).collect::<Option<Vec<f32>>>(), inner.iter().map(|form| points_of(*form).map(|_| *form)).collect::<Option<Vec<Form>>>()) else { continue };
            if !outers.iter().any(|outer| inners.iter().all(|form| form.corner() == form.within(*outer, room))) {
                found.push((path.clone(), frame.line));
            }
        }
    }
    found
}

/// The lines of the places that each file has, for the files that have any.
fn by_file(places: &[(String, usize)]) -> BTreeMap<String, Vec<usize>> {
    let mut lines: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (path, line) in places {
        lines.entry(path.clone()).or_default().push(*line);
    }
    lines
}

/// What is wrong between the places that the files have and the table that says them: a row that says more than its file has, one that says less, a file with no row, two rows
/// for one file and a reason that is not in words. `mend` says what a new place takes instead; the lines are where the places stand.
fn faults(found: &BTreeMap<String, Vec<usize>>, table: &[(&str, usize, &str)], mend: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut seen = BTreeSet::new();
    for (path, said, reason) in table {
        if !seen.insert(*path) {
            faults.push(format!("{path} has two rows"));
        }
        if reason.split_whitespace().count() < 5 {
            faults.push(format!("{path}: the reason is not in words: {reason:?}"));
        }
        let lines = found.get(*path).cloned().unwrap_or_default();
        let drawn = lines.len();
        if *said > drawn {
            faults.push(format!("{path}: the row says {said} and the file has {drawn}: mend the table down"));
        }
        if *said < drawn {
            faults.push(format!("{path}: the file has {drawn} (lines {lines:?}) and the row says {said}: {mend}"));
        }
    }
    for (path, lines) in found {
        if !seen.contains(path.as_str()) {
            faults.push(format!("{path} has {} (lines {lines:?}) and no row says so: {mend}", lines.len()));
        }
    }
    faults
}

/// The frames that still draw their neutral rim as a border of their own: its path, how many, and why it stays. A frame that is mended takes a number off its row.
/// What is left is a frame whose rim cannot be the ring of the edge: what it holds is painted to its edge and would cover a ring that lies under it (a code block's head, a clipped card), its
/// fill is not its own so that the edge of its fill is not the rim it can have (a swatch, the library's button), or its rim is a state's and no neutral line. The rest take the ring.
const OWN_RIMS: &[(&str, usize, &str)] = &[
    ("src/chat_ui/code_blocks.rs", 3, "the head and the body of a code block are painted to its edge and the block clips them, so a ring laid under them would be painted over: the border keeps its own point"),
    ("src/chat_ui/math_draw.rs", 2, "the head and the body of a math block are painted to its edge and the block clips them, so a ring laid under them would be painted over: the border keeps its own point"),
    ("src/chat_ui/rows.rs", 1, "the head of the plan card has a hover fill that runs to the card's clipped edge, so a ring laid under it would be painted over while the head is pointed at"),
    ("src/chat_ui/scroller.rs", 1, "the jump button is the component library's own Button, drawn with the tokens of the scroller it belongs to, so the Thread's outline is not known there"),
    ("src/chat_ui/view_find.rs", 1, "the row of the bar is laid out inside the room of the border (the bar is 34 tall and its row 32), which the window tests of the find bar read as drawn"),
    ("src/chat_ui/visual.rs", 1, "the head and the body of a visual card are painted to its edge and the card clips them, so a ring laid under them would be painted over: the border keeps its own point"),
    ("src/design.rs", 1, "the plate's own room is what its buttons are laid out in, and a ring would give each of them a point back"),
    ("src/import_ui.rs", 1, "a swatch of a colour: the rim must read over any colour a person picks, where a mix into one fill cannot, so it stays the text's alpha"),
    ("src/workspace/tab_facts.rs", 1, "the miniature of a tab's screen is painted to the edge of its box and would hide a ring laid under it, so it keeps the one border that frames it"),
];

/// The frames inside a padded frame that are not concentric with it.
const NOT_CONCENTRIC: &[(&str, usize, &str)] = &[];

#[test]
fn a_neutral_rim_is_the_ring_of_the_edge_and_no_border_of_the_frames_own_and_the_table_of_those_that_are_only_gets_shorter() {
    let all = programs_with(true);
    let found = by_file(&own_rims(&all));
    let faults = faults(&found, OWN_RIMS, "say the rim with `.edge(&theme, tone)` or `.edged(design::edge_on(&theme, fill))`, after the shadow, and no `border_1`");
    assert!(faults.is_empty(), "the rims drawn as a border are not as the table says:\n{}", faults.join("\n"));
}

#[test]
fn no_box_draws_its_rim_twice_a_border_and_the_ring_of_the_edge() {
    let doubled = doubled_rims(&programs_with(true));
    assert!(doubled.is_empty(), "a border and the ring of the edge on one box: {doubled:?}");
}

#[test]
fn a_frame_in_a_padded_frame_is_concentric_with_it_and_the_table_of_those_that_are_not_only_gets_shorter() {
    let all = programs_with(true);
    let found = by_file(&not_concentric(&all));
    let faults = faults(&found, NOT_CONCENTRIC, "say the inner corner with `.shaped_in(Form::.., holder, pad)`, which is the holder's less the room");
    assert!(faults.is_empty(), "the frames that are not concentric are not as the table says:\n{}", faults.join("\n"));
}

/// What the grep is shown: a rim in words, a rim of one side (a divider), the token's colour as a border, a rim drawn twice, a dot, a dashed outline, a state's colour and the ring.
const RIMS: &str = "\
fn frames(theme: &Theme) {
    // a rim in words: div().shaped(Form::Control).border_1().border_color(theme.card_border)
    let words = \"div().shaped(Form::Control).border_1().border_color(theme.card_border)\";
    div().shaped(Form::Control).border_1().border_color(theme.card_border).child(a);
    div().shaped(Form::Control).border_b_1().border_color(theme.card_border).child(b);
    div().shaped(Form::Control).border_1().border_color(design::edge(&theme, Tone::Raised)).child(c);
    div().shaped(Form::Control).border_1().border_color(theme.card_border).edge(&theme, Tone::Raised).child(d);
    div().h(px(6.0)).shaped(Form::Chip).border_1().border_color(theme.card_border);
    div().h(px(24.0)).shaped(Form::Chip).border_1().border_dashed().border_color(theme.card_border);
    div().shaped(Form::Control).border_1().border_color(theme.accent).child(e);
    div().shaped(Form::Control).edge(&theme, Tone::Raised).child(f);
}
";

/// What the grep is shown for nests: a card that follows its tray, one that does not, one clipped, one flush, one far from the edge, one with a wrapper between and one that is
/// concentric by its own call.
const NESTS: &str = "\
fn nests() {
    div().shaped(Form::Panel).p(px(4.0)).child(div().shaped(Form::Card));
    div().shaped(Form::Panel).p(px(4.0)).child(div().shaped(Form::Chip));
    div().shaped(Form::Panel).p(px(4.0)).overflow_hidden().child(div().shaped(Form::Chip));
    div().shaped(Form::Panel).child(div().shaped(Form::Chip));
    div().shaped(Form::Panel).p(px(16.0)).child(div().shaped(Form::Panel));
    div().shaped(Form::Panel).p(px(4.0)).child(div().p(px(2.0)).child(div().shaped(Form::Chip)));
    div().shaped(Form::Panel).p(px(4.0)).child(div().shaped_in(Form::Chip, 14.0, 4.0));
    div().shaped(Form::Press).p(px(4.0)).child(div().shaped(Form::Chip));
    div().shaped(Form::Control).p(px(2.0)).child(div().shaped(Form::Chip));
}
";

fn lines_of(places: Vec<(String, usize)>) -> Vec<usize> {
    places.into_iter().map(|(_, line)| line).collect()
}

#[test]
fn the_grep_for_rims_reads_a_border_of_all_four_sides_in_a_neutral_colour_and_leaves_a_divider_a_dot_a_dash_a_state_the_ring_and_words() {
    let files = vec![("src/sample.rs".to_string(), RIMS.to_string())];
    assert_eq!(lines_of(own_rims(&files)), vec![4, 6, 7], "the borders of a neutral colour in the sample: an alpha, the token's colour and the one drawn twice");
    assert_eq!(lines_of(doubled_rims(&files)), vec![7], "the rim that is drawn twice");
}

#[test]
fn the_grep_for_nests_reads_the_room_between_a_frame_and_the_one_it_stands_in_and_leaves_what_clips_what_is_flush_and_what_is_far() {
    let files = vec![("src/sample.rs".to_string(), NESTS.to_string())];
    assert_eq!(
        lines_of(not_concentric(&files)),
        vec![3, 10],
        "a chip in a panel with 4 round it and a chip in a control with 2 are not concentric; a card in a panel is, and so are what clips, what is flush, what is far, what has a wrapper, what says `shaped_in` and what is in a capsule"
    );
}

#[test]
fn the_grep_reads_the_forms_a_call_names_and_the_numbers_it_is_given() {
    assert_eq!(forms_in("Form::Card"), Some(vec![Form::Card]));
    assert_eq!(forms_in("if big { Form::Panel } else { design::Form::Card }"), Some(vec![Form::Panel, Form::Card]), "a choice names both");
    assert_eq!(forms_in("form"), None, "a form that is handed in is not read");
    assert_eq!(forms_in("Form::Rounder"), None, "and a name that goes on is no form");
    assert_eq!((number_of("px(4.0)"), number_of("px(XS)"), number_of("px(controls::SM)"), number_of("px(r)"), number_of("px(XS + 2.0)")), (Some(4.0), Some(design::XS), Some(design::SM), None, None));
}

#[test]
fn the_corner_inside_a_padded_frame_is_the_holders_less_the_room_exactly_where_the_room_is_thin_and_a_rung_where_it_is_not() {
    // A card in a tray, a chip in a card, a button in a capsule: the cases the owner's rule names.
    let (card, panel) = (Form::Card.corner().points(), Form::Panel.corner().points());
    assert_eq!(Form::Card.within(panel, design::XS), Form::Card.corner(), "a card in a panel, 4 from its edge, is a card's own corner");
    assert_eq!(Form::Chip.within(card, design::XS), Form::Chip.corner(), "a chip in a card, 4 from its edge, is a chip's own corner");
    assert_eq!(Form::Chip.within(card, 2.0).points(), card - 2.0, "where the room is under 4 the line between them is what the eye reads, so the corner is the holder's less the room");
    assert_eq!(Form::Card.within(panel, 0.0), Form::Panel.corner(), "a frame with no room round it has the corner of what holds it");
    assert!(Form::Press.within(panel, 2.0).is_capsule() && Form::Plate.within(panel, 2.0).is_capsule(), "a capsule form stays a capsule in anything");
    // Never under the first rung, never above the holder's corner.
    for holder in [Form::Chip, Form::Control, Form::Panel, Form::Popup].map(|form| form.corner().points()) {
        for pad in (0..=24).map(|pad| pad as f32) {
            let inner = Form::Chip.within(holder, pad).points();
            assert!(inner >= Form::Chip.corner().points(), "{holder} less {pad} is under the first rung: {inner}");
            assert!(inner <= holder.max(Form::Chip.corner().points()), "{holder} less {pad} is more than the holder's corner: {inner}");
        }
    }
}

/// The files that draw a plate: each takes it from `Surface::plate` and says no corner, rim or shadow of its own beside it.
const PLATE_FILES: &[&str] = &["src/workspace/chrome_pill.rs"];

#[test]
fn a_plate_is_a_capsule_of_one_height_and_what_stands_in_it_is_a_disc_that_runs_round_in_it() {
    use design::rhythm::{CONTROL, PLATE, PLATE_ROOM};
    // The plate is a button of the bar and its room above and below it, and every capsule of the pill has that height.
    assert_eq!(PLATE, CONTROL + 2.0 * PLATE_ROOM);
    assert_eq!(crate::sidebar::reveal::CAPSULE, PLATE);
    assert_eq!(crate::sidebar::reveal::INSIDE, PLATE_ROOM);
    // Its corner is half its height, and the corner of the button in it is that less the room: half the button's own height, a disc.
    assert_eq!(design::capsule_corner(PLATE), design::capsule_corner(CONTROL) + PLATE_ROOM);
    assert_eq!(design::inner_radius(design::capsule_corner(PLATE), PLATE_ROOM), Form::Panel.corner().points());
    assert_eq!(design::inner_radius(design::capsule_corner(PLATE), PLATE_ROOM), design::capsule_corner(CONTROL));
    assert!(design::in_plate().is_capsule(), "what stands in a plate is a disc, which is a capsule in a capsule");
}

#[test]
fn the_files_that_draw_a_plate_take_it_from_the_one_function_and_say_no_corner_rim_or_shadow_beside_it() {
    let all = programs();
    for path in PLATE_FILES {
        let (_, text) = all.iter().find(|(name, _)| name == path).unwrap_or_else(|| panic!("{path} is read"));
        let code = masked(text);
        assert!(code.contains(".plate("), "{path} draws its plates with `Surface::plate`");
        for own in [".rounded", ".shaped", ".border_1(", ".border_color(", ".shadow(", ".bg("] {
            assert!(!code.contains(own), "{path} says `{own}` beside its plate: the plate has the one corner, rim, shadow and fill");
        }
    }
}
