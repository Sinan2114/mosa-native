use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf, absolute};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

pub fn default_file() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("mosa-native/recent.json"))
}

pub fn read(file: &Path) -> io::Result<Vec<PathBuf>> {
    let bytes = match fs::read(file) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        bytes => bytes?,
    };
    let saved: Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let folders = saved["folders"].as_array().map_or(&[][..], Vec::as_slice);
    Ok(folders
        .iter()
        .filter_map(Value::as_str)
        .map(PathBuf::from)
        .collect())
}

pub fn add(file: &Path, folder: &Path) -> io::Result<()> {
    let folder: PathBuf = absolute(folder)?.components().collect();
    let real = folder.canonicalize().ok();
    let is_same =
        |other: &Path| other == folder || (real.is_some() && other.canonicalize().ok() == real);
    change(file, |folders| {
        folders.retain(|other| !is_same(other));
        folders.insert(0, folder.clone());
    })
}

pub fn remove(file: &Path, folder: &Path) -> io::Result<()> {
    change(file, |folders| folders.retain(|other| other != folder))
}

fn change(file: &Path, edit: impl FnOnce(&mut Vec<PathBuf>)) -> io::Result<()> {
    static CHANGING: Mutex<()> = Mutex::new(());
    let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut folders = read(file)?;
    edit(&mut folders);
    let folders: Vec<_> = folders
        .iter()
        .filter_map(|folder| folder.to_str())
        .collect();
    let bytes = serde_json::to_vec_pretty(&json!({ "folders": folders }))?;
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    board::write_file(file, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_opened_goes_first_and_only_once() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data/recent.json");
        let [one, two] = ["Año 1", "Two"].map(|name| dir.path().join(name));
        for folder in [&one, &two] {
            fs::create_dir(folder).unwrap();
        }
        assert!(read(&file).unwrap().is_empty());

        add(&file, &one).unwrap();
        add(&file, &two).unwrap();
        assert_eq!(read(&file).unwrap(), [two.clone(), one.clone()]);

        add(&file, &two.join("../Año 1/")).unwrap();
        assert_eq!(read(&file).unwrap().len(), 2);
        assert_eq!(read(&file).unwrap()[1], two);

        fs::remove_dir(&two).unwrap();
        add(&file, &one).unwrap();
        assert_eq!(read(&file).unwrap(), [one.clone(), two.clone()]);

        remove(&file, &one).unwrap();
        assert_eq!(read(&file).unwrap(), [two]);
        assert!(one.is_dir());
    }

    #[test]
    fn a_damaged_list_starts_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("recent.json");
        for damaged in ["{", "[]", "{\"folders\": 3}", ""] {
            fs::write(&file, damaged).unwrap();
            assert!(read(&file).unwrap().is_empty());
        }
        add(&file, dir.path()).unwrap();
        assert_eq!(read(&file).unwrap(), [dir.path()]);
    }
}
