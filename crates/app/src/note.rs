use gpui_kit::component::{ActiveTheme, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::format::{Line, Look, Marker};
use crate::theme::Paper;

pub const TEXT_SIZE: f64 = 14.0;
pub const LINE_HEIGHT: f64 = 20.0;
pub const HEADING_SIZE: (f64, f64) = (28.0, 36.0);
const INDENT: f64 = 20.0;
const CHECKBOX: f64 = 13.0;

#[derive(Clone, Copy, Default)]
pub struct Print {
    pub paper: Option<Paper>,
    pub is_heading: bool,
}

impl Print {
    pub fn size(self) -> (f64, f64) {
        if self.is_heading {
            HEADING_SIZE
        } else {
            (TEXT_SIZE, LINE_HEIGHT)
        }
    }
}

pub fn style(look: Look, print: Print, cx: &App) -> HighlightStyle {
    let theme = cx.theme();
    HighlightStyle {
        color: if print.paper.is_some() {
            None
        } else if look.symbol {
            Some(theme.background.blend(theme.muted_foreground.opacity(0.6)))
        } else {
            look.link.then_some(theme.link)
        },
        font_weight: (look.bold && !print.is_heading).then_some(FontWeight::BOLD),
        font_style: look.italic.then_some(FontStyle::Italic),
        underline: look.link.then(|| UnderlineStyle {
            thickness: px(1.),
            ..Default::default()
        }),
        strikethrough: look.strike.then(|| StrikethroughStyle {
            thickness: px(1.),
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub fn draw_line(line: &Line, print: Print, zoom: f64, cx: &App) -> impl IntoElement + use<> {
    let scaled = |length: f64| px((length * zoom) as f32);
    let (text_size, line_height) = match line.heading {
        _ if print.is_heading => print.size(),
        1 => (20.0, 28.0),
        2 => (16.0, 24.0),
        _ => print.size(),
    };
    let looks: Vec<_> = line
        .runs
        .iter()
        .map(|(range, look)| (range.clone(), style(*look, print, cx)))
        .collect();
    let marker = line.marker.map(|marker| match marker {
        Marker::Bullet => div().child("\u{2022}"),
        Marker::Number(number) => div().child(format!("{number}.")),
        Marker::Task(done) => div()
            .h(scaled(line_height))
            .flex()
            .items_center()
            .child(draw_checkbox(done, print.paper, zoom, cx)),
    });
    div()
        .flex()
        .text_size(scaled(text_size))
        .line_height(scaled(line_height))
        .min_h(scaled(line_height))
        .when(line.depth > 0, |row| {
            row.pl(scaled((line.depth - 1) as f64 * INDENT))
                .child(div().flex_none().min_w(scaled(INDENT)).children(marker))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(StyledText::new(line.text.clone()).with_highlights(looks)),
        )
}

fn draw_checkbox(
    done: bool,
    paper: Option<Paper>,
    zoom: f64,
    cx: &App,
) -> impl IntoElement + use<> {
    let scaled = |length: f64| px((length * zoom) as f32);
    let theme = cx.theme();
    let (edge, fill, check) = match paper {
        Some(Paper { color, ink }) => (ink, ink, color),
        None => (
            theme.muted_foreground,
            theme.primary,
            theme.primary_foreground,
        ),
    };
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(scaled(CHECKBOX))
        .rounded(scaled(3.0))
        .border_1()
        .border_color(edge)
        .when(done, |checkbox| {
            checkbox.bg(fill).child(
                Icon::new(IconName::Check)
                    .size(scaled(CHECKBOX - 3.0))
                    .text_color(check),
            )
        })
}
