use std::collections::HashSet;

use serde_json::Value;

use crate::search::fold;

pub const TAG_LIMIT: usize = 60;
const TAGS: &str = "tags";

pub fn clean_tag(name: &str) -> String {
    let name = crate::normalized(name);
    let words: Vec<_> = name.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(TAG_LIMIT).collect();
    name.trim_end().into()
}

pub fn tag_key(name: &str) -> String {
    fold(&clean_tag(name)).0
}

pub(crate) fn read_tags(entry: &Value) -> Vec<String> {
    let names = entry.get(TAGS).and_then(Value::as_array);
    let names = names.into_iter().flatten().filter_map(Value::as_str);
    let mut known = HashSet::new();
    names
        .map(clean_tag)
        .filter(|name| !name.is_empty() && known.insert(tag_key(name)))
        .collect()
}

pub(crate) fn write_tags(tags: &[String]) -> Option<Value> {
    (!tags.is_empty()).then(|| tags.into())
}
