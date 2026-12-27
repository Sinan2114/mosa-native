use std::borrow::Cow;

use gpui_kit::*;

const PHOSPHOR: &str = include_str!("../assets/phosphor-duotone.tsv");
const FOLDER: &str = "phosphor/";

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path.strip_prefix(FOLDER) else {
            return gpui_kit::assets::Assets.load(path);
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

#[cfg(test)]
mod tests {
    use gpui_kit::AssetSource;

    use super::Assets;

    #[test]
    fn icons_load_by_name() {
        let load = |path: &str| Assets.load(path).ok().flatten();
        let pot = String::from_utf8(load("phosphor/cooking-pot").unwrap().into()).unwrap();
        assert!(pot.starts_with("<svg") && pot.ends_with("</svg>") && pot.contains("opacity"));
        assert!(load("phosphor/acorn").is_some() && load("phosphor/yin-yang").is_some());
        assert!(load("phosphor/nothing").is_none() && load("phosphor/").is_none());
        assert!(load("icons/folder-open.svg").is_some());
    }
}
