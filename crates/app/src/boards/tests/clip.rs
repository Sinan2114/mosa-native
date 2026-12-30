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
