use std::path::{Path, PathBuf};

use board::Card;
use gpui_kit::*;

use crate::boards::{Boards, is_missing};
use crate::saver::board_name;
use crate::start::Start;
use crate::{recent, theme};

const START_SIZE: Size<Pixels> = size(px(800.), px(650.));
const BOARD_SIZE: Size<Pixels> = size(px(1440.), px(900.));

#[derive(Default)]
struct Windows {
    recent_file: Option<PathBuf>,
    projects: Vec<(PathBuf, AnyWindowHandle)>,
}

impl Global for Windows {}

pub fn init(recent_file: Option<PathBuf>, cx: &mut App) {
    cx.set_global(Windows {
        recent_file,
        projects: Vec::new(),
    });
}

fn window_of(folder: &Path, cx: &App) -> Option<AnyWindowHandle> {
    let projects = &cx.global::<Windows>().projects;
    let (_, window) = projects.iter().rev().find(|(open, _)| open == folder)?;
    cx.windows().contains(window).then_some(*window)
}

fn bring_to_front(window: AnyWindowHandle, cx: &mut App) -> Result<()> {
    window.update(cx, |_, window, _| window.activate_window())
}

pub fn open_start(problem: Option<SharedString>, cx: &mut App) {
    let recent_file = cx.global::<Windows>().recent_file.clone();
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

pub async fn open_folder(folder: PathBuf, cx: &mut AsyncApp) -> Result<(), SharedString> {
    let finding = cx.background_spawn({
        let folder = folder.clone();
        async move { folder.canonicalize().unwrap_or(folder) }
    });
    let real = finding.await;
    let shown = cx
        .update(|cx| window_of(&real, cx).is_some_and(|window| bring_to_front(window, cx).is_ok()));
    if shown {
        return Ok(());
    }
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
    cx.update(|cx| open_board(folder.clone(), real, cards, cx))
        .await
        .map_err(|error| format!("Could not open a window: {error}"))?;
    let recent_file = cx.update(|cx| cx.global::<Windows>().recent_file.clone());
    if let Some(file) = recent_file {
        cx.background_spawn(async move { recent::add(&file, &folder) })
            .detach();
    }
    Ok(())
}

fn open_board(
    folder: PathBuf,
    real: PathBuf,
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
        let open = cx.windows();
        let projects = &mut cx.global_mut::<Windows>().projects;
        projects.retain(|(_, window)| open.contains(window));
        projects.push((real, window.window_handle()));
        cx.new(|cx| Boards::new(folder, cards, window, cx))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::prelude::v1::test;

    use tempfile::TempDir;

    use super::*;

    fn prepare(cx: &mut TestAppContext) -> TempDir {
        cx.update(gpui_kit::init);
        let dir = tempfile::tempdir().unwrap();
        for name in ["Año 1", "Story"] {
            fs::create_dir(dir.path().join(name)).unwrap();
        }
        cx.update(|cx| init(Some(dir.path().join("data/recent.json")), cx));
        dir
    }

    fn open(folder: PathBuf, cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.spawn(async move |cx| open_folder(folder, cx).await.unwrap())
                .detach();
        });
        cx.run_until_parked();
    }

    fn front(cx: &mut TestAppContext) -> AnyWindowHandle {
        cx.update(|cx| cx.active_window()).unwrap()
    }

    #[gpui_kit::test]
    fn a_project_opens_once_in_its_own_window(cx: &mut TestAppContext) {
        let dir = prepare(cx);
        let [one, two] = ["Año 1", "Story"].map(|name| dir.path().join(name));
        open(one.clone(), cx);
        let first = cx.windows()[0];
        open(two, cx);
        assert_eq!(cx.windows().len(), 2);

        open(one.join("../Año 1/"), cx);
        assert_eq!(cx.windows().len(), 2);
        assert_eq!(front(cx), first);

        first
            .update(cx, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
        open(one, cx);
        assert_eq!(cx.windows().len(), 2);
        assert!(!cx.windows().contains(&first));
    }
}
