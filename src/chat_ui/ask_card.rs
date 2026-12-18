//! The card that asks the user something, and the one line it leaves.
//!
//! One component for every ask: the permission of an agent (`session/request_permission`), the questions it puts one after the other,
//! the forms it fills in, the plan it wants accepted, and the dialog of a session that speaks the pi protocol. It is data in (`Spec`), a
//! draft that is the card's own state (`Draft`), and one thing out (`Act`): it knows nothing of the window that holds it, so any view can
//! draw it from a `Spec` of its own.
//!
//! What it does that the old card did not: a pick on a question that is one of several only SELECTS (the row takes the selected tone and its
//! letter is filled; `Next`, `Submit`, `Continue`, Enter or a second tap on the picked row sends it), but a question that is asked ALONE with
//! choices to pick one of is answered by the pick itself (`Spec::answers_by_pick`: no button for it, no second press), a card that has been
//! answered does not vanish but leaves one quiet line of the conversation,
//! and nothing about it is said twice (no kind label, no pill, no hint line, one `Always allow` and never two). Every row of the list is of
//! one family, the one for words of the user's own too: the field is inside its row, with no box of its own.
//!
//! What is decided here is plain functions with tests (what the buttons are, what a key does, what is sent, what the line says); the
//! drawing is thin.

use super::*;
use crate::controls;
use crate::theme::{HOVER_STEP, PRESSED_STEP, SELECTED_STEP, selected_step};
use crate::design::card as anatomy;
use crate::design::{self, Tone};
use gpui_kit::component::Disableable as _;
use gpui_kit::{ElementId, Stateful};
use std::rc::Rc;
use widgets::Tempo;
use crate::design::{Form, Lit, Shaped};

/// The rows of a card that the keys reach by their own letter: `A` to `Z`, as the questionnaire of Cursor has them. The digits `1` to
/// `9` reach the same rows.
const LETTERS: usize = 26;

/// The most lines of a question that are read before `more`.
const QUESTION_LINES: usize = 3;
/// How many letters of a permission's question are read before `more` (`b223`). What a person is asked to allow is as long as the command, and a
/// clamp of lines would hide the end of a long one in a narrow card and say nothing of it: the head of a permission is cut by letters, with the
/// ellipsis that says so, at the same place in a card of any width.
const PERMISSION_HEAD: usize = 160;
/// How many lines of a command or a change the sunken block shows before `show all`.
pub(super) const CODE_LINES: usize = 6;

/// How tall a row of the card is: one line of its words and the room above and below it (`ROW_PAD`). A row is airy on purpose: it is a band that the pointer lands on, 30 points
/// high, and not a line of a list.
pub(super) const ROW_HEIGHT: f32 = LINE_HEIGHT + 2.0 * ROW_PAD;
/// One line of what a row says: the label of a choice, and a line of the words that are written in the last row.
pub(super) const LINE_HEIGHT: f32 = 18.0;
/// The size of what a row says: the label of a choice and the words that are written in the last row, the smallest of the card's lines (the question over them is the largest).
pub(super) const ROW_TEXT: f32 = THREAD_META;
/// The room above and below the words of a row, and at its two sides: the band of a row is this much wider than its words at each side, and goes `BAND_SPILL` past the
/// padding of the card, so that the tile stands under the first letter of the question.
pub(super) const ROW_PAD: f32 = 6.0;
/// How far the band of a row goes beyond the card's own padding at each side (the padding of a row is `ROW_PAD`, the same, so what is in the row stands where the question does).
const BAND_SPILL: f32 = ROW_PAD;
/// The room between the tile of a row and its words.
const TILE_GAP: f32 = 8.0;
/// The room between one row and the next (`pictures::kept` counts the same two points).
const ROWS_APART: f32 = 2.0;
/// The tile that holds the letter of a row: a square of this many points, the one shape that every row repeats.
const TILE: f32 = 20.0;
/// The size of the letter in its tile.
const TILE_TEXT: f32 = 12.0;
/// How much of the accent the tile of a picked row takes over the card's ground: enough that the tile is seen to be on from across the card (at 0.16 it was a grey with a blue
/// letter), with the letter in the accent itself.
const TILE_TINT: f32 = 0.30;
/// How much of the text's own colour the words of a row that is not picked have: a step under the text, so that the question is the brightest line of the card and a picked row's
/// words, which take all of it, are seen to be the chosen.
const LABEL_SHARE: f32 = 0.86;
/// The size of the question, over its line: the largest of the card's words, in the regular weight as every question of the Thread is read.
const QUESTION_TEXT: f32 = 15.0;
const QUESTION_LINE: f32 = 22.0;
/// The room between the title line and the question under it, in points: the line is the height of its button, which already leaves the words air.
const TITLE_GAP: f32 = 2.0;
/// How many rows of the list show before it scrolls: ten, and half of the next, so that the row that is cut says that there are more under it.
const LIST_SHOWN: f32 = 10.5;
/// How tall the list of rows may be before it scrolls, in points: `LIST_SHOWN` rows and the gaps between them, so that a card of twelve choices keeps its buttons in view.
const LIST_MOST: f32 = LIST_SHOWN * (ROW_HEIGHT + ROWS_APART) - ROWS_APART;
/// The words of the card's title line when the agent has none of its own, or says only that it needs input.
const QUESTIONS: &str = tr_const!("Questions");
/// What a card that asks for a secret says under its question: where the value goes, and that it goes nowhere else.
pub(crate) const SECRET_NOTE: &str = tr_const!("What you type goes to the agent and is kept nowhere else.");

/// The note of a card of a secret that Cursio writes itself (`Shape::path`, the tool `request_secret`): the file that the line goes to, and that the agent is
/// not shown it. It says what is true of this card, which the words of `SECRET_NOTE` are not.
pub(crate) fn secret_to_note(file: &str) -> String {
    tr_f!("What you type is written to {file} in this folder. The agent is not shown it.", file = file)
}

/// The question of the card that asks to sign in, in the window's language: `NAME is not signed in` is how the engine makes it (`acp::who_of_sign_in_question`, and `waiting::Kind` knows
/// the card by those English words, so they are not reworded there), so it is said again from the name in it. A title that is not of that form is the agent's own and stays as it is.
fn said_sign_in_question(title: &str) -> String {
    match crate::acp::who_of_sign_in_question(title) {
        Some(Some(name)) => tr_f!("{name} is not signed in", name = name),
        Some(None) => tr!("The agent is not signed in").to_string(),
        None => title.to_string(),
    }
}

/// The one button of the card that asks to sign in (`Shape::sign_in`): the title says that the agent is not signed in and the button says what to do, so no line says it a third
/// time. There is no button that lets it be: leaving is Escape. The agent's own words are not these; what it said of why is behind `Details`.
pub(crate) const SIGN_IN: &str = tr_const!("Sign in");
/// How many lines the words of the last row grow to before they scroll in it.
pub(super) const FIELD_LINES: usize = 5;
/// What the text area keeps of its own at the left and the right of its words; the row lets it out by as much, so that the words begin where
/// a label does.
pub(super) const FIELD_PAD: f32 = 4.0;
/// The most rows that a card holds. Every row is an element that is built, laid out and painted in each frame, and an agent may offer as many choices
/// as a message can hold (a hundred thousand in a few megabytes, which is seconds for each frame while the card is up): what is past the bound is left
/// out of the card, as the rows of a surface that a program draws are (`tsp_view`), and the line for words of the person's own is still the row after the last.
/// It is as many as the program tells a window of (`chat::MOST_OFFERS`), which says what it leaves out, so that this bound cuts nothing that was told.
pub(super) const MOST_ROWS: usize = crate::chat::MOST_OFFERS;
/// What a window keeps for what is not the card when the card has pictures: the bars and the tabs over the thread, a few lines of the
/// thread, and the field under the card (`room_of`).
const ROOM_KEPT: f32 = 250.0;
/// The least and the most a card with pictures is given of a window, in points: enough for its words, a row or two and its buttons, and
/// not more than a screen of rows would be.
const ROOM_LEAST: f32 = 240.0;
const ROOM_MOST: f32 = 560.0;
/// What the window of the app puts over the thread of a pane, in points: the bar of the tabs (44), the border of the pane's card (1) and its
/// head (36).
const OVER: f32 = 81.0;
/// And what it puts under the pane: the padding of the pane's body (10), the border of its card (1) and the inset of the window (12).
const UNDER: f32 = 23.0;

/// What the card is filled with: the one fill of the blocks round the field (`design::block_fill`), so that the card and the field under it are of one family, a lit surface on the pane
/// (and on the Glass a panel that lets the desktop through). (Raised is the pane itself in a dark scheme: a card of it would not stand off.)
pub(super) fn ground(theme: Theme) -> gpui_kit::Hsla {
    design::block_fill(&theme)
}

/// What a thing on the card is filled with in a state: a step of the text's colour over the card's own ground.
pub(super) fn lit(theme: Theme, step: f32) -> gpui_kit::Hsla {
    mix(ground(theme), theme.text, step)
}

/// How far a file that is dragged over a thing lifts its ground: the design's one wash, 6 per cent of the text, the step of a pointer resting on it.
const DROP_STEP: f32 = crate::theme::HOVER_STEP;

/// What the card of a question that takes files, and the composer's field, are filled with while a file is dragged over them: the ground lifted by
/// `DROP_STEP`. The ground is the field's, so one colour serves both and they cannot drift apart.
pub(super) fn drop_ground(theme: Theme) -> gpui_kit::Hsla {
    lit(theme, DROP_STEP)
}

/// What a thing that takes files is given while a file is dragged over it: its ground lifted (`drop_ground`) and nothing else, so no edge of another colour, no
/// thicker line and nothing that moves.
pub(super) fn dropping(style: StyleRefinement, theme: Theme) -> StyleRefinement {
    style.bg(drop_ground(theme))
}

/// The colour of the ring round the card: the outline of the Thread (`Theme::outline_of`), one solid colour: the edge of the design (7 per
/// cent of the text mixed into the card's own fill) in a Dark look, and in a Light one a line darker than the pane that reads 1.3 : 1
/// against it. The ring is the design's one edge (`Surface::edged`: a point just inside the box, taking no room, as every card has it) in
/// this colour and not in a tone's own, because the card's fill is the field's and no rung of the ladder: where it is hardly a step from
/// the pane's (a Light look) this is the one line that tells the card from the pane under it, and a test holds it to that in every scheme.
pub(super) fn edge(theme: Theme) -> gpui_kit::Hsla {
    design::block_edge(&theme)
}

/// The colour of the ring that the card is drawn with (`frame`): the ring of a card of the table (`design::CARD`), 12 per cent of the text mixed into the card's own fill (30
/// where the system asks for Increase contrast), or the Thread's outline over that fill (`edge`) where that is the stronger line, so that the ring is never fainter than the one
/// the card had: in a Light look the fill is hardly a step from the pane's, and the outline reads 1.3 : 1 against it where 12 per cent reads 1.27 (build168, s9).
pub(super) fn ring(theme: Theme) -> gpui_kit::Hsla {
    let ground = ground(theme);
    let solid = |colour: gpui_kit::Hsla| gpui_kit::Hsla { a: 1.0, ..colour };
    let share = if crate::access::increase_contrast() { design::EDGE_STEP_FIRM } else { design::CARD.edge_mix };
    let table = mix(solid(ground), solid(theme.text), share);
    let outline = edge(theme);
    if crate::theme::contrast(table, ground) >= crate::theme::contrast(outline, ground) { table } else { outline }
}

/// The frame of the card: a card of step 2 with the corner and the room of the anatomy, the parts `GAP` apart, the shadow of a card (the tight one: it docks over the field, and
/// is seen from the pane's own colour) and the ONE ring after it, which takes no room (a border took a point from the padding at every side, and the box that a script reads was
/// inside it). The fill is the field's and no tone of the ladder, so the ring is worked out against that fill and not against the floating tone's (`ring`).
pub(super) fn frame(theme: Theme, id: u64) -> Stateful<Div> {
    div()
        .id(("ask-card", id as usize))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(anatomy::GAP))
        .p(px(anatomy::PAD))
        .shaped(Form::Card)
        .bg(ground(theme))
        .shadow(design::CARD.shadow.of(&theme))
        .edged(ring(theme))
        // A question that asks for permission keeps its colours whatever the look is: the sheet that edits a look says so where it is pressed (`window_spots`).
        .children(crate::window_spots::mark(crate::theme::custom::spots::Owner::Kept))
}

// ---- what the card is told ------------------------------------------------------------------

/// One row to choose from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub label: String,
    /// What it means, in words under the label (quiet).
    pub note: Option<String>,
    /// The agent recommends it.
    pub best: bool,
    /// Which offer of the agent it sends. A row is not always the offer at its place: the select of an extension leaves out the offer
    /// that cancels it, which is the card's own `Skip`.
    pub offer: usize,
}

/// One button of a permission: what it says and which offer of the agent it sends.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verb {
    pub label: String,
    pub offer: usize,
}

/// What stands under the question.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Foot {
    /// Rows to choose from, `Skip` and `Continue`.
    Pick,
    /// A permission: `Reject` and `Allow` send at once; `always` is the one quiet `Always allow` (the agent's own, or Cursio's for the
    /// session: never both), with what it covers for the tip.
    Permit { allow: Verb, reject: Option<Verb>, always: Option<Always> },
}

/// The one quiet `Always allow` of a card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Always {
    /// What it covers, said for its tip.
    pub scope: String,
    /// What it sends: an offer of the agent that says always, or `None` for Cursio's own (the window remembers the kind of call for the
    /// session and sends the plain allow).
    pub offer: Option<usize>,
    /// What it covers in the few words that fit on the button (`edits inside the project`, `` `cargo test` ``): only Cursio's own has them, since
    /// it is the one that knows what it will remember. The agent's own offer keeps its own words, which are the tip.
    pub covers: Option<String>,
}

/// Everything the card draws.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spec {
    /// The ask's own number: what names its controls and tells its elements from another's.
    pub id: u64,
    /// `Subagent` where a child agent asks.
    pub badge: Option<String>,
    pub question: String,
    /// The label the agent put over the question (`Goal`, `Scope`): the card's quiet title, read before the question and not a note under it.
    pub title: Option<String>,
    /// Words that go with the question, quiet.
    pub notes: Vec<String>,
    /// A command or a change, in a sunken block.
    pub code: Vec<Detail>,
    /// The plan that the card asks to approve (`Shape::plan`), set as the Thread sets an answer in a well of its own, in the place of the block.
    pub plan: Option<String>,
    /// Pictures that go with the question or with the call that asks to be allowed: a well between the words and the block or the rows.
    pub pictures: Vec<chat::AskPicture>,
    pub rows: Vec<Choice>,
    pub multi: bool,
    /// How many of the rows of a choice of several must be ticked before the card can be sent (`Shape::fewest`, the agent's `minItems`): 0 where it says none. Read through `fewest_ticks`.
    pub fewest: usize,
    /// The answer may be written: the words that say so, for the field's placeholder and the last row.
    pub other: Option<String>,
    /// Which of how many questions of a set this is, from 0.
    pub step: Option<(usize, usize)>,
    /// The program keeps the answer of this question (`Shape::kept`): a pick goes with words of the user's own, and the questions of a set of
    /// more than one are paged through (`pager`).
    pub kept: bool,
    /// The card is a field of a form that the program pages through (`Shape::paged`): the same pager as a kept set has, with the answers held
    /// by the program until the last field is answered. A pick and words stand in each other's place, as they do in any field of a form, and no
    /// files go with the answers.
    pub paged: bool,
    /// What was chosen of this question when it was answered before (a question that was gone back to), and the words that went with it.
    pub picked: Vec<usize>,
    pub typed: Option<String>,
    /// The files that were attached to this question when it was left (`Shape::files`): the card shows them again (`AskFiles::seeded`).
    pub files: Vec<String>,
    /// How many more wait behind this one.
    pub behind: usize,
    pub foot: Foot,
    /// The call that the permission asks about is a shell command (`shell_words::is_shell`): its buttons say what will happen (`Run`, `Always run`, `Skip`) and not what is allowed.
    /// `spec_of` sets it with the words of `foot`; the card reads it for the words of the quiet button (`always_words::words_as`).
    pub runs: bool,
    /// The card is the agent's permission that could not be told as buttons: a list of its offers in the agent's own words. A press on a
    /// row of it only selects and `Continue` lets the call go (`answers_by_pick`).
    pub permission_list: bool,
    /// The line to write takes a secret (`Shape::secret`, `build151` t2): the card hides what is typed (`AskField::set_secret`), says in a note that it goes to the agent
    /// and is kept nowhere else, and takes no words that were kept before (`typed`): a secret is never drawn, seeded or paged.
    pub secret: bool,
    /// The card asks to sign in (`Shape::sign_in`, `build240`): the agent is not signed in, one way is one button `Sign in` and several are rows, Escape lets it
    /// go (there is no button for it), and what the agent said of why (`code`) is behind `Details`, in plain words and never in a block.
    pub sign_in: bool,
    /// What the agent says of the one way of a sign-in, for the tip of its button.
    pub sign_tip: Option<String>,
    /// What a sign-in card says of going on with another agent, besides the way in (`WayOn`). The Thread's dock fills it where the window knows what is ready
    /// (`ChatView::sign_in_way_on`, never the agent that asks to sign in); `spec_of` leaves it unsaid.
    pub way_on: WayOn,
    /// The agent asked this and does not wait for the answer (`Shape::later`): the foot says that it can keep working.
    pub later: bool,
    /// The card is the approval of a plan that is answered in the field (`plan_ready`): the row of the Thread that holds the plan, which the list beside `Implement` reads for
    /// `Implement in a new Thread` and `Copy plan`. `spec_of` leaves it empty; the Thread's dock fills it (`ChatView::ask_spec`).
    pub plan_at: Option<usize>,
    /// What a sign-in card says under its one button `Sign in` where the card of its agent sends that way to the terminal of the pane (`SignInRoute::AtTerminal`, `ChatView::sign_in_opens`):
    /// that the agent's own screen opens, what to do there and that the Thread is where the person is back. Where there are several ways it is the second line of the rows that go there
    /// (their `note`), and this stays unsaid. The Thread's dock fills it where the window knows the agent and the engine said which way goes there (`ChatView::sign_in_opens`); `spec_of`
    /// leaves it unsaid.
    pub sign_opens: Option<String>,
}

/// What a card that asks to sign in says of going on with another agent (his A916a: «А почему продолжить в Клауд коде. А если нет его. А если вообще больше ничего нет»).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum WayOn {
    /// Nothing: the window cannot switch this Thread (it is on another computer, or a Manager's) or has not been asked.
    #[default]
    Unsaid,
    /// The Thread can be switched and no other agent is ready: one quiet line says so under the card's own words, and there is no button.
    Nobody,
    /// Agents are ready: the quiet button `label` (`Continue with NAME`, the first of `list`) beside `Sign in`, and where `list` has more than one agent a chevron at its
    /// right edge that opens them all as the agent chip's list does (`agent_list::fill_menu`), the one used last first.
    Agents { label: String, list: super::agent_list::AgentList },
}

impl Spec {
    /// The row of `Other…`, when there is one: after the choices.
    pub fn other_row(&self) -> Option<usize> {
        self.other.as_ref().map(|_| self.rows.len())
    }

    /// How many rows the keys can reach.
    pub fn reach(&self) -> usize {
        self.rows.len() + usize::from(self.other.is_some())
    }

    /// How many ticks the card needs before it can be sent: what the agent asked for (`fewest`), held to what the card has to tick (its rows and the one for words), so that a number that no card
    /// could reach does not leave `Continue` off for good. 0 for a choice of one and where the agent asked for none.
    pub fn fewest_ticks(&self) -> usize {
        if self.multi { self.fewest.min(self.reach()) } else { 0 }
    }

    /// Whether the card is a permission, which has buttons and no rows.
    pub fn permits(&self) -> bool {
        matches!(self.foot, Foot::Permit { .. })
    }

    /// What the buttons of a permission do, in the order they are drawn, which is the order Tab and the side arrows walk them in:
    /// `Always allow` when the agent offers it, `Reject` when it offers a refusal, and `Allow once` last, the primary one. A card with
    /// rows has none.
    pub fn permit_acts(&self) -> Vec<Act> {
        match &self.foot {
            Foot::Permit { reject, always, .. } => {
                always.iter().map(|_| Act::Always).chain(reject.iter().map(|_| Act::Reject)).chain([Act::Allow]).collect()
            }
            Foot::Pick => Vec::new(),
        }
    }

    /// How many asks there are in all, this one and what waits.
    pub fn pending(&self) -> usize {
        1 + self.behind
    }

    /// Where the pager is when the card has one: which question of how many, from 0. A question that is asked alone has none (`step` is
    /// only given to a set of more than one), and nor has a field of a form that is asked one after the other with an id of its own each (a
    /// form that is paged through, `Shape::paged`, has the pager of a kept set).
    pub fn pager(&self) -> Option<(usize, usize)> {
        self.step.filter(|_| self.kept || self.paged)
    }

    /// Whether the card takes files with its answer: a question that keeps its answer (the card of `cursor/ask_question`), asked alone or one
    /// of a set that is paged through (each question has the files of its own, kept for it: fix120, d3), with its row for words for them to go
    /// with. A permission, a plan and the field of a form (which is not kept: its answers are a row or words, and the agent has no place for
    /// files in them) have no place for them, and a question of rows alone has no words for them to go with.
    pub fn takes_files(&self) -> bool {
        self.kept && self.other.is_some() && !self.permits() && !self.permission_list
    }

    /// Whether a press on a row IS the answer: the question is asked ALONE (`step` is only given to the questions of a set of more than one
    /// and to the fields of a form of more than one, so a lone question and the one field of a form have none) and it has choices to pick
    /// ONE of. Nothing is left for a second press to settle: no question to go on to and no second choice to add. What stays as it was: the
    /// questions of a set and the fields of a form (paged through, and sent at the last), several choices (toggled, and sent together), a
    /// line to write (sent when it is written), and the agent's permission, which has its buttons, or its list (`permission_list`): a call
    /// is not let go by a slip of the hand on a row.
    pub fn answers_by_pick(&self) -> bool {
        !self.permits() && !self.permission_list && !self.multi && self.step.is_none() && !self.rows.is_empty()
    }
}

// ---- what the user did, and what was decided ------------------------------------------------

/// What the card says was done: the window turns it into what is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// A row was pointed at or keyed: it is selected (or toggled, where several may be).
    Row(usize),
    /// `Continue`: what is selected is sent.
    Send,
    /// `Skip` (and Escape): the ask is let go of.
    Skip,
    /// `Allow`.
    Allow,
    /// `Reject`.
    Reject,
    /// `Always allow`.
    Always,
    /// The card is shut to its pill, or opened again.
    Shut(bool),
    /// The long question, or the long block, is shown whole (`true`) or cut again.
    WholeQuestion(bool),
    WholeCode(bool),
    /// The plan of the card is shown whole (`true`) or cut to its first screenful again.
    WholePlan(bool),
    /// The picture at this place of the card was pressed: it is looked at as large as the window goes (`PictureViewer`). Nothing is answered.
    OpenPicture(usize),
    /// The pager (an arrow, or the key at its side) goes to this question of the set. What is picked here is kept by the program.
    Step(usize),
    /// The right button was let go on the picture at this place of the card, at this point of the window (rounded to whole points: an `Act`
    /// is compared): the menu of the picture opens there (`picture_menu`).
    PictureMenu(usize, i32, i32),
    /// The plan of the card is shown as the Markdown it was written in (`true`), or as it is set again (b3657): the word in the head of the card, and Shift-Command-V with the keyboard on the card.
    PlanSource(bool),
}

/// What a card sends once it is answered.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reply {
    /// This row.
    One(usize),
    /// These rows, in the order of the list, and words of the user's own with them.
    Many(Vec<usize>, Option<String>),
    /// Words that were written in the place of a row.
    Words(String),
}

/// What a card keeps of what the user did in it, until it is answered.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Draft {
    /// The rows that are picked, in the order they were.
    pub picks: Vec<usize>,
    /// The row of `Other…` is picked: what is in the field is the answer, or part of it.
    pub other: bool,
    /// Where the keyboard is among the rows, or among the buttons of a permission (`Spec::permit_acts`).
    pub cursor: Option<usize>,
    /// The keyboard moved something in the card: a ring is drawn where it is, and not before.
    pub keys: bool,
    /// The question, and the block, are shown whole.
    pub whole_question: bool,
    pub whole_code: bool,
    pub whole_plan: bool,
    /// The plan is shown as the Markdown it was written in, its lines as they are, in place of the steps or the words it is set as (b3657; Cursor's `Markdown` and `Preview`).
    pub plan_source: bool,
    /// The card is shut to its pill.
    pub shut: bool,
    /// The answer went, and the agent has not said it was taken: nothing in the card can be pressed.
    pub sent: bool,
    /// Why the answer did not go, when it did not (the card stays as it was and says so once).
    pub failed: Option<&'static str>,
    /// How many times the pager moved this card, from a question to another: what tells one move from the one before it.
    pub moved: usize,
}

/// What the arrows of the pager can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pages {
    /// Back to the question before: not from the first.
    pub back: bool,
    /// On to the next: not from the last, and only when this one is answered (kept before, or picked now).
    pub on: bool,
}

/// What a press on a row did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    /// The row is picked, or not any more.
    Picked,
    /// The press is the answer: a question that is asked alone is sent by its pick (`Spec::answers_by_pick`), and a second tap on the
    /// picked row sends any other.
    Send,
    /// The row for words of the user's own: the field has the keyboard now.
    Typing,
    /// Nothing happened (a row that is not there, or a card that was answered).
    Nothing,
}

impl Draft {
    /// The card of a question as it first comes: what was kept of it (a question that was gone back to) is picked and written again, with
    /// the keyboard where the pick is. `moved` is how many times the pager has moved the card of this ask, this move included.
    pub fn seeded(spec: &Spec, moved: usize) -> Draft {
        let mut picks: Vec<usize> = Vec::new();
        // A row that is not there any more (the offers are the agent's, and may have changed) is not picked.
        for &at in &spec.picked {
            if at < spec.rows.len() && !picks.contains(&at) {
                picks.push(at);
            }
        }
        if !spec.multi {
            picks.truncate(1);
        }
        let other = spec.other.is_some() && spec.typed.as_deref().is_some_and(|words| !words.trim().is_empty());
        let cursor = picks.first().copied().or_else(|| other.then_some(spec.rows.len()));
        Draft { moved, picks, other, cursor, ..Draft::default() }
    }

    /// What the arrows of the pager can do, when the card has one: back from every question but the first, and on from every one but the
    /// last that is answered (kept before, or picked now). A card whose answer went takes no step.
    pub fn pages(&self, spec: &Spec, words: &str) -> Option<Pages> {
        let (at, of) = spec.pager()?;
        Some(Pages { back: !self.sent && at > 0, on: at + 1 < of && self.has_answer(spec, words) })
    }

    /// What is picked and written, as a question that is left for another keeps it: the rows in the order of the list, and the words when
    /// they are part of the answer.
    pub fn given(&self, spec: &Spec, words: &str) -> (Vec<usize>, Option<String>) {
        let mut rows: Vec<usize> = self.picks.iter().copied().filter(|at| *at < spec.rows.len()).collect();
        rows.sort_unstable();
        rows.dedup();
        let words = words.trim();
        (rows, (!words.is_empty() && (self.other || spec.rows.is_empty())).then(|| words.to_string()))
    }

    /// A press (a click, a digit, a letter) on row `at`. A single choice asked alone is answered by it (`Press::Send`, with the row picked);
    /// one of a set or of a form only selects, and a second tap on the one that is selected sends it.
    pub fn press(&mut self, spec: &Spec, at: usize) -> Press {
        if self.sent || at >= spec.reach() {
            return Press::Nothing;
        }
        self.failed = None;
        self.cursor = Some(at);
        if Some(at) == spec.other_row() {
            if spec.multi {
                self.other = !self.other;
            } else {
                // Where the answer is kept the pick stays: it goes with the words.
                if !spec.kept {
                    self.picks.clear();
                }
                self.other = true;
            }
            // Picked, the field has the keyboard; put back (where several may be picked), it is left as it is.
            return if self.other { Press::Typing } else { Press::Picked };
        }
        if spec.multi {
            match self.picks.iter().position(|picked| *picked == at) {
                Some(place) => {
                    self.picks.remove(place);
                }
                None => self.picks.push(at),
            }
            return Press::Picked;
        }
        if self.picks == [at] && !self.other {
            return Press::Send;
        }
        self.picks = vec![at];
        // The words that were written stay beside a pick where the answer is kept (and a second tap does not send them away unread).
        if !spec.kept {
            self.other = false;
        }
        if spec.answers_by_pick() { Press::Send } else { Press::Picked }
    }

    /// The arrow up or down: the keyboard moves a row. Where one is to be chosen, it picks the row it comes to (as the keys of a list of
    /// radio buttons do), so that an arrow and Enter is an answer; where several may be, it only moves.
    pub fn step(&mut self, spec: &Spec, down: bool) {
        let count = spec.reach();
        if self.sent || count == 0 {
            return;
        }
        let at = match (self.cursor, down) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
        };
        self.go_to(spec, at);
    }

    /// Home or End: the keyboard goes to the first row or the last, and picks it where one is to be chosen, as an arrow does that comes to it.
    pub fn edge(&mut self, spec: &Spec, last: bool) {
        let count = spec.reach();
        if self.sent || count == 0 {
            return;
        }
        self.go_to(spec, if last { count - 1 } else { 0 });
    }

    /// The keyboard is on row `at` (`step`, `edge`): where one is to be chosen it is the pick too, and the row of the words of the person's own is the words.
    fn go_to(&mut self, spec: &Spec, at: usize) {
        self.keys = true;
        self.cursor = Some(at);
        if !spec.multi {
            if Some(at) == spec.other_row() {
                if !spec.kept {
                    self.picks.clear();
                }
                self.other = true;
            } else {
                self.picks = vec![at];
                if !spec.kept {
                    self.other = false;
                }
            }
        }
    }

    /// Space: the row the keyboard is on is toggled (where several may be chosen) or picked.
    pub fn toggle(&mut self, spec: &Spec) -> Press {
        match self.cursor {
            Some(at) => {
                self.keys = true;
                match self.press(spec, at) {
                    // Space never sends: Enter does.
                    Press::Send => Press::Picked,
                    other => other,
                }
            }
            None => Press::Nothing,
        }
    }

    /// Whether there is an answer to send: a row is picked, or words are written for the row that says so, and as many of them as the card needs (`enough`). What the keys send (Return) wants this, so that
    /// a stray Return on a card with nothing ticked sends nothing; the button can send more (`can_send`).
    pub fn has_answer(&self, spec: &Spec, words: &str) -> bool {
        if self.sent || spec.permits() {
            return false;
        }
        let written = !words.trim().is_empty();
        if spec.other.is_some() && spec.rows.is_empty() {
            // A line to write and nothing else.
            return written;
        }
        (!self.picks.is_empty() || (self.other && written)) && self.enough(spec, words)
    }

    /// Whether as many are ticked as the card needs before it is sent (`Spec::fewest_ticks`, the agent's `minItems`): a row that is ticked counts one, and so do the words that are written for the row that says so.
    /// A card that needs none (every card but a choice of several that the agent gave a least number for) has enough with whatever is ticked.
    fn enough(&self, spec: &Spec, words: &str) -> bool {
        let least = spec.fewest_ticks();
        if least == 0 {
            return true;
        }
        let (rows, written) = self.given(spec, words);
        rows.len() + usize::from(written.is_some()) >= least
    }

    /// Whether `Continue` can send what there is: an answer (`has_answer`), or, on a question where several rows may be ticked, none of them. A person who ticks
    /// nothing and goes on has said that none of these fits, which is an answer that an agent can use, and a button that stayed dead said nothing of that and left
    /// only Skip. A question of one is never sent with nothing picked, and a card that went, a permission and a line to write are as they were. Where the agent
    /// said how many must be ticked at the least (`Spec::fewest_ticks`), the button waits for that many, and the empty list is no answer: the agent said that it will not do.
    pub fn can_send(&self, spec: &Spec, words: &str) -> bool {
        self.has_answer(spec, words) || (spec.multi && !self.sent && !spec.permits() && !spec.rows.is_empty() && spec.fewest_ticks() == 0)
    }

    /// What `Continue` sends, from what is picked and what is written. Nothing when there is nothing to send.
    pub fn reply(&self, spec: &Spec, words: &str) -> Option<Reply> {
        if !self.can_send(spec, words) {
            return None;
        }
        let words = words.trim();
        let written = (!words.is_empty() && (self.other || spec.rows.is_empty())).then(|| words.to_string());
        if spec.multi {
            let mut chosen = self.picks.clone();
            chosen.sort_unstable();
            chosen.dedup();
            return Some(Reply::Many(chosen, written));
        }
        match (written, self.picks.first()) {
            // Where the answer is kept a pick and the words beside it are both the answer: the agent is given the row and the words.
            (Some(words), Some(at)) if spec.kept => Some(Reply::Many(vec![*at], Some(words))),
            (Some(words), _) if self.other || self.picks.is_empty() => Some(Reply::Words(words)),
            (_, Some(at)) => Some(Reply::One(*at)),
            _ => None,
        }
    }

    /// The row that a key names: `1` to `9` and `a` to `z` are rows 0 to 8 and 0 to 25.
    pub fn row_of_key(key: &str) -> Option<usize> {
        let mut chars = key.chars();
        let (first, rest) = (chars.next()?, chars.next());
        if rest.is_some() {
            return None;
        }
        match first {
            '1'..='9' => Some(first as usize - '1' as usize),
            'a'..='z' => Some(first as usize - 'a' as usize).filter(|at| *at < LETTERS),
            _ => None,
        }
    }
}

/// What the button that sends says: `Next` on every question of a set but the last, `Submit` on the last, and `Continue` on a question
/// that is asked alone.
pub(crate) fn send_label(spec: &Spec) -> &'static str {
    if spec.sign_in {
        return tr!(SIGN_IN);
    }
    match spec.pager() {
        Some((at, of)) if at + 1 < of => tr!("Next"),
        Some(_) => tr!("Submit"),
        None => tr!("Continue"),
    }
}

/// The badge of row `at`: its letter.
pub(crate) fn badge_of(at: usize) -> String {
    char::from(b'A' + (at % LETTERS) as u8).to_string()
}

/// What the row for words of the user's own says while nothing is written in it: the agent's own words for it, with one ellipsis.
pub(crate) fn field_words(spec: &Spec) -> String {
    let words = spec.other.as_deref().unwrap_or_default();
    let words = words.trim_end_matches(['\u{2026}', '.']).trim();
    if words.is_empty() { String::new() } else { format!("{words}\u{2026}") }
}

// ---- what a permission's buttons are --------------------------------------------------------

/// Which offers of a permission are `Allow`, `Always allow` and `Reject`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub allow: Option<usize>,
    pub always: Option<usize>,
    pub reject: Option<usize>,
    /// Some offer is none of the three (an agent's own way of saying yes that is not one of those): the card cannot show it as a
    /// button, so it is a list of rows instead, where nothing the agent offered is left out.
    pub strays: bool,
}

/// What the offers of a permission do. The agent says (`ways`, as the protocol words them) where it can; where it does not, what an offer
/// is called says it (see `govern::allow_option`, which never takes one that says yes for longer).
pub(crate) fn plan_of(offers: &[String], ways: &[String]) -> Plan {
    let mut plan = Plan::default();
    if ways.len() == offers.len() && !ways.is_empty() {
        let at = |word: &str| ways.iter().position(|way| way == word);
        plan.allow = at("allow_once");
        plan.always = at("allow_always");
        if plan.allow.is_none() {
            // An agent that offers only "always" has no other yes: it is the button, and there is no second one.
            plan.allow = plan.always.take();
        }
        plan.reject = at("reject_once").or_else(|| at("reject_always"));
        let known = [plan.allow, plan.always, plan.reject];
        plan.strays = (0..offers.len()).any(|ix| !known.contains(&Some(ix)));
        return plan;
    }
    let lowered: Vec<String> = offers.iter().map(|offer| offer.trim().to_lowercase()).collect();
    let says = |offer: &str, words: &[&str]| words.iter().any(|word| offer == *word || offer.strip_prefix(*word).is_some_and(|rest| rest.starts_with([' ', ',', '.'])));
    plan.allow = govern::allow_option(offers);
    plan.reject = lowered.iter().position(|offer| says(offer, &["reject", "deny", "no", "don't", "do not", "cancel", "skip"]));
    plan.always = lowered.iter().enumerate().position(|(ix, offer)| {
        Some(ix) != plan.allow
            && Some(ix) != plan.reject
            && says(offer, &["allow", "approve", "yes", "accept", "always", "grant"])
            && ["always", "session", "don't ask", "do not ask", "never ask", "from now on", "remember", "forever"].iter().any(|word| offer.contains(word))
    });
    let known = [plan.allow, plan.always, plan.reject];
    plan.strays = (0..offers.len()).any(|ix| !known.contains(&Some(ix)));
    plan
}

// ---- what the words are ---------------------------------------------------------------------

/// The first line of a text that says something.
fn first_line(text: &str) -> &str {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default()
}

/// A line cut to `most` characters, with an ellipsis where it was.
fn cut_to(text: &str, most: usize) -> String {
    let text = plain(text);
    let text = text.trim();
    if text.chars().count() <= most {
        return text.to_string();
    }
    let kept = crate::graphemes::head(text, most.saturating_sub(1));
    format!("{}\u{2026}", kept.trim_end())
}

/// A text of an agent without the characters that turn a line round (`wire::is_turning`), as the rail, the tabs and the lines of a call say what
/// an agent wrote (`activity::words`): a command that reads as `echo ok` from the left and runs as more than that is what a card must not
/// show, because the card is where a person decides on it (CVE-2021-42574). It is `wire::without_turning`, the one function that the
/// browser's page text and the lines of omp's address requests take too (fix107 s4).
use crate::wire::without_turning as plain;

/// How much of the path of the file that a permission is on the card says (the engine cuts it at as many).
const FILE_LINE: usize = 160;

/// The dim line of a call on a file that its question does not name: the path without the characters that turn a line round, and, where it is longer than
/// `FILE_LINE`, with its middle taken out (`graphemes::middle`). What a person allows the call on is the file at the end of the path, and a cut from
/// the end would show the folders and hide the file.
fn path_note(path: &str) -> String {
    crate::graphemes::middle(plain(path).trim(), FILE_LINE)
}

/// What a permission asks, as a question: `Run cargo test?`, `Edit src/main.rs?`. A command is said as the command, whatever the agent
/// titled the call. It is said WHOLE (`b223`): what a person allows is the command, and one that is cut at 70 letters could be a different
/// one after the cut (`... && rm -rf ~` is where a long chain hides what it does). The card clamps a long question to three lines and has the
/// press that gives the rest (`QUESTION_LINES`), so the length costs the card nothing at rest.
pub(crate) fn permission_question(kind: &str, title: &str, command: Option<&str>) -> String {
    let (command, title) = (command.map(plain), plain(title));
    let command = command.as_deref().map(first_line).filter(|command| !command.is_empty());
    let named = crate::activity::without_wrapping_ticks(first_line(&title));
    // What an agent says as a sentence loses the mark that ends it. A title that ends in the command keeps the command's own last letters
    // though: the dot of `git add .` is no full stop, and `git add?` is another command than the one that runs.
    let title = if command.is_some_and(|command| named.ends_with(command)) { named } else { named.trim_end_matches(['?', '.', ':']).trim() };
    // Cursio's own question tool, as Cursor Agent names it before it calls it (`cursio: ask_user_question`), is said in plain words: the person is
    // still asked, and what is asked is a tool that puts a question to them in this Thread, not two names of a wire.
    if crate::chat_tools::is_own_question_tool(title) {
        return tr!(OWN_QUESTION_TOOL).to_string();
    }
    // The approval of a plan that an agent titles with the name of its tool (Droid's spec mode: `ExitSpecMode`) says nothing to a person: what is asked is the plan.
    if kind == PLAN_CALL && is_an_identifier(title) {
        return tr!(PLAN_QUESTION).to_string();
    }
    // A tool of an MCP server is asked as the row of the call says it once it ran (`Ran search_issues in github`): the tool and the server, and not the wire's one name of both (`mcp__github__search_issues`).
    if kind != PLAN_CALL
        && let Some((server, name)) = crate::chat_tools::server_of(title)
    {
        return tr_f!("Run {name} in {server}?", name = name, server = server);
    }
    // A title that is no more than the name of the agent's tool (OpenCode's `bash`) says nothing of what is asked: the command is the question.
    if title.is_empty() || title == "a tool call" || (command.is_some() && is_tool_name(title)) {
        return match command {
            Some(command) => tr_f!("Run `{command}`?", command = command),
            None => tr!(UNNAMED_CALL).to_string(),
        };
    }
    match (kind, command) {
        ("execute", Some(command)) if title == command || crate::activity::without_wrapping_ticks(title) == command => tr_f!("Run `{command}`?", command = command),
        _ => format!("{title}?"),
    }
}

/// What a permission for Cursio's own question tool asks (`chat_tools::is_own_question_tool`): the agent's title of it is the name of a server and a tool.
const OWN_QUESTION_TOOL: &str = tr_const!("Use Cursio's question tool?");

/// What the approval of a plan asks when the agent's own title of it is the name of its tool and no words (`is_an_identifier`).
const PLAN_QUESTION: &str = tr_const!("Approve this plan?");

/// What the question over the block of a command says: `Run this command?`.
const COMMAND_QUESTION: &str = tr_const!("Run this command?");

/// What a permission asks when the agent gave the call no words and no command (`Allow this action?`, build240's sweep of the words an adapter leaves to us: it said
/// `Allow this tool call?`, and a person never meets a tool call). The banner that would carry the same question drops it (`notify_actions::banner_line`).
pub(crate) const UNNAMED_CALL: &str = tr_const!("Allow this action?");

/// The words an agent gives for its tool that runs a command, alone as a title or in front of the command: Claude Code's `Terminal`, OpenCode's
/// `bash`, the `Run` of Codex's and of a call that has not been told what it runs yet.
const TOOL_NAMES: [&str; 8] = ["run", "bash", "sh", "zsh", "shell", "terminal", "execute", "exec"];

/// What a permission's card asks over its block (`b718`). A command is said ONCE: the block under the question has it (`$ cargo test`, and under
/// it what the agent says it is for), so the question does not say it again where its words would be only the command's own: `Run this
/// command?`. That is so where the agent titled the call by the command (Codex: `cargo test`), by the command in backticks (Claude Code), by
/// the name of its tool and the command (`Run cargo test`, `bash: ls`), by what it did with the names of its programs (Devin's `Ran ls, test`), or by the name of its tool alone or by nothing (OpenCode's `bash`, a
/// `Run` or a `Terminal`, `a tool call`: `says_only_the_command`). Words of the agent's own about the call (`Install the packages?`) say what
/// the block does not, and stay the question, with the command in the block under them.
///
/// A command of more than `PERMISSION_HEAD` letters is the one that the question still says WHOLE (`b223`): the engine keeps 160 letters of a
/// line of the block, so the block's copy of it is cut, and what a person allows is the command and never a cut of it. A command that is
/// not asked about (no `$` line in the details) is the question as `permission_question` words it, which the line left after an answer
/// takes as well, for that line has no block.
pub(crate) fn permission_head(kind: &str, title: &str, details: &[Detail]) -> String {
    let command = govern::command_of(details);
    let said_by_the_block = kind == "execute"
        && command.map(|command| plain(first_line(command))).is_some_and(|command| {
            !command.is_empty() && command.chars().count() <= PERMISSION_HEAD && says_only_the_command(title, &command)
        });
    if said_by_the_block { tr!(COMMAND_QUESTION).to_string() } else { permission_question(kind, title, command) }
}

/// Whether a title is the name of a tool as a program writes it and no words: one token of letters, digits and underscores, with a lower-case letter in it and either an
/// underscore or a capital after its first letter (`ExitSpecMode`, `exit_plan_mode`). `Approve`, `Approve Plan` and `TODO` are words.
fn is_an_identifier(title: &str) -> bool {
    let name = title.trim();
    !name.is_empty()
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && name.chars().any(char::is_lowercase)
        && (name.contains('_') || name.chars().skip(1).any(char::is_uppercase))
}

/// Whether a title is the name of the agent's tool that runs a command and no more: `bash`, `Run`, `Terminal`, `Bash command`, in any case.
fn is_tool_name(title: &str) -> bool {
    let words = title.trim().trim_end_matches(['?', '.', ':']).trim().to_lowercase();
    TOOL_NAMES.contains(&words.strip_suffix(" command").unwrap_or(&words))
}

/// Whether the words an agent titled the call of a command with say no more than the command does: none, `a tool call`, only the name of its
/// tool, the command itself, or the name of its tool and the command. Backticks are no words of a title (Claude Code puts the command in them,
/// and writes one that is in the command with a backslash in front), and the case of the name of a tool is no word either.
fn says_only_the_command(title: &str, command: &str) -> bool {
    let bare = |text: &str| text.replace("\\`", "").replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ");
    let title = plain(title);
    let named = bare(first_line(&title));
    let command = bare(command);
    if named.is_empty() || named.eq_ignore_ascii_case("a tool call") || is_tool_name(&named) {
        return true;
    }
    // A title that says what the command did, by the programs it ran (Devin's `Ran ls, test, echo`): the command has not run yet when it is asked about, and the programs are in the block under the question.
    if let Some(programs) = named.strip_prefix("Ran ")
        && programs.split(", ").all(|name| !name.trim().is_empty() && command.contains(name.trim()))
    {
        return true;
    }
    let Some(front) = named.strip_suffix(command.as_str()) else {
        return false;
    };
    let front = front.trim_end_matches(|c: char| c == ':' || c == '$' || c.is_whitespace());
    front.is_empty() || is_tool_name(front)
}

/// The most chars of what an agent asked that a card draws. A question is words that a person reads, and the card draws each line of them: a question of a
/// hundred thousand lines held three hundred megabytes for a frame. A permission's command is not cut by this: what a person allows is the command, and it
/// is said whole (`permission_question`).
const MOST_QUESTION: usize = 20_000;

/// The question of a card that is not a permission: the first paragraph of what the agent asked, in one line's worth of words, and the paragraphs after it.
/// What is more than `MOST_QUESTION` chars is cut, and ends in an ellipsis.
pub(crate) fn question_of(title: &str) -> (String, Vec<String>) {
    let head = crate::graphemes::head(title, MOST_QUESTION);
    let mut paragraphs = head.split("\n\n").map(str::trim).filter(|part| !part.is_empty());
    let mut question = paragraphs.next().unwrap_or_default().to_string();
    let mut notes: Vec<String> = paragraphs.map(str::to_string).collect();
    if head.len() < title.len() {
        notes.last_mut().unwrap_or(&mut question).push('\u{2026}');
    }
    (question, notes)
}

/// What the line that is left says of an answer, in its words: `Allowed`, `Always allowed`, `Rejected`, `Skipped`, `Not answered`, or what the
/// user chose, as the agent worded it (a label is the agent's text: it is said without the characters that turn a line round, fix107 s5).
pub(crate) fn answer_words(ask: &Ask, answer: &chat::Answer) -> String {
    let Some(label) = answer.label.as_deref() else {
        return tr!("Not answered").to_string();
    };
    if label == chat::SKIPPED {
        return tr!("Skipped").to_string();
    }
    if ask.what != AskKind::Permission {
        return plain(label).into_owned();
    }
    let at = ask.offers.iter().position(|offer| offer == label);
    let way = at.and_then(|at| ask.shape.ways.get(at)).map(String::as_str);
    // The select of an extension is a question: what was chosen is said as it was, and the offer that cancels it was a skip.
    if ask.shape.head.is_some() {
        return match way {
            Some("reject_once" | "reject_always") => tr!("Skipped").to_string(),
            _ => plain(label).into_owned(),
        };
    }
    match way {
        Some("allow_once") => tr!("Allowed").to_string(),
        Some("allow_always") => tr!("Always allowed").to_string(),
        Some("reject_once" | "reject_always") => tr!("Rejected").to_string(),
        _ if answer.ok && label.to_lowercase().contains("always") => tr!("Always allowed").to_string(),
        _ if answer.ok => tr!("Allowed").to_string(),
        _ => tr!("Rejected").to_string(),
    }
}

/// What the line says of an answer, and where it was answered from when that was not here (the rail).
pub(crate) fn line_words(said: &str, from: Option<String>) -> String {
    match from {
        Some(from) => tr_f!("{said} \u{b7} answered from {from}", said = said, from = from),
        None => said.to_string(),
    }
}

/// The title that a permission is asked in when it is for a call of one agent to another: the deed and who it is for, in the words of every other place that says the call
/// (`deed_voice`), where the agent's own title of it is the name of a server and a tool. `tool` is the call that the permission is paired with. None for any other ask, which keeps
/// the title that the agent gave it.
pub(crate) fn deed_title(ask: &Ask, tool: Option<&crate::chat::Tool>) -> Option<String> {
    if ask.what != AskKind::Permission || ask.shape.head.is_some() {
        return None;
    }
    tool.and_then(crate::deed_voice::Call::of_tool).or_else(|| crate::deed_voice::Call::of_title(&ask.title)).map(|call| call.asks())
}

/// The ask as the card and the banner say it: with the title of `deed_title` where it has one.
pub(crate) fn in_the_voice<'a>(ask: &'a Ask, tool: Option<&crate::chat::Tool>) -> std::borrow::Cow<'a, Ask> {
    match deed_title(ask, tool) {
        Some(title) => std::borrow::Cow::Owned(Ask { title, ..ask.clone() }),
        None => std::borrow::Cow::Borrowed(ask),
    }
}

/// The question as the line says it (the same words the card asked in). A set of questions is one ask that stands at the last of them when
/// it is answered, so it is said as how many were asked: the answers, one for each, are what the line says after it.
pub(crate) fn line_question(ask: &Ask, kind: &str) -> String {
    if let (AskKind::Question, true, Some((_, of))) = (&ask.what, ask.shape.kept || ask.shape.paged, ask.shape.step)
        && of > 1
    {
        return tr_f!("{of} questions", of = of);
    }
    match ask.what {
        AskKind::Permission if ask.shape.head.is_some() => cut_to(first_line(&question_of(&ask.title).0), 100),
        AskKind::Permission => permission_question(kind, &ask.title, govern::command_of(&ask.details)),
        AskKind::Plan => tr_f!("Accept \u{201c}{}\u{201d}?", cut_to(first_line(&ask.title), 70)),
        AskKind::Question => cut_to(first_line(&question_of(&ask.title).0), 100),
    }
}

/// The card's `Spec` from an ask of the conversation. `kind` is what the call that the permission is for is (`execute`, `edit`, `read`);
/// `always` is the one `Always allow` that the card has, when it has one.
pub(crate) fn spec_of(ask: &Ask, kind: &str, badge: Option<String>, always: Option<Always>) -> Spec {
    let shape = &ask.shape;
    let details = shown_details(&ask.details);
    let mut spec = Spec {
        id: ask.id,
        badge,
        question: String::new(),
        title: None,
        notes: Vec::new(),
        code: Vec::new(),
        plan: None,
        pictures: shape.pictures.clone(),
        rows: Vec::new(),
        multi: shape.multi,
        fewest: usize::from(shape.fewest),
        other: shape.free.clone(),
        step: shape.step.filter(|(_, of)| *of > 1),
        kept: shape.kept,
        paged: shape.paged,
        picked: shape.picked.clone(),
        typed: shape.typed.clone(),
        files: shape.files.clone(),
        behind: shape.behind,
        foot: Foot::Pick,
        runs: false,
        permission_list: false,
        secret: false,
        sign_in: false,
        sign_tip: None,
        way_on: WayOn::Unsaid,
        later: shape.later,
        plan_at: None,
        sign_opens: None,
    };
    let rows_of = |spec: &mut Spec, leave: Option<usize>| {
        spec.rows = ask
            .offers
            .iter()
            .enumerate()
            .filter(|(at, _)| Some(*at) != leave)
            .take(MOST_ROWS)
            .map(|(at, offer)| Choice {
                label: offer.clone(),
                note: shape.notes.get(at).filter(|note| !note.is_empty()).cloned(),
                best: shape.pick == Some(at),
                offer: at,
            })
            .collect();
    };
    match ask.what {
        AskKind::Permission => {
            spec.code = details.clone();
            // The plan that a permission to leave planning is asked for is set as prose in a well of its own (`plan_body`); the raw lines that
            // the same words were told in, with their blank lines gone, are not drawn beside it.
            spec.plan = shape.plan.clone().filter(|plan| !plan.trim().is_empty());
            if spec.plan.is_some() {
                spec.code.clear();
            }
            let plan = plan_of(&ask.offers, &shape.ways);
            match plan.allow {
                Some(allow) if !plan.strays => {
                    spec.question = permission_head(kind, &ask.title, &details);
                    // The file that the call is on, where neither the question nor a line of the block names it (b628): `Read File?` over the
                    // dim line of the head, which is all that the card has for what an agent adds under the question.
                    spec.notes.extend(shape.path.as_deref().map(path_note));
                    // A shell command's buttons say what will happen: `Run` and `Skip`; every other kind of call keeps `Allow` and `Reject` (`shell_words`).
                    let shell = shell_words::is_shell(kind);
                    spec.runs = shell;
                    let (allows, rejects) = if shell { (tr!(shell_words::RUN), tr!(shell_words::SKIP)) } else { (tr!("Allow"), tr!("Reject")) };
                    spec.foot = Foot::Permit {
                        allow: Verb { label: allows.to_string(), offer: allow },
                        reject: plan.reject.map(|offer| Verb { label: rejects.to_string(), offer }),
                        always: always.or_else(|| plan.always.map(|offer| Always { scope: ask.offers[offer].clone(), offer: Some(offer), covers: None })),
                    };
                    // A permission has no rows, and no words of its own to write.
                    spec.other = None;
                }
                // The select of an extension (`pi-acp` asks it as a permission whose offers are its choices, and one that cancels) is a
                // question in the words of its title, headed as the engine heads it. Its offer that cancels is the card's `Skip`.
                _ if shape.head.is_some() => {
                    let (question, notes) = question_of(&ask.title);
                    spec.question = question;
                    spec.title = shape.head.clone().filter(|head| !head.is_empty());
                    spec.notes = notes;
                    rows_of(&mut spec, plan.reject);
                }
                // What the card cannot tell as a button is a list, so that nothing that was offered is lost.
                _ => {
                    spec.question = permission_head(kind, &ask.title, &details);
                    spec.permission_list = true;
                    rows_of(&mut spec, None);
                }
            }
        }
        AskKind::Plan => {
            let (question, notes) = question_of(&ask.title);
            spec.question = tr_f!("Accept \u{201c}{}\u{201d}?", cut_to(first_line(&question), 70));
            spec.notes = notes;
            spec.code = details;
            // A plan that the agent told whole is set as prose in the well of its own, as the plan of a permission is.
            spec.plan = shape.plan.clone().filter(|plan| !plan.trim().is_empty());
            if spec.plan.is_some() {
                spec.code.clear();
            }
            match (ask.offers.first(), ask.offers.get(1)) {
                (Some(yes), no) => {
                    spec.foot = Foot::Permit {
                        allow: Verb { label: yes.clone(), offer: 0 },
                        reject: no.map(|no| Verb { label: no.clone(), offer: 1 }),
                        always: None,
                    };
                    spec.other = None;
                }
                _ => rows_of(&mut spec, None),
            }
        }
        // The agent is not signed in (build240, his A712): the fact, the one thing to do about it, and what the agent said of why behind `Details`.
        // One way is one button (its name is only a tip, for the agent's name for it may be a command); several are rows to choose from.
        AskKind::Question if shape.sign_in => {
            spec.question = said_sign_in_question(first_line(&question_of(&ask.title).0));
            spec.sign_in = true;
            spec.code = details;
            spec.other = None;
            rows_of(&mut spec, None);
            if let [way] = spec.rows.as_slice() {
                let offer = way.offer;
                spec.sign_tip = way.note.clone();
                spec.rows.clear();
                spec.foot = Foot::Permit { allow: Verb { label: tr!(SIGN_IN).to_string(), offer }, reject: None, always: None };
            }
        }
        AskKind::Question => {
            let (question, notes) = question_of(&ask.title);
            spec.question = question;
            spec.title = shape.head.clone().filter(|head| !head.is_empty());
            spec.notes = notes;
            spec.code = details;
            rows_of(&mut spec, None);
            // Only a line to write can be a secret: the words of the note are the card's own, said once under the question.
            if shape.secret && spec.other.is_some() {
                spec.secret = true;
                spec.typed = None;
                spec.picked.clear();
                spec.notes.push(match &shape.path {
                    Some(file) => secret_to_note(file),
                    None => tr!(SECRET_NOTE).to_string(),
                });
            }
        }
    }
    plain_spec(&mut spec);
    spec
}

/// Every text that a card shows made `plain`: the question, its title and notes, the block of the command or the change, the rows and what
/// the buttons say. The one place that the card's texts all pass, so that a new kind of card has them clean without its own line.
fn plain_spec(spec: &mut Spec) {
    fn clean(text: &mut String) {
        if text.chars().any(crate::wire::is_turning) {
            text.retain(|c| !crate::wire::is_turning(c));
        }
    }
    clean(&mut spec.question);
    spec.plan.iter_mut().for_each(clean);
    spec.badge.iter_mut().for_each(clean);
    spec.title.iter_mut().for_each(clean);
    spec.notes.iter_mut().for_each(clean);
    spec.sign_tip.iter_mut().for_each(clean);
    spec.other.iter_mut().for_each(clean);
    for detail in &mut spec.code {
        if let Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) = detail {
            clean(text);
        }
    }
    for row in &mut spec.rows {
        clean(&mut row.label);
        row.note.iter_mut().for_each(clean);
    }
    if let Foot::Permit { allow, reject, always } = &mut spec.foot {
        clean(&mut allow.label);
        reject.iter_mut().for_each(|verb| clean(&mut verb.label));
        always.iter_mut().for_each(|always| {
            clean(&mut always.scope);
            always.covers.iter_mut().for_each(clean);
        });
    }
}

// ---- the drawing ----------------------------------------------------------------------------

/// Tells what a card does to whoever holds it: one act at a time.
pub(super) type On = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// What a card is drawn with besides its `Spec` and its `Draft`.
pub(crate) struct Look<'a> {
    pub theme: Theme,
    pub mono: &'a SharedString,
    /// The words that stand in the place of the field of `Other…`, while it is not the one that is written in.
    pub field: Option<AnyElement>,
    /// The button that attaches files, for the end of the row of `Other…`, and what is attached (with what was refused) for under its field:
    /// only on a card that takes files (`Spec::takes_files`).
    pub attach: Option<AnyElement>,
    pub files: Option<AnyElement>,
    /// The card has the keyboard.
    pub focused: bool,
    /// Tells what the card does to whoever holds it.
    pub on: On,
    /// How tall the card may be, in points (`room_of`), before what is in the middle of a card with pictures scrolls.
    pub room: f32,
    /// How tall any other card may be, in points (`cap_of`): as tall as the pane leaves it with the field under it, and no taller, so that
    /// the middle of a card that is too tall for a short window scrolls and its buttons stay.
    pub cap: f32,
    /// How wide the window is, in points: the room that a plan's lines are counted in (`plan_body::is_long`), never less than the pane's.
    pub wide: f32,
    /// How wide the inside of the card is, in points: what the buttons of a permission have for their one line (`always_words`). None before a
    /// frame has measured the Thread, and the buttons say the least then.
    pub across: Option<f32>,
    /// The Thread the card is in: the way the prose of a plan sets a link's menu (`prose_view_shared`).
    pub door: WeakEntity<ChatView>,
    /// The move that the fold of the plan is in (b3411): `show all` or `show less` was pressed a moment ago and motion is wanted (`ChatView::plan_moving`). None otherwise: the fold is at its end at once.
    pub(super) plan_moving: Option<motion::Moving>,
}

/// A button of the foot: what it says, how much it matters, what it is called for a script. `Quiet` is a tone with no line, `Ghost` a word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Weight {
    Primary,
    Quiet,
    Ghost,
}

/// How wide the ring of the keyboard is, in points: the controls' own (`controls::focus_ring`), so that the ring round a button of a
/// permission is the one every control has and no other.
fn ring_width(theme: Theme) -> gpui_kit::Pixels {
    controls::focus_ring(&theme).first().map_or(px(0.0), |ring| ring.spread_radius)
}

/// The label and the tip of the quiet button of a permission, in a card whose inside is `across` points wide, beside the buttons whose labels are `others`. The card of a plan has no
/// `Always allow`: its second yes says what the agent says it does besides (`plan_ready::implement_words`). Any other card has what `always_words` makes of it.
fn quiet_words(spec: &Spec, always: &Always, others: &[&str], across: Option<f32>) -> always_words::Words {
    match spec.plan_at.and_then(|_| plan_ready::implement_words(always)) {
        Some(words) => words,
        None if spec.runs => always_words::words_as(true, always, others, across),
        None => always_words::words(always, others, across),
    }
}

/// The buttons of a permission as one block that is never wider than the card. The rule: `Reject` and `Allow once` stay together at the
/// right, and `Always allow` stands at their left while the three have room in one line; when the card has not the room for the three
/// (a pane of 360 points is a card of about 276, and the three want about 270 of its inside) `Always allow`, the one that matters least,
/// goes to a second line under the other two, at the right as they are, and no button is cut by the edge of the card. The layout decides
/// where each stands: the card is told how wide its inside is (`Look::across`, the Thread's own measure and not the window's, which is not the
/// pane's in a split) only to choose the WORDS of `Always allow` (`always_words`: what it covers, where the three have the room for them), never to
/// place a button, so a width that is a little wrong for a font that is wider costs the longer words and not a cut button, and a width kept here
/// would be wrong for the first agent whose words for a button are longer. The block is built in the reverse of the order it is read in so that
/// the line that wraps is the one at the left; the keys walk the buttons by `Spec::permit_acts`, whatever the order they are drawn in.
fn permit_buttons(always: Option<AnyElement>, others: Vec<AnyElement>, allow: Option<AnyElement>) -> AnyElement {
    let pair = div().flex_none().flex().items_center().gap(px(anatomy::GAP)).children(others).children(allow);
    div()
        .flex_none()
        .max_w_full()
        .flex()
        .flex_row_reverse()
        .flex_wrap()
        // The end of the line, which is the right of it (`flex-start` of a reversed row is the same place, `start` is the left).
        .justify_end()
        .items_center()
        .gap(px(anatomy::GAP))
        .child(pair)
        .children(always)
        .into_any_element()
}

/// A button of a permission, with the ring of the keyboard round it when the keyboard is on it: the controls' one ring, in the ink that
/// reads 3 : 1 on the card, laid just OUTSIDE the button's own box. The three buttons have it alike. The primary button is filled in the
/// text's own colour, which a ring on its fill is a fraction of and so is not seen (it used to be drawn in the card's ground, two points in,
/// which looked like a thin dotted line and a button two points smaller), and a ring outside takes nothing from any of them: the box of a
/// button is the same with the keyboard on it and without. The ring is a layer of its own, a panel's corner round a button's
/// (a `Control`), as a tray is round a card, and a script finds it as `chat-ask-ID-ring`.
fn permit_ring(button: AnyElement, on: Option<u64>, theme: Theme) -> AnyElement {
    let width = ring_width(theme);
    div()
        .relative()
        .flex_none()
        .child(button)
        .when_some(on, |wrap, id| {
            let ring = div().absolute().top(-width).left(-width).right(-width).bottom(-width).shaped(Form::Card).shadow(controls::focus_ring(&theme));
            wrap.child(named(ring, move || format!("chat-ask-{id}-ring")))
        })
        .into_any_element()
}

/// What a button of the foot says and what a script calls it; how it is drawn and what it does come from the card.
struct Btn {
    id: ElementId,
    name: String,
    label: String,
    weight: Weight,
    tip: Option<String>,
    off: bool,
    /// The key that the button says in a cap after its label (`key_hints`), and the number of the ask that a script finds the cap by.
    key: Option<(key_hints::Key, u64)>,
}

/// How far the fill of a button of the foot goes beyond its label at each side, in points. The box that a script has for a button is the
/// label's, and the button is this much wider both ways (`cards::pill_shape`: the pill of the Thread's other cards).
pub(super) const BUTTON_PAD: f32 = S3;

fn foot_button(Btn { id, name, label, weight, tip, off, key }: Btn, theme: Theme, cx: &mut App, on: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    let under = match weight {
        Weight::Primary => key_hints::Under::Primary,
        Weight::Quiet => key_hints::Under::Quiet,
        Weight::Ghost => key_hints::Under::Ghost,
    };
    let button = gpui_kit::component::button::Button::new(id)
        .label(SharedString::from(label))
        // A button that cannot be pressed now keeps its cap, dim, so that the row does not move when it can.
        .when_some(key, |button, (key, ask)| button.child(key_hints::cap(key, ask, under, theme, off)));
    // The one pill of the Thread's cards, as `Try again` is (it was a button of 28 with a corner of 10 and words of 12.5 in the medium weight).
    let button = pill_shape(button)
        .disabled(off)
        .map(|button| weighed(button, weight, theme, cx))
        .when_some(tip, |button, tip| button.tooltip(tip))
        .on_click(move |_: &ClickEvent, window, cx| on(window, cx));
    named(button, move || name.clone()).into_any_element()
}

/// What a button of the foot looks like for its weight: the primary fill, a button that is a step lit over the card, and one that is a word until it is pointed at.
fn weighed(button: gpui_kit::component::button::Button, weight: Weight, theme: Theme, cx: &App) -> gpui_kit::component::button::Button {
    match weight {
        Weight::Primary => button.primary(),
        // A button that is a step lit over the card, and one that is a word until it is pointed at.
        Weight::Quiet => button.custom(
            ButtonCustomVariant::new(cx)
                .color(lit(theme, SELECTED_STEP))
                .foreground(theme.text)
                .hover(lit(theme, PRESSED_STEP))
                .active(lit(theme, 0.20)),
        ),
        Weight::Ghost => button.custom(
            ButtonCustomVariant::new(cx)
                .color(gpui_kit::transparent_black())
                .foreground(dim(theme))
                .hover(lit(theme, HOVER_STEP))
                .active(lit(theme, SELECTED_STEP)),
        ),
    }
}

/// The way on of a sign-in card where an agent is ready (`WayOn::Agents`): the quiet button `label`, which goes on with the first agent of `list`, and, where more than one is
/// ready, a chevron right after it that opens all of them as the agent chip's list does (`agent_list::fill_menu`, the one used last first). A press on the button and a press on a
/// row ask the window the same thing (`ChatEvent::PickAgent`, `Workspace::pick_agent`). Neither is one of the keyed buttons of the card: they take no stop of its ring and no
/// letter. A script knows them as `chat-continue-with` and `chat-continue-with-more`.
fn way_on_buttons(id: u64, label: &str, list: &super::agent_list::AgentList, off: bool, door: WeakEntity<ChatView>, theme: Theme, cx: &mut App) -> AnyElement {
    let first = list.rows.first().map(|row| row.id.clone()).unwrap_or_default();
    let go = door.clone();
    let main = foot_button(
        Btn { id: ("ask-continue-with", id as usize).into(), name: "chat-continue-with".to_string(), label: label.to_string(), weight: Weight::Ghost, tip: None, off, key: None },
        theme,
        cx,
        move |_, cx| {
            go.update(cx, |_, cx| cx.emit(ChatEvent::PickAgent { id: first.clone(), alt: false })).ok();
        },
    );
    if list.rows.len() < 2 {
        return main;
    }
    // The chevron is as quiet as the word beside it (`weighed`) and made as the small buttons that open a list are (`cards::more_button`): a square of the foot's height with
    // the picture in it, and the list's own tip.
    let caret = weighed(gpui_kit::component::button::Button::new(("ask-continue-with-caret", id as usize)), Weight::Ghost, theme, cx)
        .compact()
        .with_size(Size::XSmall)
        .h(px(PILL))
        .w(px(PILL))
        .px(px(0.0))
        .shaped(Form::Chip)
        .disabled(off)
        .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, dim(theme)));
    let pick: super::agent_list::PickAgent = Rc::new(move |agent: &str, alt: bool, _: &mut Window, cx: &mut App| {
        door.update(cx, |_, cx| cx.emit(ChatEvent::PickAgent { id: agent.to_string(), alt })).ok();
    });
    let list = list.clone();
    let more = named(
        div().flex_none().child(widgets::list_button(
            ("ask-continue-with-more", id as usize),
            caret,
            Anchor::BottomRight,
            move |menu, _, _| super::agent_list::fill_menu(menu, &list, pick.clone(), theme),
            widgets::tip(tr!("Choose another agent"), None, None, theme),
        )),
        || "chat-continue-with-more".to_string(),
    );
    div().flex_none().flex().items_center().gap(px(2.0)).child(main).child(more).into_any_element()
}

/// The most chars of one line that the block draws, as many as a question is read to (`MOST_QUESTION`). The engine keeps 160 letters of a line of the block (`PERMISSION_HEAD`),
/// so what a person allows is read there; a line that comes by another way and is longer than this is drawn to this many and an ellipsis. A frame lays out the text that it is
/// given whole, and a line of 5 MB was three seconds of one frame's CPU, for nobody to read.
pub(super) const MOST_BLOCK_LINE: usize = MOST_QUESTION;

#[cfg(test)]
thread_local! {
    /// How many lines of text the blocks of cards have been given to lay out on this thread, and how many bytes of them (`drawn_line`). What a frame costs is this, and the
    /// tests count it and do not time it: the same text takes a busy machine two or three times the CPU that it takes a quiet one.
    static BLOCK_TEXT: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// The lines and the bytes of text that the blocks of cards have been given to lay out on this thread, since it began (a test takes the difference over a frame).
#[cfg(test)]
pub(super) fn block_text_laid_out() -> (usize, usize) {
    BLOCK_TEXT.with(std::cell::Cell::get)
}

/// A text cut to `MOST_BLOCK_LINE` chars, whole letters, with an ellipsis where it was longer. A text of no more is as it was.
fn cut_line(text: &str) -> String {
    let head = crate::graphemes::head(text, MOST_BLOCK_LINE);
    let mut cut = head.to_string();
    if head.len() < text.len() {
        cut.push('\u{2026}');
    }
    cut
}

/// What a line of the block is drawn from (`cut_line`), and counted for the tests.
fn drawn_line(text: &str) -> String {
    let drawn = cut_line(text);
    #[cfg(test)]
    BLOCK_TEXT.with(|laid| laid.set((laid.get().0 + 1, laid.get().1 + drawn.len())));
    drawn
}

/// The details of an ask as its card is made from them: each text of a line cut to `MOST_BLOCK_LINE` chars (`cut_line`), so that the question that is said of a command, the
/// block that shows it and the cleaning of every text of the card are made of a text of no more than that, whatever an agent sent. A card is made again for each frame, and
/// a command of 5 MB was most of the CPU of one. What a rule that answers for the person reads is the ask as it is, and the engine's own cut of a line is 160 letters.
fn shown_details(details: &[Detail]) -> Vec<Detail> {
    details
        .iter()
        .map(|detail| match detail {
            Detail::Output(text) => Detail::Output(cut_line(text)),
            Detail::File(text) => Detail::File(cut_line(text)),
            Detail::Added(text) => Detail::Added(cut_line(text)),
            Detail::Removed(text) => Detail::Removed(cut_line(text)),
            Detail::Same(text) => Detail::Same(cut_line(text)),
            other => other.clone(),
        })
        .collect()
}

/// The lines of the block that a command or a change is shown in: on the one surface of every block (`well_ground`), mono, with the one hairline of every block laid over it (`rim_in`: in a light look
/// the surface is the card's own paper, and the line is what says where the block is). Added lines and removed ones take a tint of the green and the red over it (`DIFF_TINT`), solid. Its corner is the
/// card's less the room between them, as a frame inside a padded frame has it (`Form::within`).
fn code_block(lines: &[Detail], most: usize, theme: Theme, mono: &SharedString) -> Div {
    let well = well_ground(theme);
    let dim = dim(theme);
    div()
        .w_full()
        .flex()
        .flex_col()
        .py(px(design::SM))
        .relative()
        .shaped(Form::Chip)
        .overflow_hidden()
        .bg(well)
        .font_family(mono.clone())
        .text_size(px(code_text_size()))
        .line_height(relative(1.45))
        .children(lines.iter().filter(|line| !matches!(line, Detail::At(_))).take(most).map(|line| {
            let (mark, text, color, fill) = match line {
                // The place of a change in its file is for the numbers of the Thread's card, and a permission has none (`ask_details_of` leaves it out).
                Detail::At(_) => (" ", String::new(), dim, None),
                Detail::Output(text) => (" ", drawn_line(text), theme.text, None),
                Detail::File(path) => ("\u{2022}", drawn_line(path), dim, None),
                Detail::Added(text) => ("+", drawn_line(text), theme.text, Some(theme.diff_fill(well, true, DIFF_TINT))),
                Detail::Removed(text) => ("\u{2212}", drawn_line(text), theme.text, Some(theme.diff_fill(well, false, DIFF_TINT))),
                Detail::Same(text) => (" ", drawn_line(text), dim, None),
                Detail::Skip(_) | Detail::More(_) | Detail::Left(_) | Detail::Cut { .. } => ("\u{2026}", super::rows::gap_words(line).unwrap_or_default(), dim, None),
                Detail::Exit(code) => (" ", tr_f!("exit {code}", code = code), legible_on(theme.danger, well, theme), None),
            };
            div()
                .w_full()
                .flex()
                .gap(px(design::SM))
                .px(px(design::MD))
                .text_color(color)
                .when_some(fill, |this, fill| this.bg(fill))
                .child(div().w(px(design::MD)).flex_none().text_color(dim).child(mark))
                // A line that is wider than the block goes on in the next line (a word that is wider than the block breaks where it must): the
                // block is where a command is read before it is allowed, and a cut line (`b223`) hid the end of it. A short line is one line, as before.
                .child(div().flex_1().min_w_0().child(SharedString::from(text)))
        }))
        .child(super::code_blocks::rim_in(theme, Form::Chip))
}

/// How many lines the block has when it is shown whole.
fn code_lines(lines: &[Detail]) -> usize {
    lines.iter().filter(|line| !matches!(line, Detail::File(_))).count()
}

/// The files that the block of a permission names, said from the Thread's folder (b818, fix193 t2): the first line of the block of a permission to
/// change a file is the file, and it said the agent's WHOLE path, the very words that the title of the card says above it (`Edit
/// `/private/tmp/.../src/lib.rs`?`). From the folder it is `src/lib.rs`, as the rows of the Thread say it, so the block keeps the place of the file
/// where the title is cut in a narrow card, and no path is said twice in full. The title keeps the agent's words, as it always did. Only a line
/// that IS a file is changed: a line of the change that happens to hold the path is the code's own and stays whole, and a path that is under none of
/// the texts that name the folder (another folder, a folder that shares its first letters) is left as the agent said it.
pub(super) fn files_from_folder(code: &mut [Detail], forms: &chat::folder_forms::Forms) {
    for line in code {
        if let Detail::File(path) = line {
            let under = forms.under(path).to_string();
            *path = under;
        }
    }
}

/// What a row of the list is drawn from. Every row is of one family, whatever it holds: the same height at rest, radius, padding, letter
/// and tones, so that the row for words is told from the others by what is in it and not by how it is drawn.
struct Frame {
    theme: Theme,
    on: On,
    id: u64,
    at: usize,
    /// What a script calls it: `chat-ask-ID-NAME`, and its letter `chat-ask-ID-NAME-badge`.
    name: String,
    /// The row is selected: a step lit, and its letter filled.
    picked: bool,
    /// The keyboard's ring is on it (it is drawn once the keyboard moved something, and not before).
    ring: bool,
    /// The card was answered: nothing in it can be pressed.
    off: bool,
    /// It has a letter that picks it. A line to write that is the whole of the card has none, and has a tone of its own at rest: there is
    /// no other row for it to be like.
    letter: bool,
    /// The card settles on another row: it is the answer of a pick (`settles`) and this is not the row that was picked.
    quiet: bool,
}

/// Whether the card is that of a question that a pick answers (`Spec::answers_by_pick`), now that the answer went: the row that was picked
/// stays lit as a picked row is, and every other row is quieter (`controls::DISABLED`, the look of what cannot be used), so that the eye
/// has the one thing that was chosen while the agent takes it. No new colour, and nothing moves.
pub(crate) fn settles(spec: &Spec, draft: &Draft) -> bool {
    spec.answers_by_pick() && draft.sent
}

/// The tile of a row: a rounded square with the letter that picks the row, the one shape that every row repeats. It is a quiet step lit over the card until the row is picked, and
/// then it takes the accent (`letter_colours`): the picked row is told by its tile and its band, and nothing else of the card is in colour.
fn tile_of(theme: Theme, at: usize, picked: bool) -> Div {
    let (ink, fill) = letter_colours(theme, picked);
    div()
        .size(px(TILE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Mark)
        .bg(fill)
        .text_color(ink)
        .text_size(px(TILE_TEXT))
        .line_height(px(TILE_TEXT))
        .font_weight(crate::theme::medium())
        .child(SharedString::from(badge_of(at)))
}

/// The ink and the fill of the tile of a letter. A letter is words, so it is read at 4.5 to 1: the faintest grey of a dark look reads 4.35 to 1
/// on a step lit of the card (Monokai, Slate, Cursio Dark: `build155`, C6), and it is moved towards the text by as little as makes it so
/// (`legible_on`), where the look's own grey is left as it is when it reads (the light looks). A picked row's tile is the accent in a tint over the card's ground, with the
/// letter in the accent moved to read the same way.
pub(super) fn letter_colours(theme: Theme, picked: bool) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    if picked {
        // accent: press — the tile of a picked row is on, the one place of the card that is in colour
        let accent = theme.accent;
        let fill = mix(ground(theme), accent, TILE_TINT);
        return (legible_on(accent, fill, theme), fill);
    }
    let fill = lit(theme, SELECTED_STEP);
    (legible_on(over(theme.text_faint, fill), fill, theme), fill)
}

/// The ink of the words of a row that is not picked (`LABEL_SHARE`): a step under the text's own over the card's ground.
fn label_ink(theme: Theme) -> gpui_kit::Hsla {
    mix(ground(theme), theme.text, LABEL_SHARE)
}

/// Whether the agent's own words for a choice already say that it recommends it (`Hand-written (Recommended)`): the card adds no second `Recommended` after them.
fn says_recommended(label: &str) -> bool {
    label.to_lowercase().contains("recommended")
}

/// A row of the list, round what it says (`inside`): a band across the card's width (it goes `BAND_SPILL` past the card's padding, so the tile stands under the first letter of
/// the question), with the tile at its left. It has no fill at rest; pointed at it is one step lit, and picked it is the selected tone with the tile in the accent.
fn row_of(frame: Frame, inside: impl IntoElement) -> AnyElement {
    let Frame { theme, on, id, at, name, picked, ring, off, letter, quiet } = frame;
    let (row_name, letter_name) = (format!("chat-ask-{id}-{name}"), format!("chat-ask-{id}-{name}-badge"));
    let row = div()
        .id(("ask-row", id as usize * 64 + at))
        .w_full()
        .min_h(px(ROW_HEIGHT))
        // The rows stand in a box that scrolls once there are more of them than it shows. A row that may shrink there is squeezed down to its
        // minimum and the line of words under its label is drawn over the row below: it keeps the height of its content.
        .flex_none()
        .flex()
        .items_start()
        .gap(px(TILE_GAP))
        .px(px(ROW_PAD))
        .py(px(ROW_PAD))
        .shaped(Form::Chip)
        .text_size(px(ROW_TEXT))
        .when(!letter, |this| this.bg(lit(theme, HOVER_STEP)))
        .when(!off, |this| {
            this.cursor_pointer()
                .map(|tile| crate::controls::fade_fill_with_press(tile, lit(theme, if picked { selected_step(theme.appearance) } else { HOVER_STEP })))
                .active(move |style| style.bg(lit(theme, PRESSED_STEP)))
        })
        .when(picked, |this| this.bg(lit(theme, selected_step(theme.appearance))))
        .when(quiet, |this| this.opacity(controls::DISABLED))
        .when(ring, |this| this.shadow(design::focus_ring(&theme)))
        // The tile is two points taller than a line of the words: it stands in the middle of a box that is one line high, so that it takes no room from the row's own padding.
        .when(letter, |this| this.child(div().flex_none().h(px(LINE_HEIGHT)).flex().items_center().child(named(tile_of(theme, at, picked), move || letter_name.clone()))))
        .child(inside)
        .on_click(move |_: &ClickEvent, window, cx| on(Act::Row(at), window, cx));
    named(row, move || row_name.clone()).into_any_element()
}

/// One row to choose from: its tile, its words, and what it means in words under them (they wrap under the label, quiet). The agent's pick says so once, after the words.
fn choice_row(spec: &Spec, draft: &Draft, at: usize, choice: &Choice, look: &Look<'_>) -> AnyElement {
    let theme = look.theme;
    let picked = draft.picks.contains(&at);
    let frame = Frame {
        theme,
        on: look.on.clone(),
        id: spec.id,
        at,
        name: at.to_string(),
        picked,
        ring: look.focused && draft.keys && draft.cursor == Some(at),
        off: draft.sent,
        letter: true,
        quiet: settles(spec, draft) && !picked,
    };
    let inside = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .min_h(px(LINE_HEIGHT))
                // The line is given, not left to the size of the words: a row a fraction over `ROW_HEIGHT` is a pitch that `pictures::kept` does not count.
                .line_height(px(LINE_HEIGHT))
                .flex()
                .items_start()
                .gap(px(design::XS))
                .text_color(if picked { theme.text } else { label_ink(theme) })
                .child(div().min_w_0().child(SharedString::from(choice.label.clone())))
                .when(choice.best && !says_recommended(&choice.label), |this| this.child(div().flex_none().text_color(dim(theme)).child(tr!("Recommended")))),
        )
        .when_some(choice.note.clone(), |this, note| this.child(anatomy::sub(dim(theme)).mt(px(2.0)).child(SharedString::from(note))));
    row_of(frame, inside)
}

/// The last row, for words of the user's own: a row like the others, with its tile, and the field in the place of the label, with no
/// box of its own (the words and the caret are all there is of it, and the agent's own words for it dim until something is written). It
/// grows by a line when the words need one, the band with it, and the rows above do not move for it.
fn other_row(spec: &Spec, draft: &Draft, look: &mut Look<'_>) -> AnyElement {
    let theme = look.theme;
    let (id, at) = (spec.id, spec.rows.len());
    let alone = spec.rows.is_empty();
    let frame = Frame {
        theme,
        on: look.on.clone(),
        id,
        at,
        name: "other".to_string(),
        picked: draft.other,
        ring: look.focused && draft.keys && draft.cursor == Some(at),
        off: draft.sent,
        letter: !alone,
        quiet: settles(spec, draft) && !draft.other,
    };
    let inside = match look.field.take() {
        // A press in the field is the field's own (the caret, a selection): it is no press on the row, which would put a picked row back.
        Some(field) => named(
            div().flex_1().min_w_0().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(field),
            move || format!("chat-ask-{id}-field"),
        )
        .into_any_element(),
        None => div().flex_1().min_w_0().min_h(px(LINE_HEIGHT)).flex().items_center().text_color(dim(theme)).child(SharedString::from(field_words(spec))).into_any_element(),
    };
    // A card that takes files has the button for them at the end of the row, and what is attached (with what was refused) under the field. The button is a little taller than
    // a line of the words: it stands in the middle of that line and takes no room from the row's own padding.
    let inside = match look.attach.take() {
        Some(attach) => div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(design::XS))
            .child(inside)
            .child(div().flex_none().h(px(LINE_HEIGHT)).flex().items_center().child(attach))
            .into_any_element(),
        None => inside,
    };
    let inside = match look.files.take() {
        Some(files) => div().flex_1().min_w_0().flex().flex_col().child(div().w_full().flex().child(inside)).child(files).into_any_element(),
        None => inside,
    };
    row_of(frame, inside)
}

/// How much of the rows of a question shows `since` the pager came to it: none at the start and all of them from the end of
/// `Tempo::COME` (100 ms, outCubic) on, to the last bit. The rows of the question that it left are gone in the frame that it moves, as an
/// ask row is when it is answered (the recording shows no more), so what moves is the new rows coming and nothing slides.
pub(crate) fn pager_mix(since: Duration) -> f32 {
    Tempo::COME.curve.at(since.as_secs_f32() / Tempo::COME.time.as_secs_f32())
}

/// Whether the rows of a question come, as `pager_mix` says, when the card is drawn: the pager came to it (the second question of a set and
/// on, and a card that the pager moved, back as well as on).
pub(crate) fn fades(spec: &Spec, draft: &Draft) -> bool {
    spec.step.is_some_and(|(at, _)| at > 0) || (spec.pager().is_some() && draft.moved > 0)
}

/// Whether the card comes up from a little below (`design::motion::TRAY_IN`, what every card docked over the field does when it comes): a question that is asked alone and the first one
/// of a set do. A question that the pager came to (`fades`) does not: the pager keeps the card where it is and only clears its rows in (`pager_mix`), so nothing slides, and a set that is
/// asked as asks of its own (the fields of a form, a program that keeps no answers) gives each question an id, so its card would otherwise rise again at every question.
pub(crate) fn comes_up(spec: &Spec, draft: &Draft) -> bool {
    !fades(spec, draft)
}

/// The rows of a question that the pager came to, coming as `pager_mix` says. The first question of a set comes with its card in one
/// frame, as every card does, and where motion is not wanted none moves. The state of the move is kept by the id of the question and by
/// how many times the pager moved the card: a new question is a new move, a question that is gone back to is one too, and the same one
/// drawn again goes on with its own.
fn paged(rows: Stateful<Div>, spec: &Spec, draft: &Draft) -> AnyElement {
    widgets::eased(fades(spec, draft) && widgets::moves(), rows, ("ask-page", page_key(spec, draft)), Tempo::COME.time, |rows, done| {
        rows.opacity(pager_mix(Tempo::COME.time.mul_f32(done)))
    })
}

/// What the state of the fade of a card's rows is kept by: the card, and how many times the pager moved it.
fn page_key(spec: &Spec, draft: &Draft) -> usize {
    spec.id as usize * 1024 + draft.moved % 1024
}

/// What the chevron of the head and the pill that the card shuts to are called, and the key that does the same from the keyboard
/// (`build156_when_things_go_away`, D6; `ChatView::ask_toggle_shut`): the card is out of the way of what it covers and comes back, with no pointer.
pub(crate) const HIDE: &str = tr_const!("Hide");
pub(crate) const SHOW: &str = tr_const!("Show");

/// The key that does the same from the keyboard, in the words of the system: Option and H on a Mac, Alt and H on a PC (`ChatView::ask_toggle_shut` reads the `alt` modifier and `h`).
pub(crate) fn shut_key() -> &'static str {
    crate::keymap::live::chord_or("\u{2325}H", "alt-h")
}

/// The collapse of the head, at the right of its first line: a minus in a square button that shuts the card to its pill, as the tray of a questionnaire has it. It says `Hide`
/// and its key when it is rested on.
fn shut_button(id: u64, theme: Theme, on: On) -> AnyElement {
    let button = div()
        .id(("ask-shut", id as usize))
        .size(px(controls::ICON_BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Control)
        .cursor_pointer()
        .map(|button| crate::controls::fade_fill(button, lit(theme, HOVER_STEP)))
        .tooltip(widgets::tip(tr!(HIDE), None, Some(shut_key().to_string()), theme))
        .child(glyph(assets::MINUS, controls::ICON, dim(theme)))
        .on_click(move |_: &ClickEvent, window, cx| on(Act::Shut(true), window, cx));
    named(button, move || format!("chat-ask-{id}-shut")).into_any_element()
}

/// Where the card is in its set, between the two arrows that go back and on: `<  2 of 5  >`. An arrow that has nowhere to go stays, faint
/// and with no press, so that the group does not move from one question to the next. `None` for a card that has no pager.
fn pager_group(spec: &Spec, draft: &Draft, words: &str, theme: Theme, on: &On) -> Option<AnyElement> {
    let (at, of) = spec.pager()?;
    let pages = draft.pages(spec, words)?;
    let id = spec.id;
    let place = div().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(tr_f!("{} of {of}", at + 1, of = of)));
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .child(pager_arrow(id, true, pages.back, at.saturating_sub(1), theme, on.clone()))
            .child(named(place, move || format!("chat-ask-{id}-steps")))
            .child(pager_arrow(id, false, pages.on, at + 1, theme, on.clone()))
            .into_any_element(),
    )
}

/// One arrow of the pager, a chevron that is a quiet button of the foot: back to the question before, or on to the one after. Where there
/// is nowhere to go it is faint, takes no press and shows no hand.
fn pager_arrow(id: u64, back: bool, live: bool, to: usize, theme: Theme, on: On) -> AnyElement {
    let (id_word, name) = if back { ("ask-prev", "prev") } else { ("ask-next", "next") };
    let chevron = glyph(assets::CHEVRON_RIGHT, 12.0, if live { dim(theme) } else { theme.text_faint })
        .when(back, |chevron| chevron.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(0.5))))
        .when(!live, |chevron| chevron.opacity(0.5));
    let button = div()
        .id((id_word, id as usize))
        .size(px(controls::ICON_BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Control)
        .when(live, |button| {
            button
                .cursor_pointer()
                .map(|button| crate::controls::fade_fill(button, lit(theme, HOVER_STEP)))
                .on_click(move |_: &ClickEvent, window, cx| on(Act::Step(to), window, cx))
        })
        .child(chevron);
    named(button, move || format!("chat-ask-{id}-{name}")).into_any_element()
}

/// What the shut card's pill says: how many are asked, `Approvals (N)` for a permission and `Questions (N)` for the rest. The card that asks to sign in is neither
/// (its one way is a button, so it is drawn as a permission, and several ways are rows): it is one fact about the agent whose name stands in the pane's head, so
/// its pill says that fact and counts nothing.
fn pill_words(spec: &Spec) -> String {
    if spec.sign_in {
        return tr!("Not signed in").to_string();
    }
    format!("{} ({})", if spec.permits() { tr!("Approvals") } else { tr!("Questions") }, spec.pending())
}

/// The card, shut to a pill that says how many are asked.
pub(crate) fn pill(spec: &Spec, look: &Look<'_>) -> AnyElement {
    let theme = look.theme;
    let id = spec.id;
    let on = look.on.clone();
    let words = pill_words(spec);
    let pill = div()
        .id(("ask-pill", id as usize))
        .h(px(controls::CONTROL))
        .px(px(design::MD))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .shaped(Form::Card)
        .bg(ground(theme))
        .edged(edge(theme))
        .map(|pill| crate::controls::fade_fill(pill, lit(theme, HOVER_STEP)))
        .cursor_pointer()
        .text_size(px(12.5))
        .text_color(theme.text)
        .tooltip(widgets::tip(tr!(SHOW), None, Some(shut_key().to_string()), theme))
        .child(SharedString::from(words))
        .child(glyph(assets::CHEVRON_UP, 12.0, theme.text_faint))
        .on_click(move |_: &ClickEvent, window, cx| on(Act::Shut(false), window, cx));
    div().w_full().flex().justify_start().child(named(pill, move || format!("chat-ask-{id}-open"))).into_any_element()
}

/// What the card draws of its question, whether `more` (and then `less`) stands under it, and whether the first lines clamp it. A permission is
/// cut by its letters where it is longer than `PERMISSION_HEAD` and never by lines, so that its end is not lost to the width of the card without
/// a word (`b223`); any other question is clamped to `QUESTION_LINES` lines until it is asked for whole.
fn question_shown(spec: &Spec, whole: bool) -> (String, bool, bool) {
    let letters = spec.question.chars().count();
    if spec.permits() || spec.permission_list {
        let long = letters > PERMISSION_HEAD;
        let words = if long && !whole {
            format!("{}\u{2026}", crate::graphemes::head(&spec.question, PERMISSION_HEAD - 1))
        } else {
            spec.question.clone()
        };
        return (words, long, false);
    }
    let long = spec.question.lines().count() > QUESTION_LINES || letters > QUESTION_LINES * 80;
    (spec.question.clone(), long, long && !whole)
}

/// Whether the agent's own label over a question only says that it needs the person (`Need input`, the words that an agent puts when it has nothing to call the question): the card
/// says `Questions` then, which is what it is, and keeps a label that tells something (`Scope`, `Goal`).
fn is_generic_title(title: &str) -> bool {
    // Every word of such a label is one of these (`Need input`, `Input needed:`, `A question`, `Questions for you`), so a label with one more word in it tells something.
    const FILLER: [&str; 10] = ["a", "for", "input", "need", "needed", "needs", "question", "questions", "you", "your"];
    let lower = title.to_lowercase();
    let mut words = lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).peekable();
    words.peek().is_some() && words.all(|word| FILLER.contains(&word))
}

/// The words of the card's title line, the quiet line over the question: the label the agent put there, and `Questions` where it put none (or only that it needs input) and the card
/// asks questions: rows to choose from, or a line to write. A permission of Allow and Reject, a sign-in and a plan have no title of their own to say, and none has this line: the card of Allow and
/// Reject carries no label of the agent's (`spec_of` sets `Spec::title` for a question and for the select of an extension), and the label of a plan stands over its question as it did (the pill they shut to says `Approvals`).
pub(crate) fn title_words(spec: &Spec) -> Option<String> {
    let own = spec.title.as_deref().map(str::trim).filter(|title| !title.is_empty());
    let asks = matches!(spec.foot, Foot::Pick) && !spec.sign_in && !spec.permission_list && spec.plan.is_none();
    match own {
        Some(title) if !is_generic_title(title) => Some(title.to_string()),
        _ if asks => Some(tr!(QUESTIONS).to_string()),
        _ => None,
    }
}

/// The card.
pub(crate) fn card(spec: &Spec, draft: &Draft, mut look: Look<'_>, words: &str, cx: &mut App) -> AnyElement {
    let theme = look.theme;
    let id = spec.id;
    let on = look.on.clone();
    let off = draft.sent;
    // A plan that reads as steps is drawn as rows on a rail with their count in the head; any other plan is the well it always was (`plan_body`).
    let plan_rows = spec.plan.as_deref().and_then(plan_steps::read);
    // What the question is, cut after a few lines (a permission: a few letters) until it is asked for whole.
    let (said, long, cut_question) = question_shown(spec, draft.whole_question);
    // The card's quiet title, read first: what the agent called the question, or `Questions` (`title_words`). It stands on a line of its own with the collapse at its right; the card of a
    // plan has its count and its word at the right of its first line, so the agent's own label stands over its question as a dim line, as it did.
    let title_line = if spec.plan.is_none() { title_words(spec) } else { None };
    let title_over = if spec.plan.is_some() { spec.title.clone() } else { None };
    // The question is the name of the card, the largest line of it: `QUESTION_TEXT` over `QUESTION_LINE`, regular, cut after a few of its lines.
    let question = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(design::XS))
        .children(title_over.map(|title| {
            div().text_size(px(THREAD_META)).line_height(relative(1.4)).font_weight(crate::theme::medium()).text_color(dim(theme)).child(SharedString::from(title))
        }))
        .child(
            div()
                .text_size(px(QUESTION_TEXT))
                .line_height(px(QUESTION_LINE))
                .text_color(theme.text)
                .when(cut_question, |this| this.max_h(px(QUESTION_LINE * QUESTION_LINES as f32)).overflow_hidden())
                .child(SharedString::from(said)),
        )
        .when(long, |this| {
            let on = on.clone();
            let whole = draft.whole_question;
            this.child(named(
                div()
                    .id(("ask-more", id as usize))
                    .w_full()
                    .cursor_pointer()
                    .text_size(px(THREAD_META))
                    .text_color(dim(theme))
                    .child(if whole { "less" } else { "more" })
                    .on_click(move |_: &ClickEvent, window, cx| on(Act::WholeQuestion(!whole), window, cx)),
                move || format!("chat-ask-{id}-more"),
            ))
        })
        // What the agent adds under the question is the dim line of the head (`anatomy::sub`).
        .children(spec.notes.iter().map(|note| anatomy::sub(dim(theme)).child(SharedString::from(note.clone()))))
        // Where no other agent is signed in on this Mac the card of a sign-in says so, once, under its own line: there is nothing to go on with, and no button for it.
        .children((spec.sign_in && spec.way_on == WayOn::Nobody).then(|| named(anatomy::sub(dim(theme)).child(SharedString::from(tr_f!("No other agent is signed in on {}.", crate::this_computer::in_a_sentence()))), || "chat-continue-with-none".to_string())));
    // `Subagent` where a child agent asks: a small chip before the words of the head.
    let badge = spec.badge.clone().map(|badge| {
        div()
            .h(px(controls::CAP))
            .px(px(design::XS + 2.0))
            .flex_none()
            .flex()
            .items_center()
            .shaped(Form::Chip)
            .bg(design::fill(&theme, Tone::Sunken))
            .text_size(px(11.0))
            .text_color(dim(theme))
            .child(SharedString::from(badge))
    });
    let head = match title_line {
        // The title line, and the question under it on the whole width of the card.
        Some(title) => div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(TITLE_GAP))
            .child(
                div()
                    .w_full()
                    .h(px(controls::ICON_BUTTON))
                    .flex()
                    .items_center()
                    .gap(px(anatomy::GAP))
                    .children(badge)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(THREAD_META))
                            .line_height(px(LINE_HEIGHT))
                            .text_color(dim(theme))
                            .child(SharedString::from(title)),
                    )
                    .child(shut_button(id, theme, on.clone())),
            )
            .child(question),
        None => div()
            .w_full()
            .flex()
            .items_start()
            .gap(px(anatomy::GAP))
            .children(badge.map(|badge| badge.mt(px(2.0))))
            .child(question)
            // The card of a plan that is answered in the field says its count in the words of its head (`plan_ready::head`), not in a chip of its own.
            .children(plan_rows.as_ref().filter(|_| spec.plan_at.is_none()).map(|rows| plan_body::count(id, theme, rows.steps.len())))
            // The word that shows the plan as the Markdown it was written in, and back, where the card has a plan (b3657).
            .children(spec.plan.is_some().then(|| plan_body::mode(id, theme, draft.plan_source, on.clone())))
            .child(shut_button(id, theme, on.clone())),
    };
    // A command or a change, as lines in a sunken block, cut until it is asked for whole.
    let total = code_lines(&spec.code);
    let cut_code = total > CODE_LINES && !draft.whole_code;
    // A sign-in has no block: what the agent said of why is behind `Details`, in plain words (`details_of`).
    let details = details_of(spec, draft, theme, &on);
    let code = (!spec.code.is_empty() && !spec.sign_in).then(|| {
        let shown = if cut_code { CODE_LINES + usize::from(matches!(spec.code.first(), Some(Detail::File(_)))) } else { usize::MAX };
        let on = on.clone();
        let whole = draft.whole_code;
        let block = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(design::XS))
            .child(code_block(&spec.code, shown, theme, look.mono))
            .when(total > CODE_LINES, |this| {
                this.child(named(
                    div()
                        .id(("ask-code-more", id as usize))
                        .w_full()
                        .cursor_pointer()
                        .px(px(design::SM))
                        .text_size(px(THREAD_META))
                        .text_color(dim(theme))
                        .child(SharedString::from(if whole { tr!("show less").to_string() } else { tr_n!(total, "show all {n} line", "show all {n} lines") }))
                        .on_click(move |_: &ClickEvent, window, cx| on(Act::WholeCode(!whole), window, cx)),
                    move || format!("chat-ask-{id}-all"),
                ))
            });
        named(block, move || format!("chat-ask-{id}-code"))
    });
    // The pictures that go with it, in a well of their own between the words and the block or the rows.
    let pictures = pictures::strip(spec, &look);
    // The rows, and the last of them for words of the user's own.
    let mut rows: Vec<AnyElement> = spec.rows.iter().enumerate().map(|(at, choice)| choice_row(spec, draft, at, choice, &look)).collect();
    if spec.other.is_some() {
        rows.push(other_row(spec, draft, &mut look));
    }
    // The rows stand a little apart, and as wide as the band of a row goes: `BAND_SPILL` past the card's padding at each side (the body that holds them is that much wider, see below).
    // More rows than `LIST_MOST` is tall for scroll in their own box, with the edge of the one that is cut showing that there are more.
    let list = (!rows.is_empty()).then(|| {
        div()
            .id(("ask-rows", id as usize))
            .flex()
            .flex_col()
            .gap(px(ROWS_APART))
            .mx(px(-BAND_SPILL))
            .max_h(px(LIST_MOST))
            .overflow_y_scroll()
            .children(rows)
    });
    let list = list.map(|list| paged(list, spec, draft));
    // The foot: where in a set it is, what is said once if the answer could not go, and the buttons.
    let note = draft.failed.map(|why| div().text_size(px(THREAD_META)).text_color(red(theme)).child(why));
    // Where it is in a set of questions is said in words, between the two arrows that go back and on where the program keeps the answers
    // (`pager_group`); the fields of a form are asked one after the other, and have the words alone.
    let steps = pager_group(spec, draft, words, theme, &on).or_else(|| {
        spec.step.map(|(at, of)| div().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(tr_f!("{} of {of}", at + 1, of = of))).into_any_element())
    });
    let pending = (spec.behind > 0).then(|| div().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(tr_f!("{} pending", spec.pending()))));
    // A question that the agent asked and does not wait for says so, quietly: it can be answered when the person likes, and the turn goes on without it.
    let later = spec.later.then(|| {
        named(div().text_size(px(THREAD_META)).text_color(dim(theme)).child(tr!("The agent can keep working")), move || format!("chat-ask-{id}-later"))
    });
    // The way on that a sign-in card has besides its way in: `Continue with NAME`, as the limit line has it, which asks the window to go on with the agent that is ready
    // (`ChatEvent::PickAgent`, `Workspace::pick_agent`), and a chevron after it where more than one is ready. A quiet word, not one of the keyed buttons: it takes no stop of
    // the keyboard's ring and no letter.
    let continue_with = match &spec.way_on {
        WayOn::Agents { label, list } if spec.sign_in => Some(way_on_buttons(id, label, list, off, look.door.clone(), theme, cx)),
        _ => None,
    };
    // The keys that the buttons say (`key_hints`): Return's cap is on the button that the keyboard's ring is round, once the keyboard has been used in the card.
    let keyed = look.focused && draft.keys;
    let buttons = match &spec.foot {
        Foot::Pick => {
            let (skip, send) = (on.clone(), on.clone());
            let sendable = draft.can_send(spec, words);
            let says = |act: Act| key_hints::key_of(act, spec, draft, keyed).map(|key| (key, id));
            // The card that asks to sign in has no button that gives it up: its rows are the ways, and leaving is Escape.
            let mut buttons = Vec::new();
            if !spec.sign_in {
                buttons.push(foot_button(
                    Btn { id: ("ask-skip", id as usize).into(), name: format!("chat-ask-{id}-skip"), label: tr!("Skip").to_string(), weight: Weight::Ghost, tip: None, off, key: says(Act::Skip) },
                    theme,
                    cx,
                    move |window, cx| skip(Act::Skip, window, cx),
                ));
            }
            // A question that a pick answers has no button to send it: the press is the answer. The row for words keeps its `Continue` while
            // that row is the one that is open, since words are sent when the person says they are done.
            if !spec.answers_by_pick() || draft.other {
                buttons.push(foot_button(
                    Btn { id: ("ask-send", id as usize).into(), name: format!("chat-ask-{id}-send"), label: send_label(spec).to_string(), weight: Weight::Primary, tip: None, off: off || !sendable, key: says(Act::Send) },
                    theme,
                    cx,
                    move |window, cx| send(Act::Send, window, cx),
                ));
            }
            buttons.extend(continue_with);
            anatomy::foot(buttons).flex_none().into_any_element()
        }
        Foot::Permit { allow, reject, always } => {
            // What the `Always allow` button says of what it covers depends on the room the line has for it beside the other two, as it was. The keys that the buttons say
            // (`key_hints`) come after the words and never take their room: where the line has no room left for the caps beside the words that were chosen, the buttons say
            // none (a hint is not worth a second line of buttons).
            let others: Vec<&str> = reject.iter().map(|verb| verb.label.as_str()).chain(std::iter::once(allow.label.as_str())).collect();
            let said = always.as_ref().map(|always| quiet_words(spec, always, &others, look.across));
            let caps = key_hints::fit(said.as_ref().map(|said| said.label.as_str()), &others, look.across);
            let says = |act: Act| if caps { key_hints::key_of(act, spec, draft, keyed).map(|key| (key, id)) } else { None };
            let mut buttons = Vec::new();
            if let (Some(always), Some(said)) = (always, said) {
                let name = match always.offer {
                    Some(offer) => format!("chat-ask-{id}-{offer}"),
                    None => format!("chat-ask-session-{id}"),
                };
                let tap = on.clone();
                buttons.push(foot_button(
                    Btn { id: ("ask-always", id as usize).into(), name, label: said.label, weight: Weight::Ghost, tip: Some(said.tip), off, key: says(Act::Always) },
                    theme,
                    cx,
                    move |window, cx| tap(Act::Always, window, cx),
                ));
            }
            if let Some(reject) = reject {
                let tap = on.clone();
                buttons.push(foot_button(
                    Btn { id: ("ask-reject", id as usize).into(), name: format!("chat-ask-{id}-{}", reject.offer), label: reject.label.clone(), weight: Weight::Quiet, tip: None, off, key: says(Act::Reject) },
                    theme,
                    cx,
                    move |window, cx| tap(Act::Reject, window, cx),
                ));
            }
            let tap = on.clone();
            buttons.push(foot_button(
                Btn {
                    id: ("ask-allow", id as usize).into(),
                    name: format!("chat-ask-{id}-{}", allow.offer),
                    label: allow.label.clone(),
                    weight: Weight::Primary,
                    // The one way of a sign-in has what the agent says of it for its tip (its name for it may be a command).
                    tip: spec.sign_tip.clone(),
                    off,
                    key: says(Act::Allow),
                },
                theme,
                cx,
                move |window, cx| tap(Act::Allow, window, cx),
            ));
            // The ring of the keyboard is on the button it is on, while the card has it (as the rows have theirs).
            let ring = keyed;
            let mut ringed: Vec<AnyElement> =
                buttons.into_iter().enumerate().map(|(at, button)| permit_ring(button, (ring && draft.cursor == Some(at)).then_some(id), theme)).collect();
            let allow = ringed.pop();
            // The approval of a plan has an arrow beside `Implement` (`plan_ready::split`): here, in a new Thread, copy.
            let allow = match (allow, spec.plan_at) {
                (Some(allow), Some(at)) => Some(plan_ready::split(allow, id, at, theme, look.door.clone(), off)),
                (allow, _) => allow,
            };
            let always = always.as_ref().map(|_| ringed.remove(0));
            // The way on of a sign-in stands where `Always allow` stands, at the left of the way in (a card has the one or the other, never both).
            permit_buttons(always.or(continue_with), ringed, allow)
        }
    };
    // The note, the places of a set and the count of what waits stand at the left of the buttons while there is room for both, and over them
    // when there is not (the buttons are never given less than they need).
    let left = steps.is_some() || pending.is_some() || later.is_some() || note.is_some();
    let foot = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_end()
        .gap_x(px(anatomy::GAP))
        .gap_y(px(anatomy::GAP))
        .when(left, |foot| {
            foot.child(div().flex_1().min_w_0().flex().items_center().gap(px(anatomy::GAP)).children(steps).children(pending).children(later).children(note))
        })
        .child(buttons);
    // The frame of a card of step 2 (`frame`): the anatomy's corner and padding, the tight shadow and the one ring.
    let card = frame(theme, id).child(head);
    // What is between the words of a card and its buttons scrolls when the card is taller than the window has room for, and the buttons stay
    // in view. A card with pictures is given its room (`room_of`, so that its pictures take what the rows leave); any other card is as tall
    // as it is, up to what the pane leaves it with the field under it (`cap_of`: the least window of the app is the one that has less than
    // a diff and its buttons need). A card with nothing between its words and its buttons has no middle to scroll. The middle has no name of
    // its own for a script: the layout lint takes every `chat-ask-N-*` box of a card for one of a family that must not overlap, and the
    // middle holds the others.
    // The plan that is asked to be approved, set as the Thread sets an answer, where there is one (`plan_body`).
    let plan = spec.plan.as_deref().map(|plan| plan_body::block(spec, draft, &look, plan, plan_rows.as_ref()));
    let has_body = pictures.is_some() || plan.is_some() || code.is_some() || details.is_some() || list.is_some();
    let card = if has_body {
        let most = if pictures.is_some() { look.room } else { look.cap };
        card.max_h(px(most)).child(
            div()
                .id(("ask-body", id as usize))
                // The box is `BAND_SPILL` wider than the card's inside at each side and keeps that much of its own padding, so that what it holds stands where it did and the bands
                // of the rows, which go that far past the padding of the card, are inside the box that clips them.
                .mx(px(-BAND_SPILL))
                .px(px(BAND_SPILL))
                .min_h(px(0.0))
                .flex()
                .flex_col()
                .gap(px(anatomy::GAP))
                .overflow_y_scroll()
                .children(pictures)
                .children(plan)
                .children(code)
                .children(details)
                .children(list),
        )
    } else {
        card
    };
    // The rows of a sign-in answer by a press and the card has no button to give it up: its foot would be an empty strip, unless the way on is there.
    let bare = spec.sign_in && matches!(spec.foot, Foot::Pick) && spec.answers_by_pick() && !draft.other && !matches!(spec.way_on, WayOn::Agents { .. });
    // Under `Sign in` of a card whose agent signs in at the terminal of the pane (`ChatView::sign_in_card_line`): one quiet line of what happens when it is pressed, where the code that
    // the browser shows is pasted, and where the person is back.
    let opens = spec
        .sign_opens
        .as_ref()
        .filter(|_| spec.sign_in)
        .map(|line| named(anatomy::sub(dim(theme)).child(SharedString::from(line.clone())), move || format!("chat-ask-{id}-opens")));
    named(card.when(!bare, |card| card.child(foot)).children(opens), move || format!("chat-ask-{id}")).into_any_element()
}

/// How many lines of what the agent said of why it wants signing in are shown when `Details` is open: what is longer is the agent's own screen's.
const DETAIL_LINES: usize = 8;

/// What the agent said of why it wants signing in (`Spec::code` of a sign-in), behind `Details`: a quiet word at the left that opens its lines
/// as small plain words under it, and shuts them by the same word (its chevron turns: `chat_states::details_trigger`, the one trigger of every card of the Thread). It is never the sunken block that a command is (the words are the agent's, said to be read once,
/// and a black box made them look like something to run). `None` where the card is not a sign-in or the agent said nothing.
fn details_of(spec: &Spec, draft: &Draft, theme: Theme, on: &On) -> Option<AnyElement> {
    if !spec.sign_in {
        return None;
    }
    let lines: Vec<String> = spec
        .code
        .iter()
        .filter_map(|detail| match detail {
            Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => Some(text.as_str()),
            _ => None,
        })
        .flat_map(str::lines)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(DETAIL_LINES)
        .map(str::to_string)
        .collect();
    if lines.is_empty() {
        return None;
    }
    let (id, whole, on) = (spec.id, draft.whole_code, on.clone());
    let toggle = named(
        div()
            .id(("ask-details", id as usize))
            .w_full()
            .cursor_pointer()
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .lit_shaped(&theme, Lit::Link)
            .child(crate::chat_states::details_trigger(whole, theme.text_faint))
            .on_click(move |_: &ClickEvent, window, cx| on(Act::WholeCode(!whole), window, cx)),
        move || format!("chat-ask-{id}-details"),
    );
    let said = whole.then(|| {
        named(
            div()
                .w_full()
                .flex()
                .flex_col()
                .text_size(px(THREAD_META))
                .line_height(relative(1.4))
                .text_color(dim(theme))
                .children(lines.into_iter().map(|line| div().child(SharedString::from(line)))),
            move || format!("chat-ask-{id}-details-lines"),
        )
    });
    Some(div().w_full().flex().flex_col().gap(px(design::XS)).child(toggle).children(said).into_any_element())
}

/// How tall a card may be in a window of this height (both in points) before the middle of a card with pictures scrolls: what is left of
/// the window when the thread above the card keeps a few lines of its own and the field under it keeps its place. A short window gives
/// a card no less than it needs for its words and its buttons, and a tall one no more than a screen of rows. It is never more than
/// `cap_of`, so that in a short window the field under the card is not pushed out of the pane. `field` is how high the field under the card is at
/// rest (`field::rest_height` of the card's shape).
pub(crate) fn room_of(window_height: f32, field: f32) -> f32 {
    (window_height - ROOM_KEPT).clamp(ROOM_LEAST, ROOM_MOST).min(cap_of(window_height, field))
}

/// How tall any card may be in a window of this height (both in points) before its middle scrolls: what is left of the pane of the thread
/// when the bars over it and the padding under it are taken out (`OVER`, `UNDER`) and so is the field under the card with its two gaps. It
/// is no less than a card needs for its words and its buttons (`pictures::CARD_KEEPS`), which only a window shorter than the least window
/// of the app is given. A card that is shorter than this is as tall as it is, and the thread over it is what is left. `field` is how high the field
/// is at rest (`field::rest_height` of the card's shape: the row of 44 where the pane has the room for it, the stacked card of 80 where not).
pub(crate) fn cap_of(window_height: f32, field: f32) -> f32 {
    let below = field + 2.0 * S2;
    (window_height - OVER - UNDER - below).max(pictures::CARD_KEEPS)
}

/// The word that the line of a refused permission begins with (`Skipped cargo test`), said here once: the line and the Find both say it.
const SKIPPED_LINE: &str = tr_const!("Skipped");

/// What the Find looks for in the line that is left of an answered ask, as the line says it (`line`): `Skipped <command>` for a refused call, and `Plan Not
/// approved \u{b7} No, keep planning` or `Plan Approved` for the approval of a plan, which `kind` (the kind of the call that the ask is about) says it is. Nothing
/// for the other asks: what they say is their question and their offers, which the Find reads already.
pub(crate) fn answered_find_words(ask: &Ask, answer: &chat::Answer, kind: &str) -> String {
    if is_plan(ask, kind) {
        let (question, said) = line_texts(ask, answer, kind, None);
        return format!("{question} {said}");
    }
    if ask.what == AskKind::Permission && ask.shape.head.is_none() && !answer.ok {
        return format!("{} {}", tr!(SKIPPED_LINE), skipped_permission_command(ask));
    }
    String::new()
}

/// The command or target of a refused permission, for its `Skipped <command>` line: all of it (`b223`), for the line is what is left of what was
/// refused, and it goes on in the next line where the Thread is narrow.
pub(crate) fn skipped_permission_command(ask: &Ask) -> String {
    if let Some(cmd) = govern::command_of(&ask.details).map(first_line).filter(|cmd| !cmd.is_empty()) {
        return crate::chat_tools::clean_shell(cmd).to_string();
    }
    let title = first_line(&ask.title).trim_end_matches('?');
    // A tool of an MCP server is left as the card asked it (`permission_question`): the tool and the server.
    if let Some((server, name)) = crate::chat_tools::server_of(title) {
        return format!("{name} {} {server}", crate::chat_tools::server_call_joint());
    }
    crate::chat_tools::clean_shell(title).to_string()
}

/// The kind of the call that asks for a plan to be approved (`ExitPlanMode` of Claude Code, the plan review of Codex).
pub(crate) const PLAN_CALL: &str = "switch_mode";

/// The most letters of the agent's own word for what was chosen that the line of a plan says (`Yes, and manually approve edits` is 31).
const LONGEST_CHOICE: usize = 60;

/// Whether an ask is the approval of a plan, when the call that it is about is of the kind `kind`.
fn is_plan(ask: &Ask, kind: &str) -> bool {
    kind == PLAN_CALL && ask.what == AskKind::Permission && ask.shape.head.is_none()
}

/// What the line of a plan's approval says after `Plan`: whether it was approved, and the agent's own words of the choice (`Approved \u{b7} Yes, and manually
/// approve edits`, `Not approved \u{b7} No, keep planning`). The call has no row (`PermissionPairs::tool_hidden`) and the plan itself stands where the agent
/// said it, so this line is what is left to say what a person chose, and which of the agent's ways (`manually approve edits`) it was. A word of the choice
/// is the agent's text: the first line of it, without the characters that turn a line round and at most `LONGEST_CHOICE` letters, and the word that a turn
/// that ended with no answer was left with (`Skipped`) is no choice.
pub(crate) fn plan_verdict(answer: &chat::Answer) -> String {
    let verdict = if answer.ok { tr!("Approved") } else { tr!("Not approved") };
    let chosen = answer.label.as_deref().filter(|label| *label != chat::SKIPPED).map(|label| cut_to(first_line(label), LONGEST_CHOICE)).filter(|label| !label.is_empty());
    match chosen {
        Some(label) => format!("{verdict} \u{b7} {label}"),
        None => verdict.to_string(),
    }
}

/// The two parts of the line that is left of an answered ask: the question in the quiet words and the answer in the plain ones, the answer with where it
/// was answered from when that was not here. The line of a plan says `Plan` and how it went; every other ask says its question and `Allowed`, `Rejected`
/// or what was chosen.
pub(crate) fn line_texts(ask: &Ask, answer: &chat::Answer, kind: &str, from: Option<String>) -> (String, String) {
    if is_plan(ask, kind) {
        return (tr!("Plan").to_string(), line_words(&plan_verdict(answer), from));
    }
    (line_question(ask, kind), line_words(&answer_words(ask, answer), from))
}

/// The line that is left of an ask that was answered: the question in the quiet words, the answer in the plain ones. A script finds it by
/// the number of the ask, and its question by `chat-answered-words-N`. Its words begin on the text edge of the Thread, where the words of every other row begin; they stood 8 points in, a step of
/// their own between the answer above and the row of a tool under, and the buttons of a plan's door under them (`plan_door::under`) have the same edge.
pub(crate) fn line(ask: &Ask, answer: &chat::Answer, kind: &str, from: Option<String>, names: Option<&[String]>, theme: Theme) -> AnyElement {
    let id = ask.id;
    if ask.what == AskKind::Permission && ask.shape.head.is_none() && !answer.ok && !is_plan(ask, kind) {
        let skipped = line_words(tr!(SKIPPED_LINE), from);
        let cmd = skipped_permission_command(ask);
        return named(
            div()
                .id(("answered", id as usize))
                .w_full()
                .flex()
                .items_baseline()
                .gap(px(design::SM))
                .py(px(design::XS))
                .text_size(px(THREAD_ROW))
                .text_color(dim(theme))
                .child(div().flex_none().child(SharedString::from(skipped)))
                .when(!cmd.is_empty(), |this| this.child(div().min_w_0().child(SharedString::from(cmd)))),
            move || format!("chat-answered-{id}"),
        )
        .into_any_element();
    }
    // A question leaves ONE card of the Thread's own style (a row for each question of a set), not a bare line (`record`).
    if let Some(rows) = record::entries(ask, answer, names, from.as_deref()) {
        return record::card(ask, rows, theme);
    }
    let (question, said) = line_texts(ask, answer, kind, from);
    named(
        div()
            .id(("answered", id as usize))
            .w_full()
            .flex()
            .items_baseline()
            .gap(px(design::SM))
            .py(px(design::XS))
            .text_size(px(THREAD_ROW))
            .child(named(div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(question)), move || format!("chat-answered-words-{id}")))
            .child(div().flex_none().text_color(theme.text).child(SharedString::from(said))),
        move || format!("chat-answered-{id}"),
    )
    .into_any_element()
}

mod plan_body;
mod plan_steps;
mod always_words;
mod shell_words;
pub(super) mod record;
mod key_hints;
pub(super) mod plan_ready;
pub(super) use plan_body::said_above as plan_said_above;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use plan_body::fold_height as plan_fold;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod long_lists_tests;
#[cfg(test)]
mod whole_command_tests;
#[cfg(test)]
mod bidi_doors_tests;
#[cfg(test)]
mod said_once_tests;
#[cfg(test)]
mod always_words_tests;
#[cfg(test)]
mod secret_card_tests;
#[cfg(test)]
mod sign_in_words_tests;
#[cfg(test)]
mod key_hint_tests;
#[cfg(test)]
mod plan_ready_tests;
#[cfg(test)]
mod plan_own_call_tests;
#[cfg(test)]
mod permission_ways_tests;
#[cfg(test)]
mod plan_fold_move_tests;
#[cfg(test)]
mod secret_to_tests;
#[cfg(test)]
mod shell_words_tests;
#[cfg(test)]
mod title_tests;
#[cfg(test)]
mod real_asks_tests;
#[cfg(test)]
mod ran_title_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn spec(rows: &[&str], multi: bool, other: bool) -> Spec {
        Spec {
            id: 7,
            badge: None,
            question: "Which parser?".to_string(),
            title: None,
            notes: Vec::new(),
            code: Vec::new(),
            plan: None,
            pictures: Vec::new(),
            rows: rows.iter().enumerate().map(|(at, label)| Choice { label: label.to_string(), note: None, best: false, offer: at }).collect(),
            multi,
            fewest: 0,
            other: other.then(|| "Other (type your own)".to_string()),
            step: None,
            kept: false,
            paged: false,
            picked: Vec::new(),
            typed: None,
            files: Vec::new(),
            behind: 0,
            foot: Foot::Pick,
            runs: false,
            permission_list: false,
            secret: false,
            sign_in: false,
            sign_tip: None,
            way_on: WayOn::Unsaid,
            later: false,
            plan_at: None,
            sign_opens: None,
        }
    }

    /// Question `at` of a set of three, of three rows and one for words, that the program keeps the answers of.
    fn paged_spec(at: usize) -> Spec {
        Spec { step: Some((at, 3)), kept: true, ..spec(&["a", "b", "c"], false, true) }
    }

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// The field of a form of two: asked one after the other, with no pager, and not alone.
    fn form_field(rows: &[&str]) -> Spec {
        Spec { step: Some((0, 2)), ..spec(rows, false, true) }
    }

    // A press on a choice of a question that is asked alone is the answer now (`a_question_asked_alone_is_answered_by_the_press_on_a_choice`);
    // this is what is left of the older rule, for the choice of a form's field, where nothing is sent until it is the last that is answered.
    #[test]
    fn a_press_on_a_choice_of_a_form_only_selects_and_the_second_press_sends() {
        let spec = form_field(&["Hand-written", "nom", "pest"]);
        let mut draft = Draft::default();
        assert_eq!(draft.press(&spec, 1), Press::Picked);
        assert_eq!(draft.picks, [1]);
        assert!(draft.can_send(&spec, ""));
        // Another row moves the pick; it does not add one.
        assert_eq!(draft.press(&spec, 0), Press::Picked);
        assert_eq!(draft.picks, [0]);
        // The same row again is the second tap.
        assert_eq!(draft.press(&spec, 0), Press::Send);
        assert_eq!(draft.reply(&spec, ""), Some(Reply::One(0)));
        // A row that is not there is nothing.
        assert_eq!(draft.press(&spec, 9), Press::Nothing);
    }

    #[test]
    fn a_question_asked_alone_is_answered_by_the_press_on_a_choice() {
        let alone = spec(&["Hand-written", "nom", "pest"], false, true);
        assert!(alone.answers_by_pick());
        let mut draft = Draft::default();
        // The press is the answer, with the row picked, and what is sent is that row: the one way that `Continue` sends by.
        assert_eq!(draft.press(&alone, 1), Press::Send);
        assert_eq!(draft.picks, [1]);
        assert_eq!(draft.reply(&alone, ""), Some(Reply::One(1)));
        // The same where the program keeps the answer (a question of Cursor's that is asked alone), and with no row for words.
        let kept = Spec { kept: true, ..spec(&["Agent", "Plan"], false, false) };
        assert!(kept.answers_by_pick());
        assert_eq!(Draft::default().press(&kept, 0), Press::Send);
        // The row for words is no answer: it opens the field, and what is written there goes with `Continue` or Return.
        let mut words = Draft::default();
        assert_eq!(words.press(&alone, 3), Press::Typing);
        assert!(words.other && !words.can_send(&alone, ""));
        assert_eq!(words.reply(&alone, "mine"), Some(Reply::Words("mine".to_string())));
        // A row that is not there is nothing, and a card that was sent takes no second press.
        assert_eq!(Draft::default().press(&alone, 9), Press::Nothing);
        let mut sent = Draft { sent: true, ..Draft::default() };
        assert_eq!(sent.press(&alone, 1), Press::Nothing);
    }

    #[test]
    fn what_is_not_asked_alone_with_choices_to_pick_one_of_is_not_answered_by_a_press() {
        let permit = Foot::Permit { allow: Verb { label: "Allow".to_string(), offer: 0 }, reject: None, always: None };
        let cases = [
            ("a question of a set", paged_spec(0)),
            ("the last question of a set", paged_spec(2)),
            ("the field of a form", form_field(&["a", "b", "c"])),
            ("several choices", spec(&["a", "b", "c"], true, true)),
            ("a line to write and nothing else", spec(&[], false, true)),
            ("the list of a permission that has no buttons", Spec { permission_list: true, ..spec(&["a", "b"], false, false) }),
            ("the buttons of a permission", Spec { foot: permit, ..spec(&[], false, false) }),
        ];
        for (what, spec) in cases {
            assert!(!spec.answers_by_pick(), "{what}");
            let mut draft = Draft::default();
            assert_ne!(draft.press(&spec, 0), Press::Send, "the first press on a row of {what} sends nothing");
        }
    }

    #[test]
    fn the_card_of_a_pick_that_answered_keeps_the_row_lit_and_quiets_the_rest_and_no_other_card_does() {
        let alone = spec(&["a", "b", "c"], false, true);
        let mut draft = Draft::default();
        assert_eq!(draft.press(&alone, 1), Press::Send);
        assert!(!settles(&alone, &draft), "until the answer went it is a card like the others");
        draft.sent = true;
        assert!(settles(&alone, &draft));
        // A set, a form and several choices are as they were when they are sent.
        for other in [paged_spec(0), form_field(&["a", "b"]), spec(&["a", "b"], true, false)] {
            assert!(!settles(&other, &draft), "{other:?}");
        }
    }

    #[test]
    fn nothing_is_sent_before_something_is_picked() {
        let spec = spec(&["a", "b"], false, true);
        let draft = Draft::default();
        assert!(!draft.can_send(&spec, ""));
        assert_eq!(draft.reply(&spec, ""), None);
        // Words written for a row that was not picked are not an answer either.
        assert!(!draft.can_send(&spec, "something else"));
    }

    #[test]
    fn several_choices_with_nothing_ticked_are_sent_as_none_by_the_button_and_never_by_a_key() {
        let several = spec(&["docs", "tests"], true, true);
        let mut draft = Draft::default();
        assert!(draft.can_send(&several, "") && !draft.has_answer(&several, ""), "the button can send it, and the keys have no answer to send");
        assert_eq!(draft.reply(&several, ""), Some(Reply::Many(Vec::new(), None)), "the answer is the empty list");
        // Words for a row of their own that is not ticked are no answer: it is still none.
        assert_eq!(draft.reply(&several, "something else"), Some(Reply::Many(Vec::new(), None)));
        // One row ticked is the answer, and then the keys have it too.
        draft.press(&several, 1);
        assert!(draft.has_answer(&several, "") && draft.can_send(&several, ""));
        assert_eq!(draft.reply(&several, ""), Some(Reply::Many(vec![1], None)));
        // Ticked and put back, it is none again.
        draft.press(&several, 1);
        assert!(draft.can_send(&several, "") && !draft.has_answer(&several, ""));
        // A question of one, a line to write and nothing else, a permission and a card that went are never sent empty.
        let single = spec(&["a", "b"], false, true);
        assert!(!Draft::default().can_send(&single, "") && Draft::default().reply(&single, "").is_none());
        let line = spec(&[], true, true);
        assert!(!Draft::default().can_send(&line, ""), "a line to write has no rows to leave unticked");
        let gone = Draft { sent: true, ..Draft::default() };
        assert!(!gone.can_send(&several, "") && gone.reply(&several, "").is_none());
    }

    #[test]
    fn several_choices_toggle_and_go_together_in_the_order_of_the_list() {
        let spec = spec(&["docs", "tests", "lint"], true, true);
        let mut draft = Draft::default();
        draft.press(&spec, 2);
        draft.press(&spec, 0);
        draft.press(&spec, 1);
        assert_eq!(draft.picks, [2, 0, 1]);
        draft.press(&spec, 1);
        assert_eq!(draft.picks, [2, 0]);
        assert_eq!(draft.reply(&spec, ""), Some(Reply::Many(vec![0, 2], None)));
        // The row for words of their own is one more choice, and the words go with the rest.
        assert_eq!(draft.press(&spec, 3), Press::Typing);
        assert!(draft.other);
        assert_eq!(draft.reply(&spec, "  and docs for X "), Some(Reply::Many(vec![0, 2], Some("and docs for X".to_string()))));
        // Without words the row says nothing, and what was picked goes alone.
        assert_eq!(draft.reply(&spec, ""), Some(Reply::Many(vec![0, 2], None)));
    }

    #[test]
    fn words_of_their_own_take_the_place_of_the_pick_on_a_single_choice() {
        let spec = spec(&["a", "b"], false, true);
        let mut draft = Draft::default();
        draft.press(&spec, 0);
        assert_eq!(draft.press(&spec, 2), Press::Typing);
        assert!(draft.picks.is_empty() && draft.other);
        assert!(!draft.can_send(&spec, "  "));
        assert_eq!(draft.reply(&spec, " hand rolled "), Some(Reply::Words("hand rolled".to_string())));
        // A row picked after the words are not the words.
        draft.press(&spec, 1);
        assert!(!draft.other);
        assert_eq!(draft.reply(&spec, "hand rolled"), Some(Reply::One(1)));
    }

    #[test]
    fn a_line_to_write_and_nothing_else_is_sent_when_something_is_written() {
        let mut spec = spec(&[], false, true);
        spec.other = Some("Type the answer\u{2026}".to_string());
        let draft = Draft::default();
        assert!(!draft.can_send(&spec, ""));
        assert_eq!(draft.reply(&spec, " 42 "), Some(Reply::Words("42".to_string())));
    }

    #[test]
    fn the_arrows_move_and_a_single_choice_follows_them_but_several_only_move() {
        let single = spec(&["a", "b", "c"], false, false);
        let mut draft = Draft::default();
        draft.step(&single, true);
        assert_eq!((draft.cursor, draft.picks.clone(), draft.keys), (Some(0), vec![0], true));
        draft.step(&single, true);
        draft.step(&single, true);
        assert_eq!(draft.picks, [2]);
        // It goes round.
        draft.step(&single, true);
        assert_eq!(draft.cursor, Some(0));
        draft.step(&single, false);
        assert_eq!(draft.cursor, Some(2));
        let many = spec(&["a", "b", "c"], true, false);
        let mut draft = Draft::default();
        draft.step(&many, true);
        draft.step(&many, true);
        assert_eq!((draft.cursor, draft.picks.is_empty()), (Some(1), true));
        // Space toggles the row the keyboard is on, and never sends.
        assert_eq!(draft.toggle(&many), Press::Picked);
        assert_eq!(draft.picks, [1]);
        assert_eq!(draft.toggle(&many), Press::Picked);
        assert!(draft.picks.is_empty());
        let mut single_draft = Draft::default();
        single_draft.step(&single, true);
        assert_eq!(single_draft.toggle(&single), Press::Picked, "space on a picked single row does not send");
    }

    #[test]
    fn home_and_end_go_to_the_first_row_and_the_last_and_pick_it_as_the_arrows_do_that_come_to_it() {
        let single = spec(&["a", "b", "c"], false, false);
        let mut draft = Draft::default();
        draft.edge(&single, true);
        assert_eq!((draft.cursor, draft.picks.clone(), draft.keys), (Some(2), vec![2], true), "End with nothing picked is the last row");
        draft.edge(&single, false);
        assert_eq!((draft.cursor, draft.picks.clone()), (Some(0), vec![0]));
        draft.edge(&single, false);
        assert_eq!((draft.cursor, draft.picks.clone()), (Some(0), vec![0]), "the first row again is still the first: they do not go round as the arrows do");
        // Where several may be chosen it only moves.
        let many = spec(&["a", "b", "c"], true, false);
        let mut draft = Draft::default();
        draft.edge(&many, true);
        assert_eq!((draft.cursor, draft.picks.is_empty()), (Some(2), true));
        // The row for words of the person's own is the last of the list: End comes to it, and it is the words.
        let own = spec(&["a", "b"], false, true);
        let mut draft = Draft::default();
        draft.press(&own, 0);
        draft.edge(&own, true);
        assert_eq!((draft.cursor, draft.other, draft.picks.is_empty()), (Some(2), true, true));
        draft.edge(&own, false);
        assert_eq!((draft.cursor, draft.other, draft.picks.clone()), (Some(0), false, vec![0]));
        // A card that was sent takes no key, and a card with no row has none to go to.
        let mut sent = Draft { sent: true, ..Draft::default() };
        sent.edge(&single, true);
        assert_eq!((sent.cursor, sent.keys), (None, false));
        let mut none = Draft::default();
        none.edge(&spec(&[], false, false), false);
        assert_eq!((none.cursor, none.keys), (None, false));
    }

    #[test]
    fn a_card_that_was_sent_takes_no_more() {
        let spec = spec(&["a", "b"], false, true);
        let mut draft = Draft::default();
        draft.press(&spec, 0);
        draft.sent = true;
        assert_eq!(draft.press(&spec, 1), Press::Nothing);
        assert!(!draft.can_send(&spec, ""));
        assert_eq!(draft.picks, [0]);
    }

    #[test]
    fn digits_and_letters_name_rows() {
        assert_eq!(Draft::row_of_key("1"), Some(0));
        assert_eq!(Draft::row_of_key("9"), Some(8));
        assert_eq!(Draft::row_of_key("0"), None);
        assert_eq!(Draft::row_of_key("a"), Some(0));
        assert_eq!(Draft::row_of_key("c"), Some(2));
        assert_eq!(Draft::row_of_key("z"), Some(25));
        assert_eq!(Draft::row_of_key("enter"), None);
        assert_eq!(Draft::row_of_key("ab"), None);
        assert_eq!(badge_of(0), "A");
        assert_eq!(badge_of(25), "Z");
    }

    #[test]
    fn a_permission_has_one_allow_one_reject_and_at_most_one_always() {
        let ways = strings(&["allow_once", "allow_always", "reject_once"]);
        let offers = strings(&["Allow once", "Allow always", "Reject"]);
        assert_eq!(plan_of(&offers, &ways), Plan { allow: Some(0), always: Some(1), reject: Some(2), strays: false });
        // The names do not matter when the agent says what they are.
        let odd = strings(&["Go ahead", "Go ahead, and never ask", "Stop"]);
        assert_eq!(plan_of(&odd, &ways), Plan { allow: Some(0), always: Some(1), reject: Some(2), strays: false });
        // An agent that offers only "always" has one yes.
        assert_eq!(
            plan_of(&strings(&["Always", "No"]), &strings(&["allow_always", "reject_once"])),
            Plan { allow: Some(0), always: None, reject: Some(1), strays: false }
        );
        // Something that is none of the three is not lost: the card becomes a list.
        let strange = strings(&["Allow", "Allow, and edit the command first", "Reject"]);
        let plan = plan_of(&strange, &strings(&["allow_once", "other", "reject_once"]));
        assert!(plan.strays);
    }

    #[test]
    fn the_buttons_of_a_permission_are_walked_in_the_order_they_are_drawn_and_the_primary_one_is_last() {
        let ask = |offers: &[&str], ways: &[&str]| Ask {
            id: 30,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![],
            offers: strings(offers),
            shape: chat::Shape { ways: strings(ways), ..chat::Shape::default() },
            answer: None,
        };
        let acts = |ask: Ask| spec_of(&ask, "execute", None, None).permit_acts();
        assert_eq!(
            acts(ask(&["Allow once", "Allow always", "Reject"], &["allow_once", "allow_always", "reject_once"])),
            [Act::Always, Act::Reject, Act::Allow]
        );
        assert_eq!(acts(ask(&["Allow once", "Reject"], &["allow_once", "reject_once"])), [Act::Reject, Act::Allow]);
        assert_eq!(acts(ask(&["Allow once"], &["allow_once"])), [Act::Allow]);
        // A question has rows and no buttons to walk.
        let question = Ask {
            id: 31,
            what: AskKind::Question,
            title: "Which parser?".into(),
            details: vec![],
            offers: strings(&["Hand-written", "nom"]),
            shape: chat::Shape::default(),
            answer: None,
        };
        assert_eq!(spec_of(&question, "", None, None).permit_acts(), []);
    }

    #[test]
    fn what_the_offers_are_called_says_what_they_do_when_the_agent_does_not() {
        let plan = plan_of(&strings(&["Yes", "Yes, and don't ask again for commands like this", "No, and tell me what to do differently"]), &[]);
        assert_eq!(plan, Plan { allow: Some(0), always: Some(1), reject: Some(2), strays: false });
        let plan = plan_of(&strings(&["Allow once", "Allow always", "Reject"]), &[]);
        assert_eq!(plan, Plan { allow: Some(0), always: Some(1), reject: Some(2), strays: false });
        // A list of words that are not yes or no is a list.
        assert!(plan_of(&strings(&["Red", "Blue"]), &[]).strays);
        assert_eq!(plan_of(&[], &[]).allow, None);
    }

    #[test]
    fn a_permission_asks_in_the_words_of_what_it_would_do() {
        assert_eq!(permission_question("edit", "Edit src/main.rs", None), "Edit src/main.rs?");
        assert_eq!(permission_question("execute", "Run cargo test", Some("cargo test")), "Run cargo test?");
        assert_eq!(permission_question("execute", "`cargo test --release`", Some("cargo test --release")), "Run `cargo test --release`?");
        assert_eq!(permission_question("execute", "a tool call", Some("ls -la")), "Run `ls -la`?");
        assert_eq!(permission_question("other", "a tool call", None), "Allow this action?");
        assert_eq!(permission_question("read", "Read Cargo.toml?", None), "Read Cargo.toml?");
        // Mended with `b223`, on purpose: this line said `< 100` (a title was cut at 90 letters). What a card asks is said whole now, as a
        // command is, and the card clamps a long question to three lines with a press for the rest.
        let long = "x".repeat(300);
        assert_eq!(permission_question("edit", &format!("Edit {long}"), None), format!("Edit {long}?"));
    }

    #[test]
    fn the_approval_of_a_plan_that_is_titled_with_the_name_of_a_tool_asks_about_the_plan() {
        // Droid's spec mode titles its call `ExitSpecMode`: a name that no person reads as a question.
        for name in ["ExitSpecMode", "exit_plan_mode", "ExitSpecMode?"] {
            let question = permission_question(PLAN_CALL, name, None);
            assert!(!question.to_lowercase().contains("exit"), "{name}: {question}");
            assert!(question.ends_with('?'), "{name}: {question}");
        }
        // An agent that gives words keeps them, and the name of a tool on a call that is no approval of a plan is left as it was.
        assert_eq!(permission_question(PLAN_CALL, "Approve Plan", None), "Approve Plan?");
        assert_eq!(permission_question(PLAN_CALL, "Implement this plan?", None), "Implement this plan?");
        assert_eq!(permission_question("other", "ExitSpecMode", None), "ExitSpecMode?");
        for words in ["Approve", "Approve Plan", "TODO", "plan", "", "a tool call"] {
            assert!(!is_an_identifier(words), "{words:?} is words");
        }
        for name in ["ExitSpecMode", "exit_plan_mode", "exitPlanMode", "todo_write"] {
            assert!(is_an_identifier(name), "{name:?} is a name");
        }
    }

    #[test]
    fn the_line_that_is_left_says_what_was_decided_in_one_word() {
        let permission = |ways: &[&str], offers: &[&str]| Ask {
            id: 3,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![Detail::Output("$ cargo test".into())],
            offers: strings(offers),
            shape: chat::Shape { ways: strings(ways), ..chat::Shape::default() },
            answer: None,
        };
        let ask = permission(&["allow_once", "allow_always", "reject_once"], &["Allow once", "Allow always", "Reject"]);
        let said = |label: Option<&str>, ok| answer_words(&ask, &chat::Answer { label: label.map(str::to_string), ok });
        assert_eq!(said(Some("Allow once"), true), "Allowed");
        assert_eq!(said(Some("Allow always"), true), "Always allowed");
        assert_eq!(said(Some("Reject"), false), "Rejected");
        assert_eq!(said(Some(chat::SKIPPED), false), "Skipped");
        assert_eq!(said(None, false), "Not answered");
        // An agent that does not say what its offers do is read by what it answered.
        let blind = permission(&[], &["Yes", "No"]);
        assert_eq!(answer_words(&blind, &chat::Answer { label: Some("Yes".into()), ok: true }), "Allowed");
        assert_eq!(answer_words(&blind, &chat::Answer { label: Some("No".into()), ok: false }), "Rejected");
        assert_eq!(line_question(&ask, "execute"), "Run cargo test?");
        // What a person chose of a list is said as it was.
        let question = Ask {
            id: 4,
            what: AskKind::Question,
            title: "Which parser?\n\nAny of them will do.".into(),
            details: vec![],
            offers: strings(&["Hand-written", "nom"]),
            shape: chat::Shape::default(),
            answer: None,
        };
        assert_eq!(answer_words(&question, &chat::Answer { label: Some("Hand-written".into()), ok: true }), "Hand-written");
        assert_eq!(line_question(&question, ""), "Which parser?");
    }

    #[test]
    fn a_card_is_made_from_an_ask() {
        let ask = Ask {
            id: 9,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![Detail::Output("$ cargo test".into())],
            offers: strings(&["Allow once", "Allow always", "Reject"]),
            shape: chat::Shape { ways: strings(&["allow_once", "allow_always", "reject_once"]), behind: 2, ..chat::Shape::default() },
            answer: None,
        };
        let spec = spec_of(&ask, "execute", None, None);
        // Mended to the NEW fact (fix182 t3, b718): the block has `$ cargo test`, so the question over it is short. It was `Run cargo test?`.
        assert_eq!(spec.question, "Run this command?");
        assert_eq!(spec.code, vec![Detail::Output("$ cargo test".into())]);
        assert_eq!(spec.pending(), 3);
        match &spec.foot {
            Foot::Permit { allow, reject, always } => {
                assert_eq!((allow.offer, reject.as_ref().map(|reject| reject.offer)), (0, Some(2)));
                assert_eq!(always.as_ref().map(|always| always.offer), Some(Some(1)));
            }
            Foot::Pick => panic!("a permission has buttons"),
        }
        // Cursio's own `Always allow` is the one that is shown when it is given: never the agent's as well.
        let own = Always { scope: "Every later `cargo test` this session".into(), offer: None, covers: Some("`cargo test`".into()) };
        let spec = spec_of(&ask, "execute", None, Some(own.clone()));
        assert!(matches!(&spec.foot, Foot::Permit { always: Some(always), .. } if *always == own));
        // A question has rows, and a second paragraph is a note.
        let question = Ask {
            id: 10,
            what: AskKind::Question,
            title: "Which parser?\n\nThe notes are quiet.".into(),
            details: vec![],
            offers: strings(&["Hand-written", "nom"]),
            shape: chat::Shape { notes: strings(&["fast", ""]), pick: Some(0), free: Some("Other (type your own)".into()), step: Some((0, 2)), ..chat::Shape::default() },
            answer: None,
        };
        let spec = spec_of(&question, "", Some("Subagent".into()), None);
        assert_eq!((spec.rows.len(), spec.reach(), spec.other_row()), (2, 3, Some(2)));
        assert_eq!(spec.rows[0], Choice { label: "Hand-written".into(), note: Some("fast".into()), best: true, offer: 0 });
        assert_eq!(spec.rows[1].note, None);
        assert_eq!((spec.notes.as_slice(), spec.step), (&["The notes are quiet.".to_string()][..], Some((0, 2))));
        assert_eq!(spec.badge.as_deref(), Some("Subagent"));
        // A set of one is not steps.
        let alone = Ask { shape: chat::Shape { step: Some((0, 1)), ..question.shape.clone() }, ..question };
        assert_eq!(spec_of(&alone, "", None, None).step, None);
    }

    #[test]
    fn a_card_carries_the_pictures_of_its_ask_whether_it_is_a_question_or_a_permission_and_has_none_when_the_ask_has_none() {
        let picture = |name: &str| chat::AskPicture { alt: name.into(), uri: format!("file:///tmp/{name}.png"), data_uri: Some(format!("data:image/png;base64,{name}")) };
        let question = Ask {
            id: 20,
            what: AskKind::Question,
            title: "Which of these?".into(),
            details: vec![],
            offers: strings(&["The first", "The second"]),
            shape: chat::Shape { pictures: vec![picture("first"), picture("second")], ..chat::Shape::default() },
            answer: None,
        };
        let spec = spec_of(&question, "", None, None);
        assert_eq!(spec.pictures, vec![picture("first"), picture("second")], "in the order the agent put them");
        assert_eq!(spec.rows.len(), 2, "and the rows are what they were");
        let permission = Ask {
            id: 21,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![Detail::Output("$ cargo test".into())],
            offers: strings(&["Allow once", "Reject"]),
            shape: chat::Shape { ways: strings(&["allow_once", "reject_once"]), pictures: vec![picture("shot")], ..chat::Shape::default() },
            answer: None,
        };
        let spec = spec_of(&permission, "execute", None, None);
        assert_eq!(spec.pictures, vec![picture("shot")]);
        assert_eq!(spec.code, vec![Detail::Output("$ cargo test".into())], "the command is still its block");
        // An ask that came with none is a card with none, which draws no well.
        let plain = Ask { shape: chat::Shape { pictures: vec![], ..question.shape.clone() }, ..question };
        assert_eq!(spec_of(&plain, "", None, None).pictures, vec![]);
    }

    #[test]
    fn a_card_with_pictures_is_given_what_the_window_has_left_and_never_less_than_its_words_and_buttons_need_nor_more_than_a_screen_of_rows() {
        // The field under the card is the stacked card here; the one row's own facts are in the test of the cap below.
        let stacked = field::rest_height(field::Shape::Stacked);
        // The two sizes of a dock the card is looked at in.
        assert_eq!(room_of(700.0, stacked), 450.0);
        assert_eq!(room_of(600.0, stacked), 350.0);
        // A window shorter than that gives the card what the pane leaves it with the field under it (the least window of the app, 360 high,
        // leaves 168: the 240 that stood here for it pushed the field out of the window, `fix23_ask_card_short`), and no less than its
        // words and its buttons need (`pictures::CARD_KEEPS`, which `window_tests/ask_card_keeps.rs` measures of the card's own parts), which only a window shorter than
        // `OVER + UNDER + below + CARD_KEEPS` is given: the 240 that stood here for 300 and for 0 is what the field could not afford. A tall window stops at a
        // screen of rows. (Mended to the field's line of 24, `build15_thread_type_b`: the field is 80 high and not 78, so 160 and 337 are 162
        // and 335 less and plus two points; they are read from the field and the card, not pasted. The same was done for the line of 22 in
        // `build14_thread_type`. Mended again to the new fact, the stacked field of 72 (the controls' 24 and 8 over the first line, where they were 28 and 12): the field and its two gaps are
        // 88 and not 96, so the room is 8 more everywhere it follows the field: 168 and 329 for 160 and 337.)
        let below = stacked + 2.0 * S2;
        assert_eq!(room_of(360.0, stacked), 168.0);
        assert_eq!(room_of(360.0, stacked), 360.0 - OVER - UNDER - below);
        assert_eq!(room_of(300.0, stacked), pictures::CARD_KEEPS);
        assert_eq!(room_of(0.0, stacked), pictures::CARD_KEEPS);
        assert_eq!(room_of(5000.0, stacked), ROOM_MOST);
        // From the height where the pane has the 240 to spare the card is given them, as it always was: the room of a window of 480 is not
        // moved by the cap.
        assert_eq!(room_of(OVER + UNDER + below + ROOM_LEAST, stacked), ROOM_LEAST);
        assert_eq!(room_of(480.0, stacked), ROOM_LEAST);
        // And in between, one point of window is one point of card.
        assert_eq!(room_of(800.0, stacked) + 1.0, room_of(801.0, stacked));
    }

    #[test]
    fn any_card_is_given_what_the_pane_leaves_it_with_the_field_under_it_and_a_card_with_pictures_never_more() {
        // The least window of the app, 560 x 360: the bars and the padding take 104 of it, the field and its two gaps 88 (96 while the field was 80, with the controls' 28 and 12 over the
        // first line; 94 while the field's line was 22 and the field 78, and 91 on a line of 19 and a field of 75; `build14_thread_type`, `build15_thread_type_b`).
        let stacked = field::rest_height(field::Shape::Stacked);
        let below = stacked + 2.0 * S2;
        assert_eq!(below, 88.0);
        assert_eq!(cap_of(360.0, stacked), 168.0);
        assert_eq!(cap_of(700.0, stacked), 508.0);
        // Never less than the words and the buttons of a card need, however short the window.
        assert_eq!(cap_of(0.0, stacked), pictures::CARD_KEEPS);
        // `least` is the window that gives a card exactly what it keeps, so it is read from its parts: the sum moves with `pictures::CARD_KEEPS`, which `window_tests/ask_card_keeps.rs` measures of
        // the card's own parts, and the literal that stood here for it did not move with it (a point more when the small print went to 13).
        let least = OVER + UNDER + below + pictures::CARD_KEEPS;
        assert_eq!(cap_of(least, stacked), pictures::CARD_KEEPS);
        assert_eq!(cap_of(least + 1.0, stacked), pictures::CARD_KEEPS + 1.0);
        // One point of window is one point of card.
        assert_eq!(cap_of(800.0, stacked) + 1.0, cap_of(801.0, stacked));
        // A card with pictures is given its room, which is the cap where the window is short and the old rule where it is not.
        for height in (0..1600).step_by(5) {
            let height = height as f32;
            assert!(room_of(height, stacked) <= cap_of(height, stacked), "the room of a card with pictures is no more than the cap at {height}");
            if height >= OVER + UNDER + below + ROOM_LEAST {
                assert_eq!(room_of(height, stacked), (height - ROOM_KEPT).clamp(ROOM_LEAST, ROOM_MOST), "a window of {height} is not moved by the cap");
            }
        }
    }

    #[test]
    fn the_select_of_an_extension_is_a_question_and_its_cancel_is_the_skip() {
        let ask = Ask {
            id: 12,
            what: AskKind::Permission,
            title: "Pick a theme".into(),
            details: vec![],
            offers: strings(&["Dark", "Light", "Cancel"]),
            shape: chat::Shape { head: Some("Extension UI".into()), ways: strings(&["allow_once", "allow_once", "reject_once"]), ..chat::Shape::default() },
            answer: None,
        };
        let spec = spec_of(&ask, "other", None, None);
        assert_eq!((spec.question.as_str(), spec.title.as_deref(), spec.notes.is_empty()), ("Pick a theme", Some("Extension UI"), true));
        assert_eq!(spec.foot, Foot::Pick);
        // The offer that cancels is no row: the card's `Skip` sends it (the engine answers a dismissal with the refusal).
        assert_eq!(spec.rows.iter().map(|row| (row.label.as_str(), row.offer)).collect::<Vec<_>>(), [("Dark", 0), ("Light", 1)]);
        assert_eq!((spec.reach(), spec.other), (2, None));
        // What was chosen is said as it was, and the cancel is a skip; the line asks in the words of the title.
        assert_eq!(answer_words(&ask, &chat::Answer { label: Some("Light".into()), ok: true }), "Light");
        assert_eq!(answer_words(&ask, &chat::Answer { label: Some("Cancel".into()), ok: false }), "Skipped");
        assert_eq!(line_question(&ask, "other"), "Pick a theme");
        // A row sends the offer it stands for, wherever the cancel is among them.
        let first = Ask {
            offers: strings(&["Cancel", "Dark", "Light"]),
            shape: chat::Shape { ways: strings(&["reject_once", "allow_once", "allow_once"]), ..ask.shape.clone() },
            ..ask.clone()
        };
        let spec = spec_of(&first, "other", None, None);
        assert_eq!(spec.rows.iter().map(|row| row.offer).collect::<Vec<_>>(), [1, 2]);
        // A permission that says yes more than once and has no head is still a list with every offer in it.
        let plain = Ask { shape: chat::Shape { head: None, ..ask.shape.clone() }, ..ask };
        assert_eq!(spec_of(&plain, "other", None, None).rows.len(), 3);
    }

    #[test]
    fn the_line_of_an_ask_that_was_answered_elsewhere_says_where() {
        let ask = Ask {
            id: 13,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![],
            offers: strings(&["Allow once", "Reject"]),
            shape: chat::Shape { ways: strings(&["allow_once", "reject_once"]), ..chat::Shape::default() },
            answer: None,
        };
        let answer = chat::Answer { label: Some("Allow once".into()), ok: true };
        assert_eq!(answer_words(&ask, &answer), "Allowed");
        assert_eq!(line_words(&answer_words(&ask, &answer), Some("the rail".into())), "Allowed \u{b7} answered from the rail");
        assert_eq!(line_words("Allowed", None), "Allowed");
    }

    #[test]
    fn a_permission_with_an_offer_that_is_no_button_is_a_list_so_that_nothing_is_lost() {
        let ask = Ask {
            id: 11,
            what: AskKind::Permission,
            title: "Run rm".into(),
            details: vec![],
            offers: strings(&["Allow", "Allow, but edit the command first", "Reject"]),
            shape: chat::Shape { ways: strings(&["allow_once", "other", "reject_once"]), ..chat::Shape::default() },
            answer: None,
        };
        let spec = spec_of(&ask, "execute", None, None);
        assert_eq!((spec.foot.clone(), spec.rows.len()), (Foot::Pick, 3));
    }

    #[test]
    fn the_label_the_agent_puts_over_a_question_is_the_cards_title_and_is_no_note_under_it() {
        let ask = Ask {
            id: 14,
            what: AskKind::Question,
            title: "What should this folder become?\n\nThe notes stay quiet.".into(),
            details: vec![],
            offers: strings(&["A site", "A PDF"]),
            shape: chat::Shape { head: Some("Goal".into()), free: Some("Other (type your own)".into()), ..chat::Shape::default() },
            answer: None,
        };
        let spec = spec_of(&ask, "", None, None);
        assert_eq!(spec.title.as_deref(), Some("Goal"));
        assert_eq!((spec.question.as_str(), spec.notes.as_slice()), ("What should this folder become?", &["The notes stay quiet.".to_string()][..]));
        // No label, or an empty one, is no title: the card does not draw a blank line for it.
        let without = Ask { shape: chat::Shape { head: Some(String::new()), ..ask.shape.clone() }, ..ask.clone() };
        assert_eq!(spec_of(&without, "", None, None).title, None);
        let never = Ask { shape: chat::Shape { head: None, ..ask.shape.clone() }, ..ask };
        assert_eq!(spec_of(&never, "", None, None).title, None);
    }

    #[test]
    fn the_edge_of_the_card_is_the_outline_of_the_thread_and_is_seen_against_the_pane_in_every_scheme() {
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let (card, pane, edge) = (ground(theme), pane(theme), edge(theme));
            assert_eq!(edge, theme.outline_of(card), "{}: the card has the one outline that the field and every card of the Thread has", scheme.id);
            let (on_card, on_pane) = (crate::theme::contrast(edge, card), crate::theme::contrast(edge, pane));
            if theme.appearance == crate::theme::Appearance::Dark {
                // A Dark look keeps the edge of the design as it was: a line that the eye finds on the card and no frame (the band of the edge in
                // `design`), and it is told from the pane too: the card is one step from its sheet, so the line reads there as much as that step does.
                assert_eq!(edge, design::edge_on(&theme, card), "{}: and in a Dark look it is the edge of the design", scheme.id);
                if !(1.10..=1.30).contains(&on_card) {
                    wrong.push(format!("{}: edge on card {on_card:.2}", scheme.id));
                }
                if on_pane < 1.04 {
                    wrong.push(format!("{}: edge on pane {on_pane:.2}", scheme.id));
                }
            } else {
                // A Light look has a line DARKER than the pane, 1.3 to 1 of it: the design's own line, 7 per cent of the text, reads only about
                // 1.15 to 1 of the paper there and the card was told from the pane by its tone alone (T2-10).
                if on_pane < crate::theme::OUTLINE_LEAST {
                    wrong.push(format!("{}: outline on pane {on_pane:.2}", scheme.id));
                }
                if crate::theme::luminance(edge) >= crate::theme::luminance(pane) {
                    wrong.push(format!("{}: the outline is not darker than the pane", scheme.id));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn the_ring_round_a_button_of_a_permission_is_the_one_ring_of_the_controls_and_reads_3_to_1_on_the_card_in_every_scheme() {
        let mut wrong: Vec<String> = Vec::new();
        for scheme in crate::theme::schemes::all() {
            let theme = Theme::from_scheme(scheme);
            // It is the ring of the app, and not one of its own for the primary button: the same two points, in the ink of the keyboard.
            let ring = controls::focus_ring(&theme);
            if ring.len() != 1 || ring[0].color != theme.focus || !ring[0].inset || ring_width(theme) != px(2.0) {
                wrong.push(format!("{}: the ring is not the controls' one: {ring:?}", scheme.id));
            }
            // It lies on the card, outside every button, so the card's ground is what it is read on, whatever a button is filled with.
            let on_card = crate::theme::contrast(crate::theme::over(theme.focus, ground(theme)), ground(theme));
            if on_card < crate::theme::FOCUS_LEAST {
                wrong.push(format!("{}: the ring reads {on_card:.2} : 1 on the card", scheme.id));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn the_row_for_words_that_is_put_back_does_not_take_the_keyboard_and_the_one_that_is_picked_does() {
        let spec = spec(&["docs", "tests"], true, true);
        let mut draft = Draft::default();
        assert_eq!(draft.press(&spec, 2), Press::Typing, "picked: the field has the keyboard");
        assert!(draft.other);
        assert_eq!(draft.press(&spec, 2), Press::Picked, "put back: the keyboard stays where it was");
        assert!(!draft.other);
    }

    #[test]
    fn the_words_of_the_row_for_an_answer_are_the_agents_own_with_one_ellipsis() {
        let mut spec = spec(&["a"], false, true);
        assert_eq!(field_words(&spec), "Other (type your own)\u{2026}");
        spec.other = Some("Type the name\u{2026}".to_string());
        assert_eq!(field_words(&spec), "Type the name\u{2026}", "an ellipsis that is there is not doubled");
        spec.other = Some("Type the name.".to_string());
        assert_eq!(field_words(&spec), "Type the name\u{2026}");
        spec.other = None;
        assert_eq!(field_words(&spec), "");
    }

    #[test]
    fn what_the_pager_shows_of_the_next_rows_is_a_function_of_the_time_alone_from_none_to_all_in_100_ms() {
        let ms = Duration::from_millis;
        assert_eq!(pager_mix(ms(0)), 0.0);
        // At the end of its time all of the rows are there, to the last bit, and they stay.
        assert_eq!(pager_mix(ms(100)), 1.0);
        assert_eq!(pager_mix(ms(101)), 1.0);
        assert_eq!(pager_mix(Duration::from_secs(5)), 1.0);
        let mix: Vec<f32> = (0..=100).map(|t| pager_mix(ms(t))).collect();
        assert!(mix.iter().all(|share| (0.0..=1.0).contains(share)), "{mix:?}");
        assert!(mix.windows(2).all(|pair| pair[0] <= pair[1]), "it only rises: {mix:?}");
        // It is an ease-out: more than half of the rows are there at half of the time.
        assert!(pager_mix(ms(50)) > 0.5, "{}", pager_mix(ms(50)));
        // Nothing but the time is read: the same time is the same share, however often it is asked.
        assert_eq!(pager_mix(ms(37)), pager_mix(ms(37)));
        // And its time is the table's `COME`: a fade of 100 ms.
        assert_eq!(Tempo::COME.time, ms(100));
    }

    #[test]
    fn only_the_rows_of_a_question_that_the_pager_came_to_are_given_a_move() {
        // Where motion is wanted, which a test run is (it is not scripted and asks for nothing less), the rows that are `paged` are
        // wrapped to be eased; the others are the plain element.
        let animates = |mut element: AnyElement| element.downcast_mut::<widgets::Eased<Stateful<Div>>>().is_some();
        let rows = || div().id(("ask-rows", 7usize));
        let mut asked = spec(&["a", "b"], false, false);
        let new = Draft::default();
        assert!(!animates(paged(rows(), &asked, &new)), "a question that is alone comes with its card");
        asked.step = Some((0, 3));
        assert!(!animates(paged(rows(), &asked, &new)), "the first question of a set comes with its card");
        asked.step = Some((1, 3));
        assert!(animates(paged(rows(), &asked, &new)), "the second question of a set is paged to");
        asked.step = Some((2, 3));
        assert!(animates(paged(rows(), &asked, &new)), "so is the third");
        // A set that the pager moves back in fades as it does on: the first question again is paged to.
        let back = Draft { moved: 2, ..Draft::default() };
        assert!(animates(paged(rows(), &paged_spec(0), &back)), "back to the first question of a set that was moved");
    }

    #[test]
    fn the_rows_come_when_the_pager_moved_the_card_on_or_back_and_not_when_it_just_came() {
        assert!(!fades(&paged_spec(0), &Draft::default()), "the first question comes with its card");
        assert!(fades(&paged_spec(1), &Draft { moved: 1, ..Draft::default() }), "on");
        assert!(fades(&paged_spec(0), &Draft { moved: 2, ..Draft::default() }), "back to the first: the same rule and the same fade");
        assert!(fades(&paged_spec(2), &Draft { moved: 3, ..Draft::default() }));
        assert!(!fades(&spec(&["a"], false, false), &Draft::default()));
        // The question of a form that comes after the first comes as it did, though it has no pager.
        let form = Spec { kept: false, ..paged_spec(1) };
        assert!(fades(&form, &Draft::default()));
        // Each move is a move of its own, and each card: what tells them apart is what the state of the fade is kept by.
        assert_ne!(page_key(&paged_spec(0), &Draft { moved: 1, ..Draft::default() }), page_key(&paged_spec(0), &Draft { moved: 2, ..Draft::default() }));
        assert_ne!(page_key(&paged_spec(0), &Draft::default()), page_key(&Spec { id: 8, ..paged_spec(0) }, &Draft::default()));
        assert_eq!(page_key(&paged_spec(1), &Draft { moved: 1, ..Draft::default() }), page_key(&paged_spec(1), &Draft { moved: 1, ..Draft::default() }));
    }

    #[test]
    fn the_card_rises_with_the_first_question_and_not_again_when_the_pager_goes_on() {
        // The tray comes up once, with a question that is asked alone or the first of a set. The next question of a set is a new ask of its own when the set is asked one after the other
        // (a form's fields, a program that keeps no answers), and a card that the pager moved is the same ask: neither rises, they clear their rows in and the card stays (`ask_pager_motion_gui.sh`).
        assert!(comes_up(&spec(&["a"], false, false), &Draft::default()), "a question that is asked alone");
        assert!(comes_up(&paged_spec(0), &Draft::default()), "the first question of a set");
        assert!(!comes_up(&paged_spec(1), &Draft::default()), "the second question, a new ask of its own");
        assert!(!comes_up(&paged_spec(2), &Draft { moved: 1, ..Draft::default() }), "the third");
        assert!(!comes_up(&paged_spec(0), &Draft { moved: 2, ..Draft::default() }), "back to the first question of a set that was moved");
        assert!(!comes_up(&Spec { kept: false, ..paged_spec(1) }, &Draft::default()), "the next field of a form");
        // A form that is paged through is one ask: its first field comes up with the card, and the others are moves of the pager.
        let form = |at| Spec { kept: false, paged: true, ..paged_spec(at) };
        assert!(comes_up(&form(0), &Draft::default()) && !comes_up(&form(1), &Draft { moved: 1, ..Draft::default() }));
        // What the rows do and what the card does are one rule: the card rises exactly when the rows do not clear in.
        for draft in [Draft::default(), Draft { moved: 1, ..Draft::default() }] {
            for at in 0..3 {
                assert_eq!(comes_up(&paged_spec(at), &draft), !fades(&paged_spec(at), &draft), "question {at}, moved {}", draft.moved);
            }
        }
    }

    #[test]
    fn a_set_that_the_program_keeps_has_a_pager_and_nothing_else_has() {
        assert_eq!(paged_spec(1).pager(), Some((1, 3)));
        // The questions of a form that is not paged through are asked one after the other and are not kept: they say where they are in words,
        // and have no arrows.
        assert_eq!(Spec { kept: false, ..paged_spec(1) }.pager(), None);
        // The fields of a form that the program pages through (`Shape::paged`) have the pager of a kept set, though they are not kept (his A948f).
        assert_eq!(Spec { kept: false, paged: true, ..paged_spec(1) }.pager(), Some((1, 3)));
        // A set of one is no set.
        assert_eq!(Spec { step: None, ..paged_spec(0) }.pager(), None);
        assert_eq!(Spec { kept: false, paged: true, step: None, ..paged_spec(0) }.pager(), None);
        assert_eq!(spec(&["a"], false, false).pager(), None);
    }

    #[test]
    fn the_arrows_go_back_from_every_question_but_the_first_and_on_only_from_one_that_is_answered_and_is_not_the_last() {
        let first = paged_spec(0);
        let mut draft = Draft::default();
        assert_eq!(draft.pages(&first, ""), Some(Pages { back: false, on: false }), "nothing before it, and nothing picked");
        draft.press(&first, 1);
        assert_eq!(draft.pages(&first, ""), Some(Pages { back: false, on: true }), "picked: on, and still nothing before");
        // The same pick on the second and the third: back always, on from the second and not from the last.
        assert_eq!(draft.pages(&paged_spec(1), ""), Some(Pages { back: true, on: true }));
        assert_eq!(draft.pages(&paged_spec(2), ""), Some(Pages { back: true, on: false }), "nothing comes after the last");
        // Nothing picked: a way back and no way on.
        assert_eq!(Draft::default().pages(&paged_spec(1), ""), Some(Pages { back: true, on: false }));
        // Words alone are an answer where the row for them is picked.
        let middle = paged_spec(1);
        let mut writing = Draft::default();
        writing.press(&middle, 3);
        assert_eq!(writing.pages(&middle, "  "), Some(Pages { back: true, on: false }));
        assert_eq!(writing.pages(&middle, "mine"), Some(Pages { back: true, on: true }));
        // A card whose answer went takes no step.
        draft.sent = true;
        assert_eq!(draft.pages(&paged_spec(1), ""), Some(Pages { back: false, on: false }));
        // A question with no pager has no arrows at all.
        assert_eq!(Draft::default().pages(&spec(&["a"], false, false), ""), None);
    }

    #[test]
    fn the_button_that_sends_says_next_until_the_last_question_and_submit_on_it() {
        assert_eq!(send_label(&paged_spec(0)), "Next");
        assert_eq!(send_label(&paged_spec(1)), "Next");
        assert_eq!(send_label(&paged_spec(2)), "Submit");
        assert_eq!(send_label(&spec(&["a"], false, false)), "Continue", "a question that is asked alone");
        assert_eq!(send_label(&Spec { kept: false, ..paged_spec(2) }), "Continue", "a form that is not paged through is asked as it was");
        // The fields of a form that is paged through are sent together at the last one, so the others say `Next` (his A948f).
        let form = |at| Spec { kept: false, paged: true, ..paged_spec(at) };
        assert_eq!((send_label(&form(0)), send_label(&form(1)), send_label(&form(2))), ("Next", "Next", "Submit"));
    }

    #[test]
    fn a_pick_and_words_are_one_answer_where_the_answer_is_kept_and_take_the_place_of_each_other_where_it_is_not() {
        let set = paged_spec(0);
        let mut draft = Draft::default();
        draft.press(&set, 1);
        assert_eq!(draft.press(&set, 3), Press::Typing);
        assert_eq!((draft.picks.clone(), draft.other), (vec![1], true), "the words do not take the pick away");
        assert_eq!(draft.reply(&set, " and the docs "), Some(Reply::Many(vec![1], Some("and the docs".to_string()))));
        // Another row does not take the words away either.
        assert_eq!(draft.press(&set, 0), Press::Picked);
        assert_eq!((draft.picks.clone(), draft.other), (vec![0], true));
        assert_eq!(draft.reply(&set, "mine"), Some(Reply::Many(vec![0], Some("mine".to_string()))));
        // A second tap on the picked row, with words beside it, is no send: there is more to the answer than the row.
        assert_eq!(draft.press(&set, 0), Press::Picked);
        // Without words the row goes alone as it always did, and words with no row go alone.
        assert_eq!(draft.reply(&set, "  "), Some(Reply::One(0)));
        let mut only = Draft::default();
        only.press(&set, 3);
        assert_eq!(only.reply(&set, "mine"), Some(Reply::Words("mine".to_string())));
        // The keys that go from row to row do the same: reaching the row for words leaves the pick where it is.
        let mut keyed = Draft::default();
        for _ in 0..3 {
            keyed.step(&set, true);
        }
        assert_eq!((keyed.cursor, keyed.picks.clone(), keyed.other), (Some(2), vec![2], false));
        keyed.step(&set, true);
        assert_eq!((keyed.cursor, keyed.picks.clone(), keyed.other), (Some(3), vec![2], true));
        keyed.step(&set, false);
        assert_eq!((keyed.picks.clone(), keyed.other), (vec![2], true), "and leaving it leaves the words");
        // A kept question that is asked alone has no pager and the same rule for its pick and its words.
        let alone_kept = Spec { step: None, ..paged_spec(0) };
        let mut draft = Draft::default();
        draft.press(&alone_kept, 2);
        draft.press(&alone_kept, 3);
        assert_eq!(draft.reply(&alone_kept, "why"), Some(Reply::Many(vec![2], Some("why".to_string()))));
        // Where the answer is not kept (the field of a form, which has one value) one takes the place of the other, as before.
        let alone = spec(&["a", "b"], false, true);
        let mut draft = Draft::default();
        draft.press(&alone, 0);
        draft.press(&alone, 2);
        assert!(draft.picks.is_empty() && draft.other);
    }

    // omp 18.13.1 mended its own screens (Tern and the TUI), where a note that was written right after picking an answer landed on the answer of the NEXT
    // question. This card has no such hazard and this keeps it so: the words beside a pick are the draft of ONE question and go with it, what is kept for
    // that question is its own, and the card of the next one comes with none of them.
    #[test]
    fn an_ask_note_stays_with_the_answer_just_picked() {
        let first = paged_spec(0);
        let mut draft = Draft::default();
        draft.press(&first, 1);
        assert_eq!(draft.press(&first, 3), Press::Typing);
        // The question is left for the next with the pick and its note kept for it, and nothing else.
        assert_eq!(draft.given(&first, " because of the cache "), (vec![1], Some("because of the cache".to_string())));
        // The next question comes with none of them: no pick, no row for words, nothing to send. What is written there is its own.
        let second = paged_spec(1);
        let mut next = Draft::seeded(&second, 1);
        assert_eq!((next.picks.clone(), next.other, next.reply(&second, "")), (Vec::new(), false, None));
        next.press(&second, 2);
        assert_eq!(next.reply(&second, ""), Some(Reply::One(2)), "the second answer has no note: it was the first's");
        // Back at the first, the pick and its note are there as they were left.
        let mut kept = paged_spec(0);
        kept.picked = vec![1];
        kept.typed = Some("because of the cache".to_string());
        let back = Draft::seeded(&kept, 2);
        assert_eq!(back.reply(&kept, "because of the cache"), Some(Reply::Many(vec![1], Some("because of the cache".to_string()))));
    }

    #[test]
    fn a_question_that_is_gone_back_to_comes_with_what_was_kept_of_it() {
        let mut set = Spec { multi: true, ..paged_spec(1) };
        assert_eq!(Draft::seeded(&set, 0), Draft::default(), "nothing was kept: a card as it comes");
        set.picked = vec![2, 0];
        set.typed = Some("and more".to_string());
        let draft = Draft::seeded(&set, 3);
        assert_eq!((draft.picks.clone(), draft.other, draft.moved, draft.sent, draft.shut), (vec![2, 0], true, 3, false, false));
        // It is answered already: it can be sent as it is, and the arrow on is lit.
        assert_eq!(draft.reply(&set, "and more"), Some(Reply::Many(vec![0, 2], Some("and more".to_string()))));
        assert_eq!(draft.pages(&set, "and more"), Some(Pages { back: true, on: true }));
        // Words that were kept with no rows are the row for words, picked.
        let only_words = Spec { typed: Some("mine".to_string()), ..paged_spec(0) };
        let draft = Draft::seeded(&only_words, 1);
        assert!(draft.picks.is_empty() && draft.other);
        assert_eq!(draft.reply(&only_words, "mine"), Some(Reply::Words("mine".to_string())));
        // What was kept of a row that is not there any more is not picked.
        let stale = Spec { picked: vec![1, 9], ..paged_spec(0) };
        assert_eq!(Draft::seeded(&stale, 0).picks, [1]);
    }

    #[test]
    fn what_is_given_when_a_question_is_left_is_what_is_picked_and_written_now() {
        let set = Spec { multi: true, ..paged_spec(0) };
        let mut draft = Draft::default();
        assert_eq!(draft.given(&set, ""), (vec![], None));
        draft.press(&set, 2);
        draft.press(&set, 0);
        assert_eq!(draft.given(&set, "words of a row that is not picked"), (vec![0, 2], None));
        draft.press(&set, 3);
        assert_eq!(draft.given(&set, "  and more "), (vec![0, 2], Some("and more".to_string())));
        assert_eq!(draft.given(&set, "   "), (vec![0, 2], None));
        // A line to write and nothing else is given as words.
        let line = Spec { rows: Vec::new(), ..paged_spec(1) };
        assert_eq!(Draft::default().given(&line, " 42 "), (vec![], Some("42".to_string())));
    }

    #[test]
    fn the_line_of_a_set_that_was_answered_says_how_many_questions_it_held_and_the_answers_are_its_words() {
        let set = Ask {
            id: 11,
            what: AskKind::Question,
            title: "Which parser?".into(),
            details: vec![],
            offers: strings(&["a", "b"]),
            shape: chat::Shape { step: Some((2, 3)), kept: true, ..chat::Shape::default() },
            answer: None,
        };
        // The ask is the last question of the set when it is answered, and it stands for all of them: one line, as many questions as there were.
        assert_eq!(line_question(&set, ""), "3 questions");
        let said = chat::Answer { label: Some("Plan \u{b7} Yes \u{b7} nom, then pest".into()), ok: true };
        assert_eq!(answer_words(&set, &said), "Plan \u{b7} Yes \u{b7} nom, then pest");
        // A question that is asked alone, and the field of a form, are the question itself.
        let alone = Ask { shape: chat::Shape { kept: true, ..chat::Shape::default() }, ..set.clone() };
        assert_eq!(line_question(&alone, ""), "Which parser?");
        let form = Ask { shape: chat::Shape { step: Some((2, 3)), ..chat::Shape::default() }, ..set.clone() };
        assert_eq!(line_question(&form, ""), "Which parser?");
        // The fields of a form that was paged through are one ask that stands at its last field, as a set does (his A948f).
        let paged = Ask { shape: chat::Shape { step: Some((2, 3)), paged: true, ..chat::Shape::default() }, ..set };
        assert_eq!(line_question(&paged, ""), "3 questions");
    }

    #[test]
    fn a_card_is_made_with_what_the_program_keeps_of_a_set_and_a_form_is_not_one() {
        let question = |shape: chat::Shape| Ask { id: 10, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: strings(&["a", "b"]), shape, answer: None };
        let kept = chat::Shape { step: Some((1, 3)), kept: true, picked: vec![1], typed: Some("words".into()), free: Some("Other".into()), ..chat::Shape::default() };
        let spec = spec_of(&question(kept), "", None, None);
        assert_eq!((spec.pager(), spec.picked.as_slice(), spec.typed.as_deref()), (Some((1, 3)), &[1][..], Some("words")));
        let form = chat::Shape { step: Some((1, 3)), free: Some("Other".into()), ..chat::Shape::default() };
        let spec = spec_of(&question(form), "", None, None);
        assert_eq!((spec.step, spec.pager(), spec.picked.is_empty()), (Some((1, 3)), None, true));
        // A form that the program pages through has the pager and what it holds of the field, and is not kept: a row and words stand in each
        // other's place there (his A948f).
        let paged = chat::Shape { step: Some((1, 3)), paged: true, picked: vec![0], free: Some("Other".into()), ..chat::Shape::default() };
        let spec = spec_of(&question(paged), "", None, None);
        assert_eq!((spec.kept, spec.paged, spec.pager(), spec.picked.as_slice()), (false, true, Some((1, 3)), &[0][..]));
        // A set of one is no set (it has no pager), and what is asked alone is still kept: its pick goes with words.
        let one = chat::Shape { step: Some((0, 1)), kept: true, ..chat::Shape::default() };
        let spec = spec_of(&question(one), "", None, None);
        assert_eq!((spec.kept, spec.pager()), (true, None));
    }

    #[test]
    fn a_question_that_is_kept_takes_files_alone_or_in_a_set_and_what_it_kept_of_them_comes_back_with_it() {
        // Fix120, d3: the questions of a set that is paged through take files as a question asked alone does. What does not: the field of a
        // form (it is not kept), a card with no row for words (nothing for the files to go with), a permission and the agent's own list.
        assert!(paged_spec(0).takes_files() && paged_spec(1).takes_files() && paged_spec(2).takes_files());
        assert!(Spec { step: None, ..paged_spec(0) }.takes_files(), "asked alone, as before");
        assert!(!Spec { kept: false, ..paged_spec(1) }.takes_files());
        assert!(!Spec { kept: false, paged: true, ..paged_spec(1) }.takes_files(), "nor has a form that is paged through: the agent has no place for files in it");
        assert!(!Spec { other: None, ..paged_spec(1) }.takes_files());
        assert!(!Spec { permission_list: true, ..paged_spec(1) }.takes_files());
        let permit = Foot::Permit { allow: Verb { label: "Allow".to_string(), offer: 0 }, reject: None, always: None };
        assert!(!Spec { foot: permit, ..paged_spec(1) }.takes_files());
        // The paths that the program kept for a question are on its card again, and a question that kept none has none.
        let question = |shape: chat::Shape| Ask { id: 10, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: strings(&["a", "b"]), shape, answer: None };
        let kept = chat::Shape { step: Some((0, 2)), kept: true, free: Some("Other".into()), files: strings(&["/w/a.png", "/w/b.log"]), ..chat::Shape::default() };
        assert_eq!(spec_of(&question(kept), "", None, None).files, strings(&["/w/a.png", "/w/b.log"]));
        assert!(spec_of(&question(chat::Shape::default()), "", None, None).files.is_empty());
    }
}
