use board::{End, Line, Weight};
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::{BOARD_TILE, Canvas, Placed};
use crate::geometry::{Area, Spot};
use crate::lines::{Curve, Path, Shape, Stroke};
use crate::theme::{Paper, palette};

const BOARD_PADDING: f64 = 4.0;
const BOARD_GAP: f64 = 13.0;
const DASH: f64 = 5.0;
const LABEL_WIDTH: f64 = 150.0;
const LABEL_SIZE: f64 = 12.0;
const LABEL_LINE_HEIGHT: f64 = 15.6;
const LABEL_PADDING: (f64, f64) = (5.0, 2.0);
const LABEL_RADIUS: f64 = 4.0;

struct Drawn {
    line: Line,
    path: Path,
}

struct Pen {
    origin: Point<Pixels>,
    view: super::View,
}

impl Pen {
    fn at(&self, spot: Spot) -> Point<Pixels> {
        let spot = self.view.to_screen(spot);
        self.origin + point(px(spot.x as f32), px(spot.y as f32))
    }

    fn scaled(&self, length: f64) -> Pixels {
        px((length * self.view.zoom) as f32)
    }

    fn draw(&self, Drawn { line, path }: &Drawn, color: Hsla, window: &mut Window) {
        let (width, head) = sizes(line.weight);
        let stroke = Stroke::new(&path.shown, line.arrow, head);
        if let Some(body) = stroke.body {
            let dash = self.scaled(DASH);
            let mut pen = PathBuilder::stroke(self.scaled(width));
            if line.is_dashed {
                pen = pen.dash_array(&[dash, dash]);
            }
            self.trace(pen, &body, color, window);
        }
        for head in stroke.heads {
            let mut pen = PathBuilder::fill();
            pen.add_polygon(&head.map(|spot| self.at(spot)), true);
            if let Ok(shape) = pen.build() {
                window.paint_path(shape, color);
            }
        }
    }

    fn trace(&self, mut pen: PathBuilder, curve: &Curve, color: Hsla, window: &mut Window) {
        pen.move_to(self.at(curve.start));
        pen.curve_to(self.at(curve.end), self.at(curve.control));
        if let Ok(shape) = pen.build() {
            window.paint_path(shape, color);
        }
    }
}

fn sizes(weight: Weight) -> (f64, f64) {
    match weight {
        Weight::Thin => (1.0, 8.0),
        Weight::Medium => (2.0, 10.0),
        Weight::Thick => (4.0, 13.0),
    }
}

fn color_of(line: &Line, cx: &App) -> Hsla {
    line.color
        .map_or(palette(cx).line, |color| rgb(color).into())
}

fn shown_label(line: &Line) -> Option<&String> {
    line.label.as_ref().filter(|_| !line.hides_label)
}

impl Placed {
    fn shape(&self) -> Shape {
        let area = self.drawn_or_guessed_area();
        let Area { x, y, w, h } = area;
        if self.look.is_none() {
            let center = Spot {
                x: x + w / 2.0,
                y: y + h / 2.0,
            };
            return Shape {
                center,
                wall: Some(area),
            };
        }
        let (left, top) = (x + (w - BOARD_TILE) / 2.0, y + BOARD_PADDING);
        Shape {
            center: Spot {
                x: left + BOARD_TILE / 2.0,
                y: top + BOARD_TILE / 2.0,
            },
            wall: Some(Area {
                x: left - BOARD_GAP,
                y: top - BOARD_GAP,
                w: BOARD_TILE + 2.0 * BOARD_GAP,
                h: h - 2.0 * BOARD_PADDING + 2.0 * BOARD_GAP,
            }),
        }
    }
}

impl Canvas {
    fn shape_of(&self, end: &End) -> Option<Shape> {
        let card = |name: &str| Some(&self.cards[self.index_of(name)?]);
        Some(match end {
            End::Card(name) => card(name)?.shape(),
            End::Pin { card: name, x, y } => {
                let area = card(name)?.drawn_or_guessed_area();
                Shape::point(Spot {
                    x: area.x + area.w * x,
                    y: area.y + area.h * y,
                })
            }
            End::Loose { x, y } => Shape::point(Spot { x: *x, y: *y }),
        })
    }

    fn path_of(&self, line: &Line) -> Option<Path> {
        let (from, to) = (self.shape_of(&line.from)?, self.shape_of(&line.to)?);
        Some(Path::new(&from, &to, line.bend))
    }

    pub(super) fn line_areas(&self) -> impl Iterator<Item = Area> {
        let paths = self.lines.iter().filter_map(|line| self.path_of(line));
        let curves = paths.map(|path| path.shown.area());
        curves.chain(self.label_areas.values().copied())
    }

    fn drawn_lines(&self) -> Vec<Drawn> {
        let drawn = |line: &Line| {
            let path = self.path_of(line)?;
            self.is_near(&path.shown.area()).then(|| Drawn {
                line: line.clone(),
                path,
            })
        };
        self.lines.iter().filter_map(drawn).collect()
    }

    pub(super) fn render_lines(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        canvas(
            move |bounds, window, cx| {
                let (pen, over, drawn) = this.update(cx, |this, cx| {
                    let lines = &this.lines;
                    this.label_areas.retain(|id, _| {
                        let mut lines = lines.iter();
                        lines.any(|line| line.id == *id && shown_label(line).is_some())
                    });
                    let drawn = this.drawn_lines();
                    let pen = Pen {
                        origin: bounds.origin,
                        view: this.view,
                    };
                    (pen, this.render_over(&drawn, cx), drawn)
                });
                (pen, drawn, over.prepaint_in(bounds, window, cx))
            },
            |_, (pen, drawn, mut over), window, cx| {
                for drawn in &drawn {
                    pen.draw(drawn, color_of(&drawn.line, cx), window);
                }
                over.paint(window, cx);
            },
        )
        .absolute()
        .size_full()
    }

    fn render_over(&self, drawn: &[Drawn], cx: &Context<Self>) -> AnyElement {
        let labels = drawn
            .iter()
            .filter_map(|drawn| self.render_label(drawn, cx));
        div()
            .relative()
            .size_full()
            .children(labels)
            .into_any_element()
    }

    fn render_label(&self, drawn: &Drawn, cx: &Context<Self>) -> Option<Div> {
        let Drawn { line, path } = drawn;
        let label = shown_label(line)?;
        let zoom = self.view.zoom;
        let scaled = |length: f64| px((length * zoom) as f32);
        let paper = line.color.map(Paper::new);
        let colors = palette(cx);
        let (side, top) = LABEL_PADDING;
        let shown = div()
            .flex_none()
            .max_w(scaled(LABEL_WIDTH))
            .px(scaled(side))
            .py(scaled(top))
            .rounded(scaled(LABEL_RADIUS))
            .text_size(scaled(LABEL_SIZE))
            .line_height(scaled(LABEL_LINE_HEIGHT))
            .font_weight(FontWeight::SEMIBOLD)
            .text_center()
            .bg(paper.map_or(colors.line, |paper| paper.color))
            .text_color(paper.map_or(colors.line_ink, |paper| paper.ink))
            .child(label.clone());
        Some(self.centered(path.middle, self.measured_label(line, shown, cx)))
    }

    fn measured_label(&self, line: &Line, label: Div, cx: &Context<Self>) -> Div {
        let (this, id) = (cx.weak_entity(), line.id.clone());
        let measure = canvas(
            move |bounds, _, cx| {
                let _ = this.update(cx, |this, _| {
                    let corner = this.view.to_canvas(this.on_canvas(bounds.origin));
                    let area = Area {
                        x: corner.x,
                        y: corner.y,
                        w: f64::from(bounds.size.width) / this.view.zoom,
                        h: f64::from(bounds.size.height) / this.view.zoom,
                    };
                    this.label_areas.insert(id.clone(), area);
                });
            },
            |_, _, _, _| {},
        );
        label.relative().child(measure.absolute().inset_0())
    }

    fn centered(&self, spot: Spot, child: impl IntoElement) -> Div {
        let at = self.view.to_screen(spot);
        div()
            .absolute()
            .left(px(at.x as f32))
            .top(px(at.y as f32))
            .size_0()
            .flex()
            .items_center()
            .justify_center()
            .child(child)
    }
}

trait PrepaintIn {
    fn prepaint_in(self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Self;
}

impl PrepaintIn for AnyElement {
    fn prepaint_in(mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Self {
        self.layout_as_root(bounds.size.into(), window, cx);
        self.prepaint_at(bounds.origin, window, cx);
        self
    }
}
