//! What the second hostile pass did not write for the prompts of omp (b1593, cells R11 D14 and D15): a file that grows while the prompts are read from
//! it, and a folder of a hundred thousand files. A cell is a `Matrix::cell`, as the cells of the pass are.

use super::*;

#[test]
fn the_prompts_of_a_file_that_grows_while_they_are_read_are_whole_ones_and_the_last_read_has_them_all() {
    use std::io::Write as _;
    let mut matrix = Matrix::new("prompts growing");
    matrix.cell("a file that grows while it is read", 1 << 20, || {
        let scratch = Scratch::new("prompts-grow");
        let home = scratch.create();
        let path = session(home, "--a--", "a_1.jsonl", format!("{}\n", user("prompt number 0", Some(json!(THEN)))).as_bytes(), 60);
        let writer = {
            let path = path.clone();
            std::thread::spawn(move || {
                let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                for n in 1..=200_u64 {
                    let line = format!("{}\n", user(&format!("prompt number {n}"), Some(json!(THEN + n * 1000))));
                    // A line is written in two parts: what is read between them is half a line, and is no prompt.
                    let (head, rest) = line.as_bytes().split_at(line.len() / 3);
                    file.write_all(head).unwrap();
                    file.flush().unwrap();
                    std::thread::yield_now();
                    file.write_all(rest).unwrap();
                }
            })
        };
        while !writer.is_finished() {
            let found = omp_prompts(home, MOST_PROMPTS);
            for (at, prompt) in found.iter().enumerate() {
                let Some(n) = prompt.text.strip_prefix("prompt number ").and_then(|n| n.parse::<u64>().ok()).filter(|n| *n <= 200) else {
                    return Err(format!("a prompt that was never written whole is listed: {:?}", prompt.text));
                };
                // Newest first: the times of the prompts are those of the lines, and each is later than the one before it in the file.
                if at > 0 && found[at - 1].at <= prompt.at {
                    return Err(format!("prompt {n} is not older than the one before it in the list"));
                }
            }
            std::thread::yield_now();
        }
        writer.join().unwrap();
        let last = omp_prompts(home, MOST_PROMPTS);
        let wanted: Vec<String> = (0..=200).rev().map(|n| format!("prompt number {n}")).collect();
        if texts(&last) == wanted { Ok(()) } else { Err(format!("the last read lists {} prompts, the first {:?}", last.len(), texts(&last).first())) }
    });
    matrix.end();
}

#[test]
fn a_folder_of_a_hundred_thousand_session_files_gives_the_prompts_of_its_newest_hundred_and_fifty() {
    let scratch = Scratch::new("prompts-100k");
    let home = scratch.create();
    let folder = home.join("sessions").join("--a--");
    std::fs::create_dir_all(&folder).unwrap();
    // The folder is big with empty files (sessions that were begun and never written to); the files that have words in them are the newest, and the
    // newest of them is the first.
    for n in 0..100_000 {
        std::fs::File::create(folder.join(format!("f{n:06}.jsonl"))).unwrap();
    }
    let later = SystemTime::now() + Duration::from_secs(3_600);
    for n in 0..200_u64 {
        let path = folder.join(format!("real{n:03}.jsonl"));
        std::fs::write(&path, format!("{}\n", user(&format!("prompt of file {n}"), Some(json!(THEN + (200 - n) * 1000))))).unwrap();
        crate::os_fs::set_modified(&path, later - Duration::from_secs(n)).unwrap();
    }
    // The damage is worth the bytes of the paths that the reader lists: it holds each of the 100,200 until it has the newest, and a path is as long as the folder of its scratch is
    // deep (the temp folder of the machine, which on Windows has the name of its user in it), so the size is what the paths come to here and not a number that one machine made.
    let paths = 100_200 * (folder.as_os_str().len() as u64 + 1 + "f000000.jsonl".len() as u64);
    let mut matrix = Matrix::new("prompts big folder");
    matrix.cell("100,000 session files in one folder", paths, || {
        let found = omp_prompts(home, MOST_PROMPTS);
        // One file is read for each of the newest 150: what the folder holds beyond them is only counted by its times.
        let wanted: Vec<String> = (0..150).map(|n| format!("prompt of file {n}")).collect();
        if texts(&found) == wanted { Ok(()) } else { Err(format!("{} prompts are listed, the first {:?}", found.len(), texts(&found).first())) }
    });
    matrix.end();
}
