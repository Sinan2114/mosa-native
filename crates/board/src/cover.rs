use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::{Edit, Error, Image, image, write_file};

const COVER: &str = ".portada.";
const READABLE: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
const UNREADABLE: &str = "avif";

#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub file: String,
    pub image: Option<Image>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoverFile {
    name: String,
    bytes: Arc<Vec<u8>>,
}

pub fn is_cover(name: &str) -> bool {
    let name = name.to_lowercase();
    let extension = name.strip_prefix(COVER);
    extension.is_some_and(|end| end == UNREADABLE || READABLE.contains(&end))
}

pub fn read_cover(board: &Path) -> Option<Cover> {
    let file = names(board).ok()?.into_iter().next()?;
    Some(Cover {
        image: image::read(&board.join(&file), None, Edit::default()),
        file,
    })
}

pub fn load_cover(picked: &Path) -> Result<CoverFile, Error> {
    let extension = picked.extension().unwrap_or_default();
    let extension = extension.to_string_lossy().to_lowercase();
    if !READABLE.contains(&extension.as_str()) {
        return Err(Error::NotCover);
    }
    let bytes = fs::read(picked)?;
    ::image::load_from_memory(&bytes).map_err(|_| Error::NotCover)?;
    Ok(CoverFile {
        name: format!("{COVER}{extension}"),
        bytes: Arc::new(bytes),
    })
}

pub fn change_cover(
    board: &Path,
    expected: Option<&[CoverFile]>,
    covers: &[CoverFile],
) -> Result<Vec<CoverFile>, Error> {
    let load = |name: String| {
        let bytes = Arc::new(fs::read(board.join(&name))?);
        Ok::<_, Error>(CoverFile { name, bytes })
    };
    let before: Vec<_> = names(board)?
        .into_iter()
        .map(load)
        .collect::<Result<_, _>>()?;
    if expected.is_some_and(|expected| expected != before) {
        return Err(Error::Changed);
    }
    replace_all(board, &before, covers).inspect_err(|_| {
        let _ = replace_all(board, covers, &before);
    })?;
    Ok(before)
}

fn replace_all(board: &Path, before: &[CoverFile], after: &[CoverFile]) -> Result<(), Error> {
    for cover in after {
        write_file(&board.join(&cover.name), &cover.bytes)?;
    }
    let is_kept = |old: &CoverFile| {
        let mut kept = after.iter();
        kept.any(|new| new.name.to_lowercase() == old.name.to_lowercase())
    };
    for old in before.iter().filter(|old| !is_kept(old)) {
        fs::remove_file(board.join(&old.name))?;
    }
    Ok(())
}

fn names(board: &Path) -> Result<Vec<String>, Error> {
    let mut names = Vec::new();
    for file in fs::read_dir(board)? {
        let name = file?.file_name().to_string_lossy().into_owned();
        if is_cover(&name) {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}
