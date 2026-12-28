use std::fs;

use board::{Restored, rename_board, restore, trash, undo_trash};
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

fn path(text: &str) -> Vec<String> {
    text.split_terminator('/').map(String::from).collect()
}

fn throw(dir: &TempDir, board: &str, name: &str) -> String {
    trash(dir.path(), &path(board), name).unwrap().id
}

fn rename(dir: &TempDir, board: &str, from: &str, to: &str) {
    let renamed = rename_board(dir.path(), &path(board), from, to).unwrap();
    assert_eq!((renamed.name.as_str(), renamed.left.len()), (to, 0));
}

fn index(dir: &TempDir) -> Value {
    serde_json::from_str(&text(dir, ".trash/index.json")).unwrap()
}

#[test]
fn links_follow_a_board_that_is_renamed() {
    let dir = project(&[
        ("T/Deep/Low.md", "[a](../../A) [t](..) [self](Low.md)"),
        (
            "A/Note.md",
            "[t](../T) [in](In) [low](<../T/Deep/Low.md>#x) [gone](../Gone) [web](a.com)",
        ),
        ("A/In/Note.md", "[t](../../T) [a](..)"),
        ("Castle.md", "[no](Tower) [ghost](T/Ghost) `[t](T)`"),
        ("Tower/Note.md", ""),
    ]);
    let id = throw(&dir, "A/In", "Note.md");
    rename(&dir, "", "T", "T (2)");

    assert_eq!(
        text(&dir, "A/Note.md"),
        "[t](../T%20%282%29) [in](In) [low](../T%20%282%29/Deep/Low.md#x) [gone](../Gone) [web](a.com)"
    );
    let trashed = text(&dir, &format!(".trash/{id}/Note.md"));
    assert_eq!(trashed, "[t](../../T%20%282%29) [a](..)");
    let inside = text(&dir, "T (2)/Deep/Low.md");
    assert_eq!(inside, "[a](../../A) [t](..) [self](Low.md)");
    let same = "[no](Tower) [ghost](T/Ghost) `[t](T)`";
    assert_eq!(text(&dir, "Castle.md"), same);

    rename(&dir, "", "T (2)", "T");
    assert_eq!(
        text(&dir, "A/Note.md"),
        "[t](../T) [in](In) [low](../T/Deep/Low.md#x) [gone](../Gone) [web](a.com)"
    );
}

#[test]
fn shortcuts_and_copies_follow_a_board_that_is_renamed() {
    let dir = project(&[
        ("Cast/Ana/Bio.md", "bio"),
        ("Castle/Note.md", ""),
        ("Story/cast.shortcut", "Board=Cast\n"),
        ("Story/ana.shortcut", "Board=Cast/Ana\n"),
        ("Story/castle.shortcut", "Board=Castle\n"),
        ("Story/ghost.shortcut", "Board=Cast/Ghost\n"),
        ("Story/bio.synced", "Note=Cast/Ana/Bio.md\n"),
        ("Story/old.shortcut", "Board=Cast/Ana\n"),
    ]);
    let id = throw(&dir, "Story", "old.shortcut");
    rename(&dir, "", "Cast", "People");
    rename(&dir, "People", "Ana", "Zoé");
    for (name, target) in [
        ("Story/cast.shortcut", "Board=People\n"),
        ("Story/ana.shortcut", "Board=People/Zoé\n"),
        ("Story/castle.shortcut", "Board=Castle\n"),
        ("Story/ghost.shortcut", "Board=Cast/Ghost\n"),
        ("Story/bio.synced", "Note=People/Zoé/Bio.md\n"),
        (&format!(".trash/{id}/old.shortcut"), "Board=People/Zoé\n"),
    ] {
        assert_eq!(text(&dir, name), target, "{name}");
    }
}

#[test]
fn what_is_in_the_trash_follows_its_board() {
    let dir = project(&[
        ("Menu/Drinks.md", "[plan](../Plan.md)"),
        ("Plan.md", "[drinks](Menu/Drinks.md)"),
    ]);
    let id = throw(&dir, "Menu", "Drinks.md");
    rename(&dir, "", "Menu", "Food");
    assert_eq!(index(&dir)[0]["path"], json!(["Food"]));
    assert_eq!(text(&dir, "Plan.md"), "[drinks](./Food/Drinks.md)");
    let restored = restore(dir.path(), &id).unwrap();
    assert_eq!(restored.path, ["Food"]);
    assert_eq!(text(&dir, "Food/Drinks.md"), "[plan](../Plan.md)");
}

fn modified(dir: &TempDir, name: &str) -> std::time::SystemTime {
    let file = fs::metadata(dir.path().join(name)).unwrap();
    file.modified().unwrap()
}

#[test]
fn only_what_has_something_to_correct_is_written() {
    let dir = project(&[
        ("Menu/Drinks.md", "x"),
        ("Yes.md", "\u{feff}[m](Menu)\r\n"),
        ("No.md", "[w](https://a.b) [y](./Yes.md)"),
        ("No.shortcut", "Board=Other"),
        ("CLAUDE.md", "[m](Menu)"),
        (".claude/rules/x.md", "[m](../../Menu)"),
    ]);
    fs::write(dir.path().join("Latin.md"), b"[m](Menu) \xf1").unwrap();
    let names = [
        "No.md",
        "No.shortcut",
        "Latin.md",
        "CLAUDE.md",
        ".claude/rules/x.md",
    ];
    let before = names.map(|name| modified(&dir, name));
    rename(&dir, "", "Menu", "Food");
    assert_eq!(names.map(|name| modified(&dir, name)), before);
    assert_eq!(text(&dir, "Yes.md"), "\u{feff}[m](./Food)\r\n");
}

#[test]
fn a_damaged_trash_does_not_stop_the_rest() {
    let dir = project(&[
        ("Menu/Drinks.md", ""),
        ("Plan.md", "[m](Menu)"),
        (".trash/index.json", "[{"),
    ]);
    let renamed = rename_board(dir.path(), &[], "Menu", "Food").unwrap();
    assert_eq!(renamed.left, ["the trash"]);
    assert_eq!(text(&dir, "Plan.md"), "[m](./Food)");
    assert_eq!(text(&dir, ".trash/index.json"), "[{");
}

#[test]
fn references_follow_what_is_restored_somewhere_else() {
    let dir = project(&[
        (
            "Old/Cast/Bio.md",
            "[t](../../T) [me](../Cast) [note](../Note.md)",
        ),
        ("Old/Note.md", "[bio](Cast/Bio.md)"),
        ("T/Note.md", "[cast](../Old/Cast) [note](../Old/Note.md)"),
        ("T/cast.shortcut", "Board=Old/Cast\n"),
        ("T/bio.synced", "Note=Old/Cast/Bio.md\n"),
    ]);
    let note = throw(&dir, "Old", "Note.md");
    let cast = throw(&dir, "Old", "Cast");
    fs::remove_dir_all(dir.path().join("Old")).unwrap();
    let Restored { path, name, left } = restore(dir.path(), &cast).unwrap();
    assert_eq!((path.len(), &*name, left.len()), (0, "Cast", 0));
    assert_eq!(
        text(&dir, "Cast/Bio.md"),
        "[t](../T) [me](../Cast) [note](../Old/Note.md)"
    );
    let trashed = text(&dir, &format!(".trash/{note}/Note.md"));
    assert_eq!(trashed, "[bio](../Cast/Bio.md)");
    assert_eq!(
        text(&dir, "T/Note.md"),
        "[cast](../Cast) [note](../Old/Note.md)"
    );
    assert_eq!(text(&dir, "T/cast.shortcut"), "Board=Cast\n");
    assert_eq!(text(&dir, "T/bio.synced"), "Note=Cast/Bio.md\n");

    restore(dir.path(), &note).unwrap();
    assert_eq!(text(&dir, "Note.md"), "[bio](./Cast/Bio.md)");
    assert_eq!(
        text(&dir, "T/Note.md"),
        "[cast](../Cast) [note](../Note.md)"
    );
    assert_eq!(
        text(&dir, "Cast/Bio.md"),
        "[t](../T) [me](../Cast) [note](../Note.md)"
    );
}

#[test]
fn what_took_the_place_keeps_its_references() {
    let dir = project(&[
        ("Menu/Drinks.md", "[self](../Menu) [plan](../Plan.md)"),
        ("Menu/Me.shortcut", "Board=Menu\n"),
        ("Plan.md", "[m](Menu)"),
    ]);
    let menu = trash(dir.path(), &[], "Menu").unwrap();
    write(&dir, "Menu/Other.md", "[self](../Menu)");
    let restored = undo_trash(dir.path(), &menu).unwrap();
    assert_eq!(restored.name, "Menu (restored)");
    assert_eq!(text(&dir, "Plan.md"), "[m](Menu)");
    assert_eq!(text(&dir, "Menu/Other.md"), "[self](../Menu)");
    let inside = "[self](.) [plan](../Plan.md)";
    assert_eq!(text(&dir, "Menu (restored)/Drinks.md"), inside);
    let pointer = text(&dir, "Menu (restored)/Me.shortcut");
    assert_eq!(pointer, "Board=Menu (restored)\n");
}
