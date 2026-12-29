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
    pub fn new(url: &str) -> Self {
        let mut safe = String::new();
        for char in url.trim().chars() {
            match char {
                ' ' => safe.push_str("%20"),
                '(' => safe.push_str("%28"),
                ')' => safe.push_str("%29"),
                '<' => safe.push_str("%3C"),
                '>' => safe.push_str("%3E"),
                '\\' => safe.push_str("%5C"),
                _ if char.is_control() => {}
                _ => safe.push(char),
            }
        }
        Self::read(&format!("]({safe})"), &safe)
    }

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

    pub fn is_bare(&self) -> bool {
        self.0.target.is_empty()
    }

    pub fn url(&self) -> &str {
        &self.0.url
    }

    pub(crate) fn target(&self) -> &str {
        &self.0.target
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

impl Look {
    pub(crate) fn common(&self, other: &Self) -> Self {
        fn same<T: Clone + PartialEq>(a: &Option<T>, b: &Option<T>) -> Option<T> {
            a.clone().filter(|_| a == b)
        }
        Self {
            bold: self.bold && other.bold,
            italic: self.italic && other.italic,
            strike: self.strike && other.strike,
            code: self.code && other.code,
            color: same(&self.color, &other.color),
            highlight: same(&self.highlight, &other.highlight),
            link: same(&self.link, &other.link),
        }
    }

    pub(crate) fn without_bare_link(&self) -> Self {
        let mut look = self.clone();
        look.link.take_if(|link| link.is_bare());
        look
    }
}

#[derive(Clone, Debug)]
pub struct Char {
    pub shown: char,
    pub look: Look,
    pub(crate) written: Option<Arc<str>>,
    pub(crate) at: usize,
}

impl Char {
    pub fn new(shown: char, look: Look) -> Self {
        Self {
            shown,
            look,
            written: None,
            at: usize::MAX,
        }
    }

    pub(crate) fn len(&self) -> usize {
        let written = self.written.as_ref();
        written.map_or(self.shown.len_utf8(), |written| written.len())
    }

    pub(crate) fn end(&self) -> usize {
        self.at + self.len()
    }
}

pub fn reads_the_same(shown: &[Char], wanted: &[Char]) -> bool {
    shown.len() == wanted.len()
        && shown.iter().zip(wanted).all(|(a, b)| {
            a.shown == b.shown
                && (a.shown.is_whitespace()
                    || a.look == b.look
                    || a.look.without_bare_link() == b.look.without_bare_link())
        })
}
