//! Lines that a program prints, taken through `redact` and `hide_home` as a log or a report takes them: each has a secret or a person's own folder in it that must be gone, and the
//! words around it stay so that the line can still be read. One table for each, so that a line that is let through is told with every other that is.

use super::*;

/// A line, what must not be left in it, and what must stay.
type Row = (&'static str, &'static [&'static str], &'static [&'static str]);

const HOSTILE: &[Row] = &[
    // The headers that carry a login or cookies, as a program prints what it sent or what it got back.
    ("> Proxy-Authorization: Basic cHJveHl1c2VyOlBMQU5URUQ=", &["cHJveHl1c2VyOlBMQU5URUQ="], &["Proxy-Authorization"]),
    ("Cookie: a=1; sid=PLANTEDCOOKIE; theme=dark", &["PLANTEDCOOKIE"], &["Cookie"]),
    ("Set-Cookie: JSESSIONID=PLANTEDSESSION; Path=/; HttpOnly", &["PLANTEDSESSION"], &["Set-Cookie"]),
    ("GET / HTTP/1.1\r\nHost: example.com\r\nCookie: sid=PLANTEDCRLF; a=b\r\nAccept: */*\r\n", &["PLANTEDCRLF"], &["Host: example.com", "Accept: */*"]),
    // A cookie that is a pair in an address is that pair only: the rest of the address stays.
    ("https://example.com/?cookie=PLANTEDQUERYCOOKIE&page=2", &["PLANTEDQUERYCOOKIE"], &["page=2"]),
    // A signed address: the signature is what lets whoever has the address in.
    (
        "GET /obj?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Signature=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef HTTP/1.1",
        &["0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"],
        &["GET /obj", "X-Amz-Algorithm=AWS4-HMAC-SHA256", "HTTP/1.1"],
    ),
    // What the names of the shells, of the services and of the files that programs print already take out.
    ("PGPASSWORD=PLANTEDPG psql -h db app", &["PLANTEDPG"], &["psql -h db"]),
    ("export AWS_SESSION_TOKEN=PLANTEDAWSTOKEN", &["PLANTEDAWSTOKEN"], &["AWS_SESSION_TOKEN"]),
    ("smtp://anna:PLANTEDSMTP@mail.example.com:587", &["PLANTEDSMTP"], &["mail.example.com:587"]),
    ("npm config //registry.npmjs.org/:_authToken=PLANTEDNPM", &["PLANTEDNPM"], &["registry.npmjs.org"]),
    ("--header 'X-Custom-Secret: PLANTEDHDR'", &["PLANTEDHDR"], &["X-Custom-Secret"]),
    ("DATABASE_URL=postgres://dbuser:p%40ss@db.example.com:5432/app", &["p%40ss"], &["db.example.com:5432/app"]),
    ("server=db;user id=sa;password=PLANTEDODBC;database=app", &["PLANTEDODBC"], &["database=app"]),
];

#[test]
fn a_secret_in_a_hostile_line_is_taken_out_and_the_words_around_it_stay() {
    let mut told = Vec::new();
    for (line, gone, kept) in HOSTILE {
        let out = redact(line);
        for word in *gone {
            if out.contains(word) {
                told.push(format!("{word} is left in {line:?}: {out:?}"));
            }
        }
        for word in *kept {
            if !out.contains(word) {
                told.push(format!("{word} is gone from {line:?}: {out:?}"));
            }
        }
    }
    assert!(told.is_empty(), "{}", told.join("\n"));
}
