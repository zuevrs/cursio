//! The listening to a project (`start`) and to the folder of the looks that a person writes by hand (`start_schemes`) where the names are a PC's: a folder with a space and Cyrillic letters in it,
//! a file whose name has the marks of a shell, a path of more than 259 letters, and on Windows a junction in the project that leads outside it or back to its own parent. What is asked: the
//! listening begins (or says in words why it cannot), a file of the project that is written is news, nothing goes round a link for ever, and nothing panics.

use super::*;
use crate::testkit::odd::{self, Odd};

/// The project's folder, made a clone (a `.git` in it), by the path that the system names it by; none where there is no git.
fn clone_of(odd: &Odd) -> Option<PathBuf> {
    let project = odd.project();
    let said = odd::git(&project, &["init", "-q"])?;
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
    crate::os_fs::canonical(&project).ok()
}

/// Waits for a wake, for as long as `wait` stretched by the slack: whether one comes.
fn wakes_within(woken: &mut UnboundedReceiver<()>, wait: Duration) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(wait);
    while Instant::now() < until {
        if woken.try_recv().is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Lets go of the wakes that are on their way: a file is written until one comes, and what came before is of earlier writes.
fn settle(woken: &mut UnboundedReceiver<()>, folder: &Path) {
    for round in 0..40 {
        std::fs::write(folder.join("zz-settle"), round.to_string()).unwrap();
        if wakes_within(woken, Duration::from_millis(500)) {
            break;
        }
    }
    while woken.try_recv().is_ok() {}
}

#[test]
fn a_clone_in_a_folder_of_cyrillic_letters_and_a_space_is_listened_to_and_a_file_with_the_marks_of_a_shell_is_news() {
    let odd = Odd::new("watch-names");
    let Some(project) = clone_of(&odd) else { return };
    let (_watch, mut woken) = start(&project).unwrap_or_else(|why| panic!("a clone of such a name is listened to: {why}"));
    settle(&mut woken, &project);
    odd.awkward(&project, "news\n");
    assert!(wakes_within(&mut woken, Duration::from_secs(10)), "a file of the project that is written is news, whatever its name");
    // The listening ends with the guard: nothing is woken after it.
}

#[test]
fn the_listening_to_the_folder_of_looks_in_a_home_of_odd_letters_hears_the_folder_made_and_a_file_saved_in_it() {
    let odd = Odd::new("watch-looks");
    let schemes = odd.home().join("cursio").join("schemes");
    std::fs::create_dir_all(schemes.parent().unwrap()).unwrap();
    let (_watch, mut woken, inside) = start_schemes(&schemes).unwrap_or_else(|why| panic!("the folder above it is listened to: {why}"));
    assert!(!inside, "the folder is not there yet");
    settle(&mut woken, schemes.parent().unwrap());
    std::fs::create_dir_all(&schemes).unwrap();
    assert!(wakes_within(&mut woken, Duration::from_secs(10)), "the folder that was made is heard");
    // Asked again, as a caller that finds the folder there at a wake does: the folder itself is listened to.
    let (_again, mut woken, inside) = start_schemes(&schemes).unwrap();
    assert!(inside);
    settle(&mut woken, &schemes);
    std::fs::write(schemes.join("Мой стиль & [1].toml"), "name = \"x\"\n").unwrap();
    assert!(wakes_within(&mut woken, Duration::from_secs(10)), "a look that is saved under such a name is heard");
}

#[cfg(windows)]
#[test]
fn a_junction_in_the_project_is_no_endless_listening_and_the_project_is_heard_beside_it() {
    let odd = Odd::new("watch-junctions");
    let Some(project) = clone_of(&odd) else { return };
    let Some((_, outside)) = odd.link_to_outside(&project) else { return };
    let Some(_) = odd.link_to_parent(&project) else { return };
    let began = Instant::now();
    let (_watch, mut woken) = start(&project).unwrap_or_else(|why| panic!("a project with links in it is listened to: {why}"));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "the listening began in {:?}", began.elapsed());
    settle(&mut woken, &project);
    odd.file(&project, "news.txt", "news\n");
    assert!(wakes_within(&mut woken, Duration::from_secs(10)), "a file of the project is news");
    settle(&mut woken, &project);
    // What is written in the folder that a link leads to is not in the project: whether the system tells of it through the link is the system's, and it is said here. The listening is quiet
    // first, so that a wake that was on its way from the writes before is not taken for it.
    while wakes_within(&mut woken, Duration::from_millis(1500)) {}
    odd.file(&outside, "beyond.txt", "beyond\n");
    let heard = wakes_within(&mut woken, Duration::from_secs(3));
    println!("a file written beyond a junction is news of the project: {heard}");
}

#[test]
fn a_clone_at_a_path_of_more_than_259_letters_is_listened_to_or_refused_in_words() {
    let odd = Odd::new("watch-long");
    let deep = odd.deep(290);
    std::fs::create_dir_all(deep.join(".git")).unwrap();
    std::fs::write(deep.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let said = start(&deep);
    match &said {
        Ok(_) => println!("a path of {} letters: listened to", deep.display().to_string().chars().count()),
        Err(why) => println!("a path of {} letters: {why}", deep.display().to_string().chars().count()),
    }
    if let Err(why) = said {
        assert!(!why.contains("os error") && !why.is_empty(), "{why}");
    }
}
