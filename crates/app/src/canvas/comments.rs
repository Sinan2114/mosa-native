use board::Column;
use board::search::Place;
use gpui_kit::base::input::Escape;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::tags::{OUT, SIZE};
use super::{BOARD_WIDTH, Canvas, Placed};
use crate::geometry::{Area, Spot};
use crate::history::Changes;
use crate::theme::palette;

const OVER_HEADING: f64 = 20.0;
const TEXT_WIDTH: Pixels = px(280.);
const TEXT_HEIGHT: Pixels = px(240.);
pub const FIELD_HEIGHT: Pixels = px(166.);

pub(super) struct Commenting {
    pub(super) place: Place,
    field: Entity<TextareaState>,
    before: String,
    is_at_bubble: bool,
    _events: Subscription,
}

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
    fn comment_of(&self, place: &Place) -> Option<&String> {
        match place {
            Place::Card(name) => self.cards[self.index_of(name)?].place.comment.as_ref(),
            Place::Column(id) => self.column(id)?.comment.as_ref(),
            Place::Line(_) => None,
        }
    }

    fn only_chosen(&self) -> Option<Place> {
        let cards = self.selected_cards();
        let cards = cards.map(|card| Place::Card(card.name.clone()));
        let columns = self.chosen_columns();
        let mut chosen = cards.chain(columns.map(|column| Place::Column(column.id.clone())));
        chosen.next().filter(|_| chosen.next().is_none())
    }

    pub(super) fn takes_comment(&self) -> bool {
        self.only_chosen().is_some()
    }

    pub fn write_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.only_chosen() {
            self.start_commenting(place, false, window, cx);
        }
    }

    fn press_bubble(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self.commenting.as_ref().is_some_and(|it| it.place == place);
        self.finish_editing(window, cx);
        if is_open {
            return;
        }
        self.clear_selection();
        match &place {
            Place::Card(name) => self.selected.insert(name.clone()),
            Place::Column(id) => self.selected_columns.insert(id.clone()),
            Place::Line(_) => return,
        };
        self.start_commenting(place, true, window, cx);
    }

    fn start_commenting(
        &mut self,
        place: Place,
        is_at_bubble: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish_editing(window, cx);
        let before = self.comment_of(&place).cloned().unwrap_or_default();
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx);
            field.set_value(before.clone(), window, cx);
            field.focus(window, cx);
            field.set_selected_range(before.len()..before.len(), cx);
            field
        });
        let events = cx.subscribe_in(&field, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { secondary, .. } if *secondary) {
                this.stop_commenting(window, cx);
            }
        });
        self.commenting = Some(Commenting {
            place,
            field,
            before,
            is_at_bubble,
            _events: events,
        });
        cx.notify();
    }

    pub fn stop_commenting(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(commenting) = self.commenting.take() else {
            return false;
        };
        let typed = commenting.field.read(cx).value().replace("\r\n", "\n");
        let typed = typed.trim();
        if typed != commenting.before {
            let comment = (!typed.is_empty()).then(|| typed.to_string());
            let changes: Changes = match commenting.place {
                Place::Card(name) => {
                    let change = |place: &mut board::Place| place.comment = comment.clone();
                    self.changed_cards(vec![name], change).into()
                }
                Place::Column(id) => {
                    let change = |column: &mut Column| column.comment = comment.clone();
                    self.changed_columns(&[id].into(), change).into()
                }
                Place::Line(_) => Changes::default(),
            };
            self.put_back(changes, None, window, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
        true
    }

    pub(super) fn forget_lost_comment(&mut self) {
        let is_shown = |place: &Place| match place {
            Place::Card(name) => self.index_of(name).is_some(),
            Place::Column(id) => self.column(id).is_some(),
            Place::Line(_) => false,
        };
        if self
            .commenting
            .as_ref()
            .is_some_and(|it| !is_shown(&it.place))
        {
            self.commenting = None;
        }
    }

    pub fn commented_bubble(&self) -> Option<Bounds<Pixels>> {
        let commenting = self.commenting.as_ref().filter(|it| it.is_at_bubble)?;
        let (corner, area) = match &commenting.place {
            Place::Card(name) => {
                let card = &self.cards[self.index_of(name)?];
                (card.spot, card.bubble_area())
            }
            Place::Column(id) => {
                let Area { x, y, .. } = self.column_area(self.column(id)?);
                (Spot { x, y }, bubble(-OUT, -OUT))
            }
            Place::Line(_) => return None,
        };
        Some(self.badge_bounds(corner, area))
    }

    pub fn is_commenting_from_the_bar(&self) -> bool {
        self.commenting.as_ref().is_some_and(|it| !it.is_at_bubble)
    }

    pub fn render_comment_field(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let field = &self.commenting.as_ref()?.field;
        let small = || div().text_size(px(12.)).line_height(px(16.));
        let field = Textarea::new(field)
            .aria_label("Comment")
            .h(px(94.))
            .text_size(px(14.))
            .line_height(px(20.));
        Some(
            div()
                .id("comment-field")
                .test_support()
                .role(Role::Group)
                .aria_label("Comment")
                .on_action(cx.listener(|this, _: &Escape, window, cx| {
                    this.commenting = None;
                    this.focus(window, cx);
                    cx.notify();
                }))
                .w(px(264.))
                .h(FIELD_HEIGHT)
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    small()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child("Comment"),
                )
                .child(field)
                .child(
                    small()
                        .text_color(palette(cx).subtle)
                        .child("Ctrl+Enter to save"),
                ),
        )
    }

    pub(super) fn render_bubble(
        &self,
        place: Place,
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
        let is_open = self.commenting.as_ref().is_some_and(|it| it.place == place);
        let bubble = bubble.test_support().child(icon);
        let bubble = bubble.on_click(cx.listener(move |this, _, window, cx| {
            this.press_bubble(place.clone(), window, cx);
        }));
        if is_open {
            return Some(bubble);
        }
        Some(bubble.hoverable_tooltip(move |_, cx| cx.new(|_| CommentText(text.clone())).into()))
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
