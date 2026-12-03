//! The rows that a layer can reach (`reach_of`, b4916): a look reads one point for every cell of its picture, and a scene of many small parts used to ask every part about every cell. What is asked now is
//! only the parts that lie in the cell's row, and what comes of it is what asking all of them came to, to the bit.

use super::*;

/// A picture of one colour, `size` pixels square.
fn flat(colour: [u8; 4], size: usize) -> Vec<u8> {
    (0..size * size).flat_map(|_| colour).collect()
}

/// The same number every time for the same step: a few hundred layers that do not lie on a grid.
fn next(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 8) as f32 / (1u32 << 24) as f32
}

fn made_over<'a>(sources: &'a [Source<'a>], card: Rect, width: usize, height: usize) -> Made<'a> {
    let scale = (width as f32 / card.w, height as f32 / card.h);
    Made {
        sources,
        room: Room { size: (card.w, card.h), column: 400.0 },
        card,
        scale,
        share: 1.0,
        ink: Ink::Light,
        mean: 0.5,
        tick: 0,
        veil: Veil::NONE,
        reach: reach_of(sources, card, scale.1, height),
    }
}

#[test]
fn the_rows_say_which_layers_can_reach_them_and_keep_the_layers_in_order_from_the_back() {
    let picture = flat([10, 20, 30, 255], 2);
    let sources = [
        Source { at: Rect::new(0.0, 0.0, 100.0, 100.0), bgra: &picture, size: (2, 2), opacity: 1.0 },
        Source { at: Rect::new(0.0, 40.0, 10.0, 10.0), bgra: &picture, size: (2, 2), opacity: 1.0 },
        Source { at: Rect::new(0.0, 0.0, 10.0, 10.0), bgra: &picture, size: (2, 2), opacity: 0.0 },
        Source { at: Rect::new(0.0, 0.0, 0.0, 10.0), bgra: &picture, size: (2, 2), opacity: 1.0 },
        Source { at: Rect::new(0.0, 0.0, 10.0, 10.0), bgra: &[], size: (0, 0), opacity: 1.0 },
    ];
    let reach = reach_of(&sources, Rect::new(0.0, 0.0, 100.0, 100.0), 1.0, 100);
    assert_eq!(reach.len(), 100);
    assert_eq!(reach[0], vec![0], "the first row is reached by the ground only");
    assert_eq!(reach[45], vec![0, 1], "a row that a part lies in is reached by the ground and then the part");
    assert_eq!(reach[99], vec![0]);
    assert!(reach.iter().all(|row| !row.contains(&2) && !row.contains(&3) && !row.contains(&4)), "a layer that shows nothing, has no width or has no pixels is reached by no row");
    assert!(reach_of(&sources, Rect::new(0.0, 0.0, 100.0, 100.0), 1.0, 0).is_empty(), "no rows, no lists");
}

#[test]
fn asking_the_layers_of_a_row_gives_what_asking_every_layer_gives_to_the_bit() {
    // Layers of every size, place and opacity, some of them hanging over the edge of the card or lying clear of it, with pictures whose alpha is anything.
    let mut state = 7u32;
    let pictures: Vec<Vec<u8>> = (0..9).map(|n| (0..16).flat_map(|k| [(n * 29 + k * 7) as u8, (n * 13 + k * 31) as u8, (n * 53 + k * 3) as u8, (k * 17 + n * 40) as u8]).collect()).collect();
    let card = Rect::new(13.5, 7.25, 640.0, 480.0);
    let mut sources = Vec::new();
    for n in 0..120 {
        let (x, y) = (card.x - 40.0 + next(&mut state) * 700.0, card.y - 40.0 + next(&mut state) * 540.0);
        let (w, h) = (1.0 + next(&mut state) * 120.0 * if n % 7 == 0 { 6.0 } else { 1.0 }, 0.5 + next(&mut state) * 90.0);
        let opacity = if n % 11 == 0 { 0.0 } else { 0.2 + next(&mut state) * 0.9 };
        sources.push(Source { at: Rect::new(x, y, w, h), bgra: &pictures[n % pictures.len()], size: (4, 4), opacity });
    }
    for (width, height) in [(320usize, 240usize), (200, 151), (640, 480)] {
        let made = made_over(&sources, card, width, height);
        let mut asked = 0;
        // Every point a look may ask, and the points on and about the edge of every layer.
        let mut points: Vec<(f32, f32)> = Vec::new();
        for row in 0..height {
            for column in (0..width).step_by(3) {
                points.push((column as f32 + 0.5, row as f32 + 0.5));
            }
        }
        for source in &sources {
            for dx in [-1e-3f32, 0.0, 1e-3, 0.5, source.at.w - 1e-3, source.at.w, source.at.w + 1e-3] {
                for dy in [-1e-3f32, 0.0, 1e-3, 0.5, source.at.h - 1e-3, source.at.h, source.at.h + 1e-3] {
                    points.push(((source.at.x + dx - card.x) * made.scale.0, (source.at.y + dy - card.y) * made.scale.1));
                }
            }
        }
        // And rows that the picture has not: above it, below it and not a number.
        points.extend([(10.0, -3.5), (10.0, height as f32 + 2.5), (10.0, f32::NAN), (-4.0, 10.5), (width as f32 + 7.0, 10.5)]);
        for (px, py) in points {
            let (x, y) = (card.x + px / made.scale.0, card.y + py / made.scale.1);
            let (by_rows, by_all) = (made.composed_at(x, y, py), composed(&sources, x, y));
            assert_eq!(by_rows.map(f32::to_bits), by_all.map(f32::to_bits), "{width}x{height}, the point {px} {py} (the room's {x} {y}): {by_rows:?} against {by_all:?}");
            asked += 1;
        }
        assert!(asked > 1000);
    }
}

#[test]
fn a_scene_of_many_small_parts_asks_each_part_about_the_few_cells_it_lies_in_and_not_about_all_of_them() {
    // A ground that is the whole card and sixty parts of forty points each on a grid with room between them: the part of a turtle's limbs or a tree's leaves.
    let (ground, part) = (flat([90, 120, 200, 255], 4), flat([240, 200, 50, 255], 4));
    let card = Rect::new(0.0, 0.0, 800.0, 600.0);
    let mut sources = vec![Source { at: card, bgra: &ground, size: (4, 4), opacity: 1.0 }];
    for row in 0..6 {
        for column in 0..10 {
            sources.push(Source { at: Rect::new(30.0 + column as f32 * 80.0, 20.0 + row as f32 * 100.0, 40.0, 40.0), bgra: &part, size: (4, 4), opacity: 1.0 });
        }
    }
    let room = Room { size: (800.0, 600.0), column: 400.0 };
    let look = Look { effect: Effect::Dither, strength: Strength::Medium, density: Density::Medium };
    let before = visits::so_far();
    let picture = overlay(look, room, card, &sources, 0, Veil::NONE).expect("a picture");
    let asked = visits::so_far() - before;
    // The picture is 400 by 300 pixels and a dither reads a cell of two by two of them: 200 by 150 points, and the mean of the scene's lightness is taken at 96 more.
    let (cells, layers) = (200u64 * 150, sources.len() as u64);
    assert!(picture.bgra.len() == 400 * 300 * 4);
    assert!(asked >= cells, "every cell asks the ground at the least: {asked}");
    assert!(asked * 4 < cells * layers, "the parts are asked about the cells of their own rows only: {asked} against {} for asking every layer about every cell", cells * layers);
}
