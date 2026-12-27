use std::ops::Range;

use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub link: bool,
    pub symbol: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Marker {
    Bullet,
    Number(u32),
    Task(bool),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub text: String,
    pub runs: Vec<(Range<usize>, Look)>,
    pub heading: u8,
    pub depth: usize,
    pub marker: Option<Marker>,
}

struct Item {
    range: Range<usize>,
    depth: usize,
    indent: usize,
    marker: Marker,
}

pub struct Format {
    looks: Vec<Look>,
    headings: Vec<(Range<usize>, u8)>,
    items: Vec<Item>,
}

fn range(node: &Node) -> Range<usize> {
    node.position()
        .map_or(0..0, |at| at.start.offset..at.end.offset)
}

impl Format {
    pub fn new(text: &str) -> Self {
        let mut format = Self {
            looks: vec![Look::default(); text.len()],
            headings: Vec::new(),
            items: Vec::new(),
        };
        if let Ok(root) = to_mdast(text, &ParseOptions::gfm()) {
            format.visit_children(&root, text, 0);
        }
        format
    }

    fn paint(&mut self, range: Range<usize>, change: impl Fn(&mut Look)) {
        self.looks[range].iter_mut().for_each(change);
    }

    fn hide_edges(&mut self, node: &Node) {
        let all = range(node);
        let children = node.children().map_or(&[][..], Vec::as_slice);
        let start = children.first().map_or(all.end, |child| range(child).start);
        let end = children.last().map_or(all.end, |child| range(child).end);
        for edge in [all.start..start, end..all.end] {
            self.paint(edge, |look| {
                *look = Look {
                    symbol: true,
                    ..Look::default()
                }
            });
        }
    }

    fn visit_children(&mut self, node: &Node, text: &str, depth: usize) {
        for child in node.children().into_iter().flatten() {
            self.visit(child, text, depth);
        }
    }

    fn visit(&mut self, node: &Node, text: &str, depth: usize) {
        let at = range(node);
        match node {
            Node::Paragraph(_) => {}
            Node::Heading(heading) => {
                self.headings.push((at.clone(), heading.depth));
                self.paint(at, |look| look.bold = true);
                self.hide_edges(node);
            }
            Node::Strong(_) => {
                self.paint(at, |look| look.bold = true);
                self.hide_edges(node);
            }
            Node::Emphasis(_) => {
                self.paint(at, |look| look.italic = true);
                self.hide_edges(node);
            }
            Node::Delete(_) => {
                self.paint(at, |look| look.strike = true);
                self.hide_edges(node);
            }
            Node::Link(_) => {
                self.paint(at, |look| look.link = true);
                self.hide_edges(node);
            }
            Node::List(list) => {
                for (index, child) in list.children.iter().enumerate() {
                    let Node::ListItem(item) = child else {
                        continue;
                    };
                    let marker = match (item.checked, list.ordered) {
                        (Some(done), _) => Marker::Task(done),
                        (None, true) => Marker::Number(list.start.unwrap_or(1) + index as u32),
                        (None, false) => Marker::Bullet,
                    };
                    let at = range(child);
                    let line_end = text[at.clone()]
                        .find('\n')
                        .map_or(at.end, |end| at.start + end);
                    let first = item
                        .children
                        .first()
                        .map_or(line_end, |child| range(child).start.min(line_end));
                    self.paint(at.start..first, |look| look.symbol = true);
                    self.items.push(Item {
                        range: at.clone(),
                        depth: depth + 1,
                        indent: first - text[..at.start].rfind('\n').map_or(0, |end| end + 1),
                        marker,
                    });
                    self.visit_children(child, text, depth + 1);
                }
                return;
            }
            Node::Text(_) => {
                let bytes = text.as_bytes();
                let mut index = at.start;
                while index + 1 < at.end {
                    if bytes[index] == b'\\' && bytes[index + 1].is_ascii_punctuation() {
                        self.looks[index].symbol = true;
                        index += 1;
                    }
                    index += 1;
                }
                return;
            }
            _ => return,
        }
        self.visit_children(node, text, depth);
    }

    pub fn runs(&self, within: Range<usize>) -> Vec<(Range<usize>, Look)> {
        let mut runs: Vec<(Range<usize>, Look)> = Vec::new();
        for index in within {
            let look = self.looks[index];
            match runs.last_mut() {
                Some((range, last)) if *last == look => range.end = index + 1,
                _ => runs.push((index..index + 1, look)),
            }
        }
        runs
    }

    pub fn lines(&self, text: &str) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut start = 0;
        for raw in text.split('\n') {
            let at = start..start + raw.len();
            start = at.end + 1;
            let mut line = Line::default();
            let mut from = at.start;
            let inner = self.items.iter().rev().find(|item| {
                item.range.start < at.end.max(at.start + 1) && at.start < item.range.end
            });
            if let Some(item) = inner {
                line.depth = item.depth;
                let spaces = raw.len() - raw.trim_start().len();
                if at.contains(&item.range.start) {
                    line.marker = Some(item.marker);
                    from += spaces;
                } else {
                    from += spaces.min(item.indent);
                }
            }
            if let Some((_, level)) = self
                .headings
                .iter()
                .find(|(range, _)| range.start < at.end && at.start < range.end)
            {
                line.heading = *level;
            }
            for (range, look) in self.runs(from..at.end) {
                if !look.symbol {
                    let begin = line.text.len();
                    line.text.push_str(&text[range]);
                    line.runs.push((begin..line.text.len(), look));
                }
            }
            if raw.trim().is_empty() || !line.text.is_empty() || line.marker.is_some() {
                lines.push(line);
            }
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> Vec<String> {
        Format::new(text)
            .lines(text)
            .iter()
            .map(|line| {
                let marker = match &line.marker {
                    Some(Marker::Bullet) => "• ".into(),
                    Some(Marker::Number(number)) => format!("{number}. "),
                    Some(Marker::Task(done)) => format!("({done}) "),
                    None => String::new(),
                };
                format!("{}{marker}{}", " ".repeat(line.depth), line.text)
            })
            .collect()
    }

    #[test]
    fn hides_symbols() {
        assert_eq!(
            shown("# Piñata\na **bo*l*d** ~~no~~ [go](http://a.b) \\*x\\*\nmore\n\nend 🎉 **é**"),
            ["Piñata", "a bold no go *x*", "more", "", "end 🎉 é"]
        );
    }

    #[test]
    fn shows_lists() {
        assert_eq!(
            shown("- a\n  more\n- **b**\n  - c\n\n3. x\n4. y\n\n- [ ] to do\n- [x] done\n- "),
            [
                " • a",
                " more",
                " • b",
                "  • c",
                "",
                " 3. x",
                " 4. y",
                "",
                " (false) to do",
                " (true) done",
                " • "
            ]
        );
    }

    #[test]
    fn keeps_code_indented_inside_a_list() {
        assert_eq!(
            shown("- a\n\n  ```\n    x\n  ```"),
            [" • a", " ", " ```", "   x", " ```"]
        );
    }

    #[test]
    fn keeps_the_rest() {
        let text = "| a | b |\n|---|---|\n| **c** | d |\n\n<b>hello</b>\n\n> quote\n\n`code`";
        assert_eq!(shown(text).join("\n"), text);
    }

    #[test]
    fn never_panics_while_typing() {
        let text = "# ñ\n- [ ] **á** _é_ [x](y) 🎉\n1. ~~z~~\r\n\t- \\* `a` <b>\n===\n| a |\n|--|\n> - q\n";
        for (end, _) in text.char_indices() {
            for (start, _) in text[..end].char_indices() {
                shown(&text[start..end]);
            }
        }
    }
}
