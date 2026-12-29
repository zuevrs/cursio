//! A folder that an agent on Windows tells of is the project's by the words of the place, as the folders of an agent's list are (`acp::list`): the folders in any case, a `/`
//! for a `\`, and the `\\?\` that a whole path has in front. A folder that is gone is told by its words alone, because the disk has no true spelling of it to give.

use super::*;

#[test]
fn a_folder_that_is_gone_and_is_said_in_another_spelling_is_in_the_project_and_one_beside_it_is_not() {
    // None of these is on the disk, so `canonical` has nothing to put them right with: the words say.
    let root = Path::new(r"C:\Users\me\proj");
    for said in [r"c:\users\me\PROJ\src", "C:/Users/me/proj/src", r"\\?\C:\Users\me\proj\src", r"c:\Users\me\PROJ"] {
        assert!(in_project(Path::new(said), root), "{said}");
    }
    for other in [r"C:\Users\me\project", r"C:\Users\me", r"C:\Users\me\pro", r"proj\src"] {
        assert!(!in_project(Path::new(other), root), "{other}");
    }
}
