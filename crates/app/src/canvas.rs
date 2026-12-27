use std::path::PathBuf;

use board::{Card, Content, Move};
use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::format::{Format, Line};
use crate::geometry::{Area, Spot, View, free_spot};
use crate::note::{LINE_HEIGHT, TEXT_SIZE, draw_line};
use crate::saver::Saver;

const CARD_WIDTH: f64 = 300.0;
const PADDING: f64 = 12.0;
const BORDER: Pixels = px(1.);
const LETTER_WIDTH: f64 = 7.0;
const WHEEL_LINE: Pixels = px(20.);
const ZOOM_SPEED: f64 = 0.003;

struct Placed {
    name: String,
    text: String,
    lines: Vec<Line>,
    is_note: bool,
    spot: Spot,
    width: f64,
    height: Option<f64>,
}

impl Placed {
    fn new(card: Card) -> Self {
        let (text, is_note) = match card.content {
            Content::Note(text) => {
                let text = text.trim_start_matches('\u{feff}');
                (text.replace("\r\n", "\n"), true)
            }
            Content::Other => (card.name.clone(), false),
        };
        let (x, y) = card.position.unwrap_or_default();
        let lines = if is_note {
            let shown = text.trim_end();
            Format::new(shown).lines(shown)
        } else {
            Vec::new()
        };
        Self {
            name: card.name,
            text,
            lines,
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
            .trim_end()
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

struct Drag {
    index: usize,
    started_at: Spot,
    grabbed_at: Spot,
    cursor: Point<Pixels>,
}

pub struct Canvas {
    cards: Vec<Placed>,
    view: View,
    origin: Point<Pixels>,
    drag: Option<Drag>,
    saver: Entity<Saver>,
}

impl Canvas {
    pub fn new(
        folder: PathBuf,
        cards: Vec<Card>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
        let saver = cx.new(|_| Saver::new(folder));
        cx.observe(&saver, |_, _, cx| cx.notify()).detach();
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| this.close(window, cx))
                .unwrap_or(true)
        });
        Self {
            cards,
            view,
            origin: Point::default(),
            drag: None,
            saver,
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.drop_card(window, cx);
        self.saver.update(cx, |saver, cx| saver.close(window, cx))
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
        self.follow_cursor();
        cx.notify();
    }

    fn grab(&mut self, index: usize, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let cursor = self.view.to_canvas(self.on_canvas(event.position));
        let spot = self.cards[index].spot;
        self.drag = Some(Drag {
            index,
            started_at: spot,
            grabbed_at: Spot {
                x: cursor.x - spot.x,
                y: cursor.y - spot.y,
            },
            cursor: event.position,
        });
        cx.stop_propagation();
    }

    fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(drag) = &mut self.drag
            && drag.cursor != position
        {
            drag.cursor = position;
            self.follow_cursor();
            cx.notify();
        }
    }

    fn follow_cursor(&mut self) {
        if let Some(drag) = &self.drag {
            let cursor = self.view.to_canvas(self.on_canvas(drag.cursor));
            self.cards[drag.index].spot = Spot {
                x: (cursor.x - drag.grabbed_at.x).round(),
                y: (cursor.y - drag.grabbed_at.y).round(),
            };
        }
    }

    fn drop_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let card = &self.cards[drag.index];
        if card.spot == drag.started_at {
            return;
        }
        let moved = Move {
            name: card.name.clone(),
            x: card.spot.x as i64,
            y: card.spot.y as i64,
        };
        self.saver
            .update(cx, |saver, cx| saver.save_move(moved, window, cx));
    }

    fn listen_to_mouse(this: &Entity<Self>, window: &mut Window) {
        let entity = this.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                entity.update(cx, |this, cx| {
                    if event.dragging() {
                        this.drag_to(event.position, cx);
                    } else {
                        this.drop_card(window, cx);
                    }
                });
            }
        });
        let entity = this.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                entity.update(cx, |this, cx| {
                    this.drag_to(event.position, cx);
                    this.drop_card(window, cx);
                });
            }
        });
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
            .p(scaled(PADDING) - BORDER)
            .text_size(scaled(TEXT_SIZE))
            .line_height(scaled(LINE_HEIGHT))
            .rounded(scaled(4.0))
            .border(BORDER)
            .border_color(cx.theme().border)
            .bg(if card.is_note {
                cx.theme().background
            } else {
                cx.theme().secondary
            })
            .map(|card_box| {
                if card.is_note {
                    card_box.children(card.lines.iter().map(|line| draw_line(line, zoom, cx)))
                } else {
                    card_box.child(card.text.clone())
                }
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event, _, cx| this.grab(index, event, cx)),
            )
    }
}

impl Render for Canvas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, listening) = (cx.entity(), cx.entity());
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
                    move |_, _, window, _| Self::listen_to_mouse(&listening, window),
                )
                .absolute()
                .size_full(),
            )
            .children((0..self.cards.len()).map(|index| self.render_card(index, cx)))
            .children(self.saver.read(cx).problem().map(|problem| {
                div()
                    .absolute()
                    .bottom_0()
                    .w_full()
                    .p_3()
                    .bg(cx.theme().danger)
                    .text_color(cx.theme().danger_foreground)
                    .child(format!("Your last changes are not saved. {problem}"))
            }))
    }
}

#[cfg(test)]
mod tests {
    use std::prelude::v1::test;

    use gpui_kit::test::TestWindowExt;

    use super::*;

    fn card(name: &str, x: f64, y: f64) -> Card {
        Card {
            name: name.into(),
            content: Content::Note("A note".into()),
            position: Some((x, y)),
            width: None,
            height: None,
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<Canvas>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let folder = PathBuf::from("no such folder");
        let cards = vec![card("Below.md", 0.0, 0.0), card("Above.md", 100.0, 20.0)];
        let (canvas, cx) = cx.add_window_view(|window, cx| Canvas::new(folder, cards, window, cx));
        cx.update(|window, cx| window.render_frame(cx));
        (canvas, cx)
    }

    fn spot(canvas: &Entity<Canvas>, index: usize, cx: &mut VisualTestContext) -> (f64, f64) {
        canvas.read_with(cx, |canvas, _| {
            let spot = canvas.cards[index].spot;
            (spot.x, spot.y)
        })
    }

    fn scroll(cx: &mut VisualTestContext, at: Point<Pixels>, y: f32, control: bool) {
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            modifiers: Modifiers {
                control,
                ..Default::default()
            },
            ..Default::default()
        });
    }

    #[gpui_kit::test]
    fn dragging_five_times_follows_the_cursor(cx: &mut TestAppContext) {
        let (canvas, cx) = open(cx);
        let mut from = point(px(150.), px(70.));
        for step in 1..=5 {
            let to = from + point(px(31.), px(17.));
            cx.update(|window, cx| window.drag(from, to, cx));
            let moved = f64::from(step);
            assert_eq!(
                spot(&canvas, 1, cx),
                (100.0 + 31.0 * moved, 20.0 + 17.0 * moved)
            );
            from = to;
        }
        assert_eq!(spot(&canvas, 0, cx), (0.0, 0.0));
    }

    #[gpui_kit::test]
    fn a_dropped_card_ignores_the_mouse(cx: &mut TestAppContext) {
        let (canvas, cx) = open(cx);
        cx.update(|window, cx| window.drag(point(px(150.), px(70.)), point(px(250.), px(90.)), cx));
        cx.simulate_mouse_move(point(px(400.), px(400.)), None, Modifiers::default());
        assert_eq!(spot(&canvas, 1, cx), (200.0, 40.0));
    }

    #[gpui_kit::test]
    fn dragging_keeps_up_with_zoom_and_pan(cx: &mut TestAppContext) {
        let (canvas, cx) = open(cx);
        let start = point(px(150.), px(70.));
        scroll(cx, start, 200.0, true);
        let zoom = canvas.read_with(cx, |canvas, _| canvas.view.zoom);
        assert!(zoom > 1.5);

        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        let to = start + point(px(90.), px(60.));
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        scroll(cx, to, -120.0, false);
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());

        let expected = (100.0 + 90.0 / zoom, 20.0 + (60.0 + 120.0) / zoom);
        assert_eq!(
            spot(&canvas, 1, cx),
            (expected.0.round(), expected.1.round())
        );
    }
}
