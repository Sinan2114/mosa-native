use std::path::PathBuf;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::canvas::Canvas;
use crate::saver::Saver;

pub struct Start {
    board: Option<Entity<Canvas>>,
    problem: Option<SharedString>,
}

impl Start {
    pub fn new(folder: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        if let Some(folder) = folder {
            Self::open(folder, window, cx);
        }
        Self {
            board: None,
            problem: None,
        }
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let folder = match answer.await {
                Ok(Ok(Some(folders))) => folders.into_iter().next(),
                Ok(Err(error)) => {
                    let _ = this.update(cx, |this, cx| {
                        this.problem = Some(format!("Could not choose a folder: {error}").into());
                        cx.notify();
                    });
                    None
                }
                _ => None,
            };
            if let Some(folder) = folder {
                let _ = this.update_in(cx, |_, window, cx| Self::open(folder, window, cx));
            }
        })
        .detach();
    }

    fn open(folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let reading = cx.background_spawn(async move {
            let cards = board::read(&folder);
            (folder, cards)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (folder, cards) = reading.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match cards {
                    Ok(cards) => {
                        let saver = cx.new(|_| Saver::default());
                        let board = cx.new(|cx| Canvas::new(folder, cards, saver, window, cx));
                        this.board = Some(board);
                    }
                    Err(error) => {
                        let folder = folder.display();
                        this.problem = Some(format!("Could not open {folder}: {error}").into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Start {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(board) = &self.board {
            return board.clone().into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .p_8()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(div().text_2xl().child("Mosa Native"))
            .child(
                Button::new("open-folder")
                    .primary()
                    .label("Open folder")
                    .on_click(cx.listener(|this, _, window, cx| this.choose(window, cx))),
            )
            .children(self.problem.clone().map(|problem| {
                div()
                    .max_w(px(560.))
                    .text_center()
                    .text_color(cx.theme().danger)
                    .child(problem)
            }))
            .into_any_element()
    }
}
