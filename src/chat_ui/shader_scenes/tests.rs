//! A program that runs as the window holds it: its clock says when a frame is due, the hand is told of the pointer, and what comes out is a picture of the size asked for.

use super::*;

mod on_the_card {
    use super::*;
    use std::time::Duration;

    /// A program started, or none on a Mac that has no graphics card to run it on.
    fn started(name: &str, began: Instant) -> Option<Live> {
        match Live::start(program(name).expect("the app carries it"), began) {
            Ok(live) => Some(live),
            Err(why) if why.contains("no graphics card") => None,
            Err(why) => panic!("{name}: {why}"),
        }
    }

    fn at(began: Instant, millis: u64, points: (f32, f32), contacts: &[Contact]) -> Step<'_> {
        Step { now: began + Duration::from_millis(millis), points, density: 1.0, dark: false, contacts, still: None, params: [0.0; 16], pace: 1.0, work: Work::default(), sync: true }
    }

    fn size_of(image: &RenderImage) -> (usize, usize) {
        let size = image.size(0);
        (usize::from(size.width), usize::from(size.height))
    }

    #[test]
    fn the_first_frame_is_due_at_once_and_is_a_picture_of_the_size_asked_for() {
        let began = Instant::now();
        let Some(mut live) = started("semicolony", began) else { return };
        let image = live.step(&at(began, 0, (320.0, 200.0), &[])).expect("the frame is made").expect("the first frame is due at once");
        assert_eq!(size_of(&image), (320, 200));
    }

    #[test]
    fn a_frame_is_made_when_one_is_due_and_not_before() {
        let began = Instant::now();
        let Some(mut live) = started("semicolony", began) else { return };
        assert!(live.step(&at(began, 0, (320.0, 200.0), &[])).unwrap().is_some(), "the first frame");
        assert!(live.step(&at(began, 5, (320.0, 200.0), &[])).unwrap().is_none(), "5 ms later none is due");
        assert!(live.wait(began + Duration::from_millis(5)) > 0.0, "the wait for the next one is what is left of the period");
        assert!(live.step(&at(began, 40, (320.0, 200.0), &[])).unwrap().is_some(), "a period later one is");
    }

    #[test]
    fn a_scene_is_asked_for_no_more_than_the_most_frames_a_second_whatever_its_table_says() {
        let began = Instant::now();
        let Some(mut live) = started("semicolony", began) else { return };
        assert!(live.table.fps > MOST_FPS, "the table of this program asks for more than the window gives");
        live.step(&at(began, 0, (320.0, 200.0), &[])).unwrap();
        assert!(live.wait(began + Duration::from_millis(1)) > 1.0 / 60.0, "the wait is that of {MOST_FPS} frames a second, not of the table's");
    }

    #[test]
    fn a_window_that_changes_its_size_is_given_a_picture_of_the_new_size() {
        let began = Instant::now();
        let Some(mut live) = started("field-lines", began) else { return };
        assert_eq!(size_of(&live.step(&at(began, 0, (320.0, 200.0), &[])).unwrap().unwrap()), (320, 200));
        assert_eq!(size_of(&live.step(&at(began, 100, (400.0, 250.0), &[])).unwrap().unwrap()), (400, 250));
    }

    #[test]
    fn a_picture_that_has_more_pixels_than_the_program_asks_for_is_drawn_smaller_and_keeps_its_shape() {
        let began = Instant::now();
        let Some(mut live) = started("field-lines", began) else { return };
        let mut step = at(began, 0, (3000.0, 2000.0), &[]);
        step.density = 2.0;
        let (across, down) = size_of(&live.step(&step).unwrap().unwrap());
        assert!(across * down <= live.table.max_pixels as usize + 8_000, "{across} x {down}");
        assert!(((across as f32 / down as f32) - 1.5).abs() < 0.01, "the shape of the window");
    }

    #[test]
    fn the_pointer_changes_what_a_program_that_answers_it_draws() {
        let began = Instant::now();
        let (Some(mut quiet), Some(mut touched)) = (started("semicolony", began), started("semicolony", began)) else { return };
        let hand = [Contact { id: 0, at: [160.0, 100.0], down: false, over: 0.0 }];
        let (mut last_quiet, mut last_touched) = (None, None);
        for frame in 0..24u64 {
            last_quiet = quiet.step(&at(began, frame * 34, (320.0, 200.0), &[])).unwrap().or(last_quiet);
            last_touched = touched.step(&at(began, frame * 34, (320.0, 200.0), &hand)).unwrap().or(last_touched);
        }
        let (quiet, touched) = (last_quiet.expect("a frame"), last_touched.expect("a frame"));
        assert!(quiet.as_bytes(0) != touched.as_bytes(0), "a loupe that has opened under the pointer is in the picture");
    }

    #[test]
    fn a_pointer_that_left_is_kept_for_a_while_so_its_mark_can_fade_and_then_let_go() {
        let began = Instant::now();
        let Some(mut live) = started("field-lines", began) else { return };
        let seen = |live: &Live| live.hand.slots(0.0).0;
        live.step(&at(began, 0, (320.0, 200.0), &[Contact { id: 0, at: [10.0, 10.0], down: false, over: 0.0 }])).unwrap();
        assert_eq!(seen(&live), 1, "the pointer is there");
        for frame in 1..=3u64 {
            live.step(&at(began, frame * 34, (320.0, 200.0), &[])).unwrap();
        }
        assert_eq!(seen(&live), 1, "it left a tenth of a second ago and its mark is fading");
        for frame in 4..=40u64 {
            live.step(&at(began, frame * 34, (320.0, 200.0), &[])).unwrap();
        }
        assert_eq!(seen(&live), 0, "more than a second on, it is gone from the table");
    }
}
