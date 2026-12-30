use std::fs;
use std::path::Path;

use board::{Place, Shift, read, shift};
use serde_json::Value;

const LAYOUT: &str = r#"{
  "cards": [
    { "name": "a.md", "x": 0, "y": 0, "locked": true, "mine": 1 },
    { "name": "b.md", "x": 0, "y": 0, "locked": "yes" }
  ]
}"#;

fn locks(root: &Path) -> Vec<bool> {
    let cards = read(root).unwrap().into_iter();
    cards.map(|card| card.is_locked).collect()
}

fn switch(root: &Path, index: usize) -> Shift {
    let card = read(root).unwrap().remove(index);
    let from = Place::of(&card);
    let to = Place {
        is_locked: !from.is_locked,
        ..from.clone()
    };
    let name = card.name;
    Shift { name, from, to }
}

#[test]
fn the_lock_of_a_card_is_read_saved_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("board.json"), LAYOUT).unwrap();
    for name in ["a.md", "b.md", "new.md"] {
        fs::write(root.join(name), "").unwrap();
    }
    assert_eq!(locks(root), [true, false, false]);

    let stale = switch(root, 0);
    let shifts = [switch(root, 0), switch(root, 1), switch(root, 2)];
    shift(root, &shifts).unwrap();
    assert_eq!(locks(root), [false, true, true]);
    let saved = fs::read(root.join("board.json")).unwrap();
    let saved: Value = serde_json::from_slice(&saved).unwrap();
    assert!(saved["cards"][0].get("locked").is_none());
    assert_eq!(saved["cards"][0]["mine"], 1);
    assert_eq!(saved["cards"][1]["locked"], true);
    assert!(shift(root, &[stale]).is_err());
}
