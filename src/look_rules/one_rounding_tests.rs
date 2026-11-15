//! One rounding (design60, the owner's A900d of 2026-11-15, from the window's lights: the capsule round them, the plate of two icons beside it and the tile of the agent
//! are frames of one family, and the Thread's frames were of another: «рамки одного раунда, у чата другие и во многих местах могут быть разные»).
//!
//! `design.rs` says the rule in three parts and this file holds the code to it:
//!
//! - by height, on the ladder only: a frame under 8 points is a dot, a pill that says a state or a count is a capsule, a PLATE (the frame that holds a group of round things)
//!   is a capsule of one height with one rim and one fill (`design::Surface::plate`), and what holds words or a control is a rectangle by its height (6 up to 26 points tall, 10 from 28);
//! - a frame inside a padded frame is concentric with it (`design::inner_radius`);
//! - one rim: a neutral edge is the token (`design::edge`, `design::edge_on`, `Theme::outline_of`) in one point, never an alpha laid over the box (`Theme::card_border`, `overlay_border`).
//!
//! What a grep can see is held by tables that only get shorter, as `capsule_tests.rs` and `frame_tests.rs` hold theirs: a frame that draws its neutral rim as a border in an alpha colour,
//! a frame whose corner is half its height or more with no `R_FULL` to say it (a capsule in disguise, so that `capsule_tests.rs` never counted it), and a frame inside a padded frame
//! that is not concentric with it. A row that says more than its file has fails, and so does a file with no row. What a grep cannot see (a frame that a helper builds and a caller puts
//! into another) is pinned as data where it was mended: the plates of the top row (`chrome_pill_plates`).
//!
//! It reads the program of a file as `look_rules.rs` does (comments, strings and `#[cfg(test)]` items are blanked first), a builder chain at a time.

use super::*;
use crate::design;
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
    /// The corner in points (`design::R_FULL` for a pill); more than one where it is chosen. None where it is handed in or one-sided.
    corner: Option<Vec<f32>>,
    height: Option<Vec<f32>>,
    /// The room on each side, left, right, top and bottom, where every one of them is known.
    pad: Option<[f32; 4]>,
    /// The border of all four sides is drawn, and the colour it is drawn in as it is written.
    border: Option<String>,
    /// A ring of the edge (`edge`, `edged`, `elevated`) is drawn.
    ring: bool,
    clips: bool,
}

/// The least of what a call is worth (a choice is worth more than one number), or None where it is not known.
fn least(values: Option<Vec<f32>>) -> Option<f32> {
    values?.into_iter().reduce(f32::min)
}

/// Every frame of a file: each chain that says a corner (`.rounded(..)`, `.rounded_full()`, `.elevated(..)`), once.
fn frames_of(path: &str, program: &str, reading: &Reading) -> Vec<Frame> {
    let text = masked(program);
    let mut starts = BTreeSet::new();
    for (at, _) in text.match_indices(".rounded").chain(text.match_indices(".elevated(")) {
        starts.insert(chain_start(&text, at));
    }
    let mut frames = Vec::new();
    for start in starts {
        let chain = chain_from(&text, start);
        let value = |name: &str| chain.argument(&text, name, 0).and_then(|expr| worth(&expr, path, start, reading, 0));
        let corner = if chain.has("rounded_full") {
            Some(vec![design::R_FULL])
        } else if chain.call("rounded").is_some() {
            value("rounded")
        } else {
            chain.argument(&text, "elevated", 1).map(|step| vec![if step.contains("POP") { design::R_CONTROL } else { design::R_PANEL }])
        };
        let height = value("h").or_else(|| value("size"));
        let pad = (|| {
            // `Some(None)` is not said, `None` is said and not known.
            let said = |name: &str| -> Option<Option<f32>> {
                match chain.call(name) {
                    Some(_) => least(value(name)).map(Some),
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
        let at = chain.calls.iter().find(|call| call.name.starts_with("rounded") || call.name == "elevated").map_or(start, |call| call.open);
        frames.push(Frame { line: line_of(&text, at), chain, corner, height, pad, border, ring, clips });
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

/// The colours of a rim that is an alpha laid over the box, and no edge: the two fields of `Theme` that are `opacity` of white or of black, and the component library's own.
const ALPHA_RIMS: &[&str] = &["card_border", "overlay_border", "colors.border", "theme.border"];

/// Every frame of the program that draws its rim as a border of all four sides in an alpha colour, as (path, line): not a dot or a ring under `DOT_UNDER` points, and not a
/// state's colour (`warn`, `accent`, `danger`, `focus`, a hover or a drop), which says what it says and is no neutral rim.
fn alpha_rims(programs: &[(String, String)], reading: &Reading) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (path, text) in programs {
        for frame in frames_of(path, text, reading) {
            let small = frame.height.as_ref().is_some_and(|height| height.iter().all(|h| *h < DOT_UNDER));
            if !small && !frame.chain.has("border_dashed") && frame.border.as_deref().is_some_and(|colour| ALPHA_RIMS.iter().any(|rim| colour.contains(rim))) {
                found.push((path.clone(), frame.line));
            }
        }
    }
    found
}

/// Every frame that draws its rim twice: a border of all four sides and the ring of the edge on the one box.
fn doubled_rims(programs: &[(String, String)], reading: &Reading) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (path, text) in programs {
        found.extend(frames_of(path, text, reading).into_iter().filter(|frame| frame.border.is_some() && frame.ring).map(|frame| (path.clone(), frame.line)));
    }
    found
}

/// Every frame whose corner is half its height or more and that does not say `R_FULL`: a capsule that the table of capsules never counted. A frame is read where its height is
/// written as a number the grep can work out; a square (`size(..)`) under `DOT_UNDER` is a dot and a mark's tile takes `widgets::tile_corner`.
fn hidden_capsules(programs: &[(String, String)], reading: &Reading) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (path, text) in programs {
        for frame in frames_of(path, text, reading) {
            let (Some(corner), Some(height)) = (&frame.corner, &frame.height) else { continue };
            let (corner, height) = (corner.iter().cloned().fold(0.0, f32::max), height.iter().cloned().fold(f32::MAX, f32::min));
            if corner < design::R_FULL && height >= DOT_UNDER && corner >= height / 2.0 {
                found.push((path.clone(), frame.line));
            }
        }
    }
    found
}

/// Every frame inside a padded frame whose corner is not the one `design::inner_radius` gives: where the room between them is known, is more than none and no more than
/// `REACH`, and the outer frame does not clip what is in it.
fn not_concentric(programs: &[(String, String)], reading: &Reading) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (path, text) in programs {
        let frames = frames_of(path, text, reading);
        for (index, parent) in parents(text, &frames).into_iter().enumerate() {
            let (Some(parent), frame) = (parent.map(|parent| &frames[parent]), &frames[index]) else { continue };
            let (Some(outer), Some(inner), Some(pad)) = (&parent.corner, &frame.corner, parent.pad) else { continue };
            let room = pad.into_iter().fold(f32::MAX, f32::min);
            let capsule = |corners: &Vec<f32>| corners.iter().any(|corner| *corner >= design::R_FULL);
            if parent.clips || capsule(outer) || capsule(inner) || room <= 0.0 || room > REACH {
                continue;
            }
            if !outer.iter().any(|outer| inner.iter().all(|inner| *inner == design::inner_radius(*outer, room))) {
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

/// The frames that still draw a neutral rim as an alpha border: its path, how many, and why it stays. A frame that is mended takes a number off its row.
const OWN_RIMS: &[(&str, usize, &str)] = &[
    ("src/chat_ui/code_blocks.rs", 3, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/cursor.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/govern.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/math_draw.rs", 2, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/picture_viewer.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/rich.rs", 2, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/rows.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/scroller.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/view_find.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/chat_ui/visual.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/findbar.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/import_ui.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/import_ui/keys_part.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/region_ui.rs", 2, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/tsp_cards.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/view.rs", 2, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/view/app_link.rs", 2, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/workspace.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/workspace/float/frame.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/workspace/float/strip.rs", 2, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/workspace/park/pile.rs", 2, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/workspace/rail_menus.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
    ("src/workspace/tab_facts.rs", 1, "waits for its item of the one-rounding pack: the rim is still an alpha laid over the box"),
];

/// The frames that are capsules in disguise: a corner of half the height or more with no `R_FULL`.
const DISGUISED_CAPSULES: &[(&str, usize, &str)] = &[
    ("src/chat_ui/omp_sheets/view.rs", 1, "the loading bars of a glance are 8 points tall with the small rung, which is a capsule that no table counts"),
];

/// The frames inside a padded frame that are not concentric with it.
const NOT_CONCENTRIC: &[(&str, usize, &str)] = &[];

#[test]
fn a_neutral_rim_is_the_edge_token_and_no_alpha_laid_over_the_box_and_the_table_of_those_that_are_only_gets_shorter() {
    let all = programs_with(true);
    let reading = Reading::of(&all);
    let found = by_file(&alpha_rims(&all, &reading));
    let faults = faults(&found, OWN_RIMS, "take the rim from `design::edge_on(&theme, fill)` or `design::edge(&theme, tone)`");
    assert!(faults.is_empty(), "the rims drawn as an alpha are not as the table says:\n{}", faults.join("\n"));
}

#[test]
fn no_box_draws_its_rim_twice_a_border_and_the_ring_of_the_edge() {
    let all = programs_with(true);
    let reading = Reading::of(&all);
    let doubled = doubled_rims(&all, &reading);
    assert!(doubled.is_empty(), "a border and the ring of the edge on one box: {doubled:?}");
}

#[test]
fn a_capsule_is_said_with_r_full_and_the_table_of_those_that_are_not_only_gets_shorter() {
    let all = programs_with(true);
    let reading = Reading::of(&all);
    let found = by_file(&hidden_capsules(&all, &reading));
    let faults = faults(&found, DISGUISED_CAPSULES, "say `R_FULL` and give the file a row in `capsule_tests.rs`, or take the corner of its height (6 up to 26 points tall, 10 from 28)");
    assert!(faults.is_empty(), "the capsules that no table counts are not as the table says:\n{}", faults.join("\n"));
}

#[test]
fn a_frame_in_a_padded_frame_is_concentric_with_it_and_the_table_of_those_that_are_not_only_gets_shorter() {
    let all = programs_with(true);
    let reading = Reading::of(&all);
    let found = by_file(&not_concentric(&all, &reading));
    let faults = faults(&found, NOT_CONCENTRIC, "take `design::inner_radius(outer, pad)` for the inner corner");
    assert!(faults.is_empty(), "the frames that are not concentric are not as the table says:\n{}", faults.join("\n"));
}

/// What the grep is shown: a rim in words, a rim of one side (a divider), a rim that is the token, a rim drawn twice, a dot and a dashed outline.
const RIMS: &str = "\
fn frames(theme: &Theme) {
    // a rim in words: div().rounded(px(10.0)).border_1().border_color(theme.card_border)
    let words = \"div().rounded(px(10.0)).border_1().border_color(theme.card_border)\";
    div().rounded(px(design::R_CONTROL)).border_1().border_color(theme.card_border).child(a);
    div().rounded(px(design::R_CONTROL)).border_b_1().border_color(theme.card_border).child(b);
    div().rounded(px(design::R_CONTROL)).border_1().border_color(design::edge(&theme, Tone::Raised)).child(c);
    div().rounded(px(design::R_CONTROL)).border_1().border_color(theme.card_border).edge(&theme, Tone::Raised).child(d);
    div().h(px(6.0)).rounded(px(6.0)).border_1().border_color(theme.card_border);
    div().h(px(24.0)).rounded(px(6.0)).border_1().border_dashed().border_color(theme.card_border);
}
";

/// What the grep is shown for capsules: half the height said as a number, the rung under it, `R_FULL`, and a small square.
const CAPSULES: &str = "\
fn shapes() {
    div().h(px(28.0)).rounded(px(14.0)).child(a);
    div().h(px(28.0)).rounded(px(10.0)).child(b);
    div().h(px(28.0)).rounded(px(design::R_FULL)).child(c);
    div().size(px(20.0)).rounded(px(6.0)).child(d);
}
";

/// What the grep is shown for nests: a card that follows its tray, one that does not, one clipped, one flush, one far from the edge and one with a wrapper between.
const NESTS: &str = "\
fn nests() {
    div().rounded(px(14.0)).p(px(4.0)).child(div().rounded(px(10.0)));
    div().rounded(px(14.0)).p(px(4.0)).child(div().rounded(px(6.0)));
    div().rounded(px(14.0)).p(px(4.0)).overflow_hidden().child(div().rounded(px(6.0)));
    div().rounded(px(14.0)).child(div().rounded(px(6.0)));
    div().rounded(px(14.0)).p(px(16.0)).child(div().rounded(px(14.0)));
    div().rounded(px(14.0)).p(px(4.0)).child(div().p(px(2.0)).child(div().rounded(px(6.0))));
}
";

fn lines_of(places: Vec<(String, usize)>) -> Vec<usize> {
    places.into_iter().map(|(_, line)| line).collect()
}

#[test]
fn the_grep_for_rims_reads_a_border_of_all_four_sides_in_an_alpha_and_leaves_a_divider_the_token_a_dot_and_words() {
    let files = vec![("src/sample.rs".to_string(), RIMS.to_string())];
    let reading = Reading::of(&files);
    assert_eq!(lines_of(alpha_rims(&files, &reading)), vec![4, 7], "the alpha rims of the sample");
    assert_eq!(lines_of(doubled_rims(&files, &reading)), vec![7], "the rim that is drawn twice");
}

#[test]
fn the_grep_for_capsules_reads_half_the_height_and_leaves_the_rung_under_it_r_full_and_a_small_square() {
    let files = vec![("src/sample.rs".to_string(), CAPSULES.to_string())];
    let reading = Reading::of(&files);
    assert_eq!(lines_of(hidden_capsules(&files, &reading)), vec![2]);
}

#[test]
fn the_grep_for_nests_reads_the_room_between_a_frame_and_the_one_it_stands_in_and_leaves_what_clips_what_is_flush_and_what_is_far() {
    let files = vec![("src/sample.rs".to_string(), NESTS.to_string())];
    let reading = Reading::of(&files);
    assert_eq!(lines_of(not_concentric(&files, &reading)), vec![3]);
}

#[test]
fn the_corner_inside_a_padded_frame_is_the_corner_of_the_frame_less_the_room_and_a_rung_of_the_ladder() {
    // A card in a tray, a chip in a card, a button in a capsule: the cases the owner's rule names.
    assert_eq!(design::inner_radius(design::R_PANEL, design::XS), design::R_CONTROL);
    assert_eq!(design::inner_radius(design::R_CONTROL, design::XS), design::R_SMALL);
    assert_eq!(design::inner_radius(design::capsule_corner(32.0), 2.0), design::R_PANEL);
    assert_eq!(design::inner_radius(design::R_PANEL, 0.0), design::R_PANEL);
    assert_eq!(design::inner_radius(design::R_PANEL, design::SM), design::R_SMALL);
    // Never under the ladder's first rung, never above the outer corner, and always a rung.
    for outer in [design::R_SMALL, design::R_CONTROL, design::R_PANEL, 16.0, 22.0] {
        for pad in (0..=24).map(|pad| pad as f32) {
            let inner = design::inner_radius(outer, pad);
            assert!([design::R_SMALL, design::R_CONTROL, design::R_PANEL].contains(&inner), "{outer} less {pad} is no rung: {inner}");
            assert!(inner <= outer.max(design::R_SMALL), "{outer} less {pad} is more than the outer corner: {inner}");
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
    assert_eq!(design::capsule_corner(PLATE), 16.0);
    assert_eq!(design::inner_radius(design::capsule_corner(PLATE), PLATE_ROOM), design::R_PANEL);
    assert_eq!(design::inner_radius(design::capsule_corner(PLATE), PLATE_ROOM), design::capsule_corner(CONTROL));
}

#[test]
fn the_files_that_draw_a_plate_take_it_from_the_one_function_and_say_no_corner_rim_or_shadow_beside_it() {
    let all = programs();
    for path in PLATE_FILES {
        let (_, text) = all.iter().find(|(name, _)| name == path).unwrap_or_else(|| panic!("{path} is read"));
        let code = masked(text);
        assert!(code.contains(".plate("), "{path} draws its plates with `Surface::plate`");
        for own in [".rounded", ".border_1(", ".border_color(", ".shadow(", ".bg("] {
            assert!(!code.contains(own), "{path} says `{own}` beside its plate: the plate has the one corner, rim, shadow and fill");
        }
    }
}
