use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use board::{Card, Error};
use gpui_kit::component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::canvas::{Canvas, OpenBoard};
use crate::saver::Saver;
use crate::windows;

const HOME: &str = "Home";

enum Page {
    Board(Entity<Canvas>),
    Problem(SharedString),
}

struct Visit {
    path: Vec<String>,
    folder: PathBuf,
    settled: Option<u64>,
}

pub struct Boards {
    root: PathBuf,
    path: Vec<String>,
    page: Page,
    visited: HashMap<PathBuf, Entity<Canvas>>,
    reading: Option<Task<()>>,
    saver: Entity<Saver>,
}

impl Boards {
    pub fn new(
        root: PathBuf,
        cards: Vec<Card>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| this.close(window, cx))
                .unwrap_or(true)
        });
        let saver = cx.new(|_| Saver::default());
        let home = Self::canvas(root.clone(), cards, &saver, window, cx);
        Self {
            visited: HashMap::from([(root.clone(), home.clone())]),
            root,
            path: Vec::new(),
            page: Page::Board(home),
            reading: None,
            saver,
        }
    }

    fn canvas(
        folder: PathBuf,
        cards: Vec<Card>,
        saver: &Entity<Saver>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Canvas> {
        let canvas = cx.new(|cx| Canvas::new(folder, cards, saver.clone(), window, cx));
        cx.subscribe_in(&canvas, window, |this, _, OpenBoard(name), window, cx| {
            let mut path = this.path.clone();
            path.push(name.clone());
            this.go(path, window, cx);
        })
        .detach();
        canvas
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.leave(window, cx);
        self.saver.update(cx, |saver, cx| saver.close(window, cx))
    }

    fn leave(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Page::Board(canvas) = &self.page {
            canvas.update(cx, |canvas, cx| canvas.leave(window, cx));
        }
    }

    fn show(&mut self, path: Vec<String>, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(window, cx);
        self.path = path;
        self.page = page;
        cx.notify();
    }

    fn go(&mut self, path: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let mut folder = self.root.clone();
        folder.extend(&path);
        if let Some(canvas) = self.visited.get(&folder) {
            let page = Page::Board(canvas.clone());
            self.show(path.clone(), page, window, cx);
        }
        let visit = Visit {
            settled: self.saver.read(cx).settled(&folder),
            folder: folder.clone(),
            path,
        };
        let reading = cx.background_spawn(async move { board::read(&folder) });
        self.reading = Some(cx.spawn_in(window, async move |this, cx| {
            let cards = reading.await;
            let _ = this.update_in(cx, |this, window, cx| this.arrive(visit, cards, window, cx));
        }));
    }

    fn arrive(
        &mut self,
        visit: Visit,
        cards: Result<Vec<Card>, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Visit {
            path,
            folder,
            settled,
        } = visit;
        let visited = self.visited.get(&folder);
        match cards {
            Ok(cards) => {
                if let Some(canvas) = visited {
                    if settled.is_some() && self.saver.read(cx).settled(&folder) == settled {
                        canvas.update(cx, |canvas, cx| canvas.refresh(cards, window, cx));
                    }
                } else {
                    let canvas = Self::canvas(folder.clone(), cards, &self.saver, window, cx);
                    self.visited.insert(folder, canvas.clone());
                    self.show(path, Page::Board(canvas), window, cx);
                }
            }
            Err(error) => {
                if visited.is_none() || settled.is_some() || is_missing(&error) {
                    let problem = describe(&folder, &error);
                    self.show(path, Page::Problem(problem), window, cx);
                }
            }
        }
    }

    fn render_path(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let names = [HOME]
            .into_iter()
            .chain(self.path.iter().map(String::as_str));
        let items = names.enumerate().map(|(level, name)| {
            let item = BreadcrumbItem::new(name.to_string())
                .when(level > 0, |item| item.min_w_0().truncate());
            if level == self.path.len() {
                return item;
            }
            let path = self.path[..level].to_vec();
            item.on_click(cx.listener(move |this, _, window, cx| {
                this.go(path.clone(), window, cx);
            }))
        });
        let another = Button::new("open-another")
            .ghost()
            .flex_none()
            .size(px(28.))
            .ml(px(-6.))
            .icon(Icon::new(IconName::FolderOpen).size_4())
            .accessibility_label("Open another project")
            .tooltip("Open another project (Ctrl+O)")
            .on_click(|_, _, cx| windows::open_start(None, cx));
        div()
            .flex_none()
            .h(px(44.))
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(another)
            .child(Breadcrumb::new().id("path").min_w_0().children(items))
    }

    fn render_problem(
        &self,
        problem: SharedString,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let back = self.path.split_last().map(|(_, parent)| {
            let name = parent.last().map_or(HOME, String::as_str);
            let parent = parent.to_vec();
            Button::new("go-back")
                .label(format!("Back to {name}"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.go(parent.clone(), window, cx);
                }))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .p_8()
            .bg(cx.theme().muted)
            .text_color(cx.theme().foreground)
            .child(div().max_w(px(560.)).text_center().child(problem))
            .children(back)
    }
}

pub fn is_missing(error: &Error) -> bool {
    matches!(error, Error::Io(error) if error.kind() == ErrorKind::NotFound)
}

fn describe(folder: &Path, error: &Error) -> SharedString {
    if is_missing(error) {
        "The folder of this board is gone. It may have been renamed, moved or deleted.".into()
    } else {
        format!("Could not open {}: {error}", folder.display()).into()
    }
}

impl Render for Boards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match &self.page {
            Page::Board(canvas) => canvas.clone().into_any_element(),
            Page::Problem(problem) => self.render_problem(problem.clone(), cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_path(cx))
            .child(div().flex_1().min_h_0().child(page))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::prelude::v1::test;

    use gpui_kit::test::TestWindowExt;
    use tempfile::TempDir;

    use super::*;
    use crate::geometry::{Spot, View};

    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for file in fs::read_dir(from).unwrap() {
            let file = file.unwrap();
            let target = to.join(file.file_name());
            if file.path().is_dir() {
                copy(&file.path(), &target);
            } else {
                fs::copy(file.path(), target).unwrap();
            }
        }
    }

    fn open(cx: &mut TestAppContext) -> (TempDir, Entity<Boards>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let dir = tempfile::tempdir().unwrap();
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/Garden Party");
        copy(&example, dir.path());
        let root = dir.path().to_path_buf();
        let cards = board::read(&root).unwrap();
        let (boards, cx) = cx.add_window_view(|window, cx| Boards::new(root, cards, window, cx));
        cx.update(|window, cx| window.render_frame(cx));
        (dir, boards, cx)
    }

    fn grip(boards: &Entity<Boards>, name: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
        cx.update(|window, cx| window.render_frame(cx));
        boards.read_with(cx, |boards, cx| match &boards.page {
            Page::Board(canvas) => canvas.read(cx).grip(name),
            Page::Problem(problem) => panic!("{problem}"),
        })
    }

    fn double_click(boards: &Entity<Boards>, name: &str, cx: &mut VisualTestContext) {
        let position = grip(boards, name, cx);
        for click_count in [1, 2] {
            cx.simulate_event(MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            cx.simulate_event(MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
        }
    }

    fn enter(boards: &Entity<Boards>, name: &str, cx: &mut VisualTestContext) {
        double_click(boards, name, cx);
        settle(cx);
    }

    fn click_path(x: f32, cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.render_frame(cx));
        cx.simulate_click(point(px(x), px(22.)), Modifiers::default());
    }

    fn go_home(cx: &mut VisualTestContext) {
        click_path(54., cx);
    }

    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }

    fn drag(boards: &Entity<Boards>, name: &str, by: (f32, f32), cx: &mut VisualTestContext) {
        let from = grip(boards, name, cx);
        let to = from + point(px(by.0), px(by.1));
        cx.update(|window, cx| window.drag(from, to, cx));
    }

    fn path(boards: &Entity<Boards>, cx: &mut VisualTestContext) -> String {
        boards.read_with(cx, |boards, _| boards.path.join("/"))
    }

    fn problem(boards: &Entity<Boards>, cx: &mut VisualTestContext) -> Option<SharedString> {
        boards.read_with(cx, |boards, _| match &boards.page {
            Page::Problem(problem) => Some(problem.clone()),
            Page::Board(_) => None,
        })
    }

    fn shown(boards: &Entity<Boards>, cx: &mut VisualTestContext) -> (View, Vec<(String, Spot)>) {
        boards.read_with(cx, |boards, cx| match &boards.page {
            Page::Board(canvas) => canvas.read(cx).shown(),
            Page::Problem(problem) => panic!("{problem}"),
        })
    }

    fn spot(boards: &Entity<Boards>, name: &str, cx: &mut VisualTestContext) -> (f64, f64) {
        let (_, cards) = shown(boards, cx);
        let (_, spot) = cards.iter().find(|(card, _)| card == name).unwrap();
        (spot.x, spot.y)
    }

    fn names(boards: &Entity<Boards>, cx: &mut VisualTestContext) -> Vec<String> {
        let (_, cards) = shown(boards, cx);
        cards.into_iter().map(|(name, _)| name).collect()
    }

    fn write_position(folder: &Path, name: &str, x: i64) {
        let name = name.into();
        board::save_moves(folder, &[board::Move { name, x, y: 0 }]).unwrap();
    }

    #[gpui_kit::test]
    fn a_board_opens_and_home_is_as_it_was_left(cx: &mut TestAppContext) {
        let (_dir, boards, cx) = open(cx);
        let at = point(px(300.), px(300.));
        for control in [true, false] {
            cx.simulate_event(ScrollEvent {
                position: at,
                delta: ScrollDelta::Pixels(point(px(15.), px(-40.))),
                modifiers: Modifiers {
                    control,
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        let left = shown(&boards, cx);
        assert_ne!(left.0.zoom, 1.0);

        enter(&boards, "Menu", cx);
        assert_eq!(path(&boards, cx), "Menu");
        assert_eq!(names(&boards, cx), ["Drinks.md"]);

        go_home(cx);
        assert_eq!(path(&boards, cx), "");
        assert_eq!(shown(&boards, cx), left);
        settle(cx);
        assert_eq!(shown(&boards, cx), left);
    }

    #[gpui_kit::test]
    fn a_move_survives_leaving_at_once(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        let before = spot(&boards, "Welcome.md", cx);
        let moved = (before.0 + 60.0, before.1 + 25.0);
        for _ in 0..5 {
            drag(&boards, "Welcome.md", (12., 5.), cx);
        }
        double_click(&boards, "Menu", cx);
        for _ in 0..3 {
            settle(cx);
            go_home(cx);
            assert_eq!(spot(&boards, "Welcome.md", cx), moved);
            settle(cx);
            assert_eq!(spot(&boards, "Welcome.md", cx), moved);
            double_click(&boards, "Menu", cx);
        }
        assert_eq!(board::read(dir.path()).unwrap()[0].position, Some(moved));
    }

    fn arrive_late(
        dir: &TempDir,
        boards: &Entity<Boards>,
        between: impl FnOnce(&mut VisualTestContext),
        cx: &mut VisualTestContext,
    ) {
        let visit = boards.read_with(cx, |boards, cx| Visit {
            path: Vec::new(),
            folder: dir.path().into(),
            settled: boards.saver.read(cx).settled(dir.path()),
        });
        let cards = board::read(dir.path());
        between(cx);
        boards.update_in(cx, |boards, window, cx| {
            boards.arrive(visit, cards, window, cx);
        });
    }

    #[gpui_kit::test]
    fn an_older_read_never_moves_a_card_back(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        let before = spot(&boards, "Welcome.md", cx);
        let moved = |times: f64| (before.0 + 30.0 * times, before.1);
        let move_card = |cx: &mut VisualTestContext| {
            drag(&boards, "Welcome.md", (30., 0.), cx);
        };

        arrive_late(&dir, &boards, move_card, cx);
        assert_eq!(spot(&boards, "Welcome.md", cx), moved(1.0));

        let move_and_save = |cx: &mut VisualTestContext| {
            move_card(cx);
            settle(cx);
        };
        settle(cx);
        arrive_late(&dir, &boards, move_and_save, cx);
        assert_eq!(spot(&boards, "Welcome.md", cx), moved(2.0));

        move_card(cx);
        arrive_late(&dir, &boards, settle, cx);
        assert_eq!(spot(&boards, "Welcome.md", cx), moved(3.0));
    }

    #[gpui_kit::test]
    fn coming_back_shows_what_changed_on_disk(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        fs::write(dir.path().join("Loose.md"), "").unwrap();
        enter(&boards, "Menu", cx);
        write_position(dir.path(), "Welcome.md", 700);
        fs::remove_file(dir.path().join("Rain plan.md")).unwrap();
        go_home(cx);
        let view = shown(&boards, cx).0;
        settle(cx);

        assert_eq!(spot(&boards, "Welcome.md", cx), (700.0, 0.0));
        let names = names(&boards, cx);
        assert!(names.contains(&"Loose.md".into()) && !names.contains(&"Rain plan.md".into()));
        assert_eq!(shown(&boards, cx).0, view);

        let loose = spot(&boards, "Loose.md", cx);
        cx.simulate_event(ScrollEvent {
            position: point(px(300.), px(300.)),
            delta: ScrollDelta::Pixels(point(px(-90.), px(-30.))),
            ..Default::default()
        });
        enter(&boards, "Menu", cx);
        go_home(cx);
        settle(cx);
        assert_eq!(spot(&boards, "Loose.md", cx), loose);
    }

    #[gpui_kit::test]
    fn typing_is_saved_in_its_own_board(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        let menu = dir.path().join("Menu");
        fs::write(menu.join("Welcome.md"), "inner").unwrap();
        let outer = fs::read_to_string(dir.path().join("Welcome.md")).unwrap();
        enter(&boards, "Menu", cx);
        enter(&boards, "Welcome.md", cx);
        cx.simulate_input("new ");
        go_home(cx);
        enter(&boards, "Welcome.md", cx);
        cx.simulate_input("more ");
        assert!(!cx.simulate_close());
        cx.run_until_parked();

        let read = |folder: &Path| fs::read_to_string(folder.join("Welcome.md")).unwrap();
        let (typed_inside, typed_outside) = (read(&menu), read(dir.path()));
        assert!(typed_inside.contains("new ") && !typed_inside.contains("more "));
        assert!(typed_outside.contains("more ") && !typed_outside.contains("new "));
        assert_eq!(typed_inside.replace("new ", ""), "inner");
        assert_eq!(
            typed_outside.replace("more ", ""),
            outer.replace("\r\n", "\n")
        );
        assert!(cx.windows().is_empty());
    }

    #[gpui_kit::test]
    fn the_path_goes_back_to_any_level(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        let deep = dir.path().join("Menu/Música y luces/Año 1");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("Last.md"), "").unwrap();
        enter(&boards, "Menu", cx);
        enter(&boards, "Música y luces", cx);
        enter(&boards, "Año 1", cx);
        assert_eq!(path(&boards, cx), "Menu/Música y luces/Año 1");
        assert_eq!(names(&boards, cx), ["Last.md"]);

        click_path(120., cx);
        assert_eq!(path(&boards, cx), "Menu");
        go_home(cx);
        assert_eq!(path(&boards, cx), "");
    }

    #[gpui_kit::test]
    fn a_missing_board_offers_the_way_back(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        fs::remove_dir_all(dir.path().join("Menu")).unwrap();
        enter(&boards, "Menu", cx);
        assert_eq!(path(&boards, cx), "Menu");
        assert!(problem(&boards, cx).unwrap().contains("is gone"));

        cx.update(|window, cx| window.click("go-back", cx));
        settle(cx);
        assert_eq!(path(&boards, cx), "");
        assert!(!names(&boards, cx).contains(&"Menu".into()));
    }

    #[gpui_kit::test]
    fn a_visited_board_can_disappear_or_be_damaged(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        let layout = dir.path().join("Menu/board.json");
        enter(&boards, "Menu", cx);
        go_home(cx);
        fs::write(&layout, "{").unwrap();
        enter(&boards, "Menu", cx);
        assert!(problem(&boards, cx).unwrap().contains("damaged"));

        go_home(cx);
        fs::write(&layout, "{}").unwrap();
        enter(&boards, "Menu", cx);
        assert_eq!(names(&boards, cx), ["Drinks.md"]);

        go_home(cx);
        fs::remove_dir_all(dir.path().join("Menu")).unwrap();
        double_click(&boards, "Menu", cx);
        settle(cx);
        assert!(problem(&boards, cx).unwrap().contains("is gone"));
    }

    #[gpui_kit::test]
    fn opening_another_project_loses_nothing(cx: &mut TestAppContext) {
        let (dir, boards, cx) = open(cx);
        cx.update(|_, cx| windows::init(None, cx));
        let before = spot(&boards, "Rain plan.md", cx);
        drag(&boards, "Rain plan.md", (40., 0.), cx);
        enter(&boards, "Welcome.md", cx);
        cx.simulate_input("new ");
        cx.simulate_keystrokes(windows::OPEN_ANOTHER_KEY);
        settle(cx);
        assert_eq!(cx.windows().len(), 2);
        cx.simulate_input("more ");
        assert!(!cx.simulate_close());
        cx.run_until_parked();

        assert_eq!(cx.windows().len(), 1);
        let text = fs::read_to_string(dir.path().join("Welcome.md")).unwrap();
        assert!(text.contains("new more "));
        let cards = board::read(dir.path()).unwrap();
        let moved = cards.iter().find(|card| card.name == "Rain plan.md");
        assert_eq!(moved.unwrap().position, Some((before.0 + 40., before.1)));
    }

    #[gpui_kit::test]
    fn the_folder_button_opens_another_project(cx: &mut TestAppContext) {
        let (_dir, _, cx) = open(cx);
        cx.update(|_, cx| windows::init(None, cx));
        cx.update(|window, cx| window.click("open-another", cx));
        settle(cx);
        assert_eq!(cx.windows().len(), 2);
    }
}
