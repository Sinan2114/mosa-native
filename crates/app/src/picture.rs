use std::env;
use std::ffi::OsString;
use std::io::Cursor;
use std::path::{Component, Path, PathBuf, absolute};
use std::process;

use board::Card;
use gpui_kit::*;
use image::{ImageFormat, RgbaImage, imageops};

use crate::boards::{is_missing, read_patiently};
use crate::canvas::Canvas;
use crate::geometry::{Area, Spot, View};
use crate::saver::Saver;
use crate::{icons, theme};

pub const COMMAND: &str = "picture";
const USAGE: &str = "Usage: mosa picture <project folder> <image.png> [--board \"Menu/Drinks\"]";
const MARGIN: f64 = 32.0;
const MAX_SIDE: f64 = 2000.0;

#[derive(Debug, PartialEq)]
struct Request {
    project: PathBuf,
    board: PathBuf,
    image: PathBuf,
}

#[derive(Debug, PartialEq)]
struct Frame {
    area: Area,
    scale: f64,
    width: u32,
    height: u32,
}

pub fn run() {
    let request = parse(env::args_os().skip(2)).and_then(|request| {
        let folder = find_board(&request)?;
        check_image(&request)?;
        Ok((folder, request.image))
    });
    let (folder, image) = match request {
        Ok(request) => request,
        Err(problem) => finish(Err(problem)),
    };
    gpui_kit::application()
        .with_assets(icons::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.spawn(async move |cx| finish(take(folder, &image, cx).await))
                .detach();
        });
}

fn finish(result: Result<String, String>) -> ! {
    match result {
        Ok(message) => {
            println!("{message}");
            process::exit(0)
        }
        Err(problem) => {
            eprintln!("{problem}");
            process::exit(1)
        }
    }
}

fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Request, String> {
    let mut args = args.into_iter();
    let mut paths = Vec::new();
    let mut board = PathBuf::new();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        if !text.starts_with("--") {
            paths.push(PathBuf::from(arg));
            continue;
        }
        let value = args.next().ok_or(format!("{text} needs a value.\n{USAGE}"));
        match &*text {
            "--board" => board = value?.into(),
            _ => return Err(format!("Unknown option: {text}\n{USAGE}")),
        }
    }
    let [project, image] = <[PathBuf; 2]>::try_from(paths)
        .map_err(|_| format!("Give the project folder and where to save the image.\n{USAGE}"))?;
    Ok(Request {
        project,
        board,
        image,
    })
}

fn find_board(request: &Request) -> Result<PathBuf, String> {
    let Request { project, board, .. } = request;
    if !project.is_dir() {
        return Err(format!("Folder not found: {}", project.display()));
    }
    let is_inside = board
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let folder = project.join(board);
    if !is_inside || !folder.is_dir() {
        let (board, project) = (board.display(), project.display());
        return Err(format!("There is no board \"{board}\" in {project}"));
    }
    Ok(folder)
}

fn check_image(Request { project, image, .. }: &Request) -> Result<(), String> {
    let is_png = image
        .extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("png"));
    if !is_png {
        return Err(format!("The image must end in .png: {}", image.display()));
    }
    let real = |path: &Path| absolute(path)?.canonicalize();
    let parent = absolute(image).ok().and_then(|path| {
        let parent = path.parent()?;
        real(parent).ok()
    });
    let Some(parent) = parent else {
        let image = image.display();
        return Err(format!("The folder for the image does not exist: {image}"));
    };
    if real(project).is_ok_and(|project| parent.starts_with(project)) {
        return Err("Save the image outside the project, or it would become a card.".into());
    }
    Ok(())
}

fn surround(cards: &[Area]) -> Option<Area> {
    let all = cards.iter().copied().reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Area {
            x,
            y,
            w: (a.x + a.w).max(b.x + b.w) - x,
            h: (a.y + a.h).max(b.y + b.h) - y,
        }
    })?;
    let (x, y) = ((all.x - MARGIN).floor(), (all.y - MARGIN).floor());
    Some(Area {
        x,
        y,
        w: (all.x + all.w + MARGIN).ceil() - x,
        h: (all.y + all.h + MARGIN).ceil() - y,
    })
}

impl Frame {
    fn new(area: Area) -> Self {
        let scale = (MAX_SIDE / area.w.max(area.h)).min(1.0);
        let side = |length: f64| (length * scale).ceil().clamp(1.0, MAX_SIDE) as u32;
        Self {
            area,
            scale,
            width: side(area.w),
            height: side(area.h),
        }
    }

    fn describe(&self, image: &Path) -> String {
        let Area { x, y, w, h } = self.area;
        let size = if self.scale < 1.0 {
            format!("{:.0}% of its real size", self.scale * 100.0)
        } else {
            "its real size".into()
        };
        format!(
            "Saved {} ({} x {} pixels).\nIt shows the area {x},{y},{w},{h} of the board at {size}.",
            image.display(),
            self.width,
            self.height
        )
    }
}

async fn take(folder: PathBuf, image: &Path, cx: &mut AsyncApp) -> Result<String, String> {
    let shown = folder.display().to_string();
    let reading = cx.update(|cx| read_patiently(folder.clone(), cx));
    let cards = reading.await.map_err(|error| {
        if is_missing(&error) {
            format!("Folder not found: {shown}")
        } else {
            format!("Could not open {shown}: {error}")
        }
    })?;
    if cards.is_empty() {
        return Err(format!("The board has no cards: {shown}"));
    }
    let undrawn = |error| format!("The board could not be drawn: {error}");
    let (window, canvas) = cx
        .update(|cx| open_hidden(folder, cards, cx))
        .await
        .map_err(undrawn)?;
    let (frame, picture) = window
        .update(cx, |_, window, cx| {
            window.draw(cx).clear(cx);
            let area = surround(&canvas.read(cx).areas()).unwrap_or_default();
            let frame = Frame::new(area);
            draw(&frame, &canvas, window, cx).map(|picture| (frame, picture))
        })
        .flatten()
        .map_err(undrawn)?;
    let mut bytes = Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|error| format!("The image could not be created: {error}"))?;
    board::write_file(image, bytes.get_ref())
        .map_err(|error| format!("Could not save {}: {error}", image.display()))?;
    Ok(frame.describe(image))
}

fn open_hidden(
    folder: PathBuf,
    cards: Vec<Card>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Canvas>)>> {
    let options = WindowOptions {
        show: false,
        focus: false,
        titlebar: None,
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        theme::follow_system(window, cx);
        let saver = cx.new(|_| Saver::default());
        cx.new(|cx| Canvas::new(folder.clone(), folder, cards, saver, window, cx))
    })
}

fn draw(
    frame: &Frame,
    canvas: &Entity<Canvas>,
    window: &mut Window,
    cx: &mut App,
) -> Result<RgbaImage> {
    let mut picture = RgbaImage::new(frame.width, frame.height);
    let zoom = frame.scale / f64::from(window.scale_factor());
    let mut top = 0;
    while top < frame.height {
        let (mut left, mut row) = (0, 0);
        while left < frame.width {
            let corner = Spot {
                x: frame.area.x + f64::from(left) / frame.scale,
                y: frame.area.y + f64::from(top) / frame.scale,
            };
            canvas.update(cx, |canvas, cx| canvas.look_from(View { corner, zoom }, cx));
            window.draw(cx).clear(cx);
            let tile = window.render_to_image()?;
            imageops::replace(&mut picture, &tile, left.into(), top.into());
            left += tile.width();
            row = tile.height();
        }
        top += row;
    }
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::prelude::v1::test;

    use super::*;

    fn read(args: &[&str]) -> Result<Request, String> {
        parse(args.iter().map(OsString::from))
    }

    fn area(x: f64, y: f64, w: f64, h: f64) -> Area {
        Area { x, y, w, h }
    }

    #[test]
    fn the_command_is_understood_in_any_order() {
        let request = Request {
            project: "Año 1".into(),
            board: "Menú/Hot drinks".into(),
            image: "out.png".into(),
        };
        let board = ["--board", "Menú/Hot drinks"];
        for args in [
            [board[0], board[1], "Año 1", "out.png"],
            ["Año 1", "out.png", board[0], board[1]],
        ] {
            assert_eq!(read(&args).as_ref(), Ok(&request));
        }
        for args in [
            &[][..],
            &["Año 1"],
            &["a", "b", "c"],
            &["a", "b.png", "--board"],
            &["a", "b.png", "--other", "1"],
        ] {
            assert!(read(args).unwrap_err().contains(USAGE), "{args:?}");
        }
    }

    #[test]
    fn a_board_is_only_found_inside_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Año 1");
        fs::create_dir_all(project.join("Menú/Hot drinks")).unwrap();
        fs::write(project.join("Note.md"), "text").unwrap();
        let find = |project: &Path, board: &str| {
            find_board(&Request {
                project: project.into(),
                board: board.into(),
                image: PathBuf::new(),
            })
        };
        for board in ["", "Menú", "Menú/Hot drinks"] {
            assert_eq!(find(&project, board), Ok(project.join(board)));
        }
        for board in ["Nothing", "Note.md", "..", "Menú/../..", "/"] {
            assert!(find(&project, board).is_err(), "{board}");
        }
        assert!(find(&dir.path().join("gone"), "").is_err());
    }

    #[test]
    fn an_image_is_never_saved_inside_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("Story");
        fs::create_dir_all(project.join("Menu")).unwrap();
        let check = |image: &str| {
            check_image(&Request {
                project: project.clone(),
                board: PathBuf::new(),
                image: dir.path().join(image),
            })
        };
        assert_eq!(check("Año 1.PNG"), Ok(()));
        for image in [
            "a.jpg",
            "a",
            "gone/a.png",
            "Story/a.png",
            "Story/Menu/a.png",
            "Story/../Story/a.png",
        ] {
            assert!(check(image).is_err(), "{image}");
        }
    }

    #[test]
    fn the_whole_board_fits_in_the_picture() {
        assert_eq!(surround(&[]), None);
        let cards = [
            area(-10.5, 0.0, 100.0, 50.0),
            area(200.0, 300.0, 50.0, 20.2),
        ];
        let all = surround(&cards).unwrap();
        assert_eq!(all, area(-43.0, -32.0, 325.0, 385.0));

        let frame = Frame::new(all);
        assert_eq!((frame.scale, frame.width, frame.height), (1.0, 325, 385));
        assert!(
            frame
                .describe(Path::new("a.png"))
                .ends_with("its real size.")
        );

        let frame = Frame::new(area(0.0, 0.0, 8000.0, 1000.0));
        assert_eq!((frame.scale, frame.width, frame.height), (0.25, 2000, 250));
        assert!(frame.describe(Path::new("a.png")).contains("25%"));
    }
}
