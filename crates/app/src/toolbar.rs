use std::time::Duration;

use gpui_kit::base::motion::{Transition, transition};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{LOGO, Palette, palette};

pub const WIDTH: Pixels = px(73.);
const LIFT: f32 = 5.0;
const LIFT_TIME: Duration = Duration::from_millis(100);
const NOTE_LINES: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 24" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"><path d="M5.75 5.75h20.5M5.75 10.75h20.5M5.75 15.75h18.1"/></svg>"##;

const PICTURE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="7.75" y="7.75" width="16.5" height="16.5" rx="2.5"/><circle cx="13" cy="13" r="1.75"/><path d="m24.25 18-3.7-3.6a1.2 1.2 0 0 0-1.7 0L9.5 23.5"/></svg>"##;

const CAN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path d="M3.5 4h25l-2.2 24.2a2 2 0 0 1-2 1.8H7.7a2 2 0 0 1-2-1.8z"/></svg>"##;
const CAN_SHADE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path d="M3.4 6h25.2l-.2 2L4 10.4z"/></svg>"##;
const CAN_LID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect x="2" y="3" width="28" height="4" rx="1"/></svg>"##;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Note,
    Board,
}

impl Kind {
    const ALL: [Kind; 2] = [Kind::Note, Kind::Board];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Note => "Note",
            Kind::Board => "Board",
        }
    }
}

pub struct Tool {
    pub kind: Kind,
    pub pressed_at: Point<Pixels>,
    pub cursor: Point<Pixels>,
    pub is_dragged: bool,
}

pub enum ToolEvent {
    Hover(Kind, bool),
    Press(Kind, Point<Pixels>),
    Create(Kind),
    AddImages,
    Trash,
}

pub fn draw(
    hovered: Option<Kind>,
    on_event: impl Fn(ToolEvent, &mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let colors = palette(cx);
    let tools: Vec<_> = Kind::ALL
        .into_iter()
        .map(|kind| {
            let target = if hovered == Some(kind) { 1.0 } else { 0.0 };
            let id = SharedString::from(format!("lift-{}", kind.label()));
            let lift = transition(id, target, Transition::new(LIFT_TIME), window, cx);
            draw_tool(kind, lift, &colors, on_event.clone())
        })
        .collect();
    let add_images = on_event.clone();
    div()
        .flex_none()
        .w(WIDTH)
        .h_full()
        .flex()
        .flex_col()
        .pt(px(10.))
        .pb(px(20.))
        .border_r_1()
        .border_color(colors.tool_rule)
        .bg(colors.canvas)
        .children(tools)
        .child(
            div()
                .mx(px(20.))
                .mt(px(11.))
                .mb(px(10.))
                .border_t_1()
                .border_color(colors.tool_rule),
        )
        .child(
            button("Add image", &colors)
                .test_support()
                .tooltip(|window, cx| {
                    let text = "Add image (you can also drag it from your computer)";
                    Tooltip::new(text).build(window, cx)
                })
                .on_click(move |_, window, cx| add_images(ToolEvent::AddImages, window, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(picture_icon(&colors))
                        .child(name("Add image", &colors)),
                ),
        )
        .child(div().flex_1())
        .child(
            button("Trash", &colors)
                .test_support()
                .on_click(move |_, window, cx| on_event(ToolEvent::Trash, window, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(trash_icon(&colors))
                        .child(name("Trash", &colors)),
                ),
        )
}

fn draw_tool(
    kind: Kind,
    lift: f32,
    colors: &Palette,
    on_event: impl Fn(ToolEvent, &mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let (hover, press, create) = (on_event.clone(), on_event.clone(), on_event);
    let icon = match kind {
        Kind::Note => note_icon(lift, colors).into_any_element(),
        Kind::Board => board_icon(lift, colors).into_any_element(),
    };
    let label = kind.label();
    button(label, colors)
        .test_support()
        .tooltip(move |window, cx| {
            Tooltip::new(format!("Click or drag to add: {label}")).build(window, cx)
        })
        .on_hover(move |is_over, window, cx| hover(ToolEvent::Hover(kind, *is_over), window, cx))
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            press(ToolEvent::Press(kind, event.position), window, cx);
        })
        .on_click(move |event, window, cx| {
            if event.is_keyboard() {
                create(ToolEvent::Create(kind), window, cx);
            }
        })
        .child(
            div()
                .relative()
                .left(px(LIFT * lift))
                .flex()
                .flex_col()
                .items_center()
                .child(icon)
                .child(name(label, colors)),
        )
        .into_any_element()
}

fn button(label: &'static str, colors: &Palette) -> Stateful<Div> {
    let focus = colors.focus;
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .w_full()
        .pt(px(9.))
        .pb(px(8.))
        .rounded(px(4.))
        .border_1()
        .border_color(transparent_black())
        .focus_visible(move |button| button.border_color(focus))
        .cursor_pointer()
}

fn name(label: &'static str, colors: &Palette) -> impl IntoElement + use<> {
    div()
        .mt(px(6.))
        .text_size(px(10.))
        .line_height(px(10.))
        .text_color(colors.tool_name)
        .child(label)
}

fn shadows(lift: f32, colors: &Palette) -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(1.), colors.tool_shadow).blur_radius(px(2.)),
        BoxShadow::new(px(-3.), px(2.), colors.tool_lift.opacity(lift)).blur_radius(px(8.)),
    ]
}

fn note_icon(lift: f32, colors: &Palette) -> impl IntoElement + use<> {
    div()
        .my(px(2.))
        .w(px(32.))
        .h(px(24.))
        .rounded(px(2.))
        .bg(colors.tool_paper)
        .shadow(shadows(lift, colors))
        .child(
            svg()
                .data(NOTE_LINES)
                .size_full()
                .text_color(colors.tool_mark),
        )
}

fn board_icon(lift: f32, colors: &Palette) -> impl IntoElement + use<> {
    let square = |x: f32, y: f32, radius: f32, opacity: f32| {
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .size(px(7.))
            .rounded(px(radius))
            .bg(white().opacity(opacity))
    };
    div()
        .relative()
        .size(px(32.))
        .rounded(px(8.))
        .bg(rgb(LOGO))
        .shadow(shadows(lift, colors))
        .child(square(8., 8., 2., 1.))
        .child(square(17., 8., 3.5, 0.25))
        .child(square(8., 17., 2., 0.75))
        .child(square(17., 17., 2., 0.5))
}

fn picture_icon(colors: &Palette) -> impl IntoElement + use<> {
    div()
        .size(px(32.))
        .rounded(px(4.))
        .bg(colors.tool_tile)
        .child(svg().data(PICTURE).size_full().text_color(colors.text))
}

fn trash_icon(colors: &Palette) -> impl IntoElement + use<> {
    let layer = |data, color| {
        svg()
            .data(data)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .text_color(color)
    };
    div()
        .relative()
        .size(px(32.))
        .child(layer(CAN, colors.can))
        .child(layer(CAN_SHADE, colors.can_shade))
        .child(layer(CAN_LID, colors.can))
}
