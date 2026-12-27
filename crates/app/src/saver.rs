use std::collections::BTreeMap;
use std::mem;
use std::path::PathBuf;
use std::time::Duration;

use board::Move;
use gpui_kit::*;

const RETRY: Duration = Duration::from_secs(1);

pub struct Saver {
    folder: PathBuf,
    waiting: BTreeMap<String, Move>,
    running: bool,
    closing: bool,
    problem: Option<SharedString>,
}

impl Saver {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            waiting: BTreeMap::new(),
            running: false,
            closing: false,
            problem: None,
        }
    }

    pub fn problem(&self) -> Option<SharedString> {
        self.problem.clone()
    }

    pub fn save(&mut self, moved: Move, window: &mut Window, cx: &mut Context<Self>) {
        self.waiting.insert(moved.name.clone(), moved);
        if mem::replace(&mut self.running, true) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            while let Ok((folder, moves)) = this.update(cx, |this, _| this.take()) {
                let (moves, result) = cx
                    .background_spawn(async move {
                        let result = board::save_moves(&folder, &moves);
                        (moves, result)
                    })
                    .await;
                let failed = result.is_err();
                let _ = this.update_in(cx, |this, window, cx| {
                    this.finish(moves, result, window, cx);
                });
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
        if self.closing && self.problem.is_some() {
            self.ask_to_close(window, cx);
        }
        !self.running
    }

    fn take(&mut self) -> (PathBuf, Vec<Move>) {
        let moves = mem::take(&mut self.waiting).into_values().collect();
        (self.folder.clone(), moves)
    }

    fn finish(
        &mut self,
        moves: Vec<Move>,
        result: Result<(), board::Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => {
                self.problem = None;
                self.running = !self.waiting.is_empty();
                if self.closing && !self.running {
                    window.remove_window();
                }
            }
            Err(error) => {
                for moved in moves {
                    self.waiting.entry(moved.name.clone()).or_insert(moved);
                }
                self.problem = Some(error.to_string().into());
                if self.closing {
                    self.ask_to_close(window, cx);
                }
            }
        }
        cx.notify();
    }

    fn ask_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.closing = false;
        let answer = window.prompt(
            PromptLevel::Warning,
            "Your last moves are not saved",
            self.problem.as_ref().map(SharedString::as_ref),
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
            saver.save(Move { name, x, y: 0 }, window, cx);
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
