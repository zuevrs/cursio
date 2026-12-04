//! The picture on a banner (b3508): the tile of the agent that a banner is about, with a dot for how the agent stands, as the one attachment of the banner, so that the system
//! shows which agent is speaking as the rail does. GPUI's own post of a banner has the words and the buttons and no attachment, so a banner that has a picture is posted by
//! `macos::post_banner` beside it, and every banner that cannot be (no tile is known for the pane, an agent with no logo, a run outside an app bundle, a refusal or a stall of the
//! system) is posted by GPUI as it always was. The same post also carries what GPUI's `SystemNotification` has no field for: a subtitle (the tab's name, under a program's own title) and the pane's thread, which stacks
//! one pane's banners together in the system's center.
//!
//! The work is three steps, each a function of its own so that a test runs all but the last: the tile is drawn as an SVG from what the rail draws it with (`widgets::card_painted`:
//! the plate and the colour of the logo come from the same rule, in the look of the window), made into a PNG of `SIDE` pixels in memory, and written to a file in the temporary
//! folder that the system takes into its own keeping when it accepts the attachment (`request_in`, which is where a test stops: it builds the request, reads it and posts nothing).

use super::Kind;
use crate::mark::Status;
use crate::theme::Theme;
use crate::widgets::{self, Face, Place, Tint};
use gpui_kit::{AssetSource as _, SystemNotification};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

/// The side of the picture, in pixels.
pub const SIDE: u32 = 256;

/// The side of the drawing, in points: the renderer draws at twice the size that it is asked for (its own smoothing), so this is `SIDE` pixels.
const DRAWING: f32 = (SIDE / 2) as f32;

/// How much of the tile the logo takes across, as in the tiles of the rail whatever grid the logo is drawn on.
const LOGO_SHARE: f32 = 0.56;

/// What the system is told the file is: the uniform type identifier of a PNG.
pub const PNG_TYPE: &str = "public.png";

/// A picture that was written and that the system did not take (it refused it, or the run was not one that posts) is left in the folder, and the next picture takes away the ones
/// that are this old.
const STALE: Duration = Duration::from_secs(3600);

/// What the picture of a banner is drawn from: the face, the colour and the look that the rail draws the tile of the pane with (`Workspace::pane_tile`).
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub face: Face,
    pub tint: Tint,
    pub theme: Theme,
}

/// How the pane stands that a banner of `kind` is about, as the one dot that its tile carries: what asks is the colour of waiting, what failed is the red, what finished is the
/// colour of done, a limit that resets is the amber of waiting (as the tile of the rail has it), and work that began is the colour of work. The bell, a program's own words and a
/// command that told something say nothing of how an agent stands, so their picture has no dot.
pub fn dot_of(kind: Kind) -> Option<Status> {
    match kind {
        Kind::Waiting => Some(Status::Needs),
        Kind::Failed => Some(Status::Failed),
        Kind::Finished => Some(Status::Unseen),
        Kind::Reset => Some(Status::Limit),
        Kind::Working => Some(Status::Working),
        Kind::Bell | Kind::Message | Kind::Told => None,
    }
}

/// The logo of a face: the text of its SVG, for a face that is a logo of a program that the window has a file for. Letters and the glyphs that a person picks are no agent's logo.
fn logo_text(face: &Face) -> Option<String> {
    let Face::Logo(path) = face else { return None };
    let bytes = crate::assets::Assets.load(path).ok()??;
    String::from_utf8(bytes.into_owned()).ok()
}

/// What a logo's file says: the four numbers of its `viewBox`, the rule that fills its shapes where it names one, and what is inside its root.
pub(super) struct Logo<'a> {
    pub(super) view: [f32; 4],
    pub(super) rule: Option<&'a str>,
    pub(super) inner: &'a str,
}

/// The value of the attribute of an opening tag that begins with `opening`: a blank, its name and the quote that opens its value.
fn attribute<'a>(tag: &'a str, opening: &str) -> Option<&'a str> {
    let at = tag.find(opening)? + opening.len();
    let rest = &tag[at..];
    Some(&rest[..rest.find('"')?])
}

/// The parts of a logo's file that the tile is made from, or none where the file is not a drawing with a box that has a size (a file that is cut short, a box of no size, numbers that are not numbers).
pub(super) fn parts_of(svg: &str) -> Option<Logo<'_>> {
    let open = svg.find("<svg")?;
    let end = open + svg[open..].find('>')?;
    let root = &svg[open..end];
    let close = svg.rfind("</svg>").filter(|close| *close > end)?;
    let numbers = attribute(root, " viewBox=\"")?.split([' ', ',']).filter(|part| !part.is_empty()).map(|part| part.parse().ok()).collect::<Option<Vec<f32>>>()?;
    let view = <[f32; 4]>::try_from(numbers).ok().filter(|view| view.iter().all(|number| number.is_finite()) && view[2] > 0.0 && view[3] > 0.0)?;
    Some(Logo { view, rule: attribute(root, " fill-rule=\""), inner: &svg[end + 1..close] })
}

/// The colour of the dot that says how an agent stands, as it reads on the plate it sits on: the colour of the state (`Status::colour`), laid over the plate where it has an opacity of its own (the colour of work is the text's, which
/// is not always solid), so that the dot is one solid colour whatever is under it.
pub fn dot_colour(status: Status, theme: Theme, plate: gpui_kit::Hsla) -> gpui_kit::Hsla {
    let colour = status.colour(theme);
    let solid = |colour: gpui_kit::Hsla| gpui_kit::Hsla { a: 1.0, ..colour };
    crate::theme::mix(solid(plate), solid(colour), colour.a)
}

/// A colour as a six-digit hex, which is what an SVG reads.
fn hex(colour: gpui_kit::Hsla) -> String {
    let rgb = colour.to_rgb();
    let part = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", part(rgb.r), part(rgb.g), part(rgb.b))
}

/// `fill="..."` for a colour, with its opacity where it has some of its own.
fn fill(colour: gpui_kit::Hsla) -> String {
    let alpha = colour.to_rgb().a;
    if alpha < 0.999 { format!(r#"fill="{}" fill-opacity="{alpha:.3}""#, hex(colour)) } else { format!(r#"fill="{}""#, hex(colour)) }
}

/// The tile drawn as an SVG of `DRAWING` points across: the plate, the logo of the agent centred on it in the colours that the rail paints it with (a gradient of its bands where the
/// original is one), and, where the banner says how the agent stands, the dot of that state in the corner on a ring of the plate's colour. The plate fills the whole picture: the
/// system rounds the corners of a thumbnail itself. None where the face is no logo, or its file cannot be read.
pub fn tile_svg(look: &Look, dot: Option<Status>) -> Option<String> {
    let text = logo_text(&look.face)?;
    let logo = parts_of(&text)?;
    let paint = widgets::card_painted(Place::square(DRAWING), look.tint, &look.face, true, look.theme);
    let [x, y, width, height] = logo.view;
    let scale = DRAWING * LOGO_SHARE / width.max(height);
    let (left, top) = ((DRAWING - width * scale) / 2.0 - x * scale, (DRAWING - height * scale) / 2.0 - y * scale);
    let (defs, ink) = match paint.bands {
        Some(bands) => {
            let stops: String =
                bands.iter().enumerate().map(|(band, colour)| format!(r#"<stop offset="{:.4}" stop-color="{}"/>"#, (band as f32 + 0.5) / bands.len() as f32, hex(*colour))).collect();
            let gradient = format!(r#"<defs><linearGradient id="ink" gradientUnits="userSpaceOnUse" x1="0" y1="{y}" x2="0" y2="{}">{stops}</linearGradient></defs>"#, y + height);
            (gradient, r#"fill="url(#ink)""#.to_string())
        }
        None => (String::new(), fill(paint.on)),
    };
    let rule = logo.rule.map(|rule| format!(r#" fill-rule="{rule}""#)).unwrap_or_default();
    let corner = dot.map(|status| {
        let (centre, ring, core) = (DRAWING * 0.80, DRAWING * 0.145, DRAWING * 0.105);
        format!(
            r#"<circle cx="{centre:.2}" cy="{centre:.2}" r="{ring:.2}" {}/><circle cx="{centre:.2}" cy="{centre:.2}" r="{core:.2}" {}/>"#,
            fill(paint.plate),
            fill(dot_colour(status, look.theme, paint.plate))
        )
    });
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{DRAWING}" height="{DRAWING}" viewBox="0 0 {DRAWING} {DRAWING}"><rect width="{DRAWING}" height="{DRAWING}" {}/>{defs}<g transform="translate({left:.3} {top:.3}) scale({scale:.5})" {ink} color="{}"{rule}>{}</g>{}</svg>"#,
        fill(paint.plate),
        hex(paint.on),
        logo.inner,
        corner.unwrap_or_default()
    ))
}

/// The PNG of a drawing, as the renderer gives it: blue, green, red and alpha with each colour already multiplied by the alpha, which a PNG has as red, green, blue and alpha as they are.
pub fn png_of(svg: &str, renderer: &gpui_kit::SvgRenderer) -> Option<Vec<u8>> {
    let drawn = renderer.render_single_frame(svg.as_bytes(), 1.0).ok()?;
    let side = drawn.size(0);
    let (width, height) = (u32::try_from(side.width.0).ok()?, u32::try_from(side.height.0).ok()?);
    let pixels = drawn.as_bytes(0)?;
    let mut straight = Vec::with_capacity(pixels.len());
    for pixel in pixels.as_chunks::<4>().0 {
        let alpha = u32::from(pixel[3]);
        let unmultiplied = |part: u8| (u32::from(part) * 255 + alpha / 2).checked_div(alpha).map_or(0, |value| value.min(255) as u8);
        straight.extend_from_slice(&[unmultiplied(pixel[2]), unmultiplied(pixel[1]), unmultiplied(pixel[0]), pixel[3]]);
    }
    let buffer = image::RgbaImage::from_raw(width, height, straight)?;
    let mut png = std::io::Cursor::new(Vec::new());
    buffer.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// The file that carries the picture to the system, and what the system is told of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    /// The attachment's own name, which is the banner's.
    pub identifier: String,
    /// The file the PNG is in. The system moves it into its own folder when it accepts the attachment.
    pub path: PathBuf,
    /// The uniform type of the file (`PNG_TYPE`).
    pub type_hint: &'static str,
}

/// What the system is handed for a banner that has a picture: the banner's words and buttons, and the one attachment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The banner's name: a newer banner of the same name takes the place of the older, and a press on it carries the name back.
    pub identifier: String,
    pub title: String,
    /// The line under the title: the name of the tab that a program's own words came from, where the title had it after a middle dot (`laid_out`).
    pub subtitle: Option<String>,
    pub body: String,
    /// The pane's own tag (`notify::tag`), which the system stacks the banners of one pane under in its center. None for a name that is no pane's.
    pub thread: Option<String>,
    /// The buttons in order, each its own name and its label.
    pub buttons: Vec<(String, String)>,
    pub attachment: Attachment,
}

/// How a banner's title is told to the system when the banner has a picture. The system's banner has a line for a subtitle, which GPUI's own post has no field for, so only a banner that has a
/// picture can use it: one that says nothing of how an agent stands (`dot` none: the bell, a program's own words, a command's) and whose title reads `words · tab` (`notify_verb::banner_title`)
/// shows the words as its title and the tab's name under them, where the one line is cut short on a narrow banner. Every other banner keeps its one line, and a plain one is GPUI's, as it was.
fn laid_out(title: &str, dot: Option<Status>) -> (String, Option<String>) {
    match (dot, crate::notify_verb::title_and_tab(title)) {
        (None, (words, Some(tab))) => (words.to_string(), Some(tab.to_string())),
        _ => (title.to_string(), None),
    }
}

/// The thread of a banner's name: the tag of the pane it is about, without the number that makes each banner's name its own, so that one pane's banners are one stack in the system's center.
fn thread_of(name: &str) -> Option<String> {
    let (machine, pane) = super::untag(name)?;
    Some(super::tag(machine.as_deref(), pane))
}

/// Where the pictures are written until the system takes them: a folder of Cursio's own in the temporary folder, which `request_in` makes for the person alone.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join("cursio-banners")
}

/// Takes away what an earlier picture left in `folder`: the files of ours that are at least `older_than` old as of `now`. Nothing else in the folder is touched.
pub fn sweep(folder: &Path, now: SystemTime, older_than: Duration) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let ours = path.extension().is_some_and(|extension| extension == "png") && path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("banner-"));
        let age = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|at| now.duration_since(at).ok());
        if ours && age.is_some_and(|age| age >= older_than) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The name that the buttons of a banner are registered under with the system: the same for the same buttons (their names and their words, in order), so that banners that offer the same buttons share one registration, and another for another set.
#[cfg(any(all(target_os = "macos", not(feature = "offscreen")), test))]
pub fn category_name(buttons: &[(String, String)]) -> String {
    // FNV-1a over each button's name and words with a byte between them, which neither holds, so that where one word ends and the next begins counts.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (id, label) in buttons {
        for byte in id.bytes().chain([0]).chain(label.bytes()).chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("cursio-banner-{hash:016x}")
}

/// The number of the next file, so that no two banners of a run are told the same name.
static FILES: AtomicU64 = AtomicU64::new(0);

/// The request for `notification` with the tile of `look` for its picture, the PNG written in `folder`. None where there is no picture to make (the face is no logo, the renderer or the
/// disk refuses, the folder is not the person's alone). This is the whole of what a banner's picture is except the post itself, and it posts nothing.
pub fn request_in(folder: &Path, notification: &SystemNotification, look: &Look, dot: Option<Status>, renderer: &gpui_kit::SvgRenderer) -> Option<Request> {
    let png = png_of(&tile_svg(look, dot)?, renderer)?;
    // A folder that someone else made first (the temporary folder is `/tmp`, anyone's, where `TMPDIR` says so) is not written in: the file would go through a link that they left under its
    // name, and the names here are the ones that a process number and a count make.
    crate::atomic_file::private_folder(folder).ok()?;
    sweep(folder, SystemTime::now(), STALE);
    let path = folder.join(format!("banner-{}-{}.png", std::process::id(), FILES.fetch_add(1, Ordering::Relaxed)));
    crate::atomic_file::write_quick(&path, &png, crate::atomic_file::PRIVATE).ok()?;
    let (title, subtitle) = laid_out(&notification.title, dot);
    Some(Request {
        identifier: notification.tag.to_string(),
        title,
        subtitle,
        body: notification.body.to_string(),
        thread: thread_of(&notification.tag),
        buttons: notification.actions.iter().map(|action| (action.id.to_string(), action.label.to_string())).collect(),
        attachment: Attachment { identifier: notification.tag.to_string(), path, type_hint: PNG_TYPE },
    })
}

#[cfg(target_os = "macos")]
fn ready() -> bool {
    crate::macos::banner_pictures_ready()
}

#[cfg(target_os = "macos")]
fn hand_over(request: &Request) -> bool {
    crate::macos::post_banner(request)
}

// Windows shows a banner as a toast under the identity that the platform gives it, and a toast has no picture of this kind from here.
#[cfg(not(target_os = "macos"))]
fn ready() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
fn hand_over(_: &Request) -> bool {
    false
}

/// Posts `notification` with the picture of `look` to the system, beside GPUI's own post. Whether the system took it: false where this run is not one that posts a picture (no app
/// bundle, a build for scripts, another platform), where there is no picture to make, and where the system refused or stalled, and the banner is then GPUI's, plain, as it always was.
pub fn post(cx: &gpui_kit::App, notification: &SystemNotification, look: &Look, dot: Option<Status>) -> bool {
    if !ready() {
        return false;
    }
    let Some(request) = request_in(&folder(), notification, look, dot, &cx.svg_renderer()) else { return false };
    let taken = hand_over(&request);
    if !taken {
        let _ = std::fs::remove_file(&request.attachment.path);
    }
    taken
}
