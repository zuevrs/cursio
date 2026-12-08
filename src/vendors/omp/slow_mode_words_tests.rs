//! omp's own `/slow` toggles its slow mode (the flex tier of OpenAI and Google, low priority on an Anthropic subscription) and its usage line is `/slow [on|off]` since 19.4.2
//! (`/slow [on|off|status]` before it): `builtin-modes.ts` of the packages of 19.1.0 and 19.4.8, read and not run. The window's own `/slow MODEL` sets the model role of that
//! name in omp's config; it took every word after `/slow` for a model, so `/slow on` wrote `slow: on` into a person's `config.yml`. The two words of omp's command go to omp.

use super::*;
use crate::acp::omp_rpc::with_test_omp_agent_dir;

const OWN: &str = "modelRoles:\n  default: a/b\n";

fn folder(name: &str) -> std::path::PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("omp-slow-{name}"));
    std::fs::write(dir.join("config.yml"), OWN).unwrap();
    dir
}

#[test]
fn the_words_of_omps_own_slow_command_go_to_omp_and_are_never_written_as_a_model() {
    let dir = folder("words");
    for word in ["on", "off", "status", "ON", "Off"] {
        let line = format!("/slow {word}");
        assert!(with_test_omp_agent_dir(&dir, || try_omp_role_slash(&line)).is_none(), "{line} is omp's own command and not a role of the window's");
    }
    assert_eq!(std::fs::read_to_string(dir.join("config.yml")).unwrap(), OWN, "nothing was written into the config");
    assert!(!dir.join("config.yml.cursio-backup").exists(), "and no copy of it was made, since nothing was changed");
}

#[test]
fn a_model_after_slow_and_a_bare_slow_are_still_the_windows_role_command() {
    let dir = folder("role");
    let said = with_test_omp_agent_dir(&dir, || try_omp_role_slash("/slow x/z")).expect("a role command of the window's");
    assert!(!said.bad, "{}", said.note);
    assert_eq!(said.note, "Model role slow: x/z");
    assert!(std::fs::read_to_string(dir.join("config.yml")).unwrap().contains("slow: x/z"));
    let said = with_test_omp_agent_dir(&dir, || try_omp_role_slash("/slow")).expect("a bare /slow says the role");
    assert_eq!(said.note, "Model role slow: x/z");
    // A model whose name begins with one of the words is a model: only the whole word is omp's.
    let said = with_test_omp_agent_dir(&dir, || try_omp_role_slash("/slow online/model")).expect("a model that begins with `on` is a model");
    assert_eq!(said.note, "Model role slow: online/model");
}
