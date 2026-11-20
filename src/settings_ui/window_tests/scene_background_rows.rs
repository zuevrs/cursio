//! Settings, Appearance: the scenes that a plugin gives (b2700). They stand in the list of the row `Empty Thread background` with a preview of their layers before each name, and the row `Scene parallax`
//! under it offers the steps that the plugin's own `[[settings]]` declare, for the scene that is chosen. The plugin is written into a folder by the test (`testkit::scene_plugin`): two scenes of three and two
//! layers, pictures drawn by the test, no program; what the window shows of it is what it read from that folder and from the file, and nothing of the plugin runs.

use super::cursor_rows::into_view;
use super::*;
use crate::chat_ui::backdrops;
use crate::config::{PluginEntryConfig, ThreadBackground};
use crate::plugin_scenes::{Follow, key_of};
use crate::testkit::scene_plugin::{self, Fixture, NIGHT, PALE, PLUGIN, STEPS};

/// The plugin's scenes given to the list for the length of a test, and none when the guard goes: a registry that a test leaves is the next test's.
struct Given {
    plugin: Fixture,
}

impl Given {
    /// The plugin that declares no setting of its own.
    fn scenes(name: &str) -> Given {
        Given::declaring(name, "")
    }

    /// The plugin that declares the four steps of `parallax`, as the plugins of the catalog do.
    fn steps(name: &str) -> Given {
        Given::declaring(name, STEPS)
    }

    /// The plugin with the tables of `[[settings]]` that `settings` holds.
    fn declaring(name: &str, settings: &str) -> Given {
        let plugin = scene_plugin::install_with(name, settings);
        backdrops::set_scenes(plugin.scenes.clone());
        Given { plugin }
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
    }
}

/// The name that the list gives the row of a word: `thread-background-WORD`, made of the word's name as the chips make their slugs.
fn row_of(name: &str) -> String {
    format!("thread-background-{}", crate::probe::slug(name, || name.to_string()))
}

/// A file that has chosen the scene `id` of the plugin for the empty Thread, and says nothing of the steps.
fn choosing(id: &str) -> Config {
    Config { thread_background: ThreadBackground::Scene(key_of(PLUGIN, id)), ..Config::default() }
}

/// The same file with the step `word` in the plugin's own table, as picking it writes it.
fn following(id: &str, word: &str) -> Config {
    let table = PluginEntryConfig { settings: [("parallax".to_string(), serde_json::json!(word))].into(), ..PluginEntryConfig::default() };
    Config { plugin: [(PLUGIN.to_string(), table)].into(), ..choosing(id) }
}

/// The name of a step in the list of the row `Scene parallax`.
fn step_of(step: Follow) -> String {
    format!("scene-parallax-{}", step.word())
}

#[gpui_kit::test]
fn each_scene_of_a_plugin_has_a_preview_before_its_name_and_the_list_without_scenes_has_no_box_before_any_name(cx: &mut TestAppContext) {
    {
        let given = Given::scenes("settings-scene-previews");
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        into_view(cx, handle, &view, "select-thread-background");
        click(cx, handle, "select-thread-background");
        let boxes = drawn(cx, handle);
        let entries = backdrops::all();
        assert_eq!(entries.len(), 7, "the five of the window and the two scenes");
        let leads: Vec<Spot> = entries.iter().map(|entry| boxes.at(&format!("{}-lead", row_of(&entry.label())))).collect();
        for (entry, lead) in entries.iter().zip(&leads) {
            let row = boxes.at(&row_of(&entry.label()));
            assert!(same(lead.w, controls::SELECT_LEAD) && same(lead.h, controls::SELECT_LEAD), "{}: the box before the name is a swatch's side: {lead:?}", entry.label());
            assert!(lead.y >= row.y - 0.5 && lead.bottom() <= row.bottom() + 0.5 && lead.x >= row.x - 0.5, "{}: the box stands in its row: {lead:?} {row:?}", entry.label());
        }
        assert!(leads.windows(2).all(|pair| same(pair[0].x, pair[1].x)), "every name stands at one place, whether its row has a picture or not: {leads:?}");
        assert!(given.plugin.scenes.len() == 2 && boxes.has(&row_of("Pale morning")) && boxes.has(&row_of("Night pines")), "the scenes keep the names their plugin wrote");
    }
    // No plugin gives a scene: the row is as it was, a word after a word.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    into_view(cx, handle, &view, "select-thread-background");
    click(cx, handle, "select-thread-background");
    let boxes = drawn(cx, handle);
    // The page has other lists with a swatch before each look (`select-scheme-dark-lead`), so it is the names of this one that are looked at.
    let ours = |name: &String| name.contains("thread-background") && name.ends_with("-lead");
    assert!(!boxes.0.keys().any(ours), "no box before a name where there is nothing to show: {:?}", boxes.0.keys().filter(|name| ours(name)).collect::<Vec<_>>());
    assert!(boxes.has(&row_of("Glyphs")) && boxes.has(&row_of("Dusk")), "the five words of the window are in the list as they were");
}

#[gpui_kit::test]
fn the_preview_is_the_layers_of_the_scene_read_through_the_bounded_cache_and_a_shut_list_asks_for_the_chosen_scene_only(cx: &mut TestAppContext) {
    let given = Given::scenes("settings-scene-layers");
    let files = |id: &str| -> Vec<std::path::PathBuf> { given.plugin.scene(id).layers.iter().map(|layer| layer.file.clone()).collect() };
    let (night, pale) = (files(NIGHT), files(PALE));
    assert_eq!((night.len(), pale.len()), (2, 3), "the scenes the fixture draws");
    let held = |cx: &mut TestAppContext, files: &[std::path::PathBuf]| cx.update(|cx| files.iter().filter(|file| crate::picture_cache::holds(cx, file)).count());
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
    into_view(cx, handle, &view, "select-thread-background");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("select-thread-background-lead"), "the chip has the preview of the scene that is chosen before its name");
    cx.run_until_parked();
    drawn(cx, handle);
    assert_eq!((held(cx, &night), held(cx, &pale)), (2, 0), "a list that is shut asks for the layers of the scene that is chosen and no other's");
    click(cx, handle, "select-thread-background");
    drawn(cx, handle);
    cx.run_until_parked();
    drawn(cx, handle);
    assert_eq!((held(cx, &night), held(cx, &pale)), (2, 3), "the list asks for the layers of every scene it names");
}

#[gpui_kit::test]
fn a_layer_that_cannot_be_read_leaves_the_list_whole_and_the_other_layers_in_their_preview(cx: &mut TestAppContext) {
    let given = Given::scenes("settings-scene-gone");
    let gone = given.plugin.scene(PALE).layers[1].file.clone();
    std::fs::remove_file(&gone).expect("a layer taken away after the scenes were read");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    into_view(cx, handle, &view, "select-thread-background");
    click(cx, handle, "select-thread-background");
    drawn(cx, handle);
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    for entry in backdrops::all() {
        assert!(boxes.has(&row_of(&entry.label())) && boxes.has(&format!("{}-lead", row_of(&entry.label()))), "{}: its row and its box are there", entry.label());
    }
    let others: Vec<std::path::PathBuf> = given.plugin.scene(PALE).layers.iter().map(|layer| layer.file.clone()).filter(|file| *file != gone).collect();
    assert_eq!(cx.update(|cx| others.iter().filter(|file| crate::picture_cache::holds(cx, file)).count()), 2, "the layers that are there are asked for as they were");
}

#[gpui_kit::test]
fn the_row_of_the_steps_stands_under_the_background_while_a_scene_that_offers_steps_is_chosen_and_never_otherwise(cx: &mut TestAppContext) {
    {
        let _given = Given::steps("settings-scene-steps");
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
        into_view(cx, handle, &view, "select-scene-parallax");
        let boxes = drawn(cx, handle);
        let (background, steps) = (boxes.at("select-thread-background"), boxes.at("select-scene-parallax"));
        assert!(steps.y >= background.bottom() && same(steps.right(), background.right()), "the steps are the control of the row under the background's: {background:?} {steps:?}");
        click(cx, handle, "select-scene-parallax");
        let boxes = drawn(cx, handle);
        let rows: Vec<Spot> = Follow::ALL.iter().map(|step| boxes.at(&step_of(*step))).collect();
        for pair in rows.windows(2) {
            assert!(same(pair[1].y - pair[0].y, controls::MENU_PITCH), "the four steps the plugin declares, in its order, a menu's pitch apart: {pair:?}");
        }
        let (tick, normal) = (boxes.at("select-scene-parallax-tick"), rows[2]);
        assert!(tick.y >= normal.y - 0.5 && tick.bottom() <= normal.bottom() + 0.5, "the plugin begins at normal, and that is the one ticked: {tick:?} {normal:?}");
    }
    // The five of the window have no steps to give, a scene of a plugin that declares none has none either, and a scene whose plugin is off is no scene to give them.
    let aurora = Config { thread_background: ThreadBackground::Aurora, ..Config::default() };
    for (at, (config, declares)) in [(Config::default(), STEPS), (aurora, STEPS), (choosing(PALE), "")].into_iter().enumerate() {
        let _given = Given::declaring(&format!("settings-scene-no-steps-{at}"), declares);
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        into_view(cx, handle, &view, "select-thread-background");
        let boxes = drawn(cx, handle);
        assert!(!boxes.0.keys().any(|name| name.contains("scene-parallax")), "{at}: no row of steps: {:?}", boxes.0.keys().filter(|name| name.contains("parallax")).collect::<Vec<_>>());
        assert!(!said(cx, &view).contains("thread scene follows"), "{at}: and the account tells of none");
    }
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
    into_view(cx, handle, &view, "select-thread-background");
    assert!(!drawn(cx, handle).0.keys().any(|name| name.contains("scene-parallax")), "the file names a scene that no plugin that is on gives: the Thread draws the first entry, and there is no row of steps");
}

#[gpui_kit::test]
fn a_press_on_a_step_picks_it_for_the_plugin_and_the_file_of_the_person_says_which_is_ticked(cx: &mut TestAppContext) {
    let _given = Given::steps("settings-scene-pick");
    let (guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(PALE));
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "select-scene-parallax");
    for step in [Follow::Deep, Follow::Off] {
        click(cx, handle, "select-scene-parallax");
        click(cx, handle, &step_of(step));
        assert!(!drawn(cx, handle).has(&step_of(step)), "the list is put away when a step is taken");
    }
    assert_eq!(
        *picked.borrow(),
        [Pick::SceneFollow { plugin: PLUGIN.to_string(), follow: Follow::Deep }, Pick::SceneFollow { plugin: PLUGIN.to_string(), follow: Follow::Off }],
        "each press picked its step for the plugin that gave the scene, in the order of the presses"
    );
    drop(guard);
    // What the file holds is what is ticked: a step, a word the plugin does not offer, and no word at all.
    for (config, ticked, account) in [
        (following(PALE, "subtle"), Follow::Subtle, "thread scene follows: scene-fixture/pale-morning subtle of [off, subtle, normal, deep]\n"),
        (following(PALE, "sideways"), Follow::Normal, "thread scene follows: scene-fixture/pale-morning normal of [off, subtle, normal, deep]\n"),
        (choosing(NIGHT), Follow::Normal, "thread scene follows: scene-fixture/night-pines normal of [off, subtle, normal, deep]\n"),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        let told = said(cx, &view);
        assert!(told.contains(account), "{told}");
        into_view(cx, handle, &view, "select-scene-parallax");
        click(cx, handle, "select-scene-parallax");
        let boxes = drawn(cx, handle);
        let (tick, row) = (boxes.at("select-scene-parallax-tick"), boxes.at(&step_of(ticked)));
        assert!(tick.y >= row.y - 0.5 && tick.bottom() <= row.bottom() + 0.5, "{told}: the tick is in the row of {}: {tick:?} {row:?}", ticked.word());
    }
}

#[gpui_kit::test]
fn a_plugin_that_offers_two_steps_has_them_as_a_track_beginning_where_it_says_and_the_search_finds_the_row_only_while_it_is_there(cx: &mut TestAppContext) {
    {
        let two = "[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"deep\", \"off\"]\ndefault = \"deep\"\n";
        let _given = Given::declaring("settings-scene-two", two);
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(PALE));
        into_view(cx, handle, &view, "scene-parallax-deep");
        let boxes = drawn(cx, handle);
        assert!(boxes.has("scene-parallax-deep") && boxes.has("scene-parallax-off") && !boxes.has("select-scene-parallax"), "two steps are a track and not a list");
        assert!(boxes.at("scene-parallax-deep").x < boxes.at("scene-parallax-off").x, "in the order the plugin wrote them");
        let told = said(cx, &view);
        assert!(told.contains("thread scene follows: scene-fixture/pale-morning deep of [deep, off]\n"), "{told}");
    }
    let found = |cx: &mut TestAppContext, config: &Config, query: &str| {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, config);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        cx.update(|cx| view.read(cx).results_shown.iter().any(|(page, title, _)| *page == Page::Appearance && *title == "Scene parallax"))
    };
    let _given = Given::steps("settings-scene-search");
    for query in ["scene parallax", "parallax", "depth", "pointer"] {
        assert!(found(cx, &choosing(NIGHT), query), "{query:?}: a scene that offers steps is chosen");
        assert!(!found(cx, &Config::default(), query), "{query:?}: the field of letters is chosen, and the row is not there to find");
    }
}

/// What the list of the row looks like to a person, at four pixels to a point, where `CURSIO_SCENE_PICS` names a folder: the tile before each name is drawn by the same arithmetic as the window's own
/// (each layer covers the box with the middle of its picture, from the back to the front over the ground of the Thread, the line round it laid over them) with a bar where each name stands, because the
/// test platform lays out no glyphs; the window's own picture of the page is the scripted app's (`render`), which runs where the suite does.
#[test]
fn the_previews_of_the_list_are_written_as_a_picture_where_a_folder_is_named() {
    use crate::design::{self, Tone};
    use crate::theme::Theme;
    let Ok(folder) = std::env::var("CURSIO_SCENE_PICS") else { return };
    std::fs::create_dir_all(&folder).expect("the folder of the pictures");
    let given = Given::scenes("settings-scene-picture");
    const ZOOM: u32 = 4;
    let (side, pitch, width) = ((controls::SELECT_LEAD as u32) * ZOOM, (controls::MENU_PITCH as u32) * ZOOM, 240 * ZOOM);
    let entries = backdrops::all();
    let height = pitch * entries.len() as u32 + 16 * ZOOM;
    // The middle of a picture that covers a square box, brought to the size of the box.
    let covering = |picture: &image::RgbaImage| {
        let edge = picture.width().min(picture.height());
        let middle = image::imageops::crop_imm(picture, (picture.width() - edge) / 2, (picture.height() - edge) / 2, edge, edge).to_image();
        image::imageops::resize(&middle, side, side, image::imageops::FilterType::Triangle)
    };
    let rgb = |tone: gpui_kit::Hsla| {
        let tone = tone.to_rgb();
        [tone.r * 255.0, tone.g * 255.0, tone.b * 255.0, tone.a]
    };
    // A colour `over` another, the way a layer with an alpha lies on what is under it.
    let over = |top: [f32; 4], under: [f32; 3]| -> [f32; 3] { [0, 1, 2].map(|part| top[part] * top[3] + under[part] * (1.0 - top[3])) };
    // Whether a point of the tile is inside its rounded corners, with the line's width taken off every side (`inset`).
    let rounded = |x: u32, y: u32, inset: f32| {
        let radius = (controls::RADIUS * ZOOM as f32 - inset).max(0.0);
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let (low, high) = (inset + radius, side as f32 - inset - radius);
        let (nearest_x, nearest_y) = (px.clamp(low, high), py.clamp(low, high));
        px >= inset && py >= inset && px <= side as f32 - inset && py <= side as f32 - inset && (px - nearest_x).powi(2) + (py - nearest_y).powi(2) <= radius * radius
    };
    let mut written = 0;
    for (look, appearance) in [("dark", crate::theme::Appearance::Dark), ("light", crate::theme::Appearance::Light)] {
        let theme = Theme::new(appearance);
        let list = rgb(design::fill(&theme, Tone::Floating));
        let ground = rgb(backdrops::ground(&theme));
        let edge = rgb(design::edge(&theme, Tone::Floating));
        let mut image = image::RgbaImage::from_pixel(width, height, image::Rgba([list[0] as u8, list[1] as u8, list[2] as u8, 255]));
        for (at, entry) in entries.iter().enumerate() {
            let (left, top) = (8 * ZOOM, 8 * ZOOM + at as u32 * pitch + (pitch - side) / 2);
            let layers: Vec<image::RgbaImage> = match &entry.draw {
                backdrops::Draw::Scene(scene) => scene.layers.iter().map(|layer| covering(&image::open(&layer.file).expect("a layer of the fixture").into_rgba8())).collect(),
                _ => Vec::new(),
            };
            for y in 0..side {
                for x in 0..side {
                    if !rounded(x, y, 0.0) {
                        continue;
                    }
                    let mut tone = [ground[0], ground[1], ground[2]];
                    for layer in &layers {
                        let [r, g, b, a] = layer.get_pixel(x, y).0;
                        tone = over([f32::from(r), f32::from(g), f32::from(b), f32::from(a) / 255.0], tone);
                    }
                    // The line round the tile is laid over the layers: one point wide, inside the corners.
                    if !rounded(x, y, ZOOM as f32) {
                        tone = over(edge, tone);
                    }
                    image.put_pixel(left + x, top + y, image::Rgba([tone[0] as u8, tone[1] as u8, tone[2] as u8, 255]));
                }
            }
            // A bar where the name stands: as long as the name is, in the colour of the text.
            let (bar_left, bar_height) = (left + side + 8 * ZOOM, 8 * ZOOM);
            let bar_top = top + (side - bar_height) / 2;
            let ink = rgb(Theme::new(appearance).text);
            for y in bar_top..bar_top + bar_height {
                for x in bar_left..(bar_left + entry.label().chars().count() as u32 * 6 * ZOOM).min(width - 8 * ZOOM) {
                    let under = image.get_pixel(x, y).0;
                    let tone = over([ink[0], ink[1], ink[2], 0.7], [f32::from(under[0]), f32::from(under[1]), f32::from(under[2])]);
                    image.put_pixel(x, y, image::Rgba([tone[0] as u8, tone[1] as u8, tone[2] as u8, 255]));
                }
            }
        }
        image.save(std::path::Path::new(&folder).join(format!("settings_previews_{look}.png"))).expect("the picture is written");
        written += 1;
    }
    assert_eq!((written, given.plugin.scenes.len()), (2, 2), "one picture for each look, with the two scenes of the fixture in it");
}
