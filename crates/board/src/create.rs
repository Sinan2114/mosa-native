use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use serde_json::json;

use crate::{Error, IGNORED, Layout, normalized, replace};

const FORBIDDEN: &str = r#"\/:*?"<>|"#;
const LONGEST_NAME: usize = 120;
const NOTE_WIDTH: i64 = 300;

pub fn clean_name(typed: &str) -> Option<String> {
    let name = normalized(typed.trim());
    let is_forbidden = |c: char| FORBIDDEN.contains(c) || c.is_control();
    let is_bad = name.is_empty()
        || name.chars().count() > LONGEST_NAME
        || name.contains(is_forbidden)
        || name.starts_with('.')
        || name.ends_with('.')
        || IGNORED.contains(&name.as_str())
        || is_reserved(&name);
    (!is_bad).then_some(name)
}

fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_uppercase();
    let is_port = |port| {
        let number = stem.strip_prefix(port).map(str::as_bytes);
        matches!(number, Some([b'1'..=b'9']))
    };
    ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || is_port("COM") || is_port("LPT")
}

pub fn create_note(dir: &Path, x: i64, y: i64) -> Result<String, Error> {
    let mut layout = Layout::read(dir)?;
    let name = claim(dir, "Note", ".md", |path| {
        fs::File::create_new(path).map(|_| ())
    })?;
    layout.add(json!({ "name": name, "x": x, "y": y, "w": NOTE_WIDTH }));
    layout.write(dir).inspect_err(|_| {
        let _ = fs::remove_file(dir.join(&name));
    })?;
    Ok(name)
}

pub fn create_board(dir: &Path, x: i64, y: i64) -> Result<String, Error> {
    let mut layout = Layout::read(dir)?;
    let name = claim(dir, "Untitled", "", |path| fs::create_dir(path))?;
    layout.add(json!({ "name": name, "x": x, "y": y }));
    layout.write(dir).inspect_err(|_| {
        let _ = fs::remove_dir(dir.join(&name));
    })?;
    Ok(name)
}

pub fn rename_board(dir: &Path, from: &str, to: &str) -> Result<String, Error> {
    let name = clean_name(to).ok_or(Error::BadName)?;
    let old = normalized(from);
    if name == old {
        return Ok(from.into());
    }
    let mut layout = Layout::read(dir)?;
    let mut taken = names_in(dir)?;
    taken.remove(&old.to_lowercase());
    if taken.contains(&name.to_lowercase()) {
        return Err(Error::Taken);
    }
    let (before, after) = (dir.join(from), dir.join(&name));
    replace(&before, &after)?;
    layout.rename(&old, &name);
    layout.write(dir).inspect_err(|_| {
        let _ = replace(&after, &before);
    })?;
    Ok(name)
}

fn names_in(dir: &Path) -> io::Result<HashSet<String>> {
    fs::read_dir(dir)?
        .map(|file| Ok(normalized(&file?.file_name().to_string_lossy()).to_lowercase()))
        .collect()
}

pub(crate) fn free_name(dir: &Path, base: &str, extension: &str) -> io::Result<String> {
    let taken = names_in(dir)?;
    let mut name = format!("{base}{extension}");
    let mut number = 2;
    while taken.contains(&name.to_lowercase()) {
        name = format!("{base} {number}{extension}");
        number += 1;
    }
    Ok(name)
}

fn claim(
    dir: &Path,
    base: &str,
    extension: &str,
    create: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<String> {
    loop {
        let name = free_name(dir, base, extension)?;
        match create(&dir.join(&name)) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            result => return result.map(|()| name),
        }
    }
}
