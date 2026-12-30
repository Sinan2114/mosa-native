use std::fs;

use board::{End, Error, Line, Parcel, copy_cards};
use serde_json::{Value, json};
use tempfile::TempDir;

fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        write(&dir, name, text);
    }
    dir
}

fn write(dir: &TempDir, name: &str, text: &str) {
    let file = dir.path().join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn text(dir: &TempDir, name: &str) -> String {
    fs::read_to_string(dir.path().join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn layout(dir: &TempDir, name: &str) -> Value {
    serde_json::from_str(&text(dir, name)).unwrap()
}

fn path(text: &str) -> Vec<String> {
    text.split_terminator('/').map(String::from).collect()
}

fn files(dir: &TempDir, board: &str) -> Vec<String> {
    let files = fs::read_dir(dir.path().join(board)).unwrap();
    let names = files.map(|file| file.unwrap().file_name().to_string_lossy().into_owned());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

fn parcel(board: &str, cards: &[(&str, i64, i64)]) -> Parcel {
    let card = |(name, x, y): &(&str, i64, i64)| (name.to_string(), (*x, *y));
    Parcel {
        path: path(board),
        cards: cards.iter().map(card).collect(),
        lines: Vec::new(),
    }
}

#[test]
fn a_copy_keeps_its_entry_and_the_lines_between() {
    let saved = json!({
        "cards": [
            { "name": "Note.md", "x": 0, "y": 0, "w": 340, "color": "#ffe08a", "tags": ["A"], "later": 1 },
            { "name": "Note 2.md", "x": 400, "y": 0, "locked": true },
            { "name": "Other.md", "x": 0, "y": 400 }
        ],
        "lines": [
            { "id": "in", "from": "Note.md", "to": { "card": "Note 2.md", "x": 1, "y": 0.5 }, "arrow": "end", "later": 2 },
            { "id": "out", "from": "Note.md", "to": "Other.md", "arrow": "end" }
        ]
    });
    let dir = project(&[
        ("Note.md", "one"),
        ("Note 2.md", "two"),
        ("Other.md", ""),
        ("board.json", &saved.to_string()),
    ]);
    let chosen = parcel("", &[("Note.md", 30, 30), ("Note 2.md", 430, 30)]);
    let copied = copy_cards(dir.path(), &chosen, &[]).unwrap();

    assert_eq!(copied.cards, ["Note 3.md", "Note 4.md"]);
    assert_eq!(text(&dir, "Note 3.md"), "one");
    assert_eq!(text(&dir, "Note 4.md"), "two");
    assert_eq!(text(&dir, "Note 2.md"), "two");
    let now = layout(&dir, "board.json");
    assert_eq!(
        now["cards"][3],
        json!({ "name": "Note 3.md", "x": 30, "y": 30, "w": 340, "color": "#ffe08a", "tags": ["A"], "later": 1 })
    );
    assert_eq!(
        now["cards"][4],
        json!({ "name": "Note 4.md", "x": 430, "y": 30, "locked": true })
    );
    assert_eq!(now["lines"].as_array().unwrap().len(), 3);
    assert_eq!(copied.lines.len(), 1);
    assert_eq!(
        now["lines"][2],
        json!({
            "id": copied.lines[0], "from": "Note 3.md", "to": { "card": "Note 4.md", "x": 1, "y": 0.5 },
            "arrow": "end", "later": 2
        })
    );
}

#[test]
fn names_never_overwrite_a_file() {
    let dir = project(&[
        ("A/Note 2.md", "new"),
        ("A/Plan v1.5", "new"),
        ("A/Menu/Drinks.md", "new"),
        ("A/Photo.PNG", "new"),
        ("B/note 2.MD", "old"),
        ("B/Note 3.md", "old"),
        ("B/Menu", "old"),
    ]);
    let cards = ["Note 2.md", "Plan v1.5", "Menu", "Photo.PNG"].map(|name| (name, 0, 0));
    let copied = copy_cards(dir.path(), &parcel("A", &cards), &path("B")).unwrap();
    assert_eq!(
        copied.cards,
        ["Note 4.md", "Plan v1.5", "Menu 2", "Photo.PNG"]
    );
    assert_eq!(text(&dir, "B/Menu 2/Drinks.md"), "new");
    for name in ["note 2.MD", "Note 3.md", "Menu"] {
        assert_eq!(text(&dir, &format!("B/{name}")), "old");
    }
}

#[test]
fn a_board_never_goes_inside_itself_and_what_is_gone_is_not_copied() {
    let dir = project(&[("A/In/Note.md", ""), ("Note.md", "")]);
    let before = files(&dir, "A/In");
    for to in ["A", "A/In"] {
        let chosen = parcel("", &[("Note.md", 0, 0), ("A", 0, 0)]);
        let refused = copy_cards(dir.path(), &chosen, &path(to));
        assert!(matches!(refused, Err(Error::InsideItself)));
    }
    let chosen = parcel("", &[("Note.md", 0, 0), ("Gone.md", 0, 0)]);
    let refused = copy_cards(dir.path(), &chosen, &path("A/In"));
    assert!(matches!(refused, Err(Error::Gone(name)) if name == "Gone.md"));
    assert_eq!(files(&dir, "A/In"), before);
    assert_eq!(files(&dir, "A"), ["In"]);

    write(&dir, "A/In/board.json", "{");
    let chosen = parcel("", &[("Note.md", 0, 0)]);
    assert!(copy_cards(dir.path(), &chosen, &path("A/In")).is_err());
    assert_eq!(files(&dir, "A/In"), ["Note.md", "board.json"]);
}

#[test]
fn links_in_a_copy_lead_to_the_same_place_or_inside_the_copied_board() {
    let dir = project(&[
        ("A/Note.md", "[t](../T) [in](In) [other](Other.md)"),
        ("A/Other.md", ""),
        ("A/In/Low.md", "[t](../../T) [up](..) [me](../In)"),
        ("A/In/to.shortcut", "Board=A/In\n"),
        ("A/In/out.shortcut", "Board=T\n"),
        ("A/In/low.synced", "Note=A/In/Low.md\n"),
        ("T/Note.md", "[in](../A/In)"),
    ]);
    let chosen = parcel("A", &[("Note.md", 0, 0), ("Other.md", 0, 0), ("In", 0, 0)]);
    let copied = copy_cards(dir.path(), &chosen, &path("T")).unwrap();
    assert_eq!(copied.cards, ["Note 2.md", "Other.md", "In"]);
    assert!(copied.left.is_empty());
    assert_eq!(
        text(&dir, "T/Note 2.md"),
        "[t](../T) [in](../A/In) [other](../A/Other.md)"
    );
    assert_eq!(
        text(&dir, "T/In/Low.md"),
        "[t](../../T) [up](../../A) [me](../In)"
    );
    assert_eq!(text(&dir, "T/In/to.shortcut"), "Board=T/In\n");
    assert_eq!(text(&dir, "T/In/out.shortcut"), "Board=T\n");
    assert_eq!(text(&dir, "T/In/low.synced"), "Note=T/In/Low.md\n");
    assert_eq!(text(&dir, "T/Note.md"), "[in](../A/In)");
    assert_eq!(text(&dir, "A/In/to.shortcut"), "Board=A/In\n");
}

#[test]
fn a_chosen_line_is_joined_to_the_copies_and_unlocked() {
    let dir = project(&[("Note.md", ""), ("Other.md", "")]);
    let mut line = Line::new(End::Card("Note.md".into()), End::Card("Other.md".into()));
    line.is_locked = true;
    let chosen = Parcel {
        lines: vec![line.clone()],
        ..parcel("", &[("Note.md", 0, 0)])
    };
    let copied = copy_cards(dir.path(), &chosen, &[]).unwrap();
    let lines = &layout(&dir, "board.json")["lines"];
    assert_ne!(copied.lines[0], line.id);
    assert_eq!(
        lines,
        &json!([{ "id": copied.lines[0], "from": "Note 2.md", "to": "Other.md", "arrow": "end" }])
    );
}
