use std::collections::{BTreeMap, HashMap, HashSet};
use std::mem;
use std::path::{Path, PathBuf};
use std::time::Duration;

use board::{Error, Move, Note};
use gpui_kit::*;

const RETRY: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Changes {
    moves: BTreeMap<String, Move>,
    texts: BTreeMap<String, String>,
}

impl Changes {
    fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.texts.is_empty()
    }
}

struct Job {
    folder: PathBuf,
    moves: Vec<Move>,
    texts: Vec<(String, Option<Note>, String)>,
}

struct Outcome {
    moves: (Vec<Move>, Result<(), Error>),
    texts: Vec<(String, String, Result<Note, Error>)>,
}

impl Job {
    fn run(self) -> Outcome {
        let folder: &Path = &self.folder;
        let moved = if self.moves.is_empty() {
            Ok(())
        } else {
            board::save_moves(folder, &self.moves)
        };
        let save = |(name, before, text): (String, Option<Note>, String)| {
            let result = match before {
                Some(before) => board::save_note(folder, &name, &before, &text),
                None => board::replace_note(folder, &name, &text),
            };
            (name, text, result)
        };
        Outcome {
            texts: self.texts.into_iter().map(save).collect(),
            moves: (self.moves, moved),
        }
    }
}

pub struct Saver {
    folder: PathBuf,
    waiting: Changes,
    notes: HashMap<String, Note>,
    saving: HashSet<String>,
    conflicts: BTreeMap<String, String>,
    running: bool,
    closing: bool,
    problem: Option<SharedString>,
}

impl Saver {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            waiting: Changes::default(),
            notes: HashMap::new(),
            saving: HashSet::new(),
            conflicts: BTreeMap::new(),
            running: false,
            closing: false,
            problem: None,
        }
    }

    pub fn problem(&self) -> Option<SharedString> {
        self.problem.clone()
    }

    pub fn conflict(&self) -> Option<&String> {
        self.conflicts.keys().next()
    }

    pub fn keep_mine(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.conflicts.remove(name) {
            self.notes.remove(name);
            self.waiting.texts.insert(name.into(), text);
            self.start(window, cx);
            cx.notify();
        }
    }

    pub fn use_file(&mut self, name: String, note: Note, cx: &mut Context<Self>) {
        self.conflicts.remove(&name);
        self.notes.insert(name, note);
        cx.notify();
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn is_busy_with(&self, name: &str) -> bool {
        self.waiting.texts.contains_key(name)
            || self.saving.contains(name)
            || self.conflicts.contains_key(name)
    }

    pub fn opened(&mut self, name: String, note: Note) {
        self.notes.insert(name, note);
    }

    pub fn save_text(
        &mut self,
        name: &str,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(conflict) = self.conflicts.get_mut(name) {
            *conflict = text;
            return;
        }
        let saved = self.notes.get(name).map(Note::text);
        if !self.is_busy_with(name) && saved == Some(&text) {
            return;
        }
        self.waiting.texts.insert(name.into(), text);
        self.start(window, cx);
    }

    pub fn save_move(&mut self, moved: Move, window: &mut Window, cx: &mut Context<Self>) {
        self.waiting.moves.insert(moved.name.clone(), moved);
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
            let name = self.conflict()?;
            Some(format!("{name} was also changed by another program.").into())
        };
        self.problem().or_else(conflict)
    }

    fn take(&mut self) -> Job {
        let waiting = mem::take(&mut self.waiting);
        self.saving = waiting.texts.keys().cloned().collect();
        let texts = waiting.texts.into_iter().map(|(name, text)| {
            let before = self.notes.get(&name).cloned();
            (name, before, text)
        });
        Job {
            folder: self.folder.clone(),
            moves: waiting.moves.into_values().collect(),
            texts: texts.collect(),
        }
    }

    fn finish(&mut self, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.problem = None;
        self.saving.clear();
        let (moves, moved) = outcome.moves;
        if let Err(error) = moved {
            self.problem = Some(error.to_string().into());
            for moved in moves {
                let name = moved.name.clone();
                self.waiting.moves.entry(name).or_insert(moved);
            }
        }
        for (name, text, result) in outcome.texts {
            match result {
                Ok(note) => {
                    self.notes.insert(name, note);
                }
                Err(Error::Changed) => {
                    let text = self.waiting.texts.remove(&name).unwrap_or(text);
                    self.conflicts.insert(name, text);
                }
                Err(error) => {
                    self.problem = Some(format!("{name}: {error}").into());
                    self.waiting.texts.entry(name).or_insert(text);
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
        let saver = cx.new(|_| Saver::new(dir.path().into()));
        (dir, saver, cx)
    }

    fn save(saver: &Entity<Saver>, x: i64, cx: &mut VisualTestContext) {
        let name = "Note.md".into();
        saver.update_in(cx, |saver, window, cx| {
            saver.save_move(Move { name, x, y: 0 }, window, cx);
        });
    }

    fn saved(dir: &TempDir) -> Option<(f64, f64)> {
        board::read(dir.path()).unwrap()[0].position
    }

    #[gpui_kit::test]
    fn the_last_move_wins_and_closing_waits_for_it(cx: &mut TestAppContext) {
        let (dir, saver, cx) = open(cx);
        for x in 1..=5 {
            save(&saver, x, cx);
        }
        assert!(!saver.update_in(cx, |saver, window, cx| saver.close(window, cx)));

        cx.run_until_parked();

        assert_eq!(saved(&dir), Some((5.0, 0.0)));
        assert!(cx.windows().is_empty());
    }

    fn type_text(saver: &Entity<Saver>, text: &str, cx: &mut VisualTestContext) {
        saver.update_in(cx, |saver, window, cx| {
            saver.save_text("Note.md", text.into(), window, cx);
        });
    }

    fn open_note(dir: &TempDir, saver: &Entity<Saver>, cx: &mut VisualTestContext) {
        let note = board::read_note(dir.path(), "Note.md").unwrap();
        saver.update(cx, |saver, _| saver.opened("Note.md".into(), note));
    }

    fn written(dir: &TempDir) -> String {
        fs::read_to_string(dir.path().join("Note.md")).unwrap()
    }

    #[gpui_kit::test]
    fn the_last_text_wins_and_closing_waits_for_it(cx: &mut TestAppContext) {
        let (dir, saver, cx) = open(cx);
        open_note(&dir, &saver, cx);
        for text in ["o", "on", "one"] {
            type_text(&saver, text, cx);
        }
        cx.run_until_parked();
        assert_eq!(written(&dir), "one");

        type_text(&saver, "one two", cx);
        save(&saver, 3, cx);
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
        type_text(&saver, "mine", cx);
        save(&saver, 7, cx);
        cx.run_until_parked();
        type_text(&saver, "mine, longer", cx);
        cx.run_until_parked();

        assert_eq!(written(&dir), "theirs");
        assert_eq!(saved(&dir), Some((7.0, 0.0)));
        saver.read_with(cx, |saver, _| {
            assert_eq!(saver.conflicts["Note.md"], "mine, longer");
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
        save(&saver, 7, cx);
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
}
