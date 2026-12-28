use url::Url;

pub(crate) const EXTENSION: &str = ".link";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub url: Option<String>,
    pub title: Option<String>,
    pub image: Option<String>,
    pub description: Option<String>,
}

impl Link {
    pub(crate) fn read(text: &str) -> Self {
        let value = |key: &str| {
            let mut lines = text.trim_start_matches('\u{feff}').lines();
            let value = lines.find_map(|line| {
                let (name, value) = line.split_once('=')?;
                name.eq_ignore_ascii_case(key).then(|| value.trim())
            });
            value.filter(|value| !value.is_empty()).map(String::from)
        };
        Self {
            url: value("URL").and_then(|url| web_address(&url)),
            title: value("Title"),
            image: value("Image").and_then(|url| web_address(&url)),
            description: value("Description"),
        }
    }

    pub fn site(&self) -> Option<String> {
        site(self.url.as_deref()?)
    }
}

pub(crate) fn site(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    let host = url.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).into())
}

pub fn is_link(name: &str) -> bool {
    name.to_lowercase().ends_with(EXTENSION)
}

pub fn web_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.contains(char::is_whitespace) {
        return None;
    }
    let url = Url::parse(text).ok()?;
    (["http", "https"].contains(&url.scheme()) && url.has_host()).then(|| url.into())
}
