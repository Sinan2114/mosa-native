use std::path::{Path, PathBuf};

use board::Image;
use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::canvas::Canvas;
use crate::geometry::Area;
use crate::images::{Images, Picture, Want};

const SIDE: f64 = 60.0;
const TOP: f64 = 48.0;
const BOTTOM: f64 = 80.0;

pub struct CloseViewer;

pub struct Viewer {
    canvas: Entity<Canvas>,
    name: String,
    images: Entity<Images>,
    focus: FocusHandle,
}

impl Viewer {
    pub fn new(
        canvas: Entity<Canvas>,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let images = cx.new(|_| Images::default());
        cx.observe(&images, |_, _, cx| cx.notify()).detach();
        cx.observe(&canvas, |this, _, cx| {
            if this.image(cx).is_none() {
                cx.emit(CloseViewer);
            }
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |_, _, cx| cx.notify())
            .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            canvas,
            name,
            images,
            focus,
        }
    }

    fn image(&self, cx: &App) -> Option<(PathBuf, Image)> {
        self.canvas.read(cx).image(&self.name)
    }

    fn picture(&self, path: &Path, cx: &App) -> Picture {
        match self.images.read(cx).picture(path) {
            Picture::Ready(picture) => Picture::Ready(picture),
            _ => self.canvas.read(cx).picture(path, cx),
        }
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            cx.emit(CloseViewer);
        }
    }

    fn render_image(
        &self,
        path: &Path,
        area: Area,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let shown = match self.picture(path, cx) {
            Picture::Ready(data) => Some(
                img(ImageSource::Render(data))
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            ),
            _ => None,
        };
        div()
            .id("large-image")
            .test_support()
            .role(Role::Image)
            .aria_label(self.name.clone())
            .block_mouse_except_scroll()
            .absolute()
            .left(px(area.x as f32))
            .top(px(area.y as f32))
            .w(px(area.w as f32))
            .h(px(area.h as f32))
            .bg(cx.theme().muted)
            .children(shown)
    }
}

fn fit(image: &Image, window: Size<Pixels>, pixel: f64) -> f64 {
    let (width, height) = (f64::from(window.width), f64::from(window.height));
    let across = (width - 2.0 * SIDE).max(1.0) / image.width;
    let down = (height - TOP - BOTTOM).max(1.0) / image.height;
    let largest = if image.is_vector {
        f64::INFINITY
    } else {
        pixel
    };
    across.min(down).min(largest)
}

fn centered(image: &Image, scale: f64, window: Size<Pixels>) -> Area {
    let (width, height) = (f64::from(window.width), f64::from(window.height));
    let (w, h) = (image.width * scale, image.height * scale);
    Area {
        x: (width - w) / 2.0,
        y: TOP + (height - TOP - BOTTOM - h) / 2.0,
        w,
        h,
    }
}

impl EventEmitter<CloseViewer> for Viewer {}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pixels = f64::from(window.scale_factor());
        let shown = self.image(cx).map(|(path, image)| {
            let size = window.viewport_size();
            let area = centered(&image, fit(&image, size, 1.0 / pixels), size);
            let want = Want::new(path.clone(), &image, area.w * pixels);
            let plays = window.is_window_active();
            self.images
                .update(cx, |images, cx| images.show(vec![want], plays, cx));
            self.render_image(&path, area, cx)
        });
        div()
            .id("viewer")
            .test_support()
            .role(Role::Dialog)
            .aria_label(self.name.clone())
            .occlude()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::press_key))
            .on_click(cx.listener(|_, event: &ClickEvent, _, cx| {
                if event.click_count() == 1 {
                    cx.emit(CloseViewer);
                }
            }))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(black().opacity(0.7))
            .children(shown)
    }
}
