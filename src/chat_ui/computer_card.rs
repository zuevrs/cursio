//! The card of the windows that the agent looks at while it works with a computer (his A1105): a few small pictures at the top of the Thread, one for each window, as Cursor shows them.
//!
//! It is made of one thing: the pictures that the agent's own calls of computer use bring, the very ones that the row `Using computer` shows (`rich::computer_notes`). Cursio takes no picture of
//! the screen for it and asks for no permission: a card that showed the screen live would be a second use of the screen, and nobody asked for that. This part of the file is the model and has
//! no window in it: which picture is of which window, which frames stand and in what order, and when they go.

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
        had
    }
}
