//! Settings, Appearance: the scenes that a plugin gives (b2700, A1145). The row `Thread background` shows the one in use, a scene by the name its plugin wrote and the picture of its layers (the list of every
//! scene is the card that `Choose...` asks for, `scene_card.rs`), and the row `Scene parallax` under it offers the steps that the plugin's own `[[settings]]` declare, for the scene that is chosen. The plugin is
//! written into a folder by the test (`testkit::scene_plugin`): two scenes of three and two layers, pictures drawn by the test, no program; what the window shows of it is what it read from that folder and from
//! the file, and nothing of the plugin runs.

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

/// The name that the list gives the row of a word: `thread-background-name-WORD`, made of the word's name as the chips make their slugs.
fn row_of(name: &str) -> String {
    format!("thread-background-name-{}", crate::probe::slug(name, || name.to_string()))
}

/// A file that has chosen the scene `id` of the plugin for behind the Threads, and says nothing of the steps.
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
fn the_row_shows_the_scene_in_use_by_the_name_its_plugin_wrote_and_no_other_name_and_the_two_of_ours_where_no_plugin_gives_a_scene(cx: &mut TestAppContext) {
    {
        let given = Given::scenes("settings-scene-previews");
        assert_eq!(backdrops::all().len(), 4, "the two of the window and the two scenes");
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
        into_view(cx, handle, &view, "thread-background-choose");
        let boxes = drawn(cx, handle);
        assert!(given.plugin.scenes.len() == 2 && boxes.has(&row_of("Night pines")), "the scene in use keeps the name its plugin wrote");
        assert!(!boxes.has(&row_of("Pale morning")) && !boxes.has(&row_of("Glyphs")), "and the row names no other: the list of them all is the card's");
        let thumb = boxes.at("thread-background-thumb");
        assert!(thumb.w > 0.0 && thumb.h > 0.0, "the picture of the scene has a box in the row: {thumb:?}");
        assert!(!boxes.has("select-thread-background") && !boxes.has("select-thread-background-lead"), "no chip and no small preview before a name: the card draws every scene");
    }
    // No plugin gives a scene: the row names the field of letters, which is what a file that says nothing has, and shows it.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    into_view(cx, handle, &view, "thread-background-choose");
    let boxes = drawn(cx, handle);
    assert!(boxes.has(&row_of("Glyphs")) && boxes.has("thread-background-thumb"), "the name and the picture of what stands");
}

#[gpui_kit::test]
fn the_row_asks_for_the_layers_of_the_scene_in_use_and_no_other_scenes(cx: &mut TestAppContext) {
    let given = Given::scenes("settings-scene-layers");
    let files = |id: &str| -> Vec<std::path::PathBuf> { given.plugin.scene(id).layers.iter().map(|layer| layer.file.clone()).collect() };
    let (night, pale) = (files(NIGHT), files(PALE));
    assert_eq!((night.len(), pale.len()), (2, 3), "the scenes the fixture draws");
    // Mended to the new fact (b4900): the row's picture is drawn from the card's own cache (`scene_card::small`), at the size of a tile.
    let held = |cx: &mut TestAppContext, files: &[std::path::PathBuf]| cx.update(|cx| files.iter().filter(|file| crate::chat_ui::scene_card::holds_picture(cx, file)).count());
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
    into_view(cx, handle, &view, "thread-background-choose");
    drawn(cx, handle);
    cx.run_until_parked();
    drawn(cx, handle);
    assert_eq!((held(cx, &night), held(cx, &pale)), (2, 0), "the row asks for the layers of the scene that is chosen and no other's: the card, not the page, reads every scene");
}

#[gpui_kit::test]
fn a_layer_that_cannot_be_read_leaves_the_row_whole_and_the_other_layers_in_its_picture(cx: &mut TestAppContext) {
    let given = Given::scenes("settings-scene-gone");
    let gone = given.plugin.scene(PALE).layers[1].file.clone();
    std::fs::remove_file(&gone).expect("a layer taken away after the scenes were read");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(PALE));
    into_view(cx, handle, &view, "thread-background-choose");
    drawn(cx, handle);
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has(&row_of("Pale morning")) && boxes.has("thread-background-thumb"), "the row and its picture are there");
    let others: Vec<std::path::PathBuf> = given.plugin.scene(PALE).layers.iter().map(|layer| layer.file.clone()).filter(|file| *file != gone).collect();
    assert_eq!(cx.update(|cx| others.iter().filter(|file| crate::chat_ui::scene_card::holds_picture(cx, file)).count()), 2, "the layers that are there are asked for as they were");
}

#[gpui_kit::test]
fn the_row_of_the_steps_stands_under_the_background_while_a_scene_that_offers_steps_is_chosen_and_never_otherwise(cx: &mut TestAppContext) {
    {
        let _given = Given::steps("settings-scene-steps");
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
        into_view(cx, handle, &view, "select-scene-parallax");
        let boxes = drawn(cx, handle);
        let (background, steps) = (boxes.at("thread-background-choose"), boxes.at("select-scene-parallax"));
        assert!(steps.y >= background.bottom(), "the steps are the control of the row under the background's: {background:?} {steps:?}");
        click(cx, handle, "select-scene-parallax");
        let boxes = drawn(cx, handle);
        let rows: Vec<Spot> = Follow::ALL.iter().map(|step| boxes.at(&step_of(*step))).collect();
        for pair in rows.windows(2) {
            assert!(same(pair[1].y - pair[0].y, controls::MENU_PITCH), "the four steps the plugin declares, in its order, a menu's pitch apart: {pair:?}");
        }
        let (tick, normal) = (boxes.at("select-scene-parallax-tick"), rows[2]);
        assert!(tick.y >= normal.y - 0.5 && tick.bottom() <= normal.bottom() + 0.5, "the plugin begins at normal, and that is the one ticked: {tick:?} {normal:?}");
    }
    // The two of the window have no steps to give, a scene of a plugin that declares none has none either, and a scene whose plugin is off is no scene to give them.
    let plain = Config { thread_background: ThreadBackground::Off, ..Config::default() };
    for (at, (config, declares)) in [(Config::default(), STEPS), (plain, STEPS), (choosing(PALE), "")].into_iter().enumerate() {
        let _given = Given::declaring(&format!("settings-scene-no-steps-{at}"), declares);
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
        into_view(cx, handle, &view, "thread-background-choose");
        let boxes = drawn(cx, handle);
        assert!(!boxes.0.keys().any(|name| name.contains("scene-parallax")), "{at}: no row of steps: {:?}", boxes.0.keys().filter(|name| name.contains("parallax")).collect::<Vec<_>>());
        assert!(!said(cx, &view).contains("thread scene follows"), "{at}: and the account tells of none");
    }
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
    into_view(cx, handle, &view, "thread-background-choose");
    assert!(!drawn(cx, handle).0.keys().any(|name| name.contains("scene-parallax")), "the file names a scene that no plugin that is on gives: the Thread draws the first entry, and there is no row of steps");
}

#[gpui_kit::test]
fn a_scene_that_a_program_draws_has_no_row_of_parallax_since_it_has_no_layers_to_shift(cx: &mut TestAppContext) {
    let given = Given::steps("settings-scene-program");
    let drawn_by_a_program: Vec<std::sync::Arc<crate::plugin_scenes::SceneData>> = given
        .plugin
        .scenes
        .iter()
        .map(|scene| std::sync::Arc::new(crate::plugin_scenes::SceneData { shader: Some("semicolony".to_string()), ..(**scene).clone() }))
        .collect();
    backdrops::set_scenes(drawn_by_a_program);
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &choosing(NIGHT));
    into_view(cx, handle, &view, "thread-background-choose");
    assert!(!drawn(cx, handle).0.keys().any(|name| name.contains("scene-parallax")), "a scene that names a program is given no row of the steps of the layers");
    assert!(!said(cx, &view).contains("thread scene follows"), "and the account tells of none");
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

#[gpui_kit::test]
fn the_card_of_a_plugin_that_gives_scenes_has_the_row_scene_above_its_settings_and_opens_without_any(cx: &mut TestAppContext) {
    use crate::plugin_proto::{PluginSettingSummary, PluginStatus, PluginSummary, SettingKind};
    let _given = Given::scenes("plugin-scene-row");
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &choosing(NIGHT));
    let listed = |id: &str, settings: Vec<PluginSettingSummary>| PluginSummary { id: id.into(), name: id.into(), status: PluginStatus::Running, enabled: true, approved: true, settings, ..Default::default() };
    let wind = PluginSettingSummary {
        key: "wind".into(),
        kind: SettingKind::Switch,
        title: "Wind".into(),
        default: serde_json::json!(false),
        value: serde_json::json!(false),
        choices: Vec::new(),
        min: None,
        max: None,
        description: None,
    };
    let (scene, notes) = (format!("plugin-card-{PLUGIN}"), "plugin-card-notes".to_string());
    let (thumb, choose) = (format!("plugin-scene-{PLUGIN}-thumb"), format!("plugin-scene-{PLUGIN}-choose"));
    let name = format!("plugin-scene-{PLUGIN}-name-night-pines");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(vec![listed(PLUGIN, Vec::new()), listed("notes", Vec::new())], true, cx))).unwrap();
    let asked = Rc::new(RefCell::new(0u32));
    let counting = asked.clone();
    let _hearing = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::ChooseScene) {
                *counting.borrow_mut() += 1;
            }
        })
    });
    let boxes = drawn(cx, handle);
    assert!(boxes.has(&scene) && boxes.has(&notes) && !boxes.has(&choose), "the cards are there and the row is not until a card is open");

    // A plugin that gives scenes and declares no setting has a card that opens: its only row is Scene. One that gives none has nothing to open.
    click(cx, handle, &notes);
    assert!(!drawn(cx, handle).has(&thumb), "a plugin that gives no scene has no such row");
    click(cx, handle, &scene);
    let boxes = drawn(cx, handle);
    assert!(boxes.has(&thumb) && boxes.has(&name) && boxes.has(&choose), "the picture of the one in use, its name and Choose...: {:?}", boxes.0.keys().filter(|name| name.contains("plugin-scene")).collect::<Vec<_>>());
    let (picture, words, button) = (boxes.at(&thumb), boxes.at(&name), boxes.at(&choose));
    assert!(picture.w > 0.0 && picture.h > 0.0 && picture.x < words.x && words.x < button.x, "the picture, the name, then the button: {picture:?} {words:?} {button:?}");
    click(cx, handle, &choose);
    assert_eq!(*asked.borrow(), 1, "Choose... asks the window for the very card of the row Thread background");

    // The plugin's own settings come under it.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(vec![listed(PLUGIN, vec![wind]), listed("notes", Vec::new())], true, cx))).unwrap();
    let boxes = drawn(cx, handle);
    let (row, own) = (boxes.at(&choose), boxes.at(&format!("plugin-setting-{PLUGIN}-wind")));
    assert!(row.y < own.y, "Scene stands above the plugin's own setting: {row:?} {own:?}");
}

#[gpui_kit::test]
fn the_card_of_the_plugin_and_the_row_of_appearance_are_one_choice_and_the_row_says_whose_scene_it_holds(cx: &mut TestAppContext) {
    use crate::plugin_proto::{PluginStatus, PluginSummary};
    let _given = Given::scenes("scene-one-choice");
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &choosing(NIGHT));
    let plugin = PluginSummary { id: PLUGIN.into(), name: "Fixture Grounds".into(), status: PluginStatus::Running, enabled: true, approved: true, ..Default::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(vec![plugin], true, cx))).unwrap();
    // The scene each place names as the one in use: the card of the plugin by its row Scene, the page by its row Thread background.
    let on_card = |boxes: &Drawn, scene: &str| boxes.has(&format!("plugin-scene-{PLUGIN}-name-{}", crate::probe::slug(scene, || scene.to_string())));
    let on_page = |boxes: &Drawn, scene: &str| boxes.has(&row_of(scene));
    // The line under the title of the row Thread background, as the page builds it now.
    let said_under = |cx: &mut TestAppContext| -> String {
        let mut rows = Vec::new();
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| searchable(&view.items(Page::Appearance, window, cx), None, &mut rows))).expect("the window is open");
        rows.into_iter().find(|row| row.0 == "Thread background").expect("the page has the row").1
    };
    let open = |cx: &mut TestAppContext, page: Page| cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
    // What the shell does once a pick has been written: it hands the window the file as it is.
    let wrote = |cx: &mut TestAppContext, config: &Config| cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
    let plain = crate::settings_ui::terminal_page::THREAD_BACKGROUND_ABOUT;

    click(cx, handle, &format!("plugin-card-{PLUGIN}"));
    let boxes = drawn(cx, handle);
    assert!(on_card(&boxes, "Night pines") && !on_card(&boxes, "Pale morning"), "the card of the plugin names the scene that is chosen");

    // The page holds that very scene, and the line under its title names the plugin that it is from, by the name its card has.
    open(cx, Page::Appearance);
    let boxes = into_view(cx, handle, &view, "thread-background-choose");
    assert!(on_page(&boxes, "Night pines") && !on_page(&boxes, "Pale morning"), "the row names the scene that the card names");
    let under = said_under(cx);
    assert!(under.contains("Fixture Grounds") && under != plain, "the line says whose scene the row holds: {under}");

    // A pick on the card is a line of the file, which is what the page reads: both places move together, to the other scene of the same plugin.
    wrote(cx, &choosing(PALE));
    let boxes = into_view(cx, handle, &view, "thread-background-choose");
    assert!(on_page(&boxes, "Pale morning") && !on_page(&boxes, "Night pines"), "the page follows the pick");
    assert!(said_under(cx).contains("Fixture Grounds"), "and it is still the plugin's scene");
    open(cx, Page::Plugins);
    let boxes = drawn(cx, handle);
    assert!(on_card(&boxes, "Pale morning") && !on_card(&boxes, "Night pines"), "the card names the scene that the page holds");

    // One of the window's own is no plugin's: the card names it, and the line is the row's own sentence.
    wrote(cx, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(on_card(&boxes, "Glyphs"), "the card names the window's own background");
    open(cx, Page::Appearance);
    let boxes = into_view(cx, handle, &view, "thread-background-choose");
    assert!(on_page(&boxes, "Glyphs") && said_under(cx) == plain, "the page names it and no plugin");

    // A scene whose plugin gives none any more is drawn as the first entry (`backdrops::drawing`), so no plugin is named for it either.
    backdrops::set_scenes(Vec::new());
    wrote(cx, &choosing(NIGHT));
    assert_eq!(said_under(cx), plain, "a scene that nobody gives names no plugin");
}
