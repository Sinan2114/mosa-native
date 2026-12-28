use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};

use serde_json::{Map, Value};

use crate::edit::number;
use crate::image::read_text;
use crate::tags::{read_tags, write_tags};
use crate::{normalized, read_color, set, write_color};

const KEYS: [&str; 11] = [
    "id",
    "title",
    "x",
    "y",
    "w",
    "collapsed",
    "above",
    "color",
    "locked",
    "tags",
    "comment",
];
const CARDS: &str = "cards";

pub(crate) type Names = HashMap<String, String>;

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub id: String,
    pub title: String,
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub is_collapsed: bool,
    pub above: Option<String>,
    pub color: Option<u32>,
    pub is_locked: bool,
    pub tags: Vec<String>,
    pub comment: Option<String>,
    pub cards: Vec<String>,
    listed: Vec<Value>,
    index: usize,
    unknown: Map<String, Value>,
}

impl Column {
    pub fn new(x: f64, y: f64, above: Option<String>) -> Self {
        Self {
            id: format!("{:08x}", RandomState::new().hash_one(0) as u32),
            title: String::new(),
            x: x.round(),
            y: y.round(),
            width: None,
            is_collapsed: false,
            above,
            color: None,
            is_locked: false,
            tags: Vec::new(),
            comment: None,
            cards: Vec::new(),
            listed: Vec::new(),
            index: usize::MAX,
            unknown: Map::new(),
        }
    }

    pub fn rename(&mut self, from: &str, to: &str) {
        let above = self.above.iter_mut();
        for name in self.cards.iter_mut().chain(above) {
            if name == from {
                *name = to.into();
            }
        }
        let from = normalized(from);
        for name in &mut self.listed {
            if name_of(name).as_ref() == Some(&from) {
                *name = normalized(to).into();
            }
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.cards.retain(|card| card != name);
        let name = Some(normalized(name));
        self.listed.retain(|card| name_of(card) != name);
    }

    pub(crate) fn read(value: &Value, index: usize, names: &Names) -> Option<Self> {
        let entry = value.as_object()?;
        let text = |key| entry.get(key).and_then(Value::as_str);
        let number = |key| entry.get(key).and_then(Value::as_f64);
        let is_on = |key| entry.get(key) == Some(&Value::Bool(true));
        let shown = |name: &str| names.get(&normalized(name)).cloned();
        let listed = entry.get(CARDS).and_then(Value::as_array);
        let listed = listed.cloned().unwrap_or_default();
        let is_unknown = |key: &str| key != CARDS && !KEYS.contains(&key);
        let unknown = entry.iter().filter(|(key, _)| is_unknown(key));
        let mut cards: Vec<String> = Vec::new();
        for card in listed.iter().filter_map(|card| shown(card.as_str()?)) {
            if !cards.contains(&card) {
                cards.push(card);
            }
        }
        Some(Self {
            id: text("id").filter(|id| !id.is_empty())?.into(),
            title: text("title").unwrap_or_default().into(),
            x: number("x").unwrap_or_default(),
            y: number("y").unwrap_or_default(),
            width: number("w").filter(|w| *w > 0.0),
            is_collapsed: is_on("collapsed"),
            above: text("above").and_then(shown),
            color: read_color(value),
            is_locked: is_on("locked"),
            tags: read_tags(value),
            comment: read_text(value, "comment"),
            cards,
            index,
            unknown: unknown.map(|(k, v)| (k.clone(), v.clone())).collect(),
            listed,
        })
    }

    fn values(&self) -> [Option<Value>; KEYS.len()] {
        let on = |is_on: bool| is_on.then_some(Value::Bool(true));
        [
            Some(self.id.clone().into()),
            Some(self.title.clone().into()),
            Some(number(self.x.round())),
            Some(number(self.y.round())),
            self.width.map(|width| number(width.round())),
            on(self.is_collapsed),
            self.above.as_ref().map(|above| normalized(above).into()),
            self.color.map(|color| write_color(color).into()),
            on(self.is_locked),
            write_tags(&self.tags),
            self.comment.clone().map(Value::from),
        ]
    }

    pub(crate) fn is_like(&self, other: &Column) -> bool {
        self.values() == other.values() && self.cards == other.cards
    }

    pub(crate) fn insert_in(&self, columns: &mut Vec<Value>, names: &Names) {
        let mut entry = Map::new();
        for (key, value) in KEYS.into_iter().zip(self.values()) {
            set(&mut entry, key, value);
        }
        entry.extend(self.unknown.clone());
        entry.insert(CARDS.into(), merged(&self.listed, &self.cards, names));
        columns.insert(self.index.min(columns.len()), entry.into());
    }

    pub(crate) fn change(
        &self,
        to: &Column,
        shown: &Column,
        entry: &mut Map<String, Value>,
        names: &Names,
    ) -> bool {
        let changes = KEYS.into_iter().zip(self.values()).zip(to.values());
        let changes: Vec<_> = changes
            .zip(shown.values())
            .filter(|(((_, from), to), _)| from != to)
            .collect();
        let moves_cards = self.cards != to.cards;
        if changes.iter().any(|(((_, from), _), shown)| from != shown)
            || moves_cards && self.cards != shown.cards
        {
            return false;
        }
        for (((key, _), to), _) in changes {
            set(entry, key, to);
        }
        if moves_cards {
            let cards = merged(&shown.listed, &to.cards, names);
            entry.insert(CARDS.into(), cards);
        }
        true
    }
}

fn name_of(value: &Value) -> Option<String> {
    value.as_str().map(normalized)
}

fn merged(listed: &[Value], cards: &[String], names: &Names) -> Value {
    let mut merged: Vec<Value> = cards.iter().map(|card| normalized(card).into()).collect();
    for (index, missing) in listed.iter().enumerate() {
        if name_of(missing).is_some_and(|name| names.contains_key(&name)) {
            continue;
        }
        let before = listed[..index].iter().rev();
        let mut before = before.filter_map(|card| {
            let same = |other: &Value| other == card || name_of(other) == name_of(card);
            merged.iter().position(same)
        });
        let at = before.next().map_or(0, |at| at + 1);
        merged.insert(at, missing.clone());
    }
    merged.into()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColumnChange {
    pub from: Option<Column>,
    pub to: Option<Column>,
}

impl ColumnChange {
    pub fn back(self) -> Self {
        Self {
            from: self.to,
            to: self.from,
        }
    }

    pub fn rename(&mut self, from: &str, to: &str) {
        let columns = [&mut self.from, &mut self.to].into_iter().flatten();
        columns.for_each(|column| column.rename(from, to));
    }

    pub fn id(&self) -> &str {
        let column = self.from.as_ref().or(self.to.as_ref());
        column.map_or("", |column| &column.id)
    }
}
