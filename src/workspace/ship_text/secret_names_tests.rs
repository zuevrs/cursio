//! What the question of "Write it for me" never carries, by the name of a file: a store of secrets that the list of names did not know (a cluster's `.kube/config`, the values
//! of a Terraform run), and a file that was moved or copied to the name of one (a diff that looks for renames names the part by two names, and the lines are the new file's).

use super::*;

const PLAIN: &str = "PLAIN_LOOKING=value-that-is-not-a-known-shape";

fn facts(diff: String) -> Facts {
    Facts {
        branch: Some("feat/write-it".to_string()),
        diff,
        style: vec!["Add the card".to_string()],
        commits: Vec::new(),
        commits_total: 0,
        root: PathBuf::from("/Users/jane/work/app"),
        home: Some(PathBuf::from("/Users/jane")),
    }
}

fn new_file_diff(name: &str) -> String {
    format!("diff --git a/{name} b/{name}\nnew file mode 100644\nindex 0000000..2222222\n--- /dev/null\n+++ b/{name}\n@@ -0,0 +1,1 @@\n+{PLAIN}\n")
}

/// A name as git writes it in a diff: bare, or in quotes with the bytes of a letter that is no ASCII as octal escapes.
fn written(name: &str) -> String {
    if name.is_ascii() {
        return name.to_string();
    }
    let escaped: String = name.bytes().map(|byte| if byte.is_ascii() { (byte as char).to_string() } else { format!("\\{byte:03o}") }).collect();
    format!("\"{escaped}\"")
}

/// The part of a diff for a file that git moved (`rename`) or copied (`copy`) from `from` to `to`, with one line changed in it.
fn moved_diff(how: &str, from: &str, to: &str) -> String {
    let (head_from, head_to) = (written(&format!("a/{from}")), written(&format!("b/{to}")));
    format!(
        "diff --git {head_from} {head_to}\nsimilarity index 90%\n{how} from {}\n{how} to {}\nindex 1111111..2222222 100644\n--- {head_from}\n+++ {head_to}\n@@ -1,1 +1,1 @@\n-OLD_LINE=1\n+{PLAIN}\n",
        written(from),
        written(to)
    )
}

#[test]
fn a_store_of_secrets_that_the_list_of_names_did_not_know_gives_its_name_and_none_of_its_lines() {
    let names = [
        ".kube/config",
        "deploy/.kube/config",
        "infra/prod.tfvars",
        "infra/prod.auto.tfvars",
        "infra/terraform.tfstate",
        "infra/terraform.tfstate.backup",
        "home/.docker/config.json",
        ".git-credentials",
        "client_secret_1234.json",
        "ops/.vault-token",
        "ops/kubeconfig",
        "backup/vault.kdbx",
    ];
    let mut diff = String::new();
    for name in names {
        diff.push_str(&new_file_diff(name));
    }
    // What is named like one and is not one.
    for shown in ["docs/kube/config.md", "infra/variables.tf", "src/docker/config.json.rs", "src/kube/config.rs"] {
        diff.push_str(&new_file_diff(shown));
    }
    let ask = prompt(&Kind::Commit, &facts(diff));
    assert_eq!(ask.matches(PLAIN).count(), 4, "only the four files that are no store of secrets give their lines: {ask}");
    assert_eq!(ask.matches("the name says it keeps secrets").count(), names.len() * 2, "each is said twice, in the list and in the excerpt: {ask}");
    for named in names {
        assert!(ask.contains(&format!(" A {named} ")), "{named} is named: {ask}");
    }
}

#[test]
fn a_name_that_is_not_a_secret_store_is_not_hidden_for_a_folder_of_the_same_word() {
    for name in ["src/.kube/notes.md", "kube/config", "docs/config.json", "tfvars/readme.md", "terraform.tfstate.d/notes.md"] {
        let ask = prompt(&Kind::Commit, &facts(new_file_diff(name)));
        assert!(ask.contains(PLAIN), "{name} is hidden: {ask}");
    }
}

#[test]
fn a_file_that_is_moved_or_copied_to_the_name_of_a_secret_store_is_not_given_by_its_old_name() {
    for how in ["rename", "copy"] {
        let ask = prompt(&Kind::Commit, &facts(moved_diff(how, "notes.txt", ".env")));
        assert!(!ask.contains(PLAIN), "{how}: the lines of the new `.env` are not in the question: {ask}");
        assert!(ask.contains("the name says it keeps secrets"), "{how}: {ask}");
        assert!(ask.contains("notes.txt -> .env"), "{how}: both names are in the list: {ask}");
    }
}

#[test]
fn a_secret_store_that_is_moved_to_a_plain_name_is_still_a_secret_store() {
    let ask = prompt(&Kind::Commit, &facts(moved_diff("rename", ".env", "settings.txt")));
    assert!(!ask.contains(PLAIN), "the lines were a secret store's a moment ago: {ask}");
    assert!(ask.contains("the name says it keeps secrets"), "{ask}");
}

#[test]
fn a_move_between_two_plain_names_gives_its_lines_and_says_where_the_file_went() {
    let ask = prompt(&Kind::Commit, &facts(moved_diff("rename", "notes.txt", "docs/notes.txt")));
    assert!(ask.contains(PLAIN), "{ask}");
    assert!(ask.contains(" R notes.txt -> docs/notes.txt"), "the list says it as a move: {ask}");
}

#[test]
fn the_two_names_of_a_move_are_found_when_one_of_them_is_written_in_quotes() {
    // A header that has one name in quotes and the other plain is not read by the halves of its line; the lines `rename from` and `rename to` say both names exactly.
    let ask = prompt(&Kind::Commit, &facts(moved_diff("rename", "caf\u{e9}.txt", ".env")));
    assert!(!ask.contains(PLAIN), "{ask}");
    let ask = prompt(&Kind::Commit, &facts(moved_diff("rename", "notes.txt", "caf\u{e9}.pem")));
    assert!(!ask.contains(PLAIN), "{ask}");
}

#[test]
fn a_move_that_changes_no_line_is_listed_as_a_move_and_gives_nothing_to_read() {
    let diff = "diff --git a/notes.txt b/docs/notes.txt\nsimilarity index 100%\nrename from notes.txt\nrename to docs/notes.txt\n".to_string();
    let ask = prompt(&Kind::Commit, &facts(diff));
    assert!(ask.contains(" R notes.txt -> docs/notes.txt\n"), "{ask}");
}
