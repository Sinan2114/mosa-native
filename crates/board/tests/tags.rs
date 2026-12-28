use std::fs;
use std::path::Path;

use board::{ColumnChange, Place, Shift, change, clean_tag, open, read, tag_key};
use serde_json::{Value, json};
use tempfile::TempDir;

const LAYOUT: &str = r#"{
  "cards": [
    { "name": "a.md", "x": 0, "y": 0, "tags": [" Idea ", "idéa", 7, "", "Por  aprobar"] },
    { "name": "b.md", "x": 0, "y": 0, "tags": "Idea" },
    { "name": "copy.synced", "x": 0, "y": 0, "tags": ["Lost"] }
  ],
  "columns": [{ "id": "c", "title": "One", "x": 9, "y": 9, "cards": ["b.md"], "tags": ["Idea"] }]
}"#;

fn write(root: &Path, file: &str, text: &str) {
    let file = root.join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn folder(layout: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "board.json", layout);
    for name in ["a.md", "b.md"] {
        write(dir.path(), name, "text");
    }
    write(dir.path(), "copy.synced", "Note=a.md");
    dir
}

fn layout(root: &Path, board: &str) -> Value {
    let bytes = fs::read(root.join(board).join("board.json")).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn tags_of(root: &Path, name: &str) -> Vec<String> {
    let mut cards = read(root).unwrap().into_iter();
    cards.find(|card| card.name == name).unwrap().tags
}

fn retag(root: &Path, name: &str, tags: &[&str]) -> Shift {
    let mut cards = read(root).unwrap().into_iter();
    let from = Place::of(&cards.find(|card| card.name == name).unwrap());
    let to = Place {
        tags: tags.iter().map(|tag| tag.to_string()).collect(),
        ..from.clone()
    };
    let name = name.into();
    Shift { name, from, to }
}

#[test]
fn a_tag_is_the_same_without_accents_capital_letters_or_extra_spaces() {
    assert_eq!(clean_tag("  Por \n aprobar "), "Por aprobar");
    assert_eq!(tag_key("POR APROBÁR"), tag_key("por  aprobar"));
    assert_eq!(clean_tag(&"ñ".repeat(90)).chars().count(), 60);
    let dir = folder(LAYOUT);
    assert_eq!(tags_of(dir.path(), "a.md"), ["Idea", "Por aprobar"]);
    assert!(tags_of(dir.path(), "b.md").is_empty());
    assert!(tags_of(dir.path(), "copy.synced").is_empty());
    assert_eq!(open(dir.path()).unwrap().columns[0].tags, ["Idea"]);
}

#[test]
fn the_tags_of_a_card_and_a_column_are_saved_and_undone() {
    let dir = folder(LAYOUT);
    let shift = retag(dir.path(), "a.md", &["Idea", "New"]);
    let from = open(dir.path()).unwrap().columns.remove(0);
    let mut to = from.clone();
    to.tags.clear();
    let (from, to) = (Some(from), Some(to));
    let columns = [ColumnChange { from, to }];
    change(dir.path(), std::slice::from_ref(&shift), &columns, &[]).unwrap();
    let saved = layout(dir.path(), "");
    assert_eq!(saved["cards"][0]["tags"], json!(["Idea", "New"]));
    assert!(saved["columns"][0].get("tags").is_none());

    assert!(board::shift(dir.path(), std::slice::from_ref(&shift)).is_err());
    let back = Shift {
        name: shift.name,
        from: shift.to,
        to: shift.from,
    };
    let columns = columns.map(ColumnChange::back);
    change(dir.path(), &[back], &columns, &[]).unwrap();
    assert_eq!(tags_of(dir.path(), "a.md"), ["Idea", "Por aprobar"]);
    assert_eq!(open(dir.path()).unwrap().columns[0].tags, ["Idea"]);
}
