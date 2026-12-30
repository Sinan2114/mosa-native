use board::{Contents, Copied, End, Error, Line, Parcel};
use gpui_kit::*;

use super::{Canvas, Placed};
use crate::boards::describe_left;
use crate::geometry::Spot;
use crate::history::{Doomed, Step};

const CARD_OFFSET: f64 = 30.0;
const LINE_OFFSET: f64 = 20.0;
const UNSORTED_STEP: f64 = 20.0;

pub(super) struct TakenLine {
    line: Line,
    loose: Line,
}

pub(super) struct Taken {
    cards: Vec<(String, Spot)>,
    lines: Vec<TakenLine>,
    corner: Option<Spot>,
}

impl Taken {
    fn parcel(&self, path: Vec<String>, corner: Spot, joins: impl Fn(&Line) -> bool) -> Parcel {
        let cards = self.cards.iter().map(|(name, from_corner)| {
            let spot = corner.moved(from_corner.x, from_corner.y);
            let spot = (spot.x.round() as i64, spot.y.round() as i64);
            (name.clone(), spot)
        });
        let start = self.corner.unwrap_or(corner);
        let lines = self.lines.iter().map(|TakenLine { line, loose }| {
            let chosen = if joins(line) { line } else { loose };
            shifted(chosen, corner.x - start.x, corner.y - start.y).rounded()
        });
        Parcel {
            path,
            cards: cards.collect(),
            lines: lines.collect(),
        }
    }
}

pub(super) fn shifted(line: &Line, dx: f64, dy: f64) -> Line {
    let mut line = line.clone();
    for end in line.ends_mut() {
        if let End::Loose { x, y } = end {
            let moved = Spot { x: *x, y: *y }.moved(dx, dy);
            (*x, *y) = (moved.x, moved.y);
        }
    }
    line
}

impl Canvas {
    fn taken(&self) -> Option<Taken> {
        let chosen: Vec<_> = self.selected_cards().collect();
        let comes = |end: &End| {
            let name = end.card();
            name.is_some_and(|name| chosen.iter().any(|card| card.name == name))
        };
        let own = self
            .chosen_lines()
            .filter(|line| !line.ends().into_iter().all(comes));
        let lines: Vec<_> = own
            .filter_map(|line| {
                let hits = line.ends().map(|end| !end.is_loose() && !comes(end));
                Some(TakenLine {
                    loose: self.loosened(line, hits)?,
                    line: line.clone(),
                })
            })
            .collect();
        if chosen.is_empty() && lines.is_empty() {
            return None;
        }
        let is_placed = |card: &&&Placed| !card.is_in_tray();
        let mut spots: Vec<_> = chosen.iter().filter(is_placed).map(|it| it.spot).collect();
        if chosen.is_empty() {
            let ends = lines.iter().flat_map(|it| it.loose.ends());
            spots.extend(ends.filter_map(|end| match end {
                End::Loose { x, y } => Some(Spot { x: *x, y: *y }),
                _ => None,
            }));
        }
        let corner = spots.into_iter().reduce(|a, b| Spot {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
        });
        let mut unsorted = 0.0;
        let cards = chosen.iter().map(|card| {
            let from_corner = match corner {
                Some(corner) if !card.is_in_tray() => card.spot.moved(-corner.x, -corner.y),
                _ => {
                    let step = unsorted * UNSORTED_STEP;
                    unsorted += 1.0;
                    Spot { x: step, y: step }
                }
            };
            (card.name.clone(), from_corner)
        });
        Some(Taken {
            cards: cards.collect(),
            lines,
            corner,
        })
    }

    fn can_join(&self, line: &Line) -> bool {
        line.ends().into_iter().all(|end| {
            end.card().is_none_or(|name| self.index_of(name).is_some())
                && end.column().is_none_or(|id| self.column(id).is_some())
        })
    }

    pub(super) fn duplicate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_drag(window, cx);
        let Some(taken) = self.taken() else {
            return self.warn_of_columns(cx);
        };
        let offset = if taken.cards.is_empty() {
            LINE_OFFSET
        } else {
            CARD_OFFSET
        };
        let middle = || self.view.to_canvas(self.on_canvas(self.center()));
        let corner = taken.corner.map(|corner| corner.moved(offset, offset));
        let parcel = taken.parcel(self.path(), corner.unwrap_or_else(middle), |line| {
            self.can_join(line)
        });
        self.copy_in(parcel, "duplicate", window, cx);
    }

    fn warn_of_columns(&mut self, cx: &mut Context<Self>) {
        if !self.selected_columns.is_empty() {
            self.warn("Columns can't be copied. Choose their cards.".into(), cx);
        }
    }

    fn copy_in(
        &mut self,
        parcel: Parcel,
        verb: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave(window, cx);
        self.notice = None;
        self.waits_for_new = true;
        let (root, folder) = (self.root.clone(), self.folder.clone());
        let (path, this) = (self.path(), cx.weak_entity());
        let work = move || {
            let copied = board::copy_cards(&root, &parcel, &path)?;
            Ok((copied, board::open(&folder)))
        };
        type Made = Result<(Copied, Result<Contents, Error>), Error>;
        let done = move |made: Made, window: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| {
                let step = match made {
                    Ok((Copied { cards, lines, left }, contents)) => {
                        this.show_new(&cards, &lines, contents, cx);
                        if let Some(problem) = describe_left(&left) {
                            this.warn(problem, cx);
                        }
                        Some(Step::Trash(Doomed {
                            cards,
                            lines,
                            ..Doomed::default()
                        }))
                    }
                    Err(error) => {
                        this.waits_for_new = false;
                        this.warn(format!("Couldn't {verb}: {error}"), cx);
                        None
                    }
                };
                this.finish(None, step, window, cx);
            });
        };
        self.history.start();
        self.saver
            .update(cx, |saver, cx| saver.run(work, done, window, cx));
        cx.notify();
    }

    fn show_new(
        &mut self,
        names: &[String],
        ids: &[String],
        contents: Result<Contents, Error>,
        cx: &mut Context<Self>,
    ) {
        match contents {
            Ok(Contents { cards, lines, .. }) => {
                let cards = cards.into_iter().filter(|it| names.contains(&it.name));
                self.cards.extend(cards.map(Placed::new));
                self.lines
                    .extend(lines.into_iter().filter(|it| ids.contains(&it.id)));
            }
            Err(error) => self.warn(format!("Couldn't read the board: {error}"), cx),
        }
        if std::mem::take(&mut self.waits_for_new) {
            self.selected = names.iter().cloned().collect();
            self.selected_lines = ids.iter().cloned().collect();
        }
    }
}
