//! The picture that an answer names, looked at without opening it: where the pointer comes to rest on the chip of a picture of the project (or on the link that names one), or the keyboard comes to it,
//! a card hangs from the chip with the picture, where it is and what it weighs (`1200 x 800 · 234 KB`). A press still opens the picture, as it did. The card goes when the pointer leaves the chip, when
//! Escape is pressed, when the keyboard leaves the chip, when the Thread is another one, and when the list is moved by a hand.
//!
//! NOTHING is read until a person has asked for the card: drawing a chip asks the disk nothing. The ask is a pointer that has been still on the chip for `REST` (a pointer that passes over brings no card) or
//! the keyboard coming to it. Then the file is looked at on a thread of the disk's own (`vet`), with no more than the window already holds a picture to: the file lies below the Thread's folder
//! BY WHAT THE DISK SAYS (a link that leaves the folder is not followed, a share or a device is never asked), it is a plain file of at most `MOST_FILE_BYTES` that begins as a picture does, and its header does not
//! say more than is decoded (`MOST_HEADER_SIDE`, `MOST_MOVING_PIXELS`). Only a picture that passed is drawn, and it is drawn through the bounded cache of pictures at the size of the card, so that
//! no picture stays held for having been looked at. What a late reading says of a card that was put away, or of another Thread, is let go (`Peek::turn`).

use super::*;
use gpui_kit::{Anchor, Bounds, MouseMoveEvent, Pixels, ScrollEvent, Subscription, Task, anchored, canvas, deferred, point};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How long the pointer has to be still on a chip before the card comes: a pointer that passes over a chip on its way to something else brings none.
pub(super) const REST: Duration = Duration::from_millis(350);

/// How many chips keep an ear for the keyboard at the most; the ones that are drawn make theirs again.
const MOST_EARS: usize = 256;

/// How many pictures keep what they were when they were last looked at.
const MOST_STAMPS: usize = 32;

/// The gap between the chip and its card, in points.
const HANG: f32 = 4.0;

/// How tall the card is at the most, picture and words: the room that decides whether it hangs over the chip or under it.
const CARD_HIGH: f32 = 290.0;

/// Whether the file at `path` is one that a card may be made for, by its ending: the pictures that an agent takes (`is_picture`). The disk is not asked.
pub(super) fn is_worth_a_look(path: &Path) -> bool {
    is_picture(path)
}

/// A picture that a chip or a link names, as the card is made for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    /// Where the file is, as the words of the answer and the Thread's folder say.
    pub path: PathBuf,
    /// The folder of the Thread: the file has to be below it.
    pub root: Arc<PathBuf>,
    /// What the card says of where it is: the path below the folder.
    pub place: String,
}

impl Target {
    pub(super) fn new(path: &Path, root: &Arc<PathBuf>) -> Self {
        let place = path.strip_prefix(root.as_path()).unwrap_or(path).display().to_string();
        Self { path: path.to_path_buf(), root: root.clone(), place }
    }
}

/// What a file was when its picture was last looked at: how long it was, and when it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    len: u64,
    written: Option<SystemTime>,
}

impl Stamp {
    fn of(meta: &std::fs::Metadata) -> Self {
        Self { len: meta.len(), written: meta.modified().ok() }
    }
}

/// What the disk says of a picture that was asked for: the file that is read (the real one, a link is no longer a link), what it weighs and how big its picture is.
#[derive(Clone, Debug)]
pub(super) struct Info {
    pub path: PathBuf,
    pub bytes: u64,
    pub pixels: Option<(u32, u32)>,
    pub stamp: Stamp,
}

/// Why a file is not shown as a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// It is not there any more.
    Gone,
    /// It is not below the Thread's folder, by its words or by where a link of it leads.
    Outside,
    /// It is on a share or a device of another computer: it is never asked about.
    Far,
    /// Its ending says a picture and it is none (a folder, a pipe, a pointer of Git LFS, a page that was saved under that name).
    NotAPicture,
    /// The file is longer than a picture is read from (`MOST_FILE_BYTES`).
    TooBig,
    /// Its header says more than is decoded.
    TooLarge,
}

/// Whether the words of a path say a place on another computer, whatever system they are asked on: a share (`\\host\share`, `//host/share`) or a device (`\\.\pipe\x`, `\\?\GLOBALROOT\x`). The system's own
/// reading of it (`os_fs::is_far`) is the second word, where the system knows such a path.
fn says_far(path: &Path) -> bool {
    let text = path.to_string_lossy();
    let verbatim_disk = text.strip_prefix(r"\\?\").is_some_and(|rest| matches!(rest.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic()));
    ((text.starts_with(r"\\") || text.starts_with("//")) && !verbatim_disk) || crate::os_fs::is_far(path)
}

/// Looks at the file of a picture that is asked for, and says whether it may be drawn and what it is. It runs on a thread of the disk's own and is the ONE place that decides: the words of the path
/// are judged first, and nothing is asked of the disk about a path that is no picture's name, is on another computer, or is not below the folder.
pub(super) fn vet(root: &Path, path: &Path) -> Result<Info, Why> {
    if !is_worth_a_look(path) {
        return Err(Why::NotAPicture);
    }
    if says_far(path) || says_far(root) {
        return Err(Why::Far);
    }
    if !crate::os_fs::is_within(path, root) {
        return Err(Why::Outside);
    }
    // Where the file really is: a link below the folder that leads out of it is not followed (it would show a file that the answer never named by a name inside the project), and a path that goes
    // up by `..` and comes back is the place it comes to.
    let Ok(base) = std::fs::canonicalize(root) else { return Err(Why::Outside) };
    let real = match std::fs::canonicalize(path) {
        Ok(real) => real,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(Why::Gone),
        Err(_) => return Err(Why::Outside),
    };
    if crate::os_fs::is_far(&real) || !crate::os_fs::is_within(&real, &base) {
        return Err(Why::Outside);
    }
    let meta = std::fs::metadata(&real).map_err(|_| Why::Gone)?;
    if !meta.is_file() {
        return Err(Why::NotAPicture);
    }
    if meta.len() > crate::picture_cache::MOST_FILE_BYTES {
        return Err(Why::TooBig);
    }
    if !crate::picture_cache::head_is_a_picture(&real) {
        return Err(Why::NotAPicture);
    }
    if crate::picture_cache::file_is_too_big(&real) {
        return Err(Why::TooLarge);
    }
    // `vet` is already the question that the disk's thread is asked (`look_at`), so the head is read here and not through `file_pixels`, which asks the same place again and is told none.
    let pixels = pictures::read_pixels(&real);
    Ok(Info { bytes: meta.len(), pixels, stamp: Stamp::of(&meta), path: real })
}

/// `vet` as the window asks it: on a thread of the disk's own, waited for a blink (`stuck_disk`). None where the disk did not answer in that time: the card is not made for a file that is not known to be there.
fn look_at(root: &Path, path: &Path) -> Option<Result<Info, Why>> {
    #[cfg(test)]
    if let Ok(mut seen) = VETTED.lock() {
        seen.push(path.to_path_buf());
    }
    let (root, asked) = (root.to_path_buf(), path.to_path_buf());
    crate::stuck_disk::looked_in("picture", path, move || vet(&root, &asked))
}

/// What the card says under the picture and its path: the size of the picture in pixels where it is known, and what the file weighs.
pub(super) fn facts_words(info: &Info) -> String {
    let weight = crate::figures::size_words(info.bytes);
    match info.pixels {
        Some((wide, high)) => format!("{wide} \u{d7} {high} \u{b7} {weight}"),
        None => weight,
    }
}

/// Who asked for the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum By {
    /// A pointer that came to rest on the chip.
    Pointer,
    /// The keyboard came to the chip.
    Keys,
}

/// What the card is, once the file was looked at.
enum Look {
    /// The file is being looked at.
    Reading,
    /// The picture and its words.
    Card(Entity<PicturePreview>),
    /// A file that is too much to be drawn here, and says so.
    Note(&'static str, Option<String>),
    /// Nothing to show: a file that is not below the folder, not a picture, or on a disk that did not answer. The chip is as it was.
    Nothing,
}

/// A pointer that is on a chip and has not rested on it yet.
struct Resting {
    target: Target,
    turn: u64,
    /// The wait for the pointer to rest: dropping it is how it is called off.
    _timer: Task<()>,
}

/// A card that was asked for.
struct Asked {
    target: Target,
    how: By,
    turn: u64,
    /// The Thread that the card was asked in; a card of another Thread is put away.
    thread: Option<String>,
    look: Look,
    /// The reading of the file: dropping it is how it is called off.
    _read: Task<()>,
}

#[derive(Default)]
enum Stage {
    #[default]
    Idle,
    Resting(Resting),
    Asked(Asked),
}

/// What the Thread keeps of the card that a chip brings: one card at a time.
#[derive(Default)]
pub(super) struct Peek {
    stage: Stage,
    /// Counts each start and each end of a card. A wait, or a reading, that comes back with an older number is for a card that is gone, and is let go.
    turn: u64,
    /// The chip that is pointed at or has the keyboard, as its last frame drew it: the card hangs from it.
    place: RefCell<Option<(PathBuf, Bounds<Pixels>)>>,
    /// What each picture was when it was last looked at, the oldest first: a file that was written since is read again, and not drawn from what the cache holds.
    stamps: Vec<(PathBuf, Stamp)>,
    /// The ears for the keyboard on each chip that was drawn, by the name of its stop: where it comes and where it goes.
    ears: HashMap<String, (Subscription, Subscription)>,
    /// The chip whose card was put away by a hand (Escape, a press) while the pointer is still on it: it brings no card again until the pointer has left it and come back.
    dismissed: Option<Target>,
}

impl Peek {
    /// Whether a card is asked for, or waited for, for `target`.
    fn is_for(&self, target: &Target) -> bool {
        match &self.stage {
            Stage::Idle => false,
            Stage::Resting(rest) => rest.target == *target,
            Stage::Asked(asked) => asked.target == *target,
        }
    }

    /// Whether the card for `target` was asked for by a pointer.
    fn is_by_pointer_for(&self, target: &Target) -> bool {
        match &self.stage {
            Stage::Idle => false,
            Stage::Resting(rest) => rest.target == *target,
            Stage::Asked(asked) => asked.target == *target && asked.how == By::Pointer,
        }
    }

    /// Whether the chip called `name` has an ear for the keyboard already.
    pub(super) fn listens(&self, name: &str) -> bool {
        self.ears.contains_key(name)
    }

    /// The chip of `path` says where it stands in its last frame: the card hangs from it. A chip that is neither pointed at nor has the keyboard does not say. True where that is not what was kept, so
    /// that the Thread is drawn again at once with the card where it belongs.
    pub(super) fn note_place(&self, path: &Path, bounds: Bounds<Pixels>) -> bool {
        let mut place = self.place.borrow_mut();
        let moved = place.as_ref().is_none_or(|(kept, was)| kept != path || *was != bounds);
        if moved {
            *place = Some((path.to_path_buf(), bounds));
        }
        moved
    }

    /// Notes what `path` is now, and says whether it is not what it was when it was last looked at.
    fn changed_since(&mut self, path: &Path, now: Stamp) -> bool {
        let before = self.stamps.iter().position(|(kept, _)| kept == path).map(|at| self.stamps.remove(at).1);
        self.stamps.push((path.to_path_buf(), now));
        if self.stamps.len() > MOST_STAMPS {
            self.stamps.remove(0);
        }
        before.is_some_and(|before| before != now)
    }

    /// Whether a card is waited for or asked for: the place of its chip is wanted.
    fn is_pending(&self) -> bool {
        !matches!(self.stage, Stage::Idle)
    }

    /// Whether a card is on the screen, or on its way to it (a file is being looked at).
    #[cfg(test)]
    pub(super) fn is_asked(&self) -> bool {
        matches!(self.stage, Stage::Asked(_))
    }

    /// Whether a card with a picture or a word is up.
    #[cfg(test)]
    pub(super) fn is_up(&self) -> bool {
        matches!(&self.stage, Stage::Asked(asked) if matches!(asked.look, Look::Card(_) | Look::Note(..)))
    }

    /// Whether a pointer is on a chip and the card has not come yet.
    #[cfg(test)]
    pub(super) fn is_waiting(&self) -> bool {
        matches!(self.stage, Stage::Resting(_))
    }

    /// The number that the card has now: a reading that comes back with another one is for a card that is gone.
    #[cfg(test)]
    pub(super) fn turn(&self) -> u64 {
        self.turn
    }

    /// What the card of a picture says: its caption, what it says of the file, and whether it says that the file is gone.
    #[cfg(test)]
    pub(super) fn card_words(&self, cx: &App) -> Option<(Option<String>, Option<String>, bool)> {
        let Stage::Asked(asked) = &self.stage else { return None };
        let Look::Card(card) = &asked.look else { return None };
        let card = card.read(cx);
        Some((card.caption.clone(), card.facts.clone(), card.gone))
    }

    /// What the note of a file that is too much to be drawn says.
    #[cfg(test)]
    pub(super) fn note_words(&self) -> Option<&'static str> {
        let Stage::Asked(asked) = &self.stage else { return None };
        match &asked.look {
            Look::Note(words, _) => Some(words),
            _ => None,
        }
    }
}

/// The files that were looked at, in the order they were asked for, for the tests that say that nothing is read before a card is asked for. A test asks about a file of its own folder.
#[cfg(test)]
static VETTED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// How many times the file at `path` was looked at since the program began.
#[cfg(test)]
pub(super) fn vetted(path: &Path) -> usize {
    VETTED.lock().map_or(0, |seen| seen.iter().filter(|each| *each == path).count())
}

impl ChatView {
    /// What names the Thread for the card: its session and its folder. A card made in one Thread is not shown in another.
    fn peek_thread(&self, cx: &App) -> Option<String> {
        self.terminal.read(cx).chat().map(|log| format!("{}|{}", log.session.as_deref().unwrap_or_default(), log.cwd))
    }

    /// The pointer came to the chip of `target` (`inside`) or left it.
    pub(super) fn peek_hover(&mut self, target: &Target, inside: bool, cx: &mut Context<Self>) {
        // A pointer that comes to a chip, or leaves it, makes the next time it rests on it a new one.
        if self.peek.dismissed.as_ref() == Some(target) {
            self.peek.dismissed = None;
        }
        if inside {
            if !self.peek.is_for(target) {
                self.peek_rest(target.clone(), cx);
                // One frame, so that the chip says where it stands while the wait goes on.
                cx.notify();
            }
        } else if self.peek.is_by_pointer_for(target) {
            self.peek_end(cx);
        }
    }

    /// The pointer moved on the chip of `target`: a card that has not come waits for the pointer to be still, so each move begins the wait again.
    pub(super) fn peek_moved(&mut self, target: &Target, cx: &mut Context<Self>) {
        let waiting = match &self.peek.stage {
            Stage::Idle => self.peek.dismissed.as_ref() != Some(target),
            Stage::Resting(rest) => rest.target == *target,
            Stage::Asked(_) => false,
        };
        if waiting {
            self.peek_rest(target.clone(), cx);
        }
    }

    /// Begins the wait for the pointer to rest on the chip of `target`.
    fn peek_rest(&mut self, target: Target, cx: &mut Context<Self>) {
        self.peek.turn += 1;
        let turn = self.peek.turn;
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            this.update(cx, |this, cx| this.peek_rested(turn, cx)).ok();
        });
        self.peek.stage = Stage::Resting(Resting { target, turn, _timer: timer });
    }

    /// The wait of number `turn` is over: the pointer rested, and the card is asked for. A wait that was called off or went on is not.
    fn peek_rested(&mut self, turn: u64, cx: &mut Context<Self>) {
        let Stage::Resting(rest) = &self.peek.stage else { return };
        if rest.turn != turn {
            return;
        }
        let target = rest.target.clone();
        self.peek_ask(target, By::Pointer, cx);
    }

    /// The keyboard came to the chip of `target`. A card that the pointer asked for on the same chip is the keyboard's from here: it stays where the pointer leaves and goes where the keyboard does, and
    /// a pointer that is still waiting to rest on the chip does not bring the card later by its own hand.
    fn peek_keys_came(&mut self, target: &Target, cx: &mut Context<Self>) {
        if let Stage::Asked(asked) = &mut self.peek.stage
            && asked.target == *target
        {
            // The layer listens for the pointer leaving the chip only for a card that the pointer asked for, and it is drawn again to stop.
            asked.how = By::Keys;
            cx.notify();
            return;
        }
        self.peek_ask(target.clone(), By::Keys, cx);
    }

    /// The keyboard left the chip of `target`.
    fn peek_keys_left(&mut self, target: &Target, cx: &mut Context<Self>) {
        if matches!(&self.peek.stage, Stage::Asked(asked) if asked.target == *target && asked.how == By::Keys) {
            self.peek_end(cx);
        }
    }

    /// Asks for the card of `target`: its file is looked at, on a thread of the disk's own, and the card is made of what it says.
    fn peek_ask(&mut self, target: Target, how: By, cx: &mut Context<Self>) {
        self.peek.turn += 1;
        let turn = self.peek.turn;
        let (root, path) = (target.root.clone(), target.path.clone());
        let read = cx.spawn(async move |this, cx| {
            let outcome = cx.background_executor().spawn(async move { look_at(&root, &path) }).await;
            this.update(cx, |this, cx| this.peek_read(turn, outcome, cx)).ok();
        });
        let thread = self.peek_thread(cx);
        self.peek.stage = Stage::Asked(Asked { target, how, turn, thread, look: Look::Reading, _read: read });
        cx.notify();
    }

    /// The file of the card of number `turn` was looked at. A card that was put away since, or was asked for again, is not made.
    fn peek_read(&mut self, turn: u64, outcome: Option<Result<Info, Why>>, cx: &mut Context<Self>) {
        let target = match &self.peek.stage {
            Stage::Asked(asked) if asked.turn == turn => asked.target.clone(),
            _ => return,
        };
        let theme = self.theme;
        let look = match outcome {
            Some(Ok(info)) => {
                // A file that was written since the picture was last drawn from it is drawn from what it is now.
                if self.peek.changed_since(&info.path, info.stamp) {
                    crate::picture_cache::forget(cx, &info.path);
                }
                let (place, facts) = (target.place.clone(), facts_words(&info));
                Look::Card(cx.new(|_| PicturePreview { path: info.path, caption: Some(place), facts: Some(facts), gone: false, theme }))
            }
            Some(Err(Why::Gone)) => {
                let place = target.place.clone();
                Look::Card(cx.new(|_| PicturePreview { path: target.path, caption: Some(place), facts: None, gone: true, theme }))
            }
            Some(Err(Why::TooBig | Why::TooLarge)) => Look::Note(tr!("Too large to preview"), Some(target.place)),
            Some(Err(Why::Outside | Why::Far | Why::NotAPicture)) | None => Look::Nothing,
        };
        if let Stage::Asked(asked) = &mut self.peek.stage {
            asked.look = look;
        }
        cx.notify();
    }

    /// A reading of the file of the card of number `turn` comes now, as the wire of a test says it.
    #[cfg(test)]
    pub(super) fn deliver(&mut self, turn: u64, outcome: Option<Result<Info, Why>>, cx: &mut Context<Self>) {
        self.peek_read(turn, outcome, cx);
    }

    /// Puts the card away, or calls off the wait for it, and says whether there was either. What a late reading says is let go from here on.
    pub(super) fn peek_end(&mut self, cx: &mut Context<Self>) -> bool {
        let had = !matches!(self.peek.stage, Stage::Idle);
        self.peek.stage = Stage::Idle;
        self.peek.turn += 1;
        if had {
            cx.notify();
        }
        had
    }

    /// Puts the card away, or calls off the wait for it, because a hand said so: the chip brings no card again until the pointer has left it and come back (`dismissed`). Says whether there was either.
    pub(super) fn peek_dismiss(&mut self, cx: &mut Context<Self>) -> bool {
        let target = match &self.peek.stage {
            Stage::Idle => None,
            Stage::Resting(rest) => Some(rest.target.clone()),
            Stage::Asked(asked) => Some(asked.target.clone()),
        };
        let had = self.peek_end(cx);
        if had {
            self.peek.dismissed = target;
        }
        had
    }

    /// What Escape does for the card: puts it away and says that it was up, so that the key goes no further. A card that is not on the screen (a wait, a reading, a file that shows nothing) is put away
    /// and the key goes on.
    pub(super) fn close_peek(&mut self, cx: &mut Context<Self>) -> bool {
        let up = matches!(&self.peek.stage, Stage::Asked(asked) if matches!(asked.look, Look::Card(_) | Look::Note(..)));
        let had = self.peek_dismiss(cx);
        up && had
    }

    /// The chip called `name`, which has the stop `handle` (the keyboard may come to it), has its ears made: the card is asked for where the keyboard comes to it, and put away where it goes.
    pub(super) fn peek_watch(&mut self, name: &str, target: &Target, handle: &FocusHandle, window: &mut Window, cx: &mut Context<Self>) {
        if self.peek.ears.contains_key(name) {
            return;
        }
        // The ears of the chips that went with their messages are let go together; the chips that are drawn make theirs again.
        if self.peek.ears.len() >= MOST_EARS {
            self.peek.ears.clear();
        }
        let (came, left) = (target.clone(), target.clone());
        let focused = cx.on_focus(handle, window, move |this, _, cx| this.peek_keys_came(&came, cx));
        let blurred = cx.on_blur(handle, window, move |this, _, cx| this.peek_keys_left(&left, cx));
        self.peek.ears.insert(name.to_string(), (focused, blurred));
    }

    /// The card over the Thread while one is asked for: it hangs from its chip, over it where there is room over it and under it where there is not, and holds nothing of the pointer. It puts itself away
    /// where its chip has lost the pointer, where the Thread is another one, and where a hand moves the list.
    pub(super) fn peek_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Stage::Asked(asked) = &self.peek.stage else { return None };
        let chip = self.peek.place.borrow().as_ref().filter(|(kept, _)| *kept == asked.target.path).map(|(_, bounds)| *bounds);
        let strayed = asked.how == By::Pointer && chip.is_some_and(|chip| !chip.contains(&window.mouse_position()));
        if strayed || asked.thread != self.peek_thread(cx) {
            let view = cx.weak_entity();
            window.defer(cx, move |_, cx| {
                view.update(cx, |this, cx| {
                    this.peek_end(cx);
                })
                .ok();
            });
            return None;
        }
        let card = match &asked.look {
            Look::Card(card) => card.clone().into_any_element(),
            Look::Note(words, place) => self.peek_note(words, place.clone()),
            Look::Reading | Look::Nothing => return None,
        };
        // The chip has not said where it stands yet: the card waits for the frame that draws it.
        let chip = chip?;
        let high = f32::from(window.viewport_size().height);
        let up = f32::from(chip.top()) > CARD_HIGH.min(high / 2.0);
        let (corner, at) = if up { (Anchor::BottomLeft, point(chip.left(), chip.top() - px(HANG))) } else { (Anchor::TopLeft, point(chip.left(), chip.bottom() + px(HANG))) };
        let (view, moved) = (cx.weak_entity(), cx.weak_entity());
        let pointer = asked.how == By::Pointer;
        // The ears of the window while the card is up: a wheel or a pad moves the list under the pointer, and a pointer that leaves the chip leaves the card.
        let ears = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let view = view.clone();
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, cx| {
                    if phase.capture() {
                        view.update(cx, |this, cx| {
                            this.peek_end(cx);
                        })
                        .ok();
                    }
                });
                if pointer {
                    let moved = moved.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase.capture() && !chip.contains(&event.position) {
                            moved
                                .update(cx, |this, cx| {
                                    this.peek_end(cx);
                                })
                                .ok();
                        }
                    });
                }
            },
        )
        .absolute()
        .size_full();
        Some(
            deferred(
                div()
                    .id("chat-peek-layer")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(ears)
                    .child(anchored().anchor(corner).position(at).snap_to_window_with_margin(px(crate::design::SM)).child(named(div().child(card), || "chat-peek".to_string()))),
            )
            .with_priority(crate::layers::Layer::Card.level())
            .into_any_element(),
        )
    }

    /// The card of a file that is too much to be drawn here: what it is, and where it is, in the words of a tip.
    fn peek_note(&self, words: &'static str, place: Option<String>) -> AnyElement {
        let theme = self.theme;
        div()
            .p(px(12.0))
            .child(
                div()
                    .px(px(S2))
                    .py(px(S1))
                    .shaped(Form::Card)
                    .tone(&theme, Tone::Floating)
                    .text_size(px(META))
                    .text_color(dim(theme))
                    .child(SharedString::from(words))
                    .children(place.map(|place| div().max_w(px(280.0)).truncate().child(SharedString::from(place)))),
            )
            .into_any_element()
    }
}

/// The bounds of a chip are reported while it is drawn, if the pointer is on it or the keyboard is: `name`'s stop is `stop`, the picture's place is `path`.
pub(super) fn say_where(path: PathBuf, stop: Option<FocusHandle>, door: WeakEntity<ChatView>) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, cx| {
            let here = bounds.contains(&window.mouse_position()) || stop.as_ref().is_some_and(|stop| stop.is_focused(window));
            if !here {
                return;
            }
            // Only a card that is asked for needs the place; a chip that the pointer crosses is drawn as it was.
            let wanted = door.read_with(&*cx, |this, _| this.peek.note_place(&path, bounds) && this.peek.is_pending()).unwrap_or(false);
            if wanted {
                let door = door.clone();
                window.defer(cx, move |_, cx| {
                    door.update(cx, |_, cx| cx.notify()).ok();
                });
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

#[cfg(test)]
mod tests;
