//! What dsh's card says of skills (`skills_subdir`, `no_skills_reason`; `p3_11_dsh_skills`): dsh reads the skills of `<its home>/skills` (rank 400,
//! `user-dsh`, in `docs/subsystems/skills.md` of its repository, through the `dsh-base` layer of the profiles that Cursio starts it with), so the
//! card names that folder and gives no reason for having none, and the library says where a skill goes for it. The home is a made-up path:
//! nothing here reads or writes any home.

use super::*;
use crate::library::{Agent as LibAgent, Folders};

#[test]
fn dsh_reads_the_skills_of_a_folder_in_its_home_and_the_card_and_the_library_say_so() {
    let spec = VendorId::Dsh.spec();
    assert_eq!((spec.skills_subdir, spec.no_skills_reason), (Some("skills"), None), "the card names the folder and gives no reason for none");
    assert!(LibAgent::Dsh.has_skills() && LibAgent::Dsh.no_skills_because().is_none());
    // Where a skill goes: `skills` in the folder that the card says dsh keeps its things in (`.dsh`), under a home that is only a path.
    let home = Path::new("/h");
    assert_eq!(Folders::under(home).skills_dir(LibAgent::Dsh), Some(home.join(".dsh").join("skills")));
}
