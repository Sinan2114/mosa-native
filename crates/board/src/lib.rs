use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io;
use std::io::Write;
use std::path::Path;
use std::process;
use std::thread;
use std::time::Duration;

use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

const LAYOUT_FILE: &str = "board.json";
const IGNORED: [&str; 3] = [LAYOUT_FILE, "CLAUDE.md", "CLAUDE.local.md"];

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub content: Content,
    pub position: Option<(f64, f64)>,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Note(String),
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub name: String,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Damaged(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Io(error) => write!(f, "{error}"),
            Error::Damaged(reason) => write!(f, "{LAYOUT_FILE} is damaged: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

pub fn read(dir: &Path) -> Result<Vec<Card>, Error> {
    let layout = Layout::read(dir)?;
    let mut order = HashMap::new();
    for (index, entry) in layout.cards().iter().enumerate() {
        if let Some(name) = entry_name(entry) {
            order.entry(name).or_insert((index, entry));
        }
    }

    let mut found = Vec::new();
    for file in fs::read_dir(dir)? {
        let file = file?;
        let name = file.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || IGNORED.contains(&name.as_str()) {
            continue;
        }
        let (index, entry) = match order.get(&normalized(&name)) {
            Some((index, entry)) => (*index, Some(*entry)),
            None => (usize::MAX, None),
        };
        let number = |key| entry.and_then(|entry| entry.get(key)?.as_f64());
        let card = Card {
            content: read_content(&file.path(), &name),
            position: number("x").zip(number("y")),
            width: number("w").filter(|w| *w > 0.0),
            height: number("h").filter(|h| *h > 0.0),
            name,
        };
        found.push((index, card));
    }
    found.sort_by(|(a, left), (b, right)| a.cmp(b).then_with(|| left.name.cmp(&right.name)));
    Ok(found.into_iter().map(|(_, card)| card).collect())
}

pub fn save_moves(dir: &Path, moves: &[Move]) -> Result<(), Error> {
    let mut layout = Layout::read(dir)?;
    for moved in moves {
        layout.place(dir, moved);
    }
    layout.write(dir)
}

fn read_content(path: &Path, name: &str) -> Content {
    if !path.is_file() || !name.to_lowercase().ends_with(".md") {
        return Content::Other;
    }
    match fs::read(path) {
        Ok(bytes) => Content::Note(String::from_utf8_lossy(&bytes).into_owned()),
        Err(_) => Content::Other,
    }
}

fn normalized(name: &str) -> String {
    name.nfc().collect()
}

fn entry_name(entry: &Value) -> Option<String> {
    entry.get("name")?.as_str().map(normalized)
}

struct Layout {
    root: Map<String, Value>,
    ends_with_newline: bool,
}

impl Layout {
    fn read(dir: &Path) -> Result<Self, Error> {
        let bytes = match fs::read(dir.join(LAYOUT_FILE)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => b"{}\n".to_vec(),
            Err(error) => return Err(error.into()),
        };
        let root = match serde_json::from_slice(&bytes) {
            Ok(Value::Object(root)) => root,
            Ok(_) => return Err(Error::Damaged("it is not an object".into())),
            Err(error) => return Err(Error::Damaged(error.to_string())),
        };
        if root.get("cards").is_some_and(|cards| !cards.is_array()) {
            return Err(Error::Damaged("\"cards\" is not a list".into()));
        }
        Ok(Self {
            root,
            ends_with_newline: bytes.ends_with(b"\n"),
        })
    }

    fn cards(&self) -> &[Value] {
        self.root
            .get("cards")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    fn place(&mut self, dir: &Path, moved: &Move) {
        let name = normalized(&moved.name);
        let cards = self.root.entry("cards").or_insert_with(|| json!([]));
        let Some(cards) = cards.as_array_mut() else {
            return;
        };
        let entry = cards
            .iter_mut()
            .find(|entry| entry_name(entry).as_ref() == Some(&name));
        if let Some(entry) = entry {
            entry["x"] = moved.x.into();
            entry["y"] = moved.y.into();
        } else if dir.join(&moved.name).exists() {
            cards.push(json!({ "name": name, "x": moved.x, "y": moved.y }));
        }
    }

    fn write(&self, dir: &Path) -> Result<(), Error> {
        let mut bytes = serde_json::to_vec_pretty(&self.root).map_err(io::Error::from)?;
        if self.ends_with_newline {
            bytes.push(b'\n');
        }
        let temporary = dir.join(format!(".{LAYOUT_FILE}.{}.tmp", process::id()));
        let written = fs::File::create(&temporary)
            .and_then(|mut file| {
                file.write_all(&bytes)?;
                file.sync_all()
            })
            .and_then(|()| replace(&temporary, &dir.join(LAYOUT_FILE)));
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        Ok(written?)
    }
}

fn replace(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..10 {
        match fs::rename(from, to) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
    fs::rename(from, to)
}
