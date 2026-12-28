use std::collections::{HashMap, HashSet};

use board::Column;
use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{Canvas, Placed, count_label};
use crate::geometry::{Area, Spot};
use crate::theme::{HEADING_FONT, Paper, palette};

const WIDTH: f64 = 338.0;
const MIN_WIDTH: f64 = 200.0;
const HEADER: f64 = 78.0;
const FOOT: f64 = 100.0;
const PADDING: f64 = 8.0;
const GAP: f64 = 8.0;
const TITLE_SIDE: f64 = 32.0;
const TITLE_TOP: f64 = 17.0;
const TITLE_SIZE: f64 = 17.0;
const TITLE_HEIGHT: f64 = 25.0;
const SMALL_SIZE: f64 = 12.0;
const SMALL_HEIGHT: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub(super) width: f64,
    pub(super) is_hidden: bool,
}

pub(super) enum Layer {
    Card(usize),
    Column(usize),
}

fn width_of(column: &Column) -> f64 {
    column.width.unwrap_or(WIDTH).max(MIN_WIDTH)
}

pub(super) fn stack(cards: &mut [Placed], columns: &[Column]) -> HashMap<String, f64> {
    let listed: HashSet<_> = columns.iter().flat_map(|column| &column.cards).collect();
    let mut places = HashMap::new();
    for (index, card) in cards.iter_mut().enumerate() {
        if listed.contains(&card.name) {
            places.insert(card.name.clone(), index);
        } else {
            card.set_slot(None);
        }
    }
    let mut heights = HashMap::new();
    for column in columns {
        let slot = Slot {
            width: width_of(column) - 2.0 * PADDING,
            is_hidden: column.is_collapsed,
        };
        let mut end = HEADER;
        for index in column.cards.iter().filter_map(|name| places.get(name)) {
            let card = &mut cards[*index];
            card.set_slot(Some(slot));
            card.spot = Spot {
                x: column.x + PADDING,
                y: column.y + end,
            };
            end += card.drawn_or_guessed_area().h + GAP;
        }
        let height = if column.is_collapsed {
            HEADER
        } else if end == HEADER {
            HEADER + FOOT
        } else {
            end - GAP + PADDING
        };
        heights.insert(column.id.clone(), height);
    }
    heights
}

pub(super) fn area_of(column: &Column, heights: &HashMap<String, f64>) -> Area {
    Area {
        x: column.x,
        y: column.y,
        w: width_of(column),
        h: heights.get(&column.id).copied().unwrap_or(HEADER),
    }
}

impl Canvas {
    pub fn stack_cards(&mut self) {
        self.is_unsettled = false;
        self.column_heights = stack(&mut self.cards, &self.columns);
    }

    pub(super) fn column_area(&self, column: &Column) -> Area {
        area_of(column, &self.column_heights)
    }

    pub(super) fn layers(&self) -> Vec<Layer> {
        let over = |name: Option<&String>| {
            let columns = self.columns.iter().enumerate();
            let columns = columns.filter(|(_, column)| column.above.as_ref() == name);
            let layers = columns.map(|(index, _)| Layer::Column(index));
            layers.collect::<Vec<_>>()
        };
        let mut layers = over(None);
        for (index, card) in self.cards.iter().enumerate() {
            if card.slot.is_none() {
                layers.push(Layer::Card(index));
            }
            layers.extend(over(Some(&card.name)));
        }
        let mut all = Vec::new();
        for layer in layers {
            let inside = match layer {
                Layer::Card(_) => &[][..],
                Layer::Column(index) => &self.columns[index].cards,
            };
            all.push(layer);
            let inside = inside.iter().filter_map(|name| self.index_of(name));
            all.extend(inside.map(Layer::Card));
        }
        all
    }

    fn count(&self, column: &Column) -> String {
        let cards = column.cards.iter().filter_map(|name| self.index_of(name));
        let (boards, cards): (Vec<_>, Vec<_>) =
            cards.partition(|index| self.cards[*index].look.is_some());
        count_label(&board::Board {
            boards: boards.len(),
            cards: cards.len(),
            ..Default::default()
        })
    }

    pub(super) fn render_column(&self, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let column = &self.columns[index];
        let area = self.column_area(column);
        if !self.is_near(&area) {
            return None;
        }
        let scaled = |length: f64| px((length * self.view.zoom) as f32);
        let corner = self.view.to_screen(Spot {
            x: area.x,
            y: area.y,
        });
        let colors = palette(cx);
        let paper = column.color.map(Paper::new);
        let ink = paper.map_or(colors.text, |paper| paper.ink);
        let faint = |plain: Hsla| paper.map_or(plain, |paper| paper.ink.opacity(0.7));
        let small = |text: SharedString| {
            div()
                .text_size(scaled(SMALL_SIZE))
                .line_height(scaled(SMALL_HEIGHT))
                .text_color(faint(colors.subtle))
                .child(text)
        };
        let title = if column.title.is_empty() {
            div()
                .text_color(faint(colors.placeholder))
                .child("Untitled")
        } else {
            div().text_color(ink).child(column.title.clone())
        };
        let header = div()
            .flex()
            .flex_col()
            .h(scaled(HEADER))
            .px(scaled(TITLE_SIDE))
            .pt(scaled(TITLE_TOP))
            .text_center()
            .child(
                title
                    .truncate()
                    .font_family(HEADING_FONT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(scaled(TITLE_SIZE))
                    .line_height(scaled(TITLE_HEIGHT)),
            )
            .child(small(self.count(column).into()));
        let is_empty = !column.is_collapsed && area.h == HEADER + FOOT && column.cards.is_empty();
        let hint = is_empty.then(|| {
            small("Drag cards here".into())
                .flex()
                .items_center()
                .justify_center()
                .h(scaled(FOOT))
        });
        let drawn = div()
            .id(format!("column-{}", column.id))
            .absolute()
            .left(px(corner.x as f32))
            .top(px(corner.y as f32))
            .w(scaled(area.w))
            .h(scaled(area.h))
            .bg(paper.map_or(cx.theme().background, |paper| paper.color))
            .child(header)
            .children(hint);
        Some(drawn.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::prelude::v1::test;

    use gpui_kit::test::TestWindowExt;
    use tempfile::TempDir;

    use super::*;
    use crate::images::Images;
    use crate::saver::Saver;

    const BOARD: &str = r##"{
  "cards": [
    { "name": "A.md", "x": 0, "y": 0, "w": 200, "h": 100 },
    { "name": "B.md", "x": 500, "y": 9, "w": 200, "h": 150 },
    { "name": "C.md", "x": 0, "y": 300, "w": 200, "h": 100 },
    { "name": "Inside", "x": 0, "y": 300 }
  ],
  "columns": [
    { "id": "1", "title": "One", "x": 300, "y": 0, "cards": ["B.md", "Gone.md", "Inside"], "tags": ["t"] },
    { "id": "2", "title": "Two", "x": 700, "y": 0, "w": 250, "above": "C.md", "cards": [] }
  ]
}
"##;

    fn open<'a>(
        layout: &str,
        cx: &'a mut TestAppContext,
    ) -> (TempDir, Entity<Canvas>, &'a mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("board.json"), layout).unwrap();
        for name in ["A.md", "B.md", "C.md"] {
            fs::write(dir.path().join(name), "A note").unwrap();
        }
        fs::create_dir(dir.path().join("Inside")).unwrap();
        let folder = dir.path().to_path_buf();
        let contents = board::open(&folder).unwrap();
        let (canvas, cx) = cx.add_window_view(|window, cx| {
            let saver = cx.new(|_| Saver::default());
            let images = cx.new(|_| Images::default());
            Canvas::new(folder.clone(), folder, contents, saver, images, window, cx)
        });
        settle(cx);
        (dir, canvas, cx)
    }

    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        for _ in 0..3 {
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.render_frame(cx);
            });
        }
    }

    fn area(canvas: &Entity<Canvas>, name: &str, cx: &mut VisualTestContext) -> [f64; 4] {
        canvas.read_with(cx, |canvas, _| {
            let card = &canvas.cards[canvas.index_of(name).unwrap()];
            assert!(!card.is_hidden(), "{name}");
            let Area { x, y, w, h } = card.drawn_area();
            [x, y, w, h]
        })
    }

    fn frame(canvas: &Entity<Canvas>, id: &str, cx: &mut VisualTestContext) -> [f64; 4] {
        canvas.read_with(cx, |canvas, _| {
            let mut columns = canvas.columns.iter();
            let column = columns.find(|column| column.id == id).unwrap();
            let Area { x, y, w, h } = canvas.column_area(column);
            [x, y, w, h]
        })
    }

    #[gpui_kit::test]
    fn cards_are_stacked_with_the_same_width(cx: &mut TestAppContext) {
        let (_dir, canvas, cx) = open(BOARD, cx);
        assert_eq!(area(&canvas, "A.md", cx), [0.0, 0.0, 200.0, 100.0]);
        assert_eq!(area(&canvas, "B.md", cx), [308.0, 78.0, 322.0, 44.0]);
        assert_eq!(area(&canvas, "Inside", cx), [308.0, 130.0, 322.0, 92.0]);
        assert_eq!(frame(&canvas, "1", cx), [300.0, 0.0, 338.0, 230.0]);
        assert_eq!(frame(&canvas, "2", cx), [700.0, 0.0, 250.0, 178.0]);
        let count = |id: usize| canvas.read_with(cx, |it, _| it.count(&it.columns[id]));
        assert_eq!([count(0), count(1)], ["1 board, 1 card", "0 cards"]);
    }

    #[gpui_kit::test]
    fn a_collapsed_column_hides_its_cards(cx: &mut TestAppContext) {
        let layout = BOARD.replace(r#""title": "One""#, r#""title": "One", "collapsed": true"#);
        let (_dir, canvas, cx) = open(&layout, cx);
        assert_eq!(frame(&canvas, "1", cx), [300.0, 0.0, 338.0, 78.0]);
        cx.simulate_keystrokes("secondary-a");
        canvas.read_with(cx, |canvas, _| {
            assert!(!canvas.selected.contains("B.md"));
            assert_eq!(canvas.areas().len(), 4);
        });
    }

    #[gpui_kit::test]
    fn a_column_is_drawn_over_the_card_it_names(cx: &mut TestAppContext) {
        let (_dir, canvas, cx) = open(BOARD, cx);
        let layers = canvas.read_with(cx, |canvas, _| {
            let name = |layer| match layer {
                Layer::Card(index) => canvas.cards[index].name.clone(),
                Layer::Column(index) => canvas.columns[index].id.clone(),
            };
            canvas.layers().into_iter().map(name).collect::<Vec<_>>()
        });
        assert_eq!(layers, ["1", "B.md", "Inside", "A.md", "C.md", "2"]);
    }

    #[gpui_kit::test]
    fn a_change_from_outside_shows_up(cx: &mut TestAppContext) {
        let (dir, canvas, cx) = open(BOARD, cx);
        let refresh = |cx: &mut VisualTestContext| {
            let contents = board::open(dir.path()).unwrap();
            canvas.update_in(cx, |it, window, cx| it.refresh(contents, window, cx));
            settle(cx);
        };
        let layout = BOARD.replace(r#""B.md", "Gone.md""#, r#""A.md""#);
        fs::write(dir.path().join("board.json"), layout).unwrap();
        refresh(cx);
        assert_eq!(area(&canvas, "A.md", cx), [308.0, 78.0, 322.0, 44.0]);
        assert_eq!(area(&canvas, "B.md", cx)[..2], [500.0, 9.0]);
        canvas.read_with(cx, |canvas, _| {
            let mut cards = arrange_again(&dir);
            assert!(canvas.shows(&mut cards, &canvas.columns));
        });
    }

    fn arrange_again(dir: &TempDir) -> Vec<Placed> {
        let cards = board::read(dir.path()).unwrap();
        cards.into_iter().map(Placed::new).collect()
    }
}
