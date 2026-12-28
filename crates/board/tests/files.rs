use std::fs;
use std::path::Path;

use board::{Content, File, Link, Place, Shift, read, shift, web_address};

fn content(dir: &Path, name: &str) -> Content {
    let cards = read(dir).unwrap();
    let card = cards.into_iter().find(|card| card.name == name);
    card.unwrap().content
}

#[test]
fn a_link_is_read_like_a_windows_shortcut() {
    let dir = tempfile::tempdir().unwrap();
    let link = |text: &str| {
        fs::write(dir.path().join("Site.LINK"), text).unwrap();
        match content(dir.path(), "Site.LINK") {
            Content::Link(link) => link,
            other => panic!("{other:?}"),
        }
    };
    let whole = link(
        "\u{feff}[InternetShortcut]\r\nurl=https://www.example.com/a?b=c\r\nTitle= A = B \r\nImage=https://example.com/i.png\r\nDescription=Año\r\n",
    );
    assert_eq!(whole.site().as_deref(), Some("example.com"));
    let expected = Link {
        url: Some("https://www.example.com/a?b=c".into()),
        title: Some("A = B".into()),
        image: Some("https://example.com/i.png".into()),
        description: Some("Año".into()),
    };
    assert_eq!(whole, expected);
    let unsafe_link = link("URL=file:///C:/Windows/calc.exe\nTitle=Hi\nImage=C:\\a.png\n");
    assert_eq!((unsafe_link.url, unsafe_link.image), (None, None));
    assert_eq!(link(""), Link::default());
}

#[test]
fn only_web_addresses_count() {
    for bad in [
        "example.com",
        "file:///C:/a.exe",
        "javascript:alert(1)",
        "ms-settings:",
        "C:\\a.exe",
        "https://",
        "https://a.com and more",
        "",
    ] {
        assert_eq!(web_address(bad), None, "{bad}");
    }
    let good = web_address(" HTTPS://Example.com/Año\n");
    assert_eq!(good.as_deref(), Some("https://example.com/A%C3%B1o"));
}

#[test]
fn any_other_file_has_its_size_and_only_audio_loops() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["Plan.pdf", "Song.MP3"] {
        fs::write(dir.path().join(name), "12345").unwrap();
    }
    fs::write(dir.path().join("Broken.png"), "123").unwrap();
    let layout = r#"{ "cards": [
        { "name": "Plan.pdf", "loop": true, "tags": ["x"] },
        { "name": "Song.MP3", "x": 1, "y": 2, "loop": true }
    ] }"#;
    fs::write(dir.path().join("board.json"), layout).unwrap();
    let file = |size, loops| Content::File(File { size, loops });
    assert_eq!(content(dir.path(), "Plan.pdf"), file(5, false));
    assert_eq!(content(dir.path(), "Song.MP3"), file(5, true));
    assert_eq!(content(dir.path(), "Broken.png"), file(3, false));

    let cards = read(dir.path()).unwrap();
    let from = Place::of(cards.iter().find(|card| card.name == "Song.MP3").unwrap());
    let to = Place {
        loops: false,
        ..from.clone()
    };
    let change = |from: &Place, to: &Place| Shift {
        name: "Song.MP3".into(),
        from: from.clone(),
        to: to.clone(),
    };
    shift(dir.path(), &[change(&from, &to)]).unwrap();
    assert_eq!(content(dir.path(), "Song.MP3"), file(5, false));
    assert!(shift(dir.path(), &[change(&from, &to)]).is_err());
    shift(dir.path(), &[change(&to, &from)]).unwrap();
    assert_eq!(content(dir.path(), "Song.MP3"), file(5, true));
    let written = fs::read_to_string(dir.path().join("board.json")).unwrap();
    assert_eq!(written.matches("\"loop\": true").count(), 2);
}
