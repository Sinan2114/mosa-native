use std::fs;

use board::{Error, Note, read_note, replace_note, save_note};
use tempfile::TempDir;

const NAME: &str = "Piñata ñ.md";

fn open(content: &[u8]) -> (TempDir, Note) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(NAME), content).unwrap();
    let note = read_note(dir.path(), NAME).unwrap();
    (dir, note)
}

fn on_disk(dir: &TempDir) -> String {
    fs::read_to_string(dir.path().join(NAME)).unwrap()
}

#[test]
fn writes_exactly_what_was_typed() {
    let (dir, note) = open(b"before");
    let text = "# \u{bf}Ma\u{f1}ana?\n\n**s\u{ed}** \u{1f389}  \n";

    let saved = save_note(dir.path(), NAME, &note, text).unwrap();

    assert_eq!(on_disk(&dir), text);
    assert_eq!(saved, read_note(dir.path(), NAME).unwrap());
    save_note(dir.path(), NAME, &saved, "").unwrap();
    assert_eq!(on_disk(&dir), "");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn saving_the_same_text_does_not_touch_the_file() {
    let mixed = "one\r\ntwo\nthree\r\n";
    let (dir, note) = open(mixed.as_bytes());
    let modified = || {
        let file = fs::metadata(dir.path().join(NAME)).unwrap();
        file.modified().unwrap()
    };
    let before = modified();

    save_note(dir.path(), NAME, &note, note.text()).unwrap();

    assert_eq!(on_disk(&dir), mixed);
    assert_eq!(modified(), before);
}

#[test]
fn keeps_windows_line_breaks_and_the_byte_order_mark() {
    let (dir, note) = open("\u{feff}one\r\ntwo".as_bytes());
    assert_eq!(note.text(), "one\ntwo");

    let saved = save_note(dir.path(), NAME, &note, "one\ntwo\nthree").unwrap();

    assert_eq!(on_disk(&dir), "\u{feff}one\r\ntwo\r\nthree");
    assert_eq!(saved.text(), "one\ntwo\nthree");
}

#[test]
fn never_overwrites_what_someone_else_wrote() {
    let (dir, note) = open(b"before");
    fs::write(dir.path().join(NAME), "theirs").unwrap();

    let result = save_note(dir.path(), NAME, &note, "mine");
    assert!(matches!(result, Err(Error::Changed)));
    assert_eq!(on_disk(&dir), "theirs");

    let theirs = read_note(dir.path(), NAME).unwrap();
    save_note(dir.path(), NAME, &theirs, "mine").unwrap();
    assert_eq!(on_disk(&dir), "mine");
}

#[test]
fn accepts_a_file_that_already_has_the_new_text() {
    let (dir, note) = open(b"before");
    fs::write(dir.path().join(NAME), "after").unwrap();

    let saved = save_note(dir.path(), NAME, &note, "after").unwrap();

    assert_eq!(saved.text(), "after");
}

#[test]
fn a_deleted_note_does_not_come_back_on_its_own() {
    let (dir, note) = open(b"before");
    fs::remove_file(dir.path().join(NAME)).unwrap();

    let result = save_note(dir.path(), NAME, &note, "mine");

    assert!(matches!(result, Err(Error::Changed)));
    assert!(!dir.path().join(NAME).exists());
}

#[test]
fn replacing_writes_over_any_version() {
    let (dir, _) = open(b"theirs\r\n");
    replace_note(dir.path(), NAME, "mine\n").unwrap();
    assert_eq!(on_disk(&dir), "mine\r\n");

    fs::remove_file(dir.path().join(NAME)).unwrap();
    let saved = replace_note(dir.path(), NAME, "mine").unwrap();
    assert_eq!(on_disk(&dir), "mine");
    assert_eq!(saved, read_note(dir.path(), NAME).unwrap());
}

#[test]
fn a_file_that_is_not_text_cannot_be_edited() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(NAME), b"caf\xe9").unwrap();

    assert!(matches!(read_note(dir.path(), NAME), Err(Error::NotText)));
}
