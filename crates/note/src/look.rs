use std::sync::Arc;

#[derive(Debug)]
struct Address {
    target: String,
    url: String,
}

#[derive(Clone, Debug)]
pub struct Link(Arc<Address>);

impl PartialEq for Link {
    fn eq(&self, other: &Self) -> bool {
        self.0.target == other.0.target
    }
}

impl Link {
    pub(crate) fn read(target: &str, url: &str) -> Self {
        Self(Arc::new(Address {
            target: target.into(),
            url: url.into(),
        }))
    }

    pub(crate) fn bare(url: &str) -> Self {
        let url = if url.starts_with("www.") {
            format!("http://{url}")
        } else {
            url.into()
        };
        Self::read("", &url)
    }

    pub fn url(&self) -> &str {
        &self.0.url
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub color: Option<u32>,
    pub highlight: Option<u32>,
    pub link: Option<Link>,
}

#[derive(Clone, Debug)]
pub struct Char {
    pub shown: char,
    pub look: Look,
    pub(crate) written: Option<Arc<str>>,
    pub(crate) at: usize,
}

impl Char {
    pub(crate) fn len(&self) -> usize {
        let written = self.written.as_ref();
        written.map_or(self.shown.len_utf8(), |written| written.len())
    }

    pub(crate) fn end(&self) -> usize {
        self.at + self.len()
    }
}
