use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::columns::Slot;
use super::{Canvas, Placed, draw_link, draw_still};
use crate::side_panel::{draw_header, draw_panel, header_button, title};
use crate::theme::palette;

const WIDTH: f64 = 280.0;
pub(super) const SLOT: Slot = Slot {
    width: WIDTH,
    is_hidden: true,
    is_in_tray: true,
};

#[derive(Default)]
pub(super) struct Tray {
    pub(super) is_open: bool,
}

impl Tray {
    pub(super) fn new(cards: &[Placed]) -> Self {
        Self {
            is_open: !cards.is_empty() && cards.iter().all(Placed::is_in_tray),
        }
    }
}

impl Placed {
    pub(super) fn is_in_tray(&self) -> bool {
        self.slot.is_some_and(|slot| slot.is_in_tray)
    }
}

impl Canvas {
    pub(super) fn is_in_open_tray(&self, card: &Placed) -> bool {
        self.tray.is_open && card.is_in_tray()
    }

    fn unsorted(&self) -> impl Iterator<Item = &Placed> {
        self.cards.iter().filter(|card| card.is_in_tray())
    }

    pub(super) fn close_tray(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tray.is_open = false;
        self.focus(window, cx);
        cx.notify();
    }

    pub(super) fn render_tray_button(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let count = self.unsorted().count();
        if self.tray.is_open || count == 0 {
            return None;
        }
        let (colors, theme) = (palette(cx), cx.theme());
        let (hover, focus) = (theme.muted, colors.focus);
        let number = div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child(count.to_string());
        Some(
            div()
                .id("unsorted")
                .test_support()
                .role(Role::Button)
                .aria_label(format!("{count} Unsorted"))
                .tab_index(0)
                .occlude()
                .absolute()
                .top(px(12.))
                .right(px(12.))
                .flex()
                .gap(px(4.))
                .px(px(12.))
                .py(px(4.))
                .rounded(px(3.))
                .border_1()
                .border_color(colors.button_edge)
                .bg(theme.background)
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(colors.muted)
                .cursor_pointer()
                .hover(move |button| button.bg(hover))
                .focus_visible(move |button| button.border_color(focus))
                .child(number)
                .child("Unsorted")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.settle_down(window, cx);
                    this.tray.is_open = true;
                    cx.notify();
                })),
        )
    }

    pub(super) fn render_tray_hint(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let is_bare = self.columns.is_empty() && !self.cards.is_empty();
        (is_bare && self.cards.iter().all(Placed::is_in_tray)).then(|| {
            div()
                .absolute()
                .inset_0()
                .p(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .text_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(palette(cx).subtle)
                .child(
                    "This board's cards are in Unsorted. Drag them onto the board to place them.",
                )
        })
    }

    pub(super) fn render_tray(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.tray.is_open {
            return None;
        }
        let close = header_button("close-unsorted", "Close Unsorted", cx)
            .on_click(cx.listener(|this, _, window, cx| this.close_tray(window, cx)));
        let cards = self.unsorted().map(|card| self.render_unsorted(card, cx));
        let list = div()
            .id("unsorted-cards")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(20.))
            .overflow_y_scroll()
            .children(cards);
        Some(
            draw_panel("unsorted-panel", "Unsorted", cx)
                .bg(cx.theme().muted)
                .child(draw_header(None::<Div>, title("Unsorted"), close, cx))
                .child(list),
        )
    }

    fn render_unsorted(&self, card: &Placed, cx: &Context<Self>) -> impl IntoElement + use<> {
        let drawn = match &card.link {
            Some(link) => draw_link(card, link, self.preview_picture(card, cx), 1.0, cx),
            None => {
                let file = card.picture_file(self.folder.join(&card.name));
                draw_still(card, self.picture(&file, cx), card.width, cx)
            }
        };
        div()
            .id(format!("unsorted-{}", card.name))
            .test_support()
            .flex_none()
            .relative()
            .child(drawn)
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
    { "name": "C.md", "color": "#ffd14d" },
    { "name": "A.md", "x": 0, "y": 0, "w": 200, "h": 100 },
    { "name": "B.md", "w": 200 }
  ],
  "columns": [
    { "id": "1", "title": "One", "x": 300, "y": 0, "cards": ["D.md"] }
  ],
  "lines": [{ "id": "l", "from": "A.md", "to": "B.md" }]
}
"##;

    fn open<'a>(
        layout: &str,
        names: &[&str],
        cx: &'a mut TestAppContext,
    ) -> (TempDir, Entity<Canvas>, &'a mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("board.json"), layout).unwrap();
        for name in names {
            fs::write(dir.path().join(name), "A note").unwrap();
        }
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

    fn unsorted(canvas: &Entity<Canvas>, cx: &mut VisualTestContext) -> Vec<String> {
        canvas.read_with(cx, |canvas, _| {
            canvas.unsorted().map(|card| card.name.clone()).collect()
        })
    }

    fn has(id: &'static str, cx: &mut VisualTestContext) -> bool {
        settle(cx);
        cx.update(|window, _| window.try_find(id).is_some())
    }

    fn click(id: &'static str, cx: &mut VisualTestContext) {
        settle(cx);
        cx.update(|window, cx| window.click(id, cx));
        settle(cx);
    }

    fn layout(dir: &TempDir) -> String {
        fs::read_to_string(dir.path().join("board.json")).unwrap()
    }

    #[gpui_kit::test]
    fn cards_without_a_position_wait_in_the_tray_and_nothing_is_written(cx: &mut TestAppContext) {
        let names = ["A.md", "B.md", "C.md", "D.md", "F.md", "E.md"];
        let (dir, canvas, cx) = open(BOARD, &names, cx);
        assert_eq!(unsorted(&canvas, cx), ["C.md", "B.md", "E.md", "F.md"]);
        assert!(has("unsorted", cx) && !has("unsorted-B.md", cx));
        canvas.read_with(cx, |canvas, _| {
            assert_eq!(canvas.shown_lines().count(), 0);
            assert_eq!(canvas.areas().len(), 3);
        });
        click("unsorted", cx);
        assert!(!has("unsorted", cx) && has("unsorted-B.md", cx));
        assert!(!has("unsorted-A.md", cx) && !has("unsorted-D.md", cx));
        click("close-unsorted", cx);
        assert!(has("unsorted", cx));
        assert_eq!(layout(&dir), BOARD);
    }

    #[gpui_kit::test]
    fn new_files_go_to_the_tray_and_no_card_moves(cx: &mut TestAppContext) {
        let board = r#"{ "cards": [{ "name": "A.md", "x": 0, "y": 0 }] }"#;
        let (dir, canvas, cx) = open(board, &["A.md"], cx);
        assert!(!has("unsorted", cx));
        let before = canvas.read_with(cx, |canvas, _| canvas.shown());
        for name in ["New 2.md", "New 1.md"] {
            fs::write(dir.path().join(name), "New").unwrap();
        }
        let refresh = |cx: &mut VisualTestContext| {
            let contents = board::open(dir.path()).unwrap();
            canvas.update(cx, |canvas, cx| canvas.refresh(contents, cx));
        };
        refresh(cx);
        assert!(has("unsorted", cx));
        assert_eq!(unsorted(&canvas, cx), ["New 1.md", "New 2.md"]);
        let after = canvas.read_with(cx, |canvas, _| canvas.shown());
        assert_eq!((after.0, &after.1[0]), (before.0, &before.1[0]));
        click("unsorted", cx);
        for name in ["New 2.md", "New 1.md"] {
            fs::remove_file(dir.path().join(name)).unwrap();
        }
        refresh(cx);
        assert!(!has("unsorted", cx) && !has("unsorted-panel", cx));
        assert_eq!(layout(&dir), board);
    }

    #[gpui_kit::test]
    fn a_board_with_everything_unsorted_opens_its_tray(cx: &mut TestAppContext) {
        let (_dir, _, cx) = open("{}", &["A.md", "B.md"], cx);
        assert!(has("unsorted-A.md", cx) && !has("unsorted", cx));
    }
}
