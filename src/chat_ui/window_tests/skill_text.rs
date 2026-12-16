//! «Insert text» on a skill of the `/` list, in the real window: a skill that has a file on this computer gives its instructions to the field as words to change, by the pointer and by the keys the
//! list already has; nothing is sent, attached or run; the file stays as it was; and a file that cannot give its words, or a field that moved while it was read, changes nothing and says why. What
//! is read is values (the words of the field, the rows, the notes of the Thread, the bytes of the file, what was told to the agent), never a size, a colour or a gap.

use super::draft_stash::{key, on_a_link};
use super::mentions_and_drafts::click_on;
use super::*;
use crate::chat_offer::Skill;

const RELEASE: &str = "---\nname: release\ndescription: Ship a release\n---\n\n# Release\n\n1. Run the tests.\n2. Tag the version.\n3. Publish the package.\n";
const RELEASE_WORDS: &str = "# Release\n\n1. Run the tests.\n2. Tag the version.\n3. Publish the package.";

/// A skill file in a folder of its own, as an agent keeps one.
fn skill_file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let folder = dir.join("skills").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("SKILL.md");
    std::fs::write(&path, text).unwrap();
    path
}

fn skill(name: &str, badge: &str, path: &Path, foreign: bool) -> Skill {
    Skill { name: name.into(), about: format!("About {name}"), badge: badge.into(), path: path.to_path_buf(), foreign }
}

struct Scene {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<ChatView>,
    dir: PathBuf,
    release: PathBuf,
}

/// A Thread of Claude with the skill `release` of the project and `styleguide` of another agent's folder, whose files are in a folder of this run's own. The keyboard is in the field.
fn scene(cx: &mut TestAppContext, name: &str) -> Scene {
    let (guard, handle, terminal, view) = on_a_link(cx, "Claude Code", true);
    let dir = crate::testkit::scratch::fresh(name);
    let release = skill_file(&dir, "release", RELEASE);
    let styleguide = dir.join("cursor-rules").join("styleguide.md");
    std::fs::create_dir_all(styleguide.parent().unwrap()).unwrap();
    std::fs::write(&styleguide, "---\ndescription: House style\n---\nUse tabs.\nNo trailing spaces.\n").unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let skills = vec![skill("release", "Project", &release, false), skill("styleguide", "Cursor", &styleguide, true)];
    view.update(cx, |view, _| {
        view.mentions.skilling = false;
        view.mentions.skills = Some(Arc::new(skills));
    });
    Scene { _guard: guard, handle, terminal, view, dir, release }
}

/// The words are typed into the field as a hand types them, the caret after them, and the list of offers is made for them.
fn type_words(cx: &mut TestAppContext, scene: &Scene, text: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn draft(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| scene.view.read(cx).draft(cx))
}

fn rows(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    cx.update(|cx| scene.view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

fn chosen(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    cx.update(|cx| scene.view.read(cx).offers().and_then(|(rows, at)| rows.get(at).cloned()))
}

/// Whether the keyboard is on the action of the chosen row, none where no list is open.
fn on_action(cx: &mut TestAppContext, scene: &Scene) -> Option<bool> {
    cx.update(|cx| scene.view.read(cx).offering.as_ref().map(|offering| offering.aside))
}

fn press(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        for _ in 0..2 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    key(cx, scene.handle, keys);
}

/// The menu key (`Shift-F10`, `Menu`) as the window hears it: the action of the workspace's keymap, which a window of one Thread has no workspace to bind.
fn menu_key(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        for _ in 0..2 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    dispatch_action(cx, scene.handle, Box::new(crate::actions::ContextMenu));
}

/// The lines of the Thread that the window said of its own, quietly.
fn said_in_the_thread(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    cx.update(|cx| {
        let log = scene.terminal.read(cx).chat().expect("a conversation");
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::Note { text, bad: false } => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The list is drawn until the action of the chosen row stands in it, and the pointer presses it.
fn press_the_action(cx: &mut TestAppContext, scene: &Scene) {
    let at = cx.update(|cx| scene.view.read(cx).offers().map(|(_, at)| at)).expect("a list is open");
    cx.update_window(scene.handle, |_, window, cx| {
        for _ in 0..4 {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            if crate::probe::all().contains(&format!("offer-text-{at}:")) {
                break;
            }
        }
        click_on(window, cx, &format!("offer-text-{at}"));
    })
    .unwrap();
    cx.run_until_parked();
}

fn caret(cx: &mut TestAppContext, scene: &Scene) -> usize {
    cx.update(|cx| scene.view.read(cx).composer.read(cx).cursor())
}

#[gpui_kit::test]
fn only_a_skill_of_this_computers_folders_has_the_action_and_only_while_it_is_the_chosen_row(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-where");
    type_words(cx, &scene, "/re");
    let all = rows(cx, &scene);
    let at_release = all.iter().position(|row| row == "/release").expect("the skill is offered");
    let at_command = all.iter().position(|row| row == "/restart").expect("a command of the window is offered");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| view.offer_point(at_command, cx));
        for _ in 0..3 {
            window.render_frame(cx);
        }
        crate::probe::forget();
        window.render_frame(cx);
        let drawn = crate::probe::all();
        assert!(!drawn.contains("offer-text-"), "a command has no file to give: {drawn}");
        scene.view.update(cx, |view, cx| view.offer_point(at_release, cx));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let drawn = crate::probe::all();
        assert!(drawn.contains(&format!("offer-text-{at_release}:")), "the chosen skill has it: {drawn}");
        assert_eq!(drawn.matches("offer-text-").count(), 1, "and no other row has it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_it_puts_the_instructions_where_the_typed_word_stood_and_keeps_the_words_round_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-press");
    // The typed word is the first of the message, and more words follow it; the caret is in the word.
    type_words(cx, &scene, "/rele and then some");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_cursor_position(gpui_kit::component::input::Position { line: 0, character: 5 }, window, cx));
            view.offer(cx);
        })
    })
    .unwrap();
    assert_eq!(chosen(cx, &scene).as_deref(), Some("/release"), "the skill is the row that is chosen");
    let before = std::fs::read(&scene.release).unwrap();
    forget_told();
    press_the_action(cx, &scene);
    assert_eq!(draft(cx, &scene), format!("{RELEASE_WORDS} and then some"), "the words stand for the typed word, and the words round it are as they were");
    assert_eq!(rows(cx, &scene), Vec::<String>::new(), "the list is let go of");
    assert_eq!(caret(cx, &scene), RELEASE_WORDS.len(), "the caret is after what was put in");
    assert!(said_so().is_empty(), "nothing was sent: {:?}", said_so());
    assert!(cx.update(|cx| scene.view.read(cx).attached().is_empty()), "no file goes along");
    assert_eq!(std::fs::read(&scene.release).unwrap(), before, "the skill's file is the same bytes");
}

#[gpui_kit::test]
fn the_keyboard_reaches_it_with_the_arrow_to_the_right_where_the_field_would_not_move_and_return_takes_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-keys");
    type_words(cx, &scene, "/rele");
    assert_eq!(chosen(cx, &scene).as_deref(), Some("/release"));
    assert_eq!(on_action(cx, &scene), Some(false));
    press(cx, &scene, "right");
    assert_eq!(on_action(cx, &scene), Some(true), "the keyboard is on the action");
    assert_eq!(draft(cx, &scene), "/rele", "nothing was put in yet");
    press(cx, &scene, "enter");
    assert_eq!(draft(cx, &scene), RELEASE_WORDS);
    assert_eq!(on_action(cx, &scene), None, "the list is let go of");
    assert!(said_so().is_empty(), "Return took the action and did not send");
}

#[gpui_kit::test]
fn the_menu_key_goes_onto_it_wherever_the_caret_is_and_tab_takes_it_as_return_does(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-menu-key");
    type_words(cx, &scene, "/rele and more");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_cursor_position(gpui_kit::component::input::Position { line: 0, character: 5 }, window, cx));
            view.offer(cx);
        })
    })
    .unwrap();
    press(cx, &scene, "right");
    assert_eq!(on_action(cx, &scene), Some(false), "the caret is not at the end of the words: the arrow is the field's, and moves the caret");
    assert_eq!(caret(cx, &scene), 6);
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_cursor_position(gpui_kit::component::input::Position { line: 0, character: 5 }, window, cx));
            view.offer(cx);
        })
    })
    .unwrap();
    menu_key(cx, &scene);
    assert_eq!(on_action(cx, &scene), Some(true), "the menu key goes onto the action");
    menu_key(cx, &scene);
    assert_eq!(on_action(cx, &scene), Some(false), "and the same key gives the row back");
    menu_key(cx, &scene);
    press(cx, &scene, "tab");
    assert_eq!(draft(cx, &scene), format!("{RELEASE_WORDS} and more"));
}

#[gpui_kit::test]
fn the_arrows_that_choose_the_left_arrow_and_escape_give_the_row_back_and_nothing_is_put_in(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-back");
    type_words(cx, &scene, "/rele");
    press(cx, &scene, "right");
    assert_eq!(on_action(cx, &scene), Some(true));
    press(cx, &scene, "left");
    assert_eq!(on_action(cx, &scene), Some(false), "the left arrow gives the row back");
    assert_eq!(caret(cx, &scene), 5, "and does not move the caret");
    press(cx, &scene, "right");
    press(cx, &scene, "escape");
    assert_eq!(on_action(cx, &scene), Some(false), "Escape gives the row back first");
    press(cx, &scene, "right");
    press(cx, &scene, "down");
    assert_eq!(on_action(cx, &scene), Some(false), "an arrow that chooses leaves the action");
    press(cx, &scene, "escape");
    assert_eq!(on_action(cx, &scene), None, "Escape on the row lets the list go, as it did");
    assert_eq!(draft(cx, &scene), "/rele", "the words that were typed are as they were");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn the_skill_that_is_chosen_the_usual_way_is_still_its_name_and_a_skill_of_another_agent_still_goes_as_its_file(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-usual");
    type_words(cx, &scene, "/rele");
    press(cx, &scene, "enter");
    assert_eq!(draft(cx, &scene), "/release ", "Return on the skill is its name, as it was");
    assert!(cx.update(|cx| scene.view.read(cx).attached().is_empty()), "an agent's own skill is known by its name");
    type_words(cx, &scene, "/style");
    press(cx, &scene, "tab");
    assert_eq!(draft(cx, &scene), "/styleguide ", "Tab is Return");
    let styleguide = scene.dir.join("cursor-rules").join("styleguide.md");
    assert_eq!(cx.update(|cx| scene.view.read(cx).attached()), [styleguide.to_str().unwrap()], "another agent's skill goes along as its file");
}

#[gpui_kit::test]
fn the_action_on_a_skill_of_another_agent_puts_its_words_in_and_attaches_nothing(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-foreign");
    type_words(cx, &scene, "/style");
    assert_eq!(chosen(cx, &scene).as_deref(), Some("/styleguide"));
    press_the_action(cx, &scene);
    assert_eq!(draft(cx, &scene), "Use tabs.\nNo trailing spaces.");
    assert!(cx.update(|cx| scene.view.read(cx).attached().is_empty()), "its path does not go along");
}

#[gpui_kit::test]
fn one_undo_gives_the_typed_word_back_and_the_words_are_kept_for_a_restart(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("skill-text-undo");
    let scene = scene(cx, "skill-text-undo");
    type_words(cx, &scene, "/rele");
    press(cx, &scene, "right");
    press(cx, &scene, "enter");
    assert_eq!(draft(cx, &scene), RELEASE_WORDS);
    cx.executor().advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
    let keys = cx.update(|cx| scene.view.read(cx).draft_keys_all(cx));
    let saved = crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).expect("the draft was kept");
    assert_eq!(saved.text, RELEASE_WORDS, "what a restart brings back is the words that stand in the field, to be changed");
    press(cx, &scene, "secondary-z");
    assert_eq!(draft(cx, &scene), "/rele", "one Undo takes all of it back");
    press(cx, &scene, "secondary-shift-z");
    assert_eq!(draft(cx, &scene), RELEASE_WORDS, "and Redo puts it in again");
}

#[gpui_kit::test]
fn a_step_taken_out_of_the_words_before_sending_is_the_message_that_goes_and_no_skill_goes_with_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-send");
    let before = std::fs::read(&scene.release).unwrap();
    type_words(cx, &scene, "/rele");
    press(cx, &scene, "right");
    press(cx, &scene, "enter");
    let edited = RELEASE_WORDS.replace("\n3. Publish the package.", "");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(edited.clone(), window, cx)));
    })
    .unwrap();
    forget_told();
    press(cx, &scene, "enter");
    assert_eq!(said_so(), [chat::Input::Say { text: edited.clone(), files: Vec::new() }], "the agent is told the edited words, with no file and no name of the skill");
    assert!(!edited.contains("Publish"));
    assert_eq!(std::fs::read(&scene.release).unwrap(), before, "the original is byte for byte what it was");
}

#[gpui_kit::test]
fn two_skills_of_one_name_from_two_projects_give_each_its_own_words(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-twins");
    let other = crate::testkit::scratch::fresh("skill-text-twins-other");
    let second = skill_file(&other, "release", "---\nname: release\n---\nThe other project's way: just push.\n");
    let both = vec![skill("release", "Project", &scene.release, false), skill("release", "Claude", &second, false)];
    scene.view.update(cx, |view, _| view.mentions.skills = Some(Arc::new(both)));
    type_words(cx, &scene, "/rele");
    assert_eq!(rows(cx, &scene)[..2], ["/release", "/release"], "both are offered under the one name");
    // The second of the two rows, and then the first: whichever order the list keeps them in, each gives the words of its own file and the two are not the same.
    press(cx, &scene, "down");
    press(cx, &scene, "right");
    press(cx, &scene, "enter");
    let of_the_second_row = draft(cx, &scene);
    type_words(cx, &scene, "/rele");
    press(cx, &scene, "right");
    press(cx, &scene, "enter");
    let of_the_first_row = draft(cx, &scene);
    let mut given = [of_the_first_row, of_the_second_row];
    given.sort();
    let mut files = [RELEASE_WORDS.to_string(), "The other project's way: just push.".to_string()];
    files.sort();
    assert_eq!(given, files, "the row that was chosen is the file that is read, and not the first of its name");
}

#[gpui_kit::test]
fn a_file_that_cannot_give_its_words_changes_nothing_and_the_thread_says_why(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-refused");
    let cases: [(&str, Box<dyn Fn(&Path)>, &str); 6] = [
        ("gone", Box::new(|path| std::fs::remove_file(path).unwrap()), "it is not there"),
        ("no words", Box::new(|path| std::fs::write(path, "---\nname: release\n---\n\n").unwrap()), "it has no instructions"),
        ("another skill", Box::new(|path| std::fs::write(path, "---\nname: rollout\n---\nGo.").unwrap()), "another skill: /rollout"),
        ("open header", Box::new(|path| std::fs::write(path, "---\nname: release\nGo.").unwrap()), "its header is not closed"),
        ("too big", Box::new(|path| std::fs::write(path, format!("---\nname: release\n---\n{}", "x".repeat(300 * 1024))).unwrap()), "bigger than 256 KB"),
        ("not text", Box::new(|path| std::fs::write(path, [0x72u8, 0xff, 0xfe, 0x6c]).unwrap()), "not text"),
    ];
    for (what, spoil, why) in cases {
        std::fs::write(&scene.release, RELEASE).unwrap();
        spoil(&scene.release);
        type_words(cx, &scene, "/rele");
        press(cx, &scene, "right");
        press(cx, &scene, "enter");
        assert_eq!(draft(cx, &scene), "/rele", "{what}: the field is as it was");
        assert_eq!(chosen(cx, &scene).as_deref(), Some("/release"), "{what}: the list is open again for the word that is still there, on the skill");
        assert_eq!(on_action(cx, &scene), Some(false), "{what}: with the keyboard on the row and not on the action");
        let said = said_in_the_thread(cx, &scene);
        let last = said.last().unwrap_or_else(|| panic!("{what}: the Thread says why"));
        assert!(last.starts_with("Nothing was put in the message from /release: ") && last.contains(why), "{what}: {last}");
    }
    std::fs::write(&scene.release, RELEASE).unwrap();
    type_words(cx, &scene, "/rele");
    press(cx, &scene, "right");
    press(cx, &scene, "enter");
    assert_eq!(draft(cx, &scene), RELEASE_WORDS, "and the same skill works again once its file is whole");
}

#[gpui_kit::test]
fn a_field_or_a_thread_that_moved_while_the_file_was_read_keeps_what_it_has_and_the_thread_says_so(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-moved");
    // The words change after the press, before the answer comes.
    type_words(cx, &scene, "/rele");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.offer_text(None, window, cx);
            assert!(view.skill_text.waiting(), "the file is being read");
            view.composer.update(cx, |input, cx| input.insert(" now".to_string(), window, cx));
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &scene), "/rele now", "what the person typed meanwhile is what stands");
    assert!(said_in_the_thread(cx, &scene).last().is_some_and(|line| line.contains("changed while it was read")));
    // The selection moves.
    type_words(cx, &scene, "/rele");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.offer_text(None, window, cx);
            view.composer.update(cx, |input, cx| input.set_selected_range(1..3, cx));
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &scene), "/rele", "a selection that moved is a field that moved");
    // The agent or the folder that the skills were listed for is another.
    type_words(cx, &scene, "/rele");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.offer_text(None, window, cx);
            view.mentions.skills_for = Some((None, "Codex".into()));
            // The list for that agent is being read, so that this test looks into no folder of its own.
            view.mentions.skilling = true;
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &scene), "/rele", "a Thread that went on with another agent is another Thread");
    assert!(!cx.update(|cx| scene.view.read(cx).skill_text.waiting()), "nothing waits any more");
}

#[gpui_kit::test]
fn a_second_press_takes_the_place_of_the_first_and_a_skill_that_left_the_list_is_not_read(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-latest");
    type_words(cx, &scene, "/rele");
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |view, cx| {
            view.offer_text(None, window, cx);
            // The list is made again for the same word and the press is made again: the first answer is let go of, and the words go in once.
            view.offer(cx);
            view.offer_text(None, window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &scene), RELEASE_WORDS, "the words went in once");
    type_words(cx, &scene, "/rele");
    scene.view.update(cx, |view, _| view.mentions.skills = Some(Arc::new(Vec::new())));
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |view, cx| view.offer_text(None, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &scene), "/rele", "a skill that the list no longer has is not read");
    assert!(said_in_the_thread(cx, &scene).last().is_some_and(|line| line.contains("no longer in the list of skills")));
}

#[gpui_kit::test]
fn words_that_would_fill_the_field_to_where_it_folds_them_over_a_chip_are_refused_whole(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-long");
    let long = "word ".repeat(21 * 1024);
    std::fs::write(&scene.release, format!("---\nname: release\n---\n{long}")).unwrap();
    assert!(long.len() < crate::library::MAX_NATIVE_FILE as usize, "the file is one that the list reads");
    type_words(cx, &scene, "/rele");
    press(cx, &scene, "right");
    press(cx, &scene, "enter");
    assert_eq!(draft(cx, &scene), "/rele", "none of it went in, and none is cut");
    assert!(said_in_the_thread(cx, &scene).last().is_some_and(|line| line.contains("would be longer than 100 KB")));
}

#[gpui_kit::test]
fn a_thread_on_another_computer_lists_no_skills_and_so_offers_no_action(cx: &mut TestAppContext) {
    let scene = scene(cx, "skill-text-far");
    scene.view.update(cx, |view, _| view.local = false);
    type_words(cx, &scene, "/rele");
    cx.update(|cx| {
        let view = scene.view.read(cx);
        let offering = view.offering.as_ref();
        assert!(offering.is_none_or(|offering| offering.rows.iter().all(|row| view.skill_text_for(row).is_none())), "a file of this computer is not read for a Thread that runs on another");
    });
}
