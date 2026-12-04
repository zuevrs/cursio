use super::cli::{Agent, Backlog, MOST_QUEUED, end_group, start_agent};
use super::*;

// ---- asking an agent which sessions it has --------------------------------------------------
//
// `cursio acp --list -- AGENT` starts the agent as a chat would, says `initialize`, and, when the agent says it lists
// its sessions (`sessionCapabilities.list`), asks `session/list` for the folder, page after page, and prints what it
// said as one JSON array on its standard output. Where there is nothing to print for a reason, the array is empty and
// the reason is on the error output. Everything that decides is in `Lister`, which has no process and no clock.

/// How many sessions are kept, at the most.
const MOST: usize = 200;
/// How many pages are asked for, at the most: an agent that does not keep to the folder it is asked about may have far
/// more sessions than the project has.
const MOST_PAGES: usize = 30;
/// How long the agent has, all in all. Whoever asks from outside ends it sooner (half a minute for a program that is
/// asked in the background, two minutes for one that a click asked for), and this is what is left of an agent that
/// nobody ends.
const WITHIN: Duration = Duration::from_secs(150);
/// The longest title that is kept.
const TITLE: usize = 160;
/// What is said of an agent that has no `sessionCapabilities.list`. It is no fault: such an agent keeps no list to ask for, so the window
/// (`asked::keep`) takes this sentence for an empty answer and not for a failure that a retry could mend (build164 s7).
pub const NO_LIST: &str = "this agent does not list its sessions (it has no sessionCapabilities.list)";

/// A session as the agent lists it (`SessionInfo`), and how it is gone back to: what the agent said, as it said it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub session_id: String,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// As the agent wrote it: a time in ISO 8601.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// The method that goes back to it: `session/load` where the agent can (it tells what was said), else `session/resume`.
    pub resume: String,
}

/// Whether the words are what an agent has for an id of a session: what `--resume` takes, and no more.
pub fn usable_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

/// Words of an agent as one line of plain text: a control character (an escape, a bell, a line break) and a blank are
/// both a break between words, and the words are joined by one blank. What an agent says is shown in a card and printed
/// on an error output that is read back as its last line, so it is never more than a line and acts on nothing. A character that turns a line
/// round (an override, an isolate: `wire::is_turning`) is no word and no break, and is left out, so the line reads from the left as it is.
fn one_line(words: &str) -> String {
    crate::wire::without_turning(words).split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A title in one line of at most so many characters; none where it has no words.
fn title_of(words: &str) -> Option<String> {
    let line = words.lines().map(one_line).find(|line| !line.is_empty())?;
    if line.chars().count() <= TITLE {
        return Some(line);
    }
    let mut cut = crate::graphemes::head(&line, TITLE - 1).to_string();
    cut.truncate(cut.trim_end().len());
    cut.push('\u{2026}');
    Some(cut)
}

/// One page of what an agent answered to `session/list`: the sessions that can be gone back to (an id of the kind
/// `--resume` takes, and a folder that is a full path), each with `resume` as the way back, and the cursor of the next
/// page when there is one. A session with no title or no time is one all the same.
pub(super) fn page_of(result: &Value, resume: &str) -> (Vec<Listed>, Option<String>) {
    let sessions = result
        .get("sessions")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|session| {
                    let id = text(session, "sessionId")?;
                    let cwd = text(session, "cwd")?;
                    // OpenCode 2 lists the sessions of its helpers beside the person's own: the person made none of them and cannot go back to one.
                    if child::is_listed_helper(session) {
                        return None;
                    }
                    if !usable_id(id) || !crate::os_paths::is_rooted(cwd) {
                        return None;
                    }
                    Some(Listed {
                        session_id: id.to_string(),
                        cwd: cwd.to_string(),
                        title: text(session, "title").and_then(title_of),
                        updated_at: text(session, "updatedAt").map(str::trim).filter(|time| !time.is_empty()).map(str::to_string),
                        resume: resume.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let next = text(result, "nextCursor").filter(|cursor| !cursor.is_empty()).map(str::to_string);
    (sessions, next)
}

/// Whether a folder that a session says it was in is the project's, or in it. An agent may keep to the folder it is
/// asked about or not, so this is asked of what it says either way.
pub(super) fn in_project(roots: &[PathBuf], cwd: &str) -> bool {
    let Some(cwd) = crate::sessions::collapsed(Path::new(cwd)) else { return false };
    roots.iter().any(|root| crate::os_fs::is_within(&cwd, root))
}

/// The days between 1970-01-01 and a day of the calendar that is the one we use (the Gregorian), for a month from 1 to 12.
fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    // The year starts in March, so that the day that is added to a leap year is the last of it.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let in_era = year - era * 400;
    let in_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let days = in_era * 365 + in_era / 4 - in_era / 100 + in_year;
    era * 146_097 + days - 719_468
}

/// Seconds since 1970 of a time in ISO 8601 (`2025-10-29T14:22:15Z`, with a fraction of a second, with a zone as
/// `+02:00`, or a day alone, which is its midnight); none for words that are not one.
pub fn seconds_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, clock) = match text.split_once(['T', 't', ' ']) {
        Some((date, clock)) => (date, Some(clock)),
        None => (text, None),
    };
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    // Years that a calendar has: more would be a number that wraps in what is done with it.
    if parts.next().is_some() || !(0..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut seconds = days_since_1970(year, month, day) * 86_400;
    if let Some(clock) = clock {
        let (hours, zone) = match clock.find(['Z', 'z', '+', '-']) {
            Some(at) => (&clock[..at], &clock[at..]),
            None => (clock, ""),
        };
        let mut parts = hours.split(':');
        let hour: i64 = parts.next()?.parse().ok()?;
        let minute: i64 = parts.next()?.parse().ok()?;
        let second: i64 = parts.next().unwrap_or("0").split('.').next()?.parse().ok()?;
        if parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
            return None;
        }
        seconds += hour * 3600 + minute * 60 + second;
        if let Some(sign) = zone.chars().next().filter(|sign| matches!(sign, '+' | '-')) {
            let zone = &zone[1..];
            let (hours, minutes) = match zone.split_once(':') {
                Some(both) => both,
                None if zone.len() == 4 && zone.is_ascii() => zone.split_at(2),
                None => (zone, "0"),
            };
            let (hours, minutes) = (hours.parse::<i64>().ok()?, minutes.parse::<i64>().ok()?);
            if !(0..=99).contains(&hours) || !(0..=99).contains(&minutes) {
                return None;
            }
            let offset = hours * 3600 + minutes * 60;
            seconds -= if sign == '-' { -offset } else { offset };
        } else if !matches!(zone, "" | "Z" | "z") {
            return None;
        }
    }
    Some(seconds)
}

/// The newest first. A session with no time (or one that is not read as a time) comes after those that have one, and
/// those that tie are in the order of their ids, so that the order is the same every time it is asked for.
pub(super) fn newest_first(list: &mut [Listed]) {
    let at = |session: &Listed| session.updated_at.as_deref().and_then(seconds_of);
    list.sort_by(|a, b| at(b).cmp(&at(a)).then_with(|| a.session_id.cmp(&b.session_id)));
}

// ---- what is said and answered ---------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// `initialize` was sent, and is waited for.
    Init(u64),
    /// A page was asked for.
    Page(u64),
    Over,
}

/// The conversation of `--list`, as messages come: what is to be sent in answer, and in the end what is to be printed.
pub(super) struct Lister {
    cwd: String,
    roots: Vec<PathBuf>,
    ids: u64,
    step: Step,
    resume: &'static str,
    kept: Vec<Listed>,
    pages: usize,
    /// The cursor of the page that was asked for last.
    cursor: Option<String>,
    /// Why there is nothing, or less than there may be.
    why: Option<String>,
    /// The name of the agent when its card says it keeps its sessions in files (`knowing`): a list that cannot be made says so in its name.
    files: Option<&'static str>,
    /// The agent is omp in its own rpc mode, which answers `initialize` in words that are not the protocol's: no list can come of it.
    rpc: bool,
}

impl Lister {
    pub(super) fn new(cwd: &Path) -> Lister {
        let mut roots = vec![cwd.to_path_buf()];
        // The agents say where they were as the system tells them: through a link or not, it is the project.
        if let Ok(real) = crate::os_fs::canonical(cwd)
            && real != cwd
        {
            roots.push(real);
        }
        Lister {
            cwd: cwd.to_string_lossy().into_owned(),
            roots,
            ids: 0,
            step: Step::Over,
            resume: "session/load",
            kept: Vec::new(),
            pages: 0,
            cursor: None,
            why: None,
            files: None,
            rpc: false,
        }
    }

    /// The first thing to say: `initialize`, as a chat says it, with nothing that the agent could ask of this.
    pub(super) fn begin(&mut self) -> String {
        self.ids += 1;
        self.step = Step::Init(self.ids);
        request(
            self.ids,
            "initialize",
            json!({
                "protocolVersion": PROTOCOL,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                "clientInfo": {"name": "cursio", "title": "Cursio", "version": env!("CARGO_PKG_VERSION")},
            }),
        )
    }

    /// The card of the agent that `command` starts is asked what it keeps its sessions in, for the words of a list that cannot be made: an
    /// agent that keeps them in files has no list over the protocol, and says that in its own name (the card's, never omp's for another's).
    pub(super) fn knowing(mut self, command: &[String]) -> Lister {
        let card = crate::vendors::acp_vendor(command, "", false);
        self.files = card.filter(|card| card.keeps_local_session_files).map(|card| card.display_name);
        // omp that is started in its own protocol, in either mode of it (`omp_mode`), is not asked over ACP.
        self.rpc = card.is_some_and(|card| card.id == crate::vendors::VendorId::Omp) && super::omp_mode::is_rpc(command);
        self
    }

    /// Why an agent that keeps its sessions in files has no list: the card's facts, as a sentence. None for an agent whose card does not say so.
    fn keeps_files(&self) -> Option<String> {
        self.files.map(|who| format!("{who} keeps its sessions in files; it has no list over ACP"))
    }

    pub(super) fn over(&self) -> bool {
        self.step == Step::Over
    }

    /// What the agent said, and the lines that are to be said to it in answer.
    pub(super) fn hear(&mut self, message: Message) -> Vec<String> {
        match message {
            // Nothing is there to be asked: an agent that asks for a permission or a file waits for ever otherwise.
            Message::Request { id, .. } => vec![refuse(&id, NO_SUCH_METHOD, "cursio is only asking which sessions there are")],
            Message::Notice { .. } => Vec::new(),
            Message::Response { id, result } => match (self.step, id.as_u64()) {
                (Step::Init(want), Some(got)) if want == got => self.initialized(result),
                (Step::Page(want), Some(got)) if want == got => self.page(result),
                _ => Vec::new(),
            },
        }
    }

    fn stop(&mut self, why: String) -> Vec<String> {
        self.why = Some(one_line(&why));
        self.step = Step::Over;
        Vec::new()
    }

    fn initialized(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let result = match result {
            Ok(result) => result,
            // Omp in its rpc mode does not speak the protocol, so it answers `initialize` with an error that says nothing; what is true of it
            // is the card's (a start of another agent that failed is told as it failed).
            Err(failure) => {
                let files = self.keeps_files().filter(|_| self.rpc);
                return self.stop(files.unwrap_or_else(|| format!("it would not start: {}", failure.said())));
            }
        };
        let version = result.get("protocolVersion").and_then(Value::as_u64);
        if version != Some(PROTOCOL) {
            return self.stop(match version {
                // fix125: the name that a person looks up, and Cursio for `this`.
                Some(other) => format!("the agent speaks version {other} of the Agent Client Protocol; Cursio speaks {PROTOCOL}"),
                None => "the agent did not say which version of the Agent Client Protocol it speaks".to_string(),
            });
        }
        let can = result.get("agentCapabilities").unwrap_or(&Value::Null);
        let sessions = can.get("sessionCapabilities");
        let has = |name: &str| sessions.and_then(|sessions| sessions.get(name)).is_some_and(|one| !one.is_null());
        if !has("list") {
            let said = self.keeps_files().unwrap_or_else(|| NO_LIST.to_string());
            return self.stop(said);
        }
        self.resume = if can.get("loadSession").and_then(Value::as_bool).unwrap_or(false) {
            "session/load"
        } else if has("resume") {
            "session/resume"
        } else {
            return self.stop("this agent lists its sessions, and cannot go back to one (no loadSession, no session/resume)".to_string());
        };
        self.ask_page(None)
    }

    fn ask_page(&mut self, cursor: Option<String>) -> Vec<String> {
        self.ids += 1;
        self.step = Step::Page(self.ids);
        self.pages += 1;
        let mut params = json!({"cwd": self.cwd});
        if let Some(cursor) = &cursor {
            params["cursor"] = json!(cursor);
        }
        self.cursor = cursor;
        vec![request(self.ids, "session/list", params)]
    }

    fn page(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let result = match result {
            Ok(result) => result,
            Err(failure) => {
                let said = failure.said();
                let wants_signing_in = failure.wants_signing_in();
                return self.stop(if wants_signing_in { format!("it wants you signed in: {said}") } else { format!("it would not list its sessions: {said}") });
            }
        };
        let (sessions, next) = page_of(&result, self.resume);
        for session in sessions {
            let seen = self.kept.iter().any(|kept| kept.session_id == session.session_id);
            if !seen && self.kept.len() < MOST && in_project(&self.roots, &session.cwd) {
                self.kept.push(session);
            }
        }
        match next {
            // A cursor that is the one that was just used would ask for the same page for ever.
            Some(next) if self.kept.len() < MOST && self.pages < MOST_PAGES && self.cursor.as_deref() != Some(next.as_str()) => {
                self.ask_page(Some(next))
            }
            _ => {
                self.step = Step::Over;
                Vec::new()
            }
        }
    }

    /// The agent ended before it was done, with this code if it had one, and what it said on its error output.
    pub(super) fn gone(&mut self, code: Option<i32>, log: &[String]) {
        if self.over() {
            return;
        }
        let mut why = match code {
            Some(code) => format!("the agent ended (exit code {}) before it said which sessions it has", crate::acp::exit_words(code)),
            None => "the agent ended before it said which sessions it has".to_string(),
        };
        if let Some(last) = log.iter().rev().find(|line| !line.trim().is_empty()) {
            why.push_str(&format!(": {}", crate::graphemes::head(last.trim(), 200)));
        }
        self.stop(why);
    }

    /// No answer in the time there is.
    pub(super) fn timed_out(&mut self, within: Duration) {
        if !self.over() {
            self.stop(format!("the agent did not answer in {}", crate::elapsed::span(within.as_secs())));
        }
    }

    /// What is printed: the sessions of the project, the newest first, and why there are none or fewer.
    pub(super) fn finish(mut self) -> (Vec<Listed>, Option<String>) {
        newest_first(&mut self.kept);
        (self.kept, self.why)
    }
}

// ---- the world -------------------------------------------------------------------------------

/// `cursio acp --list`.
pub(super) fn run(options: Options) -> i32 {
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(Backlog::new(MOST_QUEUED));
    let program = options.command[0].clone();
    // The adapter of an agent that goes through a package is put on this computer first, as a Thread's start does it, and a person at a
    // terminal who waits for it is told on the error output (never on the output, which is the sessions as JSON). Where that install failed for
    // a cause that `npx` would meet again, the list ends here with the reason and does not start the agent: it would wait for `npx` to say it.
    if let Some(code) = quiet::make_ready_on_stderr(&options.command) {
        return code;
    }
    let agent = match start_agent(&options.command, &options.cwd, &tx, &backlog) {
        Ok(agent) => agent,
        Err(error) => {
            eprintln!("cursio: acp: cannot run {program}: {}", crate::io_words::why(&error));
            return if error.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 };
        }
    };
    super::cli::AGENT.store(agent.pid, Ordering::Relaxed);
    // Windows has no SIGHUP and meets Ctrl-C and a closed console as events: nothing is registered there until M4, so the program is ended as it is.
    #[cfg(unix)]
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only calls what is safe in one.
        unsafe {
            libc::signal(signal, super::cli::ended_by as *const () as libc::sighandler_t);
        }
    }
    let (sessions, why) = gather(Lister::new(&options.cwd).knowing(&options.command), agent, &rx, &backlog, WITHIN);
    let json = serde_json::to_string(&sessions).unwrap_or_else(|_| "[]".to_string());
    let _ = writeln!(std::io::stdout(), "{json}");
    if let Some(why) = why {
        eprintln!("cursio: acp --list: {why}");
    }
    0
}

/// Runs `command` in `cwd` directly (without spawning an intermediate `cursio acp --list` binary) and returns the sessions it
/// reports over ACP `session/list` within `within`.
pub fn list_within(command: &[String], cwd: &Path, within: Duration) -> Result<Vec<Listed>, String> {
    if command.is_empty() {
        return Err("missing agent command".to_string());
    }
    let mut command = command.to_vec();
    if !command[0].contains('/')
        && let Some(path) = crate::agents::find(&command[0], &crate::agents::search_dirs())
    {
        command[0] = path.to_string_lossy().into_owned();
    }
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(Backlog::new(MOST_QUEUED));
    let deadline = Instant::now() + within;
    let agent = loop {
        match start_agent(&command, cwd, &tx, &backlog) {
            Ok(agent) => break agent,
            Err(error)
                if matches!(
                    error.raw_os_error(),
                    Some(libc::ETXTBSY | libc::EMFILE | libc::ENFILE | libc::EAGAIN | libc::ENOMEM | libc::EINTR)
                ) && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(format!("cannot run {}: {}", command[0], crate::io_words::why(&error))),
        }
    };
    let rest = deadline.saturating_duration_since(Instant::now());
    let (sessions, why) = gather(Lister::new(cwd).knowing(&command), agent, &rx, &backlog, rest);
    if sessions.is_empty()
        && let Some(why) = why
    {
        return Err(why);
    }
    Ok(sessions)
}

/// Asks the agent that runs for the sessions of the folder, until it has said which it has, it has ended, or `within` is over,
/// and ends it. What is said to it is written from a thread of its own (`Agent::to`): an agent that sends thousands of
/// requests and never reads what it is answered with fills its pipe, and a write that waited for room would hold up the
/// clock with it, and the agent would be left running until whoever asked gave up on it.
fn gather(mut lister: Lister, agent: Agent, rx: &mpsc::Receiver<Ev>, backlog: &Backlog, within: Duration) -> (Vec<Listed>, Option<String>) {
    let _ = agent.to.send(lister.begin());
    let until = Instant::now() + within;
    let mut said_last: Vec<String> = Vec::new();
    let mut gone = false;
    while !lister.over() {
        let Some(wait) = until.checked_duration_since(Instant::now()) else {
            lister.timed_out(within);
            break;
        };
        let heard = rx.recv_timeout(wait);
        if let Ok(ev) = &heard {
            backlog.taken(ev);
        }
        match heard {
            Ok(Ev::Agent(message)) => {
                for line in lister.hear(message) {
                    let _ = agent.to.send(line);
                }
            }
            Ok(Ev::Log(line)) => {
                said_last.push(line);
                if said_last.len() > 6 {
                    said_last.remove(0);
                }
            }
            Ok(Ev::Gone(code)) => {
                gone = true;
                lister.gone(code, &said_last);
            }
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => lister.gone(None, &said_last),
        }
    }

    // It has said what it had: it is ended, and that is waited for a moment.
    let Agent { pid, to, .. } = agent;
    drop(to);
    if gone {
        // It ended by itself: what it left running is not left (a child of it may have held its pipes, as it ended).
        // The agent's group is ours to end; asking after it only asks whether anyone of it is left.
        if crate::os_process::is_group_alive(pid) {
            let _ = crate::os_process::kill_hard_group(pid);
        }
    } else {
        end_group(pid, rx);
    }
    lister.finish()
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod windows_paths_tests;
#[cfg(test)]
mod opencode_children_tests;
#[cfg(test)]
mod text_folding_tests;
pub(super) mod quiet;
#[cfg(test)]
mod tests {
    use super::*;

    fn heard(value: Value) -> Message {
        parse(&value.to_string()).expect("a message")
    }

    fn session(id: &str, cwd: &str, title: Option<&str>, time: Option<&str>) -> Value {
        let mut value = json!({"sessionId": id, "cwd": cwd});
        if let Some(title) = title {
            value["title"] = json!(title);
        }
        if let Some(time) = time {
            value["updatedAt"] = json!(time);
        }
        value
    }

    fn listed(id: &str, time: Option<&str>) -> Listed {
        Listed {
            session_id: id.into(),
            cwd: "/work/app".into(),
            title: None,
            updated_at: time.map(str::to_string),
            resume: "session/load".into(),
        }
    }

    #[test]
    fn a_time_in_iso_8601_is_the_seconds_since_1970() {
        assert_eq!(seconds_of("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds_of("2000-01-01T00:00:00Z"), Some(946_684_800));
        // A leap day, and the day after it.
        assert_eq!(seconds_of("2024-02-29T12:00:00Z"), Some(1_709_208_000));
        assert_eq!(seconds_of("2024-03-01T00:00:00Z"), Some(1_709_251_200));
        assert_eq!(seconds_of("2025-10-29T14:22:15Z"), Some(1_761_747_735));
        // A fraction of a second is let go; the zone moves the time to UTC, in either way of writing it.
        assert_eq!(seconds_of("2025-10-29T14:22:15.987Z"), Some(1_761_747_735));
        assert_eq!(seconds_of("2025-10-29T16:22:15+02:00"), Some(1_761_747_735));
        assert_eq!(seconds_of("2025-10-29T09:22:15-0500"), Some(1_761_747_735));
        assert_eq!(seconds_of("2025-10-29T14:22:15"), Some(1_761_747_735));
        assert_eq!(seconds_of("2025-10-29 14:22:15Z"), Some(1_761_747_735));
        // A day alone is its midnight.
        assert_eq!(seconds_of("2025-10-29"), Some(1_761_696_000));
        // Before 1970 is below nought.
        assert_eq!(seconds_of("1969-12-31T23:59:59Z"), Some(-1));
    }

    #[test]
    fn words_that_are_no_time_are_none() {
        for words in ["", "yesterday", "2025-13-01T00:00:00Z", "2025-10-32", "2025-10-29T25:00:00Z", "2025-10-29T14:22:15Q", "1761747735", "2025-10"] {
            assert_eq!(seconds_of(words), None, "{words}");
        }
    }

    #[test]
    fn a_zone_that_is_not_digits_is_no_time_and_does_not_end_the_program() {
        // A zone of four bytes is read as `hhmm` and cut at the second: in these that is the middle of a letter.
        for words in ["2025-10-29T14:22:15+1\u{e9}1", "2025-10-29T09:22:15-\u{20ac}1", "2025-10-29T14:22:15+\u{e9}\u{e9}"] {
            assert_eq!(seconds_of(words), None, "{words}");
        }
        // One such time among the sessions of an agent does not take the others with it: they are still put in order.
        let mut list = vec![listed("odd", Some("2025-10-29T14:22:15+1\u{e9}1")), listed("new", Some("2025-10-29T14:22:15Z")), listed("old", Some("2025-10-28T14:22:15Z"))];
        newest_first(&mut list);
        assert_eq!(list.iter().map(|session| session.session_id.as_str()).collect::<Vec<_>>(), ["new", "old", "odd"]);
    }

    #[test]
    fn a_title_has_no_control_characters_for_a_terminal_or_a_card_to_act_on() {
        assert_eq!(title_of("Fix the \u{1b}[31mbuild\u{7}").as_deref(), Some("Fix the [31mbuild"));
        assert_eq!(title_of("\u{1b}]0;owned\u{7}Then this").as_deref(), Some("]0;owned Then this"));
        assert_eq!(title_of("tab\tand\rcarriage\u{85}return").as_deref(), Some("tab and carriage return"));
        // A line of nothing else is no line: the next one is the title, and where there is none, there is no title.
        assert_eq!(title_of("\u{1b}\u{7}\r\nThe real one").as_deref(), Some("The real one"));
        assert_eq!(title_of("\u{1b}\u{7}\r").as_deref(), None);
    }

    #[test]
    fn a_time_with_a_year_or_a_zone_that_no_calendar_or_clock_has_is_no_time() {
        assert_eq!(seconds_of("99999999999999999-01-01"), None);
        assert_eq!(seconds_of("2025-10-29T14:22:15+99999999999999999:00"), None);
        assert_eq!(seconds_of("2025-10-29T14:22:15+02:100"), None);
        // What is one still is: a zone is taken off, and the years of a calendar are all there.
        assert_eq!(seconds_of("2025-10-29T14:22:15+02:00"), seconds_of("2025-10-29T12:22:15Z"));
        assert!(seconds_of("0000-01-01").is_some() && seconds_of("9999-12-31T23:59:59Z").is_some());
    }

    #[test]
    fn why_an_agent_would_not_list_is_one_line_however_many_it_said_it_in() {
        // What is printed for the reason is read back as its last line: an error of several lines (a stack) must not make that
        // the line of a stack, nor carry what a terminal would act on.
        let mut lister = Lister::new(Path::new("/work/app"));
        let asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}}}));
        let id = asked[0]["id"].as_u64().unwrap();
        let details = "Error: boom\n    at list (agent.js:1:1)\n\u{1b}[31mat main\u{1b}[0m";
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": details}}})));
        assert_eq!(
            lister.finish().1.as_deref(),
            Some("it would not list its sessions: Internal error (Error: boom at list (agent.js:1:1) at main)")
        );
        // What the agent wrote on its error output before it ended is one line too.
        let mut lister = Lister::new(Path::new("/work/app"));
        lister.begin();
        lister.gone(Some(1), &["\u{1b}[31mfatal:\u{1b}[0m no token\u{7}".to_string()]);
        assert_eq!(lister.finish().1.as_deref(), Some("the agent ended (exit code 1) before it said which sessions it has: [31mfatal: [0m no token"));
    }

    #[test]
    fn a_page_has_the_sessions_that_can_be_gone_back_to_and_where_the_next_page_is() {
        let result = json!({
            "sessions": [
                session("s1", "/work/app", Some("Implement the list"), Some("2025-10-29T14:22:15Z")),
                // No title and no time: a session all the same.
                session("s2", "/work/app/src", None, None),
                // Not told of: no id, an id that cannot be typed, a folder that is no full path, no folder.
                {"cwd": "/work/app"},
                session("a b", "/work/app", None, None),
                session("s3", "app", None, None),
                {"sessionId": "s4"},
                // A title that is many lines, and long, is one line of at most so many characters.
                session("s5", "/work/app", Some("\n  First   line \nsecond line"), Some("  ")),
            ],
            "nextCursor": "page-2",
        });
        let (sessions, next) = page_of(&result, "session/resume");
        assert_eq!(next.as_deref(), Some("page-2"));
        let ids: Vec<&str> = sessions.iter().map(|session| session.session_id.as_str()).collect();
        assert_eq!(ids, ["s1", "s2", "s5"]);
        assert_eq!(sessions[0].title.as_deref(), Some("Implement the list"));
        assert_eq!(sessions[0].updated_at.as_deref(), Some("2025-10-29T14:22:15Z"));
        assert_eq!(sessions[0].resume, "session/resume");
        assert_eq!((sessions[1].title.clone(), sessions[1].updated_at.clone()), (None, None));
        assert_eq!(sessions[2].title.as_deref(), Some("First line"));
        assert_eq!(sessions[2].updated_at, None, "a time of blanks is no time");

        let long = "word ".repeat(100);
        let (sessions, _) = page_of(&json!({"sessions": [session("s6", "/work/app", Some(&long), None)]}), "session/load");
        let title = sessions[0].title.clone().expect("a title");
        assert_eq!(title.chars().count(), TITLE);
        assert!(title.ends_with('\u{2026}'));

        // No cursor, or one that is empty, is the last page; so is an answer that has no sessions at all.
        assert_eq!(page_of(&json!({"sessions": [], "nextCursor": ""}), "session/load"), (Vec::new(), None));
        assert_eq!(page_of(&json!({}), "session/load"), (Vec::new(), None));
    }

    #[test]
    fn a_session_is_the_projects_when_it_was_in_the_project_or_in_a_folder_of_it() {
        let roots = vec![PathBuf::from("/work/app")];
        assert!(in_project(&roots, "/work/app"));
        assert!(in_project(&roots, "/work/app/"));
        assert!(in_project(&roots, "/work/app/src/deep"));
        // Another project that begins with the same letters is another project.
        assert!(!in_project(&roots, "/work/app2"));
        assert!(!in_project(&roots, "/work"));
        assert!(!in_project(&roots, "/elsewhere/app"));
        assert!(!in_project(&roots, "app"));
        let both = vec![PathBuf::from("/tmp/app"), PathBuf::from("/private/tmp/app")];
        assert!(in_project(&both, "/private/tmp/app/src"));
    }

    #[test]
    fn the_newest_is_first_and_what_has_no_time_is_last() {
        let mut list = vec![
            listed("d", None),
            listed("b", Some("2025-10-29T14:22:15Z")),
            listed("a", Some("2025-10-29T14:22:15Z")),
            listed("e", Some("not a time")),
            listed("c", Some("2025-10-30T08:00:00+03:00")),
            listed("f", Some("2024-01-01")),
        ];
        newest_first(&mut list);
        let ids: Vec<&str> = list.iter().map(|session| session.session_id.as_str()).collect();
        // c is the 30th, 5 a.m. UTC; a and b tie, by id; f is a year before; and what has no time, d and e, by id.
        assert_eq!(ids, ["c", "a", "b", "f", "d", "e"]);
    }

    /// What `Lister` says to the agent, as the lines of JSON that they are.
    fn said_to_agent(lines: Vec<String>) -> Vec<Value> {
        lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
    }

    fn up(lister: &mut Lister, capabilities: Value) -> Vec<Value> {
        let hello = said_to_agent(vec![lister.begin()]);
        assert_eq!(hello[0]["method"], "initialize");
        assert!(hello[0]["params"]["clientCapabilities"].get("elicitation").is_none(), "nothing is there to be asked");
        said_to_agent(lister.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {
            "protocolVersion": 1,
            "agentCapabilities": capabilities,
        }}))))
    }

    #[test]
    fn two_pages_are_asked_for_one_after_the_other_and_what_is_not_the_projects_is_left_out() {
        let mut lister = Lister::new(Path::new("/work/app"));
        let asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}}}));
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["method"], "session/list");
        assert_eq!(asked[0]["params"], json!({"cwd": "/work/app"}), "the first page has no cursor");
        let id = asked[0]["id"].as_u64().unwrap();
        let more = said_to_agent(lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {
            "sessions": [
                session("old", "/work/app", Some("Old"), Some("2025-10-01T10:00:00Z")),
                // An agent that does not keep to the folder it was asked about.
                session("other", "/work/another", Some("Another project"), Some("2025-10-29T10:00:00Z")),
            ],
            "nextCursor": "p2",
        }}))));
        assert!(!lister.over());
        assert_eq!(more[0]["method"], "session/list");
        assert_eq!(more[0]["params"], json!({"cwd": "/work/app", "cursor": "p2"}), "the cursor is the one it gave");
        let id = more[0]["id"].as_u64().unwrap();
        let end = lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {
            "sessions": [
                session("new", "/work/app/src", Some("New"), Some("2025-10-20T10:00:00Z")),
                session("old", "/work/app", Some("Old, said again"), Some("2025-10-01T10:00:00Z")),
                session("bare", "/work/app", None, None),
            ],
        }})));
        assert!(end.is_empty());
        assert!(lister.over(), "no cursor is the end");
        let (sessions, why) = lister.finish();
        assert_eq!(why, None);
        let ids: Vec<&str> = sessions.iter().map(|session| session.session_id.as_str()).collect();
        assert_eq!(ids, ["new", "old", "bare"], "the newest first, what has no time last, no one twice, nothing of the other project");
        assert_eq!(sessions[1].title.as_deref(), Some("Old"), "what was said first stays");
        assert!(sessions.iter().all(|session| session.resume == "session/load"));
    }

    #[test]
    fn an_agent_that_can_only_resume_is_told_so_in_each_session() {
        let mut lister = Lister::new(Path::new("/work/app"));
        let asked = up(&mut lister, json!({"sessionCapabilities": {"list": {}, "resume": {}}}));
        let id = asked[0]["id"].as_u64().unwrap();
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {"sessions": [session("s", "/work/app", None, None)]}})));
        let (sessions, _) = lister.finish();
        assert_eq!(sessions[0].resume, "session/resume");
        let printed = serde_json::to_value(&sessions).unwrap();
        assert_eq!(printed, json!([{"sessionId": "s", "cwd": "/work/app", "resume": "session/resume"}]), "a missing title and time are not printed");
    }

    #[test]
    fn at_most_a_hundred_sessions_are_kept_and_a_cursor_that_does_not_move_is_not_followed_for_ever() {
        let mut lister = Lister::new(Path::new("/work/app"));
        let mut asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}}}));
        let mut pages = 0;
        while !lister.over() {
            pages += 1;
            let id = asked[0]["id"].as_u64().unwrap();
            let sessions: Vec<Value> = (0..40).map(|n| session(&format!("s{pages}-{n}"), "/work/app", None, None)).collect();
            asked = said_to_agent(lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {"sessions": sessions, "nextCursor": format!("p{}", pages + 1)}}))));
        }
        assert_eq!(pages, 5, "five pages of 40 fill it up");
        assert_eq!(lister.finish().0.len(), MOST);

        let mut lister = Lister::new(Path::new("/work/app"));
        let mut asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}}}));
        let mut pages = 0;
        while !lister.over() {
            pages += 1;
            let id = asked[0]["id"].as_u64().unwrap();
            asked = said_to_agent(lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {"sessions": [], "nextCursor": "same"}}))));
            assert!(pages < 10, "it asked and asked");
        }
        assert_eq!(pages, 2, "the second time the cursor is the one that was used, and it is the end");
    }

    #[test]
    fn an_agent_that_does_not_list_or_cannot_go_back_is_not_asked_and_says_why() {
        let mut lister = Lister::new(Path::new("/work/app"));
        assert!(up(&mut lister, json!({"loadSession": true})).is_empty());
        assert!(lister.over());
        let (sessions, why) = lister.finish();
        assert!(sessions.is_empty());
        assert!(why.expect("a reason").contains("does not list"));

        let mut lister = Lister::new(Path::new("/work/app"));
        assert!(up(&mut lister, json!({"sessionCapabilities": {"list": {}}})).is_empty());
        assert!(lister.finish().1.expect("a reason").contains("cannot go back"));

        // `null` is not a capability.
        let mut lister = Lister::new(Path::new("/work/app"));
        assert!(up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": null}})).is_empty());
        assert!(lister.finish().1.expect("a reason").contains("does not list"));
    }

    /// What `cursio acp --list` says of the agent that `line` starts, when the agent said what is given here (nothing, or `capabilities`).
    fn why_of(line: &str, capabilities: Option<Value>) -> String {
        let command: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        let mut lister = Lister::new(Path::new("/work/app")).knowing(&command);
        match capabilities {
            Some(capabilities) => assert!(up(&mut lister, capabilities).is_empty()),
            // What omp in its rpc mode does with the `initialize` of the protocol (the real run of 2026-10-28): an error that is a plain
            // string, and so says nothing of its own (`it failed`).
            None => {
                lister.begin();
                lister.hear(heard(json!({"id": 1, "type": "response", "command": "initialize", "success": false, "error": "Unknown command: initialize"})));
            }
        }
        let (sessions, why) = lister.finish();
        assert!(sessions.is_empty(), "{line}");
        why.unwrap_or_else(|| panic!("{line}: no reason"))
    }

    #[test]
    fn an_agent_that_keeps_its_sessions_in_files_and_has_no_list_says_so_in_its_own_name() {
        // The real run: omp in its rpc mode said `it would not start: it failed` and nothing of what is true, that it keeps its sessions in
        // files and has no `session/list` to ask. The words are the card's: the same for omp's other mode, which does speak the protocol.
        let said = "omp keeps its sessions in files; it has no list over ACP";
        assert_eq!(why_of("omp --mode rpc", None), said);
        assert_eq!(why_of("/opt/bin/omp --mode=rpc --cwd x", None), said);
        // fix187: the mode with the questions of omp's tools (`--mode rpc-ui`) is the same protocol, and its line is read as the first one is.
        assert_eq!(why_of("omp --mode rpc-ui", None), said);
        assert_eq!(why_of("/opt/bin/omp --mode=rpc-ui --cwd x", None), said);
        assert_eq!(why_of("omp acp", Some(json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}))), said);
        // The name is the card's, never omp's: each agent that keeps its sessions in files says its own, and one that does not has the words of
        // the protocol (Gemini, Grok and dsh keep none that Cursio knows; Cursor Agent and OpenCode say what they have over the protocol).
        for id in crate::vendors::VendorId::ALL {
            let card = id.spec();
            let why = why_of(card.binaries[0], Some(json!({"loadSession": true})));
            if card.keeps_local_session_files {
                assert_eq!(why, format!("{} keeps its sessions in files; it has no list over ACP", card.display_name), "{}", card.key);
            } else {
                assert!(why.contains("does not list its sessions (it has no sessionCapabilities.list)"), "{}: {why}", card.key);
            }
        }
        // An agent that is not on a card has the words of the protocol, and so has one that cannot be started: it is no agent without a list.
        assert!(why_of("some-other-agent --acp", Some(json!({"loadSession": true}))).contains("does not list its sessions"));
        let mut lister = Lister::new(Path::new("/work/app")).knowing(&["claude".to_string()]);
        lister.begin();
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "Internal error"}})));
        assert_eq!(lister.finish().1.as_deref(), Some("it would not start: Internal error"), "a start that failed is told as it was");
        // Omp's rpc mode that answers with a protocol error of its own is not hidden either: only the mode that has no protocol is a list that
        // cannot be.
        let mut lister = Lister::new(Path::new("/work/app")).knowing(&["omp".to_string(), "acp".to_string()]);
        lister.begin();
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "no model"}})));
        assert_eq!(lister.finish().1.as_deref(), Some("it would not start: no model"));
    }

    #[test]
    fn what_goes_wrong_is_said_in_words_and_what_was_found_before_it_stays() {
        // Another version of the protocol.
        let mut lister = Lister::new(Path::new("/work/app"));
        lister.begin();
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 2}})));
        assert!(lister.finish().1.expect("a reason").contains("version 2"));

        // `initialize` refused.
        let mut lister = Lister::new(Path::new("/work/app"));
        lister.begin();
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32603, "message": "no model"}})));
        assert!(lister.finish().1.expect("a reason").contains("no model"));

        // Signing in is wanted, in either way of saying it.
        for failure in [json!({"code": -32000, "message": "Authentication required"}), json!({"code": -32603, "message": "please authenticate"})] {
            let mut lister = Lister::new(Path::new("/work/app"));
            let asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}}}));
            let id = asked[0]["id"].as_u64().unwrap();
            lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "error": failure})));
            let (sessions, why) = lister.finish();
            assert!(sessions.is_empty());
            assert!(why.expect("a reason").contains("signed in"));
        }

        // A second page that fails: the first page's sessions are kept, and the reason is said.
        let mut lister = Lister::new(Path::new("/work/app"));
        let asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}}}));
        let id = asked[0]["id"].as_u64().unwrap();
        let more = said_to_agent(lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {"sessions": [session("s", "/work/app", None, None)], "nextCursor": "p2"}}))));
        let id = more[0]["id"].as_u64().unwrap();
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "invalid cursor"}})));
        let (sessions, why) = lister.finish();
        assert_eq!(sessions.len(), 1);
        assert!(why.expect("a reason").contains("invalid cursor"));

        // The agent ends before it says, with what it said on its error output; or it is not answered in time.
        let mut lister = Lister::new(Path::new("/work/app"));
        lister.begin();
        lister.gone(Some(3), &["boom: out of memory".to_string(), String::new()]);
        let why = lister.finish().1.expect("a reason");
        assert!(why.contains("exit code 3") && why.contains("boom: out of memory"), "{why}");
        let mut lister = Lister::new(Path::new("/work/app"));
        lister.begin();
        lister.timed_out(Duration::from_secs(30));
        assert!(lister.finish().1.expect("a reason").contains("30s"));
    }

    #[test]
    fn what_the_agent_asks_meanwhile_is_refused_and_what_it_says_in_passing_is_let_go() {
        let mut lister = Lister::new(Path::new("/work/app"));
        lister.begin();
        let answered = said_to_agent(lister.hear(heard(json!({"jsonrpc": "2.0", "id": 7, "method": "session/request_permission", "params": {}}))));
        assert_eq!(answered[0]["id"], 7);
        assert_eq!(answered[0]["error"]["code"], NO_SUCH_METHOD);
        assert!(lister.hear(heard(json!({"jsonrpc": "2.0", "method": "session/update", "params": {}}))).is_empty());
        // An answer to something that was not asked is not what it is waited for.
        assert!(lister.hear(heard(json!({"jsonrpc": "2.0", "id": 99, "result": {}}))).is_empty());
        assert!(!lister.over());
    }

    #[test]
    fn a_failure_with_the_letters_of_auth_inside_another_word_is_not_a_wish_to_be_signed_in() {
        let failure = |code: i64, message: &str| Failure { code, message: message.to_string(), data: None };
        for (code, message) in [
            (-32000, "anything at all"),
            (-32603, "Authentication required"),
            (-32603, "please authenticate"),
            (-32603, "401 Unauthorized"),
            (-32603, "OAuth token expired"),
            (-32603, "not authenticated, run /login"),
            (-32603, "re-authenticate (auth: expired)"),
        ] {
            assert!(failure(code, message).wants_signing_in(), "{message}");
        }
        for message in ["could not read the author's notes", "the authority of the file", "authors.txt is missing", "no model", "", "cauthion"] {
            assert!(!failure(-32603, message).wants_signing_in(), "{message}");
        }
        // The lister says what it was, and what it was not.
        let mut lister = Lister::new(Path::new("/work/app"));
        let asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}}}));
        let id = asked[0]["id"].as_u64().unwrap();
        lister.hear(heard(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "could not read author.json"}})));
        let why = lister.finish().1.expect("a reason");
        assert!(why.starts_with("it would not list its sessions") && !why.contains("signed in"), "{why}");
    }

    #[test]
    fn a_folder_that_climbs_out_of_the_project_by_dots_is_not_the_projects() {
        let roots = [PathBuf::from("/work/app")];
        assert!(in_project(&roots, "/work/app/src") && in_project(&roots, "/work/app/a/../src"));
        assert!(!in_project(&roots, "/work/app/../../etc") && !in_project(&roots, "/work/app/../other") && !in_project(&roots, "/elsewhere"));
    }

    #[cfg(unix)]
    #[test]
    fn an_agent_that_sends_thousands_of_requests_and_never_reads_does_not_hold_up_the_asking() {
        // Ten thousand requests, each refused, and the refusals are far more than the pipe it does not read holds.
        let script = r#"i=0; while [ $i -lt 10000 ]; do echo "{\"jsonrpc\":\"2.0\",\"id\":$((i + 100)),\"method\":\"fs/read_text_file\",\"params\":{}}"; i=$((i + 1)); done; exec sleep 30"#;
        let (tx, rx) = mpsc::channel();
        let backlog = std::sync::Arc::new(Backlog::new(MOST_QUEUED));
        let command = ["sh".to_string(), "-c".to_string(), script.to_string()];
        let agent = start_agent(&command, &std::env::temp_dir(), &tx, &backlog).unwrap();
        let (over, done) = mpsc::channel();
        std::thread::spawn(move || {
            let began = Instant::now();
            let (sessions, why) = gather(Lister::new(&std::env::temp_dir()), agent, &rx, &backlog, Duration::from_secs(2));
            let _ = over.send((sessions, why, began.elapsed()));
        });
        let (sessions, why, took) = done.recv_timeout(crate::testkit::slack_for(Duration::from_secs(30))).expect("answering a request waited for the agent to read it");
        assert!(sessions.is_empty());
        assert!(why.expect("a reason").contains("did not answer in 2s"));
        assert!(took < Duration::from_secs(15), "{took:?}");
    }

    #[test]
    fn the_flag_is_taken_with_the_agent_after_it_and_not_with_what_it_would_make_no_sense_for() {
        let args = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        let options = parse_args(&args(&["--list", "--cwd", "/tmp", "--", "agent", "acp"]), false, false, 80).expect("options");
        assert!(options.list);
        assert_eq!(options.command, ["agent", "acp"]);
        assert!(!parse_args(&args(&["--cwd", "/tmp", "--", "agent"]), false, false, 80).expect("options").list);
        for other in [&["--prompt", "hi"][..], &["--once"][..], &["--resume", "abc"][..]] {
            let mut words = vec!["--list"];
            words.extend_from_slice(other);
            words.extend(["--", "agent"]);
            let error = parse_args(&args(&words), false, false, 80).expect_err("an error");
            assert!(error.contains("--list"), "{error}");
        }
    }

    #[test]
    fn cursor_agent_opencode_and_pi_session_list_shapes_and_two_hundred_session_pagination_work() {
        // Cursor Agent and OpenCode advertise `loadSession: true` + `sessionCapabilities: { list: {}, resume: {} }`
        // and paginate with `nextCursor` (base64-encoded JSON in OpenCode). Verify 200 sessions across 4 pages of 50.
        let mut lister = Lister::new(Path::new("/work/app"));
        let mut asked = up(&mut lister, json!({"loadSession": true, "sessionCapabilities": {"list": {}, "resume": {}}}));
        let mut pages = 0;
        while !lister.over() {
            pages += 1;
            let id = asked[0]["id"].as_u64().unwrap();
            let sessions: Vec<Value> = (0..50)
                .map(|n| {
                    session(
                        &format!("ses_{pages}_{n:02}"),
                        "/work/app",
                        Some(&format!("Task {pages}-{n}")),
                        Some("2026-10-16T01:00:00.000Z"),
                    )
                })
                .collect();
            let cursor = if pages < 6 { Some(format!("eyJwYWdlIjole319_{pages}")) } else { None };
            asked = said_to_agent(lister.hear(heard(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "sessions": sessions, "nextCursor": cursor }
            }))));
        }
        assert_eq!(pages, 4, "four pages of 50 fill the 200-session cap");
        let (listed, why) = lister.finish();
        assert!(why.is_none());
        assert_eq!(listed.len(), 200);
        assert_eq!(listed[0].session_id, "ses_1_00");
        assert_eq!(listed[0].resume, "session/load");
        assert_eq!(listed[199].session_id, "ses_4_49");

        // Pi (`pi-acp`) advertises `loadSession: true` without `sessionCapabilities.list` and is cleanly reported as not listing via ACP. (A lister
        // that is not told which agent it asks has the words of the protocol; one that knows pi says the card's, in `an_agent_that_keeps_its_sessions...`.)
        let mut pi_lister = Lister::new(Path::new("/work/app"));
        assert!(up(&mut pi_lister, json!({"loadSession": true, "mcpCapabilities": {"http": false, "sse": false}})).is_empty());
        assert!(pi_lister.over());
        let (pi_sessions, pi_why) = pi_lister.finish();
        assert!(pi_sessions.is_empty());
        assert!(pi_why.expect("pi reason").contains("does not list"));
    }
}
