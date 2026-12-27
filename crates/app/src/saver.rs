use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsStr;
use std::fmt;
use std::mem;
use std::path::{Path, PathBuf};
use std::time::Duration;

use board::{Error, Move, Note};
use gpui_kit::*;

const RETRY: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct File {
    pub folder: PathBuf,
    pub name: String,
}

impl fmt::Display for File {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}/{}", board_name(&self.folder), self.name)
    }
}

pub fn board_name(folder: &Path) -> Cow<'_, str> {
    folder
        .file_name()
        .map_or_else(|| folder.to_string_lossy(), OsStr::to_string_lossy)
}

type Moves = BTreeMap<String, Move>;

#[derive(Default)]
struct Changes {
    moves: BTreeMap<PathBuf, Moves>,
    texts: BTreeMap<File, String>,
}

impl Changes {
    fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.texts.is_empty()
    }
}

struct Job {
    moves: BTreeMap<PathBuf, Moves>,
    texts: Vec<(File, Option<Note>, String)>,
}

struct Outcome {
    moves: Vec<(PathBuf, Moves, Result<(), Error>)>,
    texts: Vec<(File, String, Result<Note, Error>)>,
}

impl Job {
    fn run(self) -> Outcome {
        let place = |(folder, moves): (PathBuf, Moves)| {
            let list: Vec<_> = moves.values().cloned().collect();
            let result = board::save_moves(&folder, &list);
            (folder, moves, result)
        };
        let save = |(file, before, text): (File, Option<Note>, String)| {
            let result = match before {
                Some(before) => board::save_note(&file.folder, &file.name, &before, &text),
                None => board::replace_note(&file.folder, &file.name, &text),
            };
            (file, text, result)
        };
        Outcome {
            moves: self.moves.into_iter().map(place).collect(),
            texts: self.texts.into_iter().map(save).collect(),
        }
    }
}

#[derive(Default)]
pub struct Saver {
    waiting: Changes,
    notes: HashMap<File, Note>,
    saving: HashSet<File>,
    moving: HashSet<PathBuf>,
    changes: u64,
    conflicts: BTreeMap<File, String>,
    running: bool,
    closing: bool,
    problem: Option<SharedString>,
}

impl Saver {
    pub fn problem(&self) -> Option<SharedString> {
        self.problem.clone()
    }

    pub fn conflict(&self) -> Option<&File> {
        self.conflicts.keys().next()
    }

    pub fn keep_mine(&mut self, file: &File, window: &mut Window, cx: &mut Context<Self>) {
        self.changes += 1;
        if let Some(text) = self.conflicts.remove(file) {
            self.notes.remove(file);
            self.waiting.texts.insert(file.clone(), text);
            self.start(window, cx);
            cx.notify();
        }
    }

    pub fn use_file(&mut self, file: File, note: Note, cx: &mut Context<Self>) {
        self.changes += 1;
        self.conflicts.remove(&file);
        self.notes.insert(file, note);
        cx.notify();
    }

    pub fn is_busy_with(&self, file: &File) -> bool {
        self.waiting.texts.contains_key(file)
            || self.saving.contains(file)
            || self.conflicts.contains_key(file)
    }

    pub fn settled(&self, folder: &Path) -> Option<u64> {
        let mut files = self
            .waiting
            .texts
            .keys()
            .chain(self.conflicts.keys())
            .chain(&self.saving);
        let busy = self.moving.contains(folder)
            || self.waiting.moves.contains_key(folder)
            || files.any(|file| file.folder == folder);
        (!busy).then_some(self.changes)
    }

    pub fn opened(&mut self, file: File, note: Note) {
        self.notes.insert(file, note);
    }

    pub fn save_text(
        &mut self,
        file: &File,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.changes += 1;
        if let Some(conflict) = self.conflicts.get_mut(file) {
            *conflict = text;
            return;
        }
        let saved = self.notes.get(file).map(Note::text);
        if !self.is_busy_with(file) && saved == Some(&text) {
            return;
        }
        self.waiting.texts.insert(file.clone(), text);
        self.start(window, cx);
    }

    pub fn save_move(
        &mut self,
        folder: &Path,
        moved: Move,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.changes += 1;
        let moves = self.waiting.moves.entry(folder.into()).or_default();
        moves.insert(moved.name.clone(), moved);
        self.start(window, cx);
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if mem::replace(&mut self.running, true) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(job) = this.update(cx, |this, _| this.take()) {
                let outcome = cx.background_spawn(async move { job.run() }).await;
                let failed = this
                    .update_in(cx, |this, window, cx| this.finish(outcome, window, cx))
                    .unwrap_or(false);
                if failed {
                    cx.background_executor().timer(RETRY).await;
                } else if !this.read_with(cx, |this, _| this.running).unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.closing = self.running;
        let asks = self.unsaved().is_some();
        if asks {
            self.ask_to_close(window, cx);
        }
        !self.running && !asks
    }

    fn unsaved(&self) -> Option<SharedString> {
        let conflict = || {
            let file = self.conflict()?;
            Some(format!("{file} was also changed by another program.").into())
        };
        self.problem().or_else(conflict)
    }

    fn take(&mut self) -> Job {
        let waiting = mem::take(&mut self.waiting);
        self.saving = waiting.texts.keys().cloned().collect();
        self.moving = waiting.moves.keys().cloned().collect();
        let texts = waiting.texts.into_iter().map(|(file, text)| {
            let before = self.notes.get(&file).cloned();
            (file, before, text)
        });
        Job {
            moves: waiting.moves,
            texts: texts.collect(),
        }
    }

    fn finish(&mut self, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.problem = None;
        self.saving.clear();
        self.moving.clear();
        for (folder, mut moves, result) in outcome.moves {
            if let Err(error) = result {
                self.problem = Some(format!("{}: {error}", board_name(&folder)).into());
                let waiting = self.waiting.moves.entry(folder).or_default();
                moves.append(waiting);
                *waiting = moves;
            }
        }
        for (file, text, result) in outcome.texts {
            match result {
                Ok(note) => {
                    self.notes.insert(file, note);
                }
                Err(Error::Changed) => {
                    let text = self.waiting.texts.remove(&file).unwrap_or(text);
                    self.conflicts.insert(file, text);
                }
                Err(error) => {
                    self.problem = Some(format!("{file}: {error}").into());
                    self.waiting.texts.entry(file).or_insert(text);
                }
            }
        }
        self.running = !self.waiting.is_empty();
        if self.closing {
            if self.unsaved().is_some() {
                self.ask_to_close(window, cx);
            } else if !self.running {
                window.remove_window();
            }
        }
        cx.notify();
        self.problem.is_some()
    }

    fn ask_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.closing = false;
        let answer = window.prompt(
            PromptLevel::Warning,
            "Your last changes are not saved",
            self.unsaved().as_ref().map(SharedString::as_ref),
            &["Keep open", "Close without saving"],
            cx,
        );
        cx.spawn_in(window, async move |_, cx| {
            if answer.await == Ok(1) {
                let _ = cx.update(|window, _| window.remove_window());
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::prelude::v1::test;

    use tempfile::TempDir;

    use super::*;

    struct Empty;

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    fn open(cx: &mut TestAppContext) -> (TempDir, Entity<Saver>, &mut VisualTestContext) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Note.md"), "").unwrap();
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        let saver = cx.new(|_| Saver::default());
        (dir, saver, cx)
    }

    fn file(folder: &Path) -> File {
        File {
            folder: folder.into(),
            name: "Note.md".into(),
        }
    }

    fn save(dir: &TempDir, saver: &Entity<Saver>, x: i64, cx: &mut VisualTestContext) {
        let name = "Note.md".into();
        saver.update_in(cx, |saver, window, cx| {
            saver.save_move(dir.path(), Move { name, x, y: 0 }, window, cx);
        });
    }

    fn saved(dir: &TempDir) -> Option<(f64, f64)> {
        board::read(dir.path()).unwrap()[0].position
    }

    #[gpui_kit::test]
    fn the_last_move_wins_and_closing_waits_for_it(cx: &mut TestAppContext) {
        let (dir, saver, cx) = open(cx);
        for x in 1..=5 {
            save(&dir, &saver, x, cx);
        }
        assert!(!saver.update_in(cx, |saver, window, cx| saver.close(window, cx)));

        cx.run_until_parked();

        assert_eq!(saved(&dir), Some((5.0, 0.0)));
        assert!(cx.windows().is_empty());
    }

    fn type_text(dir: &TempDir, saver: &Entity<Saver>, text: &str, cx: &mut VisualTestContext) {
        saver.update_in(cx, |saver, window, cx| {
            saver.save_text(&file(dir.path()), text.into(), window, cx);
        });
    }

    fn open_note(dir: &TempDir, saver: &Entity<Saver>, cx: &mut VisualTestContext) {
        let note = board::read_note(dir.path(), "Note.md").unwrap();
        saver.update(cx, |saver, _| saver.opened(file(dir.path()), note));
    }

    fn written(dir: &TempDir) -> String {
        fs::read_to_string(dir.path().join("Note.md")).unwrap()
    }

    #[gpui_kit::test]
    fn the_last_text_wins_and_closing_waits_for_it(cx: &mut TestAppContext) {
        let (dir, saver, cx) = open(cx);
        open_note(&dir, &saver, cx);
        for text in ["o", "on", "one"] {
            type_text(&dir, &saver, text, cx);
        }
        cx.run_until_parked();
        assert_eq!(written(&dir), "one");

        type_text(&dir, &saver, "one two", cx);
        save(&dir, &saver, 3, cx);
        assert!(!saver.update_in(cx, |saver, window, cx| saver.close(window, cx)));
        cx.run_until_parked();

        assert_eq!(written(&dir), "one two");
        assert_eq!(saved(&dir), Some((3.0, 0.0)));
        assert!(cx.windows().is_empty());
    }

    #[gpui_kit::test]
    fn a_conflict_keeps_both_versions(cx: &mut TestAppContext) {
        let (dir, saver, cx) = open(cx);
        open_note(&dir, &saver, cx);
        fs::write(dir.path().join("Note.md"), "theirs").unwrap();
        type_text(&dir, &saver, "mine", cx);
        save(&dir, &saver, 7, cx);
        cx.run_until_parked();
        type_text(&dir, &saver, "mine, longer", cx);
        cx.run_until_parked();

        assert_eq!(written(&dir), "theirs");
        assert_eq!(saved(&dir), Some((7.0, 0.0)));
        saver.read_with(cx, |saver, _| {
            assert_eq!(saver.conflicts[&file(dir.path())], "mine, longer");
        });
        assert!(!saver.update_in(cx, |saver, window, cx| saver.close(window, cx)));
        cx.simulate_prompt_answer("Close without saving");
        cx.run_until_parked();
        assert!(cx.windows().is_empty());
    }

    #[gpui_kit::test]
    fn a_failed_save_is_reported_and_tried_again(cx: &mut TestAppContext) {
        let (dir, saver, cx) = open(cx);
        let layout = dir.path().join("board.json");
        fs::write(&layout, "{ \"cards\": [").unwrap();
        save(&dir, &saver, 7, cx);
        cx.run_until_parked();
        assert!(saver.read_with(cx, |saver, _| saver.problem().is_some()));

        assert!(!saver.update_in(cx, |saver, window, cx| saver.close(window, cx)));
        cx.run_until_parked();
        cx.simulate_prompt_answer("Keep open");
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1);

        fs::write(&layout, "{}").unwrap();
        cx.executor().advance_clock(RETRY);
        cx.run_until_parked();

        assert_eq!(saved(&dir), Some((7.0, 0.0)));
        assert!(saver.read_with(cx, |saver, _| saver.problem().is_none()));
        assert!(saver.update_in(cx, |saver, window, cx| saver.close(window, cx)));
    }

    #[gpui_kit::test]
    fn boards_are_saved_apart_and_closing_waits_for_all(cx: &mut TestAppContext) {
        let (dir, saver, cx) = open(cx);
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("Note.md"), "").unwrap();
        let broken = tempfile::tempdir().unwrap();
        fs::write(broken.path().join("board.json"), "{").unwrap();
        for (dir, text, x) in [(&dir, "one", 1), (&other, "two", 2)] {
            open_note(dir, &saver, cx);
            type_text(dir, &saver, text, cx);
            save(dir, &saver, x, cx);
        }
        save(&broken, &saver, 3, cx);
        assert!(!saver.update_in(cx, |saver, window, cx| saver.close(window, cx)));
        cx.run_until_parked();

        assert_eq!(
            (written(&dir), saved(&dir)),
            ("one".into(), Some((1.0, 0.0)))
        );
        assert_eq!(
            (written(&other), saved(&other)),
            ("two".into(), Some((2.0, 0.0)))
        );
        assert_eq!(cx.windows().len(), 1);
        cx.simulate_prompt_answer("Close without saving");
        cx.run_until_parked();
        assert!(cx.windows().is_empty());
    }
}
