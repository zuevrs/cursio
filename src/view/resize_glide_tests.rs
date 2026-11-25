//! What a pane does while its size is dragged (`resize_glide`): the arithmetic, driven with a real emulator grid so that the premise it rests on (what
//! the grid does with its lines when it gains or loses rows) is tried, and not assumed. How the element draws it and what Settings says are the window tests.

use super::dissolve::{Cells, Picture};
use super::resize_glide::*;
use crate::resize_look::{ResizeLook, ResizeRewrap};
use crate::session::GridSize;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{hsla, point, px};
use std::rc::Rc;
use std::time::{Duration, Instant};

struct Quiet;
impl EventListener for Quiet {}

const CELL: f32 = 20.0;
const FRAME: Duration = Duration::from_millis(16);

const ANCHORED: ResizeLook = ResizeLook { anchors: true, slides: false, rewrap: ResizeRewrap::Off };
const SLIDING: ResizeLook = ResizeLook { anchors: false, slides: true, rewrap: ResizeRewrap::Off };
const BOTH: ResizeLook = ResizeLook { anchors: true, slides: true, rewrap: ResizeRewrap::Off };

/// A pane of a shell with `lines` lines printed in it, the cursor where `up` lines above the last row put it, dragged frame by frame.
struct Drag {
    term: Term<Quiet>,
    glide: Glide,
    now: Instant,
    height: f32,
    /// Whether the grid is given its size as a console's is on Windows (`os_pty::resize_grid`): a console has no history to pull lines out of.
    console: bool,
}

/// What one frame of the drag came to.
#[derive(Clone, Copy, Debug)]
struct Step {
    offset: f32,
    /// How far the lower edge of the cursor's line is above the lower edge of the pane.
    gap: f32,
    cursor: usize,
}

fn feed(term: &mut Term<Quiet>, text: &str) {
    Processor::<StdSyncHandler>::new().advance(term, text.as_bytes());
}

impl Drag {
    fn new(look: ResizeLook, height: f32, lines: usize, up: usize) -> Drag {
        let rows = (height / CELL).floor() as usize;
        let mut term = Term::new(Config { scrolling_history: 1000, ..Config::default() }, &GridSize { cols: 80, rows }, Quiet);
        let text: String = (0..lines).map(|line| format!("line {line}\r\n")).collect();
        feed(&mut term, &text);
        if up > 0 {
            feed(&mut term, &format!("\x1b[{up}A"));
        }
        let mut glide = Glide::default();
        glide.set_look(look);
        let mut drag = Drag { term, glide, now: Instant::now(), height, console: false };
        drag.step(height);
        drag
    }

    /// The same pane on a console: made taller, its grid gains blank rows under the last (`os_pty::resize_grid`), and nothing comes down out of a history.
    fn on_a_console(look: ResizeLook, height: f32, lines: usize, up: usize) -> Drag {
        let mut drag = Drag::new(look, height, lines, up);
        drag.console = true;
        drag
    }

    fn step(&mut self, height: f32) -> Step {
        self.height = height;
        let rows = ((height / CELL).floor() as usize).max(1);
        if self.console {
            crate::os_pty::resize_grid(&mut self.term, 80, rows);
        } else {
            self.term.resize(GridSize { cols: 80, rows });
        }
        let cursor = self.term.grid().cursor.point.line.0.max(0) as usize;
        self.now += FRAME;
        let seen = Seen { rows, height, cell_h: CELL, cursor: Some(cursor), pulls: !self.console };
        let offset = self.glide.offset(seen, self.now);
        Step { offset, gap: height - (offset + (cursor + 1) as f32 * CELL), cursor }
    }

    /// Frames with the pane's height as it is, for `ms` of the clock.
    fn rest(&mut self, ms: u64) -> Vec<Step> {
        let height = self.height;
        (0..ms.div_ceil(16)).map(|_| self.step(height)).collect()
    }

    /// The pane's height changed by `by` points at every frame until it is `to`.
    fn drag(&mut self, to: f32, by: f32) -> Vec<Step> {
        let mut steps = Vec::new();
        while (self.height - to).abs() > 1e-3 {
            let next = if self.height < to { (self.height + by).min(to) } else { (self.height - by).max(to) };
            steps.push(self.step(next));
        }
        steps
    }
}

fn swing(steps: &[Step]) -> f32 {
    let (low, high) = steps.iter().fold((f32::MAX, f32::MIN), |(low, high), step| (low.min(step.gap), high.max(step.gap)));
    high - low
}

#[test]
fn the_grid_moves_its_lines_by_the_rows_it_gains_and_loses_as_the_offset_takes_them_to_be() {
    // The premise of the anchoring: a grid that grows pulls lines out of its history, so the cursor on the last row stays on the last row;
    // one that shrinks pushes the top lines in. With no history to pull, the lines stay and the new rows are blank under them.
    let mut term = Term::new(Config { scrolling_history: 1000, ..Config::default() }, &GridSize { cols: 80, rows: 20 }, Quiet);
    let text: String = (0..60).map(|line| format!("line {line}\r\n")).collect();
    feed(&mut term, &text);
    assert_eq!(term.grid().cursor.point.line.0, 19, "the cursor is on the last row");
    let history = term.grid().history_size();
    term.resize(GridSize { cols: 80, rows: 22 });
    assert_eq!((term.grid().cursor.point.line.0, term.grid().history_size()), (21, history - 2), "two rows came out of the history, and the cursor is on the last of 22");
    term.resize(GridSize { cols: 80, rows: 19 });
    assert_eq!((term.grid().cursor.point.line.0, term.grid().history_size()), (18, history + 1), "three rows went in, the cursor is on the last of 19");

    let mut bare = Term::new(Config { scrolling_history: 1000, ..Config::default() }, &GridSize { cols: 80, rows: 20 }, Quiet);
    feed(&mut bare, "one\r\ntwo\r\n");
    assert_eq!(bare.grid().cursor.point.line.0, 2);
    bare.resize(GridSize { cols: 80, rows: 22 });
    assert_eq!(bare.grid().cursor.point.line.0, 2, "no history to pull: the lines stay at the top");
}

#[test]
fn a_pane_that_is_never_resized_is_never_moved_and_asks_for_no_frames() {
    let mut drag = Drag::new(BOTH, 400.0, 80, 0);
    let steps = drag.rest(400);
    assert!(steps.iter().all(|step| step.offset == 0.0), "{steps:?}");
    assert!(!drag.glide.active(drag.now), "a pane at rest wants no frame");
}

#[test]
fn the_last_line_keeps_its_distance_from_the_lower_edge_while_the_pane_is_dragged_taller_and_shorter() {
    // Red before the offset: the grid took a row at every twentieth point and the lines jumped by a whole row, so the line the prompt is on swung
    // through all of a row's height against the lower edge. With it the swing is nothing.
    for (from, to, by) in [(400.0, 520.0, 1.3), (520.0, 380.0, 1.7), (400.0, 420.0, 0.5), (437.0, 401.0, 3.0)] {
        let mut drag = Drag::new(ANCHORED, from, 120, 0);
        let first = drag.step(from).gap;
        let steps = drag.drag(to, by);
        assert!(steps.iter().all(|step| (step.gap - first).abs() < 0.01), "{from} -> {to}: the line left its place: {steps:?}");
        let mut plain = Drag::new(ResizeLook::OFF, from, 120, 0);
        let loose = plain.drag(to, by);
        assert!(swing(&loose) >= CELL * 0.8, "{from} -> {to}: without it the line swings through a row ({})", swing(&loose));
    }
}

#[test]
fn on_a_console_the_lines_stay_on_their_rows_while_the_pane_is_dragged_taller_and_the_last_line_keeps_its_place_while_it_is_dragged_shorter() {
    // A console has no history to pull lines out of: made taller, the grid gains blank rows under the cursor and no line goes down a row (`os_pty::resize_grid`, which
    // Windows gives every grid). Red before `Seen::pulls`: the offset glued the last line to the lower edge by the point, and at the frame that took a row it found the cursor
    // not on the last row and let go, so the prompt followed the edge down and came up again at every row that the pane gained. Shorter, a console does what a Mac's grid does.
    let mut taller = Drag::on_a_console(ANCHORED, 400.0, 120, 0);
    let first = taller.step(400.0);
    let steps = taller.drag(520.0, 1.3);
    assert!(steps.iter().all(|step| step.cursor == first.cursor), "the cursor stays on its row: {steps:?}");
    assert!(steps.iter().all(|step| step.offset == 0.0), "no line is drawn off its row: {steps:?}");

    let mut shorter = Drag::on_a_console(ANCHORED, 520.0, 120, 0);
    let gap = shorter.step(520.0).gap;
    let steps = shorter.drag(380.0, 1.7);
    assert!(steps.iter().all(|step| (step.gap - gap).abs() < 0.01), "the last line left its place: {steps:?}");
}

#[test]
fn the_rows_are_never_drawn_further_down_than_a_row_or_further_up_than_two() {
    for look in [ANCHORED, SLIDING, BOTH] {
        let mut drag = Drag::new(look, 400.0, 120, 0);
        let mut steps = drag.drag(640.0, 7.0);
        steps.extend(drag.drag(300.0, 11.0));
        steps.extend(drag.drag(333.0, 90.0));
        assert!(steps.iter().all(|step| step.offset < CELL && step.offset >= -2.0 * CELL && step.offset.is_finite()), "{look:?}: {steps:?}");
    }
}

#[test]
fn after_the_drag_the_offset_eases_back_to_nothing_and_the_pane_asks_for_no_more_frames() {
    let mut drag = Drag::new(ANCHORED, 400.0, 120, 0);
    drag.drag(437.0, 1.0);
    let last = drag.step(437.3);
    assert!(last.offset.abs() > 1.0, "the drag left the lines off their rows by {}", last.offset);
    assert!(drag.glide.active(drag.now), "and the pane has frames to ask for");
    let rest = drag.rest(48);
    assert!(rest.iter().all(|step| step.offset == last.offset), "while the drag may go on the lines are held where they are: {rest:?}");
    let eased = drag.rest(400);
    let sizes: Vec<f32> = eased.iter().map(|step| step.offset.abs()).collect();
    assert!(sizes.windows(2).all(|pair| pair[1] <= pair[0]), "it only gets smaller: {sizes:?}");
    assert_eq!(eased.last().unwrap().offset, 0.0, "and ends on the row");
    assert!(!drag.glide.active(drag.now));
}

#[test]
fn a_pane_taller_by_two_rows_slides_its_lines_into_their_places_when_it_is_asked_to() {
    // The cursor is not on the last row, so the lines do move on the screen when two rows come in from the history at the top.
    let mut slid = Drag::new(SLIDING, 400.0, 120, 8);
    let was = slid.step(400.0);
    let jump = slid.step(440.0);
    assert_eq!(jump.cursor, was.cursor + 2, "two lines came out of the history above the cursor");
    assert!(jump.offset < -CELL && jump.offset > -2.0 * CELL, "the cursor's line is held near where it was, and let go of at once: {}", jump.offset);
    let mut left = vec![jump.offset.abs()];
    left.extend(slid.rest(300).iter().map(|step| step.offset.abs()));
    assert!(left.windows(2).all(|pair| pair[1] <= pair[0]), "it only gets smaller: {left:?}");
    assert!(left[8] < left[0] * 0.2, "most of it is gone in 130 ms: {left:?}");
    assert_eq!(*left.last().unwrap(), 0.0);

    let mut jumped = Drag::new(ANCHORED, 400.0, 120, 8);
    jumped.step(400.0);
    assert_eq!(jumped.step(440.0).offset, 0.0, "without it the lines jump, as they did");
}

#[test]
fn a_cursor_that_is_not_on_the_last_row_is_not_anchored_and_a_program_s_own_screen_is_left_alone() {
    let mut drag = Drag::new(ANCHORED, 400.0, 3, 0);
    let steps = drag.drag(470.0, 2.0);
    assert!(steps.iter().all(|step| step.offset == 0.0), "a short screen keeps its top: {steps:?}");

    let mut own = Glide::default();
    own.set_look(BOTH);
    let now = Instant::now();
    let seen = |height: f32, rows: usize| Seen { rows, height, cell_h: CELL, cursor: None, pulls: true };
    own.offset(seen(400.0, 20), now);
    assert_eq!(own.offset(seen(433.0, 21), now + FRAME), 0.0);
    assert_eq!(own.offset(seen(455.0, 22), now + FRAME * 2), 0.0);
}

#[test]
fn nothing_is_moved_when_both_row_settings_are_off() {
    let mut drag = Drag::new(ResizeLook::OFF, 400.0, 120, 0);
    let steps = drag.drag(520.0, 1.0);
    assert!(steps.iter().all(|step| step.offset == 0.0));
    assert!(!drag.glide.active(drag.now));
}

#[test]
fn hostile_sizes_give_a_finite_offset_and_no_panic() {
    let mut glide = Glide::default();
    glide.set_look(BOTH);
    let mut now = Instant::now();
    for (height, rows, cell, cursor) in [
        (f32::NAN, 5, 20.0, Some(4)),
        (400.0, 0, 20.0, Some(0)),
        (400.0, 20, 0.0, Some(19)),
        (f32::INFINITY, 20, 20.0, Some(19)),
        (-5.0, 1, 20.0, Some(0)),
        (1e30, 3, 20.0, Some(2)),
        (400.0, 20, f32::NAN, Some(19)),
        (400.0, usize::MAX, 20.0, Some(0)),
        (400.0, 20, 20.0, Some(usize::MAX)),
        (400.0, 20, 20.0, Some(19)),
    ] {
        now += FRAME;
        let offset = glide.offset(Seen { rows, height, cell_h: cell, cursor, pulls: true }, now);
        assert!(offset.is_finite(), "{height} {rows} {cell}: {offset}");
        glide.active(now);
    }
    for (fits, width) in [(0, 0.0), (80, f32::NAN), (usize::MAX, f32::INFINITY), (1, -3.0), (80, 640.0)] {
        now += FRAME;
        let columns = glide.columns(fits, width, now);
        assert!(columns.cols != 0 || fits == 0, "{fits} {width}");
    }
}

fn faded() -> Glide {
    let mut glide = Glide::default();
    glide.set_look(ResizeLook { anchors: false, slides: false, rewrap: ResizeRewrap::CrossFade });
    glide
}

fn picture() -> Rc<Picture> {
    let ground = hsla(0.0, 0.0, 0.0, 1.0);
    Rc::new(Picture::of(
        point(px(10.0), px(10.0)),
        Cells { ground, rects: &[], lines: &[], underlines: &[], fitted: &[], blocks: &[], cell_h: px(20.0), text_dx: px(0.0), strokes: &[] },
    ))
}

/// A drag of the width by a column a frame, from `from` columns to `to` and on to the end, with the frame's time; the columns the grid had at each.
fn narrow(glide: &mut Glide, now: &mut Instant, from: usize, to: usize) -> Vec<(usize, bool)> {
    let mut seen = Vec::new();
    for fits in (to..=from).rev() {
        *now += FRAME;
        let columns = glide.columns(fits, fits as f32 * 8.0, *now);
        seen.push((columns.cols, columns.waiting));
    }
    seen
}

#[test]
fn a_width_that_changes_at_every_frame_is_taken_at_the_first_and_then_in_steps_and_last_when_the_pane_is_still() {
    let mut glide = faded();
    let mut now = Instant::now();
    assert_eq!(glide.columns(100, 800.0, now).cols, 100, "the first width is taken");
    let seen = narrow(&mut glide, &mut now, 99, 40);
    assert_eq!(seen[0], (99, false), "the first change of a drag is taken at once, and nothing waits for it");
    let takes = seen.windows(2).filter(|pair| pair[0].0 != pair[1].0).count();
    // 59 columns at a frame each is a second: at most one step in 140 ms, and at least a few.
    assert!((4..=8).contains(&takes), "{takes} steps: {seen:?}");
    assert!(seen.iter().any(|(_, waiting)| *waiting), "a width that was held asks for a frame");
    assert!(seen.last().unwrap().0 > 40, "the last of the drag is not taken yet: {:?}", seen.last());
    // The pane is still: the width that fits is taken once it has been for `REST_AFTER`.
    let mut taken = None;
    for frame in 1..=10 {
        now += FRAME;
        let columns = glide.columns(40, 320.0, now);
        if columns.cols == 40 && taken.is_none() {
            taken = Some(frame);
        }
    }
    assert!(matches!(taken, Some(frame) if (3..=5).contains(&frame)), "taken after {taken:?} frames of stillness");
    assert!(!glide.active(now + Duration::from_millis(400)), "and then nothing is held and nothing asks for frames");
}

#[test]
fn with_rewrap_off_every_width_is_taken_at_once() {
    let mut glide = Glide::default();
    glide.set_look(ResizeLook { anchors: true, slides: true, rewrap: ResizeRewrap::Off });
    let mut now = Instant::now();
    glide.columns(100, 800.0, now);
    let seen = narrow(&mut glide, &mut now, 99, 40);
    assert!(seen.iter().zip((40..=99).rev()).all(|((cols, waiting), fits)| *cols == fits && !waiting), "{seen:?}");
}

#[test]
fn a_single_change_of_width_and_one_after_a_pause_are_taken_at_once() {
    let mut glide = faded();
    let mut now = Instant::now();
    glide.columns(100, 800.0, now);
    for (fits, gap) in [(90, 700), (120, 700), (60, 1000)] {
        now += Duration::from_millis(gap);
        let columns = glide.columns(fits, fits as f32 * 8.0, now);
        assert_eq!((columns.cols, columns.waiting), (fits, false), "{fits}");
    }
}

#[test]
fn a_width_that_was_taken_dissolves_from_the_picture_of_the_frame_before_for_110_ms() {
    let mut glide = faded();
    let mut now = Instant::now();
    glide.columns(100, 800.0, now);
    assert!(glide.dissolving(now).is_none(), "nothing dissolves at rest");
    glide.keep(picture());
    now += Duration::from_millis(500);
    assert_eq!(glide.columns(90, 720.0, now).cols, 90);
    let (_, left) = glide.dissolving(now).expect("the old lines are still there");
    assert!((left - 1.0).abs() < 1e-6, "the old picture is whole at the start: {left}");
    assert!(glide.active(now));
    let mut seen = vec![left];
    for _ in 0..6 {
        now += FRAME;
        if let Some((_, left)) = glide.dissolving(now) {
            seen.push(left);
        }
    }
    assert!(seen.windows(2).all(|pair| pair[1] < pair[0]), "it only gets fainter: {seen:?}");
    assert!(seen.last().unwrap() < &0.5, "{seen:?}");
    now += Duration::from_millis(60);
    assert!(glide.dissolving(now).is_none(), "and it is over after 110 ms");
    assert!(!glide.active(now));
}

#[test]
fn a_width_taken_with_no_picture_before_it_has_nothing_to_dissolve_from() {
    let mut glide = faded();
    let now = Instant::now();
    glide.columns(100, 800.0, now);
    assert_eq!(glide.columns(90, 720.0, now + Duration::from_millis(300)).cols, 90);
    assert!(glide.dissolving(now + Duration::from_millis(300)).is_none());
}

#[test]
fn a_change_of_setting_goes_to_whole_rows_and_columns_at_once() {
    let mut glide = faded();
    let now = Instant::now();
    glide.columns(100, 800.0, now);
    glide.keep(picture());
    glide.columns(90, 720.0, now + Duration::from_millis(300));
    glide.set_look(ResizeLook::OFF);
    assert!(glide.dissolving(now + Duration::from_millis(310)).is_none());
    assert_eq!(glide.drawn(), 0.0);
    assert_eq!(glide.held(), None);
}
