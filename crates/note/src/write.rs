use std::cmp::Reverse;

use crate::document::Document;
use crate::look::{Char, Link, Look, reads_the_same};

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Markdown,
    BareSpaces,
    TaggedStrike,
    Tags,
}

#[derive(Clone, PartialEq)]
enum Mark {
    Link(Link),
    Color(u32),
    Highlight(u32),
    Strike,
    Bold,
    Italic,
    Code(usize),
}

impl Mark {
    fn all(look: &Look, ticks: usize) -> Vec<Self> {
        let link = look.link.clone().filter(|link| !link.is_bare());
        let mut marks: Vec<Self> = link.map(Self::Link).into_iter().collect();
        marks.extend(look.color.map(Self::Color));
        marks.extend(look.highlight.map(Self::Highlight));
        marks.extend(look.strike.then_some(Self::Strike));
        marks.extend(look.bold.then_some(Self::Bold));
        marks.extend(look.italic.then_some(Self::Italic));
        marks.extend(look.code.then_some(Self::Code(ticks)));
        marks
    }

    fn write(&self, is_open: bool, style: Style) -> String {
        let pick = |open: &str, close: &str| (if is_open { open } else { close }).to_string();
        match self {
            Self::Link(link) => pick("[", link.target()),
            Self::Color(color) if is_open => format!("<span style=\"color:#{color:06X}\">"),
            Self::Color(_) => "</span>".into(),
            Self::Highlight(color) if is_open => {
                format!("<mark style=\"background:#{color:06X}\">")
            }
            Self::Highlight(_) => "</mark>".into(),
            Self::Strike if matches!(style, Style::TaggedStrike | Style::Tags) => {
                pick("<del>", "</del>")
            }
            Self::Bold if style == Style::Tags => pick("<strong>", "</strong>"),
            Self::Italic if style == Style::Tags => pick("<em>", "</em>"),
            Self::Strike => "~~".into(),
            Self::Bold => "**".into(),
            Self::Italic => "*".into(),
            Self::Code(ticks) if *ticks > 1 => {
                let ticks = "`".repeat(*ticks);
                pick(&format!("{ticks} "), &format!(" {ticks}"))
            }
            Self::Code(_) => "`".into(),
        }
    }
}

fn settle_spaces(chars: &[Char], style: Style) -> Vec<Look> {
    let mut looks: Vec<Look> = chars.iter().map(|char| char.look.clone()).collect();
    let mut index = 0;
    while index < chars.len() {
        let end = chars[index..]
            .iter()
            .position(|char| !char.shown.is_whitespace())
            .map_or(chars.len(), |more| index + more);
        if end > index {
            let edge = Look::default();
            let before = index.checked_sub(1).map_or(&edge, |before| &looks[before]);
            let after = looks.get(end).unwrap_or(&edge);
            let look = if style == Style::BareSpaces && before != after {
                edge
            } else {
                before.common(after)
            };
            looks[index..end].fill(look);
        }
        index = end + 1;
    }
    looks
}

fn longest_ticks(chars: &[Char]) -> usize {
    let runs = chars.chunk_by(|a, b| (a.shown == '`') == (b.shown == '`'));
    let ticks = runs.filter(|run| run[0].shown == '`' && run[0].look.code);
    ticks.map(<[Char]>::len).max().unwrap_or(0)
}

fn write(chars: &[Char], style: Style) -> String {
    let ticks = longest_ticks(chars) + 1;
    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    let looks = settle_spaces(chars, style);
    let runs: Vec<(usize, Vec<Mark>)> = looks
        .chunk_by(|a, b| a == b)
        .map(|run| (run.len(), Mark::all(&run[0], ticks)))
        .collect();
    let mut chars = chars.iter();
    for (index, (length, marks)) in runs.iter().enumerate() {
        let same = open.iter().take_while(|mark| marks.contains(mark)).count();
        for mark in open.drain(same..).rev() {
            out.push_str(&mark.write(false, style));
        }
        let mut new: Vec<&Mark> = marks.iter().filter(|mark| !open.contains(mark)).collect();
        new.sort_by_cached_key(|mark| {
            let lasting = runs[index..]
                .iter()
                .take_while(|(_, marks)| marks.contains(mark));
            let length: usize = lasting.map(|(length, _)| length).sum();
            (matches!(mark, Mark::Code(_)), Reverse(length))
        });
        for mark in new {
            out.push_str(&mark.write(true, style));
            open.push(mark.clone());
        }
        for char in chars.by_ref().take(*length) {
            match &char.written {
                Some(written) => out.push_str(written),
                None => out.push(char.shown),
            }
        }
    }
    for mark in open.iter().rev() {
        out.push_str(&mark.write(false, style));
    }
    out
}

fn is_strike_clear(written: &str) -> bool {
    let kind = |char: Option<char>| match char {
        None => (true, false),
        Some(char) => (char.is_whitespace(), !char.is_alphanumeric()),
    };
    let mut is_open = false;
    written.match_indices("~~").all(|(at, _)| {
        is_open = !is_open;
        let before = written[..at].chars().next_back();
        let after = written[at + 2..].chars().next();
        let (inside, outside) = if is_open {
            (after, before)
        } else {
            (before, after)
        };
        let (is_space, is_mark) = kind(inside);
        let (is_far, is_other) = kind(outside);
        let is_joined = matches!(outside, Some('*' | '~'));
        !is_space && !is_joined && (!is_mark || is_far || is_other)
    })
}

fn escape(chars: &[Char]) -> Vec<Char> {
    let needs_it = |char: &Char| {
        !char.look.code && char.written.is_none() && "\\`*_~[]<&".contains(char.shown)
    };
    let mut chars = chars.to_vec();
    for char in chars.iter_mut().filter(|char| needs_it(char)) {
        char.written = Some(format!("\\{}", char.shown).into());
    }
    chars
}

pub fn compose(chars: &[Char]) -> String {
    const LEAD: &str = "x ";
    let styles = [
        Style::Markdown,
        Style::BareSpaces,
        Style::TaggedStrike,
        Style::Tags,
    ];
    let first = write(chars, Style::Markdown);
    for chars in [chars, &escape(chars)] {
        for style in styles {
            let written = write(chars, style);
            let document = Document::new(format!("{LEAD}{written}"));
            let shown = &document.strips()[0].chars[LEAD.len()..];
            let is_clear =
                matches!(style, Style::TaggedStrike | Style::Tags) || is_strike_clear(&written);
            if is_clear && document.strips().len() == 1 && reads_the_same(shown, chars) {
                return written;
            }
        }
    }
    first
}
