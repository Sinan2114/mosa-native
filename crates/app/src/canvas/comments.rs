use board::Column;
use board::search::Place;
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tags::{OUT, SIZE};
use super::{BOARD_WIDTH, Canvas, Placed};
use crate::geometry::Area;

const OVER_HEADING: f64 = 20.0;
const TEXT_WIDTH: Pixels = px(280.);
const TEXT_HEIGHT: Pixels = px(240.);

fn bubble(x: f64, y: f64) -> Area {
    let (w, h) = (SIZE, SIZE);
    Area { x, y, w, h }
}

impl Placed {
    pub(super) fn bubble_area(&self) -> Area {
        if self.look.is_some() && self.slot.is_none() {
            return bubble(BOARD_WIDTH / 2.0 - 36.0 - OUT, 4.0 - OUT);
        }
        let above = if self.is_heading() { OVER_HEADING } else { OUT };
        bubble(-OUT, -above)
    }

    pub(super) fn comment_bubble(&self) -> Option<Area> {
        self.place.comment.as_ref().map(|_| self.bubble_area())
    }
}

pub(super) fn column_bubble(column: &Column) -> Option<Area> {
    column.comment.as_ref().map(|_| bubble(-OUT, -OUT))
}

struct CommentText(SharedString);

impl Render for CommentText {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("comment-text")
            .occlude()
            .max_w(TEXT_WIDTH)
            .max_h(TEXT_HEIGHT)
            .overflow_y_scroll()
            .p(px(12.))
            .rounded(px(6.))
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .text_size(px(14.))
            .line_height(px(20.))
            .shadow_lg()
            .child(self.0.clone())
    }
}

impl Canvas {
    pub(super) fn render_bubble(
        &self,
        _place: Place,
        area: Option<Area>,
        comment: Option<&String>,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let text = SharedString::from(comment?);
        let label = format!("Comment: {text}");
        let icon = Icon::default()
            .path("icons/message-square.svg")
            .size(px((14.0 * self.view.zoom) as f32))
            .text_color(cx.theme().muted_foreground);
        let bubble = self.badge_box("comment", label, area?, cx);
        Some(
            bubble
                .test_support()
                .child(icon)
                .hoverable_tooltip(move |_, cx| cx.new(|_| CommentText(text.clone())).into()),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::prelude::v1::test;

    use super::super::Slot;
    use super::*;

    fn placed(name: &str, style: &str) -> Placed {
        let dir = tempfile::tempdir().unwrap();
        let layout = format!(r#"{{ "cards": [{{ "name": "{name}", "comment": "Ask"{style} }}] }}"#);
        fs::write(dir.path().join("board.json"), layout).unwrap();
        let file = dir.path().join(name);
        if name.ends_with(".md") {
            fs::write(file, "Text").unwrap();
        } else {
            fs::create_dir(file).unwrap();
        }
        Placed::new(board::read(dir.path()).unwrap().remove(0))
    }

    #[test]
    fn a_bubble_sits_where_it_does_not_cover_the_text() {
        let corner = |card: &Placed| {
            let area = card.comment_bubble().unwrap();
            (area.x, area.y, area.w, area.h)
        };
        let heading = r#", "style": "heading""#;
        assert_eq!(corner(&placed("a.md", "")), (-10.0, -10.0, 24.0, 24.0));
        assert_eq!(corner(&placed("a.md", heading)), (-10.0, -20.0, 24.0, 24.0));
        let mut menu = placed("Menu", "");
        assert_eq!(corner(&menu), (26.0, -6.0, 24.0, 24.0));
        menu.set_slot(Some(Slot {
            width: 300.0,
            is_hidden: false,
        }));
        assert_eq!(corner(&menu), (-10.0, -10.0, 24.0, 24.0));
        menu.place.comment = None;
        assert!(menu.comment_bubble().is_none());
    }
}
