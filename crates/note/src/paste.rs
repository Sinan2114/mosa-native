use std::sync::LazyLock;

use htmd::HtmlToMarkdown;
use htmd::element_handler::{Context, Element, HandlerResult, Handlers};
use htmd::node::Node;
use htmd::options::{BulletListMarker, NestingDepthLimit, Options};

use crate::document::{Document, Kind};
use crate::edit::Edit;
use crate::look::{Link, Look};

const SKIPPED: [&str; 9] = [
    "head", "iframe", "img", "noscript", "picture", "script", "style", "svg", "video",
];

static CONVERTER: LazyLock<HtmlToMarkdown> = LazyLock::new(|| {
    let options = Options {
        bullet_list_marker: BulletListMarker::Dash,
        ul_bullet_spacing: 1,
        ol_number_spacing: 1,
        bare_pre_as_code_block: true,
        nesting_depth_limit: NestingDepthLimit::Error(128),
        ..Options::default()
    };
    HtmlToMarkdown::builder()
        .options(options)
        .skip_tags(SKIPPED.to_vec())
        .add_handler(vec!["b", "strong"], |all: &dyn Handlers, it: &Element| {
            let is_plain = style(it, "font-weight").is_some_and(|weight| !is_heavy(&weight));
            styled(all, it, if is_plain { &[] } else { &["strong"] })
        })
        .add_handler(vec!["i", "em"], |all: &dyn Handlers, it: &Element| {
            styled(all, it, &["em"])
        })
        .add_handler(
            vec!["s", "strike", "del"],
            |all: &dyn Handlers, it: &Element| styled(all, it, &["del"]),
        )
        .add_handler(vec!["span", "mark", "font"], write_span)
        .add_handler(vec!["a"], |all: &dyn Handlers, it: &Element| {
            let text = all.walk_children_content(it.node, it.context);
            if text.trim().is_empty() {
                return Some(text.into());
            }
            let link = attr(it, "href").filter(|url| opens(url));
            Some(match link {
                Some(url) => format!("[{text}{}", Link::new(&url).target()).into(),
                None => text.into(),
            })
        })
        .add_handler(vec!["br"], |_: &dyn Handlers, _: &Element| {
            Some("\n".into())
        })
        .add_handler(vec!["hr"], |_: &dyn Handlers, _: &Element| {
            Some("\n\n---\n\n".into())
        })
        .add_handler(vec!["p"], |all: &dyn Handlers, it: &Element| {
            let parent = it.node.parent();
            let only = parent
                .filter(|parent| is(parent, "li") || is(parent, "div") && is_task_box(parent));
            match only {
                Some(parent) if count(&parent, "p") < 2 => {
                    let text = all.walk_children_content(it.node, it.context);
                    Some(format!("{}\n", text.trim()).into())
                }
                _ => all.fallback(it),
            }
        })
        .add_handler(vec!["div"], |all: &dyn Handlers, it: &Element| {
            if !is_task_box(it.node) {
                return all.fallback(it);
            }
            let text = all.walk_children_content(it.node, it.context);
            Some(format!("{}\n", text.trim()).into())
        })
        .add_handler(vec!["label"], |all: &dyn Handlers, it: &Element| {
            let is_box = it.node.parent().is_some_and(|parent| is_mosa_task(&parent));
            (!is_box).then(|| all.walk_children(it.node, it.context))
        })
        .add_handler(vec!["li"], write_item)
        .add_handler(vec!["table"], write_table)
        .build()
});

pub fn from_html(html: &str) -> Option<String> {
    if is_from_a_code_editor(html) {
        return None;
    }
    let written = tidy(&CONVERTER.convert(html).ok()?);
    let mut edit = Edit::new(written);
    let document = edit.document().clone();
    let looks = document.strips().iter().enumerate();
    let formatted = looks.filter(|(_, strip)| {
        matches!(strip.kind, Kind::Text | Kind::Cell(_))
            && strip.chars.iter().any(|char| char.look != Look::default())
    });
    let formatted: Vec<_> = formatted
        .map(|(index, strip)| (index, strip.chars.clone()))
        .collect();
    if formatted.is_empty() && !has_blocks(&document) {
        return None;
    }
    if !formatted.is_empty() {
        edit.rewrite(formatted);
    }
    Some(edit.document().source().to_string())
}

fn has_blocks(document: &Document) -> bool {
    let mut strips = document.strips().iter();
    strips.any(|strip| {
        strip.kind != Kind::Text
            || strip.heading > 0
            || strip.marker.is_some()
            || strip.quote.is_some()
    })
}

fn is_from_a_code_editor(html: &str) -> bool {
    let first = html.find("<div style=").map(|start| &html[start..]);
    let first = first.and_then(|div| div.split('>').next());
    first.is_some_and(|div| div.contains("monospace") && div.contains("white-space: pre;"))
}

fn tidy(written: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut fence = None;
    for line in written.lines() {
        let mark = line.trim_start_matches([' ', '>', '-']);
        let ticks = mark.len() - mark.trim_start_matches('`').len();
        match fence {
            Some(open) if ticks >= open && mark.trim_matches('`').trim().is_empty() => fence = None,
            None if ticks > 2 => fence = Some(ticks),
            _ => {}
        }
        let is_blank = fence.is_none() && line.trim().is_empty();
        if !is_blank {
            lines.push(if fence.is_none() {
                line.trim_end()
            } else {
                line
            });
        } else if lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push("");
        }
    }
    lines.join("\n").trim_end().to_string()
}

fn opens(url: &str) -> bool {
    let kinds = ["http://", "https://", "mailto:", "./", "../"];
    kinds.iter().any(|kind| url.starts_with(kind))
}

fn attr(element: &Element, name: &str) -> Option<String> {
    let attrs = element.node.attrs();
    attrs.get(name).map(str::to_string)
}

fn style(element: &Element, name: &str) -> Option<String> {
    let style = attr(element, "style")?.to_lowercase();
    let mut rules = style.split(';').filter_map(|rule| rule.split_once(':'));
    let (_, value) = rules.find(|(rule, _)| rule.trim() == name)?;
    Some(value.trim().to_string())
}

fn is_heavy(weight: &str) -> bool {
    matches!(weight, "bold" | "bolder") || weight.parse().is_ok_and(|weight: u32| weight >= 600)
}

fn styled(all: &dyn Handlers, element: &Element, tags: &[&str]) -> Option<HandlerResult> {
    let mut text = all.walk_children_content(element.node, element.context);
    if text.trim().is_empty() || text.contains("\n\n") {
        return Some(text.into());
    }
    for tag in tags {
        text = format!("<{tag}>{text}</{tag}>");
    }
    Some(text.into())
}

fn write_span(all: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let color = attr(element, "data-color").filter(|color| {
        let digits = color.strip_prefix('#').unwrap_or_default();
        digits.len() == 6 && digits.chars().all(|digit| digit.is_ascii_hexdigit())
    });
    if let Some(color) = color {
        let text = all.walk_children_content(element.node, element.context);
        let (tag, name) = match element.tag {
            "mark" => ("mark", "background"),
            _ => ("span", "color"),
        };
        return Some(format!("<{tag} style=\"{name}:{color}\">{text}</{tag}>").into());
    }
    let mut tags = Vec::new();
    if style(element, "font-weight").is_some_and(|weight| is_heavy(&weight)) {
        tags.push("strong");
    }
    if style(element, "font-style").is_some_and(|style| style == "italic") {
        tags.push("em");
    }
    let lines = ["text-decoration", "text-decoration-line"];
    let mut lines = lines.iter().filter_map(|name| style(element, name));
    if lines.any(|line| line.contains("line-through")) {
        tags.push("del");
    }
    styled(all, element, &tags)
}

fn is(node: &Node, tag: &str) -> bool {
    node.tag_name().is_some_and(|name| name == tag)
}

fn count(node: &Node, tag: &str) -> usize {
    let children = node.children();
    children.iter().filter(|child| is(child, tag)).count()
}

fn is_mosa_task(node: &Node) -> bool {
    is(node, "li") && node.attrs().get("data-checked").is_some()
}

fn is_task_box(node: &Node) -> bool {
    node.parent().is_some_and(|parent| is_mosa_task(&parent))
}

fn checkbox(node: &Node) -> Option<bool> {
    let children = node.children();
    for child in children.iter() {
        if is(&child, "input") && child.attrs().get("type") == Some("checkbox") {
            return Some(child.attrs().get("checked").is_some());
        }
        if (is(&child, "p") || is(&child, "label"))
            && let Some(found) = checkbox(&child)
        {
            return Some(found);
        }
    }
    None
}

fn write_item(all: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let state = attr(element, "data-checked").map(|state| state == "true");
    let state = state.or_else(|| match attr(element, "aria-checked").as_deref() {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => checkbox(element.node),
    });
    let mut item = all.fallback(element)?;
    if let Some(is_done) = state {
        let mark = if is_done { "[x] " } else { "[ ] " };
        let start = item.content.len() - item.content.trim_start().len();
        let has_dash = item.content[start..].starts_with("- ");
        item.content
            .insert_str(start + if has_dash { 2 } else { 0 }, mark);
    }
    Some(item)
}

fn read_rows(all: &dyn Handlers, node: &Node, found: &mut Vec<Vec<String>>) {
    for child in node.children().iter() {
        if ["thead", "tbody", "tfoot"]
            .iter()
            .any(|tag| is(&child, tag))
        {
            read_rows(all, &child, found);
        }
        if !is(&child, "tr") {
            continue;
        }
        let children = child.children();
        let cells = children
            .iter()
            .filter(|cell| is(cell, "td") || is(cell, "th"));
        let cells = cells.map(|cell| {
            let text = all.walk_children_content(&cell, Context::INLINE);
            let words: Vec<&str> = text.split_whitespace().collect();
            words.join(" ").replace('|', "\\|")
        });
        found.push(cells.collect());
    }
}

fn write_table(all: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let mut found = Vec::new();
    read_rows(all, element.node, &mut found);
    let cols = found.iter().map(Vec::len).max()?;
    if cols < 2 {
        return Some(all.walk_children(element.node, element.context));
    }
    let line = |cells: &[String]| {
        let cells = (0..cols).map(|col| cells.get(col).map_or("", String::as_str));
        format!("| {} |\n", cells.collect::<Vec<_>>().join(" | "))
    };
    let mut table = format!("\n\n{}|{}\n", line(&found[0]), " --- |".repeat(cols));
    for row in &found[1..] {
        table.push_str(&line(row));
    }
    Some((table + "\n").into())
}
