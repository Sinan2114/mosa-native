use serde_json::{Map, Value, json};

const ROUNDING: f64 = 10_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Crop {
    pub const FULL: Crop = Crop {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };

    pub fn clean(self) -> Option<Self> {
        let round = |n: f64| (n * ROUNDING).round() / ROUNDING;
        let inside = |n: f64| n.clamp(0.0, 1.0);
        let (x, y) = (round(inside(self.x)), round(inside(self.y)));
        let crop = Self {
            x,
            y,
            w: round(inside(self.x + self.w) - x),
            h: round(inside(self.y + self.h) - y),
        };
        (crop.w > 0.0 && crop.h > 0.0 && (crop.w, crop.h) != (1.0, 1.0)).then_some(crop)
    }

    fn mirrored(self) -> Self {
        Self {
            x: 1.0 - self.x - self.w,
            ..self
        }
    }

    fn turned(self, degrees: u16) -> Self {
        (0..degrees / 90).fold(self, |crop, _| Self {
            x: 1.0 - crop.y - crop.h,
            y: crop.x,
            w: crop.h,
            h: crop.w,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edit {
    pub crop: Option<Crop>,
    pub rotate: u16,
    pub flip: bool,
}

impl Edit {
    pub(crate) fn read(entry: &Map<String, Value>) -> Self {
        let crop = entry.get("crop").and_then(|crop| {
            let number = |key| crop.get(key)?.as_f64();
            let crop = Crop {
                x: number("x")?,
                y: number("y")?,
                w: number("w")?,
                h: number("h")?,
            };
            crop.clean()
        });
        let rotate = entry.get("rotate").and_then(Value::as_f64);
        let is_rotation = |degrees: &u16| rotate == Some(f64::from(*degrees));
        Self {
            crop,
            rotate: [90, 180, 270].into_iter().find(is_rotation).unwrap_or(0),
            flip: entry.get("flip") == Some(&Value::Bool(true)),
        }
    }

    pub(crate) fn values(&self) -> [(&'static str, Option<Value>); 3] {
        let crop = self.crop.map(|Crop { x, y, w, h }| {
            let [x, y, w, h] = [x, y, w, h].map(number);
            json!({ "x": x, "y": y, "w": w, "h": h })
        });
        let rotate = (self.rotate != 0).then(|| self.rotate.into());
        let flip = self.flip.then(|| true.into());
        [("crop", crop), ("rotate", rotate), ("flip", flip)]
    }

    pub fn is_sideways(&self) -> bool {
        self.rotate % 180 != 0
    }

    pub fn seen(&self) -> Crop {
        let crop = self.crop.unwrap_or(Crop::FULL);
        let crop = if self.flip { crop.mirrored() } else { crop };
        crop.turned(self.rotate)
    }

    pub fn cropped(self, seen: Crop) -> Self {
        let upright = seen.turned((360 - self.rotate) % 360);
        let crop = if self.flip {
            upright.mirrored()
        } else {
            upright
        };
        Self {
            crop: crop.clean(),
            ..self
        }
    }

    pub fn rotated_left(self) -> Self {
        Self {
            rotate: (self.rotate + 270) % 360,
            ..self
        }
    }

    pub fn flipped_across(self) -> Self {
        Self {
            rotate: (360 - self.rotate) % 360,
            flip: !self.flip,
            ..self
        }
    }

    pub fn flipped_down(self) -> Self {
        Self {
            rotate: (540 - self.rotate) % 360,
            flip: !self.flip,
            ..self
        }
    }
}

pub(crate) fn number(number: f64) -> Value {
    if number.fract() == 0.0 {
        (number as i64).into()
    } else {
        number.into()
    }
}
