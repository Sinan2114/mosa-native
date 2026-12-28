use std::fs::{self, File};
use std::io::{BufRead, BufReader, Cursor, Read, Seek};
use std::path::Path;
use std::time::SystemTime;

use image::metadata::Orientation;
use image::{ImageDecoder, ImageReader};
use serde_json::Value;

use crate::{Crop, Edit};

const HEADER: u64 = 256 * 1024;

pub type Stamp = (Option<SystemTime>, u64);

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: f64,
    pub height: f64,
    pub title: Option<String>,
    pub edit: Edit,
    pub is_vector: bool,
    pub stamp: Stamp,
}

impl Image {
    pub fn seen_size(&self) -> (f64, f64) {
        let crop = self.edit.crop.unwrap_or(Crop::FULL);
        let (width, height) = (self.width * crop.w, self.height * crop.h);
        if self.edit.is_sideways() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

pub fn is_image(name: &str) -> bool {
    let extension = extension(name);
    ["png", "jpg", "jpeg", "gif", "webp", "svg"].contains(&extension.as_str())
}

pub fn read(path: &Path, title: Option<String>, edit: Edit) -> Option<Image> {
    let file = fs::metadata(path).ok()?;
    let is_vector = extension(&path.to_string_lossy()) == "svg";
    let (width, height) = if is_vector {
        vector_size(path)?
    } else {
        pixel_size(path)?
    };
    Some(Image {
        width,
        height,
        title,
        edit,
        is_vector,
        stamp: (file.modified().ok(), file.len()),
    })
}

pub(crate) fn read_text(entry: &Value, key: &str) -> Option<String> {
    let text = entry.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.into())
}

fn extension(name: &str) -> String {
    let extension = Path::new(name).extension().unwrap_or_default();
    extension.to_string_lossy().to_lowercase()
}

fn vector_size(path: &Path) -> Option<(f64, f64)> {
    let tree = usvg::Tree::from_data(&fs::read(path).ok()?, &usvg::Options::default()).ok()?;
    let size = tree.size();
    Some((size.width().into(), size.height().into()))
}

fn pixel_size(path: &Path) -> Option<(f64, f64)> {
    let mut start = Vec::new();
    File::open(path)
        .ok()?
        .take(HEADER)
        .read_to_end(&mut start)
        .ok()?;
    size_in(Cursor::new(start)).or_else(|| size_in(BufReader::new(File::open(path).ok()?)))
}

fn size_in(bytes: impl BufRead + Seek) -> Option<(f64, f64)> {
    let reader = ImageReader::new(bytes).with_guessed_format().ok()?;
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    let is_turned = matches!(
        decoder.orientation().ok()?,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    if width == 0 || height == 0 {
        None
    } else if is_turned {
        Some((height.into(), width.into()))
    } else {
        Some((width.into(), height.into()))
    }
}
