use std::time::Duration;

use gpui_kit::base::input::{InputEditorStyle, TextDecoration};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme, Sizable, Size};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::format::{Format, Look};
use crate::note::Print;
use crate::saver::{File, Saver};

const PAUSE: Duration = Duration::from_millis(500);
const NO_LIMIT: usize = 1_000_000;
const FIELD_SIZE: Size = Size::XSmall;

pub struct Editor {
    file: File,
    field: Entity<TextareaState>,
    print: Print,
    saver: Entity<Saver>,
    pause: Option<Task<()>>,
    _changes: Subscription,
}

impl Editor {
    pub fn new(
        file: File,
        text: &str,
        fixed_height: bool,
        print: Print,
        saver: Entity<Saver>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            let mut field = TextareaState::new(window, cx);
            if !fixed_height {
                field = field.auto_grow(1, NO_LIMIT);
            }
            field.set_value(text.to_string(), window, cx);
            field.focus(window, cx);
            field
        });
        let changes = cx.subscribe_in(&field, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                this.changed(window, cx);
            }
        });
        let this = Self {
            file,
            field,
            print,
            saver,
            pause: None,
            _changes: changes,
        };
        this.decorate(cx);
        this
    }

    pub fn field(&self) -> &Entity<TextareaState> {
        &self.field
    }

    pub fn text(&self, cx: &App) -> String {
        self.field.read(cx).value().replace("\r\n", "\n")
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pause = None;
        let text = self.text(cx);
        self.saver.update(cx, |saver, cx| {
            saver.save_text(&self.file, text, window, cx);
        });
    }

    pub fn content_height(&self, cx: &App) -> f64 {
        self.field.read(cx).content_height_f64()
    }

    pub fn grow(&self, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_auto_grow(1, NO_LIMIT, cx));
    }

    pub fn side_padding() -> Pixels {
        FIELD_SIZE.input_px()
    }

    pub fn draw(&self, height: Option<f64>, zoom: f64) -> impl IntoElement + use<> {
        let scaled = |length: f64| px((length * zoom) as f32);
        let (text_size, line_height) = self.print.size();
        let ink = self.print.paper.map(|paper| {
            let field = self.field.clone();
            canvas(
                move |_, _, cx| set_ink(&field, paper.ink, cx),
                |_, _, _, _| {},
            )
            .absolute()
        });
        let field = Textarea::new(&self.field)
            .appearance(false)
            .with_size(FIELD_SIZE)
            .p_0()
            .text_size(scaled(text_size))
            .line_height(scaled(line_height))
            .when_some(self.print.paper, |field, paper| field.text_color(paper.ink))
            .when_some(height, |field, height| field.h(scaled(height)));
        div().children(ink).child(field)
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.decorate(cx);
        self.pause = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update_in(cx, |this, window, cx| this.save(window, cx));
        }));
    }

    fn decorate(&self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value();
        let decorations = Format::new(&text)
            .runs(0..text.len())
            .into_iter()
            .filter(|(_, look)| *look != Look::default())
            .map(|(range, look)| TextDecoration::new(range, style(look, self.print, cx)))
            .collect();
        self.field
            .update(cx, |field, cx| field.set_decorations(decorations, cx));
    }
}

fn set_ink(field: &Entity<TextareaState>, ink: Hsla, cx: &mut App) {
    let theme = cx.theme();
    let style = InputEditorStyle {
        foreground: ink,
        muted_foreground: ink,
        background: theme.background,
        border: theme.border,
        selection: ink.opacity(0.25),
        caret: ink,
        ..Default::default()
    };
    field.update(cx, |field, _| field.set_editor_style(style));
}

fn style(look: Look, print: Print, cx: &App) -> HighlightStyle {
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
