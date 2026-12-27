use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use board::{Image, Stamp};
use gpui_kit::*;
use image::{DynamicImage, Frame, ImageDecoder, ImageReader, RgbaImage};

const LOADERS: usize = 3;
const CACHE: usize = if cfg!(test) { 1 << 20 } else { 64 << 20 };
const MAX_SIDE: f64 = 8192.0;

#[derive(Clone)]
pub struct Want {
    path: PathBuf,
    stamp: Stamp,
    size: (f64, f64),
    is_vector: bool,
    level: u32,
}

impl Want {
    pub fn new(path: PathBuf, image: &Image, width: f64) -> Self {
        Self {
            path,
            stamp: image.stamp,
            size: (image.width, image.height),
            is_vector: image.is_vector,
            level: level(image, width),
        }
    }
}

fn level(image: &Image, width: f64) -> u32 {
    if image.is_vector {
        return width.ceil().max(1.0) as u32;
    }
    let mut level = image.width;
    while level / 2.0 >= width.max(1.0) {
        level /= 2.0;
    }
    level.ceil() as u32
}

#[derive(Clone)]
pub enum Picture {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

struct Slot {
    want: Want,
    is_wanted: bool,
    last_wanted: u64,
    picture: Picture,
    level: u32,
    loading: Option<Task<()>>,
}

impl Slot {
    fn is_settled(&self) -> bool {
        let wanted = self.want.level;
        match self.picture {
            Picture::Failed => true,
            _ if self.want.is_vector => self.level == wanted,
            _ => self.level >= wanted && self.level / 4 < wanted,
        }
    }

    fn bytes(&self) -> usize {
        match &self.picture {
            Picture::Ready(image) => image.as_bytes(0).map_or(0, <[u8]>::len),
            _ => 0,
        }
    }
}

#[derive(Default)]
pub struct Images {
    slots: HashMap<PathBuf, Slot>,
    order: Vec<PathBuf>,
    turn: u64,
}

impl Images {
    pub fn picture(&self, path: &Path) -> Picture {
        let slot = self.slots.get(path);
        slot.map_or(Picture::Loading, |slot| slot.picture.clone())
    }

    #[cfg(test)]
    pub fn is_settled(&self) -> bool {
        let mut wanted = self.slots.values().filter(|slot| slot.is_wanted);
        wanted.all(Slot::is_settled)
    }

    pub fn show(&mut self, wants: Vec<Want>, cx: &mut Context<Self>) {
        self.turn += 1;
        for slot in self.slots.values_mut() {
            slot.is_wanted = false;
        }
        self.order.clear();
        for want in wants {
            self.order.push(want.path.clone());
            let slot = self.slots.entry(want.path.clone()).or_insert_with(|| Slot {
                want: want.clone(),
                is_wanted: true,
                last_wanted: 0,
                picture: Picture::Loading,
                level: 0,
                loading: None,
            });
            if slot.want.stamp != want.stamp {
                slot.loading = None;
                slot.level = 0;
                if let Picture::Failed = slot.picture {
                    slot.picture = Picture::Loading;
                }
            }
            slot.want = want;
            slot.is_wanted = true;
            slot.last_wanted = self.turn;
        }
        self.start(cx);
        self.forget();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let busy = |slot: &&Slot| slot.loading.is_some();
        let mut free = LOADERS.saturating_sub(self.slots.values().filter(busy).count());
        for path in &self.order {
            if free == 0 {
                return;
            }
            let Some(slot) = self.slots.get_mut(path) else {
                continue;
            };
            if slot.loading.is_some() || slot.is_settled() {
                continue;
            }
            free -= 1;
            let Want {
                size,
                is_vector,
                level,
                ..
            } = slot.want;
            let (path, renderer) = (path.clone(), cx.svg_renderer());
            slot.loading = Some(cx.spawn(async move |this, cx| {
                let file = path.clone();
                let loading = cx.background_spawn(async move {
                    if is_vector {
                        draw_vector(&file, level, &renderer)
                    } else {
                        read_pixels(&file, size, level)
                    }
                });
                let loaded = loading.await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(slot) = this.slots.get_mut(&path) {
                        slot.loading = None;
                        slot.level = level;
                        slot.picture = loaded.map_or(Picture::Failed, Picture::Ready);
                    }
                    this.start(cx);
                    this.forget();
                    cx.notify();
                });
            }));
        }
    }

    fn forget(&mut self) {
        let idle = |slot: &Slot| !slot.is_wanted && slot.loading.is_none();
        let mut kept: Vec<_> = self
            .slots
            .iter()
            .filter(|(_, slot)| idle(slot))
            .map(|(path, slot)| (slot.last_wanted, slot.bytes(), path.clone()))
            .collect();
        kept.sort_by(|a, b| b.cmp(a));
        let mut total = 0;
        for (_, bytes, path) in kept {
            total += bytes;
            if total > CACHE {
                self.slots.remove(&path);
            }
        }
    }
}

fn draw_vector(path: &Path, width: u32, renderer: &SvgRenderer) -> Option<Arc<RenderImage>> {
    let drawing = renderer.parse_svg(&fs::read(path).ok()?).ok()?;
    let width = DevicePixels(width as i32);
    let size = SvgSize::Size(size(width, width));
    renderer.render_parsed(&drawing, size).ok()
}

fn read_pixels(path: &Path, natural: (f64, f64), width: u32) -> Option<Arc<RenderImage>> {
    let bytes = Cursor::new(fs::read(path).ok()?);
    let reader = ImageReader::new(bytes).with_guessed_format().ok()?;
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let image = DynamicImage::from_decoder(decoder).ok()?;
    let mut image = shrink(image, scale(natural, width));
    image.apply_orientation(orientation);
    Some(render_image(image.into_rgba8()))
}

fn scale((natural_width, natural_height): (f64, f64), width: u32) -> f64 {
    let largest = MAX_SIDE / natural_width.max(natural_height);
    (f64::from(width) / natural_width).min(largest).min(1.0)
}

fn shrink(image: DynamicImage, scale: f64) -> DynamicImage {
    if scale >= 1.0 {
        return image;
    }
    let side = |length: u32| (f64::from(length) * scale).round().max(1.0) as u32;
    let (width, height) = (side(image.width()), side(image.height()));
    if !image.color().has_alpha() {
        return image.thumbnail_exact(width, height);
    }
    let mut pixels = image.into_rgba8();
    for pixel in pixels.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for part in &mut pixel.0[..3] {
            *part = (u16::from(*part) * alpha / 255) as u8;
        }
    }
    let mut pixels = image::imageops::thumbnail(&pixels, width, height);
    for pixel in pixels.pixels_mut() {
        swap_rgba_pa_to_bgra(&mut pixel.0);
        pixel.0.swap(0, 2);
    }
    pixels.into()
}

fn render_image(mut pixels: RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}

#[cfg(test)]
mod tests {
    use std::prelude::v1::test;

    use image::{Rgb, RgbImage, Rgba};

    use super::*;

    fn want(dir: &Path, name: &str, width: f64) -> Want {
        let cards = board::read(dir).unwrap();
        let card = cards.into_iter().find(|card| card.name == name).unwrap();
        let board::Content::Image(image) = card.content else {
            panic!("{name} is not an image");
        };
        Want::new(dir.join(name), &image, width)
    }

    fn width(images: &Entity<Images>, path: &Path, cx: &TestAppContext) -> i32 {
        images.read_with(cx, |images, _| match images.picture(path) {
            Picture::Ready(image) => image.size(0).width.into(),
            _ => 0,
        })
    }

    #[gpui_kit::test]
    fn an_image_takes_the_memory_of_what_is_shown(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photo.png");
        RgbImage::new(1600, 800).save(&path).unwrap();
        let images = cx.new(|_| Images::default());
        for (asked, shown) in [
            (150.0, 200),
            (90.0, 200),
            (300.0, 400),
            (5000.0, 1600),
            (60.0, 100),
        ] {
            let wants = vec![want(dir.path(), "photo.png", asked)];
            images.update(cx, |images, cx| images.show(wants, cx));
            cx.run_until_parked();
            assert_eq!(width(&images, &path, cx), shown, "{asked}");
            assert!(images.read_with(cx, |images, _| images.is_settled()));
        }

        RgbImage::new(500, 500).save(&path).unwrap();
        let wants = vec![want(dir.path(), "photo.png", 500.0)];
        images.update(cx, |images, cx| images.show(wants, cx));
        cx.run_until_parked();
        assert_eq!(width(&images, &path, cx), 500);

        fs::write(&path, &fs::read(&path).unwrap()[..60]).unwrap();
        let wants = vec![want(dir.path(), "photo.png", 500.0)];
        images.update(cx, |images, cx| images.show(wants, cx));
        cx.run_until_parked();
        images.read_with(cx, |images, _| {
            assert!(matches!(images.picture(&path), Picture::Failed));
            assert!(images.is_settled());
        });
    }

    #[gpui_kit::test]
    fn images_out_of_view_are_forgotten_when_they_take_too_much(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        for index in 0..6 {
            let photo = RgbImage::new(300, 300);
            photo.save(dir.path().join(format!("{index}.png"))).unwrap();
        }
        let images = cx.new(|_| Images::default());
        for index in 0..6 {
            let wants = vec![want(dir.path(), &format!("{index}.png"), 300.0)];
            images.update(cx, |images, cx| images.show(wants, cx));
            cx.run_until_parked();
        }
        images.update(cx, |images, cx| images.show(Vec::new(), cx));
        images.read_with(cx, |images, _| {
            let kept: usize = images.slots.values().map(Slot::bytes).sum();
            assert!(kept > 0 && kept <= CACHE, "{kept}");
            assert!(images.slots.contains_key(&dir.path().join("5.png")));
        });
    }

    #[test]
    fn a_long_image_fits_in_a_texture_and_edges_stay_clean() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("long.png");
        RgbImage::from_pixel(100, 20_000, Rgb([10, 20, 30]))
            .save(&path)
            .unwrap();
        let image = read_pixels(&path, (100.0, 20_000.0), 100).unwrap();
        assert_eq!(i32::from(image.size(0).height), 8192);
        assert_eq!(image.as_bytes(0).unwrap()[..4], [30, 20, 10, 255]);

        let half = RgbaImage::from_fn(200, 200, |x, _| {
            if x < 101 {
                Rgba([200, 100, 50, 255])
            } else {
                Rgba([0; 4])
            }
        });
        let small = shrink(half.into(), 0.5).into_rgba8();
        let edge = small.get_pixel(50, 50).0;
        assert!(edge[3] > 0 && edge[3] < 255);
        assert!(
            edge[0].abs_diff(200) < 5 && edge[2].abs_diff(50) < 5,
            "{edge:?}"
        );
    }
}
