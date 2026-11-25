//! The card of the windows that the agent looks at while it works with a computer (his A1105): a few small pictures at the top of the Thread, one for each window, as Cursor shows them.
//!
//! It is made of one thing: the pictures that the agent's own calls of computer use bring, the very ones that the row `Using computer` shows (`rich::computer_notes`). Cursio takes no picture of
//! the screen for it and asks for no permission: a card that showed the screen live would be a second use of the screen, and nobody asked for that. The model comes first and has no window in it:
//! which picture is of which window, which frames stand and in what order, and when they go. Then the feed, which reads the conversation's rows and hands the card the pictures it has not seen.

use super::*;

/// How many windows the card shows at once. A fifth window that is looked at takes the place of the one that was looked at longest ago, so the card never grows past four pictures.
pub(super) const MOST_FRAMES: usize = 4;

/// How long a frame stays when its window gets no new picture: the agent has gone on to another window or another job, and a picture that old says little of how the window looks now.
/// Half a minute, as his A1105 says it.
pub(super) const FRAME_LIFE: Duration = Duration::from_secs(30);

/// What a picture is OF: the window it shows, which two pictures of one window share (`key`), and the words that stand over it (`caption`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Of {
    pub key: String,
    pub caption: String,
}

/// What the call that brought a picture tells of the window the picture is of. A call that names a window by its number (`window: 12`, as Cursio's own tools of the screen take it) is that
/// window, whatever else it names, and the card says `Window 12`; a call that names an app is the front window of that app, told by the app's name alone (Cursor words a window that has no
/// title the same way); a call that names no window at all is ONE frame for the whole call, under what the row's own note says of its picture (`chat_tools::screenshot_caption`). No call
/// says the title of a window, so none is told: a title that was guessed would be a fact that the card made up.
pub(super) fn of_call(title: &str, args: Option<&str>) -> Of {
    let told = |key: &str| args.and_then(|args| chat_tools::arg_of(args, key)).map(str::trim).filter(|value| !value.is_empty());
    if let Some(window) = told("window") {
        let caption = match window.parse::<u32>() {
            Ok(number) => tr_f!("Window {number}", number = number),
            Err(_) => window.to_string(),
        };
        return Of { key: format!("w:{window}"), caption };
    }
    if let Some(app) = told("app") {
        return Of { key: format!("a:{}", app.to_lowercase()), caption: app.to_string() };
    }
    Of { key: format!("t:{title}"), caption: chat_tools::screenshot_caption(args).to_string() }
}

/// One window of the card: what its picture is of, the file that holds the picture (the one that the row of its call shows) and when it was taken in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub of: Of,
    pub picture: PathBuf,
    at: Instant,
}

/// The windows that the agent has looked at lately, the one looked at last first.
#[derive(Debug, Default)]
pub(super) struct Card {
    frames: Vec<Frame>,
    /// The pictures that were taken in, by the call that brought each and the file that holds it. The log is read again whenever it changes, so a picture is told of many times: one that was
    /// taken in already is no new picture, and neither moves a frame to the front nor brings back a card that was closed.
    taken: HashSet<(String, PathBuf)>,
    /// The calls of this turn that had ended when they were read, whether or not they brought a picture: a call that waits behind a long one is read again with it, and its picture
    /// (a file that the disk is asked about) is not looked at a second time.
    judged: HashSet<String>,
    /// The row where the turn began that the log was last read in (`ChatLog::run_start`): a turn that begins is known by this moving.
    turn: usize,
    /// How far the log has been read: every row before it is either read or was told before this turn, and the first call that was still at work when the rows were last read is where the next
    /// reading starts, so that a call that ends after a later one is still taken in.
    from: usize,
}

impl Card {
    /// The frames that stand now, the one in front first.
    pub(super) fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// Takes in the picture that the call `call` brought, `picture`, of the window `of`, at `now`. It becomes the frame of its window, in front of the others, and takes the place of the
    /// picture that the window had; with four windows already in the card the one that was looked at longest ago goes. A picture that was taken in before changes nothing, and a card that
    /// was closed comes back with this one alone. Whether the card changed.
    pub(super) fn feed(&mut self, call: &str, of: Of, picture: PathBuf, now: Instant) -> bool {
        if !self.taken.insert((call.to_string(), picture.clone())) {
            return false;
        }
        self.frames.retain(|frame| frame.of.key != of.key);
        self.frames.insert(0, Frame { of, picture, at: now });
        self.frames.truncate(MOST_FRAMES);
        true
    }

    /// Lets go of the frames whose window has had no new picture for longer than `FRAME_LIFE` at `now`. Whether any went.
    pub(super) fn expire(&mut self, now: Instant) -> bool {
        let before = self.frames.len();
        self.frames.retain(|frame| now.saturating_duration_since(frame.at) <= FRAME_LIFE);
        self.frames.len() != before
    }

    /// The close of the card: it is gone until the next picture of a window comes, and then it holds that picture alone. Whether there was a card.
    pub(super) fn dismiss(&mut self) -> bool {
        let had = !self.frames.is_empty();
        self.frames.clear();
        had
    }

    /// The end of a turn: nothing of it is kept, not the frames and not what was taken in. Whether there was a card.
    pub(super) fn end_turn(&mut self) -> bool {
        let had = !self.frames.is_empty();
        self.frames.clear();
        self.taken.clear();
        self.judged.clear();
        had
    }

    /// Reads the conversation as it stands at `now` and takes in what is new in it. While no turn is at work (or the program has ended) there is no card and nothing is taken in, and the rows
    /// that stand are marked as read, so that a turn which begins later reads from where they end. A turn that begins starts with nothing. Within a turn, every call of computer use that has
    /// ended and brought a picture feeds the card once; a call still at work is left until it ends. Whether the card changed.
    pub(super) fn take(&mut self, log: &chat::ChatLog, now: Instant) -> bool {
        let len = log.items.len();
        if log.working.is_none() || log.over {
            self.from = len;
            return self.end_turn();
        }
        let start = log.run_start();
        let mut changed = false;
        if start != self.turn {
            self.turn = start;
            self.from = start;
            changed |= self.end_turn();
        }
        changed |= self.expire(now);
        let mut open = len;
        for (at, item) in log.items.iter().enumerate().skip(self.from.max(start)) {
            let Item::Tool(tool) = item else { continue };
            if tool.state == ToolState::Running {
                open = open.min(at);
            } else if self.judged.insert(tool.id.clone())
                && let Some((of, picture)) = brought(tool)
            {
                changed |= self.feed(&tool.id, of, picture, now);
            }
        }
        self.from = open;
        changed
    }
}

/// What a call of computer use that has ended brought for the card: the window it is of and the file of the picture that its row shows (the last of the four the row draws). Nothing for a call
/// that is no computer use, one that printed no picture, and one whose picture is no file of this computer: such a picture is not fetched, and the row shows it as a quiet line.
fn brought(tool: &Tool) -> Option<(Of, PathBuf)> {
    if !chat_tools::computer_use(&tool.title) {
        return None;
    }
    let address = tool.details.iter().filter_map(|line| if let Detail::Output(text) = line { pictures::picture_line(text) } else { None }).take(pictures::MOST).last()?;
    let pictures::Prose::File(path) = pictures::prose_of(address) else { return None };
    Some((of_call(&tool.title, tool.args.as_deref()), path))
}

impl ChatView {
    /// Hands the card what the conversation has brought since it was last looked at: called as the conversation changes, so the card is made from the data and never from the drawing of a row.
    pub(super) fn feed_computer_card(&mut self, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        if self.computer_card.take(log, widgets::now()) {
            cx.notify();
        }
    }
}
