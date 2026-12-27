#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod boards;
mod canvas;
mod create;
mod editor;
mod format;
mod geometry;
mod history;
mod icons;
mod instructions;
mod note;
mod picture;
mod recent;
mod saver;
mod start;
mod theme;
mod toolbar;
mod trash;
mod watcher;
mod windows;

use std::env;
use std::path::{PathBuf, absolute};

use gpui_kit::*;

fn main() {
    if env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == picture::COMMAND)
    {
        return picture::run();
    }
    let folder = env::args_os().nth(1).map(PathBuf::from);
    gpui_kit::application()
        .with_assets(icons::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            gpui_kit::init(cx);
            windows::init(recent::default_file(), cx);
            let Some(folder) = folder else {
                windows::open_start(None, cx);
                return;
            };
            let folder = absolute(&folder).unwrap_or(folder);
            cx.spawn(async move |cx| {
                if let Err(problem) = windows::open_folder(folder, cx).await {
                    cx.update(|cx| windows::open_start(Some(problem), cx));
                }
            })
            .detach();
        });
}
