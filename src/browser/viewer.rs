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

/// How many of the agent's last actions are told.
const NOTES: usize = 3;
/// How long the pump waits for news at most: what it is waiting for besides is a frame, an acknowledgement or the window going.
const POLL: Duration = Duration::from_millis(40);
/// How often the list of tabs (and the title and the address) is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// How soon after a navigation it is looked at again.
const LOOK_SOON: Duration = Duration::from_millis(150);
/// How long a page that is not painting is waited for before it is photographed once, so that a still page is not left blank.
const FIRST_WITHIN: Duration = Duration::from_millis(600);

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
}

impl AgentLog {
    /// A command of the agent begins.
    pub fn begin(&mut self) {
        self.busy += 1;
        self.seq += 1;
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
        }
    }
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
    let kept: String = text.chars().take(most.saturating_sub(1)).collect();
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
        let said = !matches!(
            cmd,
            Cmd::Ping | Cmd::Status | Cmd::Stop | Cmd::Tabs | Cmd::ViewStart { .. } | Cmd::ViewStop | Cmd::ViewFrameAck { .. } | Cmd::ViewResize { .. }
        );
        if !said {
            return self.run(cmd);
        }
        lock(&self.log).begin();
        let names = lock(&self.state).names.clone();
        let words = words(&cmd, &names);
        let opens = matches!(cmd, Cmd::Open { .. } | Cmd::NewTab { url: Some(_) });
        let result = self.run(cmd);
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
                // The window checked the address too; what comes here from anywhere else is held to the same rules.
                let url = stream::typed_address(&url)?;
                let went = self.cdp.call(Some(&session), "Page.navigate", json!({"url": url}))?;
                lock(&self.state).refs.clear();
                if let Some(error) = went.get("errorText").and_then(Value::as_str).filter(|error| !error.is_empty()) {
                    return Err(format!("{} did not open: {error}", shown(&url)));
                }
            }
            Cmd::InputStop => {
                self.cdp.call(Some(&session), "Page.stopLoading", json!({}))?;
            }
            other => return Err(format!("not an input: {other:?}")),
        }
        Ok(String::new())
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
                TabInfo { n: at + 1, title: cut(&field("title"), 80), url: field("url"), current: current.as_deref() == Some(field("targetId").as_str()) }
            })
            .collect();
        let at = tabs.iter().find(|tab| tab.current).map_or(1, |tab| tab.n);
        Some((tabs, at))
    }

    fn aim(&self, session: &str, size: (u32, u32), quality: u8) -> Result<(), String> {
        self.cdp.call(
            Some(session),
            "Emulation.setDeviceMetricsOverride",
            json!({"width": size.0, "height": size.1, "deviceScaleFactor": 1, "mobile": false}),
        )?;
        self.cdp.call(
            Some(session),
            "Page.startScreencast",
            json!({"format": "jpeg", "quality": quality, "maxWidth": size.0, "maxHeight": size.1, "everyNthFrame": 1}),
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
        let Ok(reading) = stream.try_clone() else { return };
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
                        break;
                    }
                }
            })
        };
        let reader = {
            let (host, out) = (self.clone(), out.clone());
            std::thread::spawn(move || host.hear_window(reading, &out, &wake))
        };
        let why = self.pump(&out, &woken, tab, size, quality.clamp(30, 90));
        self.cdp.unlisten(listener_id);
        let _ = tell(&out, &Header::Bye { text: why });
        let _ = lock(&out).shutdown(std::net::Shutdown::Both);
        let _ = reader.join();
        drop(woken);
        let _ = forwarder.join();
        self.touch();
    }

    /// What the window says, until it has nothing more to say: the acknowledgements and the size go straight to the pump, while
    /// everything that changes the tab or acts on the page goes to one worker queue in the order it arrived so that an input or a
    /// navigation right after a tab switch reaches the new tab without holding up frame acknowledgements.
    fn hear_window(self: &Arc<Host>, mut stream: UnixStream, out: &Arc<Mutex<UnixStream>>, wake: &mpsc::Sender<Wake>) {
        let (actions, work) = mpsc::channel::<Cmd>();
        let worker = {
            let (host, out, wake) = (self.clone(), out.clone(), wake.clone());
            std::thread::spawn(move || {
                for cmd in work {
                    host.run_window_cmd(cmd, &out, &wake);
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
                Cmd::InputMouse { .. }
                | Cmd::InputWheel { .. }
                | Cmd::InputKey { .. }
                | Cmd::InputText { .. }
                | Cmd::Navigate { .. }
                | Cmd::InputStop
                | Cmd::InputCopy { .. }
                | Cmd::Back
                | Cmd::Forward
                | Cmd::Reload
                | Cmd::Tab { .. }
                | Cmd::NewTab { .. }
                | Cmd::CloseTab { .. } => {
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
    }

    fn run_window_cmd(&self, cmd: Cmd, out: &Arc<Mutex<UnixStream>>, wake: &mpsc::Sender<Wake>) {
        match cmd {
            Cmd::InputMouse { .. }
            | Cmd::InputWheel { .. }
            | Cmd::InputKey { .. }
            | Cmd::InputText { .. }
            | Cmd::Navigate { .. }
            | Cmd::InputStop => {
                let navigated = matches!(cmd, Cmd::Navigate { .. });
                if let Err(error) = self.input(cmd) {
                    let _ = tell(out, &Header::Said { ok: false, text: error });
                }
                if navigated {
                    let _ = wake.send(Wake::Look);
                }
                self.touch();
            }
            Cmd::InputCopy { .. } => {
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
            Cmd::Back | Cmd::Forward | Cmd::Reload | Cmd::Tab { .. } | Cmd::NewTab { .. } | Cmd::CloseTab { .. } => {
                if let Err(error) = self.run(cmd) {
                    let _ = tell(out, &Header::Said { ok: false, text: error });
                }
                let _ = wake.send(Wake::Look);
                self.touch();
            }
            _ => {}
        }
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

    /// Frames, tabs and the agent's words, to the window, until it goes or the browser does. What it ended for is the result.
    fn pump(&self, out: &Arc<Mutex<UnixStream>>, woken: &mpsc::Receiver<Wake>, tab: Option<usize>, first_size: (u32, u32), quality: u8) -> String {
        let mut size = (first_size.0.clamp(100, 4000), first_size.1.clamp(100, 4000));
        if let Some(index) = tab
            && let Err(error) = self.run(Cmd::Tab { index })
        {
            let _ = tell(out, &Header::Said { ok: false, text: error });
        }
        let mut gate: Gate<Shot> = Gate::new(FRAME_GAP);
        // The tab that is looked at, and when it began to be (a page that paints nothing is photographed once, soon).
        let mut aimed: Option<(String, Instant, bool)> = None;
        let mut resized = false;
        let mut sent = Sent { seq: 0 };
        let mut now_at = Where { tab: 1, url: String::new(), title: String::new(), loading: false };
        let mut told_state: Option<(usize, String, String, bool)> = None;
        let mut told_tabs: Option<Vec<TabInfo>> = None;
        let mut told_agent = u64::MAX;
        let mut looked_at = Instant::now() - LOOK_EVERY;
        let mut look_now = true;
        let mut ended: Option<String> = None;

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
                resized = false;
                if let Err(error) = self.aim(&session, size, quality) {
                    ended = Some(error);
                    break;
                }
                aimed = Some((session.clone(), Instant::now(), true));
                now_at.loading = false;
                look_now = true;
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
                                    if let Some(aimed) = aimed.as_mut() {
                                        aimed.2 = false;
                                    }
                                    let due = gate.offer(Shot { jpeg, ack }, Instant::now());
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
                        "Page.frameStartedLoading" => {
                            now_at.loading = true;
                            look_now = true;
                            Ok(())
                        }
                        "Page.frameStoppedLoading" | "Page.loadEventFired" => {
                            now_at.loading = false;
                            look_now = true;
                            Ok(())
                        }
                        "Page.frameNavigated" | "Page.navigatedWithinDocument" => {
                            look_now = true;
                            Ok(())
                        }
                        _ => Ok(()),
                    },
                    Wake::Event(_) => Ok(()),
                    Wake::Ack => match gate.ack(Instant::now()) {
                        Some(shot) => self.deliver(out, &session, shot, &mut sent, size, &now_at),
                        None => Ok(()),
                    },
                    Wake::Resize(width, height) => {
                        let wanted = (width.clamp(100, 4000), height.clamp(100, 4000));
                        if wanted != size {
                            size = wanted;
                            resized = true;
                        }
                        Ok(())
                    }
                    Wake::Look => {
                        look_now = true;
                        Ok(())
                    }
                    Wake::Stop => Err("the window went away".to_string()),
                };
                if let Err(error) = result {
                    ended = Some(error);
                    break;
                }
            }
            if ended.is_some() {
                break;
            }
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
                let shot = self.cdp.call_within(
                    Some(&session),
                    "Page.captureScreenshot",
                    json!({"format": "jpeg", "quality": quality}),
                    Duration::from_secs(5),
                );
                if let Some(jpeg) = shot.ok().and_then(|shot| shot.get("data").and_then(Value::as_str).and_then(unbase64))
                    && let Some(shot) = gate.offer(Shot { jpeg, ack: None }, Instant::now())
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
                let log = lock(&self.log);
                (log.seq, log.header(Instant::now()))
            };
            if seen != told_agent {
                told_agent = seen;
                if tell(out, &header).is_err() {
                    ended = Some("the window went away".to_string());
                }
            }
        }
        if let Some((session, ..)) = aimed {
            for (old_session, ack) in drain_session_acks(Some(&session), &mut gate) {
                self.let_go(&old_session, Some(ack));
            }
            self.unaim(&session);
        }
        ended.unwrap_or_default()
    }
}

/// A frame as the browser made it, and what it is told when it is done with it (a photograph that was asked for has nothing to tell).
struct Shot {
    jpeg: Vec<u8>,
    ack: Option<i64>,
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

/// Where the page is, as the frames say it.
struct Where {
    tab: usize,
    url: String,
    title: String,
    loading: bool,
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
    use crate::browser::stream::{Message, Parser};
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
        let Header::Agent { busy, lines, ring } = log.header(began) else { panic!("an agent header") };
        assert!(busy && lines.is_empty() && ring.is_none());
        for (at, what) in ["one", "two", "three", "four"].iter().enumerate() {
            log.end(Some((*what).to_string()), began + Duration::from_secs(at as u64));
            log.begin();
        }
        log.clicked(120.0, 80.0);
        log.clicked(130.0, 90.0);
        let Header::Agent { busy, lines, ring } = log.header(began + Duration::from_secs(10)) else { panic!("an agent header") };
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
    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&[0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xFF, 0xD9]);
        bytes
    }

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
    type Calls = Arc<Mutex<Vec<Value>>>;

    /// A browser with one tab that paints a frame when a screencast is started and another each time one is acknowledged.
    fn pretend_page(calls: Calls) -> Arc<Cdp> {
        let frames = Arc::new(Mutex::new(HashMap::<String, i64>::new()));
        let (cdp, _thread) = crate::browser::tests::pretend_browser(move |asked| {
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

    fn host_of(cdp: Arc<Cdp>) -> Arc<Host> {
        Arc::new(Host {
            cdp,
            state: Mutex::new(State { tab: None, refs: Vec::new(), names: Vec::new(), seen: Vec::new(), notes: Vec::new() }),
            order: Mutex::new(Vec::new()),
            profile: "test".to_string(),
            headed: false,
            product: "Pretend/1".to_string(),
            turn: Mutex::new(()),
            log: Mutex::new(AgentLog::default()),
            watching: AtomicUsize::new(0),
            working: AtomicUsize::new(0),
            used: Mutex::new(Instant::now()),
        })
    }

    /// The window's end of a view, read the way a window reads it.
    struct Window {
        link: stream::Link,
        messages: mpsc::Receiver<Message>,
    }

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

    fn next_frame(window: &Window) -> (u64, u32, u32, u32, u32) {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if let Ok(Message { header: Header::Frame { seq, w, h, vw, vh, .. }, body }) = window.messages.recv_timeout(Duration::from_millis(200)) {
                assert!(!body.is_empty(), "a frame has its picture");
                return (seq, w, h, vw, vh);
            }
        }
        panic!("no frame came");
    }

    fn calls_of(calls: &Calls, method: &str) -> Vec<Value> {
        lock(calls).iter().filter(|call| call["method"] == method).cloned().collect()
    }

    fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if ready() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{what}");
    }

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
        assert_eq!(started[0]["params"]["maxWidth"], 640);
        let override_ = calls_of(&calls, "Emulation.setDeviceMetricsOverride");
        assert_eq!((override_[0]["params"]["width"].as_i64(), override_[0]["params"]["height"].as_i64()), (Some(640), Some(400)));
        // The browser is told it is done with the first frame once the frame is sent, and not before the next is wanted.
        wait_for("the first frame was let go of", || calls_of(&calls, "Page.screencastFrameAck").len() == 1);
        // No second frame comes while the first is not acknowledged: the page has one waiting.
        assert!(window.messages.recv_timeout(Duration::from_millis(300)).map_or(true, |message| !matches!(message.header, Header::Frame { .. })));
        window.link.send(&Cmd::ViewFrameAck { seq: 1 }).expect("sent");
        let (seq, ..) = next_frame(&window);
        assert_eq!(seq, 2);
        // It goes on while it is answered, and no faster than twenty a second.
        let began = Instant::now();
        for want in 3..=5 {
            window.link.send(&Cmd::ViewFrameAck { seq: want - 1 }).expect("sent");
            assert_eq!(next_frame(&window).0, want);
        }
        assert!(began.elapsed() >= Duration::from_millis(3 * 45), "{:?}", began.elapsed());
        // The window goes: the screencast stops, the page has its size back, and the view is over.
        window.link.close();
        served.join().expect("the view ended with the window");
        assert_eq!(calls_of(&calls, "Page.stopScreencast").len(), 1);
        assert_eq!(calls_of(&calls, "Emulation.clearDeviceMetricsOverride").len(), 1);
        assert_eq!(host.watching.load(Ordering::SeqCst), 0);
    }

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
            match window.messages.recv_timeout(Duration::from_secs(3)).expect("an answer").header {
                Header::Said { ok: false, text } => break text,
                _ => continue,
            }
        };
        assert!(said.contains("Files of this computer"), "{said}");
        assert_eq!(calls_of(&calls, "Page.navigate").len(), 1);
        // A mouse event that is not one, a key that is not one: refused, and the person is told.
        window.link.send(&mouse("dragged", 1.0, 1.0, 0, 0)).expect("sent");
        let said = loop {
            match window.messages.recv_timeout(Duration::from_secs(3)).expect("an answer").header {
                Header::Said { ok: false, text } => break text,
                _ => continue,
            }
        };
        assert!(said.contains("no such mouse event"), "{said}");
        window.link.close();
        served.join().expect("over");
    }

    #[test]
    fn what_the_agent_does_while_a_window_looks_is_told_to_it_with_the_ring_where_it_clicked() {
        let calls: Calls = Arc::default();
        let host = host_of(pretend_page(calls.clone()));
        let (window, served) = open(&host, (640, 400));
        next_frame(&window);
        // A command of the agent that is going on, and then done.
        lock(&host.log).begin();
        let agent = |window: &Window, want_busy: bool| {
            let until = Instant::now() + Duration::from_secs(5);
            while Instant::now() < until {
                if let Ok(Message { header: Header::Agent { busy, lines, ring }, .. }) = window.messages.recv_timeout(Duration::from_millis(100))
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

    #[test]
    fn the_tabs_and_where_the_page_is_are_told_and_a_selection_can_be_asked_for() {
        let calls: Calls = Arc::default();
        let host = host_of(pretend_page(calls.clone()));
        let (window, served) = open(&host, (640, 400));
        let mut tabs = None;
        let mut state = None;
        let until = Instant::now() + Duration::from_secs(5);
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
        let until = Instant::now() + Duration::from_secs(5);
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
        assert!(gate.offer(Shot { jpeg: vec![1], ack: Some(10) }, now).is_some());
        assert!(gate.offer(Shot { jpeg: vec![2], ack: Some(20) }, now).is_none());
        assert!(gate.offer(Shot { jpeg: vec![3], ack: Some(30) }, now).is_none());

        let acks = drain_session_acks(Some("S-old"), &mut gate);
        assert_eq!(acks, vec![("S-old".to_string(), 20), ("S-old".to_string(), 30)]);
        assert!(gate.ack(now + FRAME_GAP).is_none(), "nothing from the old session remains held in the reset gate");
    }

    #[test]
    fn input_and_navigation_sent_right_after_a_tab_switch_reach_the_new_tab() {
        let calls: Calls = Arc::default();
        let recorded = calls.clone();
        let (cdp, _thread) = crate::browser::tests::pretend_browser(move |asked| {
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

        let until = Instant::now() + Duration::from_secs(5);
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
}
