//! The word a person types to clone a repository. The row that does it is `Open repository...` (a Project is made from an address); other editors and git itself call that `clone`, so the word has
//! to find it as the words of its title do.
use super::*;

#[test]
fn a_person_who_types_clone_finds_the_command_that_opens_a_repository_by_its_address() {
    let words = Command::OpenRepository.keywords();
    for word in ["clone", "repository", "url", "address"] {
        assert!(words.split_whitespace().any(|known| known == word), "{word} finds it: {words}");
    }
}
