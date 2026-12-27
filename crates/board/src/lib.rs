use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Map, Value};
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
        Ok(Self { root })
    }

    fn cards(&self) -> &[Value] {
        self.root
            .get("cards")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
}
