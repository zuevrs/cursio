//! The card of the windows that the agent looks at while it works with a computer (his A1105): a few small pictures at the top of the Thread, one for each window, as Cursor shows them.
//!
//! It is made of one thing: the pictures that the agent's own calls of computer use bring, the very ones that the row `Using computer` shows (`rich::computer_notes`). Cursio takes no picture of
//! the screen for it and asks for no permission: a card that showed the screen live would be a second use of the screen, and nobody asked for that. The model comes first and has no window in it:
//! which picture is of which window, which frames stand and in what order, and when they go. Then the feed, which reads the conversation's rows and hands the card the pictures it has not seen.

use super::*;
use crate::design::{Form, Shaped};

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
    /// The frames that stand now, the one in front first: what a test reads, where the window draws from `shown`.
    #[cfg(test)]
    pub(super) fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// The frames to draw at `now`: those that stand, less the ones whose half minute is over, so that a frame goes from the window when its time is up even if nothing has read the
    /// conversation since (`expire` takes it out of the model when the rows are next read).
    pub(super) fn shown(&self, now: Instant) -> impl Iterator<Item = &Frame> {
        self.frames.iter().filter(move |frame| now.saturating_duration_since(frame.at) <= FRAME_LIFE)
    }

    /// When the first of the frames to draw at `now` is due to go, if any is: where the window asks to be drawn again.
    pub(super) fn next_to_go(&self, now: Instant) -> Option<Instant> {
        self.shown(now).map(|frame| frame.at + FRAME_LIFE).min()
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

// ---- what the Thread draws of it ----

/// How wide the card is: Cursor's own 240 points, so that a picture in it is 232 across.
const CARD_WIDE: f32 = 240.0;
/// How far the card stands inside the right edge of the column.
const CARD_SIDE: f32 = S3;
/// The room round what a frame holds, and between its words and its picture.
const FRAME_ROOM: f32 = S1;
/// The line of the words over a picture: the sixteen that `THREAD_SMALL` is set on.
const CAPTION_LINE: f32 = 16.0;
/// How tall a picture is at the most. It is fitted into the frame's width and never cropped, so a tall one stands narrower than the frame.
const PICTURE_HIGH: f32 = 150.0;
/// How far a frame stands above the one in front of it (the words' line and the room round it, so that an older frame's words show over the newer one) and to the left of it.
const STEP_UP: f32 = CAPTION_LINE + 2.0 * FRAME_ROOM;
const STEP_LEFT: f32 = S4;
/// The close button: 18 across, hanging 8 out of the top left corner of the oldest frame.
const CLOSE: f32 = 18.0;
const CLOSE_OUT: f32 = S2;

/// How tall the picture of a frame stands for a picture of these pixels: the frame's inner width over its proportions, and no more than `PICTURE_HIGH`.
fn picture_height((width, height): (u32, u32)) -> f32 {
    ((CARD_WIDE - 2.0 * FRAME_ROOM) * height.max(1) as f32 / width.max(1) as f32).min(PICTURE_HIGH)
}

/// How tall a frame is that has a picture of this height: the room round it, the words and the room between them and the picture.
fn frame_height(picture: f32) -> f32 {
    2.0 * FRAME_ROOM + CAPTION_LINE + FRAME_ROOM + picture
}

/// What the card draws of one frame: its place counted from the front, the words over its picture, the file of the picture and how tall the picture stands.
struct Shown {
    at: usize,
    caption: SharedString,
    picture: PathBuf,
    high: f32,
}

/// The stop of the Tab key that is the frame in this place of the card (the front frame is 0), and the one that is the close button. They are named by the place and not by the window, so that the
/// keyboard stays where it is when a new picture takes a frame's place or moves the frames about.
fn frame_stop(at: usize) -> String {
    format!("computer-card-frame-{at}")
}
const CLOSE_STOP: &str = "computer-card-close";

/// One frame of the card, `count` deep in a stack `stack` points tall. Every frame ends where the stack ends, so that an older frame with a taller picture does not show under the one in front of it.
/// A press on it looks at its picture, as a press on the picture of the row does (the one viewer of the window, `ChatView::view_picture`), and the keyboard reaches it with Tab, where Enter presses it.
fn frame_of(shown: &Shown, count: usize, stack: f32, theme: Theme, handle: &FocusHandle, view: &WeakEntity<ChatView>) -> AnyElement {
    let (top, left) = ((count - 1 - shown.at) as f32 * STEP_UP, shown.at as f32 * STEP_LEFT);
    let picture = div()
        .relative()
        .w_full()
        .h(px(shown.high))
        .flex_none()
        .shaped(Form::Chip)
        .overflow_hidden()
        .child(pictures::laid_over(crate::picture_cache::source(shown.picture.clone()), || div().into_any_element()));
    let caption = div()
        .w_full()
        .h(px(CAPTION_LINE))
        .flex_none()
        .px(px(S1))
        .flex()
        .items_center()
        .text_size(px(THREAD_SMALL))
        .line_height(px(CAPTION_LINE))
        .text_color(dim(theme))
        .child(div().flex_1().min_w_0().truncate().child(shown.caption.clone()));
    let frame = div()
        .id(("computer-card-frame", shown.at))
        .absolute()
        .top(px(top))
        .left(px(-left))
        .w_full()
        .h(px(stack - top))
        .flex()
        .flex_col()
        .gap(px(FRAME_ROOM))
        .overflow_hidden()
        .elevated(&theme, design::POP)
        .p(px(FRAME_ROOM))
        // The rows under a frame do not hear the pointer through it, and the wheel still goes to the list.
        .block_mouse_except_scroll();
    let (held, door) = (picture_menu::ThreadPicture::file(shown.picture.clone(), ""), view.clone());
    let frame = crate::controls::key_stop(frame, handle, frame_stop(shown.at), &theme)
        .cursor_pointer()
        .tooltip(widgets::tip(tr!("Open the picture"), None, None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            door.update(cx, |this, cx| this.view_picture(held.clone(), cx)).ok();
        })
        .child(caption)
        .child(picture);
    let at = shown.at;
    named(frame, move || frame_stop(at)).into_any_element()
}

/// A clear layer over the card that tells the Thread whether the pointer is on it, for the close button that shows with the pointer. It paints nothing and takes no press: its hitbox is a
/// normal one, so that the frames under it and the button keep hearing the pointer, and it stands last in the card, over the frames, which hold the pointer back from every box under them. What
/// it says is compared with what the Thread holds at every frame and at every move of the pointer (`cards::pointer_here` does the same for the buttons under a message).
fn pointer_on_card(view: &WeakEntity<ChatView>) -> AnyElement {
    let view = view.clone();
    let check = {
        let view = view.clone();
        std::rc::Rc::new(move |here: bool, cx: &mut App| {
            if view.read_with(cx, |this, _| this.computer_card_hot != here).unwrap_or(false) {
                view.update(cx, |this, cx| {
                    this.computer_card_hot = here;
                    cx.notify();
                })
                .ok();
            }
        })
    };
    gpui_kit::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui_kit::HitboxBehavior::Normal),
        move |_, hitbox, window, cx| {
            let here = hitbox.is_hovered(window);
            if view.read_with(cx, |this, _| this.computer_card_hot != here).unwrap_or(false) {
                let check = check.clone();
                window.defer(cx, move |_, cx| check(here, cx));
            }
            window.on_mouse_event(move |_: &gpui_kit::MouseMoveEvent, phase, window, cx| {
                if phase.bubble() {
                    check(hitbox.is_hovered(window), cx);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Where the row stands over the list when nothing sticks to the top of it: at the top of the column, over the rows.
pub(super) fn at_the_top(row: Div, margin: f32, gutter: f32) -> AnyElement {
    in_column(row).absolute().top_0().left_0().right_0().pl(px(margin + gutter)).pr(px(margin)).into_any_element()
}

/// Where the row stands when the message that is being answered, or the drawer of to-dos, sticks to the top: hung from the foot of that stand (an inset of the whole of its height), so that the
/// card covers neither the words of the message nor the arrow on it, whatever lines they take, and goes up and down with the stand as it comes and goes.
pub(super) fn under_the_stand(row: Div) -> AnyElement {
    row.absolute().left_0().right_0().top(relative(1.0)).into_any_element()
}

impl ChatView {
    /// The card of the windows that the agent looks at, as one row the width of the column with the card at its right: the frames that stand now, the newest in front and the older ones behind it,
    /// each a step higher and further left, and the close button at the corner of the oldest. None where there is nothing to show: no frame, a pane under the width where the Thread has its
    /// room (`narrow::Class::Wide`), or a picture that cannot be read (the row of its call says so in its own words). Where the row stands over the list is `at_the_top` or `under_the_stand`.
    pub(super) fn computer_card_row(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let theme = self.theme;
        let now = widgets::now();
        let room = self.computer_card_on && self.narrow_class() >= narrow::Class::Wide;
        let shown: Vec<Shown> = if room {
            self.computer_card
                .shown(now)
                .filter_map(|frame| Some((frame, pictures::file_pixels(&frame.picture)?)))
                .enumerate()
                .map(|(at, (frame, pixels))| Shown { at, caption: SharedString::from(frame.of.caption.clone()), picture: frame.picture.clone(), high: picture_height(pixels) })
                .collect()
        } else {
            Vec::new()
        };
        // The keyboard on a stop that is not drawn any more (a frame that a newer picture took the place of, a card that was closed, went with the turn or stands in a pane too narrow for it)
        // reaches nothing, and Escape on it would go to the Thread under the card: it goes back to the field.
        let drawn = shown.len();
        let on = |name: &str| self.stop_handle(name, cx).is_focused(window);
        if (drawn..MOST_FRAMES).any(|at| on(&frame_stop(at))) || (drawn == 0 && on(CLOSE_STOP)) {
            let field = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&field, cx));
        }
        if shown.is_empty() {
            return None;
        }
        self.wake_when_a_frame_is_due(now, cx);
        let keyboard = self.computer_card_has_the_keyboard(window, cx);
        let view = cx.entity().downgrade();
        let count = shown.len();
        let slide = (count - 1) as f32 * STEP_LEFT;
        let stack = (count - 1) as f32 * STEP_UP + frame_height(shown[0].high);
        let frames: Vec<AnyElement> = shown.iter().rev().map(|one| frame_of(one, count, stack, theme, &self.stop_handle(&frame_stop(one.at), cx), &view)).collect();
        // The button is a round plate of what floats, so that it reads over a picture and over the list alike; it shows with the pointer on the card or the keyboard in it, over the same tenth of a
        // second as the buttons under an answer (`pointed_fade`), and stays in the layout while it is faded, so that nothing moves for it. The plate is the stop of the Tab key and takes the press,
        // which Enter and Space make as well; the button in it only lies under the pointer, and stands for its look and its tip. The plate hangs over the corner of the oldest frame and shuts the
        // pointer out of it (`occlude`), so that a press on the button closes the card and is not also a press on the picture under it.
        let button = round_button("computer-card-close-button", assets::CLOSE, theme, CLOSE).tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme));
        let plate = div().id("computer-card-close-plate").flex_none().size(px(CLOSE)).elevated(&theme, design::POP).p_0().shaped(Form::Plate);
        let plate = crate::controls::key_stop(plate, &self.stop_handle(CLOSE_STOP, cx), CLOSE_STOP, &theme)
            .occlude()
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_computer_card(window, cx)))
            .child(button);
        let holder = div().id("computer-card-close-holder").absolute().top(px(-CLOSE_OUT)).left(px(-(slide + CLOSE_OUT))).child(named(plate, || CLOSE_STOP.to_string()));
        let holder = pointed_fade("computer-card-close-fade".into(), self.computer_card_hot || keyboard, holder, window, cx);
        let stack = div().relative().w_full().h(px(stack)).flex_none().children(frames).child(holder);
        // The box of the card has the room that its close button hangs in, so that the pointer on its way to the button is still on the card.
        let card = div()
            .relative()
            .flex_none()
            .w(px(CARD_WIDE + slide + CLOSE_OUT))
            .max_w(relative(1.0))
            .pl(px(slide + CLOSE_OUT))
            .pt(px(CLOSE_OUT))
            .child(stack)
            .child(pointer_on_card(&view));
        Some(div().flex().justify_end().px(px(CARD_SIDE)).child(named(card, || "computer-card".to_string())))
    }

    /// The switch of the settings for the card, as it tells a Thread that is open: the card is drawn or left out at once, with no restart. A card that stands when the switch goes off takes its
    /// keyboard back to the field, as one that a turn's end took (`computer_card_layer`).
    pub fn set_computer_card(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.computer_card_on == on {
            return;
        }
        self.computer_card_on = on;
        self.computer_card_hot = false;
        cx.notify();
    }

    /// Whether the card is switched on for this Thread, as the settings last told it: what the tests of the window around it read. Only those tests ask: a method that nobody calls in a build
    /// without them is a fault of `clippy -D warnings`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn shows_computer_card(&self) -> bool {
        self.computer_card_on
    }

    /// Whether the keyboard is on one of the card's stops, a frame or the close button.
    pub(super) fn computer_card_has_the_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.stop_handle(CLOSE_STOP, cx).is_focused(window) || (0..MOST_FRAMES).any(|at| self.stop_handle(&frame_stop(at), cx).is_focused(window))
    }

    /// The close of the card, by its button or by Escape with the keyboard in it: the frames go and the card stays away until a picture that is new comes (`Card::dismiss`). The keyboard that was on
    /// the card goes back to the field. Nothing is asked of the agent, and nothing is thrown away that the rows of its calls show.
    pub(super) fn close_computer_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keyboard = self.computer_card_has_the_keyboard(window, cx);
        if self.computer_card.dismiss() || keyboard {
            self.computer_card_hot = false;
            if keyboard {
                window.focus(&self.focus, cx);
            }
            cx.notify();
        }
    }

    /// Asks for the window to be drawn once more when the first frame that stands is due to go, so that it goes at the time and not at the next thing that moves. One wait is armed for one
    /// time; a run that steps the clock by hand does not wait, it steps.
    fn wake_when_a_frame_is_due(&mut self, now: Instant, cx: &mut Context<Self>) {
        if widgets::step_mode() {
            return;
        }
        let Some(due) = self.computer_card.next_to_go(now) else { return };
        if self.computer_card_wake.as_ref().is_some_and(|(armed, _)| *armed == due) {
            return;
        }
        let wait = due.saturating_duration_since(now) + Duration::from_millis(50);
        self.computer_card_wake = Some((
            due,
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            }),
        ));
    }
}
