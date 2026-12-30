use std::ops::Range;

use crate::document::{Place, Table, segments};
use crate::edit::{Edit, Part, Pos};

fn row_of(cols: usize) -> String {
    format!("|{}", "  |".repeat(cols))
}

impl Edit {
    fn table_here(&self) -> Option<(Place, Table)> {
        let place = self.strip().cell()?;
        Some((place, self.document.tables[place.table].clone()))
    }

    fn lines_of(&self, table: &Table) -> Vec<Range<usize>> {
        let mut lines: Vec<Range<usize>> = self.document.strips[table.strips.clone()]
            .iter()
            .map(|strip| strip.lead..strip.line.end)
            .collect();
        lines.dedup();
        lines
    }

    fn go_to_cell(&mut self, table: usize, row: usize, col: usize) {
        let Some(table) = self.document.tables.get(table) else {
            return;
        };
        let strips = table.strips.clone();
        let wanted = strips.clone().rev().find(|strip| {
            let place = self.document.strips[*strip].cell();
            place.is_some_and(|place| place.row <= row && place.col <= col)
        });
        self.go_to(Pos::new(wanted.unwrap_or(strips.start), 0));
    }

    pub fn can_insert_table(&self) -> bool {
        self.can_insert_block()
    }

    pub fn insert_table(&mut self) {
        if !self.can_insert_block() {
            return;
        }
        self.remember();
        let row = row_of(3);
        let start = self.insert_block(&[&row, "| --- | --- | --- |", &row]);
        let (strip, _) = self.document.place_of(start + 2);
        self.go_to(Pos::new(strip, 0));
    }

    pub fn add_row(&mut self) {
        let Some((place, table)) = self.table_here() else {
            return;
        };
        self.remember();
        let strip = self.strip();
        let end = if place.row == 0 {
            table.rule.end
        } else {
            strip.line.end
        };
        let row = format!("\n{}{}", strip.quote_mark(), row_of(table.cols));
        self.replace(vec![(end..end, row)]);
        self.go_to_cell(place.table, place.row + 1, 0);
    }

    pub fn add_column(&mut self) {
        let Some((place, table)) = self.table_here() else {
            return;
        };
        self.remember();
        let source = &self.document.source;
        let mut parts: Vec<Part> = Vec::new();
        for (line, text) in self
            .lines_of(&table)
            .into_iter()
            .map(|line| (line, "  "))
            .chain([(table.rule.clone(), " --- ")])
        {
            let cells = segments(&source[line.clone()], line.start);
            if let Some(cell) = cells.get(place.col) {
                parts.push((cell.end..cell.end, format!("|{text}")));
            }
        }
        self.replace(parts);
        self.go_to_cell(place.table, place.row, place.col + 1);
    }

    fn delete_table(&mut self, table: &Table) {
        let start = table.range.start;
        self.replace_and_go(vec![(table.range.clone(), String::new())], start);
    }

    pub fn delete_row(&mut self) {
        let Some((place, table)) = self.table_here() else {
            return;
        };
        self.remember();
        let lines = self.lines_of(&table);
        if lines.len() < 2 {
            self.delete_table(&table);
            return;
        }
        let source = &self.document.source;
        let mut parts: Vec<Part> = Vec::new();
        let gone = if place.row == 0 {
            let next = source[lines[1].clone()].to_string();
            parts.push((lines[0].clone(), next));
            &lines[1]
        } else {
            &lines[place.row]
        };
        let start = source[..gone.start].rfind('\n').unwrap_or(gone.start);
        parts.push((start..gone.end, String::new()));
        self.replace(parts);
        self.go_to_cell(place.table, place.row, place.col);
    }

    pub fn delete_column(&mut self) {
        let Some((place, table)) = self.table_here() else {
            return;
        };
        self.remember();
        if table.cols < 2 {
            self.delete_table(&table);
            return;
        }
        let source = &self.document.source;
        let lines = self.lines_of(&table).into_iter().chain([table.rule]);
        let mut parts: Vec<Part> = Vec::new();
        for line in lines {
            let cells = segments(&source[line.clone()], line.start);
            if let Some(cell) = cells.get(place.col) {
                let is_closed = cell.end < line.end;
                let start = if is_closed {
                    cell.start
                } else {
                    cell.start - 1
                };
                let end = if is_closed { cell.end + 1 } else { cell.end };
                parts.push((start..end, String::new()));
            }
        }
        self.replace(parts);
        self.go_to_cell(place.table, place.row, place.col.saturating_sub(1));
    }

    pub fn next_cell(&mut self) {
        let Some((_, table)) = self.table_here() else {
            return;
        };
        if self.head.strip + 1 < table.strips.end {
            self.go_to_whole(self.head.strip + 1);
        } else {
            self.add_row();
        }
    }

    pub fn previous_cell(&mut self) {
        let Some((_, table)) = self.table_here() else {
            return;
        };
        if self.head.strip > table.strips.start {
            self.go_to_whole(self.head.strip - 1);
        }
    }

    fn go_to_whole(&mut self, strip: usize) {
        self.move_to(Pos::new(strip, 0), false);
        self.move_to(self.end_of(strip), true);
    }
}
