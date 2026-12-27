use std::fs;
use std::path::Path;

use board::{Content, Image, read};
use image::{DynamicImage, ImageFormat};

fn write(dir: &Path, name: &str, format: ImageFormat) {
    let picture = DynamicImage::new_rgb8(60, 40);
    picture.save_with_format(dir.join(name), format).unwrap();
}

fn image(dir: &Path, name: &str) -> Option<Image> {
    let cards = read(dir).unwrap();
    let card = cards.into_iter().find(|card| card.name == name).unwrap();
    match card.content {
        Content::Image(image) => Some(image),
        Content::Other => None,
        content => panic!("{content:?}"),
    }
}

#[test]
fn every_format_is_an_image_with_its_size() {
    let dir = tempfile::tempdir().unwrap();
    for (name, format) in [
        ("a.png", ImageFormat::Png),
        ("b.JPG", ImageFormat::Jpeg),
        ("c.jpeg", ImageFormat::Jpeg),
        ("d.gif", ImageFormat::Gif),
        ("e.webp", ImageFormat::WebP),
        ("really a png.jpg", ImageFormat::Png),
    ] {
        write(dir.path(), name, format);
        let image = image(dir.path(), name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!((image.width, image.height), (60.0, 40.0), "{name}");
        assert_eq!((image.title, image.is_vector), (None, false));
    }
}

#[test]
fn a_photo_taken_sideways_has_its_real_size() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "photo.jpg", ImageFormat::Jpeg);
    let path = dir.path().join("photo.jpg");
    let plain = fs::read(&path).unwrap();
    let exif =
        b"\xff\xe1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let filler = [&b"\xff\xe2\xff\xff"[..], &[0; 0xfffd]].concat();
    let turned = [&plain[..2], exif, &filler.repeat(5), &plain[2..]].concat();
    fs::write(&path, turned).unwrap();
    let image = image(dir.path(), "photo.jpg").unwrap();
    assert_eq!((image.width, image.height), (40.0, 60.0));
}

#[test]
fn what_cannot_be_read_is_another_file() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["text.png", "empty.jpg", "broken.svg", "video.mp4"] {
        let text = if name.starts_with("empty") {
            ""
        } else {
            "<not"
        };
        fs::write(dir.path().join(name), text).unwrap();
        assert_eq!(image(dir.path(), name), None, "{name}");
    }
    fs::create_dir(dir.path().join("Board.png")).unwrap();
    let cards = read(dir.path()).unwrap();
    assert!(
        cards
            .iter()
            .any(|card| matches!(card.content, Content::Board(_)))
    );
}
