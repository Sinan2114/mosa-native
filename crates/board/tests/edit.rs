use std::fs;
use std::path::Path;

use board::{Card, Content, Crop, Edit, Place, Shift, read, shift};

const CROP: Crop = Crop {
    x: 0.1,
    y: 0.2,
    w: 0.3,
    h: 0.5,
};

fn every_edit() -> impl Iterator<Item = Edit> {
    [0, 90, 180, 270].into_iter().flat_map(|rotate| {
        [false, true].map(|flip| Edit {
            crop: Some(CROP),
            rotate,
            flip,
        })
    })
}

fn near(a: Crop, b: Crop) {
    for (a, b) in [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)] {
        assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    }
}

#[test]
fn a_crop_stays_inside_and_a_useless_one_is_dropped() {
    let crop = |x, y, w, h| Crop { x, y, w, h }.clean();
    assert_eq!(CROP.clean(), Some(CROP));
    let cut = Crop {
        x: 0.0,
        y: 0.5,
        w: 0.5,
        h: 0.5,
    };
    assert_eq!(crop(-0.5, 0.5, 1.0, 2.0), Some(cut));
    assert_eq!(crop(0.0, 0.0, 1.0, 1.0), None);
    assert_eq!(crop(0.0, 0.0, 0.0, 1.0), None);
    assert_eq!(crop(2.0, 0.0, 1.0, 1.0), None);
}

#[test]
fn a_crop_goes_to_what_is_seen_and_back() {
    for edit in every_edit() {
        assert_eq!(edit.cropped(edit.seen()), edit);
    }
    let turned = Edit {
        crop: Some(CROP),
        rotate: 90,
        flip: false,
    };
    let seen = Crop {
        x: 0.3,
        y: 0.1,
        w: 0.5,
        h: 0.3,
    };
    near(turned.seen(), seen);
}

#[test]
fn rotating_and_flipping_act_on_what_is_seen() {
    for edit in every_edit() {
        let seen = edit.seen();
        let left = Crop {
            x: seen.y,
            y: 1.0 - seen.x - seen.w,
            w: seen.h,
            h: seen.w,
        };
        near(edit.rotated_left().seen(), left);
        let across = Crop {
            x: 1.0 - seen.x - seen.w,
            ..seen
        };
        near(edit.flipped_across().seen(), across);
        let down = Crop {
            y: 1.0 - seen.y - seen.h,
            ..seen
        };
        near(edit.flipped_down().seen(), down);
        assert_eq!(edit.flipped_down().flipped_down(), edit);
        assert_eq!(edit.flipped_across().flipped_across(), edit);
    }
}

fn lantern(dir: &Path) -> Card {
    let cards = read(dir).unwrap();
    let mut cards = cards.into_iter();
    cards.find(|card| card.name == "Lantern.svg").unwrap()
}

#[test]
fn an_edit_is_saved_and_undone_without_touching_the_image() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/Garden Party");
    let dir = tempfile::tempdir().unwrap();
    for name in ["board.json", "Lantern.svg"] {
        fs::copy(example.join(name), dir.path().join(name)).unwrap();
    }
    let layout = || fs::read_to_string(dir.path().join("board.json")).unwrap();
    let (before, original) = (layout(), fs::read(example.join("Lantern.svg")).unwrap());
    let from = Place::of(&lantern(dir.path()));
    let edit = Edit {
        crop: Some(Crop { x: 0.0, ..CROP }),
        rotate: 270,
        flip: true,
    };
    let edited = Shift {
        name: "Lantern.svg".into(),
        from: from.clone(),
        to: Place {
            edit,
            ..from.clone()
        },
    };
    shift(dir.path(), std::slice::from_ref(&edited)).unwrap();
    let card = lantern(dir.path());
    assert_eq!(Place::of(&card), edited.to);
    let Content::Image(image) = card.content else {
        panic!("it is an image");
    };
    assert_eq!(image.seen_size(), (100.0, 72.0));
    assert!(layout().contains("\"x\": 0,"));

    let theirs = layout();
    assert!(shift(dir.path(), std::slice::from_ref(&edited)).is_err());
    assert_eq!(layout(), theirs);

    let back = Shift {
        name: edited.name,
        from: edited.to,
        to: from,
    };
    shift(dir.path(), &[back]).unwrap();
    assert_eq!(layout(), before);
    assert_eq!(fs::read(dir.path().join("Lantern.svg")).unwrap(), original);
}

#[test]
fn a_wrong_edit_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="20"/>"#;
    fs::write(dir.path().join("Lantern.svg"), svg).unwrap();
    for wrong in [
        r#""crop": "x", "rotate": 45, "flip": "yes""#,
        r#""crop": { "x": 0, "y": 0, "w": 0, "h": 1 }, "rotate": "90", "flip": 1"#,
        r#""crop": { "x": 0.5 }, "rotate": null, "flip": false"#,
    ] {
        let layout = format!(r#"{{ "cards": [{{ "name": "Lantern.svg", {wrong} }}] }}"#);
        fs::write(dir.path().join("board.json"), layout).unwrap();
        let place = Place::of(&lantern(dir.path()));
        assert_eq!(place.edit, Edit::default(), "{wrong}");
    }
}
