use std::borrow::Cow;

use gpui_kit::*;

const PHOSPHOR: &str = include_str!("../assets/phosphor-duotone.tsv");
const FOLDER: &str = "phosphor/";

const DEFAULT: &str = "squares-four";
const LETTERS: &str = "text:";

gpui_kit::assets::icon_assets!(
    ImageIcons,
    [
        Ban,
        Crop,
        Heading,
        RotateCcwSquare,
        SquareCenterlineDashedHorizontal,
        SquareCenterlineDashedVertical,
        StickyNote,
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path.strip_prefix(FOLDER) else {
            return match ImageIcons.load(path)? {
                Some(icon) => Ok(Some(icon)),
                None => gpui_kit::assets::Assets.load(path),
            };
        };
        Ok(find(name).map(|shapes| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">{shapes}</svg>"#
            );
            Cow::Owned(svg.into_bytes())
        }))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

fn find(name: &str) -> Option<&'static str> {
    let mut icons = PHOSPHOR.lines().filter_map(|line| line.split_once('\t'));
    icons
        .find(|(icon, _)| *icon == name)
        .map(|(_, shapes)| shapes)
}

#[derive(Debug, PartialEq)]
pub enum Glyph {
    Image(SharedString),
    Letters(SharedString),
}

impl Glyph {
    pub fn new(icon: Option<&str>) -> Self {
        let icon = icon.unwrap_or(DEFAULT);
        let is_letter = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
        if let Some(letters) = icon.strip_prefix(LETTERS)
            && (1..=4).contains(&letters.len())
            && letters.chars().all(is_letter)
        {
            return Self::Letters(letters.to_string().into());
        }
        let name = if find(icon).is_some() { icon } else { DEFAULT };
        Self::Image(format!("{FOLDER}{name}").into())
    }

    pub fn draw(&self, size: Pixels, color: Hsla) -> AnyElement {
        match self {
            Self::Image(path) => svg()
                .path(path.clone())
                .size(size)
                .text_color(color)
                .into_any_element(),
            Self::Letters(letters) => {
                let share = [200., 150., 124., 100.][letters.len() - 1] / 256.;
                div()
                    .text_size(size * share)
                    .line_height(size)
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(letters.clone())
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::AssetSource;

    use super::{Assets, Glyph};

    #[test]
    fn icons_load_by_name() {
        let load = |path: &str| Assets.load(path).ok().flatten();
        let pot = String::from_utf8(load("phosphor/cooking-pot").unwrap().into()).unwrap();
        assert!(pot.starts_with("<svg") && pot.ends_with("</svg>") && pot.contains("opacity"));
        assert!(load("phosphor/acorn").is_some() && load("phosphor/yin-yang").is_some());
        assert!(load("phosphor/nothing").is_none() && load("phosphor/").is_none());
        assert!(load("icons/folder-open.svg").is_some());
    }

    #[test]
    fn an_unknown_icon_shows_the_default_one() {
        let image = |name: &str| Glyph::Image(format!("phosphor/{name}").into());
        assert_eq!(Glyph::new(Some("cooking-pot")), image("cooking-pot"));
        for icon in [
            None,
            Some(""),
            Some("nothing"),
            Some("text:"),
            Some("text:LARGE"),
            Some("text:ñ"),
        ] {
            assert_eq!(Glyph::new(icon), image("squares-four"), "{icon:?}");
        }
        assert_eq!(Glyph::new(Some("text:REC")), Glyph::Letters("REC".into()));
    }
}
