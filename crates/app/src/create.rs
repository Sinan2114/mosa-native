use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use gpui_kit::base::input::Escape;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

const FORBIDDEN: &str = r#"\/:*?"<>|"#;

pub enum CreateEvent {
    Created(PathBuf),
    Cancelled,
}

pub struct Create {
    name: Entity<InputState>,
    parent: PathBuf,
    creating: Option<Task<()>>,
    problem: Option<SharedString>,
}

impl EventEmitter<CreateEvent> for Create {}

impl Create {
    pub fn new(parent: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| {
            let name = InputState::new(window, cx).placeholder("My ideas");
            name.focus(window, cx);
            name
        });
        cx.subscribe_in(&name, window, |this, _, event, _, cx| match event {
            InputEvent::Change => {
                this.problem = None;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.create(cx),
            _ => {}
        })
        .detach();
        Self {
            name,
            parent,
            creating: None,
            problem: None,
        }
    }

    fn name(&self, cx: &App) -> String {
        self.name.read(cx).value().trim().to_string()
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        if self.creating.is_some() {
            return;
        }
        let name = self.name(cx);
        if let Some(problem) = problem_with(&name) {
            self.problem = Some(problem.into());
            cx.notify();
            return;
        }
        let folder = self.parent.join(&name);
        let creating = cx.background_spawn(async move {
            let result = fs::create_dir(&folder);
            (folder, result)
        });
        self.creating = Some(cx.spawn(async move |this, cx| {
            let (folder, result) = creating.await;
            let _ = this.update(cx, |this, cx| {
                this.creating = None;
                match result {
                    Ok(()) => cx.emit(CreateEvent::Created(folder)),
                    Err(error) => this.problem = Some(describe(&folder, &error)),
                }
                cx.notify();
            });
        }));
    }

    fn choose_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = pick_folder("Choose", cx);
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(Some(parent)) => {
                        this.parent = parent;
                        this.problem = None;
                    }
                    Ok(None) => {}
                    Err(problem) => this.problem = Some(problem),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn pick_folder(
    prompt: &'static str,
    cx: &App,
) -> impl Future<Output = Result<Option<PathBuf>, SharedString>> + use<> {
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(prompt.into()),
    });
    async move {
        match answer.await {
            Ok(Ok(folders)) => Ok(folders.and_then(|folders| folders.into_iter().next())),
            Ok(Err(error)) => Err(format!("Could not choose a folder: {error}").into()),
            Err(_) => Ok(None),
        }
    }
}

fn problem_with(name: &str) -> Option<String> {
    if name.is_empty() {
        Some("Write a name for the folder.".into())
    } else if name.contains(|c: char| FORBIDDEN.contains(c) || c.is_control()) {
        let symbols: Vec<_> = FORBIDDEN.split("").filter(|c| !c.is_empty()).collect();
        Some(format!("A name cannot have {}", symbols.join(" ")))
    } else if name.ends_with('.') {
        Some("A name cannot end with a period.".into())
    } else {
        None
    }
}

fn describe(folder: &Path, error: &io::Error) -> SharedString {
    if error.kind() == ErrorKind::AlreadyExists {
        "Something with that name is already there. Choose another name.".into()
    } else {
        format!("Could not create {}: {error}", folder.display()).into()
    }
}

impl Render for Create {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let field = |label: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().child(label))
        };
        let name = self.name(cx);
        let location = if problem_with(&name).is_none() {
            self.parent.join(&name)
        } else {
            self.parent.clone()
        };
        div()
            .id("create")
            .w_full()
            .max_w(px(420.))
            .flex()
            .flex_col()
            .gap_4()
            .on_action(cx.listener(|_, _: &Escape, _, cx| cx.emit(CreateEvent::Cancelled)))
            .child(div().text_xl().child("Create folder"))
            .child(field("Name").child(Input::new(&self.name).aria_label("Name")))
            .child(
                field("Location").child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .text_color(muted)
                                .child(location.display().to_string()),
                        )
                        .child(Button::new("choose-location").label("Browse").on_click(
                            cx.listener(|this, _, window, cx| this.choose_parent(window, cx)),
                        )),
                ),
            )
            .children(
                self.problem
                    .clone()
                    .map(|problem| div().text_color(cx.theme().danger).child(problem)),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel")
                            .label("Cancel")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(CreateEvent::Cancelled))),
                    )
                    .child(
                        Button::new("create")
                            .primary()
                            .label("Create")
                            .on_click(cx.listener(|this, _, _, cx| this.create(cx))),
                    ),
            )
    }
}
