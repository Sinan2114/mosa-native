use std::path::PathBuf;

use board::Card;
use gpui_kit::*;

use crate::boards::{Boards, is_missing};
use crate::saver::board_name;
use crate::start::Start;
use crate::{recent, theme};

const START_SIZE: Size<Pixels> = size(px(800.), px(650.));
const BOARD_SIZE: Size<Pixels> = size(px(1440.), px(900.));

pub fn open_start(recent_file: Option<PathBuf>, problem: Option<SharedString>, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, START_SIZE, cx)),
        titlebar: Some(TitlebarOptions {
            title: Some("Mosa Native".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        app_owns_titlebar_drag: true,
        is_resizable: false,
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        theme::follow_system(window, cx);
        cx.new(|cx| Start::new(recent_file, problem, window, cx))
    })
    .detach_and_log_err(cx);
}

pub async fn open_folder(
    folder: PathBuf,
    recent_file: Option<PathBuf>,
    cx: &mut AsyncApp,
) -> Result<(), SharedString> {
    let reading = cx.background_spawn({
        let folder = folder.clone();
        async move { board::read(&folder) }
    });
    let shown = folder.display();
    let cards = reading.await.map_err(|error| {
        if is_missing(&error) {
            format!("Folder not found: {shown}")
        } else {
            format!("Could not open {shown}: {error}")
        }
    })?;
    cx.update(|cx| open_board(folder.clone(), cards, cx))
        .await
        .map_err(|error| format!("Could not open a window: {error}"))?;
    if let Some(file) = recent_file {
        cx.background_spawn(async move { recent::add(&file, &folder) })
            .detach();
    }
    Ok(())
}

fn open_board(
    folder: PathBuf,
    cards: Vec<Card>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Boards>)>> {
    let bounds = Bounds::centered(None, BOARD_SIZE, cx);
    let bounds = if cfg!(test) {
        WindowBounds::Windowed(bounds)
    } else {
        WindowBounds::Maximized(bounds)
    };
    let options = WindowOptions {
        window_bounds: Some(bounds),
        titlebar: Some(TitlebarOptions {
            title: Some(board_name(&folder).into_owned().into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        theme::follow_system(window, cx);
        cx.new(|cx| Boards::new(folder, cards, window, cx))
    })
}
