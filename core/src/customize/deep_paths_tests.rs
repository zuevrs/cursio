//! A skill deep in the library (b2467): the folder of the library is short, and a skill below it whose real path is more than 259 letters long is read from the disk with the `\\?\` in
//! front (`os_fs::canonical`), which `Path::starts_with` does not take for a place below the library's: a skill that the library gave an agent was shown as the person's own.

use super::*;
use crate::testkit::odd::Odd;

#[test]
fn a_skill_deep_in_the_library_is_the_librarys_though_the_system_spells_its_real_path_in_the_long_way() {
    let odd = Odd::new("customize-deep");
    let home = crate::os_fs::canonical(odd.path()).unwrap();
    let world = World::under(&home, None);
    let folder = odd.deep_in(&world.library.skills_dir().join("deep-skill"), 300);
    let file = odd.file(&folder, "SKILL.md", "---\nname: deep-skill\n---\nA skill.\n");
    let real = crate::os_fs::canonical(&file).unwrap();
    assert!(real.to_string_lossy().starts_with(r"\\?\"), "the path is long enough to be spelled in the long way: {}", real.display());
    assert_eq!(source_of(&world, Kind::Skills, &file, "deep-skill", ""), Source::Library);
    // A skill that is as deep and is not in the library is still the person's own.
    let own = odd.deep_in(&home.join(".claude").join("skills").join("mine"), 300);
    let own_file = odd.file(&own, "SKILL.md", "---\nname: mine\n---\nA skill.\n");
    assert_eq!(source_of(&world, Kind::Skills, &own_file, "mine", ""), Source::Own);
}
