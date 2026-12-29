//! What the person is shown of the browser, on the wire and in the arithmetic: the long-lived stream a window opens to
//! the process that has the browser (frames of the page, the tabs, what the agent did), and the plain functions that
//! turn a point or a key of the window into what the page is told.
//!
//! The stream is the host's own socket, the one that only this user can use, and no port. It begins as any command does
//! (one line of JSON, one line of answer); after the answer it carries messages from the host, each of them
//! `[header length: 4 bytes][body length: 4 bytes]` (big endian), the header (JSON) and the body (the picture, when there is
//! one), and, the other way, lines of JSON: the acknowledgements of the frames and what the person does in the panel.
//! Nothing here touches the disk, and nothing in it is GPUI: the host (which also runs on computers with no window) and the
//! window share it.

use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
// Where the standard library has no Unix socket the same name is the loopback socket with a key (`os_socket`).
#[cfg(windows)]
use crate::os_socket::Stream as UnixStream;

use super::Cmd;
use super::annotate;
use crate::config::SearchEngine;

/// The largest picture that is taken in: what is bigger is junk, and ends the stream.
pub const MAX_FRAME: usize = 8 << 20;
/// The largest header.
pub const MAX_HEADER: usize = 64 << 10;
/// At most this many frames a second are sent (the least time between two).
pub const FRAME_GAP: Duration = Duration::from_millis(33);
/// A frame that was not acknowledged in this time is taken to have been, so that one lost word does not stop the page.
pub const ACK_WITHIN: Duration = Duration::from_secs(3);
/// The page is laid out no narrower than this many (CSS) pixels, however narrow the panel is: a page made for a phone is not what
/// the agent is helped by, and what is wider than the panel is shown smaller.
pub const VIEW_LEAST_WIDTH: u32 = 640;
/// ... and no wider than this, which is more than a frame is worth.
pub const VIEW_MOST_WIDTH: u32 = 1600;

// ---- the messages ------------------------------------------------------------------------

/// A tab of the browser, as the chips of the panel list it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabInfo {
    /// Its number, from 1, as `cursio browser tabs` numbers them.
    pub n: usize,
    pub title: String,
    pub url: String,
    pub current: bool,
}

/// One thing the agent did, in words, and how long ago.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentLine {
    pub text: String,
    pub age_ms: u64,
}

/// Where the agent last clicked, in the page's own pixels; `n` counts its clicks, so that a new one is told from an old one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub x: f64,
    pub y: f64,
    pub n: u64,
}

/// The bounding box and short label of the DOM element under the pointer during Inspect mode, in the page's CSS pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InspectBox {
    pub tag: String,
    pub selector: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What a message of the host is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Header {
    /// A picture of the page (the body is the JPEG): its size in pixels (`w`, `h`), the size of the page's window in CSS pixels
    /// (`vw`, `vh`: what a point of the picture is mapped to), where the page is and what it is called.
    Frame { tab: usize, seq: u64, w: u32, h: u32, vw: u32, vh: u32, url: String, title: String, loading: bool },
    Tabs { tabs: Vec<TabInfo> },
    /// Where the page is, what it is called and whether it is loading, when that changes between two frames.
    State { tab: usize, url: String, title: String, loading: bool },
    /// The agent is at work (`busy`), what it did last (the newest last), where it last clicked, and whether the person holds control.
    Agent {
        busy: bool,
        lines: Vec<AgentLine>,
        ring: Option<Ring>,
        #[serde(default)]
        taken_over: bool,
    },
    /// What a thing the person did came to, when it did not come to anything: the page did not open.
    Said { ok: bool, text: String },
    /// The text the page had selected, when it was asked for (to go on the clipboard).
    Copied { text: String },
    /// What `Cmd::InspectAt` found at a point of the page, formatted for an agent, and the parts that a chip for the element is named
    /// by (the tag with its id or first class, the address of the page), so that nobody reads them out of the words.
    Inspected {
        summary: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rect: Option<InspectBox>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        url: String,
    },
    /// What `Cmd::InspectHover` found under the pointer while Inspect mode is active.
    InspectHover {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rect: Option<InspectBox>,
    },
    /// The page's recent JS runtime exceptions and console errors (bounded to the last 20).
    Errors { errors: Vec<String> },
    /// The CSS cursor shape under the pointer (`default`, `pointer`, `text`, ...).
    Cursor { shape: String },
    /// The browser is going away.
    Bye { text: String },
    /// The page that is shown has stood at `url` for five seconds and speaks of a passkey or a security key beside a way to sign in, which this
    /// browser cannot give: the window may offer the person's own browser, where those work.
    Passkey { url: String },
    /// A page opened a file chooser and it was the person's own press that asked for it: the window opens the system's picker (more than
    /// one file when `multiple`) and answers with `Cmd::SetFiles` for this `node`, the input as the browser numbers it.
    FileChooser { node: i64, multiple: bool },
    /// What `Cmd::AnnotateAt` found at a point of the page: the element as the annotation that goes along with a message (every field of it
    /// bounded: `annotate::Annotation::bounded`) and the outline that the window draws for it. The number of the chip is the window's to give.
    Annotated { annotation: Box<annotate::Annotation>, outline: annotate::Outline },
    /// What `Cmd::AnnotateAt` could not read: nothing is at that point, or the element was gone when it was looked at. The words are the person's.
    AnnotateMiss { text: String },
    /// What `Cmd::AnnotateHover` found under the pointer while the window picks an element, none where nothing is.
    AnnotateHover {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outline: Option<annotate::Outline>,
    },
    /// What `Cmd::AnnotateBoxes` found: the box of each element that was asked for, in the order it was asked, none for one that is gone.
    AnnotateBoxes { rects: Vec<Option<annotate::Rect>> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub header: Header,
    pub body: Vec<u8>,
}

/// What is said in the place of a message that was too long for the wire.
pub const TOO_LONG: &str = "that was too long to pass on";

/// A message as it goes on the wire. A header over `MAX_HEADER` is not put on it: a page chooses much of what a header holds (an address, the
/// words of an element, what it had selected), and the other end calls a header that long a broken stream and hangs up. It is a few words
/// instead (`TOO_LONG`), and the picture that went with it is left out.
pub fn encode(header: &Header, body: &[u8]) -> Vec<u8> {
    let mut header = serde_json::to_vec(header).unwrap_or_default();
    let mut body = body;
    if header.len() > MAX_HEADER {
        header = serde_json::to_vec(&Header::Said { ok: false, text: TOO_LONG.to_string() }).unwrap_or_default();
        body = &[];
    }
    let mut out = Vec::with_capacity(8 + header.len() + body.len());
    out.extend_from_slice(&(header.len() as u32).to_be_bytes());
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(body);
    out
}

/// Cuts what is read into messages, whatever way it comes in pieces. A header or a picture that is too big, and a header that is
/// not one, are an error: what follows could not be told from junk, so the stream is over.
#[derive(Default)]
pub struct Parser {
    pending: Vec<u8>,
    failed: bool,
}

impl Parser {
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Message>, String> {
        if self.failed {
            return Err("the stream is over".to_string());
        }
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            if self.pending.len() < 8 {
                break;
            }
            let header_len = u32::from_be_bytes([self.pending[0], self.pending[1], self.pending[2], self.pending[3]]) as usize;
            let body_len = u32::from_be_bytes([self.pending[4], self.pending[5], self.pending[6], self.pending[7]]) as usize;
            if header_len == 0 || header_len > MAX_HEADER {
                self.failed = true;
                return Err(format!("a header of {header_len} bytes"));
            }
            if body_len > MAX_FRAME {
                self.failed = true;
                return Err(format!("a picture of {body_len} bytes is more than the {MAX_FRAME} that are taken"));
            }
            let all = 8 + header_len + body_len;
            if self.pending.len() < all {
                break;
            }
            let header = match serde_json::from_slice::<Header>(&self.pending[8..8 + header_len]) {
                Ok(header) => header,
                Err(error) => {
                    self.failed = true;
                    return Err(format!("a header that is not one: {error}"));
                }
            };
            let body = self.pending[8 + header_len..all].to_vec();
            self.pending.drain(..all);
            out.push(Message { header, body });
        }
        Ok(out)
    }
}

/// The size of a JPEG, read from its header, without decoding it.
pub fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }
        let marker = bytes[at + 1];
        // Filler bytes, and markers that stand alone.
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            at += 2;
            continue;
        }
        let length = u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]) as usize;
        // The start-of-frame markers, but not the table of Huffman codes (C4), the JPEG extension (C8) and the arithmetic coding (CC).
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            if at + 9 > bytes.len() {
                return None;
            }
            let height = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]) as u32;
            let width = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]) as u32;
            return (width > 0 && height > 0).then_some((width, height));
        }
        if marker == 0xDA {
            return None;
        }
        at += 2 + length;
    }
    None
}

// ---- how fast frames go -----------------------------------------------------------------

/// Decides when a frame goes to the window: one at a time (the next when the window has said it has the one before), no more
/// than one in `gap`, and of the frames that come meanwhile the last is kept and the others are given up.
pub struct Gate<T> {
    gap: Duration,
    in_flight: Option<Instant>,
    sent_at: Option<Instant>,
    held: Option<T>,
    /// The frames that a newer one took the place of, for whoever must still tell the browser it is done with them.
    given_up: Vec<T>,
    dropped: u64,
}

impl<T> Gate<T> {
    pub fn new(gap: Duration) -> Gate<T> {
        Gate { gap, in_flight: None, sent_at: None, held: None, given_up: Vec::new(), dropped: 0 }
    }

    fn free(&self, now: Instant) -> bool {
        let acknowledged = match self.in_flight {
            None => true,
            Some(at) => now.duration_since(at) >= ACK_WITHIN,
        };
        let rested = self.sent_at.is_none_or(|at| now.duration_since(at) >= self.gap);
        acknowledged && rested
    }

    fn go(&mut self, frame: T, now: Instant) -> T {
        self.in_flight = Some(now);
        self.sent_at = Some(now);
        frame
    }

    /// A frame came from the browser. What comes back is what is to be sent now; otherwise it is kept, and the one that was
    /// kept before it is given up.
    pub fn offer(&mut self, frame: T, now: Instant) -> Option<T> {
        if self.free(now) && self.held.is_none() {
            return Some(self.go(frame, now));
        }
        if let Some(older) = self.held.replace(frame) {
            self.dropped += 1;
            self.given_up.push(older);
        }
        None
    }

    /// The frames that were given up since this was last asked.
    pub fn take_given_up(&mut self) -> Vec<T> {
        std::mem::take(&mut self.given_up)
    }

    /// The frame that is kept is given up when `old` says it is of what is not on show any more, and whether one was is what comes back. It does
    /// not go, and since nothing was sent for it the window is not waited for: what is in flight and when the last went stay as they were, so the
    /// next frame goes as soon as it may. It is handed back with the others (`take_given_up`), to be let go of.
    pub fn give_up_if(&mut self, old: impl Fn(&T) -> bool) -> bool {
        if self.held.as_ref().is_some_and(old)
            && let Some(frame) = self.held.take()
        {
            self.dropped += 1;
            self.given_up.push(frame);
            return true;
        }
        false
    }

    /// Empties the gate for a new stream, returning every given-up and held frame that still needs to be acknowledged to the
    /// browser on the previous session.
    pub fn reset(&mut self) -> Vec<T> {
        let mut all = std::mem::take(&mut self.given_up);
        if let Some(held) = self.held.take() {
            all.push(held);
        }
        self.in_flight = None;
        self.sent_at = None;
        all
    }

    /// The window has the frame. The one that was kept goes, if it may.
    pub fn ack(&mut self, now: Instant) -> Option<T> {
        self.in_flight = None;
        self.tick(now)
    }

    /// Time has passed: the frame that was kept goes, if it may.
    pub fn tick(&mut self, now: Instant) -> Option<T> {
        if self.held.is_some() && self.free(now) {
            let frame = self.held.take()?;
            return Some(self.go(frame, now));
        }
        None
    }

    /// How long to wait before a kept frame may go (when there is one), or `None` when time alone will not send anything.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.held.as_ref()?;
        let rest = self.sent_at.map_or(Duration::ZERO, |at| self.gap.saturating_sub(now.duration_since(at)));
        let ack = self.in_flight.map_or(Duration::ZERO, |at| ACK_WITHIN.saturating_sub(now.duration_since(at)));
        Some(rest.max(ack))
    }

    /// How many frames were given up for a newer one.
    #[cfg(test)]
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Whether a frame has been sent that the window has not yet said it has.
    #[cfg(test)]
    pub fn in_flight(&self) -> bool {
        self.in_flight.is_some()
    }
}

// ---- points ------------------------------------------------------------------------------

/// Where a picture of `frame` size is drawn when it is made to fit a place of `area` size without being stretched, and kept
/// in the middle (the bars at the sides are the panel's own colour): `(x, y, width, height)` from the place's top left.
pub fn fit(area: (f32, f32), frame: (f32, f32)) -> (f32, f32, f32, f32) {
    let (area_w, area_h) = (area.0.max(0.0), area.1.max(0.0));
    if frame.0 <= 0.0 || frame.1 <= 0.0 || area_w <= 0.0 || area_h <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let scale = (area_w / frame.0).min(area_h / frame.1);
    let (w, h) = (frame.0 * scale, frame.1 * scale);
    ((area_w - w) / 2.0, (area_h - h) / 2.0, w, h)
}

/// A point of the page that is under a point of the panel: `at` is measured from the top left of the place the picture is
/// fitted to (`area`), and `viewport` is the size of the page's window in CSS pixels, which the picture shows whole. A point
/// outside the picture is `None`, unless `clamp` says it is taken to its nearest edge (a drag that goes out of the page goes on).
pub fn to_page(at: (f32, f32), area: (f32, f32), viewport: (u32, u32), clamp: bool) -> Option<(f64, f64)> {
    let (x, y, w, h) = fit(area, (viewport.0 as f32, viewport.1 as f32));
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (mut inside_x, mut inside_y) = (at.0 - x, at.1 - y);
    let outside = inside_x < 0.0 || inside_y < 0.0 || inside_x > w || inside_y > h;
    if outside && !clamp {
        return None;
    }
    inside_x = inside_x.clamp(0.0, w);
    inside_y = inside_y.clamp(0.0, h);
    Some((f64::from(inside_x / w) * f64::from(viewport.0), f64::from(inside_y / h) * f64::from(viewport.1)))
}

/// The place in the panel (from the top left of the area) that a point of the page is drawn at: the way back of `to_page`.
pub fn to_panel(point: (f64, f64), area: (f32, f32), viewport: (u32, u32)) -> Option<(f32, f32)> {
    let (x, y, w, h) = fit(area, (viewport.0 as f32, viewport.1 as f32));
    if w <= 0.0 || h <= 0.0 || viewport.0 == 0 || viewport.1 == 0 {
        return None;
    }
    Some((x + (point.0 / f64::from(viewport.0)) as f32 * w, y + (point.1 / f64::from(viewport.1)) as f32 * h))
}

/// Maps an element's CSS-pixel bounding box (`InspectBox`) on `viewport` to `(left, top, width, height)` in the panel's `area` points,
/// clamped to the fitted page rectangle so the highlight never spills outside the page image.
pub fn rect_to_panel(rect: &InspectBox, area: (f32, f32), viewport: (u32, u32)) -> Option<(f32, f32, f32, f32)> {
    let (fx, fy, fw, fh) = fit(area, (viewport.0 as f32, viewport.1 as f32));
    if fw <= 0.0 || fh <= 0.0 || viewport.0 == 0 || viewport.1 == 0 || rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }
    let (x0, y0) = to_panel((rect.x, rect.y), area, viewport)?;
    let (x1, y1) = to_panel((rect.x + rect.width, rect.y + rect.height), area, viewport)?;
    let left = x0.clamp(fx, fx + fw);
    let top = y0.clamp(fy, fy + fh);
    let right = x1.clamp(fx, fx + fw);
    let bottom = y1.clamp(fy, fy + fh);
    let (w, h) = ((right - left).max(0.0), (bottom - top).max(0.0));
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    // Tiny elements (1x1 or 2x2 px icons, hairlines) still get a visible highlight box.
    let w = w.max(6.0).min(fw);
    let h = h.max(6.0).min(fh);
    let left = left.min(fx + fw - w);
    let top = top.min(fy + fh - h);
    Some((left, top, w, h))
}

/// How big the page's window is made for a panel whose picture place is `area` points: as wide as the place, but never narrower
/// than `VIEW_LEAST_WIDTH` nor wider than `VIEW_MOST_WIDTH`, and as tall as keeps the place's shape (so the picture fills it).
pub fn viewport_for(area: (f32, f32)) -> (u32, u32) {
    let (w, h) = (area.0.max(1.0), area.1.max(1.0));
    let width = (w.round() as u32).clamp(VIEW_LEAST_WIDTH, VIEW_MOST_WIDTH);
    let height = ((width as f32) * h / w).round() as u32;
    (width, height.clamp(120, 4000))
}

/// The page's window is never aimed at less than this many (CSS) pixels each way, nor at more than `AIM_MOST`, whatever a window asks for.
pub const AIM_LEAST: u32 = 100;
/// ... and no more than this.
pub const AIM_MOST: u32 = 4000;

/// The size the browser is aimed at for a size that a window asked for. The host aims at it and says every picture is of it, so a window that
/// wants to know whether a picture is of what it asked for puts the two through this and compares them.
pub fn aim_size(asked: (u32, u32)) -> (u32, u32) {
    (asked.0.clamp(AIM_LEAST, AIM_MOST), asked.1.clamp(AIM_LEAST, AIM_MOST))
}

/// How far, in a hundred, the shape of a picture may be from the shape of the page's window and still show it whole: what rounding takes.
const SHAPE_SLACK: u64 = 4;

/// Whether a picture of `pixels` shows a page window of `page` whole: the same shape, however many pixels go to a point (the screen's density
/// makes a page of 786 by 759 a picture of 786 by 759 or of 1572 by 1518). A picture that is not was made before the page took the size it was
/// aimed at: the browser's own window, or a part of the page. Drawn as it is it is not the page, and a point of it is not a point of the page.
pub fn shows_whole(pixels: (u32, u32), page: (u32, u32)) -> bool {
    if pixels.0 == 0 || pixels.1 == 0 || page.0 == 0 || page.1 == 0 {
        return false;
    }
    // The shapes are compared by crossing them (width over height of each), which needs no division: `pixels.0 * page.1` against `pixels.1 * page.0`.
    let (across, down) = (u64::from(pixels.0) * u64::from(page.1), u64::from(pixels.1) * u64::from(page.0));
    across.abs_diff(down) * 100 <= across.max(down) * SHAPE_SLACK
}

// ---- keys --------------------------------------------------------------------------------

/// A key of the window as the page is to hear of it. Nothing here is GPUI's: the window fills it in from a keystroke.
#[derive(Debug, Clone, Copy, Default)]
pub struct Strike<'a> {
    /// What the key is called, as the window says it: `a`, `enter`, `left`, `f5`, `space`.
    pub key: &'a str,
    /// The text it types, with the layout and Shift in it: `A`, `ф`, `!`.
    pub text: Option<&'a str>,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub cmd: bool,
    /// It is the system repeating a key that is held.
    pub repeat: bool,
}

/// One `Input.dispatchKeyEvent`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyOut {
    pub kind: &'static str,
    pub key: String,
    pub code: String,
    pub vk: i64,
    pub text: Option<String>,
    pub modifiers: i64,
    pub commands: Vec<&'static str>,
    pub repeat: bool,
}

/// What a key is to the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Typing {
    /// A key that goes down and comes up.
    Keys(Vec<KeyOut>),
    /// Text that a key of the US layout does not make: it is put in as if pasted (`Input.insertText`), as a person's
    /// Cyrillic or accented letters have to be.
    Insert(String),
    /// A key that means nothing to a page (a modifier on its own, a dead key).
    Nothing,
}

/// The CDP bits of the modifiers: Alt 1, Ctrl 2, Meta 4, Shift 8.
pub fn modifier_bits(strike: &Strike) -> i64 {
    i64::from(strike.alt) | i64::from(strike.ctrl) << 1 | i64::from(strike.cmd) << 2 | i64::from(strike.shift) << 3
}

/// The key a character is on, on a US keyboard: its `code` and its Windows virtual key.
fn us_key(ch: char) -> Option<(String, i64)> {
    const PUNCTUATION: [(char, char, &str, i64); 11] = [
        ('-', '_', "Minus", 189),
        ('=', '+', "Equal", 187),
        ('[', '{', "BracketLeft", 219),
        (']', '}', "BracketRight", 221),
        ('\\', '|', "Backslash", 220),
        (';', ':', "Semicolon", 186),
        ('\'', '"', "Quote", 222),
        (',', '<', "Comma", 188),
        ('.', '>', "Period", 190),
        ('/', '?', "Slash", 191),
        ('`', '~', "Backquote", 192),
    ];
    // The digits, shifted: the character at 0 is on the 0 key.
    const SHIFTED_DIGITS: &str = ")!@#$%^&*(";
    match ch {
        'a'..='z' | 'A'..='Z' => Some((format!("Key{}", ch.to_ascii_uppercase()), i64::from(ch.to_ascii_uppercase() as u8))),
        '0'..='9' => Some((format!("Digit{ch}"), i64::from(ch as u8))),
        ' ' => Some(("Space".to_string(), 32)),
        _ => {
            if let Some(at) = SHIFTED_DIGITS.find(ch) {
                return Some((format!("Digit{at}"), 48 + at as i64));
            }
            PUNCTUATION
                .iter()
                .find(|(plain, shifted, _, _)| ch == *plain || ch == *shifted)
                .map(|(_, _, code, vk)| ((*code).to_string(), *vk))
        }
    }
}

/// The keys that are not characters: what the page calls them, their `code`, their Windows virtual key and what they type.
fn named(key: &str) -> Option<(String, String, i64, Option<&'static str>)> {
    let fixed = |key: &str, code: &str, vk: i64, text: Option<&'static str>| Some((key.to_string(), code.to_string(), vk, text));
    match key {
        "enter" => fixed("Enter", "Enter", 13, Some("\r")),
        "tab" => fixed("Tab", "Tab", 9, None),
        "escape" => fixed("Escape", "Escape", 27, None),
        "backspace" => fixed("Backspace", "Backspace", 8, None),
        "delete" => fixed("Delete", "Delete", 46, None),
        "insert" => fixed("Insert", "Insert", 45, None),
        "up" => fixed("ArrowUp", "ArrowUp", 38, None),
        "down" => fixed("ArrowDown", "ArrowDown", 40, None),
        "left" => fixed("ArrowLeft", "ArrowLeft", 37, None),
        "right" => fixed("ArrowRight", "ArrowRight", 39, None),
        "home" => fixed("Home", "Home", 36, None),
        "end" => fixed("End", "End", 35, None),
        "pageup" => fixed("PageUp", "PageUp", 33, None),
        "pagedown" => fixed("PageDown", "PageDown", 34, None),
        "space" => fixed(" ", "Space", 32, Some(" ")),
        function => {
            let n: i64 = function.strip_prefix('f')?.parse().ok()?;
            (1..=12).contains(&n).then(|| (format!("F{n}"), format!("F{n}"), 111 + n, None))
        }
    }
}

/// What a Mac's text fields do with a shortcut, which a synthetic key does not do by itself: the page's engine is told the
/// editing commands by name.
fn editing(key: &str, strike: &Strike) -> Vec<&'static str> {
    let select = strike.shift;
    let pick = |plain: &'static str, selecting: &'static str| vec![if select { selecting } else { plain }];
    match (key, strike.cmd, strike.alt) {
        ("a", true, false) if !strike.shift => vec!["selectAll"],
        ("z", true, false) => vec![if strike.shift { "redo" } else { "undo" }],
        ("left", true, false) => pick("moveToBeginningOfLine", "moveToBeginningOfLineAndModifySelection"),
        ("right", true, false) => pick("moveToEndOfLine", "moveToEndOfLineAndModifySelection"),
        ("up", true, false) => pick("moveToBeginningOfDocument", "moveToBeginningOfDocumentAndModifySelection"),
        ("down", true, false) => pick("moveToEndOfDocument", "moveToEndOfDocumentAndModifySelection"),
        ("left", false, true) => pick("moveWordLeft", "moveWordLeftAndModifySelection"),
        ("right", false, true) => pick("moveWordRight", "moveWordRightAndModifySelection"),
        ("backspace", true, false) => vec!["deleteToBeginningOfLine"],
        ("backspace", false, true) => vec!["deleteWordBackward"],
        ("delete", false, true) => vec!["deleteWordForward"],
        _ => Vec::new(),
    }
}

/// What a key of the window does to the page: the events to send, or the text to put in.
pub fn typing(strike: &Strike) -> Typing {
    let modifiers = modifier_bits(strike);
    // Control and Command make a key a shortcut and not a letter; Alone, Alt types what the layout makes of it.
    let shortcut = strike.ctrl || strike.cmd;
    let pair = |key: String, code: String, vk: i64, text: Option<String>, commands: Vec<&'static str>| {
        let text = text.filter(|_| !shortcut);
        let down = KeyOut {
            kind: if text.is_some() { "keyDown" } else { "rawKeyDown" },
            key: key.clone(),
            code: code.clone(),
            vk,
            text,
            modifiers,
            commands,
            repeat: strike.repeat,
        };
        let up = KeyOut { kind: "keyUp", key, code, vk, text: None, modifiers, commands: Vec::new(), repeat: false };
        Typing::Keys(vec![down, up])
    };
    if let Some((key, code, vk, text)) = named(strike.key) {
        return pair(key, code, vk, text.map(str::to_string), editing(strike.key, strike));
    }
    let mut letters = strike.key.chars();
    let single = match (letters.next(), letters.next()) {
        (Some(ch), None) => Some(ch),
        _ => None,
    };
    if shortcut {
        // A shortcut is told by the key it is on, which the layout may have moved (a Cyrillic layout has no `a`): only what has a
        // place on the US keyboard is told as a key, and the rest is nothing.
        return match single.and_then(|ch| us_key(ch).map(|(code, vk)| (ch, code, vk))) {
            Some((ch, code, vk)) => pair(ch.to_ascii_lowercase().to_string(), code, vk, None, editing(strike.key, strike)),
            None => Typing::Nothing,
        };
    }
    let Some(text) = strike.text.filter(|text| !text.is_empty() && !text.chars().all(char::is_control)) else {
        return Typing::Nothing;
    };
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) if ch.is_ascii() && !ch.is_control() => match us_key(ch) {
            Some((code, vk)) => pair(ch.to_string(), code, vk, Some(text.to_string()), Vec::new()),
            None => Typing::Insert(text.to_string()),
        },
        _ => Typing::Insert(text.to_string()),
    }
}

// ---- the address field -------------------------------------------------------------------

/// The most letters that the field searches for. What is longer is a paste of a page and not a question, and is told so instead of being put
/// into a line of that size on the wire to the viewer.
pub const SEARCH_LETTERS: usize = 500;

/// What a typed line is refused with, in the words of a command line and the wire (`cursio browser open` and the agent's tool print them as they are). The window says
/// each of them in its own words (`browser_view::typed_refusal_words`) and finds them by these, so a word changed here is changed there on purpose.
pub const NO_ADDRESS: &str = "Type an address.";
pub const FILES_REFUSED: &str = "Files of this computer are not opened from the panel: serve the folder (python3 -m http.server) and open that.";
pub const SCRIPT_REFUSED: &str = "Only pages (http, https) are opened from the panel.";

/// What a search of more than `SEARCH_LETTERS` letters is refused with.
pub fn search_too_long() -> String {
    format!("That is too long to search for: {SEARCH_LETTERS} letters at most.")
}

/// What the address field comes to when Enter is pressed, with the engine that is the default (DuckDuckGo): the answer is a page, a search or a
/// reason, and which of the three does not depend on the engine (`typed_address_with` says it all).
pub fn typed_address(typed: &str) -> Result<String, String> {
    typed_address_with(typed, SearchEngine::default())
}

/// What the address field comes to when Enter is pressed: a page, a search, or a reason that it is neither. What a person types as an address
/// is the page that `super::address` says (a scheme, a host with a dot, `localhost`, an address of the computer's own network, a host with a
/// port or with a path): that function is what `cursio browser open` and the agent's tool use alone, and they never search. Everything else
/// is searched for on `engine` (the key `browser_search`, `config::SearchEngine::address`: `https`, the words as the one query, and no account,
/// no cookie and no page of this computer with them): a phrase, and the one word that is no host (`rust`, which `address` would take for the host
/// of that name). A scheme that is no page (`mailto:`, `chrome:`) is refused as the command refuses it. Pages of the computer's own files are not
/// opened from here (the page would be given them), nor are those made of script (`refuse_other_pages`): such a line is refused whatever else
/// is typed with it, and is never put to the engine.
pub fn typed_address_with(typed: &str, engine: SearchEngine) -> Result<String, String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(NO_ADDRESS.to_string());
    }
    refuse_other_pages(typed)?;
    // A phrase, or a paste with a control character in it: words to look for, never a page.
    if typed.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return search_address(typed, engine);
    }
    match super::address(typed) {
        Ok(page) if names_a_host(typed) => Ok(page),
        // `address` took it for the host of that name, and a person who typed one word that is no host asked a question.
        Ok(_) => search_address(typed, engine),
        Err(why) => Err(why),
    }
}

/// What the viewer holds an address to when it comes to it from anywhere: a page, and never a search. The window has resolved what the person
/// typed with `typed_address` before it sends it, but another client of the wire has not, and a search is the field's and not the wire's. A
/// word is a host (`example.com`, `localhost:3000`), what has a space or a control character in it is refused, and so are the computer's own
/// files and what is made of script, as they are in the field.
pub fn page_address(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(NO_ADDRESS.to_string());
    }
    if typed.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err("That is not an address: nothing is searched here, so type one, like example.com.".to_string());
    }
    refuse_other_pages(typed)?;
    super::address(typed)
}

/// The pages that the panel does not open, in the field and for the viewer alike: the computer's own files (the page would be given them) and
/// what is made of script. A line that BEGINS with one of them is refused whatever follows it: `file: how to open one` is not a search. A path
/// of files is one of them however it is written: a drive path (`C:\x`) and a share path (`\\host\share`) are no scheme and no host, and are not words either.
fn refuse_other_pages(typed: &str) -> Result<(), String> {
    let begins = |prefix: &str| typed.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix));
    if begins("file:") || super::is_file_path(typed) {
        return Err(FILES_REFUSED.to_string());
    }
    if begins("data:") || begins("javascript:") {
        return Err(SCRIPT_REFUSED.to_string());
    }
    Ok(())
}

/// Whether text with no space in it, which `super::address` took for a page, names a host the way a person writes one and is not ONE word to
/// look for: it begins with the scheme of a page (`https://x`, `about:blank`), or its host (what stands before the path, the query and the
/// fragment, without a user in front of it) is made of the letters, digits, hyphens and underscores of a name and has a dot (`example.com`,
/// `8.8.8.8`), is `localhost`, has a port (`nas:8080`) or has a path after it (`intranet/wiki`), or it is an address of IPv6 in brackets.
/// `rust` has none of them, and neither has anything with a character in the place of the host that no name has (`a&b=c`, `<b>`).
fn names_a_host(typed: &str) -> bool {
    let begins = |prefix: &str| typed.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix));
    if begins("http://") || begins("https://") || begins("about:") {
        return true;
    }
    let authority = typed.split(['/', '?', '#']).next().unwrap_or(typed);
    let path = typed[authority.len()..].starts_with('/');
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    if let Some(inner) = host.strip_prefix('[') {
        // An address of IPv6, with a port or without one.
        let Some((inside, after)) = inner.split_once(']') else { return false };
        let port = after.strip_prefix(':').is_some_and(|port| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()));
        return !inside.is_empty() && inside.chars().all(|ch| ch.is_ascii_hexdigit() || ch == ':' || ch == '.') && (after.is_empty() || port);
    }
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !name.is_empty() && !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) => (name, true),
        _ => (host, false),
    };
    let is_name = !name.is_empty() && name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_' | '.'));
    is_name && (port || path || name.contains('.') || name.eq_ignore_ascii_case("localhost"))
}

/// The address of a search for `words`: the engine's address with the words as its one query. The words are tidied (a run of white space and
/// control characters is one space) and percent-encoded, so that nothing typed is more than a word of the query: not another parameter (`&`),
/// not a fragment (`#`), not a second query (`?`). Every byte that is not a letter, a digit or one of `-._~` is sent as `%` and its two digits
/// in capitals (a letter of another script is the bytes of its UTF-8), and a space is `+`. A search that is longer than `SEARCH_LETTERS` is
/// refused, and one that has no word in it is no search.
fn search_address(words: &str, engine: SearchEngine) -> Result<String, String> {
    let tidy = words.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if tidy.is_empty() {
        return Err(NO_ADDRESS.to_string());
    }
    if tidy.chars().take(SEARCH_LETTERS + 1).count() > SEARCH_LETTERS {
        return Err(search_too_long());
    }
    let mut url = String::from(engine.address());
    for byte in tidy.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => url.push(char::from(byte)),
            b' ' => url.push('+'),
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    Ok(url)
}

// ---- the wire, both ways -----------------------------------------------------------------

/// One line, read a byte at a time so that nothing after it is taken: what follows is not lines. At most `most` bytes.
pub fn read_line(stream: &mut impl Read, most: usize) -> std::io::Result<String> {
    let mut line = Vec::new();
    let mut one = [0_u8; 1];
    loop {
        if stream.read(&mut one)? == 0 {
            if line.is_empty() {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            break;
        }
        if one[0] == b'\n' {
            break;
        }
        line.push(one[0]);
        if line.len() > most {
            return Err(std::io::Error::other("a line that never ends"));
        }
    }
    String::from_utf8(line).map_err(std::io::Error::other)
}

/// The window's side of a view: where what the person does is sent. Every line is written whole, whoever writes it.
pub struct Link {
    out: Mutex<UnixStream>,
}

impl Link {
    pub fn new(out: UnixStream) -> Link {
        Link { out: Mutex::new(out) }
    }

    pub fn send(&self, cmd: &Cmd) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(cmd).map_err(std::io::Error::other)?;
        line.push(b'\n');
        let mut out = self.out.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        out.write_all(&line)
    }

    /// Lets go: the host sees the end and stops showing.
    pub fn close(&self) {
        let out = self.out.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = out.shutdown(std::net::Shutdown::Both);
    }
}

/// Opens a view of the browser of `profile`: what the host answered to it, the way to talk to it, and the end that is read.
pub fn connect(profile: &str, tab: Option<usize>, viewport: (u32, u32), quality: u8) -> Result<(String, Link, UnixStream), String> {
    let mut stream = UnixStream::connect(super::socket_for(profile)).map_err(|error| crate::io_words::cannot("reach", "the browser", &error))?;
    stream.set_write_timeout(Some(Duration::from_secs(10))).map_err(|error| crate::io_words::why(&error))?;
    stream.set_read_timeout(Some(Duration::from_secs(30))).map_err(|error| crate::io_words::why(&error))?;
    let start = Cmd::ViewStart { tab, width: viewport.0, height: viewport.1, quality };
    let mut line = serde_json::to_vec(&start).map_err(|error| error.to_string())?;
    line.push(b'\n');
    stream.write_all(&line).map_err(|error| crate::io_words::why(&error))?;
    let reply = read_line(&mut stream, 1 << 16).map_err(|error| crate::io_words::why(&error))?;
    let answer: super::Answer = serde_json::from_str(&reply).map_err(|error| format!("a garbled answer: {error}"))?;
    if !answer.ok {
        return Err(answer.text);
    }
    // From here on the host speaks when it has something to say.
    stream.set_read_timeout(None).map_err(|error| crate::io_words::why(&error))?;
    let out = stream.try_clone().map_err(|error| crate::io_words::why(&error))?;
    Ok((answer.text, Link::new(out), stream))
}

/// Reads the host's messages until the stream ends, is junk, or `each` says it has had enough (by returning false). What ended it
/// is the result, when it was not `each`.
pub fn read_messages(mut stream: UnixStream, mut each: impl FnMut(Message) -> bool) -> Option<String> {
    let mut parser = Parser::default();
    let mut buffer = vec![0_u8; 1 << 16];
    loop {
        let got = match stream.read(&mut buffer) {
            Ok(0) => return Some("the browser ended".to_string()),
            Ok(got) => got,
            Err(error) => return Some(crate::io_words::why(&error)),
        };
        match parser.feed(&buffer[..got]) {
            Ok(messages) => {
                for message in messages {
                    if !each(message) {
                        return None;
                    }
                }
            }
            Err(error) => return Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(seq: u64, body: &[u8]) -> Vec<u8> {
        encode(
            &Header::Frame { tab: 1, seq, w: 320, h: 200, vw: 640, vh: 400, url: "https://example.com/".into(), title: "Example".into(), loading: false },
            body,
        )
    }

    // ---- the wire

    #[test]
    fn messages_come_out_whole_whatever_pieces_they_arrive_in() {
        let mut wire = frame(1, b"first picture");
        wire.extend(encode(&Header::Said { ok: false, text: "it did not open".into() }, &[]));
        wire.extend(frame(2, b"second"));
        // One byte at a time.
        let mut parser = Parser::default();
        let mut got = Vec::new();
        for byte in &wire {
            got.extend(parser.feed(std::slice::from_ref(byte)).expect("fine"));
        }
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].body, b"first picture");
        assert!(matches!(&got[0].header, Header::Frame { seq: 1, w: 320, vw: 640, .. }));
        assert_eq!(got[1].header, Header::Said { ok: false, text: "it did not open".into() });
        assert!(got[1].body.is_empty());
        assert_eq!(got[2].body, b"second");
        // All of it in one go, and in the middle of a message.
        let mut parser = Parser::default();
        assert_eq!(parser.feed(&wire).expect("fine").len(), 3);
        let mut parser = Parser::default();
        assert_eq!(parser.feed(&wire[..20]).expect("fine").len(), 0);
        assert_eq!(parser.feed(&wire[20..]).expect("fine").len(), 3);
    }

    #[test]
    fn a_picture_above_the_most_is_refused_before_it_is_read_and_junk_ends_the_stream() {
        let mut huge = Vec::new();
        huge.extend_from_slice(&40_u32.to_be_bytes());
        huge.extend_from_slice(&((MAX_FRAME as u32) + 1).to_be_bytes());
        let mut parser = Parser::default();
        let said = parser.feed(&huge).expect_err("too big");
        assert!(said.contains("more than"), "{said}");
        assert!(parser.feed(b"anything").is_err(), "a stream that failed stays failed");
        // Exactly the most is let in (the header says so; the body is still to come).
        let mut edge = Vec::new();
        edge.extend_from_slice(&40_u32.to_be_bytes());
        edge.extend_from_slice(&(MAX_FRAME as u32).to_be_bytes());
        assert_eq!(Parser::default().feed(&edge).expect("waits for the rest").len(), 0);
        // A header that is far too long, a header that is nothing, text that is not JSON, JSON that is not a header.
        let mut long = Vec::new();
        long.extend_from_slice(&((MAX_HEADER as u32) + 1).to_be_bytes());
        long.extend_from_slice(&0_u32.to_be_bytes());
        assert!(Parser::default().feed(&long).is_err());
        assert!(Parser::default().feed(&[0; 8]).is_err());
        let mut junk = Vec::new();
        junk.extend_from_slice(&5_u32.to_be_bytes());
        junk.extend_from_slice(&0_u32.to_be_bytes());
        junk.extend_from_slice(b"hello");
        assert!(Parser::default().feed(&junk).is_err());
        let mut wrong = Vec::new();
        let body = br#"{"kind":"nothing"}"#;
        wrong.extend_from_slice(&(body.len() as u32).to_be_bytes());
        wrong.extend_from_slice(&0_u32.to_be_bytes());
        wrong.extend_from_slice(body);
        assert!(Parser::default().feed(&wrong).is_err());
        // Random bytes never panic.
        let mut seed = 7_u64;
        for _ in 0..200 {
            let bytes: Vec<u8> = (0..64)
                .map(|_| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    (seed >> 33) as u8
                })
                .collect();
            let _ = Parser::default().feed(&bytes);
        }
    }

    #[test]
    fn the_size_of_a_jpeg_is_read_from_its_header() {
        // SOI, an APP0 segment, then a baseline frame of 200 high and 320 wide.
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46];
        jpeg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 200, 0x01, 0x40, 0x03]);
        assert_eq!(jpeg_size(&jpeg), Some((320, 200)));
        assert_eq!(jpeg_size(b"not a picture"), None);
        assert_eq!(jpeg_size(&jpeg[..12]), None, "cut short");
        assert_eq!(jpeg_size(&[]), None);
    }

    // ---- how fast

    #[test]
    fn frames_go_one_at_a_time_at_most_twenty_a_second_and_the_newest_wins() {
        let began = Instant::now();
        let at = |ms: u64| began + Duration::from_millis(ms);
        let mut gate: Gate<u32> = Gate::new(FRAME_GAP);
        // The first goes at once.
        assert_eq!(gate.offer(1, at(0)), Some(1));
        assert!(gate.in_flight());
        // Two come before the window says it has the first: only the last is kept.
        assert_eq!(gate.offer(2, at(10)), None);
        assert_eq!(gate.offer(3, at(20)), None);
        assert_eq!(gate.dropped(), 1);
        assert_eq!(gate.take_given_up(), vec![2], "the one that was replaced is handed back, to be let go of");
        assert!(gate.take_given_up().is_empty());
        // The window has it, but it is too soon for another.
        assert_eq!(gate.ack(at(20)), None);
        assert_eq!(gate.wait(at(20)), Some(Duration::from_millis(13)));
        assert_eq!(gate.tick(at(32)), None);
        assert_eq!(gate.tick(at(33)), Some(3));
        // And what comes when nothing is in the way goes at once, which is a rate of its own.
        assert_eq!(gate.ack(at(60)), None);
        assert_eq!(gate.offer(4, at(120)), Some(4));
        // A window that never says it has a frame is waited for a while, and then taken to have.
        assert_eq!(gate.offer(5, at(200)), None);
        assert_eq!(gate.tick(at(3000)), None);
        assert_eq!(gate.tick(at(3200)), Some(5));
        assert_eq!(gate.wait(at(3200)), None, "nothing is kept");
    }

    #[test]
    fn a_kept_frame_that_is_of_what_is_not_on_show_any_more_is_given_up_and_costs_the_pace_nothing() {
        let began = Instant::now();
        let at = |ms: u64| began + Duration::from_millis(ms);
        let mut gate: Gate<u32> = Gate::new(FRAME_GAP);
        assert_eq!(gate.offer(1, at(0)), Some(1));
        assert_eq!(gate.offer(2, at(10)), None, "kept: the window has not said it has the first");
        // A kept frame that is still wanted stays.
        assert!(!gate.give_up_if(|frame| *frame == 99));
        assert!(gate.take_given_up().is_empty());
        assert_eq!(gate.dropped(), 0);
        // One that is not wanted any more is given up, once, and does not go.
        assert!(gate.give_up_if(|frame| *frame == 2));
        assert!(!gate.give_up_if(|_| true), "nothing is kept now");
        assert_eq!(gate.take_given_up(), vec![2]);
        assert_eq!(gate.dropped(), 1);
        // The window has the first: nothing is kept, so nothing goes and nothing is waited for.
        assert_eq!(gate.ack(at(10)), None);
        assert_eq!(gate.wait(at(10)), None);
        // The next goes when the pace lets it: nothing was sent for the one given up, so no word of the window is waited for on it.
        assert_eq!(gate.offer(3, at(20)), None);
        assert_eq!(gate.tick(at(33)), Some(3));
    }

    #[test]
    fn at_twenty_frames_a_second_a_thousand_offers_send_no_more_than_the_rate_allows() {
        let began = Instant::now();
        let mut gate: Gate<u32> = Gate::new(FRAME_GAP);
        let mut sent = 0;
        // A page that changes every 4 ms for 2 seconds, and a window that acknowledges at once.
        for step in 0..500_u32 {
            let now = began + Duration::from_millis(u64::from(step) * 4);
            if gate.offer(step, now).is_some() || gate.ack(now).is_some() {
                sent += 1;
            }
        }
        assert!((54..=62).contains(&sent), "{sent} frames in 2 seconds");
    }

    // ---- points

    #[test]
    fn a_picture_is_fitted_to_its_place_without_stretching_and_a_point_maps_back_whatever_the_shape() {
        // Wider than the place: bars above and below.
        let (x, y, w, h) = fit((400.0, 400.0), (800.0, 400.0));
        assert_eq!((x, y, w, h), (0.0, 100.0, 400.0, 200.0));
        // Taller: bars at the sides.
        let (x, y, w, h) = fit((400.0, 200.0), (400.0, 400.0));
        assert_eq!((x, y, w, h), (100.0, 0.0, 200.0, 200.0));
        assert_eq!(fit((0.0, 100.0), (10.0, 10.0)), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(fit((100.0, 100.0), (0.0, 10.0)), (0.0, 0.0, 0.0, 0.0));
        // The middle of the place is the middle of the page, at any size and shape.
        for (area, viewport) in [((400.0, 300.0), (640, 480)), ((333.0, 777.0), (1280, 800)), ((1000.0, 200.0), (640, 400)), ((50.0, 50.0), (1600, 900))] {
            let (px, py) = to_page((area.0 / 2.0, area.1 / 2.0), area, viewport, false).expect("inside");
            assert!((px - f64::from(viewport.0) / 2.0).abs() < 0.01 && (py - f64::from(viewport.1) / 2.0).abs() < 0.01, "{area:?} {viewport:?}: {px} {py}");
        }
        // The corners of the picture are the corners of the page.
        let area = (400.0, 400.0);
        let viewport = (800, 400);
        assert_eq!(to_page((0.0, 100.0), area, viewport, false), Some((0.0, 0.0)));
        assert_eq!(to_page((400.0, 300.0), area, viewport, false), Some((800.0, 400.0)));
        // A point in a bar is not on the page, unless it is taken to the nearest edge.
        assert_eq!(to_page((200.0, 50.0), area, viewport, false), None);
        assert_eq!(to_page((200.0, 50.0), area, viewport, true), Some((400.0, 0.0)));
        assert_eq!(to_page((-30.0, 500.0), area, viewport, true), Some((0.0, 400.0)));
        // The ring goes the way back.
        let (px, py) = to_panel((400.0, 200.0), area, viewport).expect("a place");
        assert_eq!((px, py), (200.0, 200.0));
        let back = to_page((px, py), area, viewport, false).expect("inside");
        assert!((back.0 - 400.0).abs() < 0.01 && (back.1 - 200.0).abs() < 0.01);
        assert_eq!(to_panel((1.0, 1.0), (0.0, 0.0), viewport), None);
    }

    #[test]
    fn the_page_is_laid_out_as_wide_as_the_panel_but_not_narrower_than_a_page_is_made_for() {
        assert_eq!(viewport_for((900.0, 450.0)), (900, 450));
        // A narrow panel: the page keeps its least width, and the picture has the panel's shape.
        assert_eq!(viewport_for((320.0, 480.0)), (640, 960));
        assert_eq!(viewport_for((4000.0, 2000.0)), (1600, 800));
        let (w, h) = viewport_for((0.0, 0.0));
        assert!(w >= VIEW_LEAST_WIDTH && h >= 120);
    }

    #[test]
    fn a_picture_shows_the_page_whole_when_it_has_the_shape_of_the_pages_window_at_any_density() {
        // The page's window as the window asked for it, at one pixel to a point and at two.
        assert!(shows_whole((786, 759), (786, 759)));
        assert!(shows_whole((1572, 1518), (786, 759)));
        // What rounding takes is not a part of the page.
        assert!(shows_whole((1571, 1518), (786, 759)));
        assert!(shows_whole((641, 120), (640, 120)));
        // The first pictures of a start, as they were seen: the browser's own window, and parts of the page.
        assert!(!shows_whole((900, 640), (786, 759)), "the browser's own window");
        assert!(!shows_whole((786, 465), (786, 759)), "a part of the page");
        assert!(!shows_whole((786, 559), (786, 759)), "a part of the page");
        assert!(!shows_whole((1572, 930), (786, 759)), "a part of the page at two pixels to a point");
        // A shape that is made of nothing shows nothing.
        assert!(!shows_whole((0, 759), (786, 759)));
        assert!(!shows_whole((786, 759), (0, 0)));
    }

    #[test]
    fn what_a_window_asks_for_is_aimed_at_within_the_least_and_the_most() {
        assert_eq!(aim_size((786, 759)), (786, 759));
        assert_eq!(aim_size((10, 90_000)), (AIM_LEAST, AIM_MOST));
        // Whatever `viewport_for` makes of a panel is aimed at as it is: the two agree, so a window can tell a picture of what it asked for.
        for area in [(0.0, 0.0), (1.0, 1.0), (320.0, 480.0), (900.0, 450.0), (4000.0, 2000.0), (30.0, 9000.0)] {
            let viewport = viewport_for(area);
            assert_eq!(aim_size(viewport), viewport, "{area:?}");
        }
    }

    // ---- keys

    fn press(key: &str, text: Option<&str>) -> Strike<'static> {
        Strike { key: Box::leak(key.to_string().into_boxed_str()), text: text.map(|text| &*Box::leak(text.to_string().into_boxed_str())), ..Strike::default() }
    }

    fn one(typing: Typing) -> (KeyOut, KeyOut) {
        match typing {
            Typing::Keys(keys) => {
                assert_eq!(keys.len(), 2, "down and up");
                (keys[0].clone(), keys[1].clone())
            }
            other => panic!("not keys: {other:?}"),
        }
    }

    #[test]
    fn a_letter_goes_as_a_key_with_its_text_and_a_shifted_one_as_the_capital() {
        let (down, up) = one(typing(&press("a", Some("a"))));
        assert_eq!((down.kind, down.key.as_str(), down.code.as_str(), down.vk, down.text.as_deref(), down.modifiers), ("keyDown", "a", "KeyA", 65, Some("a"), 0));
        assert_eq!((up.kind, up.code.as_str(), up.text), ("keyUp", "KeyA", None));
        let shifted = Strike { shift: true, ..press("a", Some("A")) };
        let (down, _) = one(typing(&shifted));
        assert_eq!((down.key.as_str(), down.code.as_str(), down.text.as_deref(), down.modifiers), ("A", "KeyA", Some("A"), 8));
        // A symbol is typed by the key it is on.
        let (down, _) = one(typing(&Strike { shift: true, ..press("1", Some("!")) }));
        assert_eq!((down.key.as_str(), down.code.as_str(), down.vk), ("!", "Digit1", 49));
        let (down, _) = one(typing(&press(".", Some("."))));
        assert_eq!((down.code.as_str(), down.vk), ("Period", 190));
        let (down, _) = one(typing(&Strike { shift: true, ..press("/", Some("?")) }));
        assert_eq!((down.code.as_str(), down.vk, down.text.as_deref()), ("Slash", 191, Some("?")));
        let (down, _) = one(typing(&press("space", Some(" "))));
        assert_eq!((down.key.as_str(), down.code.as_str(), down.vk, down.text.as_deref()), (" ", "Space", 32, Some(" ")));
    }

    #[test]
    fn what_the_us_layout_has_no_key_for_is_put_in_as_text_so_other_layouts_type() {
        // A Russian layout: the key is called by its letter, which has no place on a US keyboard.
        assert_eq!(typing(&press("ф", Some("ф"))), Typing::Insert("ф".to_string()));
        assert_eq!(typing(&Strike { shift: true, ..press("ф", Some("Ф")) }), Typing::Insert("Ф".to_string()));
        assert_eq!(typing(&press("é", Some("é"))), Typing::Insert("é".to_string()));
        // An Option letter, which a Mac makes into another character.
        assert_eq!(typing(&Strike { alt: true, ..press("a", Some("å")) }), Typing::Insert("å".to_string()));
        // A key that makes no text and is no named key says nothing.
        assert_eq!(typing(&press("shift", None)), Typing::Nothing);
        assert_eq!(typing(&press("a", Some("\u{1}"))), Typing::Nothing);
        assert_eq!(typing(&press("a", Some(""))), Typing::Nothing);
    }

    #[test]
    fn named_keys_are_told_as_a_page_expects_them() {
        let (down, _) = one(typing(&press("enter", Some("\r"))));
        assert_eq!((down.kind, down.key.as_str(), down.vk, down.text.as_deref()), ("keyDown", "Enter", 13, Some("\r")));
        let (down, up) = one(typing(&press("escape", None)));
        assert_eq!((down.kind, down.key.as_str(), down.vk, down.text), ("rawKeyDown", "Escape", 27, None));
        assert_eq!(up.kind, "keyUp");
        assert_eq!(one(typing(&press("tab", None))).0.vk, 9);
        assert_eq!(one(typing(&press("backspace", None))).0.vk, 8);
        assert_eq!(one(typing(&press("left", None))).0.key, "ArrowLeft");
        assert_eq!(one(typing(&press("pagedown", None))).0.vk, 34);
        assert_eq!(one(typing(&press("f5", None))).0.vk, 116);
        assert_eq!(typing(&press("f13", None)), Typing::Nothing);
        // A held key says so.
        let held = Strike { repeat: true, ..press("a", Some("a")) };
        assert!(one(typing(&held)).0.repeat);
    }

    #[test]
    fn a_shortcut_is_a_key_with_what_the_text_field_is_to_do_and_no_text() {
        let select = Strike { cmd: true, ..press("a", Some("a")) };
        let (down, _) = one(typing(&select));
        assert_eq!((down.kind, down.key.as_str(), down.code.as_str(), down.modifiers, down.text), ("rawKeyDown", "a", "KeyA", 4, None));
        assert_eq!(down.commands, vec!["selectAll"]);
        let redo = Strike { cmd: true, shift: true, ..press("z", Some("z")) };
        assert_eq!(one(typing(&redo)).0.commands, vec!["redo"]);
        assert_eq!(one(typing(&Strike { cmd: true, ..press("z", None) })).0.commands, vec!["undo"]);
        let to_start = Strike { cmd: true, shift: true, ..press("left", None) };
        assert_eq!(one(typing(&to_start)).0.commands, vec!["moveToBeginningOfLineAndModifySelection"]);
        assert_eq!(one(typing(&Strike { alt: true, ..press("backspace", None) })).0.commands, vec!["deleteWordBackward"]);
        // Control with a letter is a shortcut too; Enter with Command still goes, without its text.
        let (down, _) = one(typing(&Strike { ctrl: true, ..press("c", Some("c")) }));
        assert_eq!((down.kind, down.modifiers, down.text), ("rawKeyDown", 2, None));
        let (down, _) = one(typing(&Strike { cmd: true, ..press("enter", Some("\r")) }));
        assert_eq!((down.kind, down.text), ("rawKeyDown", None));
        // On a layout with no such key a shortcut is nothing.
        assert_eq!(typing(&Strike { cmd: true, ..press("ф", Some("ф")) }), Typing::Nothing);
    }

    // ---- the address field

    // b280 (`browser_search`, his form of 2026-10-27) mended this test to the new fact, line by line where it says so: the address field
    // searches what is no address. It was `what_is_typed_in_the_address_field_is_a_page_and_never_a_search`; the whole table of what is a page
    // and what is a search, the hostile inputs and the strict rule that the command, the tool and the viewer keep are in `field_search_tests`.
    #[test]
    fn what_is_typed_in_the_address_field_is_a_page_and_what_is_no_address_is_a_search() {
        assert_eq!(typed_address("example.com").as_deref(), Ok("https://example.com"));
        assert_eq!(typed_address("  example.com/a?b=c  ").as_deref(), Ok("https://example.com/a?b=c"));
        assert_eq!(typed_address("localhost:3000").as_deref(), Ok("http://localhost:3000"));
        assert_eq!(typed_address("127.0.0.1:8080/x").as_deref(), Ok("http://127.0.0.1:8080/x"));
        assert_eq!(typed_address("http://example.com/").as_deref(), Ok("http://example.com/"));
        assert_eq!(typed_address("about:blank").as_deref(), Ok("about:blank"));
        // MENDED (b280): one word that is no host is a search (it was the host of that name: `https://cursio`), and so is a phrase (it was
        // refused with `nothing is searched here`). The engine is DuckDuckGo, and nothing here reaches it: the test reads the address.
        assert_eq!(typed_address("cursio").as_deref(), Ok("https://duckduckgo.com/?q=cursio"));
        assert_eq!(typed_address("how to cook rice").as_deref(), Ok("https://duckduckgo.com/?q=how+to+cook+rice"));
        // The viewer's own rule did not move: it is given a page, never a phrase.
        let said = page_address("how to cook rice").expect_err("refused");
        assert!(said.contains("nothing is searched"), "{said}");
        assert_eq!(page_address("cursio").as_deref(), Ok("https://cursio"));
        assert_eq!(typed_address(""), Err("Type an address.".to_string()));
        assert_eq!(typed_address("   "), Err("Type an address.".to_string()));
        // The panel does not give a page the computer's files, or a page made of script.
        assert!(typed_address("file:///etc/passwd").expect_err("no").contains("Files of this computer"));
        assert!(typed_address("FILE:///etc/passwd").is_err());
        assert!(typed_address("data:text/html,<b>hi</b>").is_err());
        assert!(typed_address("javascript:alert(1)").is_err());
        assert!(typed_address("ftp://example.com").is_err());
    }

    #[test]
    fn inspected_and_errors_headers_round_trip_on_the_wire() {
        assert_eq!(FRAME_GAP, Duration::from_millis(33));
        let inspected = Header::Inspected {
            summary: "Inspected element at (120, 80):\nElement: <button id=\"save\">\nSelector: button#save".into(),
            rect: None,
            name: "button#save".into(),
            url: "https://example.com/app".into(),
        };
        let errors = Header::Errors {
            errors: vec!["Uncaught TypeError: x is null (https://example.com/app.js:10:5)".into()],
        };
        let mut wire = encode(&inspected, &[]);
        wire.extend(encode(&errors, &[]));
        let mut parser = Parser::default();
        let parsed = parser.feed(&wire).expect("parse");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].header, inspected);
        assert_eq!(parsed[1].header, errors);

        let old_agent: Header = serde_json::from_str(r#"{"kind":"agent","busy":true,"lines":[],"ring":null}"#).expect("old header parses");
        assert_eq!(old_agent, Header::Agent { busy: true, lines: Vec::new(), ring: None, taken_over: false });

        // A browser that is older than the window, or a window older than the browser, says no parts: the words are all there is.
        let old_inspected: Header = serde_json::from_str(r#"{"kind":"inspected","summary":"Inspected element at (1, 2):"}"#).expect("old header parses");
        assert_eq!(old_inspected, Header::Inspected { summary: "Inspected element at (1, 2):".into(), rect: None, name: String::new(), url: String::new() });
        let bare = serde_json::to_string(&old_inspected).expect("writes");
        assert!(!bare.contains("name") && !bare.contains("url"), "a part that is empty is not written: {bare}");
    }

    #[test]
    fn tiny_elements_keep_a_minimum_highlight_box_and_offscreen_elements_have_none() {
        let tiny = InspectBox {
            tag: "span".into(),
            selector: "span#dot".into(),
            x: 100.0,
            y: 120.0,
            width: 1.0,
            height: 2.0,
        };
        let (x, y, w, h) = rect_to_panel(&tiny, (800.0, 600.0), (800, 600)).expect("visible tiny box");
        assert_eq!((x, y, w, h), (100.0, 120.0, 6.0, 6.0));

        let edge_tiny = InspectBox {
            tag: "span".into(),
            selector: "span#edge".into(),
            x: 799.0,
            y: 599.0,
            width: 1.0,
            height: 1.0,
        };
        let (ex, ey, ew, eh) = rect_to_panel(&edge_tiny, (800.0, 600.0), (800, 600)).expect("clamped inside edge");
        assert_eq!((ew, eh), (6.0, 6.0));
        assert!(ex + ew <= 800.0 && ey + eh <= 600.0);

        let offscreen = InspectBox {
            tag: "div".into(),
            selector: "div#off".into(),
            x: -50.0,
            y: -50.0,
            width: 20.0,
            height: 20.0,
        };
        assert_eq!(rect_to_panel(&offscreen, (800.0, 600.0), (800, 600)), None);
    }
}

#[cfg(test)]
mod field_search_tests;
#[cfg(test)]
mod wire_doors_tests;
#[cfg(test)]
mod annotate_wire_tests;
#[cfg(test)]
mod engine_tests;
