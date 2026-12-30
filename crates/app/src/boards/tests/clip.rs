use std::prelude::v1::test;

use board::{End, Line};

use super::*;

fn page(boards: &Entity<Boards>, cx: &mut VisualTestContext) -> Entity<Canvas> {
    boards.read_with(cx, |boards, _| match &boards.page {
        Page::Board(canvas) => canvas.clone(),
        Page::Problem(problem) => panic!("{problem}"),
    })
}

fn chosen(boards: &Entity<Boards>, cx: &mut VisualTestContext) -> [Vec<String>; 3] {
    let mut chosen = selected(boards, cx);
    chosen.iter_mut().for_each(|names| names.sort());
    chosen
}

fn saved(dir: &TempDir, board: &str) -> Contents {
    board::open(&dir.path().join(board)).unwrap()
}

fn spot_in(contents: &Contents, name: &str) -> (f64, f64) {
    let mut cards = contents.cards.iter();
    cards
        .find(|card| card.name == name)
        .unwrap()
        .position
        .unwrap()
}

#[gpui_kit::test]
fn duplicated_cards_keep_their_look_and_the_line_between(cx: &mut TestAppContext) {
    let (dir, boards, cx) = open(cx);
    let before = layout(&dir);
    select(&boards, &["Welcome.md", "Guest list.md"], cx);
    keys("secondary-d", cx);
    let names = ["Guest list 2.md", "Welcome 2.md"];
    let [cards, _, lines] = chosen(&boards, cx);
    assert_eq!(cards, names);
    let now = saved(&dir, "");
    let find = |name: &str| now.cards.iter().find(|card| card.name == name).unwrap();
    assert_eq!(find("Welcome 2.md").color, Some(0xffe08a));
    assert_eq!(find("Welcome 2.md").width, Some(340.0));
    assert_eq!(find("Guest list 2.md").tags, ["People"]);
    assert_eq!(spot_in(&now, "Welcome 2.md"), (110.0, 90.0));
    assert_eq!(spot_in(&now, "Guest list 2.md"), (510.0, 90.0));
    let line = now.lines.last().unwrap();
    assert_eq!(lines, std::slice::from_ref(&line.id));
    assert_eq!(line.from, End::Card("Welcome 2.md".into()));
    assert_eq!(line.to, End::Card("Guest list 2.md".into()));

    keys("secondary-z", cx);
    assert_eq!(layout(&dir), before);
    assert!(!dir.path().join("Welcome 2.md").exists());
    assert_eq!(board::read_trash(dir.path()).unwrap().len(), 2);
    keys("secondary-y", cx);
    let again = saved(&dir, "");
    assert_eq!((again.cards.len(), again.lines.len()), (9, 3));
    assert!(dir.path().join("Welcome 2.md").exists());
}

fn choose_line(boards: &Entity<Boards>, id: &str, cx: &mut VisualTestContext) {
    keys("escape", cx);
    let at = page(boards, cx).read_with(cx, |canvas, _| canvas.line_middle(id));
    cx.simulate_click(at, Modifiers::default());
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(chosen(boards, cx)[2], [id]);
}

fn line(dir: &TempDir, board: &str) -> Line {
    saved(dir, board).lines.pop().unwrap()
}

#[gpui_kit::test]
fn a_line_is_duplicated_on_its_own(cx: &mut TestAppContext) {
    let (dir, boards, cx) = open(cx);
    choose_line(&boards, "line-1", cx);
    keys("secondary-d", cx);
    let copy = line(&dir, "");
    assert_eq!(copy.color, Some(0x4c9ff0));
    assert_eq!(copy.from, End::Card("Welcome.md".into()));
    assert_eq!(chosen(&boards, cx)[2], [copy.id]);
    assert_eq!(saved(&dir, "").cards.len(), 7);
    keys("secondary-z", cx);
    assert_eq!(saved(&dir, "").lines.len(), 2);
    keys("secondary-y", cx);
    assert_eq!(saved(&dir, "").lines.len(), 3);
}

fn mouse_to(x: f32, y: f32, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
}

fn spot_at(boards: &Entity<Boards>, x: f32, y: f32, cx: &mut VisualTestContext) -> (f64, f64) {
    let (view, _) = shown(boards, cx);
    let origin = page(boards, cx).read_with(cx, |canvas, _| canvas.corner());
    let spot = view.to_canvas(Spot {
        x: f64::from(x - f32::from(origin.x)),
        y: f64::from(y - f32::from(origin.y)),
    });
    (spot.x.round(), spot.y.round())
}

#[gpui_kit::test]
fn cards_are_copied_to_another_board_as_many_times_as_wanted(cx: &mut TestAppContext) {
    let (dir, boards, cx) = open(cx);
    let home = layout(&dir);
    select(&boards, &["Welcome.md", "Guest list.md"], cx);
    keys("secondary-c", cx);
    assert_eq!(layout(&dir), home);
    enter(&boards, "Menu", cx);
    mouse_to(500., 400., cx);
    let (x, y) = spot_at(&boards, 500., 400., cx);
    keys("secondary-v", cx);
    let menu = saved(&dir, "Menu");
    assert_eq!(spot_in(&menu, "Welcome.md"), (x, y));
    assert_eq!(spot_in(&menu, "Guest list.md"), (x + 400.0, y));
    assert_eq!(chosen(&boards, cx)[0], ["Guest list.md", "Welcome.md"]);
    assert_eq!(menu.lines.len(), 1);
    keys("secondary-v", cx);
    assert!(dir.path().join("Menu/Welcome 2.md").exists());
    assert_eq!(layout(&dir), home);
    keys("secondary-z secondary-z", cx);
    assert_eq!(saved(&dir, "Menu").cards.len(), 1);
}

#[gpui_kit::test]
fn a_copied_board_brings_what_is_inside_but_never_goes_inside_itself(cx: &mut TestAppContext) {
    let (dir, boards, cx) = open(cx);
    select(&boards, &["Menu"], cx);
    keys("secondary-c", cx);
    mouse_to(200., 600., cx);
    keys("secondary-v", cx);
    assert!(dir.path().join("Menu 2/Drinks.md").exists());
    assert_eq!(saved(&dir, "").cards.len(), 8);
    enter(&boards, "Menu", cx);
    keys("secondary-v", cx);
    assert!(notice(&boards, cx).unwrap().contains("inside itself"));
    assert_eq!(saved(&dir, "Menu").cards.len(), 1);
}

#[gpui_kit::test]
fn the_last_thing_copied_is_pasted_and_what_is_gone_is_told(cx: &mut TestAppContext) {
    let (dir, boards, cx) = open(cx);
    select(&boards, &["Welcome.md"], cx);
    keys("secondary-c", cx);
    let copied = cx.read_from_clipboard().unwrap();
    mouse_to(900., 600., cx);
    cx.write_to_clipboard(ClipboardItem::new_string("https://example.com".into()));
    keys("secondary-v", cx);
    assert_eq!(chosen(&boards, cx)[0], ["example.com.link"]);

    cx.write_to_clipboard(copied.clone());
    fs::rename(dir.path().join("Welcome.md"), dir.path().join("Hi.md")).unwrap();
    keys("secondary-v", cx);
    assert!(
        notice(&boards, cx)
            .unwrap()
            .contains("Welcome.md is no longer")
    );
    fs::rename(dir.path().join("Hi.md"), dir.path().join("Welcome.md")).unwrap();
    select(&boards, &["Welcome.md"], cx);
    keys("delete", cx);
    fs::write(dir.path().join("Welcome.md"), "another").unwrap();
    keys("secondary-v", cx);
    assert!(notice(&boards, cx).unwrap().contains("Copy them again"));
    assert!(!dir.path().join("Welcome 2.md").exists());

    let other = ("mosa-cards", "1", "C:/Other");
    let other = ClipboardItem::new_string_with_json_metadata("Note.md".into(), other);
    cx.write_to_clipboard(other);
    keys("secondary-v", cx);
    assert!(
        notice(&boards, cx)
            .unwrap()
            .contains("the project they were copied from")
    );
}

#[gpui_kit::test]
fn a_line_pasted_on_another_board_is_loose(cx: &mut TestAppContext) {
    let (dir, boards, cx) = open(cx);
    choose_line(&boards, "line-1", cx);
    keys("secondary-c", cx);
    mouse_to(200., 600., cx);
    keys("secondary-v", cx);
    assert_eq!(line(&dir, "").from, End::Card("Welcome.md".into()));
    enter(&boards, "Menu", cx);
    keys("secondary-v", cx);
    let pasted = line(&dir, "Menu");
    assert!(pasted.ends().iter().all(|end| end.is_loose()));
    assert_eq!(pasted.color, Some(0x4c9ff0));
    keys("secondary-z", cx);
    assert!(saved(&dir, "Menu").lines.is_empty());
}

#[gpui_kit::test]
fn the_shortcuts_act_on_the_text_being_edited(cx: &mut TestAppContext) {
    let (dir, boards, cx) = open(cx);
    double_click(&boards, "Welcome.md", cx);
    settle(cx);
    keys("secondary-a secondary-c secondary-d", cx);
    let text = cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(text.len() > "Welcome.md".len());
    keys("secondary-v escape", cx);
    assert_eq!(saved(&dir, "").cards.len(), 7);
}
