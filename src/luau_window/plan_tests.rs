//! Which plugins of Luau code a window runs, and the code of each (b2711): the plugins that this computer's file turns on, read from this computer's folder and approved on it, and each left
//! out with its words when it is not. Files are read and none is run.

use super::plan::{LeftOut, Plan};
use super::world_tests::World;

fn ran(plan: &Plan) -> Vec<&str> {
    plan.run.iter().map(|run| run.found.id.as_str()).collect()
}

fn left_out<'a>(plan: &'a Plan, id: &str) -> &'a str {
    plan.left_out.iter().find(|left| left.id == id).map(|left| left.why.as_str()).unwrap_or_else(|| panic!("{id} was not left out: {:?}", plan.left_out))
}

#[test]
fn a_plugin_that_is_on_and_was_approved_here_runs_from_the_code_that_was_read() {
    let world = World::new("window-plan-runs");
    world.plugin("hello", "print('hi')");
    world.write("hello", "lib/words.luau", "return 'a'");
    world.approve("hello");

    let plan = world.plan(&["hello"]);
    assert_eq!(ran(&plan), ["hello"]);
    assert!(plan.left_out.is_empty(), "{:?}", plan.left_out);
    let run = &plan.run[0];
    assert_eq!(run.bundle.file("init.luau"), Some(&b"print('hi')"[..]));
    assert_eq!(run.bundle.file("lib/words.luau"), Some(&b"return 'a'"[..]));
    // The engine behind the code is given the digest of what was read, so that it judges the approval by the bytes that run and not by a second look at the folder.
    assert_eq!(run.found.run_sha256.as_deref(), Some(run.bundle.digest()));
    assert_eq!(plan.data_dir, world.data());
}

#[test]
fn a_plugin_that_nobody_approved_on_this_computer_is_left_out_and_nothing_of_it_runs() {
    let world = World::new("window-plan-unapproved");
    world.plugin("hello", "print('hi')");

    let plan = world.plan(&["hello"]);
    assert!(plan.run.is_empty(), "{:?}", ran(&plan));
    assert!(left_out(&plan, "hello").contains("not what was approved on this computer"));
}

#[test]
fn code_that_was_written_after_the_approval_is_not_what_runs_and_the_code_that_is_approved_again_is() {
    let world = World::new("window-plan-changed");
    world.plugin("hello", "return 1");
    world.write("hello", "lib/words.luau", "return 'a'");
    world.approve("hello");
    assert_eq!(ran(&world.plan(&["hello"])), ["hello"]);

    // A file that is edited, a file that is added: either is code that nobody approved.
    world.write("hello", "lib/words.luau", "return 'b'");
    assert!(left_out(&world.plan(&["hello"]), "hello").contains("not what was approved"));
    world.write("hello", "lib/words.luau", "return 'a'");
    assert_eq!(ran(&world.plan(&["hello"])), ["hello"], "put back as it was approved, it is what was approved");
    world.write("hello", "lib/more.luau", "return 'c'");
    assert!(world.plan(&["hello"]).run.is_empty(), "a file that was added");

    world.approve("hello");
    let plan = world.plan(&["hello"]);
    assert_eq!(ran(&plan), ["hello"], "approved as it is now");
    assert_eq!(plan.run[0].bundle.file("lib/more.luau"), Some(&b"return 'c'"[..]));
}

#[test]
fn a_manifest_that_was_edited_after_the_approval_leaves_the_plugin_out_as_well() {
    let world = World::new("window-plan-manifest");
    world.plugin("hello", "return 1");
    world.approve("hello");
    let manifest = world.dir("hello").join("plugin.toml");
    let edited = std::fs::read_to_string(&manifest).unwrap().replace("version = \"0.1.0\"", "version = \"0.2.0\"");
    std::fs::write(&manifest, edited).unwrap();
    assert!(left_out(&world.plan(&["hello"]), "hello").contains("not what was approved"));
}

#[test]
fn what_is_off_what_is_a_program_and_what_is_no_plugins_name_are_not_the_plans_business() {
    let world = World::new("window-plan-others");
    world.plugin("hello", "return 1");
    world.plugin("quiet", "return 1");
    world.approve("hello");
    world.approve("quiet");
    // A plugin that is a program: its folder has no kind `luau`.
    std::fs::create_dir_all(world.dir("prog")).unwrap();
    std::fs::write(world.dir("prog").join("plugin.toml"), "id = \"prog\"\nname = \"Prog\"\nversion = \"0.1.0\"\nrun = [\"/bin/true\"]\n").unwrap();

    // `quiet` is not turned on; `prog` is a program; `gone` is not there; and `../hello` is not a name that a plugin has, however a file came to say it.
    let plan = world.plan(&["hello", "prog", "gone", "../hello", ""]);
    assert_eq!(ran(&plan), ["hello"]);
    assert!(plan.left_out.is_empty(), "{:?}", plan.left_out);
    assert!(world.plan(&[]).run.is_empty());
}

#[test]
fn safe_mode_and_a_cursio_that_is_too_old_leave_a_plugin_out_with_the_words_that_say_which() {
    let world = World::new("window-plan-refused");
    world.plugin("hello", "return 1");
    world.approve("hello");

    let mut wanted = world.wanted(&["hello"]);
    wanted.safe_mode = true;
    let plan = super::plan::plan(&wanted, crate::plugin_host::ApprovalStore::load(&world.data()));
    assert!(plan.run.is_empty());
    assert_eq!(plan.left_out, [LeftOut { id: "hello".into(), why: "safe mode runs no plugin".into() }]);

    // A Cursio older than the one that the manifest names reads no such plugin: the turn-on says so, and a file that was edited by hand is told the same.
    let mut wanted = world.wanted(&["hello"]);
    wanted.running = "0.1.0-alpha.5".into();
    let plan = super::plan::plan(&wanted, crate::plugin_host::ApprovalStore::load(&world.data()));
    assert!(plan.run.is_empty());
    let why = left_out(&plan, "hello");
    assert!(why.contains("needs Cursio") && why.contains("0.1.0-alpha.5"), "{why}");
}

#[test]
fn the_plugins_come_in_the_order_of_their_ids_and_each_is_planned_once() {
    let world = World::new("window-plan-order");
    for id in ["b", "c", "a"] {
        world.plugin(id, "return 1");
        world.approve(id);
    }
    assert_eq!(ran(&world.plan(&["c", "a", "b", "a"])), ["a", "b", "c"]);
}

#[test]
fn a_file_that_is_a_link_out_of_the_folder_is_pinned_and_never_given_to_the_code() {
    // The code that the folder holds is what is approved, and a link that leads out of it is pinned by what it leads to (as the approval pins it) and refused by the loader: the plan keeps
    // the refusal beside the code, so the VM that is started from it cannot read what the folder does not hold.
    #[cfg(unix)]
    {
        let world = World::new("window-plan-link");
        world.plugin("hello", "return 1");
        let outside = world.plugins().join("outside.luau");
        std::fs::write(&outside, "return 'outside'").unwrap();
        crate::os_fs::symlink(&outside, world.dir("hello").join("lib.luau")).unwrap();
        world.approve("hello");
        let plan = world.plan(&["hello"]);
        assert_eq!(ran(&plan), ["hello"]);
        let bundle = &plan.run[0].bundle;
        assert!(bundle.file("lib.luau").is_none());
        assert_eq!(bundle.refusal("lib.luau"), Some("is outside the plugin's folder"));
    }
}
