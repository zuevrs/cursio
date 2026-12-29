//! Two projects that are called alike: `cursio` in `~/Projects/cursio-dev` and `cursio` in `~/Projects`. A list that names projects by their names alone shows the person two lines that read the same, and
//! nothing to tell which is which. `tell_apart` says, for each project of a list, what to put beside its name: nothing where the name is the only one, else the shortest tail of the folders above it that no
//! other project of that name has (`cursio-dev`, `Projects`; `a/api` and `b/api` where one folder up is the same), and for a folder on another Computer the Computer's name.
//!
//! It is plain words over paths, with no look at the disk, so the lists that draw while the window is open can ask it for every frame; the list says which folders it has and what it calls them.

use std::path::{Component, Path};

/// One project of a list, as the list names it.
#[derive(Clone, Copy, Debug)]
pub struct Named<'a> {
    /// What the list calls the project where it is drawn (`Config::project_label`): two are alike when these are the same words.
    pub label: &'a str,
    /// Its folder.
    pub root: &'a Path,
    /// The Computer the folder is on; none for this Mac.
    pub computer: Option<&'a str>,
}

/// What stands between the words of a line that says several facts, as the lists of the window have it.
const DOT: &str = " \u{b7} ";

/// The folders of a path, named as a person reads them: under the home folder the first is `~`.
struct Parts {
    names: Vec<String>,
    /// Whether the path begins at the root of its disk and says no drive: the first of `names` is then the first folder below it.
    rooted: bool,
}

fn parts_of(root: &Path, home: Option<&Path>) -> Parts {
    if let Some(home) = home
        && let Ok(below) = root.strip_prefix(home)
    {
        let mut names = vec!["~".to_string()];
        names.extend(below.components().filter_map(normal));
        return Parts { names, rooted: false };
    }
    let (mut names, mut rooted) = (Vec::new(), false);
    for part in root.components() {
        match part {
            Component::Prefix(prefix) => names.push(prefix.as_os_str().to_string_lossy().into_owned()),
            Component::RootDir => rooted = names.is_empty(),
            other => names.extend(normal(other)),
        }
    }
    Parts { names, rooted }
}

fn normal(part: Component<'_>) -> Option<String> {
    match part {
        Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// `names[from..limit]` of a path as one tail: with the root in front of it where it begins at the root and the tail begins at its first folder.
fn said(parts: &Parts, from: usize, limit: usize) -> String {
    let separator = std::path::MAIN_SEPARATOR_STR;
    let text = parts.names[from..limit].join(separator);
    if from == 0 && parts.rooted { format!("{separator}{text}") } else { text }
}

/// The last `depth` folders of a path (all of them where it has fewer).
fn tail(part: &Parts, depth: usize) -> &[String] {
    &part.names[part.names.len().saturating_sub(depth)..]
}

/// What tells each of these folders (all on one Computer, and no two the same) from the others: the shortest tail of the folders above it that none of the others has at that length. Where the folders
/// are called alike, their own name is not said again; where they are not (a project that was given the same name as another's), it is what tells them apart.
fn tails_of(roots: &[&Path], home: Option<&Path>) -> Vec<String> {
    let parts: Vec<Parts> = roots.iter().map(|root| parts_of(root, home)).collect();
    let longest = parts.iter().map(|part| part.names.len()).max().unwrap_or(0);
    let alike = parts.iter().all(|part| part.names.last() == parts[0].names.last());
    parts
        .iter()
        .enumerate()
        .map(|(at, part)| {
            let alone = |depth: &usize| parts.iter().enumerate().all(|(other, rival)| other == at || tail(rival, *depth) != tail(part, *depth));
            let depth = (1..=longest.max(1)).find(alone).unwrap_or(longest);
            let (limit, shown) = if alike { (part.names.len().saturating_sub(1), depth.saturating_sub(1)) } else { (part.names.len(), depth) };
            said(part, limit.saturating_sub(shown), limit)
        })
        .collect()
}

/// For each project of `list`, in its order: what to say beside its name to tell it from the others that are called the same, and None where its name is the only one. A folder that the list names twice is one
/// project. `home` is the home folder of the disk the folders are on, which is `~` where it begins one.
pub fn tell_apart(list: &[Named<'_>], home: Option<&Path>) -> Vec<Option<String>> {
    let mut told: Vec<Option<String>> = vec![None; list.len()];
    for (first, project) in list.iter().enumerate() {
        // The projects of one name are looked at once, from the first of them.
        if list[..first].iter().any(|before| before.label == project.label) {
            continue;
        }
        // Their places, each once, with the rows of the list that are that place.
        let mut places: Vec<(Option<&str>, &Path, Vec<usize>)> = Vec::new();
        for (at, other) in list.iter().enumerate().skip(first).filter(|(_, other)| other.label == project.label) {
            match places.iter_mut().find(|(computer, root, _)| *computer == other.computer && *root == other.root) {
                Some((_, _, rows)) => rows.push(at),
                None => places.push((other.computer, other.root, vec![at])),
            }
        }
        if places.len() < 2 {
            continue;
        }
        // The Computer is said for a folder that is on another; among the folders of one Computer, the tail is said where more than one is there.
        let mut computers: Vec<Option<&str>> = Vec::new();
        for (computer, ..) in &places {
            if !computers.contains(computer) {
                computers.push(*computer);
            }
        }
        for computer in computers {
            let here: Vec<&(Option<&str>, &Path, Vec<usize>)> = places.iter().filter(|(on, ..)| *on == computer).collect();
            let tails = (here.len() > 1).then(|| tails_of(&here.iter().map(|(_, root, _)| *root).collect::<Vec<_>>(), home));
            for (nth, (_, _, rows)) in here.iter().enumerate() {
                let tail = tails.as_ref().map(|tails| tails[nth].clone());
                let text = match (computer, tail) {
                    (Some(name), Some(tail)) => Some(format!("{name}{DOT}{tail}")),
                    (Some(name), None) => Some(name.to_string()),
                    (None, tail) => tail,
                };
                for row in rows {
                    told[*row] = text.clone();
                }
            }
        }
    }
    told
}

/// `tell_apart` for a list of anything that may be a project: `of` says what an item is called and where it is (none for an item that is no project), and the answer is one for each item, in
/// the order of the items, none for an item that is none or has nothing to be told from.
pub fn told_by<T>(items: &[T], home: Option<&Path>, of: impl for<'a> Fn(&'a T) -> Option<Named<'a>>) -> Vec<Option<String>> {
    let named: Vec<(usize, Named<'_>)> = items.iter().enumerate().filter_map(|(at, item)| Some((at, of(item)?))).collect();
    let told = tell_apart(&named.iter().map(|(_, one)| *one).collect::<Vec<_>>(), home);
    let mut said = vec![None; items.len()];
    for ((at, _), place) in named.iter().zip(told) {
        said[*at] = place;
    }
    said
}

/// A name with what tells it from the others that are called the same, as one line of words for a list that has one place for both (a heading of the sidebar); the name alone where there is nothing to say.
pub fn with_place(label: &str, place: Option<&str>) -> String {
    match place {
        Some(place) => format!("{label}{DOT}{place}"),
        None => label.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const HOME: &str = "/Users/me";

    fn named<'a>(label: &'a str, root: &'a str) -> Named<'a> {
        Named { label, root: Path::new(root), computer: None }
    }

    fn told(list: &[Named<'_>]) -> Vec<Option<String>> {
        tell_apart(list, Some(Path::new(HOME)))
    }

    fn said_of(list: &[Named<'_>]) -> Vec<String> {
        told(list).into_iter().map(|place| place.unwrap_or_default()).collect()
    }

    /// Words that name folders as a Unix joins them, as this system joins them: a tail is told with what the system puts between folders, `/` on a Unix and `\` on a Windows (`said`).
    fn spelled<const N: usize>(words: [&str; N]) -> Vec<String> {
        words.iter().map(|word| word.replace('/', std::path::MAIN_SEPARATOR_STR)).collect()
    }

    #[test]
    fn projects_with_names_of_their_own_say_nothing() {
        let list = [named("api", "/Users/me/work/api"), named("web", "/Users/me/work/web"), named("docs", "/srv/docs")];
        assert_eq!(told(&list), [None, None, None]);
        assert_eq!(told(&[]), Vec::<Option<String>>::new());
    }

    #[test]
    fn two_folders_of_one_name_say_the_one_folder_above_that_tells_them_apart() {
        let list = [named("cursio", "/Users/me/Projects/cursio-dev/cursio"), named("cursio", "/Users/me/Projects/cursio"), named("docs", "/Users/me/Projects/docs")];
        assert_eq!(told(&list), [Some("cursio-dev".to_string()), Some("Projects".to_string()), None]);
    }

    #[test]
    fn the_tail_is_as_long_as_it_takes_and_no_longer() {
        let list = [named("web", "/w/a/api/web"), named("web", "/w/b/api/web"), named("web", "/w/c/web")];
        // The two that are alike one folder up are told apart two up, and the third by the one folder it has.
        assert_eq!(said_of(&list), spelled(["a/api", "b/api", "c"]));
    }

    #[test]
    fn the_home_folder_is_a_tilde_and_a_folder_straight_below_it_says_so() {
        let list = [named("api", "/Users/me/api"), named("api", "/Users/me/code/api")];
        assert_eq!(said_of(&list), ["~", "code"]);
        let deep = [named("api", "/Users/me/a/work/api"), named("api", "/Users/me/b/work/api")];
        assert_eq!(said_of(&deep), spelled(["a/work", "b/work"]));
    }

    #[test]
    fn a_folder_at_the_root_of_the_disk_is_said_as_the_root_and_the_other_as_its_folder() {
        let list = [named("api", "/api"), named("api", "/x/api")];
        assert_eq!(said_of(&list), spelled(["/", "/x"]));
    }

    #[test]
    fn folders_of_other_names_with_the_same_label_are_told_by_their_own_names() {
        // A project that was given a name that another has: its folder's name is what differs.
        let list = [named("Work", "/Users/me/p/alpha"), named("Work", "/Users/me/p/beta")];
        assert_eq!(said_of(&list), ["alpha", "beta"]);
    }

    #[test]
    fn what_is_said_tells_the_projects_apart_and_never_says_more_than_the_folders_above_it() {
        let roots = ["/a/x/y/app", "/a/z/y/app", "/b/x/y/app", "/Users/me/x/y/app", "/Users/me/app", "/app"];
        let list: Vec<Named<'_>> = roots.iter().map(|root| named("app", root)).collect();
        let said = said_of(&list);
        for (at, one) in said.iter().enumerate() {
            assert!(!one.is_empty(), "{roots:?}: {at} says nothing");
            for (other_at, other) in said.iter().enumerate().filter(|(other_at, _)| *other_at != at) {
                assert_ne!(one, other, "{roots:?}: {at} and {other_at}");
            }
        }
    }

    #[test]
    fn one_folder_that_a_list_names_twice_is_one_project_and_has_nothing_to_tell_apart() {
        let list = [named("api", "/Users/me/work/api"), named("api", "/Users/me/work/api/"), named("web", "/Users/me/work/web")];
        assert_eq!(told(&list), [None, None, None]);
        // And beside a second folder of the name, both rows of the first say the same.
        let more = [named("api", "/Users/me/a/api"), named("api", "/Users/me/b/api"), named("api", "/Users/me/a/api")];
        assert_eq!(said_of(&more), ["a", "b", "a"]);
    }

    #[test]
    fn a_name_that_differs_by_a_letter_is_another_name() {
        let list = [named("Cursio", "/Users/me/a/cursio"), named("cursio", "/Users/me/b/cursio")];
        assert_eq!(told(&list), [None, None]);
    }

    #[test]
    fn a_folder_on_another_computer_says_the_computer_and_this_mac_says_nothing() {
        let list = [
            Named { label: "api", root: Path::new("/Users/me/work/api"), computer: None },
            Named { label: "api", root: Path::new("/Users/me/work/api"), computer: Some("studio") },
            Named { label: "api", root: Path::new("/home/dev/api"), computer: Some("build") },
        ];
        assert_eq!(told(&list), [None, Some("studio".to_string()), Some("build".to_string())]);
    }

    #[test]
    fn folders_of_one_computer_that_are_alike_say_the_computer_and_their_tail() {
        let list = [
            Named { label: "api", root: Path::new("/srv/a/api"), computer: Some("build") },
            Named { label: "api", root: Path::new("/srv/b/api"), computer: Some("build") },
            Named { label: "api", root: Path::new("/srv/a/api"), computer: Some("studio") },
        ];
        assert_eq!(told(&list), [Some(with_place("build", Some("a"))), Some(with_place("build", Some("b"))), Some("studio".to_string())]);
    }

    #[test]
    fn what_is_asked_of_any_list_is_answered_for_each_item_and_nothing_for_an_item_that_is_no_project() {
        let items = [("api", Some("/Users/me/a/api")), ("pinned", None), ("api", Some("/Users/me/b/api")), ("web", Some("/Users/me/web"))];
        let said = told_by(&items, Some(Path::new(HOME)), |(label, root)| root.map(|root| Named { label, root: Path::new(root), computer: None }));
        assert_eq!(said, [Some("a".to_string()), None, Some("b".to_string()), None]);
    }

    #[test]
    fn a_name_and_what_is_said_beside_it_are_one_line_where_there_is_one_place_for_both() {
        let line = with_place("cursio", Some("Projects"));
        assert!(line.starts_with("cursio") && line.ends_with("Projects") && !line.contains('\n'), "{line:?}");
        assert_eq!(with_place("cursio", None), "cursio");
    }

    #[test]
    fn the_answer_is_one_for_each_row_in_the_order_of_the_rows() {
        let roots: Vec<PathBuf> = (0..7).map(|n| PathBuf::from(format!("/p{}/app", n % 3))).collect();
        let list: Vec<Named<'_>> = roots.iter().map(|root| Named { label: "app", root, computer: None }).collect();
        let said = told(&list);
        assert_eq!(said.len(), list.len());
        // The rows that are the same folder say the same words, wherever they stand.
        for (at, one) in said.iter().enumerate() {
            for (other_at, other) in said.iter().enumerate() {
                assert_eq!(roots[at] == roots[other_at], one == other, "{at} and {other_at}");
            }
        }
    }
}
