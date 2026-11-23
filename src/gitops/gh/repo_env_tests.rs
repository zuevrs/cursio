//! A person's shell may name a repository and a host for `gh` (`GH_REPO`, `GH_HOST`), and `gh` reads them before it reads the folder it is run in: every pull
//! request, check and issue that the window asks of a project would be those of the repository that the shell names, and a branch of this project would be
//! shown with the pull request of another one. `gh` is run as `git` is, with what names another repository taken away.

// What the one test of this file uses, which only a Unix runs (it is a script of `sh`): where it is not run the imports stand for nothing.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::gitops::tests::{Place, set_gh};

#[cfg(unix)]
#[test]
fn gh_is_run_in_the_folder_of_the_project_whatever_repository_and_host_the_environment_of_the_person_names() {
    let Some(place) = Place::new("gh_repo_env") else { return };
    let repo = place.repo("p");
    let bin = place.dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let saw = place.dir.join("gh-saw");
    // The stand-in says what it was run with: a variable that is not there is `unset`.
    let script = format!("#!/bin/sh\necho \"repo=${{GH_REPO-unset}} host=${{GH_HOST-unset}}\" >> \"{}\"\n", saw.display());
    set_gh(Some(Some(crate::testkit::stage::executable(&bin.join("gh"), script))));
    place.env_is("GH_REPO", "someone/else");
    place.env_is("GH_HOST", "ghe.example.com");

    gh(&repo, &["pr", "view"], None, Duration::from_secs(60)).expect("the stand-in ends well");
    assert_eq!(std::fs::read_to_string(&saw).unwrap().trim(), "repo=unset host=unset", "the folder names the repository and the host, and nothing else does");
}
