use gpui_kit::*;
use note::{Link, Pos, Strip};

use super::{HAIR, Inks, Laid, Page, Print, Setting, Sheet};

const CARET: Pixels = px(1.5);
const LINE_END: f64 = 4.0;

#[derive(Clone, Copy)]
pub struct Marks {
    pub from: Pos,
    pub to: Pos,
    pub caret: Option<Pos>,
    pub composed: Option<(Pos, Pos)>,
    pub selection: Option<Hsla>,
}

impl Laid {
    fn height(&self) -> Pixels {
        let line = self.line.as_ref();
        let height = line.map_or(self.row, |line| line.size(self.row).height);
        height.max(self.row)
    }

    fn spot(&self, strip: &Strip, at: usize) -> Point<Pixels> {
        let chars = strip.chars.iter().take(at);
        let byte = chars.map(|char| char.shown.len_utf8()).sum();
        let line = self.line.as_ref();
        let inside = line.and_then(|line| line.position_for_index(byte, self.row));
        self.at + inside.unwrap_or_default()
    }

    fn rows(&self, strip: &Strip, start: usize, end: usize) -> Vec<Bounds<Pixels>> {
        let (a, b) = (self.spot(strip, start), self.spot(strip, end));
        let width = self.line.as_ref().map_or(px(0.), |line| line.width());
        let mut rows = Vec::new();
        let mut y = a.y;
        while y <= b.y {
            let left = if y == a.y { a.x } else { self.at.x };
            let right = if y == b.y { b.x } else { self.at.x + width };
            let corner = point(right.max(left), y + self.row);
            rows.push(Bounds::from_corners(point(left, y), corner));
            y += self.row;
        }
        rows
    }

    fn hit(&self, strip: &Strip, to: Point<Pixels>) -> usize {
        let Some(line) = &self.line else { return 0 };
        let inside = to - self.at;
        let inside = point(
            inside.x.max(px(0.)),
            inside.y.clamp(px(0.), self.height() - HAIR),
        );
        let (Ok(byte) | Err(byte)) = line.closest_index_for_position(inside, self.row);
        let mut seen = 0;
        let mut chars = strip.chars.iter();
        let found = chars.position(|char| {
            seen += char.shown.len_utf8();
            seen > byte
        });
        found.unwrap_or(strip.chars.len())
    }
}

impl Page {
    pub fn refresh(&self, print: Print, window: &mut Window, cx: &App) {
        let setting = self.sheet().setting.clone();
        if let Some(setting) = setting {
            self.lay(print, setting, window, cx);
        }
    }

    pub fn height(&self) -> Pixels {
        self.sheet().height
    }

    fn spot(&self, sheet: &Sheet, pos: Pos) -> Option<(Point<Pixels>, Pixels)> {
        let strip = self.document.strips().get(pos.strip)?;
        let laid = sheet.laid.get(pos.strip)?;
        Some((laid.spot(strip, pos.at), laid.row))
    }

    pub fn caret(&self, pos: Pos) -> Option<Bounds<Pixels>> {
        let sheet = self.sheet();
        let (spot, row) = self.spot(&sheet, pos)?;
        Some(Bounds::new(sheet.origin + spot, size(CARET, row)))
    }

    pub fn task_strip_at(&self, at: Point<Pixels>) -> Option<usize> {
        let mut boxes = self.checkboxes().into_iter();
        Some(boxes.find(|(_, area)| area.contains(&at))?.0)
    }

    pub(super) fn links(&self) -> Vec<(Link, Bounds<Pixels>)> {
        let sheet = self.sheet();
        let mut found = Vec::new();
        for (strip, laid) in self.document.strips().iter().zip(&sheet.laid) {
            let mut start = 0;
            for run in strip.chars.chunk_by(|a, b| a.look.link == b.look.link) {
                let end = start + run.len();
                if let Some(link) = &run[0].look.link {
                    let rows = laid.rows(strip, start, end).into_iter();
                    found.extend(rows.map(|row| (link.clone(), row + sheet.origin)));
                }
                start = end;
            }
        }
        found
    }

    pub fn link_at(&self, at: Point<Pixels>) -> Option<Link> {
        let mut links = self.links().into_iter();
        Some(links.find(|(_, area)| area.contains(&at))?.0)
    }

    pub fn hit(&self, at: Point<Pixels>) -> Pos {
        let sheet = self.sheet();
        self.hit_inside(&sheet, at - sheet.origin)
    }

    fn hit_inside(&self, sheet: &Sheet, to: Point<Pixels>) -> Pos {
        let far = |from: Pixels, until: Pixels, at: Pixels| {
            f32::from((from - at).max(at - until).max(px(0.)))
        };
        let mut best = (0, (f32::MAX, f32::MAX));
        for (index, laid) in sheet.laid.iter().enumerate() {
            let bottom = laid.area.bottom().max(laid.at.y + laid.row);
            let top = laid.area.top().min(laid.at.y);
            let distance = (
                far(top, bottom - px(0.01), to.y),
                far(laid.area.left(), laid.area.right(), to.x),
            );
            if distance < best.1 {
                best = (index, distance);
            }
        }
        let strips = self.document.strips().iter().zip(&sheet.laid);
        let found = strips.skip(best.0).map(|(strip, laid)| laid.hit(strip, to));
        Pos::new(best.0, found.take(1).sum())
    }

    pub fn row_above_or_below(
        &self,
        from: Pos,
        goal: Option<Pixels>,
        is_down: bool,
    ) -> Option<(Option<Pos>, Pixels)> {
        let sheet = self.sheet();
        let laid = sheet.laid.get(from.strip)?;
        let (spot, row) = self.spot(&sheet, from)?;
        let goal = goal.unwrap_or(spot.x);
        let bottom = spot.y + row;
        let is_first = spot.y <= laid.at.y;
        let is_last = bottom >= laid.at.y + laid.height() - HAIR;
        if !(if is_down { is_last } else { is_first }) {
            let y = if is_down {
                bottom + row / 2.
            } else {
                spot.y - row / 2.
            };
            return Some((Some(self.hit_inside(&sheet, point(goal, y))), goal));
        }
        let edge = if is_down {
            laid.area.bottom().max(bottom)
        } else {
            laid.area.top().min(spot.y)
        };
        let lines = sheet.laid.iter().map(|other| {
            if is_down {
                other.at.y
            } else {
                other.at.y + other.height()
            }
        });
        let y = if is_down {
            let below = lines.filter(|top| *top >= edge - HAIR);
            below.reduce(Pixels::min).map(|top| top + HAIR)
        } else {
            let above = lines.filter(|bottom| *bottom <= edge + HAIR);
            above.reduce(Pixels::max).map(|bottom| bottom - HAIR)
        };
        let to = y.map(|y| self.hit_inside(&sheet, point(goal, y)));
        Some((to.filter(|to| to.strip != from.strip), goal))
    }

    pub fn row_edge(&self, from: Pos, is_end: bool) -> Option<Pos> {
        let sheet = self.sheet();
        let strip = self.document.strips().get(from.strip)?;
        let laid = sheet.laid.get(from.strip)?;
        let (spot, row) = self.spot(&sheet, from)?;
        let x = if is_end {
            laid.area.right() + laid.area.size.width
        } else {
            laid.at.x
        };
        let mut at = laid.hit(strip, point(x, spot.y + row / 2.));
        if is_end && at > 0 && laid.spot(strip, at).y > spot.y + HAIR {
            at -= 1;
        }
        Some(Pos::new(from.strip, at))
    }
}

impl Marks {
    pub(super) fn paint_selection(
        &self,
        (index, strip, laid): (usize, &Strip, &Laid),
        setting: &Setting,
        origin: Point<Pixels>,
        window: &mut Window,
    ) {
        let (from, to) = (self.from, self.to);
        if from == to || index < from.strip || index > to.strip {
            return;
        }
        let len = strip.chars.len();
        let start = if index == from.strip { from.at } else { 0 };
        let end = if index == to.strip { to.at } else { len };
        let goes_on = if index < to.strip {
            LINE_END * setting.zoom
        } else {
            0.0
        };
        let ink = setting.inks.on(strip).opacity(0.25);
        let ink = self.selection.unwrap_or(ink);
        let mut rows = laid.rows(strip, start, end);
        if let Some(last) = rows.last_mut() {
            last.size.width += px(goes_on as f32);
        }
        for row in rows {
            window.paint_quad(fill(row + origin, ink));
        }
    }

    pub(super) fn paint_caret(&self, page: &Page, sheet: &Sheet, inks: &Inks, window: &mut Window) {
        let ink = |pos: Pos| inks.on(&page.document.strips()[pos.strip]);
        if let Some((from, to)) = self.composed
            && let (Some((a, row)), Some((b, _))) = (page.spot(sheet, from), page.spot(sheet, to))
        {
            let (low, high) = (point(px(0.), row), point(px(0.), row - HAIR));
            let line = Bounds::from_corners(a + high, b + low);
            window.paint_quad(fill(line + sheet.origin, ink(from)));
        }
        if let Some(caret) = self.caret
            && let Some((spot, row)) = page.spot(sheet, caret)
        {
            let area = Bounds::new(sheet.origin + spot, size(CARET, row));
            window.paint_quad(fill(area, ink(caret)));
        }
    }
}
