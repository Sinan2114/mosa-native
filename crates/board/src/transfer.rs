use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::create::names_in;
use crate::line::new_id;
use crate::references::follow_copy;
use crate::temporary_beside;
use crate::trash::{ENDS, board_dir};
use crate::{Error, Layout, Line, end_card, end_name, entry_name, normalized, replace};

#[derive(Clone, Debug, Default)]
pub struct Parcel {
    pub path: Vec<String>,
    pub cards: Vec<(String, (i64, i64))>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copied {
    pub cards: Vec<String>,
    pub lines: Vec<String>,
    pub left: Vec<String>,
}

type Names = HashMap<String, String>;

pub fn copy_cards(root: &Path, parcel: &Parcel, to: &[String]) -> Result<Copied, Error> {
    let (source, target) = (board_dir(root, &parcel.path), board_dir(root, to));
    parcel.check(&source, &target)?;
    let saved = Layout::read(&source)?;
    let mut layout = Layout::read(&target)?;
    let mut made = Vec::new();
    let copied = parcel.cards.iter().try_for_each(|(name, _)| {
        made.push(copy_one(&source.join(name), &target, name)?);
        Ok::<_, Error>(())
    });
    let names = parcel.names(&made);
    let written = copied.and_then(|()| {
        for ((name, spot), new) in parcel.cards.iter().zip(&made) {
            let entry = saved.card_entry(name).cloned();
            layout.receive(new, entry, *spot);
        }
        let lines = layout.bring_lines(parcel.lines_in(&saved, &names), &names);
        layout.write(&target).map(|()| lines)
    });
    let lines = written.inspect_err(|_| {
        for name in &made {
            let _ = remove(&target.join(name));
        }
    })?;
    let at = |path: &[String], name: &str| [path, &[normalized(name)]].concat();
    let pairs = parcel.cards.iter().zip(&made);
    let left =
        pairs.flat_map(|((name, _), new)| follow_copy(root, &at(&parcel.path, name), &at(to, new)));
    Ok(Copied {
        left: left.collect(),
        cards: made,
        lines,
    })
}

impl Parcel {
    fn check(&self, source: &Path, target: &Path) -> Result<(), Error> {
        let there = fs::canonicalize(target)?;
        for (name, _) in &self.cards {
            let file = source.join(name);
            let gone = |_| Error::Gone(name.clone());
            if fs::symlink_metadata(&file).map_err(gone)?.is_dir()
                && there.starts_with(fs::canonicalize(&file)?)
            {
                return Err(Error::InsideItself);
            }
        }
        Ok(())
    }

    fn names(&self, new: &[String]) -> Names {
        let old = self.cards.iter().map(|(name, _)| normalized(name));
        old.zip(new.iter().cloned()).collect()
    }

    fn lines_in(&self, saved: &Layout, names: &Names) -> Vec<Value> {
        let all = saved.root.get("lines").and_then(Value::as_array);
        let all = all.into_iter().flatten();
        let comes = |line: &&Value| {
            ENDS.iter().all(|end| {
                let name = end_name(&mut (*line).clone(), end);
                name.is_some_and(|name| names.contains_key(&name))
            })
        };
        let picked = self.lines.iter().map(|line| {
            let mut entry = line.entry();
            entry.shift_remove("locked");
            Value::Object(entry)
        });
        let is_picked = |line: &&Value| {
            let id = line.get("id").and_then(Value::as_str);
            self.lines.iter().any(|picked| Some(&*picked.id) == id)
        };
        let between = all.filter(comes).filter(|line| !is_picked(line));
        between.cloned().chain(picked).collect()
    }
}

impl Layout {
    fn card_entry(&self, name: &str) -> Option<&Value> {
        let name = Some(normalized(name));
        self.cards().iter().find(|card| entry_name(card) == name)
    }

    fn receive(&mut self, name: &str, entry: Option<Value>, (x, y): (i64, i64)) {
        self.take(name, &mut Map::new());
        let mut entry = entry.unwrap_or_else(|| json!({}));
        entry["name"] = name.into();
        entry["x"] = x.into();
        entry["y"] = y.into();
        self.add(entry);
    }

    fn bring_lines(&mut self, lines: Vec<Value>, names: &Names) -> Vec<String> {
        let mut ids = Vec::new();
        for mut line in lines {
            let id = new_id();
            line["id"] = id.clone().into();
            join_ends(&mut line, names);
            ids.push(id);
            let all = self.root.entry("lines").or_insert_with(|| json!([]));
            if let Some(all) = all.as_array_mut() {
                all.push(line);
            }
        }
        ids
    }
}

fn join_ends(line: &mut Value, names: &Names) {
    for end in ENDS {
        if let Some(name) = end_name(line, end)
            && let Some(new) = names.get(&name)
            && let Some(card) = end_card(line, end)
        {
            *card = new.clone().into();
        }
    }
}

fn copy_one(from: &Path, dir: &Path, name: &str) -> Result<String, Error> {
    let temporary = temporary_beside(&dir.join(name));
    let copied = copy_all(from, &temporary).map_err(Error::from);
    copied
        .and_then(|()| put(&temporary, dir, name))
        .inspect_err(|_| {
            let _ = remove(&temporary);
        })
}

fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(from)?.is_dir() {
        return fs::copy(from, to).map(|_| ());
    }
    fs::create_dir(to)?;
    for file in fs::read_dir(from)? {
        let file = file?;
        copy_all(&file.path(), &to.join(file.file_name()))?;
    }
    Ok(())
}

fn remove(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn put(from: &Path, dir: &Path, name: &str) -> Result<String, Error> {
    let is_dir = fs::symlink_metadata(from)?.is_dir();
    loop {
        let name = next_name(dir, name, is_dir)?;
        let to: PathBuf = dir.join(&name);
        let claimed = if is_dir {
            fs::create_dir(&to)
        } else {
            fs::File::create_new(&to).map(|_| ())
        };
        match claimed {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            claimed => claimed?,
        }
        if is_dir {
            fs::remove_dir(&to)?;
        }
        replace(from, &to).inspect_err(|_| {
            if !is_dir {
                let _ = fs::remove_file(&to);
            }
        })?;
        return Ok(name);
    }
}

fn next_name(dir: &Path, name: &str, is_dir: bool) -> io::Result<String> {
    let taken = names_in(dir)?;
    let name = normalized(name);
    if !taken.contains(&name.to_lowercase()) {
        return Ok(name);
    }
    let dot = if is_dir { None } else { name.rfind('.') };
    let (base, extension) = name.split_at(dot.unwrap_or(name.len()));
    let numbered = base.rsplit_once(' ').and_then(|(base, number)| {
        let is_number = number.bytes().all(|byte| byte.is_ascii_digit());
        let number = number.parse::<u32>().ok().filter(|_| is_number)?;
        (!base.is_empty()).then_some((base, number))
    });
    let (base, number) = numbered.unwrap_or((base, 1));
    let names = (u64::from(number) + 1..).map(|number| format!("{base} {number}{extension}"));
    let is_free = |name: &String| !taken.contains(&name.to_lowercase());
    Ok({ names }.find(is_free).unwrap_or_default())
}
