//! The folder that omp and Pi file the sessions of a project in, where the letters of the project's place are Cyrillic (Windows). A shell that was given `cd ТЕСТ ПРОЕКТ С ПРОБЕЛОМ` is in the same
//! folder as one that was given the name as it is spelled, and the agent filed its sessions under the letters it was started with. The folders of the agents that are named by the place
//! were found by letters of ASCII and not of any other, so the sessions of such a project were not told.

use super::project_bound_tests::omp_file;
use super::*;
use crate::testkit::odd::Odd;

#[test]
fn a_folder_that_omp_and_pi_filed_under_the_other_case_of_cyrillic_letters_is_the_folder_of_the_project() {
    let odd = Odd::new("sessions-case");
    let now = SystemTime::now();
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    // The agent ran where a shell was given `cd ТЕСТ ПРОЕКТ С ПРОБЕЛОМ`: the place is the same one, and the letters of it are capitals.
    let typed = project.parent().unwrap().join(project.file_name().unwrap().to_string_lossy().to_uppercase());
    assert!(crate::os_fs::same_place(&typed, &project) && typed != project, "{typed:?}");
    let home = odd.path().join("omp");
    omp_file(&home, &typed, "o-1", "asked in o", 30, now);
    for product in [Product::Omp, Product::Pi] {
        let found = omp_sessions(product, std::slice::from_ref(&project), &home, now, true, Reach::ALL);
        assert_eq!(found.into_iter().map(|past| past.id).collect::<Vec<_>>(), ["o-1"], "{product:?}: the folder {} is the project's", omp_folder(&typed));
    }
}

#[test]
fn the_name_of_a_folder_is_told_by_the_letters_of_any_alphabet_in_either_case() {
    use crate::vendors::after_name;
    assert_eq!(after_name("--C--cp-ТЕСТ ПРОЕКТ--", "--c--cp-тест проект"), Some("--"));
    assert_eq!(after_name("--C--cp-Тест-а--", "--C--cp-Тест"), Some("-а--"));
    assert_eq!(after_name("--C--cp-ТЕСТ", "--c--cp-тест"), Some(""));
    assert_eq!(after_name("--C--cp-ТЕС", "--c--cp-тест"), None, "a prefix that is longer than the name is none");
    assert_eq!(after_name("--C--cp-Тест", "--C--cp-Тесб"), None, "another letter is another letter");
    assert_eq!(after_name("--C--cp-ТЕСТ--", "--C--cp-ТЕСТ-Б"), None);
}
