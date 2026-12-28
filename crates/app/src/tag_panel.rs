use std::mem;
use std::path::PathBuf;

use board::search::{Group, Hit, Place, Texts};
use board::{Tag, find_tag};
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::images::Images;
use crate::search::{crumb_of, draw_board, draw_hit, hit_id};
use crate::tags::{TagList, chip};
use crate::theme::{HEADING_FONT, palette};

const WIDTH: Pixels = px(320.);

pub enum PanelEvent {
    Pick(Vec<String>, Option<Place>),
    Close,
}

pub struct TagPanel {
    root: PathBuf,
    tags: Entity<TagList>,
    tag: Option<String>,
    found: Option<Vec<Group>>,
    chosen: Option<(Vec<String>, Place)>,
    reading: Option<Task<()>>,
    is_stale: bool,
    list: ScrollHandle,
    images: Entity<Images>,
}

impl EventEmitter<PanelEvent> for TagPanel {}

impl TagPanel {
    pub fn new(
        root: PathBuf,
        tags: Entity<TagList>,
        tag: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let images = cx.new(|_| Images::default());
        cx.observe(&images, |_, _, cx| cx.notify()).detach();
        cx.observe(&tags, |this, _, cx| this.read(cx)).detach();
        let mut this = Self {
            root,
            tags,
            tag: None,
            found: None,
            chosen: None,
            reading: None,
            is_stale: false,
            list: ScrollHandle::new(),
            images,
        };
        this.show(tag, cx);
        this
    }

    pub fn show(&mut self, tag: Option<String>, cx: &mut Context<Self>) {
        self.tag = tag;
        self.found = None;
        self.chosen = None;
        self.list.set_offset(Point::default());
        self.read(cx);
    }

    pub fn read(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(tag) = self.tag.clone() else {
            return;
        };
        if self.reading.is_some() {
            self.is_stale = true;
            return;
        }
        let root = self.root.clone();
        let read = {
            let tag = tag.clone();
            async move { Texts::read(&root).tagged(&tag) }
        };
        let reading = cx.background_spawn(read);
        self.reading = Some(cx.spawn(async move |this, cx| {
            let groups = reading.await;
            let _ = this.update(cx, |this, cx| {
                this.reading = None;
                if this.tag.as_ref() == Some(&tag) {
                    this.found = Some(groups);
                }
                if mem::take(&mut this.is_stale) {
                    this.read(cx);
                }
                cx.notify();
            });
        }));
    }

    fn current(&self, cx: &App) -> Option<Tag> {
        find_tag(self.tags.read(cx).all(), self.tag.as_ref()?).cloned()
    }

    fn render_header(&self, tag: Option<&Tag>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (colors, hover) = (palette(cx), cx.theme().accent);
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .test_support()
                .role(Role::Button)
                .aria_label(label)
                .tab_index(0)
                .absolute()
                .rounded(px(6.))
                .border_1()
                .border_color(transparent_black())
                .focus_visible(move |button| button.border_color(colors.focus))
                .hover(move |button| button.bg(hover))
                .cursor_pointer()
                .text_color(colors.muted)
        };
        let back = tag.map(|_| {
            button("all-tags", "All tags")
                .left(px(12.))
                .p(px(3.))
                .on_click(cx.listener(|this, _, _, cx| this.show(None, cx)))
                .child(Icon::default().path("icons/chevron-left.svg").size(px(20.)))
        });
        let close = button("close-tags", "Close")
            .right(px(12.))
            .px(px(7.))
            .py(px(3.))
            .text_size(px(14.))
            .line_height(px(20.))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close)))
            .child("Close");
        let title = match tag {
            Some(tag) => chip(&tag.name, tag.color, true),
            None => div()
                .font_family(HEADING_FONT)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(17.))
                .child("Tags"),
        };
        div()
            .relative()
            .flex_none()
            .h(px(48.))
            .px(px(64.))
            .flex()
            .items_center()
            .justify_center()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .children(back)
            .child(div().min_w_0().child(title))
            .child(close)
    }

    fn render_tag(&self, tag: &Tag, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (colors, hover) = (palette(cx), cx.theme().accent);
        let name = tag.name.clone();
        div()
            .id(SharedString::from(format!("show {name}")))
            .test_support()
            .role(Role::Button)
            .aria_label(format!("{name}, {}", tag.count))
            .tab_index(0)
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .h(px(40.))
            .px(px(15.))
            .border_1()
            .border_color(transparent_black())
            .focus_visible(move |row| row.border_color(colors.focus))
            .hover(move |row| row.bg(hover))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.show(Some(name.clone()), cx)))
            .child(div().min_w_0().child(chip(&tag.name, tag.color, true)))
            .child(
                div()
                    .flex_none()
                    .text_size(px(14.))
                    .text_color(colors.subtle)
                    .child(tag.count.to_string()),
            )
    }

    fn render_hit(
        &self,
        path: &[String],
        hit: &Hit,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let picked = (path.to_vec(), hit.place.clone());
        let is_chosen = self.chosen.as_ref() == Some(&picked);
        let focus = palette(cx).focus;
        draw_hit(
            hit_id(path, &hit.place),
            hit,
            is_chosen,
            self.tags.read(cx),
            cx,
        )
        .test_support()
        .role(Role::Button)
        .tab_index(0)
        .border_1()
        .border_color(transparent_black())
        .focus_visible(move |row| row.border_color(focus))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.chosen = Some(picked.clone());
            let (path, place) = picked.clone();
            cx.emit(PanelEvent::Pick(path, Some(place)));
            cx.notify();
        }))
    }

    fn render_group(&self, group: &Group, cx: &Context<Self>) -> Div {
        let (path, hover) = (group.about.path.clone(), cx.theme().accent);
        let board = draw_board(&self.root, &group.about, self.images.read(cx), cx);
        let board = board.when(!path.is_empty(), |board| {
            let label = format!("Open {}", path.join(" / "));
            let path = path.clone();
            board
                .role(Role::Button)
                .aria_label(label)
                .cursor_pointer()
                .hover(move |board| board.bg(hover))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(PanelEvent::Pick(path.clone(), None));
                }))
        });
        let hits = group.hits.iter().map(|hit| self.render_hit(&path, hit, cx));
        div()
            .flex_none()
            .pb(px(4.))
            .border_b_1()
            .border_color(cx.theme().secondary)
            .child(board)
            .children(hits)
    }
}

impl Render for TagPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tag = self.current(cx);
        let groups = self.found.as_ref().filter(|_| tag.is_some());
        let scale = window.scale_factor().into();
        let wants = groups.into_iter().flatten();
        let wants = wants.filter_map(|group| crumb_of(&self.root, &group.about, scale).want);
        let wants = wants.collect();
        self.images
            .update(cx, |images, cx| images.show(wants, false, cx));
        let groups = self.found.as_ref().filter(|_| tag.is_some());
        let all = self.tags.read(cx).all().to_vec();
        let message = match (&tag, groups) {
            (None, _) if all.is_empty() => {
                Some("Select a card and choose Tags in the toolbar to add the first one")
            }
            (Some(_), Some(groups)) if groups.is_empty() => Some("No cards have this tag"),
            _ => None,
        };
        let message = message.map(|message| {
            div()
                .px(px(40.))
                .py(px(24.))
                .text_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(palette(cx).subtle)
                .child(message)
        });
        let rows: Vec<AnyElement> = match &tag {
            None => all
                .iter()
                .map(|tag| self.render_tag(tag, cx).into_any_element())
                .collect(),
            Some(_) => groups
                .into_iter()
                .flatten()
                .map(|group| self.render_group(group, cx).into_any_element())
                .collect(),
        };
        div()
            .id("tag-panel")
            .role(Role::Complementary)
            .aria_label("Tags")
            .occlude()
            .flex_none()
            .w(WIDTH)
            .h_full()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .child(self.render_header(tag.as_ref(), cx))
            .child(
                div()
                    .id("tagged")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .py(px(8.))
                    .overflow_y_scroll()
                    .track_scroll(&self.list)
                    .children(rows)
                    .children(message),
            )
    }
}

#[cfg(test)]
impl TagPanel {
    pub fn rows(&self, cx: &App) -> Vec<String> {
        if self.current(cx).is_none() {
            let all = self.tags.read(cx).all().iter();
            return all
                .map(|tag| format!("{} {}", tag.name, tag.count))
                .collect();
        }
        let groups = self.found.iter().flatten();
        let hits = groups.flat_map(|group| {
            let path = group.about.path.join("/");
            group
                .hits
                .iter()
                .map(move |hit| format!("{path}:{}", hit.label.text))
        });
        hits.collect()
    }
}
