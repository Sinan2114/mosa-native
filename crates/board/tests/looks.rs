use std::fs;
use std::path::Path;

use board::{
    Card, Content, Cover, Error, Place, Shift, change_cover, load_cover, read, read_cover, shift,
};
use tempfile::TempDir;

const LAYOUT: &str = r##"{
  "cards": [
    { "name": "Menu", "x": 1, "y": 2, "icon": "gone-icon", "tags": ["x"] }
  ]
}
"##;

fn open() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("board.json"), LAYOUT).unwrap();
    fs::create_dir(dir.path().join("Menu")).unwrap();
    dir
}

fn menu(dir: &Path) -> Card {
    read(dir).unwrap().remove(0)
}

fn photo(dir: &Path, name: &str, side: u32) -> std::path::PathBuf {
    let path = dir.join(name);
    image::RgbImage::new(side, 40).save(&path).unwrap();
    path
}

fn cover(dir: &Path) -> Option<(String, Option<f64>)> {
    let Cover { file, image } = read_cover(&dir.join("Menu"))?;
    Some((file, image.map(|image| image.width)))
}

#[test]
fn an_icon_is_saved_undone_and_never_replaces_another_change() {
    let dir = open();
    let from = Place::of(&menu(dir.path()));
    assert_eq!(from.icon.as_deref(), Some("gone-icon"));
    let to = Place {
        icon: Some("text:REC".into()),
        ..from.clone()
    };
    let change = |from: &Place, to: &Place| Shift {
        name: "Menu".into(),
        from: from.clone(),
        to: to.clone(),
    };
    shift(dir.path(), &[change(&from, &to)]).unwrap();
    assert_eq!(Place::of(&menu(dir.path())), to);
    assert!(shift(dir.path(), &[change(&from, &to)]).is_err());
    shift(dir.path(), &[change(&to, &from)]).unwrap();
    let written = fs::read_to_string(dir.path().join("board.json")).unwrap();
    assert!(written.contains(r#""icon": "gone-icon""#) && written.contains("tags"));
}

#[test]
fn a_cover_replaces_any_other_and_comes_back() {
    let (dir, outside) = (open(), tempfile::tempdir().unwrap());
    let menu_dir = dir.path().join("Menu");
    fs::write(menu_dir.join(".portada.avif"), "avif").unwrap();
    assert_eq!(cover(dir.path()), Some((".portada.avif".into(), None)));

    let photo = load_cover(&photo(outside.path(), "One.PNG", 60)).unwrap();
    let covers = [photo];
    let before = change_cover(&menu_dir, None, &covers).unwrap();
    assert_eq!(cover(dir.path()), Some((".portada.png".into(), Some(60.0))));
    assert_eq!(fs::read_dir(&menu_dir).unwrap().count(), 1);
    let Content::Board(board) = menu(dir.path()).content else {
        panic!("not a board");
    };
    assert_eq!((board.cards, board.boards), (0, 0));
    assert!(board.cover.is_some());

    change_cover(&menu_dir, Some(&covers), &before).unwrap();
    assert_eq!(fs::read(menu_dir.join(".portada.avif")).unwrap(), b"avif");
    assert_eq!(cover(dir.path()), Some((".portada.avif".into(), None)));
    let refused = change_cover(&menu_dir, Some(&covers), &[]);
    assert!(matches!(refused, Err(Error::Changed)));
    change_cover(&menu_dir, None, &[]).unwrap();
    assert_eq!(cover(dir.path()), None);
}

#[test]
fn only_an_image_that_can_be_read_is_a_cover() {
    let dir = tempfile::tempdir().unwrap();
    let whole = photo(dir.path(), "Whole.png", 60);
    let bytes = fs::read(&whole).unwrap();
    fs::write(dir.path().join("Cut.png"), &bytes[..bytes.len() / 2]).unwrap();
    fs::write(dir.path().join("Text.jpg"), "text").unwrap();
    fs::write(dir.path().join("Drawing.svg"), "<svg/>").unwrap();
    assert!(load_cover(&whole).is_ok());
    for name in ["Cut.png", "Text.jpg", "Drawing.svg", "Whole"] {
        let loaded = load_cover(&dir.path().join(name));
        assert!(matches!(loaded, Err(Error::NotCover)), "{name}");
    }
}
