#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod boards;
mod canvas;
mod create;
mod editor;
mod format;
mod geometry;
mod note;
mod recent;
mod recent_list;
mod saver;
mod start;

use std::env;
use std::path::PathBuf;

use gpui_kit::*;

use start::Start;

fn main() {
    let folder = env::args_os().nth(1).map(PathBuf::from);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Mosa Native".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Start::new(folder, recent::default_file(), window, cx))
            })
            .detach_and_log_err(cx);
        });
}
