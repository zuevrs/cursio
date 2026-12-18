//! The pick of an element on the native page (design55): the page is the system's own web view, which has no protocol to ask which element is under a point, so a script that Cursio
//! owns runs IN the page (in a world of its own, which the page's scripts cannot see or answer) and says what it was pointed at. What it says has the shape that the browser's
//! protocol gives (`DOM.describeNode`, the box, the accessibility name), handed to the same `annotate::pick` that reads the agent's browser, so nothing of the scrubbing and of the
//! limits is written twice: a field's value, an address with a token in it, a word that is a key, the size of what goes to the prompt are all `annotate.rs`'s, applied to what a page
//! said, which is never trusted.

use crate::browser::annotate;
// What is made of a message of the script is there where a web view makes one (the Mac's, and Windows' in the build that has it) and in the tests, which read the messages that they are given (b2374).
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
use crate::browser::annotate::{Annotation, Miss, Outline, Page, Standing};
use serde_json::json;
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
use serde_json::Value;

/// The most that one message of the script may weigh. A page cannot send one (the script's world is its own), and what is bigger than any element is not an element.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
const MOST_BYTES: usize = 192 * 1024;

/// The name of the handler that the script talks to the window through: a message handler of that name on the Mac, and on Windows the function of that name that the window's binding gives the script's world.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub const HANDLER: &str = "cursioPick";

/// How the script says something to the window, on the Mac: the message handler of the script's world.
const MAC_POST: &str = "W.webkit.messageHandlers.cursioPick.postMessage";

/// The same on Windows, where the window gives the script's world (and no other) a function of the handler's name (`windows/pick.rs`).
const WINDOWS_POST: &str = "W.cursioPick";

/// The call that the script of this system says things with: the one place that the script names a system's web view.
const POST: &str = if cfg!(target_os = "macos") { MAC_POST } else { WINDOWS_POST };

/// The script. `__READ__` is the function of `annotate.rs` that says what the protocol does not (the elements it is inside, a selector, how round it is, its styles), and
/// `__CONFIG__` is `{nonce, edge, fill, ink}` as an object (the colour of the outline and flag, of the fill and of the text on the flag), and `__POST__` is the call that says a string to the window (`POST`: a system's web view gives
/// that call to the script's world and to no other). It keeps nothing in the page's own world and puts what it draws in a closed shadow root over the page; while it is on, the page is
/// given no click and no key of the person's (a key with Command or Control held is the window's, and goes on).
const PICK_JS: &str = r#"(function () {
  'use strict';
  var W = window, NS = '__cursioPickState', CONFIG = __CONFIG__;
  if (W[NS] && W[NS].alive) { W[NS].start(CONFIG); return; }
  var READ = (__READ__);
  var P = { alive: true, on: false, cfg: CONFIG, hover: null, last: null, marks: [], host: null, root: null, box: null, flag: null, listeners: [], timer: 0, shims: [] };
  W[NS] = P;
  var post = function (message) {
    try { message.nonce = P.cfg.nonce; __POST__(JSON.stringify(message)); } catch (e) { }
  };
  var short = function (text, most) { text = String(text == null ? '' : text); return text.length > most ? text.slice(0, most) : text; };
  var make = function (tag, css) { var node = document.createElement(tag); node.style.cssText = css; return node; };
  var ensure = function () {
    if (P.host && P.host.isConnected) { return; }
    P.host = document.createElement('div');
    P.host.style.cssText = 'all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483647;pointer-events:none;';
    P.root = P.host.attachShadow({ mode: 'closed' });
    P.shims = [];
    P.box = make('div', 'position:fixed;box-sizing:border-box;display:none;pointer-events:none;border:2px solid ' + P.cfg.edge + ';background:' + P.cfg.fill + ';');
    P.flag = make('div', 'position:fixed;display:none;pointer-events:none;font:11px/1.35 -apple-system,system-ui,sans-serif;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:70vw;padding:1px 6px;border-radius:4px;color:' + P.cfg.ink + ';background:' + P.cfg.edge + ';');
    P.root.appendChild(P.box);
    P.root.appendChild(P.flag);
    (document.documentElement || document.body).appendChild(P.host);
  };
  var radiusOf = function (el) {
    try {
      var cs = W.getComputedStyle(el), box = el.getBoundingClientRect(), r = 0;
      ['borderTopLeftRadius', 'borderTopRightRadius', 'borderBottomRightRadius', 'borderBottomLeftRadius'].forEach(function (corner) {
        var raw = String(cs[corner] || '0'), v = parseFloat(raw);
        if (raw.indexOf('%') > 0) { v = Math.min(box.width, box.height) * v / 100; }
        if (v > r) { r = v; }
      });
      return r;
    } catch (e) { return 0; }
  };
  var labelOf = function (el) {
    var label = String(el.localName || 'element');
    if (el.id) { label += '#' + short(el.id, 30); }
    var classes = String(el.getAttribute('class') || '').split(/\s+/).filter(Boolean).slice(0, 2);
    classes.forEach(function (name) { label += '.' + short(name, 24); });
    return label;
  };
  var ring = function (node, el, label) {
    var b = el.getBoundingClientRect();
    node.style.display = 'block';
    node.style.left = (b.left - 2) + 'px';
    node.style.top = (b.top - 2) + 'px';
    node.style.width = (b.width + 4) + 'px';
    node.style.height = (b.height + 4) + 'px';
    node.style.borderRadius = Math.min(radiusOf(el) + 3, Math.min(b.width, b.height) / 2 + 3) + 'px';
    if (label !== undefined) {
      P.flag.textContent = label + ' \u00b7 ' + Math.round(b.width) + '\u00d7' + Math.round(b.height);
      P.flag.style.display = 'block';
      var above = b.top >= 24;
      P.flag.style.left = Math.max(4, Math.min(b.left, W.innerWidth - 140)) + 'px';
      P.flag.style.top = (above ? b.top - 24 : Math.min(b.bottom + 4, W.innerHeight - 22)) + 'px';
    }
  };
  var place = function () {
    if (P.hover && P.on && P.hover.isConnected) { ring(P.box, P.hover, labelOf(P.hover)); }
    P.marks.forEach(function (m) {
      if (!m.el.isConnected) { m.box.style.display = 'none'; m.badge.style.display = 'none'; return; }
      var b = m.el.getBoundingClientRect();
      m.box.style.display = 'block';
      m.box.style.left = (b.left - 2) + 'px';
      m.box.style.top = (b.top - 2) + 'px';
      m.box.style.width = (b.width + 4) + 'px';
      m.box.style.height = (b.height + 4) + 'px';
      m.badge.style.display = 'block';
      m.badge.style.left = Math.max(2, b.left - 2) + 'px';
      m.badge.style.top = Math.max(2, b.top - 11) + 'px';
    });
    shim();
  };
  // The page's engine gives a control that is disabled no click (and some give it no mouse event of any kind), so a press on one would never reach the handler below. While a pick is on,
  // each such control with a box has a transparent shim of the picker's own over it, in the closed root, which takes the press instead; `at` looks through the host for what the page has
  // under the point, so the pick is of the control and never of the shim. A shim is only ever where the page gets no click anyway: the pick swallows them all.
  var shim = function () {
    var controls = [];
    if (P.on && typeof document.elementsFromPoint === 'function') {
      ensure();
      try { controls = Array.prototype.slice.call(document.querySelectorAll(':disabled'), 0, 200); } catch (e) { controls = []; }
    }
    var used = 0;
    controls.forEach(function (el) {
      var b = el.getBoundingClientRect();
      if (!(b.width > 0 && b.height > 0)) { return; }
      var node = P.shims[used];
      if (!node) { node = make('div', 'position:fixed;box-sizing:border-box;pointer-events:auto;background:transparent;'); P.root.appendChild(node); P.shims.push(node); }
      node.style.display = 'block';
      node.style.left = b.left + 'px';
      node.style.top = b.top + 'px';
      node.style.width = b.width + 'px';
      node.style.height = b.height + 'px';
      used++;
    });
    for (var i = used; i < P.shims.length; i++) { P.shims[i].style.display = 'none'; }
    if (!P.on) { P.shims.forEach(function (node) { node.remove(); }); P.shims = []; }
  };
  var nodeOf = function (el, depth, budget) {
    var out = { nodeType: 1, nodeName: String(el.nodeName), localName: String(el.localName || ''), attributes: [], children: [] };
    var attrs = el.attributes;
    for (var i = 0; attrs && i < attrs.length && i < 64; i++) { out.attributes.push(short(attrs[i].name, 64), short(attrs[i].value, 1200)); }
    var kids = el.childNodes;
    out.childNodeCount = kids.length;
    if (depth < 3) {
      for (var k = 0; k < kids.length && k < 48 && budget.left > 0; k++) {
        var kid = kids[k];
        if (kid.nodeType === 3) { budget.left--; out.children.push({ nodeType: 3, nodeName: '#text', nodeValue: short(kid.nodeValue, 1600) }); }
        else if (kid.nodeType === 1) { budget.left--; out.children.push(nodeOf(kid, depth + 1, budget)); }
      }
    }
    return out;
  };
  var IMPLICIT = { a: 'link', button: 'button', select: 'combobox', textarea: 'textbox', img: 'img', nav: 'navigation', main: 'main', header: 'banner', footer: 'contentinfo',
    aside: 'complementary', form: 'form', ul: 'list', ol: 'list', li: 'listitem', table: 'table', h1: 'heading', h2: 'heading', h3: 'heading', h4: 'heading', h5: 'heading', h6: 'heading',
    dialog: 'dialog', summary: 'button', progress: 'progressbar', meter: 'meter' };
  var roleOf = function (el) {
    var given = el.getAttribute('role');
    if (given) { return short(given.split(/\s+/)[0], 40); }
    var tag = String(el.localName || '');
    if (tag === 'a') { return el.hasAttribute('href') ? 'link' : ''; }
    if (tag === 'input') {
      var type = String(el.getAttribute('type') || 'text').toLowerCase();
      if (type === 'checkbox' || type === 'radio') { return type; }
      if (type === 'button' || type === 'submit' || type === 'reset' || type === 'image') { return 'button'; }
      if (type === 'range') { return 'slider'; }
      return 'textbox';
    }
    return IMPLICIT[tag] || '';
  };
  var nameOf = function (el) {
    var label = el.getAttribute('aria-label');
    if (label) { return short(label, 160); }
    var by = el.getAttribute('aria-labelledby');
    if (by) {
      var text = by.split(/\s+/).slice(0, 4).map(function (id) { var n = document.getElementById(id); return n ? short(n.textContent, 80) : ''; }).join(' ').trim();
      if (text) { return text; }
    }
    var alt = el.getAttribute('alt');
    if (alt) { return short(alt, 160); }
    var title = el.getAttribute('title');
    if (title) { return short(title, 160); }
    var tag = String(el.localName || '');
    if (tag === 'input' || tag === 'textarea' || tag === 'select') { return ''; }
    if (tag === 'a' || tag === 'button' || /^h[1-6]$/.test(tag) || el.getAttribute('role') === 'button') { return short((el.innerText || el.textContent || '').trim(), 160); }
    return '';
  };
  var bundle = function (el, x, y, shift) {
    var b = el.getBoundingClientRect(), reading = null;
    try { reading = READ.call(el); } catch (e) { reading = null; }
    return {
      k: 'pick', x: x, y: y, shift: !!shift, vw: W.innerWidth, vh: W.innerHeight,
      node: nodeOf(el, 0, { left: 240 }), quad: [b.left, b.top, b.right, b.top, b.right, b.bottom, b.left, b.bottom],
      role: roleOf(el), name: nameOf(el), reading: reading
    };
  };
  var at = function (x, y) {
    var all = null;
    try { all = document.elementsFromPoint(x, y); } catch (e) { all = null; }
    if (all) { for (var i = 0; i < all.length; i++) { if (all[i] !== P.host) { return all[i]; } } return null; }
    var el = document.elementFromPoint(x, y);
    return el && el !== P.host ? el : null;
  };
  var on = function (type, handler) { W.addEventListener(type, handler, true); P.listeners.push([type, handler]); };
  var swallow = function (e) { e.preventDefault(); e.stopImmediatePropagation(); };
  var hold = function () {
    on('mousemove', function (e) {
      var el = at(e.clientX, e.clientY);
      if (el !== P.hover) { P.hover = el; if (!el) { P.box.style.display = 'none'; P.flag.style.display = 'none'; } }
      place();
    });
    on('click', function (e) {
      swallow(e);
      // A click that the page made up with a script of its own is not the person's: only a real one picks.
      if (e.button !== 0 || e.isTrusted === false) { return; }
      var el = at(e.clientX, e.clientY);
      if (!el) { return; }
      P.last = el;
      post(bundle(el, e.clientX, e.clientY, e.shiftKey));
      if (!e.shiftKey) { P.stop(); }
    });
    ['mousedown', 'mouseup', 'pointerdown', 'pointerup', 'auxclick', 'dblclick', 'contextmenu', 'dragstart', 'touchstart', 'touchend', 'submit'].forEach(function (type) { on(type, swallow); });
    ['keydown', 'keyup', 'keypress', 'beforeinput', 'input'].forEach(function (type) {
      on(type, function (e) {
        if (e.metaKey || e.ctrlKey) { return; }
        swallow(e);
        if (type === 'keydown' && e.key === 'Escape') { P.stop(); post({ k: 'end' }); }
      });
    });
    on('scroll', place);
    on('resize', place);
  };
  P.start = function (cfg) {
    P.cfg = cfg || P.cfg;
    if (P.on) { return; }
    ensure();
    P.on = true;
    hold();
    shim();
    if (!P.timer) { P.timer = W.setInterval(place, 400); }
  };
  P.stop = function () {
    P.on = false;
    P.hover = null;
    P.listeners.forEach(function (pair) { W.removeEventListener(pair[0], pair[1], true); });
    P.listeners = [];
    shim();
    if (P.box) { P.box.style.display = 'none'; P.flag.style.display = 'none'; }
    if (!P.marks.length && P.timer) { W.clearInterval(P.timer); P.timer = 0; }
  };
  P.mark = function (n) {
    if (!P.last) { return; }
    ensure();
    P.marks = P.marks.filter(function (m) { if (m.n === n) { m.box.remove(); m.badge.remove(); return false; } return true; });
    var box = make('div', 'position:fixed;box-sizing:border-box;pointer-events:none;border:1.5px solid ' + P.cfg.edge + ';border-radius:3px;');
    var badge = make('div', 'position:fixed;pointer-events:none;font:600 10px/1 -apple-system,system-ui,sans-serif;padding:2px 5px;border-radius:8px;color:' + P.cfg.ink + ';background:' + P.cfg.edge + ';');
    badge.textContent = String(n);
    P.root.appendChild(box);
    P.root.appendChild(badge);
    P.marks.push({ n: n, el: P.last, box: box, badge: badge });
    if (!P.timer) { P.timer = W.setInterval(place, 400); }
    place();
  };
  P.keep = function (numbers) {
    P.marks = P.marks.filter(function (m) { if (numbers.indexOf(m.n) >= 0) { return true; } m.box.remove(); m.badge.remove(); return false; });
    if (!P.marks.length && !P.on && P.timer) { W.clearInterval(P.timer); P.timer = 0; }
  };
  P.clear = function () { P.stop(); P.keep([]); };
  P.start(CONFIG);
})();"#;

/// The script that begins a pick, with the function of `annotate.rs` in it and the session's own word (`nonce`) and the colours of the look.
pub fn start_script(nonce: &str, edge: &str, fill: &str, ink: &str) -> String {
    script_saying(POST, nonce, edge, fill, ink)
}

/// The script that begins a pick, which says what it has to say to the window by `post`: the call that a system's web view gives the script's world.
fn script_saying(post: &str, nonce: &str, edge: &str, fill: &str, ink: &str) -> String {
    let config = json!({"nonce": nonce, "edge": edge, "fill": fill, "ink": ink});
    PICK_JS.replace("__POST__", post).replace("__CONFIG__", &config.to_string()).replace("__READ__", annotate::READ_JS)
}

/// The script that ends a pick and keeps the numbered outlines.
pub const STOP: &str = "(function(){var s=window.__cursioPickState;if(s&&s.alive){s.stop();}})();";

/// What is run in the page's world before the picture of an element of the page is made (`chat_ui::visual::comment`): every field that could hold a secret (a password, a card, a one-time code, a key or a token, by its type, its
/// `autocomplete` and its words) is hidden, and so is what the pick itself draws over the page (its outline stays on while Shift is held), and what was hidden is kept to give back. A field
/// is never read here, only hidden; the script keeps nothing in the page's own world.
#[cfg(any(target_os = "macos", test))]
pub const SHOT_MASK: &str = r#"(function(){var W=window,S='__cursioShotMask';if(W[S]){return;}var hit=[];
var re=/pass|secret|token|api[-_ ]?key|otp|one[-_ ]?time|card|cvv|cvc|ssn|iban|account[-_ ]?number|private/i;
var sensitive=function(el){var t=String(el.getAttribute('type')||'').toLowerCase(),a=String(el.getAttribute('autocomplete')||'').toLowerCase();
if(t==='password'||t==='hidden'){return true;}
if(/^(cc-|one-time-code|new-password|current-password)/.test(a)){return true;}
return re.test([el.name,el.id,el.getAttribute('aria-label'),el.getAttribute('placeholder')].join(' '));};
var list=[];try{list=document.querySelectorAll('input,textarea,select,[contenteditable]');}catch(e){}
for(var i=0;i<list.length&&i<400;i++){var el=list[i];if(sensitive(el)){hit.push([el,el.style.getPropertyValue('visibility'),el.style.getPropertyPriority('visibility')]);el.style.setProperty('visibility','hidden','important');}}
var P=W.__cursioPickState;if(P&&P.host){hit.push([P.host,P.host.style.getPropertyValue('visibility'),P.host.style.getPropertyPriority('visibility')]);P.host.style.setProperty('visibility','hidden','important');}
W[S]=hit;})();"#;

/// What gives back what `SHOT_MASK` hid.
#[cfg(any(target_os = "macos", test))]
pub const SHOT_UNMASK: &str = r#"(function(){var W=window,S='__cursioShotMask',hit=W[S];if(!hit){return;}
for(var i=0;i<hit.length;i++){try{hit[i][0].style.setProperty('visibility',hit[i][1],hit[i][2]);}catch(e){}}
W[S]=null;})();"#;

/// The script that numbers the element picked last (the chip it went to the prompt as).
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub fn mark_script(n: u32) -> String {
    format!("(function(){{var s=window.__cursioPickState;if(s&&s.alive){{s.mark({n});}}}})();")
}

/// The script that keeps only the outlines of these chips.
pub fn keep_script(numbers: &[u32]) -> String {
    let list: Vec<String> = numbers.iter().map(u32::to_string).collect();
    format!("(function(){{var s=window.__cursioPickState;if(s&&s.alive){{s.keep([{}]);}}}})();", list.join(","))
}

/// What the page that was pointed at said: the answers of the protocol's calls that `annotate::pick` makes, kept from one message, so that it reads this page exactly as it reads the
/// agent's browser.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub struct Prefetched {
    node: Value,
    quad: Value,
    role: String,
    name: String,
    reading: Value,
}

#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
impl Page for Prefetched {
    fn call(&self, method: &str, _params: Value) -> Result<Value, String> {
        match method {
            "DOM.getNodeForLocation" => Ok(json!({"backendNodeId": 1})),
            "DOM.getBoxModel" => Ok(json!({"model": {"border": self.quad}})),
            "DOM.describeNode" => Ok(json!({"node": self.node})),
            "Accessibility.getPartialAXTree" => Ok(json!({"nodes": [{"backendDOMNodeId": 1, "role": {"value": self.role}, "name": {"value": self.name}}]})),
            "DOM.resolveNode" => Ok(json!({"object": {"objectId": "1"}})),
            "Runtime.callFunctionOn" => Ok(json!({"result": {"value": self.reading}})),
            "Runtime.releaseObject" => Ok(json!({})),
            other => Err(format!("not kept: {other}")),
        }
    }
}

/// An element that was pointed at, as the script said it.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub struct Picked {
    pub x: f64,
    pub y: f64,
    pub shift: bool,
    pub viewport: (u32, u32),
    page: Prefetched,
}

/// What the script said.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub enum Said {
    Picked(Box<Picked>),
    /// Escape was pressed in the page: the pick is over.
    End,
}

/// What a message of the script is, or nothing when it is not one of this session (`nonce`), is too big, is not what the script says, or is not an element with a box.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub fn decode(json: &str, nonce: &str) -> Option<Said> {
    if json.len() > MOST_BYTES {
        return None;
    }
    let value: Value = serde_json::from_str(json).ok()?;
    if value.get("nonce").and_then(Value::as_str) != Some(nonce) {
        return None;
    }
    match value.get("k").and_then(Value::as_str)? {
        "end" => Some(Said::End),
        "pick" => {
            let number = |key: &str| value.get(key).and_then(Value::as_f64).filter(|number| number.is_finite());
            let quad = value.get("quad").filter(|quad| quad.as_array().is_some_and(|numbers| numbers.len() == 8 && numbers.iter().all(|number| number.is_f64() || number.is_i64())))?;
            let node = value.get("node").filter(|node| node.is_object())?;
            let size = |key: &str| number(key).map_or(0, |size| size.clamp(0.0, 20_000.0) as u32);
            Some(Said::Picked(Box::new(Picked {
                x: number("x")?,
                y: number("y")?,
                shift: value.get("shift").and_then(Value::as_bool).unwrap_or(false),
                viewport: (size("vw"), size("vh")),
                page: Prefetched {
                    node: node.clone(),
                    quad: quad.clone(),
                    role: value.get("role").and_then(Value::as_str).unwrap_or("").to_string(),
                    name: value.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                    reading: value.get("reading").cloned().unwrap_or(Value::Null),
                },
            })))
        }
        _ => None,
    }
}

/// The annotation and the outline of what was pointed at, read as the agent's browser is read: `url` and `title` are where the page stands.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub fn read(picked: &Picked, url: &str, title: &str) -> Result<(Annotation, Outline), Miss> {
    annotate::pick(&picked.page, picked.x, picked.y, &Standing { url: url.to_string(), title: title.to_string(), viewport: picked.viewport })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONCE: &str = "n-1f3a";

    fn text(words: &str) -> Value {
        json!({"nodeType": 3, "nodeName": "#text", "nodeValue": words})
    }

    fn element(tag: &str, attributes: &[(&str, &str)], children: Vec<Value>) -> Value {
        let flat: Vec<&str> = attributes.iter().flat_map(|(name, value)| [*name, *value]).collect();
        json!({"nodeType": 1, "nodeName": tag.to_uppercase(), "localName": tag, "attributes": flat, "childNodeCount": children.len(), "children": children})
    }

    fn pick_message(nonce: &str, node: Value, name: &str, reading: Value) -> String {
        json!({
            "k": "pick", "nonce": nonce, "x": 40, "y": 60, "shift": false, "vw": 1280, "vh": 800,
            "node": node, "quad": [10, 20, 210, 20, 210, 60, 10, 60], "role": "button", "name": name, "reading": reading
        })
        .to_string()
    }

    fn picked(message: &str) -> Box<Picked> {
        match decode(message, NONCE) {
            Some(Said::Picked(picked)) => picked,
            _ => panic!("not a pick: {message}"),
        }
    }

    fn standing_read(picked: &Picked) -> Annotation {
        read(picked, "https://shop.example/plans?token=abc123secret&page=2#access_token=zzz", "Plans").expect("read").0
    }

    #[test]
    fn a_pick_is_read_as_the_agents_browser_is_read() {
        let button = element("button", &[("id", "buy"), ("class", "primary big"), ("type", "submit")], vec![text("Buy now")]);
        let reading = json!({"chain": [["div", "app", "root"], ["body", "", ""], ["html", "", ""]], "editable": false, "selector": "#buy", "radius": 6, "styles": [["color", "rgb(255, 255, 255)"]]});
        let said = picked(&pick_message(NONCE, button, "Buy now", reading));
        let (annotation, outline) = read(&said, "https://shop.example/plans", "Plans").expect("read");
        assert_eq!(annotation.element, "button#buy.primary.big");
        assert_eq!(annotation.selector, "#buy");
        assert_eq!((annotation.role.as_str(), annotation.name.as_str(), annotation.text.as_str()), ("button", "Buy now", "Buy now"));
        assert_eq!(annotation.ancestors, ["body", "div#app.root"]);
        assert_eq!((annotation.rect.x, annotation.rect.y, annotation.rect.width, annotation.rect.height), (10.0, 20.0, 200.0, 40.0));
        assert_eq!(annotation.viewport, (1280, 800));
        assert_eq!(annotation.styles, [("color".to_string(), "rgb(255, 255, 255)".to_string())]);
        assert_eq!((outline.label.as_str(), outline.radius), ("button#buy.primary.big", 6.0));
        assert!(annotation.html.contains("<button id=\"buy\" class=\"primary big\" type=\"submit\">Buy now</button>"), "{}", annotation.html);
    }

    #[test]
    fn the_address_of_the_page_keeps_nothing_a_sign_in_leaves() {
        let said = picked(&pick_message(NONCE, element("p", &[], vec![text("hello")]), "", Value::Null));
        let annotation = standing_read(&said);
        assert!(!annotation.url.contains("abc123secret") && !annotation.url.contains("zzz"), "{}", annotation.url);
        assert!(annotation.url.starts_with("https://shop.example/plans?token="), "{}", annotation.url);
        assert!(annotation.url.contains("page=2"), "{}", annotation.url);
    }

    #[test]
    fn what_is_typed_in_a_field_is_never_read() {
        let field = element("input", &[("type", "password"), ("name", "pw"), ("value", "hunter2-hunter2"), ("placeholder", "your password")], vec![]);
        let form = element("form", &[("action", "https://shop.example/login?session=abcdef0123456789abcdef0123")], vec![text("Sign in"), field.clone()]);
        let said = picked(&pick_message(NONCE, form, "", Value::Null));
        let annotation = standing_read(&said);
        assert!(!annotation.html.contains("hunter2") && !annotation.text.contains("hunter2"), "{}", annotation.html);
        assert!(!annotation.html.contains("abcdef0123456789abcdef0123"), "{}", annotation.html);
        let alone = picked(&pick_message(NONCE, field, "", json!({"editable": true, "selector": "input"})));
        let annotation = standing_read(&alone);
        assert!(annotation.text.is_empty() && !annotation.html.contains("hunter2"), "{annotation:?}");
    }

    #[test]
    fn a_word_that_is_a_key_is_not_passed_on_and_a_place_that_can_be_edited_gives_no_words() {
        let secret = "sk-live-4eC39HqLyjWDarjtT1zdp7dc";
        let box_ = element("div", &[("data-token", secret), ("data-id", "7")], vec![text(&format!("your key is {secret} keep it"))]);
        let annotation = standing_read(&picked(&pick_message(NONCE, box_, "", Value::Null)));
        assert!(!annotation.html.contains(secret) && !annotation.text.contains(secret), "{annotation:?}");
        assert!(annotation.html.contains("data-id=\"7\""), "{}", annotation.html);
        let editable = element("div", &[("contenteditable", "true")], vec![text("my private note")]);
        let annotation = standing_read(&picked(&pick_message(NONCE, editable, "", json!({"editable": true}))));
        assert!(annotation.text.is_empty() && !annotation.html.contains("private note"), "{annotation:?}");
    }

    #[test]
    fn a_page_that_lies_about_its_tag_is_not_given_the_name_of_the_block() {
        let liar = element("annotation", &[], vec![text("x")]);
        let annotation = standing_read(&picked(&pick_message(NONCE, liar, "", Value::Null)));
        assert!(annotation.element.starts_with("element"), "{}", annotation.element);
    }

    #[test]
    fn a_page_of_hundreds_of_children_and_very_long_words_costs_what_a_small_one_does() {
        let children: Vec<Value> = (0..300).map(|n| element("span", &[("class", &format!("c{n}"))], vec![text(&"word ".repeat(20))])).collect();
        let big = element("div", &[("class", &"x".repeat(20_000))], children);
        let said = picked(&pick_message(NONCE, big, &"n".repeat(20_000), Value::Null));
        let annotation = standing_read(&said);
        assert!(annotation.html.chars().count() <= annotate::MOST_HTML + 4, "{}", annotation.html.chars().count());
        assert!(annotation.text.chars().count() <= annotate::MOST_TEXT + 1);
        assert!(annotation.name.chars().count() <= annotate::MOST_NAME + 1);
        assert!(annotation.element.chars().count() <= annotate::MOST_LABEL + 1);
    }

    #[test]
    fn a_page_of_thousands_of_children_is_refused_whole_by_its_weight_and_is_never_read() {
        let children: Vec<Value> = (0..5_000).map(|n| element("span", &[("class", &format!("c{n}"))], vec![text(&"word ".repeat(400))])).collect();
        let big = element("div", &[("class", &"x".repeat(50_000))], children);
        assert!(decode(&pick_message(NONCE, big, &"n".repeat(100_000), Value::Null), NONCE).is_none());
    }

    #[test]
    fn a_message_of_another_session_or_of_no_shape_is_nothing() {
        let good = pick_message(NONCE, element("p", &[], vec![]), "", Value::Null);
        assert!(matches!(decode(&good, NONCE), Some(Said::Picked(_))));
        assert!(decode(&good, "another").is_none(), "another session's word");
        assert!(decode(&good.replace(NONCE, ""), NONCE).is_none());
        assert!(decode("not json", NONCE).is_none());
        assert!(decode("[]", NONCE).is_none());
        assert!(decode("{}", NONCE).is_none());
        assert!(decode(&json!({"k": "other", "nonce": NONCE}).to_string(), NONCE).is_none());
        assert!(decode(&json!({"k": "pick", "nonce": NONCE, "x": 1, "y": 1, "node": 5, "quad": [0, 0, 1, 0, 1, 1, 0, 1]}).to_string(), NONCE).is_none(), "a node that is not an object");
        assert!(decode(&json!({"k": "pick", "nonce": NONCE, "x": 1, "y": 1, "node": {}, "quad": [0, 0, 1]}).to_string(), NONCE).is_none(), "a box that is not four corners");
        assert!(decode(&json!({"k": "pick", "nonce": NONCE, "x": 1, "y": 1, "node": {}, "quad": [0, 0, 1, 0, 1, 1, 0, "a"]}).to_string(), NONCE).is_none(), "a corner that is not a number");
        assert!(decode(&json!({"k": "pick", "nonce": NONCE, "y": 1, "node": {}, "quad": [0, 0, 1, 0, 1, 1, 0, 1]}).to_string(), NONCE).is_none(), "no point");
        let huge = pick_message(NONCE, element("p", &[], vec![text(&"a".repeat(MOST_BYTES))]), "", Value::Null);
        assert!(decode(&huge, NONCE).is_none(), "more than any element weighs");
    }

    #[test]
    fn escape_in_the_page_ends_the_pick_and_says_so_only_with_the_sessions_word() {
        assert!(matches!(decode(&json!({"k": "end", "nonce": NONCE}).to_string(), NONCE), Some(Said::End)));
        assert!(decode(&json!({"k": "end"}).to_string(), NONCE).is_none());
        assert!(decode(&json!({"k": "end", "nonce": "x"}).to_string(), NONCE).is_none());
    }

    #[test]
    fn a_shift_click_and_the_point_come_through() {
        let message = json!({
            "k": "pick", "nonce": NONCE, "x": 12.5, "y": 99, "shift": true, "vw": 1, "vh": 2,
            "node": element("p", &[], vec![]), "quad": [0, 0, 5, 0, 5, 5, 0, 5], "role": "", "name": "", "reading": null
        })
        .to_string();
        let said = picked(&message);
        assert_eq!((said.x, said.y, said.shift, said.viewport), (12.5, 99.0, true, (1, 2)));
    }

    #[test]
    fn a_flat_element_is_a_miss_and_not_a_pick() {
        let message = json!({
            "k": "pick", "nonce": NONCE, "x": 1, "y": 1, "node": element("p", &[], vec![]), "quad": [3, 3, 3, 3, 3, 3, 3, 3], "role": "", "name": "", "reading": null
        })
        .to_string();
        assert_eq!(read(&picked(&message), "https://a.example/", "A").err(), Some(Miss::Flat));
    }

    #[test]
    fn the_script_carries_the_sessions_word_whole_and_the_reading_function_and_nothing_left_to_fill() {
        let word = "w\"o</script>rd\n";
        let script = start_script(word, "rgb(1 2 3)", "rgba(1,2,3,0.15)", "white");
        assert!(!script.contains("__CONFIG__") && !script.contains("__READ__") && !script.contains("__POST__"));
        assert!(script.contains(annotate::READ_JS));
        let config = json!({"nonce": word, "edge": "rgb(1 2 3)", "fill": "rgba(1,2,3,0.15)", "ink": "white"}).to_string();
        assert!(script.contains(&config), "the word is written as JSON writes it, so no character of it ends the string");
        assert!(!script.contains("w\"o"), "an unescaped quote");
    }

    #[test]
    fn the_script_sends_nothing_anywhere_but_the_handler_and_builds_nothing_from_the_page_s_text() {
        for forbidden in ["innerHTML", "outerHTML", "insertAdjacentHTML", "document.write", "eval(", "new Function", "fetch(", "XMLHttpRequest", "sendBeacon", "WebSocket", "localStorage", "document.cookie", "importScripts"] {
            assert!(!PICK_JS.contains(forbidden), "{forbidden}");
        }
        assert!(PICK_JS.contains("__POST__(JSON.stringify(message))"), "what it says goes through the one call that a system fills in");
        assert_eq!(PICK_JS.matches("__POST__").count(), 1, "and that is the only place where it names a system's web view");
        assert!(!PICK_JS.contains("webkit") && !PICK_JS.contains("chrome.webview"), "the template names no web view");
        assert!(PICK_JS.contains("mode: 'closed'"), "what it draws is in a shadow root that the page cannot reach");
        assert_eq!(HANDLER, "cursioPick");
    }

    /// His A1039e: the outline of a button was read as `body` once, in the desk's check of a page of a heading, a button and a card. What the window is given of a pick is what the script
    /// says of the element that `document.elementFromPoint` answered at the click's own point: the name is that element's own tag, and its container is only what it stands in (the chain
    /// of its ancestors, the beginning of its selector), never its name. So a button that reads `body` is a point of the page where the page's own hit test said `body` (beside the
    /// button, in the margin), not a container taken for the element: the picker has nothing to mend, and the point is what a person points at.
    #[test]
    fn a_button_is_named_a_button_and_its_container_is_only_what_it_stands_in() {
        let button = element("button", &[], vec![text("Press me")]);
        let reading = json!({"chain": [["body", "", ""], ["html", "", ""]], "editable": false, "selector": "body > button", "radius": 6, "styles": []});
        let said = picked(&pick_message(NONCE, button, "Press me", reading));
        let (annotation, outline) = read(&said, "http://127.0.0.1:8941/index.html", "Select element test page").expect("read");
        assert_eq!(annotation.element, "button", "the tag is the element's own");
        assert_eq!(outline.label, "button", "and so is the name on the flag of its outline");
        assert_eq!(annotation.selector, "body > button", "the selector ends in the element and begins in its container");
        assert_eq!(annotation.ancestors, ["body"], "the container is what it stands in");
        assert_eq!((annotation.role.as_str(), annotation.name.as_str()), ("button", "Press me"));
        // The container, when it is what the point is over, is the body and says so, with the heading and the card that stand in it left out of its name.
        let body = element("body", &[], vec![element("h1", &[("id", "title")], vec![text("Select element test page")]), element("button", &[], vec![text("Press me")])]);
        let reading = json!({"chain": [["html", "", ""]], "editable": false, "selector": "body", "radius": 0, "styles": []});
        let (container, outline) = read(&picked(&pick_message(NONCE, body, "", reading)), "http://127.0.0.1:8941/index.html", "T").expect("read");
        assert_eq!((container.element.as_str(), outline.label.as_str(), container.selector.as_str()), ("body", "body", "body"));
    }

    /// The script takes the element under the pointer at the pointer's own place, for the outline that follows it and for the click, and nothing that turns it into a container: no
    /// `closest`, no event target, no parent of what was hit.
    #[test]
    fn the_script_takes_the_element_under_the_pointer_at_the_pointers_own_place_and_no_container() {
        // The host is over the page now (its shims sit over the controls that are disabled), so the element at the point is the first one under it, and a web view that has no list of them answers as it did.
        assert!(PICK_JS.contains("try { all = document.elementsFromPoint(x, y); } catch (e) { all = null; }"));
        assert!(PICK_JS.contains("if (all) { for (var i = 0; i < all.length; i++) { if (all[i] !== P.host) { return all[i]; } } return null; }"));
        assert!(PICK_JS.contains("var el = document.elementFromPoint(x, y);\n    return el && el !== P.host ? el : null;"));
        assert_eq!(PICK_JS.matches("at(e.clientX, e.clientY)").count(), 2, "the outline under the pointer and the click");
        for container in ["closest(", "e.target", "composedPath", "parentElement", "offsetParent"] {
            assert!(!PICK_JS.contains(container), "the script's own picking never reaches for a container: {container}");
        }
    }

    /// A press on a button that is disabled picked nothing with the pick on (b3213): the page's engine gives a disabled control no click, so the handler never heard it. While a pick is on, each
    /// disabled control that has a box has a transparent shim of the picker's own over it, in the closed root; the point is read through the host (`elementsFromPoint`), so what is picked is the
    /// control and never the shim; and the shims are taken away with the pick. A page that cannot list the elements at a point gets none. The logic is run against a model of a page, in node, in
    /// the run's own tools; what a real web view does with the press is looked at in a real window, which the kit cannot show.
    #[test]
    fn a_disabled_control_has_a_shim_over_it_while_a_pick_is_on_and_the_point_is_read_through_the_host() {
        assert!(PICK_JS.contains("document.querySelectorAll(':disabled')"), "the controls that the engine gives no press");
        assert!(PICK_JS.contains("typeof document.elementsFromPoint === 'function'"), "a page that cannot say what is at a point gets no shims, which would only hide the control from it");
        assert!(PICK_JS.contains("pointer-events:auto;background:transparent;"), "the shim takes the press and draws nothing");
        assert!(PICK_JS.contains("P.root.appendChild(node)"), "in the closed root, where the page cannot reach it");
        let stop = &PICK_JS[PICK_JS.find("P.stop = function").expect("stop")..];
        assert!(stop[..stop.find("};").expect("the end of stop")].contains("shim();"), "the shims go with the pick");
        let at = &PICK_JS[PICK_JS.find("var at = function").expect("at")..];
        assert!(at[..at.find("var on = function").expect("the next")].contains("all[i] !== P.host"), "the host is looked through: the first element under it is the page's");
    }

    #[test]
    fn the_script_says_things_to_the_window_by_the_call_that_each_system_gives_its_world_and_by_nothing_else_of_it() {
        let mac = script_saying(MAC_POST, "n", "e", "f", "i");
        let windows = script_saying(WINDOWS_POST, "n", "e", "f", "i");
        assert!(mac.contains("W.webkit.messageHandlers.cursioPick.postMessage(JSON.stringify(message))"), "the Mac's message handler of the script's world");
        assert!(windows.contains("W.cursioPick(JSON.stringify(message))"), "the function that the window's binding gives the world on Windows");
        assert!(!windows.contains("webkit") && !windows.contains("chrome.webview"), "the page of Windows is not given the Mac's call, nor the one that the page's own world has");
        assert_eq!(mac.replace(MAC_POST, "@"), windows.replace(WINDOWS_POST, "@"), "the two scripts differ in that call and in nothing else");
        assert_eq!(start_script("n", "e", "f", "i"), if cfg!(target_os = "macos") { mac } else { windows }, "the script of a system is the one with its call");
        assert_eq!(WINDOWS_POST, format!("W.{HANDLER}"), "the function that the window's binding makes has the handler's name, which is the name that it is added by");
    }

    #[test]
    fn the_small_scripts_say_what_they_do() {
        assert!(mark_script(3).contains("s.mark(3)"));
        assert!(keep_script(&[1, 3]).contains("s.keep([1,3])"));
        assert!(keep_script(&[]).contains("s.keep([])"));
        assert!(STOP.contains("s.stop()"));
    }
}
