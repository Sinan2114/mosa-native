use gpui_kit::accesskit::Toggled;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{ActiveTheme, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Choice, palette};
use crate::toolbar;

pub fn draw(cx: &App) -> impl IntoElement + use<> {
    let muted = cx.theme().muted_foreground;
    let button = Button::new("view")
        .ghost()
        .h(px(30.))
        .px_2()
        .accessibility_label("View")
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_sm()
                .text_color(muted)
                .child("View")
                .child(Icon::new(IconName::ChevronDown).size(px(14.))),
        );
    Popover::new("view-menu")
        .anchor(Anchor::TopRight)
        .offset(px(4.))
        .appearance(false)
        .trigger(button)
        .content(|_, _, cx| draw_panel(cx))
}

fn draw_panel(cx: &App) -> Div {
    let hint = if cfg!(target_os = "macos") {
        "Cmd+Shift+D switches light and dark"
    } else {
        "Ctrl+Shift+D switches light and dark"
    };
    toolbar::popover(false, cx)
        .w(px(256.))
        .p_4()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Theme"),
        )
        .child(
            div()
                .mt(px(2.))
                .text_xs()
                .text_color(palette(cx).subtle)
                .child(hint),
        )
        .child(
            div()
                .id("themes")
                .role(Role::RadioGroup)
                .aria_label("Theme")
                .mt_3()
                .flex()
                .gap_1()
                .rounded(px(8.))
                .bg(cx.theme().secondary)
                .p_1()
                .children(Choice::ALL.map(|choice| draw_choice(choice, cx))),
        )
}

fn draw_choice(choice: Choice, cx: &App) -> impl IntoElement + use<> {
    let is_on = theme::choice(cx) == choice;
    let (theme, focus) = (cx.theme(), palette(cx).focus);
    div()
        .id(choice.label())
        .test_support()
        .role(Role::RadioButton)
        .aria_label(choice.label())
        .aria_toggled(Toggled::from(is_on))
        .tab_index(0)
        .flex_1()
        .py(px(2.))
        .rounded(px(6.))
        .border_2()
        .border_color(transparent_black())
        .focus_visible(move |choice| choice.border_color(focus))
        .cursor_pointer()
        .text_center()
        .text_xs()
        .text_color(theme.muted_foreground)
        .when(is_on, |choice| {
            choice
                .bg(theme.popover)
                .text_color(theme.foreground)
                .shadow_sm()
        })
        .on_click(move |_, _, cx| theme::choose(choice, cx))
        .child(choice.label())
}
