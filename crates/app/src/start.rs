use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::list::{List, ListDelegate, ListEvent, ListState};
use gpui_kit::component::{ActiveTheme, IndexPath};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::boards::{Boards, is_missing};
use crate::create::{Create, CreateEvent, pick_folder};
use crate::recent;
use crate::recent_list::RecentList;

pub struct Start {
    boards: Option<Entity<Boards>>,
    recent: Entity<ListState<RecentList>>,
    recent_file: Option<PathBuf>,
    opening: Option<Task<()>>,
    create: Option<Entity<Create>>,
    problem: Option<SharedString>,
}

impl Start {
    pub fn new(
        folder: Option<PathBuf>,
        recent_file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (folders, problem) = match recent_file.as_deref().map(recent::read) {
            Some(Err(error)) => {
                let problem = format!("Could not read the recent folders: {error}");
                (Vec::new(), Some(problem.into()))
            }
            Some(Ok(folders)) => (folders, None),
            None => (Vec::new(), None),
        };
        let list = RecentList::new(folders, cx.weak_entity());
        let recent = cx.new(|cx| ListState::new(list, window, cx).searchable(true));
        recent.update(cx, |list, cx| {
            list.set_selected_index(Some(IndexPath::default()), window, cx);
            list.focus(window, cx);
        });
        cx.subscribe_in(&recent, window, Self::on_list_event)
            .detach();
        let mut this = Self {
            boards: None,
            recent,
            recent_file,
            opening: None,
            create: None,
            problem,
        };
        this.find_missing(cx);
        if let Some(folder) = folder {
            this.open(folder, window, cx);
        }
        this
    }

    fn on_list_event(
        &mut self,
        list: &Entity<ListState<RecentList>>,
        event: &ListEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ListEvent::Confirm(index) => {
                if let Some(folder) = list.read(cx).delegate().path(*index) {
                    self.open(folder, window, cx);
                }
            }
            ListEvent::Cancel => list.update(cx, |list, cx| {
                list.set_selected_index(Some(IndexPath::default()), window, cx);
            }),
            _ => {}
        }
    }

    fn find_missing(&self, cx: &mut Context<Self>) {
        let folders: Vec<_> = self.recent.read(cx).delegate().paths().cloned().collect();
        for folder in folders {
            let looking = cx.background_spawn(async move {
                let is_missing = !folder.is_dir();
                (folder, is_missing)
            });
            cx.spawn(async move |this, cx| {
                let (folder, is_missing) = looking.await;
                let _ = this.update(cx, |this, cx| this.mark(&folder, is_missing, cx));
            })
            .detach();
        }
    }

    fn mark(&self, folder: &Path, is_missing: bool, cx: &mut Context<Self>) {
        self.recent.update(cx, |list, cx| {
            list.delegate_mut().mark(folder, is_missing);
            cx.notify();
        });
    }

    pub fn forget(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.recent.update(cx, |list, cx| {
            let index = list.selected_index().unwrap_or_default();
            let selected = list.delegate().path(index);
            list.delegate_mut().remove(folder);
            let last = list.delegate().items_count(0, cx).saturating_sub(1);
            let row = selected.and_then(|path| list.delegate().row(&path));
            let row = row.unwrap_or(index.row.min(last));
            list.set_selected_index(Some(IndexPath::default().row(row)), window, cx);
            cx.notify();
        });
        cx.notify();
        let Some(file) = self.recent_file.clone() else {
            return;
        };
        let folder = folder.to_path_buf();
        let removing = cx.background_spawn(async move { recent::remove(&file, &folder) });
        cx.spawn(async move |this, cx| {
            if let Err(error) = removing.await {
                let _ = this.update(cx, |this, cx| {
                    let problem = format!("Could not save the recent folders: {error}");
                    this.problem = Some(problem.into());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = pick_folder("Open", cx);
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            let _ = this.update_in(cx, |this, window, cx| match answer {
                Ok(Some(folder)) => this.open(folder, window, cx),
                Ok(None) => {}
                Err(problem) => {
                    this.problem = Some(problem);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn start_creating(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parent = dirs::document_dir().or_else(dirs::home_dir);
        let create = cx.new(|cx| Create::new(parent.unwrap_or_default(), window, cx));
        cx.subscribe_in(&create, window, |this, _, event, window, cx| {
            this.create = None;
            match event {
                CreateEvent::Created(folder) => this.open(folder.clone(), window, cx),
                CreateEvent::Cancelled => {
                    this.recent.update(cx, |list, cx| list.focus(window, cx));
                }
            }
            cx.notify();
        })
        .detach();
        self.create = Some(create);
        self.problem = None;
        cx.notify();
    }

    fn open(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let reading = cx.background_spawn(async move {
            let cards = board::read(&folder);
            (folder, cards)
        });
        self.problem = None;
        self.opening = Some(cx.spawn_in(window, async move |this, cx| {
            let (folder, cards) = reading.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match cards {
                    Ok(cards) => {
                        this.remember(folder.clone(), cx);
                        let boards = cx.new(|cx| Boards::new(folder, cards, window, cx));
                        this.boards = Some(boards);
                    }
                    Err(error) => {
                        let is_missing = is_missing(&error);
                        this.mark(&folder, is_missing, cx);
                        let folder = folder.display();
                        this.problem = Some(if is_missing {
                            format!(
                                "{folder} is missing. It may have been renamed, moved or deleted."
                            )
                            .into()
                        } else {
                            format!("Could not open {folder}: {error}").into()
                        });
                    }
                }
                cx.notify();
            });
        }));
    }

    fn remember(&self, folder: PathBuf, cx: &Context<Self>) {
        if let Some(file) = self.recent_file.clone() {
            cx.background_spawn(async move { recent::add(&file, &folder) })
                .detach_and_log_err(cx);
        }
    }
}

impl Start {
    fn render_welcome(cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(div().text_2xl().child("Mosa Native"))
            .child(
                Button::new("open-folder")
                    .primary()
                    .label("Open folder")
                    .on_click(cx.listener(|this, _, window, cx| this.choose(window, cx))),
            )
            .child(
                Button::new("create-folder")
                    .label("Create folder")
                    .on_click(cx.listener(|this, _, window, cx| this.start_creating(window, cx))),
            )
    }
}

impl Render for Start {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(boards) = &self.boards {
            return boards.clone().into_any_element();
        }
        let has_recent = !self.recent.read(cx).delegate().is_empty();
        let recent = has_recent.then(|| {
            div()
                .flex_none()
                .w(px(320.))
                .h_full()
                .border_r_1()
                .border_color(cx.theme().border)
                .child(List::new(&self.recent).search_placeholder("Search by name or path"))
        });
        let actions = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .p_8()
            .map(|actions| match &self.create {
                Some(create) => actions.child(create.clone()),
                None => actions.child(Self::render_welcome(cx)),
            })
            .children(self.problem.clone().map(|problem| {
                div()
                    .max_w(px(560.))
                    .text_center()
                    .text_color(cx.theme().danger)
                    .child(problem)
            }));
        div()
            .size_full()
            .flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .children(recent)
            .child(actions)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::prelude::v1::test;

    use gpui_kit::component::Root;
    use gpui_kit::test::TestWindowExt;
    use tempfile::TempDir;

    use super::*;

    const NAMES: [&str; 3] = ["Año 1", "Garden Party", "Story"];

    fn prepare() -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data/recent.json");
        for name in NAMES.iter().rev() {
            let folder = dir.path().join(name);
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("Note.md"), "text").unwrap();
            recent::add(&file, &folder).unwrap();
        }
        (dir, file)
    }

    fn start<'a>(
        folder: Option<PathBuf>,
        file: &Path,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Start>, &'a mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let file = file.to_path_buf();
        let mut start = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| Start::new(folder, Some(file), window, cx));
            start = Some(view.clone());
            Root::new(view, window, cx)
        });
        let start = start.unwrap();
        settle(cx);
        (start, cx)
    }

    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.render_frame(cx));
    }

    fn press(key: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.press(key, cx));
        settle(cx);
    }

    fn is_open(start: &Entity<Start>, cx: &mut VisualTestContext) -> bool {
        start.read_with(cx, |start, _| start.boards.is_some())
    }

    fn selected(start: &Entity<Start>, cx: &mut VisualTestContext) -> Option<String> {
        start.read_with(cx, |start, cx| {
            let list = start.recent.read(cx);
            let path = list.delegate().path(list.selected_index()?)?;
            Some(path.file_name()?.to_string_lossy().into_owned())
        })
    }

    fn rows(start: &Entity<Start>, cx: &mut VisualTestContext) -> usize {
        start.read_with(cx, |start, cx| {
            start.recent.read(cx).delegate().items_count(0, cx)
        })
    }

    fn click_remove(row: usize, cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.within(("folder", row)).click("remove", cx));
        settle(cx);
    }

    #[gpui_kit::test]
    fn the_last_folder_is_selected_and_enter_opens_it(cx: &mut TestAppContext) {
        let (dir, file) = prepare();
        let (start, cx) = start(None, &file, cx);
        assert_eq!(selected(&start, cx).unwrap(), "Año 1");
        press("down", cx);
        press("down", cx);
        press("up", cx);
        assert_eq!(selected(&start, cx).unwrap(), "Garden Party");
        assert!(!is_open(&start, cx));
        press("enter", cx);
        assert!(is_open(&start, cx));
        assert_eq!(recent::read(&file).unwrap()[0], dir.path().join(NAMES[1]));
    }

    #[gpui_kit::test]
    fn typing_filters_by_name_or_path(cx: &mut TestAppContext) {
        let (dir, file) = prepare();
        let (start, cx) = start(None, &file, cx);
        cx.simulate_input("aÑO");
        settle(cx);
        assert_eq!(
            (rows(&start, cx), selected(&start, cx).unwrap()),
            (1, "Año 1".into())
        );

        press("escape", cx);
        assert_eq!(selected(&start, cx).unwrap(), "Año 1");
        for _ in 0..3 {
            press("backspace", cx);
        }
        assert_eq!(rows(&start, cx), 3);
        let parent = dir
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        cx.simulate_input(&parent);
        settle(cx);
        assert_eq!(rows(&start, cx), 3);
        cx.simulate_input("nothing");
        settle(cx);
        assert_eq!(rows(&start, cx), 0);
        press("enter", cx);
        assert!(!is_open(&start, cx));
    }

    #[gpui_kit::test]
    fn removing_a_folder_leaves_its_files(cx: &mut TestAppContext) {
        let (dir, file) = prepare();
        let (start, cx) = start(None, &file, cx);
        press("down", cx);
        click_remove(0, cx);
        assert!(!is_open(&start, cx));
        assert_eq!(selected(&start, cx).unwrap(), "Garden Party");
        assert_eq!(recent::read(&file).unwrap().len(), 2);

        click_remove(0, cx);
        click_remove(0, cx);
        assert!(recent::read(&file).unwrap().is_empty());
        assert!(cx.update(|window, _| window.try_find("list-state").is_none()));
        for name in NAMES {
            let note = dir.path().join(name).join("Note.md");
            assert_eq!(fs::read_to_string(note).unwrap(), "text");
        }
    }

    #[gpui_kit::test]
    fn the_keyboard_reaches_the_remove_button(cx: &mut TestAppContext) {
        let (dir, file) = prepare();
        let (start, cx) = start(None, &file, cx);
        press("tab", cx);
        press("enter", cx);
        assert!(!is_open(&start, cx));
        let left = [NAMES[1], NAMES[2]].map(|name| dir.path().join(name));
        assert_eq!(recent::read(&file).unwrap(), left);
    }

    #[gpui_kit::test]
    fn a_missing_folder_stays_until_it_comes_back(cx: &mut TestAppContext) {
        let (dir, file) = prepare();
        let folder = dir.path().join(NAMES[0]);
        fs::rename(&folder, dir.path().join("Moved")).unwrap();
        let (start, cx) = start(None, &file, cx);
        let label = format!("Año 1, {}, missing", folder.display());
        cx.update(|window, _| {
            use gpui_kit::test::TestQueryExt;
            window.find_by_label(&label);
        });
        press("enter", cx);
        assert!(!is_open(&start, cx));
        let problem = start.read_with(cx, |start, _| start.problem.clone().unwrap());
        assert!(problem.contains("is missing"));
        assert_eq!(rows(&start, cx), 3);

        fs::rename(dir.path().join("Moved"), &folder).unwrap();
        press("enter", cx);
        assert!(is_open(&start, cx));
    }

    #[gpui_kit::test]
    fn a_folder_opens_directly_and_is_remembered(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data/recent.json");
        let folder = dir.path().join("Ideas");
        fs::create_dir(&folder).unwrap();
        let (start, cx) = start(Some(folder.clone()), &file, cx);
        assert!(is_open(&start, cx));
        assert_eq!(recent::read(&file).unwrap(), [folder]);
    }

    fn click(id: &'static str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.click(id, cx));
        settle(cx);
    }

    #[gpui_kit::test]
    fn a_new_folder_is_created_and_opened(cx: &mut TestAppContext) {
        let (dir, file) = prepare();
        let (start, cx) = start(None, &file, cx);
        click("create-folder", cx);
        press("escape", cx);
        assert!(start.read_with(cx, |start, _| start.create.is_none()));
        press("down", cx);
        assert_eq!(selected(&start, cx).unwrap(), "Garden Party");

        click("create-folder", cx);
        click("choose-location", cx);
        let parent = dir.path().to_path_buf();
        cx.simulate_path_prompt_response(|_| Some(vec![parent]));
        settle(cx);
        let before = fs::read_dir(dir.path()).unwrap().count();
        for name in ["", "a/b", "a:b", "..", "Story"] {
            cx.simulate_input(name);
            press("enter", cx);
            assert!(!is_open(&start, cx), "{name}");
            press("secondary-a", cx);
            press("backspace", cx);
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), before);
        assert!(dir.path().join("Story/Note.md").exists());

        cx.simulate_input(" Diseño de niveles ");
        click("create", cx);
        assert!(is_open(&start, cx));
        let folder = dir.path().join("Diseño de niveles");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        assert_eq!(recent::read(&file).unwrap()[0], folder);
    }
}
