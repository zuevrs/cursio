//! The card that chooses what stands behind the Threads (A1145, `chat_ui::scene_card`), in a window of its own: every background is a tile, the scenes of the plugins stand under the kind of look each is made
//! for as soon as its picture is read, the pointer or an arrow key tries a tile and a press or Return chooses it, Escape and the close button put the card away, and a press beside it does nothing. The
//! plugin is written into a folder by the test (`testkit::scene_plugin`): a pale scene of three layers and a dark one of two, pictures drawn by the test, no program. What the window does with the card's
//! events is read in `shell/scene_tests.rs`.

use super::*;
use crate::chat_ui::backdrops;
use crate::chat_ui::scene_card::{Front, Scope, SceneCard, SceneCardEvent, ThreadFront, changes, forget};
use crate::config::ThreadBackground;
use crate::config_edit::{Change, Setting};
use crate::plugin_scenes::{SceneData, key_of};
use crate::testkit::scene_plugin::{self, Fixture, NIGHT, PALE, PLUGIN};
use std::sync::Arc;

/// What the card told its window.
#[derive(Clone, Debug, PartialEq)]
enum Heard {
    Try(Option<ThreadBackground>),
    Save(Vec<Change>),
    Close,
    SaveThread(String, ThreadBackground),
    Follow(String),
    Trial(String),
    Make,
    Change(String),
}

type Told = Rc<RefCell<Vec<Heard>>>;

/// The plugin's scenes given to the list for the length of a test, and none when the guard goes: a registry that a test leaves is the next test's.
struct Given {
    plugin: Fixture,
}

impl Given {
    fn scenes(name: &str) -> Given {
        let plugin = scene_plugin::install(name);
        backdrops::set_scenes(plugin.scenes.clone());
        Given { plugin }
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
        backdrops::set_preview(None);
    }
}

/// The card in a window of its own, on the background that `general` says, with the pictures asked for as far as they will be read.
fn card_window(cx: &mut TestAppContext, general: ThreadBackground) -> (WindowGuard, AnyWindowHandle, Entity<SceneCard>) {
    card_window_in(cx, general, None)
}

/// The same, where the front tab is in the project `front`.
fn card_window_in(cx: &mut TestAppContext, general: ThreadBackground, front: Option<Front>) -> (WindowGuard, AnyWindowHandle, Entity<SceneCard>) {
    card_window_for(cx, general, front, None)
}

/// The same, where the front Thread has an id that a choice of its own can be kept by.
fn card_window_for(cx: &mut TestAppContext, general: ThreadBackground, front: Option<Front>, thread: Option<ThreadFront>) -> (WindowGuard, AnyWindowHandle, Entity<SceneCard>) {
    let guard = lock_window();
    backdrops::set_preview(None);
    let theme = Theme::new(Appearance::Dark);
    let (handle, card) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_window, cx| cx.new(|cx| SceneCard::new(theme, general, front, cx).with_thread(thread))).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| card.update(cx, |card, cx| card.take_keyboard(window, cx))).expect("the window is open");
    (guard, handle, card)
}

/// The pictures of the tiles are read in the background: frames are drawn until they are in.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    let mut boxes = drawn(cx, handle);
    for _ in 0..3 {
        cx.run_until_parked();
        boxes = drawn(cx, handle);
    }
    boxes
}

fn listening(cx: &mut TestAppContext, card: &Entity<SceneCard>) -> (Told, gpui_kit::Subscription) {
    let told = Told::default();
    let heard = told.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(card, move |_, event: &SceneCardEvent, _| {
            heard.borrow_mut().push(match event {
                SceneCardEvent::Try(setting) => Heard::Try(setting.clone()),
                SceneCardEvent::Save(changes) => Heard::Save(changes.clone()),
                SceneCardEvent::Close => Heard::Close,
                SceneCardEvent::SaveThread { thread, setting } => Heard::SaveThread(thread.clone(), setting.clone()),
                SceneCardEvent::FollowProject { thread } => Heard::Follow(thread.clone()),
                SceneCardEvent::Trial { plugin, .. } => Heard::Trial(plugin.clone()),
                SceneCardEvent::Make => Heard::Make,
                SceneCardEvent::Change(plugin) => Heard::Change(plugin.clone()),
            })
        })
    });
    (told, listening)
}

fn said(cx: &mut TestAppContext, card: &Entity<SceneCard>) -> String {
    cx.update(|cx| card.read(cx).describe())
}

/// The name that a script clicks a tile by.
fn tile(key: &str) -> String {
    format!("scene-card-tile-{}", key.replace('/', "-"))
}

/// The key of a scene of the fixture.
fn key(id: &str) -> String {
    key_of(PLUGIN, id)
}

/// The night and the morning of the fixture as settings: what a card in a test tries and chooses besides the field and the plain ground, the only tiles that a plugin's scenes do not give.
fn night() -> ThreadBackground {
    ThreadBackground::Scene(key(NIGHT))
}

fn morning() -> ThreadBackground {
    ThreadBackground::Scene(key(PALE))
}

/// The pointer on a control of the window, as a hand puts it there.
fn point_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    drawn(cx, handle);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_two_of_ours_are_tiles_in_one_row_and_a_window_with_no_scene_has_no_heading(cx: &mut TestAppContext) {
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    let boxes = settle(cx, handle);
    let told = said(cx, &card);
    assert!(told.contains("tiles glyphs off\n"), "the two, in the order of the list, no heading over them: {told}");
    let row: Vec<Spot> = ["glyphs", "off"].map(|word| boxes.at(&tile(word))).to_vec();
    assert!(row.windows(2).all(|pair| same(pair[0].y, pair[1].y) && pair[0].x < pair[1].x), "one row, left to right: {row:?}");
    assert!(boxes.has("scene-card-x"), "and the close button");
}

#[gpui_kit::test]
fn the_scenes_of_a_plugin_stand_under_the_kind_of_look_each_is_made_for_as_soon_as_its_picture_is_read(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-kinds");
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    // Before the pictures are read nothing can be told of a scene: both stand with the dark ones, where most are.
    let before = said(cx, &card);
    assert!(before.contains(&format!("[ForDark] {} {}", key(PALE), key(NIGHT))), "both scenes wait among the ones for a dark look: {before}");
    settle(cx, handle);
    let told = said(cx, &card);
    assert!(
        told.contains(&format!("[Anywhere] glyphs off | [ForDark] {} | [ForLight] {}\n", key(NIGHT), key(PALE))),
        "the night is for a dark look and the morning for a light one, each under its own heading: {told}"
    );
}

#[gpui_kit::test]
fn the_card_opens_on_the_background_that_stands_and_on_the_first_where_the_plugin_that_gave_it_is_off(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-stands");
    {
        let (_guard, handle, card) = card_window(cx, ThreadBackground::Scene(key(PALE)));
        settle(cx, handle);
        let told = said(cx, &card);
        assert!(told.contains(&format!("stands {}, pointed {},", key(PALE), key(PALE))), "the scene in use is the one that is ticked and pointed at: {told}");
    }
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Scene("forest/dawn".to_string()));
    settle(cx, handle);
    let told = said(cx, &card);
    assert!(told.contains("stands glyphs, pointed glyphs,"), "the file names a scene that no plugin that is on gives, and the Thread draws the first entry: {told}");
}

#[gpui_kit::test]
fn where_two_scenes_read_alike_each_says_its_plugin_and_the_others_keep_their_names(cx: &mut TestAppContext) {
    let fixture = scene_plugin::install("scene-card-alike");
    let (pale, night) = (fixture.scene(PALE), fixture.scene(NIGHT));
    // A second plugin gives a scene with the very same name and pictures: the same data under another plugin's id.
    let twin = Arc::new(SceneData { plugin: "lake".to_string(), ..(*pale).clone() });
    backdrops::set_scenes(vec![pale.clone(), twin, night.clone()]);
    let _given = Given { plugin: fixture };
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    settle(cx, handle);
    let told = said(cx, &card);
    let names = told.lines().find(|line| line.contains("scene card names:")).unwrap_or_default().to_string();
    assert!(names.contains(&format!("{} ({PLUGIN})", pale.name)) && names.contains(&format!("{} (lake)", pale.name)), "each of the two names its plugin: {names}");
    assert!(!names.contains(&format!("| {} |", pale.name)) && !names.ends_with(&format!("| {}", pale.name)), "and neither is left with the bare name that the other has: {names}");
    assert!(names.contains(&night.name) && !names.contains(&format!("{} (", night.name)), "a scene that has no other of its name is called what its plugin wrote: {names}");
    assert!(names.contains("Glyphs") && names.contains("Plain"), "the two of ours are named as they were: {names}");
}

#[gpui_kit::test]
fn the_pointer_on_a_tile_tries_it_and_a_press_on_it_chooses_it_and_a_press_on_the_one_that_stands_only_puts_the_card_away(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-0");
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    assert!(told.borrow().is_empty(), "nothing is told before the pointer comes: {:?}", told.borrow());
    point_on(cx, handle, &tile(&key(PALE)));
    assert_eq!(told.borrow().last(), Some(&Heard::Try(Some(morning()))), "the pointer on the morning tries the morning");
    point_on(cx, handle, &tile(&key(NIGHT)));
    assert_eq!(told.borrow().last(), Some(&Heard::Try(Some(night()))), "and from the morning to the night, none put back between");
    let tries = told.borrow().len();
    point_on(cx, handle, &tile(&key(NIGHT)));
    assert_eq!(told.borrow().len(), tries, "a pointer that stays on a tile says nothing more");
    click(cx, handle, &tile(&key(NIGHT)));
    assert_eq!(told.borrow().last(), Some(&Heard::Save(changes(night(), Scope::All, None))), "a press chooses the tile: the changes of the file, as the Settings row had written them");
    click(cx, handle, &tile("glyphs"));
    assert_eq!(told.borrow().last(), Some(&Heard::Close), "a press on the one that stands writes nothing and puts the card away");
}

#[gpui_kit::test]
fn the_arrow_keys_try_one_tile_after_another_return_chooses_the_one_pointed_at_and_escape_puts_the_old_back(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-1");
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    cx.simulate_keystrokes(handle, "right");
    assert_eq!(told.borrow().last(), Some(&Heard::Try(Some(ThreadBackground::Off))), "right from the first goes to the second, and it is tried");
    cx.simulate_keystrokes(handle, "right right");
    assert_eq!(told.borrow().last(), Some(&Heard::Try(Some(morning()))), "two more: over the heading to the night and on to the morning");
    cx.simulate_keystrokes(handle, "left");
    assert_eq!(told.borrow().last(), Some(&Heard::Try(Some(night()))), "and one back");
    cx.simulate_keystrokes(handle, "enter");
    assert_eq!(told.borrow().last(), Some(&Heard::Save(changes(night(), Scope::All, None))), "Return chooses the one that the keys are on");
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(told.borrow().last(), Some(&Heard::Close), "Escape puts the card away");
}

#[gpui_kit::test]
fn up_and_down_move_between_the_groups_of_a_card_that_has_scenes_and_a_key_with_a_modifier_is_not_the_cards(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-down");
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    cx.simulate_keystrokes(handle, "down");
    assert_eq!(told.borrow().last(), Some(&Heard::Try(Some(ThreadBackground::Scene(key(NIGHT))))), "down from the first of the two is the first row of the dark group: the night");
    cx.simulate_keystrokes(handle, "down");
    assert_eq!(told.borrow().last(), Some(&Heard::Try(Some(ThreadBackground::Scene(key(PALE))))), "and down again the first row of the light group: the morning");
    let tries = told.borrow().len();
    cx.simulate_keystrokes(handle, "cmd-right");
    assert_eq!(told.borrow().len(), tries, "a key with a modifier is the window's, not the card's");
}

#[gpui_kit::test]
fn the_close_button_puts_the_card_away_and_a_press_beside_the_card_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    let (told, _listening) = listening(cx, &card);
    let boxes = settle(cx, handle);
    // A press on the window beside the card, at its left edge where the Thread is: the card is not a sheet over a scrim, and it is not put away by a press on what it is for.
    let beside = boxes.at("scene-card-x");
    press_at(cx, handle, 4.0, beside.y + 200.0);
    assert!(told.borrow().is_empty(), "a press beside the card tells nothing: {:?}", told.borrow());
    click(cx, handle, "scene-card-x");
    assert_eq!(*told.borrow(), [Heard::Close], "the close button puts the card away");
}

/// A press and a let-go at a point of the window, in points.
fn press_at(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    cx.update_window(handle, |_, window, cx| {
        for platform in [
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(),
        ] {
            window.dispatch_event(platform, cx);
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_card_asks_for_the_layers_of_every_scene_it_names_and_a_layer_that_cannot_be_read_leaves_it_whole(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-layers");
    let files = |id: &str| -> Vec<std::path::PathBuf> { given.plugin.scene(id).layers.iter().map(|layer| layer.file.clone()).collect() };
    let (night, pale) = (files(NIGHT), files(PALE));
    assert_eq!((night.len(), pale.len()), (2, 3), "the scenes the fixture draws");
    let gone = pale[1].clone();
    std::fs::remove_file(&gone).expect("a layer taken away after the scenes were read");
    // Mended to the new fact (b4900): the tiles' pictures are held by the card's own cache, at the size of a tile, and no longer by the cache of the pictures that are drawn at their file's size.
    let held = |cx: &mut TestAppContext, files: &[std::path::PathBuf]| cx.update(|cx| files.iter().filter(|file| crate::chat_ui::scene_card::holds_picture(cx, file)).count());
    let (_guard, handle, _card) = card_window(cx, ThreadBackground::Glyphs);
    let boxes = settle(cx, handle);
    assert_eq!(held(cx, &night), 2, "the layers of the dark scene are asked for as the tiles draw them");
    let readable: Vec<std::path::PathBuf> = pale.iter().filter(|file| **file != gone).cloned().collect();
    assert_eq!(held(cx, &readable), 2, "and so are the layers of the pale one that can be read, as they were");
    for word in ["glyphs", "off"] {
        assert!(boxes.has(&tile(word)), "{word}: its tile is there");
    }
    assert!(boxes.has(&tile(&key(PALE))) && boxes.has(&tile(&key(NIGHT))), "and so are the tiles of both scenes, the one with a layer that is gone too");
}

/// The project of the front tab that the window gives the card: a folder's name, the folder its table is written under, and what the table says.
fn alpha(own: Option<ThreadBackground>) -> Front {
    Front { name: "alpha".to_string(), folder: "/work/alpha".to_string(), own }
}

#[gpui_kit::test]
fn a_card_with_no_project_behind_it_has_no_choices_at_its_head(cx: &mut TestAppContext) {
    let (_guard, handle, card) = card_window(cx, ThreadBackground::Glyphs);
    let boxes = settle(cx, handle);
    assert!(!boxes.has("scene-card-scope-all") && !boxes.has("scene-card-scope-this") && !boxes.has("scene-card-reset"), "the front tab is in no project");
    assert!(!said(cx, &card).contains("scene card scope"), "and the card says nothing of a scope");
}

#[gpui_kit::test]
fn where_the_front_tab_is_in_a_project_the_card_has_two_choices_and_opens_on_all_projects_while_the_project_says_nothing(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-2");
    let (_guard, handle, card) = card_window_in(cx, night(), Some(alpha(None)));
    let boxes = settle(cx, handle);
    assert!(boxes.has("scene-card-scope-all") && boxes.has("scene-card-scope-this"), "All projects and This project");
    let (all, this) = (boxes.at("scene-card-scope-all"), boxes.at("scene-card-scope-this"));
    assert!(same(all.y, this.y) && all.x < this.x, "one track, all projects first: {all:?} {this:?}");
    assert!(!boxes.has("scene-card-reset"), "a project that says nothing has nothing to go back from");
    let told = said(cx, &card);
    assert!(told.contains("scene card scope: all project alpha, the project says nothing"), "{told}");
    assert!(told.contains(&format!("stands {}", key(NIGHT))), "the general background stands: {told}");
}

#[gpui_kit::test]
fn a_choice_for_all_projects_is_the_general_key_and_a_choice_for_this_project_is_the_projects_own(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-3");
    let (_guard, handle, card) = card_window_in(cx, ThreadBackground::Glyphs, Some(alpha(None)));
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    click(cx, handle, &tile(&key(PALE)));
    assert_eq!(told.borrow().last(), Some(&Heard::Save(changes(morning(), Scope::All, Some(&alpha(None))))), "all projects: the general key");
    assert!(matches!(told.borrow().last(), Some(Heard::Save(written)) if written.iter().all(|change| matches!(change, Change::Set { key: "thread_background", .. }))));
    click(cx, handle, "scene-card-scope-this");
    assert_eq!(told.borrow().last(), Some(&Heard::Try(None)), "the choice puts the pointer on what stands for the project and tries nothing");
    click(cx, handle, &tile("off"));
    let Some(Heard::Save(written)) = told.borrow().last().cloned() else { panic!("{:?}", told.borrow()) };
    assert_eq!(written, [Change::SetForProject { folder: "/work/alpha".to_string(), table: "", key: "thread_background", value: Setting::Text("off".to_string()) }], "this project: its table");
}

#[gpui_kit::test]
fn a_project_with_a_background_of_its_own_opens_on_this_project_with_its_tick_and_a_way_back(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-4");
    let own = alpha(Some(morning()));
    let (_guard, handle, card) = card_window_in(cx, ThreadBackground::Glyphs, Some(own.clone()));
    let (told, _listening) = listening(cx, &card);
    let boxes = settle(cx, handle);
    let now = said(cx, &card);
    assert!(now.contains(&format!("stands {}", key(PALE))) && now.contains(&format!("scene card scope: this project alpha, the project says {}", key(PALE))), "{now}");
    assert!(boxes.has("scene-card-reset"), "the way back is there");
    click(cx, handle, "scene-card-reset");
    assert_eq!(told.borrow().last(), Some(&Heard::Save(forget(&own))), "it takes the project's key out of its table");
    click(cx, handle, "scene-card-scope-all");
    let all = said(cx, &card);
    assert!(all.contains("stands glyphs"), "all projects: the general background stands: {all}");
    assert!(!drawn(cx, handle).has("scene-card-reset"), "and the way back is not drawn");
    click(cx, handle, &tile(&key(NIGHT)));
    let Some(Heard::Save(written)) = told.borrow().last().cloned() else { panic!("{:?}", told.borrow()) };
    assert!(written.contains(&forget(&own)[0]), "a choice for all projects takes the front project's own key out, or its Threads would go on wearing it: {written:?}");
}

#[gpui_kit::test]
fn the_choice_of_what_already_stands_for_this_project_is_written_in_its_table_and_for_all_projects_it_only_puts_the_card_away(cx: &mut TestAppContext) {
    let (_guard, handle, card) = card_window_in(cx, ThreadBackground::Glyphs, Some(alpha(None)));
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    click(cx, handle, &tile("glyphs"));
    assert_eq!(told.borrow().last(), Some(&Heard::Close), "all projects: the one that stands is chosen, so nothing is written");
    click(cx, handle, "scene-card-scope-this");
    click(cx, handle, &tile("glyphs"));
    let Some(Heard::Save(written)) = told.borrow().last().cloned() else { panic!("{:?}", told.borrow()) };
    assert_eq!(
        written,
        [Change::SetForProject { folder: "/work/alpha".to_string(), table: "", key: "thread_background", value: Setting::Text("glyphs".to_string()) }],
        "this project: the same background is still its own choice, kept when the general one changes"
    );
}

/// The front Thread as the window gives it to the card: the id its choice is kept by, and what it chose for itself.
fn mine(own: Option<ThreadBackground>) -> ThreadFront {
    ThreadFront { id: "session-one".to_string(), own }
}

#[gpui_kit::test]
fn where_the_front_thread_has_an_id_the_card_has_a_third_choice_after_the_project_s_and_opens_on_all_projects_while_the_thread_chose_nothing(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-5");
    let (_guard, handle, card) = card_window_for(cx, night(), Some(alpha(None)), Some(mine(None)));
    let boxes = settle(cx, handle);
    let (all, this, thread) = (boxes.at("scene-card-scope-all"), boxes.at("scene-card-scope-this"), boxes.at("scene-card-scope-thread"));
    assert!(same(all.y, this.y) && same(this.y, thread.y) && all.x < this.x && this.x < thread.x, "one track, the widest first: {all:?} {this:?} {thread:?}");
    assert!(!boxes.has("scene-card-reset"), "a Thread that chose nothing has nothing to go back from");
    let told = said(cx, &card);
    assert!(told.contains("scene card scope: all project alpha, the project says nothing"), "the line of the project is as it was: {told}");
    assert!(told.contains("scene card thread: scope all, the thread says nothing"), "{told}");
    assert!(told.contains(&format!("stands {}", key(NIGHT))), "the general background stands: {told}");
}

#[gpui_kit::test]
fn a_thread_in_no_project_has_two_choices_all_projects_and_this_thread(cx: &mut TestAppContext) {
    let (_guard, handle, _card) = card_window_for(cx, ThreadBackground::Glyphs, None, Some(mine(None)));
    let boxes = settle(cx, handle);
    assert!(boxes.has("scene-card-scope-all") && boxes.has("scene-card-scope-thread"), "All projects and This Thread");
    assert!(!boxes.has("scene-card-scope-this"), "there is no project to choose for");
}

#[gpui_kit::test]
fn a_choice_for_this_thread_is_told_with_its_id_and_changes_nothing_in_the_file(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-6");
    let (_guard, handle, card) = card_window_for(cx, ThreadBackground::Glyphs, Some(alpha(None)), Some(mine(None)));
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    click(cx, handle, "scene-card-scope-thread");
    assert_eq!(told.borrow().last(), Some(&Heard::Try(None)), "the choice puts the pointer on what stands for the Thread and tries nothing");
    click(cx, handle, &tile(&key(NIGHT)));
    assert_eq!(told.borrow().last(), Some(&Heard::SaveThread("session-one".to_string(), night())));
    assert!(told.borrow().iter().all(|heard| !matches!(heard, Heard::Save(_))), "nothing of the file is written for a Thread: {:?}", told.borrow());
}

#[gpui_kit::test]
fn what_a_thread_that_chose_nothing_shows_as_the_one_that_stands_is_its_project_s_and_choosing_that_very_one_is_still_a_choice(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-7");
    let (_guard, handle, card) = card_window_for(cx, ThreadBackground::Glyphs, Some(alpha(Some(morning()))), Some(mine(None)));
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    assert!(said(cx, &card).contains("scene card scope: this project alpha"), "the project has one of its own, so the card opens on it");
    click(cx, handle, "scene-card-scope-thread");
    assert!(said(cx, &card).contains(&format!("stands {}", key(PALE))), "a Thread follows its project: {}", said(cx, &card));
    click(cx, handle, &tile(&key(PALE)));
    assert_eq!(told.borrow().last(), Some(&Heard::SaveThread("session-one".to_string(), morning())), "kept for the Thread, so it stays when the project's changes");
}

#[gpui_kit::test]
fn a_thread_with_a_background_of_its_own_opens_on_this_thread_with_its_tick_and_a_way_back_to_its_project(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-8");
    let (_guard, handle, card) = card_window_for(cx, ThreadBackground::Glyphs, Some(alpha(Some(morning()))), Some(mine(Some(night()))));
    let (told, _listening) = listening(cx, &card);
    let boxes = settle(cx, handle);
    let now = said(cx, &card);
    assert!(now.contains(&format!("stands {}", key(NIGHT))) && now.contains(&format!("scene card thread: scope thread, the thread says {}", key(NIGHT))), "{now}");
    assert!(boxes.has("scene-card-reset"), "the way back is there");
    click(cx, handle, "scene-card-reset");
    assert_eq!(told.borrow().last(), Some(&Heard::Follow("session-one".to_string())), "it takes the Thread's own choice away: it follows its project");
    click(cx, handle, "scene-card-scope-this");
    assert!(said(cx, &card).contains(&format!("stands {}", key(PALE))), "for the project the one of its table stands: {}", said(cx, &card));
}

#[gpui_kit::test]
fn the_choice_of_the_front_thread_goes_away_with_it_and_the_card_goes_back_to_all_projects(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-9");
    let (_guard, handle, card) = card_window_for(cx, ThreadBackground::Glyphs, None, Some(mine(Some(night()))));
    settle(cx, handle);
    assert!(said(cx, &card).contains("scene card thread: scope thread"));
    cx.update(|cx| card.update(cx, |card, cx| card.set_thread(None, cx)));
    let told = said(cx, &card);
    assert!(!told.contains("scene card thread") && told.contains("stands glyphs"), "the tab that was in front has no Thread now: all projects, and the general background stands: {told}");
    assert!(!drawn(cx, handle).has("scene-card-scope-thread"));
}

#[gpui_kit::test]
fn a_front_tab_that_leaves_its_project_keeps_the_card_on_this_thread_and_a_choice_there_is_the_thread_s_and_not_every_project_s(cx: &mut TestAppContext) {
    let _given = Given::scenes("scene-card-set-10");
    let (_guard, handle, card) = card_window_for(cx, ThreadBackground::Glyphs, Some(alpha(None)), Some(mine(Some(night()))));
    let (told, _listening) = listening(cx, &card);
    settle(cx, handle);
    assert!(said(cx, &card).contains("scene card thread: scope thread"), "a Thread that has a scene of its own opens on it: {}", said(cx, &card));
    cx.update(|cx| card.update(cx, |card, cx| card.set_front(None, cx)));
    settle(cx, handle);
    let now = said(cx, &card);
    assert!(now.contains("scene card thread: scope thread"), "the tab is in no project now but still shows its Thread, so the card stays on it: {now}");
    click(cx, handle, &tile(&key(PALE)));
    assert_eq!(told.borrow().last(), Some(&Heard::SaveThread("session-one".to_string(), morning())), "kept for the Thread: {:?}", told.borrow());
    assert!(told.borrow().iter().all(|heard| !matches!(heard, Heard::Save(_))), "no background of every project is written for it: {:?}", told.borrow());
}
