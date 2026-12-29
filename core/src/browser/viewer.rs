//! The host's side of showing the page to a person: a window that opens a view is sent frames of the page (the browser's own
//! screencast, one picture at a time, never to disk), and what the person does in it (the mouse, the keys, an address) is
//! done to the same page the agent drives. What the agent does is written down in words, for the window to say.
//!
//! Nothing runs while nobody looks: the screencast is started with the view and stopped with it, and a view whose window is gone
//! (its end of the socket closed, whatever the reason) is let go of by itself.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::stream::{self, AgentLine, FRAME_GAP, Gate, Header, Ring, TabInfo};
use super::*;
// The stream of the view is named here and not taken from `super::*`, which names it for Unix only.
#[cfg(windows)]
use crate::os_socket::Stream as UnixStream;

mod annotating;
pub mod chooser;
pub mod passkey;

/// How many of the agent's last actions are told.
const NOTES: usize = 3;
/// How many recent console, runtime and request errors are kept per page.
pub const MAX_ERRORS: usize = 20;
/// Maximum number of characters kept from an inspected element's `outerHTML`.
pub const MAX_INSPECT_HTML: usize = 1200;
/// How long the pump waits for news at most: what it is waiting for besides is a frame, an acknowledgement or the window going.
const POLL: Duration = Duration::from_millis(40);
/// How often the list of tabs (and the title and the address) is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// How soon after a navigation it is looked at again.
const LOOK_SOON: Duration = Duration::from_millis(150);
/// How long a page that is not painting is waited for before it is photographed once, so that a still page is not left blank.
const FIRST_WITHIN: Duration = Duration::from_millis(120);

// ---- what the agent did, in words --------------------------------------------------------

/// What the agent has done, as the panel is told it: the last few actions, whether one is going on, where it last clicked.
#[derive(Default)]
pub struct AgentLog {
    lines: VecDeque<(String, Instant)>,
    busy: usize,
    ring: Option<Ring>,
    clicks: u64,
    /// Counts every change, so that a watcher knows whether there is something new.
    pub seq: u64,
    /// Who holds control of the browser (the agent by default, or a view of the person).
    pub lease: Lease,
    /// Whose a file chooser is, and the ones that a window was offered and has not answered.
    pub choosers: chooser::Choosers,
}

impl AgentLog {
    /// A command of the agent begins.
    pub fn begin(&mut self) {
        self.busy += 1;
        self.seq += 1;
        self.choosers.acted(Instant::now());
    }

    /// It ends, and is said in `words` when there is anything to say of it.
    pub fn end(&mut self, words: Option<String>, now: Instant) {
        self.busy = self.busy.saturating_sub(1);
        if let Some(words) = words {
            self.lines.push_back((words, now));
            while self.lines.len() > NOTES {
                self.lines.pop_front();
            }
        }
        self.seq += 1;
    }

    /// Appends one line to the strip's list of what happened, keeping the last `NOTES`.
    pub fn push_line(&mut self, words: impl Into<String>, now: Instant) {
        self.lines.push_back((words.into(), now));
        while self.lines.len() > NOTES {
            self.lines.pop_front();
        }
        self.seq += 1;
    }

    /// Expires a forgotten control lease after `LEASE_TIMEOUT` of silence, recording `LEASE_EXPIRED_LINE` in the strip.
    pub fn expire_lease(&mut self, now: Instant) -> bool {
        if self.lease.expire(now) {
            self.push_line(LEASE_EXPIRED_LINE, now);
            true
        } else {
            false
        }
    }

    /// Gives control of the browser to `view`, or refuses if another view holds it.
    pub fn take_over(&mut self, view: u64, now: Instant) -> Result<(), String> {
        self.expire_lease(now);
        if self.lease.take_over(view, now)? {
            self.seq += 1;
        }
        Ok(())
    }

    /// Hands control back to the agent when `view` holds the lease.
    pub fn hand_back(&mut self, view: u64, now: Instant) -> bool {
        self.expire_lease(now);
        if self.lease.hand_back(view, now) {
            self.seq += 1;
            true
        } else {
            false
        }
    }

    /// Whose a file chooser that the page opens now is, as `view` asks (`None`: whoever's it is).
    pub fn whose_chooser(&self, view: Option<u64>, now: Instant) -> chooser::Whose {
        self.choosers.whose(view, now)
    }

    /// Renews the lease when `view` holds it and the person sends input.
    pub fn renew_lease(&mut self, view: u64, now: Instant) -> bool {
        self.expire_lease(now);
        self.lease.renew(view, now)
    }

    /// Releases the lease if the view that held it closed.
    pub fn close_view(&mut self, view: u64) -> bool {
        self.choosers.closed(view);
        if self.lease.close_view(view) {
            self.seq += 1;
            true
        } else {
            false
        }
    }

    /// Checks whether an agent command may proceed, recording `WAITED_LINE` in the strip when refused by a person's lease.
    pub fn check_agent(&mut self, cmd: &Cmd, now: Instant) -> Result<(), String> {
        self.expire_lease(now);
        if let Err(err) = self.lease.check_agent(cmd, now) {
            self.push_line(WAITED_LINE, now);
            return Err(err);
        }
        Ok(())
    }

    /// The agent clicked at a point of the page.
    pub fn clicked(&mut self, x: f64, y: f64) {
        self.clicks += 1;
        self.ring = Some(Ring { x, y, n: self.clicks });
        self.seq += 1;
    }

    pub fn header(&self, now: Instant) -> Header {
        Header::Agent {
            busy: self.busy > 0,
            lines: self
                .lines
                .iter()
                .map(|(text, at)| AgentLine { text: text.clone(), age_ms: now.saturating_duration_since(*at).as_millis() as u64 })
                .collect(),
            ring: self.ring,
            taken_over: self.lease.is_person(now),
        }
    }
}

/// The most bytes that `$TMPDIR/cursio.log` holds: 2 MiB. The picker of an element writes a line for every move of the pointer over a page, so the file
/// grew without an end for as long as `CURSIO_LOG` stayed set (`b1609`); 2 MiB is some 20,000 lines of what the picker says, a long session of it.
const LOG_MOST: usize = 2 << 20;

/// Appends one diagnostic line to `$TMPDIR/cursio.log` when `CURSIO_LOG=1` is set.
pub fn cursio_log(line: impl AsRef<str>) {
    if !std::env::var_os("CURSIO_LOG").is_some_and(|v| v == "1" || v == "true") {
        return;
    }
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let _ = write_log_line(&std::env::temp_dir().join("cursio.log"), ms, line.as_ref(), LOG_MOST);
}

/// One diagnostic line, `[ms] words`, added to the log at `path`, which is kept within `most` bytes (`window_log::add_within`: the older half goes
/// before a line that would pass the bound). The words are made one line. The file is for the person alone: a line may hold an address that was
/// opened or a page's own words.
fn write_log_line(path: &std::path::Path, ms: u128, line: &str, most: usize) -> std::io::Result<()> {
    let clean = line.replace(['\r', '\n'], " | ");
    crate::window_log::add_within(path, &format!("[{ms}] {clean}\n"), most)
}

/// Builds the JS expression that inspects the DOM element at `(x, y)` CSS pixels.
/// Pierces open Shadow DOM and same-origin iframes, preserves `<canvas>`, `<svg>`, `<dialog>` and modal surfaces,
/// and skips full-viewport transparent overlay wrappers (`html`, `body`, or a wrapper covering `>= 95%` of the
/// viewport) when a more specific element sits at `(x, y)`.
pub fn inspect_js(x: f64, y: f64) -> String {
    let x = if x.is_finite() { x } else { 0.0 };
    let y = if y.is_finite() { y } else { 0.0 };
    format!(
        r#"(() => {{
  let ox = 0, oy = 0, px = {x}, py = {y}, win = window, doc = document;
  const frameChain = [];
  const classListOf = (n) => {{
    if (!n) return [];
    const raw = (typeof n.getAttribute === 'function' && n.getAttribute('class'))
      || (typeof n.className === 'string' ? n.className : '');
    return raw ? raw.trim().split(/\s+/).filter(Boolean).slice(0, 6) : [];
  }};
  const KEEP_TAGS = new Set([
    'canvas', 'svg', 'video', 'img', 'iframe', 'dialog',
    'button', 'input', 'select', 'textarea', 'a', 'label', 'summary', 'details', 'audio', 'object', 'embed'
  ]);
  const SVG_SHAPES = new Set([
    'path', 'g', 'circle', 'rect', 'line', 'polyline', 'polygon', 'ellipse', 'use', 'defs', 'stop', 'clippath', 'mask'
  ]);
  const pickIn = (d, w, x, y) => {{
    const raw = typeof d.elementsFromPoint === 'function'
      ? d.elementsFromPoint(x, y)
      : [d.elementFromPoint(x, y)].filter(Boolean);
    const stack = d.host ? raw.filter(n => n && n.getRootNode && n.getRootNode() === d) : raw;
    const vw = w.innerWidth || 1, vh = w.innerHeight || 1;
    const isTransparent = (n) => {{
      const cs = w.getComputedStyle ? w.getComputedStyle(n) : null;
      if (!cs) return true;
      const bg = (cs.backgroundColor || '').replace(/\s+/g, '');
      const noBg = !bg || bg === 'transparent' || bg === 'rgba(0,0,0,0)';
      const noImg = !cs.backgroundImage || cs.backgroundImage === 'none';
      return noBg && noImg;
    }};
    const isSkippableFull = (n, idx) => {{
      if (!n || !n.getBoundingClientRect) return true;
      const t = (n.tagName || '').toLowerCase();
      if (t === 'html' || t === 'body') return true;
      if (KEEP_TAGS.has(t) || n.shadowRoot) return false;
      const role = (typeof n.getAttribute === 'function' && (n.getAttribute('role') || '').toLowerCase()) || '';
      const modal = typeof n.getAttribute === 'function' && n.getAttribute('aria-modal') === 'true';
      if (role === 'dialog' || role === 'alertdialog' || modal) return false;
      const b = n.getBoundingClientRect();
      if (b.width < vw * 0.95 || b.height < vh * 0.95) return false;
      const wrapsEarlier = stack.slice(0, idx).some(m => m && m !== n && typeof n.contains === 'function' && n.contains(m));
      if (wrapsEarlier) return true;
      return isTransparent(n);
    }};
    return stack.find((n, idx) => !isSkippableFull(n, idx)) || stack[0] || d.elementFromPoint(x, y);
  }};
  let el = pickIn(doc, win, px, py);
  for (let guard = 0; el && guard < 10; guard++) {{
    if ((el.tagName || '').toLowerCase() === 'iframe') {{
      try {{
        const idoc = el.contentDocument, iwin = el.contentWindow;
        if (!idoc || !iwin) break;
        const ir = el.getBoundingClientRect();
        const ics = win.getComputedStyle ? win.getComputedStyle(el) : null;
        const padL = ics ? (parseFloat(ics.paddingLeft) || 0) : 0;
        const padT = ics ? (parseFloat(ics.paddingTop) || 0) : 0;
        const dx = ir.left + (el.clientLeft || 0) + padL;
        const dy = ir.top + (el.clientTop || 0) + padT;
        const inner = pickIn(idoc, iwin, px - dx, py - dy);
        if (!inner) break;
        frameChain.push(el);
        ox += dx; oy += dy; px -= dx; py -= dy; doc = idoc; win = iwin; el = inner;
        continue;
      }} catch (_) {{ break; }}
    }}
    if (el.shadowRoot && typeof el.shadowRoot.elementFromPoint === 'function') {{
      const inner = pickIn(el.shadowRoot, win, px, py);
      if (inner && inner !== el && (!inner.contains || !inner.contains(el))) {{ el = inner; continue; }}
    }}
    break;
  }}
  if (!el) return {{ found: false, readyState: doc.readyState || '' }};
  let rawTag = (el.tagName || '').toLowerCase();
  if (SVG_SHAPES.has(rawTag) && !el.id && typeof el.closest === 'function') {{
    const svgOwner = el.closest('svg');
    if (svgOwner) {{ el = svgOwner; rawTag = 'svg'; }}
  }}
  const tag = rawTag;
  const id = el.id || '';
  const classes = classListOf(el);
  const tokenOf = (n, withCls) => {{
    let part = (n.tagName || '').toLowerCase();
    if (n.id) part += '#' + n.id;
    if (withCls || !n.id) {{
      const cls = classListOf(n).slice(0, 2).join('.');
      if (cls) part += '.' + cls;
    }}
    return part;
  }};
  const cssPath = (node) => {{
    const parts = [];
    let cur = node;
    while (cur && cur.nodeType === 1 && parts.length < 6) {{
      const isTarget = cur === node;
      let part = tokenOf(cur, isTarget);
      const parent = cur.parentElement;
      if (!cur.id && parent) {{
        const same = Array.from(parent.children).filter(c => c.tagName === cur.tagName);
        if (same.length > 1) {{
          part += ':nth-of-type(' + (same.indexOf(cur) + 1) + ')';
        }}
      }}
      parts.unshift(part);
      if (cur.id) {{
        const curTag = (cur.tagName || '').toLowerCase();
        if (SVG_SHAPES.has(curTag) || curTag === 'svg') {{
          const ctrl = typeof cur.closest === 'function' ? cur.closest('button, a, [role="button"]') : null;
          if (ctrl && ctrl !== cur) {{
            if (curTag !== 'svg') {{
              const svgEl = cur.closest('svg');
              if (svgEl && svgEl !== cur && svgEl !== ctrl) parts.unshift(tokenOf(svgEl, true));
            }}
            parts.unshift(tokenOf(ctrl, true));
          }}
        }}
        const root = cur.getRootNode ? cur.getRootNode() : null;
        if (root && root.host) {{
          cur = root.host;
          continue;
        }}
        break;
      }}
      if (parent) {{
        cur = parent;
      }} else {{
        const root = cur.getRootNode ? cur.getRootNode() : null;
        cur = root && root.host ? root.host : null;
      }}
    }}
    for (let i = frameChain.length - 1; i >= 0; i--) {{
      parts.unshift(tokenOf(frameChain[i], true));
    }}
    return parts.join(' > ');
  }};
  let enclosing = '';
  if ((SVG_SHAPES.has(tag) || tag === 'svg') && typeof el.closest === 'function') {{
    const ctrl = el.closest('button, a, [role="button"]');
    if (ctrl && ctrl !== el) enclosing = tokenOf(ctrl, true);
  }}
  const r = el.getBoundingClientRect();
  const cs = win.getComputedStyle(el);
  const styles = {{}};
  for (const k of ['display', 'position', 'color', 'backgroundColor', 'fontSize', 'fontWeight', 'padding', 'margin', 'border', 'zIndex', 'opacity', 'visibility']) {{
    const v = cs ? cs[k] : '';
    if (v && v !== 'none' && v !== 'normal' && v !== 'auto' && v !== '0px' && v !== 'rgba(0, 0, 0, 0)' && v !== 'visible' && v !== '1') {{
      styles[k] = v;
    }} else if (k === 'display' || k === 'color' || k === 'fontSize') {{
      if (v) styles[k] = v;
    }}
  }}
  const html = (el.outerHTML || '').slice(0, {MAX_INSPECT_HTML});
  return {{
    found: true,
    readyState: doc.readyState || '',
    tag,
    id,
    classes,
    selector: cssPath(el),
    enclosing,
    src: tag === 'iframe' ? (el.getAttribute('src') || el.src || '') : '',
    canvasWidth: tag === 'canvas' ? (el.width || 0) : 0,
    canvasHeight: tag === 'canvas' ? (el.height || 0) : 0,
    rect: {{
      x: Math.round(r.left + ox),
      y: Math.round(r.top + oy),
      width: Math.round(r.width),
      height: Math.round(r.height),
    }},
    styles,
    html,
  }};
}})()"#
    )
}

/// Extracts the element bounding box (`stream::InspectBox`) from the JSON returned by `inspect_js`.
pub fn parse_inspect_box(value: &Value, x: f64, y: f64) -> Option<stream::InspectBox> {
    if let Some(s) = value.as_str() {
        let parsed = serde_json::from_str::<Value>(s).ok()?;
        return parse_inspect_box(&parsed, x, y);
    }
    let obj = value.as_object()?;
    if obj.get("found").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    let tag = squash(obj.get("tag").and_then(Value::as_str).unwrap_or("div"));
    let tag = if tag.is_empty() { "div".to_string() } else { tag };
    let id = squash(obj.get("id").and_then(Value::as_str).unwrap_or(""));
    let classes: Vec<String> = match obj.get("classes") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(squash)
            .filter(|c| !c.is_empty())
            .collect(),
        Some(Value::String(s)) => s.split_whitespace().map(squash).filter(|c| !c.is_empty()).collect(),
        _ => Vec::new(),
    };
    let mut short = tag.clone();
    if !id.is_empty() {
        short.push('#');
        short.push_str(&id);
    } else if !classes.is_empty() {
        short.push('.');
        short.push_str(&classes.iter().take(2).cloned().collect::<Vec<_>>().join("."));
    }
    let selector = squash(obj.get("selector").and_then(Value::as_str).unwrap_or(""));
    let selector = if selector.is_empty() { short } else { selector };
    let rect = obj.get("rect").and_then(Value::as_object)?;
    let rx = rect.get("x").and_then(Value::as_f64).unwrap_or(x);
    let ry = rect.get("y").and_then(Value::as_f64).unwrap_or(y);
    let rw = rect.get("width").and_then(Value::as_f64).unwrap_or(0.0);
    let rh = rect.get("height").and_then(Value::as_f64).unwrap_or(0.0);
    (rw > 0.0 && rh > 0.0).then_some(stream::InspectBox {
        tag,
        selector,
        x: rx,
        y: ry,
        width: rw,
        height: rh,
    })
}

/// What a pick at a point of the page came to: the words for an agent, the box of the element, and the parts that the window names a chip
/// by (the name of the element, the address of the page it was on).
struct Pick {
    summary: String,
    rect: Option<stream::InspectBox>,
    name: String,
    url: String,
}

/// The short name of the element that `inspect_js` found, the way a person says which element it is: its tag, and after it `#` and its id,
/// or else `.` and its first class (`textarea#text`, `button.save`, `div`). The window names the chip of a picked element by it, and so
/// reads no name out of the words. Empty when nothing was found or the answer is not one.
pub fn inspected_name(value: &Value) -> String {
    if let Some(s) = value.as_str() {
        return serde_json::from_str::<Value>(s).map(|parsed| inspected_name(&parsed)).unwrap_or_default();
    }
    let Some(obj) = value.as_object() else {
        return String::new();
    };
    if obj.get("found").and_then(Value::as_bool) == Some(false) {
        return String::new();
    }
    let tag = squash(obj.get("tag").and_then(Value::as_str).unwrap_or("div"));
    let mut name = if tag.is_empty() { "div".to_string() } else { tag };
    let id = squash(obj.get("id").and_then(Value::as_str).unwrap_or(""));
    let first_class = match obj.get("classes") {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(squash).find(|class| !class.is_empty()),
        Some(Value::String(s)) => s.split_whitespace().map(squash).find(|class| !class.is_empty()),
        _ => None,
    };
    if !id.is_empty() {
        name.push('#');
        name.push_str(&id);
    } else if let Some(class) = first_class {
        name.push('.');
        name.push_str(&class);
    }
    name
}

fn bound_html(raw: &str) -> String {
    let scrubbed = scrub_terminal_text(raw.trim());
    if scrubbed.chars().count() <= MAX_INSPECT_HTML {
        return scrubbed;
    }
    let kept: String = scrubbed.chars().take(MAX_INSPECT_HTML.saturating_sub(1)).collect();
    format!("{kept}\u{2026}")
}

/// Formats the result of `inspect_js` into a concise, terminal-safe DOM summary for an agent.
pub fn format_inspected_element(value: &Value, x: f64, y: f64, page_url: &str) -> Result<String, String> {
    if let Some(s) = value.as_str() {
        if let Ok(parsed) = serde_json::from_str::<Value>(s)
            && parsed.is_object()
        {
            return format_inspected_element(&parsed, x, y, page_url);
        }
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(format!("nothing on the page at ({x:.0}, {y:.0})"));
        }
        return Ok(bound_html(trimmed));
    }
    let obj = value
        .as_object()
        .ok_or_else(|| format!("nothing on the page at ({x:.0}, {y:.0})"))?;
    if obj.get("found").and_then(Value::as_bool) == Some(false) {
        return Err(format!("nothing on the page at ({x:.0}, {y:.0})"));
    }
    let tag = squash(obj.get("tag").and_then(Value::as_str).unwrap_or("div"));
    let tag = if tag.is_empty() { "div".to_string() } else { tag };
    let id = squash(obj.get("id").and_then(Value::as_str).unwrap_or(""));
    let classes: Vec<String> = match obj.get("classes") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(squash)
            .filter(|c| !c.is_empty())
            .collect(),
        Some(Value::String(s)) => s.split_whitespace().map(squash).filter(|c| !c.is_empty()).collect(),
        _ => Vec::new(),
    };
    let mut head = format!("<{tag}");
    if !id.is_empty() {
        head.push_str(&format!(" id=\"{id}\""));
    }
    if !classes.is_empty() {
        head.push_str(&format!(" class=\"{}\"", classes.join(" ")));
    }
    head.push('>');
    let cw = obj.get("canvasWidth").and_then(Value::as_i64).unwrap_or(0);
    let ch = obj.get("canvasHeight").and_then(Value::as_i64).unwrap_or(0);
    if tag == "canvas" && cw > 0 && ch > 0 {
        head.push_str(&format!(" (canvas {cw}x{ch}px)"));
    }
    let src = squash(obj.get("src").and_then(Value::as_str).unwrap_or(""));
    if tag == "iframe" && !src.is_empty() {
        head.push_str(&format!(" (src: {src})"));
    }
    let enclosing = squash(obj.get("enclosing").and_then(Value::as_str).unwrap_or(""));
    if !enclosing.is_empty() {
        head.push_str(&format!(" (in {enclosing})"));
    }

    let fallback_selector = {
        let mut sel = tag.clone();
        if !id.is_empty() {
            sel.push('#');
            sel.push_str(&id);
        } else if !classes.is_empty() {
            sel.push('.');
            sel.push_str(&classes.join("."));
        }
        sel
    };
    let selector = squash(obj.get("selector").and_then(Value::as_str).unwrap_or(""));
    let selector = if selector.is_empty() { fallback_selector } else { selector };

    let rect = obj.get("rect").and_then(Value::as_object);
    let rx = rect.and_then(|r| r.get("x")).and_then(Value::as_f64).unwrap_or(x).round() as i64;
    let ry = rect.and_then(|r| r.get("y")).and_then(Value::as_f64).unwrap_or(y).round() as i64;
    let rw = rect.and_then(|r| r.get("width")).and_then(Value::as_f64).unwrap_or(0.0).round() as i64;
    let rh = rect.and_then(|r| r.get("height")).and_then(Value::as_f64).unwrap_or(0.0).round() as i64;

    let mut style_pairs: Vec<String> = Vec::new();
    if let Some(styles) = obj.get("styles").and_then(Value::as_object) {
        for (k, v) in styles {
            if let Some(val) = v.as_str() {
                let val = squash(val);
                if !val.is_empty() {
                    style_pairs.push(format!("{}: {val}", squash(k)));
                }
            }
        }
    }

    let html = obj
        .get("html")
        .or_else(|| obj.get("outerHTML"))
        .and_then(Value::as_str)
        .map(bound_html)
        .unwrap_or_default();

    // The address goes to an agent as every address of the browser does: without its sign-in, its tokens or the query of its route.
    let url = annotate::safe_url(page_url);
    let mut out = if url.is_empty() {
        format!("Inspected element at ({x:.0}, {y:.0}):\n")
    } else {
        format!("Inspected element at ({x:.0}, {y:.0}) on {url}:\n")
    };
    out.push_str(&format!("Element: {head}\n"));
    out.push_str(&format!("Selector: {selector}\n"));
    out.push_str(&format!("Bounds: ({rx}, {ry}) {rw}x{rh}px\n"));
    if !style_pairs.is_empty() {
        out.push_str(&format!("Styles: {}\n", style_pairs.join("; ")));
    }
    if !html.is_empty() {
        out.push_str(&format!("HTML:\n{html}"));
    }
    Ok(out.trim_end().to_string())
}

const TRANSPORT_FAILURE: &str = "Request failed: ";
const HTTP_FAILURE: &str = "HTTP ";

/// The view protocol carries plain lines. Keep network details for the explicit errors action.
pub fn is_request_error(line: &str) -> bool {
    line.starts_with(TRANSPORT_FAILURE) || line.starts_with(HTTP_FAILURE)
}

/// Only the origin and path of an HTTP request are useful here. Remove the entire userinfo before
/// shortening anything, even when the sign-in alone is longer than the line. Never include a data URL.
pub fn diagnostic_url(raw: &str) -> Option<String> {
    let base = raw.trim().split(['?', '#']).next()?;
    let (scheme, address) = base.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let address = address.trim_start_matches('/');
    let (authority, path) = address.split_at(address.find('/').unwrap_or(address.len()));
    let host = authority.rsplit('@').next()?;
    if host.is_empty() || base.contains('\\') || host.contains(char::is_whitespace) || path.contains("://") {
        return None;
    }
    Some(cut(&format!("{scheme}://{host}{path}"), 260))
}

/// Console messages and the page title can quote the same address as the failed request.
pub fn diagnostic_text(text: &str) -> String {
    if !text.contains("://") {
        return squash(text);
    }
    text.split_whitespace()
        .filter_map(|word| {
            let Some((prefix, _)) = word.split_once("://") else { return Some(squash(word)) };
            let scheme = prefix.rsplit(|c: char| !c.is_ascii_alphabetic()).next()?;
            diagnostic_url(&word[prefix.len() - scheme.len()..])
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A tab may have many CDP sessions over its lifetime. Only one observes its requests, even when
/// several windows show the same page. Closing the target releases its history.
#[derive(Default)]
pub(super) struct Diagnostics {
    tabs: HashMap<String, PageErrors>,
}

impl Diagnostics {
    pub(super) fn attach(&mut self, target: &str, session: &str) -> bool {
        if self.tabs.contains_key(target) {
            return false;
        }
        self.tabs.insert(target.into(), PageErrors {
            session: session.into(), frame: target.into(), ..PageErrors::default()
        });
        true
    }

    pub(super) fn detach(&mut self, session: &str) {
        self.tabs.retain(|_, page| page.session != session);
    }

    pub(super) fn observe(&mut self, event: &Event) {
        if event.method == "Target.targetDestroyed" {
            if let Some(target) = event.params["targetId"].as_str() {
                self.tabs.remove(target);
            }
            return;
        }
        if event.method == "Target.detachedFromTarget" {
            if let Some(session) = event.params["sessionId"].as_str() {
                self.detach(session);
            }
            return;
        }
        let Some(session) = event.session.as_deref() else { return };
        if let Some(page) = self.tabs.values_mut().find(|page| page.session == session) {
            page.observe(event);
        }
    }
}

const MAX_PENDING: usize = 256;

#[derive(Default)]
struct PageErrors {
    session: String,
    frame: String,
    navigating: Option<String>,
    /// Request id and stripped URL only. Taking the entry reports a failure at most once.
    pending: VecDeque<(String, String)>,
    errors: VecDeque<String>,
    errors_seq: u64,
}

impl PageErrors {
    fn clear(&mut self) {
        self.navigating = None;
        self.pending.clear();
        self.errors.clear();
        self.errors_seq += 1;
    }

    fn take_request(&mut self, id: &str) -> Option<String> {
        let index = self.pending.iter().position(|(key, _)| key == id)?;
        self.pending.remove(index).map(|(_, url)| url)
    }

    fn observe(&mut self, event: &Event) {
        let p = &event.params;
        match event.method.as_str() {
            "Page.frameNavigated" => {
                let frame = &p["frame"];
                if frame.get("parentId").is_some() {
                    return;
                }
                if let Some(id) = frame["id"].as_str() {
                    self.frame = id.into();
                }
                // A main document can return a 500 before its frame commits.
                if self.navigating.take().is_none_or(|loader| Some(loader.as_str()) != frame["loaderId"].as_str()) {
                    self.clear();
                }
            }
            "Page.navigatedWithinDocument" => {
                if p["frameId"].as_str() == Some(self.frame.as_str()) {
                    self.clear();
                }
            }
            "Network.requestWillBeSent" => {
                let Some(id) = p["requestId"].as_str() else { return };
                if p["type"] == "Document" && p["frameId"].as_str() == Some(self.frame.as_str())
                    && let Some(loader) = p["loaderId"].as_str()
                    && self.navigating.as_deref() != Some(loader)
                {
                    self.clear();
                    self.navigating = Some(loader.into());
                }
                // Redirects reuse the id. Never report the previous hop's URL.
                self.take_request(id);
                if let Some(url) = p["request"]["url"].as_str().and_then(diagnostic_url) {
                    if self.pending.len() == MAX_PENDING {
                        self.pending.pop_front();
                    }
                    self.pending.push_back((id.into(), url));
                }
            }
            "Network.responseReceived" => {
                if let Some(status @ 400..=599) = p["response"]["status"].as_u64()
                    && let Some(id) = p["requestId"].as_str()
                    && let Some(url) = self.take_request(id)
                {
                    self.record_error(format!("{HTTP_FAILURE}{status} {url}"));
                }
            }
            "Network.loadingFailed" | "Network.loadingFinished" => {
                if let Some(id) = p["requestId"].as_str()
                    && let Some(url) = self.take_request(id)
                    && event.method == "Network.loadingFailed" && p["canceled"] != true
                {
                    self.record_error(format!("{TRANSPORT_FAILURE}{url}"));
                }
            }
            _ => {
                if let Some(error) = parse_console_error(event) {
                    self.record_error(error);
                }
            }
        }
    }

    /// Records an error from the page, keeping the last `MAX_ERRORS`.
    fn record_error(&mut self, error: String) {
        let error = error.trim().to_string();
        if error.is_empty() {
            return;
        }
        self.errors.push_back(error);
        while self.errors.len() > MAX_ERRORS {
            self.errors.pop_front();
        }
        self.errors_seq += 1;
    }

    fn errors(&self) -> Vec<String> {
        self.errors.iter().cloned().collect()
    }

    fn errors_header(&self) -> Header {
        Header::Errors { errors: self.errors() }
    }
}

/// Extracts a concise error line from a CDP `Runtime.exceptionThrown`, `Log.entryAdded`, or `Runtime.consoleAPICalled` event.
pub fn parse_console_error(event: &Event) -> Option<String> {
    match event.method.as_str() {
        "Runtime.exceptionThrown" => {
            let details = event.params.get("exceptionDetails")?;
            let desc = details
                .get("exception")
                .and_then(|e| e.get("description"))
                .and_then(Value::as_str)
                .map(|d| diagnostic_text(d.lines().next().unwrap_or(d)))
                .filter(|d| !d.is_empty());
            let text = details
                .get("text")
                .and_then(Value::as_str)
                .map(diagnostic_text)
                .filter(|t| !t.is_empty());
            let message = match (desc, text) {
                (Some(d), Some(t)) if !d.starts_with(&t) && t != "Uncaught" => format!("{t}: {d}"),
                (Some(d), _) => d,
                (None, Some(t)) => t,
                (None, None) => "Uncaught exception".to_string(),
            };
            let url = details
                .get("url")
                .and_then(Value::as_str)
                .and_then(diagnostic_url);
            let line = details.get("lineNumber").and_then(Value::as_i64);
            let col = details.get("columnNumber").and_then(Value::as_i64);
            let formatted = match (url, line, col) {
                (Some(u), Some(l), Some(c)) => format!("{message} ({u}:{}:{})", l + 1, c + 1),
                (Some(u), Some(l), None) => format!("{message} ({u}:{})", l + 1),
                (Some(u), None, _) => format!("{message} ({u})"),
                (None, _, _) => message,
            };
            Some(cut(&formatted, 300))
        }
        "Log.entryAdded" => {
            let entry = event.params.get("entry")?;
            let level = entry.get("level").and_then(Value::as_str)?;
            // Chromium also logs failed requests. The structured Network event owns that error.
            if level != "error" || entry["source"] == "network" || entry.get("networkRequestId").is_some() {
                return None;
            }
            let text = diagnostic_text(entry.get("text").and_then(Value::as_str).unwrap_or(""));
            if text.is_empty() {
                return None;
            }
            let url = entry
                .get("url")
                .and_then(Value::as_str)
                .and_then(diagnostic_url);
            let line = entry.get("lineNumber").and_then(Value::as_i64);
            let formatted = match (url, line) {
                (Some(u), Some(l)) if !text.contains(&u) => format!("{text} ({u}:{l})"),
                (Some(u), None) if !text.contains(&u) => format!("{text} ({u})"),
                _ => text,
            };
            Some(cut(&formatted, 300))
        }
        "Runtime.consoleAPICalled" => {
            let kind = event.params.get("type").and_then(Value::as_str)?;
            if kind != "error" {
                return None;
            }
            let args = event.params.get("args").and_then(Value::as_array)?;
            let parts: Vec<String> = args
                .iter()
                .filter_map(|arg| {
                    arg.get("value")
                        .and_then(Value::as_str)
                        .or_else(|| arg.get("description").and_then(Value::as_str))
                        .map(diagnostic_text)
                        .filter(|s| !s.is_empty())
                })
                .collect();
            if parts.is_empty() {
                return None;
            }
            Some(cut(&parts.join(" "), 300))
        }
        _ => None,
    }
}

/// The longest address of a page that goes to the window, in letters: a page chooses its own address (Chromium takes one of megabytes, and
/// `history.pushState` sets it from a script), the address is in every picture and in the list of tabs, and a header of the wire is 64 KiB at
/// most (`stream::MAX_HEADER`), over which the window hangs up. Nobody types, reads or follows an address of this length.
pub const MOST_ADDRESS: usize = 4096;

/// An address of a page as the window is told it: cut between whole clusters at `MOST_ADDRESS`.
fn address_of(url: &str) -> String {
    crate::graphemes::head(url, MOST_ADDRESS).to_string()
}

/// The most numbered things of a page `names_of` keeps: a line of prose that begins with a large `[number]` is no element.
const MOST_NAMES: usize = 4096;

/// What the agent called a numbered thing of the page, from the lines of the last look: `[3] button "Sign in"` is `Sign in`.
pub fn names_of(outline: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in outline.lines() {
        let line = line.trim_start();
        let Some(rest) = line.strip_prefix('[') else { continue };
        let Some((number, rest)) = rest.split_once("] ") else { continue };
        let Ok(number) = number.parse::<usize>() else { continue };
        if number == 0 || number > MOST_NAMES {
            continue;
        }
        let (role, after) = rest.split_once(' ').unwrap_or((rest, ""));
        let name = after.strip_prefix('"').and_then(|quoted| quoted.split('"').next()).unwrap_or("");
        if names.len() < number {
            names.resize(number, String::new());
        }
        if names[number - 1].is_empty() {
            names[number - 1] = if name.is_empty() { role.to_string() } else { name.to_string() };
        }
    }
    names
}

fn cut(text: &str, most: usize) -> String {
    let text = squash(text);
    if text.chars().count() <= most {
        return text;
    }
    let kept = crate::graphemes::head(&text, most.saturating_sub(1));
    format!("{kept}\u{2026}")
}

/// An address as it is said of a page that was opened: without the scheme, cut short.
fn shown(url: &str) -> String {
    let bare = url.trim();
    let bare = bare.strip_prefix("https://").or_else(|| bare.strip_prefix("http://")).unwrap_or(bare);
    cut(bare.trim_end_matches('/'), 48)
}

/// What a command of the agent is told as, in the past tense, or `None` when it is no action (a look at the list of tabs, a ping)
/// and a person's own input, which are not the agent's. What is typed is never in it: only where.
pub fn words(cmd: &Cmd, names: &[String]) -> Option<String> {
    let of = |number: usize| -> String {
        match names.get(number.saturating_sub(1)).filter(|name| !name.is_empty()) {
            Some(name) => format!("[{number}] {}", cut(name, 40)),
            None => format!("[{number}]"),
        }
    };
    Some(match cmd {
        Cmd::Open { url } => format!("opened {}", shown(url)),
        Cmd::Snapshot { .. } | Cmd::Text { .. } => "read the page".to_string(),
        Cmd::Click { target, double } => format!("{} {}", if *double { "double-clicked" } else { "clicked" }, of(*target)),
        Cmd::Type { target, enter, .. } => format!("typed into {}{}", of(*target), if *enter { " and pressed Enter" } else { "" }),
        Cmd::Select { target, .. } => format!("chose from {}", of(*target)),
        // A key that is a letter is not told: it may be a password, typed one key at a time.
        Cmd::Press { key } => match key_press(key) {
            Some(press) if press.key.chars().count() > 1 => format!("pressed {}", press.key),
            _ => "pressed a key".to_string(),
        },
        Cmd::Scroll { to } => format!("scrolled {}", cut(to, 12)),
        Cmd::Shot { .. } => "took a picture of the page".to_string(),
        Cmd::Eval { .. } => "ran a script in the page".to_string(),
        Cmd::Tab { index } => format!("went to tab {index}"),
        Cmd::NewTab { url: Some(url) } => format!("opened {} in a new tab", shown(url)),
        Cmd::NewTab { url: None } => "opened a new tab".to_string(),
        Cmd::CloseTab { .. } => "closed a tab".to_string(),
        Cmd::Back => "went back".to_string(),
        Cmd::Forward => "went forward".to_string(),
        Cmd::Reload => "reloaded the page".to_string(),
        Cmd::Wait { .. } => "waited for the page".to_string(),
        _ => return None,
    })
}

// ---- the person's input ------------------------------------------------------------------

/// Counts the windows that look, for as long as the value lives.
struct Watching<'a>(&'a AtomicUsize);

impl<'a> Watching<'a> {
    fn begin(count: &'a AtomicUsize) -> Watching<'a> {
        count.fetch_add(1, Ordering::SeqCst);
        Watching(count)
    }
}

impl Drop for Watching<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A name the page's engine knows an editing command by: letters only, so that nothing else can be said through it.
fn command_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 48 && name.chars().all(|ch| ch.is_ascii_alphabetic())
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value.clamp(-100_000.0, 100_000.0) } else { 0.0 }
}

impl Host {
    /// Runs a command of the agent, and writes down what it was, for the panel.
    pub(super) fn run_as_agent(&self, cmd: Cmd) -> Result<String, String> {
        let now = Instant::now();
        lock(&self.log).check_agent(&cmd, now)?;
        let said = !matches!(
            cmd,
            Cmd::Ping
                | Cmd::Status
                | Cmd::Stop
                | Cmd::Tabs
                | Cmd::ViewStart { .. }
                | Cmd::ViewStop
                | Cmd::ViewFrameAck { .. }
                | Cmd::ViewResize { .. }
                | Cmd::TakeOver
                | Cmd::HandBack
                | Cmd::SetFiles { .. }
                | Cmd::AnnotateAt { .. }
                | Cmd::AnnotateHover { .. }
                | Cmd::AnnotateBoxes { .. }
        );
        if !said {
            return self.run(cmd);
        }
        lock(&self.log).begin();
        let names = lock(&self.state).names.clone();
        let words = words(&cmd, &names);
        let opens = matches!(cmd, Cmd::Open { .. } | Cmd::NewTab { url: Some(_) });
        let result = self.run_unchecked(cmd);
        if opens && result.is_ok() {
            self.mark_opened();
        }
        let words = words.map(|words| match &result {
            Ok(_) => words,
            Err(error) => format!("{words}, and could not: {}", cut(error.lines().next().unwrap_or(""), 60)),
        });
        lock(&self.log).end(words, Instant::now());
        result
    }

    /// Writes down that a page was opened, for a window to see (by when the file was last written to): it shows the browser when it
    /// is told to. What is in the file is nothing a window reads.
    fn mark_opened(&self) {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
        let _ = std::fs::write(data_for(&self.profile).join("opened"), stamp.to_string());
    }

    /// The session of the tab that is in use, without asking the page whether it is alive (a call for every move of the mouse).
    fn session_in_use(&self) -> Result<String, String> {
        if let Some(tab) = &lock(&self.state).tab {
            return Ok(tab.session.clone());
        }
        Ok(self.tab()?.1)
    }

    /// What a person does in the panel, done to the page. The point of a mouse is in the page's own pixels (the window has
    /// mapped it). Answers with the words for the person when there is something to say.
    pub(super) fn input(&self, cmd: Cmd) -> Result<String, String> {
        let session = self.session_in_use()?;
        match cmd {
            Cmd::InputMouse { kind, x, y, button, buttons, clicks, modifiers } => {
                let kind = match kind.as_str() {
                    "moved" => "mouseMoved",
                    "pressed" => "mousePressed",
                    "released" => "mouseReleased",
                    other => return Err(format!("no such mouse event: {other}")),
                };
                let button = match button.as_str() {
                    "left" | "middle" | "right" | "none" => button,
                    other => return Err(format!("no such button: {other}")),
                };
                self.cdp.call(
                    Some(&session),
                    "Input.dispatchMouseEvent",
                    json!({"type": kind, "x": finite(x), "y": finite(y), "button": button, "buttons": buttons & 7,
                           "clickCount": clicks.clamp(0, 3), "modifiers": modifiers & 15}),
                )?;
            }
            Cmd::InputWheel { x, y, dx, dy, modifiers } => {
                self.cdp.call(
                    Some(&session),
                    "Input.dispatchMouseEvent",
                    json!({"type": "mouseWheel", "x": finite(x), "y": finite(y), "deltaX": finite(dx), "deltaY": finite(dy),
                           "modifiers": modifiers & 15}),
                )?;
            }
            Cmd::InputKey { kind, key, code, vk, text, modifiers, commands, repeat } => {
                let kind = match kind.as_str() {
                    "keyDown" | "keyUp" | "rawKeyDown" | "char" => kind,
                    other => return Err(format!("no such key event: {other}")),
                };
                let mut event = json!({"type": kind, "key": key, "code": code, "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk,
                                       "modifiers": modifiers & 15, "autoRepeat": repeat});
                if let Some(text) = text {
                    event["text"] = json!(text);
                    event["unmodifiedText"] = json!(text);
                }
                let commands: Vec<String> = commands.into_iter().filter(|name| command_name(name)).collect();
                if !commands.is_empty() {
                    event["commands"] = json!(commands);
                }
                self.cdp.call(Some(&session), "Input.dispatchKeyEvent", event)?;
            }
            Cmd::InputText { text } => {
                if text.len() > 1 << 20 {
                    return Err("that is too much to paste".to_string());
                }
                self.cdp.call(Some(&session), "Input.insertText", json!({"text": text}))?;
            }
            Cmd::InputCopy { cut } => {
                let said = self.evaluate(&session, "window.getSelection ? window.getSelection().toString() : ''")?;
                let text = said.as_str().unwrap_or("").to_string();
                if cut && !text.is_empty() {
                    let press = key_press("Delete").ok_or("no such key")?;
                    self.press_key(&session, &press)?;
                }
                return Ok(text);
            }
            Cmd::Navigate { url } => {
                // The window checked the address too; what comes here from anywhere else is held to the same rules, and a search is the
                // field's and not the wire's (`page_address`: a page, or a reason that it is not one).
                let url = stream::page_address(&url)?;
                let went = self.cdp.call(Some(&session), "Page.navigate", json!({"url": url}))?;
                lock(&self.state).refs.clear();
                if let Some(error) = went.get("errorText").and_then(Value::as_str).filter(|error| !error.is_empty()) {
                    return Err(format!("{} did not open: {error}", shown(&url)));
                }
            }
            Cmd::InputStop => {
                self.cdp.call(Some(&session), "Page.stopLoading", json!({}))?;
            }
            Cmd::Reload => {
                self.cdp.call(Some(&session), "Page.reload", json!({}))?;
                lock(&self.state).refs.clear();
            }
            Cmd::HardReload => {
                // `ignoreCache` is the whole of the difference: the page is asked of the server again, and what the cache holds of it and of its files is not used.
                self.cdp.call(Some(&session), "Page.reload", json!({"ignoreCache": true}))?;
                lock(&self.state).refs.clear();
            }
            Cmd::Back | Cmd::Forward => {
                let step = if matches!(cmd, Cmd::Back) { -1 } else { 1 };
                let history = self.cdp.call(Some(&session), "Page.getNavigationHistory", json!({}))?;
                let at = history.get("currentIndex").and_then(Value::as_i64).unwrap_or(0) + step;
                let entry = history
                    .get("entries")
                    .and_then(Value::as_array)
                    .and_then(|entries| usize::try_from(at).ok().and_then(|at| entries.get(at)))
                    .and_then(|entry| entry.get("id").and_then(Value::as_i64))
                    .ok_or(if step < 0 { "there is no page before this one" } else { "there is no page after this one" })?;
                self.cdp.call(Some(&session), "Page.navigateToHistoryEntry", json!({"entryId": entry}))?;
                lock(&self.state).refs.clear();
            }
            Cmd::InspectAt { x, y } => {
                return self.inspect_at(x, y).map(|pick| pick.summary);
            }
            other => return Err(format!("not an input: {other:?}")),
        }
        Ok(String::new())
    }

    fn inspect_at(&self, x: f64, y: f64) -> Result<Pick, String> {
        let session = self.session_in_use()?;
        let page_url = self
            .pages()
            .ok()
            .and_then(|pages| {
                let current = lock(&self.state).tab.as_ref().map(|t| t.target.clone());
                pages
                    .into_iter()
                    .find(|p| p.get("targetId").and_then(Value::as_str) == current.as_deref())
                    .and_then(|p| p.get("url").and_then(Value::as_str).map(str::to_string))
            })
            .unwrap_or_default();
        let page_url = address_of(&page_url);
        let js = inspect_js(x, y);
        let mut said = self.evaluate(&session, &js)?;
        for _ in 0..8 {
            let parsed = said
                .as_str()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .unwrap_or_else(|| said.clone());
            let found = parsed.get("found").and_then(Value::as_bool).unwrap_or(true);
            let loading = parsed.get("readyState").and_then(Value::as_str) == Some("loading");
            let tag = parsed.get("tag").and_then(Value::as_str).unwrap_or("");
            if found && !(loading && (tag == "html" || tag == "body")) {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
            if let Ok(next) = self.evaluate(&session, &js) {
                said = next;
            } else {
                break;
            }
        }
        let rect = parse_inspect_box(&said, x, y);
        let summary = format_inspected_element(&said, x, y, &page_url);
        match (&summary, &rect) {
            (Ok(_), Some(r)) => cursio_log(format!(
                "inspect_answer: kind=pick page=({x:.1},{y:.1}) found=true selector={:?} rect=({:.1},{:.1} {:.1}x{:.1})",
                r.selector, r.x, r.y, r.width, r.height
            )),
            (Ok(_), None) => cursio_log(format!("inspect_answer: kind=pick page=({x:.1},{y:.1}) found=true rect=none")),
            (Err(err), _) => cursio_log(format!("inspect_answer: kind=pick page=({x:.1},{y:.1}) found=false error={err:?}")),
        }
        let summary = summary?;
        Ok(Pick { summary, rect, name: inspected_name(&said), url: squash(&page_url) })
    }

    fn inspect_hover(&self, x: f64, y: f64) -> Option<stream::InspectBox> {
        let session = self.session_in_use().ok()?;
        let said = self.evaluate(&session, &inspect_js(x, y)).ok()?;
        let rect = parse_inspect_box(&said, x, y);
        if let Some(ref r) = rect {
            cursio_log(format!(
                "inspect_answer: kind=hover page=({x:.1},{y:.1}) found=true selector={:?} rect=({:.1},{:.1} {:.1}x{:.1})",
                r.selector, r.x, r.y, r.width, r.height
            ));
        } else {
            cursio_log(format!("inspect_answer: kind=hover page=({x:.1},{y:.1}) found=false"));
        }
        rect
    }

    fn cursor_at(&self, x: f64, y: f64) -> Option<String> {
        let session = self.session_in_use().ok()?;
        let x = if x.is_finite() { x } else { 0.0 };
        let y = if y.is_finite() { y } else { 0.0 };
        let js = format!(
            r#"(() => {{
  const el = document.elementFromPoint({x}, {y});
  if (!el) return 'default';
  const c = (window.getComputedStyle(el).cursor || 'auto').toLowerCase();
  if (c && c !== 'auto' && c !== 'default') return c;
  if (el.closest('a[href], button, [role="button"], summary, select, input[type="button"], input[type="submit"], input[type="reset"], input[type="checkbox"], input[type="radio"]')) return 'pointer';
  const tag = (el.tagName || '').toLowerCase();
  if (tag === 'textarea' || el.isContentEditable) return 'text';
  if (tag === 'input') {{
    const type = (el.getAttribute('type') || 'text').toLowerCase();
    if (!['button', 'submit', 'reset', 'checkbox', 'radio', 'range', 'color', 'file', 'image', 'hidden'].includes(type)) return 'text';
  }}
  return 'default';
}})()"#
        );
        let said = self.evaluate(&session, &js).ok()?;
        let shape = said.as_str()?.trim().to_ascii_lowercase();
        (!shape.is_empty()).then_some(shape)
    }

    // ---- the view

    /// Looks at the browser's tabs: a list for the chips, and what the tab in use is called and where it is. A page that the
    /// tab in use opened is followed, as it is when the agent does a command.
    fn look_at_tabs(&self) -> Option<(Vec<TabInfo>, usize)> {
        if lock(&self.log).busy == 0 {
            self.follow_new_tabs();
        }
        let pages = self.pages().ok()?;
        let current = lock(&self.state).tab.as_ref().map(|tab| tab.target.clone());
        let tabs: Vec<TabInfo> = pages
            .iter()
            .enumerate()
            .map(|(at, page)| {
                let field = |name: &str| page.get(name).and_then(Value::as_str).unwrap_or("").to_string();
                TabInfo { n: at + 1, title: cut(&field("title"), 80), url: address_of(&field("url")), current: current.as_deref() == Some(field("targetId").as_str()) }
            })
            .collect();
        let at = tabs.iter().find(|tab| tab.current).map_or(1, |tab| tab.n);
        Some((tabs, at))
    }

    /// The page is aimed at: it is the size of the window, and it sends frames of that size. A tab can be closed while it is being aimed at, and the browser then says that its
    /// session is gone. That is no end of the view when the tab in use is another by now (`close_tab` moves the use to another tab before it closes one, and the next turn of the
    /// view aims at that one), and it is the end of the view when the tab in use is still that session.
    fn aim(&self, session: &str, size: (u32, u32), quality: u8) -> Result<(), String> {
        match self.begin_screencast(session, size, quality) {
            Err(_) if self.session_in_use().is_ok_and(|in_use| in_use != session) => Ok(()),
            aimed => aimed,
        }
    }

    /// What the browser is asked to aim at a page: the size that the window has, and the frames.
    fn begin_screencast(&self, session: &str, size: (u32, u32), quality: u8) -> Result<(), String> {
        const RETINA_SCALE: u32 = 2;
        self.cdp.call(
            Some(session),
            "Emulation.setDeviceMetricsOverride",
            json!({"width": size.0, "height": size.1, "deviceScaleFactor": RETINA_SCALE, "mobile": false}),
        )?;
        self.cdp.call(
            Some(session),
            "Page.startScreencast",
            json!({
                "format": "jpeg",
                "quality": quality,
                "maxWidth": size.0.saturating_mul(RETINA_SCALE),
                "maxHeight": size.1.saturating_mul(RETINA_SCALE),
                "everyNthFrame": 1,
            }),
        )?;
        Ok(())
    }

    /// The page is left as it was: the screencast stops and the page has its own size again.
    fn unaim(&self, session: &str) {
        if self.cdp.gone() {
            return;
        }
        let _ = self.cdp.call_within(Some(session), "Page.stopScreencast", json!({}), Duration::from_secs(3));
        let _ = self.cdp.call_within(Some(session), "Emulation.clearDeviceMetricsOverride", json!({}), Duration::from_secs(3));
    }

    /// Shows the page to a window until it goes. `stream` is the connection it came on (already answered).
    pub(super) fn view(self: &Arc<Host>, stream: UnixStream, tab: Option<usize>, size: (u32, u32), quality: u8) {
        let _watching = Watching::begin(&self.watching);
        let view_id = self.open_view();
        let Ok(reading) = stream.try_clone() else {
            self.close_view_lease(view_id);
            return;
        };
        let out = Arc::new(Mutex::new(stream));
        let _ = lock(&out).set_write_timeout(Some(Duration::from_secs(5)));
        // What the browser says and what the window says wake the same pump, so that an acknowledgement is not left waiting for
        // the next piece of news.
        let (wake, woken) = mpsc::channel::<Wake>();
        let (listener_id, events) = self.cdp.listen_id();
        let forwarder = {
            let wake = wake.clone();
            std::thread::spawn(move || {
                for event in events {
                    if wake.send(Wake::Event(event)).is_err() {
                        return;
                    }
                }
                let _ = wake.send(Wake::Gone);
            })
        };
        let reader = {
            let (host, out) = (self.clone(), out.clone());
            std::thread::spawn(move || host.hear_window(view_id, reading, &out, &wake))
        };
        let why = self.pump(&out, &woken, view_id, tab, size, quality.clamp(30, 90));
        self.cdp.unlisten(listener_id);
        let _ = tell(&out, &Header::Bye { text: why });
        let _ = lock(&out).shutdown(std::net::Shutdown::Both);
        let _ = reader.join();
        self.close_view_lease(view_id);
        drop(woken);
        let _ = forwarder.join();
        self.touch();
    }

    /// What the window says, until it has nothing more to say: the acknowledgements and the size go straight to the pump, while
    /// everything that changes the tab or acts on the page goes to one worker queue in the order it arrived so that an input or a
    /// navigation right after a tab switch reaches the new tab without holding up frame acknowledgements.
    fn hear_window(self: &Arc<Host>, view_id: u64, mut stream: UnixStream, out: &Arc<Mutex<UnixStream>>, wake: &mpsc::Sender<Wake>) {
        let (actions, work) = mpsc::channel::<Cmd>();
        let worker = {
            let (host, out, wake) = (self.clone(), out.clone(), wake.clone());
            std::thread::spawn(move || {
                let mut pending = VecDeque::new();
                loop {
                    let cmd = if let Some(cmd) = pending.pop_front() {
                        cmd
                    } else {
                        match work.recv() {
                            Ok(cmd) => cmd,
                            Err(_) => break,
                        }
                    };
                    while let Ok(next) = work.try_recv() {
                        pending.push_back(next);
                    }
                    // Skip stale InspectHover commands when a newer InspectHover or InspectAt is already queued.
                    if matches!(cmd, Cmd::InspectHover { .. })
                        && pending.iter().any(|c| matches!(c, Cmd::InspectHover { .. } | Cmd::InspectAt { .. }))
                    {
                        continue;
                    }
                    // The same for the outline under the pointer while an element is picked: only the newest point is looked at.
                    if matches!(cmd, Cmd::AnnotateHover { .. })
                        && pending.iter().any(|c| matches!(c, Cmd::AnnotateHover { .. } | Cmd::AnnotateAt { .. }))
                    {
                        continue;
                    }
                    host.run_window_cmd(view_id, cmd, &out, &wake);
                }
            })
        };
        while let Ok(line) = stream::read_line(&mut stream, 1 << 20) {
            if line.trim().is_empty() {
                continue;
            }
            let cmd = match serde_json::from_str::<Cmd>(&line) {
                Ok(cmd) => cmd,
                Err(error) => {
                    let _ = tell(out, &Header::Said { ok: false, text: format!("not understood: {error}") });
                    continue;
                }
            };
            match cmd {
                Cmd::ViewFrameAck { .. } => {
                    let _ = wake.send(Wake::Ack);
                }
                Cmd::ViewResize { width, height } => {
                    let _ = wake.send(Wake::Resize(width, height));
                }
                Cmd::ViewStop => break,
                Cmd::Ping => {}
                Cmd::TakeOver
                | Cmd::HandBack
                | Cmd::InputMouse { .. }
                | Cmd::InputWheel { .. }
                | Cmd::InputKey { .. }
                | Cmd::InputText { .. }
                | Cmd::Navigate { .. }
                | Cmd::InputStop
                | Cmd::InputCopy { .. }
                | Cmd::InspectAt { .. }
                | Cmd::InspectHover { .. }
                | Cmd::AnnotateAt { .. }
                | Cmd::AnnotateHover { .. }
                | Cmd::AnnotateBoxes { .. }
                | Cmd::Back
                | Cmd::Forward
                | Cmd::Reload
                | Cmd::HardReload
                | Cmd::Tab { .. }
                | Cmd::NewTab { .. }
                | Cmd::CloseTab { .. }
                | Cmd::SetFiles { .. } => {
                    let _ = actions.send(cmd);
                }
                _ => {
                    let _ = tell(out, &Header::Said { ok: false, text: "that is not for a view".to_string() });
                }
            }
        }
        drop(actions);
        let _ = wake.send(Wake::Stop);
        let _ = worker.join();
        self.close_view_lease(view_id);
    }

    fn run_window_cmd(&self, view_id: u64, cmd: Cmd, out: &Arc<Mutex<UnixStream>>, wake: &mpsc::Sender<Wake>) {
        let now = Instant::now();
        match cmd {
            Cmd::TakeOver => {
                if let Err(error) = lock(&self.log).take_over(view_id, now) {
                    let _ = tell(out, &Header::Said { ok: false, text: error });
                }
                let _ = wake.send(Wake::Look);
                self.touch();
            }
            Cmd::HandBack => {
                lock(&self.log).hand_back(view_id, now);
                let _ = wake.send(Wake::Look);
                self.touch();
            }
            Cmd::InputMouse { .. }
            | Cmd::InputWheel { .. }
            | Cmd::InputKey { .. }
            | Cmd::InputText { .. }
            | Cmd::Navigate { .. }
            | Cmd::InputStop => {
                lock(&self.log).renew_lease(view_id, now);
                // A button or a key that a page may answer with a file chooser: whose it is, if one opens, is read from this.
                if matches!(&cmd, Cmd::InputMouse { kind, .. } if kind == "pressed" || kind == "released")
                    || matches!(&cmd, Cmd::InputKey { kind, .. } if kind != "keyUp")
                {
                    lock(&self.log).choosers.pressed(view_id, now);
                }
                let hover_at = match &cmd {
                    Cmd::InputMouse { kind, x, y, button, .. } if kind == "moved" && button == "none" => Some((*x, *y)),
                    _ => None,
                };
                let look_after = matches!(cmd, Cmd::Navigate { .. })
                    || matches!(&cmd, Cmd::InputMouse { kind, .. } if kind == "released");
                if let Err(error) = self.input(cmd) {
                    let _ = tell(out, &Header::Said { ok: false, text: error });
                } else if let Some((x, y)) = hover_at
                    && let Some(shape) = self.cursor_at(x, y)
                {
                    let _ = tell(out, &Header::Cursor { shape });
                }
                if look_after {
                    let _ = wake.send(Wake::Look);
                }
                self.touch();
            }
            Cmd::SetFiles { node, paths } => {
                lock(&self.log).renew_lease(view_id, now);
                if let Err(error) = self.set_files(view_id, node, &paths, now) {
                    let _ = tell(out, &Header::Said { ok: false, text: error });
                }
                self.touch();
            }
            Cmd::InputCopy { .. } => {
                lock(&self.log).renew_lease(view_id, now);
                match self.input(cmd) {
                    Ok(text) => {
                        let _ = tell(out, &Header::Copied { text });
                    }
                    Err(error) => {
                        let _ = tell(out, &Header::Said { ok: false, text: error });
                    }
                }
                self.touch();
            }
            Cmd::InspectAt { x, y } => {
                lock(&self.log).renew_lease(view_id, now);
                match self.inspect_at(x, y) {
                    Ok(Pick { summary, rect, name, url }) => {
                        let _ = tell(out, &Header::Inspected { summary, rect, name, url });
                    }
                    Err(error) => {
                        let _ = tell(out, &Header::Said { ok: false, text: error });
                    }
                }
                self.touch();
            }
            Cmd::InspectHover { x, y } => {
                lock(&self.log).renew_lease(view_id, now);
                let rect = self.inspect_hover(x, y);
                let _ = tell(out, &Header::InspectHover { rect });
            }
            Cmd::AnnotateAt { x, y } => {
                lock(&self.log).renew_lease(view_id, now);
                match self.annotate_at(x, y) {
                    Ok((annotation, outline)) => {
                        let _ = tell(out, &Header::Annotated { annotation: Box::new(annotation), outline });
                    }
                    Err(text) => {
                        let _ = tell(out, &Header::AnnotateMiss { text });
                    }
                }
                self.touch();
            }
            Cmd::AnnotateHover { x, y } => {
                lock(&self.log).renew_lease(view_id, now);
                let outline = self.annotate_hover(x, y);
                let _ = tell(out, &Header::AnnotateHover { outline });
            }
            Cmd::AnnotateBoxes { nodes } => {
                let rects = self.annotate_boxes(&nodes);
                let _ = tell(out, &Header::AnnotateBoxes { rects });
            }
            Cmd::Back | Cmd::Forward | Cmd::Reload | Cmd::HardReload => {
                lock(&self.log).renew_lease(view_id, now);
                if let Err(error) = self.input(cmd) {
                    let _ = tell(out, &Header::Said { ok: false, text: error });
                }
                let _ = wake.send(Wake::Look);
                self.touch();
            }
            Cmd::Tab { .. } | Cmd::NewTab { .. } | Cmd::CloseTab { .. } => {
                if let Err(error) = self.run_from_at(Some(view_id), cmd, now) {
                    let _ = tell(out, &Header::Said { ok: false, text: error });
                }
                let _ = wake.send(Wake::Look);
                self.touch();
            }
            _ => {}
        }
    }

    /// A page that has stood at one address for `passkey::DWELL` is read once, and when it speaks of a passkey or a security key beside a way to
    /// sign in the window is told (`Header::Passkey`). Nothing of the text is kept or sent: only that it did. Nothing is read of what is not a
    /// web page (`passkey::Dwell::due`).
    fn watch_for_a_key(&self, dwell: &mut passkey::Dwell, url: &str, now: Instant, session: &str, out: &Arc<Mutex<UnixStream>>) {
        if !dwell.due(url, now) {
            return;
        }
        if self.evaluate(session, passkey::PAGE_TEXT).ok().as_ref().and_then(Value::as_str).is_some_and(passkey::asks_for_a_key) {
            let _ = tell(out, &Header::Passkey { url: url.to_string() });
        }
    }

    /// A page opened a file chooser, which the browser holds (`Page.setInterceptFileChooserDialog`) and says so. A press of this view's person is
    /// behind it: the window is offered the chooser (`Header::FileChooser`) and answers it with the files it chose (`Cmd::SetFiles`). The person of
    /// another window pressed: it is theirs, and this view says nothing. No press of a person is behind it (a script of the page, a click of the
    /// agent), or it names no input to give files to: it is dismissed, as it always was, and the window says so.
    fn chooser_opened(&self, event: &Event, session: &str, view_id: u64, out: &Arc<Mutex<UnixStream>>) {
        let now = Instant::now();
        let node = event.params.get("backendNodeId").and_then(Value::as_i64);
        let whose = lock(&self.log).whose_chooser(Some(view_id), now);
        if whose == chooser::Whose::Another {
            return;
        }
        if let (chooser::Whose::Person, Some(node)) = (whose, node) {
            lock(&self.log).choosers.offer(view_id, node, session, now);
            let multiple = event.params.get("mode").and_then(Value::as_str) == Some("selectMultiple");
            let _ = tell(out, &Header::FileChooser { node, multiple });
            return;
        }
        let _ = self.cdp.call(Some(session), "Page.handleFileChooser", json!({"action": "cancel"}));
        let _ = tell(out, &Header::Said { ok: false, text: "file chooser was dismissed".to_string() });
    }

    /// The files that a person chose for a chooser that their window was offered, given to the input that the page opened it for. An answer is
    /// taken once from the window that was offered the chooser (`chooser::Choosers::answer`), so a node that nobody was offered, an answer that
    /// comes twice, late or from another window, is refused here, and so is a choice that is not files (`chooser::checked`).
    fn set_files(&self, view: u64, node: i64, paths: &[String], now: Instant) -> Result<(), String> {
        let Some(session) = lock(&self.log).choosers.answer(view, node, now) else {
            return Err("that file chooser is not waiting any more".to_string());
        };
        let files = chooser::checked(paths)?;
        self.cdp
            .call(Some(&session), "DOM.setFileInputFiles", json!({"files": files, "backendNodeId": node}))
            .map(|_| ())
            .map_err(|error| format!("the page did not take the files: {}", cut(&error, 120)))
    }

    /// A frame goes to the window, and the browser is told it is done with it.
    #[allow(clippy::too_many_arguments)]
    fn deliver(&self, out: &Arc<Mutex<UnixStream>>, session: &str, shot: Shot, sent: &mut Sent, size: (u32, u32), now: &Where) -> Result<(), String> {
        sent.seq += 1;
        send_frame(out, &shot.jpeg, now.tab, sent.seq, size, &now.url, &now.title, now.loading)?;
        self.let_go(session, shot.ack);
        Ok(())
    }

    /// The browser is told that a frame is no longer wanted, so that it goes on making them.
    fn let_go(&self, session: &str, ack: Option<i64>) {
        if let Some(ack) = ack {
            let _ = self.cdp.call_within(Some(session), "Page.screencastFrameAck", json!({"sessionId": ack}), Duration::from_secs(3));
        }
    }

    /// The frames that the gate gave up are let go of, the browser being told once for each, and the kept one that was made of another page than the one
    /// on show is among them (`give_up_old`). The window has the picture of the page before, and a page that does not paint again would leave it so,
    /// so the page is photographed in a moment unless it does (`aimed`).
    fn let_go_old(&self, session: &str, gate: &mut Gate<Shot>, on_show: &Where, aimed: &mut Option<(String, Instant, bool)>) {
        let (given_up, of_another_page) = give_up_old(gate, on_show);
        if of_another_page && let Some(aimed) = aimed.as_mut() {
            aimed.1 = Instant::now();
            aimed.2 = true;
        }
        for shot in given_up {
            self.let_go(session, shot.ack);
        }
    }

    /// Frames, tabs and the agent's words, to the window, until it goes or the browser does. What it ended for is the result.
    fn pump(&self, out: &Arc<Mutex<UnixStream>>, woken: &mpsc::Receiver<Wake>, view_id: u64, tab: Option<usize>, first_size: (u32, u32), quality: u8) -> String {
        let mut size = stream::aim_size(first_size);
        if let Some(index) = tab
            && let Err(error) = self.run_from_at(Some(view_id), Cmd::Tab { index }, Instant::now())
        {
            let _ = tell(out, &Header::Said { ok: false, text: error });
        }
        let mut gate: Gate<Shot> = Gate::new(FRAME_GAP);
        // The tab that is looked at, and when it began to be (a page that paints nothing is photographed once, soon).
        let mut aimed: Option<(String, Instant, bool)> = None;
        // The frames of this aim that were kept from the window because the page had not taken its size yet (`Stale`).
        let mut stale = Stale::default();
        let mut resized = false;
        let mut sent = Sent { seq: 0 };
        let mut now_at = Where { tab: 1, url: String::new(), title: String::new(), loading: false };
        let mut told_state: Option<(usize, String, String, bool)> = None;
        let mut told_tabs: Option<Vec<TabInfo>> = None;
        let mut told_agent = u64::MAX;
        let mut told_errors = None;
        let mut looked_at = Instant::now() - LOOK_EVERY;
        let mut look_now = true;
        let mut ended: Option<String> = None;
        let mut dwell = passkey::Dwell::default();

        while ended.is_none() {
            if self.cdp.gone() {
                ended = Some("the browser ended".to_string());
                break;
            }
            // Where the page is looked at: the tab in use, which the agent or the person may change.
            let session = match self.session_in_use() {
                Ok(session) => session,
                Err(error) => {
                    ended = Some(error);
                    break;
                }
            };
            if aimed.as_ref().is_none_or(|(on, ..)| *on != session) || resized {
                let old = aimed.take().map(|(old, ..)| old);
                for (old_session, ack) in drain_session_acks(old.as_deref(), &mut gate) {
                    self.let_go(&old_session, Some(ack));
                }
                if let Some(old) = old {
                    self.unaim(&old);
                }
                if told_state.is_none()
                    && let Some((tabs, at)) = self.look_at_tabs()
                {
                    now_at.tab = at;
                    if let Some(current) = tabs.iter().find(|tab| tab.current) {
                        now_at.title = current.title.clone();
                        now_at.url = current.url.clone();
                    }
                    let _ = tell(out, &Header::Tabs { tabs: tabs.clone() });
                    told_tabs = Some(tabs);
                    let state = (now_at.tab, now_at.url.clone(), now_at.title.clone(), now_at.loading);
                    let _ = tell(out, &Header::State { tab: state.0, url: state.1.clone(), title: state.2.clone(), loading: state.3 });
                    told_state = Some(state);
                }
                resized = false;
                if let Err(error) = self.aim(&session, size, quality) {
                    ended = Some(error);
                    break;
                }
                aimed = Some((session.clone(), Instant::now(), true));
                stale = Stale::default();
                now_at.loading = false;
                looked_at = Instant::now() - LOOK_EVERY;
                look_now = true;
                if let Some((tabs, at)) = self.look_at_tabs() {
                    now_at.tab = at;
                    if let Some(current) = tabs.iter().find(|tab| tab.current) {
                        now_at.title = current.title.clone();
                        now_at.url = current.url.clone();
                    }
                    if told_tabs.as_ref() != Some(&tabs) {
                        if tell(out, &Header::Tabs { tabs: tabs.clone() }).is_err() {
                            ended = Some("the window went away".to_string());
                            break;
                        }
                        told_tabs = Some(tabs);
                    }
                    let state = (now_at.tab, now_at.url.clone(), now_at.title.clone(), now_at.loading);
                    if told_state.as_ref() != Some(&state) {
                        let header = Header::State { tab: state.0, url: state.1.clone(), title: state.2.clone(), loading: state.3 };
                        if tell(out, &header).is_err() {
                            ended = Some("the window went away".to_string());
                            break;
                        }
                        told_state = Some(state);
                    }
                    looked_at = Instant::now();
                    look_now = false;
                }
            }
            let waiting = gate.wait(Instant::now()).map_or(POLL, |wait| wait.clamp(Duration::from_millis(1), POLL));
            let mut news: Vec<Wake> = Vec::new();
            match woken.recv_timeout(waiting) {
                Ok(first) => {
                    news.push(first);
                    news.extend(woken.try_iter().take(256));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => ended = Some("the browser ended".to_string()),
            }
            for wake in news {
                let result = match wake {
                    Wake::Event(event) if event.session.as_deref() == Some(session.as_str()) => match event.method.as_str() {
                        "Page.screencastFrame" => {
                            let ack = event.params.get("sessionId").and_then(Value::as_i64);
                            match event.params.get("data").and_then(Value::as_str).and_then(unbase64) {
                                None => {
                                    self.let_go(&session, ack);
                                    Ok(())
                                }
                                Some(jpeg) => {
                                    // A frame of another shape than the page's window was made before the page took the size it was aimed at:
                                    // the browser's own window, or a part of the page. It is let go of and the window is not shown it, and since
                                    // it is no sign that the page painted, a page that paints no more is photographed all the same (`aimed.2`).
                                    if stale.keeps_from_the_window(stream::jpeg_size(&jpeg), size) {
                                        self.let_go(&session, ack);
                                        Ok(())
                                    } else {
                                        if let Some(aimed) = aimed.as_mut() {
                                            aimed.2 = false;
                                        }
                                        let due = gate.offer(Shot { jpeg, ack, made: now_at.made() }, Instant::now());
                                        for shot in gate.take_given_up() {
                                            self.let_go(&session, shot.ack);
                                        }
                                        match due {
                                            Some(shot) => self.deliver(out, &session, shot, &mut sent, size, &now_at),
                                            None => Ok(()),
                                        }
                                    }
                                }
                            }
                        }
                        "Page.frameStartedLoading" => {
                            now_at.loading = true;
                            look_now = true;
                            Ok(())
                        }
                        "Page.frameStoppedLoading" | "Page.loadEventFired" => {
                            now_at.loading = false;
                            looked_at = Instant::now() - LOOK_EVERY;
                            look_now = true;
                            if let Some(aimed) = aimed.as_mut() {
                                aimed.1 = Instant::now();
                                aimed.2 = true;
                            }
                            Ok(())
                        }
                        "Page.frameNavigated" | "Page.navigatedWithinDocument" => {
                            let top_frame = event.params.get("frame").and_then(|frame| frame.get("parentId")).is_none();
                            if top_frame
                                && let Some(url) = event
                                    .params
                                    .get("frame")
                                    .and_then(|frame| frame.get("url"))
                                    .or_else(|| event.params.get("url"))
                                    .and_then(Value::as_str)
                                && !url.is_empty()
                            {
                                now_at.url = address_of(url);
                            }
                            looked_at = Instant::now() - LOOK_EVERY;
                            look_now = true;
                            if let Some(aimed) = aimed.as_mut() {
                                aimed.1 = Instant::now();
                                aimed.2 = true;
                            }
                            Ok(())
                        }
                        "Page.javascriptDialogOpening" => {
                            let kind = event.params.get("type").and_then(Value::as_str).unwrap_or("alert");
                            let msg = event.params.get("message").and_then(Value::as_str).unwrap_or("");
                            let accept = matches!(kind, "alert" | "beforeunload");
                            let _ = self.cdp.call(Some(&session), "Page.handleJavaScriptDialog", json!({"accept": accept}));
                            let notice = if msg.is_empty() {
                                format!("{kind} dialog was dismissed")
                            } else {
                                format!("{kind}: {}", cut(msg, 120))
                            };
                            let _ = tell(out, &Header::Said { ok: false, text: notice });
                            Ok(())
                        }
                        "Page.fileChooserOpened" => {
                            self.chooser_opened(&event, &session, view_id, out);
                            Ok(())
                        }
                        "Browser.downloadWillBegin" | "Page.downloadWillBegin" => {
                            let _ = tell(out, &Header::Said { ok: false, text: "download was refused".to_string() });
                            Ok(())
                        }
                        _ => Ok(()),
                    },
                    Wake::Event(event) => {
                        match event.method.as_str() {
                            "Page.javascriptDialogOpening" => {
                                let kind = event.params.get("type").and_then(Value::as_str).unwrap_or("alert");
                                let msg = event.params.get("message").and_then(Value::as_str).unwrap_or("");
                                let accept = matches!(kind, "alert" | "beforeunload");
                                if let Some(sess) = event.session.as_deref() {
                                    let _ = self.cdp.call(Some(sess), "Page.handleJavaScriptDialog", json!({"accept": accept}));
                                }
                                let notice = if msg.is_empty() {
                                    format!("{kind} dialog was dismissed")
                                } else {
                                    format!("{kind}: {}", cut(msg, 120))
                                };
                                let _ = tell(out, &Header::Said { ok: false, text: notice });
                            }
                            "Page.fileChooserOpened" => {
                                if let Some(sess) = event.session.as_deref() {
                                    let _ = self.cdp.call(Some(sess), "Page.handleFileChooser", json!({"action": "cancel"}));
                                }
                                let _ = tell(out, &Header::Said { ok: false, text: "file chooser was dismissed".to_string() });
                            }
                            "Browser.downloadWillBegin" | "Page.downloadWillBegin" => {
                                let _ = tell(out, &Header::Said { ok: false, text: "download was refused".to_string() });
                            }
                            method if method.starts_with("Target.") => {
                                look_now = true;
                            }
                            _ => {}
                        }
                        Ok(())
                    }
                    Wake::Ack => {
                        // The frame that waited for this word may be of a page that was navigated away from meanwhile: it is let go of, not sent.
                        self.let_go_old(&session, &mut gate, &now_at, &mut aimed);
                        match gate.ack(Instant::now()) {
                            Some(shot) => self.deliver(out, &session, shot, &mut sent, size, &now_at),
                            None => Ok(()),
                        }
                    }
                    Wake::Resize(width, height) => {
                        let wanted = stream::aim_size((width, height));
                        if wanted != size {
                            size = wanted;
                            resized = true;
                            // What the gate holds was made for the size before this one: it is let go of now, or it would go to the window
                            // under the name of the new size before the page is aimed again.
                            for (old_session, ack) in drain_session_acks(Some(&session), &mut gate) {
                                self.let_go(&old_session, Some(ack));
                            }
                        }
                        Ok(())
                    }
                    Wake::Look => {
                        looked_at = Instant::now() - LOOK_EVERY;
                        look_now = true;
                        if let Some(aimed) = aimed.as_mut() {
                            aimed.1 = Instant::now();
                            aimed.2 = true;
                        }
                        Ok(())
                    }
                    Wake::Stop => Err("the window went away".to_string()),
                    Wake::Gone => Err("the browser ended".to_string()),
                };
                if let Err(error) = result {
                    ended = Some(error);
                    break;
                }
            }
            if ended.is_some() {
                break;
            }
            self.let_go_old(&session, &mut gate, &now_at, &mut aimed);
            if let Some(shot) = gate.tick(Instant::now())
                && let Err(error) = self.deliver(out, &session, shot, &mut sent, size, &now_at)
            {
                ended = Some(error);
                break;
            }
            // A page that paints nothing is photographed once.
            if aimed.as_ref().is_some_and(|(_, at, first)| *first && at.elapsed() > FIRST_WITHIN) {
                if let Some(aimed) = aimed.as_mut() {
                    aimed.2 = false;
                }
                // The photograph is of the page that was on show when it was asked for, whatever the page is by the time the answer comes.
                let made = now_at.made();
                let shot = self.cdp.call_within(
                    Some(&session),
                    "Page.captureScreenshot",
                    json!({"format": "jpeg", "quality": quality}),
                    Duration::from_secs(5),
                );
                if let Some(jpeg) = shot.ok().and_then(|shot| shot.get("data").and_then(Value::as_str).and_then(unbase64))
                    && let Some(shot) = gate.offer(Shot { jpeg, ack: None, made }, Instant::now())
                    && let Err(error) = self.deliver(out, &session, shot, &mut sent, size, &now_at)
                {
                    ended = Some(error);
                    break;
                }
            }
            // The tabs, and where the page is.
            let since = looked_at.elapsed();
            if since >= LOOK_EVERY || (look_now && since >= LOOK_SOON) {
                looked_at = Instant::now();
                look_now = false;
                if let Some((tabs, at)) = self.look_at_tabs() {
                    now_at.tab = at;
                    if let Some(current) = tabs.iter().find(|tab| tab.current) {
                        now_at.title = current.title.clone();
                        now_at.url = current.url.clone();
                    }
                    if told_tabs.as_ref() != Some(&tabs) {
                        if tell(out, &Header::Tabs { tabs: tabs.clone() }).is_err() {
                            ended = Some("the window went away".to_string());
                            break;
                        }
                        told_tabs = Some(tabs);
                    }
                }
                let state = (now_at.tab, now_at.url.clone(), now_at.title.clone(), now_at.loading);
                if told_state.as_ref() != Some(&state) {
                    if told_state.as_ref().is_some_and(|old| old.0 != state.0 || old.1 != state.1) {
                        told_errors = None;
                    }
                    let header = Header::State { tab: state.0, url: state.1.clone(), title: state.2.clone(), loading: state.3 };
                    if tell(out, &header).is_err() {
                        ended = Some("the window went away".to_string());
                        break;
                    }
                    told_state = Some(state);
                }
            }
            // What the agent did.
            let (seen, header) = {
                let now = Instant::now();
                let mut log = lock(&self.log);
                log.expire_lease(now);
                (log.seq, log.header(now))
            };
            if seen != told_agent {
                told_agent = seen;
                if tell(out, &header).is_err() {
                    ended = Some("the window went away".to_string());
                }
            }
            // The error header belongs to the state just sent. A different tab can have the same count.
            let errors_header = {
                let state = lock(&self.state);
                let diagnostics = lock(&self.cdp.diagnostics);
                state.tab.as_ref().filter(|tab| tab.session == session).and_then(|tab| {
                    let page = diagnostics.tabs.get(&tab.target)?;
                    let key = (session.clone(), page.errors_seq);
                    if told_errors.as_ref() == Some(&key) {
                        return None;
                    }
                    // An empty page clears the previous errors even if a personal tab is in front.
                    told_errors = Some(key);
                    Some(page.errors_header())
                })
            };
            if let Some(header) = errors_header {
                if tell(out, &header).is_err() {
                    ended = Some("the window went away".to_string());
                }
            }
            // A page is not read while it loads: it is read when it has stood.
            if !now_at.loading {
                self.watch_for_a_key(&mut dwell, &now_at.url, Instant::now(), &session, out);
            }
        }
        if !self.cdp.gone()
            && let Some((session, ..)) = aimed
        {
            for (old_session, ack) in drain_session_acks(Some(&session), &mut gate) {
                self.let_go(&old_session, Some(ack));
            }
            self.unaim(&session);
        }
        let why = ended.unwrap_or_default();
        if why == "the browser ended" && !self.stopping.load(Ordering::SeqCst) {
            "the browser process exited unexpectedly".to_string()
        } else {
            why
        }
    }
}

/// A frame as the browser made it, what it is told when it is done with it (a photograph that was asked for has nothing to tell), and the page it was
/// made of. The frame may wait in the gate for the window to say it has the one before, and a page is navigated meanwhile: the window is told the
/// address of the page that is on show when the frame goes, so a frame of the page before would be sent under the name of the page after (`give_up_old`).
struct Shot {
    jpeg: Vec<u8>,
    ack: Option<i64>,
    made: Made,
}

/// The page that a frame was made of, as the pump knew it when the frame came (or when the photograph was asked for): the tab, and the address without what
/// follows a `#`, since the browser tells a page's address without it in one place and with it in another and a move within the page is not another page.
/// An address that is not known says nothing against any other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Made {
    tab: usize,
    page: String,
}

impl Made {
    /// Whether a frame made of this is of the page `on_show`.
    fn is_of(&self, on_show: &Made) -> bool {
        self.tab == on_show.tab && (self.page.is_empty() || on_show.page.is_empty() || self.page == on_show.page)
    }
}

/// The frame that the gate keeps for the window is given up when it was made of another page than the one on show: it is not sent, since a frame that goes
/// is stamped with where the page is by then, and one that waited through a navigation (A to B, and back to A) would be taken for the new page's. What
/// comes back is every frame given up and not let go of yet, in the order it was, and whether the kept one was among them for being of another page.
fn give_up_old(gate: &mut Gate<Shot>, on_show: &Where) -> (Vec<Shot>, bool) {
    let page = on_show.made();
    let of_another_page = gate.give_up_if(|shot| !shot.made.is_of(&page));
    (gate.take_given_up(), of_another_page)
}

/// Empties `gate` when the view switches sessions or resizes, returning the `(session, ack)` pairs that must be returned to the
/// session that sent those frames before the new screencast starts.
fn drain_session_acks(old_session: Option<&str>, gate: &mut Gate<Shot>) -> Vec<(String, i64)> {
    let shots = gate.reset();
    match old_session {
        Some(old) => shots
            .into_iter()
            .filter_map(|shot| shot.ack.map(|ack| (old.to_string(), ack)))
            .collect(),
        None => Vec::new(),
    }
}

/// How many frames have gone.
struct Sent {
    seq: u64,
}

/// How many frames of one aim are kept from the window for being of another shape than the page's window (`Stale`), at most.
const STALE_AT_MOST: u8 = 8;

/// The frames that the browser made before a page took the size it was aimed at. The browser is told the size and the screencast in two calls, so the first
/// frames of an aim can be the old surface's, whole or in part (the browser's own window, or the page at the size before this): a window that drew one would
/// show the page letterboxed or cut and map every point of the mouse wrong, and a part of a page that paints nothing more would stay so. They are kept from
/// the window, and the page is photographed at its size instead (`FIRST_WITHIN`). A browser that never makes the shape asked for is not kept from the window
/// for good: after `STALE_AT_MOST` in a row what it sends is taken for its own picture of the page.
#[derive(Default)]
struct Stale {
    in_a_row: u8,
}

impl Stale {
    /// Whether a frame of `pixels` is kept from the window, for a page window of `size`. A frame whose size cannot be read is not.
    fn keeps_from_the_window(&mut self, pixels: Option<(u32, u32)>, size: (u32, u32)) -> bool {
        let Some(pixels) = pixels else { return false };
        if stream::shows_whole(pixels, size) {
            self.in_a_row = 0;
            return false;
        }
        if self.in_a_row >= STALE_AT_MOST {
            return false;
        }
        self.in_a_row += 1;
        true
    }
}

/// Where the page is, as the frames say it.
struct Where {
    tab: usize,
    url: String,
    title: String,
    loading: bool,
}

impl Where {
    /// The page that is on show, for a frame to be taken to be of (`Made`).
    fn made(&self) -> Made {
        let page = self.url.split_once('#').map_or(self.url.as_str(), |(page, _)| page);
        Made { tab: self.tab, page: page.to_string() }
    }
}

/// What wakes the pump of a view.
enum Wake {
    /// The browser said something.
    Event(Event),
    /// The window has the frame.
    Ack,
    Resize(u32, u32),
    /// Something that the person did changes what the tabs are: look at them soon.
    Look,
    /// The window is gone, or says it is.
    Stop,
    /// The browser's CDP stream ended.
    Gone,
}

/// One message, written whole.
fn tell(out: &Arc<Mutex<UnixStream>>, header: &Header) -> std::io::Result<()> {
    write_message(out, header, &[])
}

fn write_message(out: &Arc<Mutex<UnixStream>>, header: &Header, body: &[u8]) -> std::io::Result<()> {
    let bytes = stream::encode(header, body);
    lock(out).write_all(&bytes)
}

#[allow(clippy::too_many_arguments)]
fn send_frame(
    out: &Arc<Mutex<UnixStream>>,
    jpeg: &[u8],
    tab: usize,
    seq: u64,
    size: (u32, u32),
    url: &str,
    title: &str,
    loading: bool,
) -> Result<(), String> {
    let (w, h) = stream::jpeg_size(jpeg).unwrap_or(size);
    let header = Header::Frame { tab, seq, w, h, vw: size.0, vh: size.1, url: url.to_string(), title: title.to_string(), loading };
    write_message(out, &header, jpeg).map_err(|_| "the window went away".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::browser_protocol::stream::Message;
    #[cfg(unix)]
    use crate::browser_protocol::stream::Parser;
    #[cfg(unix)]
    use std::collections::HashMap;

    #[test]
    fn what_the_agent_did_is_told_in_words_with_where_and_never_with_what_was_typed() {
        let names = vec!["Email".to_string(), "Sign in".to_string(), String::new()];
        let said = |cmd: Cmd| words(&cmd, &names);
        assert_eq!(said(Cmd::Click { target: 2, double: false }).as_deref(), Some("clicked [2] Sign in"));
        assert_eq!(said(Cmd::Click { target: 2, double: true }).as_deref(), Some("double-clicked [2] Sign in"));
        assert_eq!(said(Cmd::Type { target: 1, text: "hunter2".into(), enter: false, append: false }).as_deref(), Some("typed into [1] Email"));
        assert_eq!(
            said(Cmd::Type { target: 1, text: "hunter2".into(), enter: true, append: false }).as_deref(),
            Some("typed into [1] Email and pressed Enter")
        );
        assert_eq!(said(Cmd::Click { target: 9, double: false }).as_deref(), Some("clicked [9]"), "a number that has no name");
        assert_eq!(said(Cmd::Click { target: 3, double: false }).as_deref(), Some("clicked [3]"), "an empty name");
        assert_eq!(said(Cmd::Open { url: "https://example.com/a/".into() }).as_deref(), Some("opened example.com/a"));
        assert_eq!(said(Cmd::Press { key: "Enter".into() }).as_deref(), Some("pressed Enter"));
        assert_eq!(said(Cmd::Press { key: "p".into() }).as_deref(), Some("pressed a key"), "a letter might be a password");
        assert_eq!(said(Cmd::Press { key: "Control+a".into() }).as_deref(), Some("pressed a key"));
        assert_eq!(said(Cmd::Snapshot { max: 10 }).as_deref(), Some("read the page"));
        assert_eq!(said(Cmd::Scroll { to: "down".into() }).as_deref(), Some("scrolled down"));
        for cmd in [Cmd::Ping, Cmd::Status, Cmd::Tabs, Cmd::ViewStop, Cmd::InputText { text: "secret".into() }] {
            assert_eq!(said(cmd), None);
        }
        let all: Vec<String> = [Cmd::Type { target: 1, text: "hunter2".into(), enter: false, append: false }, Cmd::Eval { js: "password".into() }]
            .into_iter()
            .filter_map(|cmd| words(&cmd, &names))
            .collect();
        assert!(all.iter().all(|line| !line.contains("hunter2") && !line.contains("password")), "{all:?}");
    }

    #[test]
    fn the_names_of_what_was_numbered_come_out_of_the_lines_of_the_look() {
        let text = "page \"Shop\" https://example.com/\n  heading1 \"Welcome\"\n  [1] textbox \"Your name\" = \"Ada\"\n  [2] link \"Second page\" \u{2192} https://x/\n  [3] button\n  [5] checkbox \"I agree\" [unchecked]\n  [1] First footnote in prose\n  [9999999999] huge number in prose\n";
        let names = names_of(text);
        assert_eq!(names, vec!["Your name", "Second page", "button", "", "I agree"]);
        assert!(names_of("").is_empty());
        assert!(names_of("[x] a\n[0] b\n[9999999999] c\n").is_empty());
    }

    #[test]
    fn the_last_three_actions_are_kept_with_how_long_ago_and_a_click_leaves_a_ring() {
        let mut log = AgentLog::default();
        let began = Instant::now();
        log.begin();
        let Header::Agent { busy, lines, ring, .. } = log.header(began) else { panic!("an agent header") };
        assert!(busy && lines.is_empty() && ring.is_none());
        for (at, what) in ["one", "two", "three", "four"].iter().enumerate() {
            log.end(Some((*what).to_string()), began + Duration::from_secs(at as u64));
            log.begin();
        }
        log.clicked(120.0, 80.0);
        log.clicked(130.0, 90.0);
        let Header::Agent { busy, lines, ring, .. } = log.header(began + Duration::from_secs(10)) else { panic!("an agent header") };
        assert!(busy, "one begun and not ended");
        assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), vec!["two", "three", "four"]);
        assert_eq!(lines[2].age_ms, 7000);
        assert_eq!(ring, Some(Ring { x: 130.0, y: 90.0, n: 2 }));
        let before = log.seq;
        log.end(None, began);
        assert!(log.seq > before && matches!(log.header(began), Header::Agent { busy: false, .. }));
    }

    // ---- a browser that shows one page, for the stream

    /// A tiny baseline JPEG header with a frame of 160 by 100, enough for the size to be read; the page's engine is the test.
    #[cfg(unix)]
    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&[0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xFF, 0xD9]);
        bytes
    }

    #[cfg(unix)]
    fn base64(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
            out.push(TABLE[(n >> 18) as usize & 63] as char);
            out.push(TABLE[(n >> 12) as usize & 63] as char);
            out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
            out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
        }
        out
    }

    /// What the pretend page was asked: every call, in order.
    #[cfg(unix)]
    type Calls = Arc<Mutex<Vec<Value>>>;

    /// A browser with one tab that paints a frame when a screencast is started and another each time one is acknowledged.
    #[cfg(unix)]
    fn pretend_page(calls: Calls) -> Arc<Cdp> {
        let frames = Arc::new(Mutex::new(HashMap::<String, i64>::new()));
        let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
            lock(&calls).push(asked.clone());
            let id = asked["id"].clone();
            let session = asked["sessionId"].clone();
            let frame = |n: i64| {
                json!({"method": "Page.screencastFrame", "sessionId": session,
                       "params": {"data": base64(&jpeg(160, 100)), "sessionId": n, "metadata": {"deviceWidth": 640, "deviceHeight": 400}}})
            };
            match asked["method"].as_str() {
                Some("Target.getTargets") => vec![json!({"id": id, "result": {"targetInfos": [
                    {"targetId": "T1", "type": "page", "title": "Pretend page", "url": "https://example.com/"}]}})],
                Some("Target.attachToTarget") => vec![json!({"id": id, "result": {"sessionId": "S1"}})],
                Some("Runtime.evaluate") => vec![json!({"id": id, "result": {"result": {"type": "string", "value": "chosen words"}}})],
                Some("Page.startScreencast") => {
                    lock(&frames).insert("S1".into(), 1);
                    vec![json!({"id": id, "result": {}}), frame(1)]
                }
                Some("Page.screencastFrameAck") => {
                    let next = {
                        let mut frames = lock(&frames);
                        let next = frames.get("S1").copied().unwrap_or(1) + 1;
                        frames.insert("S1".into(), next);
                        next
                    };
                    // The page changes after each frame, until there have been five.
                    if next <= 5 { vec![json!({"id": id, "result": {}}), frame(next)] } else { vec![json!({"id": id, "result": {}})] }
                }
                _ => vec![json!({"id": id, "result": {}})],
            }
        });
        cdp
    }

    #[cfg(unix)]
    fn host_of(cdp: Arc<Cdp>) -> Arc<Host> {
        Arc::new(Host {
            cdp,
            state: Mutex::new(State { tab: None, refs: Vec::new(), names: Vec::new(), seen: Vec::new(), notes: Vec::new() }),
            order: Mutex::new(Vec::new()),
            profile: "test".to_string(),
            pid: 0,
            headed: false,
            product: "Pretend/1".to_string(),
            turn: Mutex::new(()),
            log: Mutex::new(AgentLog::default()),
            watching: AtomicUsize::new(0),
            working: AtomicUsize::new(0),
            stopping: std::sync::atomic::AtomicBool::new(false),
            used: Mutex::new(Instant::now()),
        })
    }

    /// The window's end of a view, read the way a window reads it.
    #[cfg(unix)]
    struct Window {
        link: stream::Link,
        messages: mpsc::Receiver<Message>,
    }

    #[cfg(unix)]
    fn open(host: &Arc<Host>, size: (u32, u32)) -> (Window, std::thread::JoinHandle<()>) {
        let (ours, theirs) = UnixStream::pair().expect("a pair");
        let (read_side, write_side) = (ours.try_clone().expect("clone"), ours);
        let served = {
            let host = host.clone();
            std::thread::spawn(move || host.view(theirs, None, size, 70))
        };
        let (tx, messages) = mpsc::channel();
        std::thread::spawn(move || {
            stream::read_messages(read_side, |message| tx.send(message).is_ok());
        });
        (Window { link: stream::Link::new(write_side), messages }, served)
    }

    #[cfg(unix)]
    fn next_frame(window: &Window) -> (u64, u32, u32, u32, u32) {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while Instant::now() < until {
            if let Ok(Message { header: Header::Frame { seq, w, h, vw, vh, .. }, body }) = window.messages.recv_timeout(Duration::from_millis(200)) {
                assert!(!body.is_empty(), "a frame has its picture");
                return (seq, w, h, vw, vh);
            }
        }
        panic!("no frame came");
    }

    #[cfg(unix)]
    fn calls_of(calls: &Calls, method: &str) -> Vec<Value> {
        lock(calls).iter().filter(|call| call["method"] == method).cloned().collect()
    }

    #[cfg(unix)]
    fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while Instant::now() < until {
            if ready() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{what}");
    }

    #[cfg(unix)]
    #[test]
    fn a_window_that_looks_is_sent_frames_one_after_the_other_as_it_says_it_has_them_and_nothing_runs_after_it_goes() {
        let calls: Calls = Arc::default();
        let host = host_of(pretend_page(calls.clone()));
        let (window, served) = open(&host, (640, 400));
        // The page's window is made the size asked for, and the screencast starts at that size and as a JPEG.
        let (seq, w, h, vw, vh) = next_frame(&window);
        assert_eq!((seq, w, h, vw, vh), (1, 160, 100, 640, 400));
        let started = calls_of(&calls, "Page.startScreencast");
        assert_eq!(started.len(), 1);
        assert_eq!(started[0]["params"]["format"], "jpeg");
        assert_eq!(started[0]["params"]["maxWidth"], 1280);
        let override_ = calls_of(&calls, "Emulation.setDeviceMetricsOverride");
        assert_eq!(override_[0]["params"]["deviceScaleFactor"], 2);
        assert_eq!((override_[0]["params"]["width"].as_i64(), override_[0]["params"]["height"].as_i64()), (Some(640), Some(400)));
        // The browser is told it is done with the first frame once the frame is sent, and not before the next is wanted.
        wait_for("the first frame was let go of", || calls_of(&calls, "Page.screencastFrameAck").len() == 1);
        // No second frame comes while the first is not acknowledged: the page has one waiting.
        assert!(window.messages.recv_timeout(Duration::from_millis(300)).map_or(true, |message| !matches!(message.header, Header::Frame { .. })));
        window.link.send(&Cmd::ViewFrameAck { seq: 1 }).expect("sent");
        let (seq, ..) = next_frame(&window);
        assert_eq!(seq, 2);
        // It goes on while it is answered, and no faster than thirty a second.
        let began = Instant::now();
        for want in 3..=5 {
            window.link.send(&Cmd::ViewFrameAck { seq: want - 1 }).expect("sent");
            assert_eq!(next_frame(&window).0, want);
        }
        assert!(began.elapsed() >= Duration::from_millis(2 * 30), "{:?}", began.elapsed());
        // The window goes: the screencast stops, the page has its size back, and the view is over.
        window.link.close();
        served.join().expect("the view ended with the window");
        assert_eq!(calls_of(&calls, "Page.stopScreencast").len(), 1);
        assert_eq!(calls_of(&calls, "Emulation.clearDeviceMetricsOverride").len(), 1);
        assert_eq!(host.watching.load(Ordering::SeqCst), 0);
    }

    #[cfg(unix)]
    #[test]
    fn the_mouse_the_keys_and_an_address_of_the_person_reach_the_page_as_they_were_told() {
        let calls: Calls = Arc::default();
        let host = host_of(pretend_page(calls.clone()));
        let (window, served) = open(&host, (800, 500));
        next_frame(&window);
        let mouse = |kind: &str, x: f64, y: f64, buttons: i64, clicks: i64| Cmd::InputMouse {
            kind: kind.to_string(),
            x,
            y,
            button: if buttons == 0 { "none" } else { "left" }.to_string(),
            buttons,
            clicks,
            modifiers: 0,
        };
        for cmd in [
            mouse("moved", 100.5, 40.25, 0, 0),
            mouse("pressed", 100.5, 40.25, 1, 1),
            mouse("released", 100.5, 40.25, 0, 1),
            Cmd::InputWheel { x: 10.0, y: 20.0, dx: 0.0, dy: 120.0, modifiers: 0 },
            Cmd::InputText { text: "привет".to_string() },
            Cmd::InputKey {
                kind: "rawKeyDown".to_string(),
                key: "a".to_string(),
                code: "KeyA".to_string(),
                vk: 65,
                text: None,
                modifiers: 4,
                commands: vec!["selectAll".to_string(), "not a command!".to_string()],
                repeat: false,
            },
            Cmd::Navigate { url: "example.org".to_string() },
        ] {
            window.link.send(&cmd).expect("sent");
        }
        wait_for("everything arrived", || calls_of(&calls, "Page.navigate").len() == 1);
        let mice = calls_of(&calls, "Input.dispatchMouseEvent");
        let kinds: Vec<&str> = mice.iter().map(|call| call["params"]["type"].as_str().unwrap_or("")).collect();
        assert_eq!(kinds, vec!["mouseMoved", "mousePressed", "mouseReleased", "mouseWheel"], "in the order they were made");
        assert_eq!((mice[1]["params"]["x"].as_f64(), mice[1]["params"]["y"].as_f64()), (Some(100.5), Some(40.25)));
        assert_eq!((mice[1]["params"]["button"].as_str(), mice[1]["params"]["buttons"].as_i64(), mice[1]["params"]["clickCount"].as_i64()), (Some("left"), Some(1), Some(1)));
        assert_eq!(mice[3]["params"]["deltaY"].as_f64(), Some(120.0));
        assert_eq!(calls_of(&calls, "Input.insertText")[0]["params"]["text"], "привет");
        let keys = calls_of(&calls, "Input.dispatchKeyEvent");
        assert_eq!(keys[0]["params"]["commands"], json!(["selectAll"]), "only what is a command's name is passed on");
        assert_eq!(keys[0]["params"]["modifiers"], 4);
        assert_eq!(calls_of(&calls, "Page.navigate")[0]["params"]["url"], "https://example.org");
        // What would not be opened from the panel is not sent, and the person is told why.
        window.link.send(&Cmd::Navigate { url: "file:///etc/passwd".to_string() }).expect("sent");
        let said = loop {
            match window.messages.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).expect("an answer").header {
                Header::Said { ok: false, text } => break text,
                _ => continue,
            }
        };
        assert!(said.contains("Files of this computer"), "{said}");
        assert_eq!(calls_of(&calls, "Page.navigate").len(), 1);
        // A mouse event that is not one, a key that is not one: refused, and the person is told.
        window.link.send(&mouse("dragged", 1.0, 1.0, 0, 0)).expect("sent");
        let said = loop {
            match window.messages.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).expect("an answer").header {
                Header::Said { ok: false, text } => break text,
                _ => continue,
            }
        };
        assert!(said.contains("no such mouse event"), "{said}");
        window.link.close();
        served.join().expect("over");
    }

    #[cfg(unix)]
    #[test]
    fn what_the_agent_does_while_a_window_looks_is_told_to_it_with_the_ring_where_it_clicked() {
        let calls: Calls = Arc::default();
        let host = host_of(pretend_page(calls.clone()));
        let (window, served) = open(&host, (640, 400));
        next_frame(&window);
        // A command of the agent that is going on, and then done.
        lock(&host.log).begin();
        let agent = |window: &Window, want_busy: bool| {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
            while Instant::now() < until {
                if let Ok(Message { header: Header::Agent { busy, lines, ring, .. }, .. }) = window.messages.recv_timeout(Duration::from_millis(100))
                    && busy == want_busy
                {
                    return (lines, ring);
                }
            }
            panic!("no word of the agent with busy={want_busy}");
        };
        let (lines, ring) = agent(&window, true);
        assert!(lines.is_empty() && ring.is_none());
        lock(&host.log).clicked(200.0, 150.0);
        lock(&host.log).end(Some("clicked [3] Sign in".to_string()), Instant::now());
        let (lines, ring) = agent(&window, false);
        assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), vec!["clicked [3] Sign in"]);
        assert_eq!(ring, Some(Ring { x: 200.0, y: 150.0, n: 1 }));
        window.link.close();
        served.join().expect("over");
    }

    #[cfg(unix)]
    #[test]
    fn the_tabs_and_where_the_page_is_are_told_and_a_selection_can_be_asked_for() {
        let calls: Calls = Arc::default();
        let host = host_of(pretend_page(calls.clone()));
        let (window, served) = open(&host, (640, 400));
        let mut tabs = None;
        let mut state = None;
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while Instant::now() < until && (tabs.is_none() || state.is_none()) {
            match window.messages.recv_timeout(Duration::from_millis(100)).map(|message| message.header) {
                Ok(Header::Tabs { tabs: told }) => tabs = Some(told),
                Ok(Header::State { tab, url, title, loading }) => state = Some((tab, url, title, loading)),
                _ => {}
            }
        }
        let tabs = tabs.expect("the tabs");
        assert_eq!(tabs.len(), 1);
        assert_eq!((tabs[0].n, tabs[0].title.as_str(), tabs[0].current), (1, "Pretend page", true));
        assert_eq!(state, Some((1, "https://example.com/".to_string(), "Pretend page".to_string(), false)));
        window.link.send(&Cmd::InputCopy { cut: false }).expect("sent");
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        let mut copied = None;
        while Instant::now() < until && copied.is_none() {
            if let Ok(Message { header: Header::Copied { text }, .. }) = window.messages.recv_timeout(Duration::from_millis(100)) {
                copied = Some(text);
            }
        }
        assert_eq!(copied.as_deref(), Some("chosen words"));
        window.link.close();
        served.join().expect("over");
    }

    #[cfg(unix)]
    #[test]
    fn a_view_is_over_when_the_stream_is_closed_even_by_a_window_that_said_nothing() {
        let calls: Calls = Arc::default();
        let host = host_of(pretend_page(calls));
        let (ours, theirs) = UnixStream::pair().expect("a pair");
        let served = {
            let host = host.clone();
            std::thread::spawn(move || host.view(theirs, None, (640, 400), 70))
        };
        // The window reads, and says nothing: the view goes when the window's end is closed.
        let mut reading = ours.try_clone().expect("clone");
        reading.set_read_timeout(Some(Duration::from_secs(5))).expect("timeout");
        let mut parser = Parser::default();
        let mut buffer = [0_u8; 4096];
        let mut got_frame = false;
        while !got_frame {
            let n = reading.read(&mut buffer).expect("read");
            got_frame = parser.feed(&buffer[..n]).expect("parsed").iter().any(|message| matches!(message.header, Header::Frame { .. }));
        }
        drop(reading);
        let _ = ours.shutdown(std::net::Shutdown::Both);
        drop(ours);
        served.join().expect("the view ended with the stream");
        assert_eq!(host.cdp.listener_count(), 0, "the closed view's listener and forwarder are gone without waiting for another event");
    }

    #[test]
    fn screencast_frames_in_the_gate_are_acknowledged_to_the_old_session() {
        let now = Instant::now();
        let mut gate = Gate::new(FRAME_GAP);
        // Frame 1 goes out immediately (in flight); frame 2 is held; frame 3 replaces frame 2 (so 2 is given up and 3 is held).
        assert!(gate.offer(Shot { jpeg: vec![1], ack: Some(10), made: Made::default() }, now).is_some());
        assert!(gate.offer(Shot { jpeg: vec![2], ack: Some(20), made: Made::default() }, now).is_none());
        assert!(gate.offer(Shot { jpeg: vec![3], ack: Some(30), made: Made::default() }, now).is_none());

        let acks = drain_session_acks(Some("S-old"), &mut gate);
        assert_eq!(acks, vec![("S-old".to_string(), 20), ("S-old".to_string(), 30)]);
        assert!(gate.ack(now + FRAME_GAP).is_none(), "nothing from the old session remains held in the reset gate");
    }

    #[cfg(unix)]
    #[test]
    fn input_and_navigation_sent_right_after_a_tab_switch_reach_the_new_tab() {
        let calls: Calls = Arc::default();
        let recorded = calls.clone();
        let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
            lock(&recorded).push(asked.clone());
            let id = asked["id"].clone();
            let session = asked["sessionId"].clone();
            match asked["method"].as_str() {
                Some("Target.getTargets") => vec![json!({"id": id, "result": {"targetInfos": [
                    {"targetId": "T1", "type": "page", "title": "First", "url": "https://one.example/"},
                    {"targetId": "T2", "type": "page", "title": "Second", "url": "https://two.example/"}
                ]}})],
                Some("Target.attachToTarget") => {
                    let target = asked["params"]["targetId"].as_str().unwrap_or("T1");
                    if target == "T2" {
                        std::thread::sleep(Duration::from_millis(40));
                        vec![json!({"id": id, "result": {"sessionId": "S2"}})]
                    } else {
                        vec![json!({"id": id, "result": {"sessionId": "S1"}})]
                    }
                }
                Some("Page.startScreencast") => vec![
                    json!({"id": id, "result": {}}),
                    json!({"method": "Page.screencastFrame", "sessionId": session,
                           "params": {"data": base64(&jpeg(160, 100)), "sessionId": 1, "metadata": {"deviceWidth": 640, "deviceHeight": 400}}}),
                ],
                _ => vec![json!({"id": id, "result": {}})],
            }
        });
        let host = host_of(cdp);
        let (window, served) = open(&host, (640, 400));
        let _ = next_frame(&window);

        // Switch to tab 2 and immediately navigate and click without waiting for the tab switch to finish first.
        window.link.send(&Cmd::Tab { index: 2 }).expect("tab");
        window.link.send(&Cmd::Navigate { url: "https://two.example/next".into() }).expect("navigate");
        window
            .link
            .send(&Cmd::InputMouse { kind: "pressed".into(), x: 10.0, y: 20.0, button: "left".into(), buttons: 1, clicks: 1, modifiers: 0 })
            .expect("mouse");

        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        while Instant::now() < until {
            let asked = lock(&calls);
            if asked.iter().any(|call| call["method"] == "Input.dispatchMouseEvent") {
                break;
            }
            drop(asked);
            std::thread::sleep(Duration::from_millis(10));
        }
        window.link.close();
        served.join().expect("over");

        let asked = lock(&calls);
        let nav = asked.iter().find(|call| call["method"] == "Page.navigate").expect("navigate call");
        let mouse = asked.iter().find(|call| call["method"] == "Input.dispatchMouseEvent").expect("mouse call");
        assert_eq!(nav["sessionId"], "S2", "navigation after Tab(2) must go to tab 2's session");
        assert_eq!(mouse["sessionId"], "S2", "click after Tab(2) must go to tab 2's session");
    }

    #[test]
    fn inspected_element_summary_formats_selector_bounds_styles_and_bounds_html_to_1200_chars() {
        let long_html = format!("<div id=\"hero\" class=\"card primary\">{}</div>", "x".repeat(1500));
        let raw = json!({
            "found": true,
            "tag": "div",
            "id": "hero",
            "classes": ["card", "primary"],
            "selector": "main > section.top > div#hero",
            "rect": { "x": 24, "y": 96, "width": 480, "height": 120 },
            "styles": { "display": "flex", "color": "rgb(255, 255, 255)", "fontSize": "16px" },
            "html": long_html,
        });
        let summary = format_inspected_element(&raw, 100.0, 140.0, "https://example.com/app").expect("formatted");
        assert!(summary.contains("Inspected element at (100, 140) on https://example.com/app:"));
        assert!(summary.contains("Element: <div id=\"hero\" class=\"card primary\">"));
        assert!(summary.contains("Selector: main > section.top > div#hero"));
        assert!(summary.contains("Bounds: (24, 96) 480x120px"));
        assert!(summary.contains("display: flex"));
        let html_part = summary.split("HTML:\n").nth(1).expect("html section");
        assert!(html_part.chars().count() <= MAX_INSPECT_HTML, "html length was {}", html_part.chars().count());
        assert!(html_part.ends_with('\u{2026}'));

        let missing = json!({ "found": false });
        assert!(format_inspected_element(&missing, 10.0, 20.0, "https://example.com").is_err());

        let js = inspect_js(120.5, 84.25);
        assert!(js.contains("contentDocument") && js.contains("shadowRoot"), "inspect_js must descend into same-origin iframes and shadow roots");
        assert!(js.contains("r.left + ox") && js.contains("r.top + oy"), "inspect_js must offset iframe element bounds to the top-level viewport");
    }

    fn cdp_event(session: &str, method: &str, params: Value) -> Event {
        Event { session: Some(session.into()), method: method.into(), params }
    }

    #[test]
    fn the_protocol_records_a_failure_once_without_queuing_request_data_for_views() {
        let diagnostics = Mutex::new(Diagnostics::default());
        lock(&diagnostics).attach("T", "S");
        let waiting = Waiting::default();
        let listeners = Listeners::default();
        let (tx, rx) = mpsc::channel();
        lock(&listeners).push((1, tx));
        for (method, params) in [
            ("Network.requestWillBeSent", json!({"request":{"url":"https://site.invalid/a?private","postData":"private"}})),
            ("Network.requestWillBeSentExtraInfo", json!({"headers":{"Cookie":"private"}})),
            ("Network.loadingFailed", json!({"errorText":"private"})),
        ] {
            let mut params = params;
            params["requestId"] = json!("r");
            route(json!({"sessionId":"S","method":method,"params":params}), &waiting, &listeners, &diagnostics);
        }
        assert!(rx.try_recv().is_err());
        assert_eq!(lock(&diagnostics).tabs["T"].errors(), ["Request failed: https://site.invalid/a"]);
    }

    #[test]
    fn request_errors_keep_only_the_public_address_and_report_each_request_once() {
        let url = format!("https://user:{}@example.com:8443/path?q=private#more", "private".repeat(900));
        let clean = "https://example.com:8443/path";
        assert_eq!(diagnostic_url(&url).as_deref(), Some(clean));
        assert_eq!(diagnostic_url("data:text/plain,private"), None);
        let mut page = PageErrors::default();
        for id in ["one", "two"] {
            page.observe(&cdp_event("s", "Network.requestWillBeSent", json!({
                "requestId":id, "request":{"url":url,"headers":{"Cookie":"private"},"postData":"private"}
            })));
            assert_eq!(page.pending.back().unwrap().1, clean);
        }
        let status = cdp_event("s", "Network.responseReceived", json!({
            "requestId":"one","response":{"status":403,"url":url,"headers":{"x":"private"},"body":"private"}
        }));
        page.observe(&status);
        page.observe(&status);
        page.observe(&cdp_event("s", "Log.entryAdded", json!({
            "entry":{"level":"error","source":"network","networkRequestId":"one","text":"private","url":url}
        })));
        for id in ["one", "two", "two"] {
            page.observe(&cdp_event("s", "Network.loadingFailed", json!({"requestId":id,"errorText":"private"})));
        }
        assert_eq!(page.errors(), [format!("HTTP 403 {clean}"), format!("Request failed: {clean}")]);
    }

    #[test]
    fn a_tab_keeps_its_own_errors_until_the_next_main_navigation_and_ignores_late_replies() {
        let mut log = Diagnostics::default();
        assert!(log.attach("T1", "S1"));
        assert!(log.attach("T2", "S2"));
        assert!(!log.attach("T1", "another"));
        let start = |session| cdp_event(session, "Network.requestWillBeSent", json!({
            "requestId":"r","request":{"url":"https://example.com/api"}
        }));
        let failed = |session| cdp_event(session, "Network.loadingFailed", json!({"requestId":"r"}));
        log.observe(&start("S1"));
        log.observe(&start("S2"));
        log.observe(&failed("S2"));
        log.observe(&cdp_event("S2", "Page.frameNavigated", json!({"frame":{"id":"child","parentId":"T2"}})));
        assert!(log.tabs["T1"].errors.is_empty());
        assert_eq!(log.tabs["T2"].errors.len(), 1);
        log.observe(&cdp_event("S1", "Network.requestWillBeSent", json!({
            "type":"Document","requestId":"doc","frameId":"T1","loaderId":"L","request":{"url":"https://example.com/next"}
        })));
        log.observe(&cdp_event("S1", "Network.responseReceived", json!({"requestId":"doc","response":{"status":500}})));
        log.observe(&cdp_event("S1", "Page.frameNavigated", json!({"frame":{"id":"T1","loaderId":"L"}})));
        log.observe(&failed("S1"));
        assert_eq!(log.tabs["T1"].errors(), ["HTTP 500 https://example.com/next"]);
        log.observe(&cdp_event("S1", "Page.navigatedWithinDocument", json!({"frameId":"T1"})));
        assert!(log.tabs["T1"].errors.is_empty());
        assert_eq!(log.tabs["T2"].errors.len(), 1);
        log.observe(&cdp_event("S2", "Target.targetDestroyed", json!({"targetId":"T2"})));
        assert!(!log.tabs.contains_key("T2"));
    }

    #[test]
    fn pending_requests_are_bounded_and_successful_or_cancelled_requests_leave_no_error() {
        let mut page = PageErrors::default();
        for n in 0..=MAX_PENDING {
            page.observe(&cdp_event("s", "Network.requestWillBeSent", json!({
                "requestId":n.to_string(),"request":{"url":"https://example.com/api"}
            })));
        }
        assert_eq!(page.pending.len(), MAX_PENDING);
        page.observe(&cdp_event("s", "Network.loadingFailed", json!({"requestId":"0"})));
        page.observe(&cdp_event("s", "Network.loadingFailed", json!({"requestId":"1","canceled":true})));
        page.observe(&cdp_event("s", "Network.responseReceived", json!({"requestId":"2","response":{"status":200}})));
        page.observe(&cdp_event("s", "Network.loadingFinished", json!({"requestId":"2"})));
        assert_eq!(page.pending.len(), MAX_PENDING - 2);
        assert!(page.errors.is_empty());
    }

    #[test]
    fn console_errors_and_exceptions_are_parsed_and_bounded_to_twenty() {
        let exc = Event {
            method: "Runtime.exceptionThrown".into(),
            session: Some("S1".into()),
            params: json!({
                "exceptionDetails": {
                    "text": "Uncaught",
                    "url": "https://example.com/main.js",
                    "lineNumber": 41,
                    "columnNumber": 12,
                    "exception": {
                        "description": "TypeError: Cannot read properties of null (reading 'click')\n    at HTMLButtonElement.<anonymous> (https://example.com/main.js:42:13)"
                    }
                }
            }),
        };
        let parsed_exc = parse_console_error(&exc).expect("exception parsed");
        assert_eq!(
            parsed_exc,
            "TypeError: Cannot read properties of null (reading 'click') (https://example.com/main.js:42:13)"
        );

        let log_err = Event {
            method: "Log.entryAdded".into(),
            session: Some("S1".into()),
            params: json!({
                "entry": {
                    "level": "error",
                    "text": "Failed to load resource: the server responded with a status of 500",
                    "url": "https://example.com/api/items",
                    "lineNumber": 1
                }
            }),
        };
        let parsed_log = parse_console_error(&log_err).expect("log error parsed");
        assert!(parsed_log.contains("Failed to load resource"));
        assert!(parsed_log.contains("https://example.com/api/items:1"));

        let log_warn = Event {
            method: "Log.entryAdded".into(),
            session: Some("S1".into()),
            params: json!({
                "entry": {
                    "level": "warning",
                    "text": "Deprecated feature"
                }
            }),
        };
        assert_eq!(parse_console_error(&log_warn), None);

        let mut log = PageErrors::default();
        for idx in 1..=25 {
            log.record_error(format!("Error #{idx}"));
        }
        let kept = log.errors();
        assert_eq!(kept.len(), MAX_ERRORS);
        assert_eq!(kept.first().map(String::as_str), Some("Error #6"));
        assert_eq!(kept.last().map(String::as_str), Some("Error #25"));
    }

    #[cfg(unix)]
    #[test]
    fn inspect_at_and_console_errors_flow_over_the_view_stream() {
        let calls: Calls = Arc::default();
        let recorded = calls.clone();
        let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
            lock(&recorded).push(asked.clone());
            let id = asked["id"].clone();
            let session = asked["sessionId"].clone();
            match asked["method"].as_str() {
                Some("Target.getTargets") => vec![json!({"id": id, "result": {"targetInfos": [
                    {"targetId": "T1", "type": "page", "title": "Inspect page", "url": "https://example.com/inspect"}]}})],
                Some("Target.attachToTarget") => vec![json!({"id": id, "result": {"sessionId": "S1"}})],
                Some("Page.startScreencast") => vec![
                    json!({"id": id, "result": {}}),
                    json!({"method": "Page.screencastFrame", "sessionId": session,
                           "params": {"data": base64(&jpeg(160, 100)), "sessionId": 1, "metadata": {"deviceWidth": 640, "deviceHeight": 400}}}),
                    json!({"method": "Log.entryAdded", "sessionId": session,
                           "params": {"entry": {"level": "error", "text": "Boom in module", "url": "https://example.com/app.js", "lineNumber": 9}}}),
                ],
                Some("Runtime.evaluate") => vec![json!({
                    "id": id,
                    "result": {
                        "result": {
                            "type": "object",
                            "value": {
                                "found": true,
                                "tag": "button",
                                "id": "submit-btn",
                                "classes": ["btn", "cta"],
                                "selector": "form > button#submit-btn",
                                "rect": { "x": 40, "y": 80, "width": 120, "height": 36 },
                                "styles": { "display": "inline-flex" },
                                "html": "<button id=\"submit-btn\" class=\"btn cta\">Submit</button>"
                            }
                        }
                    }
                })],
                _ => vec![json!({"id": id, "result": {}})],
            }
        });
        let host = host_of(cdp);
        let (window, served) = open(&host, (640, 400));
        let _ = next_frame(&window);

        window.link.send(&Cmd::InspectAt { x: 55.0, y: 90.0 }).expect("send inspect");

        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        let mut got_inspected = None;
        let mut got_errors = None;
        while Instant::now() < until && (got_inspected.is_none() || got_errors.is_none()) {
            match window.messages.recv_timeout(Duration::from_millis(100)).map(|m| m.header) {
                Ok(Header::Inspected { summary, name, url, .. }) => got_inspected = Some((summary, name, url)),
                // The initial state can now clear the last page's errors before this page reports its own.
                Ok(Header::Errors { errors }) if !errors.is_empty() => got_errors = Some(errors),
                _ => {}
            }
        }
        let (summary, name, url) = got_inspected.expect("inspected summary arrived");
        assert_eq!(name, "button#submit-btn", "the parts of the pick come beside its words");
        assert_eq!(url, "https://example.com/inspect");
        assert!(summary.contains("Element: <button id=\"submit-btn\" class=\"btn cta\">"), "{summary}");
        assert!(summary.contains("Selector: form > button#submit-btn"), "{summary}");
        assert!(summary.contains("Bounds: (40, 80) 120x36px"), "{summary}");

        let hover_box = parse_inspect_box(
            &json!({
                "found": true,
                "tag": "button",
                "id": "submit-btn",
                "classes": ["btn", "cta"],
                "selector": "form > button#submit-btn",
                "rect": {"x": 40, "y": 80, "width": 120, "height": 36}
            }),
            55.0,
            90.0,
        )
        .expect("hover box parsed");
        assert_eq!(hover_box.tag, "button");
        assert_eq!(hover_box.selector, "form > button#submit-btn");
        assert_eq!((hover_box.x, hover_box.y, hover_box.width, hover_box.height), (40.0, 80.0, 120.0, 36.0));
        let panel_box = stream::rect_to_panel(&hover_box, (640.0, 400.0), (640, 400)).expect("mapped to panel");
        assert_eq!(panel_box, (40.0, 80.0, 120.0, 36.0));

        let errors = got_errors.expect("errors header arrived");
        assert_eq!(errors, vec!["Boom in module (https://example.com/app.js:9)".to_string()]);

        window.link.close();
        served.join().expect("over");
    }

    #[cfg(unix)]
    #[test]
    fn dialogs_file_choosers_downloads_cursor_hover_and_noopener_tabs_are_handled_live() {
        let calls: Calls = Arc::default();
        let recorded = calls.clone();
        let opened_second = Arc::new( std::sync::atomic::AtomicBool::new(false));
        let opened_second_for_cdp = opened_second.clone();
        let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
            lock(&recorded).push(asked.clone());
            let id = asked["id"].clone();
            let session = asked["sessionId"].clone();
            match asked["method"].as_str() {
                Some("Target.getTargets") => {
                    let mut infos = vec![json!({"targetId": "T1", "type": "page", "title": "First", "url": "https://example.com/1"})];
                    if opened_second_for_cdp.load(Ordering::SeqCst) {
                        infos.push(json!({"targetId": "T2", "type": "page", "title": "Second", "url": "https://example.com/2"}));
                    }
                    vec![json!({"id": id, "result": {"targetInfos": infos}})]
                }
                Some("Target.attachToTarget") => {
                    let target = asked["params"]["targetId"].as_str().unwrap_or("T1");
                    let sess = if target == "T2" { "S2" } else { "S1" };
                    vec![json!({"id": id, "result": {"sessionId": sess}})]
                }
                Some("Page.startScreencast") => vec![
                    json!({"id": id, "result": {}}),
                    json!({"method": "Page.screencastFrame", "sessionId": session,
                           "params": {"data": base64(&jpeg(160, 100)), "sessionId": 1, "metadata": {"deviceWidth": 640, "deviceHeight": 400}}}),
                    json!({"method": "Page.javascriptDialogOpening", "sessionId": session,
                           "params": {"type": "confirm", "message": "Leave now?"}}),
                    json!({"method": "Page.fileChooserOpened", "sessionId": session,
                           "params": {"mode": "selectSingle"}}),
                    json!({"method": "Browser.downloadWillBegin", "sessionId": session,
                           "params": {"url": "https://example.com/file.bin"}}),
                ],
                Some("Runtime.evaluate") => vec![json!({
                    "id": id,
                    "result": { "result": { "type": "string", "value": "pointer" } }
                })],
                _ => vec![json!({"id": id, "result": {}})],
            }
        });
        let host = host_of(cdp);
        let (window, served) = open(&host, (640, 400));
        let _ = next_frame(&window);

        window
            .link
            .send(&Cmd::InputMouse {
                kind: "moved".into(),
                x: 20.0,
                y: 30.0,
                button: "none".into(),
                buttons: 0,
                clicks: 0,
                modifiers: 0,
            })
            .expect("send hover");

        opened_second.store(true, Ordering::SeqCst);
        window
            .link
            .send(&Cmd::InputMouse {
                kind: "released".into(),
                x: 20.0,
                y: 30.0,
                button: "left".into(),
                buttons: 0,
                clicks: 1,
                modifiers: 0,
            })
            .expect("send release");

        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
        let mut said_notices = Vec::new();
        let mut cursor_shape = None;
        let mut switched_to_second = false;
        while Instant::now() < until && (said_notices.len() < 3 || cursor_shape.is_none() || !switched_to_second) {
            if let Ok(msg) = window.messages.recv_timeout(Duration::from_millis(100)) {
                match msg.header {
                    Header::Said { ok: false, text } => said_notices.push(text),
                    Header::Cursor { shape } => cursor_shape = Some(shape),
                    Header::Tabs { tabs } if tabs.len() == 2 && tabs[1].current => switched_to_second = true,
                    _ => {}
                }
            }
        }
        assert_eq!(cursor_shape.as_deref(), Some("pointer"));
        assert!(said_notices.iter().any(|s| s.contains("confirm: Leave now?")), "{said_notices:?}");
        assert!(said_notices.iter().any(|s| s.contains("file chooser was dismissed")), "{said_notices:?}");
        assert!(said_notices.iter().any(|s| s.contains("download was refused")), "{said_notices:?}");
        assert!(switched_to_second, "unseen page target without openerId should be followed");
        assert!(!calls_of(&calls, "Page.handleJavaScriptDialog").is_empty());
        assert!(!calls_of(&calls, "Page.handleFileChooser").is_empty());

        window.link.close();
        served.join().expect("over");
    }

    #[test]
    fn the_name_of_a_picked_element_is_its_tag_with_its_id_or_its_first_class() {
        // An id says which element it is: the classes are not in the name.
        assert_eq!(inspected_name(&json!({ "found": true, "tag": "textarea", "id": "text", "classes": ["input", "wide"] })), "textarea#text");
        // No id: the first class, however many it has.
        assert_eq!(inspected_name(&json!({ "tag": "button", "id": "", "classes": ["save", "primary"] })), "button.save");
        assert_eq!(inspected_name(&json!({ "tag": "div", "classes": "hero-title big" })), "div.hero-title");
        assert_eq!(inspected_name(&json!({ "tag": "div", "classes": ["", "second"] })), "div.second");
        // Neither: the tag. No tag at all: a div, as the words and the box say.
        assert_eq!(inspected_name(&json!({ "tag": "section", "id": "", "classes": [] })), "section");
        assert_eq!(inspected_name(&json!({ "tag": "p" })), "p");
        assert_eq!(inspected_name(&json!({ "id": "x" })), "div#x");
        // The words of other scripts, and an answer that comes as the JSON text that the page gave (see `inspect_js`).
        assert_eq!(inspected_name(&json!({ "tag": "h1", "id": "заголовок" })), "h1#заголовок");
        let as_text = json!({ "tag": "a", "id": "", "classes": ["nav-link"] }).to_string();
        assert_eq!(inspected_name(&Value::String(as_text)), "a.nav-link");
        // A page can put a line break into an id: the name stays one line.
        assert_eq!(inspected_name(&json!({ "tag": "div", "id": "a\nb", "classes": [] })), "div#a b");
        // Nothing was there, or the answer was not one: no name.
        assert_eq!(inspected_name(&json!({ "found": false, "readyState": "loading" })), "");
        assert_eq!(inspected_name(&Value::String("not json".into())), "");
        assert_eq!(inspected_name(&json!(7)), "");
    }

    #[test]
    fn format_inspected_element_reports_canvas_dimensions_iframe_src_and_enclosing_controls() {
        let canvas = format_inspected_element(
            &json!({
                "tag": "canvas",
                "id": "webgl-scene",
                "classes": "viewport-canvas",
                "role": "",
                "aria": "3D Scene",
                "name": "",
                "type": "",
                "href": "",
                "src": "",
                "enclosing": "",
                "canvasWidth": 1920,
                "canvasHeight": 1080,
                "placeholder": "",
                "text": "",
                "selector": "body > canvas#webgl-scene.viewport-canvas",
                "rect": { "x": 0, "y": 0, "width": 960, "height": 540 }
            }),
            480.0,
            270.0,
            "http://127.0.0.1:3000/",
        )
        .expect("canvas formatted");
        assert!(canvas.contains("<canvas id=\"webgl-scene\" class=\"viewport-canvas\"> (canvas 1920x1080px)"), "{canvas}");
        assert!(canvas.contains("Selector: body > canvas#webgl-scene.viewport-canvas"), "{canvas}");
        assert!(canvas.contains("Bounds: (0, 0) 960x540px"), "{canvas}");

        let svg_in_btn = format_inspected_element(
            &json!({
                "tag": "svg",
                "id": "",
                "classes": "icon-svg",
                "role": "",
                "ariaLabel": "",
                "name": "",
                "type": "",
                "href": "",
                "src": "",
                "enclosing": "button#icon-btn.toolbar-btn",
                "canvasWidth": 0,
                "canvasHeight": 0,
                "placeholder": "",
                "text": "",
                "selector": "button#icon-btn > svg.icon-svg",
                "x": 24,
                "y": 24,
                "width": 16,
                "height": 16
            }),
            32.0,
            32.0,
            "http://127.0.0.1:3000/",
        )
        .expect("svg formatted");
        assert!(svg_in_btn.contains("<svg class=\"icon-svg\"> (in button#icon-btn.toolbar-btn)"), "{svg_in_btn}");

        let xorigin_iframe = format_inspected_element(
            &json!({
                "tag": "iframe",
                "id": "embed-frame",
                "classes": "",
                "role": "",
                "ariaLabel": "",
                "name": "",
                "type": "",
                "href": "",
                "src": "https://widget.example.org/embed",
                "enclosing": "",
                "canvasWidth": 0,
                "canvasHeight": 0,
                "placeholder": "",
                "text": "",
                "selector": "div.card > iframe#embed-frame",
                "x": 40,
                "y": 100,
                "width": 320,
                "height": 180
            }),
            120.0,
            160.0,
            "http://127.0.0.1:3000/",
        )
        .expect("iframe formatted");
        assert!(xorigin_iframe.contains("<iframe id=\"embed-frame\"> (src: https://widget.example.org/embed)"), "{xorigin_iframe}");

        let js = inspect_js(10.0, 20.0);
        assert!(js.contains("getAttribute('class')"), "SVG class fallback must be present");
        assert!(js.contains("getRootNode"), "Shadow DOM root traversal must be present");
        assert!(js.contains("paddingLeft"), "iframe padding offset must be present");
    }

    mod wire_doors_tests;
    mod passkey_tests;
    mod chooser_tests;
    mod annotate_tests;
    mod first_picture_tests;
    // A frame that waits for the window while the page is navigated away and back is let go of, and is not sent under the address of the other page.
    mod navigation_frames_tests;
    // The viewport that a note of a picked element gives is the window the page has, across a width chosen, a reload with late callbacks and a view that begins again.
    mod width_note_tests;
}

#[cfg(test)]
mod cluster_cut_tests;

#[cfg(test)]
mod log_tests;

#[cfg(test)]
mod close_tab_tests;
