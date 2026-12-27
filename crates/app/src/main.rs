#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod boards;
mod canvas;
mod create;
mod editor;
mod format;
mod geometry;
mod note;
mod recent;
mod saver;
mod start;
mod theme;
mod windows;

use std::env;
use std::path::{PathBuf, absolute};

use gpui_kit::*;

fn main() {
    let folder = env::args_os().nth(1).map(PathBuf::from);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            gpui_kit::init(cx);
            let recent_file = recent::default_file();
            let Some(folder) = folder else {
                windows::open_start(recent_file, None, cx);
                return;
            };
            let folder = absolute(&folder).unwrap_or(folder);
            cx.spawn(async move |cx| {
                if let Err(problem) = windows::open_folder(folder, recent_file.clone(), cx).await {
                    cx.update(|cx| windows::open_start(recent_file, Some(problem), cx));
                }
            })
            .detach();
        });
}
