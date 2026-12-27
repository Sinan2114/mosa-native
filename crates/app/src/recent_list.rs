use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::base::actions::Confirm;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::list::{ListDelegate, ListItem, ListState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, IconName, IndexPath, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::saver::board_name;
use crate::start::Start;

struct Folder {
    path: PathBuf,
    is_missing: bool,
}

pub struct RecentList {
    folders: Vec<Folder>,
    shown: Vec<usize>,
    query: String,
    start: WeakEntity<Start>,
}

impl RecentList {
    pub fn new(folders: Vec<PathBuf>, start: WeakEntity<Start>) -> Self {
        let new = |path| Folder {
            path,
            is_missing: false,
        };
        let mut this = Self {
            folders: folders.into_iter().map(new).collect(),
            shown: Vec::new(),
            query: String::new(),
            start,
        };
        this.filter();
        this
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }

    pub fn path(&self, index: IndexPath) -> Option<PathBuf> {
        Some(self.folder(index)?.path.clone())
    }

    pub fn row(&self, path: &Path) -> Option<usize> {
        let mut shown = self.shown.iter();
        shown.position(|index| self.folders[*index].path == path)
    }

    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.folders.iter().map(|folder| &folder.path)
    }

    pub fn mark(&mut self, path: &Path, is_missing: bool) {
        for folder in &mut self.folders {
            if folder.path == path {
                folder.is_missing = is_missing;
            }
        }
    }

    pub fn remove(&mut self, path: &Path) {
        self.folders.retain(|folder| folder.path != path);
        self.filter();
    }

    fn folder(&self, index: IndexPath) -> Option<&Folder> {
        self.folders.get(*self.shown.get(index.row)?)
    }

    fn filter(&mut self) {
        let matches = |folder: &Folder| {
            let path = folder.path.to_string_lossy().to_lowercase();
            path.contains(&self.query)
        };
        self.shown = (0..self.folders.len())
            .filter(|index| matches(&self.folders[*index]))
            .collect();
    }
}

impl ListDelegate for RecentList {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.shown.len()
    }

    fn perform_search(
        &mut self,
        query: &str,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        self.query = query.to_lowercase();
        self.filter();
        Task::ready(())
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
    }

    fn item_accessibility_label(&self, index: IndexPath, _: &App) -> Option<SharedString> {
        let folder = self.folder(index)?;
        let state = if folder.is_missing { ", missing" } else { "" };
        let name = board_name(&folder.path);
        Some(format!("{name}, {}{state}", folder.path.display()).into())
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div()
            .p_4()
            .text_center()
            .text_color(cx.theme().muted_foreground)
            .child("No folder matches")
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let folder = self.folder(index)?;
        let name = board_name(&folder.path).into_owned();
        let full_path: SharedString = folder.path.display().to_string().into();
        let remove = {
            let (start, path) = (self.start.clone(), folder.path.clone());
            Rc::new(move |window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                let _ = start.update(cx, |start, cx| start.forget(&path, window, cx));
            })
        };
        let remove = div()
            .on_action({
                let remove = remove.clone();
                move |_: &Confirm, window, cx| remove(window, cx)
            })
            .child(
                Button::new("remove")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip("Remove from the list")
                    .accessibility_label(format!("Remove {name} from the list"))
                    .on_click(move |_, window, cx| remove(window, cx)),
            );
        let missing = folder.is_missing.then(|| {
            div()
                .flex_none()
                .text_xs()
                .text_color(cx.theme().danger)
                .child("Missing")
        });
        let title = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().min_w_0().truncate().text_sm().child(name))
            .children(missing);
        let row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div().flex_1().min_w_0().child(title).child(
                    div()
                        .truncate()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(full_path.clone()),
                ),
            )
            .child(remove);
        let item = ListItem::new(("folder", index.row))
            .rounded(cx.theme().radius)
            .tooltip(move |window, cx| Tooltip::new(full_path.clone()).build(window, cx))
            .child(row);
        Some(item)
    }
}
