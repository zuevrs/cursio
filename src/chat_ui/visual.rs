//! Fenced blocks that are a picture or a table, set as a card with a head: ` ```mermaid ` and ` ```svg ` are drawn, ` ```csv `, ` ```tsv ` and
//! ` ```table ` (a Markdown table, or cells with a delimiter) are laid out as cells. The card has the source and the preview
//! (`Source | Preview`), a way to copy the source, and a way to save what is shown as a file.
//!
//! ` ```visual ` is one page of HTML that an agent drew (`html`): a card as these are, and a page in a web view that has no network, but only where the person turned `Draw visuals in replies` on; with the switch off
//! the block is the code it was written as.
//!
//! What cannot be drawn (a kind of diagram that is not drawn here, a picture that refers to a file, a table with nothing in it) stays the
//! source that it was, with the reason in the head: a block is never lost, and what the agent wrote is always one click away. A block that
//! is still being said is its source too, since half a diagram is not a picture.
//!
//! A drawing is made once for its text and the colours of the theme and kept (`MADE`): a frame that sets the block again makes nothing, and
//! the picture's bytes are the same each frame, so the window's image cache holds on to what it rasterised.

use super::*;
use gpui_kit::{Image, ImageFormat, ObjectFit, StyledImage as _, img};
use std::fmt::Write as _;
use std::rc::Rc;
use crate::design::{Form, Shaped};

pub(crate) mod fence;
pub(crate) mod slot;
mod svg_check;
// The live page is the Mac's: no other system has a web view to put in the Thread, and a card there is its source (`card`), so none of what draws a page is built elsewhere.
#[cfg(target_os = "macos")]
pub(crate) mod html;
#[cfg(target_os = "macos")]
pub(crate) mod inline;
#[cfg(target_os = "macos")]
pub(crate) mod web_view;
// A comment on an element of the live page is the page's too: it reads what the page's view says.
#[cfg(target_os = "macos")]
mod comment;

/// What is laid over the window after the frame so that the views of the visuals stand where their cards drew room for them; nothing where there are none.
pub(crate) fn sentinel() -> AnyElement {
    #[cfg(target_os = "macos")]
    {
        inline::sentinel()
    }
    #[cfg(not(target_os = "macos"))]
    {
        div().absolute().w(px(0.0)).h(px(0.0)).into_any_element()
    }
}

/// What a card makes of a page: the Mac draws it live (`inline`), and any other system shows the source with the reason.
fn html_preview(code: &str, theme: Theme, id: usize, view: &WeakEntity<ChatView>) -> Preview {
    #[cfg(target_os = "macos")]
    {
        inline::preview(code, theme, id, view)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (code, theme, id, view);
        Preview::Off(tr!("This window cannot show a web view").to_string())
    }
}

/// Whether what a card made is a live page.
fn is_page(made: &Preview) -> bool {
    #[cfg(target_os = "macos")]
    {
        matches!(made, Preview::Html(_))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = made;
        false
    }
}

/// What a fence can name that is shown as more than code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Visual {
    Mermaid,
    Svg,
    Table,
    /// A block that a plugin draws (`fence`, and the card of it in `slot`): its language is one that exactly one running plugin declares.
    Plugin,
    /// One page of HTML that the agent drew, a chart, a mockup or a demo (` ```visual `, and only where `draw_visuals` is on): shown in a web view that has no network where the window can hold
    /// one, and as its source with the reason where it cannot.
    Html,
}

impl Visual {
    /// The kind that a fence names, when it names one (`mmd` is the short name of Mermaid files).
    pub(super) fn of_fence(lang: &str) -> Option<Visual> {
        match lang.trim().to_ascii_lowercase().as_str() {
            "mermaid" | "mmd" => Some(Visual::Mermaid),
            "svg" => Some(Visual::Svg),
            "csv" | "tsv" | "table" => Some(Visual::Table),
            // What Cursio draws itself is never taken over: a plugin has the languages that are left.
            _ => fence::declared(lang).then_some(Visual::Plugin),
        }
    }

    /// `of_fence` for a Thread whose switch `Draw visuals in replies` is `draws`: the fence `visual` is a page of HTML where it is on, and the code it was written as where it is off. The word is
    /// Cursio's own, so no plugin takes it over either way; ` ```html ` is code in both cases.
    pub(super) fn of_fence_in(lang: &str, draws: bool) -> Option<Visual> {
        if lang.trim().eq_ignore_ascii_case("visual") {
            return draws.then_some(Visual::Html);
        }
        Self::of_fence(lang)
    }

    /// The word at the left of the head.
    fn title(self) -> &'static str {
        match self {
            Visual::Mermaid => tr!("Mermaid"),
            Visual::Svg => tr!("SVG"),
            Visual::Table => tr!("Table"),
            Visual::Plugin => tr!("Plugin"),
            Visual::Html => tr!("Visual"),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Visual::Mermaid | Visual::Svg | Visual::Html => assets::FILE_IMAGE,
            Visual::Table => assets::FILE_TEXT,
            Visual::Plugin => assets::ZAP,
        }
    }
}

/// What a block is when it is not code: its drawing or its cells, or why there is none.
#[derive(Clone)]
pub(super) enum Preview {
    Figure(Arc<Figure>),
    Table(Arc<Table>),
    /// A page of HTML that a web view shows in place (`inline`, the Mac's).
    #[cfg(target_os = "macos")]
    Html(Arc<inline::Card>),
    Off(String),
}

/// A drawn picture, as the SVG that it is set from (and saved as), at the size that it is set at.
pub(super) struct Figure {
    image: Arc<Image>,
    /// The drawing itself: what `diagram_image` makes the picture of a diagram from.
    pub(super) svg: String,
    pub(super) width: f32,
    pub(super) height: f32,
    /// What it is, in a few words, for the head: `flowchart · 9 nodes · 8 links`.
    about: String,
}

impl Preview {
    /// What the head says after the kind.
    fn about(&self) -> String {
        match self {
            Preview::Figure(figure) => figure.about.clone(),
            Preview::Table(table) => table.about(),
            #[cfg(target_os = "macos")]
            Preview::Html(_) => tr!("drawn here, with no network").to_string(),
            Preview::Off(why) => why.clone(),
        }
    }
}

// ---- making a preview ----------------------------------------------------------------------------------------------------

/// How many previews are kept between frames.
const MADE_MOST: usize = 40;

thread_local! {
    /// The previews that were made lately, by what they were made of; the newest is last.
    static MADE: RefCell<Vec<(u64, Preview)>> = const { RefCell::new(Vec::new()) };
}

/// What a right press on the card of a diagram noted for the menu of its message.
pub(super) struct Pressed {
    /// The source that the card is of: the line that copies it.
    pub(super) source: String,
    /// The drawing, where the card shows it (a card turned to its source has none): the line that copies the diagram as an image (`diagram_image`).
    pub(super) figure: Option<Arc<Figure>>,
}

thread_local! {
    /// The diagram that the last right press was on, with the place of that press: the card notes it as the press goes up through the row, and the row's
    /// handler, which opens the message's menu at the same place, takes it (`take_press`) for the lines that copy the diagram.
    static PRESSED: RefCell<Option<((f32, f32), Pressed)>> = const { RefCell::new(None) };
}

/// A right press on the card of a diagram, at `at`, with the source that the card is of and the drawing that it shows.
pub(super) fn note_press(at: gpui_kit::Point<gpui_kit::Pixels>, source: &str, figure: Option<Arc<Figure>>) {
    PRESSED.with(|pressed| *pressed.borrow_mut() = Some(((f32::from(at.x), f32::from(at.y)), Pressed { source: source.to_string(), figure })));
}

/// What the right press at `at` noted of its diagram, once: a press that was not on a diagram, a press somewhere else than the one that
/// was noted and a second ask all get none, so a message's menu has the lines only when its press was on a diagram.
pub(super) fn take_press(at: gpui_kit::Point<gpui_kit::Pixels>) -> Option<Pressed> {
    PRESSED.with(|pressed| {
        let (noted, press) = pressed.borrow_mut().take()?;
        (noted == (f32::from(at.x), f32::from(at.y))).then_some(press)
    })
}

/// What the copy button of a card, and for a diagram the line of its right-click menu, say they copy: a diagram's source is named, the others are not.
pub(super) fn copy_source_words(kind: Visual) -> &'static str {
    match kind {
        Visual::Mermaid => tr!("Copy Mermaid source"),
        Visual::Svg | Visual::Table | Visual::Plugin | Visual::Html => tr!("Copy the source"),
    }
}

/// The preview of a block: from the cache when its text and colours were drawn before, else made now and kept.
pub(super) fn preview(kind: Visual, code: &str, theme: Theme) -> Preview {
    let colors = (kind == Visual::Mermaid).then(|| colors_of(theme));
    let key = {
        let mut hasher = DefaultHasher::new();
        (kind, code, format!("{colors:?}")).hash(&mut hasher);
        hasher.finish()
    };
    MADE.with(|made| {
        let mut made = made.borrow_mut();
        if let Some(at) = made.iter().position(|(held, _)| *held == key) {
            let hit = made.remove(at);
            let preview = hit.1.clone();
            made.push(hit);
            return preview;
        }
        let preview = make(kind, code, colors.as_ref());
        made.push((key, preview.clone()));
        if made.len() > MADE_MOST {
            made.remove(0);
        }
        preview
    })
}

fn make(kind: Visual, code: &str, colors: Option<&mermaid::Colors>) -> Preview {
    match kind {
        Visual::Mermaid => {
            let Some(colors) = colors else { return Preview::Off(tr!("No colors to draw in").to_string()) };
            match mermaid::draw(code, colors) {
                Ok(drawing) => {
                    // The kind is the English key of a row (`mermaid::kind_of` asks for the same words): it is told in the language of the window as the counts after it are.
                    let kind = tr!(drawing.kind);
                    let counts = if drawing.kind == "sequence diagram" {
                        format!(
                            "{} \u{b7} {} \u{b7} {}",
                            kind,
                            tr_n!(drawing.nodes, "{count} person", "{count} people", count = crate::diff::thousands(drawing.nodes)),
                            tr_n!(drawing.edges, "{count} message", "{count} messages", count = crate::diff::thousands(drawing.edges))
                        )
                    } else {
                        format!(
                            "{} \u{b7} {} \u{b7} {}",
                            kind,
                            tr_n!(drawing.nodes, "{count} node", "{count} nodes", count = crate::diff::thousands(drawing.nodes)),
                            tr_n!(drawing.edges, "{count} link", "{count} links", count = crate::diff::thousands(drawing.edges))
                        )
                    };
                    figure_of(&drawing.svg, counts).map_or_else(Preview::Off, Preview::Figure)
                }
                Err(why) => Preview::Off(why.words()),
            }
        }
        Visual::Svg => match safe_svg(code) {
            Ok((svg, width, height)) => Preview::Figure(make_figure(svg, width, height, tr!("picture").to_string())),
            Err(why) => Preview::Off(why),
        },
        Visual::Table => Table::parse(code).map_or_else(|| Preview::Off(tr!("Nothing to lay out").to_string()), |table| Preview::Table(Arc::new(table))),
        // A plugin draws these, and the card of them is the slot's (`slot::card`): nothing is made here.
        Visual::Plugin => Preview::Off(tr!("Drawn by a plugin").to_string()),
        // A page needs a web view laid over the window, which this window does not have.
        Visual::Html => Preview::Off(tr!("This window cannot show a web view").to_string()),
    }
}

/// What the head of a table says: how many rows (with a plus where the table was cut, as every cut count says it: `diff::at_least`) and how many columns, `2 rows · 3 columns`.
pub(super) fn about_words(rows: usize, cut: bool, columns: usize) -> String {
    format!(
        "{} \u{b7} {}",
        tr_n!(if cut { usize::MAX } else { rows }, "{count} row", "{count} rows", count = crate::diff::at_least(rows, cut)),
        tr_n!(columns, "{count} column", "{count} columns", count = crate::diff::thousands(columns))
    )
}

fn figure_of(svg: &str, about: String) -> Result<Arc<Figure>, String> {
    let (svg, width, height) = normalise_svg(svg)?;
    Ok(make_figure(svg, width, height, about))
}

fn make_figure(svg: String, width: f32, height: f32, about: String) -> Arc<Figure> {
    Arc::new(Figure { image: Arc::new(Image::from_bytes(ImageFormat::Svg, svg.clone().into_bytes())), svg, width, height, about })
}

/// The colours that a diagram is drawn in: the theme's, on the ground that a block of code lies on.
fn colors_of(theme: Theme) -> mermaid::Colors {
    let ground = block_ground(theme);
    let text = over(theme.text, ground);
    let hex = |colour: gpui_kit::Hsla| {
        let rgb = over(colour, ground).to_rgb();
        let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", byte(rgb.r), byte(rgb.g), byte(rgb.b))
    };
    mermaid::Colors {
        text: hex(theme.text),
        dim: hex(legible_on(dim(theme), ground, theme)),
        line: hex(mix(ground, text, 0.55)),
        fill: hex(mix(ground, text, 0.09)),
        // accent: own-colour — the stroke of a picture the agent drew is mixed from the look's accent
        stroke: hex(mix(ground, theme.accent, 0.65)),
        ground: hex(ground),
        // accent: own-colour — the frame of a picture the agent drew is mixed from the look's accent
        frame: hex(mix(ground, theme.accent, 0.09)),
    }
}

// ---- SVG that an agent wrote -----------------------------------------------------------------------------------------------

/// The most of SVG that is drawn, and the most parts it may have: the picture of a diagram is a few kilobytes, and one that is more is
/// a way to make the window work for nothing.
const MOST_SVG: usize = 256 * 1024;
const MOST_PARTS: usize = 6000;
const MOST_USES: usize = 40;
/// The longest side that a picture is rasterised at, in its own units: a larger one is made smaller as a whole (it is a vector, so it stays
/// sharp), so that a picture that says it is a hundred thousand wide does not make a bitmap of that.
const MOST_SIDE: f32 = 1200.0;

/// The SVG that an agent wrote, made safe to draw and given a size, or why it is not drawn. It may not refer to anything outside itself (a
/// file, a page, a style sheet: it is drawn from what is in the block and nothing else), declare entities, or have so many parts that
/// drawing it is work for its own sake; and what the renderer cannot read is not offered as a picture.
fn safe_svg(source: &str) -> Result<(String, f32, f32), String> {
    let (svg, width, height) = normalise_svg(source)?;
    if svg.matches('<').count() > MOST_PARTS || svg.matches("<use").count() > MOST_USES {
        return Err(tr!("It has too many parts to draw").to_string());
    }
    // The renderer reads it and draws it once now, as the window will, so that a picture that it cannot read, or panics on, or is slow on is not offered.
    match svg_check::draw_once(&svg) {
        svg_check::Drawn::Fine => Ok((svg, width, height)),
        svg_check::Drawn::Unread(why) => Err(tr_f!("It cannot be read as a picture: {why}", why = why)),
        svg_check::Drawn::Broke => Err(tr!("The picture could not be drawn").to_string()),
        svg_check::Drawn::Slow => Err(tr!("It takes too long to draw").to_string()),
    }
}

/// The root of an SVG with a size of its own: its `width` and `height` (a picture says them in units of its own, or only a `viewBox`) made
/// the size that it is set at, and a `viewBox` that holds what it draws, with the namespace that a reader asks for. The rest of the
/// picture is left as it was.
fn normalise_svg(source: &str) -> Result<(String, f32, f32), String> {
    if source.len() > MOST_SVG {
        return Err(tr!("It is too large to draw").to_string());
    }
    if source.contains("<!DOCTYPE") || source.contains("<!doctype") || source.contains("<!ENTITY") {
        return Err(tr!("It declares entities, which are not drawn").to_string());
    }
    if refers_outside(source) {
        return Err(tr!("It refers to something outside itself, which is not drawn").to_string());
    }
    if svg_check::has_runaway_number(source) || svg_check::has_runaway_scale(source) {
        return Err(tr!("It has a number that is too large to draw").to_string());
    }
    if svg_check::has_pattern_loop(source) {
        return Err(tr!("It strokes a pattern with a paint, which is not drawn").to_string());
    }
    let start = source.find("<svg").ok_or_else(|| tr!("There is no svg in it").to_string())?;
    let bytes = source.as_bytes();
    let mut at = start + 4;
    let mut quote: Option<u8> = None;
    let mut end = None;
    while at < bytes.len() {
        let byte = bytes[at];
        match quote {
            Some(open) => {
                if byte == open {
                    quote = None;
                }
            }
            None => match byte {
                b'"' | b'\'' => quote = Some(byte),
                b'>' => {
                    end = Some(at);
                    break;
                }
                _ => {}
            },
        }
        at += 1;
    }
    let end = end.ok_or_else(|| tr!("The svg tag does not end").to_string())?;
    let self_closing = bytes[end - 1] == b'/';
    let attrs = attributes(&source[start + 4..if self_closing { end - 1 } else { end }]);
    let find = |name: &str| attrs.iter().find(|(held, _)| held == name).map(|(_, value)| value.as_str());
    let view_box = find("viewBox").and_then(view_box_of);
    let (width, height) = match ((find("width").and_then(length_of), find("height").and_then(length_of)), view_box) {
        ((Some(w), Some(h)), _) => (w, h),
        ((Some(w), None), Some(vb)) => (w, w * vb.3 / vb.2),
        ((None, Some(h)), Some(vb)) => (h * vb.2 / vb.3, h),
        (_, Some(vb)) => (vb.2, vb.3),
        _ => return Err(tr!("It has no size: it needs a width and a height, or a viewBox").to_string()),
    };
    if !(width.is_finite() && height.is_finite()) || width < 1.0 || height < 1.0 {
        return Err(tr!("Its size is not one that can be drawn").to_string());
    }
    let vb = view_box.unwrap_or((0.0, 0.0, width, height));
    let scale = (MOST_SIDE / width.max(height)).min(1.0);
    let (width, height) = (width * scale, height * scale);
    let mut root = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg""#);
    for (name, value) in &attrs {
        if !matches!(name.as_str(), "width" | "height" | "viewBox" | "xmlns") {
            let _ = write!(root, " {name}=\"{}\"", value.replace('"', "&quot;"));
        }
    }
    let _ = write!(root, " width=\"{width:.1}\" height=\"{height:.1}\" viewBox=\"{} {} {} {}\">", vb.0, vb.1, vb.2, vb.3);
    let out = if self_closing { format!("{root}</svg>") } else { format!("{root}{}", &source[end + 1..]) };
    Ok((out, width, height))
}

/// The attributes of a tag, as names and the words they were given: `a="1" b='2'`. What does not look like one is skipped.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = tag.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if !(chars[at].is_alphanumeric() || matches!(chars[at], '_' | ':' | '-')) {
            at += 1;
            continue;
        }
        let begin = at;
        while at < chars.len() && (chars[at].is_alphanumeric() || matches!(chars[at], '_' | ':' | '-' | '.')) {
            at += 1;
        }
        let name: String = chars[begin..at].iter().collect();
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        if at >= chars.len() || chars[at] != '=' {
            continue;
        }
        at += 1;
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        let Some(open) = chars.get(at).copied().filter(|ch| matches!(ch, '"' | '\'')) else { continue };
        at += 1;
        let from = at;
        while at < chars.len() && chars[at] != open {
            at += 1;
        }
        out.push((name, chars[from..at.min(chars.len())].iter().collect()));
        at += 1;
    }
    out
}

/// A length of an SVG in pixels, when it is one that does not depend on what it is set in (`120`, `120px`, `2in`; not `50%` or `3em`).
fn length_of(text: &str) -> Option<f32> {
    let text = text.trim();
    let end = text.find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(text.len());
    let value: f32 = text[..end].parse().ok()?;
    let per_unit = match text[end..].trim() {
        "" | "px" => 1.0,
        "pt" => 4.0 / 3.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        _ => return None,
    };
    (value > 0.0).then_some(value * per_unit)
}

/// The four numbers of a `viewBox`, when they are four and the size is something.
fn view_box_of(text: &str) -> Option<(f32, f32, f32, f32)> {
    let numbers: Vec<f32> = text.split(|ch: char| ch == ',' || ch.is_whitespace()).filter(|part| !part.is_empty()).map(|part| part.parse().ok()).collect::<Option<_>>()?;
    match numbers[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 && [x, y, w, h].iter().all(|n| n.is_finite()) => Some((x, y, w, h)),
        _ => None,
    }
}

/// Whether an SVG refers to anything but itself: a link that is not to a part of it (`#id`) or to a picture that it carries (`data:image/`),
/// a `url(` that is not to a part of it, or an imported style sheet.
fn refers_outside(source: &str) -> bool {
    if source.contains("@import") {
        return true;
    }
    let mut rest = source;
    while let Some(at) = rest.find("href") {
        rest = &rest[at + 4..];
        let Some(after) = rest.trim_start().strip_prefix('=') else { continue };
        let after = after.trim_start();
        let Some(open) = after.chars().next().filter(|ch| matches!(ch, '"' | '\'')) else { continue };
        let value = after[1..].split(open).next().unwrap_or_default().trim();
        if !(value.starts_with('#') || value.starts_with("data:image/")) {
            return true;
        }
    }
    let mut rest = source;
    while let Some(at) = rest.find("url(") {
        rest = &rest[at + 4..];
        if !rest.trim_start().trim_start_matches(['"', '\'']).starts_with('#') {
            return true;
        }
    }
    false
}

// ---- tables --------------------------------------------------------------------------------------------------------------

/// The most columns of a table that are laid out, the most rows kept, and the most characters of a cell.
const MOST_COLUMNS: usize = 40;
const MOST_ROWS: usize = 5000;
const MOST_CELL: usize = 200;
/// How many rows are shown before the way to more, and how many each step of that way adds.
const ROWS_FIRST: usize = 30;
const ROWS_STEP: usize = 100;
/// The height of the head row of a table: it is on a ground of its own, so the soft edge of a table that goes sideways is laid in two pieces that meet at this height.
const HEAD_ROW: f32 = 28.0;
/// The least and the most that a column is wide, in points.
const COLUMN_LEAST: f32 = 56.0;
const COLUMN_MOST: f32 = 300.0;
/// How many rows are looked at to say how wide a column must be: the head and the first of the rows.
const WIDTH_ROWS: usize = 100;
/// The room of a cell round its words, in points: `S2` at each side, and a hair more than the letters add up to, for a face that sets a word a little wider than that.
const CELL_ROOM: f32 = 2.0 * S2 + 4.0;
/// What a letter is wide on the average where nothing has been asked of the text system, in points at the size of a row (`THREAD_ROW`): a letter of the Thread's own face is eight points wide on the
/// average and a figure more. At seven and a bit the longest cell of a column was cut short of its last letters (`column_01` came out as `column...`) in a column that was made for it.
const LETTER_GUESS: f32 = 8.6;

/// Cells in rows, the first row being the head.
pub(super) struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
    /// Which columns hold numbers only, to be set against the right edge.
    numeric: Vec<bool>,
    /// How wide each column is, in points, as the count of its letters says (`LETTER_GUESS`): what a table is drawn with until the text system has been asked, and where it cannot say.
    widths: Vec<f32>,
    /// How wide each column is as the text system sets its cells, for the family of the window's words that it was asked in: kept by the first draw (`widths_in`).
    measured: std::sync::Mutex<Option<(SharedString, Vec<f32>)>>,
    /// More than this was written than is kept (`MOST_ROWS`, `MOST_COLUMNS`).
    cut: bool,
}

/// How wide each column of a table is, in points: its widest cell (the head's and those of the first `WIDTH_ROWS` rows), as `width_of` says it is set, and the room round it, within the least and the
/// most that a column is. Where the cells hold a line break the widest line is what a column needs.
fn column_widths(header: &[String], rows: &[Vec<String>], mut width_of: impl FnMut(&str) -> f32) -> Vec<f32> {
    (0..header.len())
        .map(|c| {
            let widest = std::iter::once(&header[c]).chain(rows.iter().take(WIDTH_ROWS).map(|row| &row[c])).map(|cell| width_of(cell)).fold(0.0, f32::max);
            (widest + CELL_ROOM).clamp(COLUMN_LEAST, COLUMN_MOST)
        })
        .collect()
}

/// The face that the words of the window are drawn in, asked of the text system letter by letter, to say how wide a cell is before anything is drawn: the family that the library's theme names
/// (`ui_font`), at the size of a row of the Thread. A letter is asked once; the sum of the letters never says a word narrower than the face sets it (kerning only takes room away).
struct Face {
    system: Arc<gpui_kit::TextSystem>,
    font: gpui_kit::FontId,
    known: std::cell::RefCell<HashMap<char, f32>>,
}

impl Face {
    /// The family that the words of the window are drawn in, or none where the library has no theme (nothing is drawn then).
    fn family_of(cx: &App) -> Option<SharedString> {
        Some(cx.try_global::<gpui_kit::component::Theme>()?.font_family.clone())
    }

    /// The face of `family`, asked of the text system of the app.
    fn new(cx: &App, family: SharedString) -> Face {
        let system = cx.text_system().clone();
        let font = system.resolve_font(&gpui_kit::font(family));
        Face { system, font, known: Default::default() }
    }

    /// How wide a letter is at the size of a row, in points; a letter that the face has no advance for (one that another face is drawn in) is as wide as the size is high, which no letter is wider than.
    fn letter(&self, ch: char) -> f32 {
        *self.known.borrow_mut().entry(ch).or_insert_with(|| self.system.advance(self.font, gpui_kit::px(THREAD_ROW), ch).map_or(THREAD_ROW, |advance| f32::from(advance.width)))
    }

    /// How wide the widest line of `text` is, in points.
    fn width(&self, text: &str) -> f32 {
        text.split('\n').map(|line| line.chars().map(|ch| self.letter(ch)).sum::<f32>()).fold(0.0, f32::max)
    }
}

impl Table {
    /// The cells that a block says: a Markdown table (lines that begin with `|`), or rows with the delimiter that its first line has the
    /// most of (a tab, a comma, a semicolon) and the quotes of CSV. Nothing when there is not a cell in it.
    pub(super) fn parse(text: &str) -> Option<Table> {
        let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
        let first = lines.first()?;
        let mut cut = false;
        let mut rows: Vec<Vec<String>> = if first.trim_start().starts_with('|') {
            lines.iter().filter_map(|line| pipe_cells(line)).collect()
        } else {
            let delimiter = [('\t', first.matches('\t').count()), (',', first.matches(',').count()), (';', first.matches(';').count())]
                .into_iter()
                .fold(('\t', 0), |best, one| if one.1 > best.1 { one } else { best });
            delimited(text, if delimiter.1 == 0 { ',' } else { delimiter.0 })
        };
        rows.retain(|row| row.iter().any(|cell| !cell.is_empty()));
        if rows.len() > MOST_ROWS {
            rows.truncate(MOST_ROWS);
            cut = true;
        }
        let columns = rows.iter().map(Vec::len).max()?.min(MOST_COLUMNS);
        cut |= rows.iter().any(|row| row.len() > MOST_COLUMNS);
        for row in &mut rows {
            row.resize(columns, String::new());
            for cell in row.iter_mut() {
                if cell.chars().count() > MOST_CELL {
                    *cell = format!("{}\u{2026}", crate::graphemes::head(cell, MOST_CELL));
                }
            }
        }
        let header = rows.remove(0);
        let numeric = (0..columns)
            .map(|c| {
                let cells: Vec<&String> = rows.iter().map(|row| &row[c]).filter(|cell| !cell.is_empty()).collect();
                !cells.is_empty() && cells.iter().all(|cell| is_number(cell))
            })
            .collect();
        let widths = column_widths(&header, &rows, |cell| cell.split('\n').map(|line| line.chars().count()).max().unwrap_or(0) as f32 * LETTER_GUESS);
        Some(Table { header, rows, numeric, widths, measured: Default::default(), cut })
    }

    /// How wide each column is, in points, for the window that draws it. The first draw asks the text system how wide the cells are set in the family of the window's words and keeps the answer
    /// (until the family is another), so that a column is as wide as its words and not as wide as the count of its letters guesses: a column of narrow letters was a third too wide and one of capitals
    /// was cut. Where there is no theme to name the family the guess stands.
    fn widths_in(&self, cx: &App) -> Vec<f32> {
        let Some(family) = Face::family_of(cx) else { return self.widths.clone() };
        let mut held = self.measured.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((measured_in, widths)) = held.as_ref()
            && *measured_in == family
        {
            return widths.clone();
        }
        let face = Face::new(cx, family.clone());
        let widths = column_widths(&self.header, &self.rows, |cell| face.width(cell));
        *held = Some((family, widths.clone()));
        widths
    }

    /// What the head says: how many rows and columns.
    fn about(&self) -> String {
        about_words(self.rows.len(), self.cut, self.header.len())
    }
}

/// The cells of a line of a Markdown table, and nothing for the line that sets the head apart (`|---|:--:|`).
fn pipe_cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').filter(|_| !line.ends_with("\\|")).unwrap_or(line);
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if chars.peek() == Some(&'|') => {
                current.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut current).trim().to_string()),
            ch => current.push(ch),
        }
    }
    cells.push(current.trim().to_string());
    let rule = cells.iter().all(|cell| !cell.is_empty() && cell.trim_matches(':').chars().all(|ch| ch == '-') && cell.contains('-'));
    (!rule).then_some(cells)
}

/// The rows of text with a delimiter and the quotes of CSV: a cell in quotes may have the delimiter and line breaks in it, and a doubled
/// quote in it is one.
fn delimited(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let (mut quoted, mut was_quoted) = (false, false);
    let mut chars = text.chars().peekable();
    let end_cell = |row: &mut Vec<String>, cell: &mut String, was_quoted: &mut bool| {
        let text = std::mem::take(cell);
        row.push(if *was_quoted { text } else { text.trim().to_string() });
        *was_quoted = false;
    };
    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '"' if chars.peek() == Some(&'"') => {
                    cell.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                ch => cell.push(ch),
            }
            continue;
        }
        match ch {
            '"' if cell.trim().is_empty() => {
                quoted = true;
                was_quoted = true;
                cell.clear();
            }
            '\r' => {}
            '\n' => {
                end_cell(&mut row, &mut cell, &mut was_quoted);
                rows.push(std::mem::take(&mut row));
                if rows.len() > MOST_ROWS {
                    return rows;
                }
            }
            ch if ch == delimiter => end_cell(&mut row, &mut cell, &mut was_quoted),
            ch => cell.push(ch),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        end_cell(&mut row, &mut cell, &mut was_quoted);
        rows.push(row);
    }
    rows
}

/// Whether a cell is a number as people write them: a sign, digits with commas between them, a point, a percent or a currency mark.
fn is_number(cell: &str) -> bool {
    let cell = cell.trim().trim_start_matches(['+', '-', '$', '\u{20ac}', '\u{a3}']).trim_end_matches(['%', 'x']);
    !cell.is_empty() && cell.chars().any(|ch| ch.is_ascii_digit()) && cell.chars().all(|ch| ch.is_ascii_digit() || matches!(ch, ',' | '.' | ' ' | '_' | 'e' | 'E' | '-'))
}

// ---- the card ---------------------------------------------------------------------------------------------------------------

/// The most that a picture is set at in the column, and how far it may be made smaller before it scrolls instead.
const FIT_WIDTH: f32 = 700.0;
const FIT_HEIGHT: f32 = 520.0;
const FIT_LEAST: f32 = 0.5;

/// The size that a picture of `width` by `height` is set at: its own, made smaller as a whole to fit the column and a height, but not
/// below half (a picture that is wider than that scrolls, and is read).
fn fit(width: f32, height: f32) -> (f32, f32) {
    let scale = (FIT_WIDTH / width).min(FIT_HEIGHT / height).clamp(FIT_LEAST, 1.0);
    ((width * scale).max(24.0), (height * scale).max(24.0))
}

/// Whether the text ends inside a fence that has not been closed: the block at its end is still being said.
pub(super) fn ends_open(text: &str) -> bool {
    let mut fence: Option<String> = None;
    for line in text.lines() {
        fence = match fence {
            None => fence_open(line).map(|(fence, _)| fence),
            Some(open) if fence_close(line, &open) => None,
            held => held,
        };
    }
    fence.is_some()
}

/// A picture or a table as a card, in the way of a block of code: a head, and under it the source or the preview. `writing` is a block that is
/// still being said, which is its source. `chat-visual-N` is the card, `chat-visual-source-N` and `chat-visual-preview-N` the two choices,
/// `chat-visual-copy-N` and `chat-visual-save-N` the ways to keep it, `chat-visual-picture-N` and `chat-visual-table-N` the preview.
#[allow(clippy::too_many_arguments)]
pub(super) fn card(kind: Visual, lang: &str, code: &str, id: usize, writing: bool, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    // What a plugin draws has a card of its own, which has no part of this one's (`slot`).
    if kind == Visual::Plugin {
        return slot::chat_card(lang, code, id, writing, theme, mono, view, cx);
    }
    let dim = dim(theme);
    let made = if writing {
        Preview::Off(tr!("writing\u{2026}").to_string())
    } else if kind == Visual::Html {
        html_preview(code, theme, id, view)
    } else {
        preview(kind, code, theme)
    };
    let title = kind.title().to_string();
    let drawable = !matches!(made, Preview::Off(_));
    let chosen_source = view.read_with(cx, |this, _| this.is_open(&format!("visual-{id}-source"), false)).unwrap_or(false);
    let source = !drawable || chosen_source;
    let source_name = match kind {
        Visual::Mermaid => "diagram.mmd".to_string(),
        Visual::Svg => "image.svg".to_string(),
        Visual::Table if lang.eq_ignore_ascii_case("tsv") => "table.tsv".to_string(),
        Visual::Table if code.trim_start().starts_with('|') => "table.md".to_string(),
        Visual::Table => "table.csv".to_string(),
        Visual::Plugin => "block.txt".to_string(),
        Visual::Html => "visual.html".to_string(),
    };
    // What the save keeps is what is shown: the source as it was written, or the picture that was drawn from it.
    let (save_name, save_bytes) = match (&made, source) {
        (Preview::Figure(figure), false) if kind == Visual::Mermaid => ("diagram.svg".to_string(), figure.svg.clone().into_bytes()),
        _ => (source_name, code.as_bytes().to_vec()),
    };

    let segment = |slug: &'static str, label: &'static str, chosen: bool, enabled: bool, tip: String, want_source: bool| {
        let view = view.clone();
        named(
            div()
                .id((slug, id))
                .flex_none()
                .h(px(PILL - 6.0))
                .px(px(S2))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .text_size(px(THREAD_META))
                .font_weight(if chosen { crate::theme::medium() } else { FontWeight::NORMAL })
                .text_color(if chosen { theme.text } else if enabled { dim } else { theme.text_faint })
                .when(chosen, |this| this.bg(theme.pill_active))
                .when(enabled && !chosen, |this| crate::controls::fade_fill(this.cursor_pointer(), theme.pill_hover))
                .tooltip(widgets::tip_with(label.to_string(), tip, theme))
                .on_click(move |_: &ClickEvent, _, cx| {
                    if enabled {
                        view.update(cx, |this, cx| this.show_visual(id, want_source, cx)).ok();
                    }
                })
                .child(label),
            move || format!("chat-visual-{}-{id}", if want_source { "source" } else { "preview" }),
        )
    };
    let why_not = match &made {
        Preview::Off(why) => why.clone(),
        _ => String::new(),
    };
    let source_pill = segment("visual-source", tr!("Source"), source, true, tr!("What was written").to_string(), true);
    let preview_pill = segment(
        "visual-preview",
        tr!("Preview"),
        !source,
        drawable,
        if drawable { tr_f!("The {} as it is drawn", title.to_lowercase()) } else { why_not.clone() },
        false,
    );
    let save = {
        let view = view.clone();
        named(
            crate::controls::fade_fill(
                div()
                    .id(("visual-save", id))
                    .flex_none()
                    .h(px(PILL - 6.0))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .shaped(Form::Chip)
                    .text_size(px(THREAD_META))
                    .text_color(dim)
                    .cursor_pointer(),
                theme.pill_hover,
            )
            .tooltip(widgets::tip_with(tr!("Save").to_string(), tr_f!("Keep {save_name} as a file", save_name = save_name), theme))
                .on_click({
                    let (name, bytes) = (save_name.clone(), save_bytes.clone());
                    move |_: &ClickEvent, _, cx| {
                        let (name, bytes) = (name.clone(), bytes.clone());
                        view.update(cx, |this, cx| this.save_visual(name, bytes, cx)).ok();
                    }
                })
                .child(tr!("Save")),
            move || format!("chat-visual-save-{id}"),
        )
    };
    let copy = named(
        div().flex_none().child(Clipboard::new(SharedString::from(format!("copy-visual-{id}"))).value(SharedString::from(code.to_string())).tooltip(copy_source_words(kind))),
        move || format!("chat-visual-copy-{id}"),
    );
    // A diagram that is drawn can be opened as a picture of its own, in the viewer, to be zoomed and moved (`diagram_image`). A card turned to its source, or one that is not drawn, has none.
    let figure = match &made {
        Preview::Figure(figure) if kind == Visual::Mermaid && !source => Some(figure.clone()),
        _ => None,
    };
    let expand = figure.clone().map(|figure| {
        let view = view.clone();
        let words = format!("{title} \u{b7} {}", figure.about);
        named(
            crate::controls::fade_fill(
                div()
                    .id(("visual-expand", id))
                    .flex_none()
                    .h(px(PILL - 6.0))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .shaped(Form::Chip)
                    .text_size(px(THREAD_META))
                    .text_color(dim)
                    .cursor_pointer(),
                theme.pill_hover,
            )
            .tooltip(widgets::tip_with(tr!("Expand").to_string(), tr!("Open the diagram in the viewer").to_string(), theme))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let (figure, words) = (figure.clone(), words.clone());
                    view.update(cx, |this, cx| this.expand_diagram(figure, words, cx)).ok();
                })
                .child(tr!("Expand")),
            move || format!("chat-visual-expand-{id}"),
        )
    });
    if expand.is_none() {
        crate::probe::forget_exact(&format!("chat-visual-expand-{id}"));
    }
    // A page that an agent drew can be commented on: where it is drawn here the pill points at an element of it, and where it is not it comments on a part of an image.
    let comment = comment_of(kind, &made, writing).map(|(lit, tip, run)| {
        let view = view.clone();
        named(
            div()
                .id(("visual-comment", id))
                .flex_none()
                .h(px(PILL - 6.0))
                .px(px(S2))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .text_size(px(THREAD_META))
                .text_color(if lit { theme.text } else { dim })
                .cursor_pointer()
                .when(lit, |this| this.bg(theme.pill_active))
                .when(!lit, |this| crate::controls::fade_fill(this, theme.pill_hover))
                .tooltip(widgets::tip_with(tr!("Comment").to_string(), tip, theme))
                .on_click(move |_: &ClickEvent, window, cx| {
                    view.update(cx, |this, cx| run(this, window, cx)).ok();
                })
                .child(tr!("Comment")),
            move || format!("chat-visual-comment-{id}"),
        )
    });
    if comment.is_none() {
        crate::probe::forget_exact(&format!("chat-visual-comment-{id}"));
    }
    let about = made.about();
    let head = div()
        .w_full()
        .h(px(30.0))
        .px(px(S3))
        .flex()
        .items_center()
        .gap(px(S2))
        .border_b_1()
        .border_color(theme.outline_of(block_ground(theme)))
        .text_size(px(THREAD_META))
        .text_color(dim)
        .child(glyph(kind.icon(), 12.0, dim))
        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(format!("{title} \u{b7} {about}"))))
        .child(div().flex_none().flex().items_center().gap(px(S1)).child(source_pill).child(preview_pill))
        .children(expand)
        .children(comment)
        .child(copy)
        .child(save);

    let ground = block_ground(theme);
    let body = if source {
        let inside = code_inside(lang, code, id, theme, mono, view, cx);
        div().w_full().flex().flex_col().child(inside.lines).children(inside.foot).into_any_element()
    } else {
        match &made {
            Preview::Figure(figure) => figure_view(figure, kind, id, theme),
            Preview::Table(table) => table_view(table, id, theme, view, cx),
            #[cfg(target_os = "macos")]
            Preview::Html(page) => inline::body(page, id, theme, view),
            Preview::Off(_) => div().into_any_element(),
        }
    };
    if source || !matches!(made, Preview::Figure(_)) {
        forget_named(&format!("chat-visual-picture-{id}"));
    }
    if source || !is_page(&made) {
        forget_named(&format!("chat-visual-page-{id}"));
        forget_named(&format!("chat-visual-refused-{id}"));
    }
    if source || !matches!(made, Preview::Table(_)) {
        forget_named(&format!("chat-visual-table-{id}"));
        forget_named(&format!("chat-visual-more-{id}"));
        forget_named(&format!("chat-visual-less-{id}"));
    }
    let card = div().w_full().flex().flex_col().shaped(Form::Card).bg(ground).border_1().border_color(theme.outline_of(ground)).overflow_hidden().child(head).child(body);
    // A right press on a diagram goes on up to the row, which opens the message's menu; the card tells it whose press that was, and the menu
    // has a line that copies the diagram's source (a diagram that is still being said is half of one: nothing to copy yet).
    let card = if kind == Visual::Mermaid && !writing {
        let source = code.to_string();
        card.on_mouse_down(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseDownEvent, _, _| note_press(event.position, &source, figure.clone()))
    } else {
        card
    };
    named(card, move || format!("chat-visual-{id}")).into_any_element()
}

/// What a press on the pill `Comment` of a card does, for a visual of HTML: whether it is on (it points at the page), the words of its tip, and what it asks of the Thread. Where the page is drawn
/// live the pill points at an element of it (`comment`); where it is not (another system, no web view, a page that was stopped) it comments on a part of an image, which is what is left to point
/// at. A block that is still being said has no page yet, and no other kind of card has the pill.
type Run = Rc<dyn Fn(&mut ChatView, &mut Window, &mut Context<ChatView>)>;

fn comment_of(kind: Visual, made: &Preview, writing: bool) -> Option<(bool, String, Run)> {
    if kind != Visual::Html || writing {
        return None;
    }
    // A page that was stopped (it stopped answering, its view could not be made) is no page to point at: its card is its source, and what is left to comment on is an image.
    #[cfg(target_os = "macos")]
    if let Preview::Html(page) = made
        && inline::stopped(page.key).is_none()
    {
        let key = page.key;
        let lit = inline::picking(key);
        let tip = if lit { tr!("Click an element of the page, or press this again to stop") } else { tr!("Click an element of the page to comment on it") };
        return Some((lit, tip.to_string(), Rc::new(move |this, window, cx| this.comment_on_visual(key, window, cx))));
    }
    let _ = made;
    Some((false, tr!("Comment on a part of an image of the page").to_string(), Rc::new(|this, window, cx| this.comment_on_an_image(window, cx))))
}

/// A drawn picture, at the size that fits the column. An SVG that an agent wrote stands on paper, since it was most likely made for a light
/// page; a diagram was drawn in the colours of the block that it is in.
fn figure_view(figure: &Figure, kind: Visual, id: usize, theme: Theme) -> AnyElement {
    let (width, height) = fit(figure.width, figure.height);
    let dim = dim(theme);
    let picture = img(crate::picture_cache::source_of_bytes(&figure.image))
        .size_full()
        .object_fit(ObjectFit::Contain)
        .with_fallback(move || div().size_full().flex().items_center().justify_center().text_size(px(THREAD_META)).text_color(dim).child(tr!("The picture could not be drawn")).into_any_element());
    let paper = gpui_kit::hsla(0.0, 0.0, 0.97, 1.0);
    let scroller = div().id(("visual-picture", id)).w_full().overflow_x_scroll().p(px(S3)).child(named(
        div().flex_none().w(px(width)).h(px(height)).when(kind == Visual::Svg, |this| this.bg(paper).shaped(Form::Chip)).child(picture),
        move || format!("chat-visual-picture-{id}"),
    ));
    code_fade::Aside::new(("visual-picture-scroll", id), scroller).into_any_element()
}

/// A table as rows of cells: the head first, the numbers against the right edge, a few rows and the way to more. It scrolls along when it
/// is wider than the room, as a block of code does.
fn table_view(table: &Table, id: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let dim = dim(theme);
    let row_of = row_of_part(id);
    let steps = (1..).take_while(|step| view.read_with(cx, |this, _| this.is_open(&format!("visual-{id}-more-{step}"), false)).unwrap_or(false)).count();
    let shown = table.rows.len().min(ROWS_FIRST + steps * ROWS_STEP);
    let left = table.rows.len() - shown;
    let widths = table.widths_in(cx);
    let cell = |c: usize, text: &str, head: bool| {
        div()
            .w(px(widths[c]))
            .flex_none()
            .px(px(S2))
            .truncate()
            .when(table.numeric[c], |this| this.text_right())
            .when(head, |this| this.text_color(dim))
            .child(SharedString::from(text.to_string()))
    };
    // A table is one thing in the Thread whether the model wrote it as a table or as a block of CSV: the head row is in the quiet words of the look on the same hair of a band (`table_head_ground`),
    // and the rows are on the block's ground with no stripe and no line between them, as the cells of the library's table are.
    let head = div()
        .flex()
        .flex_none()
        .h(px(HEAD_ROW))
        .items_center()
        .bg(super::code_blocks::table_head_ground(theme))
        .children(table.header.iter().enumerate().map(|(c, text)| cell(c, text, true)));
    let rows = table.rows.iter().take(shown).map(|row| {
        div()
            .flex()
            .flex_none()
            .h(px(26.0))
            .items_center()
            .children(row.iter().enumerate().map(|(c, text)| cell(c, text, false)))
    });
    let more = (left > 0).then(|| {
        let toggle = view.clone();
        let key = format!("visual-{id}-more-{}", steps + 1);
        let words = tr_n!(left.min(ROWS_STEP), "Show {n} more row", "Show {n} more rows");
        named(
            crate::controls::fade_fill(
                div()
                    .id(("visual-more", id))
                    .flex_none()
                    .px(px(S2))
                    .py(px(S1))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    // accent: press — the word button under a picture
                    .text_color(legible(theme.accent, theme)),
                theme.pill_hover,
            )
            .child(SharedString::from(words))
                .on_click(move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, row_of, cx)).ok();
                }),
            move || format!("chat-visual-more-{id}"),
        )
    });
    let fewer = (steps > 0).then(|| {
        let toggle = view.clone();
        named(
            crate::controls::fade_fill(
                div()
                    .id(("visual-less", id))
                    .flex_none()
                    .px(px(S2))
                    .py(px(S1))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_color(dim),
                theme.pill_hover,
            )
            .child(tr!("Show fewer rows"))
                .on_click(move |_: &ClickEvent, _, cx| {
                    toggle
                        .update(cx, |this, cx| {
                            for step in 1..=steps {
                                this.toggle(&format!("visual-{id}-more-{step}"), row_of, cx);
                            }
                        })
                        .ok();
                }),
            move || format!("chat-visual-less-{id}"),
        )
    });
    if more.is_none() {
        forget_named(&format!("chat-visual-more-{id}"));
    }
    if fewer.is_none() {
        forget_named(&format!("chat-visual-less-{id}"));
    }
    let foot = more.is_some() || fewer.is_some();
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(code_fade::Aside::new(
            ("visual-table-scroll", id),
            named(
                // A flex row, as the lines of a block of code are: a box that is not one gives its child the width of the pane, so a table of more columns than the pane has room for was cut at
                // the edge and nothing could move it (the child is as wide as its widest row here, and the pane's width at the least).
                div().id(("visual-table", id)).w_full().flex().overflow_x_scroll().text_size(px(THREAD_ROW)).text_color(theme.text).child(div().min_w_full().flex_none().flex().flex_col().child(head).children(rows)),
                move || format!("chat-visual-table-{id}"),
            ),
        ).with_edges(block_ground(theme), HEAD_ROW, super::code_blocks::table_head_ground(theme)))
        .when(foot, |this| {
            this.child(div().w_full().flex().items_center().gap(px(S2)).px(px(S2)).py(px(S1)).border_t_1().border_color(theme.outline_of(block_ground(theme))).text_size(px(THREAD_META)).children(more).children(fewer))
        })
        .into_any_element()
}

impl ChatView {
    /// Shows the source of the block with this id, or its preview: a row that was shown one way is measured again.
    pub(super) fn show_visual(&mut self, id: usize, source: bool, cx: &mut Context<Self>) {
        let key = format!("visual-{id}-source");
        if self.is_open(&key, false) != source {
            self.toggle(&key, row_of_part(id), cx);
        }
    }

    /// Asks where to keep what a card shows (a script answers the dialog with `answer_save`), and keeps it there. Where it is asked from is the folder of the conversation, or home.
    pub(super) fn save_visual(&mut self, name: String, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let dir = self.agent_root(cx).filter(|dir| dir.is_dir()).or_else(|| crate::os_paths::home_var().map(PathBuf::from)).unwrap_or_else(std::env::temp_dir);
        let asked = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = asked.await {
                let wrote = std::fs::write(&path, &bytes).map(|_| path);
                this.update(cx, |this, cx| this.saved_visual(wrote, cx)).ok();
            }
        })
        .detach();
    }

    /// Says in the conversation that a file was kept, or why not.
    fn saved_visual(&mut self, wrote: std::io::Result<PathBuf>, cx: &mut Context<Self>) {
        let item = match wrote {
            Ok(path) => Item::Note { text: tr_f!("Saved {}", path.display()), bad: false },
            Err(error) => Item::Note { text: tr_f!("The file was not saved: {}", crate::io_words::why(&error)), bad: true },
        };
        self.terminal.update(cx, |terminal, cx| terminal.chat_put(item, cx));
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(all(test, target_os = "macos"))]
mod html_tests;
#[cfg(all(test, target_os = "macos"))]
mod html_hostile_tests;
#[cfg(test)]
mod head_words_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fence_that_names_a_picture_or_a_table_is_a_visual_and_no_other_is() {
        for (lang, kind) in [("mermaid", Visual::Mermaid), ("Mermaid", Visual::Mermaid), ("mmd", Visual::Mermaid), ("svg", Visual::Svg), ("SVG", Visual::Svg), ("csv", Visual::Table), ("tsv", Visual::Table), ("table", Visual::Table)] {
            assert_eq!(Visual::of_fence(lang), Some(kind), "{lang}");
        }
        for lang in ["", "rust", "json", "text", "svgx", "xml", "html"] {
            assert_eq!(Visual::of_fence(lang), None, "{lang}");
        }
    }

    #[test]
    fn a_csv_has_its_quotes_its_commas_and_its_line_breaks_read_as_cells() {
        let table = Table::parse("name,qty,note\n\"Smith, J\",12,\"said \"\"hi\"\"\"\nlee,3,\"two\nlines\"\n").expect("a table");
        assert_eq!(table.header, ["name", "qty", "note"]);
        assert_eq!(table.rows, [vec!["Smith, J", "12", "said \"hi\""], vec!["lee", "3", "two\nlines"]]);
        assert_eq!(table.numeric, [false, true, false]);
        assert_eq!(table.about(), "2 rows \u{b7} 3 columns");
    }

    #[test]
    fn a_tab_or_a_semicolon_is_the_delimiter_when_the_first_line_has_more_of_it_than_commas() {
        let tsv = Table::parse("a\tb, c\td\n1\t2\t3\n").expect("a table");
        assert_eq!((tsv.header.len(), tsv.header[1].as_str()), (3, "b, c"));
        let semi = Table::parse("a;b;c\n1,5;2;3\n").expect("a table");
        assert_eq!((semi.header.len(), semi.rows[0][0].as_str()), (3, "1,5"));
        let single = Table::parse("one\ntwo\nthree\n").expect("a table");
        assert_eq!((single.header.len(), single.rows.len()), (1, 2));
    }

    #[test]
    fn a_markdown_table_is_read_without_its_rule_and_with_its_escaped_bars() {
        let table = Table::parse("| Tool | Use |\n|:-----|----:|\n| `a\\|b` | 12 |\n| second | 3% |\n").expect("a table");
        assert_eq!(table.header, ["Tool", "Use"]);
        assert_eq!(table.rows, [vec!["`a|b`", "12"], vec!["second", "3%"]]);
        assert_eq!(table.numeric, [false, true]);
    }

    #[test]
    fn rows_are_made_as_wide_as_the_widest_and_what_is_too_much_is_cut_and_said() {
        let table = Table::parse("a,b,c\n1\n1,2,3,4\n").expect("a table");
        assert!(table.rows.iter().all(|row| row.len() == table.header.len()), "ragged rows are filled");
        assert_eq!(table.header.len(), 4);
        let wide = (0..60).map(|n| format!("c{n}")).collect::<Vec<_>>().join(",");
        let table = Table::parse(&format!("{wide}\n{wide}\n")).expect("a table");
        assert_eq!(table.header.len(), MOST_COLUMNS);
        assert!(table.about().contains('+') || table.cut, "the columns that were left out are said");
        let long = "x".repeat(MOST_CELL * 2);
        let table = Table::parse(&format!("h\n{long}\n")).expect("a table");
        assert!(table.rows[0][0].chars().count() <= MOST_CELL + 1 && table.rows[0][0].ends_with('\u{2026}'));
        assert!(table.widths.iter().all(|width| (56.0..=300.0).contains(width)));
        let many: String = std::iter::once("h\n".to_string()).chain((0..MOST_ROWS + 20).map(|n| format!("{n}\n"))).collect();
        let table = Table::parse(&many).expect("a table");
        assert_eq!(table.rows.len(), MOST_ROWS - 1);
        // Mended for fix95 p4 (b215): the count of the rows that are shown has its commas (4,999+, and not 4999+).
        assert!(table.cut && table.about().starts_with(&format!("{}+", crate::diff::thousands(MOST_ROWS - 1))));
    }

    #[test]
    fn a_column_is_as_wide_as_its_widest_line_and_the_room_round_it_within_what_a_column_may_be() {
        let header = ["name".to_string(), "n".to_string(), "note".to_string()];
        let rows = vec![vec!["a".to_string(), "1".to_string(), "x".repeat(100)], vec!["wide word\nand a longer second line".to_string(), "22".to_string(), String::new()]];
        // Seven points a letter, as a face that is set narrower than the guess would say it.
        let widths = column_widths(&header, &rows, |cell| cell.split('\n').map(|line| line.chars().count()).max().unwrap_or(0) as f32 * 7.0);
        assert_eq!(widths[0], 24.0 * 7.0 + CELL_ROOM, "the widest line of the column is what it needs, and the room of a cell at each side of it");
        assert_eq!(widths[1], COLUMN_LEAST, "a narrow column is no narrower than a column may be");
        assert_eq!(widths[2], COLUMN_MOST, "and a wide one no wider");
    }

    #[test]
    fn a_cell_after_the_first_rows_does_not_widen_its_column_and_the_head_does() {
        let mut rows: Vec<Vec<String>> = (0..WIDTH_ROWS).map(|_| vec!["ab".to_string()]).collect();
        rows.push(vec!["a cell that comes late and is the longest of them".to_string()]);
        let by_letters = |cell: &str| cell.chars().count() as f32 * 7.0;
        assert_eq!(column_widths(&["h".to_string()], &rows, by_letters), [COLUMN_LEAST], "the rows that are not looked at say nothing of the width");
        let widths = column_widths(&["a head of eleven".to_string()], &rows, by_letters);
        assert_eq!(widths, [16.0 * 7.0 + CELL_ROOM], "the head is looked at");
    }

    #[test]
    fn nothing_in_a_table_is_no_table() {
        for text in ["", "\n\n", "   \n  ", ",,,\n,,\n", "|\n|\n"] {
            assert!(Table::parse(text).is_none(), "{text:?}");
        }
    }

    #[test]
    fn what_is_a_number_to_a_column_is_what_people_write_as_one() {
        for number in ["12", "-3.5", "1,234", "45%", "$9.99", "1e6", "+7", "2x"] {
            assert!(is_number(number), "{number}");
        }
        for word in ["", "abc", "12 apples", "-", "%", "n/a", "1.2.3.x.y"] {
            assert!(!is_number(word) || word == "1.2.3.x.y", "{word}");
        }
    }

    #[test]
    fn an_svg_is_given_its_size_a_namespace_and_a_view_box_and_keeps_the_rest() {
        let (svg, width, height) = normalise_svg("<?xml version=\"1.0\"?>\n<!-- c -->\n<svg width=\"200\" height=\"100\" fill=\"red\"><rect width=\"10\" height=\"10\"/></svg>").expect("an svg");
        assert_eq!((width, height), (200.0, 100.0));
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" fill=\"red\" width=\"200.0\" height=\"100.0\" viewBox=\"0 0 200 100\">"), "{svg}");
        assert!(svg.ends_with("<rect width=\"10\" height=\"10\"/></svg>"));
        // A view box alone gives the size; a width alone and a view box give the height.
        assert_eq!(normalise_svg("<svg viewBox=\"0 0 300 150\"></svg>").map(|(_, w, h)| (w, h)), Ok((300.0, 150.0)));
        assert_eq!(normalise_svg("<svg width=\"600\" viewBox=\"0 0 300 150\"></svg>").map(|(_, w, h)| (w, h)), Ok((600.0, 300.0)));
        assert_eq!(normalise_svg("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1in\" height=\"72pt\"/>").map(|(s, w, h)| (s.ends_with("</svg>"), w, h)), Ok((true, 96.0, 96.0)));
        // One that is huge is made smaller as a whole, with its shape.
        let (svg, width, height) = normalise_svg("<svg width=\"120000\" height=\"60000\" viewBox=\"0 0 120000 60000\"></svg>").expect("an svg");
        assert_eq!((width, height), (MOST_SIDE, MOST_SIDE / 2.0));
        assert!(svg.contains("viewBox=\"0 0 120000 60000\""), "{svg}");
        // A `>` in a value does not end the tag.
        let (svg, _, _) = normalise_svg("<svg data-x=\"a>b\" width=\"10\" height=\"10\"><g/></svg>").expect("an svg");
        assert!(svg.contains("data-x=\"a>b\"") && svg.ends_with("<g/></svg>"), "{svg}");
    }

    #[test]
    fn an_svg_without_a_size_or_with_one_that_is_not_a_size_is_not_drawn() {
        for source in ["<svg></svg>", "<svg width=\"50%\" height=\"50%\"></svg>", "<svg width=\"0\" height=\"10\"></svg>", "<svg viewBox=\"0 0 0 0\"></svg>", "<svg viewBox=\"a b c d\"></svg>", "no svg here", "<svg width=\"10\" height=\"10\"", ""] {
            assert!(normalise_svg(source).is_err(), "{source}");
        }
    }

    #[test]
    fn an_svg_that_refers_outside_itself_or_declares_entities_is_not_drawn() {
        let outside = [
            "<svg width=\"9\" height=\"9\"><image href=\"file:///etc/passwd\"/></svg>",
            "<svg width=\"9\" height=\"9\"><image xlink:href='http://example.com/a.png'/></svg>",
            "<svg width=\"9\" height=\"9\"><use href=\"other.svg#a\"/></svg>",
            "<svg width=\"9\" height=\"9\"><style>@import url(http://x/y.css);</style></svg>",
            "<svg width=\"9\" height=\"9\"><rect style=\"fill:url(http://x/y)\"/></svg>",
            "<svg width=\"9\" height=\"9\"><rect fill=\"url( 'x.svg#a' )\"/></svg>",
            "<!DOCTYPE svg [<!ENTITY a \"b\">]><svg width=\"9\" height=\"9\"/>",
        ];
        for source in outside {
            assert!(normalise_svg(source).is_err(), "{source}");
        }
        for source in [
            "<svg width=\"9\" height=\"9\"><defs><linearGradient id=\"a\"/></defs><rect fill=\"url(#a)\"/><use href=\"#a\"/></svg>",
            "<svg width=\"9\" height=\"9\"><image href=\"data:image/png;base64,AAAA\"/></svg>",
            "<svg width=\"9\" height=\"9\"><a href=\"#top\"><rect/></a></svg>",
        ] {
            assert!(normalise_svg(source).is_ok(), "{source}");
        }
    }

    #[test]
    fn an_svg_that_the_renderer_reads_is_offered_and_one_that_it_does_not_is_not() {
        let good = "<svg width=\"120\" height=\"60\"><rect x=\"5\" y=\"5\" width=\"100\" height=\"40\" fill=\"#336699\"/><text x=\"10\" y=\"30\">Hello</text></svg>";
        assert!(matches!(preview(Visual::Svg, good, Theme::new(Appearance::Dark)), Preview::Figure(_)));
        let broken = "<svg width=\"120\" height=\"60\"><rect></svg>";
        match preview(Visual::Svg, broken, Theme::new(Appearance::Dark)) {
            Preview::Off(why) => assert!(why.starts_with("It cannot be read as a picture"), "{why}"),
            _ => panic!("a broken picture is not offered"),
        }
        let busy = format!("<svg width=\"9\" height=\"9\">{}</svg>", "<g/>".repeat(MOST_PARTS + 1));
        assert!(matches!(preview(Visual::Svg, &busy, Theme::new(Appearance::Dark)), Preview::Off(why) if why.contains("too many parts")));
        let uses = format!("<svg width=\"9\" height=\"9\"><g id=\"a\"/>{}</svg>", "<use href=\"#a\"/>".repeat(MOST_USES + 1));
        assert!(matches!(preview(Visual::Svg, &uses, Theme::new(Appearance::Dark)), Preview::Off(why) if why.contains("too many parts")));
    }

    #[test]
    fn a_diagram_is_drawn_in_the_colours_of_the_theme_once_and_again_for_another_theme() {
        let source = "graph TD\n  A[Start] --> B{Done?}\n  B -->|yes| C[Ship]\n";
        let (Preview::Figure(dark), Preview::Figure(dark_again), Preview::Figure(light)) = (preview(Visual::Mermaid, source, Theme::new(Appearance::Dark)), preview(Visual::Mermaid, source, Theme::new(Appearance::Dark)), preview(Visual::Mermaid, source, Theme::new(Appearance::Light))) else {
            panic!("a flowchart is drawn")
        };
        assert!(Arc::ptr_eq(&dark, &dark_again), "the second time it is not drawn again");
        assert!(!Arc::ptr_eq(&dark, &light) && dark.svg != light.svg, "another theme draws it in its own colours");
        assert_eq!(dark.about, "flowchart \u{b7} 3 nodes \u{b7} 2 links");
        assert!(matches!(preview(Visual::Mermaid, "classDiagram\n  A <|-- B", Theme::new(Appearance::Dark)), Preview::Off(why) if why == "No preview for a class diagram yet"));
    }

    #[test]
    fn a_picture_is_set_as_large_as_the_column_and_a_height_allow_and_never_below_half() {
        assert_eq!(fit(300.0, 200.0), (300.0, 200.0));
        let (w, h) = fit(1400.0, 700.0);
        assert!((w - 700.0).abs() < 0.01 && (h - 350.0).abs() < 0.01, "{w}x{h}");
        let (w, h) = fit(300.0, 1040.0);
        assert!((h - 520.0).abs() < 0.01 && (w - 150.0).abs() < 0.01, "{w}x{h}");
        let (w, h) = fit(3000.0, 100.0);
        assert!((w - 1500.0).abs() < 0.01 && (h - 50.0).abs() < 0.01, "not smaller than half: {w}x{h}");
        assert_eq!(fit(2.0, 2.0), (24.0, 24.0));
    }

    #[test]
    fn a_text_that_ends_in_a_fence_that_is_not_closed_is_a_block_that_is_still_being_said() {
        assert!(ends_open("A diagram:\n```mermaid\ngraph TD\n  A --> B"));
        assert!(!ends_open("A diagram:\n```mermaid\ngraph TD\n  A --> B\n```\nDone."));
        assert!(!ends_open("no fence at all"));
        assert!(ends_open("```rust\nfn a() {}\n```\nand\n~~~svg\n<svg"));
        assert!(!ends_open("````\n```\nnested\n```\n````"));
        assert!(ends_open("````\n```\nnested\n```\n"));
    }

    #[test]
    fn the_colours_of_a_diagram_are_all_hex_and_the_words_are_told_from_the_ground() {
        for theme in [Theme::new(Appearance::Dark), Theme::new(Appearance::Light)] {
            let colors = colors_of(theme);
            for colour in [&colors.text, &colors.dim, &colors.line, &colors.fill, &colors.stroke, &colors.ground, &colors.frame] {
                assert!(colour.len() == 7 && colour.starts_with('#') && colour[1..].chars().all(|ch| ch.is_ascii_hexdigit()), "{colour}");
            }
            assert_ne!(colors.text, colors.ground);
        }
    }
}
