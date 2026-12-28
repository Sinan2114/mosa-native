use std::time::Duration;

use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{BOARD_WIDTH, Canvas, Placed};
use crate::geometry::Area;
use crate::tags::{TagList, TagNames};
use crate::theme::palette;

const SIZE: f64 = 24.0;
const OUT: f64 = 10.0;
const PLAIN_WIDTH: f64 = 30.0;
const DIGIT_WIDTH: f64 = 7.8;
const NAMES_DELAY: Duration = Duration::from_millis(100);

fn badge(x: f64, y: f64, count: usize) -> Option<Area> {
    let digits = count.to_string().len() as f64;
    (count > 0).then_some(Area {
        x,
        y,
        w: PLAIN_WIDTH + DIGIT_WIDTH * digits,
        h: SIZE,
    })
}

impl Placed {
    pub(super) fn tag_badge(&self) -> Option<Area> {
        let count = self.place.tags.len();
        let is_in_column = self.slot.is_some();
        if self.look.is_some() {
            let x = if is_in_column {
                24.0
            } else {
                BOARD_WIDTH / 2.0 - 36.0 - OUT
            };
            return badge(x, 58.0, count);
        }
        let bottom = match is_in_column {
            true if self.is_swatch() => 32.0,
            true => 2.0,
            false if self.is_swatch() || self.is_heading() => -16.0,
            false => -OUT,
        };
        let y = self.drawn_or_guessed_area().h - SIZE - bottom;
        let mut area = badge(-OUT, y, count)?;
        if is_in_column && self.is_note && !self.is_swatch() {
            area.x = self.width + OUT - area.w;
        }
        Some(area)
    }
}

pub(super) fn column_badge(height: f64, tags: &[String]) -> Option<Area> {
    badge(-OUT, height - SIZE + OUT, tags.len())
}

impl Canvas {
    pub fn share_tags(&mut self, tags: Entity<TagList>, cx: &mut Context<Self>) {
        cx.observe(&tags, |_, _, cx| cx.notify()).detach();
        self.tags = tags;
        cx.notify();
    }

    pub(super) fn render_badge(
        &self,
        area: Option<Area>,
        names: &[String],
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let area = area?;
        let scaled = |length: f64| px((length * self.view.zoom) as f32);
        let muted = cx.theme().muted_foreground;
        let shadow = BoxShadow::new(px(0.), scaled(1.0), palette(cx).tool_shadow);
        let (tags, shown) = (self.tags.clone(), names.to_vec());
        Some(
            div()
                .id("tags")
                .test_support()
                .role(Role::Button)
                .aria_label(format!("Tags: {}", names.join(", ")))
                .absolute()
                .left(scaled(area.x))
                .top(scaled(area.y))
                .w(scaled(area.w))
                .h(scaled(area.h))
                .flex()
                .items_center()
                .justify_center()
                .gap(scaled(4.0))
                .rounded_full()
                .bg(cx.theme().background)
                .shadow(vec![shadow.blur_radius(scaled(3.0))])
                .text_color(muted)
                .text_size(scaled(12.0))
                .line_height(scaled(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .tooltip_show_delay(NAMES_DELAY)
                .tooltip(move |_, cx| {
                    let (names, tags) = (shown.clone(), tags.clone());
                    cx.new(|_| TagNames { names, tags }).into()
                })
                .child(
                    Icon::default()
                        .path("icons/tag.svg")
                        .size(scaled(14.0))
                        .text_color(muted),
                )
                .child(names.len().to_string()),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::prelude::v1::test;

    use super::*;

    fn placed(name: &str, entry: &str, text: &str) -> Placed {
        let dir = tempfile::tempdir().unwrap();
        let layout = format!(r#"{{ "cards": [{{ "name": "{name}", "x": 5, "y": 5{entry} }}] }}"#);
        fs::write(dir.path().join("board.json"), layout).unwrap();
        let file = dir.path().join(name);
        if Path::new(name).extension().is_some() {
            fs::write(file, text).unwrap();
        } else {
            fs::create_dir(file).unwrap();
        }
        let mut card = Placed::new(board::read(dir.path()).unwrap().remove(0));
        card.drawn_height = 60.0;
        card
    }

    #[test]
    fn a_badge_sits_where_it_does_not_cover_the_text() {
        let area = |name: &str, entry: &str| placed(name, entry, "text").tag_badge();
        assert_eq!(area("a.md", ""), None);
        assert_eq!(area("a.md", r#", "tags": []"#), None);
        let corner = |entry: &str| {
            let entry = format!(r#", "tags": ["x", "y"]{entry}"#);
            let area = placed("a.md", &entry, "text").tag_badge().unwrap();
            (area.x, area.y, area.w, area.h)
        };
        assert_eq!(corner(""), (-10.0, 46.0, 37.8, 24.0));
        assert_eq!(corner(r#", "style": "heading""#), (-10.0, 52.0, 37.8, 24.0));
        let board = area("Menu", r#", "tags": ["x"]"#).unwrap();
        assert_eq!((board.x, board.y), (26.0, 58.0));

        let mut heading = placed("a.md", r#", "style": "heading", "tags": ["x"]"#, "Hi");
        heading.set_slot(Some(super::super::Slot {
            width: 300.0,
            is_hidden: false,
        }));
        let area = heading.tag_badge().unwrap();
        assert_eq!((area.x + area.w, area.y), (310.0, 34.0));
    }
}
