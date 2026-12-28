use std::collections::VecDeque;

use board::{CoverFile, Line, LineChange, Place, Removed, Shift};

use crate::geometry::Spot;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Undo,
    Redo,
}

#[derive(Clone, PartialEq)]
pub struct Seat {
    pub spot: Spot,
    pub place: Place,
}

#[derive(Clone)]
pub struct Moved {
    pub name: String,
    pub from: Seat,
    pub to: Seat,
}

impl Moved {
    pub fn back(self) -> Self {
        Self {
            name: self.name,
            from: self.to,
            to: self.from,
        }
    }

    pub fn shift(&self) -> Shift {
        Shift {
            name: self.name.clone(),
            from: self.from.place.clone(),
            to: self.to.place.clone(),
        }
    }
}

pub struct Gone {
    pub name: String,
    pub removed: Removed,
    pub spot: Spot,
}

#[derive(Clone)]
pub struct Dyed {
    pub name: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone)]
pub struct Covered {
    pub name: String,
    pub from: Vec<CoverFile>,
    pub to: Vec<CoverFile>,
}

pub enum Step {
    Move(Vec<Moved>, Vec<LineChange>),
    Rename { from: String, to: String },
    Swatch(Dyed),
    Cover(Vec<Covered>),
    Trash(Vec<String>),
    Restore(Vec<Gone>),
}

#[derive(Default)]
pub struct History {
    past: Vec<Step>,
    future: Vec<Step>,
    busy: usize,
    taken_at: usize,
    waiting: VecDeque<Way>,
}

impl History {
    pub fn record(&mut self, step: Step) {
        self.past.push(step);
        self.future.clear();
    }

    pub fn start(&mut self) {
        self.busy += 1;
    }

    pub fn take(&mut self, way: Way) -> Option<Step> {
        if self.busy > 0 {
            self.waiting.push_back(way);
            return None;
        }
        let step = self.steps(way).pop();
        self.taken_at = self.past.len();
        step
    }

    pub fn finish(&mut self, way: Option<Way>, step: Option<Step>) {
        self.busy -= 1;
        match (way, step) {
            (_, None) => {}
            (None, Some(step)) => self.record(step),
            (Some(Way::Undo), Some(step)) => {
                if self.past.len() <= self.taken_at {
                    self.future.push(step);
                }
            }
            (Some(Way::Redo), Some(step)) => {
                let index = self.taken_at.min(self.past.len());
                self.past.insert(index, step);
            }
        }
    }

    pub fn keep(&mut self, way: Way, step: Step) {
        self.steps(way).push(step);
    }

    pub fn renamed(&mut self, way: Way, from: &str, to: &str) {
        let follow = |name: &mut String| {
            if name == from {
                *name = to.into();
            }
        };
        for step in self.steps(way).iter_mut().rev() {
            match step {
                Step::Move(moved, lines) => {
                    moved.iter_mut().for_each(|moved| follow(&mut moved.name));
                    let lines = lines.iter_mut().flat_map(|it| [&mut it.from, &mut it.to]);
                    let ends = lines.flatten().flat_map(Line::ends_mut);
                    ends.for_each(|end| end.rename(from, to));
                }
                Step::Trash(names) => names.iter_mut().for_each(follow),
                Step::Cover(covered) => covered.iter_mut().for_each(|it| follow(&mut it.name)),
                Step::Swatch(dyed) => follow(&mut dyed.name),
                Step::Restore(_) => {}
                Step::Rename { from: name, .. } => {
                    if name == from {
                        *name = to.into();
                        return;
                    }
                }
            }
        }
    }

    pub fn next(&mut self) -> Option<Way> {
        if self.busy > 0 {
            return None;
        }
        self.waiting.pop_front()
    }

    pub fn can(&self, way: Way) -> bool {
        let steps = match way {
            Way::Undo => &self.past,
            Way::Redo => &self.future,
        };
        !steps.is_empty()
    }

    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
        self.waiting.clear();
    }

    fn steps(&mut self, way: Way) -> &mut Vec<Step> {
        match way {
            Way::Undo => &mut self.past,
            Way::Redo => &mut self.future,
        }
    }
}
