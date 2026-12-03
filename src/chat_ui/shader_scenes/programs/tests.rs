//! The programs the app carries: each has a table that reads, and on a Mac with a graphics card each compiles, runs and draws a frame that is not empty.

use super::*;

#[test]
fn every_program_has_a_plain_name_a_table_that_reads_and_a_picture_pass_last() {
    let mut seen: Vec<&str> = Vec::new();
    for program in PROGRAMS {
        assert!(program.name.chars().all(|letter| letter.is_ascii_lowercase() || letter == '-'), "{}: a name is lower case and hyphens, as a scene's own id is", program.name);
        assert!(!seen.contains(&program.name), "{} is carried twice", program.name);
        seen.push(program.name);
        let table = program.table().unwrap_or_else(|why| panic!("{why}"));
        for pass in &table.passes {
            assert!(program.source().contains(&format!("fragment float4 {}(", pass.fragment)), "{}: the pass `{}` is not in its text", program.name, pass.fragment);
        }
    }
}

#[test]
fn a_scene_finds_its_program_by_name_and_a_name_that_is_not_carried_finds_none() {
    for name in ["field-lines", "semicolony", "duck-pond", "falling-sand", "garden-beetles", "sea-sparkle", "ripple-tank", "star-chart", "koi-pond"] {
        assert!(program(name).is_some(), "{name}");
    }
    assert!(program("no-such-scene").is_none());
    assert!(program("").is_none());
}

#[cfg(target_os = "macos")]
mod on_the_card {
    use super::super::super::clock::Clock;
    use super::super::super::frame::{Moment, pack};
    use super::super::super::hand::Hand;
    use super::super::super::runner::Runner;
    use super::*;

    /// A program run for a few frames on a window of 480 by 300 points, its last picture as pixels; none on a Mac that has no card to run it on.
    fn drawn(program: &Program, dark: bool, seconds: f32) -> Option<Vec<u8>> {
        let table = program.table().expect("the table reads");
        let mut runner = match Runner::new(&table, &program.source()) {
            Ok(runner) => runner,
            Err(why) if why.contains("no graphics card") => return None,
            Err(why) => panic!("{}: {why}", program.name),
        };
        runner.fit((480.0, 300.0), (480, 300)).expect("the textures");
        let mut clock = Clock::new(table.fps);
        let hand = Hand::default();
        let mut last = None;
        let mut now = 0.0f64;
        while now <= f64::from(seconds) {
            let tick = clock.tick(now).expect("a frame is due at every period");
            let (count, slots) = hand.slots(tick.time);
            let moment = Moment { points: (480.0, 300.0), px: 1.0, tick, dark, count, slots: &slots, params: &[0.0; 16], still: (1.0, 1.0) };
            runner.submit(&pack(&moment));
            last = runner.collect(true).map(|frame| frame.unwrap_or_else(|why| panic!("{}: {why}", program.name)));
            now += f64::from(1.0 / table.fps);
        }
        last
    }

    #[test]
    fn every_program_compiles_and_draws_a_picture_that_is_not_one_colour_in_the_light_and_in_the_dark() {
        for program in PROGRAMS {
            for dark in [false, true] {
                let Some(pixels) = drawn(program, dark, 0.5) else { return };
                assert_eq!(pixels.len(), 480 * 300 * 4, "{}: a picture of the window's size", program.name);
                let first = &pixels[..4];
                assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel != first), "{} ({}): the picture is one colour", program.name, if dark { "dark" } else { "light" });
                assert!(pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255), "{}: every pixel is whole", program.name);
            }
        }
    }

    #[test]
    fn the_textures_are_made_again_only_where_the_size_changed() {
        let program = program("semicolony").expect("the app carries it");
        let table = program.table().expect("the table reads");
        let mut runner = match Runner::new(&table, &program.source()) {
            Ok(runner) => runner,
            Err(why) if why.contains("no graphics card") => return,
            Err(why) => panic!("{why}"),
        };
        assert!(runner.fit((480.0, 300.0), (480, 300)).expect("the textures"), "the first fit makes them");
        assert!(!runner.fit((480.0, 300.0), (480, 300)).expect("the textures"), "the same size keeps what was made");
        assert!(runner.fit((600.0, 300.0), (600, 300)).expect("the textures"), "a new size makes them again, empty");
    }

    #[test]
    fn a_program_draws_the_same_picture_for_the_same_moments() {
        for program in PROGRAMS {
            let (Some(one), Some(two)) = (drawn(program, false, 0.5), drawn(program, false, 0.5)) else { return };
            assert!(one == two, "{}: two runs of the same moments differ", program.name);
        }
    }
}
