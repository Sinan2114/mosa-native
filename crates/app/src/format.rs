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

pub struct Format {
    looks: Vec<Look>,
}

fn range(node: &Node) -> Range<usize> {
    node.position()
        .map_or(0..0, |at| at.start.offset..at.end.offset)
}

impl Format {
    pub fn new(text: &str) -> Self {
        let mut format = Self {
            looks: vec![Look::default(); text.len()],
        };
        if let Ok(root) = to_mdast(text, &ParseOptions::gfm()) {
            format.visit_children(&root, text);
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

    fn visit_children(&mut self, node: &Node, text: &str) {
        for child in node.children().into_iter().flatten() {
            self.visit(child, text);
        }
    }

    fn visit(&mut self, node: &Node, text: &str) {
        let at = range(node);
        match node {
            Node::Paragraph(_) => {}
            Node::Heading(_) => {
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
                for child in &list.children {
                    let at = range(child);
                    let line_end = text[at.clone()]
                        .find('\n')
                        .map_or(at.end, |end| at.start + end);
                    let first = child
                        .children()
                        .and_then(|children| children.first())
                        .map_or(line_end, |child| range(child).start.min(line_end));
                    self.paint(at.start..first, |look| look.symbol = true);
                    self.visit_children(child, text);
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
        self.visit_children(node, text);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_panics_while_typing() {
        let text = "# ñ\n- [ ] **á** _é_ [x](y) 🎉\n1. ~~z~~\r\n\t- \\* `a` <b>\n===\n| a |\n|--|\n> - q\n";
        for (end, _) in text.char_indices() {
            for (start, _) in text[..end].char_indices() {
                Format::new(&text[start..end]).runs(0..end - start);
            }
        }
    }
}
