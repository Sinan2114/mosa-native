use board::{Tag, clean_tag, find_tag, tag_key};
use gpui_kit::accesskit::Toggled;
use gpui_kit::base::input::Escape;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::tags::{TagList, chip};
use crate::theme::palette;

const WIDTH: Pixels = px(300.);
const ROW: Pixels = px(36.);

pub enum TagEvent {
    Add(String),
    Remove(String),
    Close,
}

pub struct TagMenu {
    chosen: Vec<Vec<String>>,
    tags: Entity<TagList>,
    field: Entity<InputState>,
    _typing: Subscription,
}

impl EventEmitter<TagEvent> for TagMenu {}

impl TagMenu {
    pub fn new(
        chosen: Vec<Vec<String>>,
        tags: Entity<TagList>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            let field = InputState::new(window, cx).placeholder("Enter tag name…");
            field.focus(window, cx);
            field
        });
        let typing = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => this.enter(window, cx),
            _ => {}
        });
        cx.observe(&tags, |_, _, cx| cx.notify()).detach();
        Self {
            chosen,
            tags,
            field,
            _typing: typing,
        }
    }

    pub fn show(&mut self, chosen: Vec<Vec<String>>, cx: &mut Context<Self>) {
        if self.chosen != chosen {
            self.chosen = chosen;
            cx.notify();
        }
    }

    fn all(&self, cx: &App) -> Vec<Tag> {
        self.tags.read(cx).with(self.chosen.iter().flatten())
    }

    fn typed(&self, cx: &App) -> String {
        clean_tag(&self.field.read(cx).value())
    }

    fn state(&self, name: &str) -> Toggled {
        let key = tag_key(name);
        let has_it = |tags: &&Vec<String>| tags.iter().any(|tag| tag_key(tag) == key);
        match self.chosen.iter().filter(has_it).count() {
            0 => Toggled::False,
            count if count == self.chosen.len() => Toggled::True,
            _ => Toggled::Mixed,
        }
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        if typed.is_empty() {
            return;
        }
        let known = find_tag(&self.all(cx), &typed).map(|tag| tag.name.clone());
        cx.emit(TagEvent::Add(known.unwrap_or(typed)));
        self.field.update(cx, |field, cx| {
            field.set_value("", window, cx);
            field.focus(window, cx);
        });
        cx.notify();
    }

    fn toggle(&mut self, name: String, cx: &mut Context<Self>) {
        cx.emit(match self.state(&name) {
            Toggled::True => TagEvent::Remove(name),
            _ => TagEvent::Add(name),
        });
    }

    fn render_row(&self, tag: &Tag, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (colors, hover) = (palette(cx), cx.theme().accent);
        let state = self.state(&tag.name);
        let mark = match state {
            Toggled::True => Some("icons/check.svg"),
            Toggled::Mixed => Some("icons/minus.svg"),
            Toggled::False => None,
        };
        let mark = mark.map(|icon| {
            Icon::default()
                .path(icon)
                .size(px(12.))
                .text_color(cx.theme().popover)
        });
        let check = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(16.))
            .rounded(px(2.))
            .map(|check| match state {
                Toggled::False => check.border_1().border_color(colors.subtle),
                _ => check.bg(colors.text),
            })
            .children(mark);
        let name = tag.name.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(ROW)
            .pr(px(8.))
            .rounded(px(6.))
            .hover(move |row| row.bg(hover))
            .child(
                div()
                    .id(SharedString::from(format!("tag {name}")))
                    .test_support()
                    .role(Role::CheckBox)
                    .aria_label(name.clone())
                    .aria_toggled(state)
                    .tab_index(0)
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .gap(px(10.))
                    .pl(px(15.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(transparent_black())
                    .focus_visible(move |row| row.border_color(colors.focus))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.toggle(name.clone(), cx);
                        if !event.is_keyboard() {
                            this.field.update(cx, |field, cx| field.focus(window, cx));
                        }
                    }))
                    .child(check)
                    .child(div().min_w_0().child(chip(&tag.name, tag.color, true))),
            )
    }

    fn render_create(&self, name: &str, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (colors, hover) = (palette(cx), cx.theme().accent);
        let label = format!("Create tag ‘{name}’");
        div()
            .id("create-tag")
            .test_support()
            .role(Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .mx(px(6.))
            .mb(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(ROW)
            .px(px(15.))
            .rounded(px(6.))
            .border_1()
            .border_color(transparent_black())
            .focus_visible(move |row| row.border_color(colors.focus))
            .hover(move |row| row.bg(hover))
            .cursor_pointer()
            .text_size(px(14.))
            .text_color(colors.muted)
            .on_click(cx.listener(|this, _, window, cx| this.enter(window, cx)))
            .child(Icon::new(IconName::Plus).flex_none().size(px(16.)))
            .child(div().min_w_0().truncate().child(label))
    }
}

impl Render for TagMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (all, typed) = (self.all(cx), self.typed(cx));
        let key = tag_key(&typed);
        let is_new = !typed.is_empty() && find_tag(&all, &typed).is_none();
        let create = is_new.then(|| self.render_create(&typed, cx));
        let hint = (all.is_empty() && typed.is_empty()).then(|| {
            div()
                .px(px(24.))
                .pt(px(8.))
                .pb(px(20.))
                .text_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(palette(cx).subtle)
                .child("Tags let you mark cards and find them later in any board.")
        });
        let shown = all.iter().filter(|tag| tag_key(&tag.name).contains(&key));
        let rows: Vec<_> = shown.map(|tag| self.render_row(tag, cx)).collect();
        let list = (!rows.is_empty()).then(|| {
            div()
                .id("tag-list")
                .role(Role::Group)
                .aria_label("Tags")
                .max_h(window.viewport_size().height * 0.5)
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .px(px(6.))
                .pb(px(6.))
                .children(rows)
        });
        let field = Input::new(&self.field)
            .id("tag-name")
            .aria_label("Tag name")
            .h(px(40.))
            .text_size(px(14.));
        div()
            .id("tag-menu")
            .role(Role::Group)
            .aria_label("Tags")
            .on_action(cx.listener(|_, _: &Escape, _, cx| cx.emit(TagEvent::Close)))
            .w(WIDTH)
            .flex()
            .flex_col()
            .child(div().p(px(8.)).child(field))
            .children(create)
            .children(hint)
            .children(list)
    }
}

#[cfg(test)]
impl TagMenu {
    pub fn states(&self, cx: &App) -> Vec<(String, Toggled)> {
        let all = self.all(cx).into_iter();
        all.map(|tag| (tag.name.clone(), self.state(&tag.name)))
            .collect()
    }
}
