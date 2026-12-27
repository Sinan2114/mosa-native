use std::fs;
use std::path::Path;

use board::{Error, Move, read, save_moves};
use tempfile::TempDir;

fn example_copy() -> TempDir {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/Garden Party");
    let copy = tempfile::tempdir().unwrap();
    for file in fs::read_dir(example).unwrap() {
        let file = file.unwrap();
        if file.path().is_file() {
            fs::copy(file.path(), copy.path().join(file.file_name())).unwrap();
        }
    }
    fs::create_dir(copy.path().join("Menu")).unwrap();
    copy
}

fn layout(dir: &TempDir) -> String {
    fs::read_to_string(dir.path().join("board.json")).unwrap()
}

fn move_to(name: &str, x: i64, y: i64) -> Move {
    Move {
        name: name.into(),
        x,
        y,
    }
}

#[test]
fn changes_only_the_position_of_the_moved_card() {
    let dir = example_copy();
    let before = layout(&dir);

    save_moves(dir.path(), &[move_to("Piñata.md", -15, 733)]).unwrap();

    let expected = before.replace(
        "\"x\": 840,\n      \"y\": 100",
        "\"x\": -15,\n      \"y\": 733",
    );
    assert_ne!(before, expected);
    assert_eq!(layout(&dir), expected);
}

#[test]
fn keeps_what_someone_else_wrote_after_reading() {
    let dir = example_copy();
    read(dir.path()).unwrap();
    let edited = layout(&dir).replace("\"x\": 80,\n      \"y\": 60", "\"x\": 7,\n      \"y\": 8");
    fs::write(dir.path().join("board.json"), &edited).unwrap();

    save_moves(dir.path(), &[move_to("Piñata.md", 1, 2)]).unwrap();

    let cards = read(dir.path()).unwrap();
    assert_eq!(cards[0].position, Some((7.0, 8.0)));
    assert_eq!(cards[2].position, Some((1.0, 2.0)));
}

#[test]
fn adds_cards_that_had_no_position() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Año nuevo.md"), "").unwrap();

    save_moves(
        dir.path(),
        &[move_to("Año nuevo.md", 3, 4), move_to("Gone.md", 5, 6)],
    )
    .unwrap();

    let cards = read(dir.path()).unwrap();
    assert_eq!(cards[0].position, Some((3.0, 4.0)));
    assert!(!layout(&dir).contains("Gone.md"));
}

#[test]
fn never_overwrites_a_damaged_layout() {
    let dir = example_copy();
    let damaged = &layout(&dir)[..200];
    fs::write(dir.path().join("board.json"), damaged).unwrap();

    let result = save_moves(dir.path(), &[move_to("Welcome.md", 1, 2)]);

    assert!(matches!(result, Err(Error::Damaged(_))));
    assert_eq!(layout(&dir), damaged);
}

#[test]
fn leaves_no_temporary_files() {
    let dir = example_copy();
    let count = || fs::read_dir(dir.path()).unwrap().count();
    let before = count();

    save_moves(dir.path(), &[move_to("Welcome.md", 1, 2)]).unwrap();

    assert_eq!(count(), before);
}
