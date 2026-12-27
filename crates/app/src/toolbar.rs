use std::time::Duration;

use board::Edit;
use gpui_kit::base::motion::{Easing, Transition, transition};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{LOGO, Palette, palette};

pub const WIDTH: Pixels = px(73.);
const LIFT: f32 = 5.0;
const LIFT_TIME: Duration = Duration::from_millis(100);
const SLIDE_TIME: Duration = Duration::from_millis(350);
const SLIDE_EASING: Easing = Easing::CubicBezier {
    x1: 0.2,
    y1: 0.65,
    x2: 0.3,
    y2: 1.0,
};
const BACK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="#000" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 8h-9M6 5.5 3.5 8 6 10.5"/></svg>"##;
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageTool {
    RotateLeft,
    FlipHorizontal,
    FlipVertical,
    Reset,
}

impl ImageTool {
    const ALL: [ImageTool; 4] = [
        ImageTool::RotateLeft,
        ImageTool::FlipHorizontal,
        ImageTool::FlipVertical,
        ImageTool::Reset,
    ];

    fn label(self) -> &'static str {
        match self {
            ImageTool::RotateLeft => "Rotate left",
            ImageTool::FlipHorizontal => "Flip horizontal",
            ImageTool::FlipVertical => "Flip vertical",
            ImageTool::Reset => "Reset",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            ImageTool::Reset => "Go back to the original image",
            _ => self.label(),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            ImageTool::RotateLeft => "icons/rotate-ccw-square.svg",
            ImageTool::FlipHorizontal => "icons/square-centerline-dashed-horizontal.svg",
            ImageTool::FlipVertical => "icons/square-centerline-dashed-vertical.svg",
            ImageTool::Reset => "icons/rotate-ccw.svg",
        }
    }

    pub fn apply(self, edit: Edit) -> Edit {
        match self {
            ImageTool::RotateLeft => edit.rotated_left(),
            ImageTool::FlipHorizontal => edit.flipped_across(),
            ImageTool::FlipVertical => edit.flipped_down(),
            ImageTool::Reset => Edit::default(),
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
    Image(ImageTool),
    Back,
    Trash,
}

pub fn draw(
    image: Option<Edit>,
    hovered: Option<Kind>,
    on_event: impl Fn(ToolEvent, &mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let colors = palette(cx);
    let slide = Transition::new(SLIDE_TIME).easing(SLIDE_EASING);
    let target = if image.is_some() { 1.0 } else { 0.0 };
    let slide = transition("slide", target, slide, window, cx);
    let create = (slide < 1.0)
        .then(|| create_tools(hovered, &colors, on_event.clone(), window, cx).left(-WIDTH * slide));
    let image = (slide > 0.0).then(|| {
        image_tools(image.unwrap_or_default(), &colors, on_event.clone())
            .left(WIDTH * (1.0 - slide))
    });
    div()
        .flex_none()
        .w(WIDTH)
        .h_full()
        .flex()
        .flex_col()
        .pb(px(20.))
        .border_r_1()
        .border_color(colors.tool_rule)
        .bg(colors.canvas)
        .child(
            div()
                .relative()
                .flex_1()
                .when(slide > 0.0 && slide < 1.0, |tools| tools.overflow_hidden())
                .children(create)
                .children(image),
        )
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

fn create_tools(
    hovered: Option<Kind>,
    colors: &Palette,
    on_event: impl Fn(ToolEvent, &mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let tools: Vec<_> = Kind::ALL
        .into_iter()
        .map(|kind| {
            let target = if hovered == Some(kind) { 1.0 } else { 0.0 };
            let id = SharedString::from(format!("lift-{}", kind.label()));
            let lift = transition(id, target, Transition::new(LIFT_TIME), window, cx);
            draw_tool(kind, lift, colors, on_event.clone())
        })
        .collect();
    div()
        .absolute()
        .top_0()
        .w_full()
        .pt(px(10.))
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
            button("Add image", colors)
                .test_support()
                .tooltip(|window, cx| {
                    let text = "Add image (you can also drag it from your computer)";
                    Tooltip::new(text).build(window, cx)
                })
                .on_click(move |_, window, cx| on_event(ToolEvent::AddImages, window, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(picture_icon(colors))
                        .child(name("Add image", colors)),
                ),
        )
}

fn image_tools(
    edit: Edit,
    colors: &Palette,
    on_event: impl Fn(ToolEvent, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let is_offered = |tool: &ImageTool| *tool != ImageTool::Reset || edit != Edit::default();
    let tools = ImageTool::ALL.into_iter().filter(is_offered).map(|tool| {
        let on_event = on_event.clone();
        button(tool.label(), colors)
            .test_support()
            .tooltip(move |window, cx| Tooltip::new(tool.hint()).build(window, cx))
            .on_click(move |_, window, cx| on_event(ToolEvent::Image(tool), window, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(tile(tool.icon(), colors))
                    .child(name(tool.label(), colors)),
            )
    });
    let (focus, text) = (colors.focus, colors.text);
    let back = on_event.clone();
    div()
        .absolute()
        .top_0()
        .w_full()
        .child(
            div()
                .id("Back")
                .test_support()
                .role(Role::Button)
                .aria_label("Back")
                .tab_index(0)
                .group("back")
                .flex()
                .items_center()
                .justify_center()
                .h(px(25.))
                .mb(px(10.))
                .border_b_1()
                .border_color(colors.tool_rule)
                .focus_visible(move |button| button.border_color(focus))
                .cursor_pointer()
                .tooltip(|window, cx| Tooltip::new("Back").build(window, cx))
                .on_click(move |_, window, cx| back(ToolEvent::Back, window, cx))
                .child(
                    svg()
                        .data(BACK)
                        .size(px(16.))
                        .text_color(colors.muted)
                        .group_hover("back", move |icon| icon.text_color(text)),
                ),
        )
        .children(tools)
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

fn tile(icon: &'static str, colors: &Palette) -> impl IntoElement + use<> {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(32.))
        .rounded(px(4.))
        .bg(colors.tool_tile)
        .child(svg().path(icon).size(px(20.)).text_color(colors.text))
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

#[cfg(test)]
mod tests {
    use gpui_kit::AssetSource;

    use super::ImageTool;
    use crate::icons::Assets;

    #[test]
    fn every_image_tool_has_its_icon() {
        for tool in ImageTool::ALL {
            let icon = Assets.load(tool.icon()).ok().flatten();
            assert!(icon.is_some(), "{tool:?}");
        }
    }
}
