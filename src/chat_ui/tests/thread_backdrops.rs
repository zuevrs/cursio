//! The backgrounds of an empty Thread besides the field of glyphs (`chat_ui::backdrops`, b2636): the list that the row of Settings is made from and the words of the file, what each plan is in
//! every scheme (the words of the Thread read over it, it can be seen, the clock moves only what it should, nothing in it is a colour that the look does not have), and the pictures that show them.

use crate::chat_ui::backdrops::{self, Draw, LIST, OVERLAP, Piece, Plan, Scene};
use crate::chat_ui::glyph_field::paint::luma;
use crate::chat_ui::glyph_field::surface::spread;
use crate::config::ThreadBackground;
use crate::theme::{Appearance, FAINT_LEAST, Theme, contrast, over, schemes};
use gpui_kit::Hsla;

/// How a background that is drawn in pieces makes its plan.
type PlanOf = fn(&Scene) -> Plan;

/// The plans that the list draws, with their words.
fn plans() -> Vec<(&'static str, PlanOf)> {
    LIST.iter().filter_map(|entry| if let Draw::Pieces { plan, .. } = &entry.draw { Some((&*entry.key, *plan)) } else { None }).collect()
}

fn plan_of(key: &str) -> PlanOf {
    plans().into_iter().find(|(known, _)| *known == key).map(|(_, plan)| plan).unwrap_or_else(|| panic!("the list has {key}"))
}

fn themes() -> Vec<(String, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))).collect()
}

fn the_house() -> [(&'static str, Theme); 2] {
    [("Cursio Dark", Theme::new(Appearance::Dark)), ("Cursio Light", Theme::new(Appearance::Light))]
}

fn scene(theme: Theme, size: (f32, f32), seconds: f32) -> Scene {
    Scene { theme, size, seconds, awake: 1.0, fade: 1.0, pointer: None }
}

/// What the words of the Thread are read on: the pane.
fn ground_of(theme: &Theme) -> Hsla {
    crate::chat_ui::pane(*theme)
}

/// What the words may stand on, over the whole of a room: the picture over the pane at a lattice of places that holds its edges and its middle, and, for the dots, which are small and lie one by
/// one, over each dot's own middle.
fn composites(key: &str, drawn: &Plan, ground: Hsla) -> Vec<Hsla> {
    if key == "dots" {
        return drawn.pieces.iter().filter_map(|piece| if let Piece::Dot { ink, .. } = piece { Some(over(*ink, ground)) } else { None }).collect();
    }
    let steps = 16;
    (0..=steps)
        .flat_map(|row| (0..=steps).map(move |col| (drawn.size.0 * col as f32 / steps as f32, drawn.size.1 * row as f32 / steps as f32)))
        .map(|(x, y)| drawn.over(ground, x, y))
        .collect()
}

/// What a word reads over `under` (a solid colour): the word is laid on it first when it lets some through, as the quiet words do.
fn reads(word: Hsla, under: Hsla) -> f32 {
    contrast(over(word, under), under)
}

const SIZES: [(f32, f32); 4] = [(300.0, 500.0), (640.0, 600.0), (1440.0, 900.0), (2200.0, 1200.0)];
const TIMES: [f32; 7] = [0.0, 13.7, 41.0, 77.7, 100.0, 183.3, 1000.0];

#[test]
fn the_list_has_an_entry_for_each_word_of_the_setting_and_the_words_are_the_files() {
    assert_eq!(LIST.len(), 5, "the field, the plain ground and three more");
    let words = ["glyphs", "off", "aurora", "dots", "dusk"];
    assert_eq!(LIST.iter().map(|entry| &*entry.key).collect::<Vec<_>>(), words, "the order of the row");
    for entry in &LIST {
        // MENDED to the new fact (b2695): the key of an entry is an owned-or-borrowed string, and the setting that picks it is read from the key.
        assert_eq!(entry.setting().word(), entry.key, "the key of an entry is the word that the file has for its setting");
        assert_eq!(backdrops::of(entry.setting()).key, entry.key, "and the entry is found by its setting");
        let read = crate::config::Config::parse(&format!("thread_background = \"{}\"", entry.key)).expect("the file's word is read");
        assert_eq!(read.thread_background, entry.setting(), "{}: the word is read as the entry's setting", entry.key);
        let label = entry.label();
        assert!(!label.is_empty() && label.chars().count() <= 12, "{}: a name that stands in a chip: {label:?}", entry.key);
    }
    let mut names: Vec<String> = LIST.iter().map(|entry| entry.label().to_string()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), LIST.len(), "no two entries have one name");
    assert!(matches!(LIST[0].draw, Draw::Field) && LIST[0].setting() == ThreadBackground::default(), "the first is the field, which a file that says nothing gets");
    assert!(matches!(LIST[1].draw, Draw::Nothing), "the second draws nothing");
    assert_eq!(plans().iter().map(|(key, _)| *key).collect::<Vec<_>>(), ["aurora", "dots", "dusk"], "three draw here");
    assert_eq!(LIST.iter().filter(|entry| matches!(entry.draw, Draw::Pieces { follows: true, .. })).map(|entry| &*entry.key).collect::<Vec<_>>(), ["dots"], "only the dots follow the pointer");
    assert!(crate::config::Config::parse("thread_background = \"plasma\"").is_err(), "a word that is not one is refused by the strict reader");
    assert_eq!(backdrops::all().len(), LIST.len(), "with no plugin that gives a scene the list is the five");
}

#[test]
fn the_words_of_the_thread_read_over_every_picture_in_every_scheme_at_every_place_size_and_time() {
    let mut met = 0usize;
    for (name, theme) in &themes() {
        let ground = ground_of(theme);
        for (key, plan) in plans() {
            for size in SIZES {
                let times: &[f32] = if key == "aurora" { &TIMES } else { &TIMES[..1] };
                for &seconds in times {
                    for under in composites(key, &plan(&scene(*theme, size, seconds)), ground) {
                        for (what, word) in [("text", theme.text), ("dim", theme.text_dim), ("faint", theme.text_faint)] {
                            let (now, bare) = (reads(word, under), reads(word, ground));
                            met += 1;
                            assert!(now + 0.011 >= bare.min(FAINT_LEAST), "{name}: the {what} words read {now:.2} over {key} of {size:?} at {seconds} s, least {:.2}", bare.min(FAINT_LEAST));
                        }
                    }
                }
            }
        }
    }
    assert!(met > 100_000, "the table met only {met} places");
}

#[test]
fn each_picture_can_be_seen_in_the_two_looks_of_the_house_and_none_is_loud_in_any_scheme() {
    for (name, theme) in the_house() {
        let ground = ground_of(&theme);
        for (key, plan) in plans() {
            let step = composites(key, &plan(&scene(theme, (1440.0, 900.0), 41.0)), ground).iter().map(|under| (luma(*under) - luma(ground)).abs()).fold(0.0f32, f32::max);
            assert!(step >= 3.0, "{name}: {key} is {step:.2} levels over the pane at its strongest place, which cannot be seen");
        }
    }
    for (name, theme) in &themes() {
        let ground = ground_of(theme);
        for (key, plan) in plans() {
            let step = composites(key, &plan(&scene(*theme, (1440.0, 900.0), 41.0)), ground).iter().map(|under| (luma(*under) - luma(ground)).abs()).fold(0.0f32, f32::max);
            assert!(step <= 40.0, "{name}: {key} is {step:.2} levels over the pane: not quiet");
        }
    }
    // A scheme whose faint words only just read leaves a picture little to be loud with: Dusk gives way to them (`backdrops::bearable`), where in the looks of the house it need not.
    let dusk = plan_of("dusk");
    for (name, theme) in the_house() {
        let ground = ground_of(&theme);
        let faint = (1..=200)
            .map(|n| Hsla { a: 1.0, l: ground.l + (theme.text.l - ground.l) * n as f32 / 200.0, ..theme.text })
            .find(|word| reads(*word, ground) >= FAINT_LEAST + 0.02)
            .expect("a tone that only just reads");
        let mut tight = theme;
        tight.text_faint = faint;
        let (own, held) = (composites("dusk", &dusk(&scene(theme, (1440.0, 900.0), 41.0)), ground), composites("dusk", &dusk(&scene(tight, (1440.0, 900.0), 41.0)), ground));
        let strongest = |places: &[Hsla]| places.iter().map(|under| (luma(*under) - luma(ground)).abs()).fold(0.0f32, f32::max);
        assert!(
            strongest(&held) < strongest(&own) - 1.0,
            "{name}: Dusk is {:.2} levels over the pane for faint words that only just read, and {:.2} for the look's own",
            strongest(&held),
            strongest(&own)
        );
        for under in &held {
            assert!(reads(faint, *under) + 0.05 >= FAINT_LEAST, "{name}: the faint words read {:.2} over Dusk", reads(faint, *under));
        }
    }
}

#[test]
fn nothing_in_a_picture_is_a_colour_that_the_look_does_not_have() {
    for (name, theme) in &themes() {
        let own: Vec<Hsla> = std::iter::once(theme.text).chain(theme.project).map(|ink| Hsla { a: 1.0, ..ink }).collect();
        for (key, plan) in plans() {
            let drawn = plan(&Scene { pointer: Some((500.0, 300.0)), ..scene(*theme, (1440.0, 900.0), 12.0) });
            assert!(!drawn.pieces.is_empty(), "{name}: {key} has pieces");
            for piece in &drawn.pieces {
                let ink = match piece {
                    Piece::Ramp { ink, .. } | Piece::Light { ink, .. } | Piece::Dot { ink, .. } => *ink,
                };
                assert!(own.contains(&Hsla { a: 1.0, ..ink }), "{name}: {key} draws in a colour that is neither the text's nor a Project's: {ink:?}");
            }
        }
    }
}

/// The middles of the lights of a plan.
fn centres(plan: &Plan) -> Vec<(f32, f32)> {
    plan.pieces.iter().filter_map(|piece| if let Piece::Light { core, .. } = piece { Some((core.x + core.w / 2.0, core.y + core.h / 2.0)) } else { None }).collect()
}

#[test]
fn aurora_drifts_very_slowly_and_dusk_does_not_move_at_all() {
    let (aurora, dusk) = (plan_of("aurora"), plan_of("dusk"));
    for (name, theme) in the_house() {
        for size in [(640.0, 600.0), (1440.0, 900.0), (2200.0, 1200.0)] {
            let origin = centres(&aurora(&scene(theme, size, 0.0)));
            assert_eq!(origin.len(), 3, "{name}: three lights");
            let mut gone = 0.0f32;
            for tick in (0..2160u32).step_by(7) {
                let (now, next) = (tick as f32 / 12.0, (tick + 1) as f32 / 12.0);
                let (from, to) = (centres(&aurora(&scene(theme, size, now))), centres(&aurora(&scene(theme, size, next))));
                for ((from, to), start) in from.iter().zip(&to).zip(&origin) {
                    let step = (to.0 - from.0).hypot(to.1 - from.1);
                    assert!(step <= 1.6, "{name} {size:?}: a light moved {step:.2} points between two ticks at {now} s");
                    gone = gone.max((from.0 - start.0).hypot(from.1 - start.1));
                }
            }
            assert!(gone > 20.0, "{name} {size:?}: in three minutes the lights have gone somewhere ({gone:.1} points)");
        }
        let (still, moved) = (dusk(&scene(theme, (1440.0, 900.0), 0.0)), dusk(&Scene { awake: 0.3, pointer: Some((10.0, 10.0)), ..scene(theme, (1440.0, 900.0), 500.0) }));
        assert_eq!(still, moved, "{name}: Dusk has no clock, no light and no pointer");
    }
}

#[test]
fn where_one_light_of_aurora_is_at_its_peak_each_other_has_the_share_that_the_words_were_fitted_to_or_less() {
    // `OVERLAP` is what the budget of the words assumes (`backdrops::bearable`): the table holds it over the whole of the way of the lights, at the sizes of a pane.
    let aurora = plan_of("aurora");
    let mut worst = 0.0f32;
    for (name, theme) in the_house() {
        for size in [(300.0, 500.0), (640.0, 600.0), (1440.0, 900.0), (2200.0, 1200.0)] {
            for tick in (0..30_000u32).step_by(53) {
                let drawn = aurora(&scene(theme, size, tick as f32 / 12.0));
                let lights: Vec<_> = drawn.pieces.iter().filter_map(|piece| if let Piece::Light { core, ink, blur, peak } = piece { Some((*core, *ink, *blur, *peak)) } else { None }).collect();
                for (at, (core, ..)) in lights.iter().enumerate() {
                    let (x, y) = (core.x + core.w / 2.0, core.y + core.h / 2.0);
                    for (other, (core_2, ink_2, blur_2, peak_2)) in lights.iter().enumerate().filter(|(other, _)| *other != at) {
                        let (middle_x, middle_y) = (core_2.x + core_2.w / 2.0, core_2.y + core_2.h / 2.0);
                        let there = ink_2.a * spread(x - middle_x, core_2.w / 2.0, *blur_2) * spread(y - middle_y, core_2.h / 2.0, *blur_2);
                        worst = worst.max(there / peak_2);
                        assert!(there <= OVERLAP * peak_2 + 1e-5, "{name} {size:?}: light {other} has {:.0} per cent of its peak at the middle of light {at} at tick {tick}", 100.0 * there / peak_2);
                    }
                }
            }
        }
    }
    assert!(worst > 0.0, "the lights were looked at");
}

#[test]
fn the_dots_are_a_lattice_that_the_pointer_brightens_within_its_reach_and_that_the_light_of_the_person_gives() {
    let dots = plan_of("dots");
    let dots_of = |plan: &Plan| -> Vec<((f32, f32), f32, f32)> {
        plan.pieces.iter().filter_map(|piece| if let Piece::Dot { at, radius, ink } = piece { Some((*at, *radius, ink.a)) } else { None }).collect()
    };
    for (name, theme) in the_house() {
        let size = (1440.0, 900.0);
        let rest = dots(&scene(theme, size, 0.0));
        let rested = dots_of(&rest);
        assert_eq!(rested.len(), 55 * 34, "{name}: a dot each 26 points over 1,440 by 900");
        assert!(rested.iter().all(|((x, y), ..)| *x > 0.0 && *x < size.0 && *y > 0.0 && *y < size.1), "{name}: every dot is in the room");
        let (first, last) = (rested[0].0, rested[rested.len() - 1].0);
        assert!(((first.0 + last.0) - size.0).abs() < 0.01 && ((first.1 + last.1) - size.1).abs() < 0.01, "{name}: the lattice is centred: {first:?} {last:?}");
        // The middle, where the words stand, is quieter than the rim.
        let apart = |dot: &((f32, f32), f32, f32), to: (f32, f32)| (dot.0.0 - to.0).hypot(dot.0.1 - to.1);
        let corner = rested[0].2;
        let middle = rested.iter().min_by(|a, b| apart(a, (720.0, 450.0)).total_cmp(&apart(b, (720.0, 450.0)))).expect("dots").2;
        assert!(middle <= corner * 0.6, "{name}: the middle {middle:.4} is not quieter than the rim {corner:.4}");
        // The pointer brightens and grows the dots near it, and none beyond the reach.
        let pointer = (700.0, 300.0);
        let near = dots(&Scene { pointer: Some(pointer), ..scene(theme, size, 0.0) });
        let with = dots_of(&near);
        let mut strongest = 0.0f32;
        for (index, (dot, was)) in with.iter().zip(&rested).enumerate() {
            let away = apart(dot, pointer);
            if away >= 150.0 {
                assert_eq!((dot.1, dot.2), (was.1, was.2), "{name}: dot {index} at {away:.0} points is out of the reach and is as it was");
            } else {
                assert!(dot.2 >= was.2 && dot.1 >= was.1, "{name}: a dot near the pointer is never less");
                strongest = strongest.max(dot.2);
            }
        }
        let nearest = with.iter().min_by(|a, b| apart(a, pointer).total_cmp(&apart(b, pointer))).expect("dots");
        assert!(nearest.2 > 2.0 * corner && nearest.1 > 1.6, "{name}: the dot at the pointer is {:.4} of alpha and {:.2} of radius against the rim's {corner:.4}", nearest.2, nearest.1);
        assert!(strongest <= 0.24 + 1e-6, "{name}: the strongest dot has {strongest:.3}");
        // A person who is not awake has no highlight; one who is awake from a third of the light on has it whole.
        assert_eq!(dots(&Scene { pointer: Some(pointer), awake: 0.0, ..scene(theme, size, 0.0) }), rest, "{name}: no light, no highlight");
        assert_eq!(dots(&Scene { pointer: Some(pointer), awake: 0.34, ..scene(theme, size, 0.0) }), near, "{name}: a third of the light is the whole highlight");
        // The text and the dim words keep what the lit dot allows over it, as the lit glyph of the field does.
        let ground = ground_of(&theme);
        for dot in &with {
            let under = over(Hsla { a: dot.2, ..theme.text }, ground);
            for word in [theme.text, theme.text_dim] {
                assert!(reads(word, under) + 0.01 >= 3.0_f32.min(reads(word, ground)), "{name}: a word reads {:.2} over a dot of {:.3}", reads(word, under), dot.2);
            }
        }
    }
}

#[test]
fn a_picture_comes_and_goes_whole_by_its_fade() {
    let strength = |plan: &Plan| -> Vec<f32> {
        plan.pieces
            .iter()
            .map(|piece| match piece {
                Piece::Ramp { top, foot, .. } => top + foot,
                Piece::Light { peak, .. } => *peak,
                Piece::Dot { ink, .. } => ink.a,
            })
            .collect()
    };
    for (name, theme) in the_house() {
        for (key, plan) in plans() {
            let size = (1000.0, 700.0);
            let (whole, half, gone) = (strength(&plan(&scene(theme, size, 5.0))), strength(&plan(&Scene { fade: 0.5, ..scene(theme, size, 5.0) })), strength(&plan(&Scene { fade: 0.0, ..scene(theme, size, 5.0) })));
            assert!(!whole.is_empty() && whole.len() == half.len() && whole.len() == gone.len(), "{name}: {key}: the same pieces at every fade");
            for ((whole, half), gone) in whole.iter().zip(&half).zip(&gone) {
                assert!((whole * 0.5 - half).abs() < 1e-6, "{name}: {key}: half of the fade is half of the strength ({whole} {half})");
                assert_eq!(*gone, 0.0, "{name}: {key}: no fade is no ink");
            }
        }
    }
}

/// The pictures that show each background in the two looks of the house at one crop, 960 by 640 points, with bars in the colours of the text, the dim words and the faint words where
/// the greeting, its line, the card of the composer and the hint at the foot stand. Written only where `CURSIO_BACKDROP_PICS` names a folder; the pixels are the plan's, which the window paints with the
/// same arithmetic, so they show the colours and the softness and not the window's own antialiasing.
#[cfg(feature = "offscreen")]
#[test]
fn the_pictures_of_the_backgrounds_are_written_where_a_folder_is_named() {
    let Ok(folder) = std::env::var("CURSIO_BACKDROP_PICS") else { return };
    std::fs::create_dir_all(&folder).expect("the folder of the pictures");
    let size = (960u32, 640u32);
    let room = (size.0 as f32, size.1 as f32);
    let mut written = 0;
    for (look, theme) in [("dark", Theme::new(Appearance::Dark)), ("light", Theme::new(Appearance::Light))] {
        let ground = ground_of(&theme);
        let bars = [
            (300u32, 252u32, 360u32, 22u32, theme.text, false),
            (340, 292, 280, 10, theme.text_dim, false),
            (220, 352, 520, 84, Hsla { a: theme.text_faint.a * 0.5, ..theme.text_faint }, true),
            (380, 596, 200, 8, theme.text_faint, false),
        ];
        let mut pictures: Vec<(String, Plan)> = vec![("plain".to_string(), Plan { size: room, card: crate::layout::Rect::new(0.0, 0.0, room.0, room.1), radius: 0.0, pieces: Vec::new() })];
        for (key, plan) in plans() {
            let pointed = Scene { theme, size: room, seconds: 47.0, awake: 1.0, fade: 1.0, pointer: if key == "dots" { Some((620.0, 330.0)) } else { None } };
            pictures.push((key.to_string(), plan(&pointed)));
            if key == "dots" {
                pictures.push(("dots_rest".to_string(), plan(&Scene { pointer: None, ..pointed })));
            }
        }
        for (key, plan) in &pictures {
            let flat = Plan { pieces: plan.pieces.iter().copied().filter(|piece| !matches!(piece, Piece::Dot { .. })).collect(), ..plan.clone() };
            let mut tones: Vec<Hsla> = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))).map(|(x, y)| flat.over(ground, x as f32 + 0.5, y as f32 + 0.5)).collect();
            for piece in &plan.pieces {
                if let Piece::Dot { at, radius, ink } = piece {
                    let reach = radius + 1.0;
                    for y in ((at.1 - reach).floor().max(0.0) as u32)..((at.1 + reach).ceil().min(room.1) as u32) {
                        for x in ((at.0 - reach).floor().max(0.0) as u32)..((at.0 + reach).ceil().min(room.0) as u32) {
                            let cover = (radius + 0.5 - (x as f32 + 0.5 - at.0).hypot(y as f32 + 0.5 - at.1)).clamp(0.0, 1.0);
                            let tone = &mut tones[(y * size.0 + x) as usize];
                            *tone = over(Hsla { a: ink.a * cover, ..*ink }, *tone);
                        }
                    }
                }
            }
            for (x, y, w, h, ink, frame) in bars {
                for yy in y..y + h {
                    for xx in x..x + w {
                        if frame && xx > x && xx + 1 < x + w && yy > y && yy + 1 < y + h {
                            continue;
                        }
                        let tone = &mut tones[(yy * size.0 + xx) as usize];
                        *tone = over(ink, *tone);
                    }
                }
            }
            let mut image = image::RgbaImage::new(size.0, size.1);
            for (at, tone) in tones.iter().enumerate() {
                let rgb = tone.to_rgb();
                let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
                image.put_pixel(at as u32 % size.0, at as u32 / size.0, image::Rgba([byte(rgb.r), byte(rgb.g), byte(rgb.b), 255]));
            }
            image.save(std::path::Path::new(&folder).join(format!("{key}_{look}.png"))).expect("the picture is written");
            written += 1;
        }
    }
    assert_eq!(written, 10, "five pictures in each of the two looks");
}
