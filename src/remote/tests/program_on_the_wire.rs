//! The program of Cursio goes to another computer compressed when that computer has `gzip` to take it out, and as it is when it has not. The ssh here is a script of the
//! test's own that runs what it is asked for on this computer, so the far end is a real `sh` and a real `gzip`.

use super::*;

/// A program that says which version it is, and a lot of lines after it that nothing runs: a script, as the others in these tests, that is worth compressing.
fn a_program_to_compress(place: &Place) {
    let mut text = std::fs::read_to_string(&place.exe).unwrap();
    for line in 0..40_000 {
        text.push_str(&format!("# {line} the lines after the first two are the part of a program that makes it big\n"));
    }
    std::fs::write(&place.exe, text).unwrap();
}

/// What `gzip -dc` makes of `bytes`.
fn taken_out(bytes: &[u8]) -> Vec<u8> {
    let mut child = Command::new("gzip").arg("-dc").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let all = bytes.to_vec();
    let writing = std::thread::spawn(move || stdin.write_all(&all));
    let made = child.wait_with_output().unwrap();
    writing.join().unwrap().unwrap();
    assert!(made.status.success(), "gzip did not take it out");
    made.stdout
}

/// A stand-in for ssh that writes down each line it is asked to run, then runs it here. With `uname_only` it answers the question of the kind of computer as a
/// computer that has no `gzip` would, and runs the rest.
fn writing_down(name: &str, said: &Path, uname_only: bool) -> Fake {
    let answer = if uname_only { "*uname*) uname -sm;; " } else { "" };
    Fake::new(
        name,
        &format!("for last; do :; done; printf '%s\\n' \"$last\" >> '{}'; case \"$last\" in {answer}*) exec sh -c \"$last\";; esac", said.display()),
    )
}

#[test]
fn what_goes_on_the_wire_is_a_gzip_that_the_far_end_takes_out_whole_or_the_file_itself() {
    let place = Place::new("wire-whole", "cursio 9.9.9");
    a_program_to_compress(&place);
    let program = std::fs::read(&place.exe).unwrap();
    let mut compressed = Vec::new();
    on_the_wire(std::fs::File::open(&place.exe).unwrap(), true).read_to_end(&mut compressed).unwrap();
    assert!(compressed.len() * 2 < program.len(), "{} of {} bytes: it is not made smaller", compressed.len(), program.len());
    assert_eq!(taken_out(&compressed), program, "gzip does not give back what was sent");
    let mut itself = Vec::new();
    on_the_wire(std::fs::File::open(&place.exe).unwrap(), false).read_to_end(&mut itself).unwrap();
    assert_eq!(itself, program, "what is not asked to be compressed goes as it is");
}

#[test]
fn a_far_end_that_has_gzip_is_installed_on_with_the_program_compressed() {
    let place = Place::new("wire-gzip", "cursio 9.9.9");
    a_program_to_compress(&place);
    let said = place.root.join("said");
    let fake = writing_down("ssh-wire-gzip", &said, false);
    let put = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap();
    assert_eq!(put, format!("{}/cursio", place.bin()));
    let asked = std::fs::read_to_string(&said).unwrap();
    assert!(asked.contains("gzip -dc >") && !asked.contains("cat > "), "{asked}");
    assert_eq!(std::fs::read(std::path::Path::new(&place.bin()).join("cursio")).unwrap(), std::fs::read(&place.exe).unwrap(), "what is there is the program, whole");
    assert!(!std::path::Path::new(&place.bin()).join(".cursio-new").exists(), "no half of it is left");
}

#[test]
fn a_far_end_that_has_no_gzip_is_installed_on_with_the_program_as_it_is() {
    let place = Place::new("wire-no-gzip", "cursio 9.9.9");
    a_program_to_compress(&place);
    let said = place.root.join("said");
    let fake = writing_down("ssh-wire-no-gzip", &said, true);
    install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap();
    let asked = std::fs::read_to_string(&said).unwrap();
    assert!(asked.contains("cat > ") && !asked.contains("gzip -dc"), "{asked}");
    assert_eq!(std::fs::read(std::path::Path::new(&place.bin()).join("cursio")).unwrap(), std::fs::read(&place.exe).unwrap());
}

#[test]
fn a_program_cut_short_on_the_wire_is_not_put_in_place() {
    // The stand-in ends the copy after a part of what it is sent, as a connection that breaks does: gzip is left with a stream that stops.
    let place = Place::new("wire-cut", "cursio 9.9.9");
    a_program_to_compress(&place);
    let fake = Fake::new("ssh-wire-cut", "for last; do :; done; case \"$last\" in *uname*) uname -sm; echo gzip;; *) head -c 20000 | exec sh -c \"$last\";; esac");
    let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
    assert!(!error.is_empty());
    let bin = std::path::Path::new(&place.bin()).to_path_buf();
    assert!(!bin.join("cursio").exists(), "a cut program was put in place: {error}");
    assert!(!bin.join(".cursio-new").exists(), "and not left beside: {error}");
}

#[test]
fn what_a_computer_says_of_itself_and_of_gzip_is_read_from_its_last_line() {
    assert_eq!(kind_and_gzip("Linux x86_64\ngzip\n"), ("Linux x86_64".to_string(), crate::host::can_squeeze()));
    assert_eq!(kind_and_gzip("Linux x86_64\n"), ("Linux x86_64".to_string(), false));
    // What is said before the kind is the same as it was before the question was asked: the whole of it is the kind, and no kind is made of it.
    assert_eq!(kind_and_gzip("a banner\nLinux x86_64\n"), ("a banner\nLinux x86_64".to_string(), false));
}
