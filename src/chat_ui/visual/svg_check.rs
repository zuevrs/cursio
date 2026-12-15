//! Whether the renderer can draw a picture that an agent wrote, found out before the window asks it to. The renderer (resvg and the libraries under it) is made for pictures that people draw: a
//! picture with a number or a shape that nobody draws (an arc to a point of 1e30, a filter a million times the size of its shape, a lighting on a region that is not there) makes it panic, which ends
//! the whole app when it is on one of the threads that GPUI draws with, or makes it work for hours or fill the memory. So a picture with such a number is turned away at sight, and any other is read and drawn
//! once here, on a thread of its own that the window waits for a little, and is shown only when that went well.

use super::attributes;
use std::panic::AssertUnwindSafe;
use std::sync::OnceLock;
use std::sync::mpsc;
use std::time::Duration;

/// How long the window waits for a picture to be read and drawn once before it says that the picture takes too long. A picture that people draw takes a few hundredths of a second.
const WITHIN: Duration = Duration::from_millis(1500);

/// The stack of the thread that reads and draws a picture: the reader goes down a picture's groups one frame each, and a picture may have thousands.
const STACK: usize = 32 * 1024 * 1024;

/// What came of drawing a picture once.
#[derive(Debug, PartialEq)]
pub(super) enum Drawn {
    /// It was read and drawn.
    Fine,
    /// The renderer could not read it, and says why.
    Unread(String),
    /// The renderer panicked on it, or there was no thread to try it on.
    Broke,
    /// It was not done in time.
    Slow,
}

/// The renderer that the window draws with, with the fonts that it draws text in found: a picture with text in it makes the renderer look for them, which takes longer than `WITHIN` on a disk that is slow.
fn renderer() -> &'static gpui_kit::SvgRenderer {
    static RENDERER: OnceLock<gpui_kit::SvgRenderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let renderer = gpui_kit::SvgRenderer::new(std::sync::Arc::new(()));
        let _ = renderer.parse_svg(br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><text>a</text></svg>"#);
        renderer
    })
}

/// The picture read and drawn once, as the window will draw it (GPUI reads it again and draws it on one of its own threads, where a panic ends the app).
pub(super) fn draw_once(svg: &str) -> Drawn {
    let renderer = renderer();
    let svg = svg.to_string();
    within(WITHIN, move || match renderer.parse_svg(svg.as_bytes()).and_then(|parsed| renderer.render_parsed(&parsed, 1.0)) {
        Ok(_) => Drawn::Fine,
        Err(why) => Drawn::Unread(why.to_string()),
    })
}

/// What `work` says, when it says it in `limit`; `Broke` when it panics. It is done on a thread of its own, which goes on to its end when it was not waited for (a library cannot be told to stop).
fn within(limit: Duration, work: impl FnOnce() -> Drawn + Send + 'static) -> Drawn {
    let (done, answer) = mpsc::channel();
    let started = std::thread::Builder::new().name("svg-check".into()).stack_size(STACK).spawn(move || {
        let drawn = crate::window_log::catch_quietly(AssertUnwindSafe(work)).unwrap_or(Drawn::Broke);
        // The window may have stopped waiting.
        let _ = done.send(drawn);
    });
    if started.is_err() {
        return Drawn::Broke;
    }
    answer.recv_timeout(limit).unwrap_or(Drawn::Slow)
}

/// Attributes whose words are names, links and languages: a number in one is a part of a word.
const WORDS: [&str; 6] = ["id", "class", "href", "xlink:href", "font-family", "systemlanguage"];

/// Whether the picture asks the renderer for more than any picture on a screen needs: a number of ten million or more anywhere in it (an arc to a point that far is cut into millions of curves, a
/// second at 1e27 and hours at 1e36; a text, an image or a marker of that size makes the renderer panic), a filter that is a region many times the size of what it filters, or a noise of hundreds
/// of octaves.
pub(super) fn has_runaway_number(source: &str) -> bool {
    attributes(source).iter().any(|(name, value)| !WORDS.iter().any(|word| word.eq_ignore_ascii_case(name)) && !value.starts_with("data:") && runaway_in(value, name == "d"))
        || style_sheets(source).any(|css| runaway_in(css, false))
        || tags(source).any(|tag| !tag.closes && is_runaway_filter(tag.name, &attributes(tag.attrs)))
}

/// The text of each style sheet of the text.
fn style_sheets(source: &str) -> impl Iterator<Item = &str> {
    let mut rest = source;
    std::iter::from_fn(move || {
        let open = rest.find("<style")?;
        let from = open + rest[open..].find('>')? + 1;
        let to = rest[from..].find("</style").map_or(rest.len(), |end| from + end);
        let sheet = &rest[from..to];
        rest = &rest[to..];
        Some(sheet)
    })
}

/// How much the transforms of an element and of the elements that hold it may stretch it together, and the most that a letter or a stroke may measure once they have. A picture is at most `MOST_SIDE`
/// across; a part that is scaled by a hundred thousand, a stroke of that width or a letter of that height is cut into arcs of a radius of millions, which the renderer works on for a minute or more (a
/// letter of a million points that is stroked a hundred thousand wide takes a second and a half, and one of nine million does not end in a minute).
const MOST_STRETCH: f64 = 1e5;
const MOST_SIZE: f64 = 1e5;

/// Whether anything in the picture is stretched more than `MOST_STRETCH` or has letters or a stroke of more than `MOST_SIZE` points once it is: by its own transform and those of the elements that hold it
/// (`font-size` and `stroke-width` are the size in the element's own space, and the element holds them from those that hold it). A style sheet may set a transform or a size on any element, so the
/// largest that it sets is taken to be on every one.
pub(super) fn has_runaway_scale(source: &str) -> bool {
    let in_sheets = |property: &str| style_sheets(source).flat_map(|css| values_of(css, property)).collect::<Vec<_>>();
    let sheet_stretch = in_sheets("transform").into_iter().map(stretch_of).fold(1.0, f64::max);
    let sheet_font = in_sheets("font-size").into_iter().filter_map(points_of).fold(1.0, f64::max);
    let sheet_stroke = in_sheets("stroke-width").into_iter().filter_map(points_of).fold(1.0, f64::max);
    // The elements that are open now, each with how much it and those that hold it stretch together, and the size of its letters and of its stroke.
    let mut open: Vec<(&str, f64, f64, f64)> = Vec::new();
    for tag in tags(source) {
        if tag.closes {
            if let Some(at) = open.iter().rposition(|(name, ..)| *name == tag.name) {
                open.truncate(at);
            }
            continue;
        }
        let held = attributes(tag.attrs);
        let styles = || held.iter().filter(|(name, _)| name == "style").map(|(_, value)| value.as_str());
        let own: f64 = held
            .iter()
            .filter(|(name, _)| name.ends_with("ransform"))
            .map(|(_, value)| stretch_of(value))
            .chain(styles().flat_map(|style| values_of(style, "transform")).map(stretch_of))
            .product();
        let said = |property: &str| {
            let attributes = held.iter().filter(|(name, _)| name == property).map(|(_, value)| value.as_str());
            attributes.chain(styles().flat_map(|style| values_of(style, property))).filter_map(points_of).reduce(f64::max)
        };
        let (outer, outer_font, outer_stroke) = open.last().map_or((1.0, 1.0, 1.0), |(_, stretch, font, stroke)| (*stretch, *font, *stroke));
        let stretch = outer * own;
        let font = said("font-size").unwrap_or(outer_font).max(sheet_font);
        let stroke = said("stroke-width").unwrap_or(outer_stroke).max(sheet_stroke);
        let reach = stretch * sheet_stretch;
        if reach > MOST_STRETCH || font * reach > MOST_SIZE || stroke * reach > MOST_SIZE {
            return true;
        }
        if !tag.is_empty() {
            open.push((tag.name, stretch, font, stroke));
        }
    }
    false
}

/// What each `property` of a text of style says: `fill: red; transform: scale(2)` says `scale(2)` of `transform`.
fn values_of<'a>(style: &'a str, property: &str) -> impl Iterator<Item = &'a str> {
    style.match_indices(property).filter_map(move |(at, word)| {
        let value = style[at + word.len()..].trim_start().strip_prefix(':')?;
        value.split([';', '}']).next()
    })
}

/// What a length says, in points of the picture: `12`, `3.5px`, `1in`, `200%` (a hundredth of a side is read as at most twelve, a unit of the font as sixteen). None for what says no number (`large`).
fn points_of(length: &str) -> Option<f64> {
    let length = length.trim();
    // Only the head of it is read: a value of a quarter of a million letters is not read once for each of them.
    let head = &length[..length.char_indices().nth(32).map_or(length.len(), |(at, _)| at)];
    let (number, unit) = (1..=head.len()).rev().filter(|end| head.is_char_boundary(*end)).find_map(|end| head[..end].parse::<f64>().ok().map(|number| (number, head[end..].trim())))?;
    let each = match unit.strip_suffix("!important").unwrap_or(unit).trim() {
        "in" => 96.0,
        "cm" => 38.0,
        "mm" => 3.8,
        "pc" => 16.0,
        "pt" => 1.4,
        "em" | "ex" | "rem" => 16.0,
        "%" => 12.0,
        _ => 1.0,
    };
    Some(number.abs() * each)
}

/// How much a `transform` stretches: the product of what each of its functions does, the largest of the numbers that scale in it (a skew is its tangent). A number that cannot be read stretches nothing, as the
/// renderer leaves such a transform out.
fn stretch_of(transform: &str) -> f64 {
    let mut stretch = 1.0;
    let mut rest = transform;
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim().rsplit(|ch: char| !ch.is_ascii_alphanumeric()).next().unwrap_or("").to_ascii_lowercase();
        let close = rest[open..].find(')').map_or(rest.len(), |at| open + at);
        let numbers: Vec<f64> = rest[open + 1..close]
            .split(|ch: char| ch == ',' || ch.is_whitespace())
            .filter_map(|part| part.parse::<f64>().ok())
            .collect();
        let at = |index: usize| numbers.get(index).map_or(1.0, |number| number.abs());
        stretch *= match name.as_str() {
            "matrix" => at(0).max(at(1)).max(at(2)).max(at(3)),
            "scale" if numbers.len() > 1 => at(0).max(at(1)),
            "scale" => at(0),
            "skewx" | "skewy" => at(0).to_radians().tan().abs().max(1.0),
            _ => 1.0,
        };
        rest = rest.get(close + 1..).unwrap_or("");
    }
    stretch
}

/// The most that a filter's region may be, as a number of times the shape that it filters (`140%` is what pictures set, to leave room for a shadow or a glow), or a size in points of the picture
/// that a filter says it is in (a picture is at most `MOST_SIDE` across, so this is some times that), and the most octaves of a noise (a picture of clouds has four or five).
const MOST_REGION: f64 = 4.0;
const MOST_REGION_POINTS: f64 = 4800.0;
const MOST_OCTAVES: f64 = 32.0;

/// Whether one start tag is a filter with a region that is too large, or a noise with too many octaves. A filter is made into a bitmap of its whole region, so one that is a million times the shape is
/// billions of points that the renderer allocates and fills for minutes.
fn is_runaway_filter(name: &str, attrs: &[(String, String)]) -> bool {
    let get = |wanted: &str| attrs.iter().find(|(held, _)| held.eq_ignore_ascii_case(wanted)).map(|(_, value)| value.as_str());
    match name.to_ascii_lowercase().as_str() {
        "filter" => {
            let in_points = get("filterunits").is_some_and(|units| units.eq_ignore_ascii_case("userspaceonuse"));
            ["x", "y", "width", "height"].iter().filter_map(|side| get(side)).any(|value| is_runaway_region(value, in_points))
        }
        "feturbulence" => get("numoctaves").and_then(|octaves| octaves.trim().parse::<f64>().ok()).is_some_and(|octaves| octaves > MOST_OCTAVES),
        _ => false,
    }
}

/// Whether the number that sets one side of a filter's region is too large, a number of times the shape (a `%` is one hundredth of that), a number of points, or a number with a unit that no region is set in.
fn is_runaway_region(value: &str, in_points: bool) -> bool {
    let value = value.trim();
    let (number, percent) = match value.strip_suffix('%') {
        Some(number) => (number, true),
        None => (value.strip_suffix("px").unwrap_or(value), false),
    };
    match number.trim().parse::<f64>() {
        Ok(number) => {
            let most = if percent { MOST_REGION * 100.0 } else if in_points { MOST_REGION_POINTS } else { MOST_REGION };
            number.is_nan() || number.abs() > most
        }
        Err(_) => value.bytes().any(|byte| byte.is_ascii_digit()),
    }
}

/// One tag of a text: its name, what stands between the name and the end of the tag, and whether it closes an element (`</g>`).
struct Tag<'a> {
    name: &'a str,
    attrs: &'a str,
    closes: bool,
}

impl Tag<'_> {
    /// Whether it is `<g/>` and not `<g>`.
    fn is_empty(&self) -> bool {
        !self.closes && self.attrs.ends_with('/')
    }
}

/// The tags of the text, in order: `<rect x="1"/>` is `rect` and ` x="1"/`. A tag ends at the first `>` that is not in a quote; a comment, a declaration and an instruction are not tags.
fn tags(source: &str) -> impl Iterator<Item = Tag<'_>> {
    let mut rest = source;
    std::iter::from_fn(move || {
        loop {
            let open = rest.find('<')?;
            rest = &rest[open + 1..];
            let closes = rest.starts_with('/');
            if closes {
                rest = &rest[1..];
            }
            if !rest.starts_with(|first: char| first.is_ascii_alphabetic()) {
                continue;
            }
            let name_end = rest.find(|ch: char| ch.is_whitespace() || matches!(ch, '/' | '>')).unwrap_or(rest.len());
            let (name, after) = rest.split_at(name_end);
            let mut quote = None;
            let mut end = after.len();
            for (at, ch) in after.char_indices() {
                match quote {
                    Some(open) if ch == open => quote = None,
                    Some(_) => {}
                    None if ch == '"' || ch == '\'' => quote = Some(ch),
                    None if ch == '>' => {
                        end = at;
                        break;
                    }
                    None => {}
                }
            }
            rest = &after[end..];
            return Some(Tag { name, attrs: &after[..end], closes });
        }
    })
}

/// Whether the renderer is asked to stroke with a paint inside a pattern, or with a paint that holds the pattern: it follows the paint of an element that is in a pattern to the pattern, which draws the
/// element again, and so on until its stack is gone, which ends the whole app. A pattern is stroked with a paint when it, or an element that holds it, strokes with a `url(...)` (and a style sheet
/// that does says nothing of whom it is for, so it is read as everyone), or when an element in it does.
pub(super) fn has_pattern_loop(source: &str) -> bool {
    let strokes_with_paint = |text: &str| {
        text.match_indices("stroke").any(|(at, _)| text[at..].split([';', '}']).next().is_some_and(|property| property.contains("url(")))
    };
    let tag_strokes = |attrs: &str| {
        attributes(attrs).iter().any(|(name, value)| (name == "stroke" && value.contains("url(")) || (name == "style" && strokes_with_paint(value)))
    };
    if !tags(source).any(|tag| !tag.closes && tag.name == "pattern") {
        return false;
    }
    if style_sheets(source).any(strokes_with_paint) {
        return true;
    }
    // The elements that are open now, each with whether it strokes with a paint.
    let mut open: Vec<(&str, bool)> = Vec::new();
    for tag in tags(source) {
        if tag.closes {
            if let Some(at) = open.iter().rposition(|(name, _)| *name == tag.name) {
                open.truncate(at);
            }
            continue;
        }
        let strokes = tag_strokes(tag.attrs);
        let in_pattern = open.iter().any(|(name, _)| *name == "pattern");
        let under_paint = open.iter().any(|(_, strokes)| *strokes);
        if (tag.name == "pattern" && (strokes || under_paint)) || (in_pattern && strokes) {
            return true;
        }
        if !tag.is_empty() {
            open.push((tag.name, strokes));
        }
    }
    false
}

/// Whether the text holds a number of ten million or more: `1e7`, `12345678`, `-1.5e9`. In path data a letter is a command and a number follows it (`L10`); anywhere else a number that has a letter or a
/// `#` in front of it is a part of a name or a colour (`a1000000000`, `#1e90ff`), and what is in a `url(...)` is a name.
fn runaway_in(text: &str, letters_are_commands: bool) -> bool {
    let bytes = text.as_bytes();
    let digits_from = |at: usize| bytes[at..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let mut at = 0;
    while at < bytes.len() {
        if !letters_are_commands && bytes[at..].starts_with(b"url(") {
            at = bytes[at..].iter().position(|&byte| byte == b')').map_or(bytes.len(), |close| at + close + 1);
            continue;
        }
        if !(bytes[at].is_ascii_digit() || bytes[at] == b'.') {
            at += 1;
            continue;
        }
        let behind = |back: usize| at.checked_sub(back).map(|place| bytes[place]);
        let in_name = behind(1).is_some_and(|byte| byte == b'#' || byte == b'_' || (!letters_are_commands && byte.is_ascii_alphabetic()))
            || (!letters_are_commands && behind(1) == Some(b'-') && behind(2).is_some_and(|byte| byte.is_ascii_alphabetic()));
        let whole = &text[at..at + digits_from(at)];
        at += whole.len();
        let mut fraction = "";
        if bytes.get(at) == Some(&b'.') {
            let digits = digits_from(at + 1);
            fraction = &text[at + 1..at + 1 + digits];
            at += 1 + digits;
        }
        // An exponent is one only with digits after it (`1e` and `1em` are a number and a letter).
        let mut exponent = 0_i64;
        if matches!(bytes.get(at), Some(b'e' | b'E')) {
            let sign_at = at + 1;
            let negative = bytes.get(sign_at) == Some(&b'-');
            let first = if matches!(bytes.get(sign_at), Some(b'-' | b'+')) { sign_at + 1 } else { sign_at };
            let digits = digits_from(first);
            if digits > 0 {
                // More digits than a number takes are far past any limit.
                exponent = text[first..first + digits].parse::<i64>().unwrap_or(i64::MAX / 4);
                if negative {
                    exponent = -exponent;
                }
                at = first + digits;
            }
        }
        // The digits in front of the point where the first that is not a zero is, which is negative for a number below a tenth.
        let before_point = match whole.trim_start_matches('0').len() {
            0 => match fraction.find(|digit| digit != '0') {
                Some(zeros) => -(zeros as i64),
                None => continue,
            },
            held => held as i64,
        };
        if !in_name && before_point.saturating_add(exponent) > 7 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests;
