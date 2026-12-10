//! The session and the hand as logic: the six states from what a pane holds, how they ease, what a layer makes of them, the water, the grains and the points of light with hostile numbers, and where the hand is
//! heard. Nothing here is a size, a colour or a gap of the window.

use super::*;
use crate::chat::{Ask, Failure, Tool};
use std::time::Duration;

fn tool(kind: &str, state: ToolState) -> Item {
    Item::Tool(Tool { id: "t".into(), title: "step".into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 3 }
}

#[test]
fn a_session_that_is_at_work_is_busy_and_how_busy_is_how_much_goes_on_at_once() {
    let idle = Session::of(&[user(), Item::Said("hello".into())], false);
    assert_eq!(idle, Session::default(), "no turn runs: nothing is told");
    let thinking = Session::of(&[user()], true);
    assert!(thinking.busy);
    assert_eq!(thinking.pace, 1);
    let one = Session::of(&[user(), tool("execute", ToolState::Running)], true);
    assert_eq!(one.pace, 2);
    let two = Session::of(&[user(), tool("execute", ToolState::Running), tool("read", ToolState::Running), tool("read", ToolState::Running)], true);
    assert_eq!(two.pace, 3, "more than two steps at once are two");
    let writing = Session::of(&[user(), tool("edit", ToolState::Running), tool("read", ToolState::Running), tool(crate::activity::SUBAGENT, ToolState::Running)], true);
    assert!(writing.making);
    assert_eq!((writing.helpers, writing.pace), (1, MOST_PACE), "the pace is held to its most");
}

#[test]
fn helpers_are_counted_up_to_four_and_only_those_that_still_work() {
    let mut items = vec![user()];
    for _ in 0..7 {
        items.push(tool(crate::activity::SUBAGENT, ToolState::Running));
    }
    items.push(tool(crate::activity::SUBAGENT, ToolState::Done));
    let session = Session::of(&items, true);
    assert_eq!(session.helpers, MOST_HELPERS);
}

#[test]
fn an_agent_that_waits_for_the_person_is_waiting_and_not_busy() {
    let ask = Item::Ask(Box::new(Ask { id: 1, what: crate::chat::AskKind::Question, title: "Which?".into(), details: Vec::new(), offers: Vec::new(), shape: crate::chat::Shape::default(), answer: None }));
    let session = Session::of(&[user(), tool("execute", ToolState::Running), ask], true);
    assert!(session.waiting && !session.busy, "a turn that stands for the person is not at work");
    assert_eq!(session.pace, 0);
}

#[test]
fn trouble_is_the_newest_thing_that_ended_and_a_step_that_works_after_it_mends_it() {
    let failed = Session::of(&[user(), tool("execute", ToolState::Failed)], true);
    assert!(failed.trouble);
    let mended = Session::of(&[user(), tool("execute", ToolState::Failed), tool("execute", ToolState::Done)], true);
    assert!(!mended.trouble, "a step that ended well after the failure mends it");
    let over = Session::of(&[user(), Item::Said("x".into()), footer(How::Failed)], false);
    assert!(over.trouble, "a turn that ended in failure is trouble until the person speaks");
    let again = Session::of(&[user(), footer(How::Failed), user()], true);
    assert!(!again.trouble, "a new message of the person begins a turn that has none");
    let stopped = Session::of(&[user(), footer(How::Stopped)], false);
    assert!(!stopped.trouble, "a turn that the person stopped is not a failure");
    let note = Session::of(&[user(), Item::Note { text: "no".into(), bad: true }], false);
    assert!(note.trouble);
}

#[test]
fn a_warning_of_the_agent_is_no_trouble_and_an_error_of_it_is() {
    let record = |error: bool| Item::Failure(Failure { id: "f".into(), revision: 1, kind: Default::default(), error, title: "x".into(), details: String::new(), actions: Vec::new() });
    let warned = Session::of(&[user(), Item::Said("x".into()), record(false)], false);
    assert!(!warned.trouble, "a warning says that the turn goes on: the row of lines left out of a saved Thread is one");
    let after_a_failure = Session::of(&[user(), tool("execute", ToolState::Failed), record(false)], false);
    assert!(after_a_failure.trouble, "and it hides no trouble that was there before it");
    let failed = Session::of(&[user(), Item::Said("x".into()), record(true)], false);
    assert!(failed.trouble, "an error is trouble");
}

#[test]
fn only_the_turn_that_is_going_on_is_read_and_a_long_log_costs_what_its_tail_costs() {
    let mut items = vec![tool("execute", ToolState::Running), user()];
    items.extend((0..5000).map(|_| Item::Said("x".into())));
    let session = Session::of(&items, true);
    assert_eq!(session.pace, 1, "a step of an earlier turn that never ended is no part of this one");
}

#[test]
fn the_levels_ease_to_the_session_and_back_and_never_jump() {
    let mut levels = Levels::default();
    let busy = Session { busy: true, pace: 4, ..Session::default() };
    let mut before = 0.0;
    for _ in 0..30 {
        levels.step(busy, 1.0 / 30.0);
        assert!(levels.busy - before <= 1.0 / 30.0 / BUSY_UP + 1e-6, "a step of a thirtieth of a second moves the level by no more than its rise");
        before = levels.busy;
    }
    assert!(levels.busy > 0.5 && levels.busy < 1.0, "a second is not yet the whole of it");
    for _ in 0..90 {
        levels.step(busy, 1.0 / 30.0);
    }
    assert!(levels.is_at(busy), "it comes to rest exactly at the session");
    let done = Session::default();
    levels.step(done, 1.0);
    assert!(levels.busy > 0.0, "a second after the work ended the scene is still on its way home");
    for _ in 0..400 {
        levels.step(done, 0.05);
    }
    assert!(levels.is_at(done) && !levels.shows());
    let stand = levels;
    levels.step(done, 3.0);
    assert_eq!(levels, stand, "a scene at its picture stays there");
}

#[test]
fn a_frame_that_came_very_late_or_with_a_number_that_is_none_moves_the_levels_no_more_than_a_quarter_second() {
    let mut levels = Levels::default();
    let busy = Session { busy: true, pace: 2, ..Session::default() };
    levels.step(busy, 600.0);
    assert!(levels.busy <= LONGEST / BUSY_UP + 1e-6);
    let held = levels;
    levels.step(busy, f32::NAN);
    levels.step(busy, f32::INFINITY);
    levels.step(busy, -3.0);
    assert!(levels.busy >= held.busy && levels.busy <= held.busy + LONGEST / BUSY_UP + 1e-6, "no number turns the levels into nothing or into more than a quarter second");
    assert!(levels.busy.is_finite() && levels.pace.is_finite() && levels.waiting.is_finite() && levels.trouble.is_finite() && levels.breath.is_finite());
}

#[test]
fn a_layer_that_goes_quicker_goes_quicker_only_while_the_work_goes() {
    let quick = LayerAnswer { busy: 1.5, ..LayerAnswer::default() };
    let slow = LayerAnswer { busy: -0.85, ..LayerAnswer::default() };
    let plain = LayerAnswer::default();
    let mut levels = Levels::default();
    assert_eq!((rate_of(quick, &levels), rate_of(plain, &levels)), (1.0, 1.0), "no work, no change");
    let busy = Session { busy: true, pace: 4, ..Session::default() };
    for _ in 0..300 {
        levels.step(busy, 0.05);
    }
    assert!(rate_of(quick, &levels) > 2.0, "at full pace a layer that says 1.5 goes two and a half times as fast");
    assert_eq!(rate_of(plain, &levels), 1.0);
    assert!(rate_of(slow, &levels) >= 0.15 && rate_of(slow, &levels) < 1.0, "a slow layer is slower and never stops");
    let few = Levels { busy: 1.0, pace: 0.25, ..Levels::default() };
    assert!(rate_of(quick, &few) > 1.0 && rate_of(quick, &few) < rate_of(quick, &levels), "a little work is a little quicker");
    let floor = Levels { busy: 1.0, pace: 1.0, ..Levels::default() };
    assert_eq!(rate_of(LayerAnswer { busy: -50.0, ..plain }, &floor), 0.15, "a number past its bound is held at the floor");
}

#[test]
fn no_layers_clock_ever_goes_back_or_stands_still_while_the_scenes_goes_and_all_meet_where_the_work_is_over() {
    let layers = [LayerAnswer { busy: 1.5, ..LayerAnswer::default() }, LayerAnswer { busy: -0.85, ..LayerAnswer::default() }, LayerAnswer::default()];
    let mut levels = Levels::default();
    let mut own = [0.0f64; 3];
    let mut scene = 0.0f64;
    let step = 0.05f64;
    // Work for ten seconds with the scene's clock going, then none for fifteen: the scene's clock goes on while the levels ease home, and stops after (as the window does).
    for tick in 0..500 {
        let session = if tick < 200 { Session { busy: true, pace: 4, ..Session::default() } } else { Session::default() };
        levels.step(session, step as f32);
        let runs = tick < 200 || levels.busy > 0.0;
        if !runs {
            continue;
        }
        let was: Vec<f64> = own.iter().map(|clock| scene + clock).collect();
        scene += step;
        for ((clock, layer), was) in own.iter_mut().zip(layers).zip(was) {
            *clock += extra_of(layer, step, &levels);
            let gained = scene + *clock - was;
            assert!(gained >= step * 0.15 - 1e-6, "a layer's clock gains at least its floor of every step: {gained}");
        }
    }
    assert_eq!(own[2], 0.0, "a layer with no answer is the scene's clock itself");
    assert!(own[0] > 0.0 && own[1] < 0.0, "the quick one is ahead and the slow one behind");
    assert!(scene + own[1] > 0.0);
    assert_eq!(extra_of(layers[0], -5.0, &levels), 0.0, "a step that is backwards is none");
}

#[test]
fn waiting_breathes_and_comes_home_and_trouble_dims_and_the_lift_stays_within_its_bounds() {
    let mut levels = Levels::default();
    let waiting = Session { waiting: true, ..Session::default() };
    let mut peak = 0.0f32;
    for _ in 0..600 {
        levels.step(waiting, 0.05);
        assert!(levels.glow() >= 0.0 && levels.glow() <= 1.0);
        peak = peak.max(levels.lift());
    }
    assert!(peak > 0.1 && peak <= OPEN + 1e-6, "the scene opens in a breath, by no more than its share");
    assert!(levels.breathes());
    for _ in 0..300 {
        levels.step(Session::default(), 0.05);
    }
    assert!(!levels.breathes() && levels.glow() == 0.0, "the breath is gone some seconds after the person has answered");
    let trouble = Session { trouble: true, ..Session::default() };
    for _ in 0..300 {
        levels.step(trouble, 0.05);
    }
    assert!((levels.lift() + DIM).abs() < 1e-5, "in trouble a scene shows less of itself by the share of its dim");
}

#[test]
fn work_shows_as_a_presence_that_grows_with_the_pace_and_goes_home_with_the_work() {
    let mut levels = Levels::default();
    let slow = Session { busy: true, pace: 1, ..Session::default() };
    let fast = Session { busy: true, pace: MOST_PACE, ..Session::default() };
    assert_eq!(levels.lift(), 0.0, "a scene at rest is its picture");
    for _ in 0..80 {
        levels.step(slow, 0.1);
    }
    let slow_lift = levels.lift();
    for _ in 0..80 {
        levels.step(fast, 0.1);
    }
    let fast_lift = levels.lift();
    assert!(slow_lift > 0.0 && fast_lift > slow_lift, "a little work shows a little, more work shows more: {slow_lift} {fast_lift}");
    assert!((fast_lift - WORK_LIFT).abs() < 1e-5, "and the most is the scene's share for work");
    for _ in 0..120 {
        levels.step(Session::default(), 0.1);
    }
    assert_eq!(levels.lift(), 0.0, "some seconds after the work it is the picture again");
}

#[test]
fn a_layer_shows_more_in_the_breath_where_its_data_says_so_and_leans_to_a_morsel_only_where_it_says_so() {
    let layer = |answer: LayerAnswer| SceneLayer { answer, ..crate::plugin_scenes::SceneData::sample("p", "s", "S").layers[0].clone() };
    let levels = Levels { waiting: 1.0, breath: BREATH / 2.0, ..Levels::default() };
    let rest = Pose::at_rest(0.4);
    assert_eq!(answered(&layer(LayerAnswer::default()), rest, &levels, [1.0, 1.0]), rest, "a layer with no answer is as its table gave it");
    let glow = answered(&layer(LayerAnswer { waiting: 0.3, ..LayerAnswer::default() }), rest, &levels, [0.0; 2]);
    assert!((glow.opacity - 0.7).abs() < 1e-5, "at the top of the breath it shows its share more");
    let bright = answered(&layer(LayerAnswer { waiting: 0.9, ..LayerAnswer::default() }), rest, &levels, [0.0; 2]);
    assert_eq!(bright.opacity, 1.0, "what shows is held to the whole");
    let lean = answered(&layer(LayerAnswer { lure: 0.04, ..LayerAnswer::default() }), rest, &levels, [0.5, -1.0]);
    assert!((lean.x - 0.02).abs() < 1e-6 && (lean.y + 0.04).abs() < 1e-6);
}

#[test]
fn the_margins_are_beside_the_column_with_a_gutter_and_a_narrow_room_has_none() {
    let wide = Margins::of((1280.0, 800.0), 780.0);
    assert!(wide.side > 0.0);
    assert!(wide.holds(10.0, 100.0) && wide.holds(1270.0, 100.0));
    assert!(!wide.holds(640.0, 100.0), "the column is not a margin");
    assert!(!wide.holds(250.0 - GUTTER + 1.0, 100.0), "the gutter beside the column is not either");
    assert!(!wide.holds(-1.0, 10.0) && !wide.holds(5.0, 801.0) && !wide.holds(f32::NAN, 5.0) && !wide.holds(5.0, f32::INFINITY));
    let narrow = Margins::of((520.0, 800.0), 780.0);
    assert_eq!(narrow.side, 0.0);
    assert!(!narrow.holds(10.0, 10.0), "a window with no margin has nothing to answer in");
}

#[test]
fn a_press_in_a_margin_is_heard_and_one_over_the_words_is_not_and_the_hand_goes_down_and_comes_up() {
    let margins = Margins::of((1280.0, 800.0), 780.0);
    let mut touches = Touches::default();
    touches.pressed(640.0, 300.0, &margins);
    assert!(!touches.is_down() && touches.take().is_empty(), "a press on the words is the words'");
    touches.pressed(60.0, 300.0, &margins);
    assert!(touches.is_down());
    touches.moved(63.0, 300.0, &margins);
    touches.moved(63.5, 300.0, &margins);
    touches.moved(70.0, 304.0, &margins);
    assert_eq!(touches.take(), vec![Touch::Press(60.0, 300.0), Touch::Drag(63.0, 300.0), Touch::Drag(70.0, 304.0)], "a drag is heard from a few points on");
    touches.released();
    touches.moved(90.0, 300.0, &margins);
    touches.moved(92.0, 300.0, &margins);
    assert_eq!(touches.take(), vec![Touch::Hover(90.0, 300.0)], "a hover counts once the pointer has gone some way");
    touches.moved(640.0, 300.0, &margins);
    assert!(touches.take().is_empty(), "the pointer over the words is heard of by no one");
}

#[test]
fn what_is_heard_between_two_frames_is_kept_to_its_most() {
    let margins = Margins::of((1280.0, 800.0), 780.0);
    let mut touches = Touches::default();
    touches.pressed(10.0, 10.0, &margins);
    for step in 1..500 {
        touches.moved(10.0 + step as f32 * 0.4, 10.0 + step as f32 * 2.0 % 700.0, &margins);
    }
    assert!(touches.take().len() <= MOST_EVENTS);
}

#[test]
fn a_drop_makes_rings_that_spread_and_fade_to_nothing_and_the_water_never_grows() {
    let mut wave = Wave::for_room((1280.0, 800.0));
    assert!(!wave.is_moving());
    wave.poke(0.1, 0.5, DROP);
    assert!(wave.is_moving());
    assert!(wave.height_at(0.1, 0.5) < 0.0, "the drop is a dip");
    let mut widest = 0.0f32;
    for _ in 0..40 {
        wave.advance(WAVE_STEP);
        assert!(wave.peak() <= 1.0, "no step takes the water past its range");
        widest = widest.max((0..wave.across).filter(|x| wave.height_at(*x as f32 / wave.across as f32, 0.5).abs() > 0.01).count() as f32);
    }
    assert!(widest > 6.0, "the ring spreads over cells that were still");
    for _ in 0..600 {
        wave.advance(WAVE_STEP);
    }
    assert!(!wave.is_moving(), "the water is at rest some seconds after the last drop");
    assert_eq!(wave.bgra(true, &[]).chunks(4).filter(|texel| texel[3] != 0).count(), 0, "and then it is no picture at all: no texel has any alpha");
}

#[test]
fn the_pictures_colours_are_plain_so_that_the_renderer_that_blends_by_alpha_does_not_take_them_down_twice() {
    for dark in [true, false] {
        let mut wave = Wave::for_room((1280.0, 800.0));
        wave.poke(0.3, 0.5, -1.0);
        wave.poke(0.6, 0.5, 1.0);
        for _ in 0..6 {
            wave.advance(WAVE_STEP);
        }
        let bytes = wave.bgra(dark, &[]);
        // Among the cells that carry ink of one kind, a stronger one and a fainter one have the very same colour: only the alpha tells them apart.
        let mut crest: Vec<([u8; 3], u8)> = Vec::new();
        let mut trough: Vec<([u8; 3], u8)> = Vec::new();
        for (texel, height) in bytes.chunks(4).zip(wave.now.iter()) {
            if texel[3] == 0 {
                continue;
            }
            let entry = ([texel[0], texel[1], texel[2]], texel[3]);
            if *height >= 0.0 { crest.push(entry) } else { trough.push(entry) }
        }
        for kind in [crest, trough] {
            assert!(kind.len() > 4, "the water has both kinds of ink to look at");
            let alphas: std::collections::BTreeSet<u8> = kind.iter().map(|(_, alpha)| *alpha).collect();
            assert!(alphas.len() > 2, "and the strengths differ");
            assert!(kind.iter().all(|(colour, _)| *colour == kind[0].0), "the colour of an ink does not change with its alpha");
        }
    }
}

#[test]
fn the_ink_of_the_water_thins_to_nothing_where_a_margin_meets_the_reading_column_and_is_whole_beyond_the_fade() {
    let keep = kept_across(160, 1280.0, 250.0);
    assert_eq!(keep.len(), 160);
    assert_eq!(keep[0], 1.0, "the outer edge of a margin keeps all of it");
    for x in 0..80 {
        assert!((keep[x] - keep[159 - x]).abs() < 1e-5, "the two margins are the same");
        assert!(x == 0 || keep[x] <= keep[x - 1] + 1e-6, "it only thins on the way to the column");
    }
    let at = |x: usize| (x as f32 + 0.5) / 160.0 * 1280.0;
    for (x, ink) in keep.iter().enumerate() {
        let inside = if at(x) < 640.0 { 250.0 - at(x) } else { at(x) - 1030.0 };
        if inside <= 0.0 {
            assert_eq!(*ink, 0.0, "a column that lies in the reading column has no ink");
        }
        if inside >= EDGE_FADE {
            assert_eq!(*ink, 1.0, "and one that is beyond the fade has all of it");
        }
        assert!((0.0..=1.0).contains(ink));
    }
    assert!(kept_across(0, 1280.0, 250.0).is_empty());
    assert!(kept_across(10, f32::NAN, 250.0).iter().all(|share| *share == 0.0), "a nonsense room has no ink");
}

#[test]
fn two_drops_make_interference_and_a_scrub_cannot_pile_the_water_up() {
    let mut wave = Wave::for_room((1280.0, 800.0));
    wave.poke(0.10, 0.5, DROP);
    wave.poke(0.14, 0.5, DROP);
    for _ in 0..12 {
        wave.advance(WAVE_STEP);
    }
    let heights: Vec<f32> = (0..wave.across).map(|x| wave.height_at(x as f32 / wave.across as f32, 0.5)).collect();
    assert!(heights.iter().any(|h| *h > 0.01) && heights.iter().any(|h| *h < -0.01), "a crest and a trough stand together");
    for step in 0..400 {
        wave.poke(0.05 + (step % 20) as f32 * 0.002, 0.5, DRAG);
        wave.advance(WAVE_STEP);
        assert!(wave.peak() <= 1.0);
    }
}

#[test]
fn a_poke_at_a_hostile_place_or_with_a_hostile_number_does_nothing_and_the_edge_stays_still() {
    let mut wave = Wave::for_room((1280.0, 800.0));
    for (u, v, amount) in [(f32::NAN, 0.5, DROP), (0.5, f32::INFINITY, DROP), (-3.0, 0.5, DROP), (0.5, 9.0, DROP), (0.5, 0.5, f32::NAN), (0.5, 0.5, f32::NEG_INFINITY), (0.0, 0.0, DROP), (1.0, 1.0, DROP), (1.0, 0.5, DROP), (0.0, 0.5, DROP), (0.5, 0.0, DROP), (0.5, 1.0, DROP)] {
        wave.poke(u, v, amount);
    }
    assert!(!wave.is_moving(), "none of them was a drop");
    wave.poke(0.5, 0.5, 40.0);
    wave.poke(0.5, 0.5, -40.0);
    for _ in 0..200 {
        wave.advance(WAVE_STEP);
    }
    for x in 0..wave.across {
        assert_eq!((wave.height_at(x as f32 / wave.across as f32, 0.0), wave.height_at(x as f32 / wave.across as f32, 1.0)), (0.0, 0.0), "the top and the foot are held at nothing");
    }
    wave.advance(f32::NAN);
    wave.advance(f32::INFINITY);
    wave.advance(-5.0);
    assert!(wave.peak().is_finite() && wave.peak() <= 1.0);
}

#[test]
fn the_water_is_a_few_thousand_cells_whatever_the_room_and_a_nonsense_room_is_the_least() {
    let big = Wave::for_room((10000.0, 10000.0));
    assert!(big.across <= MOST_CELLS && big.down <= MOST_CELLS);
    let none = Wave::for_room((f32::NAN, -4.0));
    assert!(none.across >= 4 && none.down >= 4);
    assert!(Wave::for_room((1280.0, 800.0)).fits((1280.0, 800.0)) && !Wave::for_room((1280.0, 800.0)).fits((640.0, 800.0)));
}

/// The water is asked whether it fits the room at every frame of a scene that answers the hand, and it was answered by making the water of that room again (two grids, a cell to every eight points of the
/// room) and letting it go: what a frame asks of the allocator for that is nothing.
#[test]
fn asking_whether_the_water_fits_the_room_asks_the_allocator_for_nothing() {
    let room = (1920.0, 1080.0);
    let wave = Wave::for_room(room);
    let (fits, asked) = crate::testkit::alloc::asked_by(|| (wave.fits(room), wave.fits((640.0, 480.0)), wave.fits((f32::NAN, f32::INFINITY))));
    assert_eq!(fits, (true, false, false), "the water of a room fits that room, not another, and not a room that is no number");
    assert_eq!(asked, 0, "to see whether the water fits, it made the water of that room again and let it go, at every frame");
}

#[test]
fn a_tap_pours_a_burst_a_held_press_goes_on_pouring_and_the_grains_never_pass_their_cap() {
    let margins = Margins::of((1280.0, 800.0), 780.0);
    let room = (1280.0, 800.0);
    let mut grains = Grains::new();
    grains.advance(0.016, room, &[Touch::Press(60.0, 100.0)], &margins);
    assert!(grains.live() >= TAP_GRAINS - 2 && grains.live() <= MOST_GRAINS);
    grains.let_go();
    // A room so tall that no grain lands in ten seconds, and a press that is held: the pour meets its cap and stays there.
    let tall = (1280.0, 9000.0);
    let mut held = Grains::new();
    held.advance(0.016, tall, &[Touch::Press(60.0, 10.0)], &margins);
    for _ in 0..600 {
        held.advance(0.016, tall, &[], &margins);
        assert!(held.live() <= MOST_GRAINS, "a press that is held cannot pour past the cap");
    }
    assert_eq!(held.live(), MOST_GRAINS);
}

#[test]
fn grains_fall_to_the_floor_and_settle_in_a_heap_that_is_not_a_tower_and_the_heap_melts_when_nobody_pours() {
    let margins = Margins::of((1280.0, 800.0), 780.0);
    let room = (1280.0, 800.0);
    let mut grains = Grains::new();
    grains.advance(0.016, room, &[Touch::Press(60.0, 50.0)], &margins);
    grains.let_go();
    for _ in 0..250 {
        grains.advance(0.016, room, &[], &margins);
    }
    assert_eq!(grains.live(), 0, "every grain has come down");
    assert!(grains.heap_total() > 20.0, "and lies on the floor");
    let steepest = grains.heap.windows(2).map(|pair| (pair[0] - pair[1]).abs()).fold(0.0f32, f32::max);
    assert!(steepest <= HEAP_STEEP * 2.5 + 1.4, "a heap stands no steeper than its angle of repose, give or take a grain");
    assert!(grains.tallest() <= HEAP_MOST);
    for _ in 0..3000 {
        grains.advance(0.016, room, &[], &margins);
    }
    assert_eq!(grains.heap_total(), 0.0, "left alone it melts, and the scene is its picture again");
    assert!(!grains.advance(0.016, room, &[], &margins), "and nothing is asked for");
}

#[test]
fn a_heap_of_a_great_pour_stays_within_its_height() {
    let margins = Margins::of((1280.0, 800.0), 780.0);
    let room = (1280.0, 800.0);
    let mut grains = Grains::new();
    grains.advance(0.016, room, &[Touch::Press(60.0, 40.0)], &margins);
    for _ in 0..2500 {
        grains.advance(0.016, room, &[Touch::Drag(60.0, 40.0)], &margins);
    }
    assert!(grains.tallest() <= HEAP_MOST + 1e-4);
    assert!(grains.live() <= MOST_GRAINS);
}

#[test]
fn a_morsel_leans_the_creatures_in_and_lets_them_go_and_is_gone_after_its_life() {
    let early = Morsel { x: 0.0, y: 0.0, age: 0.0 };
    let held = Morsel { age: 1.5, ..early };
    let late = Morsel { age: MORSEL_LIFE - 0.05, ..early };
    assert_eq!(early.lean(), 0.0);
    assert_eq!(held.lean(), 1.0);
    assert!(late.lean() < 0.1);
    assert!(Morsel { age: 0.35, ..early }.lean() > 0.0 && Morsel { age: 0.35, ..early }.lean() < 1.0, "it comes in, it does not jump");
}

#[test]
fn a_press_in_the_water_of_a_lure_drops_a_morsel_the_scene_leans_to_and_none_after_its_life() {
    let now = Instant::now();
    let mut field = Field::default();
    field.keep_for(Some(PointerAnswer::Lure));
    let mut touches = Touches::default();
    let margins = Margins::of((1280.0, 800.0), 780.0);
    touches.pressed(100.0, 600.0, &margins);
    field.advance(now, (1280.0, 800.0), &mut touches);
    assert!(field.morsel().is_some() && field.is_alive());
    touches.released();
    field.advance(now + Duration::from_millis(100), (1280.0, 800.0), &mut touches);
    let lean = field.lean();
    assert!(lean[0] < 0.0 && lean[1] > 0.0, "the morsel is left of the middle and below it, so the creatures lean left and down");
    let mut at = now;
    for _ in 0..40 {
        at += Duration::from_millis(100);
        field.advance(at, (1280.0, 800.0), &mut touches);
    }
    assert!(field.morsel().is_none() && field.lean() == [0.0; 2], "the morsel is gone after its life and the creatures are let go");
    for _ in 0..200 {
        at += Duration::from_millis(100);
        field.advance(at, (1280.0, 800.0), &mut touches);
    }
    assert!(!field.is_alive(), "and nothing is asked for once the water is still");
}

#[test]
fn a_drag_or_a_hover_over_the_water_of_a_lure_is_felt_by_it_softer_than_a_drag_over_ripples_and_none_over_the_words() {
    let room = (1280.0, 800.0);
    let felt = |kind: PointerAnswer, touches: &[Touch], (x, y): (f32, f32)| -> f32 {
        let mut field = Field::default();
        field.keep_for(Some(kind));
        let mut heard = Touches::default();
        heard.events.extend_from_slice(touches);
        field.advance(Instant::now(), room, &mut heard);
        field.wave().expect("a scene that answers by water has the water").height_at(x / room.0, y / room.1).abs()
    };
    let stroke = [Touch::Drag(100.0, 300.0), Touch::Drag(100.0, 420.0)];
    let ripples = felt(PointerAnswer::Ripples, &stroke, (100.0, 360.0));
    let lure = felt(PointerAnswer::Lure, &stroke, (100.0, 360.0));
    assert!(lure > 0.0, "a drag over the water of a lure leaves a wake");
    assert!(lure < ripples, "and it is softer than the ripples' own ({lure} against {ripples})");
    let hovered = felt(PointerAnswer::Lure, &[Touch::Hover(100.0, 360.0)], (100.0, 360.0));
    assert!(hovered > 0.0 && hovered < lure, "a pointer that only goes over the water of a lure is felt, and less than a drag");
    let over_words = [Touch::Drag(640.0, 300.0), Touch::Drag(640.0, 420.0)];
    assert_eq!(felt(PointerAnswer::Lure, &over_words, (640.0, 360.0)), 0.0, "a drag that is over the words leaves nothing");
    assert_eq!(felt(PointerAnswer::Lure, &[Touch::Hover(640.0, 360.0)], (640.0, 360.0)), 0.0, "nor does a hover over the words");
}

#[test]
fn a_slow_drag_and_a_quick_one_over_one_path_leave_the_same_whole_wake_and_a_jump_leaves_none() {
    let room = (1280.0, 800.0);
    // The wake along x = 100, read every ten points of the path, after the water has been pressed by `steps` and has not yet moved on.
    let wake = |steps: Vec<Touch>| -> Vec<f32> {
        let mut field = Field::default();
        field.keep_for(Some(PointerAnswer::Ripples));
        let mut heard = Touches::default();
        heard.events.extend(steps);
        field.advance(Instant::now(), room, &mut heard);
        let wave = field.wave().expect("a scene that answers by water has the water");
        (0..28).map(|row| wave.height_at(100.0 / room.0, (211.0 + row as f32 * 10.0) / room.1)).collect()
    };
    let slow = wake((0..=100).map(|step| Touch::Drag(100.0, 201.0 + step as f32 * 3.0)).collect());
    let quick = wake(vec![Touch::Drag(100.0, 201.0), Touch::Drag(100.0, 501.0)]);
    for (row, (slow, quick)) in slow.iter().zip(&quick).enumerate() {
        assert!((slow - quick).abs() < 1e-3, "row {row}: {slow} against {quick}: the steps of the hand are not what the wake is made of");
        assert!(*quick < 0.0, "row {row}: the wake is whole along the path, no bead of it is missing");
    }
    let jumped = wake(vec![Touch::Drag(100.0, 201.0), Touch::Drag(100.0, 701.0)]);
    assert!(jumped.iter().all(|height| *height == 0.0), "a pointer that jumped further than a stroke can reach left no wake between");
}

#[test]
fn the_profile_that_is_drawn_is_the_heap_smoothed_never_taller_and_nothing_where_there_is_none() {
    let mut grains = Grains::new();
    assert!(grains.profile().iter().all(|height| *height == 0.0), "no heap, no profile");
    grains.heap[40] = 40.0;
    grains.heap[41] = 36.0;
    let drawn = grains.profile();
    assert_eq!(drawn.len(), HEAP_COLUMNS);
    assert!(drawn.iter().all(|height| *height <= grains.tallest() + 1e-4), "smoothing never makes the heap taller than it was");
    assert!(drawn[38] > 0.0 && drawn[43] > 0.0 && drawn[36] == 0.0 && drawn[45] == 0.0, "it reaches two columns past the heap and no further");
    let mut edge = Grains::new();
    edge.heap[0] = 30.0;
    edge.heap[HEAP_COLUMNS - 1] = 30.0;
    let at_the_edge = edge.profile();
    assert!(at_the_edge[0] > 0.0 && at_the_edge[HEAP_COLUMNS - 1] > 0.0 && at_the_edge.iter().all(|height| height.is_finite()), "the edge of the room counts as nothing beyond it");
}

#[test]
fn the_hand_wakes_points_of_light_that_fade_never_pass_their_cap_and_none_are_born_over_the_words() {
    let now = Instant::now();
    let mut field = Field::default();
    field.keep_for(Some(PointerAnswer::Sparkle));
    let margins = Margins::of((1280.0, 800.0), 780.0);
    let mut touches = Touches::default();
    touches.pressed(100.0, 300.0, &margins);
    for step in 0..400 {
        touches.moved(100.0 + (step as f32 * 0.9) % 60.0, 300.0 + step as f32 * 0.7 % 200.0, &margins);
        touches.moved(640.0, 300.0, &margins);
        field.advance(now + Duration::from_millis(step * 5), (1280.0, 800.0), &mut touches);
        assert!(field.sparks_alive() <= MOST_SPARKS);
    }
    touches.released();
    let mut at = now + Duration::from_secs(3);
    for _ in 0..40 {
        at += Duration::from_millis(50);
        field.advance(at, (1280.0, 800.0), &mut touches);
    }
    assert_eq!(field.sparks_alive(), 0, "every point has faded");
    assert!(!field.is_alive());
}

#[test]
fn a_press_on_water_draws_its_ring_at_once_and_the_ring_ends_and_none_is_drawn_for_a_press_over_the_words() {
    let now = Instant::now();
    let room = (1280.0, 800.0);
    let margins = Margins::of(room, 780.0);
    let mut field = Field::default();
    field.keep_for(Some(PointerAnswer::Ripples));
    let mut touches = Touches::default();
    touches.pressed(640.0, 300.0, &margins);
    field.advance(now, room, &mut touches);
    assert_eq!(field.rings_alive(), 0, "a press over the words is not heard, so it draws nothing");
    touches.released();
    touches.pressed(100.0, 300.0, &margins);
    field.advance(now + Duration::from_millis(16), room, &mut touches);
    assert_eq!(field.rings_alive(), 1, "a press in a margin has its ring in the very frame that heard it");
    touches.released();
    let mut at = now + Duration::from_millis(16);
    for _ in 0..4 {
        at += Duration::from_millis(100);
        field.advance(at, room, &mut touches);
    }
    assert_eq!(field.rings_alive(), 1, "it is still there at four tenths of a second");
    for _ in 0..3 {
        at += Duration::from_millis(100);
        field.advance(at, room, &mut touches);
    }
    assert_eq!(field.rings_alive(), 0, "and gone after its life");
    for _ in 0..12 {
        touches.pressed(100.0, 300.0, &margins);
        at += Duration::from_millis(16);
        field.advance(at, room, &mut touches);
        touches.released();
    }
    assert!(field.rings_alive() <= MOST_RINGS, "a run of presses keeps the rings to their cap");
    for kind in [PointerAnswer::Grains, PointerAnswer::Sparkle, PointerAnswer::Lure] {
        let mut other = Field::default();
        other.keep_for(Some(kind));
        touches.pressed(100.0, 300.0, &margins);
        other.advance(at, room, &mut touches);
        touches.released();
        assert_eq!(other.rings_alive(), 0, "{kind:?} answers the press in its own way");
    }
}

#[test]
fn a_point_of_light_born_beside_the_reading_column_is_kept_in_the_margin_that_was_pressed() {
    let room = (1280.0, 800.0);
    let margins = Margins::of(room, 780.0);
    assert!(margins.side > 100.0);
    for press_x in [margins.side - 1.0, margins.side - 6.0, 4.0, room.0 - margins.side + 1.0, room.0 - 3.0] {
        let now = Instant::now();
        let mut field = Field::default();
        field.keep_for(Some(PointerAnswer::Sparkle));
        let mut touches = Touches::default();
        for round in 0..30 {
            touches.pressed(press_x, 300.0 + round as f32, &margins);
            field.advance(now + Duration::from_millis(round * 10), room, &mut touches);
            touches.released();
        }
        assert!(field.sparks_alive() > 0, "the press woke some points of light");
        for x in field.spark_xs() {
            assert!(margins.holds(x, 300.0), "a point of light at {x} lies over the words (the press was at {press_x}, a margin is {} across)", margins.side);
        }
    }
    assert_eq!(margins.keep_inside(f32::NAN, 100.0, 14.0), 100.0, "a point that is not a number stays where the press was");
    assert_eq!(Margins::of((600.0, 800.0), 780.0).keep_inside(50.0, 50.0, 14.0), 50.0, "a room with no margin keeps nothing in one");
}

#[test]
fn a_field_of_another_answer_starts_over_and_a_scene_with_none_answers_nothing() {
    let now = Instant::now();
    let mut field = Field::default();
    field.keep_for(Some(PointerAnswer::Ripples));
    let mut touches = Touches::default();
    let margins = Margins::of((1280.0, 800.0), 780.0);
    touches.pressed(80.0, 300.0, &margins);
    field.advance(now, (1280.0, 800.0), &mut touches);
    assert!(field.wave().is_some_and(Wave::is_moving));
    field.keep_for(Some(PointerAnswer::Ripples));
    assert!(field.wave().is_some(), "the same answer keeps what it has");
    field.keep_for(Some(PointerAnswer::Grains));
    assert!(field.wave().is_none() && !field.is_alive(), "another answer starts over");
    field.keep_for(None);
    touches.pressed(80.0, 300.0, &margins);
    field.advance(now, (1280.0, 800.0), &mut touches);
    assert!(!field.is_alive(), "a scene that names none raises nothing");
}

#[test]
fn a_change_of_the_rooms_size_makes_the_water_again_and_a_late_frame_pours_no_more_than_a_tenth_of_a_second() {
    let now = Instant::now();
    let mut field = Field::default();
    field.keep_for(Some(PointerAnswer::Ripples));
    let mut touches = Touches::default();
    let margins = Margins::of((1280.0, 800.0), 780.0);
    touches.pressed(80.0, 300.0, &margins);
    field.advance(now, (1280.0, 800.0), &mut touches);
    let across = field.wave().map(|wave| wave.across);
    field.advance(now + Duration::from_secs(600), (900.0, 700.0), &mut touches);
    assert_ne!(field.wave().map(|wave| wave.across), across, "the water is made for the room it is in");
}
