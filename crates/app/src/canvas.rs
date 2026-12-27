use board::{Card, Content};
use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::geometry::{Area, Spot, View, free_spot};

const CARD_WIDTH: f64 = 300.0;
const PADDING: f64 = 12.0;
const TEXT_SIZE: f64 = 14.0;
const LINE_HEIGHT: f64 = 20.0;
const LETTER_WIDTH: f64 = 7.0;
const WHEEL_LINE: Pixels = px(20.);
const ZOOM_SPEED: f64 = 0.003;

struct Placed {
    text: SharedString,
    is_note: bool,
    spot: Spot,
    width: f64,
    height: Option<f64>,
}

impl Placed {
    fn new(card: Card) -> Self {
        let (text, is_note) = match card.content {
            Content::Note(text) => (text.trim_end().replace("\r\n", "\n"), true),
            Content::Other => (card.name, false),
        };
        let (x, y) = card.position.unwrap_or_default();
        Self {
            text: text.into(),
            is_note,
            spot: Spot { x, y },
            width: card.width.unwrap_or(CARD_WIDTH),
            height: card.height,
        }
    }

    fn guessed_area(&self) -> Area {
        let letters = ((self.width - 2.0 * PADDING) / LETTER_WIDTH).max(1.0);
        let lines: f64 = self
            .text
            .lines()
            .map(|line| (line.chars().count() as f64 / letters).ceil().max(1.0))
            .sum();
        Area {
            x: self.spot.x,
            y: self.spot.y,
            w: self.width,
            h: self
                .height
                .unwrap_or(lines.max(1.0) * LINE_HEIGHT + 2.0 * PADDING),
        }
    }
}

pub struct Canvas {
    cards: Vec<Placed>,
    view: View,
    origin: Point<Pixels>,
}

impl Canvas {
    pub fn new(cards: Vec<Card>, window: &Window) -> Self {
        let has_spot: Vec<_> = cards.iter().map(|card| card.position.is_some()).collect();
        let mut cards: Vec<_> = cards.into_iter().map(Placed::new).collect();
        let (mut taken, mut loose) = (Vec::new(), Vec::new());
        for (card, has_spot) in cards.iter_mut().zip(has_spot) {
            if has_spot {
                taken.push(card.guessed_area());
            } else {
                loose.push(card);
            }
        }
        let view = View::around(taken.iter().map(|area| Spot {
            x: area.x,
            y: area.y,
        }));
        let size = window.viewport_size();
        let visible = Area {
            x: view.corner.x,
            y: view.corner.y,
            w: size.width.into(),
            h: size.height.into(),
        };
        for card in loose {
            let area = card.guessed_area();
            card.spot = free_spot(&taken, visible, area.w, area.h);
            taken.push(card.guessed_area());
        }
        Self {
            cards,
            view,
            origin: Point::default(),
        }
    }

    fn on_canvas(&self, position: Point<Pixels>) -> Spot {
        Spot {
            x: (position.x - self.origin.x).into(),
            y: (position.y - self.origin.y).into(),
        }
    }

    fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(WHEEL_LINE);
        let (dx, dy) = (f64::from(delta.x), f64::from(delta.y));
        if event.modifiers.control {
            let cursor = self.on_canvas(event.position);
            self.view.zoom_at(cursor, (dy * ZOOM_SPEED).exp());
        } else {
            self.view.pan(dx, dy);
        }
        cx.notify();
    }

    fn render_card(&self, index: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let card = &self.cards[index];
        let zoom = self.view.zoom;
        let scaled = |length: f64| px((length * zoom) as f32);
        let at = self.view.to_screen(card.spot);
        div()
            .id(index)
            .absolute()
            .left(px(at.x as f32))
            .top(px(at.y as f32))
            .w(scaled(card.width))
            .map(|card_box| match card.height {
                Some(height) if card.is_note => card_box.h(scaled(height)).overflow_hidden(),
                Some(height) => card_box.min_h(scaled(height)),
                None => card_box,
            })
            .p(scaled(PADDING))
            .text_size(scaled(TEXT_SIZE))
            .line_height(scaled(LINE_HEIGHT))
            .rounded(scaled(4.0))
            .border_1()
            .border_color(cx.theme().border)
            .bg(if card.is_note {
                cx.theme().background
            } else {
                cx.theme().secondary
            })
            .child(card.text.clone())
    }
}

impl Render for Canvas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        div()
            .id("canvas")
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(cx.theme().muted)
            .text_color(cx.theme().foreground)
            .on_scroll(cx.listener(Self::scroll))
            .child(
                canvas(
                    move |bounds, _, cx| this.update(cx, |this, _| this.origin = bounds.origin),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children((0..self.cards.len()).map(|index| self.render_card(index, cx)))
    }
}
